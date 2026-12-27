#!/usr/bin/env python3
"""Sayaçlı döngünün hızlı kopyası (`src/yerel/dongu.rs`): denetimleri döngüden önce yapılıp gövdeden silinen döngü, silinmeyenle
aynı davranmalı. Rastgele döngüler ispatın dayandığı her yeri zorlar: sırası sınırın bir adım içinde ve dışında, 2^63'ün
kıyısında toplam, eksi sıra, döngüde değişen uzunluk, dizi başlığı, alan ve adım, aynı belleği gösterebilecek yazmalar, dilim,
iç içe dizi, koşullu okuma, erken çıkış. Ölçüt sanal makine: çıktı, panik iletisi ve satırı, çıkış kodu birebir aynı.

    python3 sinav/deney/dongu_bulanik.py [program sayısı] [tohum]     ENTOBI, IS=4, SAKLA=<klasör>

Yerel program denetim kipinde koşar. Sonda kaç döngünün hızlı kopyası çıktığı ve kaç programın panikle bittiği yazılır.
"""
import os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
EXE = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
UC = 9223372036854775807
BAS = """yapı K
    n: tam
son
yapı P
    a: tam
    x: ondalık
    l: dizi<tam>
son
yapı N
    n: tam
    x: ondalık
    d: dizi<tam>
    e: dizi<ondalık>
    k: K
son
"""
PARAM = [
    ("değiştir s: N", "s"), ("değiştir a: dizi<tam>", "a"), ("değiştir b: dizi<ondalık>", "b"), ("değiştir m: dizi<dizi<tam>>", "m"),
    ("değiştir c: dizi<bayt>", "c"), ("değiştir ks: dizi<K>", "ks"), ("değiştir ps: dizi<P>", "ps"), ("değiştir q: dilim<tam>", "q"), ("değiştir w: dizi<mantık>", "w"),
]


