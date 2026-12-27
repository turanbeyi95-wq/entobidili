#!/usr/bin/env python3
"""Ölçü birimleri (öneri 032): rastgele ifadeler; sanal makine = yerel = model (ayrı yazılmış birim çizelgesi, kesin kesirler).

python3 sinav/deney/birim_bulanik.py 6000 <tohum>
"""
import json
import math
import os
import random
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction as F
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
PI = F(31415926535897932384626433832795028841971693993751, 10**49)

# Ad → (temel birimler, SI katsayısı). Derleyicidekinden bağımsız: SI tanımlarından elle yazıldı.
SI = {
    "N": "kg m sn-2", "Pa": "kg m-1 sn-2", "J": "kg m2 sn-2", "W": "kg m2 sn-3", "C": "A sn", "V": "kg m2 sn-3 A-1",
    "ohm": "kg m2 sn-3 A-2", "F": "kg-1 m-2 sn4 A2", "Wb": "kg m2 sn-2 A-1", "T": "kg sn-2 A-1", "H": "kg m2 sn-2 A-2",
    "Hz": "sn-1", "radyan": "", "kg": "kg", "m": "m", "A": "A", "K": "K", "mol": "mol", "cd": "cd", "sn": "sn",
}  # fmt: skip


def coz(s):
    r = {}
    for p in s.split():
        ad = p.rstrip("-0123456789")
        r[ad] = int(p[len(ad) :] or 1)
    return r


B = {k: (coz(v), F(1)) for k, v in SI.items()}
ACIK = set(SI)
for on, kat in (("m", F(1, 10**3)), ("µ", F(1, 10**6)), ("n", F(1, 10**9)), ("p", F(1, 10**12)), ("k", F(10**3)), ("M", F(10**6)), ("G", F(10**9)), ("T", F(10**12))):
    for u in "N Pa J W C V ohm F Wb T H".split():
        B[on + u] = (B[u][0], kat)
    for u in ("m", "sn", "A", "mol") if kat < 1 else ("Hz",):
        B[on + u] = (B[u][0], kat)
    if kat < 1:
        B[on + "g"] = ({"kg": 1}, kat / 1000)
        B[on + "L"] = ({"m": 3}, kat / 1000)
    else:
        B[on + "eV"] = (B["J"][0], kat * F(1602176634, 10**28))
for ad, tem, kat in (
    ("km", "m", F(1000)), ("dm", "m", F(1, 10)), ("cm", "m", F(1, 100)), ("inç", "m", F(254, 10000)), ("g", "kg", F(1, 1000)),
    ("ton", "kg", F(1000)), ("L", "m3", F(1, 1000)), ("dL", "m3", F(1, 10**4)), ("cL", "m3", F(1, 10**5)), ("dk", "sn", F(60)),
    ("saat", "sn", F(3600)), ("gün", "sn", F(86400)), ("bar", SI["Pa"], F(10**5)), ("mbar", SI["Pa"], F(100)), ("atm", SI["Pa"], F(101325)),
    ("eV", SI["J"], F(1602176634, 10**28)), ("derece", "", PI / 180),
):  # fmt: skip
    B[ad] = (coz(tem), kat)
ADLAR = sorted(B)


def carp(a, b, k=1):
    r = dict(a)
    for u, e in b.items():
        r[u] = r.get(u, 0) + k * e
    return {u: e for u, e in r.items() if e}


def ac(u):
    """Birimin tipteki hâli: katsayısı 1 olan türetilmiş birim açılır, ötekiler kendisidir."""
    r = {}
    for ad, e in u.items():
        r = carp(r, B[ad][0] if ad in ACIK else {ad: 1}, e)
    return r


def si(u):
    d, k = {}, F(1)
    for ad, e in u.items():
        d = carp(d, B[ad][0], e)
        k *= B[ad][1] ** e
    return d, k


