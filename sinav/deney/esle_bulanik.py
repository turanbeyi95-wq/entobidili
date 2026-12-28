#!/usr/bin/env python3
"""`eşle`: az ve çok kollu seçim (sayı, aralık, metin, çeşit), kolların içinde atama, iç içe `eşle`, döngü, erken çıkış.
Rastgele programlar: sanal makine = yerel = Python modeli. Yerel program bellek denetiminde derlenir (bırakılan bellek zehirlenir,
sonda canlı parça kalırsa çıkış 99): kolların paylaştığı geçici yerlerde ne kalan ne iki kez bırakılan değer olabilir.
Kullanım: ENTOBI=… esle_bulanik.py <program sayısı> <tohum>   (IS: paralel iş, SAKLA: bulguların yazılacağı klasör)"""
import os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ENTOBI = os.environ.get("ENTOBI", str(Path(__file__).resolve().parents[2] / "target/release/entobi"))
SAYI = {"tam": (-2**63, 2**63 - 1), "bayt": (0, 255), "doğal16": (0, 65535), "doğal32": (0, 2**32 - 1), "tam8": (-128, 127), "tam32": (-2**31, 2**31 - 1)}


def tirnak(m): return '"' + m.replace("\\", "\\\\").replace("{", "\\{").replace("\0", "\\0") + '"'


# ---- tek seçim: sayı ve metin ----

def sayi_kollari(R, a, u):
    """[(kalıplar, …)]: kalıp (alt, üst) kapalı aralık. Üst üste binebilir; ilk yazılan kazanır."""
    kenar = [a, a + 1, u - 1, u, 0, 1, -1, 2**31, -2**31 - 1, 2**31 - 1]
    def sayi():
        x = R.choice(kenar + [R.randint(a, u)] + [R.randint(max(a, -20), min(u, 40)) for _ in range(12)])
        return min(max(x, a), u)
    kollar = []
    for _ in range(R.choice([1, 2, 4, 5, 6, 9, 20, 40])):
        k = []
        for _ in range(R.choice([1, 1, 1, 2, 3])):
            x = sayi(); y = min(u, x + R.choice([0, 0, 0, 1, 3, 50])) if R.random() < 0.8 else max(x, sayi())
            k.append((x, y))
        kollar.append(k)
    return kollar


def sayi_kalibi(R, x, y):
    if x == y and R.random() < 0.8: return str(x)
    if y < 2**63 - 1 and R.random() < 0.5: return f"{x}..{y + 1}"
    return f"{x}..={y}"


def metin(R):
    if R.random() < 0.15: return ""
    on = R.choice(["", "", "", "sekizhar", "sekizha", "aaaaaaaa", "ğüşiöçı"])
    return on + "".join(R.choice(["a", "b", "ab", "ğ", "\0", "{", "\\", "z"]) for _ in range(R.choice([0, 1, 1, 2, 3, 8, 9])))


def metin_yazimi(R, m):
    """Aynı metni başka yollarla kuran ifade: sondaki sıfır baytlar her yolda durmalı."""
    z = R.randrange(9)
    if z == 0: return f"kimlik({tirnak(m)})"
    if z == 1: k = R.randrange(len(m) + 1); return f"(kimlik({tirnak(m[:k])}) + {tirnak(m[k:])})"
    if z == 2: s = "xyzxyzxyz"[: R.randrange(10)]; o = "qw"[: R.randrange(3)]; return f"kimlik({tirnak(o + m + s)}).parça({len(o)}, {len(o) + len(m)})"
    if z == 3: return f"kimlik({tirnak('  ' + m + '   ')}).kırp()"
    if z == 4: return f"kimlik({tirnak('çok uzun bir parça|' + m + '|son')}).böl(\"|\")[1]"
    if z == 5: return f"[{', '.join(map(tirnak, m)) or tirnak('')}].birleştir(\"\")"
    if z == 6: return f'"{{kimlik({tirnak(m)})}}"'
    if z == 7: return f"kimlik({tirnak(m)}).tekrarla(1)"
    return f"büyüyen({tirnak(m)})"


# ---- durum makinesi: çeşitli yereller, kollarda atama ----

