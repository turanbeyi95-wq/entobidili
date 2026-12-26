# Başvuru çözümü: beklenen çıktının kaynağı.
import sys


def cevapla(d: list[int], hedef: int) -> str:
    ilk_yer: dict[int, int] = {}
    adet: dict[int, int] = {}
    bulunan = None
    cift = 0
    for j, x in enumerate(d):
        tumleyen = hedef - x
        cift += adet.get(tumleyen, 0)
        if bulunan is None and tumleyen in ilk_yer:
            bulunan = (ilk_yer[tumleyen], j)
        if x not in ilk_yer:
            ilk_yer[x] = j
        adet[x] = adet.get(x, 0) + 1
    if bulunan is None:
        return f"{hedef}: yok"
    return f"{hedef}: {bulunan[0]} {bulunan[1]} ({cift} çift)"


satirlar = sys.stdin.read().split("\n")
ilk = satirlar[0].strip()
d = [int(p) for p in ilk.split(" ")] if ilk else []
for satir in satirlar[1:]:
    s = satir.strip()
    if s:
        print(cevapla(d, int(s)))
