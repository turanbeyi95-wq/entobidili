"""Metinden sayı: "…".ondalık(), "…".tam() ve "…".tam(taban) ↔ Python (kesin yuvarlama). Sanal makine ve yerel derleme.

python3 sinav/deney/sayi_oku.py <sayı> <tohum>
"""
import os
import random
import re
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from decimal import Decimal, getcontext

getcontext().prec = 1200
E = os.environ.get("ENTOBI", "target/release/entobi")
ENV = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}
f = lambda n: struct.unpack("<d", struct.pack("<Q", n))[0]
SONSUZ = 0x7FF << 52
D = r"\d+(?:_\d+)*"
TAM = re.compile(rf"[+-]?{D}\Z", re.A)
OND = re.compile(rf"[+-]?(?:{D}(?:[.,](?:{D})?)?|[.,]{D})(?:[eE][+-]?{D})?\Z", re.A)


def orta(n):
    """f(n) ile bir büyüğünün tam ortası, bütün basamaklarıyla."""
    b = Decimal(f(n + 1)) if n + 1 < SONSUZ else Decimal(2) ** 1024
    return (Decimal(f(n)) + b) / 2


def zor(r):
    n = r.choice([r.randrange(SONSUZ), r.randrange(1 << r.randint(1, 54)), r.randrange(SONSUZ - 5, SONSUZ), r.randrange(0x7FF) << 52, r.randrange(1 << 52, 1 << 54), struct.unpack("<Q", struct.pack("<d", float(r.randrange(1 << r.randint(1, 63)))))[0]])
    k = r.randrange(9)
    if k == 0:
        return repr(f(n))
    if k == 1:
        return f"{f(n):.{r.randint(0, 40)}e}"
    if k < 6:
        x = orta(n) if r.random() < 0.8 else Decimal(f(n))
        s, d, e = x.as_tuple()
        d = "".join(map(str, d))
        if k == 3:  # hemen üstü
            d, e = d + "0" * r.choice([0, 3, 60, 900]) + "1", None
        if k == 4 and d.strip("0"):  # hemen altı
            i = r.choice([3, 60, 900])
            d, e = str(int(d) * 10**i - 1).zfill(len(d) + i), None
        if k == 5:
            d, e = d[: r.randint(1, len(d))], None
        if e is None:
            e = x.as_tuple()[2] + len(x.as_tuple()[1]) - len(d)
        i = r.choice([0, len(d), r.randint(0, len(d))])
        return f"{d[:i]}.{d[i:]}e{e + len(d) - i}"
    if k == 6:
        return f"{r.randrange(10 ** r.randint(1, 25))}e{r.randint(-360, 320)}"
    if k == 7:
        return "0" * r.randint(0, 30) + r.choice([".", ","]) + "0" * r.randint(0, 400) + str(r.randrange(10**19)) + r.choice(["", f"e{r.randint(-30, 400)}"])
    return str(r.randrange(10 ** r.randint(1, 20)))


def boz(r, s):
    for _ in range(r.randint(1, 3)):
        i = r.randint(0, len(s))
        s = s[:i] + r.choice(["_", ".", ",", "e", "E", "-", "+", " ", "\t", "0", "9", "ç", "\u00a0", "x", "E-5", "/", ":", "\0"]) + s[i + r.randint(0, 1) :]
    return s


def bekle(s, ondalik):
    # Python'un strip'i ek olarak \x1c-\x1f'yi boşluk sayar; üretilmiyor.
    t = s.strip()
    if not t:
        return "Boş"
    if not (OND if ondalik else TAM).match(t):
        return "Geçersiz " + t
    t2 = t.replace("_", "").replace(",", ".")
    x = float(t2) if ondalik else int(t2)
    if x in (float("inf"), float("-inf")) or not ondalik and not -(2**63) <= x < 2**63:
        return "Taşma " + t
    return repr(x)


