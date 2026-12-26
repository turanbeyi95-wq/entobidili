# Saat kaydırma: beklenen çıktının kaynağı. Python // ve % Entobi / ve % ile aynıdır (tabana yuvarlar).
import sys

GUNDEKI_DAKIKA = 1440

for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    saat_dakika, kaydirma = s.split(" ")
    ss, dd = (int(x) for x in saat_dakika.split(":"))
    if ss > 23 or dd > 59:
        print("geçersiz saat")
        continue
    toplam = ss * 60 + dd + int(kaydirma)
    gun, kalan = divmod(toplam, GUNDEKI_DAKIKA)
    sonuc = f"{kalan // 60:02d}:{kalan % 60:02d}"
    if gun != 0:
        sonuc += f" ({gun:+d} gün)"
    print(sonuc)
