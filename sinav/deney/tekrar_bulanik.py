#!/usr/bin/env python3
"""Yinelenen işin silinmesi (`src/yerel/tekrar.rs`): aynı öğeye, aynı alana art arda erişen kodda ikinci denetim, hesap ve okuma
silinir; araya giren her değişiklik bunu bozmalı. Programlar panik vermeyecek biçimde kurulur (sıralar hep dizinin içinde), böylece
bütün satırlar koşar: sırası değişen değişken, aynı öğeyi gösteren iki sıra, alanı yazan ve başlığı değiştiren atama, ekleme, çağrı,
kollar ve döngüler. Ölçüt sanal makine; her adımda bütün değerler yazılır.

    python3 sinav/deney/tekrar_bulanik.py [program sayısı] [tohum]     ENTOBI, IS=4, SAKLA=<klasör>
"""
import os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
EXE = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
N = 4  # bütün diziler en az bu kadar öğelidir; sıralar -N..N-1
BAS = """yapı P
    a: tam
    x: ondalık
    y: ondalık
    l: dizi<tam>
son
yapı S
    n: tam
    r: tam
    x: ondalık
    d: dizi<tam>
    ps: dizi<P>
son
fonksiyon büyüt(değiştir s: S, değiştir a: dizi<tam>, n: tam)
    her i 0..n içinde
        a.ekle(i)
        s.d.ekle(i)
    son
    s.n = (s.n + 1) % 4
    s.ps[0].x += 1.0
    s.ps[1].l = [9, 8, 7, 6, 5]
son
"""
IMZA = "değiştir a: dizi<tam>, değiştir b: dizi<ondalık>, değiştir w: dizi<mantık>, değiştir c: dizi<tam16>, değiştir m: dizi<dizi<tam>>, " \
       "değiştir ps: dizi<P>, değiştir s: S, q: dilim<tam>, p: tam, r: tam"


