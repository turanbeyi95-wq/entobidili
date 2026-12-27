#!/usr/bin/env python3
"""Öneri 007 denemesi: görevli program ile aynı programın düz çağrılı hâli aynı çıktıyı vermeli.

  python3 sinav/deney/gorev_bulanik.py <adet> <tohum> [--stres | --yerel]

Düz hâl metinden türetilir: `başlat f(x)` → `f(x)`, `g.sonuç()` → `g`.
`--yerel`: görevli program yerel derlenir (bellek denetimi açık: sızıntıda çıkış kodu 99), düz hâl sanal makinede koşar.
"""
import os
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

KOK = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
IKILI = os.environ.get("ENTOBI") or os.path.join(KOK, "target/release/entobi")

BAS = '''yapı N
    ad: metin
    k: dizi<tam>
    alt: N?
son
çeşit Ş
    Boş
    Dolu(x: tam, n: N)
son
çeşit E uygula HataTürü
    Kötü(n: N)
    Kısa
    fonksiyon mesaj(öz) -> metin
        döndür "e"
    son
son
sabit TABLO = ["a": [1, 2], "ç": [3]]
fonksiyon f0(d: dizi<tam>) -> dizi<tam>
    değişken y = d
    y.ekle(TABLO["a"][1])
    y[0] = y.uzunluk()
    döndür y
son
fonksiyon f1(n: N) -> N
    değişken y = n
    y.ad = "{n.ad}ş"
    y.k.ekle(n.k.uzunluk())
    y.alt = n
    döndür y
son
fonksiyon f2(h: harita<metin, dizi<tam>>, n: N) -> harita<metin, N>
    değişken r: harita<metin, N> = [:]
    her k, v h içinde
        değişken y = n
        y.k = v
        r[k] = y
    son
    döndür r
son
fonksiyon f3(d: dizi<tam?>, m: metin) -> dizi<metin?>
    döndür d.dönüştür(fonksiyon(x: tam?) -> metin?
        eğer x == yok ise
            döndür yok
        son
        döndür m + "{x}"
    son)
son
fonksiyon f4(n: N) -> N fırlatır E
    eğer n.k.uzunluk() % 3 == 0 ise
        fırlat Kötü(n)
    son
    eğer n.k.uzunluk() % 3 == 1 ise
        fırlat Kısa
    son
    döndür n
son
fonksiyon f5(d: dizi<N>) -> Ş
    eğer d.uzunluk() < 2 ise
        döndür Boş
    son
    döndür Dolu(d.uzunluk(), d[0])
son
fonksiyon f6(h: harita<tam, ondalık>) -> harita<tam, ondalık>
    değişken y = h
    y[7] = 0.5
    döndür y
son
fonksiyon f7(n: tam) -> dizi<dizi<tam>>
    değişken satır = [n, n + 1]
    değişken a = başlat f0(satır)
    değişken b = başlat f0([n])
    döndür [a.sonuç(), b.sonuç(), satır, satır]
son
fonksiyon f8(n: N, d: dizi<tam>) -> dizi<tam> fırlatır E
    değişken a = başlat f4(n)
    değişken b = başlat f0(d)
    eğer d.uzunluk() == 2 ise
        döndür b.sonuç() + (a.sonuç() yakala _ => n).k
    son
    değişken x = dene a.sonuç()
    döndür x.k + b.sonuç()
son
'''


