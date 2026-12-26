//! `aygıt<T>` (öneri 009, §7.3): aygıt belleğine kaynakta görünen her erişim donanımda tam bir erişimdir.
//!
//! Değer adresin kendisidir. Yolun ortası (`kart.kanal[2]`) yalnız adres hesabıdır; kayda varınca `KayitOku` ya da `KayitYaz` üretilir.
//! İkisi de saf sayılmayan yerleşiktir: hiçbir geçiş onları atlamaz, kopyalamaz, sırasını değiştirmez.

use crate::agac::*;
use crate::denetci::{Checker, wide_index};
use crate::hata::{Diagnostic, Span};
use crate::kutuphane::imzalar::Native;
use crate::tip::*;
use std::rc::Rc;

fn bad(msg: impl Into<String>, sp: Span) -> Diagnostic {
    Diagnostic::error("T121", msg, sp)
}

fn unknown(sp: Span) -> E {
    E { kind: EK::Nil, ty: Ty::Unknown, span: sp }
}

fn native(n: Native, args: Vec<E>, ty: Ty, span: Span) -> E {
    E { kind: EK::Native(n as u16, args), ty, span }
}

fn int(n: u64, span: Span) -> E {
    E { kind: EK::Int(n.min(i64::MAX as u64) as i64), ty: Ty::Int, span }
}

/// Aygıttan okunan kayıt mı?
pub(crate) fn is_register(e: &E) -> bool {
    matches!(e.kind, EK::Native(n, _) if n == Native::KayitOku as u16)
}

/// Yolun kaynaktaki yazımı (öneri için).
fn path_text(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Ident(n) => n.clone(),
        ExprKind::Int(n) => n.to_string(),
        ExprKind::Paren(x) => path_text(x),
        ExprKind::Field(x, n) => format!("{}.{}", path_text(x), n.text),
        ExprKind::Index(x, i) => format!("{}[{}]", path_text(x), path_text(i)),
        _ => "…".into(),
    }
}

impl Checker {
    /// `aygıt<T>` yazılan tip. `T`nin yerleşimi burada bilinmeyebilir (sonra tanımlanan yapı): kurarken ve erişirken denetlenir.
    pub(crate) fn device_type(&mut self, args: &[TypeExpr], sp: Span) -> Ty {
        let [t] = args else {
            self.err(Diagnostic::error("T001", "'aygıt' 1 tip parametresi alır", sp).note("örnek: aygıt<SeriKapı>"));
            return Ty::Unknown;
        };
        if let TypeExpr::Named(n) = t
            && self.is_type_param(&n.text)
        {
            self.err(
                bad(format!("'aygıt<{}>' tip parametresiyle yazılamaz", n.text), t.span())
                    .note("kayıtların yeri ve genişliği tanımda belli olmalı"),
            );
            return Ty::Unknown;
        }
        match self.resolve_type(t) {
            Ty::Unknown => Ty::Unknown,
            x @ Ty::Struct(_) => Ty::Device(Rc::new(x)),
            x @ Ty::Array(_, n) if n > 0 && n != crate::dilim::SLICE => Ty::Device(Rc::new(x)),
            x => {
                let n = self.tn(&x);
                self.err(
                    bad(format!("'aygıt<{n}>' olamaz"), t.span())
                        .note("aygıt, yerleşimli yapı ya da boyu yazılı dizidir; kayıt onun içindeki sayı ya da 'bitler'dir")
                        .suggest("tek kayıt için: yapı Sayaç yerleşim 4, içinde değer: doğal32"),
                );
                Ty::Unknown
            }
        }
    }

    /// Kayıtların en genişi (gereken hiza); hizasız kayıt varsa açıklaması.
    fn register_align(&self, t: &Ty) -> Result<u64, String> {
        match t {
            Ty::Array(x, _) => {
                let (a, step) = (self.register_align(x)?, self.byte_size(x));
                if step % a != 0 {
                    return Err(format!("{step} baytlık öğelerin dizisinde {a} baytlık kayıt hizasız kalıyor"));
                }
                Ok(a)
            }
            Ty::Struct(id) => {
                let (st, mut off, mut most) = (&self.structs[*id as usize], 0, 1);
                for (n, f) in &st.fields {
                    if field_named(n) {
                        let a = self.register_align(f)?;
                        if off % a != 0 {
                            return Err(format!("'{}.{n}' {off}. baytta başlıyor, {a} bayta hizalı değil", st.name));
                        }
                        most = most.max(a);
                    }
                    off += self.byte_size(f);
                }
                Ok(most)
            }
            t => Ok(self.byte_size(t)),
        }
    }

