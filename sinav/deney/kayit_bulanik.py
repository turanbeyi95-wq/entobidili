#!/usr/bin/env python3
"""`Kaydedilebilir` ve `json.yaz`/`json.oku` (öneri 022): rastgele tipler, rastgele (çoğu bozuk) JSON; sanal makine = yerel = model.

  python3 sinav/deney/kayit_bulanik.py 40 <tohum>            # 40 program, her birinde 6-10 tip ve 150 metin
  python3 sinav/deney/kayit_bulanik.py --ikili 40 <tohum>    # aynı tipler, veritabanının ikili biçimi (standart/iç/ikili)

- Geçerli metin: `yaz(oku(m))` modelin metniyle aynı (varsayılanlar, atlanan alanlar, sıra); `oku(yaz(x)) == x`, girintili yazımda da.
- Uymayan metin: iletinin tamamı (yer ve açıklama) modelinkiyle aynı.
- Alan ve tip adları bilerek üretilen gövdenin iç adlarıyla (`o`, `x`, `ad`, `a0`, `T0`) çakıştırılır.
- `zaman.Tarih` tek metindir: başka yazımları okunur, bozuğunun iletisi modelinkiyle aynıdır.
- Yapıya bir de yeni sürüm: alan eklenmiş, sırası değişmiş tip eski kaydı okur.
- İkili biçimde yazılan baytlar da modelinkiyle aynıdır; baytları rastgele bozulmuş kayıt hata ya da değer verir, panik vermez.
"""

import json
import os
import random
import re
import struct
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import tarih_modeli

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))

TAMLAR = {
    "tam": (-(2**63), 2**63 - 1), "tam8": (-128, 127), "tam16": (-(2**15), 2**15 - 1), "tam32": (-(2**31), 2**31 - 1),
    "bayt": (0, 255), "doğal16": (0, 65535), "doğal32": (0, 2**32 - 1), "doğal64": (0, 2**64 - 1),
}  # fmt: skip
ANAHTAR = ["tam", "metin", "mantık", "bayt", "tam8", "doğal64"]
ALANLAR = ["ad", "x", "y", "o", "s", "r", "k", "n", "h", "a0", "a1", "v0", "v1", "not", "şehir", "ölçü", "q", "i", "T0", "a", "alan"]
TIPLER = ["T0", "T1", "O", "Y", "Yazıcı", "Okuyucu", "Şehir", "Kitap", "Ğ", "KayıtB", "Alan", "Değer", "İl", "Üye"]
DISLAR = ["first_name", "a b", 'ğ"x', "{x}", "\\n", "\n", "sınıf-1", "a.b", "yapı", "olarak", "Kod"]
DURUMLAR = ["Boş", "Dolu", "Yarım", "Çok", "İki", "Ad", "T"]


class Hata(Exception):
    def __init__(self, aciklama, yol=""):
        self.aciklama, self.yol = aciklama, yol

    def ileti(self):
        return f"{self.yol}: {self.aciklama}" if self.yol else self.aciklama


class yolda:
    """`with yolda(adım)`: içteki hatanın yoluna adım eklenir."""

    def __init__(self, adim):
        self.adim = adim

    def __enter__(self):
        pass

    def __exit__(self, t, h, _):
        if isinstance(h, Hata):
            h.yol = self.adim + ("" if not h.yol or h.yol[0] == "[" else ".") + h.yol


# ---- metni soldan sağa okuyan model ----

SAYI = re.compile(r"-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?")
TAM = re.compile(r"-?(0|[1-9][0-9]*)")
KACIS = {'"': '"', "\\": "\\", "/": "/", "b": "\b", "f": "\f", "n": "\n", "r": "\r", "t": "\t"}


class Oku:
    def __init__(self, m):
        self.m, self.i, self.derin = m, 0, 0

    def boz(self, aciklama, i=None):
        raise Hata(f"JSON hatası ({(self.i if i is None else i) + 1}. harf): {aciklama}")

    def bak(self):
        while self.i < len(self.m) and self.m[self.i] in " \n\t\r":
            self.i += 1
        return self.m[self.i] if self.i < len(self.m) else ""

    def bekle(self, c):
        if self.bak() != c:
            self.boz(f"'{c}' bekleniyordu")
        self.i += 1

    def kelime(self, k):
        for c in k:
            if self.m[self.i : self.i + 1] != c:
                self.boz(f"'{k}' bekleniyordu")
            self.i += 1

    def ogeler(self, kapanis):
        """Her öğenin başında durur; ayraçları kendisi geçer."""
        if self.derin == 1000:
            self.boz("iç içe dizi ya da nesne çok derin (en çok 1000 düzey)")
        self.derin += 1
        self.i += 1
        ilk = True
        while self.bak() != kapanis:
            if not ilk:
                if self.bak() != ",":
                    self.boz(f"'{kapanis}' bekleniyordu")
                self.i += 1
                self.bak()
            ilk = False
            yield
        self.i += 1
        self.derin -= 1

    def alanlar(self):
        for _ in self.ogeler("}"):
            if self.bak() != '"':
                self.boz("alan adı (tırnaklı metin) bekleniyordu")
            ad = self.metin()
            self.bekle(":")
            yield ad

    def onalti(self):
        for j in range(4):
            c = self.m[self.i + j : self.i + j + 1]
            if not c:
                self.i += j
                self.boz("\\u kaçışı yarım kaldı")
            if c not in "0123456789abcdefABCDEF":
                self.i += j
                self.boz("\\u kaçışında geçersiz onaltılık rakam")
        self.i += 4
        return int(self.m[self.i - 4 : self.i], 16)

    def metin(self):
        self.i += 1
        s = ""
        while True:
            if self.i >= len(self.m):
                self.boz("metin kapatılmadı")
            c = self.m[self.i]
            self.i += 1
            if c == '"':
                return s
            if ord(c) < 32:
                self.boz(f"metin içinde kaçışsız denetim karakteri (kod {ord(c)}); \\n, \\t ya da \\u00XX yazın")
            if c != "\\":
                s += c
                continue
            if self.i >= len(self.m):
                self.boz("kaçış yarım kaldı")
            e, bas = self.m[self.i], self.i - 1
            self.i += 1
            if e == "u":
                k = self.onalti()
                if 0xD800 <= k < 0xDC00 and self.m[self.i : self.i + 2] == "\\u":
                    self.i += 2
                    alt = self.onalti()
                    if 0xDC00 <= alt < 0xE000:
                        k = 0x10000 + ((k & 0x3FF) << 10 | alt & 0x3FF)
                if 0xD800 <= k < 0xE000:
                    y = self.m[bas : self.i]
                    self.boz(f"eşi olmayan UTF-16 vekili '{y}' (geçerli çift: \\ud800-\\udbff ardından \\udc00-\\udfff)", bas)
                s += chr(k)
            elif e in KACIS:
                s += KACIS[e]
            else:
                self.boz(f"geçersiz kaçış '\\{e}'")

    def sayi(self):
        y = re.compile(r"[-+.eE0-9]*").match(self.m, self.i).group()
        if not y:
            self.boz(f"beklenmeyen karakter '{self.m[self.i]}'")
        if not SAYI.fullmatch(y):
            self.boz(f"geçersiz sayı '{y}' (JSON: baştaki sıfır, sondaki nokta ve '+' işareti yazılmaz)")
        self.i += len(y)
        return y

    def ondalik(self, y):
        if abs(float(y)) == float("inf"):
            self.boz(f"sayı ondalık sınırını aşıyor '{y}'")
        return float(y)

    def deger(self):
        """Tipe bakmadan bir değer (`json.çözümle`): (türünün adı, değeri)."""
        c = self.bak()
        if not c:
            self.boz("değer bekleniyordu, metin bitti")
        if c == "{":
            s = {}
            for ad in self.alanlar():
                s[ad] = self.deger()[1]
            return "nesne", s
        if c == "[":
            return "dizi", [self.deger()[1] for _ in self.ogeler("]")]
        if c == '"':
            return "metin", self.metin()
        if c in "tfn":
            k, x = {"t": ("true", True), "f": ("false", False), "n": ("null", None)}[c]
            self.kelime(k)
            return ("yok (null)" if x is None else k), x
        return "sayı", SayiMetni(self.ondalik(self.sayi()))

    def baska(self, beklenen):
        c = self.bak()
        ne = "dizi" if c == "[" else "nesne" if c == "{" else self.deger()[0]
        raise Hata(f"{beklenen} bekleniyordu, {ne} bulundu")

    def tur(self, c, beklenen):
        if self.bak() != c:
            self.baska(beklenen)


