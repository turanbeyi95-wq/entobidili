#!/usr/bin/env python3
"""`standart/sayısal`in katsayıları tanımlarından: 7 noktalı Gauss ile onu içeren 15 noktalı Kronrod kuralı (60 basamak) ve
Dormand-Prince 5(4)'ün derece koşulları (kesin kesirler).

    python3 sinav/deney/sayisal_katsayi.py [--denetle]     --denetle: standart/sayisal.ent'tekilerle karşılaştırır
"""
import re, sys
from decimal import Decimal as D, getcontext
from fractions import Fraction as F
from pathlib import Path

getcontext().prec = 60
KOK = Path(__file__).resolve().parents[2]


def carp(p, q):
    s = [F(0)] * (len(p) + len(q) - 1)
    for i, x in enumerate(p):
        for j, y in enumerate(q):
            s[i + j] += x * y
    return s


def tumlev(p):
    return sum(2 * c / (i + 1) for i, c in enumerate(p) if i % 2 == 0)


def legendre(n):
    a, b = [F(1)], [F(0), F(1)]
    for k in range(1, n):
        c = [F(2 * k + 1, k + 1) * x for x in carp([F(0), F(1)], b)]
        for i, x in enumerate(a):
            c[i] -= F(k, k + 1) * x
        a, b = b, c
    return b


def coz(a, b):
    a = [r[:] + [y] for r, y in zip(a, b)]
    n = len(a)
    for k in range(n):
        p = next(i for i in range(k, n) if a[i][k])
        a[k], a[p] = a[p], a[k]
        a[k] = [x / a[k][k] for x in a[k]]
        for i in range(n):
            if i != k:
                a[i] = [x - a[i][k] * y for x, y in zip(a[i], a[k])]
    return [r[-1] for r in a]


def kokler(p):
    """Çift ya da tek çokterimlinin 0'dan büyük kökleri."""
    d = [D(c.numerator) / D(c.denominator) for c in p]
    f = lambda x: sum(c * x**i for i, c in enumerate(d))
    out, n = [], 2000
    for i in range(1, n):
        a, b = D(i) / n, D(i + 1) / n
        if f(a) * f(b) < 0:
            for _ in range(200):
                m = (a + b) / 2
                a, b = (m, b) if f(a) * f(m) > 0 else (a, m)
            out.append(a)
    return out


def agirlik(dugum):
    """Her çift kuvveti tam tümleyen bakışımlı kuralın ağırlıkları (0'dan büyük düğümler, sonda 0)."""
    n = len(dugum)
    a = [[(2 if x else 1) * (x ** (2 * k) if k else D(1)) for x in dugum] for k in range(n)]
    return coz(a, [D(2) / (2 * k + 1) for k in range(n)])


def gauss_kronrod():
    p7 = legendre(7)
    # Stieltjes çokterimlisi: x^8 + …, P7 ile çarpımı x, x^3, x^5, x^7'ye dik.
    ic = lambda i, k: tumlev(carp(carp(p7, [F(0)] * i + [F(1)]), [F(0)] * k + [F(1)]))
    c = coz([[ic(i, k) for i in (0, 2, 4, 6)] for k in (1, 3, 5, 7)], [-ic(8, k) for k in (1, 3, 5, 7)])
    e8 = [c[0], F(0), c[1], F(0), c[2], F(0), c[3], F(0), F(1)]
    g, k = kokler(p7), kokler(e8)
    hepsi = sorted(g + k, reverse=True) + [D(0)]
    return hepsi, agirlik(hepsi), sorted(g, reverse=True) + [D(0)], agirlik(sorted(g, reverse=True) + [D(0)])


def uzatma(x):
    """15 düğümden geçen eğrinin 1'deki değeri: düğümler büyükten küçüğe, Lagrange katsayıları."""
    d = x[:-1] + [D(0)] + [-v for v in reversed(x[:-1])]
    out = []
    for i, a in enumerate(d):
        c = D(1)
        for j, b in enumerate(d):
            if i != j:
                c *= (1 - b) / (a - b)
        out.append(c)
    return out


