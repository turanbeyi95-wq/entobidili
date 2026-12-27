#!/usr/bin/env python3
"""Yalnız okunan yerel (`sabit y = tablo[k].alan`) yerel derlemede kopyalanmaz, kaynağından okunur (`erisim::Lends`). Rastgele
programlar tam bunu zorlar: kaynak, `y`nin son okunmasından önce ve sonra değişir (doğrudan, `değiştir` ile, çağrılan fonksiyonda,
fonksiyon değeriyle), ödünçten ödünç alınır, `y` döndürülür. Çıktı = Python'da her adın derin kopya olduğu model = sanal makine.

    python3 sinav/deney/okuma_bulanik.py [program sayısı] [tohum]     ENTOBI, IS=2, SAKLA=<klasör>

Yerel program denetim kipinde koşar: bırakılmış bellek zehirlidir, sızıntı çıkış 99'dur. Sonda kaç yerelin ödünç alındığı da yazılır.
"""
import os, random, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy as kopya
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
EXE = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
ALAN = {
    "Ic": [("ad", "metin"), ("d", "dizi<tam>"), ("h", "harita<metin, tam>")],
    "Orta": [("ic", "Ic"), ("l", "dizi<Ic>"), ("m", "harita<metin, Ic>"), ("s", "Ic?"), ("n", "tam")],
    "Dis": [("a", "Orta"), ("b", "Orta"), ("l", "dizi<Orta>"), ("t", "metin")],
}
BAS = "".join(f"yapı {y}\n" + "".join(f"    {a}: {t}\n" for a, t in fs) + "son\n" for y, fs in ALAN.items()) + """
fonksiyon ic(k: tam) -> Ic
    döndür Ic("ad{k}", [k, k + 1], ["a": k, "b": k * 2])
son
fonksiyon orta(k: tam) -> Orta
    döndür Orta(ic(k), [ic(k + 1), ic(k + 2)], ["a": ic(k + 3), "b": ic(k + 4)], eğer k % 2 == 0 ise ic(k + 5) yoksa yok son, k)
son
fonksiyon dis(k: tam) -> Dis
    döndür Dis(orta(k), orta(k + 1), [orta(k + 2), orta(k + 3)], "metin {k}")
son
değişken g = dis(50)
sabit S = dis(70)
fonksiyon bozIc(değiştir x: Ic)
    x.ad += "!"
    x.d = [x.d.uzunluk()]
    x.h = ["a": 1, "b": x.h["a"]]
son
fonksiyon bozOrta(değiştir x: Orta)
    bozIc(değiştir x.ic)
    x.l = [x.ic]
    x.m["a"] = ic(9)
    x.s = yok
    x.n += 1
son
fonksiyon bozG()
    bozOrta(değiştir g.a)
    g.l = [g.a]
    g.t = "g{g.a.n}"
son
fonksiyon bak(x: Ic, değiştir y: Orta) -> metin
    y.l = [ic(3)]
    y.ic.ad = "yeni"
    döndür "{x.ad} {x.d} {x.h}"
son
"""


class Y:
    def __init__(self, tip, **k):
        self.tip = tip
        self.__dict__.update(k)


def ic(k):
    return Y("Ic", ad=f"ad{k}", d=[k, k + 1], h={"a": k, "b": k * 2})


def orta(k):
    return Y("Orta", ic=ic(k), l=[ic(k + 1), ic(k + 2)], m={"a": ic(k + 3), "b": ic(k + 4)}, s=ic(k + 5) if k % 2 == 0 else None, n=k)


def dis(k):
    return Y("Dis", a=orta(k), b=orta(k + 1), l=[orta(k + 2), orta(k + 3)], t=f"metin {k}")


def boz_ic(x):
    x.ad += "!"
    x.d = [len(x.d)]
    x.h = {"a": 1, "b": x.h["a"]}


def boz_orta(x):
    boz_ic(x.ic)
    x.l = [kopya(x.ic)]
    x.m["a"] = ic(9)
    x.s = None
    x.n += 1


def boz_g(o):
    g = o["g"]
    boz_orta(g.a)
    g.l = [kopya(g.a)]
    g.t = f"g{g.a.n}"


