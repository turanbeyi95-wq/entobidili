#!/usr/bin/env python3
"""`yerleşim` (öneri 009, 5.2 ve 5.5): rastgele programlar ↔ yerlesim_modeli.py (gcc ile sınanmış model), iki yolda.

  python3 sinav/deney/yerlesim_bulanik.py 2000 <tohum>

Her program iç içe yapılar tanımlar (ayrılmış alan, `bitler`, dizi, büyük uçlu alan, varsayılan), değerleri `yeni`, `baytlardan`
ve kurucuyla kurar, alanları ve iç değerleri okuyup yazar, baytlara çevirir. Model değeri bayt olarak tutar, Entobi açılmış.
ENTOBI: derleyici ikilisi. SAKLA=<klasör>: ayrışan programları yazar. IS: aynı anda kaç program (2).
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
BIT = {ad: b for ad, (b, _) in M.SAYI.items()}


# ---- rastgele tanım ----
class Tanim:
    def __init__(self, r):
        self.r, self.no, self.satir, self.yapilar, self.bitler, self.vars = r, 0, [], [], [], {}

    def sayi(self):
        ad = self.r.choice(list(M.SAYI))
        return ("sayı", ad, BIT[ad] > 8 and self.r.random() < 0.35)

    def bit_tipi(self):
        r = self.r
        if self.bitler and r.random() < 0.4:
            t = r.choice(self.bitler)
            return (*t[:4], t[2] != "bayt" and r.random() < 0.4)
        self.no += 1
        taban, ad = r.choice(["bayt", "doğal16", "doğal32", "doğal64"]), f"B{self.no}"
        kalan, alan = BIT[taban], []
        while kalan:
            n = kalan if len(alan) == 6 else min(kalan, r.choice([1, 1, 2, 3, 4, 5, 7, 8, 12, 20, 33, 64]))
            alan.append(("_" if alan and r.random() < 0.25 else f"a{len(alan)}", "mantık" if n == 1 and r.random() < 0.5 else n))
            kalan -= n
        self.satir.append(f"bitler {ad}: {taban}")
        for i, (a, g) in enumerate(alan):
            s = f"    {a}: " + (g if g == "mantık" else f"{g} bit")
            if a != "_" and r.random() < 0.2:
                self.vars[ad, i] = v = r.randrange(2 ** M.bit_boyu(g))
                s += f" = {yazim(g, v)}"
            self.satir.append(s)
        self.satir += ["son", ""]
        self.bitler.append(("bitler", ad, taban, alan, False))
        return (*self.bitler[-1][:4], taban != "bayt" and r.random() < 0.4)

    def tip(self, derin):
        z = self.r.random()
        if derin == 0 or z < 0.45:
            return self.sayi()
        if z < 0.65:
            return self.bit_tipi()
        if z < 0.83:
            return ("dizi", self.tip(derin - 1), self.r.randint(1, 4))
        if self.yapilar and self.r.random() < 0.4:
            return self.r.choice(self.yapilar)
        return self.yapi(derin - 1)

    def yapi(self, derin):
        r = self.r
        alan = [("_" if r.random() < 0.18 else f"a{i}", self.tip(derin)) for i in range(r.randint(1, 5))]
        if all(a == "_" for a, _ in alan):
            alan[-1] = ("a9", alan[-1][1])
        self.no += 1
        ad = f"Y{self.no}"
        self.satir.append(f"yapı {ad} yerleşim {sum(M.boy(x) for _, x in alan)}")
        for i, (a, x) in enumerate(alan):
            s = f"    {a}: {yaz_tip(x)}"
            if a != "_" and x[0] == "sayı" and r.random() < 0.2:
                self.vars[ad, i] = v = r.choice(uclari(x[1]))
                s += f" = {v}"
            self.satir.append(s)
        self.satir += ["son", ""]
        self.yapilar.append(("yapı", ad, sum(M.boy(x) for _, x in alan), alan))
        return self.yapilar[-1]


def uclari(ad):
    b, isaret = M.SAYI[ad]
    lo, hi = (-(1 << b - 1), (1 << b - 1) - 1) if isaret else (0, (1 << b) - 1)
    # `-9223372036854775808` yazılamaz (eksi, sayıdan ayrı bir işlemdir).
    return [max(lo, 1 - (1 << 63)), hi, 0, 1, 0x12 % (hi + 1), random.Random(f"{ad}").randrange(hi)]


def yaz_tip(t):
    if t[0] == "sayı":
        return "büyükUçlu " * t[2] + t[1]
    if t[0] == "bitler":
        return "büyükUçlu " * t[4] + t[1]
    return t[1] if t[0] == "yapı" else f"dizi<{yaz_tip(t[1])}, {t[2]}>"


def yalin_tip(t):
    return yaz_tip(t).replace("büyükUçlu ", "")


def yazim(g, v):
    return ("yanlış", "doğru")[v] if g == "mantık" else str(v)


# ---- modelin değeri: baytlar ----
def goster(t, b):
    """`yaz(x)`in verdiği metin."""
    if t[0] == "sayı":
        return str(M.oku(t, b, ()))
    if t[0] == "dizi":
        n = M.boy(t[1])
        return "[" + ", ".join(goster(t[1], b[i * n:(i + 1) * n]) for i in range(t[2])) + "]"
    p, off = [], 0
    for i, (a, x) in enumerate(t[3]):
        if t[0] == "bitler":
            v = int(M.oku(t, b, (i,)))
            if a != "_" or v:
                p.append(f"{a}: {yazim(x, v)}")
            continue
        ic = b[off:off + M.boy(x)]
        off += len(ic)
        if a != "_":
            p.append(f"{a}: {goster(x, ic)}")
        elif any(ic):
            # Ayrılmış alan sayı ya da bayt olarak görünür.
            if x[0] == "bitler":
                x = ("sayı", x[2], x[4])
            p.append("_: " + (goster(x, ic) if x[0] == "sayı" else str(list(ic))))
    return f"{t[1]}({', '.join(p)})"


def koy(b, off, ic):
    return b[:off] + ic + b[off + len(ic):]


def yeni(t, vars_):
    """Varsayılanlar her derinlikte geçerlidir."""
    b = bytes(M.boy(t))
    if t[0] == "dizi":
        return yeni(t[1], vars_) * t[2]
    if t[0] == "sayı":
        return b
    for i, (a, x) in enumerate(t[3]):
        if (t[1], i) in vars_:
            b = M.yaz(t, b, (i,), vars_[t[1], i])
        elif t[0] == "yapı" and a != "_":
            b = koy(b, M.yer(t, (i,))[1], yeni(x, vars_))
    return b


class Uret:
    def __init__(self, r, tanim):
        self.r, self.t, self.satir, self.bek, self.n = r, tanim, [], [], 0

    def yaz(self, s):
        self.satir.append("    " + s)

    def bekle(self, ifade, sonuc):
        self.yaz(f"yaz({ifade})")
        self.bek.append(sonuc)

    def ad(self):
        self.n += 1
        return f"v{self.n}"

    def deger(self, t):
        """Rastgele baytlar (ayrılmışlar 0): kurucuyla yazılabilen değer."""
        r = self.r
        b = bytes(M.boy(t))
        for y in M.uclar(t):
            b = M.yaz(t, b, y, self.uc(t, y))
        return b if r.random() < 0.9 else bytes(len(b))

    def uc(self, t, y):
        x, _, bit = M.yer(t, y)
        if bit:
            return self.r.choice([0, 1, 2 ** bit[1] - 1, self.r.randrange(2 ** bit[1])])
        return self.r.choice(uclari(x[1]))

    def ifade(self, t, b):
        """Değeri b olan ifade (ayrılmışlar 0)."""
        r = self.r
        if t[0] == "sayı":
            v = M.oku(t, b, ())
            return f"s{t[1]}({v})" if r.random() < 0.3 else str(v)
        if t[0] == "dizi":
            n = M.boy(t[1])
            p = [b[i * n:(i + 1) * n] for i in range(t[2])]
            return f"[{self.ifade(t[1], p[0])}; {t[2]}]" if len(set(p)) == 1 and r.random() < 0.7 else "[" + ", ".join(self.ifade(t[1], x) for x in p) + "]"
        arg = []
        for i, (a, x) in enumerate(t[3]):
            if a != "_":
                if t[0] == "bitler":
                    e = yazim(x, int(M.oku(t, b, (i,))))
                else:
                    o = M.yer(t, (i,))[1]
                    e = self.ifade(x, b[o:o + M.boy(x)])
                arg.append((a, e))
        if r.random() < 0.5:
            r.shuffle(arg)
            return f"{t[1]}({', '.join(f'{a}: {e}' for a, e in arg)})"
        return f"{t[1]}({', '.join(e for _, e in arg)})"

    def kur(self, t):
        """(ifade, baytlar)"""
        r = self.r
        k = r.random()
        if k < 0.3:
            return f"{t[1]}.yeni()", yeni(t, self.t.vars)
        if k < 0.75:
            b, on = r.randbytes(M.boy(t)), r.randrange(4)
            if r.random() < 0.2:
                b = bytes(x if r.random() < 0.3 else 0 for x in b)
            veri = r.randbytes(on) + b + r.randbytes(r.randrange(3))
            v = self.ad()
            self.yaz(f"değişken {v}: dizi<bayt> = {list(veri)}")
            sira = r.choice([str(on), f"s{r.choice(['bayt', 'doğal64', 'tam32', 'tam'])}({on})"])
            if on == 0 and r.random() < 0.5:
                return f"({t[1]}.baytlardan({v}) ?? {t[1]}.yeni())", b
            return f"({t[1]}.baytlardan({v}, {sira}) ?? {t[1]}.yeni())", b
        b = self.deger(t)
        return self.ifade(t, b), b

    def yol(self, t, ic=False):
        """Adlı alanlardan rastgele bir yol; `ic`: uca kadar inmeden durabilir. (yol, Entobi yazımı, tip)"""
        r, y, s = self.r, (), ""
        while t[0] in ("yapı", "dizi", "bitler"):
            if ic and y and r.random() < 0.4:
                break
            if t[0] == "dizi":
                i = r.randrange(t[2])
                y += (i,)
                yazi = r.choice([str(i), str(i - t[2]), f"stam({i})"])
                s, t = s + f"[{yazi}]", t[1]
            else:
                i = r.choice([i for i, (a, _) in enumerate(t[3]) if a != "_"])
                if t[0] == "bitler" and ic:
                    break
                y, s = y + (i,), s + "." + t[3][i][0]
                if t[0] == "bitler":
                    return y, s, None
                t = t[3][i][1]
        return y, s, t

    def oyna(self, t, yer, b):
        r = self.r
        for _ in range(r.randint(2, 6)):
            k = r.randrange(9)
            if k < 3:
                y, s, x = self.yol(t)
                bit = M.yer(t, y)[2]
                v = self.uc(t, y)
                e = yazim(M.yer(t, y)[0][3][y[-1]][1], v) if bit else (f"s{x[1]}({v})" if r.random() < 0.3 else str(v))
                self.yaz(f"{yer}{s} = {e}")
                b = M.yaz(t, b, y, v)
            elif k == 3:
                y, s, _ = self.yol(t)
                _, _, bit = M.yer(t, y)
                v = M.oku(t, b, y)
                if v is not True and v is not False and v:
                    self.yaz(f"{yer}{s} -= {v}" if v > 0 else f"{yer}{s} += {-v}" if v > -(2**63) else f"{yer}{s} = 0")
                    b = M.yaz(t, b, y, 0)
            elif k in (4, 5):
                # İç değer bütünüyle konur ya da `değiştir` ile verilir.
                y, s, x = self.yol(t, True)
                if y and x and x[0] != "sayı":
                    _, o, _ = M.yer(t, y)
                    if k == 5 and x[0] == "yapı":
                        i = next(i for i, (a, _) in enumerate(x[3]) if a != "_")
                        self.yaz(f"değiştir{x[1]}(değiştir {yer}{s})")
                        ic = b[o:o + M.boy(x)]
                        oi = M.yer(x, (i,))[1]
                        b = koy(b, o, koy(ic, oi, yeni(x[3][i][1], self.t.vars)))
                    else:
                        d = self.deger(x)
                        self.yaz(f"{yer}{s} = {self.ifade(x, d)}")
                        b = koy(b, o, d)
            elif k == 6:
                y, s, _ = self.yol(t)
                self.bekle(f"{yer}{s}", yazim("mantık" if isinstance(M.oku(t, b, y), bool) else 0, M.oku(t, b, y)))
            elif k == 7:
                self.bekle(yer, goster(t, b))
            else:
                self.bekle(f"{yer}.baytlar()", str(list(b)))
        self.bekle(f"{yer}.baytlar(), {t[1]}.boy", f"{list(b)} {len(b)}")
        return b


def program(tohum):
    r = random.Random(tohum)
    while True:
        tanim = Tanim(r)
        for _ in range(r.randint(1, 3)):
            tanim.yapi(r.randint(0, 3))
        if all(M.boy(t) <= 200 for t in tanim.yapilar):
            break
    u = Uret(r, tanim)
    bas = list(tanim.satir)
    for ad in M.SAYI:
        bas += [f"fonksiyon s{ad}(x: {ad}) -> {ad}", "    döndür x", "son"]
    for t in tanim.yapilar:
        M.denetle(t)
        i, (a, x) = next((i, x) for i, x in enumerate(t[3]) if x[0] != "_")
        if x[0] in ("sayı", "dizi"):
            e = sifir(x, tanim.vars)
        else:
            e = f"{x[1]}.yeni()"
        bas += [f"fonksiyon değiştir{t[1]}(değiştir x: {t[1]})", f"    x.{a} = {e}", "son"]
        bas += [f"yapı K{t[1]}", "    ön: tam", f"    b: {t[1]}", "son", f"değişken küresel{t[1]} = {t[1]}.yeni()"]
    u.satir.append("fonksiyon ana()")
    for _ in range(r.randint(1, 4)):
        t = r.choice(tanim.yapilar)
        e, b = u.kur(t)
        ad = u.ad()
        kap = r.choice(["yerel", "alan", "dizi", "belki", "küresel", "ödünç", "harita", "sabit dizi"])
        if kap == "yerel":
            u.yaz(f"değişken {ad} = {e}")
            eski = u.ad()
            u.yaz(f"değişken {eski} = {ad}")
            b2 = u.oyna(t, ad, b)
            u.bekle(f"{eski} == {ad}, {eski}.baytlar() == {ad}.baytlar(), {eski}", f"{yazim('mantık', b == b2)} {yazim('mantık', b == b2)} {goster(t, b)}")
        elif kap == "alan":
            u.yaz(f"değişken {ad} = K{t[1]}(7, {e})")
            b = u.oyna(t, f"{ad}.b", b)
            u.bekle(ad, f"K{t[1]}(ön: 7, b: {goster(t, b)})")
        elif kap in ("dizi", "ödünç", "sabit dizi"):
            e2, b2 = u.kur(t)
            u.yaz(f"değişken {ad}: dizi<{t[1]}{', 2' if kap == 'sabit dizi' else ''}> = [{e}, {e2}]")
            if kap == "ödünç":
                x = u.ad()
                u.yaz("eğer doğru ise")
                u.yaz(f"değiştir {x} = {ad}[1]")
                b2 = u.oyna(t, x, b2)
                u.yaz("son")
            else:
                b2 = u.oyna(t, f"{ad}[-1]", b2)
            u.bekle(f"{ad}, {ad}[0] == {ad}[1]", f"[{goster(t, b)}, {goster(t, b2)}] {yazim('mantık', b == b2)}")
        elif kap == "harita":
            u.yaz(f'değişken {ad} = ["x": {e}]')
            b = u.oyna(t, f'{ad}["x"]', b)
            u.bekle(ad, f'["x": {goster(t, b)}]')
        elif kap == "belki":
            u.yaz(f"değişken {ad}: {t[1]}? = {e}")
            u.yaz(f"eğer {ad} != yok ise")
            b = u.oyna(t, ad, b)
            u.yaz("son")
            u.bekle(ad, goster(t, b))
        else:
            u.yaz(f"küresel{t[1]} = {e}")
            b = u.oyna(t, f"küresel{t[1]}", b)
            u.bekle(f"küresel{t[1]}", goster(t, b))
        # Kısa veri, eksi ve dev sıra: `yok`.
        n, k = M.boy(t), r.randrange(4)
        veri = u.ad()
        u.yaz(f"değişken {veri} = {ad if kap in ('yerel',) else t[1] + '.yeni()'}.baytlar()")
        s = r.choice([1, -1, n, n + 1, -(2**63) + 1, 2**63 - 1]) if k else 0
        b = M.baytlardan(t, bytes(n), s)
        u.bekle(f"{t[1]}.baytlardan({veri}, {s}) == yok", yazim("mantık", b is None))
        s = r.choice([2**64 - 1, 2**63, 2**64 - n, 0, 1])
        u.bekle(f"{t[1]}.baytlardan({veri}, sdoğal64({s})) == yok", yazim("mantık", s != 0))
    panik = None
    if r.random() < 0.3:
        t = r.choice(tanim.yapilar)
        y, s, x = u.yol(t)
        yer, _, bit = M.yer(t, y)
        genis = bit[1] if bit else BIT[x[1]]
        isaret = not bit and M.SAYI[x[1]][1]
        ad = u.ad()
        u.yaz(f"değişken {ad} = {t[1]}.yeni()")
        if genis < 63 and not (bit and yer[3][y[-1]][1] == "mantık"):
            v = r.choice([2 ** (genis - isaret), -(2 ** (genis - 1)) - 1 if isaret else -1])
            u.yaz(f"{ad}{s} = stam({v}).{x[1] if x else M.okunan_tip(genis)}()")
            panik = "sayı taşması"
    return "\n".join(bas + u.satir + ["son", "ana()", ""]), "\n".join(u.bek) + "\n", panik


def sifir(t, vars_):
    if t[0] == "dizi":
        return f"[{sifir(t[1], vars_)}; {t[2]}]"
    return "0" if t[0] == "sayı" else f"{t[1]}.yeni()"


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
            sorun.append(f"{ad}: çıktı ≠ model: {ilk}\n{c.stderr[:900]}")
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