def yaz(r, u):
    """Birimi rastgele sırada, üsleri bazen yineleyerek yazar."""
    ust, alt = [], []
    for ad, e in u.items():
        t = abs(e)
        while t:
            n = t if t < 10 and r.random() < 0.7 else r.randint(1, min(t, 9))
            t -= n
            (ust if e > 0 else alt).append(ad + (str(n) if n > 1 else ""))
    r.shuffle(ust)
    r.shuffle(alt)
    return "*".join(ust or ["1"]) + "".join("/" + x for x in alt)


def rast_birim(r):
    u = {}
    for _ in range(r.choice([1, 1, 1, 2, 2, 3])):
        u = carp(u, {r.choice(ADLAR if r.random() < 0.5 else ["m", "km", "sn", "saat", "kg", "g", "N", "J", "cm", "derece"]): 1}, r.choice([1, 1, -1, 2, -2]))
    return u


def sayi(r):
    return r.choice([r.randint(0, 9), r.randint(1, 1000), round(r.uniform(0, 100), r.randint(1, 4)), r.uniform(1e-3, 1e3)])


def yap(r, d, u=None):
    """(metin, değer, tipteki birim). `u` verilirse sonuç o birimde olur."""
    k = r.random()
    if d == 0 or k < 0.2:
        w = rast_birim(r) if u is None else u
        x = sayi(r)
        return (f"{x}<{yaz(r, w)}>" if w else f"{float(x)}"), float(x), ac(w)
    if k < 0.45:
        a, x, w = yap(r, d - 1, u)
        b, y, _ = yap(r, d - 1, w)
        op = r.choice("+-")
        return f"({a} {op} {b})", x + y if op == "+" else x - y, w
    if k < 0.75:
        op = r.choice("*/")
        if u is None:
            (a, x, w), (b, y, v) = yap(r, d - 1), yap(r, d - 1)
        else:
            b, y, v = yap(r, d - 1)
            a, x, w = yap(r, d - 1, carp(u, v, -1 if op == "*" else 1))
        if op == "/" and y == 0:
            return yap(r, d, u)
        return f"({a} {op} {b})", x * y if op == "*" else x / y, carp(w, v, 1 if op == "*" else -1)
    if k < 0.8:
        a, x, w = yap(r, d - 1, u)
        return f"(-{a})", -x, w
    if k < 0.85:
        a, x, w = yap(r, d - 1, u)
        return f"{a}.mutlak()", abs(x), w
    if k < 0.9:
        a, x, w = yap(r, d - 1, u)
        b, y, _ = yap(r, d - 1, w)
        ad = r.choice(["enBüyük", "enKüçük"])
        return f"{ad}({a}, {b})", (max if ad == "enBüyük" else min)(x, y), w
    if k < 0.95 and u is not None or u is None and k < 0.95:
        w = rast_birim(r) if u is None else u
        a, x, v = yap(r, d - 1, carp(w, w))
        if x < 0:
            return yap(r, d, u)
        return f"karekök({a})", math.sqrt(x), ac(w)
    a, x, w = yap(r, d - 1, u)
    b, y, _ = yap(r, d - 1, w)
    return f"[{a}, {b}].enBüyük()", max(x, y), w


def cevrim(r):
    """Aynı büyüklüğün iki birimi: (metin, değer, kaynak, hedef, kesin sonuç)."""
    while True:
        a = rast_birim(r)
        b = {}
        for ad, e in a.items():
            es = [x for x in ADLAR if B[x][0] == B[ad][0]]
            b = carp(b, {r.choice(es): e})
        (da, ka), (db, kb) = si(a), si(b)
        o = ka / kb
        if da != db or not ac(a):
            continue
        x = float(sayi(r))
        # İki yuvarlama en çok 1,5 basamak eder; π'nin kuvveti ayrıca yuvarlanır.
        pay = F(3, 2) if abs(a.get("derece", 0) - b.get("derece", 0)) < 2 else 4
        return f"{x!r}<{yaz(r, a)}>.çevir<{yaz(r, b)}>()", pay, b, F(x) * o


