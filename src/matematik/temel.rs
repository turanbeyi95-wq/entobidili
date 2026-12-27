//! `standart/matematik`in temel işlevleri (öneri 030): e^x, log2, log10, noktanın açısı (atan2), arcsin, arccos.
//!
//! Üç ters açı işlevi tek çekirdektir: arcsin x = açı(√(1-x²), x), arccos x = açı(x, √(1-x²)). Açı en yakın çizelge adımına
//! (jπ/128) döndürülür; kalan küçük açı t'nin arktanjantıdır. Kesin aşama ters işlevi hesaplamaz: gerçek açının orta m'nin
//! üstünde olması, y cos m - x sin m > 0 demektir.

use super::*;

const INF: i64 = 0x7ff << 52;
const BIR: i64 = 0x3ff << 52;

// ---- e^x ----

pub fn exp<M: Mat>(m: &mut M, x: M::I) -> M::I {
    let r = m.ivar();
    let (sign, ax) = unsign(m, x);
    let tiny = m.ltk(ax, (1023 - 54) << 52);
    m.either(
        tiny,
        |m| {
            let v = m.i(BIR);
            m.set(&r, v);
        },
        |m| {
            let fin = m.ltk(ax, INF);
            m.either(
                fin,
                |m| {
                    let v = exp_finite(m, x);
                    m.set(&r, v);
                },
                |m| {
                    // e^-∞ = 0; +∞ ve sayı değil kendisidir.
                    m.set(&r, x);
                    let t = m.or(sign, ax);
                    let c = m.eqk(t, SIGN | INF);
                    m.either(
                        c,
                        |m| {
                            let v = m.i(0);
                            m.set(&r, v);
                        },
                        |_| {},
                    );
                },
            );
        },
    );
    m.get(&r)
}

fn exp_finite<M: Mat>(m: &mut M, x: M::I) -> M::I {
    let r = m.ivar();
    let v = m.i(INF);
    m.set(&r, v);
    let xf = m.from_bits(x);
    let c = m.fltk(xf, 710.0);
    m.either(
        c,
        |m| {
            let v = m.i(0);
            m.set(&r, v);
            let lost = m.fltk(xf, -746.0);
            m.either(
                lost,
                |_| {},
                |m| {
                    let zero = m.f(0.0);
                    let err = margin(m, xf, 2f64.powi(-98), 2f64.powi(-72));
                    let v = exp_round(m, (xf, zero), err, |m, f, e| m.call(Sub::SlowExp, &[x, f, e]));
                    m.set(&r, v);
                },
            );
        },
        |_| {},
    );
    m.get(&r)
}

/// e^x > M · 2^e mi (x ≠ 0: e^x aşkındır, tam ortaya düşmez).
pub fn slow_exp<M: Mat>(m: &mut M, x: M::I, f: M::I, e: M::I) -> M::I {
    let w = m.work();
    let (s, ax) = unsign(m, x);
    let (mx, ex) = unpack(m, ax);
    let t0 = m.i(T0);
    m.call(Sub::Place, &[w, t0, mx, ex]);
    let neg = m.shrk(s, 63);
    against_exp(m, w, neg, x, f, e);
    let s = negative(m, w, T6);
    let one = m.i(1);
    m.xor(s, one)
}

// ---- 2 ve 10 tabanında logaritma ----

/// x > 0 (çağıran denetler).
pub fn log_base<M: Mat>(m: &mut M, which: Sub, x: M::I) -> M::I {
    // Payın çarpanı tersten biraz büyüktür: çarpımın kendi yuvarlaması (bağıl 2^-100) içindedir.
    let (inv, grow, kind) = match which {
        Sub::Log2 => ((LN2_TERS, LN2_TERS_L), 1.6, 1),
        _ => ((LN10_TERS, LN10_TERS_L), 0.5, 2),
    };
    let r = m.ivar();
    m.set(&r, x);
    let fin = m.ltk(x, INF);
    m.either(
        fin,
        |m| {
            let (h, l) = log_dd(m, x);
            let err = log_error(m, h);
            let err = m.fmulk(err, grow);
            let inv = (m.f(inv.0), m.f(inv.1));
            let v = dd_mul(m, (h, l), inv);
            let v = round(m, v, err, |m, lo| {
                let (h, l, kind) = (m.bits(h), m.bits(l), m.i(kind));
                m.call(Sub::SlowLog, &[x, h, l, lo, kind])
            });
            m.set(&r, v);
        },
        |_| {},
    );
    m.get(&r)
}

