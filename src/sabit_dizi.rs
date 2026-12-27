//! Boyu tipte yazılı dizi (öneri 009, 5.4): `dizi<T, N>` ve dolu dizi yazımı `[değer; n]`.
//!
//! Değer her yolda olağan dizidir (`Ty::Array(T, N)`, N = 0: boy tipte yok); boy yalnız denetçide yaşar. Boyu değiştiren
//! her yol (yöntem, `+`, `değiştir dizi<T>`) tiple kapalı olduğu için çalışırken denetlenmez.

use crate::agac::*;
use crate::denetci::{Checker, ModuleId};
use crate::hata::{Diagnostic, Span};
use crate::tip::{E, EK, Ty};

/// En büyük `N`: dizinin sırası her tam sayı tipinde rahat hesaplansın.
const MAX_LEN: i64 = 1 << 30;

/// Boyu değiştirmeyen yöntemler; ötekiler `d.dizi()` ile.
pub const FIXED_METHODS: &[&str] = &["metin", "uzunluk", "içerir", "bul", "kopya", "dizi"];

fn bad(msg: impl Into<String>, sp: Span) -> Diagnostic {
    Diagnostic::error("T116", msg.into(), sp)
}

impl Checker {
    /// `dizi<T, N>` yazımı.
    pub(crate) fn fixed_type(&mut self, elem: &TypeExpr, len: &TypeExpr) -> Ty {
        let t = self.resolve_type(elem);
        let n = self.type_len(len);
        if t.is_unknown() {
            return Ty::Unknown;
        }
        self.need(&t, crate::kisit::Need::Layout, "boyu yazılı dizi", elem.span());
        if !self.is_layout_ty(&t) {
            let tn = self.tn(&t);
            self.err(
                bad(format!("boyu yazılı dizinin öğesi '{tn}' olamaz"), elem.span())
                    .note("öğe baytlara yazılabilen bir tiptir: tam sayılar, 'bitler', yerleşimli yapı ya da boyu yazılı başka bir dizi")
                    .suggest(match t {
                        Ty::Struct(_) => format!("yapının yerleşimini yazın (yapı {tn} yerleşim 16) ya da dizi<{tn}> kullanın"),
                        _ => format!("dizi<{tn}> kullanın"),
                    }),
            );
            return Ty::Unknown;
        }
        n.map_or(Ty::Unknown, |n| Ty::fixed(t, n))
    }

    fn type_len(&mut self, len: &TypeExpr) -> Option<u32> {
        let v = match len {
            TypeExpr::Len(n, _) => Some(*n),
            TypeExpr::Named(n) => self.const_len(n)?,
            _ => None,
        };
        let sp = len.span();
        let Some(v) = v else {
            self.err(
                bad("dizinin boyu derlemede belli değil", sp)
                    .note("boy yazılı bir sayı ya da değeri yazılı sayılardan hesaplanan bir 'sabit'tir")
                    .suggest("sabit N = 16 ve dizi<bayt, N>; boy çalışırken belli oluyorsa dizi<bayt>"),
            );
            return None;
        };
        self.checked_len(v, sp)
    }

    fn checked_len(&mut self, v: i64, sp: Span) -> Option<u32> {
        if (1..=MAX_LEN).contains(&v) {
            return Some(v as u32);
        }
        self.err(bad(format!("dizinin boyu {v} olamaz"), sp).label(format!("1 ile {MAX_LEN} arası olmalı")));
        None
    }

    /// Adı yazılı sabitin değeri; `None`: tanı verildi, `Some(None)`: ad sabit değil ya da değeri belli değil.
    fn const_len(&mut self, n: &Name) -> Option<Option<i64>> {
        self.probe_names(&n.text, n.span, None);
        if n.text.contains('.') {
            let Some((m, rest)) = self.split_qualified(&n.text) else { return Some(None) };
            if !self.visible(m, &Name { text: rest.clone(), span: n.span }) {
                return None;
            }
            return Some(self.const_named(m, &rest, 0));
        }
        if let Some(v) = self.local_const(&n.text) {
            return Some(v);
        }
        let m = self.cur();
        if !self.const_asts.contains_key(&(m, n.text.clone())) && !self.knows(&n.text) {
            self.err(Diagnostic::error("A001", format!("'{}' tanımlı değil", n.text), n.span).note("burada dizinin boyu yazılır"));
            return None;
        }
        self.mark_place(&n.text, n.span, m);
        Some(self.const_named(m, &n.text, 0))
    }

    fn const_named(&self, m: ModuleId, name: &str, depth: u32) -> Option<i64> {
        self.const_asts.get(&(m, name.to_string()))?.as_ref().and_then(|e| self.const_ast(m, e, depth))
    }