def yazi(v, ic_=False):
    if v is None:
        return "yok"
    if isinstance(v, str):
        return f'"{v}"' if ic_ else v
    if isinstance(v, list):
        return "[" + ", ".join(yazi(x, True) for x in v) + "]"
    if isinstance(v, dict):
        return "[" + (", ".join(f'"{a}": {yazi(x, True)}' for a, x in v.items()) or ":") + "]"
    if isinstance(v, Y):
        return f"{v.tip}(" + ", ".join(f"{a}: {yazi(getattr(v, a), True)}" for a, _ in ALAN[v.tip]) + ")"
    return str(v)


class Don(Exception):
    pass


class Uret:
    """Her deyim (satırlar, koş(ortam)) çiftidir; ortam ad → değer, 'cikti' satırlar."""

    def __init__(s, r):
        s.r, s.no = r, 0

    def ad(s, k):
        s.no += 1
        return f"{k}{s.no}"

    def yer(s, kap, istenen=None, yazilir=False, kokler=None):
        """(metin, tip, al(ortam) → (kap, anahtar)); `kap`: [(ad, tip, yazılır mı)]."""
        r = s.r
        for _ in range(60):
            ad, tip, w = r.choice(kokler or kap)
            if yazilir and not w:
                continue
            m, adimlar = ad, []
            for _ in range(r.choice([0, 1, 1, 2, 2, 3, 4])):
                if tip in ALAN:
                    a, t = r.choice(ALAN[tip])
                    m, tip = f"{m}.{a}", t
                    adimlar.append(("alan", a))
                elif tip.startswith("dizi<"):
                    i = r.randrange(3)
                    # Diziler boş kalmaz; sıra uzunluğa göre.
                    m, tip = f"{m}[{i} % {m}.uzunluk()]", tip[5:-1]
                    adimlar.append(("sıra", i))
                elif tip.startswith("harita<"):
                    k = r.choice("ab")
                    m, tip = f'{m}["{k}"]', tip[14:-1]
                    adimlar.append(("anahtar", k))
                else:
                    break
            if tip == "tam" and istenen != "tam" and r.random() < 0.8 or istenen and tip != istenen:
                continue

            def al(o, ad=ad, adimlar=adimlar):
                k, a = o, ad
                for c, x in adimlar:
                    v = k[a] if not isinstance(k, Y) else getattr(k, a)
                    k, a = v, (x % len(v) if c == "sıra" else x)
                return k, a

            return m, tip, al
        return None

    @staticmethod
    def oku(al, o):
        k, a = al(o)
        return getattr(k, a) if isinstance(k, Y) else k[a]

    @staticmethod
    def koy(al, o, v):
        k, a = al(o)
        setattr(k, a, v) if isinstance(k, Y) else k.__setitem__(a, v)

    def deger(s, tip, kap):
        """O tipten bir değer: başka yerden okunan ya da yeni."""
        r = s.r
        y = s.yer(kap, tip) if r.random() < 0.5 else None
        if y:
            return y[0], lambda o: kopya(s.oku(y[2], o))
        k = r.randrange(9)
        return {
            "tam": (str(k), lambda o: k),
            "metin": (f'"m{k}"', lambda o: f"m{k}"),
            "dizi<tam>": (f"[{k}]", lambda o: [k]),
            "harita<metin, tam>": (f'["a": {k}, "b": 0]', lambda o: {"a": k, "b": 0}),
            "Ic": (f"ic({k})", lambda o: ic(k)),
            "Ic?": (f"ic({k})", lambda o: ic(k)),
            "dizi<Ic>": (f"[ic({k})]", lambda o: [ic(k)]),
            "harita<metin, Ic>": (f'["a": ic({k}), "b": ic(1)]', lambda o: {"a": ic(k), "b": ic(1)}),
            "Orta": (f"orta({k})", lambda o: orta(k)),
            "dizi<Orta>": (f"[orta({k})]", lambda o: [orta(k)]),
            "Dis": (f"dis({k})", lambda o: dis(k)),
        }[tip]

    def blok(s, kap, der, donus):
        kap, out = list(kap), []
        for _ in range(s.r.randrange(2, 8 if der == 0 else 5)):
            x = s.deyim(kap, der, donus)
            if x:
                out.append(x)

        def kos(o, out=out):
            for _, f in out:
                f(o)

        return [("    " + l) for ls, _ in out for l in ls] or ["    yaz(0)"], kos if out else lambda o: o["cikti"].append("0")

    def deyim(s, kap, der, donus):
        r = s.r
        t = r.random()
        if t < 0.08:
            # `al`: bulunursa içi okunur, bulunmazsa yok yazılır.
            y = s.yer(kap, r.choice(["harita<metin, Ic>", "harita<metin, tam>", "dizi<Ic>", "dizi<Orta>", "dizi<tam>"]))
            if not y:
                return None
            ad, k = s.ad("v"), r.choice("abz") if y[1][0] == "h" else r.randrange(3)
            ic_ = y[1][5:-1] if y[1][0] == "d" else y[1][14:-1]
            z = s.ad("y")
            b, f = s.blok([*kap, (z, ic_, False)], der + 1, donus)
            if ic_ == "Ic":
                # `yok` olsun olmasın bütün olarak da kopyalanır.
                kap.append((ad, "Ic?", False))

            def bul(o):
                v = s.oku(y[2], o)
                x = v.get(k) if isinstance(v, dict) else v[k] if k < len(v) else None
                o[ad] = kopya(x)
                if x is None:
                    o["cikti"].append("bulunamadı")
                else:
                    o[z] = kopya(x)
                    f(o)

            a = f'"{k}"' if isinstance(k, str) else k
            if r.random() < 0.5:
                # Daraltılmış ad doğrudan okunur: gövdede `z` yerine `ad`.
                b = [re.sub(rf"\b{z}\b", ad, l) for l in b]
                return [f"sabit {ad} = {y[0]}.al({a})", f"eğer {ad} != yok ise", *b, "yoksa", '    yaz("bulunamadı")', "son"], bul
            return [f"sabit {ad} = {y[0]}.al({a})", f"eğer {ad} != yok ise", f"    sabit {z} = {ad}", *b, "yoksa", '    yaz("bulunamadı")', "son"], bul
        if t < 0.34:
            # Ad: çoğu kez son adlardan (ödünçten ödünç).
            son = [x for x in kap if x[0][0] in "yx"][-3:]
            y = s.yer(kap, kokler=son if son and r.random() < 0.4 else None)
            if not y:
                return None
            w = r.random() < 0.12
            ad = s.ad("y")
            kap.append((ad, y[1], w))
            return [f"{'değişken' if w else 'sabit'} {ad} = {y[0]}"], lambda o: o.__setitem__(ad, kopya(s.oku(y[2], o)))
        if t < 0.54:
            yerel = [x for x in kap if x[0][0] == "y"]
            y = s.yer(kap, kokler=yerel if yerel and r.random() < 0.75 else None)
            return y and ([f"yaz({y[0]})"], lambda o: o["cikti"].append(yazi(s.oku(y[2], o))))
        if t < 0.72:
            y = s.yer(kap, yazilir=True)
            if not y:
                return None
            m, tip, al = y
            if tip.startswith("dizi<") and r.random() < 0.5:
                d, f = s.deger(tip[5:-1], kap)
                return [f"{m}.ekle({d})"], lambda o: s.ekle(al, o, f)
            if tip == "metin" and r.random() < 0.6:
                return [f'{m} += "+"'], lambda o: s.koy(al, o, s.oku(al, o) + "+")
            d, f = s.deger(tip, kap)
            return [f"{m} = {d}"], lambda o: s.koy2(al, o, f)
        if t < 0.82:
            sec = r.randrange(5)
            if sec == 0:
                return ["bozG()"], boz_g
            if sec == 1:
                return ["fv()"], boz_g
            tip = ["Ic", "Orta", "Orta"][sec - 2]
            y = s.yer(kap, tip, yazilir=True)
            if not y:
                return None
            if sec == 2:
                return [f"bozIc(değiştir {y[0]})"], lambda o: boz_ic(s.oku(y[2], o))
            if sec == 3:
                return [f"bozOrta(değiştir {y[0]})"], lambda o: boz_orta(s.oku(y[2], o))
            yerel = [x for x in kap if x[0][0] == "y"]
            z = yerel and s.yer(kap, "Ic", kokler=yerel)
            if not z or z[0].split(".")[0].split("[")[0] == y[0].split(".")[0].split("[")[0]:
                return None

            def bak(o):
                x, k = kopya(s.oku(z[2], o)), s.oku(y[2], o)
                k.l = [ic(3)]
                k.ic.ad = "yeni"
                o["cikti"].append(f"{x.ad} {yazi(x.d)} {yazi(x.h)}")

            return [f"yaz(bak({z[0]}, değiştir {y[0]}))"], bak
        if t < 0.96 and der < 3:
            sec = r.randrange(4)
            if sec == 0:
                v = s.ad("i")
                b, f = s.blok(kap, der + 1, donus)
                return [f"her {v} 0..2 içinde", *b, "son"], lambda o: [f(o) for _ in range(2)]
            if sec == 1:
                y = s.yer(kap, r.choice(["dizi<Ic>", "dizi<Orta>"]))
                if not y:
                    return None
                v = s.ad("x")
                b, f = s.blok([*kap, (v, y[1][5:-1], False)], der + 1, donus)

                def don(o):
                    for e in kopya(s.oku(y[2], o)):
                        o[v] = e
                        f(o)

                return [f"her {v} {y[0]} içinde", *b, "son"], don
            if sec == 2:
                y = s.yer(kap, "Ic?")
                if not y:
                    return None
                a, z = s.ad("y"), s.ad("y")
                b, f = s.blok([*kap, (z, "Ic", False)], der + 1, donus)

                def kos(o):
                    v = kopya(s.oku(y[2], o))
                    if v is not None:
                        o[z] = v
                        f(o)

                return [f"sabit {a} = {y[0]}", f"eğer {a} != yok ise", f"    sabit {z} = {a}", *b, "son"], kos
            b, f = s.blok(kap, der + 1, donus)
            b2, f2 = s.blok(kap, der + 1, donus)
            return ["eğer k % 2 == 0 ise", *b, "yoksa", *b2, "son"], lambda o: (f if o["k"] % 2 == 0 else f2)(o)
        if der and r.random() < 0.6:
            y = s.yer(kap, donus)
            if y:

                def d(o):
                    o["sonuc"] = kopya(s.oku(y[2], o))
                    raise Don

                return [f"eğer k > 2 ise döndür {y[0]} son"], lambda o: d(o) if o["k"] > 2 else None
        return None

    def ekle(s, al, o, f):
        v = f(o)
        s.oku(al, o).append(v)

    def koy2(s, al, o, f):
        v = f(o)
        s.koy(al, o, v)


