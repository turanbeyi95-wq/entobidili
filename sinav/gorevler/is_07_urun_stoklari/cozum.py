# Başvuru çözümü: beklenen çıktının kaynağı.
import sys

urunler: dict[str, dict] = {}
for satir in sys.stdin:
    p = satir.split()
    if not p:
        continue
    k = p[0]
    if k == "ÜRÜN":
        if p[1] in urunler:
            print(f"zaten var {p[1]}")
        else:
            urunler[p[1]] = {"ad": p[2], "adet": 0, "fiyat": int(p[3])}
    elif k == "RAPOR":
        print("--- rapor")
        toplam = 0
        for kod, u in urunler.items():
            tutar = u["adet"] * u["fiyat"]
            toplam += tutar
            print(f"{kod} {u['ad']} {u['adet']} x {u['fiyat']} = {tutar}")
        print(f"toplam {toplam}")
    else:
        kod, n = p[1], int(p[2])
        if kod not in urunler:
            print(f"bilinmeyen {kod}")
            continue
        u = urunler[kod]
        if k == "GİRİŞ":
            u["adet"] += n
        elif k == "ÇIKIŞ":
            if u["adet"] < n:
                print(f"yetersiz {kod}: istenen {n}, var {u['adet']}")
            else:
                u["adet"] -= n
        elif k == "ZAM":
            u["fiyat"] = u["fiyat"] * (100 + n) // 100
