#!/usr/bin/env python3
"""Kopyasız tipler (öneri 006): rastgele fonksiyonlar ↔ Python modeli, sanal makinede ve yerelde.

Kullanım: sahiplik_bulanik.py [fonksiyon sayısı=4000] [tohum=1]   (IS=4: paralel iş)

Her fonksiyon kaynak açar, taşır, yeniden atar, yarıda çıkar. Model kuralı (öneri 3.2-3.5) ağaçtan kendisi hesaplar:
1. Ret: modelin reddettiği fonksiyonda denetçi T127/T128 verir, kabul ettiğinde hiçbir hata vermez.
2. İz: açılış ve kapanışların sırası, sonuç; sanal makine = yerel = model.
3. Modelden bağımsız: her açılan kaynak çıktıda tam bir kez kapanır.
"""
import os
import random
import re
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

KOK = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ENTOBI = os.environ.get("ENTOBI", os.path.join(KOK, "target/release/entobi"))
GRUP, GIRDI = 40, 8

BAS = '''çeşit Arıza uygula HataTürü
    Bozuk(no: tam)
    fonksiyon mesaj(öz) -> metin
        döndür "bozuk"
    son
son
kopyasız yapı K
    no: tam
    kaç: tam = 0
    fonksiyon say(değiştir öz)
        öz.kaç += 1
    son
    fonksiyon bitir(taşı öz)
        yaz("b{öz.no}")
    son
    fonksiyon katla(taşı öz) -> K
        öz.say()
        döndür öz
    son
    fonksiyon kapanırken(değiştir öz)
        yaz("k{öz.no}:{öz.kaç}")
    son
son
kopyasız yapı İ
    a: K
    b: K
    fonksiyon kapanırken(değiştir öz)
        yaz("i{öz.a.no},{öz.b.no}")
        öz.a.say()
    son
son
fonksiyon aç(no: tam) -> K
    yaz("a{no}")
    döndür K(no)
son
fonksiyon belki(no: tam, b: mantık) -> K fırlatır Arıza
    eğer b ise
        fırlat Bozuk(no)
    son
    döndür aç(no)
son
fonksiyon sayı(no: tam, b: mantık) -> tam fırlatır Arıza
    eğer b ise
        fırlat Bozuk(no)
    son
    döndür no
son
fonksiyon bak(k: K) -> tam
    döndür k.no * 10 + k.kaç
son
fonksiyon tüket(taşı k: K, n: tam) -> tam
    yaz("t{k.no},{n}")
    döndür n
son
fonksiyon ikili(k: K, taşı m: K) -> tam
    yaz("ç{k.no},{m.no}")
    döndür k.no
son
fonksiyon yenile(değiştir k: K, n: tam)
    k = aç(n)
son
fonksiyon tazele(değiştir k: K, n: tam) -> tam
    k = aç(n)
    döndür n
son
fonksiyon karıştır(değiştir k: K, m: K) -> tam
    k.kaç += m.no
    döndür k.kaç
son
çeşit Renk
    Ak
    Al
    Mor
son
fonksiyon renk(n: tam) -> Renk
    döndür [Renk.Ak, Renk.Al, Renk.Mor, Renk.Ak][n % 4]
son
fonksiyon ilet(taşı k: K) -> K
    k.say()
    döndür k
son
fonksiyon bit(n: tam, i: tam) -> mantık
    döndür [n % 2 == 1, n % 4 >= 2, n % 8 >= 4][i]
son
'''

# ------------------------------------------------------------------ üretim
# Deyim: ("let", v, tip, ifade) ("set", v, ifade) ("alan", v, 'a'|'b', ifade) ("say", yer) ("yaz", sayı) ("bitir", v)
#        ("eşle", çeşit mi, [(değerler, blok)...], blok|None) ("yenile", yer, sayı) ("if", [(koşul, blok)...], blok|None) ("her", blok) ("dön", blok) ("döndür", sayı) ("fırlat", id) ("dur",) ("devam",)
# İfade: ("aç", id) ("dene", id, bit) ("yakala", id, bit, kol) ("taşı", v) ("ilet", ifade) ("seç", bit, kol, kol) ("çift", ifade, ifade)
# Kol: ("d", ifade) ya da çıkış deyimi. Sayı: ("s", n) ("bak", yer) ("tüket", ifade, sayı) ("denes", n, bit) ("ikili", yer, ifade) ("top", sayı, sayı)
#       ("tazele", yer, sayı) ("karıştır", yer, yer)


