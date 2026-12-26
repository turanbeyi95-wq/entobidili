#!/usr/bin/env python3
"""Öneri 009 (dar sayılar) kurallarının çalıştırılabilir modeli. Uygulama gelince bulanık denetimin hakemi olur.

python3 sinav/deney/sayi_modeli.py [adet] [tohum]   elle yazılmış tablo + rastgele ifadelerde sözler (100 000 ifade 10 sn)
python3 sinav/deney/sayi_modeli.py --boz            modele bilinçli hatalar koyar, kaçı yakalanıyor sayar

Rastgele ifadelerde sınanan sözler (`sinirsiz` modelin kendi hesabını kullanmaz):
  1. Kabul edilen ifadenin değeri matematikteki sonuçtur; değilse paniktir.
  2. Panik haklıdır: hesap tipine ya da hedefe sığmayan bir ara sonuç, sıfıra bölme ya da eksi kaydırma vardır.
  3. Yer değiştiren işlenenler (her düzeyde) kabulü, tipi ve değeri değiştirmez.
  4. Dar işaretsiz işlenenleri baştan hedefin genişliğine çevirmek sonucu değiştirmez (`~` bitleri sessizce yitirmez).
  5. `~`siz, dar işlenenli ve hepsi hedefe sığan ifade her zaman kabul edilir.
"""
import random
import sys

ARALIK = {"tam8": (-(2**7), 2**7 - 1), "tam16": (-(2**15), 2**15 - 1), "tam32": (-(2**31), 2**31 - 1), "tam": (-(2**63), 2**63 - 1),
          "bayt": (0, 2**8 - 1), "doğal16": (0, 2**16 - 1), "doğal32": (0, 2**32 - 1), "doğal64": (0, 2**64 - 1)}
DARDAN = ["tam8", "bayt", "tam16", "doğal16", "tam32", "doğal32", "tam", "doğal64"]
ARIT, BITI = ("+", "-", "*", "/", "%", "<<"), ("&", "|", "^")


class Hata(Exception):
    """Derleme hatası."""


class Panik(Exception):
    pass


def sigar(v, t):
    return ARALIK[t][0] <= v <= ARALIK[t][1]


def kapsar(genis, dar):
    return sigar(ARALIK[dar][0], genis) and sigar(ARALIK[dar][1], genis)


# İfade: ("yer", ad, tip) | ("sabit", n) | ("eksi", x) | ("~", x) | (işleç, sol, sağ) | ("sarmalı*", alıcı, argüman)
def yapraklar(e):
    """Tipi belirleyen yapraklar: kaydırma sayısı ve yöntem argümanı sayılmaz, yöntem çağrısı alıcısının tipinde tek yapraktır."""
    if e[0] in ("yer", "sabit"):
        return [e]
    if e[0].startswith("sarmalı"):
        return [("yer", "", coz(e[1])[0])]
    if e[0] in ("eksi", "~", "<<", ">>"):
        return yapraklar(e[1])
    return yapraklar(e[1]) + yapraklar(e[2])


def yaprak(e):
    return e[0] in ("yer", "sabit") or e[0].startswith("sarmalı")


def yalin(e):
    """Yalnız yazılı sayılardan mı kurulu?"""
    return e[0] == "sabit" or (not yaprak(e) and all(yalin(x) for x in e[1:]))


def tilde_var(e):
    return e[0] == "~" or (not yaprak(e) and any(tilde_var(x) for x in e[1:]))


def islem(i, x, y):
    if i in ("/", "%") and y == 0:
        raise Panik("sıfıra bölme")
    if i in ("<<", ">>") and y < 0:
        raise Panik("eksi kaydırma")
    return {"+": lambda: x + y, "-": lambda: x - y, "*": lambda: x * y, "/": lambda: x // y, "%": lambda: x % y, "&": lambda: x & y,
            "|": lambda: x | y, "^": lambda: x ^ y, "<<": lambda: x << min(y, 300), ">>": lambda: x >> min(y, 300)}[i]()


def cevir(v, t):
    return ARALIK[t][1] - v if ARALIK[t][0] == 0 else -1 - v


