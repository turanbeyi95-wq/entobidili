//! Öneri 005 D1: "değiştirilen kopya" uyarısı (U014).
//!
//! Bir yerden alınan bileşik kopya (`değişken x = h[k]`, döngü değişkeni) değiştiriliyor ama hiçbir yere
//! gitmiyorsa (döndürülmüyor, saklanmıyor, geri yazılmıyor, argüman olmuyor) yazar büyük olasılıkla
//! kaynağı değiştirdiğini sanıyordur (başvuru anlamı alışkanlığı). Bütüncede 231 sessiz farkın
//! 230'unu yakaladı, yanlış alarm %0,25 (öneri 005 §6 D1).

use std::collections::{HashMap, HashSet};

use crate::denetci::Checker;
use crate::hata::{Diagnostic, Span};
use crate::tip::*;
use crate::uretici::{is_composite, is_fresh, native_mutates, native_stores};

/// `from` sırasından başlayan fonksiyonlar için uyarılar.
pub fn check(ck: &Checker, from: usize) -> Vec<Diagnostic> {
    let (mut_params, esc_params) = param_uses(ck);
    let alias_ret = alias_returning(ck);
    let mut out = Vec::new();
    for f in ck.funcs.iter().skip(from).flatten() {
        let mut s = Scan {
            ck,
            mut_params: &mut_params,
            esc_params: &esc_params,
            alias_ret: &alias_ret,
            cands: HashMap::new(),
            fresh_locals: HashSet::new(),
            mutated: HashMap::new(),
            escaped: HashSet::new(),
            used: HashSet::new(),
            flows: Vec::new(),
        };
        s.block(&f.body);
        s.close_escapes();
        let mut ids: Vec<_> = s
            .cands
            .iter()
            .filter(|(id, c)| s.mutated.contains_key(id) && !s.escaped.contains(id) && !(c.plain && s.used.contains(id)))
            .collect();
        ids.sort_by_key(|(_, c)| c.span.start);
        for (id, c) in ids {
            let d = if c.loop_var {
                Diagnostic::warning("U014", "döngü değişkeni öğenin kopyasıdır; değiştirmek diziyi değiştirmez", c.span)
                    .label("öğeler buradan kopyalanıyor")
                    .note("kopya döngü içinde değiştiriliyor ama hiçbir yere yazılmıyor (öneri 005)")
                    .suggest("öğeleri yerinde değiştirmek için: her değiştir x d içinde ... son")
            } else {
                Diagnostic::warning("U014", "bu değişken bir kopyadır; değiştirmek kaynağı değiştirmez", c.span)
                    .label("kopya buradan alınıyor")
                    .note("kopya sonra değiştiriliyor ama hiçbir yere yazılmıyor, döndürülmüyor (öneri 005)")
                    .suggest("kaynağı değiştirmek için doğrudan yazın (h[k].alan = ...) ya da sonda geri yazın (h[k] = x); bilerek ayrı bir kopyaysa açıkça alın: x = h[k].kopya()")
            };
            let mut d = d.secondary(s.mutated[id], "kopya burada değişiyor");
            d.source = Some(f.source);
            out.push(d);
        }
    }
    out
}

struct Cand {
    span: Span,
    loop_var: bool,
    /// Kaptan değil, bir değişkenin tamamından alınmış (`değişken y = x`).
    plain: bool,
}

struct Scan<'a> {
    ck: &'a Checker,
    /// Fonksiyon → değiştirdiği parametreler (yöntemde 0 = `öz`).
    mut_params: &'a [Vec<bool>],
    /// Fonksiyon → sakladığı ya da döndürdüğü parametreler.
    esc_params: &'a [Vec<bool>],
    /// Bir yerden okunan değeri (kap öğesi, küresel, parametre) döndürebilen fonksiyonlar.
    alias_ret: &'a [bool],
    cands: HashMap<LocalId, Cand>,
    /// Taze çağrı sonucunu tutan ara yereller (`dene f()` indirgemesi).
    fresh_locals: HashSet<LocalId>,
    /// Aday → ilk değiştirildiği yer.
    mutated: HashMap<LocalId, Span>,
    escaped: HashSet<LocalId>,
    /// Bütün olarak okunanlar (argüman, işlenen): değişkenin çalışma kopyası böyle kullanılır.
    used: HashSet<LocalId>,
    /// Yerelden yerele kopya akışları (hedef, kaynak kökü): hedef kaçarsa kaynak da kaçmış sayılır.
    flows: Vec<(LocalId, LocalId)>,
}

