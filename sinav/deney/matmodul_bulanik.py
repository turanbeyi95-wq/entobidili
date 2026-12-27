#!/usr/bin/env python3
"""`standart/matematik` (öneri 029): sanal makine = yerel = Python. Tam sayı fonksiyonları birebir; varyans ve sapma
kesin kesirlerle bulunan değere en çok 4, hipotenüs, radyan, derece (çok seyrek) 1 son basamak uzakta olabilir.

    python3 sinav/deney/matmodul_bulanik.py [çağrı sayısı] [tohum]     ENTOBI
"""
import math, os, random, struct, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction
from pathlib import Path

from matematik_cizelge import BIR, PI

KOK = Path(__file__).resolve().parents[2]
EXE = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
ENB = 2**63 - 1
SINIR = {"varyans": 4, "örneklemVaryansı": 4, "standartSapma": 4, "örneklemSapması": 4, "hipotenüs": 1, "radyan": 1, "derece": 1}


def asal(n):
    if n < 2:
        return False
    for p in (2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37):
        if n % p == 0:
            return n == p
    d, s = n - 1, 0
    while d % 2 == 0:
        d, s = d // 2, s + 1
    for a in (2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37):
        x = pow(a, d, n)
        if x in (1, n - 1):
            continue
        for _ in range(s - 1):
            x = x * x % n
            if x == n - 1:
                break
        else:
            return False
    return True


def asal_sec(r, bit):
    while True:
        n = r.getrandbits(bit) | 1 | 1 << bit - 1
        if asal(n):
            return n


def tam(r):
    return r.choice([r.randrange(-20, 60), r.getrandbits(r.randrange(1, 64)), -r.getrandbits(r.randrange(1, 64)), ENB - r.randrange(9), -(2**63) + r.randrange(3), 0])


def karma(r):
    """Çarpanlarına ayrılması zor sayılar."""
    k = r.randrange(6)
    if k == 0:
        b = r.randrange(11, 32)
        return asal_sec(r, b) * asal_sec(r, r.randrange(11, 63 - b + 1))
    if k == 1:
        return asal_sec(r, r.randrange(11, 32)) ** 2
    if k == 2:
        return asal_sec(r, r.randrange(11, 22)) ** r.choice([2, 3]) if r.random() < 0.5 else math.prod(asal_sec(r, 15) for _ in range(4))
    if k == 3:
        return asal_sec(r, r.randrange(2, 64))
    if k == 4:
        # Carmichael sayıları ve güçlü sahte asallar.
        return r.choice([561, 41041, 825265, 321197185, 3215031751, 3474749660383, 341550071728321, 3825123056546413051, 1105, 9746347772161])
    return r.randrange(1, r.choice([100, 10**6, ENB]))


def yaz_t(n):
    return "(-9223372036854775807 - 1)" if n == -(2**63) else f"({n})" if n < 0 else str(n)


def yaz_o(x):
    return f"({x!r})" if math.copysign(1, x) < 0 else repr(x)


def ondalik(r, a, b):
    return math.ldexp(r.choice([-1, 1]) * (1 + r.random()), r.randrange(a, b))


def dizi(r):
    n = r.randrange(1, 12)
    k = r.randrange(6)
    if k == 0:
        return [r.randrange(0, 101) for _ in range(n)]
    if k == 1:
        return [r.choice([ENB, -ENB, r.getrandbits(62), 5]) for _ in range(n)]
    if k == 2:
        m = ondalik(r, 0, 40)
        return [m + r.random() for _ in range(n)]
    if k == 3:
        e = r.choice([-1000, -500, 500, 1010])
        return [ondalik(r, e, e + 12) for _ in range(n)]
    if k == 4:
        return [ondalik(r, -3, 3)] * n
    return [ondalik(r, -20, 20) for _ in range(n)]


def kok(q):
    """Kesrin kareköküne en yakın ondalık (birkaç bit fazlasıyla)."""
    if q == 0:
        return 0.0
    e = 0
    while q < 1:
        q, e = q * 2**200, e + 100
    while q > 2**400:
        q, e = q / 2**200, e - 100
    f = Fraction(math.isqrt(int(q * 2**200)), 2**100)
    return ond(f * Fraction(2) ** -e)


def ond(q):
    try:
        return q.numerator / q.denominator
    except OverflowError:
        return math.inf if q > 0 else -math.inf


