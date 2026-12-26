#!/usr/bin/env python3
"""standart/desen.ent içindeki harf tablosunu Python'un Unicode verisinden üretir (genel sınıfı L ile başlayanlar, 128'den sonra).

  python3 sinav/deney/desen_harfleri.py [--denetle]
"""

import re
import sys
import unicodedata
from pathlib import Path

DOSYA = Path(__file__).resolve().parents[2] / "standart/desen.ent"

aralik, onceki, c = [], 128, 128
while c < 0x110000:
    if unicodedata.category(chr(c))[0] == "L":
        b = c
        while c < 0x110000 and unicodedata.category(chr(c))[0] == "L":
            c += 1
        aralik += [b - onceki, c - b]
        onceki = c
    else:
        c += 1
satir = f'sabit HARF_ARALIKLARI = "{"".join(f"{x}," for x in aralik)}"'
s = DOSYA.read_text()
yeni = re.sub(r'^sabit HARF_ARALIKLARI = ".*"$', satir, s, count=1, flags=re.M)
if "--denetle" in sys.argv:
    sys.exit(0 if yeni == s else "tablo güncel değil")
DOSYA.write_text(yeni)
print(f"Unicode {unicodedata.unidata_version}: {len(aralik) // 2} aralık, {len(satir)} harf")
