# Başvuru çözümü: beklenen çıktının kaynağı. Ortalama tam sayı aritmetiğiyle iki basamağa, yarım sıfırdan uzağa
# yuvarlanır (Python round bankacı yuvarlaması yapar); JSON yazımı Entobi json.güzel ile aynı kuraldadır.
import math
import re
import sys


def sayi_yaz(x):
    if abs(x) < 1e16 and x == math.floor(x):
        return str(int(x))
    return repr(x)


def metin_yaz(m):
    s = '"'
    for c in m:
        if c == '"':
            s += '\\"'
        elif c == "\\":
            s += "\\\\"
        elif c == "\n":
            s += "\\n"
        elif c == "\r":
            s += "\\r"
        elif c == "\t":
            s += "\\t"
        elif ord(c) < 32:
            s += "\\u%04x" % ord(c)
        else:
            s += c
    return s + '"'


def yaz(j, girinti=0, duzey=0):
    ara, ic, dis = "", "", ""
    if girinti > 0:
        ara = " "
        ic = "\n" + " " * (girinti * (duzey + 1))
        dis = "\n" + " " * (girinti * duzey)
    if j is None:
        return "null"
    if isinstance(j, bool):
        return "true" if j else "false"
    if isinstance(j, (int, float)):
        return sayi_yaz(float(j))
    if isinstance(j, str):
        return metin_yaz(j)
    if isinstance(j, list):
        if not j:
            return "[]"
        return "[" + ",".join(ic + yaz(x, girinti, duzey + 1) for x in j) + dis + "]"
    if not j:
        return "{}"
    return "{" + ",".join(ic + metin_yaz(k) + ":" + ara + yaz(v, girinti, duzey + 1) for k, v in j.items()) + dis + "}"


def ortalama(toplam, adet):
    if adet == 0:
        return None
    return ((200 * toplam + adet) // (2 * adet)) / 100


def tam_mi(p):
    # Entobi metin.tam(): kırpılır, '_' atılır, isteğe bağlı işaret + rakamlar.
    return re.fullmatch(r"[+-]?[0-9]+", p.strip().replace("_", "")) is not None


ogrenciler = []
hatali = 0
sinif_toplami = sinif_adedi = 0
for satir in sys.stdin.read().split("\n"):
    if not satir.strip():
        continue
    if ":" not in satir:
        hatali += 1
        continue
    ad, _, kalan = satir.partition(":")
    ad = ad.strip()
    parcalar = [p for p in kalan.split(" ") if p != ""]
    if not ad or not all(tam_mi(p) and 0 <= int(p) <= 100 for p in parcalar):
        hatali += 1
        continue
    notlar = [int(p) for p in parcalar]
    toplam = sum(notlar)
    sinif_toplami += toplam
    sinif_adedi += len(notlar)
    durum = "notsuz"
    if notlar:
        durum = "geçti" if toplam >= 50 * len(notlar) else "kaldı"
    ogrenciler.append({"ad": ad, "notlar": notlar, "ortalama": ortalama(toplam, len(notlar)), "durum": durum})

karne = {"öğrenciler": ogrenciler, "sınıfOrtalaması": ortalama(sinif_toplami, sinif_adedi), "hatalıSatır": hatali}
print(yaz(karne, 2))