// ---- ters açılar ----

fn dd_add<M: Mat>(m: &mut M, a: Dd<M>, b: Dd<M>) -> Dd<M> {
    let (s, e) = two_sum(m, a.0, b.0);
    let t = m.fadd(a.1, b.1);
    let e = m.fadd(e, t);
    fast_two_sum(m, s, e)
}

fn flip<M: Mat>(m: &mut M, a: M::F, sign: M::I) -> M::F {
    let b = m.bits(a);
    let b = m.xor(b, sign);
    m.from_bits(b)
}

/// (x, y) noktasının açısı, 0 … π; y ≥ 0, ikisi birden sıfır değil, büyüğü 1 dolayında. Bağıl hata < 2^-64 (`angle_error`).
fn angle_dd<M: Mat>(m: &mut M, y: Dd<M>, x: Dd<M>) -> Dd<M> {
    let xb = m.bits(x.0);
    let (sx, ax) = unsign(m, xb);
    let x = (m.from_bits(ax), flip(m, x.1, sx));
    // j ≈ açı · 128/π; yaklaşığın hatası 0,0015 radyan, |t| < 0,014.
    let steep = m.flt(x.0, y.0);
    let steep = m.bit(steep);
    let (small, large) = (m.fvar(), m.fvar());
    m.fset(&small, y.0);
    m.fset(&large, x.0);
    let c = m.eqk(steep, 0);
    m.either(
        c,
        |_| {},
        |m| {
            m.fset(&small, x.0);
            m.fset(&large, y.0);
        },
    );
    let (small, large) = (m.fget(&small), m.fget(&large));
    let q = m.fdiv(small, large);
    let a = poly(m, q, &[-0.0663, 0.0663 - 0.2447, 0.2447 + std::f64::consts::FRAC_PI_4]);
    let a = m.fmul(a, q);
    let a = m.fmulk(a, ADIM_TERS);
    let a = m.faddk(a, 0.5);
    let j = m.to_i(a);
    // steep ? 64 - j : j
    let t = m.mulk(steep, -2);
    let t = m.addk(t, 1);
    let j = m.mul(j, t);
    let t = m.shlk(steep, 6);
    let j = m.add(j, t);
    let read = |m: &mut M, i: M::I| {
        let i = m.shlk(i, 1);
        let i1 = m.addk(i, 1);
        (m.tablef(Table::Sin, i), m.tablef(Table::Sin, i1))
    };
    let s = read(m, j);
    let i = m.mulk(j, -1);
    let i = m.addk(i, 64);
    let c = read(m, i);
    // t = tan(açı - jπ/128)
    let minus = m.i(SIGN);
    let (yc, xs) = (dd_mul(m, y, c), dd_mul(m, x, s));
    let xs = (flip(m, xs.0, minus), flip(m, xs.1, minus));
    let num = dd_add(m, yc, xs);
    let (xc, ys) = (dd_mul(m, x, c), dd_mul(m, y, s));
    let den = dd_add(m, xc, ys);
    let (t, tl) = dd_div(m, num, den);
    let q = m.fmul(t, t);
    let p = poly(m, q, &[-1.0 / 11.0, 1.0 / 9.0, -1.0 / 7.0, 1.0 / 5.0, -1.0 / 3.0]);
    let c3 = m.fmul(t, q);
    let c3 = m.fmul(c3, p);
    let u = m.fmul(q, tl);
    let tl = m.fsub(tl, u);
    let tl = m.fadd(tl, c3);
    // x eksiyse π - açı: (128 - j) adım, t ters işaretli.
    let (t, tl) = (flip(m, t, sx), flip(m, tl, sx));
    let neg = m.shrk(sx, 63);
    let u = m.mulk(neg, -2);
    let u = m.addk(u, 1);
    let k = m.mul(j, u);
    let u = m.shlk(neg, 7);
    let k = m.add(k, u);
    // k ≤ 128, adımın ilk üç parçası 30 bit: çarpımlar kesin.
    let k = m.to_f(k);
    let (a, b, c) = (m.fmulk(k, ADIM1), m.fmulk(k, ADIM2), m.fmulk(k, ADIM3));
    let (h, e) = fast_two_sum(m, a, b);
    let (h, e2) = two_sum(m, h, t);
    let mut low = m.fadd(e, c);
    low = m.fadd(low, e2);
    low = m.fadd(low, tl);
    fast_two_sum(m, h, low)
}

