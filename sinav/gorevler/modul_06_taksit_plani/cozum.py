# Sürücü (surucu/ana.ent) + taksit kütüphanesinin Python karşılığı: beklenen çıktının kaynağı.
# Tarih çözümleme ve hata mesajları standart/zaman.ent tarihÇözümle ile aynıdır (yalnız "gg.aa.yyyy" /
# "yyyy-aa-gg" tek parça girdiler); haftanın günü ve ay sonu datetime/calendar ile.
import calendar
import datetime
import re
import sys

GUNLER = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"]


class Hata(Exception):
    def __init__(self, tur: str, mesaj: str):
        self.tur, self.mesaj = tur, mesaj


def entobi_tam(m: str):
    m = m.strip().replace("_", "")
    if not re.fullmatch(r"[+-]?[0-9]+", m):
        return None
    x = int(m)
    return x if -(2**63) <= x < 2**63 else None


def sayi(m: str) -> int:
    x = entobi_tam(m)
    if x is None:
        raise Hata("sayı", "")
    return x


def tarih_cozumle(m: str) -> datetime.date:
    # zaman.tarihÇözümle: boşluksuz tek parça girdi için
    metin1 = m.strip().replace("T", " ")
    parca = metin1.split(" ")[0]
    tireli = "-" in parca
    p = parca.split("-" if tireli else ".")
    sayilar = [entobi_tam(x) for x in p]
    if len(p) != 3 or any(x is None for x in sayilar):
        raise Hata("tarih", f'tarih çözümlenemedi: "{m}" (beklenen: yyyy-aa-gg ya da gg.aa.yyyy)')
    y, a, g = (sayilar[0], sayilar[1], sayilar[2]) if tireli else (sayilar[2], sayilar[1], sayilar[0])
    if not (1 <= a <= 12 and 1 <= g <= calendar.monthrange(y, a)[1]):
        raise Hata("tarih", f'geçersiz tarih: "{m}"')
    return datetime.date(y, a, g)


def ay_ekle(t: datetime.date, n: int) -> datetime.date:
    aylar = t.year * 12 + t.month - 1 + n
    y, a = aylar // 12, aylar % 12 + 1
    return datetime.date(y, a, min(t.day, calendar.monthrange(y, a)[1]))


def is_gunu(t: datetime.date) -> datetime.date:
    if t.weekday() == 5:
        return t + datetime.timedelta(days=2)
    if t.weekday() == 6:
        return t + datetime.timedelta(days=1)
    return t


def bicim(t: datetime.date) -> str:
    return f"{t.day:02d}.{t.month:02d}.{t.year} {GUNLER[t.weekday()]}"


def tl(kurus: int) -> str:
    lira = str(kurus // 100)
    gruplu = ""
    for i, c in enumerate(lira):
        if i > 0 and (len(lira) - i) % 3 == 0:
            gruplu += "."
        gruplu += c
    return f"{gruplu},{kurus % 100:02d} TL"


def isle(satir: str) -> str:
    p = satir.strip().split(" ")
    if len(p) != 3:
        raise Hata("genel", "satır üç parçalı olmalı")
    alis = tarih_cozumle(p[0])
    toplam, n = sayi(p[1]), sayi(p[2])
    if n < 1 or n > 36:
        return f"{n} taksit yapılamaz: taksit sayısı 1 ile 36 arasında olmalı: {n}"
    if toplam <= 0:
        return f"{toplam} kuruş bölünemez: tutar sıfırdan büyük olmalı: {toplam}"
    pay = toplam // n
    cikti = f"{bicim(alis)}: {n} taksit"
    for i in range(1, n + 1):
        tutar = pay if i < n else toplam - pay * (n - 1)
        cikti += f"\n  {i}. {bicim(is_gunu(ay_ekle(alis, i)))} {tl(tutar)}"
    return cikti


for satir in sys.stdin:
    try:
        print(isle(satir.rstrip("\n")))
    except Hata as h:
        if h.tur == "tarih":
            print("tarih: " + h.mesaj)
        elif h.tur == "sayı":
            print("sayı hatası")
        else:
            print("hata: " + h.mesaj)
