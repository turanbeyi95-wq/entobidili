#!/usr/bin/env python3
"""Değer anlamının rastgele sınaması (öneri 005): rastgele üretilen programların çıktısı Python'daki derin kopya
modeliyle karşılaştırılır (her atama, argüman ve kaba koyma `copy.deepcopy`dir).

    python3 sinav/deney/deger_bulanik.py [program sayısı] [tohum] [entobi ikilisi]

Fark çıkarsa program `/tmp` altındaki geçici klasöre yazılır, yolu ve ilk farklı satır basılır, çıkış kodu 1 olur.
"""
import os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy as c
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
N = int(sys.argv[1]) if len(sys.argv) > 1 else 2000
TOHUM = int(sys.argv[2]) if len(sys.argv) > 2 else 1
EXE = sys.argv[3] if len(sys.argv) > 3 else os.environ.get("ENTOBI") or str(KOK / "target/release/entobi")

BAS = """yapı K
    d: dizi<K> = []
    h: harita<metin, K> = [:]
    s: K? = yok
    n: tam = 0
    fonksiyon al(değiştir öz, v: K)
        öz.d.ekle(v)
        öz.s = öz
        öz.h["m"] = v
        öz.n += v.n
    son
    fonksiyon kendi(değiştir öz) -> K
        öz.d.ekle(öz)
        öz.n += 1
        döndür öz
    son
    fonksiyon oku2(öz) -> K
        değişken y = öz
        y.n += 100
        döndür y
    son
son
fonksiyon koy(değiştir k: K, v: K) -> K
    k.d.ekle(v)
    değişken eski = k
    k.n += 7
    k.d[0] = k
    döndür eski
son
fonksiyon oynat(değiştir d: dizi<K>, v: K)
    d.ekle(v)
    d[0].s = v
    d[0].d = d
son
"""


class K:
    def __init__(s, d=None, h=None, s_=None, n=0):
        s.d, s.h, s.s, s.n = d or [], h or {}, s_, n

    def __repr__(s):
        h = "[" + (", ".join(f'"{a}": {v}' for a, v in s.h.items()) or ":") + "]"
        return f"K(d: {s.d}, h: {h}, s: {'yok' if s.s is None else s.s}, n: {s.n})"


def boy(k):
    return 1 + sum(map(boy, k.d)) + sum(map(boy, k.h.values())) + (boy(k.s) if k.s else 0)


