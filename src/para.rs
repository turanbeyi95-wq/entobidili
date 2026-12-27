//! Kesin para (öneri 036). `Ty::Money` değeri her yolda kuruş sayısıdır (`tam`); tip yalnız hangi işlemin yazılabildiğini belirler.
//! Yuvarlayan ve bölüştüren gövdeler Entobi ile yazılıdır: `standart/para.ent`.

use std::rc::Rc;

use crate::agac::*;
use crate::denetci::{Checker, op_is_compare};
use crate::hata::{Diagnostic, Span};
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

/// Kuruş sayısının yazımı, birimsiz: 1249.90
pub fn text(k: i64) -> String {
    let a = k.unsigned_abs();
    format!("{}{}.{:02}", if k < 0 { "-" } else { "" }, a / 100, a % 100)
}

/// Yazılan ondalık bir kuruş sayısı mı? `k / 100` doğru yuvarlanır; 2⁵³ kuruşa dek ayrı tutarların ondalığı da ayrıdır.
fn cents(x: f64) -> Option<i64> {
    let k = (x * 100.0).round();
    (k.abs() < (1u64 << 53) as f64 && k / 100.0 == x).then_some(k as i64)
}

/// `<TL>` mi? Birimlerle birleşmişse `None`.
pub(crate) fn is_tl(u: &UnitExpr) -> Option<bool> {
    let n = u.parts.iter().filter(|(n, _)| n.text == "TL").count();
    if n == 0 { Some(false) } else { (u.parts.len() == 1 && u.parts[0].1 == 1).then_some(true) }
}

fn swap(t: &Ty, from: &Ty, to: &Ty) -> Ty {
    match t {
        t if t == from => to.clone(),
        Ty::Array(x, n) => Ty::Array(Rc::new(swap(x, from, to)), *n),
        Ty::Optional(x) => Ty::optional(swap(x, from, to)),
        t => t.clone(),
    }
}

/// Kuruş sayısı; değer aynıdır.
fn strip(e: E) -> E {
    E { ty: swap(&e.ty, &Ty::Money, &Ty::Int), ..e }
}

fn tag(e: E) -> E {
    E { ty: swap(&e.ty, &Ty::Int, &Ty::Money), ..e }
}

fn number(t: &Ty) -> bool {
    t.is_integer() || *t == Ty::Float
}

impl Checker {
    pub(crate) fn nothing(sp: Span) -> E {
        Self::mk(EK::Nil, Ty::Unknown, sp)
    }

    /// `12.50<TL>`
    pub(crate) fn money(&mut self, x: &Expr, sp: Span) -> E {
        let k = match x.kind {
            ExprKind::Int(n) => n.checked_mul(100),
            ExprKind::Float(f) => match cents(f) {
                None if (f * 100.0).abs() < (1u64 << 53) as f64 => {
                    let d = Diagnostic::error("T136", "para kuruştan küçük parça taşımaz", sp);
                    self.err(d.suggest("kuruşa yuvarlanan hesap: 1<TL>.çarp(0.125)"));
                    return Self::nothing(sp);
                }
                k => k,
            },
            _ => None,
        };
        let Some(k) = k else {
            let d = Diagnostic::error("T136", "para sabiti çok büyük", sp);
            self.err(d.note("90 trilyon liradan büyük tutar kuruşsuz yazılır; en çok 92233720368547758 lira"));
            return Self::nothing(sp);
        };
        Self::mk(EK::Int(k), Ty::Money, sp)
    }

    /// `TL`nin para olmadığı yerler: `ondalık<TL>`, `5<TL/kg>`.
    pub(crate) fn no_money_unit(&mut self, sp: Span) {
        let d = Diagnostic::error("T133", "'TL' ölçü birimi değildir", sp).note("para kesindir, ayrı tiptir; öteki birimlerle birleşmez");
        self.err(d.suggest("tip olarak 'para', değer olarak 12.50<TL> yazın"));
    }

    /// Para beklenen yerde sayı ya da tersi.
    pub(crate) fn money_advice(&self, from: &Ty, to: &Ty, d: Diagnostic) -> Diagnostic {
        match (from, to) {
            (t, Ty::Money) if t.is_integer() => d.suggest("sabite birimini yazın: 5<TL>; değişkende n * 1<TL>"),
            (Ty::Float, Ty::Money) => d.suggest("sabite birimini yazın: 12.50<TL>; değişkende 1<TL>.çarp(x), en yakın kuruşa yuvarlanır"),
            (Ty::Str, Ty::Money) => d.suggest("metinden çevirin: m.para() (hata döndürebilir)"),
            (Ty::Money, t) if t.is_integer() => d.suggest("kuruş sayısı: x.kuruş()"),
            (Ty::Money, Ty::Float) => d.suggest("lira sayısı: x / 1<TL>"),
            _ => d,
        }
    }