def uret(r):
    s = [BAS]
    s.append(f'değişken d0: dizi<tam> = [{", ".join(str(r.choice([0, 1, 5, 4294967297, -3, 2**62])) for _ in range(r.randint(1, 5)))}]')
    s.append(f'değişken n0 = N("x", [{r.randint(0, 9)}], yok)')
    s.append(f'değişken h0: harita<metin, dizi<tam>> = ["i": [1], "ı": d0]')
    s.append(f'değişken o0: dizi<tam?> = [{", ".join(r.choice(["yok", "0", "4294967296", "12"]) for _ in range(r.randint(1, 4)))}]')
    s.append(f'değişken q0: harita<tam, ondalık> = [{r.choice(["0: 1.5", "3: 2.0, 1: 0.1", "0: 0.0, 1: 1.0"])}]')
    cagri = [("f0(d0)", 0), ("f1(n0)", 0), ("f2(h0, n0)", 0), ('f3(o0, "ğ")', 0), ("f4(n0)", 1), ("f8(n0, d0)", 1), ("f5([n0, n0, f1(n0)])", 0), ("f5([n0])", 0), ("f6(q0)", 0),
             (f"f7({r.randint(0, 5)})", 0)]
    degis = ["d0.ekle(9)", "d0[0] = 77", "n0.k.ekle(4)", 'n0.ad += "z"', 'h0["yeni"] = d0', "o0.ekle(yok)", "q0[2] = 9.0", "n0 = f1(n0)", 'h0["i"].ekle(8)']
    acik = []
    for i in range(r.randint(4, 14)):
        z = r.random()
        if z < 0.45:
            c, hatali = r.choice(cagri)
            s.append(f"değişken g{i} = başlat {c}")
            acik.append((f"g{i}", hatali))
        elif z < 0.75:
            s.append(r.choice(degis))
        elif acik:
            g, hatali = r.choice(acik)
            s.append(oku(g, hatali))
    r.shuffle(acik)
    s += [oku(g, h) for g, h in acik]
    s.append("yaz(d0, n0, h0, o0, q0)")
    return "\n".join(s) + "\n"


def oku(g, hatali):
    if hatali:
        return f'eşle {g}.sonuç()\n    Tamam(x) => yaz("ok", x)\n    Hatalı(h) => yaz("hata", h)\nson'
    return f"yaz({g}.sonuç())"


def kos(metin, ortam):
    with tempfile.NamedTemporaryFile("w", suffix=".ent", delete=False) as f:
        f.write(metin)
    try:
        p = subprocess.run([IKILI, f.name], capture_output=True, text=True, timeout=30, env={**os.environ, **ortam})
        return p.returncode, p.stdout, p.stderr.replace(f.name, "")
    finally:
        os.unlink(f.name)


def yerel(metin):
    with tempfile.TemporaryDirectory() as d:
        with open(d + "/p.ent", "w") as f:
            f.write(metin)
        ortam = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}
        p = subprocess.run([IKILI, "derle", d + "/p.ent", "-o", d + "/p"], capture_output=True, text=True, timeout=30, env=ortam)
        if p.returncode:
            return "derlenmedi", p.stdout, p.stderr
        p = subprocess.run([d + "/p"], capture_output=True, text=True, timeout=30)
        return p.returncode, p.stdout, p.stderr


def bir(tohum, stres):
    m = uret(random.Random(tohum))
    duz = re.sub(r"\.sonuç\(\)", "", m.replace("başlat ", ""))
    a = yerel(m) if "--yerel" in sys.argv else kos(m, {"ENTOBI_GC_STRES": "1"} if stres else {})
    b = kos(duz, {})
    return tohum, m, a, b


def main():
    adet, tohum = int(sys.argv[1]), int(sys.argv[2])
    stres = "--stres" in sys.argv
    kotu = calisan = 0
    with ThreadPoolExecutor(6) as ex:
        for t, m, a, b in ex.map(lambda i: bir(tohum * 1_000_003 + i, stres), range(adet)):
            calisan += b[0] == 0
            if a[:2] != b[:2]:
                kotu += 1
                if kotu <= 2:
                    print(f"--- tohum {t}\n{m[len(BAS):]}\ngörevli: {a}\ndüz: {b}")
    print(f"{adet} program, {calisan} hatasız çalıştı, fark {kotu}")
    sys.exit(1 if kotu or calisan < adet else 0)


main()