class Uret:
    def __init__(self, r, yerel):
        self.r, self.kok, self.kod, self.cikti = r, {}, [], []
        self.g = "    " if yerel else ""
        for a in "abc":
            self.kok[a] = K(n=r.randrange(9))
            self.yaz(f"değişken {a} = K(n: {self.kok[a].n})")
        self.kok["p"] = K(d=[K(n=1), K(n=2)])  # p dizisi: sanal kökün d alanı
        self.yaz("değişken p = [K(n: 1), K(n: 2)]")

    def yaz(self, s, der=0):
        self.kod.append(self.g + "    " * der + s)

    def yol(self, haric=None):
        """Rastgele K yeri: (metin, nesne, yaz(nesne), kök)."""
        r = self.r
        ad = r.choice([x for x in "abcp" if x != haric])
        k = self.kok[ad]
        if ad == "p":
            i = r.randrange(len(k.d))
            m, ata, kap, anahtar = f"p[{self.ind(i)}]", None, k.d, i
        else:
            m, kap, anahtar = ad, self.kok, ad
        for _ in range(r.choice([0, 0, 1, 1, 2, 3])):
            o = kap[anahtar]
            sec = [("d", i) for i in range(len(o.d))] + [("h", a) for a in o.h]
            if not sec:
                break
            t, i = r.choice(sec)
            m += f".d[{self.ind(i)}]" if t == "d" else f'.h["{i}"]'
            kap, anahtar = (o.d if t == "d" else o.h), i
        return m, kap, anahtar, ad

    def ind(self, i):
        return f"i{i}" if i < 3 and self.r.random() < 0.4 else str(i)

    def deger(self, haric=None):
        m, kap, a, _ = self.yol(haric)
        v = c(kap[a])
        t = self.r.randrange(10)
        if t >= 8:
            # Değer veren `eğer`/`eşle` (öneri 017): seçilen kol kopyadır.
            m2, kap2, a2, _ = self.yol(haric)
            v2, tek = c(kap2[a2]), v.n % 2 != 0
            if t == 8:
                return f"(eğer {m}.n % 2 == 0 ise {m} yoksa {m2} son)", v2 if tek else v
            return f"(eşle {m}.n % 2 == 0\n    doğru => {m}\n    yanlış => {m2}\nson)", v2 if tek else v
        if t == 0:
            return f"K(s: {m}, n: 3)", K(s_=v, n=3)
        if t == 1:
            return f"K(d: [{m}, {m}])", K(d=[c(v), c(v)])
        if t == 2:
            y = c(v)
            y.n += 100
            return f"{m}.oku2()", y
        if t == 3 and v.s is None:
            return f"({m}.s ?? {m})", v
        return m, v

    def adim(self):
        r = self.r
        m, kap, a, ad = self.yol()
        o = kap[a]
        t = r.randrange(17)
        if t == 0:
            e, v = self.deger(); self.yaz(f"{m} = {e}"); kap[a] = v
        elif t == 1:
            e, v = self.deger(); self.yaz(f"{m}.d.ekle({e})"); o.d.append(v)
        elif t == 2:
            e, v = self.deger(); x = r.choice("mn"); self.yaz(f'{m}.h["{x}"] = {e}'); o.h[x] = v
        elif t == 3:
            e, v = self.deger(); self.yaz(f"{m}.s = {e}"); o.s = v
        elif t == 4:
            self.yaz(f"{m}.n += 1"); o.n += 1
        elif t == 5:
            m2, k2, a2, _ = self.yol(); v = c(k2[a2].d); self.yaz(f"{m}.d = {m2}.d"); o.d = v
        elif t == 6:
            m2, k2, a2, _ = self.yol(); v = c(o.d) + c(k2[a2].d); self.yaz(f"{m}.d = {m}.d + {m2}.d"); o.d = v
        elif t == 7:
            m2, k2, a2, _ = self.yol(); v = c(k2[a2].h); self.yaz(f"{m}.h = {m2}.h"); o.h = v
        elif t == 8:
            e, v = self.deger(); self.yaz(f"{m}.d.araya(0, {e})"); o.d.insert(0, v)
        elif t == 9:
            m2, k2, a2, _ = self.yol(); v = c(k2[a2].d); self.yaz(f"{m}.d.ekleHepsi({m2}.d)"); o.d.extend(v)
        elif t == 10:
            e, v = self.deger(ad)
            self.yaz(f"{m}.al({e})")
            o.d.append(c(v)); o.s = c(o); o.h["m"] = c(v); o.n += v.n
        elif t == 11:
            m2, k2, a2, ad2 = self.yol(ad)
            self.yaz(f"{m2} = {m}.kendi()")
            o.d.append(c(o)); o.n += 1; k2[a2] = c(o)
        elif t == 12:
            e, v = self.deger(ad)
            y = r.choice([x for x in "abc" if x != ad])
            self.yaz(f"{y} = koy(değiştir {m}, {e})")
            o.d.append(v); eski = c(o); o.n += 7; o.d[0] = c(o); self.kok[y] = eski
        elif t == 13:
            e, v = self.deger(ad)
            self.yaz(f"oynat(değiştir {m}.d, {e})")
            o.d.append(c(v)); o.d[0].s = c(v); o.d[0].d = c(o.d)
        elif t == 14:
            e, v = self.deger(ad)
            self.yaz(f"her değiştir x {m}.d içinde"); self.yaz("x.d.ekle(x)", 1); self.yaz(f"x.s = {e}", 1); self.yaz("son")
            for x in o.d:
                x.d.append(c(x)); x.s = c(v)
        elif t == 15:
            e, v = self.deger(ad)
            self.yaz("eğer doğru ise"); self.yaz(f"değiştir z = {m}", 1); self.yaz("z.d.ekle(z)", 1)
            self.yaz(f"z.d[0].d.ekle({e})", 1); self.yaz("z.s = z", 1); self.yaz("son")
            o.d.append(c(o)); o.d[0].d.append(v); o.s = c(o)
        elif t == 16:
            y = r.choice("abc")
            self.yaz(f"her x {m}.d içinde"); self.yaz(f"{y}.d.ekle(x)", 1); self.yaz(f"{y}.s = x", 1); self.yaz("son")
            for x in c(o.d):
                self.kok[y].d.append(c(x)); self.kok[y].s = c(x)
        for ad in "abc":
            if boy(self.kok[ad]) > 150:
                self.yaz(f"{ad} = K(n: 4)"); self.kok[ad] = K(n=4)
        if boy(self.kok["p"]) > 150 or not self.kok["p"].d:
            self.yaz("p = [K(n: 5)]"); self.kok["p"].d = [K(n=5)]
        w = r.choice("abcp")
        self.yaz(f'yaz("{len(self.cikti)}", {w})')
        self.cikti.append(f"{len(self.cikti)} {self.kok[w].d if w == 'p' else self.kok[w]}")


def bir(no):
    r = random.Random(TOHUM * 1_000_003 + no)
    yerel = no % 2 == 0
    u = Uret(r, yerel)
    for _ in range(40):
        u.adim()
    for w in "abcp":
        u.yaz(f'yaz("{w}", {w})')
        u.cikti.append(f"{w} {u.kok[w].d if w == 'p' else u.kok[w]}")
    ind = "değişken i0 = 0\ndeğişken i1 = 1\ndeğişken i2 = 2\n"
    govde = "\n".join(u.kod)
    kod = BAS + ind + (f"fonksiyon ana()\n{govde}\nson\nana()\n" if yerel else govde + "\n")
    p = Path(KLASOR) / f"p{no}.ent"
    p.write_text(kod, encoding="utf-8")
    s = subprocess.run([EXE, str(p)], capture_output=True, text=True, timeout=60)
    cik = s.stdout.splitlines()
    if s.returncode == 0 and cik == u.cikti:
        p.unlink()
        return None
    i = next((i for i, (x, y) in enumerate(zip(cik, u.cikti)) if x != y), min(len(cik), len(u.cikti)))
    hata = "\n".join(x for x in s.stderr.splitlines() if x.startswith(("hata", "panik", "iç hata", " -->", "  -->")))[:300]
    return f"{p}: satır {i}\n  beklenen {''.join(u.cikti[i:i + 1])[:200]}\n  bulunan  {''.join(cik[i:i + 1])[:200]}\n  {hata}"


if __name__ == "__main__":
    KLASOR = tempfile.mkdtemp(prefix="entobi-bulanik-")
    with ThreadPoolExecutor(4) as ex:
        kotu = [x for x in ex.map(bir, range(N)) if x]
    for x in kotu[:5]:
        print(x)
    print(f"{N} program, {len(kotu)} farklı")
    if not kotu:
        Path(KLASOR).rmdir()
    sys.exit(bool(kotu))
