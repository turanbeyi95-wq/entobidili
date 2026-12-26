# Başvuru çözümü: beklenen çıktının kaynağı.
import re
import sys


class AdresHatasi(Exception):
    pass


def parca_coz(p, sira):
    if p == "":
        raise AdresHatasi(f"{sira}. parça boş")
    if not re.fullmatch(r"[0-9]+", p):
        raise AdresHatasi(f'{sira}. parça sayı değil: "{p}"')
    if len(p) > 1 and p[0] == "0":
        raise AdresHatasi(f'{sira}. parça başında sıfır var: "{p}"')
    if int(p) > 255:
        raise AdresHatasi(f'{sira}. parça 255\'ten büyük: "{p}"')
    return int(p)


def adres_coz(m):
    p = m.split(".")
    if len(p) != 4:
        raise AdresHatasi(f"4 parça olmalı, {len(p)} parça var")
    deger = 0
    for i, x in enumerate(p, 1):
        deger = deger * 256 + parca_coz(x, i)
    return deger


gecerli = gecersiz = 0
for satir in sys.stdin:
    s = satir.rstrip("\n").strip()
    if s == "":
        continue
    try:
        n = adres_coz(s)
        gecerli += 1
        print(f"{s} -> {n}")
    except AdresHatasi as h:
        gecersiz += 1
        print(f"{s} -> hata: {h}")
print(f"geçerli: {gecerli}, geçersiz: {gecersiz}")
