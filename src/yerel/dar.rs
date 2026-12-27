//! Dar sayılar ve bit işlemleri (öneri 009). İletiler sanal makineninkiyle aynıdır (`vm.rs`: `num_op`, `fit_msg`, `ShlI`).
//!
//! Yazmaçtaki değer her zaman 64 bittir: işaretliler işaretiyle, işaretsizler sıfırla genişlemiş. `doğal64` aynı 64 bitin
//! işaretsiz okunuşudur.

use super::ara::{Bin, Bit, Cc, FCc, Lower, Op, Piece, V};
use super::deger::Rt;
use super::ondalik::num;
use crate::tip::*;

const SHIFT_TIP: &str = "; sonuç sığmıyor; üst bitleri atmak için sarmalıKaydır kullanın";

/// `(x << l) | (x >> r)`, l + r = tipin genişliği (`bitDöndürSola/Sağa`, yazılı miktarla): döndürülen değer, komut ve miktar.
pub fn rotation<'a>(e: &'a E, to: &Ty) -> Option<(&'a E, Bit, i64)> {
    let EK::Bin(IrBin::BitOr, up, down) = &e.kind else { return None };
    let (EK::Bin(IrBin::ShlW, a, l), EK::Bin(IrBin::ShrU, b, r)) = (&up.kind, &down.kind) else { return None };
    let (EK::Int(l), EK::Int(r)) = (&l.kind, &r.kind) else { return None };
    // İki yarı aynı değerden: aynı değişken, aynı genişliklere kesilmiş.
    fn same(a: &E, b: &E) -> bool {
        match (&a.kind, &b.kind) {
            (EK::Cut(x), EK::Cut(y)) => a.ty == b.ty && same(x, y),
            (EK::Local(x), EK::Local(y)) => x == y,
            _ => false,
        }
    }
    if !same(a, b) || *l <= 0 || *r <= 0 {
        return None;
    }
    match (l + r, to) {
        // Üst yarısı boş olduğu tipinden belli değer.
        (32, Ty::Num(Num::U32)) => match (&a.kind, &b.kind) {
            (EK::Cut(x), EK::Cut(y)) if x.ty == Ty::Num(Num::U32) && y.ty == x.ty => Some((x, Bit::Ror32, *r)),
            _ => None,
        },
        (64, Ty::Int | Ty::Num(Num::U64)) => Some((a, Bit::Ror, *r)),
        _ => None,
    }
}

