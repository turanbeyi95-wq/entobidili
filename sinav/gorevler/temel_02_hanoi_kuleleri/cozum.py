# Hanoi kuleleri: beklenen çıktının kaynağı.
import sys

CUBUKLAR = ("A", "B", "C")
EN_COK_DISK = 10


def tasi(n: int, kaynak: str, hedef: str, ara: str, hamleler: list) -> None:
    if n == 0:
        return
    tasi(n - 1, kaynak, ara, hedef, hamleler)
    hamleler.append((n, kaynak, hedef))
    tasi(n - 1, ara, hedef, kaynak, hamleler)


for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    p = s.split(" ")
    n = int(p[0])
    kaynak, hedef = p[1], p[2]
    if not (0 <= n <= EN_COK_DISK) or kaynak not in CUBUKLAR or hedef not in CUBUKLAR or kaynak == hedef:
        print("geçersiz")
        continue
    ara = next(c for c in CUBUKLAR if c not in (kaynak, hedef))
    hamleler: list = []
    tasi(n, kaynak, hedef, ara, hamleler)
    for k, (d, x, y) in enumerate(hamleler, 1):
        print(f"{k}. disk {d}: {x} -> {y}")
    print(f"toplam: {len(hamleler)} hamle")