class Uret:
    def __init__(self, r):
        self.r, self.no, self.ad = r, 0, 0

    def id(self):
        self.no += 1
        return self.no

    def bit(self):
        return self.r.randrange(3)

    def var(self, sc, tip="K"):
        c = [v for v, t in sc if t == tip]
        return self.r.choice(c[-4:]) if c else None

    def yer(self, sc):
        if self.r.random() < 0.3 and (v := self.var(sc, "İ")):
            return (v, self.r.choice("ab"))
        v = self.var(sc)
        return (v,) if v else None

    def cikis(self, dongu):
        k = ["döndür", "fırlat"] + (["dur", "devam"] * 2 if dongu else [])
        k = self.r.choice(k)
        return (k, ("s", self.id())) if k == "döndür" else (k, self.id()) if k == "fırlat" else (k,)

    def kol(self, sc, d, dongu):
        return self.cikis(dongu) if self.r.random() < 0.3 else ("d", self.ifade(sc, d - 1, dongu))

    def ifade(self, sc, d, dongu, tip="K"):
        r = self.r
        if tip == "İ":
            v = self.var(sc, "İ")
            if v and r.random() < 0.25:
                return ("taşı", v)
            return ("çift", self.ifade(sc, d - 1, dongu), self.ifade(sc, d - 1, dongu))
        k = r.random()
        v = self.var(sc)
        if v and k < 0.3:
            return ("taşı", v)
        if d <= 0 or k < 0.45:
            return ("aç", self.id())
        if k < 0.6:
            return ("dene", self.id(), self.bit())
        if k < 0.75:
            return ("yakala", self.id(), self.bit(), self.kol(sc, d, dongu))
        if k < 0.85:
            return ("ilet", self.ifade(sc, d - 1, dongu))
        a, b = self.kol(sc, d, dongu), self.kol(sc, d, dongu)
        if a[0] != "d" and b[0] != "d":
            b = ("d", ("aç", self.id()))
        return ("seç", self.bit(), a, b)

    def sayi(self, sc, d, dongu):
        r = self.r
        k, y = r.random(), self.yer(sc)
        if d <= 0 or k < 0.2:
            return ("s", self.id())
        if y and k < 0.45:
            return ("bak", y)
        if k < 0.6:
            return ("denes", self.id(), self.bit())
        if k < 0.75:
            return ("tüket", self.ifade(sc, d - 1, dongu), self.sayi(sc, d - 1, dongu))
        if y and k < 0.85:
            return ("ikili", y, self.ifade(sc, d - 1, dongu))
        if y and k < 0.9:
            return ("tazele", y, self.sayi(sc, d - 1, dongu))
        if y and k < 0.93:
            return ("karıştır", y, self.yer(sc) or y)
        return ("top", self.sayi(sc, d - 1, dongu), self.sayi(sc, d - 1, dongu))

    def blok(self, sc, d, dongu, n):
        out, sc = [], list(sc)
        for _ in range(n):
            s = self.deyim(sc, d, dongu)
            out.append(s)
            if s[0] == "let":
                sc.append((s[1], s[2]))
            if s[0] in ("döndür", "fırlat", "dur", "devam"):
                break
        return out

    def deyim(self, sc, d, dongu):
        r = self.r
        for _ in range(9):
            k = r.random()
            if k < 0.25:
                self.ad += 1
                t = "İ" if r.random() < 0.25 else "K"
                return ("let", f"v{self.ad}", t, self.ifade(sc, 2, dongu, t))
            if k < 0.35:
                t = "İ" if r.random() < 0.25 else "K"
                if v := self.var(sc, t):
                    return ("set", v, self.ifade(sc, 2, dongu, t))
            elif k < 0.40:
                if v := self.var(sc, "İ"):
                    return ("alan", v, r.choice("ab"), self.ifade(sc, 2, dongu))
            elif k < 0.46:
                if y := self.yer(sc):
                    return ("say", y)
            elif k < 0.58:
                return ("yaz", self.sayi(sc, 2, dongu))
            elif k < 0.62:
                if v := self.var(sc):
                    return ("bitir", v)
            elif k < 0.67:
                if y := self.yer(sc):
                    return ("yenile", y, self.sayi(sc, 1, dongu))
            elif d > 0 and k < 0.72:
                kol = [[0], [1], [2]] if r.random() < 0.7 else [[0, 1], [2]]
                kol = r.sample(kol, r.randint(1, len(kol)))
                kol = [(x, self.blok(sc, d - 1, dongu, r.randint(1, 3))) for x in kol]
                ce, tam_ = r.random() < 0.5, sum(len(x) for x, _ in kol) == 3
                yoksa = None if ce and tam_ else self.blok(sc, d - 1, dongu, r.randint(1, 2)) if not (ce and tam_) and (ce or r.random() < 0.6) else None
                return ("eşle", ce, kol, yoksa)
            elif d > 0 and k < 0.86:
                n = r.choice([1, 1, 2])
                br = [(("tüketli", self.var(sc)) if r.random() < 0.06 and self.var(sc) else self.bit(), self.blok(sc, d - 1, dongu, r.randint(1, 3))) for _ in range(n)]
                return ("if", br, self.blok(sc, d - 1, dongu, r.randint(1, 3)) if r.random() < 0.5 else None)
            elif d > 0 and k < 0.93:
                b = self.blok(sc, d - 1, True, r.randint(1, 4))
                return ("her", b) if r.random() < 0.6 else ("dön", b + ([tuple(["dur"])] if b[-1][0] not in ("döndür", "fırlat", "dur", "devam") else []))
            elif d < 2 or dongu:
                return self.cikis(dongu)
        return ("yaz", ("s", self.id()))


