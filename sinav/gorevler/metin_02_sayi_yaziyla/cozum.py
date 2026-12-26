import re
import sys

BIRLER = ["", "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz"]
ONLAR = ["", "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan"]
GRUPLAR = ["", "bin", "milyon", "milyar", "trilyon", "katrilyon"]
SINIR = 10**18


def uc_basamak(n: int) -> list[str]:
    s = []
    y, o, b = n // 100, n // 10 % 10, n % 10
    if y > 1:
        s.append(BIRLER[y])
    if y > 0:
        s.append("yüz")
    if o:
        s.append(ONLAR[o])
    if b:
        s.append(BIRLER[b])
    return s


def yaziyla(n: int) -> str:
    if n == 0:
        return "sıfır"
    if n < 0:
        return "eksi " + yaziyla(-n)
    gruplar = []
    while n > 0:
        gruplar.append(n % 1000)
        n //= 1000
    sozcukler = []
    for i in range(len(gruplar) - 1, -1, -1):
        g = gruplar[i]
        if g == 0:
            continue
        if i == 1 and g == 1:
            sozcukler.append("bin")
        else:
            sozcukler += uc_basamak(g)
            if i > 0:
                sozcukler.append(GRUPLAR[i])
    return " ".join(sozcukler)


for satir in sys.stdin:
    s = satir.rstrip("\r\n").strip()
    if not s:
        continue
    if not re.fullmatch(r"-?[0-9]+", s):
        print(f"geçersiz: {s}")
        continue
    n = int(s)
    if abs(n) >= SINIR:
        print(f"sınır dışı: {s}")
        continue
    print(f"{n:,}".replace(",", ".") + ": " + yaziyla(n))
