#!/usr/bin/env python3
"""`standart/türkçe`: sayının yazıyla okunuşu ve ada gelen ek (öneri 023).

  python3 sinav/deney/turkce_bulanik.py 40000 <tohum>

- Sayılar: ICU'nun Türkçe yazımı (libicui18n; 10^18'den büyüğünü bilmez, orada baştaki öbek ayrı okunur).
- Ekler: aşağıdaki model. Sözcük listeleri (ince ek alanlar, tamlananlar) modülden okunur; kurallar ayrı yazılmıştır.
- Sanal makine = yerel = model. TDK'nin kendi örnekleri testler/modul_turkce.ent'tedir.
"""

import ctypes
import glob
import os
import random
import re
import subprocess
import sys
import tempfile
import time
import unicodedata
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))
MODUL = (KOK / "standart/turkce.ent").read_text()
liste = lambda ad: re.search(rf'^sabit {ad} = "(.*)"$', MODUL, re.M)[1].split()
INCE, TAMLANAN, CIFT = liste("İNCELER"), liste("TAMLANANLAR"), liste("ÇİFTLER")

SURUCU = """kullan standart/türkçe
döngü
    sabit tür = oku()
    eğer tür == yok ise
        dur
    son
    sabit a = oku() ?? ""
    eğer tür == "n" ise
        sabit n = a.tam() yakala _ => panik(a)
        yaz(türkçe.yazıyla(n), "|", türkçe.yazıyla(n, bitişik: doğru))
        devam
    son
    eğer tür == "p" ise
        sabit n = a.tam() yakala _ => panik(a)
        yaz(türkçe.tutarYazıyla(n * 0.01<TL>), "|", türkçe.tutarYazıyla(n * 0.01<TL>, bitişik: doğru))
        devam
    son
    eğer tür == "h" ise
        yaz(türkçe.harfleriBirleştir(a))
        devam
    son
    sabit o = oku() ?? ""
    sabit t: mantık? = eşle tür
        "t" => doğru
        "f" => yanlış
        yoksa => yok
    son
    sabit k = tür != "k"
    yaz([türkçe.belirtme(a, o, t, k), türkçe.yönelme(a, o, t, k), türkçe.bulunma(a, o, t, k), türkçe.ayrılma(a, o, t, k), türkçe.tamlayan(a, o, t, k), türkçe.birliktelik(a, o, k)].birleştir("|"))
son
"""


def icu():
    yol = sorted(glob.glob("/usr/lib*/libicui18n.so.*") + glob.glob("/usr/lib/*/libicui18n.so.*"))[0]
    s, c = re.search(r"\.so\.(\d+)", yol)[1], ctypes.CDLL(yol)
    ac, bicim = getattr(c, f"unum_open_{s}"), getattr(c, f"unum_formatInt64_{s}")
    ac.restype, ac.argtypes = ctypes.c_void_p, [ctypes.c_int, ctypes.c_void_p, ctypes.c_int32, ctypes.c_char_p, ctypes.c_void_p, ctypes.c_void_p]
    bicim.argtypes = [ctypes.c_void_p, ctypes.c_int64, ctypes.c_void_p, ctypes.c_int32, ctypes.c_void_p, ctypes.c_void_p]
    h = ctypes.c_int(0)
    n = ac(5, None, 0, b"tr", None, ctypes.byref(h))  # 5: UNUM_SPELLOUT
    assert h.value <= 0

    def yaziyla(x):
        t, h = ctypes.create_string_buffer(2000), ctypes.c_int(0)
        k = bicim(n, x, t, 999, None, ctypes.byref(h))
        assert h.value <= 0
        return t.raw[: 2 * k].decode("utf-16-le")

    def oku(x):
        if x < 0:
            return "eksi " + oku(-x)
        bas, son = divmod(x, 10**18)
        return yaziyla(x) if not bas else yaziyla(bas) + " kentilyon" + (" " + yaziyla(son) if son else "")

    return oku


kucuk = lambda s: s.replace("I", "ı").replace("İ", "i").lower()
buyuk = lambda s: s.replace("ı", "I").replace("i", "İ").upper()
harf = lambda c: buyuk(c) != kucuk(c)
UNLU = "aıoueiöü"


