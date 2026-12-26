import sys
from collections import deque

izgara = [list(s.rstrip("\r\n")) for s in sys.stdin]
Y, G = len(izgara), len(izgara[0])
HARF = ["k", "d", "g", "b"]  # öncelik: kuzey, doğu, güney, batı
DS = [-1, 0, 1, 0]
DK = [0, 1, 0, -1]


def gecilir(s: int, k: int) -> bool:
    return 0 <= s < Y and 0 <= k < G and izgara[s][k] != "#"


# Her hücrenin en yakın çıkışa uzaklığı: bütün çıkışlardan aynı anda genişlik öncelikli arama.
u = [[-1] * G for _ in range(Y)]
q = deque()
for s in range(Y):
    for k in range(G):
        if izgara[s][k] == "Ç":
            u[s][k] = 0
            q.append((s, k))
        if izgara[s][k] == "B":
            bs, bk = s, k
while q:
    s, k = q.popleft()
    for y in range(4):
        ns, nk = s + DS[y], k + DK[y]
        if gecilir(ns, nk) and u[ns][nk] == -1:
            u[ns][nk] = u[s][k] + 1
            q.append((ns, nk))

if u[bs][bk] == -1:
    gor = {(bs, bk)}
    q = deque([(bs, bk)])
    while q:
        s, k = q.popleft()
        for y in range(4):
            n = (s + DS[y], k + DK[y])
            if gecilir(*n) and n not in gor:
                gor.add(n)
                q.append(n)
    print(f"çıkış yok (ulaşılabilir hücre: {len(gor)})")
else:
    # Sözlük sırasında en küçük en kısa yol: her adımda uzaklığı bir azalan ilk komşu (öncelik sırasıyla).
    yol, s, k = [], bs, bk
    while u[s][k] > 0:
        for y in range(4):
            ns, nk = s + DS[y], k + DK[y]
            if gecilir(ns, nk) and u[ns][nk] == u[s][k] - 1:
                yol.append(HARF[y])
                s, k = ns, nk
                break
        if u[s][k] > 0:
            izgara[s][k] = "*"
    print(f"uzunluk: {len(yol)}")
    print(f"yol: {''.join(yol)}")
    for satir in izgara:
        print("".join(satir))
