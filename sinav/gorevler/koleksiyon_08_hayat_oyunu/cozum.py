# Başvuru çözümü: beklenen çıktının kaynağı.
import sys

satirlar = sys.stdin.read().split("\n")
n = int(satirlar[0].strip())
izgara = [s.strip() for s in satirlar[1:] if s.strip()]
R, C = len(izgara), len(izgara[0])


def adim(g: list[str]) -> list[str]:
    yeni = []
    for i in range(R):
        satir = []
        for j in range(C):
            k = 0
            for di in (-1, 0, 1):
                for dj in (-1, 0, 1):
                    a, b = i + di, j + dj
                    if (di or dj) and 0 <= a < R and 0 <= b < C and g[a][b] == "#":
                        k += 1
            canli = g[i][j] == "#"
            satir.append("#" if k == 3 or (canli and k == 2) else ".")
        yeni.append("".join(satir))
    return yeni


durumlar = [izgara]
gorulen = {"\n".join(izgara): 0}
dongu = None
t = 0
while t < n:
    yeni = adim(durumlar[-1])
    t += 1
    anahtar = "\n".join(yeni)
    if anahtar in gorulen:
        dongu = (gorulen[anahtar], t)
        break
    gorulen[anahtar] = t
    durumlar.append(yeni)

if dongu is None:
    son = durumlar[n]
else:
    s, t = dongu
    son = durumlar[s + (n - s) % (t - s)]
for satir in son:
    print(satir)
print(f"canlı: {sum(x.count('#') for x in son)}")
if dongu is None:
    print("döngü yok")
else:
    print(f"döngü: durum {dongu[0]} = durum {dongu[1]} (periyot {dongu[1] - dongu[0]})")
