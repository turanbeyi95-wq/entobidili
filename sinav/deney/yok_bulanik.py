#!/usr/bin/env python3
"""`yok` bilgisinin akışı (öneri 039): denetçi bir yerin `yok` olmadığını ne zaman biliyor?

Rastgele programlar: yerel, parametre, iç içe alan, dizi öğesi, küresel (fonksiyonların yazdığı da), kopyasız değerin kapanışı; koşul, `ve/veya/değil`, döngüler, `dur`, `devam`, `döndür`, `eşle`,
`değiştir`, kapanış, `?? çıkış`. Öneri 039'un metninden ayrıca yazılmış model (Kural sınıfı) hatalı olması gereken satırları söyler; denetçininkiyle
aynı olmalıdır (iki yönlü). Sonra hatalı satırlardaki yerler `(yer ?? 1)` yapılır ve program koşar: sanal makine = yerel = modelin yorumlayıcısı.
Yorumlayıcı, bilindiği söylenen yerde `yok` görürse durur: kuralın kendisi yanlış demektir.

    python3 sinav/deney/yok_bulanik.py [program sayısı] [tohum]     ENTOBI, IS=4, SAKLA=<klasör>
"""
import copy, json, os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
EXE = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))

BAS = """yapı A
    no: tam?
    m: tam
son
yapı K
    ad: tam?
    a: A
    b: A?
    d: dizi<tam?>
    fonksiyon sil(değiştir öz)
        öz.ad = yok
        öz.b = yok
    son
    fonksiyon say(öz) -> tam
        döndür öz.a.m
    son
son
fonksiyon boşalt(değiştir x: tam?)
    x = eğer x == yok ise 4 yoksa yok son
son
fonksiyon artır(değiştir x: tam)
    x += 1
son
fonksiyon kat(değiştir x: tam, n: tam)
    x += n
son
fonksiyon oynat(değiştir k: K) -> tam
    k.ad = eğer k.ad == yok ise 2 yoksa yok son
    k.b = eğer k.b == yok ise A(yok, 3) yoksa yok son
    k.d[1] = yok
    döndür 3
son
fonksiyon boz(değiştir a: A)
    a.no = eğer a.no == yok ise 7 yoksa yok son
son
"""
# Yerler: (yazım parçaları). Parça: ad, ".alan" ya da "[sıra]". Tipler: T = tam?, B = A?, a = A, k = K, d = dizi<tam?>
KOKLER = {"z1": "T", "z2": "T", "p": "T", "k": "k", "b": "B", "d": "d", "g": "k", "e": "k", "w": "T", "wk": "k"}
KOKLER |= {f"tk{i}": "T" for i in range(1, 60)}  # takma adlar: `değiştir tk1 = yer`
ALAN = {"k": {".ad": "T", ".a": "a", ".b": "B", ".d": "d"}, "a": {".no": "T"}, "B": {".no": "T"}, "d": {}}


class Dur(Exception): ...
class Devam(Exception): ...
class Dondur(Exception):
    def __init__(self, v): self.v = v
class Bozuk(Exception): ...


def ayni(a, b):
    """İki parça aynı yeri gösterebilir mi?"""
    if a[0] == "[" and b[0] == "[":
        x, y = a[1:-1], b[1:-1]
        if x.lstrip("-").isdigit() and y.lstrip("-").isdigit():
            return x == y or (x[0] == "-") != (y[0] == "-")
        return True
    return a == b


def kapsar(p, q):
    return len(p) <= len(q) and all(ayni(a, b) for a, b in zip(p, q))


