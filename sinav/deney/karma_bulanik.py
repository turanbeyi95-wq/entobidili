#!/usr/bin/env python3
"""`tam` ile `ondalık` bir arada (öneri 025): karşılaştırma kesin, hesap en yakına yuvarlar, saklama değeri değiştirecekse panik.
Model Python'dur (onun tam/ondalık karşılaştırması kesindir). Sayılar 2^53, 2^63 ve ondalıkların tam komşuları çevresinden seçilir.

    python3 sinav/deney/karma_bulanik.py [karşılaştırma sayısı] [tohum]     ENTOBI
"""
import math, os, random, struct, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
EXE = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
ENB = 2**63 - 1
TIPLER = {"tam": (-(2**63), ENB), "kısa": None, "bayt": (0, 255), "tam32": (-(2**31), 2**31 - 1), "doğal32": (0, 2**32 - 1)}
del TIPLER["kısa"]
ISLEM = ["==", "!=", "<", "<=", ">", ">="]


def tam(r):
    k = r.randrange(6)
    n = [r.randrange(-9, 10), 2**53 + r.randrange(-4, 5), ENB - r.randrange(0, 1500), r.getrandbits(r.randrange(1, 64)), 2 ** r.randrange(53, 63) + r.randrange(-3, 4), int(math.ldexp(r.random(), 63))][k]
    n = min(n, ENB)
    return -n - r.randrange(2) if r.random() < 0.5 else n


def ondalik(r, n):
    k = r.randrange(8)
    if k == 0:
        return r.choice([math.inf, -math.inf, math.nan, 0.0, -0.0, 2.0**63, -(2.0**63), 1e300, 5e-324, 0.5, -0.5])
    if k == 1:
        return struct.unpack("d", r.randbytes(8))[0]
    x = float(n)
    for _ in range(r.choice([0, 0, 1, 1, 2])):
        x = math.nextafter(x, r.choice([-math.inf, math.inf]))
    return x


def yaz_o(x):
    if x != x:
        return "(0.0 / 0.0)"
    if math.isinf(x):
        return "(1.0 / 0.0)" if x > 0 else "(-1.0 / 0.0)"
    return f"({x!r})" if x < 0 or math.copysign(1, x) < 0 else repr(x)


def yaz_t(n):
    return f"(-{ENB} - 1)" if n == -(2**63) else f"({n})" if n < 0 else str(n)


def cikis_o(x):
    return "SayıDeğil" if x != x else ("sonsuz" if x > 0 else "-sonsuz") if math.isinf(x) else repr(x)


def karsi(op, a, b):
    return {"==": a == b, "!=": a != b, "<": a < b, "<=": a <= b, ">": a > b, ">=": a >= b}[op]


def program(r, adet):
    bas, kod, bek = [], [], []
    for t in TIPLER:
        for i, op in enumerate(ISLEM):
            bas.append(f"fonksiyon a_{t}_{i}(n: {t}, x: ondalık) -> metin döndür \"{{n {op} x}} {{x {op} n}} {{eğer n {op} x ise 1 yoksa 0 son}} {{eğer değil (x {op} n) ise 1 yoksa 0 son}}\" son")
    bas += [f"fonksiyon h{i}(n: tam, x: ondalık) -> metin döndür \"{{n {op} x}} {{x {op} n}}\" son" for i, op in enumerate("+-*")]
    bas.append("fonksiyon o(x: ondalık) -> ondalık döndür x son")
    bas.append("fonksiyon sakla(n: tam) -> ondalık döndür n son")
    d = lambda v: "doğru" if v else "yanlış"
    for _ in range(adet):
        t = r.choice(["tam"] * 6 + list(TIPLER))
        n = tam(r)
        lo, hi = TIPLER[t]
        if not lo <= n <= hi:
            n = r.randrange(lo, hi + 1)
        x, i = ondalik(r, n), r.randrange(6)
        op = ISLEM[i]
        a, b = karsi(op, n, x), karsi(op, x, n)
        kod.append(f"yaz(a_{t}_{i}({yaz_t(n)}, {yaz_o(x)}))")
        bek.append(f"{d(a)} {d(b)} {int(a)} {int(not b)}")
        if r.random() < 0.3:
            # Yazılı sayıyla.
            kod.append(f"yaz({yaz_t(n)} {op} {yaz_o(x)})")
            bek.append(d(a))
            if x == x and not math.isinf(x):
                kod.append(f"yaz({yaz_o(x)} {op} {yaz_t(n)}, o({yaz_o(x)}) {op} {yaz_t(n)}, {yaz_t(n)} {op} o({yaz_o(x)}))")
                bek.append(f"{d(b)} {d(b)} {d(a)}")
        if r.random() < 0.3:
            j, f = r.randrange(3), float(n)
            u, v = [(f + x, x + f), (f - x, x - f), (f * x, x * f)][j]
            kod.append(f"yaz(h{j}({yaz_t(n)}, {yaz_o(x)}))")
            bek.append(f"{cikis_o(u)} {cikis_o(v)}")
        m = tam(r)
        if int(float(m)) == m:
            kod.append(f"yaz(sakla({yaz_t(m)}))")
            bek.append(repr(float(m)))
    son = None
    while son is None or int(float(son)) == son:
        son = tam(r)
    kod.append(f"yaz(sakla({yaz_t(son)}))")
    return "\n".join(bas + kod) + "\n", "\n".join(bek) + "\n", f"{son} ondalıkta aynen yok"


