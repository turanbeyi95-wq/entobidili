import math
import sys
from decimal import ROUND_HALF_UP, Decimal


def bicimle(x: float, basamak: int = 2) -> str:
    # Entobi biçimle: ikilik değerin kesin açılımı, yarım sıfırdan uzağa.
    return f"{Decimal(x).quantize(Decimal(1).scaleb(-basamak), rounding=ROUND_HALF_UP):f}"


def sayi(m: str):
    try:
        return float(m)
    except ValueError:
        return None


def cozumle(satir: str):
    p = satir.split(" ")
    olcu = []
    for m in p[1:]:
        x = sayi(m)
        if x is None or x <= 0:
            return None
        olcu.append(x)
    ad, n = p[0], len(olcu)
    if ad == "daire" and n == 1:
        r = olcu[0]
        return ad, math.pi * r * r, 2 * math.pi * r
    if ad == "kare" and n == 1:
        a = olcu[0]
        return ad, a * a, 4 * a
    if ad == "dikdörtgen" and n == 2:
        e, b = olcu
        return ad, e * b, 2 * (e + b)
    if ad == "üçgen" and n == 3:
        a, b, c = olcu
        if a + b > c and a + c > b and b + c > a:
            cevre = a + b + c
            s = cevre / 2
            return ad, math.sqrt(s * (s - a) * (s - b) * (s - c)), cevre
    return None


sekiller = []
toplam = 0.0
no = 0
for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    no += 1
    sk = cozumle(s)
    if sk is None:
        print(f"{no}. geçersiz")
        continue
    ad, alan, cevre = sk
    print(f"{no}. {ad}: alan {bicimle(alan)}, çevre {bicimle(cevre)}")
    sekiller.append(sk)
    toplam += alan

sirali = sorted(sekiller, key=lambda sk: -sk[1])  # kararlı
print("büyükten küçüğe: " + (", ".join(f"{ad} {bicimle(alan)}" for ad, alan, _ in sirali) or "-"))
print(f"toplam alan: {bicimle(toplam)}")