class Kural:
    """Öneri 039, §1. Hâl: bilinen yerlerin kümesi; None: buraya gelinmez."""
    def __init__(self):
        self.hata, self.donguler, self.canli = set(), [], set()
        self.kapanan = False

    def degisti(self, h, p, kalir=False):
        """`kalir`: yazılan `yok` olamaz; aynı öğe olabilecek yerler bilinir kalır, içleri unutulur."""
        return frozenset(q for q in h if not (kapsar(p, q) and not (kalir and len(q) == len(p))) and not (len(p) == 1 and f"[{p[0]}]" in q))

    @staticmethod
    def cagri(h):
        """Kullanıcı fonksiyonu koştu: fonksiyonların yazdığı küreseller unutulur."""
        return frozenset(q for q in h if q[0] not in ("w", "wk"))

    def bil(self, h, p):
        """Kopyasız değer kullanan fonksiyonda böyle küreseller izlenmez."""
        return h if self.kapanan and p[0] in ("w", "wk") else h | {p}

    def yol(self, h, p, n):
        """Yere varan ara `A?`lar bilinmeli."""
        t = KOKLER[p[0]]
        for i in range(1, len(p)):
            if t == "B" and p[:i] not in h:
                self.hata.add(n)
                return False
            t = ALAN[t].get(p[i], "T") if p[i][0] == "." else "T"
        return True

    def ifade(self, h, e, n):
        """(hâl, tip): tip "t" tam, "T" tam?, "yok", "?" hatalı."""
        k = e[0]
        if k == "sayı":
            return h, "t"
        if k == "yok":
            return h, "yok"
        if k == "yer":
            if not self.yol(h, e[1], n):
                return h, "?"
            return h, "t" if e[1] in h else "T"
        if k == "ya":
            return h, "t" if self.yol(h, e[1], n) else "?"
        if k == "oynat":
            return self.cagri(self.degisti(h, e[1])), "t"
        if k == "dokun":
            return self.cagri(h), "t"
        if k == "+":
            h, a = self.ifade(h, e[1], n)
            h, b = self.ifade(h, e[2], n)
            if a == "T" or b == "T":
                self.hata.add(n)
                return h, "?"
            return h, "?" if "?" in (a, b) else "t"
        if k == "kapanış":
            ic = frozenset(q for q in h if q[0] not in ("g", "w", "wk") and not any(x[0] == "[" and x[1].isalpha() for x in q))
            _, a = self.ifade(ic, e[1], n)
            if a == "T":
                self.hata.add(n)
            return self.cagri(h), "t" if a == "t" else "?"
        if k == "çıkış":
            tamam = self.yol(h, e[1], n)
            self.cikis(h, e[2])
            return h, "t" if tamam else "?"
        raise AssertionError(k)

    def cikis(self, h, c):
        if c != "döndür":
            d = self.donguler[-1][c]
            d.append(h)

    def kosul(self, h, c, n):
        """(tutunca, tutmayınca)"""
        k = c[0]
        if self.kapanan:
            h = self.cagri(h)
        if k in ("==", "!="):
            if not self.yol(h, c[1], n):
                return h, h
            var = self.bil(h, c[1])
            return (h, var) if k == "==" else (var, h)
        if k == "değil":
            a, b = self.kosul(h, c[1], n)
            return b, a
        if k == "ve":
            a, b = self.kosul(h, c[1], n)
            c1, d = self.kosul(a, c[2], n)
            return c1, self.ortak(b, d)
        if k == "veya":
            a, b = self.kosul(h, c[1], n)
            c1, d = self.kosul(b, c[2], n)
            return self.ortak(a, c1), d
        if k == ">":
            h, a = self.ifade(h, c[1], n)
            if a == "T":
                self.hata.add(n)
            return h, h
        raise AssertionError(k)

    @staticmethod
    def ortak(*hs):
        hs = [h for h in hs if h is not None]
        return None if not hs else frozenset.intersection(*hs)

    def blok(self, h, b):
        for s in b:
            h = self.deyim(h, s)
        return h

    def deyim(self, h, s):
        if h is None:
            return None
        k, n = s["k"], s["n"]
        self.canli.add(n)
        if self.kapanan:
            h = self.cagri(h)
        if k == "ata":
            p, op = s["p"], s["op"]
            tamam = self.yol(h, p, n)
            var = p in h
            h2, t = self.ifade(h, s["e"], n)
            # Sağ yan, yazılacak yerin yolunu bozmuş olabilir.
            if tamam and not all(p[:i] in h2 for i in range(1, len(p)) if p[:i] in h and self.tip(p[:i]) == "B"):
                self.hata.add(n)
            if op == "+=":
                if t == "T" or not var:
                    self.hata.add(n)
                if t == "yok" :
                    self.hata.add(n)
                t = "t" if var else "T"
            h2 = self.degisti(h2, p, t in ("t", "A"))
            return self.bil(h2, p) if t in ("t", "A") and tamam else h2
        if k == "yapı":
            # Bütün bir yapı yazılır.
            p = s["p"]
            tamam = self.yol(h, p, n)
            if s["v"] == "yeniK(c)":
                h = self.cagri(h)
            h = self.degisti(h, p, s["v"] != "yok")
            return self.bil(h, p) if self.tip(p) == "B" and s["v"] != "yok" and tamam else h
        if k == "topla":
            h, t = self.ifade(h, s["e"], n)
            if t in ("T", "yok"):
                self.hata.add(n)
            return h
        if k == "boşalt":
            return self.cagri(self.degisti(h, s["p"])) if self.yol(h, s["p"], n) else self.cagri(h)
        if k == "artır":
            if not self.yol(h, s["p"], n):
                return self.cagri(h)
            if s["p"] not in h:
                self.hata.add(n)
            return self.cagri(self.degisti(h, s["p"], s["p"] in h))
        if k == "kat":
            # Yer önce, öteki argüman sonra hesaplanır; yer çağrıya dek bilinir kalmalı.
            p = s["p"]
            tamam = self.yol(h, p, n)
            if p not in h:
                self.hata.add(n)
            h2, t = self.ifade(h, s["e"], n)
            if t in ("T", "yok"):
                self.hata.add(n)
            if tamam and any(q in h and q not in h2 for q in (p[:i] for i in range(1, len(p) + 1))):
                self.hata.add(n)
            return self.cagri(self.degisti(h2, p, True))
        if k == "takma":
            # Ad, bağlandığı yerin kendisidir (`takmasız` yerine koydu); sıra o anki değeriyle sabitlenir.
            if not self.yol(h, s["p"], n):
                return h
            ic = h | {s["y"]} if s["p"] in h else h
            return self.ortak(self.blok(ic, s["b"]), h)
        if k == "boz":
            if not self.yol(h, s["p"], n):
                return self.cagri(h)
            if self.tip(s["p"]) == "B" and s["p"] not in h:
                self.hata.add(n)
            return self.cagri(self.degisti(h, s["p"], s["p"] in h))
        if k in ("sil", "ekle"):
            h = self.degisti(h, s["p"])
            return self.cagri(h) if k == "sil" else h
        if k == "kopyasız":
            self.kapanan = True
            return self.cagri(h)
        if k == "sıra":
            return self.degisti(h, (s["i"],))
        if k == "çık":
            if s["c"] == "döndür":
                return None
            self.cikis(h, s["c"])
            return None
        if k == "eğer":
            uclar, h0 = [], h
            for c, b in s["kollar"]:
                evet, h0 = self.kosul(h0, c, s["satır"][id(b)])
                uclar.append(self.blok(evet, b))
            uclar.append(self.blok(h0, s["yoksa"]) if s["yoksa"] is not None else h0)
            return self.ortak(*uclar)
        if k == "eşle":
            uclar = [self.blok(h, b) for b in s["kollar"]] + ([self.blok(h, s["yoksa"])] if s["yoksa"] is not None else [h])
            return self.ortak(*uclar)
        if k in ("iken", "döngü", "her"):
            bas = h
            while True:
                kayit = set(self.hata)
                # Koşuldaki `dur`, `devam` dıştaki döngünündür.
                evet, hayir = self.kosul(bas, s["c"], n) if k == "iken" else (None, None)
                self.donguler.append({"dur": [], "devam": []})
                if k == "iken":
                    son = self.blok(evet, s["b"])
                    ardi = [hayir]
                else:
                    son = self.blok(bas, s["b"])
                    ardi = [bas] if k == "her" else []
                d = self.donguler.pop()
                yeni = self.ortak(bas, son, *d["devam"])
                if yeni == bas:
                    # Hiç çıkılmayan döngünün ardına gelinmez.
                    return self.ortak(*ardi, *d["dur"])
                bas, self.hata = yeni, kayit
        raise AssertionError(k)

    @staticmethod
    def tip(p):
        t = KOKLER[p[0]]
        for x in p[1:]:
            t = ALAN[t].get(x, "T") if x[0] == "." else "T"
        return t