class Dur(Exception): pass
class Devam(Exception): pass
class Don(Exception): pass
class Buyuk(Exception): pass      # `p = D5([p, p])` döngüde değeri katlar: 300 öğeyi aşan program sayılmaz


class Uretici:
    def __init__(self, R):
        self.R = R
        n = R.choice([2, 3, 5, 6, 9, 17, 30])
        # Durumların alanları: 0 yok, 1 metin, 2 dizi<metin>, 3 tam, 4 (metin, tam), 5 dizi<Ç>, 6 T? alan
        self.alan = [R.choice([0, 0, 0, 1, 2, 3, 4, 5, 6]) for _ in range(n)]
        self.alan[R.randrange(n)] = 0
        self.sayac = 0

    TIP = {0: "", 1: "(m: metin)", 2: "(d: dizi<metin>)", 3: "(n: tam)", 4: "(m: metin, n: tam)", 5: "(ç: dizi<Ç>)", 6: "(o: metin?)"}

    def cesit(self): return ["çeşit Ç"] + [f"    D{i}{self.TIP[a]}" for i, a in enumerate(self.alan)] + ["son"]

    def ad(self):
        self.sayac += 1
        return f"y{self.sayac}"

    def m(self, der):
        """Metin ifadesi: (yazım, hesap)."""
        R = self.R; z = R.randrange(5)
        if z == 0: k = R.choice(["a", "uzunca bir metin", ""]); return tirnak(k), lambda g: k
        if z == 1: return "m", lambda g: g["m"]
        if z == 2 and self.metinler: a = R.choice(self.metinler); return a, lambda g: g[a]
        k = self.ad(); return f'"{k}{{t}}"', lambda g: f"{k}{g['t']}"

    def deger(self, der):
        """`Ç` ifadesi: (yazım, hesap). Değer Python'da (durum, alanlar…) demetidir."""
        R = self.R; z = R.random()
        if z < 0.12: return "p", lambda g: g["p"]
        if z < 0.24: return "q", lambda g: g["q"]
        if z < 0.32: return f"(r ?? {(k := self.basit())[0]})", lambda g: g["r"] if g["r"] is not None else k[1](g)
        if z < 0.38: k = self.basit(); return f"sonu(l, {k[0]})", lambda g: g["l"][-1] if g["l"] else k[1](g)
        if z < 0.46 and der < 2 and self.sayac < 120: return self.esle_ifade(der + 1)
        return self.kur(der) if self.sayac < 300 else self.basit()

    def basit(self): i = self.R.choice([i for i, a in enumerate(self.alan) if a == 0]); return f"D{i}", lambda g: (i,)

    def kur(self, der):
        R = self.R; i = R.randrange(len(self.alan)); a = self.alan[i]
        if a == 0: return f"D{i}", lambda g: (i,)
        if a == 1: x, h = self.m(der); return f"D{i}({x})", lambda g: (i, h(g))
        if a == 2: xs = [self.m(der) for _ in range(R.randrange(3))]; return f"D{i}([{', '.join(x for x, _ in xs)}])", lambda g: (i, [h(g) for _, h in xs])
        if a == 3: k = R.randrange(9); return f"D{i}(t + {k})", lambda g: (i, g["t"] + k)
        if a == 4: x, h = self.m(der); return f"D{i}({x}, t)", lambda g: (i, h(g), g["t"])
        if a == 5:
            xs = [self.deger(der + 1) for _ in range(R.randrange(3))] if der < 2 else []
            def dizi(g):
                v = [h(g) for _, h in xs]; boy = 1 + sum(x[2] if self.alan[x[0]] == 5 else 1 for x in v)
                if boy > 300: raise Buyuk
                return (i, v, boy)
            return f"D{i}([{', '.join(x for x, _ in xs)}])", dizi
        if R.random() < 0.3: return f"D{i}(yok)", lambda g: (i, None)
        x, h = self.m(der); return f"D{i}({x})", lambda g: (i, h(g))

    def kollar(self, govde):
        """Rastgele kalıplı kollar: [(kalıp metni, durumlar, bağlanan ad ya da yok, gövde)], kalan gövdesi."""
        R = self.R; n = len(self.alan); s = R.sample(range(n), n); hepsi = R.random() < 0.3
        s = s if hepsi else s[: R.randrange(n)]; cikti = []
        while s:
            k = [s.pop() for _ in range(min(len(s), R.choice([1, 1, 1, 2, 4])))]
            bag = None
            if len(k) == 1 and (a := self.alan[k[0]]) in (1, 4) and R.random() < 0.7:
                bag = self.ad(); yaz_ = f"D{k[0]}({bag}{', _' if a == 4 else ''})"
            else: yaz_ = ", ".join(f"D{i}" + {0: "", 4: "(_, _)"}.get(self.alan[i], "(_)") for i in k)
            if bag: self.metinler.append(bag)
            cikti.append((yaz_, set(k), bag, govde()))
            if bag: self.metinler.remove(bag)
        return cikti, None if hepsi else govde()

    def esle_ifade(self, der):
        dis, self.metinler = self.metinler, []      # ayrı fonksiyon: dıştaki kolun adı görünmez
        x, hx = self.deger(der); kollar, kalan = self.kollar(lambda: self.deger(der + 1)); self.metinler = dis
        if not kollar: x, hx = self.basit(); return x, hx
        f = self.ad(); self.fonk += [f"fonksiyon {f}(p: Ç, q: Ç, r: Ç?, l: dizi<Ç>, m: metin, t: tam) -> Ç", f"    döndür eşle {x}"]
        self.fonk += [f"        {k} => {g[0]}" for k, _, _, g in kollar] + ([f"        yoksa => {kalan[0]}"] if kalan else []) + ["    son", "son"]
        def hesap(g):
            v = hx(g)
            for _, ds, bag, (_, h) in kollar:
                if v[0] in ds: return h({**g, bag: v[1]} if bag else g)
            return kalan[1](g)
        return f"{f}(p, q, r, l, m, t)", hesap

    def blok(self, der, dongude, n=None):
        """(satırlar, [koşan işlevler])"""
        satir, kos = [], []
        for _ in range(n or self.R.randint(1, 3)):
            s, k = self.deyim(der, dongude); satir += s; kos.append(k)
        if dongude and self.R.random() < 0.12:
            d = self.R.choice([Dur, Devam]); b = self.R.randrange(3)
            satir += [f"eğer t % 3 == {b} ise", f"    {'dur' if d is Dur else 'devam'}", "son"]
            def cik(g):
                if g["t"] % 3 == b: raise d
            kos.append(cik)
        elif self.R.random() < 0.04:
            b = self.R.randrange(5); satir += [f"eğer t % 5 == {b} ise", "    döndür goster(p, q, r, l, m)", "son"]
            def don(g):
                if g["t"] % 5 == b: raise Don
            kos.append(don)
        return satir, kos

    def deyim(self, der, dongude):
        R = self.R; z = R.random()
        if self.sayac > 200: der = 9
        if z < 0.42 and der < 3:
            hedef = R.choice(["p", "q", "r", None]); oge = R.random() < 0.15
            if hedef == "r":      # `T?` üzerinde: önce `yok` elenir
                v = self.ad(); kollar, kalan = self.kollar(lambda: self.blok(der + 1, dongude))
                if kollar:
                    s = [f"eğer r != yok ise", f"    sabit {v} = r ?? {self.basit()[0]}"] + ["    " + x for x in self.esle_yaz(v, kollar, kalan)] + ["son"]
                    return s, lambda g: self.esle_kos(g["r"], kollar, kalan, g) if g["r"] is not None else None
            x, hx = (hedef, lambda g: g[hedef]) if hedef in ("p", "q") else self.deger(1)
            kollar, kalan = self.kollar(lambda: self.blok(der + 1, dongude))
            if kollar: return self.esle_yaz(x, kollar, kalan), lambda g: self.esle_kos(hx(g), kollar, kalan, g)
        if z < 0.52 and der < 3:
            v = self.ad(); s, k = self.blok(der + 1, True); ic = R.random() < 0.5
            if ic: bas, liste = f"her {v} l içinde", lambda g: list(g["l"])
            else: n = R.randrange(4); bas, liste = f"her {v} 0..{n} içinde", lambda g: list(range(n))
            def dongu(g):
                for o in liste(g):
                    if ic: g["p"] = o
                    g["t"] += 1
                    try: self.kos(k, g)
                    except Devam: pass
                    except Dur: break
            return [bas, *([f"    p = {v}"] if ic else []), "    t += 1", *["    " + x for x in s], "son"], dongu
        if z < 0.62: x, h = self.deger(0); return [f"r = {x}"], lambda g: g.update(r=h(g))
        if z < 0.67: return ["r = yok"], lambda g: g.update(r=None)
        if z < 0.73: x, h = self.deger(0); return [f"eğer l.uzunluk() < 5 ise", f"    l.ekle({x})", "son"], lambda g: g.update(l=g["l"] + [h(g)]) if len(g["l"]) < 5 else None
        if z < 0.77: return ["l.temizle()"], lambda g: g.update(l=[])
        if z < 0.83: x, h = self.m(0); return [f"m = {x}"], lambda g: g.update(m=h(g))
        y = R.choice("pq"); x, h = self.deger(0)
        return [f"{y} = {x}"], lambda g: g.update({y: h(g)})

    def esle_yaz(self, x, kollar, kalan):
        s = [f"eşle {x}"]
        for k, _, _, (g, _) in kollar: s += [f"    {k} =>"] + ["        " + y for y in g]
        if kalan: s += ["    yoksa =>"] + ["        " + y for y in kalan[0]]
        return s + ["son"]

    def esle_kos(self, v, kollar, kalan, g):
        for _, ds, bag, (_, k) in kollar:
            if v[0] in ds:
                if bag: g[bag] = v[1]
                return self.kos(k, g)
        self.kos(kalan[1], g)

    def kos(self, ks, g):
        for k in ks: k(g)

    def yazim(self, v):
        if v is None: return "yok"
        a = self.alan[v[0]]; t = lambda m: '"' + m.replace("\\", "\\\\").replace('"', '\\"') + '"'
        if a == 0: return f"D{v[0]}"
        if a in (1, 6): i = "yok" if v[1] is None else t(v[1])
        elif a == 2: i = "[" + ", ".join(map(t, v[1])) + "]"
        elif a == 3: i = str(v[1])
        elif a == 4: i = f"{t(v[1])}, {v[2]}"
        else: i = "[" + ", ".join(map(self.yazim, v[1])) + "]"
        return f"D{v[0]}({i})"

    def program(self):
        self.metinler, self.fonk = [], []
        satir, k = self.blok(0, False, self.R.randint(3, 6)); b1, b2 = self.basit(), self.basit()
        goster = ["fonksiyon goster(p: Ç, q: Ç, r: Ç?, l: dizi<Ç>, m: metin) -> metin", '    döndür "{p}|{q}|{r}|{l}|{m}"', "son",
                  "fonksiyon sonu(l: dizi<Ç>, y: Ç) -> Ç", "    eğer l.uzunluk() == 0 ise", "        döndür y", "    son", "    döndür l.sonuncu()", "son"]
        s = self.cesit() + goster + self.fonk + ["fonksiyon ana(ilk: tam) -> metin", f"    değişken p = {b1[0]}", f"    değişken q = {b2[0]}", "    değişken r: Ç? = yok", "    değişken l: dizi<Ç> = []", '    değişken m = "{ilk}"', "    değişken t = ilk"]
        s += ["    " + x for x in satir] + ["    döndür goster(p, q, r, l, m)", "son"]
        beklenen = []
        for ilk in range(4):
            g = dict(p=b1[1]({}), q=b2[1]({}), r=None, l=[], m=str(ilk), t=ilk)
            try: self.kos(k, g)
            except Don: pass
            beklenen.append("|".join([self.yazim(g["p"]), self.yazim(g["q"]), self.yazim(g["r"]), "[" + ", ".join(map(self.yazim, g["l"])) + "]", g["m"]]))
            s.append(f"yaz(ana({ilk}))")
        return s, beklenen