def tam_sayi(y, tip):
    alt, ust = TAMLAR[tip]
    if TAM.fullmatch(y) and alt <= int(y) <= ust and not (alt == 0 and y[0] == "-" and tip == "doğal64"):
        return int(y)
    raise Hata(("tam sayı" if tip == "tam" else f"{alt} ile {ust} arasında tam sayı") + f" bekleniyordu, {y} bulundu")


# ---- tipler: ad(), oku(o), yaz(x) ----


def tutar(y):
    """`metin.para()`: kuruş sayısı."""
    m = re.fullmatch(r"([-+]?)([0-9]+)(?:[.,]([0-9]{1,2}))?\s*(?:TL)?", y.strip())
    k = m and int(m[2] + ((m[3] or "") + "00")[:2]) * (-1 if m[1] == "-" else 1)
    if not m or not -(2**63) <= k < 2**63:
        raise Hata(f"en çok iki ondalık basamaklı tutar bekleniyordu, {y} bulundu")
    return k


def para_yaz(k):
    return f"{'-' if k < 0 else ''}{abs(k) // 100}.{abs(k) % 100:02}"


class Tutar(str):
    """JSON'a tırnaksız yazılan tutar."""


class Yalin:
    def __init__(self, ad):
        self.ad = ad

    def oku(self, o):
        c = o.bak()
        if self.ad == "metin":
            o.tur('"', "metin")
            return o.metin()
        if self.ad == "mantık":
            if not c or c not in "tf":
                o.baska("true ya da false")
            o.kelime("true" if c == "t" else "false")
            return c == "t"
        if not c or c not in "-0123456789":
            o.baska({"ondalık": "sayı", "para": "tutar"}.get(self.ad, "tam sayı"))
        y = o.sayi()
        if self.ad == "para":
            return tutar(re.sub(r"(\.[0-9]{2}[0-9]*?)0+$", r"\1", y))
        return o.ondalik(y) if self.ad == "ondalık" else tam_sayi(y, self.ad)

    def anahtar(self, k):
        if self.ad == "metin":
            return k
        with yolda(f"[{k}]"):
            if self.ad != "mantık":
                return tam_sayi(k, self.ad)
            if k not in ("true", "false"):
                raise Hata("true ya da false bekleniyordu")
            return k == "true"

    def json(self, x):
        if self.ad == "ondalık":
            return SayiMetni(x)
        return Tutar(para_yaz(x)) if self.ad == "para" else x

    def rastgele(self, r, d):
        if self.ad == "metin":
            return "".join(r.choice(["a", "ğ", " ", '"', "\\", "\n", "😀", "\x01", "{"]) for _ in range(r.choice([0, 1, 1, 3])))
        if self.ad == "mantık":
            return r.random() < 0.5
        if self.ad == "ondalık":
            return r.choice([0.0, 1.0, -2.5, 0.1, 1e300, 1e16, 5e-324, 123456789.125, r.uniform(-1e3, 1e3)])
        if self.ad == "para":
            return r.choice([0, 5, -5, 124990, r.randint(-(10**9), 10**9), 2**63 - 1, -(2**63)])
        alt, ust = TAMLAR[self.ad]
        return r.choice([alt, ust, 0, 1, r.randint(alt, ust)])

    def sabit(self, x):
        if self.ad == "metin":
            return '"' + x.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("{", "\\{").replace("\x01", "\\u{1}") + '"'
        if self.ad == "mantık":
            return "doğru" if x else "yanlış"
        if self.ad == "tam" and x == -(2**63):
            return "(-9223372036854775807 - 1)"
        if self.ad == "para":
            return f"({'(-9223372036854775807 - 1)' if x == -(2**63) else x} * 0.01<TL>)"
        return repr(x) if self.ad != "ondalık" or "e" not in repr(x) else repr(x).replace("e+", "e")


