//! `sin`, `cos`, `tan`, `log`, ondalık `üs`: `crate::matematik`teki tek kaynaktan ara kod üretilir; sonuç sanal makineyle bitine kadar aynıdır.
//! Her yordam (`Sub`) bir yardımcıdır; kesin aşamanın çalışma alanı onu isteyenin çerçevesindedir (görevler de paylaşmaz).

use super::ara::{Bin, Bit, FBin, FCc, Lower, Op, V};
use super::deger::{FIX, Rt};
use super::ondalik::num;
use super::x86::Cc;
use crate::kutuphane::imzalar::Native;
use crate::matematik::{Mat, Sub, Table, WORK, run};
use crate::tip::*;

pub enum Cond {
    I(Cc, V, V),
    F(FCc, V, V),
}

impl Lower<'_> {
    pub fn math_native(&mut self, n: Native, args: &[E], e: &E) -> Option<V> {
        let (s, x) = match n {
            Native::Sin => (Sub::Sin, self.expr(&args[0])),
            Native::Cos => (Sub::Cos, self.expr(&args[0])),
            Native::Tan => (Sub::Tan, self.expr(&args[0])),
            Native::Log => {
                let (x, ok) = (self.expr(&args[0]), self.label());
                let text = vec![self.lit("log: sıfır ya da negatif sayının ("), self.float_piece(x), self.lit(") logaritması alınamaz")];
                self.put(Op::FBr(FCc::Le, x, num(0.0), false, ok));
                let line = self.line(e.span);
                self.put(Op::Panic(text, line));
                self.put(Op::Label(ok));
                (Sub::Log, x)
            }
            Native::MatUstel => (Sub::Expo, self.expr(&args[0])),
            Native::MatLog2 => (Sub::Log2, self.expr(&args[0])),
            Native::MatLog10 => (Sub::Log10, self.expr(&args[0])),
            Native::MatArcsin => (Sub::Asin, self.expr(&args[0])),
            Native::MatArccos => (Sub::Acos, self.expr(&args[0])),
            Native::Us | Native::MatAci => {
                let (x, y) = (self.operand(&args[0], &[&args[1]]), self.expr(&args[1]));
                let s = if n == Native::Us { Sub::Pow } else { Sub::Angle };
                return Some(self.rt(Rt::Math(s), vec![x, y]));
            }
            _ => return None,
        };
        Some(self.rt(Rt::Math(s), vec![x]))
    }

    pub fn math_body(&mut self, s: Sub) {
        let args: Vec<V> = (0..s.arity()).map(V::R).collect();
        let r = run(self, s, &args);
        self.put(Op::Ret(r, V::K(0)));
    }

    fn fnew(&mut self) -> u32 {
        self.tmp_of(&Ty::Float)
    }

    fn fop(&mut self, b: FBin, x: V, y: V) -> V {
        let d = self.fnew();
        self.put(Op::FBin(b, d, x, y));
        V::R(d)
    }

    /// Adres ve sabit sözcük: sabit sıra doğrudan komuta girer.
    fn word(&mut self, w: V, i: V) -> (V, i32) {
        if let V::K(k) = i {
            return (w, 8 * k as i32);
        }
        let d = self.tmp();
        self.put(Op::Lea(d, w, i));
        (V::R(d), 0)
    }
}

