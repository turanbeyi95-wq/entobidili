# Başvuru çözümü: beklenen çıktının kaynağı.
import sys

cocuklar: dict[str, list[str]] = {}
kisiler: dict[str, list[list]] = {}  # birim -> [[ad, maaş], ...]
kokler: list[str] = []


def topla(b: str) -> tuple[int, int]:
    n, t = len(kisiler[b]), sum(k[1] for k in kisiler[b])
    for c in cocuklar[b]:
        n2, t2 = topla(c)
        n, t = n + n2, t + t2
    return n, t


def agac(b: str, d: int) -> None:
    print(f"{'  ' * d}{b} ({len(kisiler[b])})")
    for c in cocuklar[b]:
        agac(c, d + 1)


for satir in sys.stdin:
    p = satir.split()
    if not p:
        continue
    k = p[0]
    if k == "BİRİM":
        cocuklar[p[1]] = []
        kisiler[p[1]] = []
        if p[2] == "-":
            kokler.append(p[1])
        else:
            cocuklar[p[2]].append(p[1])
    elif k == "KİŞİ":
        kisiler[p[2]].append([p[1], int(p[3])])
    elif k == "ZAM":
        for ks in kisiler[p[1]]:
            ks[1] = ks[1] * (100 + int(p[2])) // 100
    elif k == "TOPLAM":
        n, t = topla(p[1])
        print(f"{p[1]}: {n} kişi, toplam {t}")
    elif k == "AĞAÇ":
        for b in kokler:
            agac(b, 0)
