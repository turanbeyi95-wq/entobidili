#!/usr/bin/env python3
"""Sözleşme (öneri 008): `ister`, `sağlar`, `önce` ve `entobi sına`nın denemesi ↔ Python modeli.

python3 sinav/deney/sozlesme_bulanik.py 400 <tohum>    # rastgele sözleşmeli programlar
python3 sinav/deney/sozlesme_bulanik.py --boz  # on bilinen algoritma kendiliğinden bozulur: denemenin kaçını yakaladığı (kaçan 7, hepsi eşdeğer)
"""
import itertools
import os
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
IS = int(os.environ.get("IS", "4"))


def kos(*k, cwd):
    return subprocess.run(k, cwd=cwd, capture_output=True, text=True, timeout=60)


# ---------- rastgele programlar ----------
def ifade(r, adlar, d):
    """(Entobi yazımı, ad sözlüğünden değer üreten fonksiyon)"""
    if d == 0 or r.random() < 0.2:
        if r.random() < 0.7:
            ad, f = r.choice(adlar)
            return ad, f
        n = r.randint(-4, 9)
        return (f"({n})" if n < 0 else str(n)), lambda e: n
    a, x = ifade(r, adlar, d - 1)
    b, y = ifade(r, adlar, d - 1)
    k = r.randrange(7)
    if k == 6:
        n = r.randint(1, 5)
        return f"({a} / {n})", lambda e: x(e) // n
    if k == 5:
        c, z = kosul(r, adlar, d - 1)
        return f"(eğer {c} ise {a} yoksa {b} son)", lambda e: x(e) if z(e) else y(e)
    op = "+-*+-"[k]
    return f"({a} {op} {b})", {"+": lambda e: x(e) + y(e), "-": lambda e: x(e) - y(e), "*": lambda e: x(e) * y(e)}[op]


def kosul(r, adlar, d):
    a, x = ifade(r, adlar, d)
    b, y = ifade(r, adlar, max(0, d - 1))
    op = r.choice(["<", "<=", ">", ">=", "==", "!="])
    f = eval(f"lambda e: x(e) {op} y(e)", {"x": x, "y": y})
    m = f"{a} {op} {b}"
    if d > 0 and r.random() < 0.3:
        c, z = kosul(r, adlar, d - 1)
        if r.random() < 0.5:
            return f"({m} ve {c})", lambda e: f(e) and z(e)
        return f"({m} veya {c})", lambda e: f(e) or z(e)
    return f"({m})", f


def ad(n):
    return n, lambda e: e[n]


def program(r):
    """Fonksiyon `f(a, b[, değiştir d])`: (kaynak, model(a, b, d) → ("ister"|"söz"|"tamam", sonuç, d))"""
    kap = r.random() < 0.4
    P = [ad("a"), ad("b")] + ([("d[0]", lambda e: e["d"][0]), ("d[1]", lambda e: e["d"][1])] if kap else [])
    ister = [kosul(r, P, 1) for _ in range(r.randint(0, 2))]
    govde, deger = ifade(r, P, 2)
    erken = kosul(r, P, 1) if r.random() < 0.5 else None
    erken_deger = ifade(r, P, 1)
    yazma = ifade(r, P, 1)
    S = P + [("sonuç", lambda e: e["s"])] * 3
    if kap:
        S += [("önce(d[0])", lambda e: e["d0"][0]), ("önce(d)[1]", lambda e: e["d0"][1]), ("önce(d[1] + a)", lambda e: e["d0"][1] + e["a"])]
    # Çoğu söz doğrudur: gövdeden türetilir; ötekiler rastgele.
    soz = []
    if erken is None and not kap and r.random() < 0.6:
        soz.append((f"sonuç == {govde}", lambda e: e["s"] == deger(e)))
    if kap and r.random() < 0.6:
        soz.append(("d[0] == önce(d[0]) ve d.uzunluk() == önce(d.uzunluk())", lambda e: e["d"][0] == e["d0"][0]))
    soz += [kosul(r, S, 1) for _ in range(r.choice([0, 0, 1, 2]))]
    if not ister and not soz:
        soz = [("sonuç == sonuç + 0", lambda e: True)]
    L = [f"fonksiyon f(a: tam, b: tam{', değiştir d: dizi<tam, 2>' if kap else ''}) -> tam"]
    satir = [("ister", m) for m, _ in ister] + [("sağlar", m) for m, _ in soz]
    r.shuffle(satir)
    L += [f"    {k} {m}" for k, m in satir]
    if erken:
        L += [f"    eğer {erken[0]} ise", f"        sabit {r.choice(['b2', 'c'])} = 1", f"        döndür {erken_deger[0]}", "    son"]
    if kap:
        L += [f"    d[1] = {yazma[0]}"]
    L += [f"    döndür {govde}", "son"]

    def model(a, b, d):
        e = {"a": a, "b": b, "d": list(d), "d0": list(d)}
        if not all(f(e) for _, f in ister):
            return "ister", None, None
        if erken and erken[1](e):
            e["s"] = erken_deger[1](e)
        else:
            if kap:
                e["d"][1] = yazma[1](e)
            e["s"] = deger(e)
        return ("tamam" if all(f(e) for _, f in soz) else "söz"), e["s"], e["d"]

    return "\n".join(L) + "\n", kap, model