# ------------------------------------------------------------------ yazım


def yer_y(y):
    return ".".join(y)


def kol_y(k):
    return ifade_y(k[1]) if k[0] == "d" else cikis_y(k)


def cikis_y(k):
    return {"döndür": lambda: f"döndür {sayi_y(k[1])}", "fırlat": lambda: f"fırlat Bozuk({k[1]})"}.get(k[0], lambda: k[0])()


def belki_y(e):
    """Her üç çağrıdan biri fonksiyon değeriyle: sonuç iki kanaldan değil, `Sonuç` nesnesiyle döner."""
    return f"{'dolaylı' if e[1] % 3 == 0 else 'belki'}({e[1]}, bit(n, {e[2]}))"


def ifade_y(e):
    k = e[0]
    if k == "aç":
        return f"aç({e[1]})"
    if k == "dene":
        return f"dene {belki_y(e)}"
    if k == "yakala":
        if e[1] % 5 == 0:  # kollu biçim: aynı anlam, başka ara biçim
            return f"({belki_y(e)} yakala\nBozuk(_) => {kol_y(e[3])}\nson)"
        return f"({belki_y(e)} yakala _ => {kol_y(e[3])})"
    if k == "taşı":
        return f"taşı {e[1]}"
    if k == "ilet":
        # Aynı iş, `taşı öz` alan yöntemle: alıcı `taşı` yazılmadan taşınır.
        return f"{e[1][1]}.katla()" if e[1][0] == "taşı" and int(e[1][1][1:]) % 2 else f"ilet({ifade_y(e[1])})"
    if k == "seç":
        # `yoksa eğer` aynı zincirdir, tek `son` alır: içteki seçim ayraca konur.
        b = kol_y(e[3])
        return f"eğer bit(n, {e[1]}) ise {kol_y(e[2])} yoksa {f'({b})' if b.startswith('eğer') else b} son"
    return f"İ({ifade_y(e[1])}, {ifade_y(e[2])})"


