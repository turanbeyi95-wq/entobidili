import re
import sys

for s in sys.stdin.read().split("\n")[:-1]:
    e = re.fullmatch(r"([0-9]{2}) ?([A-Za-z]{1,3}) ?([0-9]{2,4})", s)
    if e and 1 <= int(e[1]) <= 81:
        print("geçerli:", e[1], e[2].upper(), e[3])
    else:
        print("geçersiz")
