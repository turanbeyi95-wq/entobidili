# Başvuru çözümü: beklenen çıktının kaynağı.
import re
import sys

ALT, UST = -(2**63), 2**63 - 1

gecerli = 0
toplam = 0
no = 0
for satir in sys.stdin:
    no += 1
    s = satir.rstrip("\n").strip(" \t")
    if s == "":
        print(f"{no}: boş satır")
    elif re.fullmatch(r"[+-]?[0-9]+", s):
        v = int(s)
        if ALT <= v <= UST:
            gecerli += 1
            toplam += v
            print(f"{no}: {v}")
        else:
            print(f'{no}: aralık dışında "{s}"')
    else:
        print(f'{no}: sayı değil "{s}"')
print(f"geçerli: {gecerli}, toplam: {toplam}")
