//! Kopyasız tipler (öneri 006): tek sahip, `taşı`, kendiliğinden kapanış.
//!
//! Denetçi yalnız işaret koyar (`Native::Tasi`); kuralın tamamı buradaki geçiştedir. Geçiş, gövdenin ara biçiminde akışı izler: her
//! sahipli yerelin o noktada var olup olmadığını bilir, yanlış kullanımı söyler ve kapanışları olağan çağrı olarak ekler. İzin
//! verilen yerler tek tek yazılıdır; kopyasız değer başka her yerde hatadır, yani unutulan bir durum sessizce geçmez.
//!
//! Derleyicinin geçici yerelleri (adsız) de sahiptir: `Günlük(taşı d, dene f())` yarıda kalırsa kaynak yine kapanır.

use crate::agac::{Expr, FnDecl, Name, StructDecl};
use crate::denetci::{Checker, LocalVar};
use crate::erisim::{Root, place_path};
use crate::hata::{Diagnostic, Span};
use crate::kutuphane::imzalar::Native;
use crate::tip::*;
use std::collections::HashMap;

/// Kapanışta çalışan yöntemin adı.
const CLOSE: &str = "kapanırken";

fn bad(msg: impl Into<String>, sp: Span) -> Diagnostic {
    Diagnostic::error("T122", msg, sp)
}

fn mk(kind: EK, ty: Ty, span: Span) -> E {
    E { kind, ty, span }
}

// ===================================================================== Denetçinin koyduğu işaretler ve tanım kuralları

impl Checker {
    pub(crate) fn is_unique(&self, t: &Ty) -> bool {
        matches!(t, Ty::Struct(s) if self.structs[*s as usize].unique)
    }

    /// Tipin içinde kopyasız değer var mı? Yazılan tiplerde olamaz; çıkarılanlarda `Sonuç`, `T?` ve dizi ile gelir.
    fn carries_unique(&self, t: &Ty) -> bool {
        match t {
            Ty::Optional(x) | Ty::Array(x, _) => self.carries_unique(x),
            Ty::Map(k, v) => self.carries_unique(k) || self.carries_unique(v),
            Ty::Enum(_) => self.result_parts(t).is_some_and(|(_, ok, _)| self.carries_unique(&ok)),
            t => self.is_unique(t),
        }
    }

    /// Kopyasız tipin yazıldığı yer. `ok`: değişken, parametre, dönüş tipi ya da alan.
    pub(crate) fn unique_type(&mut self, id: StructId, sp: Span, ok: bool) -> Ty {
        if self.structs[id as usize].unique && !ok {
            let n = self.structs[id as usize].name.clone();
            self.err(
                bad(format!("kopyasız '{n}' tipi burada yazılamaz"), sp)
                    .note("kopyasız tip yalnız değişkende, parametrede, dönüş tipinde ve kopyasız yapının alanında yazılır")
                    .suggest("diziye, haritaya, 'T?'ye ve genel tipe konamaz; her değeri kendi değişkeninde tutun"),
            );
            return Ty::Unknown;
        }
        self.struct_ty(id)
    }

    /// Genel tipe ya da fonksiyona kopyasız tip verilmiş mi (`genel(f)`)?
    pub(crate) fn no_unique_args(&mut self, args: &[Ty], sp: Span) -> bool {
        let Some(t) = args.iter().find(|t| self.carries_unique(t)) else { return true };
        let t = self.tn(t);
        self.err(
            bad(format!("kopyasız '{t}' genel tip parametresi olamaz"), sp)
                .note("genel kod değerini kopyalayabilir")
                .suggest("bu tip için ayrı bir fonksiyon yazın"),
        );
        false
    }

    /// Yapının kopyasızlıkla ilgili tanım kuralları; alan tipleri ve yöntem imzaları belli olduktan sonra.
    pub(crate) fn check_unique_struct(&mut self, id: StructId, d: &StructDecl) {
        let st = self.structs[id as usize].clone();
        if !d.unique {
            let held = st.fields.iter().find(|(_, t)| self.is_unique(t)).map(|(n, t)| (n.clone(), self.tn(t)));
            if let Some((f, t)) = held {
                let at = d.fields.iter().find(|x| x.name.text == f).map_or(d.name.span, |x| x.name.span);
                let mut e = bad(format!("'{}' kopyasız bir alan taşıyor; kendisi de 'kopyasız' olmalı", d.name.text), at)
                    .label(format!("'{t}' kopyasız"))
                    .note("yapı kopyalansaydı alanın iki sahibi olurdu")
                    .suggest(format!("kopyasız yapı {}", d.name.text));
                if !d.public {
                    e = e.fix(Span { start: d.span.start, end: d.span.start }, "kopyasız ");
                }
                self.err(e);
            }
            return;
        }
        if d.layout.is_some() {
            self.err(bad("'kopyasız' ile 'yerleşim' birlikte yazılamaz", d.name.span));
        }
        for f in d.fields.iter().filter(|f| f.default.is_some()) {
            if st.fields.iter().any(|(n, t)| *n == f.name.text && self.is_unique(t)) {
                self.err(bad("kopyasız alanın varsayılan değeri olamaz", f.name.span).suggest("değeri kurucuda verin"));
            }
        }
        if let Some(m) = d.methods.iter().find(|m| m.name.text == CLOSE)
            && (!m.self_inout || !m.params.is_empty() || m.ret.is_some() || m.throws.is_some())
        {
            self.err(
                bad(format!("'{CLOSE}' yönteminin biçimi bellidir"), m.name.span)
                    .note("değer kapanırken kendiliğinden çalışır: argüman alamaz, değer ya da hata veremez")
                    .suggest(format!("fonksiyon {CLOSE}(değiştir öz)")),
            );
        }
    }