/// Kopyası yerinde değişebilen değer: bileşikler ve alanı yazılabilen `bitler`.
fn copied(t: &Ty) -> bool {
    match t {
        Ty::Bits(..) => true,
        Ty::Optional(x) => copied(x),
        t => is_composite(t),
    }
}

/// `b.alan = v`nin yazdığı sayı `b`nin öteki bitlerini de okur; okunan yer (bkz. `bitler.rs`).
fn bit_write(id: LocalId, e: &E) -> Option<&E> {
    match &e.kind {
        EK::Local(l) if *l == id => Some(e),
        EK::Recast(x) | EK::Unwrap(x) | EK::Wrap(x) => bit_write(id, x),
        EK::Bin(IrBin::BitOr | IrBin::BitAnd, a, b) => bit_write(id, b).or_else(|| bit_write(id, a)),
        _ => None,
    }
}

fn root_local(e: &E) -> Option<LocalId> {
    match &e.kind {
        EK::Local(id) => Some(*id),
        EK::Field(x, _) | EK::Index(x, _, _) | EK::Unwrap(x) | EK::Upcast(x) | EK::Wrap(x) | EK::Seq(_, x) => root_local(x),
        _ => None,
    }
}

/// Her fonksiyonun hangi parametrelerini (yöntemde `öz` dahil) doğrudan ya da başka bir çağrı yoluyla
/// değiştirdiği ve hangilerini sakladığı/döndürdüğü (kaçırdığı); sabit noktaya kadar.
fn param_uses(ck: &Checker) -> (Vec<Vec<bool>>, Vec<Vec<bool>>) {
    let n = ck.funcs.len();
    let mut m: Vec<Vec<bool>> = ck.funcs.iter().map(|f| vec![false; f.as_ref().map_or(0, |f| f.num_params as usize)]).collect();
    let mut esc = m.clone();
    loop {
        let mut changed = false;
        for fid in 0..n {
            let Some(f) = &ck.funcs[fid] else { continue };
            let mut s = Scan {
                ck,
                mut_params: &m,
                esc_params: &esc,
                alias_ret: &[],
                cands: HashMap::new(),
                fresh_locals: HashSet::new(),
                mutated: HashMap::new(),
                escaped: HashSet::new(),
                used: HashSet::new(),
                flows: Vec::new(),
            };
            for p in 0..f.num_params {
                s.cands.insert(p, Cand { span: f.span, loop_var: false, plain: false });
            }
            s.block(&f.body);
            s.close_escapes();
            let new: Vec<bool> = (0..f.num_params).map(|p| s.mutated.contains_key(&p)).collect();
            let new_esc: Vec<bool> = (0..f.num_params).map(|p| s.escaped.contains(&p)).collect();
            if new != m[fid] || new_esc != esc[fid] {
                m[fid] = new;
                esc[fid] = new_esc;
                changed = true;
            }
        }
        if !changed {
            return (m, esc);
        }
    }
}

/// Dönüş değeri bir yerden okunmuş (taze olmayan) olabilen fonksiyonlar; sabit noktaya kadar.
fn alias_returning(ck: &Checker) -> Vec<bool> {
    let n = ck.funcs.len();
    let mut m = vec![false; n];
    loop {
        let mut changed = false;
        for fid in 0..n {
            if m[fid] || !copied(&ck.sigs[fid].ret) {
                continue;
            }
            let Some(f) = &ck.funcs[fid] else { continue };
            let mut rets = Vec::new();
            returns(&f.body, &mut rets);
            let origin = local_origins(f, &m);
            if rets.iter().any(|e| aliasing_in(e, &origin, &m)) {
                m[fid] = true;
                changed = true;
            }
        }
        if !changed {
            return m;
        }
    }
}

