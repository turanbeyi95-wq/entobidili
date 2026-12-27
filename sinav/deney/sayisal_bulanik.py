#!/usr/bin/env python3
"""`standart/sayısal` (öneri 035): kök, integral, diferansiyel denklem; sanal makine = yerel ve sözler tutuyor mu.
Kök: verilen noktada ya sıfır ya bitişik ondalıkta işaret ayrı. İntegral ve denklem: kapalı biçimi bilinen aileler; iraksayan
integral, kutup, patlayan çözüm hata olmalı, yakınsayan hata olmamalı.

    python3 sinav/deney/sayisal_bulanik.py [vaka] [tohum]     ENTOBI
"""
import ast, math, os, random, subprocess, sys, tempfile
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
EXE = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
BAS = """kullan standart/sayısal

fonksiyon değer(tür: metin, p: dizi<ondalık>, x: ondalık) -> ondalık
    eşle tür
        "çok" => döndür horner(p, x)
        "kutup" => döndür p[0] / (x - p[1]) + p[2]
        "sin" => döndür p[0] * sin(p[1] * x + p[2])
        "üstel" => döndür p[0] * üs(2.0, -p[1] * x)
        "çan" => döndür p[0] * üs(2.0, -(x - p[1]) * (x - p[1]) / p[2] / p[2])
        "lorentz" => döndür p[0] / (1.0 + (x - p[1]) * (x - p[1]) / p[2] / p[2])
        "basamak" => döndür eğer x < p[1] ise p[0] yoksa p[2] son
        "köşe" => döndür p[0] * (x - p[1]).mutlak() + p[2]
        "kuvvet" => döndür p[0] * üs(x, p[1])
        yoksa => döndür 0.0
    son
son
fonksiyon horner(p: dizi<ondalık>, x: ondalık) -> ondalık
    değişken s = 0.0
    her c p içinde
        s = s * x + c
    son
    döndür s
son
fonksiyon türev(tür: metin, p: dizi<ondalık>, t: ondalık, y: dizi<ondalık>) -> dizi<ondalık>
    eşle tür
        "yay" => döndür [y[1], -p[0] * p[0] * y[0] - 2.0 * p[1] * y[1]]
        "lojistik" => döndür [p[0] * y[0] * (1.0 - y[0])]
        "kos" => döndür [p[0] * cos(p[1] * t) * y[0]]
        "patla" => döndür [p[0] * y[0] * y[0]]
        yoksa => döndür y
    son
son
fonksiyon ayrık(m: metin) -> dizi<ondalık> fırlatır Hata
    değişken d: dizi<ondalık> = []
    her x m.böl(" ") içinde
        d.ekle(eğer x == "sonsuz" ise sayısal.sonsuz() yoksa eğer x == "-sonsuz" ise -sayısal.sonsuz() yoksa dene x.ondalık() son)
    son
    döndür d
son
fonksiyon ad(h: sayısal.SayısalHata) -> metin
    eşle h
        sayısal.SayısalHata.İşaretAynı(_, _) => döndür "hata işaret"
        sayısal.SayısalHata.Kutup(_) => döndür "hata kutup"
        sayısal.SayısalHata.SonluDeğil(_) => döndür "hata sonlu"
        sayısal.SayısalHata.Yakınsamadı(_) => döndür "hata yakınsama"
        sayısal.SayısalHata.Güvenilmez(_) => döndür "hata güven"
    son
son
fonksiyon koş(satır: metin) fırlatır Hata
    sabit b = satır.böl("|")
    sabit tür = b[1]
    sabit p = dene ayrık(b[2])
    sabit u = dene ayrık(b[3])
    eşle b[0]
        "kök" => yaz(sayısal.kök((x) => değer(tür, p, x), u[0], u[1]).metinYap())
        "integral" => yaz(sayısal.integral((x) => değer(tür, p, x), u[0], u[1]).metinYap())
        yoksa => denklem(tür, p, u, dene ayrık(b[4]))
    son
son
"""
# Sonuç<ondalık, …> için ortak yazım: eşle.
BAS = BAS.replace("yaz(sayısal.kök((x) => değer(tür, p, x), u[0], u[1]).metinYap())", "yazSonuç(sayısal.kök((x) => değer(tür, p, x), u[0], u[1]))")
BAS = BAS.replace("yaz(sayısal.integral((x) => değer(tür, p, x), u[0], u[1]).metinYap())", "yazSonuç(sayısal.integral((x) => değer(tür, p, x), u[0], u[1]))")
BAS += """fonksiyon yazSonuç(r: Sonuç<ondalık, sayısal.SayısalHata>)
    eşle r
        Tamam(x) => yaz(x)
        Hatalı(h) => yaz(ad(h))
    son
son
fonksiyon denklem(tür: metin, p: dizi<ondalık>, y0: dizi<ondalık>, z: dizi<ondalık>)
    eşle sayısal.difDenklem((t, y) => türev(tür, p, t, y), y0, z)
        Tamam(y) => yaz(y)
        Hatalı(h) => yaz(ad(h))
    son
son
döngü
    sabit satır = oku()
    eğer satır == yok ise
        dur
    son
    dene koş(satır)
son
"""
INF = math.inf
L2 = math.log(2)


