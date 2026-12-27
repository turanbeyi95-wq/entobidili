//! Ondalıkların toplamı ve ortalaması (öneri 026, 027): gerçek değere en yakın ondalık, öğelerin sırasından bağımsız.

use super::*;

/// 32 bitlik basamak sayısı: en küçük bit 2^-1074, en büyük ondalık 2^1024, üstünde 2^63 öğelik yer.
const LIMBS: i64 = 68;
/// Alandaki ilk basamak; altındaki iki sözcük hep sıfırdır (en üst üç basamak okunurken alta taşmasın).
const BASE: i64 = 2;
/// Bu kadar öğede bir basamaklar toparlanır. Taşma sınırı 2^30'dur; küçük tutulur ki bu yol da sınansın (bedeli yok).
const BATCH: i64 = 1 << 14;
const INF: i64 = 0x7ff << 52;

/// (öğeler, sayısı, d) → toplamın d'de birinin bitleri; 1 ≤ d < 2^47. Kalanların toplamı kesin toplamdan en çok n² · 2^-106 · Σ|x| ayrılır (Ogita, Rump, Oishi).
pub fn sum<M: Mat>(m: &mut M, p: M::I, n: M::I, d: M::I) -> M::I {
    let (s, c, a) = (m.fvar(), m.fvar(), m.fvar());
    let zero = m.f(0.0);
    m.fset(&s, zero);
    m.fset(&c, zero);
    m.fset(&a, zero);
    m.upto(n, |m, i| {
        let x = m.item(p, i);
        let t = m.fget(&s);
        let (t, e) = two_sum(m, t, x);
        m.fset(&s, t);
        let u = m.fget(&c);
        let u = m.fadd(u, e);
        m.fset(&c, u);
        let (x, u) = (m.fabs(x), m.fget(&a));
        let u = m.fadd(u, x);
        m.fset(&a, u);
    });
    let (s, c, a) = (m.fget(&s), m.fget(&c), m.fget(&a));
    let (h, l) = two_sum(m, s, c);
    // Bölme: h = q1 · d + kalan (kesin), l = (kalan + l) / d. d = 1 iken h, l değişmez.
    let fd = m.to_f(d);
    let q = m.fdiv(h, fd);
    let (t, e) = two_prod(m, q, fd);
    let t = m.fsub(h, t);
    let t = m.fsub(t, e);
    let t = m.fadd(t, l);
    let (h, l) = (q, m.fdiv(t, fd));
    // Pay iki katıdır; son iki terim bölmenin ve payın kendi hesabının yuvarlanmasını karşılar.
    let k = m.to_f(n);
    let k = m.fmul(k, k);
    let k = m.fmulk(k, 2f64.powi(-105));
    let (err, ah, al) = (m.fmul(a, k), m.fabs(h), m.fabs(l));
    let err = m.fdiv(err, fd);
    let (ah, al) = (m.fmulk(ah, 2f64.powi(-100)), m.fmulk(al, 2f64.powi(-52)));
    let err = m.fadd(err, ah);
    let err = m.fadd(err, al);
    let (dn, up) = (m.fsub(l, err), m.fadd(l, err));
    let (dn, up) = (m.fadd(h, dn), m.fadd(h, up));
    // Pay ancak ne taşan ne alttan taşan, sayısı da 2^26'yı aşmayan öğelerde geçerlidir.
    let same = m.feq(dn, up);
    let same = m.bit(same);
    let small = m.fltk(a, 2f64.powi(980));
    let small = m.bit(small);
    let low = m.f(2f64.powi(-900));
    let large = m.flt(low, a);
    let large = m.bit(large);
    let few = m.ltk(n, 1 << 26);
    let few = m.bit(few);
    let ok = m.and(same, small);
    let ok = m.and(ok, large);
    let ok = m.and(ok, few);
    let r = m.ivar();
    let none = m.feq(a, zero);
    m.either(
        none,
        |m| {
            let z = m.i(0);
            m.set(&r, z);
        },
        |m| {
            let ok = m.eqk(ok, 1);
            m.either(
                ok,
                |m| {
                    let b = m.bits(dn);
                    m.set(&r, b);
                },
                |m| {
                    let v = m.call(Sub::SlowSum, &[p, n, d]);
                    m.set(&r, v);
                },
            );
        },
    );
    m.get(&r)
}

