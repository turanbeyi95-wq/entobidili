# Başvuru çözümü: beklenen çıktının kaynağı (proleptik Gregoryen takvim, hafta Pazartesi başlar).
import re
import sys
from datetime import date

AYLAR = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"]


def tam(p):
    # Entobi metin.tam(): kırpılır, '_' atılır, isteğe bağlı işaret + rakamlar; değilse None.
    p = p.strip().replace("_", "")
    return int(p) if re.fullmatch(r"[+-]?[0-9]+", p) else None


def artik(y):
    return y % 4 == 0 and (y % 100 != 0 or y % 400 == 0)


def ay_gunu(y, a):
    if a in (4, 6, 9, 11):
        return 30
    if a == 2:
        return 29 if artik(y) else 28
    return 31


def takvim(y, a):
    print(f"{AYLAR[a - 1]} {y}")
    print("Pt Sa Ça Pe Cu Ct Pz")
    hucreler = ["  "] * date(y, a, 1).weekday() + [f"{g:2d}" for g in range(1, ay_gunu(y, a) + 1)]
    for i in range(0, len(hucreler), 7):
        print(" ".join(hucreler[i : i + 7]))
    print(f"{ay_gunu(y, a)} gün, {'artık yıl' if artik(y) else 'artık yıl değil'}")


for satir in sys.stdin.read().split("\n"):
    if not satir.strip():
        continue
    p = satir.split(" ")
    y = a = None
    if len(p) == 2:
        y, a = tam(p[0]), tam(p[1])
    if y is None or a is None or not (1 <= y <= 9999 and 1 <= a <= 12):
        print(f"geçersiz satır: {satir}")
    else:
        takvim(y, a)
    print()