class Tarih:
    """`zaman.Tarih`: tek metin."""

    ad = "zaman.Tarih"

    def coz(self, m):
        x, ileti = tarih_modeli.oku(m)
        if ileti:
            raise Hata(ileti)
        return x

    def oku(self, o):
        return self.coz(Yalin("metin").oku(o))

    def json(self, x):
        return tarih_modeli.iso(x)

    def rastgele(self, r, d):
        return tarih_modeli.rastgele(r)

    def sabit(self, x):
        return tarih_modeli.sabit(x)


def tarih_boz(r, m):
    """Metin tarihse başka yazımı ya da bozuğu; değilse kendisi."""
    x, ileti = tarih_modeli.oku(m)
    return m if ileti or r.random() < 0.4 else tarih_modeli.yazim(r, x)


class SayiMetni(float):
    """Ondalığın Entobi'nin yazdığı biçimi: tam olan değer `1`, ötekiler en kısa yazım."""


class Belki:
    def __init__(self, t):
        self.t, self.ad = t, t.ad + "?"

    def oku(self, o):
        if o.bak() == "n":
            o.kelime("null")
            return None
        return self.t.oku(o)

    def json(self, x):
        return None if x is None else self.t.json(x)

    def rastgele(self, r, d):
        return None if d <= 0 or r.random() < 0.3 else self.t.rastgele(r, d - 1)

    def sabit(self, x):
        return "yok" if x is None else self.t.sabit(x)


class Dizi:
    def __init__(self, t, n=0):
        self.t, self.n = t, n
        self.ad = f"dizi<{t.ad}, {n}>" if n else f"dizi<{t.ad}>"

    def oku(self, o):
        o.tur("[", "dizi")
        l = []
        for _ in o.ogeler("]"):
            with yolda(f"[{len(l)}]"):
                l.append(self.t.oku(o))
        if self.n and len(l) != self.n:
            raise Hata(f"{self.n} öğeli dizi bekleniyordu, {len(l)} öğe bulundu")
        return l

    def json(self, x):
        return [self.t.json(y) for y in x]

    def rastgele(self, r, d):
        return [self.t.rastgele(r, d - 1) for _ in range(self.n or (0 if d <= 0 else r.choice([0, 1, 2, 3])))]

    def sabit(self, x):
        return "[" + ", ".join(map(self.t.sabit, x)) + "]"


class Harita:
    def __init__(self, k, t):
        self.k, self.t, self.ad = k, t, f"harita<{k.ad}, {t.ad}>"

    def oku(self, o):
        o.tur("{", "nesne")
        s = {}
        for y in o.alanlar():
            k = self.k.anahtar(y)
            if k in s:
                raise Hata("bu anahtar iki kez verilmiş", f"[{yer(k)}]")
            with yolda(f"[{yer(k)}]"):
                s[k] = self.t.oku(o)
        return s

    def json(self, x):
        return {json_anahtar(k): self.t.json(v) for k, v in x.items()}

    def rastgele(self, r, d):
        return {} if d <= 0 else {self.k.rastgele(r, 0): self.t.rastgele(r, d - 1) for _ in range(r.choice([0, 1, 2]))}

    def sabit(self, x):
        return "[" + (", ".join(f"{self.k.sabit(k)}: {self.t.sabit(v)}" for k, v in x.items()) or ":") + "]"


class DisAd(str):
    """`ic: tip olarak "dış"`: değeri verideki ad, `ic` programdaki."""


def ic(ad):
    return getattr(ad, "ic", ad)


def olarak(ad):
    return " olarak " + Yalin("metin").sabit(ad) if isinstance(ad, DisAd) else ""


def disla(r, adlar):
    """Bazılarına dış ad: başka bir ad ya da iki alanın adları yer değiştirmiş."""
    dis = r.sample(DISLAR, len(DISLAR))
    if len(adlar) > 1 and r.random() < 0.15:
        yeni = [adlar[1], adlar[0], *adlar[2:]]
    else:
        yeni = [dis.pop() if dis and r.random() < 0.2 else a for a in adlar]
    s = []
    for a, y in zip(adlar, yeni):
        s.append(a if a == y else DisAd(y))
        if a != y:
            s[-1].ic = a
    return s


def yer(k):
    """Hatanın yolunda anahtar Entobi değeridir."""
    return ("doğru" if k else "yanlış") if isinstance(k, bool) else str(k)


def json_anahtar(k):
    return ("true" if k else "false") if isinstance(k, bool) else str(k)


def alanlari_oku(o, alanlar, on=""):
    o.tur("{", "nesne")
    v = {}
    for ad in o.alanlar():
        a = next((a for a in alanlar if a[0] == ad), None)
        if a is None:
            o.deger()
            continue
        if ad in v:
            raise Hata("bu alan iki kez verilmiş", ad)
        with yolda(ad):
            v[ad] = a[1].oku(o)
    s = []
    for ad, t, var in alanlar:
        if ad in v:
            s.append(v[ad])
        elif var is not None:
            s.append(var[0])
        elif isinstance(t, Belki):
            s.append(None)
        else:
            raise Hata("bu alan verilmemiş", ad)
    return tuple(s)


def alan_yaz(alanlar, x):
    return {ad: t.json(y) for (ad, t, _), y in zip(alanlar, x)}


class Yapi:
    def __init__(self, ad):
        self.ad, self.alanlar = ad, []

    def oku(self, o):
        return alanlari_oku(o, self.alanlar)

    def json(self, x):
        return alan_yaz(self.alanlar, x)

    def rastgele(self, r, d):
        return tuple(t.rastgele(r, d - 1) for _, t, _ in self.alanlar)

    def sabit(self, x):
        return f"{self.ad}({', '.join(t.sabit(y) for (_, t, _), y in zip(self.alanlar, x))})"

    def bildir(self):
        return f"yapı {self.ad} uygula Kaydedilebilir\n" + "".join(
            f"    {ic(ad)}: {t.ad}{olarak(ad)}{'' if v is None else ' = ' + t.sabit(v[0])}\n" for ad, t, v in self.alanlar
        ) + "son\n"  # fmt: skip


