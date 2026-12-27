#!/usr/bin/env python3
"""`standart/özet`in crc32 tabloları (8 × 256): üretir ya da denetler. Kullanım: crc_cizelgesi.py [--denetle]
k. tablonun n. öğesi: n baytının ve ardından gelen k sıfır baytın CRC-32'si (ön ve son çevirme olmadan)."""
import re, sys
from pathlib import Path

T = [[]]
for n in range(256):
    c = n
    for _ in range(8): c = (c >> 1) ^ (0xedb8_8320 if c & 1 else 0)
    T[0].append(c)
for k in range(1, 8): T.append([(x >> 8) ^ T[0][x & 255] for x in T[k - 1]])
d = [x for t in T for x in t]
yazi = "".join("        " + ", ".join(f"0x{x >> 16:04x}_{x & 0xffff:04x}" for x in d[i:i + 8]) + ",\n" for i in range(0, len(d), 8))

yol = Path(__file__).resolve().parents[2] / "standart/ozet.ent"; s = yol.read_text()
m = re.search(r"(sabit t: dizi<doğal32, 2048> = \[\n)(.*?)(    \]\n)", s, re.S)
if "--denetle" in sys.argv:
    if m[2] != yazi: sys.exit("crc32 tablosu üreticiyle aynı değil")
    print("crc32 tablosu üreticiyle aynı")
else: yol.write_text(s[:m.start(2)] + yazi + s[m.end(2):])