def program(r):
    kod, islev = [BAS, "sabit fv = fonksiyon() bozG() son\n"], []
    for i in range(2):
        u = Uret(r)
        donus = r.choice(["Ic", "Orta", "dizi<Ic>", "metin", "harita<metin, tam>"])
        kap = [("p", "Dis", True), ("q", "Dis", False), ("g", "Dis", True), ("S", "Dis", False)]
        b, f = u.blok(kap, 0, donus)
        yerel = [x for x in kap if x[0] != "g"]
        y = u.yer(yerel, donus)
        y = (y[0], lambda o, u=u, al=y[2]: kopya(u.oku(al, o))) if y else u.deger(donus, yerel)
        kod.append(f"fonksiyon f{i}(değiştir p: Dis, q: Dis, k: tam) -> {donus}\n" + "\n".join(b) + f"\n    döndür {y[0]}\nson\n")
        islev.append((f, y[1]))
    o = {"g": dis(50), "S": dis(70), "cikti": []}
    a = [dis(1), dis(2)]
    kod.append("değişken a0 = dis(1)\ndeğişken a1 = dis(2)\n")
    for t in range(5):
        i, x = t % 2, (t // 2) % 2
        kod.append(f"yaz(f{i}(değiştir a{x}, a{1 - x}, {t}))\n")
        o.update(p=a[x], q=kopya(a[1 - x]), k=t)
        f, son = islev[i]
        try:
            f(o)
            o["sonuc"] = son(o)
        except Don:
            pass
        a[x] = o["p"]
        o["cikti"].append(yazi(o["sonuc"]))
    kod.append("yaz(a0)\nyaz(a1)\nyaz(g)\nyaz(S)\n")
    o["cikti"] += [yazi(v) for v in (a[0], a[1], o["g"], o["S"])]
    return "".join(kod), "\n".join(o["cikti"]) + "\n"


# Kuralın kendisi: gövde → kaç yerel ödünç okunur. Fazlası yanlış sonuç, azı yavaş programdır; ikisi de hatadır.
KURAL = [
    ("sabit y = p.a\nyaz(y.n, y.ic)", 1),
    ("sabit y = p.a.ic.ad\nyaz(y)", 1),
    ("sabit y = p.a.n\nsabit m = p.b.n > 2\nyaz(y, m)", 0),
    ("sabit y = p.l[0]\nyaz(y.n)\nyaz(y.ic)\np.l = []", 1),
    ("sabit y = p.a.m[\"a\"]\nyaz(y)", 1),
    ("sabit y = p.a\np.a.n = 3\nyaz(y)", 0),
    ("sabit y = p.a\np.b.n = 3\np.t = \"x\"\nyaz(y)", 1),
    ("sabit y = p.a\nyaz(y)\np.a.n = 3", 1),
    ("sabit y = p.a\neğer k > 0 ise\nyaz(y)\np.a.n = 3\nson", 0),
    ("sabit y = p.a.ic\nbozOrta(değiştir p.a)\nyaz(y)", 0),
    ("sabit y = p.a.ic\nbozOrta(değiştir p.b)\nyaz(y)", 1),
    ("sabit y = g.a\nyaz(y)\nbozG()", 1),
    ("sabit y = g.a\nbozG()\nyaz(y)", 0),
    ("sabit y = g.a\neğer k > 0 ise\nyaz(ic(1))\nbozG()\nyaz(ic(2))\nson\nyaz(y)", 0),
    ("sabit y = g.a\nfv()\nyaz(y)", 0),
    ("sabit y = S.a\nbozG()\nfv()\nyaz(y)", 1),
    ("sabit y = p.a\nbozG()\nfv()\nyaz(y)", 1),
    ("sabit y = p.a\nsabit z = y.ic\nyaz(z.ad)", 2),
    ("sabit y = p.a\nsabit z = y.ic\np.a.ic = ic(1)\nyaz(z.ad)", 1),
    ("değişken y = p.a\nyaz(y)", 1),
    ("değişken y = p.a\ny.n = 4\nyaz(y)", 0),
    ("değişken y = p.a\ny = orta(3)\nyaz(y)", 0),
    ("her i 0..2 içinde\nsabit y = p.a\nyaz(y)\np.a.n = i\nson", 1),
    ("sabit y = p.a\nher i 0..2 içinde\nyaz(y)\np.a.n = i\nson", 0),
    ("sabit y = orta(k)\nyaz(y)", 0),
    ("sabit y = p.a.l.al(k)\nyaz(y)", 1),
    ("sabit y = p.a.m.al(\"a\")\neğer y != yok ise\nsabit z = y.d\nyaz(z)\nson", 2),
    ("sabit y = p.a.m.al(\"a\")\np.a.m.sil(\"a\")\nyaz(y)", 0),
    ("sabit y = p.a.ic.h.al(\"a\")\nyaz(y)", 0),
    ("sabit y = zn.al(\"a\")\nyaz(y)", 0),
    ("sabit y = p.a\nsabit f = fonksiyon() yaz(y) son\np.a.n = 7\nf()", 1),
]


def kural_dene(x):
    """Tablo satırı: ödünç sayısı ve iki yolun çıktısı (denetim kipinde: sızıntı çıkış 99)."""
    govde, bek = x
    kod = BAS + "yapı Zincir\n    ad: metin\n    sonraki: Zincir?\nson\nsabit fv = fonksiyon() bozG() son\n"
    kod += "fonksiyon f(değiştir p: Dis, k: tam, zn: harita<metin, Zincir>)\n" + govde + "\nson\ndeğişken a = dis(1)\n"
    kod += 'her i 0..3 içinde\n    f(değiştir a, i, ["a": Zincir("bir", Zincir("iki", yok))])\n    eğer a.l.boşMu() ise a.l = [orta(4)] son\nson\nyaz(a, g)\n'
    with tempfile.TemporaryDirectory() as t:
        Path(t, "a.ent").write_text(kod, encoding="utf-8")
        kos = lambda *k: subprocess.run(k, cwd=t, capture_output=True, text=True, timeout=60, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
        temel = kos(EXE, "a.ent")
        if "hata[" in temel.stderr:
            return f"kural tablosu derlenmedi: {govde!r}\n{temel.stderr[:400]}"
        os.environ["ENTOBI_ISTATISTIK"] = "1"
        d = kos(EXE, "derle", "a.ent", "-o", "a")
        say = int(d.stderr.rpartition("ödünç okunan yerel: ")[2].split()[0]) if d.returncode == 0 else -1
        y = kos("./a")
        if say != bek or (y.stdout, y.returncode) != (temel.stdout, temel.returncode):
            return f"kural: {govde!r}\n  ödünç {say}, beklenen {bek}; çıkış {temel.returncode}/{y.returncode}, çıktı {'aynı' if y.stdout == temel.stdout else 'FARKLI'} {y.stderr[-200:]}"


def dene(k):
    kod, bek = program(random.Random(k))
    with tempfile.TemporaryDirectory() as t:
        f = Path(t) / "a.ent"
        f.write_text(kod, encoding="utf-8")
        m = subprocess.run([EXE, str(f)], capture_output=True, text=True, timeout=60)
        if "hata[" in m.stderr:
            return k, "red", m.stderr[:600], kod, 0
        d = subprocess.run([EXE, "derle", str(f), "-o", t + "/a"], capture_output=True, text=True, timeout=60, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1", "ENTOBI_ISTATISTIK": "1"})
        if d.returncode:
            return k, "derlenmedi", d.stderr[:600], kod, 0
        y = subprocess.run([t + "/a"], capture_output=True, text=True, timeout=60)
        for ad, s in (("sanal makine", m), ("yerel", y)):
            if (s.stdout, s.returncode) != (bek, 0):
                a, b = s.stdout.split("\n"), bek.split("\n")
                i = next((i for i, (x, z) in enumerate(zip(a, b)) if x != z), min(len(a), len(b)) - 1)
                return k, ad, f"çıkış {s.returncode} {s.stderr[-300:]}\nsatır {i + 1}\n  çıkan   {a[i][:300]}\n  beklenen {b[i][:300]}", kod, 0
        return k, "aynı", "", kod, int(d.stderr.rpartition("ödünç okunan yerel: ")[2].split()[0])


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 1000
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    say, odunc, bulgu = {}, 0, []
    with ThreadPoolExecutor(int(os.environ.get("IS", "2"))) as h:
        kural = [x for x in h.map(kural_dene, KURAL) if x]
        if kural:
            print("\n".join(kural))
            return 1
        for k, durum, ayrinti, kod, od in h.map(dene, (tohum * 1_000_003 + i for i in range(n))):
            say[durum] = say.get(durum, 0) + 1
            odunc += od
            if durum not in ("aynı", "red") or durum == "red" and say["red"] <= 2:
                bulgu.append((k, durum, ayrinti, kod))
    if os.environ.get("SAKLA"):
        for k, _, _, kod in bulgu:
            Path(os.environ["SAKLA"], f"{k}.ent").write_text(kod, encoding="utf-8")
    for k, durum, ayrinti, _ in bulgu[:6]:
        print(f"--- {k}: {durum}\n{ayrinti}")
    print(f"{n} program: {say}, ödünç okunan yerel {odunc}")
    kotu = sum(v for d, v in say.items() if d not in ("aynı", "red"))
    return 1 if kotu or say.get("red", 0) * 5 > n else 0


if __name__ == "__main__":
    sys.exit(main())