class Genel(Yapi):
    """`yapı G<T>`: örneğinin alanları T yerine konmuş hâlidir."""

    def __init__(self, ad, kalip, arg):
        self.ad = f"{ad}<{arg.ad}>"
        self.kok = ad
        self.alanlar = [(a, f(arg), None if v is None else (v,)) for a, f, _, v in kalip]

    def sabit(self, x):
        return super().sabit(x).replace(self.ad + "(", self.ad + "(", 1)


class Cesit:
    def __init__(self, ad):
        self.ad, self.durumlar = ad, []

    def oku(self, o):
        c = o.bak()
        adlar = ", ".join(d for d, _ in self.durumlar)
        if c == "{":
            for ad in (alanlar := o.alanlar()):
                break
            else:
                raise Hata("durum adı bekleniyordu, boş nesne bulundu")
        else:
            o.tur('"', "durum adı")
            ad = o.metin()
        d = next((d for d in self.durumlar if d[0] == ad), None)
        if d is None:
            raise Hata(f"'{ad}' diye bir durum yok; olabilecekler: {adlar}")
        if c == '"':
            if d[1]:
                raise Hata("bu durumun alanları verilmemiş", ad)
            return (ad, ())
        if not d[1]:
            raise Hata("bu durumun alanı yok; yalnız adı yazılır", ad)
        with yolda(ad):
            v = alanlari_oku(o, [(a, t, None) for a, t in d[1]])
        for _ in alanlar:
            raise Hata("tek durum bekleniyordu, birden çok ad bulundu")
        return (ad, v)

    def json(self, x):
        d = dict(self.durumlar)[x[0]]
        return {x[0]: {a: t.json(y) for (a, t), y in zip(d, x[1])}} if d else x[0]

    def rastgele(self, r, d):
        kisa = [x for x in self.durumlar if not x[1]]
        ad, alanlar = r.choice(kisa if d <= 0 and kisa else self.durumlar)
        return (ad, tuple(t.rastgele(r, d - 1) for _, t in alanlar))

    def sabit(self, x):
        d = dict(self.durumlar)[x[0]]
        return f"{self.ad}.{ic(x[0])}" + (f"({', '.join(t.sabit(y) for (_, t), y in zip(d, x[1]))})" if d else "")

    def bildir(self):
        return f"çeşit {self.ad} uygula Kaydedilebilir\n" + "".join(
            f"    {ic(d)}{'(' + ', '.join(f'{ic(a)}: {t.ad}{olarak(a)}' for a, t in al) + ')' if al else ''}{olarak(d)}\n" for d, al in self.durumlar
        ) + "son\n"  # fmt: skip


# ---- ikili biçim: ağaç ↔ baytlar, ağaç → değer ----
# Ağaç: ("yok",) ("mantık", b) ("tam", n) ("ondalık", x) ("metin", s) ("baytlar", b) ("dizi", [a…]) ("harita", [(a, a)…]) ("yapı", [(ad, a)…]) ("durum", ad, None | [(ad, a)…])


def agac(t, x):
    if isinstance(t, Belki):
        return ("yok",) if x is None else agac(t.t, x)
    if isinstance(t, Tarih):
        return ("metin", tarih_modeli.iso(x))
    if isinstance(t, Yalin) and t.ad == "para":
        return ("metin", para_yaz(x))
    if isinstance(t, Yalin):
        return ({"metin": "metin", "mantık": "mantık", "ondalık": "ondalık"}.get(t.ad, "tam"), x)
    if isinstance(t, Dizi):
        return ("baytlar", bytes(x)) if t.ad == "dizi<bayt>" else ("dizi", [agac(t.t, y) for y in x])
    if isinstance(t, Harita):
        return ("harita", [(agac(t.k, k), agac(t.t, v)) for k, v in x.items()])
    if isinstance(t, Yapi):
        return ("yapı", [(ad, agac(a, y)) for (ad, a, _), y in zip(t.alanlar, x)])
    al = dict(t.durumlar)[x[0]]
    return ("durum", x[0], [(ad, agac(a, y)) for (ad, a), y in zip(al, x[1])] if al else None)


def baytlari(a):
    def boy(n):
        r = b""
        while n >= 128:
            r += bytes([n % 128 + 128])
            n //= 128
        return r + bytes([n])

    def m(s):
        return boy(len(s.encode())) + s.encode()

    def alan(l):
        return boy(len(l)) + b"".join(m(k) + baytlari(v) for k, v in l)

    tur, *x = a
    if tur == "yok":
        return b"\0"
    if tur == "mantık":
        return b"\2" if x[0] else b"\1"
    if tur == "tam":
        n = x[0]
        return b"\5" + n.to_bytes(8, "little") if n >= 2**63 else b"\4" + boy(-1 - n) if n < 0 else b"\3" + boy(n)
    if tur == "ondalık":
        return b"\6" + struct.pack("<d", x[0])
    if tur == "metin":
        return b"\7" + m(x[0])
    if tur == "baytlar":
        return b"\x08" + boy(len(x[0])) + x[0]
    if tur == "dizi":
        return b"\x09" + boy(len(x[0])) + b"".join(map(baytlari, x[0]))
    if tur == "harita":
        return b"\x0a" + boy(len(x[0])) + b"".join(baytlari(k) + baytlari(v) for k, v in x[0])
    if tur == "yapı":
        return b"\x0b" + alan(x[0])
    return b"\x0c" + m(x[0]) if x[1] is None else b"\x0d" + m(x[0]) + alan(x[1])


def bulunan(a):
    if a[0] == "mantık":
        return "doğru" if a[1] else "yanlış"
    return str(a[1]) if a[0] == "tam" else repr(float(a[1])) if a[0] == "ondalık" else "bayt dizisi" if a[0] == "baytlar" else a[0]


def ister(a, tur, beklenen):
    if a[0] != tur:
        raise Hata(f"{beklenen} bekleniyordu, {bulunan(a)} bulundu")
    return a[1]


def coz_alanlar(l, alanlar):
    v = {}
    for ad, a in l:
        t = next((t for t in alanlar if t[0] == ad), None)
        if t is None:
            continue
        if ad in v:
            raise Hata("bu alan iki kez verilmiş", ad)
        with yolda(ad):
            v[ad] = coz(t[1], a)
    for ad, t, var in alanlar:
        if ad not in v and var is None and not isinstance(t, Belki):
            raise Hata("bu alan verilmemiş", ad)
    return tuple(v[ad] if ad in v else var[0] if var is not None else None for ad, t, var in alanlar)


