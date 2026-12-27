#!/usr/bin/env python3
"""Yazılı dilbilgisi (`belgeler/DILBILGISI.md`) = derleyicinin çözümleyicisi mi?

Kurallar belgeden okunur; sözcükleyici ve tanıyıcı burada ayrıca yazılmıştır. Üç kaynaktan program iki tarafa da verilir:
depodaki programlar, kurallardan rastgele üretilenler, depodakilerin bozulmuşları. Kabul ve ret aynı olmalı.

  python3 sinav/deney/dilbilgisi.py 20000 <tohum>     # ENTOBI=<ikili>; IS=<iş sayısı>
  python3 sinav/deney/dilbilgisi.py --boz 80 <tohum>  # belgedeki kurallar bilerek bozulur: kaçı fark ediliyor?
  python3 sinav/deney/dilbilgisi.py --oku dosya.ent   # yalnız dilbilgisi: kabul mü, nereye dek okundu
"""
import multiprocessing, os, random, re, subprocess, sys, tempfile, threading
from collections import Counter
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
E = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))
# Belgenin "dilbilgisinin dışında kalanlar" çizelgesi.
BELGE = (KOK / "belgeler/DILBILGISI.md").read_text()
DISI = set(re.findall(r"S\d{3}", BELGE[BELGE.index("## Dilbilgisinin dışında") :]))
SOZCUK = set(re.search(r"```sözcükler\n(.*?)```", BELGE, re.S)[1].split())
TIPLER = "tam tam8 tam16 tam32 bayt doğal16 doğal32 doğal64 ondalık para mantık metin yok dizi harita Hata".split()
ISARET = sorted("-> => ..= .. == != <<= << &= |= ^= <= >= += -= *= /= %= ?? ( ) [ ] , . : ; ? + - * / % = < > | & ^ ~".split(), key=lambda x: -len(x))
SURER = set("+ - * / % = += -= *= /= %= &= |= ^= <<= & | ^ ~ << == != < <= >= , . ( [ -> .. ..= ?? ve veya değil".split())


# ---- belgedeki kurallar ----


def kurallar():
    metin = "\n".join(re.findall(r"```dilbilgisi\n(.*?)```", BELGE, re.S))
    sim = re.findall(r"\"[^\"]+\"|'[^']+'|[\w]+|[\[\]{}()|&!=]", metin)
    i, out = 0, {}

    def secenek():
        nonlocal i
        dal = [dizi()]
        while i < len(sim) and sim[i] == "|":
            i += 1
            dal.append(dizi())
        return dal[0] if len(dal) == 1 else ("ya", dal)

    def dizi():
        nonlocal i
        d = []
        while i < len(sim) and sim[i] not in "|)]}" and not (i + 1 < len(sim) and sim[i + 1] == "="):
            d.append(oge())
        return d[0] if len(d) == 1 else ("dizi", d)

    def oge():
        nonlocal i
        t = sim[i]
        i += 1
        if t in "([{":
            x = secenek()
            assert sim[i] == ")]}"["([{".index(t)], sim[i - 8 : i + 3]
            i += 1
            return {"(": x, "[": ("belki", x), "{": ("cok", x)}[t]
        if t in "&!":
            return ("bak" if t == "&" else "yok", oge())
        if t[0] == '"':
            return ("sim", t[1:-1])
        if t[0] == "'":
            return ("ad", t[1:-1])
        return ("tur" if t.isupper() and t != "S" else "kural", t)

    while i < len(sim):
        ad = sim[i]
        assert sim[i + 1] == "=" and ad not in out, sim[i : i + 4]
        i += 2
        out[ad] = secenek()
    kullanilan = set(re.findall(r"\('kural', '(\w+)'\)", repr(out)))
    assert kullanilan <= set(out) and set(out) - kullanilan == {"program"}, (kullanilan - set(out), set(out) - kullanilan)
    return out


KURAL = kurallar()


# ---- sözcükleyici ----