impl Lower<'_> {
    /// İşaretsiz yazım.
    pub fn nat_piece(&mut self, v: V) -> Piece {
        Piece::Nat(v, self.helper(Rt::NatText))
    }

    pub fn int_piece(&mut self, t: &Ty, v: V) -> Piece {
        if *t == Ty::Num(Num::U64) { self.nat_piece(v) } else { Piece::Int(v) }
    }

    fn put_r(&mut self, f: impl FnOnce(u32) -> Op) -> V {
        let d = self.tmp();
        self.put(f(d));
        V::R(d)
    }

    fn overflow(&mut self, cc: Cc, x: V, y: V, what: &str, (a, b): (V, V), line: u32) {
        let text = vec![
            self.lit(&format!("sayı taşması ({what}): ")),
            self.nat_piece(a),
            self.lit(" ve "),
            self.nat_piece(b),
            self.lit("; 'doğal64' 0 ile 18446744073709551615 arasındadır"),
        ];
        self.put(Op::PanicIf(cc, x, y, text, line));
    }

    /// Kaydırma sayısı eksiyse panik.
    fn shift_count(&mut self, n: V, line: u32) {
        if !matches!(n, V::K(0..)) {
            let text = vec![self.lit("kaydırma sayısı eksi olamaz: "), Piece::Int(n)];
            self.put(Op::PanicIf(Cc::Lt, n, V::K(0), text, line));
        }
    }

    /// n < 64 iken `f`, değilse `big` (işlemci kaydırma sayısının yalnız alt 6 bitine bakar).
    fn shift_in(&mut self, n: V, big: V, f: impl FnOnce(&mut Self) -> V) -> V {
        match n {
            V::K(64..) => big,
            V::K(_) => f(self),
            _ => {
                let (d, wide, end) = (self.tmp(), self.label(), self.label());
                self.put(Op::Br(Cc::Gt, n, V::K(63), wide));
                let r = f(self);
                self.put(Op::Mov(d, r));
                self.put(Op::Jmp(end));
                self.put(Op::Label(wide));
                self.put(Op::Mov(d, big));
                self.put(Op::Label(end));
                V::R(d)
            }
        }
    }

    /// Bit kaybetmeyen sola kaydırma: geri kaydırınca aynı sayı çıkmalı.
    fn shl(&mut self, x: V, n: V, nat: bool, line: u32) -> V {
        let lost = |g: &mut Self, a: V, b: V| {
            let head = g.lit(if nat { "sayı taşması (kaydırma): " } else { "tam sayı taşması (kaydırma): " });
            let shown = if nat { g.nat_piece(x) } else { Piece::Int(x) };
            let text = vec![head, shown, g.lit(" << "), Piece::Int(n), g.lit(SHIFT_TIP)];
            g.put(Op::PanicIf(Cc::Ne, a, b, text, line));
        };
        let fits = |g: &mut Self| {
            let y = g.bit(Bit::Shl, x, n);
            let back = g.bit(if nat { Bit::Shr } else { Bit::Sar }, y, n);
            lost(g, back, x);
            y
        };
        match n {
            V::K(64..) => {
                lost(self, x, V::K(0));
                V::K(0)
            }
            V::K(_) => fits(self),
            _ => {
                let (d, wide, end) = (self.tmp(), self.label(), self.label());
                self.put(Op::Br(Cc::Gt, n, V::K(63), wide));
                let y = fits(self);
                self.put(Op::Mov(d, y));
                self.put(Op::Jmp(end));
                self.put(Op::Label(wide));
                lost(self, x, V::K(0));
                self.put(Op::Mov(d, V::K(0)));
                self.put(Op::Label(end));
                V::R(d)
            }
        }
    }

    /// Bit işlemi, `doğal64` hesabı, saran işlem ya da karışık karşılaştırma; başkaysa `None`.
    pub fn num_bin(&mut self, op: IrBin, a: &E, b: &E, line: u32) -> Option<V> {
        use IrBin::*;
        if !matches!(op, BitAnd | BitOr | BitXor | Shl | Shr) && !NUM_OPS.contains(&op) {
            return None;
        }
        let (x, y) = (self.operand(a, &[b]), self.expr(b));
        if matches!(op, Shl | Shr | ShlU | ShrU | ShlW) {
            self.shift_count(y, line);
        }
        Some(match op {
            BitAnd => self.bit(Bit::And, x, y),
            BitOr => self.bit(Bit::Or, x, y),
            BitXor => self.bit(Bit::Xor, x, y),
            Shl | ShlU => self.shl(x, y, op == ShlU, line),
            Shr => match y {
                V::K(n) => self.bit(Bit::Sar, x, V::K(n.min(63))),
                _ => {
                    let (n, ok) = (self.tmp(), self.label());
                    self.put(Op::Mov(n, y));
                    self.put(Op::Br(Cc::Le, y, V::K(63), ok));
                    self.put(Op::Mov(n, V::K(63)));
                    self.put(Op::Label(ok));
                    self.bit(Bit::Sar, x, V::R(n))
                }
            },
            ShrU => self.shift_in(y, V::K(0), |g| g.bit(Bit::Shr, x, y)),
            ShlW => self.shift_in(y, V::K(0), |g| g.bit(Bit::Shl, x, y)),
            AddU => {
                let s = self.calc(Bin::Add, x, y);
                self.overflow(Cc::B, s, x, "toplama", (x, y), line);
                s
            }
            SubU => {
                self.overflow(Cc::B, x, y, "çıkarma", (x, y), line);
                self.calc(Bin::Sub, x, y)
            }
            MulU => {
                let hi = self.mul_hi(x, y);
                self.overflow(Cc::Ne, hi, V::K(0), "çarpma", (x, y), line);
                self.calc(Bin::Mul, x, y)
            }
            DivU | ModU => {
                let quot = op == DivU;
                if let V::K(k) = y
                    && k > 0
                    && k & (k - 1) == 0
                {
                    let k = if quot { V::K(k.trailing_zeros() as i64) } else { V::K(k - 1) };
                    return Some(self.bit(if quot { Bit::Shr } else { Bit::And }, x, k));
                }
                if matches!(y, V::K(0) | V::R(_)) {
                    let (head, tail) = if quot { ("sıfıra bölme: ", " / 0") } else { ("sıfıra bölme (kalan): ", " % 0") };
                    let text = vec![self.lit(head), self.nat_piece(x), self.lit(tail)];
                    self.put(Op::PanicIf(Cc::E, y, V::K(0), text, line));
                }
                self.put_r(|d| Op::DivU(quot, d, x, y))
            }
            AddW => self.calc(Bin::Add, x, y),
            SubW => self.calc(Bin::Sub, x, y),
            MulW => self.calc(Bin::Mul, x, y),
            CmpIF => self.cmp_int_float(x, y, 1),
            CmpFI => self.cmp_int_float(y, x, -1),
            // İşaretli yan eksiyse o küçüktür, değilse işaretsiz karşılaştırma: −1, 0, 1.
            _ => {
                let (d, end) = (self.tmp(), self.label());
                let (signed, lower) = if op == CmpSU { (x, -1) } else { (y, 1) };
                self.put(Op::Mov(d, V::K(lower)));
                self.put(Op::Br(Cc::Lt, signed, V::K(0), end));
                let (more, less) = (self.set(Cc::A, x, y), self.set(Cc::B, x, y));
                self.put(Op::Wrap(Bin::Sub, d, more, less));
                self.put(Op::Label(end));
                V::R(d)
            }
        })
    }

    /// `n` ile `x`in gerçek değerlerinin sırası, `s` ile çarpılmış; `SayıDeğil`de 2 (vm.rs `cmp_int_float`).
    fn cmp_int_float(&mut self, n: V, x: V, s: i64) -> V {
        let (d, end) = (self.tmp(), self.label());
        let c = self.int_to_float(n);
        self.put(Op::Mov(d, V::K(2)));
        self.put(Op::FBr(FCc::Eq, x, x, false, end));
        self.put(Op::Mov(d, V::K(-s)));
        self.put(Op::FBr(FCc::Lt, c, x, true, end));
        self.put(Op::Mov(d, V::K(s)));
        self.put(Op::FBr(FCc::Lt, x, c, true, end));
        // Çevrilmişi eşit: yuvarlanmış olabilirse tam sayı olarak bakılır. 2^63 `tam`a sığmaz, her `tam`dan büyüktür.
        self.put(Op::Mov(d, V::K(0)));
        let t = self.calc(Bin::Add, n, V::K(1 << 53));
        self.put(Op::Br(Cc::Be, t, V::K(1 << 54), end));
        self.put(Op::Mov(d, V::K(-s)));
        self.put(Op::FBr(FCc::Eq, x, num(9223372036854775808.0), true, end));
        let j = self.tmp();
        self.put(Op::F2I(j, x));
        let (more, less) = (self.set(Cc::Gt, n, V::R(j)), self.set(Cc::Lt, n, V::R(j)));
        let (a, b) = if s > 0 { (more, less) } else { (less, more) };
        self.put(Op::Wrap(Bin::Sub, d, a, b));
        self.put(Op::Label(end));
        V::R(d)
    }

    /// `tam`dan `ondalık`a, değer aynen sığmıyorsa panik. 2^63'e yuvarlanan geri çevrilince en küçük `tam` olur, eşit çıkmaz.
    fn fit_float(&mut self, x: &E, line: u32) -> V {
        let v = self.expr(x);
        if matches!(v, V::K(k) if exact_float(k)) {
            return self.int_to_float(v);
        }
        let (d, ok, j) = (self.tmp_of(&Ty::Float), self.label(), self.tmp());
        let f = self.int_to_float(v);
        self.put(Op::Mov(d, f));
        let t = self.calc(Bin::Add, v, V::K(1 << 53));
        self.put(Op::Br(Cc::Be, t, V::K(1 << 54), ok));
        self.put(Op::F2I(j, V::R(d)));
        let text = vec![Piece::Int(v), self.lit(crate::vm::LOSSY_MSG)];
        self.put(Op::PanicIf(Cc::Ne, V::R(j), v, text, line));
        self.put(Op::Label(ok));
        V::R(d)
    }

    /// Başka tam sayı tipine geçiş; sığmazsa panik.
    pub fn fit(&mut self, x: &E, to: &Ty, line: u32) -> V {
        if to.is_float() {
            return self.fit_float(x, line);
        }
        let v = self.expr(x);
        if int_fits(&x.ty, to) {
            return v;
        }
        let ((lo, hi), name) = (int_range(to).unwrap(), if let Ty::Num(n) = to { n.name() } else { "tam" });
        let (from, _) = int_range(&x.ty).unwrap();
        let text = vec![
            self.lit("sayı taşması: "),
            self.int_piece(&x.ty, v),
            self.lit(&format!(", '{name}' tipine sığmıyor ({lo} ile {hi} arası)")),
        ];
        if !matches!(to, Ty::Num(n) if n.bits() < 64) {
            // doğal64 ↔ tam: üst bit sıfır olmalı.
            self.put(Op::PanicIf(Cc::Lt, v, V::K(0), text, line));
        } else if lo == 0 || from == 0 {
            self.put(Op::PanicIf(Cc::A, v, V::K(hi as i64), text, line));
        } else {
            let t = self.calc(Bin::Sub, v, V::K(lo as i64));
            self.put(Op::PanicIf(Cc::A, t, V::K((hi - lo) as i64), text, line));
        }
        v
    }

    /// Bit alanına yazılacak değer: `n` bite sığmazsa panik (ileti: vm.rs `fit_msg`).
    pub fn fit_bits(&mut self, x: &E, n: u32, line: u32) -> V {
        let (v, hi) = (self.expr(x), (1i64 << n) - 1);
        let text = vec![
            self.lit("sayı taşması: "),
            self.int_piece(&x.ty, v),
            self.lit(&format!(", {n} bitlik alana sığmıyor (0 ile {hi} arası)")),
        ];
        self.put(Op::PanicIf(Cc::A, v, V::K(hi), text, line));
        v
    }

    /// `t` genişliğindeki alt bitler.
    pub fn cut(&mut self, v: V, t: &Ty) -> V {
        match t {
            Ty::Num(n) if n.bits() < 64 && n.signed() => {
                let by = V::K(64 - n.bits() as i64);
                let up = self.bit(Bit::Shl, v, by);
                self.bit(Bit::Sar, up, by)
            }
            Ty::Num(n) if n.bits() < 64 => self.bit(Bit::And, v, V::K((1 << n.bits()) - 1)),
            _ => v,
        }
    }

    /// `~x`, `t` genişliğinde (x zaten o tipte).
    pub fn invert(&mut self, v: V, t: &Ty) -> V {
        let mask = match t {
            Ty::Num(n) if n.bits() < 64 && !n.signed() => (1 << n.bits()) - 1,
            _ => -1,
        };
        self.bit(Bit::Xor, v, V::K(mask))
    }

    /// `doğal64`ün yazımı, verilen tampona: 2^63'ten büyükse son basamak ayrı.
    pub fn nat_text_body(&mut self, v: V, buf: V) {
        let big = self.label();
        self.put(Op::Br(Cc::Lt, v, V::K(0), big));
        self.rt(Rt::IntText, vec![v, buf]);
        self.put(Op::Ret(buf, V::K(0)));
        self.put(Op::Label(big));
        let (q, r) = (self.put_r(|d| Op::DivU(true, d, v, V::K(10))), self.put_r(|d| Op::DivU(false, d, v, V::K(10))));
        self.rt(Rt::IntText, vec![q, buf]);
        let n = self.put_r(|d| Op::Load(d, buf, 0));
        let (at, digit) = (self.calc(Bin::Add, buf, n), self.calc(Bin::Add, r, V::K(b'0' as i64)));
        self.put(Op::StoreB(at, 8, digit));
        let n = self.calc(Bin::Add, n, V::K(1));
        self.put(Op::Store(buf, 0, n));
        self.put(Op::Ret(buf, V::K(0)));
    }

    /// `dizi<doğal64>.sırala()`: üst bit çevrilince işaretli sıra.
    pub fn sort_nat_body(&mut self, p: V, n: V) {
        for turn in 0..2 {
            self.each_word(p, n, |g, at| {
                let x = g.put_r(|d| Op::Load(d, at, 0));
                let y = g.bit(Bit::Xor, x, V::K(i64::MIN));
                g.put(Op::Store(at, 0, y));
            });
            if turn == 0 {
                self.rt(Rt::Sort(false), vec![p, n]);
            }
        }
        self.put(Op::Ret(V::K(0), V::K(0)));
    }
}
