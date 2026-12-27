#!/usr/bin/env python3
"""Sabit tablolar: yazılmayan `sabit t = [1, 2, …]` programın içinde durur, sığdığı kanıtlanan sıra denetlenmez.
Rastgele tablolar, sıralar ve tabloyu kopyalayıp değiştiren kod: sanal makine = yerel = Python modeli (değer ve panik).
Kullanım: ENTOBI=… tablo_bulanik.py <program sayısı> <tohum>   (IS: paralel iş)"""
import os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ENTOBI = os.environ.get("ENTOBI", str(Path(__file__).resolve().parents[2] / "target/release/entobi"))
SAYI = {"tam": (-2**63, 2**63 - 1), "bayt": (0, 255), "doğal16": (0, 65535), "doğal32": (0, 2**32 - 1), "tam8": (-128, 127), "tam16": (-32768, 32767), "tam32": (-2**31, 2**31 - 1)}


def tablo(R):
    t = R.choice([*SAYI, "tam", "mantık", "ondalık"]); n = R.choice([1, 2, 3, 4, 7, 8, 16, 17, 64, 255, 256, 257, 300])
    if t == "mantık": v = [R.random() < 0.5 for _ in range(n)]
    elif t == "ondalık": v = [R.randint(-999, 999) / 8 for _ in range(n)]
    else: a, u = SAYI[t]; v = [R.choice([a, u, R.randint(a, u), R.randint(max(a, -9), min(u, 9))]) for _ in range(n)]
    if t == "tam": v = [max(x, a + 1) for x in v]
    return t, v


def yaz(t, x): return ("doğru" if x else "yanlış") if t == "mantık" else str(x)


def sira(R, n, d):
    """(metin, hesap): `tam` sonuçlu sıra; girdiler a: tam, b: bayt, w: doğal32, c: tam8."""
    z = R.random()
    if d == 0 or z < 0.25:
        k = R.choice([0, 1, n - 1, n, R.randrange(2 * n + 1)])
        return R.choice([("a", lambda g: g["a"]), ("b.tam()", lambda g: g["b"]), ("w.tam()", lambda g: g["w"]), ("c", lambda g: g["c"]), ("c.tam()", lambda g: g["c"]), (str(k), lambda g: k)])
    if z < 0.6:
        m = R.choice([n - 1, n, 0, 1, 255, 2**R.randrange(9) - 1]); s, f = sira(R, n, d - 1)
        return (f"({s} & {m})", lambda g: f(g) & m) if R.random() < 0.7 else (f"({m} & {s})", lambda g: f(g) & m)
    if z < 0.75: k = R.randrange(34); s, f = sira(R, n, d - 1); return f"({s} >> {k})", lambda g: f(g) >> k
    if z < 0.9: s, f = sira(R, n, d - 1); u, h = sira(R, n, d - 1); return f"({s} + {u})", lambda g: tasma(f(g) + h(g))
    k = R.choice([24, 28, 30]); m = R.choice([1, 3, 255]); return f"((w >> {k}) & {m}).tam()", lambda g: (g["w"] >> k) & m


class Panik(Exception): pass
def tasma(x):
    if not -2**63 <= x < 2**63: raise Panik
    return x
def oge(v, i):
    if not -len(v) <= i < len(v): raise Panik
    return v[i]