# Metin içi ifade böyle başlayamaz: `{`, `}`, `\` ya da ardından bir ifade sürmeyen düz metin.
DUZ = re.compile(r'[ \t]*(?:[\\{}]|"((?:[^"\\{\n]|\\.)*)(?:"[ \t]*|(?=\n)|\Z))', re.S)
SURDUREN = re.compile(r"[.\[+\-*/%=!<>?]|(?:ve|veya)(?!\w)")


class Ret(Exception):
    pass


def harf(c):
    return c.isalpha()


def sozcukle(s):
    """[(tür, metin, başı, sonu)]; başı, sonu: dosyadaki yer. Tür: AD, SÖZCÜK, İŞARET, TAM, BÜYÜKTAM, ONDALIK, METİN…, SATIR, DOSYASONU."""
    out, i, n, ic = [], int(s.startswith("\ufeff")), len(s), []

    def metin(i, bas, ilk):
        while True:
            if i >= n:
                raise Ret("metin kapanmadı")
            c = s[i]
            if c == '"':
                out.append(("METİN" if ilk else "METİNSONU", s[bas : i + 1], bas, i + 1))
                return i + 1
            if c == "{":
                m = DUZ.match(s, i + 1)
                if m and not (m[1] is not None and SURDUREN.match(s, m.end())):
                    raise Ret("düz süslü ayraç")
                out.append(("METİNBAŞI" if ilk else "METİNORTASI", s[bas : i + 1], bas, i + 1))
                ic.append(0)
                return i + 1
            if c == "\\":
                m = re.compile(r'\\(?:[ntr0\\"{}]|u\{[0-9a-fA-F]+\})').match(s, i)
                if not m:
                    raise Ret("kaçış")
                i = m.end()
                continue
            i += 1

    while i < n:
        c = s[i]
        if c in " \t\r":
            i += 1
        elif c == "\n":
            i += 1
            if ic or not out or out[-1][0] == "SATIR" or out[-1][1] == ";" or out[-1][0] in ("İŞARET", "SÖZCÜK") and out[-1][1] in SURER:
                continue
            m = re.compile(r"(?:[ \t\r\n]|//[^\n]*)*").match(s, i)
            if re.match(r"\.[^.]", s[m.end() : m.end() + 2], re.S):
                continue
            out.append(("SATIR", "\n", i - 1, i))
        elif s.startswith("//", i):
            j = s.find("\n", i)
            i = n if j < 0 else j
        elif s.startswith("/*", i):
            d = 0
            while True:
                m = re.compile(r"/\*|\*/").search(s, i)
                if not m:
                    raise Ret("yorum kapanmadı")
                d, i = d + (1 if m[0] == "/*" else -1), m.end()
                if d == 0:
                    break
        elif c in "0123456789":
            m = re.compile(r"0[xX][0-9a-zA-Z_]+|0[bB][0-9a-zA-Z_]+|[0-9][0-9_]*(?:\.[0-9][0-9_]*)?(?:[eE][+-]?[0-9][0-9_]*)?").match(s, i)
            t, j = m[0].replace("_", ""), m.end()
            if j < n and harf(s[j]):
                raise Ret("sayının ardında harf")
            try:
                v = int(t, 0) if t[:2].lower() in ("0x", "0b") else int(t) if t.isdigit() else None
            except ValueError:
                raise Ret("sayı")
            out.append(("ONDALIK" if v is None else "TAM" if v <= 2**63 - (t[:2].lower() in ("0x", "0b")) else "BÜYÜKTAM", m[0], i, j))
            i = j
        elif c == "'":
            m = re.compile(r"""'(?:\\(?:[ntr0\\"'{}]|u\{([0-9a-fA-F]+)\})|[^'\\\n])'""").match(s, i)
            if not m or m[1] and (int(m[1], 16) > 0x10FFFF or 0xD800 <= int(m[1], 16) < 0xE000):
                raise Ret("tek tırnak")
            out.append(("HARF", m[0], i, m.end()))
            i = m.end()
        elif c == '"':
            i = metin(i + 1, i, True)
        elif c == "}" and ic and ic[-1] == 0:
            ic.pop()
            i = metin(i + 1, i, False)
        elif harf(c) or c == "_":
            j = i
            while j < n and (s[j].isalnum() or s[j] == "_"):
                j += 1
            out.append(("SÖZCÜK" if s[i:j] in SOZCUK else "AD", s[i:j], i, j))
            i = j
        else:
            t = next((x for x in ISARET if s.startswith(x, i)), None)
            if not t or s.startswith(("&&", "||"), i):
                raise Ret(f"simge {c!r}")
            out.append(("İŞARET", t, i, i + len(t)))
            i += len(t)
    if ic:
        raise Ret("metin içi ifade kapanmadı")
    if out and out[-1][0] != "SATIR":
        out.append(("SATIR", "\n", n, n))
    out.append(("DOSYASONU", "", n, n))
    return out