/// Değer bir yerden okunmuş olabilir mi (taze değil ya da takma ad döndüren fonksiyonun sonucu)?
fn aliasing(e: &E, alias_ret: &[bool]) -> bool {
    match &e.kind {
        EK::Call(fid, _) => alias_ret.get(*fid as usize).copied().unwrap_or(false),
        EK::Wrap(x) | EK::Unwrap(x) | EK::Upcast(x) | EK::Seq(_, x) => aliasing(x, alias_ret),
        EK::Coalesce(a, b) => aliasing(a, alias_ret) || aliasing(b, alias_ret),
        _ => copied(&e.ty) && !is_fresh(e),
    }
}

/// Yerellerin kökeni: `true` ise değer fonksiyon dışındaki bir yerden (parametre, küresel, kap öğesi,
/// takma ad döndüren çağrı) gelmiş olabilir; `false` ise fonksiyon içinde taze kurulmuştur.
fn local_origins(f: &IrFunc, alias_ret: &[bool]) -> HashMap<LocalId, bool> {
    let mut assigns: Vec<(LocalId, &E)> = Vec::new();
    let mut loose: Vec<LocalId> = Vec::new();
    collect_assigns(&f.body, &mut assigns, &mut loose);
    let mut o: HashMap<LocalId, bool> = HashMap::new();
    for p in 0..f.num_params {
        o.insert(p, true);
    }
    for c in &f.captures {
        o.insert(*c, true);
    }
    for l in loose {
        o.insert(l, true);
    }
    for (id, _) in &assigns {
        o.entry(*id).or_insert(false);
    }
    loop {
        let mut changed = false;
        for (id, e) in &assigns {
            if !o.get(id).copied().unwrap_or(false) && aliasing_in(e, &o, alias_ret) {
                o.insert(*id, true);
                changed = true;
            }
        }
        if !changed {
            return o;
        }
    }
}

/// Değeri başka ifadeden olduğu gibi geçiren ifadenin içindeki deyimler (`yakala`, değer veren `eğer`/`eşle`).
fn collect_seq<'a>(e: &'a E, out: &mut Vec<(LocalId, &'a E)>, loose: &mut Vec<LocalId>) {
    match &e.kind {
        EK::Seq(ss, x) => {
            collect_assigns(ss, out, loose);
            collect_seq(x, out, loose);
        }
        EK::Field(x, _) | EK::Index(x, _, _) | EK::Wrap(x) | EK::Unwrap(x) | EK::Upcast(x) => collect_seq(x, out, loose),
        EK::Coalesce(a, b) => {
            collect_seq(a, out, loose);
            collect_seq(b, out, loose);
        }
        _ => {}
    }
}

/// Atamalar (yerel ← ifade) ve kökeni izlenmeyen bağlamalar (döngü değişkeni).
fn collect_assigns<'a>(b: &'a [S], out: &mut Vec<(LocalId, &'a E)>, loose: &mut Vec<LocalId>) {
    for s in b {
        match s {
            S::Let(id, e) | S::SetLocal(id, e) => {
                out.push((*id, e));
                collect_seq(e, out, loose);
            }
            S::Return(Some(e)) => collect_seq(e, out, loose),
            S::If(brs, els) => {
                for (_, b) in brs {
                    collect_assigns(b, out, loose);
                }
                if let Some(b) = els {
                    collect_assigns(b, out, loose);
                }
            }
            S::While(_, b) | S::Loop(b, _) | S::Block(b) | S::ForRange { body: b, .. } | S::ForStr { body: b, .. } => {
                collect_assigns(b, out, loose)
            }
            S::ForArray { var, body, .. } => {
                loose.push(*var);
                collect_assigns(body, out, loose);
            }
            S::ForMap { key, value, body, .. } => {
                loose.push(*key);
                loose.extend(value.iter().copied());
                collect_assigns(body, out, loose);
            }
            S::Match { subject, arms, default, .. } => {
                for (pats, b) in arms {
                    for p in pats {
                        // Bağlanan alanın kökeni eşlenen değerinkidir.
                        if let IrPat::Variant(_, binds) = p {
                            out.extend(binds.iter().map(|(_, l)| (*l, subject)));
                        }
                    }
                    collect_assigns(b, out, loose);
                }
                if let Some(b) = default {
                    collect_assigns(b, out, loose);
                }
            }
            S::CallSplit { call, val, ok, err, .. } => {
                out.push((*val, call));
                collect_assigns(ok, out, loose);
                collect_assigns(err, out, loose);
            }
            _ => {}
        }
    }
}

