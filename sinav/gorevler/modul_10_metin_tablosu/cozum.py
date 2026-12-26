# Sürücü (surucu/ana.ent) + metin tablosu kütüphanesinin Python karşılığı: beklenen çıktının kaynağı.
import re
import sys
from decimal import ROUND_HALF_UP, Decimal


def entobi_tam(m: str):
    m = m.strip().replace("_", "")
    if not re.fullmatch(r"[+-]?[0-9]+", m):
        return None
    x = int(m)
    return x if -(2**63) <= x < 2**63 else None


def entobi_ondalik(m: str):
    m = m.strip().replace(",", ".").replace("_", "")
    if not re.fullmatch(r"[+-]?(([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?|inf|infinity|nan)", m, re.I):
        return None
    return float(m)


def yerel_bicim(x: float, d: int) -> str:
    # Entobi ondalık.yerelBiçim(d): ikili değerin kesin açılımı, yarım sıfırdan uzağa; binlik '.', ondalık ','.
    t = format(Decimal(x).quantize(Decimal(1).scaleb(-d), rounding=ROUND_HALF_UP), "f")
    isaret = "-" if t.startswith("-") else ""
    t = t.lstrip("-")
    tam, _, kesir = t.partition(".")
    gruplu = ""
    for i, c in enumerate(tam):
        if i > 0 and (len(tam) - i) % 3 == 0:
            gruplu += "."
        gruplu += c
    return isaret + gruplu + ("," + kesir if kesir else "")


def bicimle(basliklar, satirlar, ayrac=" | ") -> str:
    def hucre(h, i):
        return h[i] if i < len(h) else ""

    genislikler = [max([len(b)] + [len(hucre(h, i)) for h in satirlar]) for i, b in enumerate(basliklar)]

    def satir_metni(h):
        return ayrac.join(hucre(h, i).ljust(g) for i, g in enumerate(genislikler))

    toplam = sum(genislikler) + len(ayrac) * (len(genislikler) - 1)
    return "\n".join([satir_metni(basliklar), "-" * toplam] + [satir_metni(h) for h in satirlar])


satirlar = []
toplam_adet, toplam_tutar = 0, 0.0
for satir in sys.stdin:
    s = satir.rstrip("\n").strip()
    p = s.split(" ")
    if len(p) == 3:
        adet = entobi_tam(p[1])
        adet = 0 if adet is None else adet
        fiyat = entobi_ondalik(p[2])
        fiyat = 0.0 if fiyat is None else fiyat
        satirlar.append([p[0], str(adet), yerel_bicim(adet * fiyat, 2)])
        toplam_adet += adet
        toplam_tutar += adet * fiyat
    else:
        satirlar.append([s])
satirlar.append(["TOPLAM", str(toplam_adet), yerel_bicim(toplam_tutar, 2)])
print(bicimle(["ürün", "adet", "tutar"], satirlar))
print("")
print(bicimle(["ürün", "adet"], satirlar, " :: "))
