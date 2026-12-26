# Sürücü (surucu/ana.ent) + menü kütüphanesinin Python karşılığı: beklenen çıktının kaynağı.
# JSON çözümleyici standart/json.ent JsonÇözücü'nün birebir aktarımıdır (hata konumu aynı çıksın diye);
# JSON yazımı json.metni (jsonYaz/jsonKaçış/jsonSayı), biçimle(2) Entobi'nin yarımı yukarı yuvarlamasıyla aynıdır.
import math
import sys
from decimal import ROUND_HALF_UP, Decimal


class JsonHatasi(Exception):
    def __init__(self, konum: int, aciklama: str):
        self.konum, self.aciklama = konum, aciklama


def json_sayi_bicimi(h: str) -> bool:
    i, n = 0, len(h)

    def rakamlar(i):
        j = i
        while j < n and h[j] in "0123456789":
            j += 1
        return j

    if i < n and h[i] == "-":
        i += 1
    if i < n and h[i] == "0":
        i += 1
    else:
        j = rakamlar(i)
        if j == i:
            return False
        i = j
    if i < n and h[i] == ".":
        j = rakamlar(i + 1)
        if j == i + 1:
            return False
        i = j
    if i < n and h[i] in "eE":
        i += 1
        if i < n and h[i] in "+-":
            i += 1
        j = rakamlar(i)
        if j == i:
            return False
        i = j
    return i == n


class Cozucu:
    # Değerler: ("yok",), ("mantık", b), ("sayı", x), ("metin", s), ("dizi", [..]), ("nesne", {..})
    def __init__(self, m: str):
        self.h, self.i = list(m), 0

    def hata(self, aciklama: str) -> JsonHatasi:
        return JsonHatasi(self.i + 1, aciklama)

    def bosluk_atla(self):
        while self.i < len(self.h) and self.h[self.i] in " \n\t\r":
            self.i += 1

    def bekle(self, c: str):
        self.bosluk_atla()
        if self.i >= len(self.h) or self.h[self.i] != c:
            raise self.hata(f"'{c}' bekleniyordu")
        self.i += 1

    def kelime(self, k: str):
        for c in k:
            if self.i >= len(self.h) or self.h[self.i] != c:
                raise self.hata(f"'{k}' bekleniyordu")
            self.i += 1

    def deger(self):
        self.bosluk_atla()
        if self.i >= len(self.h):
            raise self.hata("değer bekleniyordu, metin bitti")
        c = self.h[self.i]
        if c == "{":
            return self.nesne_oku()
        if c == "[":
            return self.dizi_oku()
        if c == '"':
            return ("metin", self.metin_oku())
        if c == "t":
            self.kelime("true")
            return ("mantık", True)
        if c == "f":
            self.kelime("false")
            return ("mantık", False)
        if c == "n":
            self.kelime("null")
            return ("yok",)
        return self.sayi_oku()

    def nesne_oku(self):
        self.bekle("{")
        alanlar = {}
        self.bosluk_atla()
        if self.i < len(self.h) and self.h[self.i] == "}":
            self.i += 1
            return ("nesne", alanlar)
        while True:
            self.bosluk_atla()
            if self.i >= len(self.h) or self.h[self.i] != '"':
                raise self.hata("alan adı (tırnaklı metin) bekleniyordu")
            anahtar = self.metin_oku()
            self.bekle(":")
            alanlar[anahtar] = self.deger()
            self.bosluk_atla()
            if self.i < len(self.h) and self.h[self.i] == ",":
                self.i += 1
            else:
                self.bekle("}")
                return ("nesne", alanlar)

    def dizi_oku(self):
        self.bekle("[")
        ogeler = []
        self.bosluk_atla()
        if self.i < len(self.h) and self.h[self.i] == "]":
            self.i += 1
            return ("dizi", ogeler)
        while True:
            ogeler.append(self.deger())
            self.bosluk_atla()
            if self.i < len(self.h) and self.h[self.i] == ",":
                self.i += 1
            else:
                self.bekle("]")
                return ("dizi", ogeler)

    def onaltilik(self) -> int:
        kod = 0
        for _ in range(4):
            if self.i >= len(self.h):
                raise self.hata("\\u kaçışı yarım kaldı")
            basamak = "0123456789abcdef".find(self.h[self.i].lower())
            if basamak < 0:
                raise self.hata("\\u kaçışında geçersiz onaltılık rakam")
            kod = kod * 16 + basamak
            self.i += 1
        return kod

    def metin_oku(self) -> str:
        self.i += 1
        s = ""
        while True:
            if self.i >= len(self.h):
                raise self.hata("metin kapatılmadı")
            c = self.h[self.i]
            self.i += 1
            if c == '"':
                return s
            if c != "\\":
                if ord(c) < 32:
                    raise self.hata(f"metin içinde kaçışsız denetim karakteri (kod {ord(c)}); \\n, \\t ya da \\u00XX yazın")
                s += c
                continue
            if self.i >= len(self.h):
                raise self.hata("kaçış yarım kaldı")
            e = self.h[self.i]
            self.i += 1
            kacislar = {'"': '"', "\\": "\\", "/": "/", "b": "\b", "f": "\f", "n": "\n", "r": "\r", "t": "\t"}
            if e in kacislar:
                s += kacislar[e]
            elif e == "u":
                kod = self.onaltilik()
                if 0xD800 <= kod < 0xDC00:
                    self.kelime("\\u")
                    alt = self.onaltilik()
                    kod = 0x10000 + (kod - 0xD800) * 0x400 + (alt - 0xDC00)
                s += chr(kod)
            else:
                raise self.hata(f"geçersiz kaçış '\\{e}'")

    def sayi_oku(self):
        bas = self.i
        while self.i < len(self.h) and self.h[self.i] in "-+.eE0123456789":
            self.i += 1
        if self.i == bas:
            raise self.hata(f"beklenmeyen karakter '{self.h[self.i]}'")
        yazi = "".join(self.h[bas : self.i])
        if not json_sayi_bicimi(yazi):
            self.i = bas
            raise self.hata(f"geçersiz sayı '{yazi}' (JSON: baştaki sıfır, sondaki nokta ve '+' işareti yazılmaz)")
        return ("sayı", float(yazi))


