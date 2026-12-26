#!/usr/bin/env python3
"""Dar sayılar ve bit işlemleri (öneri 009): derleyici ↔ kuralın modeli (`sayi_modeli.py`).

python3 sinav/deney/sayi_bulanik.py [adet] [tohum] [--yerel]   4000 ifade ~20 sn

Üç şey karşılaştırılır: derlenir mi, çalışınca panik mi, sonuç ve sonucun tipi. `--yerel`: aynı programlar `entobi derle` ile.
Derlenen ifadelerin hepsi tek programda birer fonksiyondur; panik beklenenler ayrı ayrı koşulur (örneklenir).
"""
import json
import os
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import sayi_modeli as M

KOK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
ENTOBI = os.path.join(KOK, "target", "release", "entobi")
YEREL = "--yerel" in sys.argv


def yaz(e, yalniz=False):
    """İfade → Entobi. İç işlemler hep ayraçlı."""
    if e[0] == "yer":
        return e[1]
    if e[0] == "sabit":
        return str(e[1])
    if e[0] == "eksi":
        s = f"-({yaz(e[1], True)})"
    elif e[0] == "~":
        s = f"~{yaz(e[1])}"
    elif e[0].startswith("sarmalı"):
        return f"{yaz(e[1])}.{e[0]}({yaz(e[2], True)})"
    else:
        s = f"{yaz(e[1])} {e[0]} {yaz(e[2])}"
    return s if yalniz else f"({s})"


def duz(e):
    return e[0] == "sabit" or (e[0] == "eksi" or e[0] in "+-*/%") and all(duz(x) for x in e[1:])


def degisken(ad, tip, v):
    return f"değişken {ad}: {tip} = {v}"


def yerler(e, out):
    if e[0] == "yer":
        out[e[1]] = e[2]
    elif e[0] != "sabit":
        for x in e[1:]:
            yerler(x, out)
    return out


def islev(k, e, ort, hedef):
    """k. ifade: hedefe konur (`hedef`) ya da tipi `_tip` ile okunur."""
    s = [f"fonksiyon f{k}()"]
    s += [f"    {degisken(ad, t, ort[ad])}" for ad, t in sorted(yerler(e, {}).items())]
    s.append(f"    değişken x{': ' + hedef if hedef else ''} = {yaz(e, True)}")
    s.append(f'    yaz("{k} {{x}}")')
    if not hedef:  # çıkarılan tip: yalnız o tipe eşit dizi kabul edilir
        s.append(f"    değişken _d: dizi<{M.coz(e)[0]}> = []")
        s.append("    _d.ekle(x)")
        s.append("    değişken _c = [x]")
        s.append("    doğrula(_c == _d, \"tip\")")
    return "\n".join(s + ["son", ""])


def kos(kaynak, ad, klasor):
    yol = os.path.join(klasor, ad + ".ent")
    with open(yol, "w") as f:
        f.write(kaynak)
    komut = [ENTOBI, yol]
    if YEREL:
        cikti = yol[:-4]
        r = subprocess.run([ENTOBI, "derle", yol, "-o", cikti], capture_output=True, text=True)
        if r.returncode:
            return r
        komut = [cikti]
    return subprocess.run(komut, capture_output=True, text=True, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})


def denetle(kaynak, ad, klasor):
    """Hatalı işlevlerin satırları."""
    yol = os.path.join(klasor, ad + ".ent")
    with open(yol, "w") as f:
        f.write(kaynak)
    r = subprocess.run([ENTOBI, "denetle", "--json", yol], capture_output=True, text=True)
    return [json.loads(l) for l in (r.stdout + r.stderr).splitlines() if l.startswith("{")]


