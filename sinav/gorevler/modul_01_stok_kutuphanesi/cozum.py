# Sürücü (surucu/ana.ent) + kütüphane davranışının Python karşılığı: beklenen çıktının kaynağı.
import sys

urunler: dict[str, int] = {}


def cikar_raporu(kod: str, adet: int) -> str:
    if kod not in urunler:
        return f"hata: '{kod}' adlı ürün yok"
    mevcut = urunler[kod]
    if mevcut < adet:
        return f"'{kod}' için yetersiz stok: istenen {adet}, mevcut {mevcut} (en çok {mevcut})"
    urunler[kod] = mevcut - adet
    return f"{kod} kalan: {mevcut - adet}"


for satir in sys.stdin:
    p = satir.strip().split(" ")
    if p[0] == "ekle":
        urunler[p[1]] = urunler.get(p[1], 0) + int(p[2])
    elif p[0] == "çıkar":
        print(cikar_raporu(p[1], int(p[2])))
    elif p[0] == "adet":
        print(f"{p[1]}: {urunler.get(p[1], 0)}")
    elif p[0] == "liste":
        print("[" + ", ".join(urunler.keys()) + "]")
    else:
        print(f"bilinmeyen komut: {p[0]}")
