#!/usr/bin/env python3
"""`bellek<T>` ve `dosyaEşle` (öneri 009, §7.4): rastgele programlar ↔ baytları tutan Python modeli; yalnız yerel derleme.

  python3 sinav/deney/bellek_bulanik.py 2000 <tohum>

Program bir dosyayı birkaç yerden belleğe eşler, dilim alan fonksiyonlara ham bellek, dizi ve dizi parçası verir. Karşılaştırılan:
çıktı (argümanların sırası dahil), panik, program bitince dosyanın baytları, sızıntı (ENTOBI_YEREL_DENETIM).
ENTOBI: derleyici ikilisi. SAKLA=<klasör>: ayrışan programları yazar. IS: aynı anda kaç program (2).
"""

import math
import os
import random
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))
BOY = 12288
# ad → (struct biçimi, boy, eksi olabilir mi)
SAYI = {"bayt": ("B", 1), "doğal16": ("H", 2), "doğal32": ("I", 4), "doğal64": ("Q", 8), "tam8": ("b", 1), "tam16": ("h", 2),
        "tam32": ("i", 4), "tam": ("q", 8), "ondalık": ("d", 8), "B16": ("H", 2), "B32": ("I", 4)}
# bitler: alanlar (ad, genişlik)
BITLER = {"B16": ("doğal16", [("a", 1), ("b", 4), ("c", 11)]), "B32": ("doğal32", [("a", 7), ("b", 9), ("c", 16)])}


class Panik(Exception):
    pass


class Atla(Exception):
    pass


def alanlar(t, x):
    out = []
    for ad, g in BITLER[t][1]:
        out.append((ad, x & (1 << g) - 1))
        x >>= g
    return out


def yazim(t, x):
    """Çıktıdaki yazım."""
    if t in BITLER:
        return f"{t}(" + ", ".join(f"{a}: {v}" for a, v in alanlar(t, x)) + ")"
    return repr(x)


def kaynak(t, x):
    """Kaynaktaki yazım."""
    return f"{t}(" + ", ".join(str(v) for _, v in alanlar(t, x)) + ")" if t in BITLER else repr(x)


FONKSIYON = """fonksiyon göster{T}(d: dilim<{T}>)
    yaz(d.dizi())
son
fonksiyon koy{T}(değiştir d: dilim<{T}>, i: tam, x: {T})
    d[i] = x
son
fonksiyon ters{T}(değiştir d: dilim<{T}>)
    her i 0..d.uzunluk() / 2 içinde
        değişken x = d[i]
        d[i] = d[d.uzunluk() - 1 - i]
        d[d.uzunluk() - 1 - i] = x
    son
son
fonksiyon değiş{T}(değiştir d: dilim<{T}>)
    her değiştir x d içinde
        {degis}
    son
son
fonksiyon altTers{T}(değiştir d: dilim<{T}>, a: tam, b: tam)
    ters{T}(değiştir d[a..b])
son
fonksiyon karış{T}(a: tam, değiştir d: dilim<{T}>, b: tam, e: dilim<{T}>, c: tam) -> tam
    yaz(a, b, c, d.uzunluk(), e.uzunluk())
    her i, x e içinde
        eğer i < d.uzunluk() ise
            d[i] = x
        son
    son
    döndür d.uzunluk() + e.uzunluk()
son
fonksiyon boylar{T}(a: tam, d: dilim<{T}>, b: tam, değiştir e: dilim<{T}>, c: tam) -> tam
    döndür a + b + c + 10 * d.uzunluk() + 1000 * e.uzunluk()
son
güvensiz fonksiyon sar{T}(a: doğal64, n: tam)
    güvensiz "çağıran söyledi" göster{T}(bellek<{T}>(a, n))
son
"""


