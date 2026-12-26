//! `bitler Ad: taban` (öneri 009, 5.3): bir sayının içindeki alanlar.
//!
//! Değer her yolda taban sayının kendisidir. Alan okuma ve yazma burada kaydırma ve maskeye çevrilir; sanal makine ve yerel
//! derleme aynı ara kodu alır, bit alanını ayrıca bilmez. Kuralın modeli: `sinav/deney/yerlesim_modeli.py`.
//! Yazmada yer iki kez geçer (öteki bitler okunur, sonuç yazılır): indisler önce yerele alınır, değer yer okunmadan hesaplanır.

use crate::agac::{BinOp, Expr, Name, StructDecl, TypeExpr};
use crate::denetci::{Checker, place_setter};
use crate::erisim::place_path;
use crate::hata::{Diagnostic, Span};
use crate::tip::*;
use crate::uretici::pure_expr;

/// Derleyicinin verdiği adlar: `bitler` tipinde bu adda yöntem tanımlanamaz.
const RESERVED: &[&str] = &["yeni", "sayı", "sayıdan", "boy", "baytlar", "baytlardan"];

fn mk(kind: EK, ty: Ty, span: Span) -> E {
    E { kind, ty, span }
}

fn int(n: u64, sp: Span) -> E {
    mk(EK::Int(n as i64), Ty::Int, sp)
}

fn recast(e: E, t: Ty) -> E {
    let sp = e.span;
    mk(EK::Recast(Box::new(e)), t, sp)
}

fn bin(op: IrBin, a: E, b: E) -> E {
    let sp = a.span;
    if let (EK::Int(x), EK::Int(y)) = (&a.kind, &b.kind) {
        match op {
            IrBin::BitOr => return int((x | y) as u64, sp),
            IrBin::Shl | IrBin::ShlW => return int((*x as u64) << y, sp),
            _ => {}
        }
    }
    mk(EK::Bin(op, Box::new(a), Box::new(b)), Ty::Int, sp)
}

/// Bit alanının okunuşu mu (`g.bayraklar.tür`)? Yer değildir, `değiştir` ile verilemez.
pub fn is_bit_read(e: &E) -> bool {
    matches!(&e.kind, EK::Recast(x) if x.ty == Ty::Int && !matches!(e.ty, Ty::Bits(..)))
}

impl BitsInfo {
    fn part(&self, field: u32) -> &BitPart {
        self.parts.iter().find(|p| p.field == Some(field)).expect("iç hata: bit alanı")
    }

    fn bits(&self) -> u32 {
        self.base.bits()
    }
}

fn read(b: &BitsInfo, p: &BitPart, o: E) -> E {
    let sp = o.span;
    let mut e = recast(o, Ty::Int);
    if p.off > 0 {
        e = bin(IrBin::Shr, e, int(p.off as u64, sp));
    }
    // `Shr` işareti doldurur: 64 bitlik tabanda en üstteki alan da maskelenir.
    if p.off + p.width < b.bits() || b.bits() == 64 && p.off > 0 {
        e = bin(IrBin::BitAnd, e, int(p.mask(), sp));
    }
    recast(e, p.ty.clone())
}

fn shifted(p: &BitPart, v: E) -> E {
    let sp = v.span;
    match p.off {
        0 => v,
        n => bin(if n + p.width == 64 { IrBin::ShlW } else { IrBin::Shl }, v, int(n as u64, sp)),
    }
}

impl Checker {
    /// Adın gösterdiği tip: yapı ya da `bitler`.
    pub(crate) fn struct_ty(&self, id: StructId) -> Ty {
        match &self.structs[id as usize].bits {
            Some(b) => Ty::Bits(id, b.base),
            None => Ty::Struct(id),
        }
    }

    pub(crate) fn bits_info(&mut self, base: &Name) -> BitsInfo {
        let of = |base, bad| BitsInfo { base, bad, parts: Vec::new() };
        match Num::parse(&base.text) {
            Some(n) if !n.signed() => of(n, false),
            // Ayrıştırıcı tanıyı verdi.
            _ if base.text.is_empty() => of(Num::U64, true),
            _ => {
                let d = Diagnostic::error("T115", format!("'{}' 'bitler' tabanı olamaz", base.text), base.span)
                    .note("taban, bitlerin durduğu işaretsiz sayıdır")
                    .suggest("bayt, doğal16, doğal32 ya da doğal64 yazın");
                self.err(d);
                of(Num::U64, true)
            }
        }
    }

