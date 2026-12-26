# Sürücü (surucu/ana.ent) + kütüphane davranışının Python karşılığı: beklenen çıktının kaynağı.
import sys

YOK = object()


def en_iyisi(d, daha_iyi):
    en = YOK
    for x in d:
        if en is YOK or daha_iyi(x, en):
            en = x
    return None if en is YOK else en


def ilk_uyan(d, kosul):
    for x in d:
        if kosul(x):
            return x
    return None


def grupla(d, anahtar):
    gruplar: dict[str, list] = {}
    for x in d:
        gruplar.setdefault(anahtar(x), []).append(x)
    return gruplar


def yok_ya_da(x, f=str):
    return "yok" if x is None else f(x)


urunler = []
for satir in sys.stdin:
    p = satir.rstrip("\r\n").split(";")
    urunler.append({"ad": p[0], "kategori": p[1], "fiyat": float(p[2]), "puan": int(p[3])})

u = en_iyisi(urunler, lambda a, b: a["fiyat"] < b["fiyat"])
print(f"en ucuz: {u['ad'] if u is not None else '-'}")
for kategori, grup in grupla(urunler, lambda x: x["kategori"]).items():
    b = en_iyisi(grup, lambda a, c: a["puan"] > c["puan"])
    print(f"{kategori}: {len(grup)} ürün, en beğenilen {b['ad'] if b is not None else '-'}")
uzun = en_iyisi([x["ad"] for x in urunler], lambda a, b: len(a) > len(b))
print(f"en uzun ad: {uzun if uzun is not None else '-'}")
print(f"ilk düşük puan: {yok_ya_da(ilk_uyan([x['puan'] for x in urunler], lambda p: p < 3))}")
pahali = ilk_uyan(urunler, lambda x: x["fiyat"] >= 1000)
print(f"ilk pahalı: {pahali['ad'] if pahali is not None else '-'} {yok_ya_da(pahali['fiyat'] if pahali else None, repr)}")
