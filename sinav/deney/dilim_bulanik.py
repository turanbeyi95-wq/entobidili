#!/usr/bin/env python3
"""`dilim<T>` (öneri 009, §6): rastgele programlar ↔ Python modeli, sanal makinede ve yerelde.

  python3 sinav/deney/dilim_bulanik.py 3000 <tohum>

Program ağaç olarak üretilir; aynı ağaç hem Entobi'ye yazılır hem burada yürütülür. Modelin kuralı önerideki 4. maddedir:
argümanlar soldan sağa (parçada dizi, a, b), sonra sınırlar soldan sağa, sonra çağrı. Okunan dilim yazıldığı andaki dizinin
görüntüsüdür; `değiştir` diliminin yeri çağrı anında çözülür. Karşılaştırılan: çıktı, panik iletisi; iki yol arasında
panik satırı ve çağrı yığını da.
ENTOBI: derleyici ikilisi. SAKLA=<klasör>: ayrışan programları yazar. IS: aynı anda kaç program (2).
"""

import copy
import os
import random
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))
SAYI, BAYT, METIN, NOKTA, SATIR = "tam", "bayt", "metin", "Nokta", "dizi<tam>"
TIPLER = [SAYI, SAYI, SAYI, BAYT, METIN, NOKTA, SATIR]

ON = """yapı Nokta
    x: tam
    ad: metin
son

yapı Sınır uygula HataTürü
    n: tam

    fonksiyon mesaj(öz) -> metin
        döndür "sınır"
    son
son

yapı Kap
    a: dizi<tam>
    b: dizi<Nokta>
    m: dizi<dizi<tam>>

    fonksiyon koy(değiştir öz, d: dilim<tam>, n: tam) -> tam
        öz.a.ekle(n)
        öz.m.ekle(d.dizi())
        döndür d.uzunluk()
    son
son

değişken G = [1, 2, 3, 4, 5]
değişken H = [6, 7, 8, 9]

fonksiyon by(n: bayt) -> bayt
    döndür n
son

fonksiyon büyüt(n: tam) -> tam
    G.ekle(n)
    döndür n
son

fonksiyon küçült(n: tam) -> tam
    eğer değil G.boşMu() ise
        değişken _s = G.çıkar()
    son
    döndür n
son

fonksiyon boya(n: tam) -> tam
    her değiştir x G içinde
        x += 1
    son
    döndür n
son

fonksiyon kırp(değiştir w: dizi<tam>, n: tam) -> tam
    w = w.dilim(0, w.uzunluk() / 2)
    döndür n
son

fonksiyon arttır(değiştir w: dizi<tam>, n: tam) -> tam
    her değiştir x w içinde
        x += 1
    son
    döndür n
son

fonksiyon ters<T>(değiştir d: dilim<T>)
    eğer d.uzunluk() > 1 ise
        değişken t = d[0]
        d[0] = d[-1]
        d[-1] = t
        ters(değiştir d[1..d.uzunluk() - 1])
    son
son

fonksiyon dener(d: dilim<tam>, değiştir e: dilim<tam>, n: tam) -> tam fırlatır Sınır
    eğer n >= d.uzunluk() ise
        fırlat Sınır(n)
    son
    eğer değil e.boşMu() ise
        e[0] = n
    son
    döndür d[n]
son

fonksiyon seç<T>(d: dilim<T>, n: tam) -> T
    döndür d[n]
son

"""


class Panik(Exception):
    pass


class Dilim:
    def __init__(self, dizi, bas, boy):
        self.dizi, self.bas, self.boy = dizi, bas, boy

    def yer(self, i):
        k = i + self.boy if i < 0 else i
        if not 0 <= k < self.boy:
            raise Panik(f"dilim sınırı aşıldı: indeks {i}, dilimin uzunluğu {self.boy}")
        return self.bas + k

    def liste(self):
        return self.dizi[self.bas : self.bas + self.boy]


def sira(dizi, i):
    k = i + len(dizi) if i < 0 else i
    if not 0 <= k < len(dizi):
        raise Panik(f"dizi sınırı aşıldı: indeks {i}, dizinin uzunluğu {len(dizi)}")
    return k


def yaz(v, ic=False):
    if isinstance(v, dict):
        ad = "Nokta" if "x" in v else "Kap"
        return f"{ad}({', '.join(f'{k}: {yaz(x, True)}' for k, x in v.items())})"
    if isinstance(v, list):
        return "[" + ", ".join(yaz(x, True) for x in v) + "]"
    return f'"{v}"' if ic and isinstance(v, str) else str(v)