def program(tohum):
    r = random.Random(tohum)
    s, bek, hata = [], [], []
    for i in range(40):
        try:
            if r.random() < 0.3:
                m, x, b, kesin = cevrim(r)
                b, tur = ac(b), "c"
            else:
                m, x, b = yap(r, r.randint(1, 4))
                kesin, tur = x, "h"
        except (OverflowError, ZeroDivisionError):
            continue
        if any(abs(e) > 9 for e in b.values()) and r.random() < 0.9 or tur == "h" and (math.isinf(x) or math.isnan(x)):
            continue
        # Tip, modelin birimiyle yazılır; sonuç birimden ayrılıp okunur.
        t = f"ondalık<{yaz(r, b)}>" if b else "ondalık"
        s.append(f"sabit a{i}: {t} = {m}\nyaz(a{i}{f' / 1<{yaz(r, b)}>' if b else ''})")
        bek.append((tur if tur == 'h' else x, kesin, m))
        # Aynı ifade yanlış birimle: her satır ayrı bir hata.
        w = carp(b, {r.choice(["m", "sn", "km", "derece", "kg", "saat"]): r.choice([1, -1])})
        y = f"ondalık<{yaz(r, w)}>" if w else "ondalık"
        hata.append(r.choice([f"sabit b{i}: {y} = {m}", f"yaz({m} + {f'1<{yaz(r, w)}>' if w else '1.0'})", f"yaz({f'1<{yaz(r, w)}>' if w else '1.0'} < {m})", f"yaz({m}.çevir<{yaz(r, carp(b, {'cd': 1}))}>())" if b else f"yaz({m} - 1<m>)"]))
    return s, bek, hata


def kos(tohum):
    s, bek, hata = program(tohum)
    kotu = []
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as t:
        p, h = Path(t, "a.ent"), Path(t, "h.ent")
        p.write_text("\n".join(s) + "\n")
        a = subprocess.run([ENTOBI, str(p)], capture_output=True, text=True, timeout=60)
        d = subprocess.run([ENTOBI, "derle", str(p), "-o", str(Path(t, "a"))], capture_output=True, text=True, timeout=60)
        y = subprocess.run([str(Path(t, "a"))], capture_output=True, text=True, timeout=60) if d.returncode == 0 else d
        h.write_text("\n".join(hata) + "\n")
        j = subprocess.run([ENTOBI, "denetle", "--json", str(h)], capture_output=True, text=True, timeout=60).stdout
    if a.returncode or y.returncode or a.stdout != y.stdout:
        return len(s), [f"tohum {tohum}: çıkış {a.returncode}/{y.returncode}, aynı {a.stdout == y.stdout}\n{a.stderr[:900]}{y.stderr[:300]}"]
    for g, (tur, k, m) in zip(a.stdout.split(), bek, strict=True):
        g = float(g)
        if tur == "h" and g != k or tur != "h" and abs(F(g) - k) > tur * F(math.ulp(g)):
            kotu.append(f"tohum {tohum}: {m} → {g!r}, beklenen {float(k)!r}")
    # Uyarı istenmez, her satırda tam bir hata istenir.
    satir = [(x["satir"], x["kod"]) for x in map(json.loads, j.splitlines()) if x["duzey"] == "hata"]
    if [x for x, _ in satir] != list(range(1, len(hata) + 1)) or any(k not in ("T002", "T134") for _, k in satir):
        eksik = set(range(1, len(hata) + 1)) ^ {x for x, _ in satir}
        kotu.append(f"tohum {tohum}: hata satırları farklı: {[(i, hata[i - 1]) for i in sorted(eksik)][:3]} {[x for x in satir if x[1] not in ('T002', 'T134')][:3]}")
    return len(s) + len(hata), kotu


def main():
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    top, kotu = 0, []
    with ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        for k, b in h.map(kos, range(tohum * 100000, tohum * 100000 + max(1, n // 40))):
            top += k
            kotu += b
    print("\n".join(kotu[:8]))
    print(f"{top} ifade, {len(kotu)} fark")
    return bool(kotu)


if __name__ == "__main__":
    sys.exit(main())
