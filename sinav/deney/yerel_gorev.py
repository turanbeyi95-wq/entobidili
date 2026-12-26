#!/usr/bin/env python3
"""Sınav görevlerinin başvuru çözümleri yerel derlenip gerçek girdileriyle koşulur; çıktı, Python'dan üretilmiş beklenenle karşılaştırılır.

    python3 sinav/deney/yerel_gorev.py [desen...]      # ENTOBI=<ikili> ile başka derleyici

Yerelin henüz desteklemediği görevler nedenleriyle sayılır, hata değildir.
"""

import collections
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import ortak  # noqa: E402

ENTOBI = os.environ.get("ENTOBI", str(Path(__file__).resolve().parents[2] / "target/release/entobi"))
ORTAM = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}


def dene(g: ortak.Gorev):
    with tempfile.TemporaryDirectory(prefix="yerel-gorev-") as t:
        d, ikili = Path(t), Path(t) / "program"
        ortak.proje_yaz(d, {**g.surucu_dosyalari(), **g.cozum_dosyalari()})
        c = subprocess.run([ENTOBI, "derle", str(d / "ana.ent"), "-o", str(ikili)], env=ORTAM, capture_output=True, text=True)
        if c.returncode:
            return g.kimlik, "yok", re.findall(r"desteklemiyor: (.*)", c.stderr) or [c.stderr[:200]]
        farklar = []
        for v in g.vakalar:
            try:
                r = subprocess.run([str(ikili), *v.argumanlar], input=v.girdi.encode(), capture_output=True, timeout=20, cwd=d)
            except subprocess.TimeoutExpired:
                farklar.append(f"vaka {v.ad}: 20 saniyeyi aştı")
                continue
            if r.returncode or ortak.normalize(r.stdout.decode(errors="replace")) != ortak.normalize(v.beklenen or ""):
                farklar.append(f"vaka {v.ad}: çıkış {r.returncode} {r.stderr[:200].decode(errors='replace')}")
        return g.kimlik, "fark" if farklar else "aynı", farklar


with ThreadPoolExecutor(4) as h:
    sonuc = list(h.map(dene, ortak.gorevleri_oku(sys.argv[1:] or None)))
print(dict(collections.Counter(s[1] for s in sonuc)))
for ad, ne, farklar in sonuc:
    if ne == "fark":
        print("FARK", ad, *farklar, sep="\n  ")
print("engel:", collections.Counter(n for s in sonuc if s[1] == "yok" for n in set(s[2])).most_common(12))
sys.exit(any(s[1] == "fark" for s in sonuc))
