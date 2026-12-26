#!/usr/bin/env python3
"""`standart/desen` (öneri 011) ↔ Python `re`: rastgele desenler ve metinler; sanal makine = yerel = Python.

  python3 sinav/deney/desen_bulanik.py 20000 <tohum>      # eşleşme yeri, öbekler, hepsi, böl, dönüştür; bozuk desenler çökertmez
  python3 sinav/deney/desen_bulanik.py --harfler          # harf sınıfları bütün Unicode'da
  python3 sinav/deney/desen_bulanik.py --adim             # süre: metin iki katına çıkınca süre en çok üç katına çıkar

Harf kümeleri Python'a, sınama alfabesindeki üyeleri tek tek yazılarak verilir; `re`nin kendi sınıflarına güvenilmez.
"""

import os
import random
import re
import signal
import subprocess
import sys
import tempfile
import time
import unicodedata
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))
ALFABE = "aabbcABIıİiçÇğ019 ._-'@\0\n\tßé日ʼ٣😀"

SURUCU = r'''kullan standart/desen
fonksiyon aç(m: metin) -> metin
    döndür m.değiştir("␤", "\n")
son
fonksiyon kapa(m: metin) -> metin
    döndür m.değiştir("\n", "␤")
son
fonksiyon eşleşme(e: desen.Eşleşme, adlar: tam) -> metin
    değişken s = "{e.baş}-{e.bitiş}<{e.metin}>"
    her i 0..adlar içinde
        değişken o = e.al("g{i}")
        eğer o == yok ise
            s += "|yok"
        yoksa
            s += "|<{o}>"
        son
    son
    döndür s
son
döngü
    değişken kalıp = oku()
    eğer kalıp == yok ise
        dur
    son
    değişken m = aç(oku() ?? "")
    değişken ayar = (oku() ?? "").böl(" ")
    değişken adlar = ayar[1].tam() yakala _ => 0
    eşle desen.yeni(aç(kalıp), harfAyrımı: ayar[0] == "1")
        Hatalı(h) => yaz("HATA {h.konum} {kapa(h.açıklama)}")
        Tamam(d) =>
            değişken b = d.bul(m)
            değişken t = d.bütünü(m)
            değişken s = "yok"
            eğer b != yok ise
                s = eşleşme(b, adlar)
            son
            eğer t != yok ise
                s += " bütün " + eşleşme(t, adlar)
            son
            eğer d.uyuyorMu(m) != (t != yok) ise
                s += " UYUŞMAZ"
            son
            her e d.hepsi(m) içinde
                s += " ; " + eşleşme(e, adlar)
            son
            s += " böl {d.böl(m)} değ <" + d.değiştir(m, "#") + "> dön <" + d.dönüştür(m, fonksiyon(e: desen.Eşleşme) -> metin
                döndür "[" + e.metin + "]"
            son) + ">"
            yaz(kapa(s))
    son
son
'''


def kucuk(c):
    return "ı" if c == "I" else "i" if c == "İ" else c.lower()


def buyuk(c):
    return "İ" if c == "i" else "I" if c == "ı" else c.upper()


def tek(c, f):
    x = f(c)
    return x if len(x) == 1 else c


HARF = lambda c: unicodedata.category(c)[0] == "L"
SINIF = {
    "harf": HARF,
    "büyükHarf": lambda c: HARF(c) and kucuk(c) != c,
    "küçükHarf": lambda c: HARF(c) and buyuk(c) != c,
    "rakam": lambda c: c in "0123456789",
    "boşluk": str.isspace,
    "herhangi": lambda c: True,
}
UYELER = "".join(dict.fromkeys(ALFABE))
SOZCUK = "[" + "".join(re.escape(c) for c in UYELER if HARF(c) or c in "0123456789_") + "]"
YER = {
    "baş": r"\A",
    "bitiş": r"\Z",
    "satırBaşı": r"(?:\A|(?<=\n))",
    "satırBitişi": r"(?:\Z|(?=\n))",
    "sözcükSınırı": f"(?:(?<={SOZCUK})(?!{SOZCUK})|(?<!{SOZCUK})(?={SOZCUK}))",
}


