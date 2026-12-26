# Lig tablosu: ana.ent + moduller/{mac,okuma,tablo}.ent davranışının Python karşılığı (beklenen çıktının kaynağı).
# Takım adı sırası src/turkce.rs compare() ile birebir aynıdır.
import functools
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


def entobi_tam(m: str):
    m = m.strip().replace("_", "")
    if not re.fullmatch(r"[+-]?[0-9]+", m):
        return None
    x = int(m)
    return x if -(2**63) <= x < 2**63 else None


class OkumaHatasi(Exception):
    def __init__(self, tur: str, mesaj: str):
        self.tur, self.mesaj = tur, mesaj


def gol_oku(m: str):
    g = entobi_tam(m)
    return None if g is None or g < 0 else g


def satir_coz(satir: str):
    alanlar = satir.split(";")
    if len(alanlar) != 3:
        raise OkumaHatasi("alan", f"3 alan bekleniyordu, {len(alanlar)} bulundu")
    ev, dep, skor = (x.strip() for x in alanlar)
    p = skor.split("-")
    if len(p) != 2:
        raise OkumaHatasi("skor", f"geçersiz skor: '{skor}'")
    a, b = gol_oku(p[0]), gol_oku(p[1])
    if a is None or b is None:
        raise OkumaHatasi("skor", f"geçersiz skor: '{skor}'")
    if ev == dep:
        raise OkumaHatasi("aynı", f"takım kendisiyle oynayamaz: {ev}")
    return ev, dep, a, b


def hesapla(maclar):
    t = {}

    def isle(takim, atti, yedi):
        s = t.setdefault(takim, {"takım": takim, "O": 0, "G": 0, "B": 0, "M": 0, "A": 0, "Y": 0, "P": 0})
        s["O"] += 1
        s["A"] += atti
        s["Y"] += yedi
        if atti > yedi:
            s["G"] += 1
            s["P"] += 3
        elif atti == yedi:
            s["B"] += 1
            s["P"] += 1
        else:
            s["M"] += 1

    for ev, dep, a, b in maclar:
        isle(ev, a, b)
        isle(dep, b, a)

    def kars(x, y):
        for k in (lambda s: s["P"], lambda s: s["A"] - s["Y"], lambda s: s["A"]):
            if k(x) != k(y):
                return -1 if k(x) > k(y) else 1
        return tr_karsilastir(x["takım"], y["takım"])

    return sorted(t.values(), key=functools.cmp_to_key(kars))


maclar = []
sayac = {"alan": 0, "skor": 0, "aynı": 0}
for no, satir in enumerate(sys.stdin, start=1):
    satir = satir.rstrip("\n")
    if not satir.strip():
        continue
    try:
        maclar.append(satir_coz(satir))
    except OkumaHatasi as h:
        print(f"satır {no}: {h.mesaj}")
        sayac[h.tur] += 1

if not maclar:
    print("maç yok")
else:
    for i, s in enumerate(hesapla(maclar), start=1):
        av = s["A"] - s["Y"]
        avm = f"+{av}" if av > 0 else str(av)
        print(f"{i}. {s['takım']}: {s['P']} puan, {s['O']} maç ({s['G']}-{s['B']}-{s['M']}), gol {s['A']}:{s['Y']}, averaj {avm}")
toplam = sum(sayac.values())
print(f"atlanan: {toplam} (alan sayısı {sayac['alan']}, skor {sayac['skor']}, aynı takım {sayac['aynı']})")