fn angle_error<M: Mat>(m: &mut M, h: M::F) -> M::F {
    margin(m, h, 2f64.powi(-64), 0.0)
}

/// Açının yuvarlanışı; kesin aşama c + a cos m - b sin m'nin işaretine bakar.
fn angle_round<M: Mat>(m: &mut M, y: Dd<M>, x: Dd<M>, [c, a, b]: [M::I; 3]) -> M::I {
    let v = angle_dd(m, y, x);
    let err = angle_error(m, v.0);
    round(m, v, err, |m, lo| m.call(Sub::SlowAngle, &[lo, c, a, b]))
}

pub fn slow_angle<M: Mat>(m: &mut M, lo: M::I, c: M::I, a: M::I, b: M::I) -> M::I {
    let w = m.work();
    let one = m.i(1);
    let (t0, t1, t6) = (m.i(T0), m.i(T1), m.i(T6));
    // m = k π/2 + y, |y| ≤ π/4
    let (f, e) = middle(m, lo);
    m.call(Sub::Place, &[w, t0, f, e]);
    let k = m.from_bits(lo);
    let k = m.fmulk(k, std::f64::consts::FRAC_2_PI);
    let k = m.faddk(k, 0.5);
    let k = m.to_i(k);
    copy_table(m, w, Table::HalfPi, T1);
    zero_big(m, w, T2);
    let at = m.i(T2 + N - 1);
    m.store(w, at, k);
    m.big(Sub::Mul, w, &[T1, T2, T3]);
    m.big(Sub::Add, w, &[T0, T3, T0, 1]);
    let neg = negative(m, w, T0);
    zero_big(m, w, T1);
    let t2 = m.i(T2);
    m.call(Sub::Add, &[w, t1, t0, t2, neg]);
    sin_cos(m, w);
    let (odd, high) = (m.andk(k, 1), m.shrk(k, 1));
    let even = m.xor(odd, one);
    let place = |m: &mut M, odd: M::I| {
        let t = m.mulk(odd, T5 - T4);
        m.addk(t, T4)
    };
    // sin m: sin y, cos y, -sin y; cos m: cos y, -sin y, -cos y (k = 0, 1, 2).
    let (sin, cos) = (place(m, odd), place(m, even));
    let t = m.xor(neg, high);
    let sin_neg = m.and(even, t);
    let t = m.xor(neg, one);
    let t = m.and(odd, t);
    let cos_neg = m.or(t, high);
    let minus_sin = m.xor(sin_neg, one);
    zero_big(m, w, T6);
    let zero = m.i(0);
    for (v, term) in [(c, None), (a, Some((cos, cos_neg))), (b, Some((sin, minus_sin)))] {
        let (s, v) = unsign(m, v);
        let s = m.shrk(s, 63);
        let none = m.eq(v, zero);
        m.either(
            none,
            |_| {},
            |m| {
                let (f, e) = unpack(m, v);
                m.call(Sub::Place, &[w, t0, f, e]);
                match term {
                    None => m.call(Sub::Add, &[w, t6, t0, t6, s]),
                    Some((at, neg)) => {
                        m.call(Sub::Mul, &[w, t0, at, t1]);
                        let s = m.xor(s, neg);
                        m.call(Sub::Add, &[w, t6, t1, t6, s])
                    }
                };
            },
        );
    }
    let s = negative(m, w, T6);
    m.xor(s, one)
}

