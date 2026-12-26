#!/usr/bin/env python3
"""`bitler` (öneri 009, 5.3): rastgele programlar ↔ yerlesim_modeli.py (gcc ile sınanmış model), iki yolda.

  python3 sinav/deney/bitler_bulanik.py 600 <tohum>

Her program birkaç rastgele tip tanımlar, değerleri değişkende, yapı alanında, dizide, haritada, `T?`de ve küreselde tutup
rastgele okur ve yazar; beklenen çıktıyı model verir. Üçte biri sığmayan bir yazmayla biter: panik iletisi de beklenir.
ENTOBI: derleyici ikilisi. SAKLA=<klasör>: ayrışan programları yazar.
"""

import os
import random
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import yerlesim_modeli as M

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))
BIT = {"bayt": 8, "doğal16": 16, "doğal32": 32, "doğal64": 64}


def tip_uret(r, ad):
    """(model tipi, varsayılanlar, kaynak)"""
    taban = r.choice(list(BIT))
    kalan, alan = BIT[taban], []
    while kalan:
        n = min(kalan, r.choice([1, 1, 2, 3, 4, 5, 7, 8, 9, 12, 16, 17, 31, 32, 33, 40, 63, 64]))
        if len(alan) == 9:
            n = kalan
        ayr = r.random() < 0.2
        alan.append(("_" if ayr else f"a{len(alan)}", "mantık" if n == 1 and r.random() < 0.6 else n))
        kalan -= n
    if all(a == "_" for a, _ in alan):
        alan[0] = ("a0", alan[0][1])
    t = ("bitler", ad, taban, alan, False)
    vars_, satir = {}, [f"bitler {ad}: {taban}"]
    for i, (a, g) in enumerate(alan):
        s = f"    {a}: " + (g if g == "mantık" else f"{g} bit")
        if a != "_" and r.random() < 0.25:
            vars_[(i,)] = deger(r, g)
            s += f" = {yazim(g, vars_[(i,)])}"
        satir.append(s)
    return t, vars_, satir + ["son", ""]


def genis(g):
    return 1 if g == "mantık" else g


def deger(r, g):
    n = genis(g)
    return r.choice([0, 1, 2**n - 1, 2 ** (n - 1), r.randrange(2**n)]) % 2**n


def yazim(g, v):
    return ("yanlış", "doğru")[v] if g == "mantık" else str(v)


def okunan(g):
    return next(t for t, b in BIT.items() if b >= genis(g))


def goster(t, b):
    p = []
    for i, (a, g) in enumerate(t[3]):
        v = int(M.oku(t, b, (i,)))
        if a != "_" or v:
            p.append(f"{a}: {yazim(g, v)}")
    return f"{t[1]}({', '.join(p)})"