def coz(t, a):
    if isinstance(t, Belki):
        return None if a[0] == "yok" else coz(t.t, a)
    if isinstance(t, Tarih):
        return t.coz(ister(a, "metin", "metin"))
    if isinstance(t, Yalin):
        if t.ad in ("metin", "mantık"):
            return ister(a, t.ad, t.ad)
        if t.ad == "para":
            return tutar(ister(a, "metin", "tutar"))
        if t.ad == "ondalık":
            if a[0] == "tam" and -(2**53) - 1 <= a[1] <= 2**53:
                return float(a[1])
            return ister(a, "ondalık", "ondalık sayı")
        alt, ust = TAMLAR[t.ad]
        if a[0] == "tam" and alt <= a[1] <= ust:
            return a[1]
        raise Hata(("tam sayı" if t.ad == "tam" else f"{alt} ile {ust} arasında tam sayı") + f" bekleniyordu, {bulunan(a)} bulundu")
    if isinstance(t, Dizi):
        if t.ad == "dizi<bayt>":
            return list(ister(a, "baytlar", "bayt dizisi"))
        r = []
        for y in ister(a, "dizi", "dizi"):
            with yolda(f"[{len(r)}]"):
                r.append(coz(t.t, y))
        if t.n and len(r) != t.n:
            raise Hata(f"{t.n} öğeli dizi bekleniyordu, {len(r)} öğe bulundu")
        return r
    if isinstance(t, Harita):
        r = {}
        for k, y in ister(a, "harita", "harita"):
            k = coz(t.k, k)
            if k in r:
                raise Hata("bu anahtar iki kez verilmiş", f"[{yer(k)}]")
            with yolda(f"[{yer(k)}]"):
                r[k] = coz(t.t, y)
        return r
    if isinstance(t, Yapi):
        return coz_alanlar(ister(a, "yapı", "yapı"), t.alanlar)
    ad = ister(a, "durum", "durum")
    al = dict(t.durumlar).get(ad)
    if al is None:
        raise Hata(f"'{ad}' diye bir durum yok; olabilecekler: {', '.join(d for d, _ in t.durumlar)}")
    if not al:
        return (ad, ())
    if a[2] is None:
        raise Hata("bu durumun alanları verilmemiş", ad)
    with yolda(ad):
        return (ad, coz_alanlar(a[2], [(b, t, None) for b, t in al]))


def agaci_boz(r, a):
    def alan(l):
        l = [(k, agaci_boz(r, v) if r.random() < 0.6 else v) for k, v in l]
        z = r.random()
        if l and z < 0.2:
            l.pop(r.randrange(len(l)))
        elif l and z < 0.3:
            l.insert(r.randint(0, len(l)), r.choice(l))
        elif z < 0.5:
            l.insert(r.randint(0, len(l)), (r.choice(["fazla", "ad", "x"]), r.choice(YABANCI)))
        r.shuffle(l)
        return l

    if r.random() < 0.12:
        return r.choice(YABANCI)
    if a[0] == "yapı":
        return ("yapı", alan(a[1]))
    if a[0] == "durum":
        z = r.random()
        ad = a[1] if z < 0.9 else r.choice(DURUMLAR)
        return ("durum", ad, None if z > 0.95 else alan(a[2] or []) if a[2] is not None or z < 0.1 else None)
    if a[0] == "dizi":
        return ("dizi", [agaci_boz(r, y) if r.random() < 0.4 else y for y in a[1]][: None if r.random() < 0.8 else -1])
    if a[0] == "harita":
        return ("harita", [(agaci_boz(r, k) if r.random() < 0.1 else k, agaci_boz(r, y) if r.random() < 0.4 else y) for k, y in a[1]] + (a[1][:1] if r.random() < 0.1 else []))
    if a[0] == "metin":
        return ("metin", tarih_boz(r, a[1]))
    if a[0] in ("tam", "ondalık") and r.random() < 0.2:
        return ("tam", r.choice([-1, 0, 127, 128, 255, 256, 2**53, 2**53 + 1, -(2**53) - 1, -(2**53) - 2, 2**63 - 1, 2**63, 2**64 - 1, -(2**63)]))
    return a


YABANCI = [
    ("yok",), ("mantık", True), ("tam", 7), ("tam", -300), ("tam", 2**64 - 1), ("ondalık", 1.5), ("metin", "ğ"), ("baytlar", b"\1\2"), ("dizi", []), ("dizi", [("tam", 1), ("yapı", [("a", ("baytlar", b""))])]),
    ("harita", [(("metin", "a"), ("mantık", False)), (("tam", 2), ("ondalık", 0.0))]), ("yapı", []), ("yapı", [("x", ("durum", "Boş", None))]), ("durum", "Boş", None), ("durum", "Dolu", [("x", ("tam", 1))]),
]  # fmt: skip


# ---- üretim ----


def yalin(r):
    return Yalin(r.choice(list(TAMLAR) + ["ondalık", "mantık", "metin", "metin", "tam", "para", "para"]))


def bilesik(r, tipler, d=0):
    z = r.random()
    if z < 0.35 or d > 2:
        return Tarih() if r.random() < 0.15 else yalin(r)
    if z < 0.6 and tipler:
        return r.choice(tipler)
    if z < 0.75:
        if r.random() < 0.25:
            return Dizi(Yalin(r.choice(list(TAMLAR))), r.randint(1, 4))
        return Dizi(bilesik(r, tipler, d + 1))
    if z < 0.87:
        return Harita(Yalin(r.choice(ANAHTAR)), bilesik(r, tipler, d + 1))
    t = bilesik(r, tipler, d + 1)
    return t if isinstance(t, Belki) else Belki(t)


def kaydir(t):
    """Kendine göndermenin izinli biçimi: dizi, harita ya da `?` içinde."""
    return [Dizi(t), Harita(Yalin("metin"), t), Belki(t)]