class Uret:
    def __init__(self, r):
        self.r, self.derin, self.say = r, 0, 0
        kok = r.sample(["z1", "z2", "p", "k", "b", "d", "g", "e", "w", "wk"], r.randint(2, 4))
        self.kapanan = r.random() < 0.15
        self.yerler = [y for y in self.hepsi() if y[0] in kok]
        self.yerler = r.sample(self.yerler, min(len(self.yerler), r.randint(3, 6)))
        self.yaz = [y for y in self.yerler if y[0] not in ("p", "g")] or [("z1",)]

    def hepsi(self):
        s = [f"[{x}]" for x in ("0", "1", "-1", "i", "j")]
        out = [("z1",), ("z2",), ("w",), ("p",), ("b",), ("b", ".no")] + [("d", x) for x in s]
        for k in ("k", "g", "e", "wk"):
            out += [(k, ".ad"), (k, ".a", ".no"), (k, ".b"), (k, ".b", ".no")] + [(k, ".d", x) for x in s]
        return out

    def tam_yer(self, yaz=False):
        ys = [y for y in (self.yaz if yaz else self.yerler) if Kural.tip(y) == "T"] or [("z1",)]
        return self.r.choice(ys)

    def ifade(self, der=0):
        r, z = self.r, self.r.random()
        if z < 0.42:
            return ("yer", self.tam_yer())
        if z < 0.52:
            return ("sayı", r.randint(0, 9))
        if z < 0.60:
            return ("ya", self.tam_yer())
        if z < 0.67 and "k" in {y[0] for y in self.yaz}:
            return ("oynat", ("k",))
        if z < 0.70 and {"w", "wk"} & {y[0] for y in self.yerler}:
            return ("dokun",)
        if z < 0.73:
            y = self.tam_yer()
            return ("kapanış", ("yer", y)) if y[0][:2] != "tk" else ("yer", y)
        if z < 0.80:
            return ("çıkış", self.tam_yer(), r.choice(["döndür", "dur", "devam"] if self.derin else ["döndür"]))
        if der < 2:
            return ("+", self.ifade(der + 1), self.ifade(der + 1))
        return ("sayı", 1)

    def kosul(self, der=0):
        r, z = self.r, self.r.random()
        if z < 0.62 or der > 1:
            return (r.choice(["==", "!="]), r.choice(self.yerler))
        if z < 0.70:
            return ("değil", self.kosul(der + 1))
        if z < 0.90:
            return (r.choice(["ve", "veya"]), self.kosul(der + 1), self.kosul(der + 1))
        return (">", self.ifade(1))

    def deyim(self, der):
        r, z = self.r, self.r.random()
        if z < 0.26:
            return [dict(k="topla", e=self.ifade())]
        if z < 0.44:
            e = ("yok",) if r.random() < 0.3 else self.ifade()
            return [dict(k="ata", p=self.tam_yer(True), op="+=" if e[0] != "yok" and r.random() < 0.3 else "=", e=e)]
        if z < 0.50:
            ys = [p for y in self.yaz for p in [y[:i] for i in range(1, len(y) + 1)] if Kural.tip(p) in "Bak"]
            if ys:
                p = r.choice(ys)
                v = r.choice(["yok", "A(yok, 1)", "A(5, 2)"] if Kural.tip(p) == "B" else ["A(yok, 1)", "A(5, 2)"]) if Kural.tip(p) != "k" else "yeniK(c)"
                return [dict(k="yapı", p=p, v=v)]
        if z < 0.58:
            return [dict(k=r.choice(["boşalt", "artır"]), p=self.tam_yer(True))]
        if z < 0.60:
            return [dict(k="kat", p=self.tam_yer(True), e=self.ifade())]
        if z < 0.62:
            ys = [p for y in self.yaz for p in [y[:i] for i in range(1, len(y) + 1)] if Kural.tip(p) in "Ba"]
            if ys:
                return [dict(k="boz", p=r.choice(ys))]
        if z < 0.65:
            ks = [y[:1] for y in self.yaz if KOKLER[y[0]] == "k"]
            ds = [y[:-1] for y in self.yaz if y[-1][0] == "["]
            if ks and r.random() < 0.5:
                return [dict(k="sil", p=r.choice(ks))]
            if ds:
                return [dict(k="ekle", p=r.choice(ds))]
        if z < 0.67 and self.kapanan:
            self.say += 1
            return [dict(k="kopyasız", ad=f"r{self.say}")]
        if z < 0.69:
            return [dict(k="sıra", i=r.choice("ij"))]
        if der > 3:
            return [dict(k="topla", e=("sayı", 1))]
        if z < 0.88:
            kol = [(self.kosul(), self.blok(der + 1, r.randint(1, 3), True)) for _ in range(1 if r.random() < 0.75 else 2)]
            return [dict(k="eğer", kollar=kol, yoksa=self.blok(der + 1, r.randint(1, 3), True) if r.random() < 0.45 else None)]
        if z < 0.90 and len(self.yerler) > 2:
            ys = [y for y in self.yaz if Kural.tip(y) == "T" and y[0][:2] != "tk" and y[0] not in ("w", "wk")]
            if ys:
                y, eski = r.choice(ys), (self.yerler, self.yaz)
                self.say += 1
                ad = (f"tk{min(self.say, 59)}",)
                # Bağlıyken yerin köküne başka yoldan dokunulmaz.
                self.yerler, self.yaz = ([q for q in x if q[0] != y[0]] + [ad, ad] for x in eski)
                b = self.blok(der + 1, r.randint(1, 4), True)
                self.yerler, self.yaz = eski
                return [dict(k="takma", ad=ad, p=y, b=b)]
        if z < 0.91:
            return [dict(k="eşle", kollar=[self.blok(der + 1, r.randint(1, 2), True) for _ in range(2)],
                         yoksa=self.blok(der + 1, r.randint(1, 2), True) if r.random() < 0.6 else None)]
        self.say += 1
        ad = f"n{self.say}"
        tur = r.choice(["iken", "döngü", "her"])
        c = self.kosul() if tur == "iken" else None
        self.derin += 1
        b = self.blok(der + 1, r.randint(1, 4), True)
        self.derin -= 1
        if tur == "her":
            return [dict(k="her", ad=ad, b=b)]
        # Sayaç: döngü en çok üç tur döner; sınırda fonksiyondan ya da döngüden çıkılır.
        return [dict(k="sayaç", ad=ad), dict(k=tur, c=c, ad=ad, sinir=r.choice(["döndür", "döndür", "dur"]), b=b)]

    def blok(self, der, n, cikar=False):
        b = [s for _ in range(n) for s in self.deyim(der)]
        if cikar and self.r.random() < 0.28:
            b.append(dict(k="çık", c=self.r.choice(["döndür", "dur", "devam"] if self.derin else ["döndür"])))
        return b


