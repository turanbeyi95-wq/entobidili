#!/usr/bin/env python3
"""Tip bileşimleri: her tipten ifade her konumda. Sanal makinenin kabul ettiği program yerelde de derlenmeli ve aynı sonucu vermeli.

  python3 sinav/deney/tip_bulanik.py <adet> <tohum>

`yerel_bulanik.py` uzun ve anlamlı akışlar kurar; bu üreteç kısa ama tuhaf bileşimler arar (dizinin içinde `T?`, haritanın içinde fonksiyon,
genel fonksiyonun içinde hata…). Üreteç dilin bütün kurallarını bilmez: denetçinin reddettiği programlar atlanır ve sayılır.
"""
import collections
import os
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

E = os.environ.get("ENTOBI", "target/release/entobi")
ENV = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}

BAS = '''arayüz Sesli
    fonksiyon ses(öz, n: tam) -> metin
    fonksiyon artır(değiştir öz)
son
bitler Bit: bayt
    a: 4 bit
    _: 3 bit
    v: mantık
son
yapı Baş yerleşim 20
    _: dizi<bayt, 2>
    a: tam16
    b: Bit
    _: bayt
    d: dizi<büyükUçlu doğal32, 2>
    e: dizi<bayt, 2>
    u: büyükUçlu doğal32 = 9
    fonksiyon artır(değiştir öz)
        öz.d[1] += 1
    son
son
yapı Nokta uygula Sesli
    x: tam
    y: ondalık = 0.5
    ad: metin = "ad"
    fonksiyon ses(öz, n: tam) -> metin
        döndür "{öz.ad}{öz.x + n}"
    son
    fonksiyon artır(değiştir öz)
        öz.x += 1
    son
    fonksiyon kendisi(öz) -> Nokta
        döndür öz
    son
son
yapı Kap
    d: dizi<tam> = [1, 2]
    h: harita<metin, tam> = ["a": 1]
    n: Nokta? = yok
    ş: Şekil = Şekil.Boş
    s: metin? = yok
    fonksiyon ekle(değiştir öz, x: tam) -> tam
        öz.d.ekle(x)
        döndür öz.d.uzunluk()
    son
son
yapı Boşluk
son
çeşit Renk
    Kırmızı
    Mavi
    Yeşil
son
çeşit Şekil uygula Sesli
    Boş
    Daire(r: ondalık, n: tam)
    Öbek(d: dizi<Şekil>, ad: metin?)
    Düğüm(n: tam, sonraki: Şekil?)
    fonksiyon ses(öz, n: tam) -> metin
        eşle öz
            Daire(r, k) => döndür "{r}{k + n}"
            yoksa => döndür "ş"
        son
    son
    fonksiyon artır(değiştir öz)
        değişken _e = yaz_(değiştir öz, Şekil.Daire(1.5, 2))
    son
son
çeşit Eh uygula HataTürü
    Kötü(n: tam, m: metin)
    Çok(d: dizi<tam>, m: metin, n: tam)
    Yalın
    sarar İç(h: Yh)
    fonksiyon mesaj(öz) -> metin
        eşle öz
            Kötü(n, m) => döndür "kötü {n} {m}"
            Çok(d, m, n) => döndür "çok {d} {m} {n}"
            Yalın => döndür "yalın"
            İç(h) => döndür h.mesaj()
        son
    son
son
yapı Yh uygula HataTürü
    n: Nokta
    fonksiyon mesaj(öz) -> metin
        döndür "yh {öz.n}"
    son
son
yapı Çift<A, B>
    a: A
    b: B
    fonksiyon sol(öz) -> A
        döndür öz.a
    son
son
çeşit Cevap<T>
    Var(değer: T)
    İki(a: tam, b: T, c: metin)
    Olmadı(neden: metin)
    fonksiyon değeri(öz, y: T) -> T
        eşle öz
            Var(d) => döndür d
            İki(_, b, _) => döndür b
            Olmadı(_) => döndür y
        son
    son
    fonksiyon çevir(değiştir öz, y: T)
        değiştir k = öz
        k = Var(y)
    son
    fonksiyon dolaylı(değiştir öz, y: T) -> metin
        öz.çevir(y)
        döndür "çevrildi"
    son
son
fonksiyon kimlik<T>(x: T) -> T
    döndür x
son
fonksiyon seç<T>(k: mantık, a: T, b: T) -> T
    eğer k ise
        döndür a
    son
    döndür b
son
fonksiyon belki<T>(k: mantık, a: T) -> T?
    eğer k ise
        döndür a
    son
    döndür yok
son
fonksiyon at<T>(n: tam, a: T) -> T fırlatır Eh
    eğer n == 1 ise
        fırlat Eh.Kötü(3, "k")
    son
    eğer n == 2 ise
        fırlat Eh.Çok([4, 5], "ç", 6)
    son
    eğer n == 3 ise
        fırlat Eh.Yalın
    son
    eğer n == 4 ise
        fırlat Yh(Nokta(9))
    son
    döndür a
son
fonksiyon genelAt<T>(n: tam, a: T) -> T fırlatır Hata
    eğer n == 5 ise
        fırlat "metin hatası"
    son
    eğer n == 6 ise
        fırlat Yh(Nokta(7))
    son
    döndür dene at(n, a)
son
fonksiyon not<T>(m: metin, x: T) -> T
    yaz(m)
    döndür x
son
fonksiyon yaz_<T>(değiştir x: T, y: T) -> T
    değişken eski = x
    x = y
    döndür eski
son
'''

TEMEL = ["tam", "ondalık", "metin", "mantık", "para"]
DAR = {"tam8": (-128, 127), "bayt": (0, 255), "tam16": (-2**15, 2**15 - 1), "doğal32": (0, 2**32 - 1), "doğal64": (0, 2**64 - 1)}
CEVIR = {t: t[0].upper() + t[1:] for t in DAR}
OZEL = ["Nokta", "Kap", "Renk", "Şekil", "Boşluk", "Baş"]


