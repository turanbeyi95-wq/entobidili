#!/usr/bin/env python3
"""`standart/matris` (öneri 034): sanal makine = yerel = kesin kesirlerle (`fractions`) hesaplanmış gerçek. Denetlenen, modülün sözüdür:

  çöz, tersi       ya son basamağa kadar doğru (ölçeklenmiş bilinmeyenlerin en büyüğüne göre 2^-51) ya `Tekil`; tekil matrisin
                   yanıtı hep `Tekil`, koşul sayısı 1e13'ün altındaki matrisin hiç
  belirteç         tam sayılı matriste (|sonuç| < 2^52) kesin; ötekilerde 1e-14, sıfıra çok yakın değilse
  enKüçükKareler   en az 8 basamak; koşul sayısı 1e6'nın altındaysa 1e-14
  özdeğerler       a·v = λ·v ve dik vektörler, 1e-13; sıralı
  ötekiler         Python'un aynı sıradaki ondalık hesabıyla bitine kadar aynı

    python3 sinav/deney/matris_bulanik.py [vaka sayısı] [tohum]     ENTOBI
"""
import os, random, subprocess, sys, tempfile
from fractions import Fraction as F
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
EXE = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
BAS = """kullan standart/matris
fonksiyon ayrık(s: metin) -> dizi<dizi<ondalık>> fırlatır Hata
    değişken m: dizi<dizi<ondalık>> = []
    her satır s.böl(";") içinde
        değişken d: dizi<ondalık> = []
        her x satır.böl(" ") içinde
            d.ekle(dene x.ondalık())
        son
        m.ekle(d)
    son
    döndür m
son
fonksiyon özYaz(o: matris.Özdeğerler)
    yaz(o.değerler, o.vektörler.satırlar())
son
fonksiyon hesapYaz(a: matris.Matris, c: matris.Matris, v: dizi<ondalık>)
    yaz(a.çarp(c.devrik()).satırlar(), a.topla(c).satırlar(), a.çıkar(c).satırlar(), a.katı(v[0]).satırlar(), a.vektörleÇarp(v), a.sütun(0), a.satır(0))
son
fonksiyon koş(satır: metin) fırlatır Hata
    sabit p = satır.böl("|")
    sabit a = matris.kur(dene ayrık(p[1]))
    sabit b = dene ayrık(p[2])
    eşle p[0]
        "çöz" => yaz(dene a.çöz(b[0]))
        "tersi" => yaz((dene a.tersi()).satırlar())
        "belirteç" => yaz(a.belirteç())
        "ekk" => yaz(dene a.enKüçükKareler(b[0]))
        "öz" => özYaz(dene a.özdeğerler())
        "hesap" => hesapYaz(a, matris.kur(b), b[0])
        yoksa => yaz("?")
    son
son
döngü
    sabit satır = oku()
    eğer satır == yok ise
        dur
    son
    koş(satır) yakala h => yaz("hata", h.mesaj())
son
"""


def coz(a, b):
    """Kesin Gauss yok etmesi: (çözümler, belirteç). Tekilse çözüm None."""
    n = len(a)
    m = [[F(x) for x in s] + [F(x) for x in t] for s, t in zip(a, b)]
    det = F(1)
    for k in range(n):
        p = next((i for i in range(k, n) if m[i][k]), None)
        if p is None:
            return None, F(0)
        if p != k:
            m[k], m[p], det = m[p], m[k], -det
        det *= m[k][k]
        for i in range(k + 1, n):
            c = m[i][k] / m[k][k]
            if c:
                m[i] = [x - c * y for x, y in zip(m[i], m[k])]
    for k in reversed(range(n)):
        m[k] = [x / m[k][k] for x in m[k]]
        for i in range(k):
            c = m[i][k]
            if c:
                m[i] = [x - c * y for x, y in zip(m[i], m[k])]
    return [s[n:] for s in m], det