def yalin_deger(e, t):
    """Yazılı sayılar sınırsız hesaplanır; `~` tip ister."""
    if e[0] == "sabit":
        return e[1]
    if e[0] == "eksi":
        return -yalin_deger(e[1], None)
    if e[0] == "~":
        if t is None:
            raise Hata("'~' için genişlik belli değil")
        v = yalin_deger(e[1], t)
        if not sigar(v, t):
            raise Hata("sığmıyor")
        return cevir(v, t)
    if e[0] not in BITI and tilde_var(e):
        raise Hata("'~' için genişlik belli değil")  # `~0 >> 8`: sonuç genişliğe bağlı, sayı açıkça yazılır
    try:
        v = islem(e[0], yalin_deger(e[1], t), yalin_deger(e[2], t))
    except Panik as p:
        raise Hata(str(p))
    if abs(v) >= 2**100:
        raise Hata("ara sonuç çok büyük")
    return v


def coz(e, hedef=None):
    """(tip, eksik, değer işlevi). eksik: `~` yüzünden daha geniş tipte başka değer verirdi, örtük genişleyemez.
    1: fark yalnız üst bitlerde, `~`siz bir yanla `&` giderir. 2: `>>` üst bitleri aşağı indirdi, giderilemez."""
    if yalin(e):
        t = hedef or "tam"
        v = yalin_deger(e, hedef)
        if not sigar(v, t):
            raise Hata(f"{v} {t} içine sığmıyor")
        return t, False, lambda o: v
    if e[0] == "yer":
        return e[2], False, lambda o: o[e[1]]
    if e[0].startswith("sarmalı"):
        genislik_belli(e[1])
        t, _, f = coz(e[1])
        i, say = e[0], coz(e[2])[2] if e[0] == "sarmalıKaydır" else None
        g = say or (lambda o: koy(e[2], o, t))
        if not say:
            yerlesir(e[2], t)
        i = {"sarmalıTopla": "+", "sarmalıÇıkar": "-", "sarmalıÇarp": "*", "sarmalıKaydır": "<<"}[e[0]]
        a, u = ARALIK[t]
        return t, False, lambda o: (islem(i, f(o), g(o)) - a) % (u - a + 1) + a
    # Hesap tipi bütün ağaca bakılarak seçilir.
    hesap = "doğal64" if hedef == "doğal64" or any(y[0] == "yer" and y[2] == "doğal64" for y in yapraklar(e)) else "tam"
    alt = "doğal64" if hesap == "doğal64" else None
    if e[0] in ("<<", ">>"):
        sayi = coz(e[2])[2]
    if e[0] in ("eksi", "<<") or e[0] in ARIT:
        def yan(x):
            if yalin(x):
                if tilde_var(x):
                    raise Hata("'~' için genişlik belli değil")
                return coz(x, hesap)[2]
            t, eksik, f = coz(x, alt)
            gecer(t, eksik, hesap)
            return f
        if e[0] == "eksi" and hesap == "doğal64":
            raise Hata("doğal64 eksi olamaz")
        x = yan(e[1])
        y = None if e[0] == "eksi" else sayi if e[0] == "<<" else yan(e[2])

        def hesapla(o):
            v = -x(o) if e[0] == "eksi" else islem(e[0], x(o), y(o))
            if not sigar(v, hesap):
                raise Panik(f"taşma {v}")
            return v
        return hesap, False, hesapla
    if e[0] == "~":
        genislik_belli(e[1])
        t, eksik, f = coz(e[1], alt)
        return t, max(eksik, 1) if ARALIK[t][0] == 0 else 0, lambda o: cevir(f(o), t)
    if e[0] == ">>":
        if yalin(e[1]) and tilde_var(e[1]):
            raise Hata("'~' için genişlik belli değil")
        t, eksik, f = coz(e[1], hesap if yalin(e[1]) else alt)
        return t, 2 if eksik else 0, lambda o: islem(">>", f(o), sayi(o))
    # & | ^
    a, b = e[1], e[2]
    if yalin(a) or yalin(b):
        s, d = (a, b) if yalin(a) else (b, a)
        td, eksik, f = coz(d, alt)
        try:
            ts, _, g = coz(s, td)
        except Hata:
            if tilde_var(s) or hesap == "doğal64":
                raise
            ts, _, g = coz(s, "tam")
        eksikler = (eksik, int(tilde_var(s) and ARALIK[td][0] == 0))
    else:
        (td, e1, f), (ts, e2, g) = coz(a, alt), coz(b, alt)
        eksikler = (e1, e2)
    t = next((t for t in DARDAN if kapsar(t, td) and kapsar(t, ts)), None)
    if t is None:
        raise Hata(f"{td} ile {ts} karışmaz")
    gecer(td, eksikler[0], t)
    gecer(ts, eksikler[1], t)
    son = min(eksikler) if e[0] == "&" and 2 not in eksikler else max(eksikler)
    return t, son, lambda o: islem(e[0], f(o), g(o))


