# Sürücü (surucu/ana.ent) + sıralı liste kütüphanesinin Python karşılığı: beklenen çıktının kaynağı.
# Metin karşılaştırması src/turkce.rs compare() ile birebir aynıdır (Türk alfabesi, eşitlikte küçük harf önce).
import re
import sys

ALFABE = "abcçdefgğhıijklmnoöpqrsştuüvwxyz"
SIRA = {c: i for i, c in enumerate(ALFABE)}


def harf_anahtari(c: str):
    if c == "I":
        alt, buyuk = "ı", True
    elif c == "İ":
        alt, buyuk = "i", True
    elif c in "âÂ":
        alt, buyuk = "a", c == "Â"
    elif c in "îÎ":
        alt, buyuk = "i", c == "Î"
    elif c in "ûÛ":
        alt, buyuk = "u", c == "Û"
    elif c.isupper():
        alt, buyuk = c.lower()[0], True
    else:
        alt, buyuk = c, False
    p = SIRA.get(alt)
    return None if p is None else (p, buyuk)


def tr_karsilastir(a: str, b: str) -> int:
    if all("a" <= c <= "z" for c in a) and all("a" <= c <= "z" for c in b):
        return (a > b) - (a < b)
    esitlik, i = 0, 0
    while True:
        x = a[i] if i < len(a) else None
        y = b[i] if i < len(b) else None
        i += 1
        if x is None and y is None:
            return esitlik
        if x is None:
            return -1
        if y is None:
            return 1
        if x == y:
            continue
        kx, ky = harf_anahtari(x), harf_anahtari(y)
        if kx is not None and ky is not None:
            if kx[0] != ky[0]:
                return -1 if kx[0] < ky[0] else 1
            if esitlik == 0:
                esitlik = (kx[1] > ky[1]) - (kx[1] < ky[1])
        elif kx is not None:
            return 1
        elif ky is not None:
            return -1
        else:
            return -1 if x < y else 1


def kucuk(a, b) -> bool:
    if isinstance(a, str):
        return tr_karsilastir(a, b) < 0
    return a < b


class SiraliListe:
    def __init__(self):
        self.o = []

    def ekle(self, x):
        i = 0
        while i < len(self.o) and not kucuk(x, self.o[i]):
            i += 1
        self.o.insert(i, x)

    def sil(self, x) -> bool:
        for i, y in enumerate(self.o):
            if y == x:
                del self.o[i]
                return True
        return False

    def en_kucuk(self):
        return self.o[0] if self.o else None

    def en_buyuk(self):
        return self.o[-1] if self.o else None

    def kucuk_sayisi(self, x) -> int:
        return sum(1 for y in self.o if kucuk(y, x))

    def ilkler(self, n: int):
        return list(self.o[: max(n, 0)])


def entobi_tam(m: str) -> int:
    m = m.strip().replace("_", "")
    if not re.fullmatch(r"[+-]?[0-9]+", m):
        raise ValueError(m)
    return int(m)


def mantik(b: bool) -> str:
    return "doğru" if b else "yanlış"


def deger(x) -> str:  # "{x}" metin içi ifade: metin olduğu gibi, yok "yok"
    return "yok" if x is None else str(x)


def dizi(d) -> str:  # yaz/metin içi ifadede dizi: metinler tırnaklı
    def ogesi(x):
        if isinstance(x, str):
            return '"' + x.replace("\\", "\\\\").replace('"', '\\"') + '"'
        return str(x)

    return "[" + ", ".join(ogesi(x) for x in d) + "]"


sayilar, kelimeler = SiraliListe(), SiraliListe()


def durum():
    s, k = sayilar, kelimeler
    print(f"sayılar: {dizi(s.o)} ({len(s.o)}) en küçük {deger(s.en_kucuk())}, en büyük {deger(s.en_buyuk())}")
    print(f"kelimeler: {dizi(k.o)} ({len(k.o)}) en küçük {deger(k.en_kucuk())}, en büyük {deger(k.en_buyuk())}")


for satir in sys.stdin:
    p = satir.strip().split(" ")
    if p[0] == "sayı":
        sayilar.ekle(entobi_tam(p[1]))
    elif p[0] == "kelime":
        kelimeler.ekle(p[1])
    elif p[0] == "sil":
        if p[1] == "sayı":
            print(f"sil {p[2]}: {mantik(sayilar.sil(entobi_tam(p[2])))}")
        else:
            print(f"sil {p[2]}: {mantik(kelimeler.sil(p[2]))}")
    elif p[0] == "küçük":
        print(f"küçük: {sayilar.kucuk_sayisi(entobi_tam(p[1]))} {kelimeler.kucuk_sayisi(p[2])}")
    elif p[0] == "ilk":
        n = entobi_tam(p[1])
        print(f"ilk {n}: {dizi(sayilar.ilkler(n))} {dizi(kelimeler.ilkler(n))}")
    elif p[0] == "değiştir":
        print(f"kopyalar: {len(sayilar.o) + 1} 0 0")
    elif p[0] == "durum":
        durum()
    else:
        print(f"bilinmeyen komut: {p[0]}")