def deger(tur, p, x):
    if tur == "çok":
        s = 0.0
        for c in p:
            s = s * x + c
        return s
    if tur == "kutup":
        return p[0] / (x - p[1]) + p[2] if x != p[1] else INF
    if tur == "sin":
        return p[0] * math.sin(p[1] * x + p[2])
    if tur == "köşe":
        return p[0] * abs(x - p[1]) + p[2]
    if tur == "basamak":
        return p[0] if x < p[1] else p[2]


def u(r, a, b):
    return r.choice([-1, 1]) * r.uniform(a, b)


def vaka(r):
    z = r.random()
    if z < 0.45:
        tur = r.choice(["çok", "çok", "çok", "kutup", "sin", "köşe", "basamak"])
        k = 10 ** r.uniform(-3, 3)
        if tur == "çok":
            p = [u(r, 0.1, 9) * r.choice([1, 1, k]) for _ in range(r.randint(2, 7))]
            if r.random() < 0.3:  # katlı kök
                c, d, p = u(r, 0, 3), r.randint(2, 5), [1.0]
                for _ in range(d):
                    p = [x - c * y for x, y in zip(p + [0.0], [0.0] + p)]
        elif tur == "sin":
            p = [u(r, 0.1, 9), u(r, 0.1, 30), u(r, 0, 3)]
        else:
            p = [u(r, 0.1, 9), u(r, 0, 5), u(r, 0, 5)]
        a, b = sorted((u(r, 0, 5), u(r, 0, 5)))
        s = r.random()
        if s < 0.1:
            a, b = 0.0, 10 ** r.uniform(-200, 30)
        elif s < 0.3:
            a, b = b, a
        return "kök", tur, p, [a, b], None
    if z < 0.8:
        tur = r.choice(["çok", "sin", "üstel", "çan", "çan", "lorentz", "basamak", "köşe", "kuvvet", "kuvvet"])
        a = u(r, 0, 5)
        b = a + r.uniform(0.01, 10)
        if tur == "çok":
            p = [u(r, 0, 5) for _ in range(r.randint(1, 8))]
        elif tur == "sin":
            p = [u(r, 0.1, 5), u(r, 0.1, 200), u(r, 0, 3)]
        elif tur == "üstel":
            p = [u(r, 0.1, 5), r.uniform(0.01, 30), 0.0]
            if r.random() < 0.5:
                b = INF
                a = r.choice([0.0, a])
        elif tur in ("çan", "lorentz"):
            w = 10 ** r.uniform(-2, 1)
            c = u(r, 0, 1) * 200 * w
            p = [u(r, 0.1, 5), c, w]
            a, b = r.choice([(-INF, INF), (-INF, c + u(r, 0, 3) * w), (c + u(r, 0, 3) * w, INF), (c - r.uniform(0, 900) * w, c + r.uniform(1, 900) * w)])
        elif tur == "kuvvet":
            q = r.choice([-2.5, -2.0, -1.5, -1.2, -1.1, -1.0, -0.95, -0.9, -0.8, -0.5, -0.3, 0.5, 1.5])
            p = [u(r, 0.1, 5), q]
            a, b = r.choice([(0.0, r.uniform(0.1, 9)), (r.uniform(0.1, 9), INF)])
        else:
            p = [u(r, 0.1, 5), r.uniform(a - 1, b + 1), u(r, 0, 5)]
        if r.random() < 0.2:
            a, b = b, a
        return "integral", tur, p, [a, b], None
    tur = r.choice(["yay", "yay", "lojistik", "kos", "patla"])
    t = [r.choice([0.0, u(r, 0, 3)])]
    yon = r.choice([1, 1, -1])
    for _ in range(r.randint(1, 5)):
        t.append(t[-1] + yon * r.uniform(0.01, 4))
    if tur == "yay":
        w = r.uniform(0.3, 8)
        p, y = [w, r.choice([0.0, r.uniform(0, 0.4) * w * 0.3])], [u(r, 0, 3), u(r, 0, 3)]
    elif tur == "lojistik":
        p, y = [r.uniform(0.1, 3)], [r.uniform(0.01, 0.99)]
    elif tur == "kos":
        p, y = [u(r, 0.1, 3), r.uniform(0.2, 9)], [u(r, 0.1, 5)]
    else:
        p, y = [1.0], [u(r, 0.05, 2)]
    return "denklem", tur, p, y, t


