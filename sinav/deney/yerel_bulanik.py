#!/usr/bin/env python3
"""Yerel derleme denemesi: rastgele programın işlemci kodu hâli = sanal makine hâli (çıktı, hata iletisi, çağrı yığını, çıkış kodu).

Programların üçte biri tam sayı ve akış, üçte biri yapı ve dizi, üçte biri arayüz ve hata ağırlıklıdır. Bellek denetim kipi açıktır: bırakılan bellek zehirlenir,
sızan dizi çıkış kodunu 99 yapar (fark sayılır).

python3 sinav/deney/yerel_bulanik.py 500 <tohum>      # ENTOBI=<ikili> ile başka ikili
"""
import os, random, re, subprocess, sys, tempfile, threading
from concurrent.futures import ThreadPoolExecutor

E = os.environ.get("ENTOBI", "target/release/entobi")
ENV = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}
SAYI = [0, 1, 2, 3, 5, 7, 10, 100, 127, 128, 2147483647, 2147483648, 4611686018427387904, 9223372036854775807]

OND = ["0.0", "0.5", "1.0", "2.5", "0.1", "3.75", "1e16", "1e300", "5e-324", "1e-5", "123456.789", "(0.0 / 0.0)", "(1.0 / 0.0)"]


class Uret:
    def __init__(s, r):
        s.r, s.satir, s.n, s.ic, s.ov = r, [], 0, 0, []

    def ond(s, v, d=3):
        """Ondalık ifade; s.ov: görünen ondalık değişkenler."""
        r = s.r
        x = r.random()
        if d == 0 or x < 0.25:
            if s.ov and r.random() < 0.75:
                return r.choice(s.ov)
            k = r.choice(OND[:7] if r.random() < 0.8 else OND)
            return f"(-{k})" if r.random() < 0.3 else k
        if x < 0.75:
            return f"({s.ond(v, d - 1)} {r.choice('++--***/%')} {s.ond(v, d - 1)})"
        if x < 0.8:
            return f"(-{s.ond(v, d - 1)})"
        if x < 0.85:
            return f"({s.tam(v, d - 1)}).ondalık()"
        if x < 0.9:
            return f"{r.choice(['enBüyük', 'enKüçük'])}({s.ond(v, d - 1)}, {s.ond(v, d - 1)})"
        if x < 0.94:
            return f"({s.ond(v, d - 1)}).mutlak()"
        if x < 0.96:
            return f"karekök(({s.ond(v, d - 1)}).mutlak())"
        if s.fonk:
            f, n = r.choice(s.fonk)[:2]
            return f"o{f}({', '.join([s.ond(v, 1)] + [s.tam(v, 0) for _ in range(n)])})"
        return s.ond(v, 0)

    def y(s, t):
        s.satir.append("    " * s.ic + t)

    def ad(s, k):
        s.n += 1
        return f"{k}{s.n}"

    def tam(s, v, d=3):
        r = s.r
        if d == 0 or r.random() < 0.25:
            if v and r.random() < 0.7:
                return r.choice(v)
            k = r.choice(SAYI if r.random() < 0.15 else SAYI[:9])
            return f"(-{k})" if r.random() < 0.3 else str(k)
        x = r.random()
        if x < 0.75:
            op = r.choice(["+", "+", "-", "-", "*", "/", "%"])
            b = s.tam(v, d - 1)
            if op in "/%" and r.random() < 0.8:
                b = r.choice(["3", "7", "(-1)", "(-4)", "10", "1", "2147483648", "2", "64", "1000003", "4294967297", "4611686018427387904", "9223372036854775807"])
            ara = "\n        " if r.random() < 0.03 else " "
            return f"({s.tam(v, d - 1)} {op}{ara}{b})"
        if x < 0.82:
            return f"(-{s.tam(v, d - 1)})"
        if x < 0.85:
            return f"({s.ond(v, d - 1)} % 1000.0).{r.choice(['tam', 'yuvarla', 'taban', 'tavan'])}()"
        if x < 0.95 and s.fonk:
            f, n, atar = r.choice(s.fonk)
            c = f"{f}({', '.join(s.tam(v, d - 1) for _ in range(n))})"
            if not atar:
                return c
            return f"(dene {c})" if s.atabilir and r.random() < 0.6 else f"({c} yakala _ => {s.tam(v, 0)})"
        return s.tam(v, 0)

    def mant(s, v, d=2):
        r = s.r
        x = r.random()
        if d == 0 or x < 0.55:
            return f"{s.tam(v, 1)} {r.choice(['==', '!=', '<', '<=', '>', '>='])} {s.tam(v, 1)}"
        if x < 0.9:
            return f"({s.mant(v, d - 1)}) {r.choice(['ve', 'veya'])} ({s.mant(v, d - 1)})"
        return f"değil ({s.mant(v, d - 1)})"

    def govde(s, v, yaz, d):
        """v: okunur tamlar; yaz: değişebilenler."""
        r = s.r
        v, yaz, ov = list(v), list(yaz), list(s.ov)
        s.ic += 1
        for _ in range(r.randint(1, 4)):
            x = r.random()
            if r.random() < 0.25:
                oy = [o for o in s.ov if o != "q"]
                if x < 0.4 or not oy:
                    n = s.ad("o")
                    s.y(f"değişken {n} = {s.ond(v)}")
                    s.ov.append(n)
                elif x < 0.8:
                    s.y(f"{r.choice(oy)} {r.choice(['=', '+=', '-=', '*='])} {s.ond(v)}")
                elif x < 0.9:
                    s.y(f"yaz({s.ond(v)}, {s.mant(v)})")
                else:
                    s.y(f"yaz(({s.ond(v)}).biçimle({r.randint(0, 20)}), ({s.tam(v, 1)}).yerelBiçim())")
                continue
            if x < 0.3 or not yaz:
                n = s.ad("a")
                s.y(f"değişken {n} = {s.tam(v)}")
                v.append(n)
                yaz.append(n)
            elif x < 0.31:
                # Yerinde toplama ve çıkarma tam sınırda (kimi taşar).
                a, e = r.choice(yaz), r.choice(["", "-"])
                s.y(f"{a} = {e}{9223372036854775807 - r.randint(0, 5)}")
                s.y(f"{a} {'-=' if e else '+='} {r.randint(0, 6)}")
            elif x < 0.5:
                s.y(f"{r.choice(yaz)} {r.choice(['=', '+=', '-='])} {s.tam(v)}")
            elif x < 0.6:
                s.y(f'yaz("t{s.ad("")}", {s.tam(v)}, {s.mant(v)})')
            elif x < 0.75 and d:
                s.y(f"eğer {s.mant(v)} ise")
                s.govde(v, yaz, d - 1)
                if r.random() < 0.5:
                    s.y("yoksa")
                    s.govde(v, yaz, d - 1)
                s.y("son")
            elif x < 0.9 and d:
                i = s.ad("i")
                a = r.randint(-3, 3)
                s.y(f"her {i} {a}..{r.choice(['', '='])}{a + r.randint(-1, 5)} içinde")
                s.dongu += 1
                s.govde(v + [i], yaz, d - 1)
                s.dongu -= 1
                s.y("son")
            elif x < 0.95 and d:
                s.y(f"eşle {s.tam(v, 1)}")
                s.ic += 1
                for k in (r.randint(-2, 2), "3..9", "yoksa"):
                    s.y(f"{k} =>")
                    s.y(f"    yaz({r.choice(v)})")
                    s.govde(v, yaz, d - 1)
                s.ic -= 1
                s.y("son")
            elif s.dongu:
                s.y(f"eğer {s.mant(v, 0)} ise")
                s.y(f"    {r.choice(['dur', 'devam'])}")
                s.y("son")
        s.ic -= 1
        s.ov = ov
        return v

    def program(s):
        s.fonk, s.dongu, s.atabilir = [], 0, False
        s.y("çeşit E uygula HataTürü\n    A\n    B\n    fonksiyon mesaj(öz) -> metin\n        döndür \"e\"\n    son\nson")
        s.y("sabit K1 = 41\ndeğişken k2 = 5")
        for _ in range(s.r.randint(1, 4)):
            f, n, atar = s.ad("f"), s.r.randint(0, 4), s.r.random() < 0.4
            p = [s.ad("p") for _ in range(n)]
            s.y(f"fonksiyon {f}({', '.join(x + ': tam' for x in p)}) -> tam{' fırlatır E' if atar else ''}")
            s.atabilir = atar
            v = s.govde(p + ["K1", "k2"], ["k2"], 2)
            if atar:
                s.y(f"    eğer {s.mant(v)} ise\n        fırlat E.{s.r.choice('AB')}\n    son")
            s.y(f"    döndür {s.tam(v)}")
            s.y("son")
            # Ondalık alan ve döndüren eşi.
            s.atabilir, s.ov = False, ["q"]
            s.y(f"fonksiyon o{f}({', '.join(['q: ondalık'] + [x + ': tam' for x in p])}) -> ondalık")
            v = s.govde(p + ["K1", "k2"], ["k2"], 1)
            s.y(f"    döndür {s.ond(v)}")
            s.y("son")
            s.ov = []
            s.fonk.append((f, n, atar))
        s.atabilir = False
        s.y("eğer doğru ise")
        s.govde(["K1", "k2"], ["k2"], 3)
        s.y("son")
        for f, n, atar in s.fonk:
            c = f"{f}({', '.join(s.tam(['k2'], 1) for _ in range(n))})"
            s.y(f"yaz({c}{' yakala _ => -7' if atar else ''})")
        return "\n".join(s.satir) + "\n"