def dene(tohum):
    r = random.Random(tohum)
    kod, kap, model = program(r)
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as t:
        # 1. `ister` her çalışmada, sanal makinede ve yerelde; `sağlar` orada denetlenmez.
        giris = [(r.randint(-6, 6), r.randint(-6, 6), [r.randint(-6, 6), r.randint(-6, 6)]) for _ in range(12)]
        bek, son, satir = [], 0, []
        for i, (a, b, d) in enumerate(giris):
            tur, s, d2 = model(a, b, d)
            satir += [f"değişken d{i}: dizi<tam, 2> = {d}"] if kap else []
            satir.append(f"yaz(f({a}, {b}{f', değiştir d{i}' if kap else ''}){f', d{i}' if kap else ''})")
            if tur == "ister":
                son = 101
                break
            bek.append(f"{s} {d2}" if kap else str(s))
        Path(t, "a.ent").write_text(kod + "\n".join(satir) + "\n")
        v = kos(ENTOBI, "a.ent", cwd=t)
        y = kos(ENTOBI, "derle", "a.ent", "-o", "a", cwd=t)
        y = kos("./a", cwd=t) if y.returncode == 0 else y
        for ad_, x in (("sanal", v), ("yerel", y)):
            if x.returncode != son or x.stdout.split("\n")[:-1] != bek or son and "'f' çağrılamaz: ister" not in x.stderr:
                return f"{tohum} {ad_}: çıkış {x.returncode}, beklenen {son}\n{kod}{satir[-1]}\n{x.stdout[-200:]}{x.stderr[:500]}\nbeklenen {bek[-1:]}", "fark"
        # 2. Deneme: küçük girdilerde tutmayan söz varsa bulunmalı; bulunan girdi modelde de tutmamalı.
        Path(t, "s.ent").write_text(kod)
        x = kos(ENTOBI, "sına", "s.ent", cwd=t)
        D = [[p, q] for p in range(-3, 4) for q in range(-3, 4)] if kap else [[0, 0]]
        kume = [model(a, b, d)[0] for a, b, d in itertools.product(range(-4, 5), range(-4, 5), D)]
        m = re.search(r"✗ f\((-?\d+), (-?\d+)(?:, değiştir \[(-?\d+), (-?\d+)\])?\): (.*)", x.stdout)
        if m:
            d = [int(m[3]), int(m[4])] if kap else [0, 0]
            if model(int(m[1]), int(m[2]), d)[0] != "söz" or "sözünü tutmadı" not in m[5]:
                return f"{tohum}: yanlış örnek\n{kod}{x.stdout}", "fark"
            return None, "bozuk bulundu"
        # Kabul edilen girdilerin %2'sinden seyreğinde bozulan söz kaçabilir; ayrıca sayılır.
        az = "koşul dar" in x.stdout
        if not az and kume.count("söz") * 50 > kume.count("tamam") + kume.count("söz"):
            return f"{tohum}: kaçırdı ({kume.count('söz')}/{len(kume)})\n{kod}{x.stdout}{x.stderr[:300]}", "fark"
        if "✓ f" in x.stdout:
            return None, "tuttu" if "söz" not in kume else "seyrek kaçan"
        if "tamam" in kume and "sağlamadı" in x.stdout or "! f" not in x.stdout:
            return f"{tohum}: beklenmeyen çıktı\n{kod}{x.stdout}{x.stderr[:300]}", "fark"
        return None, "girdi yok"


