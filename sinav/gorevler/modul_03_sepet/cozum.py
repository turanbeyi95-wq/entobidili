# Alışveriş sepeti: ana.ent + moduller/sepet.ent davranışının Python karşılığı (beklenen çıktının kaynağı).
import re
import sys
from decimal import ROUND_HALF_UP, Decimal


def entobi_tam(m: str):
    # Entobi metin.tam(): kırpar, '_' atar, [+-]?rakamlar (64 bit); değilse hata (burada None).
    m = m.strip().replace("_", "")
    if not re.fullmatch(r"[+-]?[0-9]+", m):
        return None
    x = int(m)
    return x if -(2**63) <= x < 2**63 else None


def entobi_ondalik(m: str):
    # Entobi metin.ondalık(): kırpar, ',' → '.', '_' atar, Rust f64 dil bilgisi.
    m = m.strip().replace(",", ".").replace("_", "")
    if not re.fullmatch(r"[+-]?(([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?|inf|infinity|nan)", m, re.I):
        return None
    return float(m)


def yerel_bicim(x: float, d: int) -> str:
    # Entobi ondalık.yerelBiçim(d): ikili değerin kesin açılımı, yarım sıfırdan uzağa; binlik '.', ondalık ','.
    t = format(Decimal(x).quantize(Decimal(1).scaleb(-d), rounding=ROUND_HALF_UP), "f")
    isaret = "-" if t.startswith("-") else ""
    t = t.lstrip("-")
    tam, _, kesir = t.partition(".")
    gruplu = ""
    for i, c in enumerate(tam):
        if i > 0 and (len(tam) - i) % 3 == 0:
            gruplu += "."
        gruplu += c
    return isaret + gruplu + ("," + kesir if kesir else "")


def tl(x: float) -> str:
    return yerel_bicim(x, 2) + " TL"


kalemler: list[list] = []  # [ürün, adet, birim fiyat], eklenme sırasıyla


def bul(urun: str):
    for i, k in enumerate(kalemler):
        if k[0] == urun:
            return i
    return None


def ara_toplam() -> float:
    t = 0.0
    for _, adet, fiyat in kalemler:
        t += adet * fiyat
    return t


def kargo() -> float:
    if ara_toplam() >= 500:
        return 0.0
    return 49.9


def goster():
    if not kalemler:
        print("sepet boş")
        return
    for urun, adet, fiyat in kalemler:
        print(f"{urun}: {adet} x {tl(fiyat)} = {tl(adet * fiyat)}")
    a, k = ara_toplam(), kargo()
    print(f"ara toplam: {tl(a)}")
    print("kargo: ücretsiz" if k == 0 else f"kargo: {tl(k)}")
    print(f"ödenecek: {tl(a + k)}")


for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    p = s.split(" ")
    if p[0] == "ekle" and len(p) == 4:
        adet, fiyat = entobi_tam(p[2]), entobi_ondalik(p[3])
        if adet is not None and adet > 0 and fiyat is not None and fiyat >= 0:
            i = bul(p[1])
            if i is None:
                kalemler.append([p[1], adet, fiyat])
            else:
                kalemler[i][1] += adet
            continue
    elif p[0] == "sil" and len(p) == 2:
        i = bul(p[1])
        if i is None:
            print(f"sepette yok: {p[1]}")
        else:
            del kalemler[i]
        continue
    elif p[0] == "göster" and len(p) == 1:
        goster()
        continue
    print(f"geçersiz komut: {s}")
