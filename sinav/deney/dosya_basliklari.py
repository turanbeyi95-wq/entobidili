#!/usr/bin/env python3
"""Gerçek dosyalar: ornekler/elf.ent ↔ readelf, ornekler/bmp.ent ↔ ffmpeg (yerleşimli yapı, öneri 009, 5.11).

  python3 sinav/deney/dosya_basliklari.py 300 <tohum>

Bu bilgisayardaki programlardan ve kütüphanelerden rastgele seçilen ELF dosyalarının başlığı, bölütleri ve bölümleri;
ffmpeg'in yazdığı BMP'lerin başlığı ve rastgele noktaları. İki yolda (sanal makine, yerel). ENTOBI: derleyici ikilisi.
"""

import os
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))


def kos(*k):
    return subprocess.run([str(x) for x in k], capture_output=True, text=True, timeout=120, env={**os.environ, "LC_ALL": "C"})


def elf_mi(p):
    try:
        with open(p, "rb") as f:
            b = f.read(6)
    except OSError:
        return False
    return b == b"\x7fELF\x02\x01"


def onalti(s):
    return f"{int(s, 16):x}"


def readelf(p):
    """readelf çıktısının ornekler/elf.ent yazımındaki hâli."""
    out = []
    s = kos("readelf", "-hW", p).stdout
    al = lambda ad: re.search(rf"^\s*{ad}:\s*(\S+)", s, re.M).group(1)
    tur = {"NONE": 0, "REL": 1, "EXEC": 2, "DYN": 3, "CORE": 4}[al("Type")]
    with open(p, "rb") as f:
        f.seek(18)
        makine = int.from_bytes(f.read(2), "little")
    # Makineyi readelf adla yazar; sayıyı doğrudan bayttan alırız.
    out.append(f"başlık {tur} {makine} {onalti(al('Entry point address'))} {al('Start of program headers')} {al('Start of section headers')} "
               f"{onalti(al('Flags').rstrip(','))} {al('Section header string table index')}")
    for m in re.finditer(r"^  \S+\s+0x(\w+) 0x(\w+) 0x\w+ 0x(\w+) 0x(\w+) (R| )(W| )(E| ) 0x(\w+)$|^  \S+\s+0x(\w+) 0x(\w+) 0x\w+ 0x(\w+) 0x(\w+) (R| )(W| )(E| ) 0$",
                         kos("readelf", "-lW", p).stdout, re.M):
        g = [x for x in m.groups() if x is not None]
        izin = "".join(x if x != " " else "-" for x in g[4:7])
        out.append(f"bölüt {onalti(g[0])} {onalti(g[1])} {onalti(g[2])} {onalti(g[3])} {izin} {onalti(g[7]) if len(g) > 7 else 0}")
    for m in re.finditer(r"^  \[ *(\d+)\] (.*?) +(\S+) +([0-9a-f]{16}) ([0-9a-f]+) ([0-9a-f]+) ([0-9a-f]+) (.{3}) +(\d+) +(\d+) +(\d+)$",
                         kos("readelf", "-SW", p).stdout, re.M):
        no, ad, _, adres, uz, boy, girdi, bay, bag, bilgi, hiza = m.groups()
        out.append((int(no), ad, onalti(adres), onalti(uz), onalti(boy), onalti(girdi), bag, bilgi, hiza))
    return out


def bizimki(metin):
    """Bölüm satırını aynı sıraya açar; izin harfleri ayrıca denetlenir."""
    out = []
    for s in metin.splitlines():
        m = re.match(r"bölüm (\d+) \[(.*)\] (\S+) (\S+) (\S+) (\S+) \S+ (\d+) (\d+) (\d+)$", s)
        out.append((int(m[1]), *m.groups()[1:]) if m else s)
    return out


def main():
    n, r = int(sys.argv[1]), random.Random(int(sys.argv[2]))
    adaylar = sorted({p for k in ("/usr/bin", "/usr/lib") for p in Path(k).iterdir() if p.is_file() and not p.is_symlink() and p.stat().st_size < 3_000_000})
    adaylar = [p for p in adaylar if elf_mi(p)]
    kotu = bolum = 0
    with tempfile.TemporaryDirectory() as g:
        g = Path(g)
        for ad in ("elf", "bmp"):
            c = kos(ENTOBI, "derle", KOK / f"ornekler/{ad}.ent", "-o", g / ad)
            assert c.returncode == 0, c.stderr
        yollar = lambda ad: ([ENTOBI, KOK / f"ornekler/{ad}.ent"], [g / ad])
        secilen = r.sample(adaylar, min(n, len(adaylar)))
        for p in secilen:
            bek = readelf(p)
            bolum += len(bek)
            for k in yollar("elf"):
                c = kos(*k, p)
                if c.returncode or bizimki(c.stdout) != bek:
                    kotu += 1
                    fark = next((x for x in zip(bizimki(c.stdout) + [None] * 99, bek + [None] * 99) if x[0] != x[1]), None)
                    print(f"{p}: {fark} {c.stderr[:300]}")
        nokta = 0
        for i in range(12):
            en, boy, bic = r.randint(2, 90), r.randint(2, 70), r.choice(["bgr24", "bgra"])
            kos("ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"testsrc=size={en}x{boy}:rate=1", "-frames:v", "1", "-pix_fmt", bic, g / "a.bmp")
            ham = subprocess.run(["ffmpeg", "-v", "error", "-i", g / "a.bmp", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, check=True).stdout
            assert len(ham) == en * boy * 3
            for _ in range(8):
                x, y = r.randrange(en), r.randrange(boy)
                k0 = (y * en + x) * 3
                for k in yollar("bmp"):
                    s = kos(*k, g / "a.bmp", x, y).stdout.split("\n")
                    nokta += 1
                    basi = s[0].split()
                    if basi[0] != str((g / "a.bmp").stat().st_size) or basi[3] != str(en) or abs(int(basi[4])) != boy or basi[6] != str({"bgr24": 24, "bgra": 32}[bic]) \
                            or s[1] != " ".join(map(str, ham[k0:k0 + 3])):
                        kotu += 1
                        print(f"bmp {en}x{boy} {bic} {x},{y}: {s} {list(ham[k0:k0 + 3])}")
    print(f"{len(secilen)} ELF dosyası, {bolum} satır; 12 BMP, {nokta} nokta; ayrışan {kotu}")
    sys.exit(bool(kotu))


if __name__ == "__main__":
    main()