A = ["", "1/5", "3/40 9/40", "44/45 -56/15 32/9", "19372/6561 -25360/2187 64448/6561 -212/729",
     "9017/3168 -355/33 46732/5247 49/176 -5103/18656", "35/384 0 500/1113 125/192 -2187/6784 11/84"]
B4 = [F(x) for x in "5179/57600 0 7571/16695 393/640 -92097/339200 187/2100 1/40".split()]


def agaclar(n, en):
    if n == 0:
        yield ()
        return
    for m in range(min(n, en), 0, -1):
        for t in agaclar(m - 1, m - 1):
            for k in agaclar(n - m, m):
                yield tuple(sorted((t,) + k))


def derece():
    a = [[F(x) for x in s.split()] + [F(0)] * (7 - len(s.split())) for s in A]

    def boy(t):
        return 1 + sum(map(boy, t))

    def gama(t):
        g = boy(t)
        for s in t:
            g *= gama(s)
        return g

    def fi(t):
        v = [F(1)] * 7
        for s in t:
            w = fi(s)
            v = [x * sum(p * q for p, q in zip(r, w)) for x, r in zip(v, a)]
        return v

    tut = lambda b, n: all(sum(x * y for x, y in zip(b, fi(t))) == F(1, gama(t)) for t in set(agaclar(n - 1, n - 1)))
    return [max(n for n in range(1, 7) if all(tut(b, k) for k in range(1, n + 1))) for b in (a[6], B4)]


def main():
    x, wk, _, wg = gauss_kronrod()
    if "--denetle" not in sys.argv:
        for ad, d in (("DÜĞÜM", x), ("KRONROD", wk), ("GAUSS", wg), ("UZATMA", uzatma(x))):
            print(ad, [repr(float(v)) for v in d])
        print("Dormand-Prince dereceleri", derece())
        return 0
    m = (KOK / "standart/sayisal.ent").read_text(encoding="utf-8")
    oku = lambda ad: [float(v) for v in re.search(rf"sabit {ad} = \[(.*?)\]", m, re.S)[1].replace("\n", " ").split(",") if v.strip()]
    kotu = [ad for ad, d in (("düğüm", x), ("kronrod", wk), ("gauss", wg), ("uzatma", uzatma(x))) if oku(ad) != [float(v) for v in d]]
    if derece() != [5, 4]:
        kotu.append("derece")
    # Kaynakta her adım `k1[i] * (35.0 / 384.0)` biçiminde: sırayla okunur, işareti önündeki işleçtir.
    adimlar = []
    for satir in re.findall(r"(?:z\[i\] = y\[i\] \+ b \* \(|sabit e = b \* \()(.*)\)$", m, re.M):
        k = [F(0)] * 7
        for isaret, no, p, q in re.findall(r"(^|\+ |- )k(\d)\[i\] \* \((\d+)\.0 / (\d+)\.0\)", satir):
            k[int(no) - 1] = F(int(p), int(q)) * (-1 if isaret == "- " else 1)
        adimlar.append(k)
    dolu = lambda s: [F(v) for v in s.split()] + [F(0)] * (7 - len(s.split()))
    if adimlar != [dolu(s) for s in A[1:]] + [[p - q for p, q in zip(dolu(A[6]), B4)]]:
        kotu.append("adım katsayıları")
    # Ara anlar: her satırın toplamı.
    if [F(int(p), int(q)) for p, q in re.findall(r"türev\(f, t \+ b \* \((\d+)\.0 / (\d+)\.0\)", m)] != [sum(dolu(s)) for s in A[1:5]]:
        kotu.append("ara anlar")
    print("katsayılar", "aynı" if not kotu else f"farklı: {kotu}")
    return bool(kotu)


if __name__ == "__main__":
    sys.exit(main())