def sayi_y(s):
    k = s[0]
    if k == "s":
        return str(s[1])
    if k == "bak":
        return f"bak({yer_y(s[1])})"
    if k == "denes":
        return f"dene sayı({s[1]}, bit(n, {s[2]}))"
    if k == "tüket":
        return f"tüket({ifade_y(s[1])}, {sayi_y(s[2])})"
    if k == "ikili":
        return f"ikili({yer_y(s[1])}, {ifade_y(s[2])})"
    if k == "tazele":
        return f"tazele(değiştir {yer_y(s[1])}, {sayi_y(s[2])})"
    if k == "karıştır":
        return f"karıştır(değiştir {yer_y(s[1])}, {yer_y(s[2])})"
    return f"({sayi_y(s[1])} + {sayi_y(s[2])})"


def blok_y(b, g, out):
    p = "    " * g
    for s in b:
        k = s[0]
        if k == "let":
            out.append(f"{p}değişken {s[1]} = {ifade_y(s[3])}")
        elif k == "set":
            out.append(f"{p}{s[1]} = {ifade_y(s[2])}")
        elif k == "alan":
            out.append(f"{p}{s[1]}.{s[2]} = {ifade_y(s[3])}")
        elif k == "say":
            out.append(f"{p}{yer_y(s[1])}.say()")
        elif k == "yaz":
            out.append(f"{p}yaz({sayi_y(s[1])})")
        elif k == "bitir":
            out.append(f"{p}{s[1]}.bitir()")
        elif k == "yenile":
            out.append(f"{p}yenile(değiştir {yer_y(s[1])}, {sayi_y(s[2])})")
        elif k == "if":
            for i, (c, x) in enumerate(s[1]):
                c = f"bit(n, {c})" if isinstance(c, int) else f"bit(n, 0) ve tüket(taşı {c[1]}, 1) == 1"
                out.append(f"{p}{'yoksa ' if i else ''}eğer {c} ise")
                blok_y(x, g + 1, out)
            if s[2] is not None:
                out.append(f"{p}yoksa")
                blok_y(s[2], g + 1, out)
            out.append(f"{p}son")
        elif k == "eşle":
            out.append(f"{p}eşle {'renk(n)' if s[1] else 'n % 4'}")
            for x, b2 in s[2]:
                out.append(f"{p}    {', '.join(['Ak', 'Al', 'Mor'][i] if s[1] else str(i) for i in x)} =>")
                blok_y(b2, g + 2, out)
            if s[3] is not None:
                out.append(f"{p}    yoksa =>")
                blok_y(s[3], g + 2, out)
            out.append(f"{p}son")
        elif k == "her":
            out.append(f"{p}her _ 0..2 içinde")
            blok_y(s[1], g + 1, out)
            out.append(f"{p}son")
        elif k == "dön":
            out.append(f"{p}döngü doğru iken")
            blok_y(s[1], g + 1, out)
            out.append(f"{p}son")
        else:
            out.append(p + cikis_y(s))


# ------------------------------------------------------------------ model 1: kabul mü? `yok`: taşınmış adlar; None: yol bitti
# Birleşmede kapanacaklar `kapan[id(düğüm), dal]`e yazılır; çalıştıran onları kullanır.


class Ret(Exception):
    pass


def ayni(a, b):
    """Biri ötekinin kendisi ya da içi mi? `v.a` ile `v.b` ayrıdır."""
    return all(x == y for x, y in zip(a, b))


