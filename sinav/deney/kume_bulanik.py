#!/usr/bin/env python3
"""`Küme<T>` (öneri 043): rastgele işlem dizileri; sanal makine = yerel = Python modeli (ekleme sıralı sözlük).

python3 sinav/deney/kume_bulanik.py 400 <tohum>     # 400 program, her biri 60 işlem; IS=<süreç>, ENTOBI=<ikili>
"""
import os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))
TIPLER = {
    "tam": lambda r: r.choice([r.randint(-4, 8), r.randint(-(2**62), 2**62)]),
    "bayt": lambda r: r.randint(0, 9),
    "metin": lambda r: r.choice(["", "a", "ç", "\"", "ab\n", "😀", "a\\b", "uzun" * 9]),
    "mantık": lambda r: r.random() < 0.5,
}


def yaz(v, tirnak=True):
    if isinstance(v, bool):
        return "doğru" if v else "yanlış"
    if isinstance(v, str) and tirnak:
        return '"' + v.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'
    return str(v)


def goster(k):
    return "küme([" + ", ".join(yaz(x) for x in k) + "])"


def uret(r):
    t = r.choice(list(TIPLER))
    deger, satir, bek = TIPLER[t], [], []
    liste = lambda: [deger(r) for _ in range(r.choice([0, 1, 2, 5]))]
    dz = lambda xs: "[" + ", ".join(yaz(x) for x in xs) + "]"
    k = []  # her küme: sözlük (ekleme sırası)
    for i in range(3):
        xs = liste()
        satir.append(f"değişken k{i}: Küme<{t}> = küme({dz(xs)})" if xs or r.random() < 0.5 else f"değişken k{i} = küme<{t}>()")
        k.append(dict.fromkeys(xs))
    # Kap içindeki küme: yer ifadesiyle değiştirme.
    satir += [f"değişken kap: dizi<Küme<{t}>> = [k0, k1, k2]"]
    kap = [dict(x) for x in k]
    for _ in range(60):
        icte = r.random() < 0.3
        hedef = kap if icte else k
        i, j = r.randrange(3), r.randrange(3)
        ad = f"kap[{i}]" if icte else f"k{i}"
        a, b, x = hedef[i], k[j], deger(r)
        s = r.randrange(14)
        if s <= 2:
            satir.append(f"yaz({ad}.ekle({yaz(x)}))")
            bek.append(yaz(x not in a))
            a.setdefault(x)
        elif s == 3:
            satir.append(f"yaz({ad}.sil({yaz(x)}))")
            bek.append(yaz(x in a))
            a.pop(x, None)
        elif s == 4:
            xs = liste()
            satir.append(f"{ad}.ekleHepsi({dz(xs)})")
            a.update(dict.fromkeys(xs))
        elif s == 5:
            satir.append(f"yaz({ad}.içerir({yaz(x)}), {ad}.uzunluk(), {ad}.boşMu())")
            bek.append(f"{yaz(x in a)} {len(a)} {yaz(not a)}")
        elif s == 6:
            satir.append(f"yaz({ad}.birleşim(k{j}))")
            bek.append(goster({**a, **b}))
        elif s == 7:
            satir.append(f"yaz({ad}.kesişim(k{j}))")
            bek.append(goster([y for y in a if y in b]))
        elif s == 8:
            satir.append(f"yaz({ad}.fark(k{j}))")
            bek.append(goster([y for y in a if y not in b]))
        elif s == 9:
            satir.append(f"yaz({ad}.altKümeMi(k{j}), {ad} == k{j}, {ad} != k{j})")
            bek.append(f"{yaz(set(a) <= set(b))} {yaz(set(a) == set(b))} {yaz(set(a) != set(b))}")
        elif s == 10:
            # Dolaşma başındaki küme gezilir: döngüde değiştirmek turları değiştirmez.
            satir += [f"her y {ad} içinde", f"    {ad}.sil({yaz(x)})", f"    {ad}.ekle(y)", '    yaz("{y}")', "son"]
            for y in list(a):
                a.pop(x, None)
                a.setdefault(y)
                bek.append(yaz(y, False))
        elif s == 11:
            satir += [f"her n, y {ad} içinde", "    yaz(n, [y])", "son"]
            bek += [f"{n} [{yaz(y)}]" for n, y in enumerate(a)]
        elif s == 12:
            satir.append(f"{ad} = k{j}")
            hedef[i] = dict(b)
        elif r.random() < 0.3:
            satir.append(f"{ad}.temizle()")
            a.clear()
        else:
            satir.append(f"yaz({ad}, {ad}.öğeler())")
            bek.append(goster(a) + " [" + ", ".join(yaz(y) for y in a) + "]")
    satir.append("yaz(k0, k1, k2, kap)")
    bek.append(" ".join(goster(x) for x in k) + " [" + ", ".join(goster(x) for x in kap) + "]")
    return "\n".join(satir) + "\n", "\n".join(bek) + "\n"


def dene(is_):
    tohum, klasor = is_
    metin, bek = uret(random.Random(tohum))
    d, c = f"{klasor}/k{tohum}.ent", f"{klasor}/k{tohum}"
    Path(d).write_text(metin)
    kos = lambda *k, **o: subprocess.run(k, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=60, **o)
    yollar = [("sanal makine", kos(ENTOBI, d))]
    y = kos(ENTOBI, "derle", d, "-o", c)
    yollar.append(("yerel", kos(c, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"}) if y.returncode == 0 else y))
    for ad, s in yollar:
        if s.returncode or s.stdout != bek:
            n = next((n for n, (p, q) in enumerate(zip(s.stdout.split("\n"), bek.split("\n"))) if p != q), -1)
            return f"tohum {tohum}, {ad}: çıkış {s.returncode}, satır {n}\n{s.stderr[:600]}\n{s.stdout.split(chr(10))[n][:200]}\n{bek.split(chr(10))[n][:200]}"
    os.remove(c)
    return None


if __name__ == "__main__":
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    with tempfile.TemporaryDirectory(prefix="kume_") as k, ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        kusur = [x for x in h.map(dene, [(tohum * 1000003 + i, k) for i in range(n)]) if x]
    print("\n".join(kusur[:3]))
    print(f"{n} program, {len(kusur)} fark")
    sys.exit(bool(kusur))