    /// Alanların bit aralıkları; toplam tabana eşit değilse tanı bütün aralıkları listeler.
    pub(crate) fn declare_bits(&mut self, id: StructId, d: &StructDecl) {
        let BitsInfo { base, bad, .. } = self.structs[id as usize].bits.clone().unwrap();
        let nerr = self.errors.len();
        let (mut parts, mut off): (Vec<BitPart>, u32) = (Vec::new(), 0);
        let (mut fields, mut fpub) = (Vec::new(), Vec::new());
        for f in &d.fields {
            let (width, ty) = match &f.ty {
                TypeExpr::Bits(n, sp) => {
                    if !(1..=64).contains(n) {
                        self.err(Diagnostic::error("T115", format!("alan {n} bit olamaz"), *sp).label("1 ile 64 arası olmalı"));
                        continue;
                    }
                    let t = [Num::U8, Num::U16, Num::U32, Num::U64].into_iter().find(|t| t.bits() >= *n as u32).unwrap();
                    (*n as u32, Ty::Num(t))
                }
                _ => (1, Ty::Bool),
            };
            let named = f.name.text != "_";
            if named && fields.iter().any(|(n, _)| *n == f.name.text) {
                self.err(Diagnostic::error("A002", format!("'{}' alanı iki kez tanımlanmış", f.name.text), f.name.span));
                continue;
            }
            if let (false, Some(x)) = (named, &f.default) {
                self.err(
                    Diagnostic::error("T115", "ayrılmış alana varsayılan verilemez", x.span)
                        .note("'_' yeni değerde 0'dır, adı olmadığı için yazılamaz")
                        .suggest("alana ad verin: hep1: 1 bit = 1"),
                );
            }
            parts.push(BitPart { name: f.name.text.clone(), off, width, ty: ty.clone(), field: named.then_some(fields.len() as u32) });
            off += width;
            if named {
                fields.push((f.name.text.clone(), ty));
                fpub.push(f.public);
            }
        }
        if self.errors.len() == nerr {
            if fields.is_empty() {
                self.err(Diagnostic::error("T115", format!("'{}' en az bir adlı alan ister", d.name.text), d.name.span));
            } else if off != base.bits() && !bad {
                let at = |p: &BitPart| match p.width {
                    1 => format!("{}: {}", p.name, p.off),
                    w => format!("{}: {}–{}", p.name, p.off, p.off + w - 1),
                };
                let list: Vec<String> = parts.iter().map(at).collect();
                let (b, n) = (base.bits(), base.name());
                let hint = if off < b {
                    format!("eksik alanı ya da ayrılmış bitleri ekleyin: _: {} bit", b - off)
                } else {
                    format!("{} bit fazla: bir alan geniş yazılmış ya da taban dar", off - b)
                };
                self.err(
                    Diagnostic::error("T115", format!("'{}' alanları {off} bit tutuyor, '{n}' {b} bittir", d.name.text), d.name.span)
                        .note(format!("bitler: {}", list.join(", ")))
                        .note("alanlar düşük bitten yükseğe yazılır; işlemci kitapları tabloyu çoğu kez yüksek bitten çizer")
                        .suggest(hint),
                );
            }
        }
        for m in d.methods.iter().filter(|m| RESERVED.contains(&m.name.text.as_str())) {
            self.err(
                Diagnostic::error("A002", format!("'{}' her 'bitler' tipinde hazır gelir; yeniden tanımlanamaz", m.name.text), m.name.span)
                    .suggest("yönteme başka bir ad verin"),
            );
        }
        let st = &mut self.structs[id as usize];
        (st.fields, st.field_public) = (fields, fpub);
        st.bits = Some(BitsInfo { base, bad, parts });
    }

    pub(crate) fn bit_read(&self, o: E, field: u32) -> E {
        let Ty::Bits(id, _) = o.ty else { unreachable!("iç hata: bitler olmayan değer") };
        let b = self.structs[id as usize].bits.as_ref().unwrap();
        read(b, b.part(field), o)
    }

    /// Alan değeri, alanın genişliğinde (`tam` olarak).
    fn bit_value(&mut self, p: &BitPart, v: E) -> E {
        let sp = v.span;
        match v.kind {
            EK::Bool(b) => return int(b as u64, sp),
            EK::Int(n) if n as u64 <= p.mask() => return int(n as u64, sp),
            EK::Int(n) => {
                self.err(
                    Diagnostic::error("T112", format!("{}, {} bitlik '{}' alanına sığmıyor", n as u64, p.width, p.name), sp)
                        .label(format!("0 ile {} arası olmalı", p.mask())),
                );
                return int(0, sp);
            }
            _ => {}
        }
        // `Fit` alanın okunduğu tipe koyar; genişlik denetimi onu kapsar, değer bir kez denetlenir.
        let v = match v.kind {
            EK::Fit(x) if int_range(&v.ty).is_some_and(|r| r.1 > p.mask() as i128) => *x,
            kind => E { kind, ..v },
        };
        if v.ty == Ty::Bool || int_range(&v.ty).is_none_or(|r| r.0 == 0 && r.1 <= p.mask() as i128) {
            return recast(v, Ty::Int);
        }
        mk(EK::FitBits(Box::new(v), p.width), Ty::Int, sp)
    }