    /// `T` aygıt olarak kullanılabilir mi; gereken hiza.
    fn device_ready(&mut self, t: &Ty, sp: Span) -> Option<u64> {
        if !self.is_layout_ty(t) {
            let n = self.tn(t);
            self.err(
                bad(format!("'{n}' yapısının yerleşimi yazılmamış; aygıt olamaz"), sp)
                    .note("kayıtların baytlardaki yeri tanımda belli olmalı")
                    .suggest(format!("yapı {n} yerleşim 16")),
            );
            return None;
        }
        match self.register_align(t) {
            Ok(a) => Some(a),
            Err(why) => {
                let n = self.tn(t);
                self.err(
                    bad(format!("'{n}' aygıt olamaz: {why}"), sp).note("hizasız kayıt donanımda iki erişime bölünürdü").suggest(
                        "aygıtın kitabındaki yeri denetleyin; dar kayıtlara bölün ya da eksik ayrılmış alanı ekleyin (_: doğal16)",
                    ),
                );
                None
            }
        }
    }

    /// `aygıt<T>(adres)`.
    pub(crate) fn device_new(&mut self, t: &TypeExpr, args: &[Arg], sp: Span) -> E {
        self.need_claim("'aygıt<T>(…)'", sp);
        self.raw_memory = true;
        let mut a = self.check_args("aygıt", &["adres".to_string()], &[Ty::Num(Num::U64)], args, sp);
        let ty = self.device_type(std::slice::from_ref(t), t.span());
        let Ty::Device(x) = &ty else { return unknown(sp) };
        let Some(align) = self.device_ready(x, t.span()) else { return unknown(sp) };
        if !self.data_open(x, "aygıt", t.span()) || a.len() != 1 {
            return unknown(sp);
        }
        a.extend([int(self.byte_size(x), sp), int(align, sp)]);
        native(Native::AygitKur, a, ty, sp)
    }

    /// `addr`deki parça: kayıtsa okuması, değilse o parçanın aygıtı.
    fn device_part(&mut self, addr: E, t: Ty, big: bool, sp: Span) -> E {
        let whole = matches!(t, Ty::Struct(_) | Ty::Array(..));
        if !whole {
            return native(Native::KayitOku, vec![addr, int(big as u64, sp)], t, sp);
        }
        if big && self.device_base != Some(sp) {
            let n = self.tn(&t);
            self.err(
                bad(format!("büyük uçlu '{n}' parça olarak verilemez"), sp)
                    .note("çevirme bilgisi alanın tanımındadır; parçayı alan kod kayıtları ters okurdu")
                    .suggest("öğesine kadar yazın: a.alan[i]"),
            );
            return unknown(sp);
        }
        self.device_big = big;
        E { ty: Ty::Device(Rc::new(t)), span: sp, ..addr }
    }

    /// `a.alan`.
    pub(crate) fn device_field(&mut self, o: E, name: &Name, sp: Span) -> E {
        let Ty::Device(x) = &o.ty else { unreachable!("iç hata: aygıt değil") };
        let x = (**x).clone();
        let Ty::Struct(id) = x else {
            let n = self.tn(&o.ty);
            self.err(bad(format!("'{n}' alan taşımaz"), name.span).suggest("öğesini seçin: a[i]"));
            return unknown(sp);
        };
        if self.device_ready(&x, sp).is_none() {
            return unknown(sp);
        }
        let Some((i, t)) = self.field_of(&E { kind: EK::Nil, ty: x, span: o.span }, name) else { return unknown(sp) };
        let st = &self.structs[id as usize];
        let off = st.fields[..i as usize].iter().map(|(_, f)| self.byte_size(f)).sum();
        let big = st.layout.as_ref().is_some_and(|l| l.big[i as usize]);
        let ty = o.ty.clone();
        self.device_part(native(Native::AygitYer, vec![o, int(off, sp)], ty, sp), t, big, sp)
    }

    /// Dizin yazımının tabanı: `a.tampon[i]`de `a.tampon` büyük uçlu olabilir. Dönen: taban, öğeleri büyük uçlu mu?
    pub(crate) fn index_base(&mut self, obj: &Expr) -> (E, bool) {
        let outer = self.device_base.replace(obj.span);
        self.device_big = false;
        self.slice_ok = true;
        let o = self.expr(obj, None);
        self.device_base = outer;
        (o, std::mem::take(&mut self.device_big))
    }