DEGER_BAS = """çeşit E uygula HataTürü
    A
    B
    C(x: tam, m: metin)
    fonksiyon mesaj(öz) -> metin
        döndür "e"
    son
son
yapı P
    a: tam
    o: ondalık
    b: tam
    fonksiyon kay(değiştir öz, n: tam) -> tam
        öz.a += n
        öz.b = öz.a - öz.b
        öz.o = öz.o * 0.5 + öz.b
        döndür öz.b
    son
    fonksiyon top(öz) -> tam
        döndür öz.a + öz.b
    son
son
yapı D
    p: P
    d: dizi<tam>
    ad: metin
    r: dizi<ondalık>
    ms: dizi<metin>
    fonksiyon koy(değiştir öz, n: tam) -> tam
        öz.d.ekle(n)
        döndür öz.d.uzunluk()
    son
son
yapı A
    ds: dizi<D>
    n: dizi<dizi<tam>>
    p: P
    alt: dizi<A>
son
değişken km = "k"
değişken gl = ["g1", "g" + "2"]
fonksiyon kodu(e: E) -> metin
    km += "h"
    eşle e
        E.A => döndür "A"
        E.B => döndür "B{km}"
        E.C(x, m) => döndür m + "C{x}"
    son
son
çeşit Ç
    Boş
    Say(t: tam, o: ondalık)
    Met(ad: metin, d: dizi<tam>)
    Yap(p: P, s: metin?)
    Hep(o: ondalık, m: metin, b: B?)
son
çeşit G
    Yaprak
    Uç(ad: metin)
    Dal(sol: G, n: tam, sağ: G)
son
yapı F
    ad: metin
    n: tam
    sonraki: F?
    fonksiyon uz(değiştir öz, m: metin) -> metin
        öz.ad += m
        öz.n += 1
        döndür öz.ad
    son
son
yapı B
    i: tam?
    w: metin?
    v: D?
    h: F?
    nd: dizi<tam>?
    cs: dizi<Ç>
    mu: harita<metin, metin>
son
fonksiyon gG(x: G) -> tam
    eşle x
        G.Yaprak => döndür 1
        G.Uç(a) => döndür a.uzunluk()
        G.Dal(s, n, r) => döndür gG(s) + n % 100 + gG(r)
    son
son
fonksiyon koyG(x: G, n: tam) -> G
    eşle x
        G.Yaprak => döndür G.Uç("u{n}")
        G.Uç(_) => döndür G.Dal(x, n, G.Yaprak)
        G.Dal(s, k, r) =>
            eğer n < k ise
                döndür G.Dal(koyG(s, n), k, r)
            son
            döndür G.Dal(s, k, koyG(r, n))
    son
son
fonksiyon gÇ(x: Ç) -> metin
    eşle x
        Ç.Say(t, o) => döndür "s{t} {o}"
        Ç.Met(a, d) =>
            km = a
            döndür a + "{d}"
        Ç.Yap(p, s) => döndür "{p.top()}" + (s ?? "-")
        Ç.Hep(o, m, b) => döndür "{o}" + m + (b?.w ?? "?")
        Ç.Boş => döndür "boş"
    son
son
fonksiyon gF(x: F?) -> tam
    değişken t = 0
    değişken y = x
    değişken i = 0
    döngü y != yok ve i < 9 iken
        t = (t * 3 + y.n + y.ad.uzunluk()) % 1000
        y = y.sonraki
        i += 1
    son
    döndür t
son
fonksiyon uzat(değiştir s: metin, t: metin) -> metin
    eğer s.metin() == t ise
        km = t
    son
    s += t
    s = "<" + s
    döndür t + s
son
fonksiyon gP(x: P)
    yaz("P", x.a, x.b, x.o)
son
fonksiyon gR(x: dizi<ondalık>)
    değişken t = 0.0
    her v x içinde
        t += v
        yazBitişik(v, " ")
    son
    yaz("R", t)
son
fonksiyon gN(x: dizi<tam>)
    yaz("N", x.uzunluk())
    her v x içinde
        yazBitişik(v, "")
    son
    yaz("")
son
fonksiyon gM(x: dizi<dizi<tam>>)
    her i, v x içinde
        yaz("M", i)
        gN(v)
    son
son
fonksiyon gZ(x: dizi<metin>)
    değişken t = ""
    her i, v x içinde
        t += v
        t = "{i}" + t
    son
    yaz("Z", t, x)
son
fonksiyon gD(x: D)
    yaz("D", x.ad, x)
    gZ(x.ms)
    gP(x.p)
    gN(x.d)
    gR(x.r)
son
fonksiyon gL(x: dizi<D>)
    her v x içinde
        gD(v)
    son
son
fonksiyon gA(x: A)
    yaz("A{x}")
    gL(x.ds)
    gM(x.n)
    gP(x.p)
    her v x.alt içinde
        gA(v)
    son
son
"""
# Tip → (yazılışı, alanla ulaşılan yerler: (sonek, tip)).
YOL = {
    "A": [(".ds", "L"), (".n", "M"), (".p", "P")],
    "D": [(".p", "P"), (".d", "N"), (".r", "R"), (".ad", "S"), (".ms", "Z")],
    "P": [(".a", "T"), (".b", "T"), (".o", "O")],
    "R": [("[]", "O")],
    "Z": [("[]", "S")],
    "L": [("[]", "D")],
    "M": [("[]", "N")],
    "N": [("[]", "T")],
    "B": [(".i", "I"), (".w", "W"), (".v", "V"), (".h", "H"), (".nd", "X"), (".cs", "Q"), (".mu", "U")],
    "F": [(".ad", "S"), (".n", "T"), (".sonraki", "H")],
    "Q": [("[]", "C")],
}
# Yok olabilenler → içleri.
YOKLU = {"I": "T", "W": "S", "V": "D", "H": "F", "X": "N", "Y": "B"}
AD = {"A": "A", "D": "D", "P": "P", "L": "dizi<D>", "M": "dizi<dizi<tam>>", "N": "dizi<tam>", "T": "tam", "R": "dizi<ondalık>", "O": "ondalık", "S": "metin", "Z": "dizi<metin>",
      "I": "tam?", "W": "metin?", "V": "D?", "H": "F?", "X": "dizi<tam>?", "Y": "B?", "B": "B", "F": "F", "C": "Ç", "G": "G", "Q": "dizi<Ç>",
      "J": "harita<tam, tam>", "K": "harita<metin, D>", "U": "harita<metin, metin>", "E": "harita<tam, dizi<tam>>"}
OGE = {"L": "D", "M": "N", "N": "T", "R": "O", "Z": "S", "Q": "C"}
# Haritalar: anahtar ve değer tipi.
HAR = {"J": "TT", "K": "SD", "U": "SS", "E": "TN"}
# gX fonksiyonu olmayanlar doğrudan yazılır.
DOGRU = "TOSIWVHXYBFCGQJKUE"
CESIT = "IWVHXYBFCGQJKUE"


