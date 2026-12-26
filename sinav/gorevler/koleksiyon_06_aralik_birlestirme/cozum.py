# Başvuru çözümü: beklenen çıktının kaynağı. Türk alfabesi sırası src/turkce.rs compare ile aynıdır.
import sys
from functools import cmp_to_key

ALFABE = "abcçdefgğhıijklmnoöpqrsştuüvwxyz"
SIRA = {h: i for i, h in enumerate(ALFABE)}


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


def sira(x, y) -> int:
    if x[0] != y[0]:
        return -1 if x[0] < y[0] else 1
    if x[1] != y[1]:
        return -1 if x[1] < y[1] else 1
    return karsilastir(x[2], y[2])


araliklar = []
for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    etiket, a, b = s.split(" ")
    a, b = int(a), int(b)
    araliklar.append((min(a, b), max(a, b), etiket))
araliklar.sort(key=cmp_to_key(sira))

gruplar = []
for bas, bitis, etiket in araliklar:
    if gruplar and bas <= gruplar[-1][1]:
        gruplar[-1][1] = max(gruplar[-1][1], bitis)
        gruplar[-1][2].append(etiket)
    else:
        gruplar.append([bas, bitis, [etiket]])
nokta = 0
for bas, bitis, etiketler in gruplar:
    uzunluk = bitis - bas + 1
    nokta += uzunluk
    print(f"[{bas}, {bitis}] uzunluk {uzunluk}: {', '.join(etiketler)}")
print(f"toplam: {len(gruplar)} grup, {nokta} nokta")
