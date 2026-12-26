# Satranç hamleleri: ana.ent + moduller/satranc.ent davranışının Python karşılığı (beklenen çıktının kaynağı).
# Küçük harfe çevirme src/turkce.rs to_lower ile aynıdır (I → ı, İ → i).
import sys

TASLAR = ["şah", "vezir", "kale", "fil", "at", "piyon"]


def tr_kucuk(s: str) -> str:
    out, i = [], 0
    while i < len(s):
        c = s[i]
        if c == "I":
            out.append("ı")
        elif c == "İ":
            out.append("i")
        elif c == "i" and i + 1 < len(s) and s[i + 1] == "̇":
            out.append("i")
            i += 1
        else:
            out.append(c.lower())
        i += 1
    return "".join(out)


def kare(m: str):
    if len(m) != 2 or m[0] not in "abcdefgh" or m[1] not in "12345678":
        return None
    return ("abcdefgh".index(m[0]) + 1, int(m[1]))


def cozumle(satir: str):
    p = tr_kucuk(satir.strip()).split(" ")
    if len(p) != 4 or p[0] not in ("beyaz", "siyah") or p[1] not in TASLAR:
        return None
    a, b = kare(p[2]), kare(p[3])
    if a is None or b is None:
        return None
    return p[0], p[1], a, b


def gecerli_mi(renk, tas, a, b) -> bool:
    dx = abs(b[0] - a[0])
    ileri = b[1] - a[1]
    baslangic = 2
    if renk == "siyah":
        ileri, baslangic = -ileri, 7
    dy = abs(ileri)
    if dx == 0 and dy == 0:
        return False
    if tas == "şah":
        return dx <= 1 and dy <= 1
    if tas == "vezir":
        return dx == 0 or dy == 0 or dx == dy
    if tas == "kale":
        return dx == 0 or dy == 0
    if tas == "fil":
        return dx == dy
    if tas == "at":
        return (dx, dy) in ((1, 2), (2, 1))
    return dx == 0 and (ileri == 1 or (ileri == 2 and a[1] == baslangic))


def ad(k) -> str:
    return "abcdefgh"[k[0] - 1] + str(k[1])


sayilar = {t: 0 for t in TASLAR}
anlasilan = gecerli = 0
for satir in sys.stdin:
    satir = satir.rstrip("\n")
    if not satir.strip():
        continue
    h = cozumle(satir)
    if h is None:
        print(f"anlaşılmadı: {satir.strip()}")
        continue
    anlasilan += 1
    sonuc = "geçersiz"
    if gecerli_mi(*h):
        sonuc = "geçerli"
        gecerli += 1
        sayilar[h[1]] += 1
    print(f"{h[0]} {h[1]} {ad(h[2])}-{ad(h[3])}: {sonuc}")
print(f"geçerli: {gecerli} / {anlasilan}")
print(", ".join(f"{t} {n}" for t, n in sayilar.items()))