class Yazici:
    """Ağacı metne çevirir, her deyimin satırını yazar."""
    def __init__(self, bas):
        self.s = bas.split("\n")[:-1]

    def ek(self, der, t):
        self.s.append("    " * der + t)
        return len(self.s)

    def yer(self, p):
        return "".join(p)

    def ifade(self, e):
        k = e[0]
        if k == "sayı": return str(e[1])
        if k == "yok": return "yok"
        if k == "yer": return self.yer(e[1])
        if k == "ya": return f"({self.yer(e[1])} ?? 1)"
        if k == "oynat": return f"oynat(değiştir {self.yer(e[1])})"
        if k == "dokun": return "dokun()"
        if k == "+": return f"{self.ifade(e[1])} + {self.ifade(e[2])}"
        if k == "kapanış": return f"[1].dönüştür((q) => q + {self.ifade(e[1])})[0]"
        if k == "çıkış": return f"({self.yer(e[1])} ?? {e[2]}{' t' if e[2] == 'döndür' else ''})"

    def kosul(self, c):
        k = c[0]
        if k in ("==", "!="): return f"{self.yer(c[1])} {k} yok"
        if k == "değil": return f"değil ({self.kosul(c[1])})"
        if k in ("ve", "veya"): return f"({self.kosul(c[1])}) {k} ({self.kosul(c[2])})"
        return f"{self.ifade(c[1])} > 3"

    def blok(self, b, der):
        for s in b:
            self.deyim(s, der)

    def deyim(self, s, der):
        k = s["k"]
        if k == "ata": s["n"] = self.ek(der, f"{self.yer(s['p'])} {s['op']} {self.ifade(s['e'])}")
        elif k == "yapı": s["n"] = self.ek(der, f"{self.yer(s['p'])} = {s['v']}")
        elif k == "topla": s["n"] = self.ek(der, f"t = (t + {self.ifade(s['e'])}) % 1000")
        elif k in ("boşalt", "artır", "boz"): s["n"] = self.ek(der, f"{k}(değiştir {self.yer(s['p'])})")
        elif k == "kat": s["n"] = self.ek(der, f"kat(değiştir {self.yer(s['p'])}, {self.ifade(s['e'])})")
        elif k == "sil": s["n"] = self.ek(der, f"{self.yer(s['p'])}.sil()")
        elif k == "kopyasız": s["n"] = self.ek(der, f"değişken {s['ad']} = C(1)")
        elif k == "ekle": s["n"] = self.ek(der, f"{self.yer(s['p'])}.ekle(yok)")
        elif k == "sıra": s["n"] = self.ek(der, f"{s['i']} = ({s['i']} + 1) % 4")
        elif k == "çık": s["n"] = self.ek(der, s["c"] + (" t" if s["c"] == "döndür" else ""))
        elif k == "sayaç": s["n"] = self.ek(der, f"değişken {s['ad']} = 0")
        elif k == "eğer":
            s["satır"] = {}
            for i, (c, b) in enumerate(s["kollar"]):
                s["satır"][id(b)] = self.ek(der, ("yoksa " if i else "") + f"eğer {self.kosul(c)} ise")
                self.blok(b, der + 1)
            s["n"] = s["satır"][id(s["kollar"][0][1])]
            if s["yoksa"] is not None:
                self.ek(der, "yoksa")
                self.blok(s["yoksa"], der + 1)
            self.ek(der, "son")
        elif k == "takma":
            self.ek(der, "eğer t >= 0 ise")
            s["n"] = self.ek(der + 1, f"değiştir {s['ad'][0]} = {self.yer(s['p'])}")
            self.blok(s["b"], der + 1)
            self.ek(der, "son")
        elif k == "eşle":
            s["n"] = self.ek(der, "eşle t % 3")
            for i, b in enumerate(s["kollar"]):
                self.ek(der + 1, f"{i} =>")
                self.blok(b, der + 2)
            if s["yoksa"] is not None:
                self.ek(der + 1, "yoksa =>")
                self.blok(s["yoksa"], der + 2)
            self.ek(der, "son")
        else:
            bas = {"iken": lambda: f"döngü {self.kosul(s['c'])} iken", "döngü": lambda: "döngü" + " doğru iken" * (len(s["b"]) % 2), "her": lambda: f"her {s['ad']} 0..{2} içinde"}[k]()
            s["n"] = self.ek(der, bas)
            if k != "her":
                self.ek(der + 1, f"{s['ad']} += 1")
                self.ek(der + 1, f"eğer {s['ad']} > 3 ise {s['sinir']}{' t' if s['sinir'] == 'döndür' else ''} son")
            self.blok(s["b"], der + 1)
            self.ek(der, "son")