/// `aliasing`in yerel kökenini bilen hâli (fonksiyon dönüşü analizi için).
fn aliasing_in(e: &E, origin: &HashMap<LocalId, bool>, alias_ret: &[bool]) -> bool {
    if !copied(&e.ty) {
        return false;
    }
    match &e.kind {
        EK::Local(id) => origin.get(id).copied().unwrap_or(true),
        EK::Field(x, _) | EK::Index(x, _, _) | EK::Wrap(x) | EK::Unwrap(x) | EK::Upcast(x) | EK::Seq(_, x) => {
            aliasing_in(x, origin, alias_ret)
        }
        EK::Coalesce(a, b) => aliasing_in(a, origin, alias_ret) || aliasing_in(b, origin, alias_ret),
        EK::Call(fid, _) => alias_ret.get(*fid as usize).copied().unwrap_or(false),
        // Öğe döndüren yerleşik: alıcısı tazeyse öğe de fonksiyonun kendi verisidir.
        EK::Native(_, args) if !is_fresh(e) => args.first().is_none_or(|a| aliasing_in(a, origin, alias_ret) || !copied(&a.ty)),
        _ => !is_fresh(e),
    }
}

fn returns<'a>(b: &'a [S], out: &mut Vec<&'a E>) {
    for s in b {
        match s {
            S::Return(Some(e)) => out.push(e),
            S::If(brs, els) => {
                for (_, b) in brs {
                    returns(b, out);
                }
                if let Some(b) = els {
                    returns(b, out);
                }
            }
            S::While(_, b) | S::Loop(b, _) | S::Block(b) => returns(b, out),
            S::ForRange { body, .. } | S::ForArray { body, .. } | S::ForMap { body, .. } | S::ForStr { body, .. } => returns(body, out),
            S::Match { arms, default, .. } => {
                for (_, b) in arms {
                    returns(b, out);
                }
                if let Some(b) = default {
                    returns(b, out);
                }
            }
            S::CallSplit { ok, err, .. } => {
                returns(ok, out);
                returns(err, out);
            }
            _ => {}
        }
    }
}

