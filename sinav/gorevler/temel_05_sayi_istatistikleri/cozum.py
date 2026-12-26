# Sayı istatistikleri: beklenen çıktının kaynağı.
# Entobi anlamı: biçimle(n) yarımı sıfırdan uzağa yuvarlar (Decimal ROUND_HALF_UP, ikili değerin kesin açılımı
# üzerinde); Python'un format/round'u bankacı yuvarlaması yapar. Ondalık toplamlar sıralı döngüyle yapılır:
# Python 3.12+ sum() telafili toplar, Entobi'nin düz toplamından son basamakta ayrışabilir.
import math
import sys
from decimal import ROUND_HALF_UP, Decimal


def bicimle(x: float, basamak: int) -> str:
    return str(Decimal(x).quantize(Decimal(1).scaleb(-basamak), rounding=ROUND_HALF_UP))


sayilar = []
for satir in sys.stdin:
    s = satir.strip()
    if s:
        sayilar.append(int(s))

if not sayilar:
    print("veri yok")
else:
    n = len(sayilar)
    toplam = sum(sayilar)  # tam sayılar: kesin
    ortalama = toplam / n
    kareler = 0.0
    for x in sayilar:
        kareler += (x - ortalama) * (x - ortalama)
    sirali = sorted(sayilar)
    if n % 2 == 1:
        medyan = float(sirali[n // 2])
    else:
        medyan = (sirali[n // 2 - 1] + sirali[n // 2]) / 2
    print(f"adet: {n}")
    print(f"toplam: {toplam}")
    print(f"en küçük: {sirali[0]}")
    print(f"en büyük: {sirali[-1]}")
    print(f"ortalama: {bicimle(ortalama, 2)}")
    print(f"medyan: {bicimle(medyan, 1)}")
    print(f"standart sapma: {bicimle(math.sqrt(kareler / n), 2)}")