def sozcuk_ucu(ham, oku=None):
    """(uyulan ünlü, son harf)."""
    s = kucuk(ham).translate(str.maketrans("âîû", "aiu"))
    unluler = re.findall(f"[{UNLU}]", s)
    if not unluler:
        return {"kg": "am", "g": "am", "gr": "am", "mg": "am", "dk": "aa", "kr": "uş"}.get(s, "ee")
    if ham == buyuk(ham) and 2 <= len(s) <= 5 and s[-1] not in UNLU:
        if len(s) == 2 or s[-2] not in UNLU and s[-2:] not in CIFT:
            return "ee"
    u = unluler[-1]
    if any(s == k or len(k) >= 5 and s.endswith(k) for k in INCE) or s.endswith("alp"):
        u = {"a": "e", "o": "ü", "u": "ü"}.get(u, u)
    return u + s[-1]


def uc(ad, oku):
    while ad and not harf(ad[-1]) and ad[-1] not in "0123456789":
        ad = ad[:-1]
    if not ad:
        return "e", ""
    if harf(ad[-1]):
        i = len(ad)
        while i and harf(ad[i - 1]):
            i -= 1
        return tuple(sozcuk_ucu(ad[i:]))
    while m := re.search(r"(?<=[0-9])[.,:]00\Z", ad):
        ad = ad[: m.start()]
    rakam = re.search(r"[0-9]+(?:\.[0-9]{3})*\Z", ad)[0].replace(".", "")
    # Uzun sayının okunuşu son sıfır olmayan basamağa bakar.
    kisa = rakam[-18:] if int(rakam[-18:]) else "0" if not int(rakam) else "1" + "0" * 18
    return tuple(sozcuk_ucu(oku(int(kisa)).split()[-1]))


def ekler(ad, okunus, tur, oku):
    u, s = uc(okunus or ad, oku)
    unluyle = bool(s) and s in UNLU
    p = kucuk(ad).strip().split(" ")
    tamlama = {"t": True, "f": False}.get(tur, len(p) > 1 and (p[-1] in TAMLANAN or p[-1].endswith(("ları", "leri"))))
    n = unluyle and tamlama
    a = "a" if u in "aıou" else "e"
    i = {"a": "ı", "ı": "ı", "o": "u", "u": "u", "ö": "ü", "ü": "ü"}.get(u, "i")
    d = "t" if s and s in "fstkçşhp" and not n else "d"
    y = "n" if n else "y" if unluyle else ""
    ara = "n" if n else ""
    hepsi = [y + i, y + a, ara + d + a, ara + d + a + "n", ("n" if unluyle else "") + i + "n", ("y" if unluyle else "") + "l" + a]
    return "|".join(ad + ("" if tur == "k" else "'") + e for e in hepsi)


ADLAR = "Ayşe Can Umut Kemal Işık İpek Ömer Gül Özgür Deniz Resul Gökalp Vural Nihal Hilâl Kâzım Talat Ümit Rıza Hakkı Buğra Çağla Şükrü Su Ali Nuh Yusuf Ahmet Zeynep Tarık İbrahim Saat dikkat Abdülcemal Bol Alp kalp HAL ROL Emel Tokyo Bengü".split()
HARF = "abcçdefgğhıijklmnoöprsştuüvyzqwxâîûé"


def ad_uret(r):
    z = r.random()
    if z < 0.25:
        s = r.choice(ADLAR)
    elif z < 0.45:
        s = "".join(r.choice(HARF) for _ in range(r.randint(1, 8)))
        s = r.choice([s, s.capitalize() if s[0] not in "ıi" else buyuk(s[0]) + s[1:]])
    elif z < 0.62:
        s = buyuk("".join(r.choice("abcçdefgğhıikklmnoöprsştuüvyz") for _ in range(r.randint(1, 6))))
    elif z < 0.67:
        s = r.choice(["", "a", "K", "b", ""]) + r.choice(INCE)
    elif z < 0.7:
        s = r.choice(["kg", "g", "gr", "mg", "dk", "kr", "cm", "TL", "KG"])
    elif z < 0.95:
        n = r.choice([r.randrange(100), r.randrange(10**4), r.randrange(1, 10) * 10 ** r.randrange(0, 22), r.randrange(10**7)])
        s = r.choice([str(n), f"{n:,}".replace(",", "."), str(n) + r.choice([".00", ":00", ",00", ".000", ".50", ":05", ",5", ".00.00", "00"]), "0" * r.randrange(5) + str(n), "." + str(n), "F" + str(n)])
    else:
        s = "".join(r.choice("a1 .,'日😀-)Bİ0") for _ in range(r.randint(0, 6)))
    if r.random() < 0.2:
        s = r.choice(ADLAR) + r.choice([" ", " ", "-", "'"]) + s
    if r.random() < 0.15:
        s += " " + r.choice([r.choice(TAMLANAN), r.choice(TAMLANAN).capitalize(), "Evleri", "BAHÇELERİ"])
    return s + r.choice([""] * 8 + [")", ".", " "])


