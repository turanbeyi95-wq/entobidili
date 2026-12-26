# Aylık satış raporu: Python başvuru çözümü (beklenen çıktının kaynağı).
# Sıralama Entobi'nin metin karşılaştırmasını (src/turkce.rs compare) birebir taklit eder;
# para kuruş cinsinden tam sayıdır, yazım yerelBiçim(2) taklididir.
import sys
from decimal import ROUND_HALF_UP, Decimal, getcontext
from functools import cmp_to_key

getcontext().prec = 80

ALFABE = "abcçdefgğhıijklmnoöpqrsştuüvwxyz"
AYLAR = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"]


def harf_anahtari(c: str):
    if c == "I":
        kucuk, buyuk = "ı", True
    elif c == "İ":
        kucuk, buyuk = "i", True
    elif c in "âÂ":
        kucuk, buyuk = "a", c == "Â"
    elif c in "îÎ":
        kucuk, buyuk = "i", c == "Î"
    elif c in "ûÛ":
        kucuk, buyuk = "u", c == "Û"
    elif c.isupper():
        kucuk, buyuk = c.lower()[0], True
    else:
        kucuk, buyuk = c, False
    p = ALFABE.find(kucuk)
    return None if p < 0 else (p, buyuk)


def karsilastir(a: str, b: str) -> int:
    """turkce::compare: harf sırası (büyük/küçük ayrımsız), eşitlikte küçük harf önce; harf olmayanlar önce."""
    if all("a" <= c <= "z" for c in a) and all("a" <= c <= "z" for c in b):
        return (a > b) - (a < b)
    esitlik = 0
    ia, ib = iter(a), iter(b)
    while True:
        x, y = next(ia, None), next(ib, None)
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


def yerel_bicim(x: float, basamak: int) -> str:
    q = Decimal(x).quantize(Decimal(1).scaleb(-basamak), rounding=ROUND_HALF_UP)
    s = f"{q:f}"
    isaret = ""
    if s.startswith("-"):
        isaret, s = "-", s[1:]
    tam, _, kesir = s.partition(".")
    gruplar = []
    while len(tam) > 3:
        gruplar.insert(0, tam[-3:])
        tam = tam[:-3]
    gruplar.insert(0, tam)
    return isaret + ".".join(gruplar) + ("," + kesir if kesir else "")


def tl(kurus: int) -> str:
    return yerel_bicim(kurus / 100, 2)


def artik_yil(y: int) -> bool:
    return y % 4 == 0 and (y % 100 != 0 or y % 400 == 0)


def ay_gun(y: int, a: int) -> int:
    if a in (4, 6, 9, 11):
        return 30
    if a == 2:
        return 29 if artik_yil(y) else 28
    return 31


def tarih_coz(m: str):
    p = m.split(".")
    if len(p) != 3 or [len(x) for x in p] != [2, 2, 4] or not all(x.isdigit() and x.isascii() for x in p):
        return None
    g, a, y = int(p[0]), int(p[1]), int(p[2])
    if not (1 <= a <= 12 and 1 <= g <= ay_gun(y, a)):
        return None
    return y, a


def adet_coz(m: str):
    if not (m.isdigit() and m.isascii()):
        return None
    n = int(m)
    return n if 1 <= n <= 10000 else None


def fiyat_coz(m: str):
    tam, virgul, kesir = m.partition(",")
    if not (tam.isdigit() and tam.isascii()):
        return None
    if virgul and not (1 <= len(kesir) <= 2 and kesir.isdigit() and kesir.isascii()):
        return None
    kurus = int(tam) * 100 + (int(kesir.ljust(2, "0")) if virgul else 0)
    return kurus if kurus > 0 else None


aylar: dict[int, list[int]] = {}
musteriler: dict[str, int] = {}
urunler: dict[str, int] = {}
genel = gecerli = hatali = 0
satirlar = sys.stdin.read().split("\n")
for no, satir in enumerate(satirlar, start=1):
    if no == 1 or not satir.strip():
        continue
    p = [x.strip() for x in satir.split(";")]
    hata = None
    if len(p) != 5:
        hata = "alan sayısı yanlış"
    elif (t := tarih_coz(p[0])) is None:
        hata = f"geçersiz tarih '{p[0]}'"
    elif (adet := adet_coz(p[3])) is None:
        hata = f"geçersiz adet '{p[3]}'"
    elif (fiyat := fiyat_coz(p[4])) is None:
        hata = f"geçersiz fiyat '{p[4]}'"
    if hata is not None:
        hatali += 1
        print(f"satır {no}: {hata}")
        continue
    gecerli += 1
    tutar = adet * fiyat
    anahtar = t[0] * 100 + t[1]
    o = aylar.setdefault(anahtar, [0, 0])
    o[0] += 1
    o[1] += tutar
    musteriler[p[1]] = musteriler.get(p[1], 0) + tutar
    urunler[p[2]] = urunler.get(p[2], 0) + adet
    genel += tutar

print("aylar:")
for anahtar in sorted(aylar):
    sayi, tutar = aylar[anahtar]
    print(f"{AYLAR[anahtar % 100 - 1]} {anahtar // 100}: {sayi} satış, {tl(tutar)} TL")
print("müşteriler:")
for ad in sorted(musteriler, key=cmp_to_key(karsilastir)):
    print(f"{ad}: {tl(musteriler[ad])} TL")
en_iyi = None
for ad, n in urunler.items():
    if en_iyi is None or n > urunler[en_iyi] or (n == urunler[en_iyi] and karsilastir(ad, en_iyi) < 0):
        en_iyi = ad
print(f"en çok satan ürün: {en_iyi} ({urunler[en_iyi]} adet)" if en_iyi is not None else "en çok satan ürün: yok")
print(f"genel toplam: {tl(genel)} TL")
print(f"geçerli satır: {gecerli}, hatalı satır: {hatali}")