def olcekli(a):
    """Satır ve sütunları en büyüğü 1 olacak biçimde ölçekler: matris ve sütun çarpanları."""
    a = [[F(x) for x in s] for s in a]
    a = [[x / (max(map(abs, s)) or 1) for x in s] for s in a]
    c = [max(abs(s[j]) for s in a) or F(1) for j in range(len(a[0]))]
    return [[x / c[j] for j, x in enumerate(s)] for s in a], c


def kosul(a):
    """Ölçeklenmiş matrisin koşul sayısı (sonsuz norm)."""
    a, _ = olcekli(a)
    n = len(a)
    t, _ = coz(a, [[int(i == j) for j in range(n)] for i in range(n)])
    if t is None:
        return float("inf")
    norm = lambda m: max(sum(map(abs, s)) for s in m)
    k = norm(a) * norm(t)
    return float(k) if k < 10**300 else float("inf")


def matris(r, m, n):
    tur = r.random()
    if tur < 0.35:
        a = [[float(r.randint(-9, 9)) for _ in range(n)] for _ in range(m)]
    elif tur < 0.55:
        a = [[round(r.uniform(-10, 10), 2) for _ in range(n)] for _ in range(m)]
    elif tur < 0.75:
        a = [[r.gauss(0, 1) for _ in range(n)] for _ in range(m)]
    elif tur < 0.85:
        a = [[1.0 / (i + j + 1) for j in range(n)] for i in range(m)]
    else:
        x = [r.uniform(0.5, 1.5) for _ in range(m)]
        a = [[v**j for j in range(n)] for v in x]
    if tur < 0.35 and r.random() < 0.3 and n > 1:
        # Kesin tekil: rank en çok k.
        k = r.randint(1, n - 1)
        p = [[r.randint(-3, 3) for _ in range(k)] for _ in range(m)]
        q = [[r.randint(-3, 3) for _ in range(n)] for _ in range(k)]
        a = [[float(sum(x[t] * q[t][j] for t in range(k))) for j in range(n)] for x in p]
    elif r.random() < 0.25 and n > 1:
        # Bir satır ötekilerin toplamı (tekil) ya da ona çok yakın.
        k = r.randrange(m)
        oteki = [i for i in range(m) if i != k]
        a[k] = [sum(a[i][j] * (i % 3 - 1) for i in oteki) + (r.choice([0.0, 0.0, 1e-3, 1e-7, 1e-10, 1e-13]) * r.random()) for j in range(n)]
    if r.random() < 0.2:
        c = [10.0 ** r.randint(-80, 80) for _ in range(n)]
        a = [[x * c[j] for j, x in enumerate(s)] for s in a]
    if r.random() < 0.2 and m == n:
        a = [[x * k for x in s] for s in a for k in [10.0 ** r.randint(-80, 80)]]
    return a


def vaka(r):
    tur = r.choice(["çöz", "çöz", "çöz", "tersi", "belirteç", "belirteç", "ekk", "öz", "hesap"])
    n = r.choice([1, 2, 2, 3, 3, 4, 5, 6, 8] + [r.choice([12, 16])] * (tur != "tersi"))
    m = n
    if tur == "ekk":
        m = n + r.randint(0, 6)
    if tur == "hesap":
        m = r.randint(1, 5)
    a = matris(r, m, n)
    b = [[]]
    if tur in ("çöz", "ekk"):
        b = [[r.choice([float(r.randint(-9, 9)), r.uniform(-1, 1), r.gauss(0, 1) * 10.0 ** r.randint(-9, 9)]) for _ in range(m)]]
        if r.random() < 0.3:
            # Çözümü bilinen sağ taraf: tekil matriste de tutarlı olabilir.
            b = [[sum(s) for s in a]]
    if tur == "öz":
        a = [[a[max(i, j)][min(i, j)] for j in range(n)] for i in range(n)]
    if tur == "hesap":
        b = matris(r, m, n)
    return tur, a, b