# ---- tanıyıcı ----


class Oku:
    def __init__(o, sim, iz=None):
        o.sim, o.bellek, o.en, o.iz = sim, {}, 0, iz

    def kural(o, ad, i):
        k = (ad, i)
        if k not in o.bellek:
            o.bellek[k] = o.x(KURAL[ad], i, i)
        return o.bellek[k]

    def x(o, k, i, bas):
        """`i`den başlayan okumanın sonu ya da None."""
        t, v = k
        if t == "dizi":
            for a in v:
                i = o.x(a, i, bas)
                if i is None:
                    return None
            return i
        if t == "ya":
            for a in v:
                j = o.x(a, i, bas)
                if j is not None:
                    if o.iz is not None:
                        o.iz.add(id(a))
                    return j
            return None
        if t == "belki":
            j = o.x(v, i, bas)
            return i if j is None else j
        if t == "cok":
            while (j := o.x(v, i, bas)) is not None and j > i:
                i = j
            return i
        if t == "bak":
            return None if o.x(v, i, bas) is None else i
        if t == "yok":
            return i if o.x(v, i, bas) is None else None
        if t == "kural":
            return o.kural(v, i)
        s = o.sim[min(i, len(o.sim) - 1)]
        o.en = max(o.en, i)
        if t == "sim":
            return i + 1 if s[1] == v and s[0] in ("İŞARET", "SÖZCÜK") else None
        if t == "ad":
            return i + 1 if s[1] == v and s[0] in ("AD", "TAM") else None
        if v == "BİTİŞİK":
            return i if i and s[2] == o.sim[i - 1][3] else None
        if v == "ARALIK":
            return i if i and s[2] > o.sim[i - 1][3] else None
        if v == "ÇOKSATIR":
            return i if any(x[0] == "SATIR" for x in o.sim[bas:i]) else None
        if v == "HERHANGİ":
            return None if s[0] == "DOSYASONU" else i + 1
        if v == "TİPADI":
            return i + 1 if s[0] == "AD" and (s[1] in TIPLER or s[1][0].isupper()) else None
        return i + 1 if s[0] == v else None


def kabul(metin, iz=None):
    try:
        sim = sozcukle(metin)
    except Ret as e:
        return False, str(e)
    o = Oku(sim, iz)
    if o.kural("program", 0) is not None:
        return True, ""
    s = sim[min(o.en, len(sim) - 1)]
    return False, f"satır {metin.count(chr(10), 0, s[2]) + 1}: {s[1]!r}"


# ---- üretici ----

ADLAR = "a b c x y n toplam ad f g V Kutu açık değiştir taşı güvensiz yerleşim kopyasız bitler genişler olarak bit mantık başlat bellek aygıt ondalık tam dizi harita metin çevir ister sağlar _".split()
SIMGE = {
    "TAM": ["0", "1", "7", "0xff", "1_000"],
    "BÜYÜKTAM": ["18446744073709551615"],
    "HARF": ["'a'", "'\\''", "'\\u{e7}'"],
    "ONDALIK": ["0.5", "1e3"],
    "METİN": ['"s"', '"iki\\nsatır"'],
    "METİNBAŞI": ['"a{'],
    "METİNORTASI": ["} b{"],
    "METİNSONU": ['} c"'],
    "TİPADI": ["tam", "V"],
    "SÖZCÜK": sorted(SOZCUK),
}