class Kos:
    """Yorumlayıcı: değerler Python'da, yapılar kopyalanır."""
    def __init__(self, env): self.v, self.takma = env, {}

    def kap(self, p):
        x = self.v
        for q in p[:-1]:
            x = x[self.sira(q)]
            if x is None: raise Bozuk(p)
        return x, self.sira(p[-1])

    def sira(self, q):
        if q[0] == "[":
            return self.v[q[1:-1]] if q[1:-1].isalpha() else int(q[1:-1])
        return q[1:] if q[0] == "." else q

    def al(self, p):
        p = self.takma.get(p, p)
        x, k = self.kap(p)
        return x[k]

    def koy(self, p, v):
        p = self.takma.get(p, p)
        x, k = self.kap(p)
        x[k] = copy.deepcopy(v)

    def dolu(self, v, p):
        if v is None: raise Bozuk(p)
        return v

    def ifade(self, e):
        k = e[0]
        if k == "sayı": return e[1]
        if k == "yok": return None
        if k == "yer": return self.al(e[1])
        if k == "ya":
            v = self.al(e[1])
            return 1 if v is None else v
        if k == "oynat":
            x = self.al(e[1])
            x["ad"] = 2 if x["ad"] is None else None
            x["b"] = dict(no=None, m=3) if x["b"] is None else None
            x["d"][1] = None
            return 3
        if k == "dokun":
            v, wk = self.v, self.v["wk"]
            v["w"] = 3 if v["w"] is None else None
            wk["b"] = dict(no=None, m=3) if wk["b"] is None else None
            wk["ad"] = None
            return 2
        if k == "+":
            a = self.dolu(self.ifade(e[1]), e)
            return a + self.dolu(self.ifade(e[2]), e)
        if k == "kapanış": return 1 + self.dolu(self.ifade(e[1]), e)
        if k == "çıkış":
            v = self.al(e[1])
            if v is None: self.cik(e[2])
            return v

    def cik(self, c):
        raise Dondur(self.v["t"]) if c == "döndür" else Dur() if c == "dur" else Devam()

    def kosul(self, c):
        k = c[0]
        if k == "==": return self.al(c[1]) is None
        if k == "!=": return self.al(c[1]) is not None
        if k == "değil": return not self.kosul(c[1])
        if k == "ve": return self.kosul(c[1]) and self.kosul(c[2])
        if k == "veya": return self.kosul(c[1]) or self.kosul(c[2])
        return self.dolu(self.ifade(c[1]), c) > 3

    def blok(self, b):
        acik = 0
        try:
            for s in b:
                acik += s["k"] == "kopyasız"
                self.deyim(s)
        finally:
            for _ in range(acik):
                self.v["w"] = 3 if self.v["w"] is None else None
                self.v["wk"]["b"] = None

    def deyim(self, s):
        k, v = s["k"], self.v
        if k == "ata":
            if s["op"] == "+=":
                a = self.dolu(self.al(s["p"]), s)
                self.koy(s["p"], a + self.dolu(self.ifade(s["e"]), s))
            else:
                self.koy(s["p"], self.ifade(s["e"]))
        elif k == "yapı":
            self.koy(s["p"], {"yok": None, "A(yok, 1)": dict(no=None, m=1), "A(5, 2)": dict(no=5, m=2), "yeniK(c)": yeni_k(v["c"])}[s["v"]])
        elif k == "topla": v["t"] = (v["t"] + self.dolu(self.ifade(s["e"]), s)) % 1000
        elif k == "boşalt": self.koy(s["p"], 4 if self.al(s["p"]) is None else None)
        elif k == "artır": self.koy(s["p"], self.dolu(self.al(s["p"]), s) + 1)
        elif k == "kat":
            n = self.dolu(self.ifade(s["e"]), s)
            self.koy(s["p"], self.dolu(self.al(s["p"]), s) + n)
        elif k == "boz":
            a = self.dolu(self.al(s["p"]), s)
            a["no"] = 7 if a["no"] is None else None
        elif k == "sil":
            x = self.al(s["p"])
            x["ad"] = x["b"] = None
        elif k == "kopyasız": pass
        elif k == "ekle": self.al(s["p"]).append(None)
        elif k == "sıra": v[s["i"]] = (v[s["i"]] + 1) % 4
        elif k == "sayaç": v[s["ad"]] = 0
        elif k == "çık": self.cik(s["c"])
        elif k == "eğer":
            for c, b in s["kollar"]:
                if self.kosul(c): return self.blok(b)
            if s["yoksa"] is not None: self.blok(s["yoksa"])
        elif k == "takma":
            self.takma[s["ad"]] = tuple(f"[{v[q[1:-1]]}]" if q[0] == "[" and q[1:-1].isalpha() else q for q in s["p"])
            self.blok(s["b"])
        elif k == "eşle":
            i = v["t"] % 3
            if i < len(s["kollar"]): self.blok(s["kollar"][i])
            elif s["yoksa"] is not None: self.blok(s["yoksa"])
        else:
            tur = 0
            while (tur < 2) if k == "her" else k == "döngü" or self.kosul(s["c"]):
                tur += 1
                try:
                    if k != "her":
                        v[s["ad"]] += 1
                        if v[s["ad"]] > 3: self.cik(s["sinir"])
                    self.blok(s["b"])
                except Dur: break
                except Devam: pass


