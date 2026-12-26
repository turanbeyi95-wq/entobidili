# Başvuru çözümü: beklenen çıktının kaynağı.
import sys

satirlar = [s.split() for s in sys.stdin if s.strip()]
g, y = int(satirlar[0][0]), int(satirlar[0][1])
izgara = [["."] * g for _ in range(y)]
for p in satirlar[1:]:
    k = p[0]
    if k == "YAZ":
        izgara[int(p[1])][int(p[2])] = p[3]
    elif k == "SATIR":
        izgara[int(p[1])] = [p[2]] * g
    elif k == "KOPYALA":
        izgara[int(p[2])] = list(izgara[int(p[1])])
    elif k == "TAKAS":
        a, b = int(p[1]), int(p[2])
        izgara[a], izgara[b] = izgara[b], izgara[a]
    elif k == "SÜTUN":
        for r in izgara:
            r[int(p[1])] = p[2]
    elif k == "GÖSTER":
        for r in izgara:
            print("".join(r))
        print("--")