    /// En az bir işleneni para olan işlem; ötekisi sayı ya da para değilse geri verir.
    pub(crate) fn money_binary(&mut self, op: BinOp, l: E, r: E, sp: Span) -> Result<E, (E, E)> {
        use BinOp::*;
        let ok = |t: &Ty| *t == Ty::Money || number(t);
        if !ok(&l.ty) || !ok(&r.ty) || !matches!(op, Add | Sub | Mul | Div | Mod | Lt | Le | Gt | Ge | Eq | Ne) {
            return Err((l, r));
        }
        let both = l.ty == Ty::Money && r.ty == Ty::Money;
        match op {
            Div if both => {
                let f = |e: E| E { span: e.span, kind: EK::IntToFloat(Box::new(strip(e))), ty: Ty::Float };
                return Ok(Self::mk(EK::Bin(IrBin::DivFloat, Box::new(f(l)), Box::new(f(r))), Ty::Float, sp));
            }
            Mul if !both && (l.ty.is_integer() || r.ty.is_integer()) => {
                let (ls, rs) = (l.span, r.span);
                let (l, r) = (self.coerce(strip(l), &Ty::Int, ls), self.coerce(strip(r), &Ty::Int, rs));
                return Ok(tag(Self::mk(EK::Bin(IrBin::MulInt, Box::new(l), Box::new(r)), Ty::Int, sp)));
            }
            Mul | Div => {}
            _ if both => {
                let e = self.binary_typed(op, strip(l), strip(r), sp);
                let e = self.settle(e, None);
                return Ok(if op_is_compare(op) { e } else { tag(e) });
            }
            _ => {}
        }
        let (a, b) = (self.tn(&l.ty), self.tn(&r.ty));
        let new = |what: String| Diagnostic::error("T135", what, sp);
        let d = match op {
            Mul if both => new("para ile para çarpılmaz".into()).suggest("oran ise önce bölün: x / 1<TL>"),
            Mul => {
                new("para ile ondalık çarpımı kuruşa tam gelmeyebilir".into()).suggest("yuvarlamayı yazın: x.çarp(oran), en yakın kuruş")
            }
            Div if l.ty == Ty::Money => new("paranın bölümü kuruşa tam gelmeyebilir".into())
                .suggest("en yakın kuruş: x.böl(3); kuruş yitirmeden parçalara: x.paylaştır(3)"),
            Div => new(format!("'{a}' paraya bölünmez")).note("para / para bir orandır (ondalık)"),
            _ => {
                let d = new(format!("'{}' iki yanında da para ister: '{a}' ve '{b}'", op.symbol()));
                let other = if l.ty == Ty::Money { &r.ty } else { &l.ty };
                self.money_advice(other, &Ty::Money, d)
            }
        };
        self.err(d);
        Ok(Self::mk(EK::Nil, if op_is_compare(op) { Ty::Bool } else { Ty::Unknown }, sp))
    }

    pub(crate) fn money_neg(e: E, sp: Span) -> E {
        // `-5<TL>` sabittir.
        if let EK::Int(k) = e.kind
            && let Some(k) = k.checked_neg()
        {
            return Self::mk(EK::Int(k), Ty::Money, sp);
        }
        tag(Self::mk(EK::Unary(IrUn::NegInt, Box::new(strip(e))), Ty::Int, sp))
    }