def boylar():
    """Kuralın en kısa üretiminin simge sayısı: derinleşince en kısa dal seçilir."""
    b = {k: 10**6 for k in KURAL}

    def f(k):
        t, v = k
        if t == "dizi":
            return sum(map(f, v))
        if t == "ya":
            return min(map(f, v))
        return b[v] if t == "kural" else 0 if t in ("belki", "cok", "bak", "yok") or v in ("BİTİŞİK", "ARALIK", "ÇOKSATIR") else 1

    while (y := {k: f(v) for k, v in KURAL.items()}) != b:
        b = y
    return f


BOY = boylar()


def bozmalar():
    """(kural, bozuk kural, açıklama): seçenek silinir, isteğe bağlı parça silinir ya da zorunlu olur, yineleme bire iner, ileri bakış silinir."""

    def f(k):
        t, v = k
        if t in ("ya", "dizi"):
            for i, a in enumerate(v):
                for y, n in f(a):
                    yield (t, v[:i] + [y] + v[i + 1 :]), n
                if t == "ya":
                    yield (t, v[:i] + v[i + 1 :]), "seçenek yok: " + yaz(a)
        elif t in ("belki", "cok", "bak", "yok"):
            for y, n in f(v):
                yield (t, y), n
            yield ("dizi", []), "yok: " + yaz(k)
            if t in ("belki", "cok"):
                yield (v, "zorunlu: " + yaz(k)) if t == "belki" else (("belki", v), "bir kez: " + yaz(k))

    return [(ad, y, n) for ad, kural in KURAL.items() for y, n in f(kural)]


GORULEN = []


def bozuk_dene(x):
    sys.setrecursionlimit(100000)
    ad, y, _ = x
    asil, KURAL[ad] = KURAL[ad], y
    try:
        for metin, ok, disi in GORULEN:
            if kabul(metin)[0] != ok and not disi:
                return metin
    finally:
        KURAL[ad] = asil
    return None


def kurallari_boz(adet, tohum, gorulen):
    # Kısa programlar önce: fark çabuk çıkar.
    GORULEN[:] = sorted({x for x in gorulen if len(x[0]) < 4000}, key=lambda x: len(x[0]))
    is_ = random.Random(tohum).sample(b := bozmalar(), min(adet, len(b)))
    threading.stack_size(0)
    with ProcessPoolExecutor(int(os.environ.get("IS", os.cpu_count())), mp_context=multiprocessing.get_context("fork")) as h:
        son = list(h.map(bozuk_dene, is_))
    for (ad, _, n), m in zip(is_, son):
        if m is None:
            print("YAŞADI:", ad, "|", n[:150])
    print(f"{len(b)} bozma, {len(is_)} denendi, {sum(m is not None for m in son)} fark edildi")


def dal(k):
    """Kuraldaki bütün seçenekler (ileri bakışların içindekiler dışında)."""
    t, v = k
    if t == "ya":
        yield from v
    if t in ("ya", "dizi"):
        for a in v:
            yield from dal(a)
    elif t in ("belki", "cok"):
        yield from dal(v)


