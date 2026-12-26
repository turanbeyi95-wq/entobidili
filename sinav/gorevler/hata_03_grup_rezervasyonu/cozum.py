# Başvuru çözümü: beklenen çıktının kaynağı. Türk alfabesi karşılaştırması src/turkce.rs compare() ile birebir.
import functools
import re
import sys

ALFABE = "abcçdefgğhıijklmnoöpqrsştuüvwxyz"
SIRALAR = "ABCDEF"


def harf_anahtari(c):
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
    p = ALFABE.find(alt)
    return None if p < 0 else (p, buyuk)


def karsilastir(a, b):
    if all("a" <= x <= "z" for x in a) and all("a" <= x <= "z" for x in b):
        return (a > b) - (a < b)
    esitlik = 0
    i = 0
    while True:
        if i >= len(a) and i >= len(b):
            return esitlik
        if i >= len(a):
            return -1
        if i >= len(b):
            return 1
        x, y = a[i], b[i]
        i += 1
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


class Red(Exception):
    pass


salon = {}  # koltuk kodu -> sahibi


def kod_gecerli(k):
    return len(k) >= 2 and k[0] in SIRALAR and re.fullmatch(r"[0-9]+", k[1:]) is not None and 1 <= int(k[1:]) <= 10


def koltuk_anahtari(k):
    return (SIRALAR.index(k[0]), int(k[1:]))


def komut(p):
    k = p[0]
    if k in ("ayır", "iptal"):
        if len(p) < 3:
            raise Red("biçim hatası")
        ad, kodlar = p[1], p[2:]
        gorulen = []
        for i, kod in enumerate(kodlar, 1):
            if not kod_gecerli(kod):
                raise Red(f'{i}. koltuk: geçersiz koltuk: "{kod}"')
            if kod in gorulen:
                raise Red(f"{i}. koltuk: tekrarlanan koltuk: {kod}")
            if k == "ayır" and kod in salon:
                raise Red(f"{i}. koltuk: dolu: {kod} ({salon[kod]})")
            if k == "iptal" and salon.get(kod) != ad:
                raise Red(f"{i}. koltuk: {ad} adına değil: {kod}")
            gorulen.append(kod)
        for kod in kodlar:
            if k == "ayır":
                salon[kod] = ad
            else:
                del salon[kod]
    elif k == "liste":
        if len(p) != 1:
            raise Red("biçim hatası")
        if not salon:
            print("liste boş")
            return
        musteriler = {}
        for kod, sahip in salon.items():
            musteriler.setdefault(sahip, []).append(kod)
        for ad in sorted(musteriler, key=functools.cmp_to_key(karsilastir)):
            print(f"{ad}: " + " ".join(sorted(musteriler[ad], key=koltuk_anahtari)))
    else:
        raise Red(f'bilinmeyen komut: "{k}"')


reddedilen = 0
no = 0
for satir in sys.stdin:
    no += 1
    s = satir.rstrip("\n").strip(" ")
    if s == "":
        continue
    try:
        komut(s.split(" "))
    except Red as h:
        reddedilen += 1
        print(f"{no}. satır: {h}")
print(f"dolu: {len(salon)}, reddedilen: {reddedilen}")
