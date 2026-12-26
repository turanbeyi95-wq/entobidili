import sys

KUCUK = "abcçdefgğhıijklmnoöprsştuüvyz"
BUYUK = "ABCÇDEFGĞHIİJKLMNOÖPRSŞTUÜVYZ"


def kaydir(c: str, k: int) -> str:
    for alfabe in (KUCUK, BUYUK):
        i = alfabe.find(c)
        if i >= 0:
            return alfabe[(i + k) % len(alfabe)]
    return c


for satir in sys.stdin:
    satir = satir.rstrip("\r\n")
    sayi, _, metin = satir.partition(" ")
    k = int(sayi)
    print("".join(kaydir(c, k) for c in metin))