/// Yatay eksenle (x, y) noktasına giden doğrunun açısı, -π … π; özel değerlerde IEEE 754'ün atan2'si.
pub fn angle<M: Mat>(m: &mut M, y: M::I, x: M::I) -> M::I {
    let r = m.ivar();
    let v = m.i(NAN);
    m.set(&r, v);
    let ((sy, ay), (sx, ax)) = (unsign(m, y), unsign(m, x));
    let (a, b) = (m.ltk(ay, INF + 1), m.ltk(ax, INF + 1));
    let (a, b) = (m.bit(a), m.bit(b));
    let t = m.and(a, b);
    let c = m.eqk(t, 0);
    m.either(
        c,
        |_| {},
        |m| {
            // Sonsuz varsa: sonsuz olan 1, öteki 0 sayılır.
            let (vy, vx) = (m.ivar(), m.ivar());
            m.set(&vy, ay);
            m.set(&vx, ax);
            let (a, b) = (m.eqk(ay, INF), m.eqk(ax, INF));
            let (a, b) = (m.bit(a), m.bit(b));
            let t = m.or(a, b);
            let c = m.eqk(t, 0);
            m.either(
                c,
                |_| {},
                |m| {
                    let (a, b) = (m.mulk(a, BIR), m.mulk(b, BIR));
                    m.set(&vy, a);
                    m.set(&vx, b);
                },
            );
            let (ay, ax) = (m.get(&vy), m.get(&vx));
            let v = angle_finite(m, ay, ax, sx);
            let v = m.xor(v, sy);
            m.set(&r, v);
        },
    );
    m.get(&r)
}

/// Sonlu |y|, |x| ve x'in işareti.
fn angle_finite<M: Mat>(m: &mut M, ay: M::I, ax: M::I, sx: M::I) -> M::I {
    let r = m.ivar();
    // y = 0 ya da x yanında yok: 0 ya da π.
    let flat = m.shrk(sx, 63);
    let flat = m.mulk(flat, std::f64::consts::PI.to_bits() as i64);
    m.set(&r, flat);
    let c = m.eqk(ay, 0);
    m.either(
        c,
        |_| {},
        |m| {
            let up = m.i(std::f64::consts::FRAC_PI_2.to_bits() as i64);
            m.set(&r, up);
            let c = m.eqk(ax, 0);
            m.either(
                c,
                |_| {},
                |m| {
                    let ((zy, ky), (zx, kx)) = (normalize(m, ay), normalize(m, ax));
                    let d = m.sub(ky, kx);
                    let c = m.ltk(d, 63);
                    m.either(
                        c,
                        |m| {
                            let c = m.ltk(d, -62);
                            m.either(
                                c,
                                |m| {
                                    m.set(&r, flat);
                                    let c = m.eqk(sx, 0);
                                    m.either(
                                        c,
                                        |m| {
                                            let v = tiny_ratio(m, (ay, zy), (ax, zx), d);
                                            m.set(&r, v);
                                        },
                                        |_| {},
                                    );
                                },
                                |m| {
                                    // Büyüğü 1 dolayında kalsın: üs farkı küçüğe verilir.
                                    let (py, px) = (m.ivar(), m.ivar());
                                    let t = m.shlk(d, 52);
                                    let (a, b) = (m.add(zy, t), m.sub(zx, t));
                                    m.set(&py, zy);
                                    m.set(&px, zx);
                                    let c = m.ltk(d, 0);
                                    m.either(c, |m| m.set(&py, a), |m| m.set(&px, b));
                                    let (y, x) = (m.get(&py), m.get(&px));
                                    let x = m.or(x, sx);
                                    let (zero, zi) = (m.f(0.0), m.i(0));
                                    let (yf, xf) = (m.from_bits(y), m.from_bits(x));
                                    let v = angle_round(m, (yf, zero), (xf, zero), [zi, y, x]);
                                    m.set(&r, v);
                                },
                            );
                        },
                        |_| {},
                    );
                },
            );
        },
    );
    m.get(&r)
}