    /// Kurucu: alan değerleri (alan sırasıyla) tek sayıda birleşir.
    pub(crate) fn bits_new(&mut self, id: StructId, vals: Vec<E>, sp: Span) -> E {
        let b = self.structs[id as usize].bits.clone().unwrap();
        let mut all: Option<E> = None;
        for (i, v) in vals.into_iter().enumerate() {
            let p = b.part(i as u32);
            let v = self.bit_value(p, v);
            let v = shifted(p, v);
            all = Some(match all {
                Some(a) => bin(IrBin::BitOr, a, v),
                None => v,
            });
        }
        E { span: sp, ..recast(all.unwrap_or_else(|| int(0, sp)), Ty::Bits(id, b.base)) }
    }

    /// `x.alan = v`, `x.alan op= v`.
    pub(crate) fn assign_bits(&mut self, o: E, name: &Name, op: Option<BinOp>, value: &Expr, at: (Span, Span), out: &mut Vec<S>) {
        let (target, span) = at;
        let Some((field, fty)) = self.field_of(&o, name) else { return };
        let Ty::Bits(id, base) = o.ty else { unreachable!("iç hata: bitler olmayan değer") };
        if place_path(&o).is_none() {
            return;
        }
        let mut place = self.stable_place(o, out);
        let v = match op {
            None => {
                let v = self.expr(value, Some(&fty));
                self.coerce(v, &fty, value.span)
            }
            Some(op) => {
                let old = self.bit_read(place.clone(), field);
                self.compound(op, old, value, &fty, span)
            }
        };
        if v.ty.is_unknown() {
            return;
        }
        let b = self.structs[id as usize].bits.clone().unwrap();
        let p = b.part(field);
        let mut v = self.bit_value(p, v);
        if !pure_expr(&v) {
            // Değerin yan etkisi yeri de indisi de değiştirebilir: indis önce, öteki bitler sonra okunur.
            self.pin_indices(&mut place, out);
            v = self.stable(v, out);
        }
        let v = shifted(p, v);
        let rest = u64::MAX >> (64 - b.bits()) & !(p.mask() << p.off);
        let all = match rest {
            0 => v,
            m => bin(IrBin::BitOr, v, bin(IrBin::BitAnd, recast(place.clone(), Ty::Int), int(m, target))),
        };
        self.mark_borrow_write(place.span, target);
        let all = E { span: target, ..recast(all, Ty::Bits(id, base)) };
        out.push(place_setter(&place, all).expect("iç hata: bit alanının yeri"));
    }

    fn pin_indices(&mut self, e: &mut E, out: &mut Vec<S>) {
        match &mut e.kind {
            EK::Field(x, _) | EK::Unwrap(x) | EK::Upcast(x) => self.pin_indices(x, out),
            EK::Index(x, i, _) => {
                self.pin_indices(x, out);
                if !matches!(i.kind, EK::Int(_) | EK::Str(_) | EK::Bool(_)) {
                    let t = self.new_local();
                    let (ty, span) = (i.ty.clone(), i.span);
                    out.push(S::Let(t, std::mem::replace(&mut **i, mk(EK::Local(t), ty, span))));
                }
            }
            _ => {}
        }
    }

    /// `b.sayı()`
    pub(crate) fn bits_number(&mut self, o: E, sp: Span) -> E {
        let Ty::Bits(_, base) = o.ty else { unreachable!("iç hata: bitler olmayan değer") };
        if !self.data_open(&o.ty, "sayı", sp) {
            return mk(EK::Nil, Ty::Unknown, sp);
        }
        E { span: sp, ..recast(o, Ty::Num(base)) }
    }

    /// `Tip.sayıdan(n)`
    pub(crate) fn bits_from_number(&mut self, id: StructId, name: &Name, args: &[crate::agac::Arg], sp: Span) -> E {
        let Ty::Bits(_, base) = self.struct_ty(id) else { unreachable!("iç hata: bitler olmayan tip") };
        let mut a = self.check_args("sayıdan", &[], &[Ty::Num(base)], args, sp);
        a.truncate(1);
        match a.pop() {
            Some(v) if self.data_open(&Ty::Bits(id, base), "sayıdan", name.span) => E { span: sp, ..recast(v, Ty::Bits(id, base)) },
            _ => mk(EK::Nil, Ty::Unknown, sp),
        }
    }
}
