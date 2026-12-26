# Başvuru çözümü: beklenen çıktının kaynağı. Tarih çözümleme Entobi zaman.tarihÇözümle ile aynı kuraldadır
# (tire varsa yyyy-aa-gg, yoksa gg.aa.yyyy; üç tam sayı parça; takvimde olmayan gün ayrı hata).
import re
import sys
from datetime import date, timedelta

AYLAR = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"]
GUNLER = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"]


class BicimHatasi(Exception):
    pass


class GecersizTarih(Exception):
    pass


def tam_mi(p):
    return re.fullmatch(r"[+-]?[0-9]+", p.strip().replace("_", "")) is not None


def artik(y):
    return y % 4 == 0 and (y % 100 != 0 or y % 400 == 0)


def ay_gunu(y, a):
    if a in (4, 6, 9, 11):
        return 30
    if a == 2:
        return 29 if artik(y) else 28
    return 31


def tarih_coz(m):
    ayrac = "-" if "-" in m else "."
    p = m.split(ayrac)
    if len(p) != 3 or not all(tam_mi(x) for x in p):
        raise BicimHatasi(m)
    s = [int(x.strip().replace("_", "")) for x in p]
    y, a, g = (s[0], s[1], s[2]) if ayrac == "-" else (s[2], s[1], s[0])
    if not (1 <= a <= 12 and 1 <= g <= ay_gunu(y, a)):
        raise GecersizTarih(m)
    return date(y, a, g)


def kisa(t):
    return f"{t.day:02d}.{t.month:02d}.{t.year} {GUNLER[t.weekday()]}"


def uzun(t):
    return f"{t.day:02d} {AYLAR[t.month - 1]} {t.year} {GUNLER[t.weekday()]}"


tatiller = set()


def isle(satir):
    p = satir.split(" ")
    if len(p) != 2:
        return f"{satir}: satır biçimi hatalı"
    tatil_mi = p[0] == "tatil"
    try:
        t = tarih_coz(p[1] if tatil_mi else p[0])
    except GecersizTarih:
        return f"{satir}: böyle bir tarih yok"
    except BicimHatasi:
        return f"{satir}: tarih biçimi hatalı"
    if tatil_mi:
        tatiller.add(t)
        return None
    n = int(p[1].strip().replace("_", "")) if tam_mi(p[1]) else 0
    if n < 1:
        return f"{satir}: gün sayısı hatalı"
    teslim, kalan = t, n
    while kalan > 0:
        teslim += timedelta(days=1)
        if teslim.weekday() < 5 and teslim not in tatiller:
            kalan -= 1
    return f"{kisa(t)} + {n} iş günü → {uzun(teslim)} ({(teslim - t).days} gün sonra)"


for satir in sys.stdin.read().split("\n"):
    if satir == "":
        continue
    c = isle(satir)
    if c is not None:
        print(c)