def program(r, ikili=False):
    adlar = r.sample(TIPLER, r.randint(4, 7))
    tipler, metin = [], ""
    for ad in adlar:
        z = r.random()
        if z < 0.55:
            t = Yapi(ad)
            for a in disla(r, r.sample(ALANLAR, r.choice([1, 2, 3, 4, 6, 9]))):
                x = r.choice(kaydir(t)) if r.random() < 0.12 else bilesik(r, tipler)
                v = (x.rastgele(r, 1),) if r.random() < 0.3 and ad not in x.ad else None
                t.alanlar.append((a, x, v))
        elif z < 0.8:
            t = Cesit(ad)
            for d in disla(r, r.sample(DURUMLAR, r.randint(1, 4))):
                al = [] if r.random() < 0.4 else disla(r, r.sample(ALANLAR, r.randint(1, 3)))
                t.durumlar.append((d, [(a, r.choice(kaydir(t)) if r.random() < 0.12 else bilesik(r, tipler)) for a in al]))
            if all(any(ad in x.ad for _, x in al) for _, al in t.durumlar):
                t.durumlar.append(("Son", []))
        else:
            kalip = []
            for a in disla(r, r.sample(ALANLAR, r.randint(1, 3))):
                f, y = r.choice([(lambda t: t, "T"), (lambda t: Dizi(t), "dizi<T>"), (lambda t: Harita(Yalin("tam"), t), "harita<tam, T>"), (lambda t: Yalin("tam"), "tam")])
                v = [] if y == "dizi<T>" and r.random() < 0.5 else None
                kalip.append((a, f, y, v))
            metin += f"yapı {ad}<T> uygula Kaydedilebilir\n" + "".join(f"    {ic(a)}: {y}{olarak(a)}{'' if v is None else ' = []'}\n" for a, _, y, v in kalip) + "son\n"
            if not any(y != "tam" for _, _, y, _ in kalip):
                metin = metin.replace(f"yapı {ad}<T> uygula Kaydedilebilir\n", f"yapı {ad}<T> uygula Kaydedilebilir\n    sarı: T\n")
                kalip.insert(0, ("sarı", lambda t: t, "T", None))
            for _ in range(r.randint(1, 2)):
                tipler.append(Genel(ad, kalip, bilesik(r, [t for t in tipler if not isinstance(t, Genel) or t.kok != ad], 1)))
            continue
        tipler.append(t)
        metin += t.bildir()
    kokler = tipler + [bilesik(r, tipler) for _ in range(3)]
    kokler = list({t.ad: t for t in kokler}.values())
    # Yeni sürüm: aynı alanlar başka sırada, yenileri varsayılanlı.
    for t in [t for t in tipler if type(t) is Yapi][:2]:
        y = Yapi(t.ad + "2")
        y.alanlar = t.alanlar + [("yeni", Yalin("tam"), (7,)), ("yeni2", Belki(Yalin("metin")), None)]
        r.shuffle(y.alanlar)
        y.eski = t
        metin += y.bildir()
        kokler.append(y)
    if ikili:
        return kokler, ikili_kod(r, kokler, metin), []
    kod = "kullan standart/json\nkullan standart/zaman\n" + metin
    for i, t in enumerate(kokler):
        kod += f"""fonksiyon sına{i}(m: metin)
    eşle json.oku<{t.ad}>(m)
        Hatalı(h) => yaz("H", kapa(h.mesaj()))
        Tamam(d) =>
            sabit j = json.yaz(d)
            yaz(j)
            sabit d2 = json.oku<{t.ad}>(j) yakala h => panik(h.mesaj())
            yaz(d2 == d, kapa(json.yaz(d, girinti: {i % 4})))
    son
son
"""
    kod += """fonksiyon aç(m: metin) -> metin
    döndür m.değiştir("␤", "\\n").değiştir("␍", "\\r").değiştir("␁", "\\u{1}")
son
fonksiyon kapa(m: metin) -> metin
    döndür m.değiştir("\\n", "␤").değiştir("\\r", "␍").değiştir("\\u{1}", "␁")
son
fonksiyon tipsiz(m: metin)
    eşle json.çözümle(m)
        Hatalı(h) => yaz("H", kapa(h.mesaj()))
        Tamam(d) =>
            sabit d2 = json.çözümle(json.güzel(d)) yakala h => panik(h.mesaj())
            yaz(json.metni(d))
            yaz(d2 == d, kapa(json.güzel(d)))
    son
son
"""
    # Varsayılanları kullanan ve elle kurulan değerler: metin aynı olmalı.
    elle = []
    for t in kokler:
        x = t.rastgele(r, 3)
        s = t.sabit(x)
        if len(s) < 1500:
            kod += f"sabit e{len(elle)}: {t.ad} = {s}\nyaz(json.yaz(e{len(elle)}))\n"
            elle.append(yazim(t.json(x)))
    kod += "döngü\n    sabit k = oku()\n    eğer k == yok ise\n        dur\n    son\n    sabit m = aç(oku() ?? \"\")\n    eşle k\n"
    kod += '        "-1" => tipsiz(m)\n'
    kod += "".join(f'        "{i}" => sına{i}(m)\n' for i in range(len(kokler))) + "        yoksa => panik(k)\n    son\nson\n"
    return kokler, kod, elle


