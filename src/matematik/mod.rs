//! `sin`, `cos`, `tan`, `log`, ondalık `üs`: doğru yuvarlanmış (gerçek değere en yakın ondalık; tam ortada çift olan).
//!
//! Her işlev bir kez, soyut işlemlerle (`Mat`) yazılır: sanal makine `Direct` ile doğrudan koşar, yerel derleme aynı kaynaktan
//! ara kod üretir (`yerel/matematik.rs`). Yalnız IEEE 754 temel işlemleri kullanılır; sonuç her makinede aynıdır.
//!
//! İki aşama: çift ondalıkla (h + l, bağıl hata < 2^-63) hızlı hesap; hata payı iki komşu ondalık arasında kalıyorsa (~1/1000)
//! 288 kesir bitli sabit noktalı kesin hesap, sonucun iki komşunun ortasının hangi yanında olduğunu söyler.

mod cizelge;
mod temel;
mod toplam;

use cizelge::*;
use std::cell::Cell;

/// Kesin aşamanın çalışma alanı (sözcük): on basamaklı sayılar ve çarpım.
pub const WORK: u32 = 120;
/// Sayı başına 32 bitlik basamak; sonuncusu tam kısım.
const N: i64 = 10;
const FRAC: i64 = 32 * (N - 1);
const M32: i64 = 0xffff_ffff;
const SIGN: i64 = i64::MIN;
const MANT: i64 = (1 << 52) - 1;
const ONE: i64 = 1 << 52;
const NAN: i64 = 0x7ff8 << 48;

// Çalışma alanındaki sayılar.
const T0: i64 = 0;
const T1: i64 = 10;
const T2: i64 = 20;
const T3: i64 = 30;
const T4: i64 = 40;
const T5: i64 = 50;
const T6: i64 = 60;
/// `Exp`, `Series` ve `Place`in kendi sayıları.
const E0: i64 = 80;
const E1: i64 = 90;
const PROD: i64 = 100;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Table {
    Sin,
    Exp,
    Log,
    TwoPi,
    HalfPi,
    Ln2,
    Ln10,
}

impl Table {
    pub const ALL: [Table; 7] = [Table::Sin, Table::Exp, Table::Log, Table::TwoPi, Table::HalfPi, Table::Ln2, Table::Ln10];

    pub fn words(self) -> &'static [u64] {
        match self {
            Table::Sin => &SINUS,
            Table::Exp => &USSEL,
            Table::Log => &LOGARITMA,
            Table::TwoPi => &IKI_PI,
            Table::HalfPi => &YARIM_PI,
            Table::Ln2 => &LN2,
            Table::Ln10 => &LN10,
        }
    }
}

/// Yordamlar. `Acos`a kadar olanlar dışarıya açıktır (bağımsız değişkenler ve sonuç ondalığın bitleri); kalanlar kesin aşamanındır.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sub {
    Sin,
    Cos,
    Tan,
    Log,
    Pow,
    // `temel.rs`
    Expo,
    Log2,
    Log10,
    /// (y, x)
    Angle,
    Asin,
    Acos,
    /// (|x|, alttaki komşu, 0 sin / 1 cos / 2 tan) → gerçek değer ortanın üstünde mi.
    SlowTrig,
    /// (x, ln x: h, l, alttaki komşu, taban: 0 e / 1 iki / 2 on)
    SlowLog,
    /// (x, y, orta M, orta üssü, ln x: h, l, y ln x): M · 2^e ile karşılaştırma; 2: tam ortada.
    SlowPow,
    /// (x, orta M, orta üssü)
    SlowExp,
    /// (alttaki komşu m, c, a, b): c + a cos m - b sin m > 0 mı.
    SlowAngle,
    /// (alan, hedef, M, e): M · 2^e.
    Place,
    /// (alan, a, b, hedef)
    Mul,
    /// (alan, a, b, hedef, çıkar mı)
    Add,
    /// (alan, a, küçük bölen)
    Div,
    /// (alan, a, hedef, sola bit)
    Shift,
    /// (alan, y², hedef, tek mi): sin y / y ya da cos y.
    Series,
    /// (alan, r, hedef): e^r, 0 ≤ r < 1,5.
    Exp,
    /// (alan, x, h, l, hedef): ln x, h + l yaklaşığından.
    BigLog,
    /// (öğeler, sayısı, d): toplamın d'de biri (`toplam.rs`).
    Sum,
    SlowSum,
}

impl Sub {
    pub fn arity(self) -> u32 {
        match self {
            Sub::Sin | Sub::Cos | Sub::Tan | Sub::Log | Sub::Expo | Sub::Log2 | Sub::Log10 | Sub::Asin | Sub::Acos => 1,
            Sub::Pow | Sub::Angle => 2,
            Sub::SlowTrig | Sub::SlowExp | Sub::Div | Sub::Exp | Sub::Sum | Sub::SlowSum => 3,
            Sub::SlowAngle | Sub::Place | Sub::Mul | Sub::Shift | Sub::Series => 4,
            Sub::SlowLog | Sub::Add | Sub::BigLog => 5,
            Sub::SlowPow => 7,
        }
    }
}

/// Soyut işlemler: `F` ondalık, `I` 64 bit (toplama ve çarpma denetimsiz), `C` koşul.
pub trait Mat: Sized {
    type F: Copy;
    type I: Copy;
    type C;
    type Fv;
    type Iv;

    fn f(&mut self, v: f64) -> Self::F;
    fn i(&mut self, v: i64) -> Self::I;
    fn fadd(&mut self, a: Self::F, b: Self::F) -> Self::F;
    fn fsub(&mut self, a: Self::F, b: Self::F) -> Self::F;
    fn fmul(&mut self, a: Self::F, b: Self::F) -> Self::F;
    fn fdiv(&mut self, a: Self::F, b: Self::F) -> Self::F;
    fn fabs(&mut self, a: Self::F) -> Self::F;
    fn fsqrt(&mut self, a: Self::F) -> Self::F;
    fn add(&mut self, a: Self::I, b: Self::I) -> Self::I;
    fn sub(&mut self, a: Self::I, b: Self::I) -> Self::I;
    fn mul(&mut self, a: Self::I, b: Self::I) -> Self::I;
    /// Eksi olmayan bölünen, artı bölen.
    fn div(&mut self, a: Self::I, b: Self::I) -> Self::I;
    fn and(&mut self, a: Self::I, b: Self::I) -> Self::I;
    fn or(&mut self, a: Self::I, b: Self::I) -> Self::I;
    fn xor(&mut self, a: Self::I, b: Self::I) -> Self::I;
    /// 0 ≤ kaydırma < 64; sağa kaydırma işaretsizdir.
    fn shl(&mut self, a: Self::I, n: Self::I) -> Self::I;
    fn shr(&mut self, a: Self::I, n: Self::I) -> Self::I;
    fn bits(&mut self, a: Self::F) -> Self::I;
    fn from_bits(&mut self, a: Self::I) -> Self::F;
    fn to_f(&mut self, a: Self::I) -> Self::F;
    /// Sıfıra doğru; sonuç sığmalıdır.
    fn to_i(&mut self, a: Self::F) -> Self::I;
    fn flt(&mut self, a: Self::F, b: Self::F) -> Self::C;
    fn feq(&mut self, a: Self::F, b: Self::F) -> Self::C;
    fn lt(&mut self, a: Self::I, b: Self::I) -> Self::C;
    fn eq(&mut self, a: Self::I, b: Self::I) -> Self::C;
    fn bit(&mut self, c: Self::C) -> Self::I;
    fn fvar(&mut self) -> Self::Fv;
    fn ivar(&mut self) -> Self::Iv;
    fn fget(&mut self, v: &Self::Fv) -> Self::F;
    fn fset(&mut self, v: &Self::Fv, x: Self::F);
    fn get(&mut self, v: &Self::Iv) -> Self::I;
    fn set(&mut self, v: &Self::Iv, x: Self::I);
    fn either(&mut self, c: Self::C, yes: impl FnOnce(&mut Self), no: impl FnOnce(&mut Self));
    /// i = 0..n (n ≥ 1).
    fn count(&mut self, n: i64, body: impl FnMut(&mut Self, Self::I));
    /// i = 0..n (n ≥ 0).
    fn upto(&mut self, n: Self::I, body: impl FnMut(&mut Self, Self::I));
    /// Dizinin i. öğesi.
    fn item(&mut self, p: Self::I, i: Self::I) -> Self::F;
    fn table(&mut self, t: Table, i: Self::I) -> Self::I;
    /// Bu yordamın çerçevesinde `WORK` sözcüklük alan.
    fn work(&mut self) -> Self::I;
    fn load(&mut self, w: Self::I, i: Self::I) -> Self::I;
    fn store(&mut self, w: Self::I, i: Self::I, v: Self::I);
    fn call(&mut self, s: Sub, args: &[Self::I]) -> Self::I;

    // ---- kısaltmalar ----

    fn addk(&mut self, a: Self::I, k: i64) -> Self::I {
        let k = self.i(k);
        self.add(a, k)
    }

    fn mulk(&mut self, a: Self::I, k: i64) -> Self::I {
        let k = self.i(k);
        self.mul(a, k)
    }

    fn andk(&mut self, a: Self::I, k: i64) -> Self::I {
        let k = self.i(k);
        self.and(a, k)
    }

    fn shlk(&mut self, a: Self::I, k: i64) -> Self::I {
        let k = self.i(k);
        self.shl(a, k)
    }

    fn shrk(&mut self, a: Self::I, k: i64) -> Self::I {
        let k = self.i(k);
        self.shr(a, k)
    }

    fn fmulk(&mut self, a: Self::F, k: f64) -> Self::F {
        let k = self.f(k);
        self.fmul(a, k)
    }

    fn faddk(&mut self, a: Self::F, k: f64) -> Self::F {
        let k = self.f(k);
        self.fadd(a, k)
    }

    fn ltk(&mut self, a: Self::I, k: i64) -> Self::C {
        let k = self.i(k);
        self.lt(a, k)
    }

    fn eqk(&mut self, a: Self::I, k: i64) -> Self::C {
        let k = self.i(k);
        self.eq(a, k)
    }