class Deger:
    """Yapı ve dizi ağırlıklı programlar: kopya, taşıma, 'değiştir', iç içe yer, erken çıkış, dolaşırken yazma."""

    def __init__(s, r):
        s.r, s.satir, s.ic, s.n, s.fonk, s.atabilir, s.dongu, s.don = r, [], 0, 0, [], False, 0, None

    def y(s, t):
        s.satir.append("    " * s.ic + t)

    def ad(s, k):
        s.n += 1
        return f"{k}{s.n}"

    def indis(s, v):
        r = s.r
        x = r.random()
        if x < 0.55:
            return "0"
        if x < 0.8:
            return "-1"
        if x < 0.9:
            return "1"
        return f"({s.tam(v, 1)}) % 2"

    def yer(s, v, t, yazilir=False):
        """t tipinde bir yer (yoksa None); v: [(ad, tip, yazılır mı)]."""
        aday = []
        for ad, vt, w in v:
            if yazilir and not w:
                continue
            kuyruk = [(ad, vt, 0)]
            while kuyruk:
                yol, x, d = kuyruk.pop()
                if x == t:
                    aday.append(yol)
                if d < 5:
                    kuyruk += [(yol + e, u, d + 1) for e, u in YOL.get(x, [])]
        if not aday:
            return None
        yol = s.r.choice(aday)
        ilk, *kalan = yol.split("[]")
        return ilk + "".join(f"[{s.indis(v if s.r.random() < 0.3 else [])}]{k}" for k in kalan)

    def cagri(s, v, t, d):
        deger = [(a, k) for a, k, _ in v if k[0] == "f" and k[2] == t]
        if deger and s.r.random() < 0.6:
            a, k = s.r.choice(deger)
            return f"{a}({s.ifade(v, k[1], d - 1)})"
        uy = [f for f in s.fonk if f[2] == t]
        if not uy:
            return None
        ad, ps, _, atar = s.r.choice(uy)
        kok, args = set(), []
        for pt, inout in ps:
            if inout:
                y = s.yer(v, pt, True)
                k = y and y.split(".")[0].split("[")[0]
                if not y or k in kok:
                    return None
                kok.add(k)
                args.append("değiştir " + y)
            else:
                args.append(s.ifade(v, pt, d - 1))
        c = f"{ad}({', '.join(args)})"
        if not atar:
            return c
        if s.atabilir and s.r.random() < 0.6:
            return f"(dene {c})"
        if t == "S" and s.r.random() < 0.6:
            return f"({c} yakala h => kodu(h))"
        return f"({c} yakala _ => {s.ifade([], t, 0)})"

    def tam(s, v, d=2):
        return s.ifade(v, "T", d)

    def isimsiz(s, v, ps, don, once="", yaz=0):
        """İsimsiz fonksiyon metni: ps [(ad, tip)]; dıştaki adları okur (yakalar), ilk 'yaz' parametresine yazabilir."""
        r = s.r
        eski = s.satir, s.atabilir, s.dongu, s.don
        s.satir, s.atabilir, s.dongu, s.don = [], False, 0, don if don and len(don) == 1 and not yaz else None
        im = ", ".join(f"{'değiştir ' if i < yaz else ''}{a}: {AD[t]}" for i, (a, t) in enumerate(ps))
        ic = [(a, t, False) for a, t, _ in v] + [(a, t, i < yaz) for i, (a, t) in enumerate(ps)]
        s.ic += 1
        if once:
            s.y(once)
        s.ic -= 1
        if r.random() < 0.3 or yaz:
            ic = s.govde(ic, 1, (1, 3))
        if don and not yaz:
            s.y("    döndür " + (s.ifade(ic, don, 1) if len(don) == 1 else s.kosul(ic)))
        g = s.satir
        s.satir, s.atabilir, s.dongu, s.don = eski
        ok = f" -> {AD.get(don, 'mantık')}" if don and not yaz else ""
        return "\n".join([f"fonksiyon({im}){ok}"] + g + ["    " * s.ic + "son"])

    def geri(s, v):
        """Fonksiyon değerleri ve geri çağrı alan dizi yöntemleri."""
        r = s.r
        x = r.random()
        dizi = {b: a for a, b in OGE.items()}
        e, b = s.ad("e"), s.ad("v")
        if x < 0.3:
            p, t = r.choice("ADPLNTROSSZ" + CESIT), r.choice("ADPLNTROSSZ" + CESIT)
            f = s.isimsiz(v, [(e, p)], t, r.choice(["", "", 'km += "f"']))
            var = [a for a, k, w in v if k == "f" + p + t and w]
            if var and r.random() < 0.5:
                s.y(f"{r.choice(var)} = {f}")
            else:
                s.y(f"değişken {b} = {f}")
                v.append((b, "f" + p + t, True))
                if r.random() < 0.3:
                    c = s.ad("v")
                    s.y(f"değişken {c} = {b}")
                    v.append((c, "f" + p + t, True))
            c, k = r.choice([(a, k) for a, k, _ in v if k[0] == "f"])
            s.y(f"yaz({c}({s.ifade(v, k[1], 1)}))")
            return
        if x < 0.4:
            t = r.choice("NTSD")
            f = s.isimsiz(v, [(e, "S")], t, r.choice(["gl.ekle(" + e + ")", "gl = [" + e + "]", 'gl[0] = "g{gl.uzunluk()}"\n' + "    " * (s.ic + 1) + "gl.ekle(gl[0] + " + e + ")"]))
            s.y(f"değişken {b} = gl.{r.choice(['dönüştür', 'dönüştür', 'herBiri'])}({f})".replace(f"değişken {b} = gl.herBiri", "gl.herBiri"))
            s.y(f"yaz(gl)\n{'    ' * s.ic}gl = [\"g\", km]")
            return
        t = r.choice("LMNNRZZQ")
        o, a = OGE[t], s.yer(v, t) if r.random() < 0.8 else s.ifade(v, t, 1)
        if not a:
            return
        if x < 0.6:
            h = r.choice("DNTOSC")
            s.y(f"değişken {b}: {AD[dizi[h]]} = {a}.dönüştür({s.isimsiz(v, [(e, o)], h)})")
            v.append((b, dizi[h], True))
        elif x < 0.72:
            s.y(f"değişken {b} = {a}.süz({s.isimsiz(v, [(e, o)], 'mantık')})")
            v.append((b, t, True))
        elif x < 0.9:
            h, q = r.choice("ADPLNTROSSZ" + CESIT), s.ad("t")
            yaz = r.random() < 0.5
            s.y(f"değişken {q}: {AD[h]} = {s.ifade(v, h, 1)}")
            s.y(f"değişken {b} = {a}.indirge({q}, {s.isimsiz(v, [(s.ad('t'), h), (e, o)], h, '', int(yaz))})")
            v += [(q, h, True), (b, h, True)]
        elif x < 0.92:
            # Kaç öğede durduğu görünsün: her çağrı `km`ye yazar.
            return s.y(f"yaz({a}.{r.choice(['varMı', 'hepsiMi'])}({s.isimsiz(v, [(e, o)], 'mantık', 'km += "v"')}))")
        elif x < 0.94:
            H = 'km += "h"'
            return s.y(f"{a}.herBiri({s.isimsiz(v, [(e, o)], r.choice(['S', 'D', 'T', 'N', None]), H)})")
        else:
            a = s.yer(v, t, True)
            if not a or "%" in a or "(" in a:
                return
            al = {"D": ".ad", "N": ".uzunluk()", "C": None}.get(o, "")
            if al is None:
                return
            k, m = s.ad("e"), s.ad("e")
            f = s.isimsiz(v, [(k, o), (m, o)], "mantık", r.choice(["", 'km += "s"']))
            f = "\n".join(f.split("\n")[:-2] + ["    " * (s.ic + 1) + f"döndür {k}{al} {r.choice(['<', '>', '<='])} {m}{al}", "    " * s.ic + "son"])
            s.y(f"{a}.sırala({f})")
            b = a
        s.y(f"yaz({b})")

    def ifade(s, v, t, d=2):
        r = s.r
        x = r.random()
        if x < 0.45 or (d <= 0 and x < 0.75):
            y = s.yer(v, t)
            if y:
                if t in "PLMNDRZJKUE" and x < 0.05:
                    return y + ".kopya()"
                return y
        if d > 0 and x < 0.65:
            c = s.cagri(v, t, d)
            if c:
                return c
        d -= 1
        if t in YOKLU and (d < 0 or x < 0.72):
            return "yok"
        if t in YOKLU:
            return s.ifade(v, YOKLU[t], d)
        if t in "TSNOD" and d >= 0 and r.random() < 0.15:
            # Yok olabilen bir yerin içi, yoksa başka değer.
            k = [y for y in ((s.yer(v, u), u) for u, i in YOKLU.items() if i == t) if y[0]]
            if t == "S":
                k += [(f"{y}?.{r.choice(['ad', 'w'] if u == 'Y' else ['ad'])}", u) for u in "VH" if (y := s.yer(v, u))]
            if t == "T":
                k += [(f"{y}?.uzunluk()", "W") for u in "WX" if (y := s.yer(v, u))] + [(f"{y}?.n", "H") for y in [s.yer(v, "H")] if y]
            if k:
                return f"({r.choice(k)[0]} ?? {s.ifade(v, t, d - 1)})"
        if t in "TO" and d >= 0 and r.random() < 0.08:
            m = r.choice([s.ifade(v, "S", d), f'"{{{s.ifade(v, t, d - 1)}}}"', f'" {{{s.tam(v, 0)}}}"'])
            c = f"{m}.{'tam' if t == 'T' else 'ondalık'}()"
            return f"({c} yakala h => {'h.mesaj().uzunluk()' if t == 'T' else s.ifade(v, t, d - 1)})"
        if t == "S" and d >= 0 and r.random() < 0.1:
            return f"gÇ({s.ifade(v, 'C', d)})"
        if t == "T" and d >= 0 and r.random() < 0.1:
            u = r.choice("GH")
            return f"g{'F' if u == 'H' else u}({s.ifade(v, u, d)})"
        if t == "B":
            return "B(" + ", ".join(s.ifade(v, u, min(d, 1)) for u in "IWVHXQU") + ")"
        if t == "F":
            return f"F({s.ifade(v, 'S', d)}, {s.tam(v, d)}, {s.ifade(v, 'H', d)})"
        if t == "C":
            k = r.randint(0, 4) if d >= 0 else r.randint(0, 1)
            y = [None, "TO", "SN", "PW", "OSY"][k]
            return ["Ç.Boş", "Ç.Say", "Ç.Met", "Ç.Yap", "Ç.Hep"][k] + (f"({', '.join(s.ifade(v, u, min(d, 1)) for u in y)})" if y else "")
        if t == "G":
            if d < 0 or x < 0.6:
                return r.choice(["G.Yaprak", f"G.Uç({s.ifade(v, 'S', 0)})"])
            if x < 0.8:
                return f"koyG({s.ifade(v, 'G', d)}, {s.tam(v, 0)})"
            return f"G.Dal({s.ifade(v, 'G', d)}, {s.tam(v, 0)}, {s.ifade(v, 'G', d)})"
        if t in "STZ" and d >= 0 and r.random() < 0.3:
            return s.yontem(v, t, d)
        if t == "T":
            if d < 0 or x < 0.7:
                return str(r.randint(0, 9))
            if x < 0.76:
                q = s.r.choice("LMN")
                return s.ifade(v, q, max(d, 0)) + ".uzunluk()" if r.random() < 0.5 else f"{s.ifade(v, 'P', 0)}.top()"
            if x < 0.82:
                y = s.yer(v, "P", True)
                if y:
                    return f"{y}.kay({s.tam(v, d)})"
            if x < 0.86:
                y = s.yer(v, "D", True)
                if y:
                    return f"{y}.koy({s.tam(v, d)})"
            return f"({s.tam(v, d)} {r.choice('+-*+-')} {s.tam(v, d)}) % 1000"
        if t == "O":
            if d < 0 or x < 0.75:
                return r.choice(["0.0", "-0.0", "1.5", "0.1", "-7.25", "1e20"]) if x < 0.97 else "(0.0 / 0.0)"
            return f"({s.ifade(v, 'O', d)} {r.choice('+-*/%')} {s.ifade(v, 'O', d)})"
        if t == "S":
            if x < 0.08:
                return "km"
            if d < 0 and r.random() < 0.6 or x < 0.2:
                # Sabit değil, bellekte kurulan metin (paylaşılabilir ve yerinde uzayabilir).
                return f'"{r.choice(["", "m", "ş", "sekiz ba", "otuz iki baytın bir üstü ya "])}{{{r.randint(0, 120)}}}"'
            if d < 0 or x < 0.6:
                return r.choice(['"x"', '"yy"', '"ğüş"', '""', '"a\\n\\"b"', '"uzunca bir metin, otuz iki bayttan çok"'])
            if x < 0.68:
                y = s.yer(v, "S", True)
                if y:
                    return f"uzat(değiştir {y}, {s.ifade(v, 'S', d)})"
            if x < 0.82:
                return f"({s.ifade(v, 'S', d)} + {s.ifade(v, 'S', d)})"
            ic = "".join(r.choice(["", "-", "ş"]) + "{(" + s.ifade(v, r.choice("SSTTOPNRZLD"), d) + ")}" for _ in range(r.randint(1, 3)))
            return f'"{ic}"' if '\n' not in ic else '"n"'
        if t == "P":
            return f"P({s.tam(v, d)}, {s.ifade(v, 'O', d)}, {s.tam(v, d)})"
        if t == "D":
            return f'D({s.ifade(v, "P", d)}, {s.ifade(v, "N", d)}, {s.ifade(v, "S", d)}, {s.ifade(v, "R", d)}, {s.ifade(v, "Z", d)})'
        if t == "A":
            alt = "[]" if d < 1 or r.random() < 0.6 else f"[{s.ifade(v, 'A', d - 1)}]"
            return f"A({s.ifade(v, 'L', d)}, {s.ifade(v, 'M', d)}, {s.ifade(v, 'P', d)}, {alt})"
        if t in HAR:
            ks = r.sample(['"a"', '"b"', '"{0}"', '"{1}"', '"{2}"', '"uzunca bir anahtar metni"'] if HAR[t][0] == "S" else ["0", "1", "2", "5", "-1"], r.choice([0, 1, 2, 3]))
            if HAR[t][0] == "T" and r.random() < 0.5:
                ks.sort(key=lambda k: int(k) % 9)
            return "[" + (", ".join(f"{k}: {s.ifade(v, HAR[t][1], d)}" for k in ks) or ":") + "]"
        n = r.choice([1, 2, 2, 3])
        return "[" + ", ".join(s.ifade(v, OGE[t], d) for _ in range(n)) + "]"

    def yontem(s, v, t, d):
        """Metin yöntemi; sonucu t tipinde. Aranan çoğu kez metnin kendisinden bir parçadır."""
        r = s.r
        a = s.ifade(v, "S", d)
        b = r.choice(['","', '"ab"', '"i"', '"ş"', '"\\n"', '"uzunca bir"', '"uzunca be"', '"otuz iki bayt"', '"m1"', s.ifade(v, "S", d)])
        if t == "Z":
            return r.choice([f"({a}).harfler()", f"({a}).satırlar()", f"({a}).böl({b})", f"({a}).böl({b})", f'({a}).böl("")'])
        if t == "T":
            return r.choice([f"({a}).uzunluk()", f"(({a}).bul({b}) ?? -1)", f"({a}).karşılaştır({b})", f'("ş" + {a}).harfKodu() % 1000', f"({s.ifade(v, 'Z', d)}).uzunluk()"])
        i, j = r.randint(0, 3), r.randint(0, 3)
        return r.choice(
            [
                f"({a}).{r.choice(['büyükHarf', 'küçükHarf', 'kırp', 'ters'])}()",
                f"({a}).değiştir({r.choice(['b', 'ı', 'xy', 'a', ' ', 'baytlık bir', 'uzunca bir metin'])!r}, {b})".replace("'", '"'),
                f"({a}).tekrarla({r.randint(0, 3)})",
                f"({a} + \"çok uz\").parça({i}, {i + j})",
                f"({a} + \"çok uz\").parça({-i - j}, {-i} + ({b} + \"şey\").uzunluk() * 0)" if i else f"({a}).parça(0, 0)",
                f"({a} + \"ışk\")[{r.choice([0, 1, 2, -1, -2, -3])}]",
                f"({s.ifade(v, r.choice('ZZZNRMLD' if d > 0 else 'ZZN').replace('D', 'Z'), d)}).birleştir({b})",
                f"({s.ifade(v, 'O', d)}).biçimle({s.tam(v, 0)})",
                f"({s.tam(v, d)}).yerelBiçim()" if r.random() < 0.6 else f"({s.ifade(v, 'O', d)}).yerelBiçim({s.tam(v, 0)})",
                f"harfKodundan({r.choice([65, 305, 8364, 128512, 0x212A])} + {s.tam(v, 0)} % 5)",
            ]
        )

    def kosul(s, v):
        r = s.r
        x = r.random()
        if r.random() < 0.15:
            a, b = s.ifade(v, "S", 1), s.ifade(v, "S", 1)
            c = r.choice([f"({a}).{r.choice(['içerir', 'ileBaşlar', 'ileBiter'])}({b})", f"({a}).boşMu()", f"{a} {r.choice(['<', '<=', '>', '>='])} {b}"])
            return c if r.random() < 0.7 else f"değil ({c})"
        if r.random() < 0.12:
            a = s.yer(v, r.choice(list(YOKLU)))
            if a:
                # Dolu değer atanan ad daralır, doğrudan 'yok' ile karşılaştırılamaz.
                a = f"[{a}][0]" if a.isidentifier() else a
                return f"{a} {r.choice(['==', '!='])} yok"
        if x < 0.35:
            t = r.choice("PLMNDROSZ" + CESIT)
            a = s.yer(v, t)
            if a:
                return f"{a} {r.choice(['==', '!='])} {s.ifade(v, t, 1)}"
        if x < 0.5:
            a = s.yer(v, "D")
            if a:
                return f'{a}.ad == {s.ifade(v, "S", 1)}'
        return f"{s.tam(v, 1)} {r.choice(['<', '==', '>', '!='])} {s.tam(v, 1)}"

    def govde(s, v, d, n=(1, 5)):
        r = s.r
        v = list(v)
        s.ic += 1
        for _ in range(r.randint(*n)):
            x = r.random()
            y = s.yer(v, "S", True) if r.random() < 0.15 else None
            if y and "%" not in y and "(" not in y:
                b, q = s.ad("v"), s.ifade(v, "S", 0)
                # Yarısında tek tutan kalır: eski metin gerçekten bırakılır.
                s.y(f"değişken {b} = " + r.choice([y, f'"{{{y}}}"']))
                s.y(
                    r.choice(
                        [
                            f"{y} += {q}",
                            # Harf imleci: bırakılan metnin adresinde başka yerleşimli metin.
                            f'{y} = "ığş{{{r.randint(0, 99)}}}"\n{"    " * s.ic}yaz({y}[2], {y}[{r.randint(0, 3)}])\n{"    " * s.ic}{y} = "x"\n{"    " * s.ic}{y} = "xy{{{r.randint(0, 99)}}}ğş"\n{"    " * s.ic}yaz({y}[{r.randint(2, 4)}], {y}[{r.randint(0, 4)}])\n{"    " * s.ic}{y} += "ş" + {y}\n{"    " * s.ic}yaz({y}[-1], {y}.uzunluk())',
                            f"{y} += {y} + {b}",
                            f"{y} = {y} + uzat(değiştir {y}, {q})",
                            f"{y} += uzat(değiştir {y}, {y}) + {y}",
                            f"yaz({y} + uzat(değiştir {y}, {b}) + {y})",
                            f"yaz(uzat(değiştir {y}, {y}), {y} + {b})",
                            f"km = {y}\n{'    ' * s.ic}yaz(kodu(E.B), {y})",
                            f"km = {b} + km\n{'    ' * s.ic}yaz(km + kodu(E.B) + km)",
                        ]
                    )
                )
                s.y(f'yaz({b}, {y}, {b} == "{{{b}}}", {y} == "" + {y}, {b} == {y})')
                v.append((b, "S", True))
            elif r.random() < 0.3:
                s.cesit(v, d) if r.random() < 0.4 else s.harita(v, d)
            elif r.random() < 0.18:
                s.liste(v, d)
            elif r.random() < 0.14:
                s.geri(v)
            elif x < 0.25:
                t, a = r.choice("ADPLMNTROSSZ" + CESIT), s.ad("v")
                s.y(f"değişken {a}: {AD[t]} = {s.ifade(v, t)}")
                v.append((a, t, True))
            elif x < 0.45:
                t = r.choice("ADPLMNTROSSSZ" + CESIT)
                a = s.yer(v, t, True)
                if a:
                    if t == "S" and r.random() < 0.6:
                        s.y(r.choice([f"{a} += {s.ifade(v, t)}", f"{a} = {a} + {s.ifade(v, t)}", f"km += {a}"]))
                    else:
                        s.y(f"{a} = {s.ifade(v, t)}")
            elif x < 0.58:
                t = r.choice("LMNRZQ")
                a = s.yer(v, t, True)
                if a:
                    s.y(f"{a}.ekle({s.ifade(v, OGE[t], 1)})")
            elif x < 0.64:
                t = r.choice("LMNRZQ")
                a = s.yer(v, t, True)
                if a and "%" not in a and "(" not in a:
                    s.y(f"eğer {a}.uzunluk() > {r.choice([1, 1, 1, 0])} ise")
                    b = s.ad("v")
                    s.y(f"    değişken {b} = {a}.çıkar()")
                    s.y(f"    g{OGE[t]}({b})" if OGE[t] not in DOGRU else f"    yaz({b})")
                    s.y("son")
            elif x < 0.72:
                s.y(f"yaz({s.tam(v)}, {s.kosul(v)})")
            elif x < 0.82 and d:
                s.y(f"eğer {s.kosul(v)} ise")
                s.govde(v, d - 1)
                if r.random() < 0.4:
                    s.y("yoksa")
                    s.govde(v, d - 1)
                s.y("son")
            elif x < 0.92 and d:
                t = r.choice("LMNNRZSSQ")
                a = s.yer(v, t) if r.random() < 0.8 else s.ifade(v, t, 1)
                if a:
                    e, i = s.ad("e"), s.ad("i")
                    s.y(f"her {i}, {e} {a} içinde")
                    s.y(f"    eğer {i} > 3 ise\n" + "    " * (s.ic + 2) + "dur\n" + "    " * (s.ic + 1) + "son")
                    s.dongu += 1
                    s.govde(v + [(e, OGE.get(t, "S"), False), (i, "T", False)], d - 1)
                    s.dongu -= 1
                    s.y("son")
            elif x < 0.95 and s.dongu:
                s.y(f"eğer {s.kosul(v)} ise\n" + "    " * (s.ic + 1) + r.choice(["dur", "devam"]) + "\n" + "    " * s.ic + "son")
            elif s.don:
                s.y(f"eğer {s.kosul(v)} ise")
                s.y(f"    döndür {s.ifade(v, s.don)}")
                s.y("son")
        s.ic -= 1
        return v

    def anahtar(s, v, t):
        r = s.r
        if HAR[t][0] == "S":
            return r.choice(['"a"', '"b"', '"ş"', '""', '"uzunca bir anahtar metni"', s.ifade(v, "S", 1)] + [f'"{{{i}}}"' for i in range(4)])
        return r.choice(["0", "1", "2", "3", "-1", f"({s.tam(v, 1)}) % 6"])

    def harita(s, v, d):
        """Harita deyimleri: yazma, silme, al, içine yazma, dolaşırken yazma, kopya, sıkıştırmaya zorlayan toplu ekleme/silme."""
        r = s.r
        t = r.choice("JKUE")
        h = s.yer(v, t, True)
        if not h or "%" in h or "(" in h:
            return
        x, k, dt = r.random(), s.anahtar(v, t), HAR[t][1]
        ic = "    "
        if x < 0.25:
            s.y(f"{h}[{k}] = {s.ifade(v, dt)}")
        elif x < 0.35:
            s.y(f"yaz({h}.sil({k}), {h}.uzunluk(), {h}.boşMu())")
        elif x < 0.47:
            s.y(f"yaz({h}.al({k}), {h}.al({k}) ?? {s.ifade(v, dt, 1)}, {h}.içerir({k}))")
        elif x < 0.6:
            a, y = s.ad("k"), s.ad("v")
            s.y(f"değişken {a} = {k}")
            s.y(f"değişken {y} = {h}")
            s.y(f"eğer {h}.içerir({a}) ise")
            e = f"{h}[{a}]"
            s.y(ic + {"T": f"{e} += {s.tam(v, 1)} % 9", "S": f"{e} += {s.ifade(v, 'S', 1)}", "N": f"{e}.ekle({s.tam(v, 1)})", "D": r.choice([f"{e}.ad += {s.ifade(v, 'S', 1)}", f"{e}.koy({s.tam(v, 1)})", f"{e}.d = {s.ifade(v, 'N', 1)}"])}[dt])
            s.y("son")
            s.y(f"yaz({y} == {h}, {h})")
            v.append((y, t, True))
        elif x < 0.72:
            a, b = s.ad("k"), s.ad("e")
            s.y(f"her {a}, {b} {h} içinde")
            s.y(f"    yaz({a}, {b})")
            if r.random() < 0.5:
                s.y(ic + r.choice([f"{h}.sil({a})", f"{h}[{s.anahtar(v, t)}] = {b}", f"{h}.temizle()", f"{h}[{a}] = {s.ifade(v, dt, 1)}"]))
            if d:
                s.dongu += 1
                s.govde(v + [(a, HAR[t][0], False), (b, dt, False)], d - 1, (0, 2))
                s.dongu -= 1
            s.y("son")
        elif x < 0.86:
            i, n, m = s.ad("i"), r.choice([5, 20, 70]), r.choice([1, 3, 10])
            q = (lambda e: f'"{r.choice(["", "ön"])}{{{e}}}"') if HAR[t][0] == "S" else (lambda e: e)
            c = r.choice([1, 1, 7, -3])
            s.y(f"her {i} 0..{n} içinde")
            s.y(f"    {h}[{q(f'{i} * {c}')}] = {s.ifade(v, dt, 0)}")
            s.y(f"    eğer {i} >= {m} ise\n{ic * (s.ic + 2)}{h}.sil({q(f'({i} - {m}) * {c}')})\n{ic * (s.ic + 1)}son")
            s.y("son")
            s.y(f"yaz({h})")
        elif x < 0.95:
            # Aynı içerik, başka ekleme sırası.
            y, a, b = s.ad("v"), s.ad("k"), s.ad("e")
            s.y(f"değişken {y}: {AD[t]} = [:]\n{ic * s.ic}değişken {a} = {h}.anahtarlar()\n{ic * s.ic}döngü {a}.uzunluk() > 0 iken")
            s.y(f"    değişken {b} = {a}.çıkar()\n{ic * (s.ic + 1)}{y}[{b}] = {h}[{b}]")
            s.y(f"son\n{ic * s.ic}yaz({y} == {h}, {y}.değerler(), {y}.anahtarlar())")
            v.append((y, t, True))
        else:
            s.y(f"{h}.temizle()")

    def liste(s, v, d):
        """Dizi yöntemleri: araya koyma, silme, dilim, birleştirme, sıralama, arama, uçlar, güvenli okuma, toplam, aralık."""
        r = s.r
        t = r.choice("LMNNRRZZQ")
        o = OGE[t]
        a = s.yer(v, t, True)
        if not a or "%" in a or "(" in a:
            return
        x, i, j = r.random(), r.choice(["0", "0", "1", "-1", f"{a}.uzunluk()", f"({s.tam(v, 1)}) % 4"]), r.choice([0, 0, 1, 1, 2])
        ic = "    "
        if x < 0.16:
            s.y(f"{a}.araya({i if r.random() < 0.6 else '0'}, {s.ifade(v, o, 1)})")
            s.y(f"yaz({a})")
        elif x < 0.28:
            s.y(f"eğer {a}.uzunluk() > {r.choice([1, 1, 2, 0])} ise")
            s.y(ic + r.choice([f"{a}.sil({r.choice([0, 1, -1])})", f"yaz({a}, {a}.sil(0), {a}.uzunluk())", f"yaz({a}.uzunluk(), {a}.sil(-1), {a})"]))
            s.y("son")
        elif x < 0.42:
            b = s.ad("v")
            q = s.yer(v, t) or a
            s.y(f"değişken {b}: {AD[t]} = " + r.choice([f"{a}.dilim({r.choice([0, 0, 1])}, {a}.uzunluk())", f"{q} + {a}", f"{a} + {s.ifade(v, t, 1)} + {a}", f"{q}.dilim(-1, {q}.uzunluk())", f"{q}.dilim({j}, {j + r.randint(0, 1)})"]))
            s.y(f"{b}.ekle({s.ifade(v, o, 1)})")
            s.y(f"yaz({b}, {a})")
            v.append((b, t, True))
        elif x < 0.52:
            s.y(f"eğer {a}.uzunluk() < 30 ise\n{ic * (s.ic + 1)}{a}.ekleHepsi({r.choice([a + '.kopya()', a + '.dilim(0, 1)', s.ifade(v, t, 1), s.ifade(v, t, 1)])})\n{ic * s.ic}son")
            s.y(f"yaz({a})")
        elif x < 0.6:
            s.y(f"{a}.ters()")
        elif x < 0.74 and t in "NRZ":
            y = s.ad("i")
            if r.random() < 0.5:
                b, a = a, s.ad("v")
                e = {"N": f"({y} * {r.choice([7919, 104729, -48271])}) % {r.choice([10, 1000, 100000007])}", "Z": f'"{r.choice(["", "ş", "uzunca bir ad "])}{{{y} * 37 % 41}}"'}
                e["R"] = f"({e['N']}).ondalık() / 8.0 - 3.0"
                s.y(f"değişken {a} = {b}.kopya()\n{ic * s.ic}her {y} 0..{r.choice([3, 20, 47, 60, 300])} içinde\n{ic * (s.ic + 1)}{a}.ekle({e[t]})\n{ic * s.ic}son")
                v.append((a, t, True))
            s.y(f"{a}.sırala()")
            s.y(f"yaz({a})")
        elif x < 0.84:
            e = s.ifade(v, o, 1)
            s.y(f"yaz({a}.bul({e}), {a}.içerir({s.ifade(v, o, 1)}), {a}.boşMu() veya {a}.bul({a}[-1]) != yok)")
        elif x < 0.93:
            s.y(f"yaz({a}.al({i}), {a}.al({i}) ?? {s.ifade(v, o, 0)})")
            s.y(f"eğer değil {a}.boşMu() ise\n{ic * (s.ic + 1)}yaz({a}.ilk(), {a}.sonuncu())\n{ic * s.ic}son")
        elif t in "NR":
            s.y(f"yaz({a}.toplam())")
        else:
            lo = f"({s.tam(v, 1)}) % 5"
            b = s.ad("v")
            s.y(f"değişken {b}: dizi<tam> = {lo}..{r.choice(['', '='])}({s.tam(v, 1)}) % 9")
            s.y(f"yaz({b}, {b}.toplam())")
            v.append((b, "N", True))

    def cesit(s, v, d):
        """Yok olabilen değer ve çeşit deyimleri: eşle, daraltma, '?.' ile yazma, listeyi ve ağacı büyütme."""
        r = s.r
        x = r.random()
        if x < 0.12:
            # Tek alanı farklı (ya da hiç farkı olmayan) iki değer.
            ad, ts = r.choice([("Ç.Say", "TO"), ("Ç.Met", "SN"), ("Ç.Yap", "PW"), ("Ç.Hep", "OSY"), ("G.Uç", "S"), ("G.Dal", "GTG"), ("F", "STH"), ("B", "IWVHXQU")])
            a, b = [s.ifade(v, t, 0) for t in ts], []
            i = r.randrange(len(ts) + 1)
            b = [s.ifade(v, t, 0) if j == i else y for j, (t, y) in enumerate(zip(ts, a))]
            k, m = s.ad("v"), s.ad("v")
            s.y(f"değişken {k} = {ad}({', '.join(a)})")
            s.y(f"değişken {m} = {ad}({', '.join(b)})")
            s.y(f"yaz({k} == {m}, {m} != {k}, {k} == {k})")
        elif x < 0.45:
            k = r.choice("CCG")
            yer = s.yer(v, k, True) if r.random() < 0.8 else None
            a = yer or s.ifade(v, k, 1)
            kollar = [("Ç.Boş", ""), ("Ç.Say", "TO"), ("Ç.Met", "SN"), ("Ç.Yap", "PW"), ("Ç.Hep", "OSY")] if k == "C" else [("G.Yaprak", ""), ("G.Uç", "S"), ("G.Dal", "GTG")]
            r.shuffle(kollar)
            tam = r.random() < 0.6
            s.y(f"eşle {a}")
            s.ic += 1
            for ad, ts in kollar if tam else kollar[:2]:
                bag = [(s.ad("b") if r.random() < 0.85 else "_", t, False) for t in ts]
                s.y(ad + (f"({', '.join(b[0] for b in bag)})" if bag else "") + " =>")
                bag = [b for b in bag if b[0] != "_"]
                # Kaynağın kol içinde değişmesi bağlanan adları etkilemez.
                if yer and "%" not in a and "(" not in a and r.random() < 0.4:
                    s.y(f"    {a} = {s.ifade(v + bag, k, 1)}")
                s.govde(v + bag, d - 1, (0, 2)) if d > 0 else None
                s.y("    yaz(" + ", ".join(['"kol"'] + [b[0] for b in bag]) + ")")
            if not tam:
                s.y(f'yoksa => yaz("{r.randint(0, 9)}")')
            s.ic -= 1
            s.y("son")
        elif x < 0.65:
            t = r.choice(list(YOKLU))
            a, b = s.ad("v"), s.ifade(v, t, 1)
            s.y(f"değişken {a}: {AD[t]} = {b}")
            s.y(f"eğer {a} != yok ise")
            s.y(f"    yaz({a})")
            s.govde(v + [(a, YOKLU[t], True)], max(d - 1, 0), (1, 3))
            s.y(f"    yaz({a})")
            s.y("son")
            v.append((a, t, True))
        elif x < 0.9:
            t = r.choice("VHXY")
            a = s.yer(v, t, True)
            if a:
                k = s.ad("v")
                y = {"V": f"koy({s.tam(v, 1)})", "H": f"uz({s.ifade(v, 'S', 1)})", "X": f"ekle({s.tam(v, 1)})", "Y": f"cs"}[t]
                s.y(f"değişken {k} = {a}")
                s.y(f"{a}?.{y}" if t == "X" else f"yaz({a}?.{y})")
                s.y(f"yaz({k}, {a})" if "%" not in a and "(" not in a else f"yaz({k})")
        else:
            a = s.yer(v, "H", True)
            if a and "%" not in a and "(" not in a:
                s.y(f"her {s.ad('i')} 0..{r.randint(1, 3)} içinde\n{'    ' * s.ic}    {a} = F({s.ifade(v, 'S', 0)}, {s.tam(v, 0)}, {a})\n{'    ' * s.ic}son")

    def program(s):
        r = s.r
        for _ in range(r.randint(1, 4)):
            f, t, atar = s.ad("f"), r.choice("ADPLMNTROSSZ" + CESIT), r.random() < 0.4
            ps = [(r.choice("ADPLMNTROSSZ" + CESIT), r.random() < 0.4) for _ in range(r.randint(0, 3))]
            v = [(s.ad("p"), pt, io) for pt, io in ps]
            im = ", ".join(f"{'değiştir ' if io else ''}{a}: {AD[pt]}" for a, pt, io in v)
            s.y(f"fonksiyon {f}({im}) -> {AD[t]}{' fırlatır E' if atar else ''}")
            s.atabilir, s.don = atar, t
            v = s.govde(v, 1, (0, 4))
            if atar:
                s.y(f"    eğer {s.kosul(v)} ise\n        fırlat E.{r.choice(['A', 'B', f"C({s.tam(v, 1)}, {s.ifade(v, 'S', 1)})"])}\n    son")
            s.y(f"    döndür {s.ifade(v, t)}")
            s.y("son")
            s.fonk.append((f, ps, t, atar))
        s.atabilir, s.don = False, None
        s.y("fonksiyon ana()")
        v = [(s.ad("v"), t, True) for t in "ADLMNSZBGHQJKUE"]
        s.y('    değişken v0 = 0')
        for a, t, _ in v:
            s.y(f"    değişken {a}: {AD[t]} = {s.ifade([], t, 2)}")
        v2 = s.govde(v + [("v0", "T", True)], 2, (3, 8))
        for a, t, _ in v2:
            if t[0] == "f":
                s.y(f"    yaz({a})")
                continue
            s.y(f"    g{t}({a})" if t not in DOGRU else f"    yaz({a})")
        s.y("son")
        s.y("her tur 0..2 içinde\n    ana()\n    yaz(km.metin() == \"k\")\n    km = \"k\"\n    gl = [\"g1\", \"g\" + \"2\"]\nson")
        return DEGER_BAS + "\n".join(s.satir) + "\n"