def ikili_kod(r, kokler, metin):
    kod = 'kullan standart/json\nkullan standart/zaman\nkullan standart/özet\nkullan "iç/ikili"\n' + metin
    for i, t in enumerate(kokler):
        kod += f"""fonksiyon sına{i}(b: dizi<bayt>)
    eşle ikili.oku<{t.ad}>(b)
        Hatalı(h) => yaz("H", h.mesaj().değiştir("\\n", "␤").değiştir("\\r", "␍").değiştir("\\u{{1}}", "␁"))
        Tamam(d) => yaz(json.yaz(d), özet.onaltılı(ikili.yaz(d)))
    son
son
"""
    for i, a in enumerate(ANAHTAR):
        kod += f"""fonksiyon anahtar{i}(b: dizi<bayt>)
    eşle ikili.anahtarOku<{a}>(b)
        Hatalı(h) => yaz("H", h.mesaj().değiştir("\\n", "␤").değiştir("\\r", "␍"))
        Tamam(d) => yaz(json.yaz(d), özet.onaltılı(ikili.anahtar(d).ham), json.yaz(ikili.anahtar(d).yazı))
    son
son
"""
    # Tam sınırdaki derinlik gidip gelir (yazan sınırın panik yüzü: testler/panik_kayit_derin.ent).
    kod += """yapı Zincir_ uygula Kaydedilebilir
    alt: dizi<Zincir_>
son
fonksiyon zincir(b: dizi<bayt>)
    eşle ikili.oku<Zincir_>(b)
        Hatalı(h) => yaz("H", h.açıklama)
        Tamam(d) => yaz(ikili.yaz(d) == b)
    son
son
"""
    kod += "döngü\n    sabit k = oku()\n    eğer k == yok ise\n        dur\n    son\n    sabit b = özet.onaltılıOku(oku() ?? \"\") yakala h => panik(h.mesaj())\n    eşle k\n"
    return kod + "".join(f'        "{i}" => sına{i}(b)\n' for i in range(len(kokler))) + "".join(f'        "a{i}" => anahtar{i}(b)\n' for i in range(len(ANAHTAR))) + "        \"z\" => zincir(b)\n        yoksa => panik(k)\n    son\nson\n"


def yazim(j, g=0, d=0):
    """Modelin JSON metni. Ondalığın yazımı Entobi'ninki (tam olan değer noktasız). `g`: girinti."""
    ic, dis = ("\n" + " " * (g * (d + 1)), "\n" + " " * (g * d)) if g and j else ("", "")
    if isinstance(j, Tutar):
        return str(j)
    if isinstance(j, SayiMetni):
        x = float(j)
        if abs(x) < 1e16 and x == int(x):
            return str(int(x))
        return repr(x)
    if isinstance(j, dict):
        return "{" + ",".join(ic + yazim(str(k)) + (": " if g else ":") + yazim(v, g, d + 1) for k, v in j.items()) + dis + "}"
    if isinstance(j, list):
        return "[" + ",".join(ic + yazim(y, g, d + 1) for y in j) + dis + "]"
    return json.dumps(j, ensure_ascii=False).replace("\\b", "\\u0008").replace("\\f", "\\u000c")


def boz(r, m):
    """Metin düzeyinde bozma."""
    for _ in range(r.choice([1, 1, 2])):
        i, z = r.randint(0, len(m)), r.random()
        if z < 0.35:
            m = m[:i] + m[i + r.randint(1, 3) :]
        elif z < 0.75:
            m = m[:i] + r.choice(['"', "{", "}", "[", "]", ",", ":", "1", "-", ".", "e5", " ", "\n", "null", "true", "\\", "\\ud800", "\\ud83d\\u", "\\ud83d\\ue000", "ğ", "0", "\x01"]) + m[i:]
        elif z < 0.8:
            m = m[:i]
        else:
            # Bir adı ya da sayıyı başkasıyla değiştir.
            p = list(re.finditer(r'"[^"\\]*"|-?[0-9][0-9.e+-]*|null|true|false', m))
            if p:
                q = r.choice(p)
                m = m[: q.start()] + r.choice([r.choice(p).group(), "1.0", "256", "-1", "18446744073709551616", "18446744073709551615", "null", '"Boş"', "{}", "[]", "1e999", "007", "-0"]) + m[q.end() :]
    return m


def ogeyi_boz(r, j):
    """Ağaç düzeyinde: alan sil, yinele, fazladan ekle, değeri değiştir. Yineleme için nesne çift listesi olur."""
    if isinstance(j, dict):
        l = [(k, ogeyi_boz(r, v) if r.random() < 0.7 else v) for k, v in j.items()]
        z = r.random()
        if l and z < 0.25:
            l.pop(r.randrange(len(l)))
        elif l and z < 0.35:
            l.insert(r.randint(0, len(l)), r.choice(l))
        elif z < 0.5:
            l.insert(r.randint(0, len(l)), (r.choice(["fazla", "ad", "x", "1", "true"]), r.choice([1, None, [1, {"a": []}], {"b": "x"}, "y"])))
        r.shuffle(l)
        return Cift(l)
    if isinstance(j, list):
        l = [ogeyi_boz(r, v) if r.random() < 0.5 else v for v in j]
        return l if r.random() < 0.8 or not l else l[:-1]
    if isinstance(j, str):
        j = tarih_boz(r, j)
    return j if r.random() < 0.85 else r.choice([None, 0, "a", True, SayiMetni(1.5), [], {}, 300, -1])


class Cift(dict):
    def __init__(self, l):
        super().__init__()
        self.l = l

    def items(self):
        return self.l


def bosluk(r, m):
    return m if r.random() < 0.8 else re.sub(r'("(?:[^"\\]|\\.)*")|([\[\]{},:])', lambda z: z[1] or z[2] + r.choice(["", " ", "\n", "  "]), m)


def anahtar_vakasi(r):
    """Tablo anahtarının sıralı yazımı: sayılar 8 bayt, büyük basamak önce, işaret biti ters."""
    i = r.randrange(len(ANAHTAR))
    t = ANAHTAR[i]
    tam = t in TAMLAR
    alt, ust = TAMLAR.get(t, (0, 0))
    ek = 0 if t == "doğal64" else 2**63
    if tam:
        n = r.choice([alt, ust, alt - 1, ust + 1, 0, 1, -1, 255, 256, r.randint(alt, ust)])
        b = ((n + ek) % 2**64).to_bytes(8, "big")
    else:
        b = r.choice(["", "ğ", "a b", "İstanbul", '"']).encode() if t == "metin" else bytes([r.choice([0, 1, 1, 2, 255])])
    if r.random() < 0.2:
        b = r.choice([b[1:], b + b"\0", b"", b"\xff" + b])
    try:
        if t == "metin":
            x = b.decode()
        elif len(b) != (8 if tam else 1) or not tam and b[0] > 1:
            raise ValueError
        else:
            x = int.from_bytes(b, "big") - ek if tam else b == b"\1"
    except ValueError:
        return f"a{i}", b.hex(), "H anahtar bozuk"
    if tam and not alt <= x <= ust:
        return f"a{i}", b.hex(), f"H {alt} ile {ust} arasında tam sayı bekleniyordu, {x} bulundu"
    return f"a{i}", b.hex(), f"{yazim(x)} {b.hex()} {yazim(x if t == 'metin' else '')}"


