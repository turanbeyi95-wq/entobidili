#!/usr/bin/env python3
"""Çalışma anı dışlayıcılığı (öneri 005, 4.4): rastgele programlar ↔ kuralın Python modeli, sanal makinede ve yerelde.

  python3 sinav/deney/odunc_bulanik.py <adet> <tohum>

Model derleyicinin çözümlemesini bilmez: her ödünç hep açık sayılır, küresele adıyla her erişim denetlenir. Böylece `erisim::loans`ın
atladığı bir çağrı da görünür.
"""
import copy
import os
import random
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

KOK = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
IKILI = os.environ.get("ENTOBI") or os.path.join(KOK, "target/release/entobi")

BAS = """yapı S
    x: tam
    e: dizi<tam>
    fonksiyon art(değiştir öz, f: fonksiyon())
        öz.x += 1
        f()
        öz.x += 1
    son
son
yapı K
    d: dizi<tam>
    b: tam
    s: S
son
arayüz Dönen
    fonksiyon dön(değiştir öz, f: fonksiyon())
son
yapı Teker uygula Dönen
    n: tam
    fonksiyon dön(değiştir öz, f: fonksiyon())
        öz.n += 1
        f()
        öz.n += 1
    son
son
değişken t = 1
değişken k = K([3, 1, 2], 5, S(7, [9, 8]))
değişken a: Dönen = Teker(0)
değişken kapalı = yanlış
"""
# Yer → (tipi, erişim yolu); indis yolu keser.
YER = {
    "t": ("tam", ("t",)), "k": ("K", ("k",)), "k.b": ("tam", ("k", "b")), "k.d": ("dizi<tam>", ("k", "d")),
    "k.d[0]": ("tam", ("k", "d")), "k.d[1]": ("tam", ("k", "d")), "k.s": ("S", ("k", "s")), "k.s.x": ("tam", ("k", "s", "x")),
    "k.s.e": ("dizi<tam>", ("k", "s", "e")), "k.s.e[0]": ("tam", ("k", "s", "e")), "a": ("Dönen", ("a",)),
}
ALT = {"tam": [("", "tam")], "dizi<tam>": [("", "dizi<tam>"), ("[0]", "tam")], "S": [("", "S"), (".x", "tam"), (".e", "dizi<tam>"), (".e[1]", "tam")],
       "K": [("", "K"), (".b", "tam"), (".d", "dizi<tam>"), (".s", "S"), (".s.x", "tam"), (".d[2]", "tam")]}


class Panik(Exception):
    pass


def uret(r):
    """Fonksiyonlar: (parametre tipi ya da None, hata verir mi, gövde). Gövde deyimleri demetlerdir; çağrılar yalnız ileriye."""
    n = r.randint(3, 6)
    tip = [r.choice([None, None, "tam", "dizi<tam>", "S", "K"]) for _ in range(n)]
    hata = [r.random() < 0.25 for _ in range(n)]
    tip[-1], hata[-1] = None, False
    fs = [(tip[i], hata[i], [d for _ in range(r.randint(1, 4)) if (d := deyim(r, i, n, tip, hata, tip[i], 0))]) for i in range(n)]
    ana = [d for _ in range(r.randint(3, 6)) if (d := deyim(r, -1, n, tip, hata, None, 1))]
    return fs, ana


def yer_sec(r, i, p, istenen=None):
    """(metin, tip): küresel ya da parametrenin (p) bir yeri."""
    hepsi = [(m, YER[m][0]) for m in YER if m != "a"]
    if p:
        hepsi += [("p" + ek, t) for ek, t in ALT[p]] * 3
    hepsi = [x for x in hepsi if istenen is None or x[1] == istenen]
    return r.choice(hepsi)


def cagri(r, i, n, tip, hata, p):
    j = r.randint(i + 1, n - 1)
    return ("çağır", j, yer_sec(r, i, p, tip[j])[0] if tip[j] else None, hata[j])


