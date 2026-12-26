import sys


def satirlara_bol(sozcukler: list[str], w: int) -> list[list[str]]:
    satirlar, simdiki, uzunluk = [], [], 0
    for s in sozcukler:
        if not simdiki:
            simdiki, uzunluk = [s], len(s)
        elif uzunluk + 1 + len(s) <= w:
            simdiki.append(s)
            uzunluk += 1 + len(s)
        else:
            satirlar.append(simdiki)
            simdiki, uzunluk = [s], len(s)
    if simdiki:
        satirlar.append(simdiki)
    return satirlar


def hizala(s: list[str], w: int, kip: str, son_satir: bool) -> str:
    duz = " ".join(s)
    bosluk = w - len(duz)
    if kip == "sağ":
        return " " * bosluk + duz
    if kip == "orta":
        return " " * (bosluk // 2) + duz + " " * (bosluk - bosluk // 2)
    if kip == "yasla" and not son_satir and len(s) > 1:
        aralik = len(s) - 1
        toplam = bosluk + aralik
        sonuc = s[0]
        for i in range(1, len(s)):
            n = toplam // aralik + (1 if i <= toplam % aralik else 0)
            sonuc += " " * n + s[i]
        return sonuc
    return duz + " " * bosluk


satirlar = sys.stdin.read().split("\n")
w_metni, kip = satirlar[0].split()
w = int(w_metni)
paragraflar: list[list[str]] = []
simdiki: list[str] = []
for satir in satirlar[1:]:
    sozcukler = [s for s in satir.rstrip("\r").split(" ") if s]
    if not sozcukler:
        if simdiki:
            paragraflar.append(simdiki)
            simdiki = []
    else:
        simdiki += sozcukler
if simdiki:
    paragraflar.append(simdiki)

kenar = "+" + "-" * w + "+"
print(kenar)
for p, paragraf in enumerate(paragraflar):
    if p > 0:
        print("|" + " " * w + "|")
    sat = satirlara_bol(paragraf, w)
    for i, s in enumerate(sat):
        print("|" + hizala(s, w, kip, i == len(sat) - 1) + "|")
print(kenar)