def secim(R, k):
    """Bir `eşle` fonksiyonu ve çağrıları."""
    if R.random() < 0.5:
        t = R.choice([*SAYI, "tam"]); a, u = SAYI[t]; kollar = sayi_kollari(R, a, u)
        s = [f"fonksiyon s{k}(n: {t}) -> tam", "    döndür eşle n"] + [f"        {', '.join(sayi_kalibi(R, *x) for x in ks)} => {i + 1}" for i, ks in enumerate(kollar)] + ["        yoksa => 0", "    son", "son"]
        uc = [x + d for ks in kollar for p in ks for x in p for d in (-1, 0, 1)]; ns = {min(max(x, a), u) for x in R.sample(uc, min(len(uc), 25)) + [a, u, R.randint(a, u)]}
        ns = sorted(ns)
        s += [f"sabit d{k}: dizi<{t}> = [{', '.join(map(str, ns))}]", f"her n d{k} içinde", f'    yazBitişik("{{s{k}(n)}} ")', "son", "yaz()"]
        return s, "".join(f"{next((i + 1 for i, ks in enumerate(kollar) if any(x <= n <= y for x, y in ks)), 0)} " for n in ns)
    ms = list(dict.fromkeys(metin(R) for _ in range(R.choice([1, 4, 5, 6, 12, 40])))); kollar = []
    kalan = ms[:]
    while kalan: kollar.append([kalan.pop() for _ in range(min(len(kalan), R.choice([1, 1, 2, 3])))])
    s = [f"fonksiyon s{k}(m: metin) -> tam", "    döndür eşle m"] + [f"        {', '.join(map(tirnak, ks))} => {i + 1}" for i, ks in enumerate(kollar)] + ["        yoksa => 0", "    son", "son"]
    sor = R.sample(ms, min(len(ms), 12)) + [R.choice(ms) + R.choice(["a", "\0", "ğ"]), R.choice(ms)[:-1], metin(R), ""]
    s += [f'yazBitişik("{{s{k}({metin_yazimi(R, m)})}} ")' for m in sor] + ["yaz()"]
    return s, "".join(f"{next((i + 1 for i, ks in enumerate(kollar) if m in ks), 0)} " for m in sor)


