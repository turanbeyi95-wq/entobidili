# Sepet kampanyaları: Python başvuru çözümü (beklenen çıktının kaynağı).
# Tutarlar kuruş cinsinden tam sayıdır. Yüzde indirimi Entobi'nin yuvarla() davranışıyla kuruşa yuvarlanır:
# yarım sıfırdan uzağa (Python round bankacı yuvarlaması yaptığı için kullanılmaz).
import sys
from decimal import ROUND_HALF_UP, Decimal, getcontext

getcontext().prec = 80


def yuvarla(x: float) -> int:
    """Entobi ondalık.yuvarla(): kesin ikili değer, yarım sıfırdan uzağa (Rust f64::round)."""
    return int(Decimal(x).to_integral_value(rounding=ROUND_HALF_UP))


def yerel_bicim(x: float, basamak: int) -> str:
    q = Decimal(x).quantize(Decimal(1).scaleb(-basamak), rounding=ROUND_HALF_UP)
    s = f"{q:f}"
    isaret = ""
    if s.startswith("-"):
        isaret, s = "-", s[1:]
    tam, _, kesir = s.partition(".")
    gruplar = []
    while len(tam) > 3:
        gruplar.insert(0, tam[-3:])
        tam = tam[:-3]
    gruplar.insert(0, tam)
    return isaret + ".".join(gruplar) + ("," + kesir if kesir else "")


def tl(kurus: int) -> str:
    return yerel_bicim(kurus / 100, 2)


def kurus(m: str) -> int:
    # Entobi: (metin.ondalık() * 100).yuvarla()
    return yuvarla(float(m.strip().replace(",", ".").replace("_", "")) * 100)


urunler = []  # (ad, kategori, adet, fiyat)
yuzde: dict[str, int] = {}  # kategori → en yüksek oran
coklu: dict[str, tuple[int, int]] = {}  # ürün adı → (x, y)
sepet = []  # (eşik, indirim)
for satir in sys.stdin:
    if not satir.strip():
        continue
    p = [x.strip() for x in satir.split(";")]
    if p[0] == "ÜRÜN":
        urunler.append((p[1], p[2], int(p[3]), kurus(p[4])))
    elif p[1] == "YÜZDE":
        yuzde[p[2]] = max(yuzde.get(p[2], 0), int(p[3]))
    elif p[1] == "ÇOKLU":
        coklu[p[2]] = (int(p[3]), int(p[4]))
    else:
        sepet.append((kurus(p[2]), kurus(p[3])))

ara = 0
toplam_indirim = 0
for ad, kategori, adet, fiyat in urunler:
    tutar = adet * fiyat
    satir = f"{ad} x{adet}: {tl(tutar)} TL"
    kalan = tutar
    if ad in coklu:
        x, y = coklu[ad]
        bedava = (adet // x) * (x - y)
        ind = bedava * fiyat
        if ind > 0:
            satir += f" | {x} al {y} öde -{tl(ind)} TL"
            kalan -= ind
    if kategori in yuzde:
        o = yuzde[kategori]
        ind = yuvarla(kalan * o / 100)
        if ind > 0:
            satir += f" | %{o} indirim -{tl(ind)} TL"
            kalan -= ind
    toplam_indirim += tutar - kalan
    ara += kalan
    print(satir + f" | net {tl(kalan)} TL")

print(f"ara toplam: {tl(ara)} TL")
uygun = [s for s in sepet if s[0] <= ara]
odenecek = ara
if uygun:
    esik, ind = max(uygun, key=lambda s: s[1])
    ind = min(ind, ara)
    if ind > 0:
        print(f"sepet indirimi ({tl(esik)} TL ve üzeri): -{tl(ind)} TL")
        odenecek -= ind
        toplam_indirim += ind
print(f"ödenecek: {tl(odenecek)} TL")
print(f"toplam indirim: {tl(toplam_indirim)} TL")