class Durgun:
    def __init__(self):
        self.kapan, self.donguler, self.odunc, self.yolda = {}, [], [], []

    def kullan(self, v, yok):
        if v in yok:
            raise Ret(f"{v} taşındı")

    def tasi(self, v, yok):
        self.kullan(v, yok)
        if any(o[0] == v for o in self.odunc):
            raise Ret(f"{v} ödünç")
        return yok | {v}

    def birles(self, dugum, uclar, dis):
        canli = [u for u in uclar if u is not None]
        if not canli:
            return None
        son = frozenset().union(*canli) & dis
        for i, u in enumerate(uclar):
            self.kapan[id(dugum), i] = () if u is None else tuple(son - u)
        return son

    def kol(self, k, yok, ad):
        if k[0] == "d":
            return self.ifade(k[1], yok, ad)
        self.cikis(k, yok)
        return None

    def cikis(self, k, yok):
        if k[0] == "döndür":
            assert k[1][0] == "s"
        elif k[0] in ("dur", "devam"):
            self.kenar(k, yok)

    def kenar(self, dugum, yok):
        # Çağrısı başlamamış `taşı v`: değer hâlâ `v`dedir, turdan çıkan yolda taşınmış sayılmaz.
        yok = yok - set(self.yolda)
        giris, ad = self.donguler[-1]
        if (yok & ad) - giris:
            raise Ret("döngüde taşındı")
        self.kapan[id(dugum), "kenar"] = tuple(giris - yok)

    def ifade(self, e, yok, ad):
        k = e[0]
        if k in ("aç", "dene"):
            return yok
        if k == "taşı":
            return self.tasi(e[1], yok)
        if k == "ilet":
            return self.ifade(e[1], yok, ad)
        if k == "yakala":
            return self.birles(e, [yok, self.kol(e[3], yok, ad)], ad)
        if k == "seç":
            return self.birles(e, [self.kol(e[2], yok, ad), self.kol(e[3], yok, ad)], ad)
        return self.sonra(e[1], yok, ad, lambda y: self.ifade(e[2], y, ad))

    def sonra(self, e, yok, ad, oteki):
        """Taşınan argüman `e`, ardından `oteki` argüman; çağrı ikisinden sonra başlar."""
        yok = self.ifade(e, yok, ad)
        n = len(self.yolda)
        if e[0] == "taşı":
            self.yolda.append(e[1])
        yok = oteki(yok)
        del self.yolda[n:]
        return yok

    def sayi(self, s, yok, ad):
        k = s[0]
        if k in ("s", "denes"):
            return yok
        if k == "bak":
            self.kullan(s[1][0], yok)
            return yok
        if k == "tüket":
            return self.sonra(s[1], yok, ad, lambda y: self.sayi(s[2], y, ad))
        if k == "ikili":
            self.kullan(s[1][0], yok)
            self.odunc.append(s[1])
            yok = self.ifade(s[2], yok, ad)
            self.odunc.pop()
            return yok
        if k == "tazele":
            return self.yazan(s[1], yok, lambda y: self.sayi(s[2], y, ad))
        if k == "karıştır":
            yok = self.yazan(s[1], yok, lambda y: y)
            self.kullan(s[2][0], yok)
            if ayni(s[1], s[2]):
                raise Ret("aynı yer hem okunuyor hem değişiyor")
            return yok
        return self.sayi(s[2], self.sayi(s[1], yok, ad), ad)

    def yazan(self, y, yok, oteki):
        """`değiştir y` argümanı, ardından ötekiler."""
        self.kullan(y[0], yok)
        if any(ayni(o, y) for o in self.odunc):
            raise Ret(f"{y} ödünç, değiştirilemez")
        self.odunc.append(y)
        yok = oteki(yok)
        self.odunc.pop()
        return yok

    def blok(self, b, yok, ad):
        for s in b:
            if yok is None:
                return None
            k = s[0]
            if k == "let":
                yok = self.ifade(s[3], yok, ad)
                ad = ad | {s[1]}
            elif k == "set":
                yok = self.ifade(s[2], yok, ad)
                yok = yok - {s[1]}
            elif k == "alan":
                yok = self.ifade(s[3], yok, ad)
                self.kullan(s[1], yok)
            elif k == "say":
                self.kullan(s[1][0], yok)
            elif k == "yaz":
                yok = self.sayi(s[1], yok, ad)
            elif k == "bitir":
                yok = self.tasi(s[1], yok)
            elif k == "yenile":
                yok = self.yazan(s[1], yok, lambda y: self.sayi(s[2], y, ad))
            elif k == "if":
                uclar = []
                for c, x in s[1]:
                    if not isinstance(c, int):
                        raise Ret("koşullu taşıma")
                    uclar.append(self.blok(x, yok, ad))
                uclar.append(self.blok(s[2], yok, ad) if s[2] is not None else yok)
                yok = self.birles(s, uclar, ad)
            elif k == "eşle":
                uclar = [self.blok(x, yok, ad) for _, x in s[2]]
                tam_ = s[1] and sum(len(x) for x, _ in s[2]) == 3
                uclar.append(self.blok(s[3], yok, ad) if s[3] is not None else None if tam_ else yok)
                yok = self.birles(s, uclar, ad)
            elif k in ("her", "dön"):
                self.donguler.append((yok, ad))
                son = self.blok(s[1], yok, ad)
                if son is not None:
                    self.kenar(s, son)
                self.donguler.pop()
            else:
                self.cikis(s, yok)
                yok = None
        return None if yok is None else yok & ad