class Uretici:
    def __init__(self, r):
        self.r, self.ad, self.ayrim = r, 0, r.random() < 0.7

    def kume(self, uye):
        """Alfabenin `uye`yi sağlayan harfleri; ayrım yoksa küçüğü ya da büyüğü sağlayan da."""
        u = [c for c in UYELER if uye(c) or not self.ayrim and (uye(tek(c, kucuk)) or uye(tek(c, buyuk)))]
        return u

    @staticmethod
    def re_kume(u):
        return "[" + "".join(re.escape(c) for c in u) + "]" if u else r"(?!)"

    def bosluk(self):
        return self.r.choice([" ", " ", "  ", "\n"])

    def atom(self, d):
        """(desen, re, boş olabilir mi)"""
        r, z = self.r, self.r.random()
        if z < 0.40:
            m = "".join(r.choice(ALFABE) for _ in range(r.choice([1, 1, 1, 2, 3])))
            return "'" + m.replace("'", "''") + "'", "".join(self.re_kume(self.kume(lambda x, c=c: x == c)) for c in m), False
        if z < 0.55:
            s = r.choice(list(SINIF))
            return s, self.re_kume(self.kume(SINIF[s])), False
        if z < 0.59:
            s = r.choice(list(SINIF)[:5])
            c = r.choice(ALFABE)
            yazim, uye = (s, SINIF[s]) if r.random() < 0.5 else ("'" + c.replace("'", "''") + "'", lambda x: x == c)
            u = self.kume(uye)
            return "değil " + yazim, self.re_kume([x for x in UYELER if x not in u]), False
        if z < 0.68:
            parca, sinav = [], []
            for _ in range(r.randint(1, 3)):
                y = r.random()
                if y < 0.4:
                    m = "".join(r.choice(ALFABE) for _ in range(r.randint(1, 3)))
                    parca.append("'" + m.replace("'", "''") + "'")
                    sinav.append(lambda c, m=m: c in m)
                elif y < 0.7:
                    a, b = sorted(r.choice("abcz019AZı") for _ in range(2))
                    parca.append(f"'{a}'..'{b}'")
                    sinav.append(lambda c, a=a, b=b: a <= c <= b)
                else:
                    s = r.choice(list(SINIF)[:5])
                    parca.append(s)
                    sinav.append(SINIF[s])
            u = self.kume(lambda c: any(f(c) for f in sinav))
            metin = "[" + self.bosluk().join(parca) + "]"
            if r.random() < 0.4:
                return "değil " + metin, self.re_kume([c for c in UYELER if c not in u]), False
            return metin, self.re_kume(u), False
        if z < 0.76:
            s = r.choice(list(YER))
            return s, YER[s], True
        if d <= 0:
            return "rakam", self.re_kume(self.kume(SINIF["rakam"])), False
        if r.random() < 0.5:
            ad, self.ad = f"g{self.ad}", self.ad + 1
            m, p, b = self.secenek(d - 1)
            return f"{ad}: ({m})", f"(?P<{ad}>{p})", b
        m, p, b = self.secenek(d - 1)
        return f"({m})", f"(?:{p})", b

    def tekrarli(self, d):
        r = self.r
        m, p, b = self.atom(d)
        if r.random() < 0.55:
            return m, p, b
        p = f"(?:{p})"
        az = r.randint(0, 3)
        cok = az + r.randint(0, 2)
        ek, py, az = r.choice([("?", "?", 0), ("*", "*", 0), ("+", "+", 1), (f" {az}", f"{{{az}}}", az), (f" {az}..={cok}", f"{{{az},{cok}}}", az), (f" {az}..", f"{{{az},}}", az)])
        if b and (cok > 1 or py[-1] in "*+" or ek.endswith("..")) and "(?P" in p:
            # Boş uyabilen parçanın tekrarında motorlar öbekleri farklı doldurur; öbeksizse yinelenir.
            return m, p, b
        if r.random() < 0.3:
            ek, py = ek + " kısa", py + "?"
        return m + ek, p + py, b or az == 0

    def sira(self, d):
        x = [self.tekrarli(d) for _ in range(self.r.choice([1, 1, 2, 2, 3, 4]))]
        return self.bosluk().join(a for a, _, _ in x), "".join(b for _, b, _ in x), all(c for _, _, c in x)

    def secenek(self, d):
        x = [self.sira(d) for _ in range(self.r.choice([1, 1, 1, 2, 3]))]
        return " veya ".join(a for a, _, _ in x), "|".join(b for _, b, _ in x), any(c for _, _, c in x)