def program(R):
    f, beklenen = [], []
    for k in range(R.randint(1, 3)):
        t, v = tablo(R); n = len(v); tip = f": dizi<{t}{R.choice(['', f', {n}']) if t not in ('ondalık', 'mantık') else ''}>"; s, h = sira(R, n, 3); tur = R.randrange(7)
        f.append(f"fonksiyon f{k}(a: tam, b: bayt, w: doğal32, c: tam8) -> {t}"); f.append(f"    {'değişken' if tur == 5 else 'sabit'} t{tip} = [{', '.join(yaz(t, x) for x in v)}]")
        j = R.randrange(n); y = v[R.randrange(n)]
        if tur == 1: f += [f"    değişken d = t", f"    d[{j}] = {yaz(t, y)}", f"    eğer a == 3 ise\n        döndür d[{j}]\n    son"]
        elif tur == 2: f += [f"    sabit g = fonksiyon(i: tam) -> {t} döndür t[i] son", f"    eğer a == 3 ise\n        döndür g({j})\n    son"]
        elif tur == 3: f += [f"    eğer a == 3 ise\n        değişken d: dizi<dizi<{t}{tip.split(t, 1)[1][:-1]}>> = [t]\n        d[0][{j}] = {yaz(t, y)}\n        döndür d[0][{j}]\n    son"]
        elif tur == 5: f += [f"    eğer a == 3 ise\n        t[{j}] = {yaz(t, y)}\n        döndür t[{j}]\n    son"]      # yazılan tablo her çağrıda yeni kurulur
        elif tur == 6:      # döndürülen tabloyu çağıran değiştirir
            f.insert(len(f) - 2, f"fonksiyon v{k}() -> dizi<{t}>\n    sabit t: dizi<{t}> = [{', '.join(yaz(t, x) for x in v)}]\n    döndür t\nson")
            f += [f"    değişken d = v{k}()\n    sabit ilk = d[{j}]\n    d[{j}] = {yaz(t, y)}\n    eğer a == 3 ise\n        döndür ilk\n    son"]
        elif tur == 4: f += ["    sabit u = t", f"    eğer a == 3 ise\n        döndür u[{j}]\n    son"]
        f += [f"    döndür t[{s}]", "son"]
        for _ in range(3):
            g = dict(a=R.choice([3, 0, 1, n - 1, n, -1, -n, -n - 1, 2**63 - 1, -2**63 + 1, R.randint(-300, 300)]), b=R.randrange(256), w=R.choice([0, 255, 2**32 - 1, R.randrange(2**32)]), c=R.choice([-128, -1, 0, 1, 127, R.randint(-128, 127)]))
            f.append(f"yaz(f{k}({g['a']}, {g['b']}, {g['w']}, {g['c']}))")
            if beklenen and beklenen[-1] is None: continue
            try: x = (y if tur in (1, 3, 5) else v[j]) if tur and g["a"] == 3 else oge(v, h(g))
            except Panik: beklenen.append(None); continue
            beklenen.append(yaz(t, x))
    return "\n".join(f) + "\n", beklenen


def sina(no):
    R = random.Random(f"{TOHUM}/{no}"); kaynak, b = program(R); d = Path(KL) / f"{no}.ent"; d.write_text(kaynak); ik = d.with_suffix("")
    p = subprocess.run([ENTOBI, "derle", d, "-o", ik], capture_output=True, text=True, stdin=subprocess.DEVNULL)
    # Boyu yazılı dizide yazılı sıra derlerken denetlenir.
    if "hata[T116]" in p.stderr and "sırası dizinin dışında" in p.stderr: return None, b
    if p.returncode: return f"{no}: derlenmedi\n{p.stdout}{p.stderr}"[:1500], b
    s = [subprocess.run(k, capture_output=True, text=True, stdin=subprocess.DEVNULL, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"}) for k in ([ENTOBI, d], [ik])]
    for ad, r in zip(("sanal", "yerel"), s):
        bek = [x for x in b if x is not None]
        if r.stdout.split() != bek or (r.returncode != 0) != (None in b) or r.returncode not in (0, 101, 1): return f"{no} {ad}: çıkış {r.returncode}\n{r.stdout[-300:]}{r.stderr[:500]}\nbeklenen {b}\n{kaynak[:3000]}", b
    if len({r.stderr.partition("panik:")[2].split(" --> ")[0] for r in s}) != 1: return f"{no}: ileti farklı\n{s[0].stderr[:400]}\n{s[1].stderr[:400]}", b
    d.unlink(); ik.unlink()
    return None, b


N, TOHUM = int(sys.argv[1]), sys.argv[2]
with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as KL, ThreadPoolExecutor(int(os.environ.get("IS", "6"))) as h:
    S = list(h.map(sina, range(N)))
kotu = [x for x, _ in S if x]
print(f"{N} program, {sum(None in b for _, b in S)} panikli, fark {len(kotu)}")
for x in kotu[:3]: print(x)
sys.exit(bool(kotu))