def yaz(tur, a, b):
    s = lambda m: ";".join(" ".join(repr(x) for x in t) for t in m)
    return f"{tur}|{s(a)}|{s(b) if b != [[]] else '0'}"


def oku(satir):
    """Yan yana yazılmış sayı ve diziler."""
    out, ic = [], ""
    satir = satir.replace("SayıDeğil", "float('nan')").replace("sonsuz", "float('inf')")
    der = 0
    for ch in satir:
        der += (ch == "[") - (ch == "]")
        if ch == " " and der == 0:
            out.append(eval(ic))
            ic = ""
        else:
            ic += ch
    return out + [eval(ic)]


def cozum_denetle(a, ger, x, say, ad):
    if any(v - v for v in x):
        return "sonsuz ya da SayıDeğil"
    _, c = olcekli(a)
    fark = max(abs(F(p) - q) * k for p, q, k in zip(x, ger, c))
    en = max(abs(q) * k for q, k in zip(ger, c))
    if fark > en * F(2) ** -51:
        return f"hata {float(fark / en) if en else 'sıfır yerine'}, koşul {kosul(a):.3g}"
    tam = sum(1 for p, q in zip(x, ger) if abs(F(p) - q) <= abs(q) * F(2) ** -52)
    say[ad + " bileşen"] = say.get(ad + " bileşen", 0) + len(x)
    say[ad + " son basamak"] = say.get(ad + " son basamak", 0) + tam