def gecer(t, eksik, hedef):
    if not kapsar(hedef, t):
        raise Hata(f"{t} → {hedef}")
    if eksik and t != hedef:
        raise Hata("'~' sonucu örtük genişlemez")


def genislik_belli(e):
    """Genişliğe bağlı işlem (`~`, sarmalı…) dar sayılardan hesaplanmış `tam` üzerinde yazılamaz: hangi genişlik kastedildiği belli değildir."""
    if any(y[0] == "yer" and y[2] == "doğal64" for y in yapraklar(e)):
        return  # hesap doğal64'te: genişlik belli
    if not yalin(e) and e[0] in ARIT + ("eksi",) and all(y[0] == "sabit" or y[2] not in ("tam", "doğal64") for y in yapraklar(e)):
        raise Hata("genişlik belli değil")
    if not yalin(e) and e[0] in BITI + (">>",):
        for x in e[1:] if e[0] in BITI else e[1:2]:
            genislik_belli(x)


def yerlesir(e, hedef):
    """Denetim: `e`, `hedef` tipli yere konabilir mi; değer işlevi."""
    t, eksik, f = coz(e, hedef)
    if kapsar(hedef, t):
        gecer(t, eksik, hedef)
    elif yaprak(e) or not all(y[0] == "sabit" or kapsar(hedef, y[2]) for y in yapraklar(e)):
        raise Hata(f"{t} → {hedef}")
    return f


def koy(e, ort, hedef):
    """`hedef` tipli yere atama: denetim + çalışma."""
    v = yerlesir(e, hedef)(ort)
    if not sigar(v, hedef):
        raise Panik(f"taşma {v}")
    return v


def degerle(e, ort):
    t, _, f = coz(e)
    return t, f(ort)


def dene(f):
    try:
        return ("değer", f())
    except Hata:
        return ("hata", None)
    except Panik:
        return ("panik", None)


# ---- elle yazılmış beklentiler (öneri 009 §4; modelden üretilmedi) ----
ORT = {"r": ("doğal32", 0xFFFFFFFF), "m": ("bayt", 4), "a": ("bayt", 200), "b": ("bayt", 100), "n": ("tam", 8), "e": ("tam", -1), "d": ("tam", 1000),
       "h": ("doğal64", 2**63), "s": ("tam8", -5), "g": ("doğal16", 0x1234), "k": ("tam", 63), "f": ("doğal32", 0x811C9DC5), "z": ("bayt", 0), "c": ("tam", 70)}
