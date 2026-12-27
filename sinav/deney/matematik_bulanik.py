#!/usr/bin/env python3
"""sin, cos, tan, log, üs ve `standart/matematik`in üstel, log2, log10, açı, arcsin, arccos, arctan, küpkök işlevleri: Entobi'nin sonucu doğru yuvarlanmış mı (hakem: MPFR, C arayüzüyle)?

python3 sinav/deney/matematik_bulanik.py 200000 <tohum> [--yerel]

Girdiler: rastgele bit dizilimi, gündelik aralıklar, π/2'nin katlarının ve 1'in komşuları, taşma ve normalaltı sınırı, üssün tam
ortaya düşen (54 bitlik kesin sonuçlu) durumları, bölümü normalaltında tam ortaya düşen noktalar, özel değerler. İşlev başına verilen sayıda girdi; işlevler IS=4 kolda.
"""
import ctypes as C
import math
import os
import random
import struct
import subprocess
import sys
import tempfile
from multiprocessing import Pool
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))
PROGRAM = """// işlev x [y]
kullan standart/matematik
fonksiyon sayı(s: metin) -> ondalık fırlatır SayıHatası
    eğer s == "s" ise
        döndür 1e308 * 10.0
    yoksa eğer s == "-s" ise
        döndür -1e308 * 10.0
    yoksa eğer s == "n" ise
        döndür 1e308 * 10.0 - 1e308 * 10.0
    son
    döndür dene s.ondalık()
son
döngü
    değişken s = oku()
    eğer s == yok ise
        dur
    son
    değişken p = s.böl(" ")
    değişken x = dene sayı(p[1])
    değişken r = 0.0
    eğer p[0] == "sin" ise
        r = sin(x)
    yoksa eğer p[0] == "cos" ise
        r = cos(x)
    yoksa eğer p[0] == "tan" ise
        r = tan(x)
    yoksa eğer p[0] == "log" ise
        r = log(x)
    yoksa eğer p[0] == "üstel" ise
        r = matematik.üstel(x)
    yoksa eğer p[0] == "log2" ise
        r = matematik.log2(x)
    yoksa eğer p[0] == "log10" ise
        r = matematik.log10(x)
    yoksa eğer p[0] == "arcsin" ise
        r = matematik.arcsin(x)
    yoksa eğer p[0] == "arccos" ise
        r = matematik.arccos(x)
    yoksa eğer p[0] == "arctan" ise
        r = matematik.arctan(x)
    yoksa eğer p[0] == "küpkök" ise
        r = matematik.küpkök(x)
    yoksa eğer p[0] == "açı" ise
        r = matematik.açı(dene sayı(p[2]), x)
    yoksa
        r = üs(x, dene sayı(p[2]))
    son
    yaz(r)
son
"""


class Mpfr(C.Structure):
    _fields_ = [("p", C.c_long), ("s", C.c_int), ("e", C.c_long), ("d", C.c_void_p)]


M = C.CDLL("libmpfr.so.6")
M.mpfr_set_d.argtypes = [C.c_void_p, C.c_double, C.c_int]
M.mpfr_get_d.argtypes = [C.c_void_p, C.c_int]
M.mpfr_get_d.restype = C.c_double
M.mpfr_subnormalize.argtypes = [C.c_void_p, C.c_int, C.c_int]
A, B, R = (Mpfr() for _ in range(3))
for v in (A, B, R):
    M.mpfr_init2(C.byref(v), C.c_long(53))
M.mpfr_set_emin(C.c_long(-1073))
M.mpfr_set_emax(C.c_long(1024))
AD = {"sin": M.mpfr_sin, "cos": M.mpfr_cos, "tan": M.mpfr_tan, "log": M.mpfr_log, "üstel": M.mpfr_exp, "log2": M.mpfr_log2, "log10": M.mpfr_log10,
      "arcsin": M.mpfr_asin, "arccos": M.mpfr_acos, "arctan": M.mpfr_atan, "küpkök": M.mpfr_cbrt}
IKILI = {"üs": M.mpfr_pow, "açı": M.mpfr_atan2}
ADLAR = ["sin", "cos", "tan", "log", "üs", "üstel", "log2", "log10", "açı", "arcsin", "arccos", "arctan", "küpkök"]


def hakem(ad, x, y):
    M.mpfr_set_d(C.byref(A), x, 0)
    if ad in IKILI:
        M.mpfr_set_d(C.byref(B), y, 0)
        t = IKILI[ad](C.byref(R), C.byref(A), C.byref(B), 0)
    else:
        t = AD[ad](C.byref(R), C.byref(A), 0)
    M.mpfr_subnormalize(C.byref(R), t, 0)
    return M.mpfr_get_d(C.byref(R), 0)


def bitten(b):
    return struct.unpack("<d", struct.pack("<Q", b))[0]