# ---- ağaç ----
# ifade: ("s", n) ("ad", x) ("boy", yer) ("öğe", yer, i) ("topla", a, b) ("böl", a, b) ("yan", f, a) ("kırp" | "arttır", yer, a) ("çıkar", yer)
#        ("kopya", yer) ("alan", ifade, ad) ("değer", tip, v) ("seç", arg, a)
# yer:   ("ad", x) ("alan", yer, ad) ("öğe", yer, i)
# arg:   ("dilim", io, yer, None | (a, b)) ("değer", ifade) ("yer", yer)
class Uret:
    def __init__(self, r):
        self.r, self.islev, self.no = r, [], 0

    def yeni(self, on):
        self.no += 1
        return f"{on}{self.no}"

    def deger(self, t):
        r = self.r
        if t == SAYI:
            return r.randint(0, 9)
        if t == BAYT:
            return r.randint(0, 200)
        if t == METIN:
            return r.choice(["a", "bç", "", "uzunca"])
        if t == NOKTA:
            return {"x": r.randint(0, 9), "ad": r.choice(["p", "q"])}
        return [r.randint(0, 9) for _ in range(r.randint(1, 4))]

    # kapsam: {ad: (tip, tür)}; tür: "dilim", "dilimio", "dizi", "dizi_oku", "sayi", "kap", "deger"
    def diziler(self, k, t, io=False):
        """t öğeli kaplar: dilim parametreleri, diziler, `Kap` alanları, iç diziler."""
        y = []
        for ad, (tip, tur) in k.items():
            if tur in ("dilim", "dizi_oku") and tip == t and not io or tur in ("dilimio", "dizi") and tip == t:
                y.append(("ad", ad))
            elif tur == "kap":
                y += [("alan", ("ad", ad), a) for a, x in (("a", SAYI), ("b", NOKTA), ("m", SATIR)) if x == t]
                if t == SAYI:
                    y.append(("öğe", ("alan", ("ad", ad), "m"), None))
            elif t == SAYI and tip == SATIR and tur not in ("sayi", "deger") and (not io or tur in ("dilimio", "dizi")):
                y.append(("öğe", ("ad", ad), None))
        return y

    def yer(self, k, t, io=False, etki=False):
        y = self.diziler(k, t, io)
        if not y:
            return None
        y = self.r.choice(y)
        return ("öğe", y[1], self.sayi(k, 1, etki)) if y[0] == "öğe" else y

    def sayi(self, k, derin=2, etki=False):
        r, z = self.r, self.r.random()
        ad = [a for a, (_, tur) in k.items() if tur == "sayi"]
        if derin == 0 or z < 0.35:
            return ("s", r.choice([0, 0, 1, 1, 2, 3, -1]))
        if z < 0.5 and ad:
            return ("ad", r.choice(ad))
        if z < 0.62 and (y := self.yer(k, r.choice([SAYI, SAYI, METIN, NOKTA]))):
            return ("boy", y)
        if z < 0.68 and (y := self.yer(k, SAYI)):
            return ("öğe", y, ("s", r.choice([0, 0, 1, -1])))
        if z < 0.72 and (y := self.yer(k, NOKTA)):
            return ("alan", ("öğe", y, ("s", 0)), "x")
        if z < 0.72 + 0.06 * etki and derin == 2 and (a := self.arg(k, SAYI, "dilim", set())):
            if r.random() < 0.5 and (b := self.arg(k, SAYI, "dilimio", set())):
                return ("dener", a, b, self.sayi(k, 1, etki))
            return ("seç", a, self.sayi(k, 1, etki))
        if z < 0.8 and z > 0.78:
            return ("böl", self.sayi(k, derin - 1), self.sayi(k, 0))
        if z < 0.9 and etki:
            ys = [("ad", a) for a, (t, tur) in k.items() if tur == "dizi" and t == SAYI and a not in "GH"]
            if ys and r.random() < 0.45:
                return ("kırp", r.choice(ys), self.sayi(k, derin - 1))
            return ("yan", r.choice(["büyüt", "küçült", "boya"]), self.sayi(k, derin - 1))
        return ("topla", self.sayi(k, derin - 1, etki), self.sayi(k, derin - 1, etki))

    def kaynak(self, k, t, etki=False):
        """t tipinde değer."""
        if t == SAYI and self.r.random() < 0.6:
            return self.sayi(k, 1, etki)
        if self.r.random() < 0.5 and (y := self.yer(k, t)):
            return ("öğe", y, ("s", self.r.choice([0, 0, -1, 1])))
        return ("değer", t, self.deger(t))

    def parca(self, k, y):
        r, z = self.r, self.r.random()
        n = ("boy", y)
        basit = not any(isinstance(p, tuple) and p[0] in ("yan", "kırp") for p in duz(y))
        if z < 0.2:
            return (("s", 0), n if basit else ("s", 1))
        if z < 0.35 and basit:
            return (("s", 0), ("böl", n, ("s", 2)))
        if z < 0.5 and basit:
            return (("böl", n, ("s", 2)), n)
        if z < 0.6 and basit:
            return (("s", 1), n)
        if z < 0.8:
            a = r.randint(0, 2)
            return (("s", a), ("s", a + r.randint(0, 2)))
        etki = r.random() < 0.7
        return (self.sayi(k, 1, etki), self.sayi(k, 2, etki))

    def arg(self, k, tip, tur, kok):
        """Argüman; `kok`: bu çağrıda `değiştir` verilmiş kökler."""
        r = self.r
        if tur in ("dilim", "dilimio"):
            io = tur == "dilimio"
            for _ in range(6):
                y = self.yer(k, tip, io, True)
                # Küresele `değiştir` erişimi: G'yi yan etkili işlevler de değiştirir, H'ye kimse dokunmaz.
                if y and not (io and (kokad(y) in kok or kokad(y) == "G")):
                    break
            else:
                y = None
            if y is None:
                if io:
                    return None
                return ("dilim", False, ("değer", ("dizi", tip), [self.deger(tip) for _ in range(r.randint(0, 5))]), self.kucuk())
            if io:
                kok.add(kokad(y))
            return ("dilim", io, y, self.parca(k, y) if r.random() < 0.75 else None)
        if tur == "dizi_oku":
            y = self.yer(k, tip, False, True)
            return ("değer", ("kopya", y)) if y and r.random() < 0.7 else ("değer", ("değer", ("dizi", tip), [self.deger(tip) for _ in range(3)]))
        return ("değer", self.sayi(k, 2, True))

    def kucuk(self):
        a = self.r.randint(0, 1)
        return self.r.choice([None, (("s", a), ("s", a + self.r.randint(0, 2)))])

    def cagri(self, k, islevler):
        if not islevler:
            return None
        f = self.r.choice(islevler)
        kok, args = set(), []
        for _, tip, tur in f[1]:
            a = self.arg(k, tip, tur, kok)
            if a is None:
                return None
            args.append(a)
        # Bir çağrıda değiştirilen yerel, sonraki argümanda `kırp`la da değiştirilebilir (çağrıdan önce biter); sorun değil.
        return ("çağrı", f[0], args)

    def deyim(self, k, islevler, derin, kilit=()):
        r, z = self.r, self.r.random()
        t = r.choice(TIPLER)
        if z < 0.18 and (y := self.yer(k, t)):
            return [("yaz", [("kopya", y), ("boy", y)])]
        if z < 0.3:
            ys = [(a, tip) for a, (tip, tur) in k.items() if tur in ("dilimio", "dizi") and a not in kilit]
            if ys:
                a, tip = r.choice(ys)
                hedef, i = ("ad", a), ("s", r.choice([0, 0, 1, -1, -1, 2]))
                if tip == NOKTA and r.random() < 0.6:
                    d = ("ata", ("alan", ("öğe", hedef, i), "x"), self.sayi(k, 1))
                elif tip == SATIR and r.random() < 0.6:
                    d = ("ata", ("öğe", ("öğe", hedef, i), ("s", 0)), self.sayi(k, 1))
                else:
                    d = ("ata", ("öğe", hedef, i), self.kaynak(k, tip))
                # Çoğu yazma korunur ki programlar ilk satırda durmasın.
                n = i[1] + 1 if i[1] >= 0 else -i[1]
                if tip == SATIR and d[1][1][0] == "öğe" and d[1][0] == "öğe" or r.random() < 0.08:
                    return [d]
                return [("eğer", ("büyük", ("boy", hedef), n - 1), [d])]
        if z < 0.4:
            a = self.yeni("n")
            d = ("yeni", a, self.sayi(k, 2, True))
            k[a] = (SAYI, "sayi")
            return [d]
        if z < 0.62 and derin > 0:
            y = [(a, tip, tur) for a, (tip, tur) in k.items() if tur in ("dilim", "dilimio", "dizi") and a not in kilit]
            if y:
                a, tip, tur = r.choice(y)
                if tur != "dilim" and a != "G" and r.random() < 0.4:
                    x, i = self.yeni("e"), self.yeni("i")
                    if tip == NOKTA:
                        ic = [("ata", ("alan", ("ad", x), "x"), ("topla", ("ad", i), ("s", 1)))]
                    elif tip == SATIR:
                        ic = [("ata", ("öğe", ("ad", x), ("s", 0)), ("ad", i))]
                    else:
                        ic = [("ata", ("ad", x), ("topla", ("ad", i), ("s", 1)) if tip == SAYI else ("değer", tip, self.deger(tip)))]
                    return [("herio", i, x, ("ad", a), ic)]
                x, i = self.yeni("e"), self.yeni("i")
                k2 = dict(k)
                k2[i] = (SAYI, "sayi")
                k2[x] = (tip, "sayi" if tip == SAYI else "deger")
                ic = [("yaz", [("ad", i), ("ad", x)])] + sum((self.deyim(k2, islevler, 0, kilit if a == "G" else kilit) for _ in range(r.randint(0, 2))), [])
                return [("her", i, x, ("ad", a), ic)]
        if z < 0.68:
            y = self.yer(k, t)
            if y:
                a = self.yeni("c")
                k[a] = (t, "dizi")
                return [("yeni", a, ("kopya", y))]
        if z < 0.73 and (y := self.arg(k, t, "dilim", set())):
            return [("yaz", [("seç", y, self.sayi(k, 1))])]
        if z < 0.78 and (y := self.arg(k, t, "dilimio", set())):
            return [("çağrı", "ters", [y])]
        if z < 0.82:
            kap = [a for a, (_, tur) in k.items() if tur == "kap"]
            if kap and (y := self.arg(k, SAYI, "dilim", set())):
                return [("koy", r.choice(kap), y, self.sayi(k, 1))]
        c = self.cagri(k, islevler)
        return [c] if c else [("yaz", [self.sayi(k, 2, True)])]

    def program(self):
        r = self.r
        kure = {"G": (SAYI, "dizi"), "H": (SAYI, "dizi")}
        for i in range(r.randint(1, 4)):
            p = [(f"p{i}_{j}", r.choice(TIPLER), r.choice(["dilim", "dilimio", "dilim", "dilimio", "sayi", "dizi_oku"])) for j in range(r.randint(1, 3))]
            if not any(x[2].startswith("dilim") for x in p):
                p.append((f"p{i}_9", SAYI, "dilimio"))
            p = [(a, SAYI if tur == "sayi" else t, tur) for a, t, tur in p]
            k = {a: (t, tur) for a, t, tur in p}
            if r.random() < 0.3:
                k["G"] = (SAYI, "dizi_oku")
            govde = []
            for _ in range(r.randint(1, 4)):
                govde += self.deyim(k, self.islev, 1)
            self.islev.append((f"f{i}", p, govde))
        k, ana = {}, []
        for i in range(r.randint(1, 3)):
            t = r.choice(TIPLER)
            v = [self.deger(t) for _ in range(r.randint(0, 6))]
            k[f"v{i}"] = (t, "dizi")
            ana.append(("yeni", f"v{i}", ("değer", ("dizi", t), v)))
        if r.random() < 0.5:
            v = [self.deger(SAYI) for _ in range(r.randint(2, 5))]
            # Boyu yazılı dizi uzayıp kısalamaz: `kırp` verilmez, türü ayrıdır.
            k["s0"] = (SAYI, "dizi_boylu")
            ana.append(("yeniboy", "s0", v))
        if r.random() < 0.5:
            k["k0"] = ("Kap", "kap")
            ana.append(("yeni", "k0", ("değer", "Kap", {"a": self.deger(SATIR), "b": [self.deger(NOKTA) for _ in range(3)], "m": [self.deger(SATIR) for _ in range(2)]})))
        k.update(kure)
        for _ in range(r.randint(2, 6)):
            ana += self.deyim(k, self.islev, 1)
        for a, (_, tur) in k.items():
            if tur in ("dizi", "kap", "dizi_boylu"):
                ana.append(("yaz", [("ad", a)]))
        return ana