H, P = "hata", "panik"
TABLO = [  # (ifade, hedef ya da None, beklenen: değer | (tip, değer) | H | P)
    ("a + b", None, ("tam", 300)), ("b - a", None, ("tam", -100)), ("(a + b) / 2", "bayt", 150), ("a + b", "bayt", P), ("b - a", "bayt", P),
    ("n + 1", "bayt", H), ("n", "bayt", H), ("a", "doğal16", 200), ("300", "bayt", H), ("300 - 100", "bayt", 200), ("-1", "bayt", H),
    ("(a * 299 + b * 701) / 1000", "bayt", 129), ("s + a", None, ("tam", 195)), ("s", "doğal16", H), ("-a", None, ("tam", -200)), ("-s", "tam8", 5),
    ("-h", None, H), ("s / 2", None, ("tam", -3)), ("a / z", None, P), ("a % 7", "bayt", 4),
    # doğal64: hesap tipi bütün ağaçtan
    ("h + n", None, H), ("h + a + b", None, ("doğal64", 2**63 + 300)), ("a + b + h", None, ("doğal64", 2**63 + 300)), ("h + s", None, H),
    ("h + h", None, P), ("a - h", None, P), ("h - 1", None, ("doğal64", 2**63 - 1)), ("h + (b & 127)", None, ("doğal64", 2**63 + 100)),
    ("(a << 56) | b", "doğal64", (200 << 56) | 100), ("r * r", "doğal64", (2**32 - 1) ** 2), ("r * r", None, P), ("h & (1 << k)", None, ("doğal64", 2**63)),
    ("1 << k", None, P), ("1 << k", "doğal64", 2**63), ("(1 << k) | 1", "doğal64", 2**63 + 1), ("h & n", None, H), ("h", "tam", H), ("a", "doğal64", 200),
    # bit işlemleri: tip geniş işlenenin
    ("a & b", None, ("bayt", 64)), ("a | g", None, ("doğal16", 0x12FC)), ("a ^ s", None, ("tam16", 200 ^ -5)), ("r & 255", None, ("doğal32", 255)),
    ("a | 300", None, ("tam", 492)), ("(a << 8) | b", "doğal16", 51300), ("(a << 8) | b", None, ("tam", 51300)), ("(b - a) & 255", None, ("tam", 156)),
    # ~
    ("~m", None, ("bayt", 251)), ("~m", "bayt", 251), ("~m", "doğal32", H), ("r & ~m", None, H), ("r & ~4", None, ("doğal32", 0xFFFFFFFB)),
    ("h & ~m", None, H), ("h & ~4095", None, ("doğal64", 2**63)), ("r & (a | ~4)", None, H), ("a & ~m", None, ("bayt", 200)), ("a & ~m", "doğal32", 200),
    ("a | ~m", "doğal32", H), ("~(a & b)", None, ("bayt", 191)), ("~(a | b)", "bayt", 19), ("~a & ~b", "bayt", 19), ("~a & ~b", "doğal16", H),
    ("~s", None, ("tam8", 4)), ("~s", "tam", 4), ("~n", None, ("tam", -9)), ("~(a + b)", None, H), ("~(a + n)", None, ("tam", -209)), ("~m + 1", None, H),
    ("~5", None, H), ("~5", "tam", -6), ("~0", "doğal32", 0xFFFFFFFF), ("~0 >> 8", "doğal32", H), ("~0 >> n", "doğal32", H), ("r & (~0 >> 8)", None, H), ("r & (~0 & 4095)", None, ("doğal32", 4095)), ("(a + b) & ~4", None, ("tam", 296)),
    ("r & (~0 >> n)", None, H), ("~0 << m", None, H), ("~~m", "bayt", 4), ("~m >> 1", None, ("bayt", 125)), ("(~m >> 1) & 15", "bayt", 13), ("(~m >> 1) & 15", "doğal32", H),
    # kaydırma: sayı tip kuralına girmez
    ("a >> n", "bayt", 0), ("h >> n", None, ("doğal64", 2**55)), ("a >> 2", None, ("bayt", 50)), ("s >> 1", None, ("tam8", -3)), ("a >> e", None, P),
    ("a << e", None, P), ("a << 1", "bayt", P), ("a << 1", None, ("tam", 400)), ("r >> c", None, ("doğal32", 0)), ("s >> c", None, ("tam8", -1)),
    ("d >> 64", None, ("tam", 0)), ("a << 60", None, P), ("(a + b) >> 1", "bayt", 150), ("(a + b) >> n", "bayt", 1), ("(a << n) >> n", "bayt", 200),
    # sarmalı
    ("(f ^ 97).sarmalıÇarp(16777619)", None, ("doğal32", 0xE40C292C)), ("(f ^ 97).sarmalıÇarp(16777619)", "doğal32", 0xE40C292C),
    ("a.sarmalıTopla(b)", None, ("bayt", 44)), ("b.sarmalıÇıkar(a)", None, ("bayt", 156)), ("(a + b).sarmalıTopla(b)", None, H), ("s.sarmalıÇarp(100)", None, ("tam8", 12)),
    ("a.sarmalıTopla(n)", None, H), ("a.sarmalıTopla(b + 1)", None, ("bayt", 45)), ("a.sarmalıTopla(a + b)", None, P), ("5.sarmalıTopla(3)", "bayt", H), ("a.sarmalıKaydır(1)", None, ("bayt", 144)), ("a.sarmalıTopla(b) + 1", "bayt", 45), ("h.sarmalıTopla(h)", None, ("doğal64", 0)),
]