    /// `taşı` parametreleri; imza eklendikten sonra.
    pub(crate) fn note_moved(&mut self, fid: FuncId, d: &FnDecl) {
        let skip = usize::from(self.sigs[fid as usize].param_names.first().is_some_and(|n| n == "öz"));
        let me = d.self_moved.then_some((0, d.self_span, false));
        let rest = d.params.iter().enumerate().filter(|(_, p)| p.moved).map(|(i, p)| (i + skip, p.name.span, p.default.is_some()));
        for (i, sp, default) in me.into_iter().chain(rest).collect::<Vec<_>>() {
            let Some(t) = self.sigs[fid as usize].params.get(i).cloned() else { continue };
            if self.is_unique(&t) {
                self.moved.insert((fid, i as u32));
            } else if !t.is_unknown() {
                let t = self.tn(&t);
                self.err(
                    Diagnostic::error("T128", format!("'taşı' gereksiz: '{t}' kopyalanan bir tip"), sp)
                        .note("'taşı' yalnız 'kopyasız' yapılarda yazılır; ötekiler değerdir, çağıranın değeri değişmez"),
                );
            }
            if default {
                self.err(bad("kopyasız parametrenin varsayılan değeri olamaz", sp));
            }
        }
        for (i, p) in d.params.iter().enumerate().filter(|(_, p)| !p.moved && p.default.is_some()) {
            if self.sigs[fid as usize].params.get(i + skip).is_some_and(|t| self.is_unique(t)) {
                self.err(bad("kopyasız parametrenin varsayılan değeri olamaz", p.name.span));
            }
        }
    }

    pub(crate) fn takes_moved(&self, fid: FuncId) -> bool {
        self.moved.iter().any(|(f, _)| *f == fid)
    }

    fn move_mark(e: E, sp: Span) -> E {
        let ty = e.ty.clone();
        mk(EK::Native(Native::Tasi as u16, vec![e]), ty, sp)
    }

    /// `taşı x`.
    pub(crate) fn move_expr(&mut self, x: &Expr, sp: Span) -> E {
        let e = self.expr(x, None);
        if e.ty.is_unknown() {
            return e;
        }
        if !self.is_unique(&e.ty) {
            let t = self.tn(&e.ty);
            let at = Span { start: sp.start, end: x.span.start };
            self.err(
                Diagnostic::error("T128", format!("'taşı' gereksiz: '{t}' kopyalanan bir tip"), sp)
                    .note("'taşı' yalnız 'kopyasız' yapılarda yazılır")
                    .fix(at, ""),
            );
            return e;
        }
        Self::move_mark(e, sp)
    }

    /// `döndür d` ve `taşı öz` alan yöntemin alıcısı: ad orada biter, `taşı` yazılmaz.
    pub(crate) fn move_here(&self, e: E) -> E {
        if self.is_unique(&e.ty) && matches!(e.kind, EK::Local(_) | EK::Field(..)) {
            let sp = e.span;
            return Self::move_mark(e, sp);
        }
        e
    }

    /// Değişkenin ilk değeri kopyasızsa tanımı burada biter; `Err`: olağan değer.
    pub(crate) fn unique_let(&mut self, name: &Name, constant: bool, e: E, sp: Span, out: &mut Vec<S>) -> Result<(), E> {
        if !self.is_unique(&e.ty) {
            return Err(e);
        }
        if self.repl && self.at_global_scope() {
            self.err(
                bad("etkileşimli kabuğun en dış düzeyinde kopyasız değer tutulamaz", sp)
                    .note("orada blok, girilen tek deyimdir: değer hemen kapanırdı"),
            );
        }
        self.owner_lets.insert(name.span.start);
        if self.at_global_scope() {
            self.outer_uniques.insert(name.text.clone());
        }
        let id = self.declare_unique(name, constant, e.ty.clone());
        out.push(S::Let(id, e));
        Ok(())
    }

    /// İsimsiz fonksiyonun yakaladığı kopyasız değişken.
    pub(crate) fn unique_captured(&mut self, v: &LocalVar, name: &str, sp: Span) -> bool {
        if !v.captured || !self.is_unique(&v.ty) {
            return false;
        }
        self.err(
            bad(format!("kopyasız '{name}' isimsiz fonksiyonun içinden kullanılamaz"), sp)
                .note("isimsiz fonksiyon saklanabilir; çağrıldığında değer kapanmış olabilirdi")
                .suggest("gereken bilgiyi önce bir değişkene alın, onu kullanın"),
        );
        true
    }

    /// Modülün tanımladığı `kapanırken` yöntemi.
    fn close_method(&self, id: StructId) -> Option<FuncId> {
        self.structs[id as usize].methods.iter().find(|(n, _)| n == CLOSE).map(|m| m.1)
    }

    /// Tipin değerini kapatan işlev: önce `kapanırken`, sonra alanlar tanım sırasının tersine.
    fn closer(&mut self, id: StructId) -> FuncId {
        if let Some(f) = self.closers.get(&id) {
            return *f;
        }
        let st = self.structs[id as usize].clone();
        let t = Ty::Struct(id);
        let name = format!("<kapat {}>", st.name);
        let fid = self.add_layout_sig(name.clone(), vec![t.clone()], vec![false], Ty::Nil);
        self.closers.insert(id, fid);
        let me = || mk(EK::Local(0), t.clone(), Span::default());
        let mut body = Vec::new();
        if let Some(m) = self.close_method(id) {
            body.push(S::Expr(mk(EK::Call(m, vec![me()]), Ty::Nil, Span::default())));
        }
        for (i, (_, ft)) in st.fields.iter().enumerate().rev() {
            if let Ty::Struct(f) = ft
                && self.is_unique(ft)
            {
                let c = self.closer(*f);
                let field = mk(EK::Field(Box::new(me()), i as u32), ft.clone(), Span::default());
                body.push(S::Expr(mk(EK::Call(c, vec![field]), Ty::Nil, Span::default())));
            }
        }
        self.set_layout_fn(fid, name, 1, 1, body, Ty::Nil);
        fid
    }
}

// ===================================================================== Akış geçişi

#[derive(Clone, Copy, Debug, PartialEq)]
enum St {
    /// Bildirilmiş, değeri henüz yok.
    Absent,
    Live,
    /// Bir çağrının argümanı oldu; çağrı başlayana dek sahibi hâlâ bu yerel.
    Moving(Span),
    /// Taşındı (yeri).
    Gone(Span),
}

