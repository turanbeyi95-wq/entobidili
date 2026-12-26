import sys


def bolen_toplami(n: int) -> int:
    if n == 1:
        return 0
    toplam, i = 1, 2
    while i * i <= n:
        if n % i == 0:
            toplam += i
            es = n // i
            if es != i:
                toplam += es
        i += 1
    return toplam


mukemmel = 0
for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    n = int(s)
    t = bolen_toplami(n)
    tur = "mükemmel" if t == n else ("artık" if t > n else "eksik")
    if t == n:
        mukemmel += 1
    print(f"{n}: {t} {tur}")
print(f"mükemmel sayısı: {mukemmel}")
