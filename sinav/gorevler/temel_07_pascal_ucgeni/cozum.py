# Pascal üçgeni ve binom katsayıları: beklenen çıktının kaynağı (math.comb kesin; Python tam sayıları sınırsız).
import math
import sys

EN_BUYUK_N = 66
assert max(math.comb(EN_BUYUK_N, k) for k in range(EN_BUYUK_N + 1)) < 2**63

for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    p = [int(x) for x in s.split(" ")]
    n = p[0]
    if not (0 <= n <= EN_BUYUK_N):
        print("geçersiz")
    elif len(p) == 1:
        print(" ".join(str(math.comb(n, k)) for k in range(n + 1)))
    else:
        k = p[1]
        print(math.comb(n, k) if 0 <= k <= n else 0)