    /// `a[i]`.
    pub(crate) fn device_item(&mut self, o: E, big: bool, idx: &Expr, sp: Span) -> E {
        let Ty::Device(x) = &o.ty else { unreachable!("iç hata: aygıt değil") };
        let arr = (**x).clone();
        let Ty::Array(t, n) = &arr else {
            let n = self.tn(&o.ty);
            self.err(Diagnostic::error("T033", format!("'{n}' indekslenemez"), sp).suggest("alanını seçin: a.alan"));
            return unknown(sp);
        };
        if matches!(idx.kind, ExprKind::Range(..)) {
            self.err(
                bad("aygıtın parçası alınmaz", sp)
                    .note("dilim olağan bellektir; okumalar atlanabilir ya da birleştirilebilirdi")
                    .suggest("kayıtları sırayla dolaşın: her i 0..n içinde … a[i]"),
            );
            return unknown(sp);
        }
        let inner = self.device_base.take();
        let i = self.expr(idx, None);
        self.device_base = inner;
        let view = E { kind: EK::Nil, ty: arr.clone(), span: o.span };
        let Some((kind, ity, _)) = self.index_types(&view, &i, sp, false) else { return unknown(sp) };
        let i = self.coerce(wide_index(i, kind), &ity, idx.span);
        let (step, ty) = (self.byte_size(t), o.ty.clone());
        let at = native(Native::AygitOge, vec![o, i, int(*n as u64, sp), int(step, sp)], ty, sp);
        self.device_part(at, (**t).clone(), big, sp)
    }

    /// Okuyup yazan atama (`a.k += 1`, `a.k.bit = doğru`).
    fn hidden_read(&mut self, reg: &Expr, how: String, sp: Span) {
        let r = path_text(reg);
        self.err(
            bad("bu atama aygıtı önce okur, sonra yazar", sp)
                .note("okunması aygıtı değiştiren ya da yalnız yazılabilen kayıtta bu gizli okuma sessiz hata olurdu; iki erişim ayrı yazılır")
                .suggest(format!("değişken d = {r}; {how}; {r} = d")),
        );
    }

    /// Atamanın hedefi aygıtta mı? Öyleyse atama burada biter. `at`: hedefin denetlenmiş yolu.
    pub(crate) fn device_assign(&mut self, at: E, target: &Expr, op: Option<BinOp>, value: &Expr, out: &mut Vec<S>) {
        let t = at.ty.clone();
        if t.is_unknown() {
            let _ = self.expr(value, None);
            return;
        }
        let v = self.expr(value, Some(&t));
        if !is_register(&at) {
            let n = self.tn(&t);
            self.err(
                bad(format!("'{n}' topluca yazılamaz"), target.span)
                    .note("kaç erişimle ve hangi sırayla yazılacağı görünmezdi")
                    .suggest("kayıtları tek tek yazın: a.alan = değer"),
            );
            return;
        }
        if let Some(op) = op {
            return self.hidden_read(target, format!("d {}= …", op.symbol()), target.span);
        }
        let v = self.coerce(v, &t, value.span);
        let EK::Native(_, mut args) = at.kind else { unreachable!("iç hata: kayıt değil") };
        args.insert(1, v);
        out.push(S::Expr(native(Native::KayitYaz, args, Ty::Nil, target.span)));
    }

    /// `a.k.bit = v`: `o` okunmuş kayıtsa hata verir.
    pub(crate) fn register_bit(&mut self, o: &E, reg: &Expr, bit: &Name, value: &Expr, sp: Span) -> bool {
        if !is_register(o) {
            return false;
        }
        let _ = self.expr(value, None);
        self.hidden_read(reg, format!("d.{} = …", bit.text), sp);
        true
    }

    /// `a.adres()`; başka yöntem yok.
    pub(crate) fn device_method(&mut self, o: E, name: &Name, args: &[Arg], sp: Span) -> E {
        if name.text == "adres" {
            self.check_args("adres", &[], &[], args, sp);
            return E { kind: EK::Recast(Box::new(o)), ty: Ty::Num(Num::U64), span: sp };
        }
        let n = self.tn(&o.ty);
        for a in args {
            let _ = self.expr(&a.value, None);
        }
        self.err(
            bad(format!("'{n}' değerinin '{}' yöntemi yok", name.text), name.span)
                .note("aygıtta yalnız adres() vardır; yapının yöntemi bütün kayıtları kaç erişimle okuyacağını göstermezdi")
                .suggest("kaydı okuyup onunla çalışın: değişken d = a.durum"),
        );
        unknown(sp)
    }
}