def json_cozumle(m: str):
    c = Cozucu(m)
    j = c.deger()
    c.bosluk_atla()
    if c.i < len(c.h):
        raise c.hata("değerden sonra fazladan karakter")
    return j


def json_kacis(m: str) -> str:
    s = '"'
    for c in m:
        if c == '"':
            s += '\\"'
        elif c == "\\":
            s += "\\\\"
        elif c == "\n":
            s += "\\n"
        elif c == "\r":
            s += "\\r"
        elif c == "\t":
            s += "\\t"
        elif ord(c) < 32:
            h = "0123456789abcdef"
            s += "\\u00" + h[ord(c) // 16] + h[ord(c) % 16]
        else:
            s += c
    return s + '"'


def json_sayi(x: float) -> str:
    if x != x or math.isinf(x):
        return "null"
    if abs(x) < 1.0e16 and x == math.floor(x):
        return str(int(x))
    return repr(x)


def json_metni(j) -> str:
    t = j[0]
    if t == "yok":
        return "null"
    if t == "mantık":
        return "true" if j[1] else "false"
    if t == "sayı":
        return json_sayi(j[1])
    if t == "metin":
        return json_kacis(j[1])
    if t == "dizi":
        return "[" + ",".join(json_metni(x) for x in j[1]) + "]"
    return "{" + ",".join(json_kacis(k) + ":" + json_metni(v) for k, v in j[1].items()) + "}"


def bicimle(x: float, d: int) -> str:
    return format(Decimal(x).quantize(Decimal(1).scaleb(-d), rounding=ROUND_HALF_UP), "f")


# ------------------------------------------------------------------ menü kütüphanesi


class MenuHatasi(Exception):
    def __init__(self, durum: str, *alanlar):
        self.durum, self.alanlar = durum, alanlar

    def mesaj(self) -> str:
        a = self.alanlar
        if self.durum == "Biçim":
            e = a[0]
            return f"geçersiz JSON: JSON hatası ({e.konum}. harf): {e.aciklama}"
        if self.durum == "Yapı":
            return f"'{a[0]}' {a[1]} olmalı"
        if self.durum == "Değer":
            return f"'{a[0]}' {a[1]}"
        raise AssertionError(self.durum)


YOK = ("yok",)


def al(d, k):  # json.Değer.al: nesne değilse ya da alan yoksa Yok
    return d[1].get(k, YOK) if d[0] == "nesne" else YOK


def dolu_metin(d, yol: str) -> str:
    if d[0] != "metin":
        raise MenuHatasi("Yapı", yol, "metin")
    if d[1] == "":
        raise MenuHatasi("Değer", yol, "boş olamaz")
    return d[1]


def yemek_coz(d, yol: str, onceki):
    if d[0] != "nesne":
        raise MenuHatasi("Yapı", yol, "nesne")
    ad = dolu_metin(al(d, "ad"), yol + ".ad")
    if any(y["ad"] == ad for y in onceki):
        raise MenuHatasi("Değer", yol + ".ad", "tekrar ediyor")
    f = al(d, "fiyat")
    if f[0] != "sayı":
        raise MenuHatasi("Yapı", yol + ".fiyat", "sayı")
    if not f[1] > 0:
        raise MenuHatasi("Değer", yol + ".fiyat", "sıfırdan büyük olmalı")
    e = al(d, "etiketler")
    etiketler = []
    if e[0] == "dizi":
        for j, o in enumerate(e[1]):
            if o[0] != "metin":
                raise MenuHatasi("Yapı", f"{yol}.etiketler[{j}]", "metin")
            etiketler.append(o[1])
    elif e[0] != "yok":
        raise MenuHatasi("Yapı", yol + ".etiketler", "dizi")
    return {"ad": ad, "fiyat": f[1], "etiketler": etiketler}


def cozumle(m: str):
    try:
        j = json_cozumle(m)
    except JsonHatasi as e:
        raise MenuHatasi("Biçim", e)
    if j[0] != "nesne":
        raise MenuHatasi("Yapı", "kök", "nesne")
    lokanta = dolu_metin(al(j, "lokanta"), "lokanta")
    liste = al(j, "yemekler")
    if liste[0] != "dizi":
        raise MenuHatasi("Yapı", "yemekler", "dizi")
    yemekler = []
    for i, d in enumerate(liste[1]):
        yemekler.append(yemek_coz(d, f"yemekler[{i}]", yemekler))
    return lokanta, yemekler


def json_menu(lokanta, yemekler) -> str:
    return json_metni(
        (
            "nesne",
            {
                "lokanta": ("metin", lokanta),
                "yemekler": (
                    "dizi",
                    [
                        (
                            "nesne",
                            {
                                "ad": ("metin", y["ad"]),
                                "fiyat": ("sayı", y["fiyat"]),
                                "etiketler": ("dizi", [("metin", e) for e in y["etiketler"]]),
                            },
                        )
                        for y in yemekler
                    ],
                ),
            },
        )
    )


def rapor(m: str) -> str:
    try:
        lokanta, yemekler = cozumle(m)
    except MenuHatasi as h:
        if h.durum == "Biçim":
            return f"bozuk JSON ({h.alanlar[0].konum}. harf): " + h.mesaj()
        if h.durum == "Yapı":
            return f"yapı ({h.alanlar[0]}, {h.alanlar[1]}): " + h.mesaj()
        return f"değer ({h.alanlar[0]}, {h.alanlar[1]}): " + h.mesaj()
    ucuz = "-"
    en = None
    for y in yemekler:
        if en is None or y["fiyat"] < en["fiyat"]:
            en = y
    if en is not None:
        ucuz = f"{en['ad']} {bicimle(en['fiyat'], 2)}"
    etiket = sum(len(y["etiketler"]) for y in yemekler)
    vegan = [y["ad"] for y in yemekler if "vegan" in y["etiketler"]]
    ozet = f"{lokanta}: {len(yemekler)} yemek, {etiket} etiket, en ucuz {ucuz}, vegan {len(vegan)}"
    if vegan:
        ozet += " (" + ", ".join(vegan) + ")"
    return ozet + "\n  " + json_menu(lokanta, yemekler)


for satir in sys.stdin:
    satir = satir.rstrip("\n")
    if satir.strip():
        print(rapor(satir))
