//! Metni sayıya çevirme: `tam()` ve `ondalık()`. Yazım kuralı sanal makinedekiyle aynıdır (`uygulama.rs`, `clean_number`).
//!
//! Ondalık, değere en yakın (tam ortada çift) sayıdır. İlk 19 anlamlı basamak w, değer w · 10^E'nin içinde olduğu dar bir aralık; 10^E
//! çizelgesinin üst sözcüğüyle tek çarpma aralığı verir. İki ucu aynı sayıya yuvarlanıyorsa sonuç odur. Değilse aralıkta bir orta nokta
//! vardır ve bütün basamaklar onunla büyük tam sayı olarak karşılaştırılır (`midpoint_body`).

use super::ara::{Bin, Bit, Lower, Op, V};
use super::deger::{Dest, Loc, Rt};
use super::ondalik::MIN_POW;
use super::x86::Cc;
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

/// Kesin karşılaştırmada bakılan basamak: orta noktalar en çok 767 basamaktır, gerisi yalnız "daha büyük" der.
const MAX_DIGITS: i64 = 800;
/// Büyük sayının 32 bitlik parçaları (en çok 2^2710).
const LIMBS: u32 = 96;

// Sonuç kodları: 0 ya da `SayıHatası` durumu + 1.
const EMPTY: V = V::K(1);
const INVALID: V = V::K(2);
const OVERFLOW: V = V::K(3);
const ZERO: V = V::K(0);

/// Okunan basamaklar.
struct Digits {
    p: u32,
    /// İlk 19 anlamlı basamak.
    w: u32,
    /// Anlamlı basamak sayısı, w'ye girmeyenler ve onların birleşimi.
    n: u32,
    dropped: u32,
}