ORTAK = """fonksiyon kimlik(m: metin) -> metin
    döndür m
son
fonksiyon büyüyen(m: metin) -> metin
    değişken s = ""
    her h m içinde
        s += h
    son
    döndür s
son""".split("\n")


def program(R):
    s, b = ORTAK[:], []
    for k in range(3):
        x, y = secim(R, k); s += x; b.append(y)
    x, y = Uretici(R).program()
    return "\n".join(s + x) + "\n", "\n".join(b + y) + "\n"


def sina(no):
    for k in range(99):
        try: kaynak, b = program(random.Random(f"{TOHUM}/{no}/{k}")); break
        except Buyuk: pass
    d = Path(KL) / f"{no}.ent"; d.write_text(kaynak); ik = d.with_suffix("")
    ort = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}
    s = subprocess.run([ENTOBI, d], capture_output=True, stdin=subprocess.DEVNULL)
    p = subprocess.run([ENTOBI, "derle", d, "-o", ik], capture_output=True, text=True, stdin=subprocess.DEVNULL, env=ort)
    if p.returncode: bulgu = f"derlenmedi\n{p.stdout[-300:]}" + "".join(x for x in p.stderr.split("\n\n") if x.startswith("hata"))[:900]
    else:
        y = subprocess.run([ik], capture_output=True, stdin=subprocess.DEVNULL); bulgu = None
        for ad, r in (("sanal makine", s), ("yerel", y)):
            c = r.stdout.decode(errors="replace")
            if c != b or r.returncode:
                n = next((i for i, (x, z) in enumerate(zip(c.split("\n"), b.split("\n"))) if x != z), -1)
                bulgu = f"{ad}: çıkış {r.returncode}, satır {n}\n  çıkan    {c.split(chr(10))[n][:400]}\n  beklenen {b.split(chr(10))[n][:400]}\n{r.stderr.decode(errors='replace')[:400]}"; break
        ik.unlink()
    if bulgu and (y := os.environ.get("SAKLA")): Path(y).mkdir(parents=True, exist_ok=True); (Path(y) / f"{TOHUM}-{no}.ent").write_text(kaynak)
    d.unlink()
    return bulgu and f"{no}: {bulgu}"


N, TOHUM = int(sys.argv[1]), sys.argv[2]
with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as KL, ThreadPoolExecutor(int(os.environ.get("IS", "6"))) as h:
    kotu = [x for x in h.map(sina, range(N)) if x]
print(f"{N} program, fark {len(kotu)}")
for x in kotu[:3]: print(x)
sys.exit(bool(kotu))