class Uret:
    def __init__(self, tohum):
        self.r = r = random.Random(tohum)
        self.ilk = bytes(r.randrange(256) for _ in range(BOY))
        self.b = bytearray(self.ilk)
        self.cikti, self.panik = [], False
        self.tipler = r.sample(list(SAYI), r.choice([1, 2, 2, 3]))
        self.s = []
        for t in self.tipler:
            if t in BITLER:
                taban, al = BITLER[t]
                self.s += [f"bitler {t}: {taban}"] + [f"    {a}: {g} bit" for a, g in al] + ["son"]
        for t in self.tipler:
            d = "x = -x" if t == "ondalık" else "x.b = 5" if t in BITLER else "x ^= 3"
            self.s.append(FONKSIYON.replace("{T}", t).replace("{degis}", d))
        self.s += ["fonksiyon iz(x: tam) -> tam", '    yaz("iz {x}")', "    döndür x", "son",
                   "fonksiyon izA(x: doğal64) -> doğal64", '    yaz("izA {x}")', "    döndür x", "son", "fonksiyon ana() fırlatır Hata"]
        self.esleme = []
        for i in range(r.choice([1, 2, 3])):
            k = r.choice([0, 8, 24, 4088, 4096, 4104, 8 * r.randrange(BOY // 8 - 40)])
            n = r.choice([BOY - k, r.randrange(1, BOY - k + 1), 320])
            n = max(min(n, BOY - k), 320 if BOY - k >= 320 else BOY - k)
            self.esleme.append((f"a{i}", k, n))
            self.s.append(f'    değişken a{i} = dene dosyaEşle("veri.bin", {k}, {n})')
        self.v = [r.randrange(4) for _ in range(12)]
        self.s.append(f"    değişken v: dizi<tam> = {self.v}")
        self.w = {}
        for t in self.tipler:
            for k in "pq":
                xs = [self.deger(t) for _ in range(r.randrange(6))]
                self.w[t, k] = xs
                self.s.append(f"    değişken {k}{t}: dizi<{t}> = [{', '.join(kaynak(t, x) for x in xs)}]")

    def deger(self, t):
        r = self.r
        if t == "ondalık":
            return r.choice([0.0, 1.5, -2.25, 1e300, 0.1, float(r.randrange(1000))])
        f, n = SAYI[t]
        z = r.choice([0, 1, 2 ** (8 * n) - 1, 2 ** (8 * n - 1), r.randrange(2 ** (8 * n))])
        return struct.unpack("<" + f, z.to_bytes(n, "little"))[0]

    # ---- bellek ----
    def oku(self, t, at, n):
        xs = list(struct.unpack_from(f"<{n}{SAYI[t][0]}", self.b, at)) if n else []
        if any(isinstance(x, float) and not math.isfinite(x) for x in xs):
            raise Atla
        return xs

    def koy(self, t, at, xs):
        struct.pack_into(f"<{len(xs)}{SAYI[t][0]}", self.b, at, *xs)

    # ---- argümanlar: (kaynak yazımı, hesaplayan işlev) ----
    def tam(self, x):
        """`x` değerli `tam` ifadesi; hesabın izini bırakır."""
        z = self.r.random()
        if z < 0.55:
            return str(x), lambda: x
        if z < 0.85 or not self.v:
            return f"iz({x})", lambda: self.cikti.append(f"iz {x}") or x

        def hesap():
            self.cikti.append(f"iz {x}")
            # Aynı çağrıda ikinci kez çıkarılırsa dizi boşalmış olabilir.
            if not self.v:
                raise Panik
            self.v.pop()
            return x
        return f"iz({x}) + 0 * v.çıkar()", hesap

    def adres(self, ad, uzak):
        if uzak == 0 and self.r.random() < 0.5:
            return ad, lambda: None
        if self.r.random() < 0.6:
            return f"{ad} + {uzak}", lambda: None
        return f"{ad} + izA({uzak})", lambda: self.cikti.append(f"izA {uzak}")

    def ham(self, t, disinda=None, bozuk=False):
        """Ham bellek argümanı: (yazım, hesapla → (oku, yaz, boy))."""
        r, boy = self.r, SAYI[t][1]
        for _ in range(50):
            ad, k, n = r.choice(self.esleme)
            adet = r.choice([0, 1, 2, 3, 5, 9, r.randrange(40)])
            if adet * boy > n:
                continue
            uzak = r.choice([0, n // boy * boy - adet * boy, r.randrange((n - adet * boy) // boy + 1) * boy])
            # Eşlemenin başı hizalı olmayabilir: konumlar 8'in katı seçildiği için hizalıdır.
            at = k + uzak
            if disinda and at < disinda[1] and disinda[0] < at + adet * boy:
                continue
            break
        else:
            raise Atla
        hata = None
        if bozuk:
            hata = r.choice(["eksi", "hiza", "tasma"]) if boy > 1 else r.choice(["eksi", "tasma"])
            if hata == "eksi":
                adet = -r.choice([1, 7, 2**63 - 1])
            elif hata == "hiza":
                uzak += r.randrange(1, boy)
            else:
                adet = 2**63 - 1 if boy > 1 else None
                if adet is None:
                    hata, adet = "eksi", -1
        (sa, fa), (sn, fn) = self.adres(ad, uzak), self.tam(adet)

        def hesap():
            fa()
            fn()
            if hata:
                raise Panik
            return at, adet
        return f"bellek<{t}>({sa}, {sn})", hesap, (at, at + max(adet, 0) * boy)

    def dizi(self, t, k):
        """Dizi ya da parçası: (yazım, hesapla → son denetim → (liste, baş, boy))."""
        xs, r = self.w[t, k], self.r
        if r.random() < 0.5:
            return f"{k}{t}", lambda: lambda: (xs, 0, len(xs))
        a = r.randrange(len(xs) + 1)
        b = r.randrange(a, len(xs) + 1)
        if r.random() < 0.06:
            b = len(xs) + 1
        (sa, fa), (sb, fb) = self.tam(a), self.tam(b)

        def hesap():
            fa()
            fb()

            def denetim():
                if b > len(xs):
                    raise Panik
                return xs, a, b - a
            return denetim
        return f"{k}{t}[{sa}..{sb}]", hesap

    def parca(self, t, k, disinda=None):
        """`dilim<T>` argümanı: (yazım, hesapla, bellek aralığı); hesapla → denetim → (oku, yaz)."""
        if self.r.random() < 0.65:
            s, h, ar = self.ham(t, disinda, self.r.random() < 0.03)

            def hesap():
                at, n = h()
                return lambda: (lambda: self.oku(t, at, n), lambda xs: self.koy(t, at, xs))
            return s, hesap, ar, True
        s, h = self.dizi(t, k)

        def hesap():
            d = h()

            def denetim():
                xs, a, n = d()

                def yaz(ys):
                    xs[a:a + n] = ys
                return lambda: xs[a:a + n], yaz
            return denetim
        return s, hesap, None, False

    # ---- çağrılar ----
    def cagri(self):
        r, t = self.r, self.r.choice(self.tipler)
        ne = r.choice(["göster", "koy", "ters", "değiş", "altTers", "karış", "karış", "sar", "döngü", "boylar"])
        if ne == "sar":
            s, h, _ = self.ham(t)
            sa, sn = s[s.index("(") + 1:-1].split(", ")
            self.s.append(f'    güvensiz "eşlendi" sar{t}({sa}, {sn})')
            at, n = h()
            self.cikti.append(self.liste(t, self.oku(t, at, n)))
            return
        if ne == "döngü":
            ad, k, n = r.choice(self.esleme)
            boy = SAYI[t][1]
            m = min(4, n // boy)
            for i in range(m):
                self.oku(t, k, i)
            self.s += [f"    her i 0..{m} içinde", f'        göster{t}(güvensiz "eşlendi" bellek<{t}>({ad}, i))', "    son"]
            self.cikti += [self.liste(t, self.oku(t, k, i)) for i in range(m)]
            return
        if ne == "boylar":
            # Okunamayan adresler: bellek yerinde geçer, kopyalanırsa program çöker.
            (a, fa), (b, fb), (c, fc) = (self.tam(r.randrange(9)) for _ in range(3))
            n, m, x = r.randrange(9), r.randrange(9), 8 * r.randrange(512)
            d = r.choice([f"bellek<{t}>({x}, {n})", f"q{t}"])
            self.s.append(f'    yaz(güvensiz "okunmuyor" boylar{t}({a}, {d}, {b}, değiştir bellek<{t}>({x}, {m}), {c}))')
            n = n if "bellek" in d else len(self.w[t, "q"])
            self.cikti.append(str(fa() + fb() + fc() + 10 * n + 1000 * m))
            return
        yazan = ne != "göster"
        s, h, ar, ham = self.parca(t, "p")
        args = [("değiştir " if yazan else "") + s]
        hs, on, hamlar = [h], [], [ham]
        if ne == "karış":
            s2, h2, _, ham2 = self.parca(t, "q", ar)
            (a, fa), (b, fb), (c, fc) = (self.tam(r.randrange(9)) for _ in range(3))
            args, on, hamlar = [a, args[0], b, s2, c], [fa, h, fb, h2, fc], [False, ham, False, ham2, False]
        elif ne == "koy":
            i, x = r.randrange(5), self.deger(t)
            (si, fi) = self.tam(i)
            args += [si, kaynak(t, x)]
            on, hamlar = [h, fi], [ham, False, False]
        elif ne == "altTers":
            i, j = r.randrange(4), r.randrange(6)
            (si, fi), (sj, fj) = self.tam(i), self.tam(j)
            args += [si, sj]
            on, hamlar = [h, fi, fj], [ham, False, False]
        else:
            on = [h]
        if any(hamlar) and r.random() < 0.4:
            onek = 'güvensiz "eşlendi" '
        else:
            onek = ""
            for yer, k in enumerate(hamlar):
                if k:
                    args[yer] = args[yer].replace("bellek<", 'güvensiz "eşlendi" bellek<', 1)
        cagri = f"{ne}{t}({', '.join(args)})"
        self.s.append(f"    {onek}{'yaz(' + cagri + ')' if ne == 'karış' and not onek else cagri}" if ne != "karış" else
                      (f"    yaz({onek}{cagri})"))
        son = [f() for f in on]
        d = [f() for f in son if callable(f)]
        oku, yaz = d[0]
        xs = oku()
        if ne == "göster":
            self.cikti.append(self.liste(t, xs))
        elif ne == "koy":
            if i >= len(xs):
                raise Panik
            xs[i] = x
            yaz(xs)
        elif ne == "ters":
            yaz(xs[::-1])
        elif ne == "değiş":
            yaz([self.degis(t, x) for x in xs])
        elif ne == "altTers":
            if not i <= j <= len(xs):
                raise Panik
            yaz(xs[:i] + xs[i:j][::-1] + xs[j:])
        else:
            ys = d[1][0]()
            self.cikti.append(f"{a_deger(a)} {a_deger(b)} {a_deger(c)} {len(xs)} {len(ys)}")
            m = min(len(xs), len(ys))
            yaz(ys[:m] + xs[m:])
            self.cikti.append(str(len(xs) + len(ys)))

    @staticmethod
    def degis(t, x):
        if t == "ondalık":
            return -x
        if t in BITLER:
            al = BITLER[t][1]
            return x & ~((1 << al[1][1]) - 1 << al[0][1]) | 5 << al[0][1]
        return x ^ 3

    @staticmethod
    def liste(t, xs):
        return "[" + ", ".join(yazim(t, x) for x in xs) + "]"

    def uret(self):
        panikli = self.r.random() < 0.3
        for _ in range(self.r.randrange(6, 16)):
            kayit = len(self.s), len(self.cikti), bytes(self.b), list(self.v), {k: list(v) for k, v in self.w.items()}
            try:
                self.cagri()
            except (Atla, Panik) as h:
                if isinstance(h, Panik) and panikli:
                    self.panik = True
                    break
                # Panik veren çağrı çoğu programda atılır, yoksa sonrası sınanmazdı; yazımı belirsiz değer (sonsuz) her zaman.
                self.s, self.cikti = self.s[:kayit[0]], self.cikti[:kayit[1]]
                self.b[:], self.v[:] = kayit[2], kayit[3]
                for k, v in kayit[4].items():
                    self.w[k][:] = v
        for (t, k), xs in self.w.items():
            self.s.append(f"    yaz({k}{t})")
            if not self.panik:
                self.cikti.append(self.liste(t, xs))
        self.s += ["son", "dene ana()"]
        return "\n".join(self.s) + "\n"


def a_deger(s):
    return s if s.isdigit() else s[3:s.index(")")]


def sina(tohum):
    u = Uret(tohum)
    src = u.uret()
    with tempfile.TemporaryDirectory() as d:
        d = Path(d)
        (d / "p.ent").write_text(src)
        (d / "veri.bin").write_bytes(u.ilk)
        ort = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}
        r = subprocess.run([ENTOBI, "derle", "p.ent", "-o", "p"], cwd=d, env=ort, capture_output=True, text=True)
        if r.returncode:
            return tohum, src, "derlenmedi:\n" + r.stderr, u.panik
        try:
            r = subprocess.run(["./p"], cwd=d, capture_output=True, text=True, timeout=20)
        except subprocess.TimeoutExpired:
            return tohum, src, "bitmedi", u.panik
        sonra = (d / "veri.bin").read_bytes()
    if r.stdout.splitlines() != u.cikti:
        return tohum, src, "çıktı\nbeklenen:\n" + "\n".join(u.cikti) + "\nbulunan:\n" + r.stdout + r.stderr, u.panik
    if r.returncode != (101 if u.panik else 0):
        return tohum, src, f"çıkış {r.returncode}, panik beklentisi {u.panik}\n{r.stderr}", u.panik
    if sonra != bytes(u.b):
        i = next(i for i in range(BOY) if sonra[i] != u.b[i])
        return tohum, src, f"dosyanın {i}. baytı: beklenen {u.b[i]}, bulunan {sonra[i]}", u.panik
    return tohum, src, None, u.panik


def main():
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    bulgu, panik, cagri, ham = 0, 0, 0, 0
    with ThreadPoolExecutor(int(os.environ.get("IS", "2"))) as h:
        for t, src, fark, p in h.map(sina, (tohum * 1_000_003 + i for i in range(n))):
            panik += p
            ham += src.count('bellek<') - src.count("söyledi")
            if fark:
                bulgu += 1
                if bulgu <= 3:
                    print(f"=== {t} ===\n{fark[:1500]}\n")
                if k := os.environ.get("SAKLA"):
                    Path(k).mkdir(parents=True, exist_ok=True)
                    (Path(k) / f"{t}.ent").write_text(src + "\n/* " + fark + " */\n")
    print(f"{n} program, {ham} ham bellek argümanı, {panik} panik: {bulgu} fark")
    sys.exit(bulgu > 0)


if __name__ == "__main__":
    main()
