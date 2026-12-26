# Başvuru çözümü: beklenen çıktının kaynağı.
import sys

depolar: dict[str, dict[str, int]] = {}
siparisler = []
mevcut: dict[str, int] = {}
for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    p = s.split(" ")
    if p[0] == "DEPO":
        mevcut = {}
        depolar[p[1]] = mevcut
    elif p[0] == "SİPARİŞ":
        siparisler.append((p[1], int(p[2]), p[3] if len(p) > 3 else None))
    else:
        mevcut[p[0]] = mevcut.get(p[0], 0) + int(p[1])

for stok in depolar.values():
    for urun in [u for u, a in stok.items() if a <= 0]:
        del stok[urun]

for urun, adet, tercih in siparisler:
    sira = list(depolar)
    if tercih in depolar:
        sira = [tercih] + [d for d in sira if d != tercih]
    kalan = adet
    parcalar = []
    for d in sira:
        if kalan == 0:
            break
        stok = depolar[d]
        var = stok.get(urun, 0)
        alinan = min(var, kalan)
        if alinan > 0:
            parcalar.append(f"{d} {alinan}")
            kalan -= alinan
            if var == alinan:
                del stok[urun]
            else:
                stok[urun] = var - alinan
    if kalan > 0:
        parcalar.append(f"eksik {kalan}")
    print(f"{urun} {adet}: {', '.join(parcalar)}")


def yazi(stok: dict[str, int]) -> str:
    return ", ".join(f"{u}={a}" for u, a in stok.items()) if stok else "boş"


toplam: dict[str, int] = {}
for ad, stok in depolar.items():
    print(f"{ad}: {yazi(stok)}")
    for u, a in stok.items():
        toplam[u] = toplam.get(u, 0) + a
print(f"toplam: {yazi(toplam)} (genel {sum(toplam.values())})")
