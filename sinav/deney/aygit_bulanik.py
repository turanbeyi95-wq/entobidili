#!/usr/bin/env python3
"""`aygıt<T>` (öneri 009, §7.3): rastgele programların donanım erişimleri dışarıdan izlenir ↔ Python modeli; yalnız yerel derleme.

  python3 sinav/deney/aygit_bulanik.py 1000 <tohum>

Program bir dosyayı eşler, aygıt gibi kullanır. Sayfa kapalı tutulur: her dokunuşta işletim sistemi programı durdurur; `ptrace` adresi,
komutun yönünü ve genişliğini yazar, sayfayı açar, tek komut yürütür, kapatır. Her okuma yeni rastgele bir değer görür: iki kez okuyan,
okumayı atlayan ya da sırasını değiştiren derleme modelden ayrılır. Karşılaştırılan: erişimlerin listesi (yön, yer, genişlik, yazılan
değer), çıktı, panik. ENTOBI: derleyici ikilisi. SAKLA=<klasör>: ayrışan programları yazar. IS: aynı anda kaç program (2).
"""

import ctypes
import os
import random
import signal
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))
M64 = 2**64 - 1
EN_COK = 4000  # erişim


# ---- izleme ----
class Regs(ctypes.Structure):
    _fields_ = [(n, ctypes.c_ulonglong) for n in "r15 r14 r13 r12 rbp rbx r11 r10 r9 r8 rax rcx rdx rsi rdi orig_rax rip cs eflags rsp ss "
                "fs_base gs_base ds es fs gs".split()]


libc = ctypes.CDLL(None, use_errno=True)
libc.ptrace.argtypes = [ctypes.c_long, ctypes.c_long, ctypes.c_void_p, ctypes.c_void_p]
libc.ptrace.restype = ctypes.c_long
TRACEME, CONT, KILL, STEP, GETREGS, SETREGS, SYSCALL, SETOPTIONS, GETSIGINFO = 0, 7, 8, 9, 12, 13, 24, 0x4200, 0x4202


def pt(ne, pid, a=None, b=None):
    if libc.ptrace(ne, pid, a, b) < 0:
        raise OSError(ctypes.get_errno(), f"ptrace {ne}")


def coz(kod):
    """Komutun belleğe erişimi: (yön, bayt)."""
    i, w16, rex = 0, False, 0
    if kod[i] == 0x66:
        w16, i = True, i + 1
    if 0x40 <= kod[i] < 0x50:
        rex, i = kod[i], i + 1
    tam = 8 if rex & 8 else 2 if w16 else 4
    if kod[i] == 0x0F:
        return {0xB6: ("oku", 1), 0xBE: ("oku", 1), 0xB7: ("oku", 2), 0xBF: ("oku", 2)}.get(kod[i + 1], ("?", 0))
    return {0x8B: ("oku", tam), 0x8A: ("oku", 1), 0x63: ("oku", 4), 0x89: ("yaz", tam), 0x88: ("yaz", 1), 0xC7: ("yaz", tam), 0xC6: ("yaz", 1)}.get(
        kod[i], ("?", 0))


