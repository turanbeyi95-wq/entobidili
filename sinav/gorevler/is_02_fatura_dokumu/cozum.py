# Fatura dökümü: Python başvuru çözümü (beklenen çıktının kaynağı).
# Tutarlar kuruş cinsinden tam sayıdır. Yuvarlama Entobi'nin yuvarla()/yerelBiçim(2) davranışını taklit eder:
# yarım sıfırdan uzağa (Python round bankacı yuvarlaması yaptığı için kullanılmaz).
import sys
from decimal import ROUND_HALF_UP, Decimal, getcontext

getcontext().prec = 80


def yuvarla(x: float) -> int:
    """Entobi ondalık.yuvarla(): kesin ikili değer, yarım sıfırdan uzağa (Rust f64::round)."""
    return int(Decimal(x).to_integral_value(rounding=ROUND_HALF_UP))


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


def ondalik(m: str) -> float:
    # Entobi metin.ondalık(): kırpılır, virgül noktaya çevrilir.
    return float(m.strip().replace(",", ".").replace("_", ""))


ara_toplam = 0
kdv_toplam = 0
matrahlar: dict[int, int] = {}
kdvler: dict[int, int] = {}
for satir in sys.stdin:
    if not satir.strip():
        continue
    p = [x.strip() for x in satir.split(";")]
    ad, adet, oran = p[0], int(p[1]), int(p[3])
    fiyat = yuvarla(ondalik(p[2]) * 100)
    tutar = adet * fiyat
    kdv = yuvarla(tutar * oran / 100)
    ara_toplam += tutar
    kdv_toplam += kdv
    matrahlar[oran] = matrahlar.get(oran, 0) + tutar
    kdvler[oran] = kdvler.get(oran, 0) + kdv
    print(f"{ad}: {adet} x {tl(fiyat)} = {tl(tutar)} TL, KDV %{oran} = {tl(kdv)} TL")
print(f"ara toplam: {tl(ara_toplam)} TL")
for oran in sorted(matrahlar):
    print(f"KDV %{oran} (matrah {tl(matrahlar[oran])} TL): {tl(kdvler[oran])} TL")
print(f"KDV toplamı: {tl(kdv_toplam)} TL")
print(f"genel toplam: {tl(ara_toplam + kdv_toplam)} TL")
