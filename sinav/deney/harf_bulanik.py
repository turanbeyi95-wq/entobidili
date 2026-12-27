#!/usr/bin/env python3
"""Harfin sayısı `'a'` (öneri 042): depodaki programlarda yazılı sayılar aynı değerdeki harfe çevrilir.

Program ya T137 ile reddedilir ya da bayt kodu harfi harfine aynı kalır; üçüncü bir sonuç (başka kod, başka hata, çökme) kusurdur.
Program koşulmaz (`entobi sök`), dosya ve ağ kullanan programlar da girer.
Kullanım: python3 sinav/deney/harf_bulanik.py 3000 <tohum>   (IS=4 iş parçacığı)
"""
import collections, concurrent.futures as cf, glob, os, random, re, subprocess, sys, tempfile

KOK = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(KOK, "sinav", "deney"))
import dilbilgisi as D

E = os.environ.get("ENTOBI", os.path.join(KOK, "target/release/entobi"))
OZEL = {10: "\\n", 9: "\\t", 13: "\\r", 0: "\\0", 92: "\\\\", 39: "\\'", 34: '"', 123: "{"}


def sok(yol, *k):
    p = subprocess.run([E, *k, yol], capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=30, env={**os.environ, "NO_COLOR": "1"})
    return p.returncode, p.stdout, p.stderr


def yaz(n, r):
    if n in OZEL and r.random() < 0.8:
        return f"'{OZEL[n]}'"
    if n < 32 or n == 127 or 0xD800 <= n < 0xE000 or n > 0x10FFFF or n in (39, 92) or r.random() < 0.2:
        return "'\\u{%x}'" % n if n < 0xD800 or 0xE000 <= n <= 0x10FFFF else None
    c = chr(n)
    return f"'{c}'" if c.isprintable() and n < 0x300 else "'\\u{%x}'" % n


def dene(is_):
    dosya, metin, asil, yerler, tohum, k = is_
    r = random.Random(tohum)
    sec = sorted(r.sample(yerler, min(len(yerler), r.choice((1, 1, 1, 2, 5)))), reverse=True)
    yeni, degisen = metin, 0
    for i, j in sec:
        h = yaz(int(metin[i:j].replace("_", ""), 0), r)
        if h:
            yeni, degisen = yeni[:i] + h + yeni[j:], degisen + 1
    if not degisen:
        return "değişmedi", None
    yol = os.path.join(os.path.dirname(dosya), f"harf_{k}.ent")
    try:
        with open(yol, "w") as f:
            f.write(yeni)
        kod, cikti, hata = sok(yol, "sök")
    except subprocess.TimeoutExpired:
        return "KUSUR", (dosya, "bitmedi", yeni)
    finally:
        os.path.exists(yol) and os.remove(yol)
    if kod == 0:
        ad = lambda s: s.replace(os.path.basename(yol), "").replace(os.path.basename(dosya), "")
        return ("aynı", None) if ad(cikti) == ad(asil) else ("KUSUR", (dosya, "başka kod", yeni))
    kodlar = set(re.findall(r"^hata\[(\w+)\]", hata, re.M))
    # T070: tipi yalnız harften çıkacak genel çağrı; hep T137 ile birlikte. S010: sayı isteyen söz dizimi (`yerleşim 8`, `bit`).
    if "T137" in kodlar:
        return "ret", None
    if kodlar and all(k[0] == "S" for k in kodlar):
        return "söz dizimi", None
    return "KUSUR", (dosya, sorted(kodlar) or hata[-300:], yeni)


def main():
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    r, havuz = random.Random(tohum), []
    # Kopyalar geçici klasöre yazılır; `kullan` satırları yanındaki dosyaları bağla bulur.
    tut = tempfile.TemporaryDirectory(prefix="harf_")
    kutu = tut.name
    dosyalar = sorted(glob.glob(f"{KOK}/testler/*.ent") + glob.glob(f"{KOK}/testler/deger/*.ent") + glob.glob(f"{KOK}/ornekler/*.ent"))
    r.shuffle(dosyalar)

    def oku(d):
        m = open(d).read()
        try:
            s = D.sozcukle(m)
        except D.Ret:
            return None
        # `-1` tek yazılı sayıdır, `-'\u{1}'` hesap: değeri aynı, kodu değil.
        y = [(b, e) for i, (t, _, b, e) in enumerate(s) if t == "TAM" and s[i - 1][1] != "-"]
        yol = os.path.join(kutu, d.replace("/", "_"))
        os.makedirs(yol)
        for x in os.listdir(os.path.dirname(d)):
            os.symlink(os.path.join(os.path.dirname(d), x), os.path.join(yol, x))
        d = os.path.join(yol, os.path.basename(d))
        kod, cikti, _ = sok(d, "sök")
        return (d, m, cikti, y) if y and kod == 0 else None

    is_ = int(os.environ.get("IS", "4"))
    with cf.ThreadPoolExecutor(is_) as h:
        havuz = [x for x in h.map(oku, dosyalar[: max(60, n // 8)]) if x]
        sonuc = collections.Counter()
        for k, b in h.map(dene, [(*r.choice(havuz), r.randrange(1 << 60), i) for i in range(n)]):
            sonuc[k] += 1
            if b and sonuc["KUSUR"] <= 5:
                y = tempfile.mktemp(suffix=".ent", prefix="harf_kusur_")
                open(y, "w").write(b[2])
                print("KUSUR", os.path.basename(b[0]), b[1], y)
    print(f"{len(havuz)} program:", dict(sonuc))
    sys.exit(bool(sonuc["KUSUR"]))


main()
