# Başvuru çözümü: beklenen çıktının kaynağı.
import sys

satirlar = sys.stdin.read().split("\n")
islemler = satirlar[0].strip()
m = [[int(x) for x in s.split(" ")] for s in (t.strip() for t in satirlar[1:]) if s]
ozgun = [satir[:] for satir in m]
for op in islemler:
    r, c = len(m), len(m[0])
    if op == "S":
        m = [[m[r - 1 - i][j] for i in range(r)] for j in range(c)]
    elif op == "T":
        m = [[m[i][c - 1 - j] for i in range(r)] for j in range(c)]
    elif op == "Y":
        m = [satir[::-1] for satir in m]
    elif op == "D":
        m = m[::-1]
    else:
        raise ValueError(op)
for satir in m:
    print(" ".join(map(str, satir)))
print("özgün: " + ("evet" if m == ozgun else "hayır"))