def yaz_eslesme(e, adlar):
    return f"{e.start()}-{e.end()}<{e.group()}>" + "".join("|yok" if e[f"g{i}"] is None else f"|<{e[f'g{i}']}>" for i in range(adlar))


def model(p, m, adlar):
    d = re.compile(p)
    b, t = d.search(m), d.fullmatch(m)
    s = yaz_eslesme(b, adlar) if b else "yok"
    if t:
        s += " bütün " + yaz_eslesme(t, adlar)
    hepsi, i, onceki = [], 0, -1
    while i <= len(m):
        e = d.search(m, i)
        if not e:
            break
        i = i + 1 if e.end() == i else e.end()
        if e.start() != e.end() or e.start() != onceki:
            hepsi.append(e)
        onceki = e.end()
    parca, i, don = [], 0, ""
    for e in hepsi:
        parca.append(m[i:e.start()])
        don += m[i:e.start()] + "[" + e.group() + "]"
        i = e.end()
    parca.append(m[i:])
    kac = {"\n": "\\n", "\t": "\\t", '"': '\\"', "\\": "\\\\"}
    liste = "[" + ", ".join('"' + "".join(kac.get(c, c) for c in x) + '"' for x in parca) + "]"
    s += "".join(" ; " + yaz_eslesme(e, adlar) for e in hepsi)
    return (s + f" böl {liste} değ <{'#'.join(parca)}> dön <{don}{m[i:]}>").replace("\n", "␤")


def hazirla(d, kaynak):
    (Path(d) / "s.ent").write_text(kaynak)
    subprocess.run([ENTOBI, "derle", "s.ent", "-o", "s"], cwd=d, check=True, capture_output=True)
    return [("sanal makine", [ENTOBI, "s.ent"]), ("yerel", ["./s"])]


# Unicode 16'lı Python ile doğrulanmış sonuçlar (25.12.2026): başka sürümlü Python'da hakem budur.
UNICODE16 = {"harf": (141028, 353536477), "büyükHarf": (1418, 696502047), "küçükHarf": (1511, 847769878)}


def harfler():
    """Her sınıf, her Unicode harfinde; `harfAyrımı: yanlış` ile `metin`in kendi dönüşümü."""
    kaynak = r'''kullan standart/desen
her ad ["harf", "büyükHarf", "küçükHarf", "rakam", "boşluk", "herhangi"] içinde
    değişken d = desen.yeni(ad) yakala h => panik(h.mesaj())
    değişken s = 0
    değişken n = 0
    her c 0..0x110000 içinde
        eğer (c < 0xd800 veya c > 0xdfff) ve d.uyuyorMu(harfKodundan(c)) ise
            n += 1
            s = (s * 31 + c) % 1000000007
        son
    son
    yaz(ad, n, s)
son
'''
    with tempfile.TemporaryDirectory() as d:
        yollar = hazirla(d, kaynak)
        cikti = subprocess.run(yollar[1][1], cwd=d, capture_output=True, text=True).stdout.splitlines()
    hata = 0
    for satir, (ad, f) in zip(cikti, SINIF.items(), strict=True):
        n = s = 0
        for c in range(0x110000):
            if not 0xD800 <= c <= 0xDFFF and f(chr(c)):
                n, s = n + 1, (s * 31 + c) % 1000000007
        # Unicode 17 bu iki harfe büyük karşılık ekledi (Rust 17, Python 3.14 dahil 16).
        if ad == "küçükHarf":
            n = s = 0
            for c in range(0x110000):
                if not 0xD800 <= c <= 0xDFFF and (f(chr(c)) or c in (0xA7D3, 0xA7D5)):
                    n, s = n + 1, (s * 31 + c) % 1000000007
        # Python'un isspace'i 0x1c–0x1f denetim harflerini de boşluk sayar; White_Space özelliği saymaz.
        if ad == "boşluk":
            n = s = 0
            for c in range(0x110000):
                if chr(c).isspace() and not 0x1C <= c <= 0x1F:
                    n, s = n + 1, (s * 31 + c) % 1000000007
        if unicodedata.unidata_version != "16.0.0" and ad in UNICODE16:
            n, s = UNICODE16[ad]
        ayni = satir == f"{ad} {n} {s}"
        hata += not ayni
        print(satir, "✓" if ayni else f"✗ Python: {n} {s}")
    return hata