def bite(f):
    return struct.unpack("<Q", struct.pack("<d", f))[0]


def komsu(r, f):
    return bitten(max(0, min(bite(abs(f)) + r.randint(-3, 3), 0x7FEFFFFFFFFFFFFF)))


OZEL = [0.0, -0.0, 1.0, -1.0, math.inf, -math.inf, math.nan, 0.5, 2.0, -2.0, 3.0, -3.0, 5e-324, -5e-324, 2.2250738585072014e-308, 1.7976931348623157e308, 2.0**53, 2.0**53 + 2, 0.1, 10.0, -0.5]


def aci(r):
    z = r.random()
    if z < 0.25:
        x = bitten(r.getrandbits(63))
        x = x if math.isfinite(x) else 1.0
    elif z < 0.6:
        x = r.uniform(0, r.choice([0.01, 1, 7, 100, 1e5, 3e5]))
    elif z < 0.8:
        x = komsu(r, r.randint(1, 1 << r.randint(1, 60)) * math.pi / r.choice([2, 256]))
    elif z < 0.9:
        x = math.ldexp(r.uniform(1, 2), r.randint(-32, 1))
    else:
        x = float(r.randint(0, 1 << r.randint(1, 1000)))
    return -x if r.random() < 0.3 else x


def arti(r):
    z = r.random()
    if z < 0.3:
        x = bitten(r.getrandbits(63))
        return x if math.isfinite(x) else 2.0
    if z < 0.6:
        return r.uniform(0, r.choice([1, 2, 100, 1e6])) or 1.0
    if z < 0.75:
        return bitten(bite(1.0) + r.randint(-(1 << r.randint(1, 50)), 1 << r.randint(1, 50)))
    if z < 0.85:
        return bitten(r.getrandbits(r.randint(1, 52)) or 1)
    return float(r.randint(1, 1 << r.randint(1, 60)))