    fn fltk(&mut self, a: Self::F, k: f64) -> Self::C {
        let k = self.f(k);
        self.flt(a, k)
    }

    fn at(&mut self, w: Self::I, k: i64) -> Self::I {
        let k = self.i(k);
        self.load(w, k)
    }

    fn tablef(&mut self, t: Table, i: Self::I) -> Self::F {
        let b = self.table(t, i);
        self.from_bits(b)
    }

    /// Kesin aşamanın çağrısı: sayılar alandaki yerleriyle.
    fn big(&mut self, s: Sub, w: Self::I, args: &[i64]) {
        let mut a = vec![w];
        for k in args {
            a.push(self.i(*k));
        }
        self.call(s, &a);
    }
}

/// h + l
type Dd<M> = (<M as Mat>::F, <M as Mat>::F);

/// Toplam ve kesin kalanı; |a| ≥ |b| ya da a = 0.
fn fast_two_sum<M: Mat>(m: &mut M, a: M::F, b: M::F) -> Dd<M> {
    let s = m.fadd(a, b);
    let t = m.fsub(s, a);
    (s, m.fsub(b, t))
}

fn two_sum<M: Mat>(m: &mut M, a: M::F, b: M::F) -> Dd<M> {
    let s = m.fadd(a, b);
    let bb = m.fsub(s, a);
    let aa = m.fsub(s, bb);
    let (x, y) = (m.fsub(a, aa), m.fsub(b, bb));
    (s, m.fadd(x, y))
}

/// İki yarım (Dekker): |a| < 2^990.
fn split<M: Mat>(m: &mut M, a: M::F) -> Dd<M> {
    let c = m.fmulk(a, 134_217_729.0);
    let t = m.fsub(c, a);
    let h = m.fsub(c, t);
    (h, m.fsub(a, h))
}

/// Çarpım ve kesin kalanı.
fn two_prod<M: Mat>(m: &mut M, a: M::F, b: M::F) -> Dd<M> {
    let (sa, sb) = (split(m, a), split(m, b));
    prod_split(m, (a, sa), (b, sb))
}

/// `two_prod`, yarımları hazır.
fn prod_split<M: Mat>(m: &mut M, (a, (ah, al)): (M::F, Dd<M>), (b, (bh, bl)): (M::F, Dd<M>)) -> Dd<M> {
    let p = m.fmul(a, b);
    let mut e = m.fmul(ah, bh);
    e = m.fsub(e, p);
    for (x, y) in [(ah, bl), (al, bh), (al, bl)] {
        let t = m.fmul(x, y);
        e = m.fadd(e, t);
    }
    (p, e)
}

/// Kare ve kesin kalanı; |a|'nın yarımları.
fn square<M: Mat>(m: &mut M, a: M::F, (h, l): Dd<M>) -> Dd<M> {
    let p = m.fmul(a, a);
    let e = m.fmul(h, h);
    let e = m.fsub(e, p);
    let t = m.fmul(h, l);
    let t = m.fadd(t, t);
    let e = m.fadd(e, t);
    let t = m.fmul(l, l);
    (p, m.fadd(e, t))
}

/// Dd çarpım; bağıl hata ~2^-102.
fn dd_mul<M: Mat>(m: &mut M, a: Dd<M>, b: Dd<M>) -> Dd<M> {
    let (p, e) = two_prod(m, a.0, b.0);
    let (x, y) = (m.fmul(a.0, b.1), m.fmul(a.1, b.0));
    let t = m.fadd(x, y);
    let l = m.fadd(e, t);
    fast_two_sum(m, p, l)
}

/// Katsayılar en yüksek dereceden sabite.
fn poly<M: Mat>(m: &mut M, x: M::F, ks: &[f64]) -> M::F {
    let mut s = m.f(ks[0]);
    for k in &ks[1..] {
        s = m.fmul(s, x);
        s = m.faddk(s, *k);
    }
    s
}

/// Üsteki işaret, |x|.
fn unsign<M: Mat>(m: &mut M, x: M::I) -> (M::I, M::I) {
    (m.andk(x, SIGN), m.andk(x, i64::MAX))
}

/// h + l'nin doğru yuvarlanışı: hata payı sonucu değiştirmiyorsa hemen; değiştiriyorsa iki komşunun alttakiyle `slow`.
fn round<M: Mat>(m: &mut M, (h, l): Dd<M>, err: M::F, slow: impl FnOnce(&mut M, M::I) -> M::I) -> M::I {
    let (dn, up) = (m.fsub(l, err), m.fadd(l, err));
    let (a, b) = (m.fadd(h, dn), m.fadd(h, up));
    let r = m.ivar();
    let ia = m.bits(a);
    m.set(&r, ia);
    let same = m.feq(a, b);
    m.either(
        same,
        |_| {},
        |m| {
            let ib = m.bits(b);
            let ((s, x), (_, y)) = (unsign(m, ia), unsign(m, ib));
            // İki komşu: küçüğü, bitlerin küçüğüdür.
            let lo = m.ivar();
            m.set(&lo, x);
            let c = m.lt(y, x);
            m.either(c, |m| m.set(&lo, y), |_| {});
            let lo = m.get(&lo);
            let above = slow(m, lo);
            let v = m.add(lo, above);
            let v = m.or(v, s);
            m.set(&r, v);
        },
    );
    m.get(&r)
}

/// Ondalık (artı, normal) → M (gizli bitle) ve üs: M · 2^e.
fn unpack<M: Mat>(m: &mut M, x: M::I) -> (M::I, M::I) {
    let e = m.shrk(x, 52);
    let e = m.addk(e, -1075);
    let f = m.andk(x, MANT);
    (m.or_one(f), e)
}

trait OrOne: Mat {
    fn or_one(&mut self, f: Self::I) -> Self::I {
        let one = self.i(ONE);
        self.or(f, one)
    }
}
impl<M: Mat> OrOne for M {}

/// Bir ondalıkla üstteki komşusunun ortası.
fn middle<M: Mat>(m: &mut M, lo: M::I) -> (M::I, M::I) {
    let (f, e) = unpack(m, lo);
    let f = m.shlk(f, 1);
    (m.addk(f, 1), m.addk(e, -1))
}

// ---- trigonometri ----

/// |x| = k · π/128 + y, |y| ≤ π/256 (yaklaşık).
fn reduce<M: Mat>(m: &mut M, x: M::F) -> (M::I, Dd<M>) {
    let (k, h, l) = (m.ivar(), m.fvar(), m.fvar());
    let near = m.fltk(x, 131_072.0);
    m.either(
        near,
        |m| {
            // k < 2^23: ilk üç parçayla çarpım kesin; ilk çıkarma da kesin.
            const BIG: f64 = 6_755_399_441_055_744.0;
            let t = m.fmulk(x, ADIM_TERS);
            let t = m.faddk(t, BIG);
            let ki = m.bits(t);
            let ki = m.addk(ki, -(BIG.to_bits() as i64));
            m.set(&k, ki);
            let kd = m.faddk(t, -BIG);
            let a = m.fmulk(kd, -ADIM1);
            let a = m.fadd(x, a);
            let b = m.fmulk(kd, -ADIM2);
            let c = m.fmulk(kd, -ADIM3);
            let d = m.fmulk(kd, -ADIM4);
            let (s, e) = two_sum(m, a, b);
            let (t, f) = two_sum(m, e, c);
            let (s, t) = two_sum(m, s, t);
            let d = m.fadd(f, d);
            let t = m.fadd(t, d);
            let (s, t) = fast_two_sum(m, s, t);
            m.fset(&h, s);
            m.fset(&l, t);
        },
        |m| {
            let b = m.bits(x);
            let r = turns::<M, 6>(m, b);
            // İlk altı kesir biti adımı, kalanı adım içindeki yeri verir; yarımdan büyükse sonraki adımdan geriye.
            let hi = m.shrk(r[4], 26);
            let q = m.shlk(r[5], 6);
            let ki = m.or(q, hi);
            let half = m.shrk(r[4], 25);
            let half = m.andk(half, 1);
            let ki = m.add(ki, half);
            m.set(&k, ki);
            let c = m.andk(r[4], (1 << 26) - 1);
            let back = m.shlk(half, 26);
            let c = m.sub(c, back);
            let mut d = Vec::new();
            for (j, v) in [c, r[3], r[2], r[1], r[0]].into_iter().enumerate() {
                let v = m.to_f(v);
                d.push(m.fmulk(v, 0.5f64.powi(26 + 32 * j as i32)));
            }
            let (s, e) = two_sum(m, d[0], d[1]);
            let (t, f) = two_sum(m, e, d[2]);
            let (s, t) = two_sum(m, s, t);
            let u = m.fadd(d[3], d[4]);
            let u = m.fadd(f, u);
            let t = m.fadd(t, u);
            let y = fast_two_sum(m, s, t);
            let step = (m.f(ADIM_H), m.f(ADIM_L));
            let (s, t) = dd_mul(m, y, step);
            m.fset(&h, s);
            m.fset(&l, t);
        },
    );
    (m.get(&k), (m.fget(&h), m.fget(&l)))
}

/// |x| · 2/π (bitleriyle, x ≥ 2^-28) mod 4: 32 bitlik L basamak, sonuncusu tam kısım.
fn turns<M: Mat, const L: usize>(m: &mut M, x: M::I) -> [M::I; L] {
    let (f, e) = unpack(m, x);
    let e = m.addk(e, 128);
    let (a, b) = (m.shrk(e, 5), m.andk(e, 31));
    let (lo, hi) = (m.andk(f, M32), m.shrk(f, 32));
    let (lo, hi) = (m.shl(lo, b), m.shl(hi, b));
    let c = m.shrk(lo, 32);
    let hi = m.add(hi, c);
    let u = [m.andk(lo, M32), m.andk(hi, M32), m.shrk(hi, 32)];
    let zero = m.i(0);
    let mut r = [zero; L];
    // Ağırlığı 2^32j olan basamak: Σ u[k] · p[k + a - 4 - j]; çizelgenin başında dört sıfır var.
    let p: Vec<M::I> = (0..L as i64 + 2)
        .map(|k| {
            let i = m.addk(a, k);
            m.table(Table::TwoPi, i)
        })
        .collect();
    for (k, u) in u.into_iter().enumerate() {
        let mut carry = zero;
        for (j, r) in r.iter_mut().enumerate() {
            let t = m.mul(u, p[k + L - 1 - j]);
            let t = m.add(t, *r);
            let t = m.add(t, carry);
            *r = m.andk(t, M32);
            carry = m.shrk(t, 32);
        }
    }
    r[L - 1] = m.andk(r[L - 1], 3);
    r
}