def sade(r, i, n, tip):
    """Parametresiz ve hatasız, ileride bir fonksiyon (değer olarak verilir)."""
    js = [j for j in range(i + 1, n) if tip[j] is None]
    return r.choice(js)


def deyim(r, i, n, tip, hata, p, derin):
    # Çalışmayan dal: çözümleme erişimi görür (ödünç işaretlenir), çalışma anında ihlal olmaz.
    if r.random() < 0.4:
        d = deyim(r, i, n, tip, hata, p, derin)
        return ("ölü", d) if r.random() < 0.75 else d
    z = r.random()
    if i == n - 1 or z < 0.35:
        m, t = yer_sec(r, i, p)
        if r.random() < 0.45:
            return ("yaz", m)
        if t == "tam":
            return (r.choice(["art", "ata"]), m, r.randint(2, 9))
        if t == "dizi<tam>":
            return ("ekle", m, r.randint(2, 9))
        return ("yaz", m)
    if z < 0.65:
        return cagri(r, i, n, tip, hata, p)
    uygun = [j for j in range(i + 1, n) if tip[j] is None and not hata[j]]
    f = r.choice(uygun)
    if z < 0.72:
        return ("yöntem", yer_sec(r, i, p, "S")[0], f)
    if z < 0.77:
        return ("arayüz", f)
    if z < 0.84:
        return ("sırala", yer_sec(r, i, p, "dizi<tam>")[0], yer_sec(r, i, None, "tam")[0])
    if derin:
        return (r.choice(["değer", "ad"]), f)
    # Gövdeler bağlanan ada (m) ve çağrılara dokunur; kabın kendisine doğrudan dokunmak derleme hatasıdır.
    ic = lambda ad: [("art", ad, r.randint(1, 5)) if r.random() < 0.5 else (r.choice(["değer", "ad"]), r.choice(uygun))
                     for _ in range(r.randint(1, 3))]
    if z < 0.92:
        return ("her", yer_sec(r, i, p, "dizi<tam>")[0], ic("m"))
    return ("bağla", yer_sec(r, i, p, "tam")[0], ic("m") + [("art", "m", 1)])


def yaz_govde(g, girinti, say):
    s, b = [], "    " * girinti
    for d in g:
        k = d[0]
        if k == "yaz":
            s.append(f'{b}yaz("{d[1]}", {d[1]})')
        elif k == "art":
            s.append(f"{b}{d[1]} += {d[2]}")
        elif k == "ata":
            s.append(f"{b}{d[1]} = {d[2]}")
        elif k == "ekle":
            s.append(f"{b}{d[1]}.ekle({d[2]})")
        elif k == "çağır":
            c = f"f{d[1]}({f'değiştir {d[2]}' if d[2] else ''})"
            if d[3]:
                say[0] += 1
                s += [f"{b}değişken r{say[0]} = {c} yakala _ => -1", f'{b}yaz("r", r{say[0]})']
            else:
                s.append(b + c)
        elif k == "yöntem":
            s.append(f"{b}{d[1]}.art(f{d[2]})")
        elif k == "arayüz":
            s.append(f"{b}a.dön(f{d[1]})")
        elif k == "değer":
            s.append(f"{b}çalıştır(f{d[1]})")
        elif k == "ad":
            say[0] += 1
            s += [f"{b}değişken h{say[0]} = f{d[1]}", f"{b}h{say[0]}()"]
        elif k == "ölü":
            s += [f"{b}eğer kapalı ise", *yaz_govde([d[1]], girinti + 1, say), f"{b}son"]
        elif k == "sırala":
            s += [f"{b}{d[1]}.sırala(fonksiyon(x: tam, y: tam) -> mantık", f"{b}    eğer {d[2]} == 123456 ise", f'{b}        yaz("olmaz")',
                  f"{b}    son", f"{b}    döndür x < y", f"{b}son)"]
        elif k == "her":
            s += [f"{b}her değiştir m {d[1]} içinde", *yaz_govde(d[2], girinti + 1, say), f"{b}son"]
        else:
            s += [f"{b}eğer doğru ise", f"{b}    değiştir m = {d[1]}", *yaz_govde(d[2], girinti + 1, say), f"{b}son"]
    return s


