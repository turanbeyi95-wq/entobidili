//! Sabit basamaklı ve Türkçe sayı yazımı (`biçimle`, `yerelBiçim`): kesin tam sayı aritmetiği, yarım sıfırdan uzağa.
//!
//! x = c · 2^q (c < 2^53). İstenen: N = ⌊|x| · 10^d + 1/2⌋, d ≤ 20.
//! - q < 0: c · 10^d < 2^120, iki sözcüğe sığar; N = (c · 10^d + 2^(-q-1)) >> -q. Yarım, tam sayıda toplandığı için kesindir.
//! - q ≥ 0: x tam sayıdır (en çok 309 basamak); kesir basamakları sıfırdır.
//!
//! N tek sözcüğe sığmıyorsa 10^9 tabanlı parçalara açılır.

use super::ara::{Bin, Bit, Lower, Op, Piece, V};
use super::deger::{Loc, Rt};
use super::x86::Cc;
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

const BASE: i64 = 1_000_000_000;
/// En çok 309 + 20 basamak: 35 parça ve kesirin sıfırları.
const LIMBS: u32 = 38;
/// Ham basamaklar (sözcük).
const RAW: u32 = 48;

impl Lower<'_> {
    /// Basamak sayısı alan yazımlar ve tamın Türkçe biçimi (sahipli metin).
    pub fn format_native(&mut self, n: Native, args: &[E], e: &E) -> Option<V> {
        if n == Native::TamYerel {
            let v = self.expr(&args[0]);
            return Some(self.rt(Rt::Grouped, vec![v]));
        }
        if !matches!(n, Native::OndBicimle | Native::OndYerel) {
            return None;
        }
        let (x, k) = (self.operand(&args[0], &[&args[1]]), self.expr(&args[1]));
        let d = self.tmp();
        self.put(Op::Mov(d, k));
        for (cc, lim) in [(Cc::Ge, 0), (Cc::Le, 20)] {
            let ok = self.label();
            self.put(Op::Br(cc, V::R(d), V::K(lim), ok));
            self.put(Op::Mov(d, V::K(lim)));
            self.put(Op::Label(ok));
        }
        let local = n == Native::OndYerel;
        if local {
            let (a, ok) = (self.bit(Bit::And, x, V::K(i64::MAX)), self.label());
            self.put(Op::Br(Cc::Lt, a, V::K(0x7ff << 52), ok));
            let (p, q) = (self.str("yerelBiçim: "), self.str(" biçimlenemez"));
            let text = vec![Piece::Lit(p), self.float_piece(x), Piece::Lit(q)];
            let line = self.line(e.span);
            self.put(Op::Panic(text, line));
            self.put(Op::Label(ok));
        }
        Some(self.rt(Rt::Fixed, vec![x, V::R(d), V::K(local as i64)]))
    }

    pub fn grouped_body(&mut self, v: V) {
        let buf = self.scratch(5);
        let b = self.addr(buf);
        self.rt(Rt::IntText, vec![v, b]);
        let neg = self.set(Cc::Lt, v, V::K(0));
        let (len, p) = (self.load(buf), self.calc(Bin::Add, b, V::K(8)));
        let (p, n) = (self.calc(Bin::Add, p, neg), self.calc(Bin::Sub, len, neg));
        let r = self.rt(Rt::Place, vec![neg, p, n, V::K(0), V::K(1)]);
        self.put(Op::Ret(r, V::K(0)));
    }

    /// Hazır n basamağın metni: son d'si kesir; `local` ise binlik nokta ve ondalık virgül.
    pub fn place_body(&mut self, neg: V, from: V, n: V, d: V, local: V) {
        let whole = self.calc(Bin::Sub, n, d);
        let (dots, total) = (self.tmp(), self.tmp());
        let (plain, no_frac, no_sign) = (self.label(), self.label(), self.label());
        self.put(Op::Mov(dots, V::K(0)));
        self.put(Op::Br(Cc::E, local, V::K(0), plain));
        let w = self.calc(Bin::Sub, whole, V::K(1));
        self.put(Op::Bin(Bin::Div, dots, w, V::K(3), 0));
        self.put(Op::Label(plain));
        self.put(Op::Wrap(Bin::Add, total, n, neg));
        self.step(total, V::R(dots));
        let has = self.set(Cc::Ne, d, V::K(0));
        self.step(total, has);
        let s = self.rt(Rt::NewText, vec![V::R(total)]);
        let p = self.tmp();
        self.put(Op::Wrap(Bin::Add, p, s, V::K(8)));
        self.put(Op::Br(Cc::E, neg, V::K(0), no_sign));
        self.bytes(p, "-");
        self.put(Op::Label(no_sign));

        // Sonraki binlik noktaya kalan basamak; düz yazımda hiç gelmez.
        let (left, i, top, skip) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(left, whole));
        self.put(Op::Br(Cc::E, local, V::K(0), skip));
        let used = self.calc(Bin::Mul, V::R(dots), V::K(3));
        self.put(Op::Wrap(Bin::Sub, left, whole, used));
        self.put(Op::Label(skip));
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Label(top));
        let go = self.label();
        self.put(Op::Br(Cc::Ne, V::R(left), V::K(0), go));
        self.bytes(p, ".");
        self.put(Op::Mov(left, V::K(3)));
        self.put(Op::Label(go));
        self.step(left, V::K(-1));
        self.copy_digit(p, from, i);
        self.put(Op::Br(Cc::Lt, V::R(i), whole, top));

        self.put(Op::Br(Cc::E, d, V::K(0), no_frac));
        let mark = self.tmp();
        let dot = self.label();
        self.put(Op::Mov(mark, V::K(b',' as i64)));
        self.put(Op::Br(Cc::Ne, local, V::K(0), dot));
        self.put(Op::Mov(mark, V::K(b'.' as i64)));
        self.put(Op::Label(dot));
        self.put(Op::StoreB(V::R(p), 0, V::R(mark)));
        self.step(p, V::K(1));
        let top = self.label();
        self.put(Op::Label(top));
        self.copy_digit(p, from, i);
        self.put(Op::Br(Cc::Lt, V::R(i), n, top));
        self.put(Op::Label(no_frac));
        self.put(Op::Ret(s, V::K(0)));
    }

    fn copy_digit(&mut self, p: u32, from: V, i: u32) {
        let (at, b) = (self.calc(Bin::Add, from, V::R(i)), self.tmp());
        self.put(Op::LoadB(b, at, 0));
        self.put(Op::StoreB(V::R(p), 0, V::R(b)));
        self.step(p, V::K(1));
        self.step(i, V::K(1));
    }

    pub fn fixed_body(&mut self, x: V, d: V, local: V) {
        let neg = self.bit(Bit::Shr, x, V::K(63));
        let e = self.bit(Bit::Shr, x, V::K(52));
        let e = self.bit(Bit::And, e, V::K(0x7ff));
        let f = self.bit(Bit::And, x, V::K((1 << 52) - 1));
        let finite = self.label();
        self.put(Op::Br(Cc::Ne, e, V::K(0x7ff), finite));
        let t = self.tmp();
        self.put(Op::Mov(t, V::K(0)));
        let piece = self.float_piece(x);
        self.add(t, &[piece]);
        self.put(Op::Ret(V::R(t), V::K(0)));
        self.put(Op::Label(finite));

        let (c, q, normal, ready) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Br(Cc::Ne, e, V::K(0), normal));
        self.put(Op::Mov(c, f));
        self.put(Op::Mov(q, V::K(-1074)));
        self.put(Op::Jmp(ready));
        self.put(Op::Label(normal));
        self.put(Op::Bit(Bit::Or, c, f, V::K(1 << 52)));
        self.put(Op::Wrap(Bin::Sub, q, e, V::K(1075)));
        self.put(Op::Label(ready));

        // N = hi:lo · 2^q (q ≥ 0 ise), ardından `tail` sıfır.
        let (hi, lo, tail) = (self.tmp(), self.tmp(), self.tmp());
        let (whole, big) = (self.label(), self.label());
        let raw = self.scratch(RAW);
        let raw = self.addr(raw);
        self.put(Op::Br(Cc::Ge, V::R(q), V::K(0), whole));
        self.put(Op::Mov(tail, V::K(0)));
        self.scale(hi, lo, V::R(c), V::R(q), d);
        self.put(Op::Mov(q, V::K(0)));
        self.put(Op::Br(Cc::Ne, V::R(hi), V::K(0), big));
        self.put(Op::Br(Cc::Lt, V::R(lo), V::K(0), big));
        let (n, t, top, wide) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(n, V::K(0)));
        self.put(Op::Mov(t, V::R(lo)));
        self.put(Op::Label(top));
        self.step(n, V::K(1));
        self.put(Op::Bin(Bin::Div, t, V::R(t), V::K(10), 0));
        self.put(Op::Br(Cc::Ne, V::R(t), V::K(0), top));
        self.put(Op::Br(Cc::Gt, V::R(n), d, wide));
        self.put(Op::Wrap(Bin::Add, n, d, V::K(1)));
        self.put(Op::Label(wide));
        let p = self.tmp();
        self.put(Op::Mov(p, raw));
        self.digits(p, V::R(lo), V::R(n), V::R(n));
        let r = self.rt(Rt::Place, vec![neg, raw, V::R(n), d, local]);
        self.put(Op::Ret(r, V::K(0)));

        self.put(Op::Label(whole));
        self.put(Op::Mov(tail, d));
        self.put(Op::Mov(hi, V::K(0)));
        self.put(Op::Mov(lo, V::R(c)));
        self.put(Op::Label(big));
        let limbs = self.scratch(LIMBS);
        let limbs = self.addr(limbs);
        let len = self.tmp();
        self.put(Op::Mov(len, V::K(0)));
        for w in [hi, lo] {
            let (a, b) = (self.bit(Bit::Shr, V::R(w), V::K(32)), self.bit(Bit::And, V::R(w), V::K(0xffff_ffff)));
            self.push_bits(limbs, len, V::K(32), a);
            self.push_bits(limbs, len, V::K(32), b);
        }
        let (top, done, small) = (self.label(), self.label(), self.label());
        let k = self.tmp();
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Le, V::R(q), V::K(0), done));
        self.put(Op::Mov(k, V::R(q)));
        self.put(Op::Br(Cc::Le, V::R(q), V::K(32), small));
        self.put(Op::Mov(k, V::K(32)));
        self.put(Op::Label(small));
        self.push_bits(limbs, len, V::R(k), V::K(0));
        self.put(Op::Wrap(Bin::Sub, q, V::R(q), V::R(k)));
        self.put(Op::Jmp(top));
        self.put(Op::Label(done));
        // Buraya N ≥ 2^63 ya da c ≥ 2^52 ve d sıfırla gelinir: parçalar en az d + 1 basamak verir.
        self.put(Op::Mov(p, raw));
        let top = self.label();
        self.put(Op::Label(top));
        self.step(len, V::K(-1));
        let l = self.limb(limbs, V::R(len));
        let v = self.load(l);
        self.digits(p, v, V::K(9), V::K(9));
        self.step(p, V::K(9));
        self.put(Op::Br(Cc::Gt, V::R(len), V::K(0), top));
        let (top, done) = (self.label(), self.label());
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Le, V::R(tail), V::K(0), done));
        self.bytes(p, "0");
        self.step(tail, V::K(-1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(done));
        // Baştaki sıfırlar atlanır; en az bir tam basamak kalır.
        let (from, n, top, done) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(from, raw));
        self.put(Op::Wrap(Bin::Sub, n, V::R(p), raw));
        self.put(Op::Label(top));
        let b = self.tmp();
        self.put(Op::LoadB(b, V::R(from), 0));
        self.put(Op::Br(Cc::Ne, V::R(b), V::K(b'0' as i64), done));
        let least = self.calc(Bin::Add, d, V::K(1));
        self.put(Op::Br(Cc::Le, V::R(n), least, done));
        self.step(from, V::K(1));
        self.step(n, V::K(-1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(done));
        let r = self.rt(Rt::Place, vec![neg, V::R(from), V::R(n), d, local]);
        self.put(Op::Ret(r, V::K(0)));
    }

    /// hi:lo = ⌊c · 10^d · 2^q + 1/2⌋, q < 0.
    fn scale(&mut self, hi: u32, lo: u32, c: V, q: V, d: V) {
        let (zero, end) = (self.label(), self.label());
        // c · 10^d < 2^120: bölen 2^121 ya da büyükse sonuç 0'dır.
        self.put(Op::Br(Cc::Lt, q, V::K(-120), zero));
        // 5^20 < 2^47; 2^d ayrıca kaydırılır.
        let (five, i, top, cont) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(five, V::K(1)));
        self.put(Op::Mov(i, d));
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        self.put(Op::Wrap(Bin::Mul, five, V::R(five), V::K(5)));
        self.step(i, V::K(-1));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Gt, V::R(i), V::K(0), top));
        let (l, h) = (self.calc(Bin::Mul, c, V::R(five)), self.tmp());
        self.put(Op::MulHi(h, c, V::R(five)));
        // d = 0 iken 64 kaydırma olmasın diye iki adım.
        let half = self.bit(Bit::Shr, l, V::K(1));
        let back = self.calc(Bin::Sub, V::K(63), d);
        let (over, up) = (self.bit(Bit::Shr, half, back), self.bit(Bit::Shl, V::R(h), d));
        let (h, l) = (self.bit(Bit::Or, up, over), self.bit(Bit::Shl, l, d));

        let r = self.calc(Bin::Sub, V::K(0), q);
        let t = self.calc(Bin::Sub, r, V::K(1));
        let wide = self.label();
        self.put(Op::Br(Cc::Ge, r, V::K(64), wide));
        let one = self.bit(Bit::Shl, V::K(1), t);
        let l1 = self.calc(Bin::Add, l, one);
        let carry = self.set(Cc::B, l1, one);
        let h1 = self.calc(Bin::Add, h, carry);
        let back = self.calc(Bin::Sub, V::K(64), r);
        let (a, b) = (self.bit(Bit::Shr, l1, r), self.bit(Bit::Shl, h1, back));
        self.put(Op::Bit(Bit::Or, lo, a, b));
        self.put(Op::Bit(Bit::Shr, hi, h1, r));
        self.put(Op::Jmp(end));
        // r ≥ 64: yarım, r = 64'te alt sözcüğün son biti, sonrasında üst sözcüktedir.
        self.put(Op::Label(wide));
        let (h2, at_top, shift) = (self.tmp(), self.label(), self.label());
        self.put(Op::Br(Cc::E, r, V::K(64), at_top));
        let k = self.calc(Bin::Sub, t, V::K(64));
        let one = self.bit(Bit::Shl, V::K(1), k);
        self.put(Op::Wrap(Bin::Add, h2, h, one));
        self.put(Op::Jmp(shift));
        self.put(Op::Label(at_top));
        let up = self.bit(Bit::Shr, l, V::K(63));
        self.put(Op::Wrap(Bin::Add, h2, h, up));
        self.put(Op::Label(shift));
        let k = self.calc(Bin::Sub, r, V::K(64));
        self.put(Op::Bit(Bit::Shr, lo, V::R(h2), k));
        self.put(Op::Mov(hi, V::K(0)));
        self.put(Op::Jmp(end));
        self.put(Op::Label(zero));
        self.put(Op::Mov(lo, V::K(0)));
        self.put(Op::Mov(hi, V::K(0)));
        self.put(Op::Label(end));
    }

    pub fn limb(&mut self, limbs: V, i: V) -> Loc {
        let at = self.tmp();
        self.put(Op::Lea(at, limbs, i));
        Loc::Mem(V::R(at), 0)
    }

    pub fn push_limb(&mut self, limbs: V, len: u32, v: V) {
        let l = self.limb(limbs, V::R(len));
        self.store(l, v);
        self.step(len, V::K(1));
    }

    /// Büyük sayı = büyük sayı · 2^s + v (s ≤ 32, v < 2^32).
    fn push_bits(&mut self, limbs: V, len: u32, s: V, v: V) {
        let (carry, i, top, cont) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(carry, v));
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        let l = self.limb(limbs, V::R(i));
        let x = self.load(l);
        let x = self.bit(Bit::Shl, x, s);
        let x = self.calc(Bin::Add, x, V::R(carry));
        let m = self.calc(Bin::Mod, x, V::K(BASE));
        self.store(l, m);
        self.put(Op::Bin(Bin::Div, carry, x, V::K(BASE), 0));
        self.step(i, V::K(1));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Lt, V::R(i), V::R(len), top));
        let (top, end) = (self.label(), self.label());
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(carry), V::K(0), end));
        let m = self.calc(Bin::Mod, V::R(carry), V::K(BASE));
        self.push_limb(limbs, len, m);
        self.put(Op::Bin(Bin::Div, carry, V::R(carry), V::K(BASE), 0));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
    }
}