class Sira(Uret):
    """Yalnız argüman sırası: birbirini etkileyen (kısaltan, yazdıran, panik veren) argümanlarla art arda çağrılar; `ana`da ve
    kaynağı dilim olan bir işlevin (`g`) içinde."""

    ANA = {
        SATIR: [("ad", "v1"), ("alan", ("ad", "k0"), "m")],
        SAYI: [("ad", "v0"), ("ad", "v0"), ("alan", ("ad", "k0"), "a"), ("ad", "s0"), ("ad", "G")],
        "kısalan": [("ad", "v0"), ("alan", ("ad", "k0"), "a")],
        "nokta": ("alan", ("ad", "k0"), "b"),
    }
    IC = {SATIR: [("ad", "d")], SAYI: [("ad", "v0"), ("ad", "e"), ("ad", "e"), ("ad", "G")], "kısalan": [("ad", "v0")], "nokta": ("ad", "c")}
    adlar = ANA

    def oku(self):
        """Yan etkisiz sayı; seyrek olarak sınır dışı okur."""
        r, z = self.r, self.r.random()
        if z < 0.4:
            return ("s", r.choice([0, 0, 0, 1, 1, -1, 2]))
        if z < 0.55:
            return ("ad", r.choice(["n0", "n1"]))
        if z < 0.65:
            return ("boy", self.kok(SAYI))
        i, y = ("s", r.choice([0, 0, 0, 0, 1, -1, r.randint(3, 9)])), self.kok(SAYI)
        if y == ("ad", "s0") and i[1] > 1:
            y = ("ad", "v0")  # boyu yazılı dizide sınır dışı sabit sıra derlenmez
        return ("öğe", y, i) if z < 0.9 else ("alan", ("öğe", self.adlar["nokta"], i), "x")

    def hesap(self):
        r, z = self.r, self.r.random()
        if z < 0.62:
            return self.oku()
        if z < 0.75:
            return (r.choice(["kırp", "arttır"]), r.choice(self.adlar["kısalan"]), self.oku())
        if z < 0.8:
            return ("çıkar", r.choice(self.adlar["kısalan"]))
        if z < 0.92:
            return ("yan", r.choice(["büyüt", "küçült", "boya"]), self.oku())
        return ("topla", self.oku(), self.hesap())

    def kok(self, t):
        return self.r.choice(self.adlar[t])

    def dizi(self, io, kok):
        r = self.r
        for _ in range(9):
            y = self.kok(SAYI) if r.random() < 0.5 else ("öğe", self.kok(SATIR), self.hesap())
            if not io or kokad(y) not in kok and kokad(y) not in ("G", "s0", "e"):
                break
        else:
            return None
        if io:
            kok.add(kokad(y))
        return y

    def arg(self, tur, kok):
        r = self.r
        if tur == "sayi":
            return ("değer", self.hesap())
        if tur == "dizi_oku":
            y = self.dizi(False, kok)
            return ("değer", ("kopya", y if y != ("ad", "s0") else ("ad", "v0")))
        io = tur == "dilimio"
        if not io and r.random() < 0.08:
            return ("dilim", False, ("değer", ("dizi", SAYI), [r.randint(0, 9) for _ in range(3)]), self.kucuk())
        y = self.dizi(io, kok)
        p = None if r.random() < 0.3 else (self.hesap(), r.choice([("boy", ("ad", "v0")), ("s", -1), ("s", 2), self.hesap()]))
        if p and y == ("ad", "s0") and p[1][0] in "s topla":
            p = (p[0], ("ad", "n1"))  # sınırları yazılı parça derlemede denetlenir
        return y and ("dilim", io, y, p)

    def biter(self, ana):
        try:
            Model(self).d({}, ana)
            return True
        except Panik:
            return False

    def cagri_yap(self, f):
        kok = set()
        a = [self.arg(tur, kok) for _, _, tur in f[1]]
        return None if None in a else ("çağrı", f[0], a)

    def program(self):
        r = self.r
        for i in range(r.randint(1, 3)):
            p = [(f"p{j}", SAYI, r.choice(["dilim", "dilim", "dilimio", "dilimio", "sayi", "dizi_oku"])) for j in range(r.randint(1, 4))]
            govde = [("yaz", [("ad" if t == "sayi" else "kopya", x if t == "sayi" else ("ad", x)) for x, _, t in p])]
            for x, _, t in p:
                if t == "dilimio":
                    # Yazdıktan sonra yeniden okunur: okunan dilim çağrı anının görüntüsüdür.
                    govde.append(("eğer", ("büyük", ("boy", ("ad", x)), 0), [("ata", ("öğe", ("ad", x), ("s", 0)), ("s", 7))]))
            self.islev.append((f"f{i}", p, [*govde, govde[0]] if len(govde) > 1 else govde))
        sayilar = lambda a, b: [r.randint(0, 3) for _ in range(r.randint(a, b))]
        ana = [
            ("yeni", "v0", ("değer", ("dizi", SAYI), sayilar(2, 4))),
            ("yeni", "v1", ("değer", ("dizi", SATIR), [sayilar(1, 3) for _ in range(3)])),
            ("yeniboy", "s0", sayilar(2, 3)),
            ("yeni", "k0", ("değer", "Kap", {"a": sayilar(2, 3), "b": [self.deger(NOKTA) for _ in range(3)], "m": [sayilar(1, 3) for _ in range(3)]})),
            ("yeni", "n0", ("s", 0)),
            ("yeni", "n1", ("s", 1)),
        ]
        cagrilar = list(self.islev)
        tam = lambda x, io=False: ("dilim", io, x, r.choice([None, (("s", 0), ("s", 2)), (("s", 1), ("boy", x))]))
        for _ in range(14):
            if len(ana) > 13:
                break
            if r.random() < 0.7:
                c = self.cagri_yap(r.choice(cagrilar))
            else:
                self.adlar, g = self.IC, self.yeni("g")
                govde = [("yeni", "v0", ("değer", ("dizi", SAYI), sayilar(2, 4)))]
                govde += [c for _ in range(r.randint(1, 2)) if (c := self.cagri_yap(r.choice(cagrilar)))]
                p = [("d", SATIR, "dilimio"), ("e", SAYI, "dilim"), ("c", NOKTA, "dilim"), ("n0", SAYI, "sayi"), ("n1", SAYI, "sayi")]
                self.islev.append((g, p, [*govde, ("yaz", [("ad", "v0")])]))
                self.adlar = self.ANA
                a = [tam(("ad", "v1"), True), tam(("ad", "v0")), tam(("alan", ("ad", "k0"), "b")), ("değer", ("s", 0)), ("değer", ("s", 1))]
                c = ("çağrı", g, a)
            # Panik veren çağrı programı bitirir: çoğu atılır ki sonrakiler de sınansın.
            if c and (r.random() < 0.06 or self.biter([*ana, c])):
                ana.append(c)
        return [*ana, ("yaz", [("ad", x) for x in ("v0", "v1", "s0", "k0", "G")])]