def dene(a):
    tohum, adet = a
    kod, bek, panik = program(random.Random(tohum), adet)
    with tempfile.TemporaryDirectory() as t:
        Path(t, "a.ent").write_text(kod, encoding="utf-8")
        kos = lambda *k: subprocess.run(k, cwd=t, capture_output=True, text=True, timeout=100)
        d = kos(EXE, "derle", "a.ent", "-o", "a")
        if d.returncode:
            return f"{tohum}: derlenmedi\n{d.stderr[:800]}"
        for ad, y in (("sanal makine", kos(EXE, "a.ent")), ("yerel", kos("./a"))):
            if y.stdout != bek:
                c, b, k = y.stdout.split("\n"), bek.split("\n"), kod.split("\n")
                i = next((i for i, (p, q) in enumerate(zip(c, b)) if p != q), len(c) - 1)
                satir = k[len(k) - 1 - len(b) + i]
                return f"{tohum} {ad}: {satir}\n  çıkan {c[i]}\n  beklenen {b[i]}\n{y.stderr[:300]}"
            if panik not in y.stderr or y.returncode == 0:
                return f"{tohum} {ad}: panik yok: {panik}\n{y.stderr[:300]}"


SAKLA = """fonksiyon sakla(n: tam) -> ondalık döndür n son
yaz(sakla(argümanlar()[0].tam() yakala _ => 0))
"""


def sinirlar(tohum, adet):
    """Saklama sınırı: panik programı bitirdiğinden tek program çok kez, her seferinde başka sayıyla koşar."""
    r, kotu = random.Random(tohum), []
    sayilar = [s * (2**k + e) for k in (53, 54, 55, 62) for e in (-1, 0, 1, 2) for s in (1, -1)] + [ENB, ENB - 511, ENB - 512, -ENB, 0]
    sayilar += [tam(r) for _ in range(adet)]
    with tempfile.TemporaryDirectory() as t:
        Path(t, "s.ent").write_text(SAKLA, encoding="utf-8")
        d = subprocess.run([EXE, "derle", "s.ent", "-o", "s"], cwd=t, capture_output=True, text=True)
        if d.returncode:
            return [f"saklama programı derlenmedi\n{d.stderr[:500]}"]
        for n in sayilar:
            sigar = int(float(n)) == n
            for ad, k in (("sanal makine", [EXE, "s.ent"]), ("yerel", ["./s"])):
                y = subprocess.run([*k, str(n)], cwd=t, capture_output=True, text=True, timeout=20)
                if sigar and y.stdout != f"{float(n)!r}\n" or not sigar and (y.stdout or f"panik: {n} ondalıkta aynen yok" not in y.stderr):
                    kotu.append(f"saklama {ad}: {n} → {y.stdout!r} {y.stderr[:120]!r}")
    return kotu


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 20000
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    parca = 500
    with ThreadPoolExecutor(int(os.environ.get("IS", "2"))) as h:
        kotu = [x for x in h.map(dene, ((tohum * 1000 + i, parca) for i in range(max(1, n // parca)))) if x]
    kotu += sinirlar(tohum, 60)
    print("\n".join(kotu[:4]))
    print(f"{n} karma karşılaştırma, fark {len(kotu)}")
    return bool(kotu)


if __name__ == "__main__":
    sys.exit(main())