def main():
    say = [int(x) for x in sys.argv[1:] if x.isdigit()]
    adet, tohum = say[0] if say else 4000, say[1] if len(say) > 1 else 1
    r = random.Random(tohum)
    isler = []  # (ifade, ortam, hedef, beklenen)
    tort = {ad: v for ad, (_, v) in M.ORT.items()}
    for metin, hedef, _ in M.TABLO:
        isler.append((M.oku(metin), tort, hedef))
    while len(isler) < adet:
        ort = {f"n{k}": r.choice([0, 1, 5, 8, 40, 63, 64, 100, -1]) for k in range(3)}
        for t, (a, u) in M.ARALIK.items():
            for k in range(3):
                ort[f"v{k}_{t}"] = r.choice([a, u, 0, 1, u - 1, r.randint(a, u), r.randint(max(a, -9), 9)])
        e = M.uret(r, r.randint(1, 3))
        if r.random() < 0.15:
            e = (r.choice(["sarmalıTopla", "sarmalıÇıkar", "sarmalıÇarp"]), e, M.uret(r, 1))
        isler.append((e, ort, r.choice([None, *M.ARALIK])))
    bek = []
    for e, ort, hedef in isler:
        b = M.dene(lambda: (hedef, M.koy(e, ort, hedef)) if hedef else M.degerle(e, ort))
        bek.append(b)
    # Bit işlemi ve dar sayı içermeyen düz sabit ifade eskisi gibi çalışırken hesaplanır (`100 % 0` derleme hatası değil panik).
    isler, bek = zip(*[(i, b) for i, b in zip(isler, bek) if not (i[2] in (None, "tam") and duz(i[0]))])
    kotu = []
    with tempfile.TemporaryDirectory() as k, ThreadPoolExecutor(6) as h:
        # 1. Derlenir mi: her hata tanısı hangi işlevde?
        def parca(p):
            satir, sinir, govde = 1, [], []
            for i in p:
                e, ort, hedef = isler[i]
                g = islev(i, e, ort, hedef) if bek[i][0] != "hata" or hedef else islev(i, e, ort, "tam").replace("x: tam", "x")
                sinir.append((satir, i))
                satir += g.count("\n")
                govde.append(g)
            hatali = set()
            for d in denetle("".join(govde), f"d{p[0]}", k):
                if d["duzey"] != "hata":
                    continue
                s = d["satir"]
                hatali.add(max(x for x in sinir if x[0] <= s)[1])
            return hatali
        parcalar = [list(range(a, min(a + 25, len(isler)))) for a in range(0, len(isler), 25)]
        hatali = set().union(*h.map(parca, parcalar))
        for i, b in enumerate(bek):
            if (b[0] == "hata") != (i in hatali):
                kotu.append((i, "model: " + b[0], "derleyici: " + ("hata" if i in hatali else "derlendi")))
        # 2. Değerler.
        iyi = [i for i, b in enumerate(bek) if b[0] == "değer" and i not in hatali]
        def degerler(p):
            src = "".join(islev(i, *isler[i]) for i in p) + "".join(f"f{i}()\n" for i in p)
            c = kos(src, f"v{p[0]}", k)
            got = dict(re.findall(r"^(\d+) (-?\d+)$", c.stdout, re.M))
            return [(i, f"beklenen {bek[i][1]}", got.get(str(i), (c.stderr or c.stdout)[-400:])) for i in p if got.get(str(i)) != str(bek[i][1][1])][:2] or (
                [(p[0], "çıkış", c.stderr[-400:])] if c.returncode else [])
        for x in h.map(degerler, [iyi[a:a + 100] for a in range(0, len(iyi), 100)]):
            kotu += x
        # 3. Panikler (örneklem).
        pan = [i for i, b in enumerate(bek) if b[0] == "panik" and i not in hatali][:400]
        def panik(i):
            c = kos(islev(i, *isler[i]) + f"f{i}()\n", f"p{i}", k)
            ileti = c.stdout + c.stderr
            if c.returncode and "iç hata" not in ileti and re.search(r"sayı taşması|sıfıra bölme|eksi olamaz", ileti):
                return []
            return [(i, "panik beklendi", ileti[-300:])]
        for x in h.map(panik, pan):
            kotu += x
    for i, a, b in kotu[:12]:
        e, ort, hedef = isler[i]
        print(f"FARK {i}: {yaz(e, True)}  [{hedef}]  {a} | {b}\n   {({a: ort[a] for a in yerler(e, {})})}")
    say = {t: sum(b[0] == t for b in bek) for t in ("değer", "panik", "hata")}
    print(f"{'yerel' if YEREL else 'sanal makine'} · tohum {tohum}: {len(isler)} ifade {say}, {len(kotu)} fark")
    sys.exit(bool(kotu))


if __name__ == "__main__":
    main()