class Uret:
    def __init__(self, r):
        self.r = r
        # Bir döngüde az sayıda kap kullanılır: aynı başlığa yazan ve okuyan komutlar sık buluşsun.
        self.kap = r.sample(["a", "b", "m", "c", "ks", "ps", "q", "s.d", "s.e", "s", "y", "w"], r.randint(2, 5))
        self.ad = 0
        # `döngü … iken` döngüsünde artış; `her`de boş.
        self.artis = ""

    def sira(self, der=0):
        r = self.r
        k = r.choice([0, 1, 1, 2, 3])
        z = r.random()
        if z < 0.30:
            return "i"
        if z < 0.62:
            return r.choice([f"i + {k}", f"i - {k}", "i + p", "p + i", "i - p", "p * r + i", "i + p * r", "i + p - r", "i + p + r", "(i + 1) - p", "r * s.n + i", "i + s.n"])
        if z < 0.75:
            return r.choice(["p", str(k), "r", "p * r", "s.n", "s.k.n", f"p + {k}", "0 - 1"])
        if z < 0.765:
            return f"i + {UC - k}"
        if z < 0.93 or der > 1:
            return r.choice(["i % 3", "i * 2", "r - i", "hi - i", "hi - 1 - i", "i / 2", "t % 4", "i * p"])
        return f"{self.tam(der + 2)} % 3"

    def tam(self, der=0):
        r = self.r
        if r.random() < 0.3:
            return r.choice(["i", "p", "r", "t", "s.n", "s.k.n", "1", "3", "p * r", "i * p", "i + p", "hi", str(UC - 2) if r.random() < 0.2 else "2", "s.n * p"])
        x = r.choice([k for k in self.kap if k not in ("b", "s.e")] or ["a"])
        i = self.sira(der + 1)
        return {
            "m": f"m[{i}][{self.sira(der + 1)}]", "ks": f"ks[{i}].n", "ps": r.choice([f"ps[{i}].a", f"ps[{i}].l[{self.sira(der + 1)}]"]),
            "s": r.choice(["s.n", "s.k.n", "s.d.uzunluk()"]), "c": f"c[{i}].tam()",
            "w": f"(eğer w[{i}] ise 1 yoksa 0 son)",
        }.get(x, f"{x}[{i}]")

    def ondalik(self):
        r = self.r
        x = r.choice([k for k in self.kap if k in ("b", "s.e", "ps", "s")] or ["b"])
        i = self.sira()
        return {"ps": f"ps[{i}].x", "s": r.choice(["s.x", "u"])}.get(x, f"{x}[{i}]")

    def deyim(self, der=0):
        r = self.r
        z = r.random()
        if z < 0.13 and der < 2:
            kos = r.choice([f"{self.tam()} > {self.tam()}", f"{self.ondalik()} < {self.ondalik()}", "i % 2 == 0", "p > r", "i > 0", "i + 1 < hi"])
            g = self.govde(der + 1, r.randint(1, 2))
            if r.random() < 0.3:
                c = r.choice(["devam", "dur", "döndür t"] if self.artis[-1:] in ("", "1", "2", "3") else ["dur", "döndür t"])
                g += ["    " * (der + 3) + x for x in ([self.artis] if c == "devam" and self.artis else []) + [c]]
            return [f"eğer {kos} ise", *g, "    " * (der + 2) + "son"]
        if z < 0.18:
            self.ad += 1
            return [f"sabit v{self.ad} = {self.tam()}", "    " * (der + 2) + f"t += v{self.ad} % 1000"]
        if z < 0.38:
            return [f"t += {self.tam()}" + r.choice([" % 1000", " % 1000", " % 1000", ""])]
        if z < 0.48:
            return [f"u += {self.ondalik()}"]
        x = r.choice(self.kap)
        i = self.sira()
        op = r.choice(["=", "=", "+="])
        k = self.tam() + r.choice(["", " % 5", " % 5", " % 5"])
        f = r.choice([self.ondalik(), f"{self.ondalik()} * 0.5", "1.5"])
        return [{
            "m": f"m[{i}][{self.sira()}] {op} {k}", "ks": r.choice([f"ks[{i}].n {op} {k}", f"ks[{i}] = ks[{self.sira()}]", f"ks[{i}] = s.k"]),
            "ps": r.choice([f"ps[{i}].x {op} {f}", f"ps[{i}].a {op} {k}", f"ps[{i}].l[{self.sira()}] {op} {k}"]),
            "s": r.choice([f"s.n = ({k}) % 4", f"s.x {op} {f}", f"s.k.n = ({k}) % 4", f"s.k = ks[{i}]"]),
            "c": f"c[{i}] = (({k}) & 0x7f).bayt()", "b": f"b[{i}] {op} {f}",
            "w": r.choice([f"w[{i}] = değil w[{self.sira()}]", f"w[{i}] = {k} > 1", f"w[{i}] = doğru"]), "s.e": f"s.e[{i}] {op} {f}",
        }.get(x, f"{x}[{i}] {op} {k}")]

    def govde(self, der, n):
        return ["    " * (der + 2) + s for _ in range(n) for s in ["\n".join(self.deyim(der))]]

    def fonksiyon(self, ad):
        r = self.r
        son = r.choice(["hi", "hi", "hi", "a.uzunluk()", "s.n", "b.uzunluk()", "q.uzunluk()", "4"])
        bas = r.choice(["lo", "lo", "0", "0", "1", "p"])
        out = [f"fonksiyon {ad}({', '.join(p for p, _ in PARAM)}, p: tam, r: tam, lo: tam, hi: tam) -> tam", "    değişken t = 0", "    değişken u = 0.0",
               "    değişken y = [3, 1, 2, 0, 5]"]
        # Bozulmuş bir sınır milyarlarca tur demek olmasın.
        out += [f"    eğer {son} / 2 - {bas} / 2 > 20 ise", "        döndür 0", "    son"]
        z = r.random()
        if z < 0.45:
            # Sayaçlı `döngü … iken`: artış sabit, değişmeyen ya da döngüde değişen; sınama iki yönde.
            adim = r.choice(["1", "1", "1", "2", "3", "r", "r", "p", "s.n"])
            self.artis = f"i += {adim}"
            govde = self.govde(0, r.randint(1, 5))
            sinir = [] if adim.isdigit() else ["        tur += 1", "        eğer tur > 40 ise", "            dur", "        son"]
            kos = r.choice([f"i < {son}", f"i < {son}", f"i <= {son}", f"{son} > i", f"{son} >= i"])
            out += ["    değişken tur = 0"] * bool(sinir) + [f"    değişken i = {bas}", f"    döngü {kos} iken"] + govde + sinir
            out += [f"        {self.artis}", "    son", "    yaz(i)"]
        elif z < 0.6:
            out += [f"    her i {bas}..={son} içinde"] + self.govde(0, r.randint(1, 5)) + ["    son"]
        elif z < 0.75:
            out += ["    her j 0..2 içinde", f"        t += j", f"        her i {bas}..{son} içinde"]
            out += ["    " + "\n    ".join(x.split("\n")) for x in self.govde(1, r.randint(1, 4))] + ["        son", "    son"]
        else:
            out += [f"    her i {bas}..{son} içinde"] + self.govde(0, r.randint(1, 5)) + ["    son"]
        return "\n".join(out + ["    yaz(u, y)", "    döndür t", "son"])