def oku(metin):
    """Tablo yazımı → ifade. Karışan bit işleçleri tabloda hep ayraçlıdır (dilin kuralı)."""
    import re
    s = re.findall(r"\d+|\.sarmalı\w+|\w+|<<|>>|[-+*/%&|^~()]", metin)
    k = [0]
    ONC = [("&", "|", "^"), ("<<", ">>"), ("+", "-"), ("*", "/", "%")]

    def tek():
        x = s[k[0]]
        k[0] += 1
        if x == "(":
            e = ikili(0)
            k[0] += 1
        elif x == "~":
            return ("~", tek())
        elif x == "-":
            return ("eksi", tek())
        else:
            e = ("sabit", int(x)) if x.isdigit() else ("yer", x, ORT[x][0])
        while k[0] < len(s) and s[k[0]].startswith(".sarmalı"):
            ad = s[k[0]][1:]
            k[0] += 2
            e = (ad, e, ikili(0))
            k[0] += 1
        return e

    def ikili(d):
        if d == len(ONC):
            return tek()
        e = ikili(d + 1)
        while k[0] < len(s) and s[k[0]] in ONC[d]:
            i = s[k[0]]
            k[0] += 1
            e = (i, e, ikili(d + 1))
        return e
    e = ikili(0)
    assert k[0] == len(s), metin
    return e


def tablo():
    ort = {ad: v for ad, (_, v) in ORT.items()}
    for metin, hedef, bek in TABLO:
        e = oku(metin)
        tur, v = dene(lambda: koy(e, ort, hedef) if hedef else degerle(e, ort))
        bul = v if tur == "değer" else tur
        assert bul == bek, f"tablo: {metin} [{hedef}] beklenen {bek}, bulunan {bul}"


# ---- bağımsız hesap ----
BITSAY = {"tam8": 8, "tam16": 16, "tam32": 32, "tam": 64, "bayt": 8, "doğal16": 16, "doğal32": 32, "doğal64": 64}


