# Başvuru çözümü: beklenen çıktının kaynağı.
import sys

satirlar = sys.stdin.read().split("\n")
k = int(satirlar[0].strip())
liste = satirlar[1].strip() if len(satirlar) > 1 else ""
d = [int(p) for p in liste.split(" ")] if liste else []
if len(d) < k:
    print("pencere yok")
else:
    en_iyi, en_iyi_toplam = 0, None
    for i in range(len(d) - k + 1):
        p = d[i : i + k]
        t = sum(p)
        print(f"{i}: toplam {t}, en büyük {max(p)}")
        if en_iyi_toplam is None or t > en_iyi_toplam:
            en_iyi, en_iyi_toplam = i, t
    print(f"en büyük toplamlı pencere: {en_iyi} [{', '.join(map(str, d[en_iyi : en_iyi + k]))}]")