class Izle:
    """Programı koşar; `degerler`: sıradaki okumanın göreceği (yer, bayt) kaynağı."""

    def __init__(self, d, boy, okunan):
        self.boy, self.okunan, self.liste = boy, okunan, []
        self.dosya = os.open(d / "veri.bin", os.O_RDWR)
        with open(d / "cikti", "wb") as o, open(d / "hata", "wb") as h:
            self.p = subprocess.Popen(["./p"], cwd=d, stdout=o, stderr=h, preexec_fn=lambda: libc.ptrace(TRACEME, 0, None, None))
        self.pid = self.p.pid
        self.mem = None
        try:
            self.kod = self.kos()
        finally:
            os.close(self.dosya)
            if self.mem:
                os.close(self.mem)
        self.cikti, self.hata = (d / "cikti").read_text(), (d / "hata").read_text()

    def bekle(self):
        _, st = os.waitpid(self.pid, 0)
        if os.WIFEXITED(st) or os.WIFSIGNALED(st):
            self.p.returncode = os.waitstatus_to_exitcode(st)
            return None
        return os.WSTOPSIG(st)

    def regs(self):
        r = Regs()
        pt(GETREGS, self.pid, None, ctypes.byref(r))
        return r

    def koru(self, izin):
        """Programın içinde mprotect(sayfalar, izin) çalıştırır."""
        eski, r = self.regs(), self.regs()
        r.rax, r.rdi, r.rsi, r.rdx, r.rip, r.orig_rax = 10, self.taban, self.boy, izin, self.cagri, M64
        pt(SETREGS, self.pid, None, ctypes.byref(r))
        pt(STEP, self.pid)
        assert self.bekle() == signal.SIGTRAP
        assert self.regs().rax == 0, "mprotect"
        eski.orig_rax = M64
        pt(SETREGS, self.pid, None, ctypes.byref(eski))

    def kos(self):
        assert self.bekle() == signal.SIGTRAP
        pt(SETOPTIONS, self.pid, None, 1)  # sistem çağrısı durakları ayırt edilir
        giris = True
        while True:  # dosyanın eşlendiği mmap'e kadar
            pt(SYSCALL, self.pid)
            s = self.bekle()
            if s is None:
                return self.p.returncode
            if s != signal.SIGTRAP | 0x80:
                continue
            r = self.regs()
            if not giris and r.orig_rax == 9 and r.r8 < 1000 and r.rax < M64 - 4096 and os.readlink(f"/proc/{self.pid}/fd/{r.r8}").endswith("/veri.bin"):
                break
            giris = not giris
        # Öykünücüyle koşulurken (arm64_sarmal.c) süreç buraya gelene dek iki kez başka programa dönüşür.
        self.mem = os.open(f"/proc/{self.pid}/mem", os.O_RDONLY)
        self.taban, self.cagri = r.rax & ~4095, r.rip - 2
        self.koru(0)
        sinyal = 0
        while True:
            pt(CONT, self.pid, None, sinyal or None)
            s = self.bekle()
            if s is None:
                return self.p.returncode
            sinyal = s
            if s != signal.SIGSEGV:
                continue
            bilgi = (ctypes.c_ulonglong * 16)()
            pt(GETSIGINFO, self.pid, None, ctypes.byref(bilgi))
            yer = bilgi[2] - self.taban
            if not 0 <= yer < self.boy:
                continue
            yon, n = coz(os.pread(self.mem, 15, self.regs().rip))
            if yon == "oku":
                v = self.okunan(len(self.liste), yer, n)
                os.pwrite(self.dosya, v.to_bytes(n, "little"), yer)
            self.koru(3)
            pt(STEP, self.pid)
            if self.bekle() != signal.SIGTRAP:
                self.liste.append(("komut tek adımda bitmedi", yer, n, 0))
                self.p.kill()
                self.bekle()
                return -1
            if yon != "oku":
                v = int.from_bytes(os.pread(self.dosya, n or 8, yer), "little")
            self.liste.append((yon, yer, n, v))
            self.koru(0)
            sinyal = 0
            if len(self.liste) > EN_COK:
                self.p.kill()
                self.bekle()
                return -1


# ---- model ----
class Panik(Exception):
    pass


class Dur(Exception):
    pass


SAYI = {"bayt": (8, 0), "tam8": (8, 1), "doğal16": (16, 0), "tam16": (16, 1), "doğal32": (32, 0), "tam32": (32, 1), "doğal64": (64, 0), "tam": (64, 1)}
BITLER = {"B1": ("bayt", [("a", 1), ("b", 3), ("c", 4)]), "B2": ("doğal16", [("a", 2), ("b", 1), ("c", 13)]),
          "B4": ("doğal32", [("a", 1), ("b", 11), ("c", 20)]), "B8": ("doğal64", [("a", 33), ("b", 1), ("c", 30)])}


def genis(t):
    return SAYI[BITLER[t][0] if t in BITLER else t][0]


def isaretli(t, x):
    b, s = SAYI[BITLER[t][0] if t in BITLER else t]
    return x - 2**b if s and x >> b - 1 else x


