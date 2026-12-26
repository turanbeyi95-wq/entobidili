//! Saat, bekleme, rastgele sayı. Rastgele üreteç sanal makineninkidir (xorshift64*); tohumu program başında işletim sisteminden gelir.

use super::ara::{Bin, Bit, FBin, Lower, Op, V};
use super::deger::{Loc, RNG, Rt, START};
use super::ondalik::num;
use super::x86::Cc;
use crate::kutuphane::imzalar::Native;
use crate::kutuphane::uygulama::RASTGELE_YOK;
use crate::tip::*;

const NANOSLEEP: i64 = 35;
const CLOCK_GETTIME: i64 = 228;
const GETRANDOM: i64 = 318;
const NANO: i64 = 1_000_000_000;

impl Lower<'_> {
    /// Saat ve rastgele yerleşikleri; tanınmayan yerleşikte `None`.
    pub fn clock_native(&mut self, n: Native, args: &[E], e: &E) -> Option<V> {
        let v = match n {
            Native::Simdi => self.rt(Rt::Clock(false), vec![]),
            Native::Sayac => self.rt(Rt::Clock(true), vec![]),
            Native::RastgeleOndalik => {
                let r = self.rt(Rt::Rand, vec![]);
                let (r, d) = (self.bit(Bit::Shr, r, V::K(11)), self.tmp_of(&Ty::Float));
                let f = self.int_to_float(r);
                self.put(Op::FBin(FBin::Mul, d, f, num(1.0 / (1u64 << 53) as f64)));
                return Some(V::R(d));
            }
            Native::Rastgele => {
                let (lo, hi) = self.two(args);
                let text = [("rastgele: alt sınır (", lo), (") üst sınırdan (", hi)]
                    .into_iter()
                    .flat_map(|(s, v)| [self.lit(s), super::ara::Piece::Int(v)]);
                let mut text: Vec<_> = text.collect();
                text.push(self.lit(") büyük olamaz"));
                let line = self.line(e.span);
                self.put(Op::PanicIf(Cc::Gt, lo, hi, text, line));
                return Some(self.rt(Rt::RandRange, vec![lo, hi]));
            }
            Native::GercekRastgele => {
                // Kurulduktan sonra 256 bayta kadar hiç bölünmez, beklemez (getrandom(2)).
                let t = self.scratch(1);
                let (at, n) = (self.addr(t), self.tmp());
                self.put(Op::Syscall(n, GETRANDOM, vec![at, V::K(8), V::K(0)]));
                let (text, line) = (self.lit(RASTGELE_YOK), self.line(e.span));
                self.put(Op::PanicIf(Cc::Ne, V::R(n), V::K(8), vec![text], line));
                return Some(self.load(Loc::Mem(at, 0)));
            }
            Native::Uyu => {
                let ms = self.expr(&args[0]);
                self.put(Op::Flush);
                self.rt(Rt::Sleep, vec![ms]);
                return Some(V::K(0));
            }
            _ => return None,
        };
        let d = self.tmp_of(&Ty::Float);
        self.put(Op::Mov(d, v));
        Some(V::R(d))
    }

    /// Saniye: Unix zamanı ya da program başından beri geçen süre.
    pub fn clock_body(&mut self, since_start: bool) {
        let t = self.scratch(2);
        let (at, x) = (self.addr(t), self.tmp());
        self.put(Op::Syscall(x, CLOCK_GETTIME, vec![V::K(since_start as i64), at]));
        let (mut s, mut n) = (self.load(Loc::Mem(at, 0)), self.load(Loc::Mem(at, 8)));
        if since_start {
            self.put(Op::HeapAddr(x));
            let from = Loc::Mem(V::R(x), 0).at(START);
            let (s0, n0) = (self.load(from), self.load(from.at(1)));
            s = self.calc(Bin::Sub, s, s0);
            let whole = self.calc(Bin::Mul, s, V::K(NANO));
            n = self.calc(Bin::Sub, n, n0);
            n = self.calc(Bin::Add, whole, n);
            s = V::K(0);
        }
        let (part, sum) = (self.tmp_of(&Ty::Float), self.tmp_of(&Ty::Float));
        let (s, n) = (self.int_to_float(s), self.int_to_float(n));
        self.put(Op::FBin(FBin::Div, part, n, num(NANO as f64)));
        self.put(Op::FBin(FBin::Add, sum, s, V::R(part)));
        self.put(Op::Ret(V::R(sum), V::K(0)));
    }

    pub fn sleep_body(&mut self, ms: V) {
        let (t, end) = (self.scratch(2), self.label());
        self.put(Op::Br(Cc::Le, ms, V::K(0), end));
        let (s, rest) = (self.calc(Bin::Div, ms, V::K(1000)), self.calc(Bin::Mod, ms, V::K(1000)));
        let ns = self.calc(Bin::Mul, rest, V::K(1_000_000));
        self.store(t, s);
        self.store(t.at(1), ns);
        let (at, d) = (self.addr(t), self.tmp());
        self.put(Op::Syscall(d, NANOSLEEP, vec![at, V::K(0)]));
        self.put(Op::Label(end));
    }

    /// 64 rastgele bit (`Vm::rand_u64`).
    pub fn rand_body(&mut self) {
        let (h, x, ok) = (self.tmp(), self.tmp(), self.label());
        self.put(Op::HeapAddr(h));
        let at = Loc::Mem(V::R(h), 0).at(RNG);
        let v = self.load(at);
        self.put(Op::Mov(x, v));
        // Üreteç sıfırdan çıkamaz.
        self.put(Op::Br(Cc::Ne, V::R(x), V::K(0), ok));
        self.put(Op::Mov(x, V::K(1)));
        self.put(Op::Label(ok));
        for (b, k) in [(Bit::Shr, 12), (Bit::Shl, 25), (Bit::Shr, 27)] {
            let y = self.bit(b, V::R(x), V::K(k));
            self.put(Op::Bit(Bit::Xor, x, V::R(x), y));
        }
        self.store(at, V::R(x));
        let r = self.calc(Bin::Mul, V::R(x), V::K(0x2545_F491_4F6C_DD1D));
        self.put(Op::Ret(r, V::K(0)));
    }

    /// [lo, hi] içinde yansız tam: aralığa yetecek kadar üst bit alınır, sığmayan atılıp yeniden çekilir (`Vm::rand_range`).
    pub fn rand_range_body(&mut self, lo: V, hi: V) {
        let (n, again, some) = (self.calc(Bin::Sub, hi, lo), self.label(), self.label());
        self.put(Op::Br(Cc::Ne, n, V::K(0), some));
        self.put(Op::Ret(lo, V::K(0)));
        self.put(Op::Label(some));
        let bits = self.bit_len(n);
        let drop = self.calc(Bin::Sub, V::K(64), bits);
        self.put(Op::Label(again));
        let r = self.rt(Rt::Rand, vec![]);
        let r = self.bit(Bit::Shr, r, drop);
        self.put(Op::Br(Cc::A, r, n, again));
        let v = self.calc(Bin::Add, lo, r);
        self.put(Op::Ret(v, V::K(0)));
    }

    /// `b.üs(e)`, e ≥ 0: (sonuç, taştı mı). Büyüklükler işaretsiz çarpılır, işaret sonda verilir.
    pub fn int_pow_body(&mut self, b: V, e: V) {
        let (m, r, k) = (self.tmp(), self.tmp(), self.tmp());
        let (pos, top, skip, done, over) = (self.label(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Mov(m, b));
        self.put(Op::Br(Cc::Ge, b, V::K(0), pos));
        self.put(Op::Wrap(Bin::Sub, m, V::K(0), b));
        self.put(Op::Label(pos));
        self.put(Op::Mov(r, V::K(1)));
        self.put(Op::Mov(k, e));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(k), V::K(0), done));
        let odd = self.bit(Bit::And, V::R(k), V::K(1));
        self.put(Op::Br(Cc::E, odd, V::K(0), skip));
        let hi = self.mul_hi(V::R(r), V::R(m));
        self.put(Op::Br(Cc::Ne, hi, V::K(0), over));
        self.put(Op::Wrap(Bin::Mul, r, V::R(r), V::R(m)));
        self.put(Op::Label(skip));
        self.put(Op::Bit(Bit::Shr, k, V::R(k), V::K(1)));
        self.put(Op::Br(Cc::E, V::R(k), V::K(0), done));
        // Kare en az bir kez daha çarpılacak: taşması sonucun taşmasıdır.
        let hi = self.mul_hi(V::R(m), V::R(m));
        self.put(Op::Br(Cc::Ne, hi, V::K(0), over));
        self.put(Op::Wrap(Bin::Mul, m, V::R(m), V::R(m)));
        self.put(Op::Jmp(top));
        self.put(Op::Label(done));
        // Eksi sonuç yalnız eksi taban ve tek üste; en küçük tam sığar.
        let odd = self.bit(Bit::And, e, V::K(1));
        let neg = self.label();
        let sign = self.bit(Bit::Shr, b, V::K(63));
        let minus = self.bit(Bit::And, sign, odd);
        self.put(Op::Br(Cc::Ne, minus, V::K(0), neg));
        self.put(Op::Br(Cc::Lt, V::R(r), V::K(0), over));
        self.put(Op::Ret(V::R(r), V::K(0)));
        self.put(Op::Label(neg));
        self.put(Op::Wrap(Bin::Sub, r, V::K(0), V::R(r)));
        self.put(Op::Br(Cc::Gt, V::R(r), V::K(0), over));
        self.put(Op::Ret(V::R(r), V::K(0)));
        self.put(Op::Label(over));
        self.put(Op::Ret(V::K(0), V::K(1)));
    }
}
