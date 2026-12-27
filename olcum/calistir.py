#!/usr/bin/env python3
"""Entobi hız ölçümü: her programı Entobi, CPython ve Lua ile çalıştırır.

Kullanım: python3 olcum/calistir.py [tekrar] [ölçüm adları...]
Her ölçümde en iyi süre alınır; üçünün çıktısı ve çıkış kodu karşılaştırılır, ayrışırsa betik 1 ile biter.
"""
import os, subprocess, sys, time

dizin = os.path.dirname(os.path.abspath(__file__))
entobi = os.path.abspath(os.environ.get("ENTOBI", os.path.join(dizin, "..", "target", "release", "entobi")))
if not os.path.exists(entobi):
    sys.exit("önce: cargo build --release")
os.chdir(dizin)
tekrar = int(sys.argv[1]) if len(sys.argv) > 1 else 3
adlar = sys.argv[2:] or ["fib", "dongu", "dizi", "metin", "harita", "nesne", "sirala"]

def olc(komut):
    en_iyi, cikti = None, ""
    for _ in range(tekrar):
        t0 = time.perf_counter()
        r = subprocess.run(komut, capture_output=True, text=True)
        dt = time.perf_counter() - t0
        cikti = " ".join((r.stdout + r.stderr).split()) + (f" [çıkış {r.returncode}]" if r.returncode else "")
        en_iyi = dt if en_iyi is None else min(en_iyi, dt)
    return en_iyi, cikti

kotu = 0
print(f"{'ölçüm':8} {'entobi':>8} {'python3':>8} {'lua5.5':>8} {'py/ent':>7} {'lua/ent':>7}  çıktı")
for ad in adlar:
    te, oe = olc([entobi, f"{ad}.ent"])
    tp, op = olc(["python3", f"{ad}.py"])
    tl, ol = olc(["lua", f"{ad}.lua"])
    esit = "aynı" if oe == op == ol and "[çıkış" not in oe else f"FARKLI (python: {op[:80]} | lua: {ol[:80]})"
    kotu += esit != "aynı"
    print(f"{ad:8} {te:8.3f} {tp:8.3f} {tl:8.3f} {tp/te:6.2f}x {tl/te:6.2f}x  {oe[:40]} {esit}")
sys.exit(bool(kotu))