# ---------- bozulan algoritmalar ----------
ALG = {
    "ikili arama": """fonksiyon ara(d: dizi<tam>, x: tam) -> tam?
    ister sıralıMı(d)
    sağlar eğer sonuç != yok ise d[sonuç] == x yoksa değil d.içerir(x) son
    değişken a = 0
    değişken b = d.uzunluk()
    döngü a < b iken
        sabit o = a + (b - a) / 2
        eğer d[o] == x ise
            döndür o
        son
        eğer d[o] < x ise
            a = o + 1
        yoksa
            b = o
        son
    son
    döndür yok
son
""",
    "tutar bölme": """fonksiyon böl(toplam: tam, kişi: tam) -> dizi<tam>
    ister kişi > 0 ve kişi < 1000
    ister toplam >= 0
    sağlar sonuç.toplam() == toplam ve sonuç.uzunluk() == kişi
    sağlar sonuç.enBüyük() - sonuç.enKüçük() <= 1
    değişken r: dizi<tam> = []
    sabit pay = toplam / kişi
    sabit artan = toplam % kişi
    her i 0..kişi içinde
        eğer i < artan ise
            r.ekle(pay + 1)
        yoksa
            r.ekle(pay)
        son
    son
    döndür r
son
""",
    "birleştirme": """fonksiyon birleştir(a: dizi<tam>, b: dizi<tam>) -> dizi<tam>
    ister sıralıMı(a) ve sıralıMı(b)
    sağlar sıralıMı(sonuç) ve aynıÖğeler(sonuç, a + b)
    değişken r: dizi<tam> = []
    değişken i = 0
    değişken j = 0
    döngü i < a.uzunluk() ve j < b.uzunluk() iken
        eğer a[i] <= b[j] ise
            r.ekle(a[i])
            i += 1
        yoksa
            r.ekle(b[j])
            j += 1
        son
    son
    döngü i < a.uzunluk() iken
        r.ekle(a[i])
        i += 1
    son
    döngü j < b.uzunluk() iken
        r.ekle(b[j])
        j += 1
    son
    döndür r
son
""",
    "ekleme sıralaması": """fonksiyon düzenle(değiştir d: dizi<tam>)
    sağlar sıralıMı(d) ve aynıÖğeler(d, önce(d))
    her i 1..d.uzunluk() içinde
        sabit x = d[i]
        değişken j = i
        döngü j > 0 ve d[j - 1] > x iken
            d[j] = d[j - 1]
            j -= 1
        son
        d[j] = x
    son
son
""",
    "ebob": """fonksiyon ortakBölen(a: tam, b: tam) -> tam
    ister a > 0 ve b > 0
    sağlar a % sonuç == 0 ve b % sonuç == 0
    sağlar (sonuç + 1..enKüçük(enKüçük(a, b), 300) + 1).hepsiMi((k) => a % k != 0 veya b % k != 0)
    değişken x = a
    değişken y = b
    döngü y != 0 iken
        sabit t = x % y
        x = y
        y = t
    son
    döndür x
son
""",
    "tekilleştirme": """fonksiyon tekil(d: dizi<tam>) -> dizi<tam>
    sağlar d.hepsiMi((x) => sonuç.içerir(x)) ve sonuç.hepsiMi((x) => d.içerir(x))
    sağlar (0..sonuç.uzunluk()).hepsiMi((i) => sonuç.bul(sonuç[i]) == i)
    değişken r: dizi<tam> = []
    her i 0..d.uzunluk() içinde
        değişken var = yanlış
        her j 0..i içinde
            eğer d[j] == d[i] ise
                var = doğru
            son
        son
        eğer değil var ise
            r.ekle(d[i])
        son
    son
    döndür r
son
""",
    "taban çevirme": """fonksiyon tabanda(n: tam, t: tam) -> dizi<tam>
    ister n >= 0 ve n < 1000000000
    ister t >= 2 ve t <= 36
    sağlar sonuç.hepsiMi((x) => x >= 0 ve x < t)
    sağlar sonuç.indirge(0, (a, x) => a * t + x) == n
    sağlar sonuç.uzunluk() == 1 veya sonuç[0] != 0
    değişken r: dizi<tam> = []
    değişken k = n
    döngü k >= t iken
        r.ekle(k % t)
        k = k / t
    son
    r.ekle(k)
    r.ters()
    döndür r
son
""",
    "tam karekök": """fonksiyon kök(n: tam) -> tam
    ister n >= 0 ve n < 1000000000
    sağlar sonuç * sonuç <= n ve (sonuç + 1) * (sonuç + 1) > n
    değişken a = 0
    değişken b = n + 1
    döngü b - a > 1 iken
        sabit o = (a + b) / 2
        eğer o * o <= n ise
            a = o
        yoksa
            b = o
        son
    son
    döndür a
son
""",
    "en büyük parça toplamı": """fonksiyon enİyi(d: dizi<tam>) -> tam
    ister d.uzunluk() > 0 ve d.hepsiMi((x) => x > -1000000 ve x < 1000000)
    sağlar d.enBüyük() <= sonuç
    sağlar sonuç == kaba(d)
    değişken son1 = d[0]
    değişken çok = d[0]
    her i 1..d.uzunluk() içinde
        son1 = enBüyük(d[i], son1 + d[i])
        eğer son1 > çok ise
            çok = son1
        son
    son
    döndür çok
son
""",
    "söz sayma": """fonksiyon sözSay(m: metin) -> tam
    sağlar sonuç == m.değiştir("\\n", " ").böl(" ").süz((p) => p != "").uzunluk()
    değişken n = 0
    değişken içinde1 = yanlış
    her h m içinde
        eğer h == " " veya h == "\\n" ise
            içinde1 = yanlış
        yoksa
            eğer değil içinde1 ise
                n += 1
            son
            içinde1 = doğru
        son
    son
    döndür n
son
""",
}
YARDIM = """fonksiyon sıralıMı(d: dizi<tam>) -> mantık
    döndür (1..d.uzunluk()).hepsiMi((i) => d[i - 1] <= d[i])
son
fonksiyon aynıÖğeler(a: dizi<tam>, b: dizi<tam>) -> mantık
    değişken x = a
    değişken y = b
    x.sırala()
    y.sırala()
    döndür x == y
son
fonksiyon kaba(d: dizi<tam>) -> tam
    değişken r = d[0]
    her i 0..d.uzunluk() içinde
        değişken t = 0
        her j i..d.uzunluk() içinde
            t += d[j]
            r = enBüyük(r, t)
        son
    son
    döndür r
son
"""
DEGIS = [(" < ", " <= "), (" <= ", " < "), (" > ", " >= "), (" >= ", " > "), (" == ", " != "), (" != ", " == "), (" + ", " - "), (" - ", " + "), (" * ", " + "), (" / ", " * "), (" % ", " / "),
         (" ve ", " veya "), (" veya ", " ve "), ("doğru", "yanlış"), ("yanlış", "doğru"), ("+= 1", "+= 2"), ("-= 1", "-= 2"), ("+=", "-=")]  # fmt: skip