def metin(fs, ana):
    say = [0]
    s = [BAS, "fonksiyon çalıştır(f: fonksiyon())", "    f()", "son"]
    for i, (p, h, g) in enumerate(fs):
        s.append(f"fonksiyon f{i}({f'değiştir p: {p}' if p else ''}){' -> tam fırlatır SayıHatası' if h else ''}")
        s += yaz_govde(g, 1, say)
        if h:
            s.append(f'    döndür dene "{"x" if i % 2 else "4"}".tam()')
        s.append("son")
    s += yaz_govde(ana, 0, say)
    s.append("yaz(t, k, a)")
    return "\n".join(s) + "\n"


class Model:
    """Yer: (kök sözlüğü, anahtarlar). `p` ve `m` bir yerin adıdır; `p` üzerinden erişim denetlenmez, küresel ad denetlenir."""

    def __init__(self, fs):
        self.fs, self.acik, self.out = fs, [], []
        self.g = {"t": 1, "k": {"d": [3, 1, 2], "b": 5, "s": {"x": 7, "e": [9, 8]}}, "a": {"n": 0}}

    def coz(self, m, ad):
        """Metindeki yer → (anahtarlar, küreselse erişim yolu)."""
        bas = m.split(".")[0].split("[")[0]
        kalan = [p for p in m[len(bas):].replace("[", ".[").split(".") if p]
        kalan = [int(p[1:-1]) if p[0] == "[" else p for p in kalan]
        kok, yol = ad[bas] if bas in ad else ([bas], (bas,))
        if yol is not None:
            yol = list(yol)
            for p in kalan:
                if isinstance(p, int) or yol[-1] is None:
                    yol.append(None)
                    break
                yol.append(p)
            yol = tuple(yol)
        return kok + kalan, yol

    def bak(self, yol, ana):
        if yol is None or ana:
            return
        yol = self.kes(yol)
        for h in self.acik:
            k = min(len(h), len(yol))
            if h[:k] == yol[:k]:
                raise Panik(f"dışlayıcılık ihlali: '{'.'.join(h)}' şu anda başka bir yerde değiştiriliyor ('değiştir' erişimi sürüyor); "
                            f"buradan '{'.'.join(yol)}' kullanılamaz")

    @staticmethod
    def kes(yol):
        return yol[: yol.index(None)] if None in yol else yol

    def al(self, ks):
        x = self.g
        for k in ks:
            x = x[k]
        return x

    def koy(self, ks, v):
        self.al(ks[:-1])[ks[-1]] = v

    def odunc(self, yol, f):
        if yol is not None:
            self.acik.append(self.kes(yol))
        try:
            return f()
        finally:
            if yol is not None:
                self.acik.pop()

    def fonk(self, j, ks):
        p, h, g = self.fs[j]
        self.kos(g, {"p": (ks, None)} if p else {}, False)
        return -1 if j % 2 else 4

    def kos(self, govde, ad, ana):
        for d in govde:
            k = d[0]
            if k == "ölü":
                continue
            if k == "arayüz":
                self.bak(("a",), ana)

                def don():
                    self.g["a"]["n"] += 1
                    self.fonk(d[1], None)
                    self.g["a"]["n"] += 1

                self.odunc(("a",), don)
                continue
            if k in ("değer", "ad"):
                self.fonk(d[1], None)
                continue
            if k == "çağır" and d[2] is None:
                r = self.fonk(d[1], None)
                if d[3]:
                    self.out.append(f"r {r}")
                continue
            ks, yol = self.coz(d[2] if k == "çağır" else d[1], ad)
            if k != "bağla":
                self.bak(yol, ana)
            if k == "yaz":
                self.out.append(f"{d[1]} {goster(self.al(ks))}")
            elif k == "art":
                self.koy(ks, self.al(ks) + d[2])
            elif k == "ata":
                self.koy(ks, d[2])
            elif k == "ekle":
                self.al(ks).append(d[2])
            elif k == "çağır":
                r = self.odunc(yol, lambda: self.fonk(d[1], ks))
                if d[3]:
                    self.out.append(f"r {r}")
            elif k == "yöntem":

                def art():
                    self.al(ks)["x"] += 1
                    self.fonk(d[2], None)
                    self.al(ks)["x"] += 1

                self.odunc(yol, art)
            elif k == "sırala":
                if len(self.al(ks)) > 1:
                    self.odunc(yol, lambda: self.bak(self.coz(d[2], {})[1], False))
                self.al(ks).sort()
            elif k == "her":
                for i in range(len(self.al(ks))):
                    self.ic(d[2], ad, ks + [i], None if yol is None else (*self.kes(yol), None), ana)
            elif k == "bağla":
                self.ic(d[2], ad, ks, yol, ana)

    def ic(self, govde, ad, ks, yol, ana):
        for d in govde:
            if d[0] in ("değer", "ad"):
                self.odunc(yol, lambda: self.kos([d], ad, ana))
            else:
                self.kos([d], {**ad, "m": (ks, yol)}, ana)


