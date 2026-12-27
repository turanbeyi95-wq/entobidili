#!/usr/bin/env python3
"""Kesin para (öneri 036): rastgele hesaplar, sanal makine = yerel = model (sınırsız tam sayı ve kesir).

    python3 sinav/deney/para_bulanik.py 40000 <tohum>

Model sözleşmedir: çarp/böl sonucu, oranın yazılışının 15 anlamlı basamağıyla bulunan gerçek değere en yakın kuruştur (yarımda sıfırdan
uzağa); paylaştırın toplamı tutarın kendisidir. Her satırda bir ifade; taşan ya da kural dışı hesabın panik iletisi de karşılaştırılır.
"""
import os, random, subprocess, sys, tempfile
from decimal import ROUND_HALF_UP, Context, Decimal
from fractions import Fraction as F
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
E = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))
ALT, ÜST = -(1 << 63), (1 << 63) - 1


class Panik(Exception):
    pass


def sığ(k):
    if not ALT <= k <= ÜST:
        raise Panik("taş")
    return k


def yakın(q):
    a = abs(q)
    k = (2 * a.numerator + a.denominator) // (2 * a.denominator)
    return -k if q < 0 else k


def oku15(r):
    return F(Decimal(repr(r)).normalize(Context(prec=15, rounding=ROUND_HALF_UP)))


def yaz(k):
    a = abs(k)
    return f"{'-' if k < 0 else ''}{a // 100}.{a % 100:02}"


def yerel(k):
    a = abs(k)
    return f"{'-' if k < 0 else ''}{a // 100:,}".replace(",", ".") + f",{a % 100:02} TL"


def çarp(k, r):
    return sığ(yakın(k * oku15(r)))


def böl(k, r):
    q = F(r) if isinstance(r, int) else oku15(r)
    if q == 0:
        raise Panik("sıfıra")
    return sığ(yakın(k / q))