def tabanli(r):
    """Verilen tabanda yazılmış, yarısı 64 bit sınırında, bir kısmı bozuk sayı."""
    t = r.randint(2, 16)
    n, b = r.choice([r.getrandbits(r.randint(1, 66)), 2**63 + r.randint(-3, 3), 2**64 + r.randint(-1, 1), 0]), ""
    while n or not b:
        n, k = divmod(n, t)
        b = "0123456789abcdef"[k] + b
    s = r.choice(["", "", "-", "+"]) + "0" * r.choice([0, 0, 0, 1, 70]) + r.choice([b, b.upper()])
    if r.random() < 0.3 and len(s) > 2:
        i = r.randint(1, len(s) - 1)
        s = s[:i] + "_" + s[i:]
    if r.random() < 0.3:
        i = r.randint(0, len(s))
        s = s[:i] + r.choice([*"0123456789abcdefgAFG@`_-+ x", "ı", "\t"]) + s[i + r.randint(0, 1) :]
    return s, t


def bekle_taban(s, taban):
    t, b = s.strip(), "0123456789abcdef"[:taban]
    if not t:
        return "Boş"
    if not re.match(rf"[+-]?[{b}]+(?:_[{b}]+)*\Z", t, re.A | re.I) or "ı" in t:
        return "Geçersiz " + t
    x = int(t.replace("_", ""), taban)
    return str(x) if -(2**63) <= x < 2**63 else "Taşma " + t


def parca(a):
    tohum, n, kl = a
    r = random.Random(tohum)
    ss = []
    for i in range(n):
        s = zor(r)
        if r.random() < 0.25:
            s = "0" * r.choice([0, 0, 25]) + str(abs(r.choice([2**63, 2**64, 10**19, 10**18, 0]) + r.randint(-3, 3)))
        if r.random() < 0.3:
            s = r.choice("+-") + s
        if r.random() < 0.2 and len(s) < 60:
            s = boz(r, s)
        ss.append(s)
    kac = lambda s: '"' + s.replace("\\", "\\\\").replace("\t", "\\t") + '"'
    p, o = f"{kl}/{tohum}.ent", f"{kl}/{tohum}"
    kod = "fonksiyon ne(h: SayıHatası) -> metin\n    eşle h\n        SayıHatası.Boş => döndür \"Boş\"\n        SayıHatası.Geçersiz(g, _) => döndür \"Geçersiz \" + g\n        SayıHatası.Taşma(g) => döndür \"Taşma \" + g\n    son\nson\n"
    kod += "fonksiyon ana()\n    her s [" + ",\n".join(map(kac, ss)) + "] içinde\n"
    for y in ("ondalık", "tam"):
        kod += f"        eşle s.{y}()\n            Tamam(x) => yaz(x)\n            Hatalı(h) => yaz(ne(h))\n        son\n"
    tt = [tabanli(r) for _ in range(n)]
    kod += "    son\n    sabit t = [" + ", ".join(str(t) for _, t in tt) + "]\n    her i, s [" + ",\n".join(kac(s) for s, _ in tt) + "] içinde\n"
    kod += "        eşle s.tam(t[i])\n            Tamam(x) => yaz(x)\n            Hatalı(h) => yaz(ne(h))\n        son\n"
    open(p, "w").write(kod + "    son\nson\nana()\n")
    b = "".join(bekle(s, y) + "\n" for s in ss for y in (True, False)) + "".join(bekle_taban(*x) + "\n" for x in tt)
    d = subprocess.run([E, "derle", p, "-o", o], capture_output=True, text=True, env=ENV)
    if d.returncode:
        return [("derlenmedi", d.stderr[:600])]
    out = []
    for ad, k in (("makine", [E, p]), ("yerel", [o])):
        c = subprocess.run(k, capture_output=True, timeout=60)
        c1 = c.stdout.decode(errors="replace")
        if c1 != b or c.returncode:
            i = next((i for i, (x, y) in enumerate(zip(c1.split("\n"), b.split("\n"))) if x != y), -1)
            out.append((ad, c.returncode, (ss[i // 2] if i < 2 * len(ss) else str(tt[i - 2 * len(ss)]))[:300], c1.split("\n")[i][:200], b.split("\n")[i][:200]))
    return out


if __name__ == "__main__":
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    with tempfile.TemporaryDirectory() as kl, ThreadPoolExecutor(3) as h:
        fark = [x for y in h.map(parca, [(tohum * 100000 + i, 1000, kl) for i in range(n // 1000)]) for x in y]
    print(f"{n} metin, fark {len(fark)}")
    for x in fark[:6]:
        print(*x, sep="\n  ")
    sys.exit(bool(fark))
