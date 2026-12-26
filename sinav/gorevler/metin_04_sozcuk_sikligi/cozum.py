import sys

BUYUK = "ABCÇDEFGĞHIİJKLMNOÖPQRSŞTUÜVWXYZ"
KUCUK = "abcçdefgğhıijklmnoöpqrsştuüvwxyz"
KUCULT = dict(zip(BUYUK, KUCUK))
KUCULT.update({c: c for c in KUCUK})

satirlar = sys.stdin.read().split("\n")
n = int(satirlar[0].strip())
sayilar: dict[str, int] = {}
toplam = 0
for satir in satirlar[1:]:
    sozcuk = ""
    for c in satir.rstrip("\r") + " ":
        if c in KUCULT:
            sozcuk += KUCULT[c]
        elif sozcuk:
            sayilar[sozcuk] = sayilar.get(sozcuk, 0) + 1
            toplam += 1
            sozcuk = ""


def tr_anahtar(s: str) -> list[int]:
    return [KUCUK.index(c) for c in s]


sirali = sorted(sayilar, key=lambda s: (-sayilar[s], tr_anahtar(s)))
print(f"toplam: {toplam} sözcük, {len(sayilar)} farklı")
for s in sirali[:n]:
    print(f"{s}: {sayilar[s]}")