# ------------------------------------------------------------------ model 2: iz


class Cik(Exception):
    pass


class Calis:
    """Sahipler oluşma sırasıyla `s`te: [ad, değer]. Değer [no, kaç] ya da ("İ", a, b); taşınmışsa None."""

    def __init__(self, n, kapan):
        self.n, self.kapan, self.iz, self.s, self.adim = n, kapan, [], [], 0

    def b(self, i):
        return self.n >> i & 1

    def kapat(self, v):
        if v[0] == "İ":
            self.iz.append(f"i{v[1][0]},{v[2][0]}")
            v[1][1] += 1
            self.kapat(v[2])
            self.kapat(v[1])
        else:
            self.iz.append(f"k{v[0]}:{v[1]}")

    def bul(self, ad):
        return next(x for x in reversed(self.s) if x[0] == ad)

    def yer(self, y):
        v = self.bul(y[0])[1]
        return v if len(y) == 1 else v["ab".index(y[1]) + 1]

    def geri(self, n):
        while len(self.s) > n:
            v = self.s.pop()[1]
            if v is not None:
                self.kapat(v)

    def adlari_kapat(self, adlar):
        for x in reversed(self.s):
            if x[0] in adlar and x[1] is not None:
                v, x[1] = x[1], None
                self.kapat(v)

    def ac(self, no):
        self.iz.append(f"a{no}")
        return [no, 0]

    def kol(self, k):
        if k[0] == "d":
            return self.ifade(k[1])
        self.cikis(k)

    def cikis(self, k):
        if k[0] == "döndür":
            raise Cik("döndür", str(k[1][1]))
        if k[0] == "fırlat":
            raise Cik("fırlat", k[1])
        raise Cik(k[0], self.kapan[id(k), "kenar"])

    # Sahibi olmayan değer: ('taşı' ise) kaynağın kendisi, değilse yeni geçici sahip. Çağrı başlayınca `al` ile boşalır.
    def arguman(self, e):
        if e[0] == "taşı":
            return self.bul(e[1])
        v = self.ifade(e)
        self.s.append([None, v])
        return self.s[-1]

    def al(self, x):
        v, x[1] = x[1], None
        if x[0] is None:
            self.s = [y for y in self.s if y is not x]
        return v

    def ifade(self, e):
        k = e[0]
        if k == "aç":
            return self.ac(e[1])
        if k == "dene":
            if self.b(e[2]):
                raise Cik("fırlat", e[1])
            return self.ac(e[1])
        if k == "taşı":
            return self.al(self.bul(e[1]))
        if k == "ilet":
            v = self.al(self.arguman(e[1]))
            v[1] += 1
            return v
        if k == "yakala":
            i = self.b(e[2])
            v = self.kol(e[3]) if i else self.ac(e[1])
            self.adlari_kapat(self.kapan[id(e), i])
            return v
        if k == "seç":
            i = 0 if self.b(e[1]) else 1
            v = self.kol(e[2 + i])
            self.adlari_kapat(self.kapan[id(e), i])
            return v
        a = self.arguman(e[1])
        b = self.arguman(e[2])
        return ("İ", self.al(a), self.al(b))

    def sayi(self, s):
        k = s[0]
        if k == "s":
            return s[1]
        if k == "bak":
            v = self.yer(s[1])
            return v[0] * 10 + v[1]
        if k == "denes":
            if self.b(s[2]):
                raise Cik("fırlat", s[1])
            return s[1]
        if k == "tüket":
            a = self.arguman(s[1])
            n = self.sayi(s[2])
            v = self.al(a)
            self.iz.append(f"t{v[0]},{n}")
            self.kapat(v)
            return n
        if k == "ikili":
            v = self.yer(s[1])
            m = self.al(self.arguman(s[2]))
            self.iz.append(f"ç{v[0]},{m[0]}")
            self.kapat(m)
            return v[0]
        if k == "tazele":
            n = self.sayi(s[2])
            self.yerine(s[1], self.ac(n))
            return n
        if k == "karıştır":
            v = self.yer(s[1])
            v[1] += self.yer(s[2])[0]
            return v[1]
        a = self.sayi(s[1])
        return a + self.sayi(s[2])

    def yerine(self, y, v):
        if len(y) == 1:
            x = self.bul(y[0])
            eski, x[1] = x[1], None
            if eski is not None:
                self.kapat(eski)
            x[1] = v
        else:
            x = self.bul(y[0])
            i = "ab".index(y[1]) + 1
            self.kapat(x[1][i])
            x[1] = tuple(v if j == i else z for j, z in enumerate(x[1]))

    def blok(self, b):
        n = len(self.s)
        for s in b:
            k = s[0]
            if k == "let":
                v = self.ifade(s[3])
                self.s.append([s[1], v])
            elif k == "set":
                self.yerine((s[1],), self.ifade(s[2]))
            elif k == "alan":
                self.yerine((s[1], s[2]), self.ifade(s[3]))
            elif k == "say":
                self.yer(s[1])[1] += 1
            elif k == "yaz":
                self.iz.append(str(self.sayi(s[1])))
            elif k == "bitir":
                v = self.al(self.bul(s[1]))
                self.iz.append(f"b{v[0]}")
                self.kapat(v)
            elif k == "yenile":
                self.yerine(s[1], self.ac(self.sayi(s[2])))
            elif k == "if":
                i = next((i for i, (c, _) in enumerate(s[1]) if self.b(c)), len(s[1]))
                x = s[1][i][1] if i < len(s[1]) else s[2]
                if x is not None:
                    self.blok(x)
                self.adlari_kapat(self.kapan.get((id(s), i), ()))
            elif k == "eşle":
                d = [0, 1, 2, 0 if s[1] else 3][self.n % 4]
                i = next((i for i, (x, _) in enumerate(s[2]) if d in x), len(s[2]))
                x = s[2][i][1] if i < len(s[2]) else s[3]
                if x is not None:
                    self.blok(x)
                self.adlari_kapat(self.kapan.get((id(s), i), ()))
            elif k in ("her", "dön"):
                m = len(self.s)
                i = 0
                while k == "dön" or i < 2:
                    i += 1
                    self.adim += 1
                    if self.adim > 300:
                        raise OverflowError
                    try:
                        self.blok(s[1])
                        self.adlari_kapat(self.kapan.get((id(s), "kenar"), ()))
                    except Cik as c:
                        if c.args[0] not in ("dur", "devam"):
                            raise
                        self.geri(m)
                        self.adlari_kapat(c.args[1])
                        if c.args[0] == "dur":
                            break
            else:
                self.cikis(s)
        self.geri(n)

    def kos(self, b):
        try:
            self.blok(b)
            son = "0"
        except Cik as c:
            self.geri(0)
            son = c.args[1] if c.args[0] == "döndür" else "hata"
        return self.iz + [f"= {son}"]