class Uret:
    def __init__(self, r):
        self.r, self.satir, self.bek, self.n = r, [], [], 0

    def yaz(self, *s):
        self.satir += s

    def bekle(self, ifade, sonuc):
        self.yaz(f"    yaz({ifade})")
        self.bek.append(sonuc)

    def ad(self):
        self.n += 1
        return f"v{self.n}"

    def sayi_ifadesi(self, g, v):
        """v değerini veren ifade; yazılı, değişkenli, çağrılı."""
        r, t = self.r, okunan(g)
        if g == "mantık":
            return r.choice([yazim(g, v), f"değil {yazim(g, 1 - v)}", f"sayı{t}({v}) == 1", f"doğruMu({yazim(g, v)})"])
        k = r.random()
        if k < 0.3:
            return str(v)
        if k < 0.6:
            return f"sayı{t}({v})"
        ad = self.ad()
        if k < 0.8 or v >= 2**63:
            self.yaz(f"    değişken {ad}: {t} = {v}")
            return ad
        self.yaz(f"    değişken {ad} = {v}")
        return f"{ad}.{t}()"

    def kurucu(self, t, vars_):
        """(ifade, baytlar)"""
        r = self.r
        k = r.random()
        if k < 0.3:
            return f"{t[1]}.yeni()", M.yeni(t, vars_)
        if k < 0.6:
            n = BIT[t[2]]
            v = r.choice([r.getrandbits(n), 2**n - 1, 0, r.getrandbits(n) & r.getrandbits(n)])
            return f"{t[1]}.sayıdan({v})", v.to_bytes(n // 8, "little")
        d = {(i,): deger(r, g) for i, (a, g) in enumerate(t[3]) if a != "_"}
        arg = [(a, self.sayi_ifadesi(g, d[(i,)])) for i, (a, g) in enumerate(t[3]) if a != "_"]
        atla = [i for i, (a, _) in enumerate(t[3]) if a != "_" and (i,) in vars_]
        if r.random() < 0.5:
            r.shuffle(arg)
            dusen = {t[3][i][0]: i for i in atla if r.random() < 0.5}
            for a, i in dusen.items():
                d[(i,)] = vars_[(i,)]
            arg = [(a, e) for a, e in arg if a not in dusen]
            ifade = ", ".join(f"{a}: {e}" for a, e in arg)
        else:
            ifade = ", ".join(e for _, e in arg)
        return f"{t[1]}({ifade})", M.kur(t, list(d.items()))

    def oyna(self, t, yer, b):
        """`yer`deki b değerini okuyup yazar, son baytları döndürür."""
        r = self.r
        adli = [(i, a, g) for i, (a, g) in enumerate(t[3]) if a != "_"]
        for _ in range(r.randint(2, 7)):
            i, a, g = r.choice(adli)
            v = int(M.oku(t, b, (i,)))
            k = r.randrange(8)
            if k < 3:
                y = deger(r, g)
                self.yaz(f"    {yer}.{a} = {self.sayi_ifadesi(g, y)}")
                b = M.yaz(t, b, (i,), y)
            elif k == 3 and g != "mantık":
                y = r.randrange(2**g - v)
                self.yaz(f"    {yer}.{a} += {self.sayi_ifadesi(g, y)}")
                b = M.yaz(t, b, (i,), v + y)
            elif k == 4 and g != "mantık":
                y = deger(r, g)
                self.yaz(f"    {yer}.{a} ^= {self.sayi_ifadesi(g, y)}")
                b = M.yaz(t, b, (i,), v ^ y)
            elif k == 5:
                j, a2, g2 = r.choice(adli)
                if genis(g2) == genis(g) and (g2 == "mantık") == (g == "mantık"):
                    self.yaz(f"    {yer}.{a} = {yer}.{a2}")
                    b = M.yaz(t, b, (i,), int(M.oku(t, b, (j,))))
            elif k == 6:
                self.bekle(f"{yer}.{a}", yazim(g, v))
            else:
                self.bekle(f"{yer}, {yer}.sayı()", f"{goster(t, b)} {int.from_bytes(b, 'little')}")
        self.bekle(f"{yer}.sayı()", str(int.from_bytes(b, "little")))
        return b


def program(tohum):
    r = random.Random(tohum)
    u = Uret(r)
    bas, tipler = [], []
    for k in range(r.randint(1, 3)):
        t, v, s = tip_uret(r, f"T{k}")
        tipler.append((t, v))
        bas += s
    for t in BIT:
        bas += [f"fonksiyon sayı{t}(x: {t}) -> {t}", "    döndür x", "son"]
    bas += ["fonksiyon doğruMu(x: mantık) -> mantık", "    döndür x", "son"]
    for k, (t, _) in enumerate(tipler):
        bas += [f"yapı K{k}", "    ön: tam", f"    b: {t[1]}", f"    d: dizi<{t[1]}>", "son"]
        i, (a, g) = next((i, x) for i, x in enumerate(t[3]) if x[0] != "_")
        bas += [f"fonksiyon değiştiren{k}(değiştir x: {t[1]})", f"    x.{a} = {yazim(g, 1)}", "son"]
        bas += [f"değişken küresel{k} = {t[1]}.sayıdan(0)"]
    u.yaz("fonksiyon ana()")
    for _ in range(r.randint(2, 5)):
        k = r.randrange(len(tipler))
        t, vars_ = tipler[k]
        e, b = u.kurucu(t, vars_)
        e2, b2 = u.kurucu(t, vars_)
        ad = u.ad()
        i1 = next(i for i, x in enumerate(t[3]) if x[0] != "_")
        kap = r.choice(["yerel", "alan", "dizi", "alandaki", "harita", "belki", "küresel", "ödünç", "her"])
        if kap == "yerel":
            u.yaz(f"    değişken {ad} = {e}")
            if r.random() < 0.4:
                x = u.ad()
                u.yaz("    eğer doğru ise", f"    değiştir {x} = {ad}")
                b = u.oyna(t, x, b)
                u.yaz("    son")
            b = u.oyna(t, ad, b)
            u.yaz(f"    değiştiren{k}(değiştir {ad})")
            b = M.yaz(t, b, (i1,), 1)
            u.bekle(f"{ad}, {ad} == {e2}", f"{goster(t, b)} {('yanlış', 'doğru')[b == b2]}")
        elif kap == "alan":
            u.yaz(f"    değişken {ad} = K{k}(7, {e}, [])")
            if r.random() < 0.4:
                x = u.ad()
                u.yaz("    eğer doğru ise", f"    değiştir {x} = {ad}.b")
                b = u.oyna(t, x, b)
                u.yaz("    son")
            b = u.oyna(t, f"{ad}.b", b)
            u.bekle(ad, f"K{k}(ön: 7, b: {goster(t, b)}, d: [])")
        elif kap in ("dizi", "alandaki", "ödünç", "her"):
            u.yaz(f"    değişken {ad} = " + (f"K{k}(7, {t[1]}.sayıdan(0), [{e}, {e2}])" if kap == "alandaki" else f"[{e}, {e2}]"))
            d = ad + (".d" if kap == "alandaki" else "")
            if kap == "her":
                x = u.ad()
                i, a, g = r.choice([(i, a, g) for i, (a, g) in enumerate(t[3]) if a != "_"])
                y = deger(r, g)
                s = u.sayi_ifadesi(g, y)
                u.yaz(f"    her değiştir {x} {d} içinde", f"        {x}.{a} = {s}", "    son")
                b, b2 = M.yaz(t, b, (i,), y), M.yaz(t, b2, (i,), y)
            elif kap == "ödünç":
                x = u.ad()
                u.yaz("    eğer doğru ise", f"    değiştir {x} = {d}[-1]")
                b2 = u.oyna(t, x, b2)
                u.yaz("    son")
            else:
                sira = u.ad()
                u.yaz(f"    değişken {sira} = {r.choice(['1', '-1'])}")
                b2 = u.oyna(t, f"{d}[{sira}]", b2)
            u.bekle(d, f"[{goster(t, b)}, {goster(t, b2)}]")
            u.bekle(f"{d}.bul({t[1]}.sayıdan({int.from_bytes(b2, 'little')}))", "0" if b == b2 else "1")
        elif kap == "harita":
            u.yaz(f'    değişken {ad} = ["x": {e}]')
            b = u.oyna(t, f'{ad}["x"]', b)
            u.bekle(ad, f'["x": {goster(t, b)}]')
        elif kap == "belki":
            u.yaz(f"    değişken {ad}: {t[1]}? = {e}", f"    eğer {ad} != yok ise")
            b = u.oyna(t, ad, b)
            u.yaz("    son")
            u.bekle(f"{ad}, {ad} == {e2}", f"{goster(t, b)} {('yanlış', 'doğru')[b == b2]}")
        else:
            u.yaz(f"    küresel{k} = {e}")
            b = u.oyna(t, f"küresel{k}", b)
            u.bekle(f"küresel{k}", goster(t, b))
    panik = None
    dar = [(k, a, g) for k, (t, _) in enumerate(tipler) for a, g in t[3] if a != "_" and g != "mantık" and g not in BIT.values()]
    if dar and r.random() < 0.4:
        k, a, g = r.choice(dar)
        ad = u.ad()
        ust = BIT[okunan(g)]
        v = r.choice([2**g, 2**g + 1, 2**ust - 1, r.randrange(2**g, 2**ust)])
        u.yaz(f"    değişken {ad} = T{k}.sayıdan(0)", f"    {ad}.{a} = sayı{okunan(g)}({v})", f"    yaz({ad})")
        panik = f"sayı taşması: {v}, {g} bitlik alana sığmıyor (0 ile {2**g - 1} arası)"
    return "\n".join(bas + u.satir + ["son", "ana()", ""]), "\n".join(u.bek) + "\n", panik


def kos(tohum, klasor):
    kaynak, bek, panik = program(tohum)
    yol = klasor / f"p{tohum}.ent"
    yol.write_text(kaynak)
    ikili = klasor / f"p{tohum}"
    sorun = []
    for ad, komut in [("sanal", [ENTOBI, yol]), ("derle", [ENTOBI, "derle", yol, "-o", ikili]), ("yerel", [ikili])]:
        c = subprocess.run(komut, capture_output=True, text=True, timeout=60, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
        if ad == "derle":
            if c.returncode:
                sorun.append(f"derlenmedi: {c.stderr[:600]}")
                break
            continue
        if c.stdout != bek:
            ilk = next((x for x in zip(c.stdout.split("\n") + [""], bek.split("\n") + [""]) if x[0] != x[1]), None)
            sorun.append(f"{ad}: çıktı ≠ model: {ilk}\n{c.stderr[:600]}")
        elif (panik or "") not in c.stderr or bool(panik) != bool(c.returncode):
            sorun.append(f"{ad}: çıkış {c.returncode}, beklenen panik: {panik}\n{c.stderr[:600]}")
    ikili.unlink(missing_ok=True)
    if sorun and "SAKLA" in os.environ:
        Path(os.environ["SAKLA"]).mkdir(parents=True, exist_ok=True)
        (Path(os.environ["SAKLA"]) / yol.name).write_text(kaynak)
    yol.unlink()
    return tohum, sorun, len(bek.splitlines()), bool(panik)


def main():
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    with tempfile.TemporaryDirectory() as k, ThreadPoolExecutor(int(os.environ.get("IS", "2"))) as h:
        s = list(h.map(lambda i: kos(tohum * 1_000_000 + i, Path(k)), range(n)))
    kotu = [x for x in s if x[1]]
    for t, sorun, *_ in kotu[:5]:
        print(f"--- {t}", *sorun, sep="\n")
    print(f"tohum {tohum}: {n} program, {sum(x[2] for x in s)} satır, {sum(x[3] for x in s)} panik; ayrışan {len(kotu)}")
    sys.exit(bool(kotu))


if __name__ == "__main__":
    main()
