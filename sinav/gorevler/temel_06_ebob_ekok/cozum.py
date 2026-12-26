# EBOB ve EKOK: beklenen çıktının kaynağı. Python tam sayıları sınırsızdır; Entobi'de 64 bit sınırı için
# EKOK'un 10^18'i aşmadığı vakalarda denetlenir.
import math
import sys

for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    sayilar = [int(p) for p in s.split(" ")]
    assert all(abs(x) <= 10**18 for x in sayilar), s
    g = 0
    for x in sayilar:
        g = math.gcd(g, x)
    if 0 in sayilar:
        k = 0
    else:
        k = 1
        for x in sayilar:
            k = k * abs(x) // math.gcd(k, x)
    assert k <= 10**18, s
    print(f"ebob={g} ekok={k}")