def duz(x):
    if isinstance(x, tuple):
        yield x
        for y in x:
            yield from duz(y)


def kokad(y):
    while y[0] != "ad":
        y = y[1]
    return y[1]


# ---- Entobi metni ----
def deg(t, v):
    if isinstance(t, tuple):
        return ("[" + ", ".join(deg(t[1], x) for x in v) + "]") if v else f"boş_{t[1].replace('<', '').replace('>', '')}()"
    if t == NOKTA:
        return f'Nokta({v["x"]}, "{v["ad"]}")'
    if t == "Kap":
        return f'Kap({v["a"]}, {deg(("dizi", NOKTA), v["b"])}, {v["m"]})'
    if t == METIN:
        return f'"{v}"'
    return f"by({v})" if t == BAYT else str(v)


class Metin:
    def __init__(self, tipler):
        self.t = tipler

    def i(self, e):
        k = e[0]
        if k == "s":
            return str(e[1])
        if k == "ad":
            return e[1]
        if k == "boy":
            return f"{self.i(e[1])}.uzunluk()"
        if k == "öğe":
            return f"{self.i(e[1])}[{self.i(e[2])}]"
        if k == "alan":
            return f"{self.i(e[1])}.{e[2]}"
        if k in ("topla", "böl"):
            return f"({self.i(e[1])} {'+' if k == 'topla' else '/'} {self.i(e[2])})"
        if k == "yan":
            return f"{e[1]}({self.i(e[2])})"
        if k in ("kırp", "arttır"):
            return f"{k}(değiştir {self.i(e[1])}, {self.i(e[2])})"
        if k == "çıkar":
            return f"{self.i(e[1])}.çıkar()"
        if k == "kopya":
            y = e[1]
            return self.i(y) + (".dizi()" if y[0] == "ad" and self.t.get(y[1], "").startswith("dilim") or y == ("ad", "s0") else "")
        if k == "değer":
            return deg(e[1], e[2])
        if k == "dener":
            return f"(dener({self.a(e[1])}, {self.a(e[2])}, {self.i(e[3])}) yakala _ => -5)"
        return f"seç({self.a(e[1])}, {self.i(e[2])})"

    def a(self, a):
        if a[0] == "değer":
            return self.i(a[1])
        _, io, y, p = a
        return "değiştir " * io + self.i(y) + (f"[{self.i(p[0])}..{self.i(p[1])}]" if p else "")

    def d(self, ds, g):
        o = []
        for d in ds:
            k = d[0]
            if k == "yaz":
                o.append(g + f"yaz({', '.join(self.i(x) for x in d[1])})")
            elif k == "yeni":
                o.append(g + f"değişken {d[1]} = {self.i(d[2])}")
            elif k == "yeniboy":
                o.append(g + f"değişken {d[1]}: dizi<tam, {len(d[2])}> = {d[2]}")
            elif k == "ata":
                o.append(g + f"{self.i(d[1])} = {self.i(d[2])}")
            elif k == "eğer":
                o += [g + f"eğer {self.i(d[1][1])} > {d[1][2]} ise", *self.d(d[2], g + "    "), g + "son"]
            elif k in ("her", "herio"):
                o += [g + f"her {d[1]}, {'değiştir ' * (k == 'herio')}{d[2]} {self.i(d[3])} içinde", *self.d(d[4], g + "    "), g + "son"]
            elif k == "koy":
                o.append(g + f"yaz({d[1]}.koy({self.a(d[2])}, {self.i(d[3])}))")
            else:
                o.append(g + f"{d[1]}({', '.join(self.a(x) for x in d[2])})")
        return o