# ------------------------------------------------------------------ karşılaştırma


def kos(komut):
    p = subprocess.run(komut, capture_output=True, text=True, timeout=120, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
    return p.returncode, p.stdout, p.stderr


def grup(tohum):
    r = random.Random(tohum)
    fonks, sat = [], BAS.splitlines()
    for i in range(GRUP):
        u = Uret(r)
        b = u.blok([], 3, False, r.randint(3, 8))
        d = Durgun()
        try:
            d.blok(b, frozenset(), frozenset())
            ret = None
        except Ret as e:
            ret = str(e)
        govde = [f"fonksiyon f{i}(n: tam) -> tam fırlatır Arıza"]
        govde.append("    değişken dolaylı = belki")
        blok_y(b, 1, govde)
        govde = "\n".join(govde).split("\n")
        if b[-1][0] not in ("döndür", "fırlat"):
            govde.append("    döndür 0")
        govde.append("son")
        # Hiç hata vermeyen gövdede `fırlatır` yine geçerlidir.
        fonks.append((b, d.kapan, ret, govde, len(sat) + 1))
        sat += govde
    say, bulgu = Counter(), []
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as t:
        yol = os.path.join(t, "a.ent")
        open(yol, "w", encoding="utf8").write("\n".join(sat) + "\n")
        _, o, e = kos([ENTOBI, "denetle", yol])
        hata = {}
        for m in re.finditer(r"^hata\[(\w+)\]: (.*)\n +--> [^\n]*?:(\d+):\d+$", o + e, re.M):
            i = max(j for j, f in enumerate(fonks) if f[4] <= int(m[3])) if int(m[3]) >= fonks[0][4] else -1
            hata.setdefault(i, []).append((m[1], m[2]))
        if -1 in hata:
            return say, [f"tohum {tohum}: başlıkta hata {hata[-1]}"]
        iyi = []
        for i, (b, kapan, ret, govde, _) in enumerate(fonks):
            h = hata.get(i, [])
            if any(k == "T014" for k, _ in h):  # yerel sayısı sınırı (200)
                say["büyük (atlandı)"] += 1
            elif ret and any(k in ("T127", "T128") for k, _ in h):
                say["ret"] += 1
            elif not ret and not h:
                iyi.append(i)
            else:
                bulgu.append(f"tohum {tohum} f{i}: model {ret or 'kabul'}, denetçi {h}\n" + "\n".join(govde))
        sat = BAS.splitlines()
        bekle = []
        for i in iyi:
            b, kapan, _, govde, _ = fonks[i]
            try:
                iz = [Calis(n, kapan).kos(b) for n in range(GIRDI)]
            except OverflowError:
                say["uzun (atlandı)"] += 1
                continue
            say["kabul"] += 1
            sat += govde
            for n, x in enumerate(iz):
                sat.append(f'yaz("f{i} {n}")')
                sat.append(f'yaz("= " + ((f{i}({n}) yakala _ => -1).metin()))')
                bekle.append((i, n, x))
        open(yol, "w", encoding="utf8").write("\n".join(sat) + "\n")
        cik = os.path.join(t, "a")
        k0, vm, e0 = kos([ENTOBI, yol])
        k1, _, e1 = kos([ENTOBI, "derle", yol, "-o", cik])
        k2, yerel, e2 = kos([cik]) if k1 == 0 else (k1, "", e1)
        for ad, kod, ck, er in (("sanal makine", k0, vm, e0), ("yerel", k2, yerel, e2)):
            if kod != 0:
                bulgu.append(f"tohum {tohum} {ad}: çıkış {kod}\n{er[:600]}")
                continue
            parca = re.split(r"^f(\d+) (\d+)\n", ck, flags=re.M)
            cikti = {(int(a), int(b)): c.splitlines() for a, b, c in zip(parca[1::3], parca[2::3], parca[3::3])}
            for i, n, x in bekle:
                g = cikti.get((i, n), [])
                x = [("= -1" if s == "= hata" else s) for s in x]
                acik = Counter(s[1:] for s in g if re.fullmatch(r"a\d+", s))
                kapali = Counter(s[1:].split(":")[0] for s in g if s.startswith("k"))
                if acik != kapali:
                    bulgu.append(f"tohum {tohum} {ad} f{i}({n}): KAPANIŞ açılan {acik - kapali}, fazla {kapali - acik}\n" + "\n".join(fonks[i][3]))
                    break
                if g != x:
                    bulgu.append(f"tohum {tohum} {ad} f{i}({n}):\n  model {x}\n  çıktı {g}\n" + "\n".join(fonks[i][3]))
                    break
                say["iz"] += 1
    return say, bulgu


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 4000
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    say, bulgu = Counter(), []
    with ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        for s, b in h.map(grup, range(tohum * 100000, tohum * 100000 + max(1, n // GRUP))):
            say += s
            bulgu += b
    for b in bulgu[: int(os.environ.get("GOSTER", "3"))]:
        print(b, end="\n\n")
    print(f"tohum {tohum}: {dict(say)}, fark {len(bulgu)}")
    sys.exit(bool(bulgu))


if __name__ == "__main__":
    main()