HATA_BAS = """arayüz A
    fonksiyon ad(öz) -> metin
    fonksiyon değer(öz, n: tam) -> tam
    fonksiyon oran(öz) -> ondalık
    fonksiyon liste(öz, m: metin) -> dizi<metin>
    fonksiyon büyüt(değiştir öz, n: tam) -> tam
son
yapı K1 uygula A
    x: tam
    fonksiyon ad(öz) -> metin
        döndür "k1"
    son
    fonksiyon değer(öz, n: tam) -> tam
        döndür öz.x + n
    son
    fonksiyon oran(öz) -> ondalık
        döndür öz.x.ondalık() / 4
    son
    fonksiyon liste(öz, m: metin) -> dizi<metin>
        döndür [m, "{öz.x}"]
    son
    fonksiyon büyüt(değiştir öz, n: tam) -> tam
        öz.x += n
        döndür öz.x
    son
son
yapı K2 uygula A
    s: metin
    d: dizi<tam>
    o: ondalık
    fonksiyon ad(öz) -> metin
        döndür öz.s
    son
    fonksiyon değer(öz, n: tam) -> tam
        döndür öz.d.uzunluk() * n
    son
    fonksiyon oran(öz) -> ondalık
        döndür öz.o
    son
    fonksiyon liste(öz, m: metin) -> dizi<metin>
        döndür öz.d.dönüştür(fonksiyon(x: tam) -> metin
            döndür "{m}{x}"
        son)
    son
    fonksiyon büyüt(değiştir öz, n: tam) -> tam
        öz.d.ekle(n)
        öz.s = öz.s + "+"
        öz.o += 0.5
        döndür öz.d.uzunluk()
    son
son
çeşit K3 uygula A
    Boş
    Tek(n: tam)
    İç(m: metin, a: A)
    fonksiyon ad(öz) -> metin
        eşle öz
            Boş => döndür "boş"
            Tek(n) => döndür "tek" + "{n}"
            İç(m, a) => döndür m + a.ad()
        son
    son
    fonksiyon değer(öz, n: tam) -> tam
        eşle öz
            İç(_, a) => döndür a.değer(n) + 1
            yoksa => döndür n
        son
    son
    fonksiyon oran(öz) -> ondalık
        döndür -0.0
    son
    fonksiyon liste(öz, m: metin) -> dizi<metin>
        eşle öz
            İç(k, a) => döndür a.liste(k + m)
            yoksa => döndür []
        son
    son
    fonksiyon büyüt(değiştir öz, n: tam) -> tam
        yaz("büyümez", n)
        döndür n
    son
son
çeşit K5 uygula A
    Kuzey
    Güney
    fonksiyon ad(öz) -> metin
        döndür "{öz}"
    son
    fonksiyon değer(öz, n: tam) -> tam
        döndür n - 1
    son
    fonksiyon oran(öz) -> ondalık
        döndür 1.5
    son
    fonksiyon liste(öz, m: metin) -> dizi<metin>
        döndür [m]
    son
    fonksiyon büyüt(değiştir öz, n: tam) -> tam
        yaz(öz)
        döndür -n
    son
son
yapı K4 uygula A
    a: A
    b: A?
    fonksiyon ad(öz) -> metin
        döndür öz.a.ad() + (öz.b?.ad() ?? "-")
    son
    fonksiyon değer(öz, n: tam) -> tam
        döndür öz.a.değer(n) + (öz.b?.değer(n) ?? 0)
    son
    fonksiyon oran(öz) -> ondalık
        döndür öz.a.oran() + 1
    son
    fonksiyon liste(öz, m: metin) -> dizi<metin>
        döndür öz.a.liste(m) + öz.a.liste("4")
    son
    fonksiyon büyüt(değiştir öz, n: tam) -> tam
        öz.b = öz.a
        döndür öz.a.büyüt(n)
    son
son
çeşit E1 uygula HataTürü
    Bir
    Üç(s: metin, d: dizi<tam>)
    İki(n: tam)
    fonksiyon mesaj(öz) -> metin
        eşle öz
            Bir => döndür "bir"
            İki(n) => döndür "iki {n}"
            Üç(s, d) => döndür s + "{d}"
        son
    son
son
fonksiyon iç(n: tam) -> tam fırlatır E1
    eğer n > 1 ise
        fırlat E1.İki(n)
    son
    döndür n
son
yapı E2 uygula HataTürü
    k: tam
    a: A
    fonksiyon mesaj(öz) -> metin
        değişken t = iç(öz.k) yakala _ => 7
        döndür "e2 {t} {öz.a.ad()}"
    son
son
çeşit E3 uygula HataTürü
    sarar Bir3(h: E1)
    sarar İki3(h: E2)
    Kendi
    Söz(m: metin?)
    fonksiyon mesaj(öz) -> metin
        eşle öz
            Bir3(h) => döndür "3: " + h.mesaj()
            İki3(h) => döndür "3: " + h.mesaj()
            Kendi => döndür "kendi"
            Söz(m) => döndür m ?? "söz yok"
        son
    son
son
çeşit E4 uygula HataTürü
    Yalın
    Düz
    fonksiyon mesaj(öz) -> metin
        döndür "düz"
    son
son
değişken gA: A = K1(1)
değişken gL: dizi<A> = []
değişken gS: dizi<metin> = []
fonksiyon göster(a: A, n: tam)
    yaz(a, a.ad(), a.değer(n), a.oran(), a.liste("m"))
son
fonksiyon eş(a: A, b: A) -> mantık
    döndür a == b
son
fonksiyon artır(değiştir a: A, n: tam)
    yaz(a.büyüt(n), a)
son
"""