def yollar():
    """Her seçeneğe `program`dan giden bir yol: {düğüm: girilecek dal}."""
    ust, kok, kuyruk = {}, {}, ["program"]
    kullanan = {"program": None}
    for ad in kuyruk:
        yigin = [KURAL[ad]]
        kok[id(KURAL[ad])] = ad
        for k in yigin:
            t, v = k
            for a in v if t in ("ya", "dizi") else [v] if t in ("belki", "cok") else []:
                ust[id(a)] = k
                yigin.append(a)
            if t == "kural" and v not in kullanan:
                kullanan[v] = k
                kuyruk.append(v)
    out = []
    for ad, kural in KURAL.items():
        for a in dal(kural) if ad in kullanan else []:
            yol, x = {}, a
            while x is not None:
                while id(x) in ust:
                    u = ust[id(x)]
                    if u[0] != "dizi":
                        yol[id(u)] = x
                    x = u
                x = kullanan[kok[id(x)]]
            out.append(yol)
    return out


def uret(r, ad, butce, yol=()):
    out, yol = [], dict(yol)

    def g(k, d):
        t, v = k
        dar = len(out) > butce or d > 60
        if id(k) in yol:
            g(yol.pop(id(k)), d + 1)
        elif t == "dizi":
            for a in v:
                g(a, d + 1)
        elif t == "ya":
            g(min(v, key=BOY) if dar else r.choice(v), d + 1)
        elif t == "belki":
            if not dar and r.random() < 0.4:
                g(v, d + 1)
        elif t == "cok":
            while not dar and r.random() < 0.45 and len(out) < butce:
                g(v, d + 1)
        elif t == "kural":
            g(KURAL[v], d + 1)
        elif t in ("sim", "ad"):
            out.append(v)
        elif t == "tur":
            if v == "AD":
                out.append(r.choice(ADLAR) if r.random() < 0.3 else r.choice(ADLAR[:11]))
            elif v == "SATIR":
                out.append("\n")
            elif v in ("BİTİŞİK", "ARALIK"):
                out.append(("", " ")[v == "ARALIK"])
            elif v in SIMGE:
                out.append(r.choice(SIMGE[v]))

    g(KURAL[ad], 0)
    return bitistir(r, out)


def bitistir(r, sim):
    """Simgeler metne: "" bitişik yazar. Çağrı ayracı çoğu kez bitişiktir."""
    s, bitisik = "", True
    for t in sim:
        if t == "":
            bitisik = True
            continue
        # Metin parçalarının içine boşluk girmez, ama çevresine girebilir.
        if not bitisik and not s.endswith("\n") and not (t in "([.,)]" and r.random() < 0.8):
            s += " "
        s, bitisik = s + t, False
    return s + "\n"


def boz(r, sim, havuz):
    sim = list(sim)
    for _ in range(r.choice([1, 1, 1, 2, 3])):
        i = r.randrange(len(sim))
        x = r.random()
        if x < 0.3 and len(sim) > 1:
            del sim[i]
        elif x < 0.45:
            sim.insert(i, sim[i])
        elif x < 0.6:
            j = min(i + 1, len(sim) - 1)
            sim[i], sim[j] = sim[j], sim[i]
        elif x < 0.8:
            sim[i] = r.choice(havuz)
        else:
            sim.insert(i, r.choice(havuz))
    return sim


YOL = yollar()