def yeni_k(c): return dict(ad=None if c else 8, a=dict(no=6, m=1), b=dict(no=1, m=2) if c else None, d=[1, None, 3, 4])


def goster(v):
    if v is None: return "yok"
    if isinstance(v, list): return "[" + ", ".join(goster(x) for x in v) + "]"
    if isinstance(v, dict):
        ad = "K" if "ad" in v else "A"
        return ad + "(" + ", ".join(f"{k}: {goster(x)}" for k, x in v.items()) + ")"
    return str(v)


GOVDE = [("z1", ("yer", ("p",))), ("z2", ("sayı", 5))]
PAYLASILAN = """değişken w: tam? = 6
değişken wk = yeniK(doğru)
fonksiyon dokun() -> tam
    w = eğer w == yok ise 3 yoksa yok son
    wk.b = eğer wk.b == yok ise A(yok, 3) yoksa yok son
    wk.ad = yok
    döndür 2
son
kopyasız yapı C
    n: tam
    fonksiyon kapanırken(değiştir öz)
        w = eğer w == yok ise 3 yoksa yok son
        wk.b = yok
    son
son
"""
YENI = "fonksiyon yeniK(c: mantık) -> K\n    döndür K(eğer c ise yok yoksa 8 son, A(6, 1), eğer c ise A(1, 2) yoksa yok son, [1, yok, 3, 4])\nson\n"