    /// Tipler sabitlerden önce çözülür: değer söz dizimi ağacından hesaplanır.
    fn const_ast(&self, m: ModuleId, e: &Expr, depth: u32) -> Option<i64> {
        if depth > 64 {
            return None;
        }
        let at = |e: &Expr| self.const_ast(m, e, depth + 1);
        match &e.kind {
            ExprKind::Int(n) => Some(*n),
            ExprKind::Char(c) => Some(*c as i64),
            ExprKind::Paren(x) => at(x),
            ExprKind::Unary(UnOp::Neg, x) => at(x)?.checked_neg(),
            ExprKind::Ident(n) => self.const_named(m, n, depth + 1),
            ExprKind::Field(o, n) => {
                let ExprKind::Ident(a) = &o.kind else { return None };
                self.const_named(self.import_of(m, a)?, &n.text, depth + 1)
            }
            ExprKind::Binary(op, a, b) => {
                let (a, b) = (at(a)?, at(b)?);
                match op {
                    BinOp::Add => a.checked_add(b),
                    BinOp::Sub => a.checked_sub(b),
                    BinOp::Mul => a.checked_mul(b),
                    BinOp::Div if a >= 0 && b > 0 => Some(a / b),
                    BinOp::Shl if a >= 0 && (0..63).contains(&b) => a.checked_mul(1 << b),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Dizi yazımının öğe sayısı tipteki boya uymuyorsa tanı verir.
    pub(crate) fn literal_len_ok(&mut self, given: usize, want: u32, sp: Span) -> bool {
        if want == 0 || given == want as usize {
            return true;
        }
        self.err(
            bad(format!("dizi {want} öğe ister, {given} yazıldı"), sp)
                .note("'dizi<T, N>' tipinde N öğe sayısıdır")
                .suggest(format!("hepsi aynıysa: [0; {want}]")),
        );
        false
    }

    /// Boyu yazılı dizide sıra derlemede belliyse sınırı da bellidir.
    pub(crate) fn check_fixed_index(&mut self, n: u32, i: &E) {
        if let Some(k) = self.const_of(i).filter(|k| n > 0 && !(-(n as i64)..n as i64).contains(k)) {
            self.err(bad(format!("{k} sırası dizinin dışında"), i.span).label(format!("dizi {n} öğeli: 0 ile {} arası", n - 1)));
        }
    }

    /// `d.dizi()` ve boyu yazılı dizide bulunmayan yöntemler; ötekiler olağan dizi yolundan geçer (`Err`).
    pub(crate) fn fixed_method(&mut self, o: E, name: &Name, args: &[Arg], sp: Span) -> Result<E, E> {
        let Ty::Array(t, n) = &o.ty else { return Err(o) };
        let (t, n) = ((**t).clone(), *n);
        if n == 0 {
            return Err(o);
        }
        if name.text == "dizi" {
            self.check_args("dizi", &[], &[], args, sp);
            return Ok(E { kind: EK::Native(crate::kutuphane::imzalar::Native::DiziKopya as u16, vec![o]), ty: Ty::array(t), span: sp });
        }
        if FIXED_METHODS.contains(&name.text.as_str())
            || !crate::kutuphane::imzalar::method_names(&Ty::array(t)).contains(&name.text.as_str())
        {
            return Err(o);
        }
        let tn = self.tn(&o.ty);
        self.err(
            Diagnostic::error("T067", format!("'{tn}' tipinin '{}' yöntemi yok", name.text), name.span)
                .note("boyu tipte yazılı dizinin öğe sayısı değişmez")
                .suggest(format!("d.dizi().{}(...) öğeleri olağan diziye kopyalar; boyu değişecekse değişkeni dizi<T> yapın", name.text)),
        );
        for a in args {
            let _ = self.expr(&a.value, None);
        }
        Ok(E { kind: EK::Nil, ty: Ty::Unknown, span: sp })
    }

    /// `[değer; n]`: `değer`in `n` kopyası. Beklenen tip `dizi<T, N>` ise n = N olmalıdır.
    pub(crate) fn filled_array(&mut self, value: &Expr, count: &Expr, expect: Option<&Ty>, sp: Span) -> E {
        let (elem, want) = match expect {
            Some(Ty::Array(t, n)) => (Some((**t).clone()), *n),
            _ => (None, 0),
        };
        let v = self.expr(value, elem.as_ref());
        let v = match &elem {
            Some(t) => self.coerce(v, t, value.span),
            None => v,
        };
        let c = self.expr(count, Some(&Ty::Int));
        let c = self.coerce(c, &Ty::Int, count.span);
        let nil = E { kind: EK::Nil, ty: Ty::Unknown, span: sp };
        let known = self.const_of(&c);
        if want > 0 {
            match known {
                Some(k) if k == want as i64 => {}
                Some(k) => {
                    self.err(bad(format!("dizi {want} öğe ister, {k} yazıldı"), count.span).note("'dizi<T, N>' tipinde N öğe sayısıdır"));
                    return nil;
                }
                None if c.ty.is_unknown() => return nil,
                None => {
                    self.err(
                        bad("dizinin boyu derlemede belli değil", count.span)
                            .label(format!("{want} bekleniyordu"))
                            .suggest("sayıyı ya da tipteki sabiti yazın"),
                    );
                    return nil;
                }
            }
        } else if known.is_some_and(|k| k < 0) {
            self.err(bad("dizinin boyu eksi olamaz", count.span));
            return nil;
        }
        if v.ty.is_unknown() || c.ty.is_unknown() {
            return nil;
        }
        let t = elem.unwrap_or_else(|| v.ty.clone());
        let ty = if want > 0 { Ty::fixed(t.clone(), want) } else { Ty::array(t.clone()) };
        match self.prelude_generic("_doldur", vec![t], sp) {
            Some(f) => E { kind: EK::Call(f, vec![v, c]), ty, span: sp },
            None => nil,
        }
    }
}