# Rastgele üretimin seyrek uğradığı yerler.
ELLE = [
    'fonksiyon f(a: metin)\n    ister "a" == a\n    ister doğru veya a == ""\n    sağlar yanlış == doğru\n    ister (1) > 0\n    ister(1)\nson\n',
    "yaz(f<ondalık<m/sn>, tam>(1), f<yok, fonksiyon(V) -> V fırlatır H?>(2), f<a, b>(3), a < b, c > (3))\n",
    "eğer a ise yaz(1) yoksa yaz(2) son\nx = eğer a ise 1 yoksa 2 son\n",
    "x = eğer a ise 1\n  yoksa eğer b ise 2\n  yoksa 3\nson\n",
    "eğer a ise\n  x = eğer a ise 1 yoksa 2\nson\n",
    "a >>= 2\na > >= 2\n",
    "x = a >> 2\nx = a > > 2\n",
    "eşle a\n  1, 2 => yaz(1)\n    f((x) => x)\n    y = g() yakala _ => 0\n  -3 ..= -1 =>\n  yoksa => dur\nson\n",
    "x = f() yakala\n  A(b), m.B => döndür\n  yoksa => 3\nson\n",
    "dene\n  f()\nyakala h\n  yaz(h)\nson\n",
    "x = 5<m/sn> + 5 <m\ny = x.çevir<1/sn>().çevir<1>() + a.eğer.son\n",
    "x = [1, 2,\n]\ny = [:]\nz = [1: 2, 3: 4,]\nt = [0; 3]\n",
    "fonksiyon f(\n  a: tam = 1,\n  değiştir b: tam?,\n)\nson\n",
    "x = a\n  .b()\n  // yorum\n  .c()\n",
    "arayüz A;;son\nyapı B;;açık: tam;;açık açık: tam;;son\nçeşit C;;açık;;son\nfonksiyon f();;son\nx = f() yakala\n;;yoksa => 1\n;;son\n",
    "eşle a\n  A() => dur\n  m.B(x, y,) => dur\nson\nx = f() yakala\nson\n",
    "f<tam, V, metin>(1)\nf<dizi<tam, 3>, tam>(1)\nf<dizi<a, 3>, tam>(1)\n",
    "x = 1 << 2 << 3\nx = a & b & c\nx = a & b | c\nx = a + b & c\n",
    "arayüz A\n  fonksiyon f(taşı öz)\nson\n",
    "arayüz A\n  fonksiyon f(değiştir öz, a: tam) -> tam\nson\n",
    "eğer a ise 1 yoksa 2 son.b = 3\n",
    "her değiştir, x d içinde son\nher değiştir x d içinde son\nher i, değiştir x d içinde son\n",
    "eşle a\n  (1) => f((x) => x,\n    (y) => y)\n  yoksa => dur\nson\n",
    "x = a..b\nher i 0..=n içinde devam son\n",
    "yaz(\"a{f(\"b{(\n1)}\")}\")\n",
]

# ---- karşılaştırma ----

yerel = threading.local()


def bicim_farki(once, sonra):
    """Biçimleyici boşluk ve satır sonundan başka bir şeyi değiştirmez."""
    try:
        a, b = ([x[1] for x in sozcukle(m) if x[0] != "SATIR"] for m in (once, sonra))
    except Ret as e:
        return f"biçimlenmişi okunmuyor ({e}): {sonra[:300]!r}"
    i = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
    return f"{a[i:i + 3]} → {b[i:i + 3]}: {sonra[:300]!r}" if a != b else None if kabul(sonra)[0] else f"biçimlenmişi reddediliyor: {sonra[:300]!r}"


def derleyici(metin, klasor):
    f = f"{klasor}/{threading.get_ident()}.ent"
    Path(f).write_text(metin)
    # `biçimle` yalnız çözümler: denetçinin aynı kodlu tanıları karışmaz.
    try:
        p = subprocess.run([E, "biçimle", f], capture_output=True, text=True, timeout=20)
    except subprocess.TimeoutExpired:
        return [("ASILDI", "derleyici 20 saniyede bitirmedi")], []
    kod = re.findall(r"^hata\[(\w+)\]: (.*)", p.stderr, re.M)
    assert p.returncode == (1 if kod else 0), (p.returncode, p.stderr[-500:], metin)
    if not kod and (y := bicim_farki(metin, p.stdout)):
        return [("BİÇİM", y)], []
    # T128: çağrıya yazılan `taşı`; sözdizimi değil, anlam.
    return [k for k in kod if k[0] not in DISI and k[0] != "T128"], [k for k in kod if k[0] in DISI]