def istat(ad, xs):
    if ad == "ortanca":
        s = sorted(xs)
        n = len(s)
        return ond((Fraction(s[(n - 1) // 2]) + Fraction(s[n // 2])) / 2)
    # Ondalığa yuvarlanan öğelerle (tam sayılar da öyle).
    q = [Fraction(float(x)) for x in xs]
    m = sum(q) / len(q)
    v = sum((x - m) ** 2 for x in q) / (len(q) - (ad[0] == "ö"))
    return kok(v) if ad.endswith(("Sapma", "Sapması")) else ond(v)


def cagri(r):
    """(fonksiyon, argümanlar, beklenen ya da None: panik)"""
    ad = r.choice("ebob ekok tamKarekök üsKalan asalMı asalÇarpanlar faktöriyel permütasyon kombinasyon ortanca varyans standartSapma örneklemVaryansı örneklemSapması hipotenüs radyan derece yakınMı yakınMı".split())
    if ad in ("ebob", "ekok"):
        a, b = tam(r), tam(r)
        if r.random() < 0.4:
            k = r.getrandbits(r.randrange(1, 31))
            a, b = k * r.randrange(-(2**30), 2**30), k * r.randrange(1, 2**20)
        return ad, [yaz_t(a), yaz_t(b)], (math.gcd if ad == "ebob" else math.lcm)(a, b)
    if ad == "tamKarekök":
        n = abs(tam(r)) if r.random() < 0.5 else r.randrange(3037000500) ** 2 + r.randrange(-1, 2)
        n = min(max(n, 0), ENB)
        return ad, [str(n)], math.isqrt(n)
    if ad == "üsKalan":
        t, u, m = tam(r), abs(tam(r)) % 2**63, max(1, abs(tam(r)) % 2**63)
        return ad, [yaz_t(t), str(u), str(m)], pow(t, u, m)
    if ad in ("asalMı", "asalÇarpanlar"):
        n = karma(r)
        n = n if n <= ENB else 97
        if ad == "asalMı":
            return ad, [str(n)], asal(n)
        return ad, [str(n)], ("çarpan", n)
    if ad == "faktöriyel":
        n = r.randrange(22)
        return ad, [str(n)], math.factorial(n)
    if ad in ("permütasyon", "kombinasyon"):
        n = r.choice([r.randrange(70), r.randrange(10**6)])
        k = r.randrange(0, r.choice([5, 40, 80]))
        k = n - k if ad == "kombinasyon" and r.random() < 0.3 and n > k else k
        return ad, [str(n), str(k)], (math.perm if ad[0] == "p" else math.comb)(n, k)
    if ad == "yakınMı":
        pay = r.choice([1e-9, 0.0, 1e-3, r.uniform(0, 1), 1.0, 1.5, 2.0, 5.0])
        a = r.choice([ondalik(r, -1070, 1023), ondalik(r, 1022, 1023), ondalik(r, -5, 5), 0.0, 5e-324])
        b = r.choice([a * (1 + pay * r.choice([-1, 1])), a * (1 + r.choice([1e-9, -1e-9, 1e-10, 3e-9])), -a, 0.0, ondalik(r, -5, 5), math.nextafter(a, 9)])
        if math.isinf(b):
            b = -a
        # Kesin tanım; sınırda pay * büyük yuvarlanabilir, oralar sınanmaz.
        sol, sag = abs(Fraction(a) - Fraction(b)), Fraction(pay) * max(abs(Fraction(a)), abs(Fraction(b)))
        if sol and sag and abs(sol - sag) * 2**50 < sag + sol or 0 < sag < Fraction(1, 2**1000):
            return cagri(r)
        return ad, [yaz_o(a), yaz_o(b)] + ([] if pay == 1e-9 else [yaz_o(pay)]), a == b or sol <= sag
    if ad == "hipotenüs":
        e = r.choice([-1070, -540, -3, 0, 505, 1000])
        a, b = ondalik(r, e, e + 20), ondalik(r, e, e + 20)
        if r.random() < 0.3:
            a, b = float(r.randrange(5000)), float(r.randrange(5000))
        return ad, [yaz_o(a), yaz_o(b)], kok(Fraction(a) ** 2 + Fraction(b) ** 2)
    if ad in ("radyan", "derece"):
        x = r.choice([float(r.randrange(-720, 721)), ondalik(r, -1000, 1000), ondalik(r, -8, 9)])
        k = Fraction(PI, 180 * BIR)
        return ad, [yaz_o(x)], ond(Fraction(x) * (k if ad == "radyan" else 1 / k))
    x = dizi(r)
    if ad[0] == "ö" and len(x) < 2:
        x = x + [x[0]]
    t = "ondalık" if isinstance(x[0], float) else "tam"
    return ad, [f"d{t[0]}([{', '.join(map(yaz_o if t == 'ondalık' else yaz_t, x))}])"], istat(ad, x)


def alan_disi(r):
    """Tanım alanı dışında çağrı: (fonksiyon, argümanlar, paniğin başı)."""
    n, k = r.randrange(9), -r.randrange(1, 9)
    x = r.choice([1.0000000000000002, 1.5, 1e300])
    ad, arg = r.choice([
        ("tamKarekök", [k]), ("üsKalan", [2, k, 5]), ("üsKalan", [2, 3, r.choice([0, k])]), ("asalÇarpanlar", [r.choice([0, k])]), ("faktöriyel", [k]),
        ("faktöriyel", [21]), ("permütasyon", [n, k]), ("permütasyon", [k, n]), ("kombinasyon", [n, k]), ("kombinasyon", [k, n]), ("ortanca", ["dt([])"]),
        ("varyans", ["do([])"]), ("standartSapma", ["dt([])"]), ("örneklemVaryansı", ["dt([5])"]), ("örneklemSapması", ["do([5.0])"]),
        ("log2", [r.choice([0.0, -x])]), ("log10", [r.choice([0.0, -x])]), ("arcsin", [r.choice([x, -x])]), ("arccos", [r.choice([x, -x])]),
    ])
    return ad, [y if isinstance(y, str) else f"({y!r})" for y in arg], f"panik: '{ad}' çağrılamaz: ister"


def sira(x):
    b = struct.unpack("<q", struct.pack("<d", x))[0]
    return b if b >= 0 else -(b & ENB)


def uyar(ad, bek, c):
    if isinstance(bek, bool):
        return c == ("doğru" if bek else "yanlış")
    if isinstance(bek, tuple):
        p = [int(y) for y in c.strip("[]").split(", ") if y]
        return math.prod(p) == bek[1] and p == sorted(p) and all(map(asal, p))
    if isinstance(bek, float):
        y = float({"sonsuz": "inf", "-sonsuz": "-inf", "SayıDeğil": "nan"}.get(c, c))
        if y != y or bek != bek:
            return y != y and bek != bek
        return abs(sira(y) - sira(bek)) <= SINIR.get(ad, 0)
    return c == str(bek)


def dene(a):
    tohum, adet = a
    r = random.Random(tohum)
    kod = ["kullan standart/matematik", "fonksiyon dt(d: dizi<tam>) -> dizi<tam> döndür d son", "fonksiyon do(d: dizi<ondalık>) -> dizi<ondalık> döndür d son"]
    bek = []
    while len(bek) < adet:
        ad, arg, b = cagri(r)
        if type(b) is int and b > ENB:
            continue
        kod.append(f"yaz(({arg[0]}).yakınMı({', '.join(arg[1:])}))" if ad == "yakınMı" else f"yaz(matematik.{ad}({', '.join(arg)}))")
        bek.append((ad, b))
    # Sığmayan sonuç ve tanım alanının dışı panik verir; program orada biter.
    ileti = "panik: "
    if r.random() < 0.5:
        ad, arg, ileti = alan_disi(r)
        kod.append(f"yaz(matematik.{ad}({', '.join(arg)}))")
    while ileti == "panik: ":
        ad, arg, b = cagri(r)
        if type(b) is int and b > ENB:
            kod.append(f"yaz(matematik.{ad}({', '.join(arg)}))")
            break
    with tempfile.TemporaryDirectory() as t:
        Path(t, "a.ent").write_text("\n".join(kod) + "\n", encoding="utf-8")
        kos = lambda *k: subprocess.run(k, cwd=t, capture_output=True, text=True, timeout=100)
        d = kos(EXE, "derle", "a.ent", "-o", "a")
        if d.returncode:
            return f"{tohum}: derlenmedi\n{d.stderr[:800]}"
        s, y = kos(EXE, "a.ent"), kos("./a")
        if s.stdout != y.stdout or (s.returncode, y.returncode) != (101, 101):
            return f"{tohum}: sanal makine ≠ yerel ({s.returncode}, {y.returncode})\n{s.stderr[:300]}\n{y.stderr[:300]}"
        if ileti not in s.stderr or ileti not in y.stderr:
            return f"{tohum}: beklenen {ileti}\n{kod[-1]}\n{s.stderr[:300]}\n{y.stderr[:300]}"
        cikan = s.stdout.split("\n")[:-1]
        if len(cikan) != len(bek):
            return f"{tohum}: {len(cikan)} satır, beklenen {len(bek)}: {kod[3 + len(cikan)]}\n{s.stderr[:300]}"
        for (ad, b), c, k in zip(bek, cikan, kod[3:]):
            if not uyar(ad, b, c):
                return f"{tohum}: {k}\n  çıkan {c}\n  beklenen {b}"


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 10000
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    parca = 200
    with ThreadPoolExecutor(int(os.environ.get("IS", "2"))) as h:
        kotu = [x for x in h.map(dene, ((tohum * 1000 + i, parca) for i in range(max(1, n // parca)))) if x]
    print("\n".join(kotu[:4]))
    print(f"{n} çağrı, fark {len(kotu)}")
    return bool(kotu)


if __name__ == "__main__":
    sys.exit(main())
