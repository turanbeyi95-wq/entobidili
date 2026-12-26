# Kargo ücreti: Python başvuru çözümü (beklenen çıktının kaynağı).
# Para kuruş cinsinden tam sayıyla tutulur; yazım Entobi'nin yerelBiçim(2) davranışını taklit eder.
import math
import sys
from decimal import ROUND_HALF_UP, Decimal, getcontext

getcontext().prec = 80


def yerel_bicim(x: float, basamak: int) -> str:
    """Entobi ondalık.yerelBiçim(n): kesin ikili değer, yarım sıfırdan uzağa; binlik '.', ondalık ','."""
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


def ucret_kurus(kg: int) -> int:
    if kg <= 2:
        return 3990
    if kg <= 5:
        return 5490
    if kg <= 10:
        return 7990
    if kg <= 20:
        return 12990
    if kg <= 30:
        return 17990
    return 17990 + (kg - 30) * 650


def ondalik(m: str) -> float:
    # Entobi metin.ondalık(): kırpılır, virgül noktaya çevrilir.
    return float(m.strip().replace(",", ".").replace("_", ""))


adet = 0
toplam = 0
for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    p = s.split(" ")
    agirlik = math.ceil(ondalik(p[1]))
    hacim = int(p[2]) * int(p[3]) * int(p[4])
    desi = (hacim + 2999) // 3000
    ucretli = max(agirlik, desi)
    ucret = ucret_kurus(ucretli)
    adet += 1
    toplam += ucret
    print(f"{p[0]}: desi {desi}, ücretli {ucretli} kg, {tl(ucret)} TL")
print(f"toplam: {adet} gönderi, {tl(toplam)} TL")