def denetle(tur, a, b, satir, say):
    hata = satir.startswith("hata")
    if hata and "tekil" not in satir:
        return "beklenmeyen hata"
    n = len(a[0])
    if tur in ("çöz", "tersi"):
        sag = [[x] for x in b[0]] if tur == "çöz" else [[int(i == j) for j in range(n)] for i in range(n)]
        ger, _ = coz(a, sag)
        if hata:
            k = kosul(a)
            say["tekil" if ger is None else "sınırda ret"] = say.get("tekil" if ger is None else "sınırda ret", 0) + 1
            return None if k > 1e13 else f"koşul {k:.3g} ama ret"
        if ger is None:
            return "matris tekil ama yanıt verildi"
        x = oku(satir)[0]
        if tur == "çöz":
            return cozum_denetle(a, [g[0] for g in ger], x, say, "çöz")
        for j in range(n):
            if h := cozum_denetle(a, [g[j] for g in ger], [s[j] for s in x], say, "tersi"):
                return f"{j}. sütun: {h}"
        return None
    if hata and tur != "ekk":
        return "beklenmeyen hata"
    if tur == "belirteç":
        x = oku(satir)[0]
        _, g = coz(a, [[] for _ in a])
        if all(v == int(v) and abs(v) < 2**53 for s in a for v in s) and abs(g) < 2**52:
            say["kesin belirteç"] = say.get("kesin belirteç", 0) + 1
            had = 1.0
            for s in a:
                had *= max(map(abs, s)) * n**0.5
            return None if F(x) == g or had > 2.0**90 else f"belirteç {x}, gerçek {float(g)}"
        if g == 0 or kosul(a) > 1e14:
            return None
        if abs(g) > 1e300 or abs(g) < 1e-300:
            return None
        return None if abs(F(x) - g) <= abs(g) * F(1, 10**14) else f"belirteç {x}, gerçek {float(g)}"
    if tur == "ekk":
        c = [max(abs(F(s[j])) for s in a) for j in range(n)]
        if not all(c):
            return None if hata else "sıfır sütun ama yanıt"
        o = [[F(x) / c[j] for j, x in enumerate(s)] for s in a]
        nor = [[sum(s[i] * s[j] for s in o) for j in range(n)] for i in range(n)]
        ger, _ = coz(nor, [[sum(s[i] * F(y) for s, y in zip(o, b[0]))] for i in range(n)])
        if ger is None:
            return None if hata else "sütunlar bağımlı ama yanıt"
        k = kosul(nor) ** 0.5
        if hata:
            return None if k > 1e9 else f"koşul {k:.3g} ama ret"
        x = [F(v) * q for v, q in zip(oku(satir)[0], c)]
        en = max(abs(g[0]) for g in ger)
        fark = max(abs(p - g[0]) for p, g in zip(x, ger))
        izin = 1e-14 if k < 1e6 else 1e-7
        say["ekk"] = say.get("ekk", 0) + 1
        # Sağ taraf sütunlara dikse çözüm sıfıra yakındır: hata b'nin boyuna göre ölçülür.
        taban = max(en, F(max(map(abs, b[0]))) * F(1, 10**12))
        return None if fark <= taban * F(izin) else f"hata {float(fark / taban):.3g}, koşul {k:.3g}"
    if tur == "öz":
        d, v = oku(satir)
        boy = max(sum(abs(x) for x in s) for s in a)
        if any(x > y for x, y in zip(d, d[1:])):
            return "özdeğerler sıralı değil"
        for j in range(n):
            for i in range(n):
                k = sum(F(a[i][t]) * F(v[t][j]) for t in range(n)) - F(d[j]) * F(v[i][j])
                if abs(k) > F(boy) * F(1, 10**13):
                    return f"a·v - λ·v = {float(k)}, boy {boy}"
                k = sum(F(v[t][i]) * F(v[t][j]) for t in range(n)) - (i == j)
                if abs(k) > F(1, 10**13):
                    return f"vektörler dik değil: {float(k)}"
        return None
    m = len(a)
    f = lambda o: [[o(x, y) for x, y in zip(s, t)] for s, t in zip(a, b)]
    carp = [[0.0] * m for _ in range(m)]
    for i in range(m):
        for t in range(n):
            for j in range(m):
                carp[i][j] += a[i][t] * b[j][t]
    vek = []
    for s in a:
        t = 0.0
        for x, y in zip(s, b[0]):
            t += x * y
        vek.append(t)
    bek = [carp, f(lambda x, y: x + y), f(lambda x, y: x - y), [[x * b[0][0] for x in s] for s in a], vek, [s[0] for s in a], a[0]]
    return None if repr(oku(satir)) == repr(bek) else "hesap farklı"


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 3000
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    r = random.Random(tohum)
    isler = [vaka(r) for _ in range(n)]
    girdi = "\n".join(yaz(*i) for i in isler) + "\n"
    say, fark = {}, 0
    with tempfile.TemporaryDirectory() as t:
        Path(t, "m.ent").write_text(BAS, encoding="utf-8")
        kos = lambda *k: subprocess.run(k, input=girdi, capture_output=True, text=True, cwd=t, timeout=300)
        vm = kos(EXE, "m.ent")
        d = kos(EXE, "derle", "m.ent", "-o", "m")
        if vm.returncode or d.returncode:
            sys.exit(vm.stderr[-1500:] + d.stderr[-1500:])
        yerel = kos("./m")
    a, b = vm.stdout.splitlines(), yerel.stdout.splitlines()
    if vm.stdout != yerel.stdout:
        fark += 1
        print("sanal makine ile yerel ayrı:", next((x for x in zip(a, b) if x[0] != x[1]), (len(a), len(b), yerel.stderr[-300:])))
    if len(a) != n:
        sys.exit(f"{n} vakaya {len(a)} yanıt")
    for i, s in zip(isler, a):
        say[i[0]] = say.get(i[0], 0) + 1
        if h := denetle(*i, s, say):
            fark += 1
            if fark <= 8:
                print(f"{h}\n  {yaz(*i)[:600]}\n  {s[:300]}")
    print(f"tohum {tohum}: {n} vaka {say}, {fark} fark")
    return fark > 0


if __name__ == "__main__":
    sys.exit(main())