/// sin(y), cos(y) - 1 (y küçük) ve bunlarla q. çeyrekteki sinüs.
struct Kernel<M: Mat> {
    j: M::I,
    sin: Dd<M>,
    /// `sin.0`ın yarımları.
    half: Dd<M>,
    cosm1: M::F,
    cosm1_low: M::F,
}

fn kernel<M: Mat>(m: &mut M, k: M::I, y: Dd<M>) -> Kernel<M> {
    let j = m.andk(k, 63);
    let half = split(m, y.0);
    let (q, ql) = square(m, y.0, half);
    let p = poly(m, q, &[1.0 / 362_880.0, -1.0 / 5040.0, 1.0 / 120.0, -1.0 / 6.0]);
    let c = m.fmul(y.0, q);
    let c = m.fmul(c, p);
    let sl = m.fadd(y.1, c);
    let p = poly(m, q, &[1.0 / 40_320.0, -1.0 / 720.0, 1.0 / 24.0]);
    let c = m.fmul(q, q);
    let c = m.fmul(c, p);
    let t = m.fmul(y.0, y.1);
    let ql = m.fmulk(ql, 0.5);
    let t = m.fadd(t, ql);
    let cosm1_low = m.fsub(c, t);
    let cosm1 = m.fmulk(q, -0.5);
    Kernel { j, sin: (y.0, sl), half, cosm1, cosm1_low }
}

/// sin(q · π/2 + j · π/128 + y), işaretiyle.
fn quadrant<M: Mat>(m: &mut M, kr: &Kernel<M>, q: M::I) -> Dd<M> {
    let odd = m.andk(q, 1);
    // sin: S cos y + C sin y; cos: C cos y - S sin y.
    let t = m.mulk(kr.j, -2);
    let t = m.addk(t, 64);
    let t = m.mul(odd, t);
    let ia = m.add(kr.j, t);
    let ib = m.mulk(ia, -1);
    let ib = m.addk(ib, 64);
    let neg = m.shlk(q, 62);
    let neg = m.andk(neg, SIGN);
    let flip = m.shlk(odd, 63);
    let flip = m.xor(flip, neg);
    let mut read = |i: M::I, s: M::I| {
        let i = m.shlk(i, 1);
        let i1 = m.addk(i, 1);
        let (h, l) = (m.table(Table::Sin, i), m.table(Table::Sin, i1));
        let (h, l) = (m.xor(h, s), m.xor(l, s));
        (m.from_bits(h), m.from_bits(l))
    };
    let (a, b) = (read(ia, neg), read(ib, flip));
    let sb = split(m, b.0);
    let (p, pe) = prod_split(m, (b.0, sb), (kr.sin.0, kr.half));
    // Kalansız çarpım yetmez: |cos y - 1| 2^-13,6'ya varır, yuvarlaması payın yarısını yerdi.
    let (u, ue) = two_prod(m, a.0, kr.cosm1);
    // j = 0'da a sıfırdır; değilse |a| > |p|.
    let (s, e) = two_sum(m, a.0, p);
    let (s, e2) = two_sum(m, s, u);
    let mut low = m.fadd(e, e2);
    for t in [pe, ue, a.1] {
        low = m.fadd(low, t);
    }
    for (x, y) in [(b.0, kr.sin.1), (b.1, kr.sin.0), (a.0, kr.cosm1_low)] {
        let t = m.fmul(x, y);
        low = m.fadd(low, t);
    }
    fast_two_sum(m, s, low)
}

/// Yuvarlama payı: |h| · bağıl + mutlak (sadeleştirmenin payı).
fn margin<M: Mat>(m: &mut M, h: M::F, rel: f64, abs: f64) -> M::F {
    let a = m.fabs(h);
    let a = m.fmulk(a, rel);
    m.faddk(a, abs)
}

/// sin, cos ya da tan |x| (2^-27 ≤ |x| < ∞), payı ve kesin aşamadaki sırası.
fn trig_dd<M: Mat>(m: &mut M, which: Sub, ax: M::I) -> (Dd<M>, M::F, i64) {
    let v = m.from_bits(ax);
    let (k, y) = reduce(m, v);
    let kr = kernel(m, k, y);
    let q = m.shrk(k, 6);
    let q1 = m.addk(q, 1);
    let abs = 2f64.powi(-122);
    match which {
        Sub::Sin | Sub::Cos => {
            let cos = which == Sub::Cos;
            let v = quadrant(m, &kr, if cos { q1 } else { q });
            (v, margin(m, v.0, 2f64.powi(-65), abs), cos as i64)
        }
        _ => {
            let (s, c) = (quadrant(m, &kr, q), quadrant(m, &kr, q1));
            let v = dd_div(m, s, c);
            // y'nin mutlak payı tan'da 1 + tan² ile büyür.
            let t = m.fmul(v.0, v.0);
            let t = m.fmulk(t, abs);
            let e = margin(m, v.0, 2f64.powi(-64), abs);
            (v, m.fadd(e, t), 2)
        }
    }
}

fn trig<M: Mat>(m: &mut M, which: Sub, x: M::I) -> M::I {
    let r = m.ivar();
    let (sign, ax) = unsign(m, x);
    let cos = which == Sub::Cos;
    let small = m.ltk(ax, 0x3e4 << 52);
    m.either(
        small,
        // |x| < 2^-27: sin ve tan x'e, cos 1'e yuvarlanır.
        |m| {
            let v = if cos { m.i(0x3ff << 52) } else { x };
            m.set(&r, v);
        },
        |m| {
            let big = m.ltk(ax, 0x7ff << 52);
            m.either(
                big,
                |m| {
                    let (v, err, kind) = trig_dd(m, which, ax);
                    let v = round(m, v, err, |m, lo| {
                        let kind = m.i(kind);
                        m.call(Sub::SlowTrig, &[ax, lo, kind])
                    });
                    let v = if cos { v } else { m.xor(v, sign) };
                    m.set(&r, v);
                },
                |m| {
                    let v = m.i(NAN);
                    m.set(&r, v);
                },
            );
        },
    );
    m.get(&r)
}

fn dd_div<M: Mat>(m: &mut M, a: Dd<M>, b: Dd<M>) -> Dd<M> {
    let q = m.fdiv(a.0, b.0);
    let (p, e) = two_prod(m, q, b.0);
    let r = m.fsub(a.0, p);
    let r = m.fsub(r, e);
    let r = m.fadd(r, a.1);
    let t = m.fmul(q, b.1);
    let r = m.fsub(r, t);
    let l = m.fdiv(r, b.0);
    fast_two_sum(m, q, l)
}

fn slow_trig<M: Mat>(m: &mut M, x: M::I, lo: M::I, kind: M::I) -> M::I {
    let w = m.work();
    let r = turns::<M, 12>(m, x);
    let half = m.shrk(r[10], 31);
    // T0: çeyreğin en yakın ucuna uzaklık (kesir kısmı, gerekirse 1'den çıkarılmış).
    for k in 0..N {
        let at = m.i(T1 + k);
        let v = if k == N - 1 { m.i(0) } else { r[2 + k as usize] };
        m.store(w, at, v);
        let at = m.i(T0 + k);
        let v = if k == N - 1 { half } else { m.i(0) };
        m.store(w, at, v);
    }
    // half ? 1 - F : F
    let c = m.eqk(half, 0);
    m.either(c, |m| m.big(Sub::Add, w, &[T1, T0, T0, 0]), |m| m.big(Sub::Add, w, &[T0, T1, T0, 1]));
    copy_table(m, w, Table::HalfPi, T1);
    m.big(Sub::Mul, w, &[T0, T1, T2]);
    let odd = m.xor(r[11], half);
    let odd = m.andk(odd, 1);
    // Tek çeyrekte sinüsle kosinüs yer değiştirir.
    let one = m.i(1);
    sin_cos(m, w);
    let tan = m.eqk(kind, 2);
    let (f, e) = middle(m, lo);
    let res = m.ivar();
    // `num`: karşılaştırılan sayının yeri.
    let place = |m: &mut M, odd: M::I| {
        let t = m.mulk(odd, T5 - T4);
        m.addk(t, T4)
    };
    m.either(
        tan,
        |m| {
            // sin > orta · cos; orta · 2^(e+60) kaydırılır ki basamak yitmesin.
            let num = place(m, odd);
            let other = m.xor(odd, one);
            let den = place(m, other);
            let (t0, t1, t6) = (m.i(T0), m.i(T1), m.i(T6));
            let scale = m.i(-60);
            m.call(Sub::Place, &[w, t0, f, scale]);
            m.call(Sub::Mul, &[w, t0, den, t1]);
            let s = m.addk(e, 60);
            let neg = m.ltk(s, 0);
            m.either(
                neg,
                |m| {
                    m.call(Sub::Shift, &[w, t1, t0, s]);
                    m.call(Sub::Add, &[w, num, t0, t6, one]);
                },
                |m| {
                    let s = m.mulk(s, -1);
                    m.call(Sub::Shift, &[w, num, t0, s]);
                    m.call(Sub::Add, &[w, t0, t1, t6, one]);
                },
            );
        },
        |m| {
            let t = m.xor(odd, kind);
            let num = place(m, t);
            let (t0, t6) = (m.i(T0), m.i(T6));
            m.call(Sub::Place, &[w, t0, f, e]);
            m.call(Sub::Add, &[w, num, t0, t6, one]);
        },
    );
    let s = negative(m, w, T6);
    let v = m.xor(s, one);
    m.set(&res, v);
    m.get(&res)
}