def paylaştır(k, w):
    if min(w) < 0:
        raise Panik("eksi olamaz")
    t = sum(w)
    if t == 0:
        raise Panik("toplamı sıfır")
    if t > ÜST:
        raise Panik("sayı taşması" if t >= 1 << 64 else "çok büyük")
    a, s = abs(k), -1 if k < 0 else 1
    q = [a * x // t for x in w]
    sıra = sorted(range(len(w)), key=lambda i: (-(a * w[i] % t), i))
    for i in sıra[: a - sum(q)]:
        q[i] += 1
    # Sözleşme, modelin kendisinde.
    assert sum(q) == a and all(abs(F(a * x, t) - y) < 1 and (x or not y) for x, y in zip(w, q))
    return [s * x for x in q]


class Üret:
    def __init__(self, r):
        self.r = r

    def tutar(self):
        r = self.r
        k = r.random()
        if k < 0.45:
            v = r.randrange(0, 10 ** r.randrange(1, 8))
        elif k < 0.6:
            v = r.choice([0, 1, 5, 50, 99, 100, 101, 1000, 10**6])
        elif k < 0.85:
            v = r.randrange(0, 1 << r.randrange(1, 64))
        else:
            v = r.choice([ÜST, ÜST - 1, 1 << 62, 1 << 53, (1 << 53) + 1, 1 << 32, ÜST // 3])
        return -v if r.random() < 0.3 else v

    def para(self, k):
        # Yazılabilen sabit ya da kuruştan kurma; en küçük tam yazılamaz.
        if abs(k) < 1 << 50 and self.r.random() < 0.6:
            return f"({yaz(k)}<TL>)" if k < 0 else yaz(k) + "<TL>"
        return f"({k} * 0.01<TL>)" if k > ALT else "((-9223372036854775807 - 1) * 0.01<TL>)"

    def oran(self):
        """(Entobi yazımı, ondalık)"""
        r = self.r
        k = r.random()
        if k < 0.35:
            x = r.choice([1, 8, 10, 18, 20, 5, 15, 35, 50, 118, 120, 101, 33, 66, 99, 25]) / 100
        elif k < 0.6:
            x = r.randrange(0, 10**6) / 10 ** r.randrange(0, 7)
        elif k < 0.75:
            a, b = r.randrange(1, 200), r.randrange(1, 200)
            c = r.choice("+-*/")
            x = {"+": a / 100 + b / 100, "-": a / 100 - b / 100, "*": a / 100 * (b / 100), "/": a / b}[c]
        elif k < 0.9:
            x = float(f"{r.randrange(1, 10**r.randrange(1, 18))}e{r.randrange(-40, 25)}")
        else:
            x = r.choice([0.0, -0.0, 1e300, 1e-300, 5e-324, 1.7976931348623157e308, 1.8446744073709552e19, 9.223372036854776e18, 1e15, 999999999999999.0, 1e22, 1e34, 1e-34, 1e-19, 1e-18, 0.5])
        if r.random() < 0.2:
            x = -x
        s = repr(x)
        if "." not in s:
            s = s.replace("e", ".0e") if "e" in s else s + ".0"
        return (f"({s})" if x < 0 or s[0] == "-" else s), x

    def ağırlık(self):
        r = self.r
        n = r.randrange(1, 9)
        k = r.random()
        if k < 0.4:
            return [r.randrange(0, 5) for _ in range(n)]
        if k < 0.85:
            return [r.randrange(0, 10 ** r.randrange(1, 8)) for _ in range(n)]
        w = [r.randrange(0, 1 << r.randrange(1, 64)) for _ in range(n)]
        if r.random() < 0.2:
            w[r.randrange(n)] = -r.randrange(1, 9)
        return w

    def satır(self):
        """(ifade, beklenen metin ya da Panik)"""
        r, a, b = self.r, self.tutar(), self.tutar()
        P, L = self.para, lambda ks: "[" + ", ".join(yaz(k) + " TL" for k in ks) + "]"
        t = r.randrange(17)
        tl = lambda k: yaz(sığ(k)) + " TL"
        if t == 0:
            c = r.choice("+-")
            return f"{P(a)} {c} {P(b)}", lambda: tl(a + b if c == "+" else a - b)
        if t == 1:
            n = r.choice([0, 1, 2, 3, 12, -1, r.randrange(-(10**6), 10**6), self.tutar()])
            n = max(n, ALT + 1)
            ns = f"({n})" if n < 0 else str(n)
            return (f"{P(a)} * {ns}" if r.random() < 0.5 else f"{ns} * {P(a)}"), lambda: tl(a * n)
        if t == 2:
            def kalan():
                if b == 0:
                    raise Panik("ıfıra")
                return tl(a % b)
            return f"{P(a)} % {P(b)}", kalan
        if t == 3:
            c = r.choice(["<", "<=", ">", ">=", "==", "!="])
            b = r.choice([a, b])
            return f"{P(a)} {c} {P(b)}", lambda: "doğru" if eval(f"{a} {c} {b}") else "yanlış"
        if t in (4, 5, 6):
            s, x = self.oran()
            return f"{P(a)}.çarp({s})", lambda: tl(çarp(a, x))
        if t in (7, 8):
            s, x = self.oran()
            return f"{P(a)}.böl({s})", lambda: tl(böl(a, x))
        if t == 9:
            n = max(r.choice([1, 2, 3, 7, 12, 0, -3, self.tutar()]), ALT + 1)
            return f"{P(a)}.böl({n})", lambda: tl(böl(a, n))
        if t == 10:
            n = r.choice([1, 2, 3, 4, 7, 12, r.randrange(1, 40), 0, -2])

            def eşit():
                if n < 1:
                    raise Panik("en az 1")
                return L(paylaştır(a, [1] * n))

            return f"{P(a)}.paylaştır({n})", eşit
        if t in (11, 12):
            w = self.ağırlık()
            if r.random() < 0.3:
                return f"{P(a)}.paylaştır([{', '.join(P(x) for x in w)}])", lambda: L(paylaştır(a, w))
            return f"{P(a)}.paylaştır({w})", lambda: L(paylaştır(a, w))
        if t == 13:
            return f"{P(a)}.yerelBiçim() + \" {{{P(a)}}}\" + {P(a)}.metin()", lambda: f"{yerel(a)} {yaz(a)} TL{yaz(a)} TL"
        if t == 14:
            m = r.choice([yaz(a), yaz(a) + " TL", f" {yaz(a)}TL ", yaz(a) + "00", yaz(a) + "1", str(a), yaz(a)[:-1], yaz(a)[:-2], f"+{abs(a)}", f"{a * 10}", ".5", "", "TL", "-", "5,5", "1.250", "1,2.3", "1.2.3", "0" * 30 + "7", "1e2"])
            return f'okuYaz("{m}")', lambda: oku(m)
        if t == 15:
            ks = [r.choice([a, b, self.tutar() % 10000]) for _ in range(r.randrange(1, 7))]
            y = r.choice(["toplam", "enBüyük", "enKüçük", "sıralı"])
            ps = "[" + ", ".join(map(P, ks)) + "]"
            if y == "sıralı":
                return f"sıralı({ps})", lambda: L(sorted(ks))

            # Ara toplam taşsa da sonuç sığıyorsa verilir.
            return f"{ps}.{y}()", lambda: tl({"toplam": sum, "enBüyük": max, "enKüçük": min}[y](ks))
        x, y = sorted((a, b)) if r.random() < 0.5 else (a, b)
        return (
            f'"{{enBüyük({P(x)}, {P(y)})}} {{enKüçük({P(x)}, {P(y)})}} {{{P(x)}.kuruş()}} {{[{P(x)}: 1, {P(y)}: 2].al({P(x)}) ?? 0}}"',
            lambda: f"{tl(max(x, y))} {tl(min(x, y))} {x} {2 if x == y else 1}",
        )


def oku(m):
    y = m.strip()
    if y.endswith("TL"):
        y = y[:-2].strip()
    if not y:
        return "Boş"
    g = y[1:] if y[0] in "+-" else y
    tam, nokta, kesir = g.replace(",", ".", 1).partition(".")
    if not tam or not (tam + kesir).isascii() or not (tam + (kesir or "0")).isdigit() or nokta and not kesir or len(kesir) > 2:
        return "Geçersiz"
    k = int(tam + (kesir + "00")[:2]) * (-1 if y[0] == "-" else 1)
    return yaz(k) + " TL" if ALT <= k <= ÜST else "Taşma"


BAŞ = """
fonksiyon okuYaz(m: metin) -> metin
    eşle m.para()
        Tamam(p) => döndür "{p}"
        Hatalı(h) => döndür eşle h
            Boş => "Boş"
            Geçersiz(_, _) => "Geçersiz"
            Taşma(_) => "Taşma"
        son
    son
son
fonksiyon sıralı(d: dizi<para>) -> dizi<para>
    değişken r = d
    r.sırala()
    döndür r
son
"""


def dosya(satırlar):
    # Her satır kendi görevinde: panik öteki satırları durdurmaz.
    s = BAŞ
    for i, (x, _) in enumerate(satırlar):
        s += f"fonksiyon s{i}() -> metin\n    döndür \"{{{x}}}\"\nson\n" if '"' not in x else f"fonksiyon s{i}() -> metin\n    döndür {x}\nson\n"
    return s


def koş(komut, ortam=None):
    return subprocess.run(komut, capture_output=True, text=True, timeout=300, env=ortam)


def sına(iş):
    tohum, n = iş
    ü = Üret(random.Random(tohum))
    satırlar = [ü.satır() for _ in range(n)]
    bek = []
    for x, f in satırlar:
        try:
            bek.append(f())
        except Panik as p:
            bek.append(p)
    iyi = [i for i, b in enumerate(bek) if not isinstance(b, Panik)]
    kötü = [i for i, b in enumerate(bek) if isinstance(b, Panik)][:6]
    fark = []
    with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as k:
        def yolda(ad, ana, sıra):
            p = Path(k) / f"{ad}.ent"
            p.write_text(dosya(satırlar) + "\n".join(f"yaz(s{i}())" for i in ana) + "\n")
            sm = koş([E, str(p)])
            d = koş([E, "derle", str(p), "-o", str(p) + ".y"])
            ye = koş([str(p) + ".y"]) if d.returncode == 0 else d
            for yol, r in (("sanal makine", sm), ("yerel", ye)):
                sıra(yol, r)

        def hepsi(yol, r):
            o = r.stdout.split("\n")
            for j, i in enumerate(iyi):
                if j >= len(o) or o[j] != bek[i]:
                    fark.append((yol, satırlar[i][0], bek[i], (o[j] if j < len(o) else "") + r.stderr[:400]))
                    break

        yolda("a", iyi, hepsi)
        for i in kötü:
            def biri(yol, r):
                if r.returncode == 0 or str(bek[i]) not in r.stderr:
                    fark.append((yol, satırlar[i][0], f"panik: {bek[i]}", r.stdout[:200] + r.stderr[:400]))
            yolda(f"p{i}", [i], biri)
    return len(iyi), len(kötü), fark


def main():
    from concurrent.futures import ThreadPoolExecutor

    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    parça = 400
    with ThreadPoolExecutor(int(os.environ.get("IS", os.cpu_count() or 4))) as h:
        r = list(h.map(sına, [(tohum * 100003 + i, parça) for i in range(max(1, n // parça))]))
    fark = [f for x in r for f in x[2]]
    print(f"{sum(x[0] for x in r)} hesap, {sum(x[1] for x in r)} panik, iki yolda: {len(fark)} fark")
    for f in fark[: int(os.environ.get("GOSTER", 8))]:
        print("---", *f, sep="\n  ")
    sys.exit(bool(fark))


if __name__ == "__main__":
    main()