class Hata(Uret):
    """Arayüz değerleri; atılan, sarılan, saklanıp sonra iletilen hatalar ve izleri."""

    HATALAR = ["E1", "E2", "E3", "E4", "Hata"]
    SARAN = {"E1": ["E1"], "E2": ["E2"], "E3": ["E3", "E1", "E2"], "E4": ["E4"], "Hata": ["Hata", "E1", "E2", "E3", "E4"]}

    def sec(s, k):
        v = [a for a, t in s.g if t == k]
        return s.r.choice(v) if v and s.r.random() < 0.75 else None

    def say(s):
        if s.fonk and s.r.random() < 0.07:
            c = s.r.choice(s.fonk)
            if c[1] in s.cik:
                return f"(dene {c[0]}({s.r.choice(['0', '3'])}, K1(1)))"
            return f"({c[0]}(2, K3.Boş) yakala _ => {s.r.choice(['4', 'döndür' if s.donus else '5'])})"
        return s.sec("tam") or str(s.r.choice([-3, 0, 1, 2, 5, 9]))

    def met(s):
        r, h = s.r, s.sec("Hata")
        return s.sec("metin") or r.choice(['"a"', '"{%s}"' % s.say(), '"ü" + "z"', f"{s.ar(1)}.ad()"] + [f"{h}.mesaj()"] * bool(h))

    def ar(s, d=2):
        r = s.r
        v = s.sec("A")
        if v or d == 0:
            return v or r.choice(["K1(3)", "K3.Boş", "gA", "K5.Kuzey"])
        k = r.randrange(7)
        return [
            lambda: f"K1({s.say()})",
            lambda: f"K2({s.met()}, [{s.say()}, 2], {r.choice(['0.5', '1e20', '-0.0'])})",
            lambda: f"K3.Tek({s.say()})",
            lambda: f"K3.İç({s.met()}, {s.ar(d - 1)})",
            lambda: f"K4({s.ar(d - 1)}, {r.choice(['yok', s.ar(d - 1)])})",
            lambda: r.choice(["K5.Kuzey", "K5.Güney", "K3.Boş"]),
            lambda: "gA",
        ][k]()

    def hata(s, t):
        """`t` tipinde hata değeri."""
        r = s.r
        v = s.sec(t)
        if v:
            return v
        if t == "Hata":
            return f"Hata({s.met()})"
        if t == "E1":
            return r.choice(["E1.Bir", f"E1.İki({s.say()})", f"E1.Üç({s.met()}, [{s.say()}])"])
        if t == "E2":
            return f"E2({r.choice(['0', '4', s.say()])}, {s.ar(1)})"
        if t == "E3":
            return r.choice(["E3.Kendi", f"E3.Söz({r.choice(['yok', s.met()])})", f"E3.Bir3({s.hata('E1')})"])
        return r.choice(["E4.Yalın", "E4.Düz"])

    def cagri(s, izin=None):
        """(çağrı, hata tipi)"""
        fs = [f for f in s.fonk if izin is None or f[1] in izin]
        if not fs:
            return None
        ad, h = s.r.choice(fs)
        return f"{ad}({s.say()}, {s.ar(1)})", h

    def blok(s, n, ek=()):
        eski, sonuc = s.g[:], s.sonuc[:]
        s.g += ek
        s.ic += 1
        for _ in range(n):
            s.deyim()
        s.ic -= 1
        s.g, s.sonuc = eski, sonuc

    def ele(s, h, t):
        """Hata değeri üzerinde iş: `h` adlı, `t` tipinde."""
        r = s.r
        for _ in range(r.randint(1, 3)):
            k = r.randrange(6)
            if k == 0:
                s.y(f"yaz({h}.iz())")
            elif k == 1:
                s.y(f"yaz({h}, {h}.mesaj())")
            elif k == 2 and t == "Hata":
                n = s.ad("n")
                s.y(f"değişken {n} = {h}.neden()\n{'    ' * s.ic}yaz({n}?.mesaj(), {n}?.iz())")
            elif k == 3 and t == "Hata":
                x = s.ad("p")
                kol = [f"E1({x}) => yaz({x}, {x}.iz())", f"E2({x}) => yaz({x}.a.ad(), {x}.k)", f"E3.Söz({x}) => yaz({x})", "E3.Kendi => yaz(3)"]
                kol += [f"E3.Bir3({x}) => yaz({x})", "E4.Düz => yaz(4)", f"E1.Üç({x}, d{x}) => yaz({x}, d{x})"]
                s.y(f"eşle {h}")
                r.shuffle(kol)
                for a in kol[: r.randint(1, 5)]:
                    s.y("    " + a)
                s.y("    yoksa => yaz(\"başka\")\nson".replace("\n", "\n" + "    " * s.ic))
            elif k == 4 and t == "E1":
                x = s.ad("p")
                s.y(f"eşle {h}\n{'    ' * s.ic}    Üç(_, {x}) => yaz({x})\n{'    ' * s.ic}    yoksa => yaz({h} == {s.hata('E1')})\n{'    ' * s.ic}son")
            else:
                s.y(f"yaz({h} == {s.hata(t)})")

    def deyim(s):
        r = s.r
        k = r.randrange(17)
        if k == 0:
            a = s.ad("a")
            s.y(f"değişken {a}: A = {s.ar()}")
            s.g.append((a, "A"))
        elif k == 1:
            s.y(f"göster({s.ar()}, {s.say()})")
        elif k == 2:
            v = s.sec("A") or "gA"
            if v[0] == "x" or v == "p":
                s.y(f"yaz(eş({v}, gA))")  # döngü değişkeni ve parametre yazılamaz
            else:
                s.y(r.choice([f"artır(değiştir {v}, {s.say()})", f"yaz({v}.büyüt({s.say()}), {v})", f"{v} = {s.ar()}"]))
        elif k == 3:
            s.y(f"yaz(eş({s.ar()}, {s.ar()}), {s.met()})")
        elif k == 4:
            s.y(f"gL.ekle({s.ar(1)})" if r.random() < 0.7 else "gL = gL.dilim(0, gL.uzunluk() / 2)")
        elif k == 5:
            x = s.ad("x")
            s.y(f"her {x} gL içinde")
            s.blok(1, [(x, "A")])
            s.y("son")
        elif k == 6:
            c = s.cagri()
            if c:
                h, v, t = s.ad("h"), s.ad("v"), c[1]
                if r.random() < 0.5:
                    son = [s.say(), f"{h}.mesaj().uzunluk()", f"{h}.iz().uzunluk()"] + [f"fırlat {h}"] * (2 * (t in s.cik))
                    s.y(f"değişken {v} = {c[0]} yakala {h} => {r.choice(son)}")
                    s.g.append((v, "tam"))
                else:
                    s.y(f"eşle {c[0]}\n{'    ' * s.ic}    Tamam({v}) => yaz({v})\n{'    ' * s.ic}    Hatalı({h}) =>")
                    s.ic += 2
                    s.ele(h, t)
                    if t in s.cik and r.random() < 0.3:
                        s.y(f"fırlat {h}")
                    s.ic -= 2
                    s.y("son")
        elif k in (7, 8):
            c = s.cagri(s.cik)
            if c:
                v = s.ad("v")
                s.y(f"değişken {v} = dene {c[0]}")
                s.g.append((v, "tam"))
        elif k == 9:
            c = s.cagri()
            if c:
                v = s.ad("s")
                s.y(f"değişken {v} = {c[0]}")
                s.y(f"yaz({v})")
                s.sonuc.append((v, c[1]))
        elif k in (10, 11) and s.sonuc:
            v, t = r.choice(s.sonuc)
            if t in s.cik and r.random() < 0.5:
                s.y(f"yaz(dene {v})")
            else:
                h = s.ad("h")
                s.y(f"eşle {v}\n{'    ' * s.ic}    Tamam(x) => yaz(x)\n{'    ' * s.ic}    Hatalı({h}) =>")
                s.ic += 2
                s.ele(h, t)
                s.ic -= 2
                s.y("son")
        elif k == 12 and s.cik:
            s.y(f"eğer {s.say()} > {s.say()} ise")
            s.y(f"    fırlat {s.hata(r.choice(s.cik))}")
            s.y("son")
        elif k == 13:
            t = r.choice(s.HATALAR)
            h = s.ad("e")
            s.y(f"değişken {h} = {s.hata(t)}")
            s.ele(h, t)
            s.g.append((h, t))
        elif k == 14:
            s.y(f"gS.ekle({s.met()})")
        elif k == 15:
            s.y(f"gA = {s.ar()}")
        elif s.ic < 3:
            s.y(f"eğer {s.say()} > {s.say()} ise")
            s.blok(r.randint(1, 3))
            s.y("son")

    def program(s):
        r = s.r
        s.fonk = []
        for i in range(r.randint(2, 7)):
            t = r.choice(s.HATALAR)
            s.cik, s.sonuc, s.donus = s.SARAN[t], [], False
            s.g = [("n", "tam"), ("p", "A")]
            s.y(f"fonksiyon f{i}(n: tam, p: A) -> tam fırlatır {t}")
            s.blok(r.randint(1, 6))
            s.y(f"    fırlat {s.hata(r.choice(s.cik))}" if r.random() < 0.4 else f"    döndür {r.choice(['n', '1', 'p.değer(n)'])}")
            s.y("son")
            s.fonk.append((f"f{i}", t))
        s.g, s.sonuc, s.cik, s.donus = [], [], [], True
        s.y("fonksiyon ana()")
        s.blok(r.randint(5, 14))
        s.y("son")
        s.y("her tur 0..3 içinde\n    ana()\nson\nyaz(gA, gL, gS)")
        s.g, s.sonuc, s.cik, s.donus = [], [], s.SARAN["Hata"], False
        s.satir.append("")
        for _ in range(r.randint(1, 5)):
            s.deyim()
        return HATA_BAS + "\n".join(s.satir) + "\n"