/// T4 = sin y, T5 = cos y; y = T2, 0 ≤ y ≤ π/4 (T3 bozulur).
fn sin_cos<M: Mat>(m: &mut M, w: M::I) {
    let (t3, t5, one, zero) = (m.i(T3), m.i(T5), m.i(1), m.i(0));
    m.big(Sub::Mul, w, &[T2, T2, T3]);
    m.call(Sub::Series, &[w, t3, t5, one]);
    m.big(Sub::Mul, w, &[T5, T2, T4]);
    m.call(Sub::Series, &[w, t3, t5, zero]);
}

// ---- logaritma ve üs ----

/// x = 2^k · z, z ∈ [0,703125; 1,40625): (z, k). x artı, sonlu.
fn normalize<M: Mat>(m: &mut M, x: M::I) -> (M::I, M::I) {
    let (b, adj) = (m.ivar(), m.ivar());
    m.set(&b, x);
    let z = m.i(-1100);
    m.set(&adj, z);
    let sub = m.ltk(x, ONE);
    m.either(
        sub,
        |m| {
            let f = m.from_bits(x);
            let f = m.fmulk(f, 2f64.powi(54));
            let f = m.bits(f);
            m.set(&b, f);
            let z = m.i(-1154);
            m.set(&adj, z);
        },
        |_| {},
    );
    let (b, adj) = (m.get(&b), m.get(&adj));
    let t = m.addk(b, (1100i64 << 52).wrapping_sub(0.703125f64.to_bits() as i64));
    let k = m.shrk(t, 52);
    let s = m.addk(k, -1100);
    let s = m.shlk(s, 52);
    (m.sub(b, s), m.add(k, adj))
}

/// `log_dd`nin mutlak payı. 1 dolayında (|h| < 2^-8) bağıl 2^-65; uzakta hata r³/3 teriminin yuvarlamasıdır (r³/3 < 2^-23,7;
/// ~2,5 yarım basamak ve toplama: < 2^-74,5), düşük terimlerin payı |h| · 2^-96'nın altında.
fn log_error<M: Mat>(m: &mut M, h: M::F) -> M::F {
    let e = m.fvar();
    let a = m.fabs(h);
    let near = m.fltk(a, 1.0 / 256.0);
    m.either(
        near,
        |m| {
            let v = m.fmulk(a, 2f64.powi(-65));
            m.fset(&e, v);
        },
        |m| {
            let v = m.fmulk(a, 2f64.powi(-96));
            let v = m.faddk(v, 2f64.powi(-73));
            m.fset(&e, v);
        },
    );
    m.fget(&e)
}

/// ln x (artı, sonlu); hata `log_error`da.
fn log_dd<M: Mat>(m: &mut M, x: M::I) -> Dd<M> {
    let (z, k) = normalize(m, x);
    let z = m.from_bits(z);
    let i = m.fmulk(z, 128.0);
    let i = m.faddk(i, 0.5);
    let i = m.to_i(i);
    let i = m.addk(i, -90);
    let i = m.mulk(i, 3);
    let (i1, i2) = (m.addk(i, 1), m.addk(i, 2));
    let (c, th, tl) = (m.tablef(Table::Log, i), m.tablef(Table::Log, i1), m.tablef(Table::Log, i2));
    // r = z · c - 1, |r| < 2^-7.
    let (p, e) = two_prod(m, z, c);
    let p = m.faddk(p, -1.0);
    let (r, rl) = two_sum(m, p, e);
    let half = split(m, r);
    let (q, ql) = square(m, r, half);
    let h = m.fmulk(q, -0.5);
    let (u, ul) = fast_two_sum(m, r, h);
    let p = poly(m, r, &[-1.0 / 10.0, 1.0 / 9.0, -1.0 / 8.0, 1.0 / 7.0, -1.0 / 6.0, 1.0 / 5.0, -1.0 / 4.0, 1.0 / 3.0]);
    let c3 = m.fmul(r, q);
    let c3 = m.fmul(c3, p);
    let t = m.fmulk(ql, -0.5);
    let ul = m.fadd(ul, t);
    let t = m.fmul(r, rl);
    let t = m.fsub(rl, t);
    let ul = m.fadd(ul, t);
    let ul = m.fadd(ul, c3);
    let kd = m.to_f(k);
    let a = m.fmulk(kd, LN2_H);
    let (s, e1) = two_sum(m, a, th);
    let (s, e2) = two_sum(m, s, u);
    let t = m.fmulk(kd, LN2_L);
    let mut low = m.fadd(e1, e2);
    low = m.fadd(low, t);
    low = m.fadd(low, tl);
    low = m.fadd(low, ul);
    fast_two_sum(m, s, low)
}

/// x > 0 (çağıran denetler); +∞ ve sayı değil kendisidir.
fn log<M: Mat>(m: &mut M, x: M::I) -> M::I {
    let r = m.ivar();
    let fin = m.ltk(x, 0x7ff << 52);
    m.either(
        fin,
        |m| {
            let (h, l) = log_dd(m, x);
            let err = log_error(m, h);
            let v = round(m, (h, l), err, |m, lo| {
                let (h, l, kind) = (m.bits(h), m.bits(l), m.i(0));
                m.call(Sub::SlowLog, &[x, h, l, lo, kind])
            });
            m.set(&r, v);
        },
        |m| m.set(&r, x),
    );
    m.get(&r)
}

/// x'in logaritması (mutlak değeri) ortanın üstünde mi; 2 ve 10 tabanında orta, tabanın doğal logaritmasıyla çarpılır.
fn slow_log<M: Mat>(m: &mut M, x: M::I, h: M::I, l: M::I, lo: M::I, kind: M::I) -> M::I {
    let w = m.work();
    let (t4, t5) = (m.i(T4), m.i(T5));
    m.call(Sub::BigLog, &[w, x, h, l, t4]);
    let (f, e) = middle(m, lo);
    m.call(Sub::Place, &[w, t5, f, e]);
    let c = m.eqk(kind, 0);
    m.either(
        c,
        |_| {},
        |m| {
            let c = m.eqk(kind, 1);
            m.either(c, |m| copy_table(m, w, Table::Ln2, T1), |m| copy_table(m, w, Table::Ln10, T1));
            m.big(Sub::Mul, w, &[T5, T1, T2]);
            let (t2, s) = (m.i(T2), m.i(0));
            m.call(Sub::Shift, &[w, t2, t5, s]);
        },
    );
    let neg = m.shrk(h, 63);
    let c = m.eqk(neg, 0);
    m.either(c, |m| m.big(Sub::Add, w, &[T4, T5, T6, 1]), |m| m.big(Sub::Add, w, &[T4, T5, T6, 0]));
    let s = negative(m, w, T6);
    let v = m.xor(s, neg);
    let one = m.i(1);
    m.xor(v, one)
}

/// 2^k · (h + l) = e^(th + tl); h ∈ (0,99; 2).
fn exp_dd<M: Mat>(m: &mut M, (th, tl): Dd<M>) -> (M::I, Dd<M>) {
    const BIG: f64 = 6_755_399_441_055_744.0;
    let t = m.fmulk(th, LN2_64_TERS);
    let t = m.faddk(t, BIG);
    let ki = m.bits(t);
    let ki = m.addk(ki, -(BIG.to_bits() as i64));
    let kd = m.faddk(t, -BIG);
    let a = m.fmulk(kd, -LN2_64_1);
    let a = m.fadd(th, a);
    let b = m.fmulk(kd, -LN2_64_2);
    let c = m.fmulk(kd, -LN2_64_3);
    let (r, e) = two_sum(m, a, b);
    let c = m.fadd(c, tl);
    let rl = m.fadd(e, c);
    let (r, rl) = fast_two_sum(m, r, rl);
    // e^r - 1 = r + r²/2 + r³/6 + …
    let hr = split(m, r);
    let (q, ql) = square(m, r, hr);
    let half = m.fmulk(q, 0.5);
    let (p, pl) = fast_two_sum(m, r, half);
    let c = poly(m, r, &[1.0 / 5040.0, 1.0 / 720.0, 1.0 / 120.0, 1.0 / 24.0, 1.0 / 6.0]);
    let c3 = m.fmul(r, q);
    let c3 = m.fmul(c3, c);
    let ql = m.fmulk(ql, 0.5);
    let t = m.fmul(r, rl);
    let t = m.fadd(t, rl);
    let pl = m.fadd(pl, ql);
    let pl = m.fadd(pl, t);
    let pl = m.fadd(pl, c3);
    // Eksi k için de 64'ün katı ve artanı.
    let j = m.andk(ki, 63);
    let t = m.sub(ki, j);
    let t = m.addk(t, 1 << 20);
    let t = m.shrk(t, 6);
    let k = m.addk(t, -(1 << 14));
    let j = m.shlk(j, 1);
    let j1 = m.addk(j, 1);
    let (eh, el) = (m.tablef(Table::Exp, j), m.tablef(Table::Exp, j1));
    let (u, ue) = two_prod(m, eh, p);
    let (s, e) = fast_two_sum(m, eh, u);
    let mut low = m.fadd(e, ue);
    low = m.fadd(low, el);
    for (x, y) in [(eh, pl), (el, p)] {
        let t = m.fmul(x, y);
        low = m.fadd(low, t);
    }
    (k, fast_two_sum(m, s, low))
}

/// v · 2^k; ara sonuç taşmasın diye iki adımda. |k| ≤ 1100.
fn scale<M: Mat>(m: &mut M, v: M::F, k: M::I) -> M::F {
    let t = m.addk(k, 2000);
    let a = m.shrk(t, 1);
    let b = m.sub(t, a);
    let mut v = v;
    for k in [a, b] {
        let e = m.addk(k, 23);
        let e = m.shlk(e, 52);
        let e = m.from_bits(e);
        v = m.fmul(v, e);
    }
    v
}