def ikili_vaka(r, kokler):
    """(sıra, onaltılı baytlar, beklenen satır; bilinmiyorsa None)."""
    if (z := r.random()) < 0.1:
        return anahtar_vakasi(r)
    if z < 0.103:
        n, tek = r.choice([1, 499, 500, 501]), r.random() < 0.5
        bas = b"\x0b\1\3alt\x09"
        # En içteki dizinin yerine tam sayı konunca düzey sayısı tektir.
        b = b"\1" + (bas + b"\1") * (n - 1) + (b"\x0b\1\3alt\3\0" if tek else bas + b"\0")
        return "z", b.hex(), None if tek else "doğru" if n <= 500 else f"H kayıt bozuk ({500 * 8 + 2}. bayt)"
    i = r.randrange(len(kokler))
    t = kokler[i]
    kaynak = getattr(t, "eski", t) if r.random() < 0.6 else t if r.random() < 0.95 else r.choice(kokler)
    a = agac(kaynak, kaynak.rastgele(r, r.randint(1, 4)))
    z = r.random()
    if z < 0.5:
        a = agaci_boz(r, a)
    b = b"\1" + baytlari(a)
    if z > 0.75:
        for _ in range(r.choice([1, 1, 2])):
            j = r.randrange(len(b) + 1)
            b = r.choice([b[:j], b[:j] + bytes([r.choice([0, 1, 9, 10, 11, 13, 127, 128, 255, r.randrange(256)])]) + b[j + r.randint(0, 1) :], b[:j] + b[j + 1 :], b + b"\0"])
        return i, b.hex(), None
    try:
        x = coz(t, a)
        return i, b.hex(), f"{yazim(t.json(x))} {(bytes([1]) + baytlari(agac(t, x))).hex()}"
    except Hata as h:
        return i, b.hex(), "H " + duz(h.ileti())


def kos(tohum, metin_sayisi, ikili):
    r = random.Random(tohum)
    kokler, kod, elle = program(r, ikili)
    vakalar, beklenen = [], list(elle)
    say = [0, 0]
    for _ in range(metin_sayisi):
        if ikili:
            i, m, b = ikili_vaka(r, kokler)
            vakalar.append((i, m))
            beklenen.append(b)
            say[b is None or b[0] == "H"] += 1
            continue
        i = r.randrange(len(kokler))
        t = kokler[i]
        kaynak = getattr(t, "eski", t) if r.random() < 0.6 else t
        j = kaynak.json(kaynak.rastgele(r, r.randint(1, 4)))
        z = r.random()
        if z < 0.45:
            j = ogeyi_boz(r, j)
        m = bosluk(r, yazim(j))
        if z > 0.75:
            m = boz(r, m)
        tipsiz = r.random() < 0.15
        vakalar.append((-1 if tipsiz else i, m))
        try:
            o = Oku(m)
            x = o.deger()[1] if tipsiz else t.oku(o)
            if o.bak():
                o.boz("değerden sonra fazladan karakter")
            beklenen += [yazim(x), "doğru " + duz(yazim(x, 2))] if tipsiz else [yazim(t.json(x)), "doğru " + duz(yazim(t.json(x), i % 4))]
            say[0] += 1
        except Hata as h:
            beklenen.append("H " + duz(h.ileti()))
            say[1] += 1
    girdi = "".join(f"{i}\n{duz(m)}\n" for i, m in vakalar)
    hatalar = []
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "s.ent").write_text(kod)
        if ikili:
            (Path(d) / "iç").mkdir()
            (Path(d) / "iç/kayıt.ent").write_text((KOK / "standart/ic/kayit.ent").read_text())
            (Path(d) / "iç/ikili.ent").write_text((KOK / "standart/ic/ikili.ent").read_text().replace("kullan standart/iç/kayıt", 'kullan "iç/kayıt"'))
        c = subprocess.run([ENTOBI, "derle", "s.ent", "-o", "s"], cwd=d, capture_output=True, text=True)
        if c.returncode:
            hatalar.append(f"derlenmedi:\n{c.stderr[:900]}")
        for ad, k in (("sanal makine", [ENTOBI, "s.ent"]), ("yerel", ["./s"])) if not c.returncode else ():
            o = subprocess.run(k, cwd=d, input=girdi, capture_output=True, text=True)
            cikan = o.stdout.split("\n")[:-1]
            for q, (x, y) in enumerate(zip(cikan, beklenen)):
                if y is not None and x != y:
                    hatalar.append(f"{ad}, {q}. satır\n  entobi: {x}\n  model:  {y}")
                    break
            else:
                if o.returncode or len(cikan) != len(beklenen):
                    hatalar.append(f"{ad}: çıkış {o.returncode}, {len(cikan)}/{len(beklenen)} satır\n{o.stderr[-600:]}")
    if hatalar and os.environ.get("SAKLA"):
        k = Path(os.environ["SAKLA"])
        k.mkdir(parents=True, exist_ok=True)
        (k / f"{tohum}.ent").write_text(kod)
        (k / f"{tohum}.girdi").write_text(girdi)
        (k / f"{tohum}.beklenen").write_text("\n".join(map(str, beklenen)))
    return tohum, hatalar, say


def duz(m):
    return m.replace("\n", "␤").replace("\r", "␍").replace("\x01", "␁")


def main():
    if ikili := "--ikili" in sys.argv:
        sys.argv.remove("--ikili")
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 40
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    t = time.time()
    fark, tamam, hatali = 0, 0, 0
    with ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        for no, hatalar, say in h.map(lambda i: kos(tohum * 100_000 + i, 150, ikili), range(n)):
            tamam, hatali = tamam + say[0], hatali + say[1]
            fark += bool(hatalar)
            if hatalar and fark <= 4:
                print(f"✗ program {no}: " + "\n".join(hatalar))
    print(f"tohum {tohum}: {n} program, {tamam} uyan ve {hatali} uymayan metin, {fark} farklı program; {time.time() - t:.0f} sn")
    return fark > 0


if __name__ == "__main__":
    sys.exit(main())