impl St {
    fn here(self) -> bool {
        matches!(self, St::Live | St::Moving(_))
    }
}

/// Sahipli yereller, oluşma sırasıyla.
type State = Vec<(LocalId, St)>;

/// Süren bir çağrının ödünç aldığı yer.
struct Loan {
    root: LocalId,
    path: Vec<u32>,
    inout: bool,
}

struct Pass<'a> {
    ck: &'a mut Checker,
    names: HashMap<LocalId, String>,
    /// Sahibi olunmayan kopyasız parametreler.
    held: HashMap<LocalId, Ty>,
    types: HashMap<LocalId, Ty>,
    st: State,
    /// Bu noktaya ulaşılmıyor.
    dead: bool,
    /// Döngülerin girişteki durumu.
    loops: Vec<State>,
    loans: Vec<Loan>,
    next: LocalId,
    /// Deyimin başında bildirilecek geçiciler: ifadenin içinde bildirilen yerelin yeri, o ifade bitince boşalır.
    pre: Vec<S>,
    errors: Vec<Diagnostic>,
}

/// `from`dan sonra denetlenen gövdeler; tanıları `errors`a ekler.
pub(crate) fn check(ck: &mut Checker, from: usize) {
    if !ck.structs.iter().any(|s| s.unique) {
        return;
    }
    for fid in from..ck.funcs.len() {
        let Some(mut f) = ck.funcs[fid].take() else { continue };
        if !ck.closers.values().any(|c| *c as usize == fid) {
            let names = ck.local_names.remove(&(fid as FuncId)).unwrap_or_default();
            let params = ck.sigs[fid].params.clone();
            let mut p = Pass {
                names,
                held: HashMap::new(),
                types: HashMap::new(),
                st: Vec::new(),
                dead: false,
                loops: Vec::new(),
                loans: Vec::new(),
                next: f.num_locals,
                pre: Vec::new(),
                errors: Vec::new(),
                ck,
            };
            for (i, t) in params.iter().enumerate().filter(|_| f.captures.is_empty()) {
                if !p.ck.is_unique(t) {
                    continue;
                }
                p.types.insert(i as LocalId, t.clone());
                if p.ck.moved.contains(&(fid as FuncId, i as u32)) {
                    p.st.push((i as LocalId, St::Live));
                } else {
                    p.held.insert(i as LocalId, t.clone());
                }
            }
            p.block_from(&mut f.body, 0);
            f.num_locals = p.next;
            let errors = std::mem::take(&mut p.errors);
            let nerr = ck.errors.len();
            errors.into_iter().for_each(|d| ck.err(d));
            let nwarn = ck.warnings.len();
            ck.bind_source(nerr, nwarn, f.source);
        }
        ck.funcs[fid] = Some(f);
    }
}