fn pow<M: Mat>(m: &mut M, x: M::I, y: M::I) -> M::I {
    let r = m.ivar();
    let one = 0x3ff << 52;
    let inf = 0x7ff << 52;
    let ((sx, ax), (sy, ay)) = (unsign(m, x), unsign(m, y));
    // Tabanı 1 ya da üssü 0 olan her zaman 1 (sayı değil ile de).
    let (a, b) = (m.eqk(x, one), m.eqk(ay, 0));
    let (a, b) = (m.bit(a), m.bit(b));
    let t = m.or(a, b);
    let trivial = m.eqk(t, 1);
    m.either(
        trivial,
        |m| {
            let v = m.i(one);
            m.set(&r, v);
        },
        |m| {
            let k = m.i(inf);
            let (a, b) = (m.lt(k, ax), m.lt(k, ay));
            let (a, b) = (m.bit(a), m.bit(b));
            // Eksi taban: üs tam ise sonuç gerçek, tek ise eksi.
            let parity = parity(m, ay);
            let bad = m.ivar();
            let t = m.or(a, b);
            m.set(&bad, t);
            // Sonsuz üs çift sayılır; −∞ ve −0 tabanı tam olmayan üsle de gerçektir.
            let (neg, frac) = (m.eqk(sx, SIGN), m.eqk(parity, 2));
            let (neg, frac) = (m.bit(neg), m.bit(frac));
            let (pos, fin) = (m.ltk(ax, 1), m.ltk(ax, inf));
            let (zero, fin) = (m.bit(pos), m.bit(fin));
            let t2 = m.and(neg, frac);
            let real = m.sub(fin, zero);
            let t2 = m.and(t2, real);
            let t = m.or(t, t2);
            let odd = m.andk(parity, 1);
            let sign = m.shlk(odd, 63);
            let sign = m.and(sign, sx);
            let bad = m.eqk(t, 1);
            m.either(
                bad,
                |m| {
                    let v = m.i(NAN);
                    m.set(&r, v);
                },
                |m| {
                    let up = m.ivar();
                    // Sınır değerleri: taban 0, ∞, ±1 ya da çok büyük üs. `up`: 0 → 0, 1 → ∞, 2 → 1, 3 → hesap.
                    let v = m.i(3);
                    m.set(&up, v);
                    // y > 0 ile taban > 1 aynı yönse büyür.
                    let ypos = m.eqk(sy, 0);
                    let ypos = m.bit(ypos);
                    let k = m.i(one);
                    let above = m.lt(k, ax);
                    let above = m.bit(above);
                    let grow = m.xor(ypos, above);
                    let grow = m.xor1(grow);
                    let huge = m.ltk(ay, 0x43f << 52);
                    m.either(huge, |_| {}, |m| m.set(&up, grow));
                    let c = m.eqk(real, 1);
                    m.either(c, |_| {}, |m| m.set(&up, grow));
                    let c = m.eqk(ax, one);
                    m.either(
                        c,
                        |m| {
                            let v = m.i(2);
                            m.set(&up, v);
                        },
                        |_| {},
                    );
                    let tiny = m.ltk(ay, 0x3b0 << 52);
                    let tiny = m.bit(tiny);
                    let t = m.and(tiny, real);
                    let c = m.eqk(t, 1);
                    m.either(
                        c,
                        |m| {
                            let v = m.i(2);
                            m.set(&up, v);
                        },
                        |_| {},
                    );
                    let up = m.get(&up);
                    let c = m.eqk(up, 3);
                    m.either(
                        c,
                        |m| {
                            let v = pow_core(m, ax, y);
                            m.set(&r, v);
                        },
                        |m| {
                            let v = m.i(inf);
                            let v = m.mul(v, up);
                            m.set(&r, v);
                            let c = m.eqk(up, 2);
                            m.either(
                                c,
                                |m| {
                                    let v = m.i(one);
                                    m.set(&r, v);
                                },
                                |_| {},
                            );
                        },
                    );
                    let v = m.get(&r);
                    let v = m.or(v, sign);
                    m.set(&r, v);
                },
            );
        },
    );
    m.get(&r)
}

trait Xor1: Mat {
    fn xor1(&mut self, a: Self::I) -> Self::I {
        let one = self.i(1);
        self.xor(a, one)
    }
}
impl<M: Mat> Xor1 for M {}

/// |y|: 0 çift tam (∞ dahil), 1 tek tam, 2 tam değil.
fn parity<M: Mat>(m: &mut M, ay: M::I) -> M::I {
    let r = m.ivar();
    let zero = m.i(0);
    m.set(&r, zero);
    let c = m.ltk(ay, 0x434 << 52);
    m.either(
        c,
        |m| {
            let y = m.from_bits(ay);
            let t = m.to_i(y);
            let odd = m.andk(t, 1);
            m.set(&r, odd);
            let f = m.to_f(t);
            let c = m.feq(f, y);
            m.either(
                c,
                |_| {},
                |m| {
                    let v = m.i(2);
                    m.set(&r, v);
                },
            );
        },
        |_| {},
    );
    m.get(&r)
}

/// x artı, sonlu, 1 değil; 2^-79 ≤ |y| < 2^64.
fn pow_core<M: Mat>(m: &mut M, x: M::I, y: M::I) -> M::I {
    let r = m.ivar();
    let square = m.eqk(y, 2f64.to_bits() as i64);
    m.either(
        square,
        |m| {
            let v = m.from_bits(x);
            let v = m.fmul(v, v);
            let v = m.bits(v);
            m.set(&r, v);
        },
        |m| {
            let lg = log_dd(m, x);
            let yf = m.from_bits(y);
            let (p, e) = two_prod(m, lg.0, yf);
            let t = m.fmul(lg.1, yf);
            let e = m.fadd(e, t);
            let t = fast_two_sum(m, p, e);
            let (over, under) = (m.fltk(t.0, 710.0), m.fltk(t.0, -746.0));
            m.either(
                over,
                |m| {
                    m.either(
                        under,
                        |m| {
                            let v = m.i(0);
                            m.set(&r, v);
                        },
                        |m| {
                            let v = pow_round(m, x, y, lg, t);
                            m.set(&r, v);
                        },
                    );
                },
                |m| {
                    let v = m.i(0x7ff << 52);
                    m.set(&r, v);
                },
            );
        },
    );
    m.get(&r)
}

fn pow_error<M: Mat>(m: &mut M, lh: M::F, y: M::I, t: M::F) -> M::F {
    // ln x'in payı |y| ile çarpılarak geçer; `exp_dd`nin kendi payı r³/6'nın yuvarlaması ve r⁸/8!: < 2^-73,5. h < 2.
    let e = log_error(m, lh);
    let yf = m.from_bits(y);
    let e = m.fmul(e, yf);
    let e = m.fabs(e);
    let e = m.fmulk(e, 2.0);
    let own = margin(m, t, 2f64.powi(-98), 2f64.powi(-72));
    m.fadd(e, own)
}

fn pow_round<M: Mat>(m: &mut M, x: M::I, y: M::I, lg: Dd<M>, t: Dd<M>) -> M::I {
    let err = pow_error(m, lg.0, y, t.0);
    exp_round(m, t, err, |m, f, e| {
        let (h, l, th) = (m.bits(lg.0), m.bits(lg.1), m.bits(t.0));
        m.call(Sub::SlowPow, &[x, y, f, e, h, l, th])
    })
}

/// e^t (-746 ≤ t < 710), normalaltı ve taşma dahil doğru yuvarlanışı. `slow(M, e)`: gerçek değer M · 2^e'nin üstünde mi, 2: eşit.
fn exp_round<M: Mat>(m: &mut M, t: Dd<M>, err: M::F, above: impl Fn(&mut M, M::I, M::I) -> M::I) -> M::I {
    let r = m.fvar();
    let (k, v) = exp_dd(m, t);
    let normal = m.ivar();
    let c = m.ltk(k, -1022);
    let sub = m.bit(c);
    let c = m.eqk(k, -1022);
    let edge = m.bit(c);
    let c = m.fltk(v.0, 1.0);
    let low = m.bit(c);
    let t2 = m.and(edge, low);
    let sub = m.or(sub, t2);
    m.set(&normal, sub);
    let slow = |m: &mut M, f: M::I, e: M::I, lo: M::I| {
        let e = m.add(e, k);
        let v = above(m, f, e);
        // Tam ortada: çift olan.
        let (o, r) = (m.andk(lo, 1), m.ivar());
        m.set(&r, v);
        let c = m.eqk(v, 2);
        m.either(c, |m| m.set(&r, o), |_| {});
        m.get(&r)
    };
    let c = m.eqk(sub, 0);
    m.either(
        c,
        |m| {
            let b = round(m, v, err, |m, lo| {
                let (f, e) = middle(m, lo);
                slow(m, f, e, lo)
            });
            let b = m.from_bits(b);
            let b = scale(m, b, k);
            m.fset(&r, b);
        },
        |m| {
            // Normalaltı: son basamağı 2^-1074 olan taban sayıya eklenerek yuvarlanır.
            let e = m.mulk(k, -1);
            let e = m.addk(e, 1023 - 1022);
            let base = m.shlk(e, 52);
            let bf = m.from_bits(base);
            let (s, e) = fast_two_sum(m, bf, v.0);
            let l = m.fadd(e, v.1);
            let b = round(m, (s, l), err, |m, lo| {
                let (f, e) = middle(m, lo);
                let f = m.addk(f, -(ONE << 1));
                slow(m, f, e, lo)
            });
            let b = m.from_bits(b);
            let b = m.fsub(b, bf);
            let b = scale(m, b, k);
            m.fset(&r, b);
        },
    );
    let v = m.fget(&r);
    m.bits(v)
}