/// Basamakları 0 … 2^32 arasına indirir; en üstteki işaretli kalır.
fn carry<M: Mat>(m: &mut M, w: M::I) {
    let c = m.ivar();
    let zero = m.i(0);
    m.set(&c, zero);
    m.count(LIMBS - 1, |m, i| {
        let i = m.addk(i, BASE);
        let (t, u) = (m.load(w, i), m.get(&c));
        let t = m.add(t, u);
        let d = m.andk(t, M32);
        m.store(w, i, d);
        // İşaretli sağa kaydırma.
        let t = m.addk(t, SIGN);
        let t = m.shrk(t, 32);
        let t = m.addk(t, -(1 << 31));
        m.set(&c, t);
    });
    let (t, u) = (m.at(w, BASE + LIMBS - 1), m.get(&c));
    let (t, i) = (m.add(t, u), m.i(BASE + LIMBS - 1));
    m.store(w, i, t);
}

/// Kesin aşama: bütün öğeler tek büyük tam sayıda (birimi 2^-1074) toplanır, bir kez yuvarlanır.
pub fn slow_sum<M: Mat>(m: &mut M, p: M::I, n: M::I, d: M::I) -> M::I {
    let w = m.work();
    let zero = m.i(0);
    m.count(BASE + LIMBS, |m, i| m.store(w, i, zero));
    let odd = m.fvar();
    let fz = m.f(0.0);
    m.fset(&odd, fz);
    m.upto(n, |m, i| {
        let x = m.item(p, i);
        let b = m.bits(x);
        let e = m.shrk(b, 52);
        let e = m.andk(e, 0x7ff);
        let finite = m.ltk(e, 0x7ff);
        m.either(
            finite,
            |m| {
                let z = m.i(0);
                let normal = m.lt(z, e);
                let normal = m.bit(normal);
                let (f, hidden) = (m.andk(b, MANT), m.shlk(normal, 52));
                let f = m.or(f, hidden);
                let e = m.sub(e, normal);
                let (k, sh) = (m.shrk(e, 5), m.andk(e, 31));
                let k = m.addk(k, BASE);
                let neg = m.shrk(b, 63);
                let neg = m.sub(z, neg);
                let low = m.shl(f, sh);
                let low = m.andk(low, M32);
                let back = m.i(32);
                let back = m.sub(back, sh);
                let f = m.shr(f, back);
                let (mid, high) = (m.andk(f, M32), m.shrk(f, 32));
                for (j, d) in [low, mid, high].into_iter().enumerate() {
                    let d = m.xor(d, neg);
                    let d = m.sub(d, neg);
                    let at = m.addk(k, j as i64);
                    let t = m.load(w, at);
                    let t = m.add(t, d);
                    m.store(w, at, t);
                }
            },
            |m| {
                let t = m.fget(&odd);
                let t = m.fadd(t, x);
                m.fset(&odd, t);
            },
        );
        let full = m.andk(i, BATCH - 1);
        let full = m.eqk(full, BATCH - 1);
        m.either(full, |m| carry(m, w), |_| {});
    });
    carry(m, w);
    let r = m.ivar();
    let t = m.fget(&odd);
    let plain = m.feq(t, fz);
    m.either(
        plain,
        |m| {
            let v = rounded(m, w, d);
            m.set(&r, v);
        },
        |m| {
            // Sonsuz ya da SayıDeğil.
            let b = m.bits(t);
            m.set(&r, b);
            let real = m.feq(t, t);
            m.either(
                real,
                |_| {},
                |m| {
                    let b = m.i(NAN);
                    m.set(&r, b);
                },
            );
        },
    );
    m.get(&r)
}

/// Alandaki eksi olmayan sayıyı böler, kalanı verir. Yarım basamakla: kalan < d < 2^47, bölünen 2^63'ü aşmaz.
fn divide<M: Mat>(m: &mut M, w: M::I, d: M::I) -> M::I {
    let rem = m.ivar();
    let zero = m.i(0);
    m.set(&rem, zero);
    m.count(LIMBS, |m, i| {
        let top = m.i(BASE + LIMBS - 1);
        let i = m.sub(top, i);
        let x = m.load(w, i);
        let (hi, lo) = (m.shrk(x, 16), m.andk(x, 0xffff));
        let mut q = zero;
        for part in [hi, lo] {
            let t = m.get(&rem);
            let t = m.shlk(t, 16);
            let t = m.or(t, part);
            let u = m.div(t, d);
            let back = m.mul(u, d);
            let t = m.sub(t, back);
            m.set(&rem, t);
            let s = m.shlk(q, 16);
            q = m.add(s, u);
        }
        m.store(w, i, q);
    });
    m.get(&rem)
}