/// y/x < 2^-61: açı y/x'in 2^-120 kadar altındadır. Bölümün kendisi doğrudur; yalnız normalaltında tam ortaya düşüp yukarı
/// yuvarlanan bölüm bir eksilir.
fn tiny_ratio<M: Mat>(m: &mut M, (y, zy): (M::I, M::I), (x, zx): (M::I, M::I), d: M::I) -> M::I {
    let (y, x) = (m.from_bits(y), m.from_bits(x));
    let v = m.fdiv(y, x);
    let v = m.bits(v);
    let r = m.ivar();
    m.set(&r, v);
    let t = m.addk(v, -1);
    let t = m.andk(t, i64::MAX);
    let c = m.ltk(t, ONE);
    m.either(
        c,
        |m| {
            // Normalaltının bitleri, 2^-1074'ün katı olarak kendisidir.
            let (y, x) = (m.from_bits(zy), m.from_bits(zx));
            let q = m.fdiv(y, x);
            let (p, e) = two_prod(m, q, x);
            let t = m.addk(d, 1074);
            let t = m.shlk(t, 52);
            let u = m.bits(q);
            let u = m.add(u, t);
            let u = m.from_bits(u);
            let vf = m.to_f(v);
            let u = m.fsub(vf, u);
            let zero = m.f(0.0);
            let half = m.f(0.5);
            let (a, b, c) = (m.feq(p, y), m.feq(e, zero), m.feq(u, half));
            let (a, b, c) = (m.bit(a), m.bit(b), m.bit(c));
            let t = m.and(a, b);
            let t = m.and(t, c);
            let v = m.sub(v, t);
            m.set(&r, v);
        },
        |_| {},
    );
    m.get(&r)
}

/// √(1 - x²), 0 < |x| < 1; bağıl hata < 2^-100.
fn other_leg<M: Mat>(m: &mut M, x: M::F) -> Dd<M> {
    let half = split(m, x);
    let (p, e) = square(m, x, half);
    let one = m.f(1.0);
    let zero = m.f(0.0);
    let p = m.fsub(zero, p);
    let (s, f) = two_sum(m, one, p);
    let f = m.fsub(f, e);
    let (u, ul) = fast_two_sum(m, s, f);
    let r = m.fsqrt(u);
    let half = split(m, r);
    let (p, e) = square(m, r, half);
    let t = m.fsub(u, p);
    let t = m.fsub(t, e);
    let t = m.fadd(t, ul);
    let d = m.fadd(r, r);
    let l = m.fdiv(t, d);
    fast_two_sum(m, r, l)
}

/// arcsin ya da arccos; |x| > 1 sayı değil verir (çağıran denetler).
pub fn arc<M: Mat>(m: &mut M, which: Sub, x: M::I) -> M::I {
    let cos = which == Sub::Acos;
    let r = m.ivar();
    let v = m.i(NAN);
    m.set(&r, v);
    let (sign, ax) = unsign(m, x);
    let c = m.ltk(ax, BIR);
    m.either(
        c,
        |m| {
            let small = if cos { m.i(1) } else { m.i(0x3e4 << 52) };
            // |x| < 2^-27: arcsin x'e yuvarlanır. arccos'ta yalnız 0 (π/2).
            let c = m.lt(ax, small);
            m.either(
                c,
                |m| {
                    let v = if cos { m.i(std::f64::consts::FRAC_PI_2.to_bits() as i64) } else { x };
                    m.set(&r, v);
                },
                |m| {
                    let (zero, zi, one) = (m.f(0.0), m.i(0), m.i(BIR));
                    let v = if cos {
                        let xf = m.from_bits(x);
                        let y = other_leg(m, xf);
                        let minus = m.i(SIGN);
                        let c = m.xor(x, minus);
                        angle_round(m, y, (xf, zero), [c, one, zi])
                    } else {
                        let xf = m.from_bits(ax);
                        let leg = other_leg(m, xf);
                        let v = angle_round(m, (xf, zero), leg, [ax, zi, one]);
                        m.xor(v, sign)
                    };
                    m.set(&r, v);
                },
            );
        },
        |m| {
            let c = m.eqk(ax, BIR);
            m.either(
                c,
                |m| {
                    let v = if cos {
                        let t = m.shrk(sign, 63);
                        m.mulk(t, std::f64::consts::PI.to_bits() as i64)
                    } else {
                        m.addk(sign, std::f64::consts::FRAC_PI_2.to_bits() as i64)
                    };
                    m.set(&r, v);
                },
                |_| {},
            );
        },
    );
    m.get(&r)
}