impl Mat for Lower<'_> {
    type F = V;
    type I = V;
    type C = Cond;
    type Fv = u32;
    type Iv = u32;

    fn f(&mut self, v: f64) -> V {
        num(v)
    }
    fn i(&mut self, v: i64) -> V {
        V::K(v)
    }
    fn fadd(&mut self, a: V, b: V) -> V {
        self.fop(FBin::Add, a, b)
    }
    fn fsub(&mut self, a: V, b: V) -> V {
        self.fop(FBin::Sub, a, b)
    }
    fn fmul(&mut self, a: V, b: V) -> V {
        self.fop(FBin::Mul, a, b)
    }
    fn fdiv(&mut self, a: V, b: V) -> V {
        self.fop(FBin::Div, a, b)
    }
    fn fabs(&mut self, a: V) -> V {
        let d = self.fnew();
        self.put(Op::FAbs(d, a));
        V::R(d)
    }
    fn fsqrt(&mut self, a: V) -> V {
        let d = self.fnew();
        self.put(Op::FSqrt(d, a));
        V::R(d)
    }
    fn add(&mut self, a: V, b: V) -> V {
        match (a, b) {
            (V::K(x), V::K(y)) => V::K(x.wrapping_add(y)),
            (V::K(0), v) | (v, V::K(0)) => v,
            _ => self.calc(Bin::Add, a, b),
        }
    }
    fn sub(&mut self, a: V, b: V) -> V {
        self.calc(Bin::Sub, a, b)
    }
    fn mul(&mut self, a: V, b: V) -> V {
        self.calc(Bin::Mul, a, b)
    }
    fn div(&mut self, a: V, b: V) -> V {
        let d = self.tmp();
        self.put(Op::Bin(Bin::Div, d, a, b, 0));
        V::R(d)
    }
    fn and(&mut self, a: V, b: V) -> V {
        self.bit(Bit::And, a, b)
    }
    fn or(&mut self, a: V, b: V) -> V {
        self.bit(Bit::Or, a, b)
    }
    fn xor(&mut self, a: V, b: V) -> V {
        self.bit(Bit::Xor, a, b)
    }
    fn shl(&mut self, a: V, n: V) -> V {
        self.bit(Bit::Shl, a, n)
    }
    fn shr(&mut self, a: V, n: V) -> V {
        self.bit(Bit::Shr, a, n)
    }
    fn bits(&mut self, a: V) -> V {
        let d = self.tmp();
        self.put(Op::Mov(d, a));
        V::R(d)
    }
    fn from_bits(&mut self, a: V) -> V {
        let d = self.fnew();
        self.put(Op::Mov(d, a));
        V::R(d)
    }
    fn to_f(&mut self, a: V) -> V {
        let d = self.fnew();
        self.put(Op::I2F(d, a));
        V::R(d)
    }
    fn to_i(&mut self, a: V) -> V {
        let d = self.tmp();
        self.put(Op::F2I(d, a));
        V::R(d)
    }
    fn flt(&mut self, a: V, b: V) -> Cond {
        Cond::F(FCc::Lt, a, b)
    }
    fn feq(&mut self, a: V, b: V) -> Cond {
        Cond::F(FCc::Eq, a, b)
    }
    fn lt(&mut self, a: V, b: V) -> Cond {
        Cond::I(Cc::Lt, a, b)
    }
    fn eq(&mut self, a: V, b: V) -> Cond {
        Cond::I(Cc::E, a, b)
    }
    fn bit(&mut self, c: Cond) -> V {
        let d = self.tmp();
        self.put(match c {
            Cond::I(cc, a, b) => Op::Set(cc, d, a, b),
            Cond::F(cc, a, b) => Op::FSet(cc, d, a, b),
        });
        V::R(d)
    }
    fn fvar(&mut self) -> u32 {
        self.fnew()
    }
    fn ivar(&mut self) -> u32 {
        self.tmp()
    }
    fn fget(&mut self, v: &u32) -> V {
        self.from_bits(V::R(*v))
    }
    fn fset(&mut self, v: &u32, x: V) {
        self.put(Op::Mov(*v, x));
    }
    fn get(&mut self, v: &u32) -> V {
        self.bits(V::R(*v))
    }
    fn set(&mut self, v: &u32, x: V) {
        self.put(Op::Mov(*v, x));
    }
    fn either(&mut self, c: Cond, yes: impl FnOnce(&mut Self), no: impl FnOnce(&mut Self)) {
        let (other, end) = (self.label(), self.label());
        self.put(match c {
            Cond::I(cc, a, b) => Op::Br(cc.not(), a, b, other),
            Cond::F(cc, a, b) => Op::FBr(cc, a, b, false, other),
        });
        yes(self);
        self.put(Op::Jmp(end));
        self.put(Op::Label(other));
        no(self);
        self.put(Op::Label(end));
    }
    fn count(&mut self, n: i64, mut body: impl FnMut(&mut Self, V)) {
        let (i, top) = (self.tmp(), self.label());
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Label(top));
        body(self, V::R(i));
        self.step(i, V::K(1));
        self.put(Op::Br(Cc::Lt, V::R(i), V::K(n), top));
    }
    fn upto(&mut self, n: V, mut body: impl FnMut(&mut Self, V)) {
        let (i, top, end) = (self.tmp(), self.label(), self.label());
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Br(Cc::Le, n, V::K(0), end));
        self.put(Op::Label(top));
        body(self, V::R(i));
        self.step(i, V::K(1));
        self.put(Op::Br(Cc::Lt, V::R(i), n, top));
        self.put(Op::Label(end));
    }
    fn item(&mut self, p: V, i: V) -> V {
        let ((at, o), d) = (self.word(p, i), self.fnew());
        self.put(Op::Load(d, at, o));
        V::R(d)
    }
    fn table(&mut self, t: Table, i: V) -> V {
        let (b, d) = (self.tmp(), self.tmp());
        self.put(Op::Table(b, t));
        let (at, o) = self.word(V::R(b), i);
        self.put(Op::Load(d, at, o));
        V::R(d)
    }
    fn work(&mut self) -> V {
        let r = self.f.fixed;
        self.f.regions.push((r, WORK));
        self.f.fixed += WORK;
        let d = self.tmp();
        self.put(Op::Addr(d, FIX + r));
        V::R(d)
    }
    fn load(&mut self, w: V, i: V) -> V {
        let ((at, o), d) = (self.word(w, i), self.tmp());
        self.put(Op::Load(d, at, o));
        V::R(d)
    }
    fn store(&mut self, w: V, i: V, v: V) {
        let (at, o) = self.word(w, i);
        self.put(Op::Store(at, o, v));
    }
    fn call(&mut self, s: Sub, args: &[V]) -> V {
        self.rt(Rt::Math(s), args.to_vec())
    }
}