def program(r):
    fs = [Uret(r).fonksiyon(f"f{i}") for i in range(3)]
    tam = lambda n: "[" + ", ".join(str(r.choice([0, 1, 2, 3, 4, 7, -1])) for _ in range(n)) + "]"
    ond = lambda n: "[" + ", ".join(r.choice(["0.5", "1.0", "2.25", "-3.0"]) for _ in range(n)) + "]"
    n = r.randint(9, 14)
    out = [
        f"değişken s = N({r.randint(0, 4)}, 1.5, {tam(n)}, {ond(n)}, K({r.randint(0, 3)}))",
        f"değişken a = {tam(n)}", f"değişken b = {ond(n)}", f"değişken m = [{', '.join(tam(r.randint(7, n)) for _ in range(r.randint(7, 9)))}]",
        f"değişken c: dizi<bayt> = [{', '.join(str(r.randint(0, 255)) for _ in range(n))}]",
        f"değişken ks = [{', '.join(f'K({r.randint(0, 5)})' for _ in range(r.randint(7, n)))}]",
        f"değişken ps = [{', '.join(f'P({r.randint(0, 5)}, 0.5, {tam(8)})' for _ in range(r.randint(7, n)))}]",
        f"değişken z = {tam(n + 2)}", f"değişken w = [{', '.join(r.choice(['doğru', 'yanlış']) for _ in range(n))}]",
    ]
    for k in range(12):
        uc = k > 6 and r.random() < 0.4
        lo = r.choice([UC - 3, -UC, -2, 2]) if uc and r.random() < 0.4 else r.choice([0, 0, 0, 1])
        hi = lo + r.randint(0, 4) if abs(lo) > 9 else r.choice([0, 1, 2, 3, 3, 4, 4, 4, n - 1, n])
        p = r.choice([UC, -UC, 1 << 62, -3, n]) if uc else r.choice([0, 0, 1, 1, 2])
        q = r.choice([UC, 2, -1, 1 << 40]) if uc else r.choice([0, 1, 1, 2])
        bas = r.randint(0, 2)
        out.append(f"yaz(f{r.randrange(3)}(değiştir s, değiştir a, değiştir b, değiştir m, değiştir c, değiştir ks, değiştir ps, "
                   f"değiştir z[{bas}..{r.randint(bas + 6, n + 2)}], değiştir w, {p}, {q}, {lo}, {min(hi, UC)}))")
        out.append("yaz(s.n, s.x, s.d, s.e, s.k.n, a, b, m, c, ks.dönüştür((x) => x.n), ps.dönüştür((x) => x.a), ps.dönüştür((x) => x.x), z, w)")
    return BAS + "\n".join(fs + out) + "\n"


def dene(k):
    kod = program(random.Random(k))
    with tempfile.TemporaryDirectory(dir=os.environ.get("GECICI")) as t:
        f = Path(t) / "a.ent"
        f.write_text(kod, encoding="utf-8")
        ortam = {**os.environ, "ENTOBI_YEREL_DENETIM": "1", "ENTOBI_ISTATISTIK": "1"}
        d = subprocess.run([EXE, "derle", str(f), "-o", t + "/a"], capture_output=True, text=True, timeout=60, env=ortam)
        if d.returncode:
            return k, "red" if "hata[" in d.stderr else "derlenmedi", d.stderr[-700:], kod, 0, 0
        hizli = int(d.stderr.rpartition("hızlı döngü: ")[2].split()[0])
        m = subprocess.run([EXE, str(f)], capture_output=True, text=True, timeout=60)
        y = subprocess.run([t + "/a"], capture_output=True, text=True, timeout=60)
        temiz = lambda s: s[s.find("panik:"):] if "panik:" in s else ""
        a, b = (m.stdout, m.returncode, temiz(m.stderr)), (y.stdout, y.returncode, temiz(y.stderr))
        if a != b:
            return k, "FARK", f"sanal makine {a[1]} {a[2][:300]}\nyerel        {b[1]} {b[2][:300]}\nçıktı {'aynı' if a[0] == b[0] else 'farklı'}", kod, hizli, 0
        return k, "aynı", "", kod, hizli, m.returncode != 0


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 1000
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    say, hizli, panik, bulgu = {}, 0, 0, []
    with ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        for k, durum, ayrinti, kod, hz, pn in h.map(dene, (tohum * 1_000_003 + i for i in range(n))):
            say[durum] = say.get(durum, 0) + 1
            hizli, panik = hizli + hz, panik + pn
            if durum != "aynı" and (durum != "red" or say["red"] <= 3):
                bulgu.append((k, durum, ayrinti, kod))
    if os.environ.get("SAKLA"):
        for k, _, _, kod in bulgu:
            Path(os.environ["SAKLA"], f"{k}.ent").write_text(kod, encoding="utf-8")
    for k, durum, ayrinti, _ in bulgu[:6]:
        print(f"--- {k}: {durum}\n{ayrinti}")
    print(f"{n} program: {say}, hızlı döngü {hizli}, panikle biten {panik}")
    return 1 if set(say) - {"aynı", "red"} or say.get("red", 0) * 5 > n else 0


if __name__ == "__main__":
    sys.exit(main())
