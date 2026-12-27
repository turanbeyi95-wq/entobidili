#!/usr/bin/env python3
"""Aynı program Entobi'de (`entobi derle`) ve Rust'ta: en iyi süre ve oran.

    python3 olcum/rust/calistir.py [tekrar] [ad...]

Rust iki kez derlenir: olağan (`-O3`, taşma sessizce sarar) ve taşma denetimli (Entobi'nin verdiği söz: taşan tam sayı durur).
"""
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

BU = Path(__file__).resolve().parent
ENTOBI = os.environ.get("ENTOBI", str(BU.parents[1] / "target/release/entobi"))


def sure(p, n):
    en, c = 1e9, None
    for _ in range(n):
        t = time.perf_counter()
        c = subprocess.run([p], capture_output=True, text=True, check=True).stdout
        en = min(en, time.perf_counter() - t)
    return en, c


def main():
    a = sys.argv[1:]
    n = int(a.pop(0)) if a and a[0].isdigit() else 5
    print(f"{'program':10}{'Entobi':>9}{'Rust':>9}{'denetimli':>11}{'oran':>7}{'den. oran':>11}")
    kotu = 0
    with tempfile.TemporaryDirectory(dir=BU.parents[1] / "target") as d:
        for f in sorted(BU.glob("*.ent")):
            if a and f.stem not in a:
                continue
            subprocess.run([ENTOBI, "derle", f, "-o", f"{d}/e"], check=True, capture_output=True)
            for ad, ek in (("r", []), ("o", ["-Coverflow-checks=on"])):
                subprocess.run(["rustc", "-Copt-level=3", "-Ccodegen-units=1", *ek, "-Awarnings", f.with_suffix(".rs"), "-o", f"{d}/{ad}"], check=True)
            (te, ce), (tr, cr), (to, co) = (sure(f"{d}/{x}", n) for x in "ero")
            fark = "" if ce.replace("doğru", "true") == cr == co else "  ÇIKTI FARKLI"
            kotu += bool(fark)
            print(f"{f.stem:10}{te:9.3f}{tr:9.3f}{to:11.3f}{te / tr:7.2f}{te / to:11.2f}{fark}")
    return kotu


if __name__ == "__main__":
    sys.exit(main())
