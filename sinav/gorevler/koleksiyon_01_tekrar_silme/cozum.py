# Başvuru çözümü: beklenen çıktının kaynağı.
import sys


def ilk_gecisler(d: list[int]) -> list[int]:
    gorulen: set[int] = set()
    sonuc = []
    for x in d:
        if x not in gorulen:
            gorulen.add(x)
            sonuc.append(x)
    return sonuc


def son_gecisler(d: list[int]) -> list[int]:
    return ilk_gecisler(d[::-1])[::-1]


def yazi(d: list[int]) -> str:
    return "[" + ", ".join(str(x) for x in d) + "]"


satir_sayisi = 0
silinen = 0
for satir in sys.stdin:
    s = satir.strip()
    d = [int(p) for p in s.split(" ")] if s else []
    ilk = ilk_gecisler(d)
    son = son_gecisler(d)
    satir_sayisi += 1
    silinen += len(d) - len(ilk)
    print(f"ilk: {yazi(ilk)} son: {yazi(son)}")
print(f"satır: {satir_sayisi}, silinen: {silinen}")
