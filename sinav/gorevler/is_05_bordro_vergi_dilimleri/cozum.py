# Bordro (kümülatif gelir vergisi): Python başvuru çözümü (beklenen çıktının kaynağı).
# Tutarlar kuruş cinsinden tam sayıdır. Her yuvarlama Entobi'nin yuvarla() davranışıdır: yarım sıfırdan uzağa.
import sys
from decimal import ROUND_HALF_UP, Decimal, getcontext

getcontext().prec = 80

AYLAR = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"]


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


def oran(kurus: int, pay: int, payda: int) -> int:
    """kuruş × pay / payda, kuruşa yuvarlanmış (Entobi: (k * pay / payda.ondalık()).yuvarla())."""
    return yuvarla(kurus * pay / payda)


# (alt sınır, o sınıra kadarki vergi, oran) — kuruş
DILIMLER = [(0, 0, 15), (15_000_000, 2_250_000, 20), (40_000_000, 7_250_000, 27), (100_000_000, 23_450_000, 35)]


def dilim(k: int):
    secilen = DILIMLER[0]
    for d in DILIMLER:
        if k > d[0]:
            secilen = d
    return secilen


def vergi(k: int) -> int:
    alt, taban, o = dilim(k)
    return taban + oran(k - alt, o, 100)


def ondalik(m: str) -> float:
    return float(m.strip().replace(",", ".").replace("_", ""))


toplam = [0] * 6
kumulatif = 0
ay = 0
for satir in sys.stdin:
    if not satir.strip():
        continue
    brut = yuvarla(ondalik(satir) * 100)
    sgk = oran(brut, 14, 100)
    issizlik = oran(brut, 1, 100)
    matrah = brut - sgk - issizlik
    onceki = kumulatif
    kumulatif += matrah
    gv = vergi(kumulatif) - vergi(onceki)
    dv = oran(brut, 759, 100_000)
    net = brut - sgk - issizlik - gv - dv
    for i, x in enumerate((brut, sgk, issizlik, gv, dv, net)):
        toplam[i] += x
    print(f"{AYLAR[ay]}: brüt {tl(brut)} | SGK {tl(sgk)} | işsizlik {tl(issizlik)} | GV {tl(gv)} | DV {tl(dv)} | net {tl(net)} | dilim %{dilim(kumulatif)[2]}")
    ay += 1
b, s, i_, g, d, n = toplam
print(f"toplam: brüt {tl(b)} | SGK {tl(s)} | işsizlik {tl(i_)} | GV {tl(g)} | DV {tl(d)} | net {tl(n)}")
print(f"kümülatif matrah: {tl(kumulatif)}")