def ilkel(tur, p, a, b):
    """(integral, ∫|f| için üst sınır, yuvarlama payı) ya da None: iraksıyor. a < b."""
    if tur == "çok":
        from fractions import Fraction as F

        c = [F(x) for x in reversed(p)]
        f = lambda x, m: sum(k * F(x) ** (i + 1) / (i + 1) for i, k in enumerate(m))
        return float(f(b, c) - f(a, c))
    if tur == "sin":
        k, w, q = p
        return 2 * k / w * math.sin((w * (a + b) + 2 * q) / 2) * math.sin(w * (b - a) / 2)
    if tur == "üstel":
        k, c = p[0], p[1] * L2
        return k / c * math.exp(-c * a) * -math.expm1(-c * (b - a))
    if tur == "çan":
        k, c, w = p[0], p[1], p[2] / math.sqrt(L2)
        x, y = (a - c) / w, (b - c) / w
        e = math.erfc(x) - math.erfc(y) if x > 0 else math.erfc(-y) - math.erfc(-x) if y < 0 else math.erf(y) - math.erf(x)
        return k * w * math.sqrt(math.pi) / 2 * e
    if tur == "lorentz":
        k, c, w = p
        return k * w * (math.atan((b - c) / w) - math.atan((a - c) / w))
    if tur == "basamak":
        c = min(max(p[1], a), b)
        return p[0] * (c - a) + p[2] * (b - c)
    if tur == "köşe":
        c = p[1]
        g = lambda x: (x - c) * abs(x - c) / 2
        return p[0] * (g(b) - g(a)) + p[2] * (b - a)
    k, q = p
    if a == 0.0:
        return None if q <= -1 else k * b ** (q + 1) / (q + 1)
    return None if q >= -1 else -k * a ** (q + 1) / (q + 1)


def mutlak(tur, p, a, b):
    """∫|f|: işaret değiştirmeyende |integral|, ötekilerde sık toplama."""
    if tur in ("üstel", "çan", "lorentz", "kuvvet"):
        return abs(ilkel(tur, p, a, b))
    n = 20000
    h = (b - a) / n
    return sum(abs(deger(tur, p, a + (i + 0.5) * h)) for i in range(n)) * h


def cozum(tur, p, y, t0, t):
    s = t - t0
    if tur == "yay":
        w, g = p
        d = math.sqrt(w * w - g * g)
        k = (y[1] + g * y[0]) / d
        e = math.exp(-g * s)
        c, z = math.cos(d * s), math.sin(d * s)
        return [e * (y[0] * c + k * z), e * (-g * (y[0] * c + k * z) + d * (k * c - y[0] * z))]
    if tur == "lojistik":
        return [y[0] / (y[0] + (1 - y[0]) * math.exp(-p[0] * s))]
    if tur == "kos":
        return [y[0] * math.exp(p[0] / p[1] * (math.sin(p[1] * t) - math.sin(p[1] * t0)))]
    d = 1 - y[0] * s
    return [y[0] / d] if d > 0 else None