def bozuklar(kod):
    L = kod.split("\n")
    for i, s in enumerate(L):
        if i == 0 or s.strip().startswith(("ister ", "sağlar ")) or not s.strip():
            continue
        for a, b in DEGIS:
            for m in re.finditer(re.escape(a), s):
                yield i, s[: m.start()] + b + s[m.end() :]
        for m in re.finditer(r"(?<![\w.])\d+(?![\w.])", s):
            for y in (int(m[0]) + 1, int(m[0]) - 1):
                yield i, f"{s[: m.start()]}{y}{s[m.end() :]}".replace(" -1..", " (-1)..")
        if re.match(r" +[\wçğıöşü\[\]. ]+(\+=|-=|=) ", s) and "değişken" not in s and "sabit" not in s or ".ekle(" in s:
            yield i, "    // silindi"


def boz_dene(a):
    ad_, i, s, kod = a
    L = kod.split("\n")
    L[i] = s
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as t:
        Path(t, "s.ent").write_text("\n".join(L) + YARDIM)
        x = kos(ENTOBI, "sına", "s.ent", cwd=t)
    if "derlenemedi" in x.stdout + x.stderr:
        return ad_, None, s.strip()
    # Hep süre sınırına takılan çağrı da yakalanmış sayılır: dönmeyen fonksiyon görünür yazılır.
    return ad_, "✗" in x.stdout or "hiçbir çağrı sona ulaşmadı" in x.stdout, f"{s.strip()}  ⇐  {kod.split(chr(10))[i].strip()}   {x.stdout.split(chr(10))[1].strip()[:90]}"


def boz():
    isler = []
    for ad_, kod in ALG.items():
        s = boz_dene((ad_, 0, kod.split("\n")[0], kod))
        assert s[1] is False, s
        isler += [(ad_, i, s, kod) for i, s in dict.fromkeys(bozuklar(kod))]
    say = {}
    with ThreadPoolExecutor(IS) as h:
        for ad_, y, s in h.map(boz_dene, isler):
            if y is None:
                continue
            k = say.setdefault(ad_, [0, 0])
            k[0] += y
            k[1] += 1
            if not y:
                print(f"KAÇTI {ad_}: {s}")
    for ad_, (y, n) in say.items():
        print(f"{ad_}: {y}/{n}")
    y, n = (sum(v[i] for v in say.values()) for i in (0, 1))
    print(f"toplam: {y}/{n}")
    # Kaçan 7'si davranışı değiştirmeyen değişikliktir (elle bakıldı, 27.12.2026).
    return n - y > 7


def main():
    if sys.argv[1] == "--boz":
        return boz()
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    say, kotu = {}, []
    with ThreadPoolExecutor(IS) as h:
        for hata, tur in h.map(dene, range(tohum * 100000, tohum * 100000 + n)):
            say[tur] = say.get(tur, 0) + 1
            if hata:
                kotu.append(hata)
    print("\n".join(kotu[:4]))
    print(f"{n} program: {say}")
    return bool(kotu)


if __name__ == "__main__":
    sys.exit(main())