fn slow_pow<M: Mat>(m: &mut M, a: &[M::I]) -> M::I {
    let (x, y, f, e, h, l, th) = (a[0], a[1], a[2], a[3], a[4], a[5], a[6]);
    let w = m.work();
    let one = m.i(1);
    let (t0, t2, t4) = (m.i(T0), m.i(T2), m.i(T4));
    m.call(Sub::BigLog, &[w, x, h, l, t4]);
    // T1 = |ln x|
    let neg = m.shrk(h, 63);
    zero_big(m, w, T2);
    let c = m.eqk(neg, 0);
    m.either(c, |m| m.big(Sub::Add, w, &[T4, T2, T1, 0]), |m| m.big(Sub::Add, w, &[T2, T4, T1, 1]));
    // T0 = |y ln x|
    let (sy, ay) = unsign(m, y);
    let (my, ey) = unpack(m, ay);
    let s = m.i(-60);
    m.call(Sub::Place, &[w, t2, my, s]);
    m.big(Sub::Mul, w, &[T1, T2, T3]);
    let s = m.addk(ey, 60);
    let t3 = m.i(T3);
    m.call(Sub::Shift, &[w, t3, t0, s]);
    let sy = m.shrk(sy, 63);
    let tneg = m.xor(sy, neg);
    against_exp(m, w, tneg, th, f, e);
    // İlk 192 kesir biti eşitse gerçek sonuç tam ortadadır (dyadik).
    let s = negative(m, w, T6);
    let want = m.mulk(s, M32);
    let diff = m.ivar();
    let zero = m.i(0);
    m.set(&diff, zero);
    for j in 3..N {
        let v = m.at(w, T6 + j);
        let v = m.xor(v, want);
        let d = m.get(&diff);
        let d = m.or(d, v);
        m.set(&diff, d);
    }
    let r = m.ivar();
    let v = m.xor(s, one);
    m.set(&r, v);
    let d = m.get(&diff);
    let c = m.eqk(d, 0);
    m.either(
        c,
        |m| {
            let v = m.i(2);
            m.set(&r, v);
        },
        |_| {},
    );
    m.get(&r)
}

/// T6 = (e^t - M · 2^e) / 2^k; |t| = T0, `th` yaklaşığı, k = `floor_ln2(th)`.
fn against_exp<M: Mat>(m: &mut M, w: M::I, neg: M::I, th: M::I, f: M::I, e: M::I) {
    // T1 = t - k ln 2 ∈ [0,2 ln 2; 1,3 ln 2)
    let k = floor_ln2(m, th);
    take_ln2(m, w, neg, k, T0, T1);
    m.big(Sub::Exp, w, &[T1, T5]);
    let (t0, e) = (m.i(T0), m.sub(e, k));
    m.call(Sub::Place, &[w, t0, f, e]);
    m.big(Sub::Add, w, &[T5, T0, T6, 1]);
}

/// ⌊t / ln 2 - 1/4⌋ (t ondalığın bitleri)
fn floor_ln2<M: Mat>(m: &mut M, t: M::I) -> M::I {
    let t = m.from_bits(t);
    let t = m.fmulk(t, LN2_TERS);
    let t = m.faddk(t, 2000.0 - 0.25);
    let k = m.to_i(t);
    m.addk(k, -2000)
}

/// to = (neg ? -[a] : [a]) - k ln 2; T2 ve T3 bozulur.
fn take_ln2<M: Mat>(m: &mut M, w: M::I, neg: M::I, k: M::I, a: i64, to: i64) {
    copy_table(m, w, Table::Ln2, T2);
    let kneg = m.shrk(k, 63);
    // |k|
    let t = m.mulk(kneg, -2);
    let t = m.addk(t, 1);
    let ak = m.mul(k, t);
    zero_big(m, w, T3);
    let at = m.i(T3 + N - 1);
    m.store(w, at, ak);
    m.big(Sub::Mul, w, &[T2, T3, to]);
    zero_big(m, w, T2);
    // to = ±a + (∓ |k| ln 2)
    let (one, ta, tto, t2) = (m.i(1), m.i(a), m.i(to), m.i(T2));
    let sub = m.xor(kneg, one);
    m.call(Sub::Add, &[w, t2, tto, tto, sub]);
    m.call(Sub::Add, &[w, tto, ta, tto, neg]);
}

fn copy_table<M: Mat>(m: &mut M, w: M::I, t: Table, to: i64) {
    m.count(N, |m, i| {
        let v = m.table(t, i);
        let at = m.addk(i, to);
        m.store(w, at, v);
    });
}

fn zero_big<M: Mat>(m: &mut M, w: M::I, to: i64) {
    m.count(N, |m, i| {
        let v = m.i(0);
        let at = m.addk(i, to);
        m.store(w, at, v);
    });
}

/// İkiye tümleyen: en yüksek bit.
fn negative<M: Mat>(m: &mut M, w: M::I, a: i64) -> M::I {
    let v = m.at(w, a + N - 1);
    m.shrk(v, 31)
}

fn big_log<M: Mat>(m: &mut M, w: M::I, x: M::I, h: M::I, l: M::I, to: M::I) {
    // T0 = L0 = h + l (işaretli); kesirden taşan bitleri atılır, aşağıda hep bu değer kullanılır.
    zero_big(m, w, T0);
    let (t0, t1) = (m.i(T0), m.i(T1));
    for v in [h, l] {
        let (s, a) = unsign(m, v);
        let c = m.ltk(a, ONE);
        m.either(
            c,
            |_| {},
            |m| {
                let (f, e) = unpack(m, a);
                m.call(Sub::Place, &[w, t1, f, e]);
                let s = m.shrk(s, 63);
                m.call(Sub::Add, &[w, t0, t1, t0, s]);
            },
        );
    }
    // e^-L0 = 2^k · e^r
    let hf = m.from_bits(h);
    let zero = m.f(0.0);
    let nh = m.fsub(zero, hf);
    let nh = m.bits(nh);
    let k = floor_ln2(m, nh);
    let one = m.i(1);
    take_ln2(m, w, one, k, T0, T1);
    m.big(Sub::Exp, w, &[T1, T2]);
    // T3 = x · e^-L0 - 1 = D, çok küçük.
    let (z, kx) = normalize(m, x);
    let (f, e) = unpack(m, z);
    m.call(Sub::Place, &[w, t1, f, e]);
    m.big(Sub::Mul, w, &[T1, T2, T3]);
    let s = m.add(k, kx);
    let (t3, t2) = (m.i(T3), m.i(T2));
    m.call(Sub::Shift, &[w, t3, t2, s]);
    zero_big(m, w, T1);
    let at = m.i(T1 + N - 1);
    m.store(w, at, one);
    m.big(Sub::Add, w, &[T2, T1, T3, 1]);
    // ln(1 + D) = D - D²/2 + D³/3 - …; T1 = |D|
    let neg = negative(m, w, T3);
    zero_big(m, w, T2);
    m.call(Sub::Add, &[w, t2, t3, t1, neg]);
    m.big(Sub::Add, w, &[T0, T3, T0, 0]);
    m.big(Sub::Mul, w, &[T1, T1, T2]);
    m.big(Sub::Mul, w, &[T1, T2, T3]);
    m.big(Sub::Div, w, &[T2, 2]);
    m.big(Sub::Div, w, &[T3, 3]);
    m.big(Sub::Add, w, &[T0, T2, T0, 1]);
    m.call(Sub::Add, &[w, t0, t3, to, neg]);
}

// ---- büyük sayılar ----

fn big_mul<M: Mat>(m: &mut M, w: M::I, a: M::I, b: M::I, to: M::I) {
    m.count(2 * N, |m, i| {
        let v = m.i(0);
        let at = m.addk(i, PROD);
        m.store(w, at, v);
    });
    let (wa, wb) = (a, b);
    m.count(N, |m, i| {
        let at = m.add(wa, i);
        let x = m.load(w, at);
        let carry = m.ivar();
        let zero = m.i(0);
        m.set(&carry, zero);
        m.count(N, |m, j| {
            let at = m.add(wb, j);
            let y = m.load(w, at);
            let to = m.add(i, j);
            let to = m.addk(to, PROD);
            let old = m.load(w, to);
            let t = m.mul(x, y);
            let t = m.add(t, old);
            let c = m.get(&carry);
            let t = m.add(t, c);
            let v = m.andk(t, M32);
            m.store(w, to, v);
            let c = m.shrk(t, 32);
            m.set(&carry, c);
        });
        let to = m.addk(i, PROD + N);
        let c = m.get(&carry);
        m.store(w, to, c);
    });
    m.count(N, |m, i| {
        let at = m.addk(i, PROD + N - 1);
        let v = m.load(w, at);
        let at = m.add(to, i);
        m.store(w, at, v);
    });
}

/// a + b ya da a - b (ikiye tümleyen); hedef işlenenlerden biri olabilir.
fn big_add<M: Mat>(m: &mut M, w: M::I, a: M::I, b: M::I, to: M::I, minus: M::I) {
    let flip = m.mulk(minus, M32);
    let carry = m.ivar();
    m.set(&carry, minus);
    m.count(N, |m, i| {
        let (pa, pb, pt) = (m.add(a, i), m.add(b, i), m.add(to, i));
        let (x, y) = (m.load(w, pa), m.load(w, pb));
        let y = m.xor(y, flip);
        let t = m.add(x, y);
        let c = m.get(&carry);
        let t = m.add(t, c);
        let v = m.andk(t, M32);
        m.store(w, pt, v);
        let c = m.shrk(t, 32);
        m.set(&carry, c);
    });
}

fn big_div<M: Mat>(m: &mut M, w: M::I, a: M::I, d: M::I) {
    let rest = m.ivar();
    let zero = m.i(0);
    m.set(&rest, zero);
    m.count(N, |m, i| {
        let at = m.sub(a, i);
        let at = m.addk(at, N - 1);
        let v = m.load(w, at);
        let r = m.get(&rest);
        let r = m.shlk(r, 32);
        let t = m.or(r, v);
        let q = m.div(t, d);
        m.store(w, at, q);
        let p = m.mul(q, d);
        let r = m.sub(t, p);
        m.set(&rest, r);
    });
}

