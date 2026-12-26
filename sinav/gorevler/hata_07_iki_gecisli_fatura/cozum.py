# Başvuru çözümü: beklenen çıktının kaynağı. Tutarlar Entobi gibi ondalık (float) hesaplanır;
# yerelBiçim(2) yarımı sıfırdan uzağa yuvarlar (src/kutuphane/uygulama.rs fmt_fixed): Decimal(x) kesin ikili değerdir.
import re
import sys
from decimal import ROUND_HALF_UP, Decimal


def yerel_bicim(x: float) -> str:
    t = str(Decimal(x).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP))
    isaret = ""
    if t.startswith("-"):
        isaret, t = "-", t[1:]
    tam, kesir = t.split(".")
    gruplar = []
    while len(tam) > 3:
        gruplar.insert(0, tam[-3:])
        tam = tam[:-3]
    gruplar.insert(0, tam)
    return isaret + ".".join(gruplar) + "," + kesir


class SatirHatasi(Exception):
    pass


def kalem_coz(s):
    p = [x.strip() for x in s.split(";")]
    if len(p) != 3:
        raise SatirHatasi(f"3 alan bekleniyordu, {len(p)} alan var")
    urun, adet_m, fiyat_m = p
    if urun == "":
        raise SatirHatasi("ürün adı boş")
    if adet_m == "":
        raise SatirHatasi("adet boş")
    if not re.fullmatch(r"[+-]?[0-9]+", adet_m):
        raise SatirHatasi(f'adet tam sayı değil: "{adet_m}"')
    adet = int(adet_m)
    if adet < 1 or adet > 10000:
        raise SatirHatasi(f'adet 1-10000 arasında değil: "{adet_m}"')
    if fiyat_m == "":
        raise SatirHatasi("fiyat boş")
    if not re.fullmatch(r"[+-]?[0-9]+([.,][0-9]+)?", fiyat_m):
        raise SatirHatasi(f'fiyat sayı değil: "{fiyat_m}"')
    fiyat = float(fiyat_m.replace(",", "."))
    if fiyat < 0:
        raise SatirHatasi(f'fiyat negatif: "{fiyat_m}"')
    return urun, adet, fiyat


kalemler, hatalar = [], []
no = 0
for satir in sys.stdin:
    no += 1
    s = satir.rstrip("\n").strip()
    if s == "":
        continue
    try:
        kalemler.append(kalem_coz(s))
    except SatirHatasi as h:
        hatalar.append(f"{no}. satır: {h}")

toplam = 0.0
print("kalemler:")
for urun, adet, fiyat in kalemler:
    toplam += adet * fiyat
    print(f"  {urun}: {adet} x {yerel_bicim(fiyat)} = {yerel_bicim(adet * fiyat)}")
if not kalemler:
    print("  (yok)")
print("hatalı satırlar:")
for h in hatalar:
    print("  " + h)
if not hatalar:
    print("  (yok)")
print(f"toplam: {yerel_bicim(toplam)} ({len(kalemler)} kalem, {len(hatalar)} hatalı satır)")