#[cfg(test)]
pub mod sina {
    use super::*;
    use crate::matematik::testler::{Rng, gap, value};

    /// Kesin aşamanın verdiği karar T6'nın işareti mi; rastgele girdi buraya binde birden seyrek düşer.
    fn decided(m: &Direct, answer: i64, sign: f64) {
        assert_eq!(answer, (value(m, T6) * sign >= 0.0) as i64);
    }

    /// Hızlı aşamanın hatası payın kaçta kaçı: `note(ad, oran, girdi)`.
    pub fn errors(r: &mut Rng, i: u32, note: &mut dyn FnMut(&'static str, f64, String)) {
        let b = |x: f64| x.to_bits() as i64;
        let mut m = Direct::default();
        // e^x
        let x = [r.unit() * 1400.0 - 700.0, r.unit() - 0.5, r.spread(-53.0, 9.0)][i as usize % 3];
        let (k, (h, l)) = exp_dd(&mut m, (x, 0.0));
        let err = margin(&mut m, x, 2f64.powi(-98), 2f64.powi(-72));
        let (f, e) = middle(&mut m, b(h));
        let v = slow_exp(&mut m, b(x), f, e + k);
        decided(&m, v, 1.0);
        let above = value(&m, T6) * 2f64.powi((floor_ln2(&mut m, b(x)) - k) as i32);
        note("üstel", gap(h, l, above).abs() / err, format!("{x:?}"));
        // log2, log10: karar, işlevin kendi sonucuyla.
        let x = r.spread(-30.0, 30.0);
        for (kind, which) in [(1, Sub::Log2), (2, Sub::Log10)] {
            let (h, l) = log_dd(&mut m, b(x));
            let v = f64::from_bits(log_base(&mut m, which, b(x)) as u64).abs();
            if v > 0.0 {
                let mut above = |lo: f64| slow_log(&mut m, b(x), b(h), b(l), b(lo), kind);
                assert_eq!((above(f64::from_bits(v.to_bits() - 1)), above(v)), (1, 0), "{which:?} {x:?}");
            }
        }
        // açı
        let (mut y, mut x) = match i % 3 {
            0 => (r.unit(), r.unit()),
            1 => (r.spread(-62.0, 0.0), 1.0 + r.unit()),
            _ => {
                let a = (r.next() % 257) as f64 * std::f64::consts::PI / 256.0;
                (a.sin().abs() + 1e-9 * r.unit(), a.cos())
            }
        };
        if r.next() % 2 == 0 {
            x = -x;
        }
        if x.abs() < 1e-18 || y < 1e-18 {
            (y, x) = (1.0, 0.5);
        }
        let (h, l) = angle_dd(&mut m, (y, 0.0), (x, 0.0));
        let err = angle_error(&mut m, h);
        let v = slow_angle(&mut m, b(h), 0, b(y), b(x));
        decided(&m, v, 1.0);
        note("açı", gap(h, l, value(&m, T6) / y.hypot(x)).abs() / err, format!("{y:?}, {x:?}"));
        // arcsin, arccos
        let x = [r.unit(), 1.0 - r.spread(-52.0, -1.0), r.spread(-26.0, 0.0)][i as usize % 3];
        if x < 1.0 && x > 2f64.powi(-27) {
            let leg = other_leg(&mut m, x);
            let (h, l) = angle_dd(&mut m, (x, 0.0), leg);
            let err = angle_error(&mut m, h);
            let v = slow_angle(&mut m, b(h), b(x), 0, BIR);
            decided(&m, v, 1.0);
            note("arcsin", gap(h, l, value(&m, T6) / leg.0).abs() / err, format!("{x:?}"));
            let x = if r.next() % 2 == 0 { -x } else { x };
            let (h, l) = angle_dd(&mut m, leg, (x, 0.0));
            let err = angle_error(&mut m, h);
            let v = slow_angle(&mut m, b(h), b(-x), BIR, 0);
            decided(&m, v, 1.0);
            note("arccos", gap(h, l, value(&m, T6) / leg.0).abs() / err, format!("{x:?}"));
        }
    }
}