def icinde(t, k):
    """Tipin içinde `k` var mı?"""
    return t == k or isinstance(t, tuple) and (t[0] == k or any(icinde(x, k) for x in t[1:]))


def mugla(t):
    return icinde(t, "?") or icinde(t, "Sesli")


class U:
    def __init__(s, r):
        s.r, s.sat, s.ic, s.n, s.kap = r, [], 0, 0, [[]]
        s.hatali, s.tipler = False, {}

    def y(s, t):
        s.sat.append("    " * s.ic + t)

    def ad(s):
        s.n += 1
        return f"v{s.n}"

    def tip(s, d=2, gorev=False):
        r, x = s.r, s.r.random()
        if d == 0 or x < 0.35:
            return r.choice(list(DAR)) if r.random() < 0.3 else r.choice(TEMEL)
        if x < 0.55:
            return r.choice(OZEL)
        if x < 0.59:
            return s.sabit_dizi(2)
        if x < 0.68:
            return ("dizi", s.tip(d - 1))
        if x < 0.78:
            t = s.tip(d - 1)
            return t if t[0] == "?" else ("?", t)
        if x < 0.88:
            return ("harita", r.choice(["tam", "metin", "mantık", "bayt", "doğal64"]), s.tip(d - 1))
        if x < 0.91:
            return "Sesli"
        if x < 0.94:
            return ("fn", s.tip(d - 1), s.tip(d - 1))
        if x < 0.98:
            return ("cevap", s.tip(d - 1))
        return ("çift", s.tip(d - 1), s.tip(d - 1))

    def sabit_dizi(s, d):
        """`dizi<T, N>`: öğe tam sayı, yerleşimli yapı ya da boyu yazılı başka bir dizi."""
        u = s.sabit_dizi(d - 1) if d > 1 and s.r.random() < 0.3 else s.r.choice([*DAR, "tam", "Baş"])
        return ("sdizi", u, s.r.randint(1, 3))

    def yaz(s, t):
        if isinstance(t, str):
            return t
        if t[0] == "sdizi":
            return f"dizi<{s.yaz(t[1])}, {t[2]}>"
        if t[0] == "dizi":
            return f"dizi<{s.yaz(t[1])}>"
        if t[0] == "?":
            return s.yaz(t[1]) + "?"
        if t[0] == "harita":
            return f"harita<{t[1]}, {s.yaz(t[2])}>"
        if t[0] == "çift":
            return f"Çift<{s.yaz(t[1])}, {s.yaz(t[2])}>"
        if t[0] == "cevap":
            return f"Cevap<{s.yaz(t[1])}>"
        return f"fonksiyon({s.yaz(t[1])}) -> {s.yaz(t[2])}"

    def gorunen(s, t=None):
        return [(a, u, yz) for k in s.kap for a, u, yz in k if t is None or u == t]

    def kesin(s, t, x):
        """Tipi bağlamdan bağımsız kılar: `yok`, `[]`, `Nokta(1)` (Sesli yerine) gibi değerler tipli bir fonksiyondan geçer."""
        k = s.yaz(t)
        s.tipler.setdefault(k, f"kesin{len(s.tipler)}")
        return f"{s.tipler[k]}({x})"

    def degismez(s, t, d):
        x = s.deger(t, d)
        return s.kesin(t, x) if (mugla(t) or x in ("[]", "[:]")) and s.r.random() < 0.8 else x

    def deger(s, t, d):
        r = s.r
        a = lambda u: s.ifade(u, d - 1)
        if t == "tam":
            return r.choice(["0", "1", "2", "7", "-3", "100"])
        if t in DAR:
            u, v = DAR[t]
            return s.kesin(t, str(r.choice([u, v, 0, 1, 5, v // 2 + 1])))
        if t == "ondalık":
            return r.choice(["0.0", "1.5", "-2.25", "1e20"])
        if t == "para":
            return r.choice(["0<TL>", "12.50<TL>", "-0.05<TL>", "1000<TL>"])
        if t == "metin":
            return r.choice(['""', '"a"', '"çok uzun bir metin değeri"', '"12"', '"ş"'])
        if t == "mantık":
            return r.choice(["doğru", "yanlış"])
        if t == "Nokta":
            return r.choice([f"Nokta({a('tam')})", f"Nokta(x: {a('tam')}, ad: {a('metin')})"])
        if t == "Kap":
            return r.choice(["Kap()", f"Kap(d: {a(('dizi', 'tam'))})", f"Kap(n: {a(('?', 'Nokta'))}, ş: {a('Şekil')})", f"Kap(s: {a('metin')})"])
        if t == "Boşluk":
            return "Boşluk()"
        if t == "Baş":
            ham = str([r.choice([0, 1, 255, r.randrange(256)]) for _ in range(r.choice([20, 20, 20, 22, 19]))])
            return r.choice(["Baş.yeni()", f"Baş({a('tam16')}, Bit(3, {a('mantık')}), {a(('sdizi', 'doğal32', 2))}, {a(('sdizi', 'bayt', 2))})",
                             f"(Baş.baytlardan({ham}, {r.choice(['0', '0', '1', '-1', a('doğal64')])}) ?? Baş.yeni())"])
        if t == "Renk":
            return r.choice(["Renk.Kırmızı", "Renk.Mavi", "Renk.Yeşil"])
        if t == "Şekil":
            return r.choice(["Şekil.Boş", f"Şekil.Daire({a('ondalık')}, {a('tam')})", f"Şekil.Öbek({a(('dizi', 'Şekil'))}, {a(('?', 'metin'))})",
                             f"Şekil.Düğüm({a('tam')}, {a(('?', 'Şekil'))})"]) if d > 0 else "Şekil.Boş"
        if t == "Sesli":
            return a(r.choice(["Nokta", "Şekil"])) if d > 0 else "Nokta(1)"
        if t[0] == "sdizi":
            return s.kesin(t, f"[{a(t[1])}; {t[2]}]" if r.random() < 0.4 else "[" + ", ".join(a(t[1]) for _ in range(t[2])) + "]")
        if t[0] == "dizi" and r.random() < 0.15:
            return f"[{a(t[1])}; {r.randint(0 if d else 1, 3)}]"
        if t[0] == "dizi":
            return "[" + ", ".join(a(t[1]) for _ in range(r.randint(0 if d else 1, 3))) + "]"
        if t[0] == "?":
            return "yok" if r.random() < 0.3 else a(t[1])
        if t[0] == "harita":
            ks = {"tam": ["1", "2", "3"], "metin": ['"a"', '"b"', '""'], "mantık": ["doğru", "yanlış"], "bayt": ["0", "7", "255"],
                  "doğal64": ["0", "18446744073709551615", "3"]}[t[1]]
            ks = r.sample(ks, r.randint(0, 2))
            return "[" + ", ".join(f"{k}: {a(t[2])}" for k in ks) + "]" if ks else "[:]"
        if t[0] == "çift":
            return f"Çift({a(t[1])}, {a(t[2])})"
        if t[0] == "cevap":
            x = r.choice([f"Cevap.Var({a(t[1])})", f"Cevap.İki({a('tam')}, {a(t[1])}, {a('metin')})", f"Cevap.Olmadı({a('metin')})"])
            return s.kesin(t, x)
        return s.isimsiz([("p", t[1])], t[2], d)

    def isimsiz(s, ps, t, d, once=""):
        s.n += 1
        ps = [(f"{a}{s.n}", u) for a, u in ps]
        s.kap.append([(a, u, False) for a, u in ps])
        g = s.ifade(t, max(0, d - 1))
        s.kap.pop()
        p = ", ".join(f"{a}: {s.yaz(u)}" for a, u in ps)
        return f"fonksiyon({p}) -> {s.yaz(t)}\n        döndür {g}\n    son"

    def ifade(s, t, d=2):
        r = s.r
        v = s.gorunen(t)
        if v and r.random() < (0.75 if d <= 0 else 0.3):
            return r.choice(v)[0]
        if d <= 0 or r.random() < 0.25:
            return s.degismez(t, d)
        i = s.ifade
        sec = [
            lambda: f"kimlik({i(t, d - 1)})",
            lambda: f"seç({i('mantık', d - 1)}, {i(t, d - 1)}, {i(t, d - 1)})",
            lambda: f"({i(('?', t), d - 1)} ?? {i(t, d - 1)})" if t[0] != "?" else i(t, d - 1),
            # Sağ yanın tipi yoktur: sonucunki soldan okunur (`panik` hiç çalışmaz, dizi doludur).
            lambda: f"([{i(t, d - 1)}].al(0) ?? panik(\"boş\"))" if t[0] != "?" else i(t, d - 1),
            lambda: f"(at({r.randint(0, 4)}, {i(t, d - 1)}) yakala _ => {i(t, d - 1)})",
            lambda: f"(genelAt({r.randint(0, 6)}, {i(t, d - 1)}) yakala _ => {i(t, d - 1)})",
            lambda: f"{s.dolu(t, d)}[{r.choice(['0', '-1'])}]",
            lambda: f"{s.dolu(t, d)}.{r.choice(['ilk()', 'sonuncu()', 'çıkar()', 'sil(0)'])}",
            lambda: f"[1: {i(t, d - 1)}][1]",
            lambda: f"Çift({i(t, d - 1)}, {i(s.tip(1), d - 1)}).{r.choice(['a', 'sol()'])}",
            lambda: s.indirge(t, d),
            lambda: s.kosul(t, d),
            lambda: s.kosul(t, d),
            lambda: s.esle_deger(t, d),
            lambda: f"{i(('cevap', t), d - 1)}.değeri({i(t, d - 1)})",
            lambda: f"({i(('fn', 'tam', t), d - 1)})({i('tam', d - 1)})",
        ]
        if s.hatali:
            sec += [lambda: f"(dene {r.choice(['at', 'genelAt'])}({r.choice('0000123456')}, {i(t, d - 1)}))"] * 2
        y = [a for a, u, yz in s.gorunen(t) if yz]
        if y:
            sec += [lambda: f"yaz_(değiştir {r.choice(y)}, {i(t, d - 1)})"] * 2
        sec += s.ozel(t, d)
        return r.choice(sec)()

    def dolu(s, t, d):
        r = s.r
        g = [f"[{', '.join(s.ifade(t, d - 1) for _ in range(r.randint(1, 3)))}]"]
        v = [a for a, u, _ in s.gorunen(("dizi", t))]
        return r.choice(g + v)

    def kol(s, t, d):
        """Değer veren `eğer`/`eşle` kolu: değer ya da (hata verebilen fonksiyonda) çıkış."""
        if s.hatali and s.r.random() < 0.12:
            return s.r.choice(["fırlat Eh.Yalın", "fırlat Eh.Kötü(1, \"kol\")"])
        return s.ifade(t, d - 1)

    def kosul(s, t, d):
        r = s.r
        v = [(a, u) for a, u, _ in s.gorunen() if u[0] == "?"]
        ek, k = [], s.ifade("mantık", d - 1)
        if v and r.random() < 0.4:
            a, u = r.choice(v)
            k, ek = f"{a} != yok", [(a, u[1], False)]
        s.kap.append(ek)
        x = s.kol(t, d)
        s.kap.pop()
        ara = f" yoksa eğer {s.ifade('mantık', d - 1)} ise {s.kol(t, d)}" if r.random() < 0.3 else ""
        return f"(eğer {k} ise {x}{ara} yoksa {s.kol(t, d)} son)"

    def esle_deger(s, t, d):
        r = s.r
        n = r.choice(["Renk", "Şekil", "tam", "metin", "cevap"])
        u = ("cevap", s.tip(1)) if n == "cevap" else n
        kollar = {
            "Renk": [("Kırmızı", []), ("Mavi, Yeşil", [])],
            "Şekil": [("Boş", []), ("Daire", ["ondalık", "tam"]), ("Öbek", [("dizi", "Şekil"), ("?", "metin")]), ("Düğüm", ["tam", ("?", "Şekil")])],
            "tam": [("0..3", []), ("7, 100", [])],
            "metin": [('"a", ""', []), ('"12"', [])],
            "cevap": [("Var", [u[1]]), ("İki", ["tam", u[1], "metin"]), ("Olmadı", ["metin"])],
        }[n]
        hepsi = n not in ("tam", "metin") and r.random() < 0.4
        sat = [f"(eşle {s.ifade(u, d - 1)}"]
        for ad, al in kollar if hepsi else r.sample(kollar, r.randint(1, len(kollar) - 1)):
            ek = [(s.ad(), w, False) for w in al]
            s.kap.append(ek)
            sat.append(f"        {ad}{'(' + ', '.join(e[0] for e in ek) + ')' if ek else ''} => {s.kol(t, d)}")
            s.kap.pop()
        if not hepsi:
            sat.append(f"        yoksa => {s.kol(t, d)}")
        return "\n".join(sat) + "\n    son)"

    def indirge(s, t, d):
        u = s.tip(1)
        f = s.isimsiz([("t", t), ("x", u)], t, d)
        if t[0] in ("dizi", "harita"):
            s.n += 1
            f = f"fonksiyon(değiştir t{s.n}: {s.yaz(t)}, x{s.n}: {s.yaz(u)})\n        t{s.n} = {s.ifade(t, 0)}\n    son"
        return f"{s.ifade(('dizi', u), d - 1)}.indirge({s.ifade(t, d - 1)}, {f})"

    def ozel(s, t, d):
        r, i = s.r, s.ifade
        a = lambda u: i(u, d - 1)
        herhangi = lambda: s.tip(1)

        def esitlenen():
            while icinde(u := s.tip(1), "fn"):
                pass
            return u

        if t == "tam":
            return [
                lambda: f"{a('para')}.kuruş()",
                lambda: f"({a('tam')} {r.choice('+-*/%')} {a('tam')})",
                lambda: f"{a(('dizi', herhangi()))}.uzunluk()",
                lambda: f"{a(('harita', 'metin', herhangi()))}.uzunluk()",
                lambda: f"({a('metin')}.{r.choice(['uzunluk()', 'bul(' + a('metin') + ') ?? -1', 'karşılaştır(' + a('metin') + ')'])})",
                lambda: f"{a('Nokta')}.x",
                lambda: f"{a('Kap')}.d.toplam()",
                lambda: f"{a('Baş')}.{r.choice(['a', 'b.a', 'd[0]', 'd[-1]', 'e[1]', 'baytlar()[3]', 'baytlar().uzunluk()'])}",
                lambda: f"{a(('dizi', r.choice(['tam8', 'bayt', 'tam16', 'doğal32'])))}.toplam()",
                lambda: f"{a(r.choice(list(DAR)))}.{r.choice(['birSayısı', 'baştakiSıfır', 'sondakiSıfır', 'tam'])}()",
                lambda: f"({a('bayt')} {r.choice('+-*|')} {a(r.choice(['tam8', 'tam16', 'doğal32']))})",
                lambda: (lambda u: f"({a(('dizi', u))}.bul({a(u)}) ?? {a('tam')})")(esitlenen()),
                lambda: f"({a('metin')}.tam() yakala _ => {a('tam')})",
                lambda: f"({a(('?', 'Nokta'))}?.x ?? {a('tam')})",
                lambda: f"({a('ondalık')}.yuvarla())",
            ]
        if t in DAR:
            w = r.choice(["tam", *DAR])
            return [
                lambda: f"({a(t)} {r.choice('&|^')} {a(t)})",
                lambda: f"(~{a(t)})",
                lambda: f"({a(t)} >> {r.choice(['1', '9', '63', '70'])})",
                lambda: f"{a(t)}.sarmalı{r.choice(['Topla', 'Çıkar', 'Çarp'])}({a(t)})",
                lambda: f"{a(t)}.{r.choice(['doyumluTopla', 'doyumluÇıkar'])}({a(t)})",
                lambda: f"{a(t)}.{r.choice(['sarmalıKaydır', 'bitDöndürSola', 'bitDöndürSağa'])}({a('tam')} & 63)",
                lambda: f"{a(t)}.baytlarıÇevir()",
                lambda: f"({a(t)} {r.choice(['+', '*', '%', '/'])} {a(t)}).{t}()",
                lambda: f"{a(w)}.sarmalı{CEVIR[t]}()",
                lambda: f"{a(w)}.{t}()",
                lambda: f"{r.choice(['enBüyük', 'enKüçük'])}({a(t)}, {a(t)})",
            ] * 2
        if t == "para":
            return [
                lambda: f"({a('para')} {r.choice('+-%')} {a('para')})",
                lambda: f"({a('para')} * {a('tam')})",
                lambda: f"{a('para')}.{r.choice(['çarp', 'böl'])}({a(r.choice(['ondalık', 'tam']))})",
                lambda: f"{a('para')}.paylaştır({a('tam')} % 4 + 1)[0]",
                lambda: f"{a(('dizi', 'para'))}.toplam()",
                lambda: f"({a('metin')}.para() yakala _ => {a('para')})",
                lambda: f"({a(('dizi', 'para'))}.enBüyük())",
                lambda: f"{r.choice(['enBüyük', 'enKüçük'])}({a('para')}, {a('para')})",
            ]
        if t == "ondalık":
            return [
                lambda: f"({a('para')} / {a('para')})",
                lambda: f"{a(r.choice(list(DAR)))}.ondalık()",
                lambda: f"({a('ondalık')} {r.choice('+-*/')} {a('ondalık')})",
                lambda: f"{a('Nokta')}.y",
                lambda: f"{a('tam')}.ondalık()",
                lambda: f"{a(('dizi', 'ondalık'))}.toplam()",
                lambda: f"{r.choice(['enBüyük', 'enKüçük'])}({a('ondalık')}, {a('ondalık')})",
            ]
        if t == "metin":
            return [
                lambda: f"{a(herhangi())}.metin()",
                lambda: f"{a(r.choice(list(DAR)))}.{r.choice(['onaltılı()', 'ikili(9)'])}",
                lambda: f"({a('metin')} + {a('metin')})",
                lambda: (lambda v: '"<{' + r.choice(v)[0] + '}|{' + r.choice(v)[0] + '}>"' if v else a("metin"))(s.gorunen()),
                lambda: f"{a('Sesli')}.ses({a('tam')})",
                lambda: f"{a('Nokta')}.kendisi().ad",
                lambda: f"{a(('dizi', herhangi()))}.birleştir(\",\")",
                lambda: f"({a(('?', 'Sesli'))}?.ses(1) ?? \"-\")",
                lambda: f"(at({r.randint(0, 4)}, {a('metin')}) yakala h => h.mesaj())",
                lambda: f"(genelAt({r.randint(0, 6)}, {a('metin')}) yakala h => (h.neden()?.mesaj() ?? h.mesaj()))",
            ]
        if t == "mantık":
            esit = lambda: (lambda u: f"({a(u)} {r.choice(['==', '!='])} {a(u)})")(esitlenen())
            return [
                esit, esit, esit,
                lambda: f"({a('mantık')} {r.choice(['ve', 'veya'])} {a('mantık')})",
                lambda: f"(değil {a('mantık')})",
                lambda: f"({a('tam')} < {a('tam')})",
                lambda: f"({a(r.choice(['tam', *DAR]))} {r.choice(['<', '<=', '>', '>=', '==', '!='])} {a(r.choice(['tam', *DAR]))})",
                lambda: f"({a('metin')} < {a('metin')})",
                lambda: (lambda u: f"{a(('dizi', u))}.içerir({a(u)})")(esitlenen()),
                lambda: (lambda u: f"{a(('dizi', u))}.{r.choice(['varMı', 'hepsiMi'])}({s.isimsiz([('x', u)], 'mantık', d)})")(herhangi()),
                lambda: f"{a(('harita', 'tam', herhangi()))}.içerir({a('tam')})",
                lambda: f"({a(('?', herhangi()))} == yok)",
                lambda: f"{a(('dizi', herhangi()))}.boşMu()",
            ]
        if t[0] == "?":
            u = t[1]
            return [
                lambda: f"belki({a('mantık')}, {a(u)})",
                lambda: f"{a(('dizi', u))}.al({a('tam')})",
                *([lambda: f"{a('metin')}.bul({a('metin')})", lambda: (lambda w: f"{a(('dizi', w))}.bul({a(w)})")(esitlenen())] if u == "tam" else []),
                lambda: f"{a(('harita', 'metin', u))}.al({a('metin')})",
                lambda: f"(at({r.randint(0, 4)}, {a(u)}) yakala _ => yok)",
            ] * 2 + ([lambda: f"{a(('?', 'Nokta'))}?.kendisi()"] if u == "Nokta" else []) + (
                [lambda: f"{a(('?', 'Nokta'))}?.ad", lambda: f"{a('Kap')}.s"] if u == "metin" else [])
        if t[0] == "dizi":
            u = t[1]
            w = herhangi()
            sabit = [lambda: f"{a(('sdizi', u, r.randint(1, 3)))}.dizi()"] * 3 if u in DAR or u in ("tam", "Baş") or u[0] == "sdizi" else []
            if u == "bayt":
                sabit += [lambda: f"{a('Baş')}.baytlar()", lambda: f"({a(('?', 'Baş'))}?.baytlar() ?? [])"] * 2
            return sabit + [
                lambda: f"{a(('dizi', w))}.dönüştür({s.isimsiz([('x', w)], u, d)})",
                lambda: f"{a(t)}.süz({s.isimsiz([('x', u)], 'mantık', d)})",
                lambda: f"({a(t)} + {a(t)})",
                lambda: f"{a(t)}.dilim(0, 1)" if r.random() < 0.3 else f"{a(t)}.kopya()",
                lambda: f"{a(('harita', 'metin', u))}.değerler()",
            ] * 2 + ([lambda: f"{a(('harita', u, w))}.anahtarlar()"] if u in ("tam", "metin", "mantık", "bayt", "doğal64") else []) + (
                [lambda: f"(0..{r.randint(0, 4)})", lambda: f"{a('Kap')}.d"] if u == "tam" else [])
        if t[0] == "sdizi":
            return [lambda: f"{a(t)}.kopya()", lambda: f"{a(('sdizi', t, 2))}[{r.choice(['0', '-1'])}]"] * 2
        if t[0] == "harita":
            return [lambda: f"{a(t)}.kopya()"]
        if t == "Nokta":
            return [lambda: f"{a('Nokta')}.{r.choice(['kendisi()', 'kopya()'])}", lambda: f"({a('Kap')}.n ?? {a('Nokta')})"]
        if t == "Şekil":
            return [lambda: f"{a('Kap')}.ş"]
        if t == "Baş":
            return [lambda: f"{a('Baş')}.kopya()", lambda: f"(Baş.baytlardan({a(('dizi', 'bayt'))}) ?? {a('Baş')})",
                    lambda: f"{a(('sdizi', 'Baş', 2))}[{a('doğal64')} & 1]"]
        return []

    def degisken(s, t, ek=True):
        a = s.ad()
        s.y(f"değişken {a}: {s.yaz(t)} = {s.ifade(t)}")
        s.kap[-1].append((a, t, True))
        return a

    def blok(s, n, ek=()):
        s.ic += 1
        s.kap.append(list(ek))
        for _ in range(n):
            s.deyim()
        for a, _, _ in s.kap[-1][-1:]:
            s.y(f"yaz({a})")
        if not s.sat[-1].strip() or s.sat[-1].endswith(("ise", "içinde", "=>", "yoksa")):
            s.y("yaz(0)")
        s.kap.pop()
        s.ic -= 1

    def deyim(s):
        r, x = s.r, s.r.random()
        yer = [(a, t) for a, t, yz in s.gorunen() if yz]
        if x < 0.2 or not yer:
            s.degisken(s.tip())
        elif x < 0.32:
            s.y(f"yaz({s.ifade(s.tip())})")
        elif x < 0.62:
            s.yazma(*r.choice(yer))
        elif x < 0.7 and s.ic < 4:
            t = ("dizi", s.tip(1))
            a = s.ad()
            v = [b for b, u in yer if u[0] in ("dizi", "sdizi")]
            if v and r.random() < 0.4:
                b = r.choice(v)
                t = dict(yer)[b]
                s.y(f"her değiştir {a} {b} içinde")
                gizle = s.kap
                s.kap = [[e for e in k if e[0] != b] for k in s.kap]
                s.blok(r.randint(1, 2), [(a, t[1], True)])
                s.kap = gizle
            else:
                s.y(f"her {a} {s.ifade(t)} içinde")
                s.blok(r.randint(1, 2), [(a, t[1], False)])
            s.y("son")
        elif x < 0.76 and s.ic < 4:
            t = ("harita", r.choice(["tam", "metin", "bayt"]), s.tip(1))
            a, b = s.ad(), s.ad()
            s.y(f"her {a}, {b} {s.ifade(t)} içinde")
            s.blok(1, [(a, t[1], False), (b, t[2], False)])
            s.y("son")
        elif x < 0.84 and s.ic < 4:
            v = [(a, t) for a, t in yer if t[0] == "?"]
            if v and r.random() < 0.6:
                a, t = r.choice(v)
                s.y(f"eğer {a} != yok ise")
                s.blok(1, [(a, t[1], True)])
            else:
                s.y(f"eğer {s.ifade('mantık')} ise")
                s.blok(1)
            if r.random() < 0.3:
                s.y("yoksa")
                s.blok(1)
            s.y("son")
        elif x < 0.92 and s.ic < 4:
            s.esle()
        elif x < 0.95 and s.ic < 4:
            s.odunc(*r.choice(yer))
        else:
            s.yakala()

    def yazma(s, a, t):
        r = s.r
        i = lambda u: s.ifade(u, 1)
        sec = [f"{a} = {s.ifade(t)}"]
        if t == "tam":
            sec += [f"{a} {r.choice(['+=', '-=', '*='])} {i('tam')}"]
        if t in DAR:
            sec += [f"{a} {r.choice(['+=', '-=', '&=', '|=', '^='])} {i(t)}", f"{a} {r.choice(['<<=', '>>='])} 1"]
        if t == "metin":
            sec += [f"{a} += {i('metin')}"] * 2
        if t == "Nokta":
            sec += [f"{a}.x += {i('tam')}", f"{a}.artır()", f"{a}.ad = {i('metin')}", f"{a}.ad += {i('metin')}"]
        if t == "Kap":
            sec += [f"{a}.d.ekle({i('tam')})", f"{a}.h[\"k\"] = {i('tam')}", f"{a}.ş = {i('Şekil')}", f"{a}.n = {i(('?', 'Nokta'))}", f"yaz({a}.ekle(1))",
                    f"{a}.n?.artır()", f"{a}.ş.artır()", f"{a}.h[\"a\"] += 1", f"yaz_(değiştir {a}.s, {i(('?', 'metin'))})"]
        if t == "Sesli":
            sec += [f"{a}.artır()"] * 2
        if t == "Baş":
            sec += [f"{a}.a = {i('tam16')}", f"{a}.b.v = {i('mantık')}", f"{a}.b.a = 15", f"{a}.d[{i('tam')} % 2] = {i('doğal32')}", f"{a}.artır()",
                    f"{a}.e = {i(('sdizi', 'bayt', 2))}", f"yaz(yaz_(değiştir {a}.d, {i(('sdizi', 'doğal32', 2))}))", f"yaz({a} == {i('Baş')}, {a}.baytlar())"]
        if t[0] == "dizi":
            u = t[1]
            e = [f"{a}.ekle({i(u)})", f"{a}[0] = {i(u)}", f"{a}.araya(0, {i(u)})", f"{a}.ekleHepsi({i(t)})", f"{a}.ters()", f"{a} += {i(t)}",
                 f"{a}.temizle()", f"yaz(yaz_(değiştir {a}[0], {i(u)}))", f"yaz({a}.çıkar())", f"yaz({a}.sil(-1))",
                 f"{a}.sırala({s.isimsiz([('a', u), ('b', u)], 'mantık', 1)})", f"{a}.herBiri(fonksiyon(e: {s.yaz(u)})\n        yaz(e)\n    son)"]
            if u in ("tam", "metin", "ondalık", "para", *DAR):
                e += [f"{a}.sırala()", f"{a}[0] += {i(u)}"]
            if u in ("Nokta", "Sesli", "Şekil", "Baş"):
                e += [f"{a}[-1].artır()"]
            if u[0] == "dizi":
                e += [f"{a}[0].ekle({i(u[1])})", f"{a}[0][0] = {i(u[1])}"]
            sec += e
        if t[0] == "sdizi":
            u, k = t[1], r.choice(["0", "-1", str(t[2] - 1), f"({i('tam')} % {t[2]})"])
            sec += [f"{a}[{k}] = {i(u)}", f"yaz(yaz_(değiştir {a}[{k}], {i(u)}))", f"yaz({a}.uzunluk(), {a}.bul({i(u)}), {a} == {i(t)})"] * 2
            if u == "Baş":
                sec += [f"{a}[{k}].artır()", f"{a}[{k}].u = {i('doğal32')}"] * 2
            elif u[0] != "sdizi":
                sec += [f"{a}[{k}] += {i(u)}", f"{a}[{k}] -= {i(u)}"]
            else:
                sec += [f"{a}[{k}][0] = {i(u[1])}"] * 2
        if t[0] == "harita":
            k = i(t[1])
            sec += [f"{a}[{k}] = {i(t[2])}", f"yaz({a}.sil({k}))", f"{a}.temizle()", f"yaz(yaz_(değiştir {a}[{k}], {i(t[2])}))"]
            if t[2][0] == "dizi":
                sec += [f"{a}[{k}].ekle({i(t[2][1])})"]
            if t[2] in ("Nokta", "Sesli", "Şekil", "Baş"):
                sec += [f"{a}[{k}].artır()"]
        if t[0] == "?" and t[1] in ("Nokta", "Sesli", "Şekil", "Baş"):
            sec += [f"{a}?.artır()"]
        if t[0] == "?" and t[1][0] == "dizi":
            sec += [f"{a}?.ekle({i(t[1][1])})"]
        if t[0] == "cevap":
            sec += [f"{a}.çevir({i(t[1])})", f"yaz({a}.dolaylı({i(t[1])}))"]
        if t[0] == "çift":
            sec += [f"{a}.a = {i(t[1])}", f"yaz(yaz_(değiştir {a}.b, {i(t[2])}))"]
        s.y(r.choice(sec))

    def odunc(s, a, t):
        """`değiştir k = yer`: ödünç sürerken kök başka yoldan kullanılmaz."""
        r, k = s.r, s.ad()
        yer = {"dizi": f"{a}[{r.choice(['0', '-1'])}]", "sdizi": f"{a}[{r.choice(['0', '-1'])}]", "harita": f"{a}[{s.ifade(t[1], 1)}]", "çift": f"{a}.b"}.get(t[0]) if isinstance(t, tuple) else None
        yer, u = (yer, t[2] if t[0] in ("harita", "çift") else t[1]) if yer and r.random() < 0.7 else (a, t)
        s.y("eğer doğru ise")
        s.ic += 1
        s.y(f"değiştir {k} = {yer}")
        s.ic -= 1
        gizle = s.kap
        s.kap = [[e for e in b if e[0] != a] for b in s.kap]
        s.blok(r.randint(1, 2), [(k, u, True)])
        s.kap = gizle
        s.y("son")

    def esle(s):
        r = s.r
        t = r.choice(["Renk", "Şekil", "Şekil", "tam", "metin", "Eh", "cevap"])
        if t == "cevap":
            u = s.tip(1)
            a, b, c, m = s.ad(), s.ad(), s.ad(), s.ad()
            s.y(f"eşle {s.ifade(('cevap', u))}")
            s.ic += 1
            s.y(f"Var({a}) =>")
            s.blok(1, [(a, u, False)])
            if r.random() < 0.5:
                s.y(f"İki({c}, {b}, {m}) =>")
                s.blok(1, [(c, "tam", False), (m, "metin", False), (b, u, False)])
            s.y("yoksa => yaz(0)")
            s.ic -= 1
            s.y("son")
            return
        if t == "Eh":
            u = s.tip(1)
            a, b = s.ad(), s.ad()
            s.y(f"eşle {r.choice(['at', 'genelAt'])}({r.randint(0, 6)}, {s.ifade(u)})")
            s.ic += 1
            s.y(f"Tamam({a}) =>")
            s.blok(1, [(a, u, False)])
            s.y(f"Hatalı({b}) => yaz({b}.mesaj())")
            s.ic -= 1
            s.y("son")
            return
        s.y(f"eşle {s.ifade(t)}")
        s.ic += 1
        k = {
            "Renk": [("Renk.Kırmızı", []), ("Renk.Mavi", [])],
            "Şekil": [("Boş", []), ("Daire", ["ondalık", "tam"]), ("Öbek", [("dizi", "Şekil"), ("?", "metin")]), ("Düğüm", ["tam", ("?", "Şekil")])],
            "tam": [("0..3", []), ("7", [])],
            "metin": [('"a", ""', []), ('"12"', [])],
        }[t]
        for ad, al in r.sample(k, r.randint(1, len(k))):
            ek = [(s.ad(), u, False) for u in al]
            s.y(ad.replace("Renk.", "") + (f"({', '.join(e[0] for e in ek)})" if ek else "") + " =>")
            s.blok(1, ek)
        s.y("yoksa =>")
        s.blok(1)
        s.ic -= 1
        s.y("son")

    def yakala(s):
        """Çok kollu `yakala`: tipli hata ve genel `Hata` kalıpları."""
        r, t, a, h = s.r, s.tip(1), s.ad(), s.ad()
        genel = r.random() < 0.6
        n = r.randint(0, 6 if genel else 4)
        s.y(f"değişken {a}: {s.yaz(t)} = {'genelAt' if genel else 'at'}({n}, {s.ifade(t)}) yakala {h}")
        s.ic += 1
        o = "Eh." if genel else ""
        kol = [("Kötü", ["tam", "metin"]), ("Çok", [("dizi", "tam"), "metin", "tam"]), ("Yalın", []), ("İç", ["Yh"])]
        if genel:
            kol = [(o + k, u) for k, u in kol] + [("Eh", ["Eh"]), ("Yh", ["Yh"])]
        for k, us in r.sample(kol, r.randint(1, 3)):
            ek = [(s.ad(), u, False) for u in us]
            s.kap.append(ek)
            g = s.ifade(t, 1)
            s.kap.pop()
            gor = " + ".join(f"{e[0]}.{'mesaj' if e[1] in ('Eh', 'Yh') else 'metin'}()" for e in ek) or '"-"'
            s.y(k + (f"({', '.join(e[0] for e in ek)})" if ek else "") + f" => not({gor}, {g})")
        s.y(f"yoksa => {s.ifade(t, 1)}")
        s.ic -= 1
        s.y("son")
        s.kap[-1].append((a, t, True))

    def program(s):
        r = s.r
        kures = r.random() < 0.5
        if kures:
            for _ in range(r.randint(1, 3)):
                s.degisken(s.tip())
        s.y("fonksiyon ana() fırlatır Hata")
        s.hatali = True
        s.ic += 1
        for _ in range(r.randint(1, 3)):
            s.degisken(s.tip())
        for _ in range(r.randint(1, 4)):
            s.deyim()
        for a, _, _ in s.kap[-1]:
            s.y(f"yaz({a})")
        s.ic -= 1
        s.y("son")
        s.y("dene ana()")
        tip = "".join(f"fonksiyon {a}(x: {t}) -> {t}\n    döndür x\nson\n" for t, a in s.tipler.items())
        return BAS + tip + "\n".join(s.sat) + "\n"


def bir(a):
    d, tohum, i = a
    src = U(random.Random(f"{tohum}-{i}")).program()
    f = os.path.join(d, f"t{i}.ent")
    open(f, "w").write(src)

    def kos(c, **k):
        try:
            return subprocess.run(c, capture_output=True, timeout=10, **k)
        except subprocess.TimeoutExpired:
            return None

    dn = kos([E, "denetle", "--json", f])
    if dn is None or dn.returncode:
        kod = re.findall(r'"kod":"([A-Z]\d+)"', (dn.stdout + dn.stderr).decode()) if dn else ["süre"]
        # İç hata denetçinin kusurudur, atlanmaz.
        ic = dn is not None and (b"panicked" in dn.stderr or dn.returncode not in (1,))
        return i, "denetçi çöktü" if ic else "red", kod[:1], src
    vm = kos([E, f])
    p = f[:-4]
    b = kos([E, "derle", f, "-o", p], env=ENV)
    if vm is None and re.search(r"\b(\w+) \+= .*\b\1\b", src[len(BAS) :]):
        return i, "aynı (atlandı: kendini katlayan metin)", [], src
    if vm is None or b is None:
        return i, "süre", [], src
    if b.returncode:
        m = re.search(rb"desteklemiyor: (.*)|panicked at (.*)|(.*hata.*)", b.stderr)
        return i, "Y001", [m.group(0).decode()[-110:] if m else b.stderr[-200:].decode()], src
    y = kos([p])
    os.remove(p)
    if y is None:
        return i, "yerel süre", [], src
    # Derleme uyarıları karşılaştırılır; başarı satırı yalnız `derle`dedir.
    uyari, n = re.subn(rb"derlendi: [^\n]* \(\d+ KB\)\n\Z", b"", b.stderr)
    assert n == 1, b.stderr
    if (vm.returncode, vm.stdout, vm.stderr) != (y.returncode, y.stdout, uyari + y.stderr):
        g = [x.decode(errors="replace")[-160:] for x in (vm.stdout, y.stdout, vm.stderr, uyari + y.stderr)]
        return i, "FARK", [f"{vm.returncode} {y.returncode}", *g], src
    os.remove(f)
    return i, {0: "aynı", 1: "aynı (hata)", 101: "aynı (panik)"}.get(vm.returncode, "aynı?"), [], src


def main():
    n, tohum = int(sys.argv[1]), sys.argv[2]
    say, red, ne = collections.Counter(), collections.Counter(), collections.defaultdict(list)
    sakla, sabit, yerlesim = os.environ.get("SAKLA"), 0, 0
    with tempfile.TemporaryDirectory() as d, ThreadPoolExecutor(int(os.environ.get("IS") or os.cpu_count())) as h:
        for i, s, x, src in h.map(bir, ((d, tohum, i) for i in range(n))):
            say[s] += 1
            sabit += s.startswith("aynı") and bool(re.search(r", \d>", src[len(BAS):]))
            yerlesim += s.startswith("aynı") and "Baş" in src[len(BAS):]
            if s == "red":
                red[x[0] if x else "?"] += 1
            elif not s.startswith("aynı"):
                ne[(s, x[0] if x and s == "Y001" else "")].append((i, x, src))
    print(f"{n} program:", dict(say), f"sabit boylu dizi geçen: {sabit}, yerleşimli yapı geçen: {yerlesim}")
    print("reddedilenler:", dict(red.most_common(12)))
    for (s, m), xs in sorted(ne.items(), key=lambda k: -len(k[1])):
        print(f"--- {s} {m} ×{len(xs)}: {[i for i, _, _ in xs[:8]]}")
        for i, x, src in xs[:3]:
            if s != "Y001":
                print("   ", i, x)
        if sakla:
            for i, _, src in xs[:8]:
                open(f"{sakla}/tb-{tohum}-{i}.ent", "w").write(src)
    sys.exit(1 if ne else 0)


if __name__ == "__main__":
    main()