class Uret:
    def __init__(self, r):
        self.r = r
        self.kap = r.sample(["a", "b", "w", "c", "m", "ps", "yp", "s.d", "s.ps", "s", "y", "q"], r.randint(2, 4))
        # Az sayıda sıra: aynı sıra sık yinelensin. Değişkenler hep 0..N-1 içindedir.
        self.sira_ = r.sample(["i", "j", "p", "r", "s.n", "s.r", "i - 4", "3 - j", "(i + j) % 4", "(p * r + i) % 4", "0", "2", "-1"], r.randint(2, 4))

    def i(self):
        return self.r.choice(self.sira_)

    def tam(self):
        r, i = self.r, self.i()
        x = r.choice(self.kap)
        return {
            "b": f"b[{i}].tam()", "w": f"(eğer w[{i}] ise 1 yoksa 0 son)", "c": f"c[{i}].tam()", "m": r.choice([f"m[{i}][{self.i()}]", f"m[{i}].uzunluk()"]),
            "yp": r.choice([f"yp[{i}].a", f"yp[{i}].l[{self.i()}]"]), "ps": r.choice([f"ps[{i}].a", f"ps[{i}].l[{self.i()}]"]), "s.ps": r.choice([f"s.ps[{i}].a", f"s.ps[{i}].l[{self.i()}]"]),
            "s": r.choice(["s.n", "s.r", "s.d.uzunluk()"]),
        }.get(x, r.choice([f"{x}[{i}]"] * 5 + [f"{x}.uzunluk()"]))

    def ond(self):
        r, i = self.r, self.i()
        x = r.choice([k for k in self.kap if k in ("b", "ps", "yp", "s.ps", "s")] or ["b"])
        return {"b": f"b[{i}]", "s": "s.x"}.get(x, f"{x}[{i}].{r.choice('xy')}")

    def deger(self):
        r = self.r
        return "(" + r.choice([self.tam(), f"{self.tam()} + {self.tam()}", f"{self.tam()} * 3 - {self.tam()}", f"{self.i()} * 5", str(r.randint(-9, 9))]) + ") % 1000"

    def yaz(self):
        r, i, k = self.r, self.i(), self.deger()
        x = r.choice(self.kap)
        f = r.choice([self.ond(), f"{self.ond()} * 0.5 + 1.0", "2.5"])
        op = r.choice(["=", "=", "+="])
        ps = [f"{x}[{i}].x {op} {f}"] * 3 + [f"{x}[{i}].y {op} {f}", f"{x}[{i}].a = {k}", f"{x}[{i}].l[{self.i()}] = {k}", f"{x}[{i}].l = [1, 2, 3, {k}]",
                                             f"{x}[{i}] = {x}[{self.i()}]"]
        return {
            "b": f"b[{i}] {op} {f}", "w": r.choice([f"w[{i}] = değil w[{self.i()}]", f"w[{i}] = {k} > 3"]), "c": f"c[{i}] = ({k}).tam16()",
            "m": r.choice([f"m[{i}][{self.i()}] = {k}"] * 3 + [f"m[{i}] = [{k}, 1, 2, 3]", f"m[{i}] = m[{self.i()}]", f"m[{i}].ekle({k})"]),
            "ps": r.choice(ps), "yp": r.choice(ps), "s.ps": r.choice(ps), "q": f"t += q[{i}]",
            "s": r.choice([f"s.n = mod4({k})", f"s.r = mod4({k})", f"s.x {op} {f}", "s.d = [4, 5, 6, 7]", "s.ps = ps"]),
        }.get(x, r.choice([f"{x}[{i}] = {k}"] * 6 + [f"{x}.ekle({k})", f"{x} = [{k}, 3, 2, 1]"]))

    def deyim(self, der):
        r, g = self.r, "    " * (der + 1)
        z = r.random()
        if z < 0.30:
            return [g + f"t += {self.deger()}"]
        if z < 0.40:
            return [g + f"u += {self.ond()}"]
        if z < 0.72:
            return [g + self.yaz()]
        if z < 0.84:
            return [g + r.choice(["i = (i + 1) % 4", "j = (j + 3) % 4", "i = j", "j = mod4(t)", "i = 3 - i", f"i = mod4({self.tam()})"])]
        if z < 0.87:
            return [g + r.choice(["büyüt(değiştir s, değiştir a, 1)", 'yaz(t)', "t = mod4(t)"])]
        if der > 2:
            return [g + f"t -= {self.tam()}"]
        if z < 0.96:
            kos = r.choice([f"{self.tam()} > {self.tam()}", f"{self.ond()} < {self.ond()}", "i < j", "t % 2 == 0"])
            out = [g + f"eğer {kos} ise", *self.blok(der + 1, r.randint(1, 3))]
            if r.random() < 0.5:
                out += [g + "yoksa", *self.blok(der + 1, r.randint(1, 3))]
            return out + [g + "son"]
        k = f"z{der}{r.randrange(10**6)}"
        if r.random() < 0.5:
            return [g + f"her {k} 0..{r.randint(1, 4)} içinde", *self.blok(der + 1, r.randint(1, 4)), g + "son"]
        return [g + f"değişken {k} = 0", g + f"döngü {k} < {r.randint(1, 4)} iken", *self.blok(der + 1, r.randint(1, 4)), g + f"    {k} += 1", g + "son"]

    def blok(self, der, n):
        return [s for _ in range(n) for s in self.deyim(der)]

    def fonksiyon(self, ad):
        return "\n".join([f"fonksiyon {ad}({IMZA}) -> tam", "    değişken t = 0", "    değişken u = 0.5", "    değişken i = p", "    değişken j = r",
                          "    değişken y = [3, 1, 2, 0]", "    değişken yp = ps", *self.blok(0, self.r.randint(6, 16)), "    yaz(u.biçimle(3), i, j, y)", "    her z yp içinde\n        yaz(z.a, z.x.biçimle(3), z.y.biçimle(3), z.l)\n    son", "    döndür t", "son"])


