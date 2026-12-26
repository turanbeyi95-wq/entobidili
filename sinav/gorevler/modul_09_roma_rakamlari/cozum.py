# Sürücü (surucu/ana.ent) + Roma rakamları kütüphanesinin Python karşılığı: beklenen çıktının kaynağı.
import re
import sys

TABLO = [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"),
         (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")]


class RomaHatasi(Exception):
    def __init__(self, durum: str, *alanlar):
        self.durum, self.alanlar = durum, alanlar

    def mesaj(self) -> str:
        a = self.alanlar
        return {
            "Aralık": lambda: f"1 ile 3999 arasında olmalı: {a[0]}",
            "Boş": lambda: "boş metin",
            "GeçersizHarf": lambda: f"geçersiz harf '{a[0]}' ({a[1]}. harf)",
            "KuralDışı": lambda: f"kurala uymayan yazım: {a[0]}",
        }[self.durum]()


def romaya(n: int) -> str:
    if n < 1 or n > 3999:
        raise RomaHatasi("Aralık", n)
    s = ""
    for v, y in TABLO:
        while n >= v:
            s += y
            n -= v
    return s


STANDART = {romaya(i): i for i in range(1, 4000)}


def sayiya(m: str) -> int:
    s = m.strip()
    if not s:
        raise RomaHatasi("Boş")
    for i, c in enumerate(s):
        if c not in "IVXLCDMivxlcdm":
            raise RomaHatasi("GeçersizHarf", c, i + 1)
    b = s.translate(str.maketrans("ivxlcdm", "IVXLCDM"))
    if b not in STANDART:
        raise RomaHatasi("KuralDışı", s)
    return STANDART[b]


def entobi_tam(m: str):
    m = m.strip().replace("_", "")
    if not re.fullmatch(r"[+-]?[0-9]+", m):
        return None
    x = int(m)
    return x if -(2**63) <= x < 2**63 else None


def sayidan(n: int) -> str:
    try:
        return romaya(n)
    except RomaHatasi as h:
        return f"aralık dışı ({h.alanlar[0]}): " + h.mesaj()


def romadan(m: str) -> str:
    try:
        return str(sayiya(m))
    except RomaHatasi as h:
        if h.durum == "GeçersizHarf":
            return f"{h.alanlar[1]}. harf ({h.alanlar[0]}): " + h.mesaj()
        if h.durum == "KuralDışı":
            return f"standart değil ({h.alanlar[0]}): " + h.mesaj()
        if h.durum == "Boş":
            return "boş: " + h.mesaj()
        return "hata: " + h.mesaj()


for satir in sys.stdin:
    satir = satir.rstrip("\n")
    g = satir.strip()
    if g == "hepsi":
        print("1-3999 gidiş-dönüş: 0 yanlış")
        continue
    n = entobi_tam(g)
    if n is not None:
        print(f"{g} → {sayidan(n)}")
    else:
        print(f"'{g}' → {romadan(satir)}")