def kur(agac):
    """Program metni; deyimlere satır yazar."""
    y = Yazici(BAS + YENI + PAYLASILAN + "değişken g = yeniK(yanlış)\nfonksiyon f(p: tam?, değiştir k: K, değiştir d: dizi<tam?>, i0: tam, c: mantık) -> tam\n")
    for t in ("değişken z1: tam? = p", "değişken z2: tam? = 5", "değişken b: A? = yok", "değişken e = yeniK(c)", "değişken i = i0", "değişken j = 1", "değişken t = 1"):
        y.ek(1, t)
    # Döngünün sınır satırı da bir çıkıştır: ağaca eklenir ki kural görsün.
    y.blok(agac, 1)
    y.ek(1, "döndür t + (z1 ?? 0) + (z2 ?? 0) + (b?.no ?? 0) + (e.ad ?? 0)")
    y.ek(0, "son")
    y.ek(0, "değişken k = yeniK(doğru)")
    y.ek(0, "değişken d: dizi<tam?> = [2, yok, 9, yok]")
    for a in ARG:
        y.ek(0, f"yaz(f({goster(a[0])}, değiştir k, değiştir d, {a[1]}, {'doğru' if a[2] else 'yanlış'}), k, d, w, wk)")
    return "\n".join(y.s) + "\n"


ARG = [(3, 0, True), (None, 1, False), (7, 3, False), (None, 2, True)]


def takmasiz(x, ad, y):
    """Takma ad geçen her yere bağlandığı yer konur."""
    if x == ad:
        return y
    if isinstance(x, tuple):
        return tuple(takmasiz(q, ad, y) for q in x)
    if isinstance(x, list):
        return [takmasiz(q, ad, y) for q in x]
    if isinstance(x, dict) and "k" in x:
        yeni = {k: takmasiz(q, ad, y) if k not in ("satır", "ad") else q for k, q in x.items()}
        if x["k"] == "eğer":
            yeni["satır"] = {id(b): x["satır"][id(a)] for (_, a), (_, b) in zip(x["kollar"], yeni["kollar"])}
        return yeni
    return x


def sinirla(b):
    """Kural için: sayaç denetimindeki `dur`, gövdenin başında bir koldur."""
    out = []
    for s in b:
        s = dict(s)
        if s["k"] in ("iken", "döngü", "her"):
            g = sinirla(s["b"])
            if s["k"] != "her":
                ic = [dict(k="çık", c=s["sinir"], n=0)]
                g = [dict(k="eğer", kollar=[(("sayaç",), ic)], yoksa=None, n=0, satır={id(ic): 0})] + g
            s["b"] = g
        elif s["k"] in ("eğer", "eşle"):
            if s["k"] == "eğer":
                yeni = [(c, sinirla(x)) for c, x in s["kollar"]]
                s["satır"] = {id(y[1]): s["satır"][id(x[1])] for x, y in zip(s["kollar"], yeni)}
                s["kollar"] = yeni
            else:
                s["kollar"] = [sinirla(x) for x in s["kollar"]]
            if s["yoksa"] is not None:
                s["yoksa"] = sinirla(s["yoksa"])
        elif s["k"] == "takma":
            s["y"] = tuple(f"[@{s['ad'][0]}]" if q[0] == "[" and q[1:-1].isalpha() else q for q in s["p"])
            s["b"] = takmasiz(sinirla(s["b"]), s["ad"], s["y"])
        elif s["k"] == "sayaç":
            continue
        out.append(s)
    return out


class Kural2(Kural):
    def kosul(self, h, c, n):
        return (h, h) if c[0] == "sayaç" else super().kosul(h, c, n)


def beklenen_hata(agac):
    k = Kural2()
    k.blok(frozenset({("z2",)}), sinirla(agac))
    return k.hata, k.canli


def buda(b, canli):
    """Ulaşılmayan deyimler silinir: orada neyin bilindiğinin doğru yanıtı yoktur."""
    out = []
    for s in b:
        if s["k"] != "sayaç" and s["n"] not in canli:
            continue
        s = dict(s)
        if s["k"] == "eğer":
            s["kollar"] = [(c, buda(x, canli)) for c, x in s["kollar"]]
        elif s["k"] == "eşle":
            s["kollar"] = [buda(x, canli) for x in s["kollar"]]
        elif s["k"] in ("iken", "döngü", "her", "takma"):
            s["b"] = buda(s["b"], canli)
        if s.get("yoksa") is not None:
            s["yoksa"] = buda(s["yoksa"], canli)
        out.append(s)
    return out


