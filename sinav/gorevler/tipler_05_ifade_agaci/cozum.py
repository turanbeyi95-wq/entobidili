import sys

sys.setrecursionlimit(20000)
ISLECLER = "+-*/%"


def sayi_mi(p: str) -> bool:
    g = p[1:] if p.startswith("-") else p
    return g.isdigit() and g.isascii()


def ayristir(parcalar, i):
    """(düğüm, sonraki sıra) ya da None. Düğüm: ('s', n) ya da ('i', işleç, sol, sağ)."""
    if i >= len(parcalar):
        return None
    p = parcalar[i]
    if p in ISLECLER:
        sol = ayristir(parcalar, i + 1)
        if sol is None:
            return None
        sag = ayristir(parcalar, sol[1])
        if sag is None:
            return None
        return ("i", p, sol[0], sag[0]), sag[1]
    if sayi_mi(p):
        return ("s", int(p)), i + 1
    return None


def yazim(d) -> str:
    if d[0] == "s":
        return str(d[1])
    return f"({yazim(d[2])} {d[1]} {yazim(d[3])})"


def hesapla(d):
    if d[0] == "s":
        return d[1]
    a, b = hesapla(d[2]), hesapla(d[3])
    if a is None or b is None:
        return None
    op = d[1]
    if op == "+":
        return a + b
    if op == "-":
        return a - b
    if op == "*":
        return a * b
    if b == 0:
        return None
    return a // b if op == "/" else a % b  # Python // ve %: tabana yuvarlama, bölenin işareti


def derinlik(d) -> int:
    return 1 if d[0] == "s" else 1 + max(derinlik(d[2]), derinlik(d[3]))


gecerli = tanimsiz = hatali = 0
for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    parcalar = s.split(" ")
    r = ayristir(parcalar, 0)
    if r is None or r[1] != len(parcalar):
        print("hatalı ifade")
        hatali += 1
        continue
    d = r[0]
    v = hesapla(d)
    if v is None:
        print(f"{yazim(d)} = tanımsız (derinlik {derinlik(d)})")
        tanimsiz += 1
    else:
        print(f"{yazim(d)} = {v} (derinlik {derinlik(d)})")
        gecerli += 1
print(f"geçerli: {gecerli}, tanımsız: {tanimsiz}, hatalı: {hatali}")