/// Sola `s` bit (eksiyse sağa); dışarı taşan atılır. Hedef başka bir sayıdır.
fn big_shift<M: Mat>(m: &mut M, w: M::I, a: M::I, to: M::I, s: M::I) {
    let t = m.addk(s, 32 * 128);
    let (q, b) = (m.shrk(t, 5), m.andk(t, 31));
    let back = m.i(32);
    let back = m.sub(back, b);
    let read = |m: &mut M, i: M::I| {
        let r = m.ivar();
        let zero = m.i(0);
        m.set(&r, zero);
        let c = m.ltk(i, 0);
        m.either(
            c,
            |_| {},
            |m| {
                let c = m.ltk(i, N);
                m.either(
                    c,
                    |m| {
                        let at = m.add(a, i);
                        let v = m.load(w, at);
                        m.set(&r, v);
                    },
                    |_| {},
                );
            },
        );
        m.get(&r)
    };
    m.count(N, |m, i| {
        let k = m.sub(i, q);
        let k = m.addk(k, 128);
        let k1 = m.addk(k, -1);
        let (x, y) = (read(m, k), read(m, k1));
        let (x, y) = (m.shl(x, b), m.shr(y, back));
        let v = m.or(x, y);
        let v = m.andk(v, M32);
        let at = m.add(to, i);
        m.store(w, at, v);
    });
}

fn place<M: Mat>(m: &mut M, w: M::I, to: M::I, f: M::I, e: M::I) {
    zero_big(m, w, E0);
    let (lo, hi) = (m.andk(f, M32), m.shrk(f, 32));
    let (a, b) = (m.i(E0), m.i(E0 + 1));
    m.store(w, a, lo);
    m.store(w, b, hi);
    let s = m.addk(e, FRAC);
    m.call(Sub::Shift, &[w, a, to, s]);
}

/// Taylor, içten dışa: s = 1 - y² s / ((2k)(2k ± 1)).
fn series<M: Mat>(m: &mut M, w: M::I, y2: M::I, to: M::I, odd: M::I) {
    const K: i64 = 31;
    zero_big(m, w, E1);
    let (e0, one) = (m.i(E0), m.i(1));
    let top = m.i(E1 + N - 1);
    m.store(w, top, one);
    let e1 = m.i(E1);
    let zero = m.i(0);
    m.call(Sub::Add, &[w, e1, e0, to, zero]);
    m.count(N, |m, i| {
        let at = m.add(e1, i);
        let v = m.load(w, at);
        let at = m.add(to, i);
        m.store(w, at, v);
    });
    m.count(K, |m, i| {
        m.call(Sub::Mul, &[w, y2, to, e0]);
        let k = m.mulk(i, -2);
        let k = m.addk(k, 2 * K);
        let t = m.shlk(odd, 1);
        let k2 = m.add(k, t);
        let k2 = m.addk(k2, -1);
        let d = m.mul(k, k2);
        m.call(Sub::Div, &[w, e0, d]);
        m.call(Sub::Add, &[w, e1, e0, to, one]);
    });
}

/// e^r = (e^(r/256))^256
fn big_exp<M: Mat>(m: &mut M, w: M::I, r: M::I, to: M::I) {
    const K: i64 = 26;
    let (e0, e1, one, zero) = (m.i(E0), m.i(E1), m.i(1), m.i(0));
    let s = m.i(-8);
    m.call(Sub::Shift, &[w, r, e1, s]);
    zero_big(m, w, E0);
    let top = m.i(E0 + N - 1);
    m.store(w, top, one);
    m.call(Sub::Shift, &[w, e0, to, zero]);
    m.count(K, |m, i| {
        m.call(Sub::Mul, &[w, e1, to, e0]);
        let d = m.i(K);
        let d = m.sub(d, i);
        m.call(Sub::Div, &[w, e0, d]);
        // + 1
        let top = m.i(E0 + N - 1);
        let v = m.load(w, top);
        let v = m.addk(v, 1);
        m.store(w, top, v);
        m.call(Sub::Shift, &[w, e0, to, zero]);
    });
    m.count(8, |m, _| {
        m.call(Sub::Mul, &[w, to, to, to]);
    });
}

/// Yordamın gövdesi; değeri olmayanlar 0 verir.
pub fn run<M: Mat>(m: &mut M, s: Sub, a: &[M::I]) -> M::I {
    match s {
        Sub::Sin | Sub::Cos | Sub::Tan => return trig(m, s, a[0]),
        Sub::Log => return log(m, a[0]),
        Sub::Pow => return pow(m, a[0], a[1]),
        Sub::Expo => return temel::exp(m, a[0]),
        Sub::Log2 | Sub::Log10 => return temel::log_base(m, s, a[0]),
        Sub::Angle => return temel::angle(m, a[0], a[1]),
        Sub::Asin | Sub::Acos => return temel::arc(m, s, a[0]),
        Sub::SlowExp => return temel::slow_exp(m, a[0], a[1], a[2]),
        Sub::SlowAngle => return temel::slow_angle(m, a[0], a[1], a[2], a[3]),
        Sub::Sum => return toplam::sum(m, a[0], a[1], a[2]),
        Sub::SlowSum => return toplam::slow_sum(m, a[0], a[1], a[2]),
        Sub::SlowTrig => return slow_trig(m, a[0], a[1], a[2]),
        Sub::SlowLog => return slow_log(m, a[0], a[1], a[2], a[3], a[4]),
        Sub::SlowPow => return slow_pow(m, a),
        Sub::Place => place(m, a[0], a[1], a[2], a[3]),
        Sub::Mul => big_mul(m, a[0], a[1], a[2], a[3]),
        Sub::Add => big_add(m, a[0], a[1], a[2], a[3], a[4]),
        Sub::Div => big_div(m, a[0], a[1], a[2]),
        Sub::Shift => big_shift(m, a[0], a[1], a[2], a[3]),
        Sub::Series => series(m, a[0], a[1], a[2], a[3]),
        Sub::Exp => big_exp(m, a[0], a[1], a[2]),
        Sub::BigLog => big_log(m, a[0], a[1], a[2], a[3], a[4]),
    }
    m.i(0)
}

// ---- doğrudan hesap ----

/// Sanal makinenin yolu. Alan yalnız kesin aşamada ayrılır; sayıların yeri alandaki sıradır.
#[derive(Default)]
struct Direct<'a> {
    mem: Vec<i64>,
    /// Toplanan dizi.
    items: &'a [u64],
}

impl Mat for Direct<'_> {
    type F = f64;
    type I = i64;
    type C = bool;
    type Fv = Cell<f64>;
    type Iv = Cell<i64>;

    #[inline(always)]
    fn f(&mut self, v: f64) -> f64 {
        v
    }
    #[inline(always)]
    fn i(&mut self, v: i64) -> i64 {
        v
    }
    #[inline(always)]
    fn fadd(&mut self, a: f64, b: f64) -> f64 {
        a + b
    }
    #[inline(always)]
    fn fsub(&mut self, a: f64, b: f64) -> f64 {
        a - b
    }
    #[inline(always)]
    fn fmul(&mut self, a: f64, b: f64) -> f64 {
        a * b
    }
    #[inline(always)]
    fn fdiv(&mut self, a: f64, b: f64) -> f64 {
        a / b
    }
    #[inline(always)]
    fn fabs(&mut self, a: f64) -> f64 {
        a.abs()
    }
    #[inline(always)]
    fn fsqrt(&mut self, a: f64) -> f64 {
        a.sqrt()
    }
    #[inline(always)]
    fn add(&mut self, a: i64, b: i64) -> i64 {
        a.wrapping_add(b)
    }
    #[inline(always)]
    fn sub(&mut self, a: i64, b: i64) -> i64 {
        a.wrapping_sub(b)
    }
    #[inline(always)]
    fn mul(&mut self, a: i64, b: i64) -> i64 {
        a.wrapping_mul(b)
    }
    #[inline(always)]
    fn div(&mut self, a: i64, b: i64) -> i64 {
        a / b
    }
    #[inline(always)]
    fn and(&mut self, a: i64, b: i64) -> i64 {
        a & b
    }
    #[inline(always)]
    fn or(&mut self, a: i64, b: i64) -> i64 {
        a | b
    }
    #[inline(always)]
    fn xor(&mut self, a: i64, b: i64) -> i64 {
        a ^ b
    }
    #[inline(always)]
    fn shl(&mut self, a: i64, n: i64) -> i64 {
        a << n
    }
    #[inline(always)]
    fn shr(&mut self, a: i64, n: i64) -> i64 {
        (a as u64 >> n) as i64
    }
    #[inline(always)]
    fn bits(&mut self, a: f64) -> i64 {
        a.to_bits() as i64
    }
    #[inline(always)]
    fn from_bits(&mut self, a: i64) -> f64 {
        f64::from_bits(a as u64)
    }
    #[inline(always)]
    fn to_f(&mut self, a: i64) -> f64 {
        a as f64
    }
    #[inline(always)]
    fn to_i(&mut self, a: f64) -> i64 {
        a as i64
    }
    #[inline(always)]
    fn flt(&mut self, a: f64, b: f64) -> bool {
        a < b
    }
    #[inline(always)]
    fn feq(&mut self, a: f64, b: f64) -> bool {
        a == b
    }
    #[inline(always)]
    fn lt(&mut self, a: i64, b: i64) -> bool {
        a < b
    }
    #[inline(always)]
    fn eq(&mut self, a: i64, b: i64) -> bool {
        a == b
    }
    #[inline(always)]
    fn bit(&mut self, c: bool) -> i64 {
        c as i64
    }
    #[inline(always)]
    fn fvar(&mut self) -> Cell<f64> {
        Cell::new(0.0)
    }
    #[inline(always)]
    fn ivar(&mut self) -> Cell<i64> {
        Cell::new(0)
    }
    #[inline(always)]
    fn fget(&mut self, v: &Cell<f64>) -> f64 {
        v.get()
    }
    #[inline(always)]
    fn fset(&mut self, v: &Cell<f64>, x: f64) {
        v.set(x)
    }
    #[inline(always)]
    fn get(&mut self, v: &Cell<i64>) -> i64 {
        v.get()
    }
    #[inline(always)]
    fn set(&mut self, v: &Cell<i64>, x: i64) {
        v.set(x)
    }
    #[inline(always)]
    fn either(&mut self, c: bool, yes: impl FnOnce(&mut Self), no: impl FnOnce(&mut Self)) {
        if c { yes(self) } else { no(self) }
    }
    #[inline(always)]
    fn count(&mut self, n: i64, mut body: impl FnMut(&mut Self, i64)) {
        (0..n).for_each(|i| body(self, i));
    }
    #[inline(always)]
    fn upto(&mut self, n: i64, mut body: impl FnMut(&mut Self, i64)) {
        (0..n).for_each(|i| body(self, i));
    }
    #[inline(always)]
    fn item(&mut self, _: i64, i: i64) -> f64 {
        f64::from_bits(self.items[i as usize])
    }
    #[inline(always)]
    fn table(&mut self, t: Table, i: i64) -> i64 {
        t.words()[i as usize] as i64
    }
    fn work(&mut self) -> i64 {
        self.mem = vec![0; WORK as usize];
        0
    }
    #[inline(always)]
    fn load(&mut self, w: i64, i: i64) -> i64 {
        self.mem[(w + i) as usize]
    }
    #[inline(always)]
    fn store(&mut self, w: i64, i: i64, v: i64) {
        self.mem[(w + i) as usize] = v;
    }
    #[inline(never)]
    fn call(&mut self, s: Sub, a: &[i64]) -> i64 {
        run(self, s, a)
    }
}

