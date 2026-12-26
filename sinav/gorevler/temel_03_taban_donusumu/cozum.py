# Taban dönüşümü: beklenen çıktının kaynağı.
# Rakamlar yalnız ASCII 0-9, A-Z, a-z; Türkçe ı, İ, ç... rakam değildir (açık tabloyla, str.upper/lower kullanılmadan).
import sys

RAKAMLAR = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"
KUCUK = "0123456789abcdefghijklmnopqrstuvwxyz"
DEGER = {c: i for i, c in enumerate(RAKAMLAR)}
DEGER.update({c: i for i, c in enumerate(KUCUK)})


def cevir(sayi: str, kaynak: int, hedef: int) -> str:
    if not (2 <= kaynak <= 36 and 2 <= hedef <= 36):
        return "geçersiz taban"
    eksi = sayi.startswith("-")
    govde = sayi[1:] if eksi else sayi
    deger = 0
    for c in govde:
        d = DEGER.get(c)
        if d is None or d >= kaynak:
            return f"geçersiz rakam: {c}"
        deger = deger * kaynak + d
    assert deger <= 10**18, sayi
    if deger == 0:
        return "0"
    parcalar = []
    while deger > 0:
        parcalar.append(RAKAMLAR[deger % hedef])
        deger //= hedef
    return ("-" if eksi else "") + "".join(reversed(parcalar))


for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    p = s.split(" ")
    print(cevir(p[0], int(p[1]), int(p[2])))
