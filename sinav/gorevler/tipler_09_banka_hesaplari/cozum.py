# Başvuru çözümü: beklenen çıktının kaynağı.
import sys

hesaplar: dict[str, list[int]] = {}  # ad -> [bakiye, işlem]


def var(ad: str) -> bool:
    if ad not in hesaplar:
        print(f"hesap yok: {ad}")
        return False
    return True


for satir in sys.stdin:
    p = satir.split()
    if not p:
        continue
    k = p[0]
    if k == "AÇ":
        if p[1] in hesaplar:
            print(f"zaten açık: {p[1]}")
        else:
            hesaplar[p[1]] = [int(p[2]), 0]
    elif k == "YATIR":
        if var(p[1]):
            h = hesaplar[p[1]]
            h[0] += int(p[2])
            h[1] += 1
    elif k == "ÇEK":
        if var(p[1]):
            h = hesaplar[p[1]]
            t = int(p[2])
            if h[0] < t:
                print(f"yetersiz bakiye: {p[1]}")
            else:
                h[0] -= t
                h[1] += 1
    elif k == "AKTAR":
        if var(p[1]) and var(p[2]):
            a, b = hesaplar[p[1]], hesaplar[p[2]]
            t = int(p[3])
            if a[0] < t:
                print(f"yetersiz bakiye: {p[1]}")
            else:
                a[0] -= t
                b[0] += t
                a[1] += 1
                b[1] += 1
    elif k == "FAİZ":
        y = int(p[1])
        for h in hesaplar.values():
            h[0] += h[0] * y // 100
    elif k == "DÖKÜM":
        print("--- döküm")
        for ad, h in hesaplar.items():
            print(f"{ad}: {h[0]} (işlem {h[1]})")