def adim():
    kaynak = r'''kullan standart/desen
değişken a = argümanlar()
değişken n = a[1].tam() yakala _ => 0
değişken d = desen.yeni(a[0]) yakala h => panik(h.mesaj())
değişken m = "a".tekrarla(n)
değişken t = geçenSüre()
yaz(d.uyuyorMu(m) veya d.bul(m) != yok, geçenSüre() - t)
'''
    hata = 0
    with tempfile.TemporaryDirectory() as d:
        for ad, k in hazirla(d, kaynak):
            for kalip in ["(('a'*)*)* 'b'", "('a' veya 'a')* 'b'", "('a'?) 20 'a' 20 'b'", "herhangi* herhangi* '=' herhangi*"]:
                s = [min(float(subprocess.run([*k, kalip, str(n)], cwd=d, capture_output=True, text=True).stdout.split()[1]) for _ in range(3)) for n in (4000, 8000)]
                kotu = s[1] > 3 * s[0]
                hata += kotu
                print(f"{ad:13}{kalip:40}{s[0] * 1e3:8.1f} → {s[1] * 1e3:8.1f} ms{'  ✗' if kotu else ''}")
    return hata


def main():
    if "--harfler" in sys.argv:
        return harfler()
    if "--adim" in sys.argv:
        return adim()
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    r = random.Random(tohum)
    vakalar, takilan = [], 0

    def dur(*_):
        raise TimeoutError

    signal.signal(signal.SIGALRM, dur)
    while len(vakalar) < n:
        u = Uretici(r)
        kalip, p, _ = u.secenek(3)
        m = "".join(r.choice(ALFABE) for _ in range(r.choice([0, 1, 2, 4, 8, 12])))
        if r.random() < 0.1:
            # Bozuk desen: çökmez; hata verirse yeri desenin içindedir.
            for _ in range(r.randint(1, 3)):
                i = r.randrange(len(kalip) + 1)
                kalip = kalip[:i] + r.choice(["", "(", ")", "'", "[", "]", "?", "9", "..", "=", ":", "\\", "ğ", "99999 "]) + kalip[i + r.randint(0, 2) :]
            vakalar.append((kalip, m, u, None))
        else:
            # Hakem geri izler; bazı desenlerde üstel yavaşlar. O vaka atlanır.
            signal.setitimer(signal.ITIMER_REAL, 0.2)
            try:
                b = model(p, m, u.ad)
            except TimeoutError:
                takilan += 1
                continue
            finally:
                signal.setitimer(signal.ITIMER_REAL, 0)
            vakalar.append((kalip, m, u, b))
    duz = lambda x: x.replace("\n", "␤")
    girdi = "".join(f"{duz(k)}\n{duz(m)}\n{int(u.ayrim)} {u.ad if b is not None else 0}\n" for k, m, u, b in vakalar)
    fark, hatali = 0, 0
    with tempfile.TemporaryDirectory() as d:
        for ad, k in hazirla(d, SURUCU):
            t = time.time()
            o = subprocess.run(k, cwd=d, input=girdi, capture_output=True, text=True)
            c = o.stdout.split("\n")[:-1]
            if o.returncode or len(c) != n:
                print(f"{ad}: çıkış {o.returncode}, {len(c)}/{n} satır; duran: {vakalar[min(len(c), n - 1)][:2]}\n{o.stderr[-600:]}")
                fark += 1
            for x, (kalip, m, _, b) in zip(c, vakalar):
                if b is None:
                    if x.startswith("HATA"):
                        hatali += 1
                        kotu = not 1 <= int(x.split()[1]) <= len(kalip) + 1
                    else:
                        kotu = False
                else:
                    kotu = x != b
                if kotu:
                    fark += 1
                    if fark <= 4:
                        print(f"✗ {ad}\n  desen: {kalip!r}\n  metin: {m!r}\n  entobi: {x}\n  model:  {b}")
            print(f"{ad}: {time.time() - t:.1f} sn")
    bulan = sum(b is not None and not b.startswith("yok") for *_, b in vakalar)
    print(f"tohum {tohum}: {n} desen ({bulan} eşleşen, {hatali // 2} bozuk desende hata iletisi, {takilan} desende Python takıldı), {fark} fark")
    return fark > 0


if __name__ == "__main__":
    sys.exit(main())