def metin(u, ana):
    o = [ON.rstrip("\n"), ""]
    for t in dict.fromkeys(TIPLER):
        o += [f"fonksiyon boş_{t.replace('<', '').replace('>', '')}() -> dizi<{t}>", f"    değişken b: dizi<{t}> = []", "    döndür b", "son", ""]
    for ad, p, govde in u.islev:
        tur = {"dilim": "{}: dilim<{}>", "dilimio": "değiştir {}: dilim<{}>", "dizi_oku": "{}: dizi<{}>", "sayi": "{}: {}"}
        o += [f"fonksiyon {ad}({', '.join(tur[x].format(a, t) for a, t, x in p)})", *Metin({a: x for a, _, x in p}).d(govde, "    "), "son", ""]
    return "\n".join([*o, "fonksiyon ana()", *Metin({}).d(ana, "    "), "son", "", "ana()", ""])


# ---- model ----
class Model:
    def __init__(self, u):
        self.islev = {f[0]: f for f in u.islev}
        self.kure = {"G": [1, 2, 3, 4, 5], "H": [6, 7, 8, 9]}
        self.cikti, self.adim = [], 0

    def ad(self, c, a):
        return c[a] if a in c else self.kure[a]

    def yer(self, c, y, pay=None):
        """Yerin gösterdiği nesne. `pay`: önceden hesaplanmış indisler (sırayla)."""
        if y[0] == "ad":
            return self.ad(c, y[1])
        if y[0] == "alan":
            return self.yer(c, y[1], pay)[y[2]]
        x = self.yer(c, y[1], pay)
        i = pay.pop(0) if pay is not None else self.i(c, y[2])
        return x.dizi[x.yer(i)] if isinstance(x, Dilim) else x[sira(x, i)]

    def indisler(self, c, y):
        if y[0] == "ad":
            return []
        return self.indisler(c, y[1]) + ([self.i(c, y[2])] if y[0] == "öğe" else [])

    def i(self, c, e):
        k = e[0]
        if k == "s":
            return e[1]
        if k in ("ad", "öğe"):
            return copy.deepcopy(self.yer(c, e))
        if k == "alan":
            return copy.deepcopy(self.i(c, e[1])[e[2]] if e[1][0] != "ad" else self.yer(c, e))
        if k == "boy":
            x = self.yer(c, e[1])
            return x.boy if isinstance(x, Dilim) else len(x)
        if k == "topla":
            return self.i(c, e[1]) + self.i(c, e[2])
        if k == "böl":
            a, b = self.i(c, e[1]), self.i(c, e[2])
            if b == 0:
                raise Panik(f"sıfıra bölme: {a} / 0")
            return a // b
        if k == "yan":
            n, g = self.i(c, e[2]), self.kure["G"]
            if e[1] == "büyüt":
                g.append(n)
            elif e[1] == "küçült":
                del g[-1:]
            else:
                g[:] = [x + 1 for x in g]
            return n
        if k in ("kırp", "arttır"):
            n, w = self.i(c, e[2]), self.yer(c, e[1])
            w[:] = w[: len(w) // 2] if k == "kırp" else [x + 1 for x in w]
            return n
        if k == "çıkar":
            w = self.yer(c, e[1])
            if not w:
                raise Panik("boş diziden öğe çıkarılamaz")
            return w.pop()
        if k == "kopya":
            x = self.yer(c, e[1])
            return copy.deepcopy(x.liste() if isinstance(x, Dilim) else x)
        if k == "değer":
            return copy.deepcopy(e[2])
        if k == "dener":
            d, w, n = self.args(c, [*e[1:3], ("değer", e[3])])
            if n >= d.boy:
                return -5
            if w.boy:
                w.dizi[w.bas] = n
            return d.dizi[d.yer(n)]
        d, n = self.args(c, [e[1], ("değer", e[2])])
        return copy.deepcopy(d.dizi[d.yer(n)])

    def args(self, c, args):
        bekleyen = []
        for a in args:
            if a[0] == "değer":
                bekleyen.append(self.i(c, a[1]))
                continue
            _, io, y, p = a
            if y[0] == "değer":
                x, pay = copy.deepcopy(y[2]), None
            elif io:
                x, pay = None, self.indisler(c, y)
            else:
                x, pay = self.yer(c, y), None
                # Dilimin görüntüsü yalnız öğeleridir; başı ve boyu parametrede durur.
                x = Dilim(copy.deepcopy(x.dizi), x.bas, x.boy) if isinstance(x, Dilim) else copy.deepcopy(x)
            bekleyen.append((x, y, pay, p and (self.i(c, p[0]), self.i(c, p[1]))))
        o = []
        for b in bekleyen:
            if not isinstance(b, tuple):
                o.append(b)
                continue
            x, y, pay, p = b
            if x is None:
                x = self.yer(c, y, pay)
            d = x if isinstance(x, Dilim) else Dilim(x, 0, len(x))
            if p:
                n = d.boy
                a, z = (v + n if v < 0 else v for v in p)
                if a < 0 or z > n or a > z:
                    raise Panik(f"[{p[0]}..{p[1]}]: geçersiz parça, uzunluk {n}")
                d = Dilim(d.dizi, d.bas + a, z - a)
            o.append(d)
        return o

    def ata(self, c, y, e):
        """Sıra: yerin indis hesapları, sağ taraf, yerin denetimleri. Sağ taraf yalın okumaysa derleyici yerin üst basamaklarını
        ondan önce hazırlar (öneri 005, §6): ikisi de sınır dışıysa ileti ötekini gösterebilir, `baska` onu tutar."""
        pay = self.indisler(c, y)
        try:
            v = self.i(c, e)
        except Panik as p:
            if y[0] != "ad":
                try:
                    self.yer(c, y[1], list(pay))
                except Panik as u:
                    p.baska = str(u)
            raise
        if y[0] == "ad":
            c[y[1]] = v
        elif y[0] == "alan":
            self.yer(c, y[1], pay)[y[2]] = v
        else:
            x, i = self.yer(c, y[1], pay), pay[-1]
            if isinstance(x, Dilim):
                x.dizi[x.yer(i)] = v
            else:
                x[sira(x, i)] = v

    def d(self, c, ds):
        for d in ds:
            self.adim += 1
            if self.adim > 20000:
                raise RecursionError
            k = d[0]
            if k == "yaz":
                self.cikti.append(" ".join([yaz(self.i(c, x)) for x in d[1]]))
            elif k == "yeni":
                c[d[1]] = self.i(c, d[2])
            elif k == "yeniboy":
                c[d[1]] = list(d[2])
            elif k == "ata":
                self.ata(c, d[1], d[2])
            elif k == "eğer":
                if self.i(c, d[1][1]) > d[1][2]:
                    self.d(c, d[2])
            elif k == "her":
                x = self.i(c, ("kopya", d[3]))
                for i, e in enumerate(x):
                    self.d(self.ic(c, d[1], i, d[2], e), d[4])
            elif k == "herio":
                x = self.yer(c, d[3])
                x, bas, n = (x.dizi, x.bas, x.boy) if isinstance(x, Dilim) else (x, 0, len(x))
                for i in range(n):
                    ic = self.ic(c, d[1], i, d[2], x[bas + i])
                    self.d(ic, d[4])
                    x[bas + i] = ic[d[2]]
            elif k == "koy":
                a, n = self.args(c, [d[2], ("değer", d[3])])
                kap = c[d[1]]
                kap["a"].append(n)
                kap["m"].append(copy.deepcopy(a.liste()))
                self.cikti.append(str(a.boy))
            elif d[1] == "ters":
                (a,) = self.args(c, d[2])
                a.dizi[a.bas : a.bas + a.boy] = a.liste()[::-1]
            else:
                f = self.islev[d[1]]
                self.d({a: v for (a, _, _), v in zip(f[1], self.args(c, d[2]))}, f[2])

    @staticmethod
    def ic(c, i, iv, x, xv):
        """Gövdenin kapsamı: dış adlar aynı nesneler."""
        y = dict(c)
        y[i], y[x] = iv, xv
        return y


def kos(k, girdi=None):
    r = subprocess.run(k, capture_output=True, text=True, timeout=20)
    # Uyarıları sanal makine çalıştırırken, yerel yol derlerken basar.
    return r.returncode, r.stdout, r.stderr[r.stderr.find("panik:") :] if "panik:" in r.stderr else r.stderr * (r.returncode != 0)


def bir(no):
    r = random.Random(no)
    while True:
        u = Sira(r) if no % 2 else Uret(r)
        ana = u.program()
        m = Model(u)
        try:
            m.d({}, ana)
            panik = None
        except Panik as e:
            panik = str(e)
            baska = getattr(e, "baska", panik)
        except RecursionError:
            continue
        break
    kod = metin(u, ana)
    with tempfile.TemporaryDirectory() as g:
        p = Path(g, "p.ent")
        p.write_text(kod)
        s = kos([ENTOBI, str(p)])
        d = kos([ENTOBI, "derle", str(p), "-o", f"{g}/p"])
        y = kos(["env", "ENTOBI_YEREL_DENETIM=1", f"{g}/p"]) if d[0] == 0 else d
        fark = []
        bek = "".join(x + "\n" for x in m.cikti)
        if s[1] != bek or (panik is None) != (s[0] == 0) or panik and all(f"panik: {p}\n" not in s[2] for p in (panik, baska)):
            fark.append(f"sanal ≠ model\n  sanal: {s[1][-300:]!r} {s[2][:300]!r}\n  model: {bek[-300:]!r} {panik!r}")
        if s != y:
            fark.append(f"sanal ≠ yerel\n  sanal: {s[0]} {s[1][-300:]!r} {s[2][:300]!r}\n  yerel: {y[0]} {y[1][-300:]!r} {y[2][:300]!r}")
    if fark and (k := os.environ.get("SAKLA")):
        Path(k).mkdir(parents=True, exist_ok=True)
        Path(k, f"{no}.ent").write_text(kod)
    return no, fark, panik is not None, kod.count("..")


def ana():
    adet, tohum = int(sys.argv[1]), int(sys.argv[2])
    with ThreadPoolExecutor(int(os.environ.get("IS", 2))) as h:
        o = list(h.map(bir, (tohum * 1_000_000 + i for i in range(adet))))
    fark = [x for x in o if x[1]]
    for no, f, *_ in fark[:8]:
        print(no, *f, sep="\n")
    print(f"{adet} program ({sum(x[2] for x in o)} panikli, {sum(x[3] for x in o)} parça), fark: {len(fark)}")
    sys.exit(bool(fark))


if __name__ == "__main__":
    ana()
