# Başvuru çözümü: beklenen çıktının kaynağı. Entobi anlamı: JSON sayıları 64 bit ondalık, NaN geçersiz,
# tamDeğeri yalnız Sayı ve tam değerliyse; biçimle(1) yarımı sıfırdan uzağa yuvarlar.
import json
import math
import sys
from decimal import ROUND_HALF_UP, Decimal


def _sabit_yok(ad):
    raise ValueError(f"JSON dışı sabit: {ad}")


def cozumle(metin):
    return json.loads(metin, parse_int=float, parse_constant=_sabit_yok)


def tam_degeri(v):
    if isinstance(v, float) and abs(v) < 9.0e15 and v == math.floor(v):
        return int(v)
    return None


def bicimle(x, basamak):
    return str(Decimal(x).quantize(Decimal(1).scaleb(-basamak), rounding=ROUND_HALF_UP))


def dil_listesi(v):
    d = [x for x in v if isinstance(x, str)] if isinstance(v, list) else []
    return ", ".join(d) if d else "-"


def rapor(girdi):
    try:
        kok = cozumle(girdi)
    except ValueError:
        return ["geçersiz JSON"]
    if not isinstance(kok, list):
        return ["dizi bekleniyordu"]
    satirlar = []
    uye = aktif = pasif = 0
    yas_toplami = yas_adedi = 0
    for i, u in enumerate(kok, 1):
        if not isinstance(u, dict):
            satirlar.append(f"#{i} nesne değil")
            continue
        uye += 1
        yas = tam_degeri(u.get("yaş"))
        yas_metni = "?"
        if yas is not None:
            yas_toplami += yas
            yas_adedi += 1
            yas_metni = str(yas)
        durum = "bilinmiyor"
        a = u.get("aktif")
        if a is True:
            durum = "aktif"
            aktif += 1
        elif a is False:
            durum = "pasif"
            pasif += 1
        ad = u.get("ad")
        if not isinstance(ad, str):
            ad = "?"
        satirlar.append(f"#{i} {ad} | yaş: {yas_metni} | diller: {dil_listesi(u.get('diller'))} | {durum}")
    ortalama = bicimle(yas_toplami / yas_adedi, 1) if yas_adedi else "-"
    satirlar.append(f"üye: {uye}")
    satirlar.append(f"aktif: {aktif}, pasif: {pasif}, bilinmiyor: {uye - aktif - pasif}")
    satirlar.append(f"ortalama yaş: {ortalama}")
    return satirlar


for s in rapor(sys.stdin.read()):
    print(s)