impl Pass<'_> {
    /// Bir yerde tek ileti: ilki nedeni söyler, sonrakiler onun yankısıdır.
    fn err(&mut self, d: Diagnostic) {
        if !self.errors.iter().any(|e| e.span == d.span) {
            self.errors.push(d);
        }
    }

    fn unique(&self, t: &Ty) -> bool {
        self.ck.is_unique(t)
    }

    fn new_local(&mut self, t: &Ty) -> LocalId {
        let id = self.next;
        self.next += 1;
        self.types.insert(id, t.clone());
        id
    }

    fn slot(&self, id: LocalId) -> Option<St> {
        self.st.iter().rev().find(|s| s.0 == id).map(|s| s.1)
    }

    fn set(&mut self, id: LocalId, to: St) {
        if let Some(s) = self.st.iter_mut().rev().find(|s| s.0 == id) {
            s.1 = to;
        }
    }

    fn declare(&mut self, id: LocalId, t: &Ty, st: St) {
        self.types.insert(id, t.clone());
        self.st.push((id, st));
    }

    fn name(&self, id: LocalId) -> Option<&str> {
        self.names.get(&id).map(|s| s.as_str()).filter(|s| !s.starts_with('\0'))
    }

    /// Yeri kapatan deyim.
    fn close(&mut self, place: E) -> S {
        let Ty::Struct(id) = place.ty else { unreachable!("kopyasız tip bekleniyordu") };
        let f = self.ck.closer(id);
        S::Expr(mk(EK::Call(f, vec![place]), Ty::Nil, Span::default()))
    }

    fn close_local(&mut self, id: LocalId) -> S {
        let t = self.types[&id].clone();
        self.close(mk(EK::Local(id), t, Span::default()))
    }

    /// `from`uncu sıradan sonra oluşanların kapanışı: son oluşan ilk.
    fn closes(&mut self, from: usize) -> Vec<S> {
        let ids: Vec<LocalId> = self.st[from..].iter().rev().filter(|s| s.1.here()).map(|s| s.0).collect();
        ids.into_iter().map(|id| self.close_local(id)).collect()
    }

    // ----------------------------------------------------------------- Deyimler

    /// Bloğu denetler; içinde oluşanlar sonunda kapanır.
    fn block(&mut self, b: &mut Vec<S>) {
        let base = self.st.len();
        self.block_from(b, base);
    }

    fn block_from(&mut self, b: &mut Vec<S>, base: usize) {
        let mut out = Vec::with_capacity(b.len());
        for s in std::mem::take(b) {
            if self.dead {
                break;
            }
            self.stmt(s, &mut out);
        }
        if !self.dead {
            let c = self.closes(base);
            out.extend(c);
        }
        self.st.truncate(base);
        *b = out;
    }

    /// Dalı `start` durumundan yürütür; `None`: dal akışı bitiriyor.
    fn branch(&mut self, b: &mut Vec<S>, start: &State) -> Option<State> {
        self.st = start.clone();
        self.dead = false;
        self.block(b);
        (!std::mem::take(&mut self.dead)).then(|| std::mem::take(&mut self.st))
    }

    /// Dalların birleşmesi: bir yolda taşınmış olan, taşınmadığı yolun sonunda kapanır.
    fn join(&mut self, n: usize, ends: Vec<(&mut Vec<S>, Option<State>)>) {
        let alive: Vec<&State> = ends.iter().filter_map(|(_, s)| s.as_ref()).collect();
        let Some(first) = alive.first() else {
            self.dead = true;
            return;
        };
        let mut st: State = first[..n].to_vec();
        for (i, slot) in st.iter_mut().enumerate() {
            if let Some(gone) = alive.iter().map(|s| s[i].1).find(|x| !x.here()) {
                slot.1 = gone;
            }
        }
        for (b, end) in ends {
            let Some(end) = end else { continue };
            for i in (0..n).rev() {
                if end[i].1.here() && !st[i].1.here() {
                    let c = self.close_local(end[i].0);
                    b.push(c);
                }
            }
        }
        self.st = st;
        self.dead = false;
    }

    /// Döngünün başına dönen ya da ondan çıkan kenar: dışarıdaki sahipler girişteki gibi olmalı.
    fn edge(&mut self, entry: &State, out: &mut Vec<S>) {
        for i in (0..entry.len()).rev() {
            let (id, now) = self.st[i];
            match (entry[i].1.here(), now) {
                (true, St::Gone(at)) => {
                    let n = self.name(id).unwrap_or("değer").to_string();
                    self.err(
                        Diagnostic::error("T127", format!("'{n}' döngünün dışında tanımlı; içinde taşınamaz"), at)
                            .label("sonraki turda değer kalmaz")
                            .suggest(format!(
                                "'{n}' değişkenini döngünün içinde tanımlayın, taşıyan kolu 'döndür' ile bitirin ya da yeniden değer verin"
                            )),
                    );
                    self.st[i].1 = entry[i].1;
                }
                (false, now) if now.here() => {
                    let c = self.close_local(id);
                    out.push(c);
                    self.st[i].1 = entry[i].1;
                }
                _ => {}
            }
        }
    }

    fn loop_body(&mut self, b: &mut Vec<S>) {
        let entry = self.st.clone();
        self.loops.push(entry.clone());
        self.block(b);
        if !self.dead {
            self.edge(&entry, b);
        }
        self.loops.pop();
        self.st = entry;
        self.dead = false;
    }

    /// Deyimin tam ifadesi: içinde oluşan geçiciler deyimle biter.
    fn full(&mut self, e: &mut E) {
        let n = self.st.len();
        self.expr(e);
        self.st.truncate(n);
    }

    /// Bir sahibe yazılan tam ifade.
    fn full_value(&mut self, e: &mut E) {
        let n = self.st.len();
        let src = self.value(e);
        self.commit(src);
        self.st.truncate(n);
    }

    /// `yer = e`; yerde değer varsa yenisi hesaplandıktan sonra eskisi kapanır.
    fn replace(&mut self, old: Option<E>, e: E, out: &mut Vec<S>, set: impl FnOnce(E) -> S) {
        let Some(old) = old else {
            out.push(set(e));
            return;
        };
        let (ty, sp) = (e.ty.clone(), e.span);
        let t = self.new_local(&ty);
        out.push(S::Let(t, e));
        let c = self.close(old);
        out.push(c);
        out.push(set(mk(EK::Local(t), ty, sp)));
    }

    fn stmt(&mut self, s: S, out: &mut Vec<S>) {
        let at = out.len();
        let outer = std::mem::take(&mut self.pre);
        self.stmt_inner(s, out);
        let pre = std::mem::replace(&mut self.pre, outer);
        out.splice(at..at, pre);
    }

    fn stmt_inner(&mut self, s: S, out: &mut Vec<S>) {
        match s {
            S::Let(id, mut e) if self.unique(&e.ty) => {
                let ty = e.ty.clone();
                if matches!(e.kind, EK::Nil) {
                    self.declare(id, &ty, St::Absent);
                } else {
                    self.full_value(&mut e);
                    self.declare(id, &ty, St::Live);
                }
                out.push(S::Let(id, e));
            }
            S::Let(id, mut e) => {
                // Adsız geçici `Sonuç`: hemen ardından açılır.
                if self.name(id).is_none() && self.ck.result_parts(&e.ty).is_some() {
                    let n = self.st.len();
                    self.producer(&mut e);
                    self.st.truncate(n);
                } else {
                    self.full(&mut e);
                }
                out.push(S::Let(id, e));
            }
            S::SetLocal(id, mut e) if self.unique(&e.ty) => {
                let (ty, sp) = (e.ty.clone(), e.span);
                self.full_value(&mut e);
                self.not_loaned(id, &[], sp);
                let had = self.held.contains_key(&id) || self.slot(id).is_some_and(|s| s.here());
                let old = had.then(|| mk(EK::Local(id), ty, sp));
                self.replace(old, e, out, |v| S::SetLocal(id, v));
                self.set(id, St::Live);
            }
            S::SetLocal(id, mut e) => {
                self.full(&mut e);
                out.push(S::SetLocal(id, e));
            }
            S::SetField(mut b, i, mut v) => {
                let owned = self.unique(&v.ty);
                if owned {
                    self.full_value(&mut v)
                } else {
                    self.full(&mut v)
                }
                if self.unique(&b.ty) {
                    self.borrow(&mut b)
                } else {
                    self.full(&mut b)
                }
                let old = owned.then(|| mk(EK::Field(Box::new(b.clone()), i), v.ty.clone(), v.span));
                self.replace(old, v, out, |v| S::SetField(b, i, v));
            }
            S::SetGlobal(g, mut e) => {
                self.full(&mut e);
                out.push(S::SetGlobal(g, e));
            }
            S::SetIndex(mut a, mut b, mut c, k) => {
                self.full(&mut b);
                self.full(&mut c);
                self.full(&mut a);
                out.push(S::SetIndex(a, b, c, k));
            }
            // Yok sayılan sonuç: T084 (denetçi).
            S::Expr(e) if self.ck.result_parts(&e.ty).is_some() => out.push(S::Expr(e)),
            S::Expr(mut e) => {
                self.full(&mut e);
                // En dış düzeyde `dene` ve `fırlat` programı hatayla bitirir: olağan çıkıştır, kaynaklar kapanır.
                if matches!(e.kind, EK::Native(n, _) if n == Native::AnaHata as u16) {
                    let c = self.closes(0);
                    out.extend(c);
                }
                self.dead = e.ty == Ty::Never;
                out.push(S::Expr(e));
            }
            S::If(mut brs, els) => {
                let n = self.st.len();
                let mut ends = Vec::new();
                let mut fall = self.st.clone();
                for (c, b) in &mut brs {
                    self.st = fall;
                    self.full(c);
                    fall = self.st.clone();
                    ends.push(self.branch(b, &fall));
                }
                let mut other = els.unwrap_or_default();
                let last = self.branch(&mut other, &fall);
                let mut all: Vec<_> = brs.iter_mut().map(|(_, b)| b).zip(ends).collect();
                all.push((&mut other, last));
                self.join(n, all);
                out.push(S::If(brs, (!other.is_empty()).then_some(other)));
            }
            S::While(mut c, mut b) => {
                let entry = self.st.clone();
                self.full(&mut c);
                self.edge(&entry, &mut Vec::new());
                self.st = entry;
                self.loop_body(&mut b);
                out.push(S::While(c, b));
            }
            S::Loop(mut b, stops) => {
                self.loop_body(&mut b);
                out.push(S::Loop(b, stops));
            }
            S::ForRange { var, mut lo, mut hi, inclusive, mut body } => {
                self.full(&mut lo);
                self.full(&mut hi);
                self.loop_body(&mut body);
                out.push(S::ForRange { var, lo, hi, inclusive, body });
            }
            S::ForArray { var, index, mut arr, mut body } => {
                self.full(&mut arr);
                self.loop_body(&mut body);
                out.push(S::ForArray { var, index, arr, body });
            }
            S::ForMap { key, value, mut map, mut body } => {
                self.full(&mut map);
                self.loop_body(&mut body);
                out.push(S::ForMap { key, value, map, body });
            }
            S::ForStr { var, index, mut s, mut body } => {
                self.full(&mut s);
                self.loop_body(&mut body);
                out.push(S::ForStr { var, index, s, body });
            }
            S::Break | S::Continue => {
                if let Some(entry) = self.loops.last().cloned() {
                    let c = self.closes(entry.len());
                    out.extend(c);
                    self.edge(&entry, out);
                }
                self.dead = true;
                out.push(s);
            }
            S::Return(None) => {
                let c = self.closes(0);
                out.extend(c);
                self.dead = true;
                out.push(S::Return(None));
            }
            S::Return(Some(mut e)) => {
                self.returned(&mut e);
                let c = self.closes(0);
                if !c.is_empty() {
                    e = self.hoist(e, out);
                    out.extend(c);
                }
                self.dead = true;
                out.push(S::Return(Some(e)));
            }
            S::Match { mut subject, tmp, mut arms, mut default, exhaustive } => {
                let n = self.st.len();
                let ok = self.ck.result_parts(&subject.ty).map(|(_, ok, _)| ok).filter(|t| self.unique(t));
                if !(ok.is_some() && matches!(subject.kind, EK::Local(id) if self.name(id).is_none())) {
                    self.full(&mut subject);
                }
                let start = self.st.clone();
                let mut ends = Vec::new();
                for (pats, b) in &mut arms {
                    let bound = pats.iter().find_map(|p| match p {
                        IrPat::Variant(0, v) => v.first().map(|x| x.1),
                        _ => None,
                    });
                    let mut st = start.clone();
                    if let (Some(t), Some(id)) = (&ok, bound) {
                        self.types.insert(id, t.clone());
                        st.push((id, St::Live));
                    }
                    self.st = st;
                    self.dead = false;
                    self.block_from(b, n);
                    ends.push((!std::mem::take(&mut self.dead)).then(|| std::mem::take(&mut self.st)));
                }
                let mut rest = default.take().unwrap_or_default();
                let open = !exhaustive || !rest.is_empty();
                let last = if open { self.branch(&mut rest, &start) } else { None };
                let had_default = open;
                let mut all: Vec<_> = arms.iter_mut().map(|(_, b)| b).zip(ends).collect();
                all.push((&mut rest, last));
                self.join(n, all);
                let default = (had_default && !(exhaustive && rest.is_empty())).then_some(rest);
                out.push(S::Match { subject, tmp, arms, default, exhaustive });
            }
            S::Block(mut b) => {
                self.block(&mut b);
                out.push(S::Block(b));
            }
            S::CallSplit { mut call, val, mut ok, mut err, cold } => {
                let n0 = self.st.len();
                self.producer(&mut call);
                self.st.truncate(n0);
                let owned = self.ck.result_parts(&call.ty).map(|(_, t, _)| t).filter(|t| self.unique(t));
                let start = self.st.clone();
                let mut with = start.clone();
                if let Some(t) = &owned {
                    self.types.insert(val, t.clone());
                    with.push((val, St::Live));
                }
                let a = self.branch(&mut ok, &with);
                let b = self.branch(&mut err, &start);
                // `dene`: değer başarıdan sonra da `val`dedir, dışarıda bir sahibe geçer.
                let kept = a.as_ref().and_then(|s| s.get(n0)).copied();
                if let (Some((_, st)), true) = (kept, b.is_some())
                    && st.here()
                {
                    let c = self.close_local(val);
                    ok.push(c);
                }
                let keep = kept.filter(|_| b.is_none());
                self.join(n0, vec![(&mut ok, a), (&mut err, b)]);
                self.st.extend(keep);
                out.push(S::CallSplit { call, val, ok, err, cold });
            }
        }
    }

    /// `döndür e`: değer (hatalı fonksiyonda `Tamam`ın içindeki) çağırana geçer.
    fn returned(&mut self, e: &mut E) {
        if self.unique(&e.ty) {
            self.full_value(e);
        } else if let EK::NewVariant(_, 0, xs) = &mut e.kind
            && xs.len() == 1
            && self.unique(&xs[0].ty)
        {
            self.full_value(&mut xs[0]);
        } else if let EK::NewVariant(_, _, xs) = &mut e.kind {
            let n = self.st.len();
            xs.iter_mut().for_each(|x| self.expr(x));
            self.st.truncate(n);
        } else if self.ck.result_parts(&e.ty).is_some_and(|(_, t, _)| self.unique(&t)) {
            let n = self.st.len();
            self.producer(e);
            self.st.truncate(n);
        } else {
            self.full(e);
        }
    }

    /// Dönüş değeri kapanışlardan önce hesaplanır. `Tamam(x)`, `Hatalı(h)` biçimi korunur: üretici onu nesnesiz döndürür.
    fn hoist(&mut self, e: E, out: &mut Vec<S>) -> E {
        match e.kind {
            EK::NewVariant(id, tag, mut xs) if xs.len() == 1 => {
                let x = self.hoist(xs.remove(0), out);
                mk(EK::NewVariant(id, tag, vec![x]), e.ty, e.span)
            }
            EK::Nil | EK::Int(_) | EK::Bool(_) => e,
            _ => {
                let (ty, sp) = (e.ty.clone(), e.span);
                let t = self.new_local(&ty);
                out.push(S::Let(t, e));
                mk(EK::Local(t), ty, sp)
            }
        }
    }

    // ----------------------------------------------------------------- İfadeler

    fn moved_error(&mut self, id: LocalId, at: Span, sp: Span) {
        let n = self.name(id).unwrap_or("değer").to_string();
        self.err(
            Diagnostic::error("T127", format!("'{n}' taşındı; artık kullanılamaz"), sp)
                .secondary(at, "burada taşındı")
                .note("kopyasız değerin tek sahibi vardır; bir yolda taşınan değer, yollar birleşince de yoktur")
                .suggest(format!("önce kullanın, sonra taşıyın; ya da yeni değer verin: {n} = ...")),
        );
    }

    /// Süren çağrı bu yerin sahibini ya da içini ödünç almış mı?
    fn not_loaned(&mut self, id: LocalId, path: &[u32], sp: Span) {
        let hit = self.loans.iter().any(|l| l.root == id && l.path.iter().zip(path).all(|(a, b)| a == b));
        if hit {
            let n = self.name(id).unwrap_or("değer").to_string();
            self.err(
                Diagnostic::error("T127", format!("'{n}' aynı çağrıda hem kullanılıyor hem değişiyor ya da taşınıyor"), sp)
                    .note("çağrı, önceki argümanını bitene dek kullanır; bu argüman onu kapatırdı")
                    .suggest("ikisini ayrı satırlarda yapın"),
            );
        }
    }

    /// Kopyasız ifade bir sahibe geçiyor. Değer bir yerelden geliyorsa o yerel; çağıran `commit` eder.
    fn value(&mut self, e: &mut E) -> Option<LocalId> {
        let sp = e.span;
        match &mut e.kind {
            EK::Native(n, xs) if *n == Native::Tasi as u16 => {
                let x = xs.remove(0);
                let src = self.take(&x, sp);
                *e = E { span: sp, ..x };
                src
            }
            EK::Local(id) => {
                let id = *id;
                if self.name(id).is_none() && self.slot(id).is_some() {
                    self.set(id, St::Moving(sp));
                    return Some(id);
                }
                let n = self.name(id).unwrap_or("değer").to_string();
                let mut d = bad(format!("kopyasız '{n}' kopyalanamaz"), sp).note("tek sahibi vardır; sahibi bitince kapanır");
                d = if self.held.contains_key(&id) {
                    d.label("bu fonksiyon sahibi değil").suggest(format!("devralmak için imzada 'taşı {n}' yazın"))
                } else {
                    d.suggest(format!("sahipliği devredin: taşı {n}")).fix(Span { start: sp.start, end: sp.start }, "taşı ")
                };
                self.err(d);
                None
            }
            EK::Field(..) => {
                self.field_out(sp);
                None
            }
            EK::Call(..) | EK::CallValue(..) | EK::CallIface(..) | EK::NewStruct(..) => {
                self.producer(e);
                None
            }
            EK::Seq(ss, x) => {
                let mut out = Vec::new();
                for s in std::mem::take(ss) {
                    if !self.dead {
                        self.stmt(s, &mut out);
                    }
                }
                *ss = out;
                self.value(x)
            }
            // Açılmış geçici `Sonuç`un değeri.
            EK::VariantField(x, ..) if matches!(x.kind, EK::Local(id) if self.name(id).is_none()) => None,
            EK::Nil => None,
            _ => {
                self.nowhere(e);
                None
            }
        }
    }

    fn field_out(&mut self, sp: Span) {
        self.err(
            bad("kopyasız alan yapının dışına alınamaz", sp)
                .note("yapı eksik kalırdı; alan, yapıyla birlikte kapanır")
                .suggest("alanı yerinde kullanın: yapı.alan.yöntem() ya da f(yapı.alan)"),
        );
    }

    /// `taşı x`in işleneni.
    fn take(&mut self, x: &E, sp: Span) -> Option<LocalId> {
        let EK::Local(id) = x.kind else {
            if matches!(x.kind, EK::Field(..)) {
                self.field_out(sp);
            } else {
                self.err(
                    Diagnostic::error("T128", "'taşı' bir değişkenin adını ister", sp).suggest("yeni üretilen değer 'taşı' istemez; silin"),
                );
            }
            return None;
        };
        if self.held.contains_key(&id) {
            let n = self.name(id).unwrap_or("değer").to_string();
            self.err(
                Diagnostic::error("T128", format!("'{n}' bu fonksiyonun değil; taşınamaz ve döndürülemez"), sp)
                    .note("okunur ve 'değiştir' parametrelerin sahibi çağırandır")
                    .suggest(format!("devralmak için imzada 'taşı {n}' yazın")),
            );
            return None;
        }
        match self.slot(id) {
            Some(St::Moving(at) | St::Gone(at)) => {
                self.moved_error(id, at, x.span);
                None
            }
            Some(_) => {
                self.not_loaned(id, &[], sp);
                self.set(id, St::Moving(sp));
                Some(id)
            }
            None => None,
        }
    }

    fn commit(&mut self, src: Option<LocalId>) {
        if let Some(id) = src
            && let Some(St::Moving(at)) = self.slot(id)
        {
            self.set(id, St::Gone(at));
        }
    }

    /// Kopyasız değerin olamayacağı yer.
    fn nowhere(&mut self, e: &E) {
        let sp = e.span;
        self.err(match &e.kind {
            EK::Local(id) if self.name(*id).is_some() => {
                let n = self.name(*id).unwrap().to_string();
                bad(format!("kopyasız '{n}' değer olarak kullanılamaz"), sp)
                    .label("kopyalanamaz, yazdırılamaz, karşılaştırılamaz")
                    .note("tek sahibi vardır; sahibi bitince kapanır")
                    .suggest("alanlarını ve yöntemlerini kullanın ya da onu parametre alan bir fonksiyona verin")
            }
            EK::Native(n, _) if *n == Native::Tasi as u16 => Diagnostic::error("T128", "'taşı' burada yazılamaz", sp)
                .note("sahiplik yalnız değişkene, atamaya, 'taşı' parametresine, kopyasız yapının alanına ya da 'döndür'e geçer"),
            EK::Field(..) => bad("kopyasız alan değer olarak kullanılamaz", sp)
                .note("alan, yapıyla birlikte kapanır")
                .suggest("alanı yerinde kullanın: yapı.alan.yöntem() ya da f(yapı.alan)"),
            EK::Wrap(_) => bad("kopyasız değerin yerine 'yok' konamaz", sp)
                .note("değişken ya bir değerin sahibidir ya da blok burada biter")
                .suggest("yakala kolunda bloktan çıkın: yakala h => döndür ..."),
            _ => bad("kopyasız değer doğrudan bir değişkene alınmalı", sp)
                .note("sahibi olmayan değeri kapatacak kimse olmazdı; değişkendeki değer, bloğun sonunda kendiliğinden kapanır")
                .suggest("değişken x = dene f(...) — ya da: değişken x = f(...) yakala h => döndür ..."),
        });
    }

    /// Yer okunuyor (alanı, yöntemi, okunur ya da `değiştir` argümanı).
    fn borrow(&mut self, e: &mut E) {
        match &mut e.kind {
            EK::Local(id) => {
                if let Some(St::Moving(at) | St::Gone(at)) = self.slot(*id) {
                    let id = *id;
                    self.moved_error(id, at, e.span);
                }
            }
            EK::Field(x, _) if self.unique(&x.ty) => self.borrow(x),
            _ => self.nowhere(e),
        }
    }

    /// Yeni değer üreten çağrı ya da kurucu.
    fn producer(&mut self, e: &mut E) {
        let sp = e.span;
        match &mut e.kind {
            EK::Call(f, xs) => {
                let f = *f;
                let closing = match self.ck.sigs[f as usize].params.first() {
                    Some(Ty::Struct(s)) => self.ck.structs[*s as usize].unique && self.ck.close_method(*s) == Some(f),
                    _ => false,
                };
                if closing {
                    self.err(
                        bad(format!("'{CLOSE}' elle çağrılamaz"), sp)
                            .note("değer kapanırken kendiliğinden bir kez çalışır")
                            .suggest("daha erken kapatmak için değeri devralan bir fonksiyon yazın: fonksiyon kapat(taşı x: Tip)"),
                    );
                }
                let inout = self.ck.sigs[f as usize].inout.clone();
                let kind = |p: &Self, i: usize| match inout.get(i) {
                    Some(true) => Give::Inout,
                    _ if p.ck.moved.contains(&(f, i as u32)) => Give::Own,
                    _ => Give::Read,
                };
                let kinds = (0..xs.len()).map(|i| kind(self, i)).collect::<Vec<_>>();
                self.args(&kinds, xs);
            }
            EK::NewStruct(_, xs) => {
                let kinds = vec![Give::Own; xs.len()];
                self.args(&kinds, xs);
            }
            EK::CallValue(f, xs) | EK::CallIface(f, _, _, xs) => {
                self.expr(f);
                let kinds = vec![Give::Read; xs.len()];
                self.args(&kinds, xs);
            }
            EK::Native(_, xs) => {
                let kinds = vec![Give::Read; xs.len()];
                self.args(&kinds, xs);
            }
            _ => self.expr(e),
        }
    }

    fn args(&mut self, kinds: &[Give], xs: &mut [E]) {
        let base = self.loans.len();
        let mut srcs = Vec::new();
        for i in 0..xs.len() {
            let (done, rest) = xs.split_at_mut(i + 1);
            let x = &mut done[i];
            let unique = self.unique(&x.ty);
            match kinds[i] {
                Give::Own if unique => {
                    let mut src = self.value(x);
                    // Sonraki argüman yarıda çıkabilir: değerin o sırada bir sahibi olmalı.
                    let owner = src.is_some_and(|id| self.name(id).is_some());
                    if !owner && !rest.iter().all(plain) && !self.dead {
                        self.commit(src);
                        let (ty, sp) = (x.ty.clone(), x.span);
                        let t = self.new_local(&ty);
                        self.st.push((t, St::Moving(sp)));
                        self.pre.push(S::Let(t, mk(EK::Nil, ty.clone(), sp)));
                        let v = std::mem::replace(x, mk(EK::Nil, Ty::Nil, sp));
                        *x = mk(EK::Seq(vec![S::SetLocal(t, v)], Box::new(mk(EK::Local(t), ty.clone(), sp))), ty, sp);
                        src = Some(t);
                    }
                    srcs.push(src);
                }
                kind => {
                    if unique {
                        if matches!(&x.kind, EK::Native(n, _) if *n == Native::Tasi as u16) {
                            self.err(
                                Diagnostic::error("T128", "bu parametre sahipliği almıyor; 'taşı' yazılmaz", x.span)
                                    .note("fonksiyon değeri yalnız kullanır, çağrıdan sonra yine sizindir")
                                    .suggest("'taşı' sözcüğünü silin ya da fonksiyonun imzasında parametreye 'taşı' yazın"),
                            );
                            continue;
                        }
                        self.borrow(x);
                    } else {
                        self.expr(x);
                    }
                    if let Some((Root::Local(root), path)) = place_path(x)
                        && (self.slot(root).is_some() || self.held.contains_key(&root))
                        && (unique || kind == Give::Inout || matches!(x.ty, Ty::Array(..) | Ty::Map(..)))
                    {
                        let inout = kind == Give::Inout;
                        // İçteki çağrının okuması dıştaki başlamadan biter: okuma yalnız aynı çağrının `değiştir`iyle çakışır.
                        let same = |l: &Loan| l.root == root && l.path.iter().zip(&path).all(|(a, b)| a == b);
                        let clash = unique && self.loans.iter().enumerate().any(|(k, l)| (inout || l.inout && k >= base) && same(l));
                        if clash {
                            self.not_loaned(root, &path, x.span);
                        }
                        self.loans.push(Loan { root, path, inout });
                    }
                }
            }
        }
        srcs.into_iter().for_each(|s| self.commit(s));
        self.loans.truncate(base);
    }

    /// Sahip olmayan yerdeki ifade: kopyasız değer taşıyamaz.
    fn expr(&mut self, e: &mut E) {
        if self.ck.carries_unique(&e.ty) {
            if matches!(e.kind, EK::Nil) {
                return;
            }
            if self.ck.result_parts(&e.ty).is_some() {
                self.err(
                    bad("kopyasız değer taşıyan sonuç yerinde açılmalı", e.span)
                        .note("sonuç saklansaydı içindeki değerin sahibi belli olmazdı")
                        .suggest("değişken x = dene f(...) — ya da: değişken x = f(...) yakala h => döndür ..."),
                );
                return;
            }
            if let EK::Array(xs) = &mut e.kind {
                xs.iter_mut().for_each(|x| self.expr(x));
                return;
            }
            self.inner_moves(e);
            self.nowhere(e);
            return;
        }
        match &mut e.kind {
            EK::Int(_) | EK::Float(_) | EK::Str(_) | EK::Bool(_) | EK::Nil | EK::Local(_) | EK::Global(_) | EK::FuncRef(_) => {}
            EK::Field(x, _) if self.unique(&x.ty) => self.borrow(x),
            EK::Unary(_, x)
            | EK::IntToFloat(x)
            | EK::Fit(x)
            | EK::Cut(x)
            | EK::Recast(x)
            | EK::FitBits(x, _)
            | EK::ToStr(x)
            | EK::Field(x, _)
            | EK::Tag(x)
            | EK::VariantField(x, ..)
            | EK::Upcast(x)
            | EK::Wrap(x)
            | EK::Unwrap(x) => self.expr(x),
            EK::Bin(_, a, b) | EK::Range(a, b, _) | EK::Index(a, b, _) => {
                self.expr(a);
                self.expr(b);
            }
            EK::And(a, b) | EK::Or(a, b) | EK::Coalesce(a, b) | EK::OptChain(_, a, b) => {
                self.expr(a);
                let before = self.st.clone();
                self.expr(b);
                for (i, (_, was)) in before.iter().enumerate() {
                    if let (true, St::Gone(at)) = (was.here(), self.st[i].1) {
                        self.err(
                            Diagnostic::error("T128", "koşullu çalışan yerde 'taşı' yazılamaz", at)
                                .note("bu bölüm çalışmayabilir; değerin kalıp kalmadığı belli olmazdı")
                                .suggest("ayrı bir 'eğer' ile yazın"),
                        );
                    }
                }
                self.st = before;
            }
            EK::Interp(xs) | EK::Array(xs) | EK::NewVariant(_, _, xs) => xs.iter_mut().for_each(|x| self.expr(x)),
            // Kopyasız yakalamayı denetçi söyledi (`unique_captured`).
            EK::Closure(_, xs) => {
                xs.iter_mut().filter(|x| !matches!(x.ty, Ty::Struct(s) if self.ck.structs[s as usize].unique)).for_each(drop)
            }
            EK::Map(kv) => kv.iter_mut().for_each(|(k, v)| {
                self.expr(k);
                self.expr(v);
            }),
            EK::Call(..) | EK::Native(..) | EK::NewStruct(..) | EK::CallValue(..) | EK::CallIface(..) => self.producer(e),
            EK::Seq(ss, x) => {
                let mut out = Vec::new();
                for s in std::mem::take(ss) {
                    if !self.dead {
                        self.stmt(s, &mut out);
                    }
                }
                *ss = out;
                self.expr(x);
            }
        }
    }

    /// Hatalı yerdeki `taşı x`: x yine taşınmış sayılmaz, ama taşınmış olanın kullanımı söylenir.
    fn inner_moves(&mut self, e: &mut E) {
        if let EK::Seq(ss, x) = &mut e.kind {
            let mut out = Vec::new();
            for s in std::mem::take(ss) {
                if !self.dead {
                    self.stmt(s, &mut out);
                }
            }
            *ss = out;
            if let EK::Local(id) = x.kind {
                self.set(id, St::Gone(e.span));
            }
        }
    }
}

/// Argümanın parametreye geçişi.
#[derive(Clone, Copy, PartialEq)]
enum Give {
    Read,
    Inout,
    /// `taşı` parametresi ya da kurucunun alanı.
    Own,
}

/// Fonksiyondan ya da döngüden çıkamayan yalın argüman.
fn plain(e: &E) -> bool {
    match &e.kind {
        EK::Int(_) | EK::Float(_) | EK::Str(_) | EK::Bool(_) | EK::Nil | EK::Local(_) | EK::Global(_) | EK::FuncRef(_) => true,
        EK::Native(n, xs) => *n == Native::Tasi as u16 && xs.iter().all(plain),
        EK::Field(x, _) | EK::ToStr(x) | EK::Unary(_, x) => plain(x),
        EK::Bin(_, a, b) => plain(a) && plain(b),
        _ => false,
    }
}