def sinirli(c, bayt=1 << 24, sure=10):
    """Çıktısı ya da süresi büyüyen programı durdurur (listeler katlanarak büyüyebilir): None."""
    with tempfile.TemporaryFile() as hata, subprocess.Popen(c, stdout=subprocess.PIPE, stderr=hata) as p:
        saat = threading.Timer(sure, p.kill)
        saat.start()
        out = p.stdout.read(bayt + 1)
        if len(out) > bayt:
            p.kill()
        kod = p.wait()
        saat.cancel()
        if len(out) > bayt or kod == -9:
            return None
        hata.seek(0)
        return subprocess.CompletedProcess(c, kod, out.decode(), hata.read().decode())


def bir(a):
    tohum, kl = a
    r = random.Random(tohum)
    kod = (Uret, Deger, Hata)[tohum % 3](r).program()
    p, o = f"{kl}/{tohum}.ent", f"{kl}/{tohum}"
    open(p, "w").write(kod)
    kos = lambda c: subprocess.run(c, capture_output=True, text=True, env=ENV, timeout=20)
    d = kos([E, "derle", p, "-o", o])
    if d.returncode:
        # Üretici, çağrının argümanında sınanmış yeri de değiştirebiliyor; dil bunu bilerek reddeder (öneri 039).
        return ("red", None, None) if re.findall(r"hata\[(\w+)\]", d.stderr) == ["T031"] else ("derlenmedi", kod, d.stderr)
    m = sinirli([E, p])
    if m is None:
        return ("büyük (atlandı)", "", "")
    try:
        y = subprocess.run([o], capture_output=True, text=True, timeout=5, errors="replace")
    except subprocess.TimeoutExpired:
        return ("süre aşımı", kod, "yerel program 5 saniyede bitmedi")
    os.unlink(o)
    # Derleme uyarıları yalnız sanal makine koşusunun hata çıktısında vardır.
    bas = re.search(r"^(panik|hata): ", m.stderr, re.M)
    me = m.stderr[bas.start() :] if bas and m.returncode else ""
    if (m.returncode, m.stdout, me) != (y.returncode, y.stdout, y.stderr):
        return ("fark", kod, f"makine {m.returncode}\n{m.stdout[-600:]}{me}\nyerel {y.returncode}\n{y.stdout[-600:]}{y.stderr}")
    return ("panik" if m.returncode else "tamam", None, None)


if __name__ == "__main__":
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    say, ornek = {}, {}
    # Üçüncü sayı verilirse yalnız o tür: 0 akış, 1 değer, 2 arayüz ve hata.
    tohumlar = [t for t in range(tohum * 100002, (tohum + 1) * 100002) if len(sys.argv) < 4 or t % 3 == int(sys.argv[3])][:n]
    with tempfile.TemporaryDirectory() as kl, ThreadPoolExecutor(4) as h:
        for t, kod, bilgi in h.map(bir, [(t, kl) for t in tohumlar]):
            say[t] = say.get(t, 0) + 1
            if kod and (t not in ornek or len(kod) < len(ornek[t][0])):
                ornek[t] = (kod, bilgi)
    print(f"{n} program: {say}")
    for t, (kod, bilgi) in ornek.items():
        print(f"--- {t}\n{kod}\n{bilgi}")
    sys.exit(bool(ornek))