def goster(x):
    if isinstance(x, list):
        return "[" + ", ".join(map(str, x)) + "]"
    if isinstance(x, dict):
        ad = {"d": "K", "x": "S", "n": "Teker"}[next(iter(x))]
        return f"{ad}({', '.join(f'{k}: {goster(v)}' for k, v in x.items())})"
    return str(x)


def bir(tohum):
    fs, ana = uret(random.Random(tohum))
    m, src = Model(copy.deepcopy(fs)), metin(fs, ana)
    try:
        m.kos(ana, {}, True)
        m.out.append(" ".join(goster(m.g[x]) for x in "tka"))
        want = (0, "\n".join(m.out) + "\n", "")
    except Panik as e:
        want = (101, "".join(x + "\n" for x in m.out), f"panik: {e}")
    with tempfile.TemporaryDirectory() as d:
        with open(d + "/p.ent", "w") as f:
            f.write(src)
        env = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}
        b = subprocess.run([IKILI, "derle", d + "/p.ent", "-o", d + "/p"], capture_output=True, text=True, timeout=30, env=env)
        if b.returncode:
            return tohum, src, "derlenmedi", b.stderr[:1500], want
        sonuc = []
        for ad, c in [("makine", [IKILI, d + "/p.ent"]), ("yerel", [d + "/p"])]:
            p = subprocess.run(c, capture_output=True, text=True, timeout=30)
            i = p.stderr.find("panik: ")
            hata = p.stderr[i:] if i >= 0 else ""
            sonuc.append(hata)
            if (p.returncode, p.stdout, hata.split("\n")[0]) != want:
                return tohum, src, ad, (p.returncode, p.stdout, p.stderr[-1200:]), want
        if sonuc[0] != sonuc[1]:
            return tohum, src, "ileti farklı", sonuc[1], sonuc[0]
    return tohum, src, "tamam" if want[0] == 0 else "ihlal", None, None


def main():
    adet, tohum = int(sys.argv[1]), int(sys.argv[2])
    say, kotu = {}, 0
    with ThreadPoolExecutor(6) as ex:
        for t, src, durum, got, want in ex.map(lambda i: bir(tohum * 1_000_003 + i), range(adet)):
            say[durum] = say.get(durum, 0) + 1
            if durum not in ("tamam", "ihlal"):
                kotu += 1
                if kotu <= 2:
                    print(f"--- tohum {t} {durum}\n{src[len(BAS):]}\nçıkan: {got}\nbeklenen: {want}")
    print(f"{adet} program: {say}")
    sys.exit(1 if kotu else 0)


main()
