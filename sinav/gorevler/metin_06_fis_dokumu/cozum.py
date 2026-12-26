import sys
from decimal import ROUND_HALF_UP, Decimal


def yuvarla(x: float) -> int:
    # Entobi yuvarla(): kayan noktalı değerin kendisi üzerinde, yarım sıfırdan uzağa.
    return int(Decimal(x).to_integral_value(rounding=ROUND_HALF_UP))


def yerel_bicim(x: float, basamak: int) -> str:
    # Entobi yerelBiçim(n): yarım sıfırdan uzağa, binlik ayracı '.', ondalık ayracı ','.
    d = Decimal(x).quantize(Decimal(1).scaleb(-basamak), rounding=ROUND_HALF_UP)
    s = f"{d:f}"
    isaret = "-" if s.startswith("-") else ""
    s = s.lstrip("-")
    tam, _, kesir = s.partition(".")
    gruplu = f"{int(tam):,}".replace(",", ".")
    return isaret + gruplu + ("," + kesir if kesir else "")


def sayi(m: str) -> float:
    return float(m.strip().replace(",", "."))


def tutar_yazimi(kurus: int) -> str:
    return yerel_bicim(kurus / 100.0, 2)


kalemler: list[tuple[str, int]] = []
for satir in sys.stdin:
    satir = satir.rstrip("\r\n")
    if not satir.strip():
        continue
    ad, miktar, fiyat = satir.split(";")
    kalemler.append((ad.strip(), yuvarla(sayi(miktar) * sayi(fiyat) * 100)))

toplam = sum(k for _, k in kalemler)
A = max([len("TOPLAM")] + [len(ad) for ad, _ in kalemler])
T = max([len(tutar_yazimi(toplam))] + [len(tutar_yazimi(k)) for _, k in kalemler])
for ad, k in kalemler:
    print(ad.ljust(A) + "  " + tutar_yazimi(k).rjust(T))
print("-" * (A + 2 + T))
print("TOPLAM".ljust(A) + "  " + tutar_yazimi(toplam).rjust(T))