impl Lower<'_> {
    /// Hata verebilen çağrı: sonuç `d`ye, hata olursa hata bölgesine ve `bad`e.
    pub fn split_call(&mut self, e: &E, d: Dest, bad: u32) {
        match &e.kind {
            EK::Call(f, args) => self.call(*f, args, d, Some(bad), e.span),
            EK::Native(n, args) => {
                let n = Native::ALL[*n as usize];
                if !self.check_target(n, e.span) {
                    return;
                }
                if matches!(
                    n,
                    Native::DosyaOku
                        | Native::DosyaYaz
                        | Native::DosyaEkle
                        | Native::DosyaYazGuvenli
                        | Native::DosyaBaytOku
                        | Native::DosyaBaytYaz
                        | Native::DosyaEsle
                        | Native::DosyaBilgisi
                        | Native::KlasorOku
                        | Native::KlasorAc
                        | Native::YolSil
                        | Native::AgacSil
                        | Native::YolTasi
                        | Native::DosyaAc
                        | Native::DosyaParcaOku
                        | Native::DosyaParcaYaz
                        | Native::DosyaIsi
                ) {
                    return self.file_call(n, args, e, d, bad);
                }
                if n == Native::DiziMetne {
                    return self.decode_call(args, e, d, bad);
                }
                if n == Native::AgDinle {
                    return self.listen_call(args, e, d, bad);
                }
                let (Native::MetinTam | Native::MetinOndalik, Dest::Split(v, None, Some(err))) = (n, d) else {
                    return self.no(&format!("'{}' yerleşiği", n.name()), e.span);
                };
                let float = n == Native::MetinOndalik;
                let s = self.expr(&args[0]);
                let (x, code) = self.rt2(Rt::Parse(float), vec![s]);
                let ok = self.label();
                self.put(Op::Br(Cc::E, code, ZERO, ok));
                let Ty::Enum(r) = &e.ty else { unreachable!("iç hata: Sonuç değil") };
                let at = self.addr(err);
                self.rt(Rt::ParseError(float), vec![at, s, code]);
                self.start_trace(&self.c.enums[*r as usize].variants[1].fields[0].1, err, e.span);
                self.put(Op::Jmp(bad));
                self.put(Op::Label(ok));
                self.put(Op::Mov(v, x));
            }
            _ => self.no("hata verebilen çağrı", e.span),
        }
    }

    /// `SayıHatası` değerini boş bölgeye kurar.
    pub fn parse_error_body(&mut self, float: bool, at: V, s: V, code: V) {
        let (l, end) = (Loc::Mem(at, 0), self.label());
        let tag = self.calc(Bin::Sub, code, V::K(1));
        self.store(l, tag);
        self.put(Op::Br(Cc::E, code, EMPTY, end));
        let t = self.rt(Rt::Trim, vec![s]);
        self.store(l.at(1), t);
        self.put(Op::Br(Cc::Ne, code, INVALID, end));
        let (d, k) = (self.tmp(), self.str(if float { "ondalık" } else { "tam" }));
        self.put(Op::Str(d, k));
        self.store(l.at(2), V::R(d));
        self.put(Op::Label(end));
    }

    /// (değer, kod)
    pub fn parse_body(&mut self, float: bool, s: V) {
        let (p, end) = self.span(s);
        let (some, trim, ready) = (self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::Ne, V::R(p), end, some));
        self.put(Op::Ret(ZERO, EMPTY));
        self.put(Op::Label(some));
        // Uçları görünür ASCII olan metin kırpılmaz.
        let last = self.calc(Bin::Sub, end, V::K(1));
        for at in [V::R(p), last] {
            let c = self.byte(at);
            let c = self.calc(Bin::Sub, c, V::K(0x21));
            self.put(Op::Br(Cc::A, c, V::K(0x7e - 0x21), trim));
        }
        self.put(Op::Jmp(ready));
        self.put(Op::Label(trim));
        let (t, less) = (self.tmp(), self.label());
        let r = self.rt(Rt::Trim, vec![s]);
        self.put(Op::Mov(t, r));
        let (a, b) = (self.load(Loc::Mem(s, 0)), self.load(Loc::Mem(V::R(t), 0)));
        self.put(Op::Br(Cc::Ne, a, b, less));
        self.drop(&Ty::Str, Loc::Frame(t));
        self.put(Op::Ret(ZERO, INVALID));
        self.put(Op::Label(less));
        let (v, code) = self.rt2(Rt::Parse(float), vec![V::R(t)]);
        self.drop(&Ty::Str, Loc::Frame(t));
        self.put(Op::Ret(v, code));

        self.put(Op::Label(ready));
        let bad = self.label();
        let neg = self.take_sign(p);
        if float {
            self.float_value(p, end, neg, bad);
        } else {
            let g = self.new_digits(p);
            let k = self.run(&g);
            self.put(Op::Br(Cc::E, k, ZERO, bad));
            self.put(Op::Br(Cc::Ne, V::R(p), end, bad));
            let over = self.label();
            self.put(Op::Br(Cc::Gt, V::R(g.n), V::K(19), over));
            let max = self.calc(Bin::Add, V::K(i64::MAX), neg);
            self.put(Op::Br(Cc::A, V::R(g.w), max, over));
            let twice = self.calc(Bin::Mul, V::R(g.w), neg);
            let v = self.calc(Bin::Sub, V::R(g.w), twice);
            let v = self.calc(Bin::Sub, v, twice);
            self.put(Op::Ret(v, ZERO));
            self.put(Op::Label(over));
            self.put(Op::Ret(ZERO, OVERFLOW));
        }
        self.put(Op::Label(bad));
        self.put(Op::Ret(ZERO, INVALID));
    }

    /// İsteğe bağlı işaret; eksiyse 1.
    fn take_sign(&mut self, p: u32) -> V {
        let (c, plus, end) = (self.byte(V::R(p)), self.label(), self.label());
        let neg = self.set(Cc::E, c, V::K(b'-' as i64));
        self.put(Op::Br(Cc::Ne, neg, ZERO, plus));
        self.put(Op::Br(Cc::Ne, c, V::K(b'+' as i64), end));
        self.put(Op::Label(plus));
        self.step(p, V::K(1));
        self.put(Op::Label(end));
        neg
    }

    fn new_digits(&mut self, p: u32) -> Digits {
        let g = Digits { p, w: self.tmp(), n: self.tmp(), dropped: self.tmp() };
        for r in [g.w, g.n, g.dropped] {
            self.put(Op::Mov(r, ZERO));
        }
        g
    }

    /// Basamak dizisini okur (arada tek '_' olabilir); okunan basamak sayısı. Metnin sonundaki sıfır bayt durdurur.
    fn run(&mut self, g: &Digits) -> V {
        let (k, d, top, digit, end) = (self.tmp(), self.tmp(), self.label(), self.label(), self.label());
        self.put(Op::Mov(k, ZERO));
        self.put(Op::Label(top));
        self.put(Op::LoadB(d, V::R(g.p), 0));
        self.put(Op::Br(Cc::Ne, V::R(d), V::K(b'_' as i64), digit));
        self.put(Op::Br(Cc::E, V::R(k), ZERO, end));
        self.put(Op::LoadB(d, V::R(g.p), 1));
        let x = self.calc(Bin::Sub, V::R(d), V::K(b'0' as i64));
        self.put(Op::Br(Cc::A, x, V::K(9), end));
        self.step(g.p, V::K(1));
        self.put(Op::Label(digit));
        self.step(d, V::K(-(b'0' as i64)));
        self.put(Op::Br(Cc::A, V::R(d), V::K(9), end));
        self.step(g.p, V::K(1));
        self.step(k, V::K(1));
        // Baştaki sıfır anlamlı değildir.
        let any = self.bit(Bit::Or, V::R(d), V::R(g.n));
        self.put(Op::Br(Cc::E, any, ZERO, top));
        self.step(g.n, V::K(1));
        let keep = self.label();
        self.put(Op::Br(Cc::Le, V::R(g.n), V::K(19), keep));
        self.step(g.dropped, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(keep));
        self.put(Op::Wrap(Bin::Mul, g.w, V::R(g.w), V::K(10)));
        self.step(g.w, V::R(d));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
        V::R(k)
    }

    /// Bit sayısı (x ≥ 1).
    pub fn bit_len(&mut self, x: V) -> V {
        let (d, y) = (self.tmp(), self.calc(Bin::Add, x, V::K(1)));
        self.put(Op::Class(d, y));
        V::R(d)
    }

    fn float_value(&mut self, p: u32, end: V, neg: V, bad: u32) {
        let from = self.tmp();
        self.put(Op::Mov(from, V::R(p)));
        let g = self.new_digits(p);
        let whole = self.run(&g);
        let (e, count) = (self.tmp(), self.tmp());
        self.put(Op::Mov(e, ZERO));
        self.put(Op::Mov(count, whole));
        let (dot, no_dot) = (self.label(), self.label());
        let c = self.byte(V::R(p));
        self.put(Op::Br(Cc::E, c, V::K(b'.' as i64), dot));
        self.put(Op::Br(Cc::Ne, c, V::K(b',' as i64), no_dot));
        self.put(Op::Label(dot));
        self.step(p, V::K(1));
        let part = self.run(&g);
        self.step(count, part);
        self.put(Op::Wrap(Bin::Sub, e, ZERO, part));
        self.put(Op::Label(no_dot));
        self.step(e, V::R(g.dropped));
        self.put(Op::Br(Cc::E, V::R(count), ZERO, bad));
        let to = self.tmp();
        self.put(Op::Mov(to, V::R(p)));

        let (no_exp, small, plus) = (self.label(), self.label(), self.label());
        let c = self.byte(V::R(p));
        let c = self.bit(Bit::Or, c, V::K(0x20));
        self.put(Op::Br(Cc::Ne, c, V::K(b'e' as i64), no_exp));
        self.step(p, V::K(1));
        let eneg = self.take_sign(p);
        let x = self.new_digits(p);
        let k = self.run(&x);
        self.put(Op::Br(Cc::E, k, ZERO, bad));
        self.put(Op::Br(Cc::Le, V::R(x.n), V::K(18), small));
        self.put(Op::Mov(x.w, V::K(1_000_000_000_000_000_000)));
        self.put(Op::Label(small));
        self.put(Op::Br(Cc::E, eneg, ZERO, plus));
        self.put(Op::Wrap(Bin::Sub, x.w, ZERO, V::R(x.w)));
        self.put(Op::Label(plus));
        self.step(e, V::R(x.w));
        self.put(Op::Label(no_exp));
        self.put(Op::Br(Cc::Ne, V::R(p), end, bad));

        // Değer w · 10^e (w'ye girmeyen basamak varsa en çok (w + 1) · 10^e).
        let (zero, over) = (self.label(), self.label());
        let (w, e) = (V::R(g.w), V::R(e));
        self.put(Op::Br(Cc::E, w, ZERO, zero));
        self.put(Op::Br(Cc::Lt, e, V::K(MIN_POW as i64), zero));
        self.put(Op::Br(Cc::Gt, e, V::K(308), over));
        let bl = self.bit_len(w);
        let lz = self.calc(Bin::Sub, V::K(64), bl);
        let t = self.tmp();
        self.put(Op::Powers(t));
        let i = self.calc(Bin::Mul, e, V::K(16));
        self.step(t, i);
        let pow = self.tmp();
        self.put(Op::Load(pow, V::R(t), -16 * MIN_POW));
        // Gerçek değer / 2^q: [h - 1, h + 2), basamak kesildiyse [h - 1, h + 6).
        let h = self.bit(Bit::Shl, w, lz);
        let h = self.mul_hi(h, V::R(pow));
        let h = self.bit(Bit::Shr, h, V::K(2));
        let q = self.calc(Bin::Mul, e, V::K(1_741_647));
        let q = self.calc(Bin::Div, q, V::K(1 << 19));
        let q = self.calc(Bin::Sub, q, lz);
        let q = self.calc(Bin::Add, q, V::K(3));
        // Atılacak bit: 53 bit kalır, son bit 2^-1074'ün altına inmez.
        let (s, enough) = (self.tmp(), self.label());
        let bl = self.bit_len(h);
        let low = self.calc(Bin::Sub, V::K(-1074), q);
        self.put(Op::Wrap(Bin::Sub, s, bl, V::K(53)));
        self.put(Op::Br(Cc::Ge, V::R(s), low, enough));
        self.put(Op::Mov(s, low));
        self.put(Op::Label(enough));
        let s = V::R(s);
        self.put(Op::Br(Cc::Ge, s, V::K(64), zero));
        let s1 = self.calc(Bin::Sub, s, V::K(1));
        let half = self.bit(Bit::Shl, V::K(1), s1);
        let cut = self.set(Cc::Gt, V::R(g.dropped), ZERO);
        let wide = self.calc(Bin::Mul, cut, V::K(4));
        let hi = self.calc(Bin::Add, h, wide);
        let [lo, hi] = [(h, -1), (hi, 2)].map(|(x, by)| {
            let x = self.calc(Bin::Add, x, V::K(by));
            let x = self.calc(Bin::Add, x, half);
            self.bit(Bit::Shr, x, s)
        });
        let (m, sure) = (self.tmp(), self.label());
        self.put(Op::Mov(m, lo));
        self.put(Op::Br(Cc::E, lo, hi, sure));
        let kept = self.calc(Bin::Sub, V::R(g.n), V::R(g.dropped));
        let point = self.calc(Bin::Add, e, kept);
        let mid = self.calc(Bin::Mul, lo, V::K(2));
        let mid = self.calc(Bin::Add, mid, V::K(1));
        let mq = self.calc(Bin::Add, q, s1);
        let c = self.rt(Rt::Midpoint, vec![V::R(from), V::R(to), point, mid, mq]);
        // Ortanın üstündeyse ya da tam ortada ve m tekse yukarı.
        let odd = self.bit(Bit::And, lo, V::K(1));
        let c = self.calc(Bin::Add, c, odd);
        let up = self.set(Cc::Gt, c, ZERO);
        self.step(m, up);
        self.put(Op::Label(sure));
        let e2 = self.calc(Bin::Add, q, s);
        self.put(Op::Br(Cc::Gt, e2, V::K(971), over));
        // m = 2^53 ya da 2^52 (en küçük üs) üsse taşar.
        let r = self.calc(Bin::Add, e2, V::K(1074));
        let r = self.bit(Bit::Shl, r, V::K(52));
        let r = self.calc(Bin::Add, r, V::R(m));
        self.put(Op::Br(Cc::Ge, r, V::K(0x7ff << 52), over));
        let sign = self.bit(Bit::Shl, neg, V::K(63));
        let r = self.bit(Bit::Or, r, sign);
        self.put(Op::Ret(r, ZERO));
        self.put(Op::Label(zero));
        let sign = self.bit(Bit::Shl, neg, V::K(63));
        self.put(Op::Ret(sign, ZERO));
        self.put(Op::Label(over));
        self.put(Op::Ret(ZERO, OVERFLOW));
    }

    // ---- kesin karşılaştırma ----

    /// Büyük sayı = büyük sayı · f + add (f, add < 2^32; boş büyük sayıda add < 2^63).
    fn big_mul(&mut self, big: V, len: u32, f: V, add: V) {
        let (carry, i, top, cont) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(carry, add));
        self.put(Op::Mov(i, ZERO));
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        let l = self.limb(big, V::R(i));
        let x = self.load(l);
        let x = self.calc(Bin::Mul, x, f);
        let x = self.calc(Bin::Add, x, V::R(carry));
        let low = self.bit(Bit::And, x, V::K(0xffff_ffff));
        self.store(l, low);
        self.put(Op::Bit(Bit::Shr, carry, x, V::K(32)));
        self.step(i, V::K(1));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Lt, V::R(i), V::R(len), top));
        let (top, end) = (self.label(), self.label());
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(carry), ZERO, end));
        let low = self.bit(Bit::And, V::R(carry), V::K(0xffff_ffff));
        self.push_limb(big, len, low);
        self.put(Op::Bit(Bit::Shr, carry, V::R(carry), V::K(32)));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
    }

    /// Büyük sayı · base^n (base 2 ya da 5; n ≤ 0 ise değişmez).
    fn big_pow(&mut self, big: V, len: u32, base: i64, n: V) {
        let (k, f, top, more, end) = (self.tmp(), self.tmp(), self.label(), self.label(), self.label());
        self.put(Op::Mov(k, n));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Le, V::R(k), ZERO, end));
        self.put(Op::Mov(f, V::K(1)));
        self.put(Op::Label(more));
        self.put(Op::Wrap(Bin::Mul, f, V::R(f), V::K(base)));
        self.step(k, V::K(-1));
        let go = self.label();
        self.put(Op::Br(Cc::Le, V::R(k), ZERO, go));
        self.put(Op::Br(Cc::Le, V::R(f), V::K((u32::MAX as i64) / base), more));
        self.put(Op::Label(go));
        self.big_mul(big, len, V::R(f), ZERO);
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
    }

    /// Basamakların değeri (0,d1d2… · 10^point) ile m · 2^q'nun karşılaştırması: -1, 0, 1.
    pub fn midpoint_body(&mut self, from: V, to: V, point: V, m: V, q: V) {
        let [a, b] = [0, 1].map(|_| {
            let l = self.scratch(LIMBS);
            self.addr(l)
        });
        let [p, n, acc, f, rest, la, lb] = [(from), ZERO, ZERO, V::K(1), ZERO, ZERO, ZERO].map(|v| {
            let r = self.tmp();
            self.put(Op::Mov(r, v));
            r
        });
        let (top, next, more, done) = (self.label(), self.label(), self.label(), self.label());
        self.put(Op::Jmp(next));
        self.put(Op::Label(top));
        let c = self.byte(V::R(p));
        self.step(p, V::K(1));
        let d = self.calc(Bin::Sub, c, V::K(b'0' as i64));
        self.put(Op::Br(Cc::A, d, V::K(9), next));
        let any = self.bit(Bit::Or, d, V::R(n));
        self.put(Op::Br(Cc::E, any, ZERO, next));
        self.put(Op::Br(Cc::Lt, V::R(n), V::K(MAX_DIGITS), more));
        self.put(Op::Bit(Bit::Or, rest, V::R(rest), d));
        self.put(Op::Jmp(next));
        self.put(Op::Label(more));
        self.step(n, V::K(1));
        self.put(Op::Wrap(Bin::Mul, acc, V::R(acc), V::K(10)));
        self.step(acc, d);
        self.put(Op::Wrap(Bin::Mul, f, V::R(f), V::K(10)));
        self.put(Op::Br(Cc::Lt, V::R(f), V::K(1_000_000_000), next));
        self.big_mul(a, la, V::R(f), V::R(acc));
        self.put(Op::Mov(acc, ZERO));
        self.put(Op::Mov(f, V::K(1)));
        self.put(Op::Label(next));
        self.put(Op::Br(Cc::B, V::R(p), to, top));
        self.big_mul(a, la, V::R(f), V::R(acc));
        self.big_mul(b, lb, V::K(1), m);
        // a · 10^k ile b · 2^q: eksi üsler karşı tarafa geçer.
        let k = self.calc(Bin::Sub, point, V::R(n));
        let z = self.calc(Bin::Sub, k, q);
        for (base, e) in [(5, k), (2, z)] {
            self.big_pow(a, la, base, e);
            let e = self.calc(Bin::Sub, ZERO, e);
            self.big_pow(b, lb, base, e);
        }
        let (less, more, top) = (self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::Lt, V::R(la), V::R(lb), less));
        self.put(Op::Br(Cc::Gt, V::R(la), V::R(lb), more));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(la), ZERO, done));
        self.step(la, V::K(-1));
        let [x, y] = [a, b].map(|big| {
            let l = self.limb(big, V::R(la));
            self.load(l)
        });
        self.put(Op::Br(Cc::E, x, y, top));
        self.put(Op::Br(Cc::Lt, x, y, less));
        self.put(Op::Label(more));
        self.put(Op::Ret(V::K(1), ZERO));
        self.put(Op::Label(less));
        self.put(Op::Ret(V::K(-1), ZERO));
        self.put(Op::Label(done));
        let r = self.set(Cc::Ne, V::R(rest), ZERO);
        self.put(Op::Ret(r, ZERO));
    }
}
