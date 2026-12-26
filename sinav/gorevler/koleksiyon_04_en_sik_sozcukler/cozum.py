# Başvuru çözümü: beklenen çıktının kaynağı. Türkçe küçük harf ve Türk alfabesi sırası
# src/turkce.rs (to_lower, compare) ile birebir aynıdır.
import sys
from functools import cmp_to_key

ALFABE = "abcçdefgğhıijklmnoöpqrsştuüvwxyz"
SIRA = {h: i for i, h in enumerate(ALFABE)}


def kucuk_harf(s: str) -> str:
    out = []
    i = 0
    while i < len(s):
        c = s[i]
        if c == "I":
            out.append("ı")
        elif c == "İ":
            out.append("i")
        elif c == "i" and i + 1 < len(s) and s[i + 1] == "̇":
            out.append("i")
            i += 1
        else:
            out.append(c.lower())
        i += 1
    return "".join(out)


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


def karsilastir(a: str, b: str) -> int:
    if all("a" <= ch <= "z" for ch in a) and all("a" <= ch <= "z" for ch in b):
        return (a > b) - (a < b)
    esitlik = 0
    for i in range(max(len(a), len(b))):
        if i >= len(a):
            return -1
        if i >= len(b):
            return 1
        x, y = a[i], b[i]
        if x == y:
            continue
        kx, ky = harf_anahtari(x), harf_anahtari(y)
        if kx and ky:
            if kx[0] != ky[0]:
                return -1 if kx[0] < ky[0] else 1
            if esitlik == 0:
                esitlik = (kx[1] > ky[1]) - (kx[1] < ky[1])
        elif kx:
            return 1
        elif ky:
            return -1
        else:
            return -1 if x < y else 1
    return esitlik


satirlar = sys.stdin.read().split("\n")
k = int(satirlar[0].strip())
sayilar: dict[str, int] = {}
toplam = 0
for satir in satirlar[1:]:
    for s in satir.split(" "):
        if s:
            kucuk = kucuk_harf(s)
            sayilar[kucuk] = sayilar.get(kucuk, 0) + 1
            toplam += 1


def sira(a, b) -> int:
    if a[1] != b[1]:
        return -1 if a[1] > b[1] else 1
    return karsilastir(a[0], b[0])


liste = sorted(sayilar.items(), key=cmp_to_key(sira))
print(f"toplam: {toplam} sözcük, {len(sayilar)} farklı")
for sozcuk, adet in liste[:k]:
    print(f"{sozcuk}: {adet}")