def main():
    sys.setrecursionlimit(100000)
    threading.stack_size(512 << 20)
    boz_ = sys.argv[1] == "--boz"
    if boz_:
        del sys.argv[1]
    if sys.argv[1] == "--oku":
        r = []
        t = threading.Thread(target=lambda: r.append(kabul(Path(sys.argv[2]).read_text())))
        t.start(), t.join()
        print(*r[0])
        sys.exit(not r[0][0])
    adet, tohum = 12000 if boz_ else int(sys.argv[1]), int(sys.argv[2])
    threading.stack_size(64 << 20)
    sayac, fark, iz = Counter(), [], set()
    depo = [p for d in ("testler", "ornekler", "standart", "olcum", "sinav/gorevler") for p in sorted((KOK / d).rglob("*.ent"))]
    parca = []
    gorulen = []

    def dene(tur, metin, klasor):
        iz2 = set()
        ok, neden = kabul(metin, iz2)
        soz, disi = derleyici(metin, klasor)
        gorulen.append((metin, not soz, bool(disi)))
        if ok == (not soz):
            sayac[tur, "kabul" if ok else "ret"] += 1
            if ok:
                iz.update(iz2)
        elif not ok and disi or any(k == "S024" for k, _ in disi):
            sayac[tur, "belirsiz"] += 1
        else:
            fark.append((len(metin), tur, metin, "kabul" if ok else f"ret ({neden})", soz[:2] or "kabul"))
        return ok

    def oku(p, klasor):
        metin = p.read_text()
        if dene("depo", metin, klasor) and len(metin) < 6000:
            sim = [x for x in sozcukle(metin)[:-1]]
            # Bir düzey girintideki parçalar: en dış düzeyde `son` ile biten bölümler.
            bas = 0
            for i, x in enumerate(sim):
                if x[0] == "SATIR" and x[2] + 1 < len(metin) and metin[x[2] + 1] not in " \n" and i - bas > 3:
                    parca.append([metin[y[2] : y[3]] or "\n" for y in sim[bas:i]])
                    bas = i + 1

    def bir(i, klasor):
        r = random.Random(f"{tohum}/{i}")
        if i % 2:
            # Yarısı belli bir seçeneğe uğrar: seyrek kurallar da denensin.
            dene("üretilen", uret(r, "program", r.choice([6, 15, 40]), YOL[i // 4 % len(YOL)] if i % 4 == 1 else ()), klasor)
        else:
            p = r.choice(parca)
            dene("bozulan", bitistir(r, boz(r, p, havuz)), klasor)

    with tempfile.TemporaryDirectory() as k, ThreadPoolExecutor(int(os.environ.get("IS", os.cpu_count()))) as h:
        list(h.map(lambda p: oku(p, k), depo))
        list(h.map(lambda m: dene("elle", m, k), ELLE))
        parca.sort()
        havuz = sorted({t for p in parca for t in p if len(t) < 12}) + sorted(SOZCUK) + ISARET + ["\n", ";", "", ""] * 5
        list(h.map(lambda i: bir(i, k), range(adet)))
    if boz_:
        assert not fark, fark[0]
        return kurallari_boz(int(sys.argv[1]), tohum, gorulen)
    dallar = [(ad, a) for ad, kural in KURAL.items() for a in dal(kural)]
    acik = [(ad, yaz(a)) for ad, a in dallar if id(a) not in iz]
    print(dict(sorted(sayac.items())), f"farklı: {len(fark)}", f"seçenek: {len(dallar) - len(acik)}/{len(dallar)}")
    for ad, a in acik:
        print("  hiç geçmeyen seçenek:", ad, "→", a[:100])
    for _, tur, metin, biz, o in sorted(fark, key=lambda x: x[0])[: int(os.environ.get("GOSTER", 12))]:
        print(f"--- {tur}: dilbilgisi {biz}, derleyici {o}\n{metin[:600]}")
    sys.exit(bool(fark))


def yaz(k):
    t, v = k
    if t in ("ya", "dizi"):
        return "(" + (" | " if t == "ya" else " ").join(map(yaz, v)) + ")"
    return {"belki": "[{}]", "cok": "{{{}}}", "bak": "&{}", "yok": "!{}"}.get(t, "{}").format(v if isinstance(v, str) else yaz(v))


if __name__ == "__main__":
    main()