def program(r):
    tam = lambda n=N: "[" + ", ".join(str(r.randint(-5, 9)) for _ in range(n)) + "]"
    ond = lambda: "[" + ", ".join(r.choice(["0.5", "1.0", "2.25", "-3.0"]) for _ in range(N)) + "]"
    ps = lambda: "[" + ", ".join(f"P({r.randint(0, 9)}, 1.5, -0.5, {tam()})" for _ in range(N)) + "]"
    out = [BAS + "fonksiyon mod4(n: tam) -> tam\n    döndür n % 4\nson"] + [Uret(r).fonksiyon(f"f{k}") for k in range(6)]
    out += [f"değişken a = {tam()}", f"değişken b = {ond()}", "değişken w = [doğru, yanlış, yanlış, doğru]", f"değişken c: dizi<tam16> = {tam()}",
            f"değişken m = [{', '.join(tam() for _ in range(N))}]", f"değişken ps = {ps()}", f"değişken s = S(1, 2, 0.25, {tam()}, {ps()})"]
    for k in range(18):
        out.append(f"yaz(f{k % 6}(değiştir a, değiştir b, değiştir w, değiştir c, değiştir m, değiştir ps, değiştir s, [5, 6, 7, 8], {r.randrange(4)}, {r.randrange(4)}))")
        out.append("yaz(a, w, c, m, s.n, s.r, s.d)\nyaz(b.dönüştür((x) => x.biçimle(3)), s.x.biçimle(3))")
        out.append("her x ps + s.ps içinde\n    yaz(x.a, x.x.biçimle(3), x.y.biçimle(3), x.l)\nson")
    return "\n".join(out) + "\n"


def dene(k):
    kod = program(random.Random(k))
    with tempfile.TemporaryDirectory(dir=os.environ.get("GECICI")) as t:
        f = Path(t) / "a.ent"
        f.write_text(kod, encoding="utf-8")
        ortam = {**os.environ, "ENTOBI_YEREL_DENETIM": "1", "ENTOBI_ISTATISTIK": "1"}
        d = subprocess.run([EXE, "derle", str(f), "-o", t + "/a"], capture_output=True, text=True, timeout=60, env=ortam)
        if d.returncode:
            return k, "red", d.stderr[-700:], kod, 0
        n = int(d.stderr.rpartition("silinen yineleme: ")[2].split()[0])
        m = subprocess.run([EXE, str(f)], capture_output=True, text=True, timeout=60)
        y = subprocess.run([t + "/a"], capture_output=True, text=True, timeout=60)
        temiz = lambda s: s[s.find("panik:"):] if "panik:" in s else ""
        a, b = (m.stdout, m.returncode, temiz(m.stderr)), (y.stdout, y.returncode, temiz(y.stderr))
        if a != b:
            ilk = next((f"satır {i}: {x} | {z}" for i, (x, z) in enumerate(zip(a[0].split("\n"), b[0].split("\n"))) if x != z), "")
            return k, "FARK", f"sanal makine {a[1]} {a[2][:300]}\nyerel        {b[1]} {b[2][:300]}\n{ilk[:300]}", kod, n
        return k, "panik" if m.returncode else "aynı", a[2][:200], kod, n


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 500
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    say, silinen, bulgu = {}, 0, []
    with ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        for k, durum, ayrinti, kod, s in h.map(dene, (tohum * 1_000_003 + i for i in range(n))):
            say[durum] = say.get(durum, 0) + 1
            silinen += s
            if durum in ("FARK", "red") or durum == "panik" and say["panik"] <= 2:
                bulgu.append((k, durum, ayrinti, kod))
    if os.environ.get("SAKLA"):
        for k, _, _, kod in bulgu:
            Path(os.environ["SAKLA"], f"{k}.ent").write_text(kod, encoding="utf-8")
    for k, durum, ayrinti, _ in bulgu[:5]:
        print(f"--- {k}: {durum}\n{ayrinti}")
    print(f"{n} program: {say}, silinen yineleme {silinen}")
    # Panik veren program koşmadan biter; çoğalırsa sınama boşa gider.
    return 1 if set(say) - {"aynı", "panik"} or say.get("panik", 0) * 10 > n else 0


if __name__ == "__main__":
    sys.exit(main())