/// Tek bağımsız değişkenli işlevler (logaritmalarda x > 0).
pub fn unary(s: Sub, x: f64) -> f64 {
    f64::from_bits(run(&mut Direct::default(), s, &[x.to_bits() as i64]) as u64)
}

pub fn power(x: f64, y: f64) -> f64 {
    binary(Sub::Pow, x, y)
}

/// `Pow` (x, y) ya da `Angle` (y, x).
pub fn binary(s: Sub, x: f64, y: f64) -> f64 {
    f64::from_bits(run(&mut Direct::default(), s, &[x.to_bits() as i64, y.to_bits() as i64]) as u64)
}

/// Ondalık öğelerin (bitleri) toplamının d'de biri.
pub fn sum(items: &[u64], d: i64) -> f64 {
    f64::from_bits(run(&mut Direct { items, ..Direct::default() }, Sub::Sum, &[0, items.len() as i64, d]) as u64)
}

#[cfg(test)]
mod testler {
    use super::*;

    pub struct Rng(u64);
    impl Rng {
        pub fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        pub fn unit(&mut self) -> f64 {
            (self.next() >> 11) as f64 / 2f64.powi(53)
        }
        /// 2^a … 2^b, üsleri eşit dağılmış.
        pub fn spread(&mut self, a: f64, b: f64) -> f64 {
            (a + (b - a) * self.unit()).exp2()
        }
    }

    /// Alandaki işaretli sayı (kesin aşama bitince).
    pub fn value(m: &Direct, at: i64) -> f64 {
        let d = &m.mem[at as usize..(at + N) as usize];
        let neg = d[N as usize - 1] >> 31 == 1;
        let (mut v, mut carry) = (0.0, neg as i64);
        for (i, x) in d.iter().enumerate() {
            let x = if neg { (x ^ M32) + carry } else { *x };
            carry = x >> 32;
            v += (x & M32) as f64 * 2f64.powi(32 * i as i32 - FRAC as i32);
        }
        if neg { -v } else { v }
    }

    /// h + l ile gerçek değerin farkı; `above`: gerçek değer - |h| ile üst komşusunun ortası.
    pub fn gap(h: f64, l: f64, above: f64) -> f64 {
        let (h, l) = (h.abs(), if h < 0.0 { -l } else { l });
        let half = (f64::from_bits(h.to_bits() + 1) - h) / 2.0;
        l - half - above
    }

    /// Hızlı aşamanın gerçek hatası (kesin aşamayla ölçülür) payının altında mı; payın kaçta kaçı.
    #[test]
    fn hata_payi_yeterli() {
        let n: u32 = std::env::var("ENTOBI_MATEMATIK_SAYI").ok().and_then(|s| s.parse().ok()).unwrap_or(1500);
        let (mut r, mut worst) = (Rng(0x9e37_79b9_7f4a_7c15), std::collections::BTreeMap::new());
        let mut note = |k: &'static str, ratio: f64, what: String| {
            assert!(ratio < 0.6, "{k}: hata payının {ratio} katı ({what})");
            let w: &mut f64 = worst.entry(k).or_default();
            *w = w.max(ratio);
        };
        for i in 0..n {
            temel::sina::errors(&mut r, i, &mut note);
            let x = match i % 4 {
                0 => r.spread(-27.0, 0.0),
                1 => r.unit() * 200.0,
                2 => r.spread(0.0, 1023.0),
                // Çeyreklerin ve çizelge adımlarının dolayı.
                _ => (r.next() >> (20 + r.next() % 43)) as f64 * std::f64::consts::PI / [2.0, 256.0][(r.next() % 2) as usize],
            };
            if x >= 2f64.powi(-27) {
                for (name, s) in [("sin", Sub::Sin), ("cos", Sub::Cos), ("tan", Sub::Tan)] {
                    let mut m = Direct::default();
                    let ((h, l), err, kind) = trig_dd(&mut m, s, x.to_bits() as i64);
                    let lo = h.abs().to_bits() as i64;
                    slow_trig(&mut m, x.to_bits() as i64, lo, kind);
                    let mut above = value(&m, T6);
                    if s == Sub::Tan {
                        let (a, b) = (value(&m, T4), value(&m, T5));
                        above /= if h.abs() < 1.0 { a.max(b) } else { a.min(b) };
                        let (_, e) = middle(&mut m, lo);
                        above *= 2f64.powi((e + 60).max(0) as i32);
                    }
                    note(name, gap(h, l, above).abs() / err, format!("{x:?}"));
                }
            }
            let x = match i % 4 {
                0 => 1.0 + (r.unit() - 0.5) * r.spread(-50.0, 0.0),
                1 => r.unit() * 3.0,
                2 => r.spread(-1022.0, 1023.0),
                _ => r.spread(-3.0, 3.0),
            };
            if x == 1.0 || x == 0.0 {
                continue;
            }
            let (mut m, xb) = (Direct::default(), x.to_bits() as i64);
            let (h, l) = log_dd(&mut m, xb);
            let err = log_error(&mut m, h);
            slow_log(&mut m, xb, h.to_bits() as i64, l.to_bits() as i64, h.abs().to_bits() as i64, 0);
            let above = if h < 0.0 { -value(&m, T6) } else { value(&m, T6) };
            // Eksi logaritmada T6 = ln x + orta = -(|ln x| - orta).
            note(if h.abs() < 1.0 / 256.0 { "log, 1 dolayı" } else { "log" }, gap(h, l, above).abs() / err, format!("{x:?}"));

            let y = [r.unit() * 1400.0 - 700.0, r.unit() * 4.0 - 2.0, r.spread(-60.0, 9.0)][(i % 3) as usize] / h;
            let (p, e) = two_prod(&mut m, h, y);
            let t = fast_two_sum(&mut m, p, e + l * y);
            let (k, (a, b)) = exp_dd(&mut m, t);
            let yb = y.to_bits() as i64;
            let err = pow_error(&mut m, h, yb, t.0);
            let (f, e) = middle(&mut m, a.to_bits() as i64);
            slow_pow(&mut m, &[xb, yb, f, e + k, h.to_bits() as i64, l.to_bits() as i64, t.0.to_bits() as i64]);
            let above = value(&m, T6) * 2f64.powi((floor_ln2(&mut m, t.0.to_bits() as i64) - k) as i32);
            note("üs", gap(a, b, above).abs() / err, format!("{x:?}, {y:?}"));
        }
        eprintln!("{worst:?}");
    }

    /// Kesin aşamanın kendisi: sin² + cos² = 1 ve (e^r)² = e^(2r), 2^-270 içinde. Rastgele girdiler bu basamaklara inemez.
    #[test]
    fn kesin_asama_kesin() {
        let mut r = Rng(0x1234_5678_9abc_def1);
        for _ in 0..200 {
            let mut m = Direct::default();
            let x = r.spread(-8.0, 200.0);
            slow_trig(&mut m, x.to_bits() as i64, 1.0f64.to_bits() as i64, 0);
            m.big(Sub::Mul, 0, &[T4, T4, T0]);
            m.big(Sub::Mul, 0, &[T5, T5, T1]);
            m.big(Sub::Add, 0, &[T0, T1, T2, 0]);
            place(&mut m, 0, T0, 1, 0);
            m.big(Sub::Add, 0, &[T2, T0, T3, 1]);
            assert!(value(&m, T3).abs() < 2f64.powi(-270), "sin² + cos² ({x:?}): {:e}", value(&m, T3));

            let (f, e) = unpack(&mut m, (r.unit() * 0.75).to_bits() as i64);
            for (at, e) in [(T0, e), (T1, e + 1)] {
                place(&mut m, 0, at, f, e);
                m.big(Sub::Exp, 0, &[at, at + T4]);
            }
            m.big(Sub::Mul, 0, &[T4, T4, T6]);
            m.big(Sub::Add, 0, &[T6, T5, T3, 1]);
            assert!(value(&m, T3).abs() < 2f64.powi(-270), "(e^r)² ({f}, {e}): {:e}", value(&m, T3));
        }
    }

    #[test]
    fn ozel_degerler() {
        let inf = f64::INFINITY;
        for (x, y, z) in [
            (0.0, 0.0, 1.0),
            (1.0, f64::NAN, 1.0),
            (-1.0, inf, 1.0),
            (-0.0, -3.0, -inf),
            (-0.0, -2.0, inf),
            (-0.0, 0.5, 0.0),
            (-inf, 3.0, -inf),
            (-inf, 0.5, inf),
            (-8.0, 3.0, -512.0),
            (0.5, inf, 0.0),
            (0.5, -inf, inf),
            // 54 bitlik kesin sonuç, tam ortada: çift olan.
            (3.0, 34.0, 16_677_181_699_666_568.0),
            (2.0, -1074.0, 5e-324),
            (2.0, -1075.0, 0.0),
            (2.0, 1024.0, inf),
        ] {
            assert_eq!(power(x, y).to_bits(), f64::to_bits(z), "{x:?} üs {y:?}");
        }
        assert!(power(-8.0, 1.0 / 3.0).is_nan() && unary(Sub::Tan, inf).is_nan());
        assert_eq!(unary(Sub::Sin, -0.0).to_bits(), (-0.0f64).to_bits());
    }
}