/// Basamakları toparlanmış sayının d'de birinin en yakın ondalığı.
fn rounded<M: Mat>(m: &mut M, w: M::I, d: M::I) -> M::I {
    let zero = m.i(0);
    let sign = m.ivar();
    m.set(&sign, zero);
    let top = m.at(w, BASE + LIMBS - 1);
    let neg = m.lt(top, zero);
    m.either(
        neg,
        |m| {
            let s = m.i(SIGN);
            m.set(&sign, s);
            m.count(LIMBS, |m, i| {
                let i = m.addk(i, BASE);
                let d = m.load(w, i);
                let d = m.sub(zero, d);
                m.store(w, i, d);
            });
            carry(m, w);
        },
        |_| {},
    );
    let rem = m.ivar();
    m.set(&rem, zero);
    let one = m.eqk(d, 1);
    m.either(
        one,
        |_| {},
        |m| {
            let t = divide(m, w, d);
            m.set(&rem, t);
        },
    );
    let rem = m.get(&rem);
    // En üstteki sıfır olmayan basamak; bütün sayı sıfırsa 0.
    let k = m.ivar();
    m.set(&k, zero);
    m.count(LIMBS, |m, i| {
        let at = m.addk(i, BASE);
        let d = m.load(w, at);
        let some = m.lt(zero, d);
        m.either(some, |m| m.set(&k, i), |_| {});
    });
    let k = m.get(&k);
    let (ihi, imid) = (m.addk(k, BASE), m.addk(k, BASE - 1));
    let (hi, mid, lo) = (m.load(w, ihi), m.load(w, imid), m.load(w, k));
    let r = m.ivar();
    let (a, b) = (m.at(w, BASE), m.at(w, BASE + 1));
    let b = m.shlk(b, 32);
    let whole = m.or(a, b);
    // 53 bite sığan sayının kendisi ondalığın bitleridir (alt taşma bölgesi); yuvarlanacak yalnız bölmenin kalanıdır.
    let twice = m.shlk(rem, 1);
    let (more, half) = (m.lt(d, twice), m.eq(d, twice));
    let (more, half) = (m.bit(more), m.bit(half));
    let half = m.and(half, whole);
    let bump = m.or(more, half);
    let near = m.add(whole, bump);
    m.set(&r, near);
    // Üst bitin sırası.
    let e = m.to_f(hi);
    let e = m.bits(e);
    let e = m.shrk(e, 52);
    let e = m.addk(e, -1023);
    let pos = m.shlk(k, 5);
    let pos = m.add(pos, e);
    let tiny = m.ltk(pos, 53);
    m.either(
        tiny,
        |_| {},
        |m| {
            let rest = m.ivar();
            let below = m.addk(k, -2);
            m.set(&rest, rem);
            m.count(LIMBS, |m, i| {
                let under = m.lt(i, below);
                m.either(
                    under,
                    |m| {
                        let at = m.addk(i, BASE);
                        let (d, t) = (m.load(w, at), m.get(&rest));
                        let t = m.or(t, d);
                        m.set(&rest, t);
                    },
                    |_| {},
                );
            });
            // Üst bit 63'te olacak biçimde ilk 64 bit; altta kalanlar `rest`te.
            let (n, up) = (m.addk(e, 1), m.i(31));
            let up = m.sub(up, e);
            let t = m.shlk(hi, 32);
            let t = m.or(t, mid);
            let t = m.shl(t, up);
            let u = m.shr(lo, n);
            let t = m.or(t, u);
            let one = m.i(1);
            let mask = m.shl(one, n);
            let mask = m.addk(mask, -1);
            let (lost, tail, old) = (m.and(lo, mask), m.andk(t, 1023), m.get(&rest));
            let rest = m.or(lost, tail);
            let rest = m.or(rest, old);
            let more = m.lt(zero, rest);
            let more = m.bit(more);
            let half = m.shrk(t, 10);
            let half = m.andk(half, 1);
            let f = m.shrk(t, 11);
            let (last, f) = (m.andk(f, 1), m.andk(f, MANT));
            let bump = m.or(last, more);
            let bump = m.and(half, bump);
            let ex = m.addk(pos, -51);
            let big = m.ltk(ex, 0x7ff);
            m.either(
                big,
                |m| {
                    let v = m.shlk(ex, 52);
                    let v = m.or(v, f);
                    let v = m.add(v, bump);
                    m.set(&r, v);
                },
                |m| {
                    let v = m.i(INF);
                    m.set(&r, v);
                },
            );
        },
    );
    let (v, s) = (m.get(&r), m.get(&sign));
    m.or(v, s)
}
