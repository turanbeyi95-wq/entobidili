# Başvuru çözümü: beklenen çıktının kaynağı. Entobi anlamları taklit edilir: JSON sayıları 64 bit ondalık ve NaN
# geçersiz (json modülü), tarih çözümleme zaman.tarihÇözümle kuralı, metin sırası Türk alfabesi (src/turkce.rs),
# para yazımı yerelBiçim(2) (binlik nokta, ondalık virgül, yarım sıfırdan uzağa).
import json
import math
import re
import sys
from datetime import date, timedelta
from decimal import ROUND_HALF_UP, Decimal

GUNLER = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"]
ALFABE = "abcçdefgğhıijklmnoöpqrsştuüvwxyz"


def _sabit_yok(ad):
    raise ValueError(f"JSON dışı sabit: {ad}")


def cozumle(metin):
    return json.loads(metin, parse_int=float, parse_constant=_sabit_yok)


def tam_degeri(v):
    if isinstance(v, float) and abs(v) < 9.0e15 and v == math.floor(v):
        return int(v)
    return None


def sayi_degeri(v):
    return v if isinstance(v, float) else None


def harf(c):
    # (birincil sıra, büyük mü) ya da harf değilse None — turkce.rs letter_key
    if c == "I":
        alt, buyuk = "ı", True
    elif c == "İ":
        alt, buyuk = "i", True
    elif c in "âÂ":
        alt, buyuk = "a", c == "Â"
    elif c in "îÎ":
        alt, buyuk = "i", c == "Î"
    elif c in "ûÛ":
        alt, buyuk = "u", c == "Û"
    elif c.isupper():
        alt, buyuk = c.lower()[0], True
    else:
        alt, buyuk = c, False
    i = ALFABE.find(alt)
    return None if i < 0 or len(alt) != 1 else (i, buyuk)


def tr_anahtar(m):
    bir, iki = [], []
    for c in m:
        h = harf(c)
        if h is None:
            bir.append((0, ord(c)))
            iki.append(False)
        else:
            bir.append((1, h[0]))
            iki.append(h[1])
    return (bir, iki)


class TarihHatasi(Exception):
    pass


def tam_mi(p):
    return re.fullmatch(r"[+-]?[0-9]+", p.strip().replace("_", "")) is not None


def ay_gunu(y, a):
    if a in (4, 6, 9, 11):
        return 30
    if a == 2:
        return 29 if y % 4 == 0 and (y % 100 != 0 or y % 400 == 0) else 28
    return 31


def tarih_coz(m):
    ayrac = "-" if "-" in m else "."
    p = m.strip().split(ayrac)
    if len(p) != 3 or not all(tam_mi(x) for x in p):
        raise TarihHatasi("tarih biçimi")
    s = [int(x.strip().replace("_", "")) for x in p]
    y, a, g = (s[0], s[1], s[2]) if ayrac == "-" else (s[2], s[1], s[0])
    if not (1 <= a <= 12 and 1 <= g <= ay_gunu(y, a)):
        raise TarihHatasi("olmayan tarih")
    return date(y, a, g)


def bicim(t):
    return f"{t.day:02d}.{t.month:02d}.{t.year}"


def yerel(x):
    s = str(Decimal(x).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP))
    isaret = "-" if s.startswith("-") else ""
    tam, kesir = s.lstrip("-").split(".")
    return f"{isaret}{int(tam):,}".replace(",", ".") + "," + kesir


def incele(k, bugun, gunluk_ceza):
    """(gecikme kaydı ya da None, hata nedeni ya da None)"""
    k = k if isinstance(k, dict) else {}
    uye, kitap, alis = k.get("üye"), k.get("kitap"), k.get("alış")
    sure = tam_degeri(k.get("süre"))
    iade = k.get("iade")
    if not (isinstance(uye, str) and isinstance(kitap, str) and isinstance(alis, str)) or sure is None or sure < 1:
        return None, "eksik ya da hatalı alan"
    if iade is not None and not isinstance(iade, str):
        return None, "eksik ya da hatalı alan"
    try:
        alis_gunu = tarih_coz(alis)
        iade_gunu = tarih_coz(iade) if iade is not None else None
    except TarihHatasi as h:
        return None, str(h)
    if iade_gunu is not None and iade_gunu < alis_gunu:
        return None, "iade alıştan önce"
    son_gun = alis_gunu + timedelta(days=sure)
    gecikme = ((iade_gunu or bugun) - son_gun).days
    if gecikme <= 0:
        return None, None
    return {"üye": uye, "kitap": kitap, "gün": gecikme, "son": son_gun, "iade": iade_gunu, "ceza": gunluk_ceza * gecikme}, None


def rapor(girdi):
    try:
        kok = cozumle(girdi)
    except ValueError:
        return ["geçersiz JSON"]
    if not isinstance(kok, dict):
        return ["geçersiz girdi"]
    bugun_metni, gunluk_ceza, oduncler = kok.get("bugün"), sayi_degeri(kok.get("günlükCeza")), kok.get("ödünçler")
    if not isinstance(bugun_metni, str) or gunluk_ceza is None or gunluk_ceza < 0 or not isinstance(oduncler, list):
        return ["geçersiz girdi"]
    try:
        bugun = tarih_coz(bugun_metni)
    except TarihHatasi:
        return ["geçersiz girdi"]
    gecikenler, hatalar = [], []
    for i, k in enumerate(oduncler, 1):
        g, neden = incele(k, bugun, gunluk_ceza)
        if neden is not None:
            hatalar.append(f"{i}. kayıt: {neden}")
        elif g is not None:
            gecikenler.append(g)
    gecikenler.sort(key=lambda g: (-g["gün"], tr_anahtar(g["üye"]), tr_anahtar(g["kitap"])))
    satirlar = [f"Rapor tarihi: {bicim(bugun)} {GUNLER[bugun.weekday()]}", f"Geciken kayıt: {len(gecikenler)}"]
    toplam = 0.0
    for g in gecikenler:
        durum = f"iade {bicim(g['iade'])}" if g["iade"] is not None else "iade edilmedi"
        satirlar.append(f"- {g['üye']} / {g['kitap']}: {g['gün']} gün (son gün {bicim(g['son'])}), {durum}, ceza {yerel(g['ceza'])} TL")
        toplam += g["ceza"]
    satirlar.append(f"Toplam ceza: {yerel(toplam)} TL")
    satirlar.append(f"Hatalı kayıt: {len(hatalar)}")
    satirlar += [f"- {h}" for h in hatalar]
    return satirlar


print("\n".join(rapor(sys.stdin.read())))