def denetle(v, satir, say):
    ne, tur, p, uc, t = v
    hata = satir[5:] if satir.startswith("hata ") else None
    ek = lambda k: say.__setitem__(k, say.get(k, 0) + 1)
    if ne == "kök":
        a, b = uc
        fa, fb = deger(tur, p, a), deger(tur, p, b)
        if fa != 0 and fb != 0 and (fa < 0) == (fb < 0):
            ek("kök yok")
            return None if hata == "işaret" else f"işaretler aynı, yanıt {satir}"
        if hata:
            ek("kutup")
            return None if tur == "kutup" and hata == "kutup" else f"beklenmeyen {satir}"
        x = float(satir)
        if not min(a, b) <= x <= max(a, b):
            return "kök aralığın dışında"
        f = deger(tur, p, x)
        ek("kök")
        if f == 0 or any(deger(tur, p, k) == 0 or (deger(tur, p, k) < 0) != (f < 0) for k in (math.nextafter(x, INF), math.nextafter(x, -INF))):
            return "kutup kök sanıldı" if abs(f) > max(abs(fa), abs(fb)) else None
        return f"{x} dolayında işaret değişmiyor"
    if ne == "integral":
        a, b = uc
        yon = 1 if a <= b else -1
        a, b = min(a, b), max(a, b)
        g = ilkel(tur, p, a, b)
        if g is None:
            ek("ıraksak")
            return None if hata in ("yakınsama", "sonlu") else f"ıraksayan integrale {satir}"
        if hata:
            return f"yakınsayan integralde {satir}"
        ek("integral")
        m = mutlak(tur, p, a, b)
        # Son terim, hakemin kendi yuvarlaması.
        izin = 1e-10 * m * 1.001 + 1e-14 * max(1, abs(p[0])) * (1 if math.isinf(b - a) else 1 + b - a)
        return None if abs(float(satir) - yon * g) <= izin else f"{satir}, gerçek {yon * g}, ∫|f| {m}"
    c = [cozum(tur, p, uc, t[0], x) for x in t]
    if None in c or (tur == "patla" and c[-1][0] / uc[0] > 1e4):
        ek("patlayan")
        return None if hata or None not in c else f"patlayan çözüme {satir}"
    if hata:
        return f"beklenmeyen {satir}"
    ek("denklem")
    y = ast.literal_eval(satir)
    # Yolun en büyük değeri, sık bakılarak.
    yol = [cozum(tur, p, uc, t[0], t[0] + (t[-1] - t[0]) * i / 400) for i in range(401)]
    for j in range(len(uc)):
        en = max(abs(s[j]) for s in yol + c)
        for x, k in zip(y, c):
            if abs(x[j] - k[j]) > 1e-8 * en:
                return f"{j}. bileşen {x[j]}, gerçek {k[j]}, en büyük {en}"
    return None


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 3000
    r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
    isler = [vaka(r) for _ in range(n)]
    s = lambda d: " ".join("sonsuz" if x == INF else "-sonsuz" if x == -INF else repr(float(x)) for x in d)
    girdi = "\n".join("|".join([ne, tur, s(p), s(uc)] + ([s(t)] if t else [])) for ne, tur, p, uc, t in isler) + "\n"
    say, fark = {}, 0
    with tempfile.TemporaryDirectory() as t:
        Path(t, "m.ent").write_text(BAS, encoding="utf-8")
        kos = lambda *k: subprocess.run(k, input=girdi, capture_output=True, text=True, cwd=t, timeout=600)
        d = subprocess.run([EXE, "derle", "m.ent", "-o", "m"], capture_output=True, text=True, cwd=t)
        if d.returncode:
            print(d.stdout + d.stderr)
            return 1
        ym, vm = kos("./m"), kos(EXE, "m.ent")
    if ym.stdout != vm.stdout or vm.returncode or ym.returncode:
        print("sanal makine ile yerel ayrı ya da durdu", vm.returncode, ym.returncode, vm.stderr[:600])
        fark += 1
    satirlar = vm.stdout.splitlines()
    fark += len(satirlar) != n
    for v, y in zip(isler, satirlar):
        if h := denetle(v, y, say):
            fark += 1
            if fark < 9:
                print(h, "\n  ", v)
    print(f"{n} vaka {say}, {fark} fark")
    return bool(fark)


if __name__ == "__main__":
    sys.exit(main())