def onar(agac, satirlar):
    """Hatalı satırdaki `yok` olabilen yerler `(yer ?? 1)` olur; onarılamayan deyim silinir."""
    def ifade(e):
        if e[0] in ("yer", "çıkış", "kapanış", "ya") : return ("sayı", 2)
        if e[0] == "+": return ("+", ifade(e[1]), ifade(e[2]))
        return e
    def blok(b):
        out = []
        for s in b:
            s = dict(s)
            if s["k"] == "eğer":
                s["kollar"] = [(("!=", ("p",)) if s["satır"][id(x)] in satirlar else c, blok(x)) for c, x in s["kollar"]]
                s["yoksa"] = None if s["yoksa"] is None else blok(s["yoksa"])
            elif s["k"] == "eşle":
                s["kollar"] = [blok(x) for x in s["kollar"]]
                s["yoksa"] = None if s["yoksa"] is None else blok(s["yoksa"])
            elif s["k"] == "takma" and s["n"] not in satirlar:
                s["b"] = blok(s["b"])
            elif s["k"] in ("iken", "döngü", "her"):
                s["b"] = blok(s["b"])
                if s["n"] in satirlar: s["c"] = ("==", ("p",))
            elif s["n"] in satirlar:
                if s["k"] == "topla": s["e"] = ifade(s["e"])
                elif s["k"] == "ata" and len(s["p"]) == 1 and s["op"] == "=": s["e"] = ifade(s["e"])
                else: s = dict(k="topla", e=("sayı", 1))
            out.append(s)
        return out
    return blok(agac)


def dene(tohum):
    r = random.Random(tohum)
    u = Uret(r)
    agac = u.blok(0, r.randint(3, 9))
    with tempfile.TemporaryDirectory(dir=os.environ.get("GECICI")) as t:
        f = Path(t) / "a.ent"
        ilk = None
        for _ in range(60):
            kur(agac)
            agac = buda(agac, beklenen_hata(agac)[1])
            kod = kur(agac)
            hata = beklenen_hata(agac)[0]
            f.write_text(kod, encoding="utf-8")
            d = subprocess.run([EXE, "denetle", "--json", str(f)], capture_output=True, text=True, timeout=60)
            bulunan = {}
            for l in d.stdout.splitlines():
                try: x = json.loads(l)
                except ValueError: continue
                if x.get("kod", "U")[0] != "U": bulunan.setdefault(x["satir"], x["kod"] + " " + x["mesaj"])
            # Hatalı satırdan sonra ikisi ayrı toparlanabilir: önce ortak hatalar onarılır, ortak hata kalmayınca fark gerçektir.
            ortak = set(bulunan) & hata
            if set(bulunan) != hata and not ortak:
                n = min(set(bulunan) ^ hata)
                return tohum, "FARK", f"satır {n}: {kod.split(chr(10))[n - 1].strip()}\n  denetçi: {bulunan.get(n, 'kabul')}\n  model: {'hata' if n in hata else 'kabul'}", kod, len(hata)
            ilk = len(hata) if ilk is None else ilk
            if not hata: break
            agac = onar(agac, ortak)
        else:
            return tohum, "onarılamadı", "", kod, 0
        cikti, k, dz, w, wk = [], yeni_k(True), [2, None, 9, None], 6, yeni_k(True)
        for p, i0, c in ARG:
            v = dict(p=p, k=k, d=dz, c=c, z1=p, z2=5, b=None, e=yeni_k(c), i=i0, j=1, t=1, g=yeni_k(False), w=w, wk=wk)
            try:
                Kos(v).blok(agac)
                s = v["t"] + (v["z1"] or 0) + (v["z2"] or 0) + ((v["b"] or {}).get("no") or 0) + (v["e"]["ad"] or 0)
            except Dondur as x:
                s = x.v
            except Bozuk as x:
                return tohum, "KURAL YANLIŞ", str(x), kod, ilk
            k, dz, w, wk = v["k"], v["d"], v["w"], v["wk"]
            cikti.append(f"{s} {goster(k)} {goster(dz)} {goster(w)} {goster(wk)}")
        ortam = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}
        d = subprocess.run([EXE, "derle", str(f), "-o", t + "/a"], capture_output=True, text=True, timeout=60, env=ortam)
        if d.returncode:
            return tohum, "FARK", "yerelde derlenmedi: " + d.stderr[-600:], kod, ilk
        for ad, komut in (("sanal makine", [EXE, str(f)]), ("yerel", [t + "/a"])):
            x = subprocess.run(komut, capture_output=True, text=True, timeout=60)
            if x.returncode or x.stdout.split("\n")[:-1] != cikti:
                return tohum, "FARK", f"{ad} (çıkış {x.returncode}):\n{x.stdout[:900]}\nmodel:\n" + "\n".join(cikti)[:900] + "\n" + x.stderr[-500:], kod, ilk
    return tohum, "aynı", "", kod, ilk


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 500
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    say, hatali, bulgu = {}, 0, []
    with ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        for k, durum, ayrinti, kod, s in h.map(dene, (tohum * 1_000_003 + i for i in range(n))):
            say[durum] = say.get(durum, 0) + 1
            hatali += s
            if durum != "aynı":
                bulgu.append((k, durum, ayrinti, kod))
    if os.environ.get("SAKLA"):
        for k, _, _, kod in bulgu:
            Path(os.environ["SAKLA"], f"{k}.ent").write_text(kod, encoding="utf-8")
    for k, durum, ayrinti, _ in bulgu[:4]:
        print(f"--- {k}: {durum}\n{ayrinti}")
    print(f"{n} program: {say}, reddedilen satır {hatali}")
    return 1 if set(say) - {"aynı"} else 0


if __name__ == "__main__":
    sys.exit(main())
