#!/usr/bin/env python3
"""Öneri 005 D2: olağan kip ile değer kipini (ENTOBI_DEGER=1) karşılaştırır.

Kullanım: python3 olcum/deger_karsilastir.py [tekrar] [--taban <eski entobi ikilisi>]
Programlar: olcum/*.ent (ölçüm takımı) ve olcum/deger/*.ent (değer anlamının sıcak yolları).
Koşular dönüşümlüdür (taban, olağan, değer, taban, ...): makine yükü üçünü eşit etkiler. Her biri için
en iyi süre ve ortanca; değer kipinde ENTOBI_ISTATISTIK=1 ile kopya sayısı. Taban verilirse olağan kipin
o ikiliye göre farkı da yazılır (olağan kipte gerileme yok ölçütü).
"""
import os, re, statistics, subprocess, sys, time

dizin = os.path.dirname(os.path.abspath(__file__))
entobi = os.path.join(dizin, "..", "target", "release", "entobi")
argv = sys.argv[1:]
taban = None
if "--taban" in argv:
    i = argv.index("--taban")
    taban = argv[i + 1]
    del argv[i : i + 2]
tekrar = int(argv[0]) if argv else 7

programlar = sorted(os.path.join(dizin, f) for f in os.listdir(dizin) if f.endswith(".ent"))
programlar += sorted(os.path.join(dizin, "deger", f) for f in os.listdir(os.path.join(dizin, "deger")) if f.endswith(".ent"))


def kos(ikili, yol, kip):
    env = dict(os.environ, ENTOBI_DEGER=kip)
    t0 = time.perf_counter()
    r = subprocess.run([ikili, yol], capture_output=True, text=True, env=env, cwd=os.path.dirname(yol))
    return time.perf_counter() - t0, r


def kopya(yol):
    env = dict(os.environ, ENTOBI_DEGER="1", ENTOBI_ISTATISTIK="1")
    r = subprocess.run([entobi, yol], capture_output=True, text=True, env=env, cwd=os.path.dirname(yol))
    m = re.search(r"kopya: (\d+) \((\d+) KB\)", r.stderr)
    return (int(m.group(1)), int(m.group(2))) if m else (None, None)


baslik = f"{'program':16} {'olağan':>7} {'değer':>7} {'fark':>7}"
if taban:
    baslik += f" {'taban':>7} {'olağan/taban':>12}"
print(baslik + f" {'kopya':>9} {'MB':>7}  (en iyi süre, sn; {tekrar} dönüşümlü koşu)")
for yol in programlar:
    ad = os.path.relpath(yol, dizin).removesuffix(".ent")
    sure = {"t": [], "0": [], "1": []}
    cikti = {}
    for _ in range(tekrar):
        kipler = [("t", taban, "0")] if taban else []
        for anahtar, ikili, kip in kipler + [("0", entobi, "0"), ("1", entobi, "1")]:
            dt, r = kos(ikili, yol, kip)
            sure[anahtar].append(dt)
            cikti[anahtar] = r.stdout
    n, kb = kopya(yol)
    e0, e1 = min(sure["0"]), min(sure["1"])
    satir = f"{ad:16} {e0:7.3f} {e1:7.3f} {100 * (e1 / e0 - 1):+6.1f}%"
    if taban:
        et = min(sure["t"])
        satir += f" {et:7.3f} {100 * (e0 / et - 1):+11.1f}%"
    satir += f" {n if n is not None else '?':>9} {(kb or 0) / 1024:7.1f}"
    # Çıktı farkı: kopya_yaz dışında iki kip aynı çıktıyı vermeli.
    if cikti["0"] != cikti["1"]:
        satir += "  çıktı farklı"
    print(satir, flush=True)