def birlesik(m):
    """Yalnız Türkçenin harfleri, soldan sağa; hangi çiftin hangi harf olduğunu Unicode'un kendi tablosu söyler."""
    c = ""
    for h in m:
        y = unicodedata.normalize("NFC", c[-1:] + h) if h in "\u0327\u0306\u0307\u0308\u0302" else ""
        c = c[:-1] + y if c and len(y) == 1 and y in "çğöşüâîûÇĞİÖŞÜÂÎÛ" else c + h
    return c


def main():
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    r, oku, t0 = random.Random(tohum), icu(), time.time()
    girdi, bek = [], []
    for x in [0, 2**63 - 1, -(2**63), 10**18, *(10**k for k in range(19)), *(10**k + 1000 for k in range(3, 18)), *range(1, 2000)]:
        girdi.append(f"n\n{x}")
        bek.append(x)
    for x in [2**63 - 1, -(2**63), *range(-250, 251), *(r.choice([1, -1]) * r.randrange(10 ** r.randint(1, 18)) * r.choice([1, 100]) % 2**62 for _ in range(n // 10))]:
        girdi.append(f"p\n{x}")
        bek.append(("tutar", x))
    for _ in range(n // 10):
        x = "".join(r.choice("cgisouaıCGISOUAIbçİ" + "\u0327\u0306\u0307\u0308\u0302" * 3) for _ in range(r.randint(0, 9)))
        girdi.append(f"h\n{x}")
        bek.append(("harf", x))
    while len(bek) < n:
        if r.random() < 0.3:
            x = r.choice([1, -1]) * r.choice([r.randrange(10**6), r.randrange(2**63), int("".join(r.choice("0001") for _ in range(18)))])
            girdi.append(f"n\n{x}")
            bek.append(x)
        else:
            tur, ad, okunus = r.choice("eeeetfk"), ad_uret(r), ad_uret(r) if r.random() < 0.15 else ""
            girdi.append(f"{tur}\n{ad}\n{okunus}")
            bek.append((ad, okunus, tur))
    y = lambda x: oku(x) + " | " + oku(x).replace(" ", "").replace("eksi", "eksi " if x < 0 else "eksi")

    def tutar(x):
        lira, kr = divmod(abs(x), 100)
        a = [oku(lira) + " lira"] * (lira > 0 or not kr) + [oku(kr) + " kuruş"] * (kr > 0)
        b = [oku(lira).replace(" ", "") + "TL"] * (lira > 0 or not kr) + [oku(kr).replace(" ", "") + "kr."] * (kr > 0)
        return " | ".join("eksi " * (x < 0) + m for m in (" ".join(a), ",".join(b)))

    bek = [(b, y(b) if isinstance(b, int) else tutar(b[1]) if b[0] == "tutar" and len(b) == 2 else birlesik(b[1]) if len(b) == 2 else ekler(*b, oku)) for b in bek]
    fark = 0
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "s.ent").write_text(SURUCU)
        subprocess.run([ENTOBI, "derle", "s.ent", "-o", "s"], cwd=d, check=True, capture_output=True)
        for ad, komut in (("sanal makine", [ENTOBI, "s.ent"]), ("yerel", ["./s"])):
            c = subprocess.run(komut, cwd=d, input="\n".join(girdi) + "\n", capture_output=True, text=True)
            g = c.stdout.split("\n")[:-1]
            if len(g) != len(bek):
                print(f"✗ {ad}: {len(g)} satır, {len(bek)} bekleniyordu\n{c.stderr[-500:]}")
                fark += 1
            for (b, m), e in zip(bek, g):
                if m != e:
                    fark += 1
                    if fark <= 8:
                        print(f"✗ {ad} {b!r}\n  entobi: {e}\n  model:  {m}")
    print(f"tohum {tohum}: {len(bek)} vaka ({sum(isinstance(b, int) for b, _ in bek)} sayı), {fark} fark; {time.time() - t0:.0f} sn")
    return fark > 0


if __name__ == "__main__":
    sys.exit(main())