def us_girdi(r):
    z = r.random()
    if z < 0.05:
        return r.choice(OZEL), r.choice(OZEL)
    if z < 0.1:
        return r.choice(OZEL), arti(r)
    if z < 0.15:
        return -arti(r), float(r.randint(-40, 40)) + r.choice([0, 0, 0.5])
    if z < 0.35:
        # Kesin sonucu 54 bit dolayında: tam orta.
        n = r.choice([2, 3, 4, 5, 6, 7, 9, 11, 15, 20, 33, 34])
        t = max(3, int(2 ** (54.0 / n)))
        x = float(r.randint(max(3, t - max(2, t // 8)), t + 2) | 1)
        y = float(n)
        if r.random() < 0.3:
            k = r.choice([1, 2, 3])
            p = x ** (2**k)
            if p < 2**53:
                x, y = p, n / 2**k
        return math.ldexp(x, r.randint(-31, 20)), y
    x = arti(r)
    if x == 1 or x == 0:
        x = 1.5
    # Sonuç bütün aralığa (normalaltı ve taşma sınırı dahil) yayılsın.
    hedef = r.choice([r.uniform(-745.5, 710), r.uniform(-746, -707), r.uniform(709, 710), r.uniform(-3, 3), math.ldexp(r.uniform(-1, 1), -r.randint(1, 60))])
    if z < 0.8:
        return x, hedef / math.log(x)
    return x, r.choice([r.uniform(-20, 20), float(r.randint(-60, 60)), r.randint(-9, 9) / 4])


def birim(r):
    """-1 … 1: düz, uçlara ve sıfıra yakın, çizelge adımlarının sinüsü."""
    z = r.random()
    if z < 0.4:
        x = r.uniform(0, 1)
    elif z < 0.55:
        x = 1 - math.ldexp(r.uniform(1, 2), -r.randint(2, 54))
    elif z < 0.75:
        x = math.ldexp(r.uniform(1, 2), -r.randint(1, 60))
    elif z < 0.95:
        x = min(1.0, komsu(r, math.sin(r.randint(0, 128) * math.pi / 256)))
    else:
        x = r.choice([1.0, 0.5, 0.25, 0.75, bitten(r.getrandbits(61))])
    return -x if r.random() < 0.4 else x


def isaret(r, x):
    return -x if r.random() < 0.4 else x


def nokta(r):
    z = r.random()
    if z < 0.1:
        return r.choice(OZEL), r.choice(OZEL)
    if z < 0.3:
        y, x = r.uniform(0, 1), r.uniform(0, 1)
    elif z < 0.45:
        a, b = r.randint(0, 128) * math.pi / 256, r.choice([1, 1e-300, 1e300, 7])
        y, x = komsu(r, math.sin(a) * b), komsu(r, math.cos(a) * b)
    elif z < 0.6:
        y, x = float(r.randint(0, 50)), float(r.randint(0, 50))
    elif z < 0.7:
        y, x = arti(r), arti(r)
    elif z < 0.85:
        # Üs farkı dalların sınırında.
        e = r.randint(-900, 900)
        y, x = math.ldexp(r.uniform(1, 2), e), math.ldexp(r.uniform(1, 2), e + r.choice([-1, 1]) * r.randint(25, 66))
    else:
        # y/x = k · 2^-1075: normalaltında çoğu tam ortada (k tek).
        k, b = r.randint(1, 1 << r.randint(1, 30)), r.randint(1, 1 << r.randint(1, 22))
        e = r.randint(0, 1000)
        y, x = math.ldexp(float(k * b), e - 1075), math.ldexp(float(b), e)
    return isaret(r, y), isaret(r, x)


def uret(ad, n, r):
    if ad == "açı":
        ilk = [(y, x) for y in OZEL for x in OZEL]
        return ilk + [nokta(r) for _ in range(n)]
    if ad in ("arcsin", "arccos"):
        return [(0.0, None), (-0.0, None), (1.0, None), (-1.0, None)] + [(birim(r), None) for _ in range(n)]
    if ad == "arctan":
        return [(x, None) for x in OZEL] + [(r.choice([birim(r), aci(r), isaret(r, arti(r))]), None) for _ in range(n)]
    if ad == "küpkök":
        kup = [float(k**3) for k in range(1, 400)]
        return [(x, None) for x in OZEL + kup] + [(isaret(r, arti(r)), None) for _ in range(n)]
    if ad == "üstel":
        return [(x, None) for x in OZEL + [710.0, 709.782712893384, 709.7827128933841, -745.1332191019411, -745.1332191019412, -746.0, -746.5, -800.0, -1e300]] + [
            (r.choice([r.uniform(-746, 710), r.uniform(-746, -707), r.uniform(-2, 2), isaret(r, math.ldexp(r.uniform(1, 2), -r.randint(1, 60)))]), None)
            for _ in range(n)
        ]
    if ad in ("log2", "log10"):
        kesin = [math.ldexp(1.0, k) for k in range(-1074, 1024, 7)] + [float(10**k) for k in range(23)]
        return [(x, None) for x in kesin] + [(arti(r), None) for _ in range(n)]
    if ad == "üs":
        ilk = [(x, y) for x in OZEL for y in OZEL]
        return (ilk + [us_girdi(r) for _ in range(n)])[: max(n, len(ilk))]
    if ad == "log":
        return [(arti(r), None) for _ in range(n)]
    return [(x, None) for x in [*OZEL, 1e22, 6.381956970095103e18, math.pi, math.pi / 2, 131071.99999999999, 131072.0]] + [(aci(r), None) for _ in range(n)]


def yazi(x):
    return repr(x) if math.isfinite(x) else {math.inf: "s", -math.inf: "-s"}.get(x, "n")


def oku(s):
    return {"sonsuz": math.inf, "-sonsuz": -math.inf}[s] if "sonsuz" in s else math.nan if "Sayı" in s else float(s)


def dene(is_):
    ad, n, tohum, komut = is_
    g = uret(ad, n, random.Random(f"{tohum} {ad}"))
    girdi = "".join(f"{ad} {yazi(x)}" + ("" if y is None else f" {yazi(y)}") + "\n" for x, y in g)
    c = subprocess.run(komut, input=girdi, capture_output=True, text=True)
    sat = c.stdout.split("\n")[:-1]
    if c.returncode or len(sat) != len(g):
        return 1, f"{ad} çıkış {c.returncode} {len(sat)} {len(g)} {c.stderr[:600]}"
    fark, out = 0, []
    for (x, y), s in zip(g, sat):
        b, e = hakem(ad, x, y), oku(s)
        if bite(b) != bite(e) and not (math.isnan(b) and math.isnan(e)):
            fark += 1
            if fark <= 4:
                out.append(f"  {ad}({x!r}{'' if y is None else f', {y!r}'}) = {s}, doğrusu {b!r}")
    return fark, "\n".join(out + [f"{ad}: {len(g)} girdi, fark {fark}"])


def main():
    a = [x for x in sys.argv[1:] if not x.startswith("--")]
    n, tohum = int(a[0]), int(a[1])
    with tempfile.TemporaryDirectory() as d:
        kaynak = Path(d) / "m.ent"
        kaynak.write_text(PROGRAM)
        komut = [ENTOBI, str(kaynak)]
        if "--yerel" in sys.argv:
            subprocess.run([ENTOBI, "derle", str(kaynak), "-o", d + "/m"], check=True)
            komut = [d + "/m"]
        kotu = 0
        with Pool(int(os.environ.get("IS", "4"))) as p:
            for fark, yazi_ in p.imap(dene, [(ad, n, tohum, komut) for ad in a[2:] or ADLAR]):
                print(yazi_, flush=True)
                kotu += fark
    sys.exit(kotu > 0)


if __name__ == "__main__":
    main()