    /// Paranın ya da para dizisinin yöntemi; olağan yolda kalan için değeri geri verir.
    pub(crate) fn money_method(&mut self, o: E, mname: &Name, args: &[Arg], sp: Span) -> Result<E, E> {
        let m = mname.text.as_str();
        if let Ty::Array(x, _) = &o.ty {
            if **x != Ty::Money {
                return Err(o);
            }
            if m == "ortalama" {
                let d = Diagnostic::error("T067", "para dizisinin 'ortalama' yöntemi yok", mname.span);
                self.err(d.note("ortalama kuruşa tam gelmeyebilir").suggest("yuvarlamayı yazın: d.toplam().böl(d.uzunluk())"));
                return Ok(Self::nothing(sp));
            }
            // `sırala(f)` öğeyi geri çağrıya verir: olağan yol.
            if !(matches!(m, "toplam" | "enBüyük" | "enKüçük") || m == "sırala" && args.is_empty()) {
                return Err(o);
            }
            return Ok(tag(self.method_call_on(strip(o), mname, args, sp)));
        }
        let none = |c: &mut Checker| {
            c.check_args(m, &[], &[], args, sp);
        };
        match m {
            "metin" | "kopya" => Err(o),
            "kuruş" => {
                none(self);
                Ok(E { span: sp, ..strip(o) })
            }
            "mutlak" => Ok(tag(self.method_call_on(strip(o), mname, args, sp))),
            "yerelBiçim" => {
                none(self);
                Ok(self.prelude_call("_paraYerel", vec![o], sp))
            }
            "çarp" | "böl" | "paylaştır" => Ok(self.money_rate(o, m, args, sp)),
            _ => {
                let d = Diagnostic::error("T067", format!("'para' tipinin '{m}' yöntemi yok"), mname.span);
                let d = match m {
                    "tam" => d.suggest("kuruş sayısı: x.kuruş()"),
                    "ondalık" => d.suggest("lira sayısı: x / 1<TL>"),
                    "yuvarla" => d.note("para hep kuruşa tamdır").suggest("yuvarlama çarpmada ve bölmede olur: x.çarp(0.2), x.böl(3)"),
                    _ => d.note("yöntemleri: çarp(oran), böl(sayı), paylaştır(n), kuruş(), mutlak(), metin(), yerelBiçim()"),
                };
                self.err(d);
                Ok(Self::nothing(sp))
            }
        }
    }

    fn money_rate(&mut self, o: E, m: &str, args: &[Arg], sp: Span) -> E {
        let [Arg { value, name: None, .. }] = args else {
            self.check_args(m, &[], &[if m == "paylaştır" { Ty::Int } else { Ty::Float }], args, sp);
            return Self::nothing(sp);
        };
        let a = self.expr(value, None);
        let at = value.span;
        if a.ty.is_unknown() {
            return Self::nothing(sp);
        }
        if a.ty.is_integer() {
            // `x.çarp(20 / 100)`: tam bölme oranı sıfırlar.
            if m != "paylaştır" {
                self.warn_int_division(&a);
            }
            let a = self.coerce(a, &Ty::Int, at);
            return match m {
                "çarp" => tag(Self::mk(EK::Bin(IrBin::MulInt, Box::new(strip(o)), Box::new(a)), Ty::Int, sp)),
                "böl" => self.prelude_call("_paraBölTam", vec![o, a], sp),
                _ => self.prelude_call("_paraPaylaştır", vec![o, a], sp),
            };
        }
        if m == "paylaştır" {
            // Paylar para da olabilir: kargo bedelini satır tutarlarına göre dağıtmak.
            let a = if a.ty == Ty::array(Ty::Money) { strip(a) } else { self.coerce(a, &Ty::array(Ty::Int), at) };
            return self.prelude_call("_paraPaylaştırPay", vec![o, a], sp);
        }
        if a.ty == Ty::Money {
            let d = Diagnostic::error("T135", format!("'{m}' oran ister, 'para' bulundu"), at);
            self.err(d.note("para / para bir orandır (ondalık)"));
            return Self::nothing(sp);
        }
        let a = self.coerce(a, &Ty::Float, at);
        self.prelude_call(if m == "çarp" { "_paraÇarp" } else { "_paraBöl" }, vec![o, a], sp)
    }

    /// `enBüyük(a, b)`
    pub(crate) fn money_extreme(&mut self, fname: &str, a: E, b: E, sp: Span) -> E {
        if a.ty != b.ty {
            if !a.ty.is_unknown() && !b.ty.is_unknown() {
                let (ta, tb) = (self.tn(&a.ty), self.tn(&b.ty));
                self.err(Diagnostic::error("T135", format!("'{fname}' iki para ister: '{ta}' ve '{tb}'"), sp));
            }
            return Self::nothing(sp);
        }
        let n = if fname == "enBüyük" { Native::EnBuyukTam } else { Native::EnKucukTam };
        tag(Self::mk(EK::Native(n as u16, vec![strip(a), strip(b)]), Ty::Int, sp))
    }
}