def sinirsiz(e, ort, tip_ver, iz):
    """Sınırsız tam sayıyla sonuç; `~` bit bit, `tip_ver`in verdiği genişlikte. Ara aritmetik sonuçlar `iz`e yazılır."""
    if e[0] == "yer":
        return ort[e[1]]
    if e[0] == "sabit":
        return e[1]
    x = sinirsiz(e[1], ort, tip_ver, iz)
    if e[0] == "~":
        t = tip_ver(e)
        n = BITSAY[t]
        ham = sum((1 - (x >> i & 1)) << i for i in range(n))
        return ham - (1 << n) if t.startswith("tam") and ham >> (n - 1) else ham
    if e[0] == "eksi":
        v = -x
    else:
        y = sinirsiz(e[2], ort, tip_ver, iz)
        if (e[0] in "/%" and y == 0) or (e[0] in ("<<", ">>") and y < 0):
            iz.append(None)
            raise ZeroDivisionError
        v = {"+": lambda: x + y, "-": lambda: x - y, "*": lambda: x * y, "/": lambda: x // y, "%": lambda: x - y * (x // y), "&": lambda: x & y,
             "|": lambda: x + y - (x & y), "^": lambda: x + y - 2 * (x & y), "<<": lambda: x * 2 ** min(y, 300), ">>": lambda: x // 2 ** min(y, 300)}[e[0]]()
    if e[0] not in BITI + (">>",):
        iz.append(v)
    return v


def uret(r, d):
    if d == 0 or r.random() < 0.2:
        if r.random() < 0.3:
            return ("sabit", r.choice([0, 1, 2, 3, 7, 8, 15, 100, 255, 256, 4095, 2**31, r.randrange(2**16)]))
        t = r.choice(list(ARALIK) + ["bayt", "doğal16", "doğal32"])
        return ("yer", f"v{r.randrange(3)}_{t}", t)
    i = r.choice(["+", "-", "*", "/", "%", "&", "|", "^", "&", "|", "<<", ">>", "~", "~", "eksi"])
    if i in ("~", "eksi"):
        return (i, uret(r, d - 1))
    if i in ("<<", ">>"):
        say = ("sabit", r.choice([0, 1, 4, 8, 31, 32, 63, 64, 90])) if r.random() < 0.6 else ("yer", f"n{r.randrange(3)}", "tam")
        return (i, uret(r, d - 1), say)
    return (i, uret(r, d - 1), uret(r, d - 1))


def karistir(r, e):
    if e[0] in ("yer", "sabit"):
        return e
    if e[0] in ("eksi", "~"):
        return (e[0], karistir(r, e[1]))
    a, b = karistir(r, e[1]), karistir(r, e[2])
    return (e[0], b, a) if e[0] in ("+", "*", "&", "|", "^") and r.random() < 0.7 else (e[0], a, b)


def genislet(e, t):
    if e[0] == "yer":
        return (e[0], e[1], t) if ARALIK[e[2]][0] == 0 and not e[1].startswith("n") and kapsar(t, e[2]) else e
    if e[0] == "sabit":
        return e
    if e[0] in ("<<", ">>"):
        return (e[0], genislet(e[1], t), e[2])
    return (e[0], *[genislet(x, t) for x in e[1:]])


def rastgele(adet, tohum):
    r = random.Random(tohum)
    say = {"değer": 0, "panik": 0, "hata": 0}
    gen = 0
    for _ in range(adet):
        ort = {f"n{k}": r.choice([0, 1, 5, 8, 40, 63, 64, 100, -1]) for k in range(3)}
        for t, (a, u) in ARALIK.items():
            for k in range(3):
                ort[f"v{k}_{t}"] = r.choice([a, u, 0, 1, u - 1, r.randint(a, u), r.randint(max(a, -9), 9)])
        e = uret(r, r.randint(1, 3))
        hedef = r.choice(list(ARALIK))
        s = dene(lambda: koy(e, ort, hedef))
        say[s[0]] += 1
        tilde = tilde_var(e)
        if s[0] != "hata" and not (tilde and (yalin(e) or any_yalin_tilde(e))):
            u64 = hedef == "doğal64" or any(y[0] == "yer" and y[2] == "doğal64" for y in yapraklar(e))
            iz = []
            try:
                v = sinirsiz(e, ort, lambda x: coz(x[1], "doğal64" if u64 else None)[0], iz)
            except ZeroDivisionError:
                v = None
            sigan = v is not None and sigar(v, hedef) and all(sigar(x, "doğal64" if u64 else "tam") for x in iz)
            if s[0] == "değer":
                assert s[1] == v, ("söz 1", e, hedef, s, v)
            else:
                assert not sigan or yalin(e) or any(yalin_alt(e)), ("söz 2", e, hedef, v, iz)
        assert dene(lambda: koy(karistir(r, e), ort, hedef)) == s or s[0] == "panik", ("söz 3", e, hedef, s)
        ys = [y for y in yapraklar(e) if y[0] == "yer"]
        if s[0] == "değer" and ARALIK[hedef][0] == 0 and ys and all(ARALIK[y[2]][0] == 0 and kapsar(hedef, y[2]) for y in ys):
            s4 = dene(lambda: koy(genislet(e, hedef), ort, hedef))
            assert s4 == s or s4[0] == "hata", ("söz 4", e, hedef, s, s4)
            gen += s4[0] == "değer"
        if not tilde and s[0] == "hata" and "doğal64" not in (hedef, *(y[2] for y in ys)) and ys:
            assert not all(kapsar(hedef, y[2]) for y in ys) or any(yalin_alt(e)), ("söz 5", e, hedef)
    return say, gen


def any_yalin_tilde(e):
    return any(tilde_var(x) for x in yalin_alt(e))


def yalin_alt(e):
    """Yalnız yazılı sayılardan kurulu, birden çok düğümlü en büyük alt ifadeler."""
    if e[0] in ("yer", "sabit"):
        return []
    return [e] if yalin(e) else [y for x in e[1:] for y in yalin_alt(x)]


BOZ = [  # (ne, eski, yeni)
    ("~ hiç çevirmez", 'lambda o: cevir(f(o), t)\n    if e[0] == ">>"', 'lambda o: f(o)\n    if e[0] == ">>"'),
    ("~ hep işaretli", "return ARALIK[t][1] - v if ARALIK[t][0] == 0 else -1 - v", "return -1 - v"),
    ("~ tam üzerinde serbest", '    if e[0] == "~":\n        genislik_belli(e[1])', '    if e[0] == "~":'),
    ("~ örtük genişler", "if eksik and t != hedef:", "if False:"),
    ("eksiklik | ile yayılmaz", "else max(eksikler)", "else 0"),
    ("eksiklik & ile hep temizlenir", 'min(eksikler) if e[0] == "&"', '0 if e[0] == "&"'),
    ("eksiklik & ile hep kalır", 'min(eksikler) if e[0] == "&"', 'max(eksikler) if e[0] == "&"'),
    ("geri koyma hiç yok", 'elif yaprak(e) or not all(', 'elif True or not all('),
    ("geri koyma hep var", 'elif yaprak(e) or not all(', 'elif False and not all('),
    ("hedef sığma denetimi yok", '    if not sigar(v, hedef):\n        raise Panik(f"taşma {v}")\n    return v\n\n\ndef degerle', "    return v\n\n\ndef degerle"),
    ("doğal64 ile tam karışır", "if not kapsar(hedef, t):\n        raise", 'if not kapsar(hedef, t) and t != "tam":\n        raise'),
    ("hesap tipi hedefe bakmaz", 'hesap = "doğal64" if hedef == "doğal64" or any', 'hesap = "doğal64" if any'),
    ("hesap tipi ağaca bakmaz", "for y in yapraklar(e)) else \"tam\"\n    alt", "for y in e[1:2]) else \"tam\"\n    alt"),
    ("çarpma hep panik", 'if not sigar(v, hesap):', 'if e[0] == "*" or not sigar(v, hesap):'),
    ("taşma erken", 'if not sigar(v, hesap):', 'if abs(v) > 2**33:'),
    ("taşma denetimi yok", 'if not sigar(v, hesap):', 'if False:'),
    ("kaydırma n mod 64", '">>": lambda: x >> min(y, 300)}[i]()', '">>": lambda: x >> y % 64}[i]()'),
    ("eksi kaydırma serbest", 'if i in ("<<", ">>") and y < 0:', "if False:"),
    ("bölme sıfıra yuvarlar", '"/": lambda: x // y, "%": lambda: x % y, "&": lambda: x & y,\n            "|"', '"/": lambda: int(x / y), "%": lambda: x % y, "&": lambda: x & y,\n            "|"'),
    ("bit işlemi hep tam", "t = next((t for t in DARDAN if", 't = next((t for t in ["tam", "doğal64"] if'),
    ("sabit yanındakinin tipini almaz", "ts, _, g = coz(s, td)\n", 'ts, _, g = coz(s, "tam")\n'),
    ("sarmalı alıcıda genişlik aranmaz", 'if e[0].startswith("sarmalı"):\n        genislik_belli(e[1])', 'if e[0].startswith("sarmalı"):'),
    ("kaydırma sayısı tipi belirler", 'if e[0] in ("eksi", "~", "<<", ">>"):\n        return yapraklar(e[1])', 'if e[0] in ("eksi", "~"):\n        return yapraklar(e[1])'),
    ("eksiklik >> ile kalıcı olmaz", "2 if eksik else 0", "eksik"),
    ("~0 >> 8 yazılabilir", 'if e[0] not in BITI and tilde_var(e):', "if False:"),
    ("yazılı sayı 64 bitte hesaplanır", "    try:\n        return islem(e[0], yalin_deger(e[1], t), yalin_deger(e[2], t))", '    try:\n        if not sigar(yalin_deger(e[1], t), t or "tam"):\n            raise Hata("")\n        return islem(e[0], yalin_deger(e[1], t), yalin_deger(e[2], t))'),
]


def boz():
    kaynak = open(__file__, encoding="utf-8").read()
    bas = kaynak.index("\nBOZ = [")
    kacan = []
    for ne, eski, yeni in BOZ:
        assert kaynak[:bas].count(eski) == 1, (ne, kaynak[:bas].count(eski))
        yakalayan = []
        for ad, f in (("tablo", lambda o: o["tablo"]()), ("rastgele", lambda o: o["rastgele"](15000, 7))):
            o = {"__name__": "bozuk"}
            exec(compile(kaynak[:bas].replace(eski, yeni), "bozuk", "exec"), o)
            try:
                f(o)
            except Exception:
                yakalayan.append(ad)
        print(f"{'KAÇTI' if not yakalayan else 'yakalandı':10} {ne:36} {', '.join(yakalayan)}")
        if not yakalayan:
            kacan.append(ne)
    print(f"{len(BOZ) - len(kacan)}/{len(BOZ)} yakalandı")
    return bool(kacan)


def main():
    if sys.argv[1:] == ["--boz"]:
        sys.exit(boz())
    adet, tohum = (int(x) for x in (sys.argv[1:] + ["100000", "1"][len(sys.argv) - 1:]))
    tablo()
    say, gen = rastgele(adet, tohum)
    print(f"tablo: {len(TABLO)} ifade tuttu · tohum {tohum}, {adet} rastgele ifade: {say}, {gen} tanesi geniş tiple de aynı")


if __name__ == "__main__":
    main()