impl Scan<'_> {
    fn param_mutated(&self, fid: FuncId, i: usize) -> bool {
        self.mut_params.get(fid as usize).and_then(|v| v.get(i)).copied().unwrap_or(false)
    }

    fn iface_mutates(&self, iface: IfaceId, midx: u32) -> bool {
        let Some((name, _)) = self.ck.ifaces.get(iface as usize).and_then(|i| i.methods.get(midx as usize)) else { return true };
        let impls = self.ck.structs.iter().map(|s| (&s.ifaces, &s.methods)).chain(self.ck.enums.iter().map(|e| (&e.ifaces, &e.methods)));
        impls.filter(|(ifs, _)| ifs.contains(&iface)).flat_map(|(_, ms)| ms.iter()).any(|(n, fid)| n == name && self.param_mutated(*fid, 0))
    }

    fn mutate(&mut self, place: &E) {
        if let Some(id) = root_local(place)
            && self.cands.contains_key(&id)
        {
            self.mutated.entry(id).or_insert(place.span);
        }
    }

    /// Değerin bir kopyası başka bir yere gidiyor: kökü aday olan bileşik değer kaçmış sayılır.
    /// Kaçan yerelden geriye, onu besleyen yerellere kaçışı yayar.
    fn close_escapes(&mut self) {
        loop {
            let before = self.escaped.len();
            for (dst, src) in &self.flows {
                if self.escaped.contains(dst) {
                    self.escaped.insert(*src);
                }
            }
            if self.escaped.len() == before {
                return;
            }
        }
    }

    fn whole(&mut self, e: &E) {
        if let EK::Local(id) = e.kind {
            self.used.insert(id);
        }
    }

    fn escape(&mut self, e: &E) {
        if copied(&e.ty)
            && let Some(id) = root_local(e)
        {
            self.escaped.insert(id);
        }
    }

    /// Değer taze bir çağrı sonucunu tutan ara yerelden mi geliyor (`dene f()` → `Seq([CallSplit], Local(v))`)?
    fn via_fresh(&self, e: &E) -> bool {
        match &e.kind {
            EK::Local(l) => self.fresh_locals.contains(l),
            EK::Seq(ss, x) if matches!(x.kind, EK::Local(_)) => {
                let EK::Local(res) = x.kind else { unreachable!() };
                self.via_fresh(x) || self.seq_fresh(ss, res)
            }
            EK::Unwrap(x) | EK::Wrap(x) | EK::Upcast(x) | EK::Seq(_, x) => self.via_fresh(x),
            EK::Coalesce(a, b) => self.fresh(a) && self.fresh(b),
            _ => false,
        }
    }

    fn fresh(&self, e: &E) -> bool {
        self.via_fresh(e) || !aliasing(e, self.alias_ret)
    }

    /// `yakala`, değer veren `eğer` ya da `eşle`: sonuç yereline her kolda taze değer mi yazılıyor?
    fn seq_fresh(&self, ss: &[S], res: LocalId) -> bool {
        let mut a = Vec::new();
        collect_assigns(ss, &mut a, &mut Vec::new());
        let writes = |id: LocalId| a.iter().filter(move |(i, _)| *i == id).map(|(_, e)| *e);
        // `yakala`nın başarı kolu: `eşle tmp … Tamam(v) => res = v`; `tmp` çağrının sonucudur.
        let opened = |e: &E| match root_local(e) {
            Some(v) => writes(v).next().is_some_and(|m| match m.kind {
                EK::Local(tmp) => writes(tmp).next().is_some_and(|c| self.fresh(c)),
                _ => false,
            }),
            None => false,
        };
        writes(res).next().is_some() && writes(res).all(|e| self.fresh(e) || opened(e))
    }

    fn candidate(&mut self, id: LocalId, e: &E) {
        if copied(&e.ty) && !self.via_fresh(e) && aliasing(e, self.alias_ret) {
            if !self.ck.is_unique(&e.ty) {
                self.cands.insert(id, Cand { span: e.span, loop_var: false, plain: matches!(e.kind, EK::Local(_)) });
            }
        }
    }

    fn block(&mut self, b: &[S]) {
        for s in b {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &S) {
        match s {
            S::Let(id, e) | S::SetLocal(id, e) => {
                self.expr(e);
                if copied(&e.ty)
                    && !matches!(e.kind, EK::Local(_))
                    && let Some(place) = bit_write(*id, e)
                {
                    self.mutate(place);
                }
                if copied(&e.ty)
                    && let Some(r) = root_local(e)
                {
                    self.flows.push((*id, r));
                }
                self.candidate(*id, e);
            }
            S::SetGlobal(_, e) | S::Expr(e) => {
                self.expr(e);
                if matches!(s, S::SetGlobal(..)) {
                    self.escape(e);
                }
            }
            S::SetIndex(o, i, v, _) => {
                self.expr(o);
                self.expr(i);
                self.expr(v);
                self.escape(v);
                self.mutate(o);
            }
            S::SetField(o, _, v) => {
                self.expr(o);
                self.expr(v);
                self.escape(v);
                self.mutate(o);
            }
            S::If(brs, els) => {
                for (c, b) in brs {
                    self.expr(c);
                    self.block(b);
                }
                if let Some(b) = els {
                    self.block(b);
                }
            }
            S::While(c, b) => {
                self.expr(c);
                self.block(b);
            }
            S::Loop(b, _) | S::Block(b) => self.block(b),
            S::ForRange { lo, hi, body, .. } => {
                self.expr(lo);
                self.expr(hi);
                self.block(body);
            }
            S::ForArray { var, arr, body, .. } => {
                self.expr(arr);
                if let Ty::Array(t, _) = &arr.ty
                    && copied(t)
                {
                    self.cands.insert(*var, Cand { span: arr.span, loop_var: true, plain: false });
                }
                self.block(body);
            }
            S::ForMap { value, map, body, .. } => {
                self.expr(map);
                if let (Some(v), Ty::Map(_, t)) = (value, &map.ty)
                    && copied(t)
                {
                    self.cands.insert(*v, Cand { span: map.span, loop_var: true, plain: false });
                }
                self.block(body);
            }
            S::ForStr { s, body, .. } => {
                self.expr(s);
                self.block(body);
            }
            S::Break | S::Continue => {}
            S::Return(e) => {
                if let Some(e) = e {
                    self.expr(e);
                    self.escape(e);
                }
            }
            S::Match { subject, arms, default, .. } => {
                self.expr(subject);
                for (_, b) in arms {
                    self.block(b);
                }
                if let Some(b) = default {
                    self.block(b);
                }
            }
            S::CallSplit { call, val, ok, err, .. } => {
                self.expr(call);
                if !aliasing(call, self.alias_ret) {
                    self.fresh_locals.insert(*val);
                }
                self.block(ok);
                self.block(err);
            }
        }
    }

    fn exprs_escape(&mut self, es: &[E]) {
        for e in es {
            self.expr(e);
            self.escape(e);
        }
    }

    fn expr(&mut self, e: &E) {
        match &e.kind {
            EK::Int(_) | EK::Float(_) | EK::Str(_) | EK::Bool(_) | EK::Nil | EK::Local(_) | EK::Global(_) | EK::FuncRef(_) => {}
            EK::Unary(_, x)
            | EK::IntToFloat(x)
            | EK::Fit(x)
            | EK::Cut(x)
            | EK::FitBits(x, _)
            | EK::ToStr(x)
            | EK::Field(x, _)
            | EK::Tag(x)
            | EK::VariantField(x, ..)
            | EK::Upcast(x)
            | EK::Wrap(x)
            | EK::Unwrap(x) => self.expr(x),
            EK::Recast(x) => {
                self.expr(x);
                // `b.sayı()`: kopyanın bütün bitleri kullanılıyor.
                if matches!((&x.ty, &e.ty), (Ty::Bits(..), Ty::Num(_))) {
                    self.escape(x);
                }
            }
            EK::Bin(_, a, b) | EK::And(a, b) | EK::Or(a, b) | EK::Coalesce(a, b) | EK::Range(a, b, _) | EK::Index(a, b, _) => {
                self.expr(a);
                self.expr(b);
                if matches!(e.kind, EK::Bin(..)) {
                    self.whole(a);
                    self.whole(b);
                }
            }
            EK::Interp(xs) => {
                for x in xs {
                    self.expr(x);
                }
            }
            EK::Call(fid, args) => {
                // Değiştirilen parametreye giden argüman değişir (asıl tasarımda `değiştir`); saklanan ya da
                // döndürülen parametreye giden argüman kaçar; yalnız okunan parametre ikisini de yapmaz.
                // Aynı çağrı başka bir argümanı değiştiriyorsa okunan değer oraya yazılıyor olabilir
                // (`tablo.koy(değiştir vt, k, ü)`): kopya kaçmış sayılır.
                let written: Vec<bool> = (0..args.len()).map(|i| self.param_mutated(*fid, i)).collect();
                for (i, a) in args.iter().enumerate() {
                    self.expr(a);
                    if !written[i] && written.iter().any(|w| *w) {
                        self.escape(a);
                    }
                    if written[i] {
                        self.mutate(a);
                    } else {
                        self.whole(a);
                    }
                    if self.esc_params.get(*fid as usize).and_then(|v| v.get(i)).copied().unwrap_or(true) {
                        self.escape(a);
                    }
                }
            }
            EK::Native(id, args) => {
                for (i, a) in args.iter().enumerate() {
                    self.expr(a);
                    if i == 0 && native_mutates(*id) {
                        self.mutate(a);
                    } else if native_stores(*id, i) {
                        self.escape(a);
                    }
                }
            }
            EK::CallValue(f, args) => {
                self.expr(f);
                self.exprs_escape(args);
            }
            EK::CallIface(obj, iface, midx, args) => {
                // Uygulayan tiplerden birinin aynı adlı yöntemi `öz`'ü değiştiriyorsa değiştirici say.
                self.expr(obj);
                if self.iface_mutates(*iface, *midx) {
                    self.mutate(obj);
                }
                self.exprs_escape(args);
            }
            EK::Array(xs) | EK::NewStruct(_, xs) | EK::NewVariant(_, _, xs) | EK::Closure(_, xs) => self.exprs_escape(xs),
            EK::Map(ps) => {
                for (k, v) in ps {
                    self.expr(k);
                    self.escape(k);
                    self.expr(v);
                    self.escape(v);
                }
            }
            EK::OptChain(_, obj, acc) => {
                self.expr(obj);
                self.expr(acc);
            }
            EK::Seq(ss, x) => {
                self.block(ss);
                self.expr(x);
            }
        }
    }
}