class Uret:
    def __init__(self, tohum):
        self.r = random.Random(tohum)
        self.okuma = random.Random(tohum ^ 0x5EED)
        self.yapilar, self.tanim, self.ad = {}, [], 0
        for b, (t, al) in BITLER.items():
            self.tanim += [f"bitler {b}: {t}"] + [f"    {a}: {n} bit" for a, n in al]
            self.tanim += ["    fonksiyon oku(öz) -> tam", "        döndür öz.b.tam()", "    son", "son"]
        ic = [self.yapi([], f"Y{i}") for i in range(self.r.choice([1, 2]))]
        self.kok = self.yapi(ic, "Kart")
        self.fonk = [
            "yapı Kap", "    k: aygıt<Kart>", "    n: tam", "    fonksiyon al(öz) -> aygıt<Kart>", "        döndür öz.k", "    son", "son",
            "fonksiyon iz(x: tam) -> tam", '    yaz("iz {x}")', "    döndür x", "son",
            "fonksiyon üç(a: doğal64, b: doğal64, c: doğal64) -> doğal64", "    döndür a ^ b ^ c", "son",
            "fonksiyon dilimTop(d: dilim<doğal64>, x: doğal64) -> doğal64", "    değişken t = x", "    her y d içinde", "        t ^= y", "    son",
            "    döndür t", "son",
            "fonksiyon ver(k: aygıt<Kart>) -> aygıt<Kart>", "    döndür k", "son",
            "fonksiyon sap(değiştir k: aygıt<Kart>, b: aygıt<Kart>, x: doğal64) -> doğal64", "    k = b", "    döndür x", "son",
        ]

    # ---- tipler: ("yapı", ad, boy, [(alan, uzaklık, tip, büyük)]) | ("dizi", tip, n) | ad ----
    def boy(self, t):
        return genis(t) // 8 if isinstance(t, str) else t[2] if t[0] == "yapı" else self.boy(t[1]) * t[2]

    def yapi(self, ic, ad):
        r, at, alan, satir = self.r, 0, [], []

        def bosluk(n):
            nonlocal at
            if n:
                satir.append(f"    _: dizi<bayt, {n}>")
                at += n
        for i in range(r.randrange(2, 7) if ic else r.randrange(1, 4)):
            if ic and (i == 0 or r.random() < 0.35):
                t = r.choice(ic)
                bosluk(-at % 8)
                buyuk = False
            else:
                t = r.choice(list(SAYI) + list(BITLER))
                bosluk(-at % (genis(t) // 8) + r.choice([0, 0, 0, 8]))
                buyuk = genis(t) > 8 and r.random() < 0.35
            if r.random() < 0.4:
                t = ("dizi", t, r.randrange(1, 5))
            alan.append((f"f{i}", at, t, buyuk))
            satir.append(f"    f{i}: " + self.yaz_tip(t, buyuk))
            at += self.boy(t)
        bosluk(-at % 8)
        self.tanim += [f"yapı {ad} yerleşim {at}"] + satir + ["son"]
        return ("yapı", ad, at, alan)

    def yaz_tip(self, t, buyuk=False):
        if isinstance(t, str):
            return ("büyükUçlu " if buyuk else "") + t
        return t[1] if t[0] == "yapı" else f"dizi<{self.yaz_tip(t[1], buyuk)}, {t[2]}>"

    # ---- çalışırken ----
    def eris(self, yon, yer, n, v=None):
        if len(self.iz) >= EN_COK:
            raise Dur
        if yon == "oku":
            v = self.okuma.getrandbits(8 * n)
        self.iz.append((yon, yer, n, v))
        return v

    def reg_oku(self, yer, t, buyuk):
        n = genis(t) // 8
        v = self.eris("oku", yer, n)
        return isaretli(t, int.from_bytes(v.to_bytes(n, "little"), "big") if buyuk else v)

    def reg_yaz(self, yer, t, buyuk, x):
        n = genis(t) // 8
        self.eris("yaz", yer, n, int.from_bytes((x & 2 ** (8 * n) - 1).to_bytes(n, "big" if buyuk else "little"), "little"))

    # ---- ifadeler: (yazım, hesap(ortam)) ; değerler doğal64 ----
    def kok_yol(self):
        """Kart aygıtını veren ifade."""
        z = self.r.random()
        if z < 0.6:
            s = self.r.choice(["k", "k", "kap.k", "ks[1]"])
            return s, (lambda o: o["k"]) if s == "k" else lambda o: 0
        if z < 0.8:
            s = self.r.choice(["ver(k)", "kap.al()"])
            return s, (lambda o: o["k"]) if s == "ver(k)" else lambda o: 0
        f = self.sira(2, 1)
        return f"ks[{f[0]}]", lambda o: f[1](o) and 0

    def sira(self, n, derin, duz=False):
        """0..n-1 sıra; seyrek olarak dışarıda. `duz`: yalnız 0..n-1 (döngü ve parça sınırı)."""
        r = self.r
        z = r.random()
        if duz and (0.45 <= z < 0.55 or 0.7 <= z < 0.715):
            z = 0.6
        if z < 0.45 or derin <= 0:
            i = r.randrange(n)
            return str(i), lambda o: i
        if z < 0.55:
            i = r.randrange(n)
            return f"-{n - i}", lambda o: i
        if z < 0.7:
            i = r.randrange(n)
            return f"iz({i})", lambda o: o["cikti"].append(f"iz {i}") or i
        if z < 0.715:
            def dis(o):
                o["cikti"].append(f"iz {n + 2}")
                raise Panik
            return f"iz({n + 2})", dis
        if z < 0.8:
            return f"(i % {n})", lambda o: o["i"] % n
        s, f = self.ifade(derin - 1)
        return f"(({s}) % {n}).tam()", lambda o: f(o) % n

    def kayit(self, derin, tur=None):
        """Bir kayda giden yol: (yazım, adres(ortam), tip, büyük)."""
        (s, f), t, buyuk = self.kok_yol(), self.kok, False
        adim = [f]
        while not isinstance(t, str):
            if t[0] == "yapı":
                ad, uzak, t, buyuk = self.r.choice(t[3])
                s += f".{ad}"
                adim.append(lambda o, u=uzak: u)
            else:
                (si, fi), ic = self.sira(t[2], derin), t[1]
                s += f"[{si}]"
                adim.append(lambda o, g=fi, b=self.boy(ic): g(o) * b)
                t = ic
        return s, lambda o: sum(a(o) for a in adim), t, buyuk

    def oku64(self, derin):
        s, f, t, b = self.kayit(derin)
        if t in BITLER:
            z = self.r.random()
            if z < 0.3:
                return f"{s}.sayı().doğal64()" if genis(t) < 64 else f"{s}.sayı()", lambda o: self.reg_oku(f(o), t, b)
            if z < 0.45:
                g = lambda x: (x >> BITLER[t][1][0][1]) & (1 << BITLER[t][1][1][1]) - 1
                return f"{s}.oku().doğal64()", lambda o: g(self.reg_oku(f(o), t, b))
            i = self.r.randrange(3)
            alt, (ad, n) = sum(x[1] for x in BITLER[t][1][:i]), BITLER[t][1][i]
            return f"{s}.{ad}.doğal64()", lambda o: self.reg_oku(f(o), t, b) >> alt & (1 << n) - 1
        if t == "doğal64":
            return s, lambda o: self.reg_oku(f(o), t, b)
        ek = ".sarmalıDoğal64()" if SAYI[t][1] else ".doğal64()"
        return s + ek, lambda o: self.reg_oku(f(o), t, b) & M64

    def ifade(self, derin):
        r = self.r
        z = r.random()
        if derin <= 0 or z < 0.42:
            z = r.random()
            if z < 0.12:  # aygıt değişkeni ifadenin ortasında değişir
                s, yeni = r.choice([("kap.k", 0), ("öteki", self.kok[2])])

                def sap(o):
                    o["k"] = yeni
                    return o["x"]
                return f"sap(değiştir k, {s}, x)", sap
            if z < 0.7:
                return self.oku64(derin)
            if z < 0.85:
                n = r.choice([0, 1, 3, 255, 65535, r.getrandbits(32)])
                return f"{n}.doğal64()", lambda o: n
            return "x", lambda o: o["x"]
        if z < 0.72:
            (a, f), (b, g), op = self.ifade(derin - 1), self.ifade(derin - 1), r.choice("^^|&")
            h = {"^": lambda x, y: x ^ y, "|": lambda x, y: x | y, "&": lambda x, y: x & y}[op]
            return f"({a} {op} {b})", lambda o: h(f(o), g(o))
        if z < 0.8:
            xs = [self.ifade(derin - 2) for _ in range(3)]

            def uc(o):
                a, b, c = [f(o) for _, f in xs]
                return a ^ b ^ c
            return f"üç({', '.join(s for s, _ in xs)})", uc
        if z < 0.88:
            (i, fi), (s, f) = self.sira(3, derin - 1, True), self.ifade(derin - 2)

            def dil(o):
                n, x = fi(o), f(o)
                for y in o["v"][:n]:
                    x ^= y
                return x
            return f"dilimTop(v[0..{i}], {s})", dil
        s, f, t, b = self.kayit(derin - 1)
        return f'"{{{s}}}".uzunluk().doğal64()', lambda o: len(self.metin(t, self.reg_oku(f(o), t, b)))

    def kosul(self, derin):
        (a, f), z = self.ifade(derin - 1), self.r.random()
        k = self.r.choice([1, 1, 3])
        s, g = f"({a} & {k}) == 0", lambda o: f(o) & k == 0
        if z < 0.6 or derin <= 0:
            return s, g
        s2, g2 = self.kosul(derin - 1)
        return (f"({s} ve {s2})", lambda o: g(o) and g2(o)) if z < 0.8 else (f"({s} veya {s2})", lambda o: g(o) or g2(o))

    @staticmethod
    def metin(t, x):
        if t not in BITLER:
            return str(x)
        out, at = [], 0
        for a, n in BITLER[t][1]:
            out.append(f"{a}: {x >> at & (1 << n) - 1}")
            at += n
        return f"{t}({', '.join(out)})"

    # ---- deyimler: satırlar, çalıştır(ortam) ----
    def deyim(self, derin):
        r = self.r
        z = r.random()
        if z < 0.38:
            s, f, t, b = self.kayit(2)
            e, g = self.ifade(2)
            if t in BITLER:
                taban = BITLER[t][0]
                deger = f"{t}.sayıdan({self.cevir(e, taban)})"
            else:
                deger = self.cevir(e, t)

            def yaz(o):
                a = f(o)
                self.reg_yaz(a, t, b, g(o))
            return [f"{s} = {deger}"], yaz
        if z < 0.5:
            s, f, t, b = self.kayit(2)
            return [s], lambda o: self.reg_oku(f(o), t, b) and None
        if z < 0.62:
            s, f, t, b = self.kayit(1)
            s2, f2, t2, b2 = self.kayit(1)

            def goster(o):
                a = self.reg_oku(f(o), t, b)
                c = self.reg_oku(f2(o), t2, b2)
                o["cikti"].append(f"{self.metin(t, a)} {self.metin(t2, c)}")
            return [r.choice([f"yaz({s}, {s2})", f'yaz("{{{s}}} {{{s2}}}")'])], goster
        if z < 0.72:
            e, g = self.ifade(3)

            def ata(o):
                o["x"] = g(o)
            return [f"x = {e}"], ata
        if z < 0.78:
            i = r.randrange(3)
            e, g = self.ifade(2)

            def v_ata(o):
                o["v"][i] = g(o)
            return [f"v[{i}] = {e}"], v_ata
        if z < 0.82:
            return ["yaz(k == ver(k), kap.k == ks[0], k.adres() - a)"], lambda o: o["cikti"].append(f"doğru doğru {o['k']}")
        if derin <= 0:
            return ["yaz(x)"], lambda o: o["cikti"].append(str(o["x"]))
        ic = [self.deyim(derin - 1) for _ in range(r.randrange(1, 4))]
        govde = ["    " + s for ss, _ in ic for s in ss]

        def hepsi(o):
            for _, f in ic:
                f(o)
        if z < 0.9:
            c, h = self.kosul(2)
            return [f"eğer {c} ise"] + govde + ["son"], lambda o: hepsi(o) if h(o) else None
        if z < 0.96:
            n = r.randrange(1, 4)
            e, g = (str(n), lambda o: n) if r.random() < 0.6 else self.sira(4, 1, True)

            def dolas(o):
                eski, son = o["i"], g(o)
                for j in range(son):
                    o["i"] = j
                    hepsi(o)
                o["i"] = eski
            return [f"her i 0..{e} içinde"] + govde + ["son"], dolas
        s, f, t, b = self.kayit(1)

        def bekle(o):
            while self.reg_oku(f(o), t, b) & 1:
                hepsi(o)
        kod = f"{s}.sayı()" if t in BITLER else s
        return [f"döngü ({kod} & 1) == 1 iken"] + govde + ["son"], bekle

    def cevir(self, e, t):
        return f"({e})" if t == "doğal64" else f"({e}).sarmalı{t[0].upper().replace('I', 'İ')}{t[1:]}()"

    def uret(self):
        ds = [self.deyim(2) for _ in range(self.r.randrange(4, 14))]
        bas = ["fonksiyon ana() fırlatır Hata", f'    değişken a = dene dosyaEşle("veri.bin", 0, {2 * self.kok[2]})',
               '    değişken k = güvensiz "eşlendi, başka kullanan yok" aygıt<Kart>(a)',
               f'    değişken öteki = güvensiz "eşlendi" aygıt<Kart>(a + {self.kok[2]})', "    değişken kap = Kap(k, 1)", "    değişken ks = [k, kap.k]",
               "    değişken x: doğal64 = 5", "    değişken v: dizi<doğal64> = [1, 2, 3]", "    değişken i = 1"]
        # Üç programdan birinde yazmaçlar dolu: aygıtın adresi de değerler de çerçeveden okunur.
        dolu = 26 if self.r.random() < 0.33 else 0
        bas += [f"    değişken dolu{j} = v.uzunluk() * {j}" for j in range(dolu)]
        son = [f"    yaz(x, v, i, kap.n, ks.uzunluk(){''.join(f', dolu{j}' for j in range(dolu))})", "son", "dene ana()"]
        self.src = "\n".join(self.tanim + self.fonk + bas + ["    " + s for ss, _ in ds for s in ss] + son) + "\n"
        self.iz = []
        o = {"x": 5, "v": [1, 2, 3], "i": 1, "k": 0, "cikti": []}
        self.kod = 0
        try:
            for _, f in ds:
                f(o)
            o["cikti"].append(" ".join(map(str, [o["x"], o["v"], 1, 1, 2, *(3 * j for j in range(dolu))])))
        except Panik:
            self.kod = 101
        except Dur:
            return False
        self.cikti = o["cikti"]
        return True


def sina(tohum):
    u = Uret(tohum)
    if not u.uret():
        return tohum, u.src, None, 0, 0
    with tempfile.TemporaryDirectory() as d:
        d = Path(d)
        (d / "p.ent").write_text(u.src)
        (d / "veri.bin").write_bytes(b"\xa5" * 4096)
        r = subprocess.run([ENTOBI, "derle", "p.ent", "-o", "p"], cwd=d, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"}, capture_output=True, text=True)
        if r.returncode:
            return tohum, u.src, "derlenmedi:\n" + r.stderr, 0, 0

        def okunan(k, yer, n):
            # Model o sırada okuma bekliyorsa onun değeri; ayrışmışsa ne okunduğu önemsiz.
            return u.iz[k][3] & 2 ** (8 * n) - 1 if k < len(u.iz) else 0
        z = Izle(d, 4096, okunan)
    n = len(u.iz)
    for k, (a, b) in enumerate(zip(u.iz + [None], z.liste + [None])):
        if a != b:
            return tohum, u.src, f"{k}. erişim: beklenen {a}, bulunan {b}", n, u.kod
    if z.cikti.splitlines() != u.cikti:
        return tohum, u.src, "çıktı\nbeklenen:\n" + "\n".join(u.cikti) + "\nbulunan:\n" + z.cikti + z.hata, n, u.kod
    if z.kod != u.kod:
        return tohum, u.src, f"çıkış {z.kod}, beklenen {u.kod}\n{z.hata}", n, u.kod
    return tohum, u.src, None, n, u.kod


def main():
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    bulgu = erisim = panik = 0
    with ProcessPoolExecutor(int(os.environ.get("IS", "2"))) as h:
        for t, src, fark, e, kod in h.map(sina, (tohum * 1_000_003 + i for i in range(n)), chunksize=8):
            erisim, panik = erisim + e, panik + (kod != 0)
            if fark:
                bulgu += 1
                if bulgu <= 3:
                    print(f"=== {t} ===\n{fark[:1200]}\n")
                if k := os.environ.get("SAKLA"):
                    Path(k).mkdir(parents=True, exist_ok=True)
                    (Path(k) / f"{t}.ent").write_text(src + "\n/* " + fark + " */\n")
    print(f"{n} program, {erisim} erişim, {panik} panik: {bulgu} fark")
    sys.exit(bulgu > 0)


if __name__ == "__main__":
    main()
