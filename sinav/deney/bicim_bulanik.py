#!/usr/bin/env python3
"""`entobi biçimle`: depodaki programların boşlukları rastgele bozulur, biçimlenmişi aslının biçimlenmişiyle aynı olmalı.
bicim_bulanik.py [tur] [tohum]     ENTOBI=<ikili>
Ayrıca: biçimlenmiş program yeniden biçimlenince değişmez; boşluk dışında hiçbir harf değişmez (yorum ve metin içi boşluk dahil korunur)."""
import os, random, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
E = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))
ISLEC = re.compile(r"(?<=[\w)\]]) (==|!=|<=|>=|=>|->|\?\?|[-+*/%]=|[-+*/%=<>&|^]) (?=[\w(\[])")
# `ister (x) > 0` sözleşme, `ister(x)` çağrıdır: oradaki boşluk anlam taşır.
CAGRI = re.compile(r"(?<![\w.])(?!(?:%s)\()([^\W\d]\w*)\((?=.)" % "|".join(
    "eğer ise yoksa iken her içinde döndür eşle dene fırlat ve veya değil yakala değiştir taşı güvensiz öz sabit ister sağlar".split()))


def bicimle(metin):
    r = subprocess.run([E, "biçimle", "--stdin"], input=metin.encode(), capture_output=True)
    return r.stdout.decode() if r.returncode == 0 else None


def kod_satirlari(metin):
    """Metin, yorum içermeyen ve bunların içinde olmayan satırlar."""
    ic, yorum, out = False, 0, []
    for i, s in enumerate(metin.split("\n")):
        temiz = not ic and not yorum and not re.search(r'"|//|/\*', s)
        k = 0
        while k < len(s):
            if ic:
                k += 2 if s[k] == "\\" else 1
                ic = s[k - 1] != '"' or s[k - 2 : k] == '\\"'
            elif s.startswith("/*", k) or (yorum and s.startswith("*/", k)):
                yorum += 1 if s[k] == "/" else -1
                k += 2
            elif not yorum and s.startswith("//", k):
                break
            else:
                ic = not yorum and s[k] == '"'
                k += 1
        if temiz and s.strip():
            out.append(i)
    return out


def boz(s, r, genis):
    ic = s.strip()
    kac = lambda m, x: x if r.random() < 0.5 else m[0]
    if ".." not in ic:  # aralık sınırında `a-1..b+1` sıkı yazımı bilerek korunur
        ic = ISLEC.sub(lambda m: kac(m, m[1]), ic)
    ic = re.sub(r", ", lambda m: kac(m, r.choice([",", " ,", " , "])), ic)
    ic = re.sub(r"(?<=\w): (?=\w)", lambda m: kac(m, r.choice([":", " : ", " :"])), ic)
    ic = CAGRI.sub(lambda m: kac(m, r.choice([m[1] + " (", m[1] + "( "])), ic) if not ic.startswith(("çeşit", "eşle")) and "=>" not in ic else ic
    ic = re.sub(r"(?<=[\w)\]])([)\]])", lambda m: kac(m, " " + m[1]), ic)
    ic = re.sub(r"(?<=[^\W\d])\.(?=[^\W\d])", lambda m: kac(m, r.choice([" .", ". "])), ic)
    if genis:
        ic = re.sub(r"(?<=\S) (?=\S)", lambda m: r.choice([" ", "   ", "\t", " \t "]), ic)
    return " " * r.randrange(9) + ic + " " * r.randrange(3)


def tek(is_):
    ad, metin, asil, tohum = is_
    r = random.Random(tohum)
    satir = metin.split("\n")
    asil_satir = metin.split("\n")
    d = lambda j: len(asil_satir[j]) - len(asil_satir[j].lstrip()) if 0 <= j < len(asil_satir) and asil_satir[j].strip() else -1
    surer = lambda j: 0 < j and re.search(r"(\b(ve|veya)|[^\w\s\")\]?])\s*$", asil_satir[j - 1])
    # Ayracı kapatan satır, içindekiyle aynı düzeyde sayılır.
    kapar = lambda j: j < len(asil_satir) and asil_satir[j].lstrip().startswith((")", "]"))
    for i in kod_satirlari(metin):
        if r.random() < 0.5:
            # Geniş boşluk hizalı sütun sanılabilir; yalnız komşuları başka düzeydeki satırda denenir.
            satir[i] = boz(satir[i], r, d(i) not in (d(i - 1), d(i + 1)) and not surer(i) and not surer(i + 1) and not kapar(i) and not kapar(i + 1))
    bozuk = "\n".join(satir)
    yeni = bicimle(bozuk)
    return None if yeni == asil else (ad, tohum, bozuk, yeni)


def main():
    n, tohum = int(sys.argv[1]) if len(sys.argv) > 1 else 3000, int(sys.argv[2]) if len(sys.argv) > 2 else 1
    ad = sorted(str(p.relative_to(KOK)) for k in ("standart", "testler", "ornekler", "sinav/gorevler") for p in (KOK / k).rglob("*.ent"))
    programlar, kusur = [], 0
    bosluksuz = lambda s: re.sub(r"\s+", "", s.replace("\ufeff", ""))
    for a in ad:
        m = (KOK / a).read_text().replace("\r", "")
        b = bicimle(m)
        if b is None:
            continue
        if bosluksuz(b) != bosluksuz(m) or bicimle(b) != b:
            kusur += 1
            print(f"KUSUR {a}: {'boşluk dışında değişti' if bosluksuz(b) != bosluksuz(m) else 'ikinci biçimleme değiştiriyor'}")
        programlar.append((a, b))
    r = random.Random(tohum)
    isler = [(*(p := r.choice(programlar)), p[1], r.random()) for _ in range(n)]
    with ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        fark = [x for x in h.map(tek, isler) if x]
    for a, t, bozuk, yeni in fark[:5]:
        asil = dict(programlar)[a]
        print(f"FARK {a} (tohum {t})")
        if yeni is None:
            print("  bozulmuş hâli derlenmiyor")
            continue
        for x, y in [(x, y) for x, y in zip(asil.split("\n"), yeni.split("\n")) if x != y][:4]:
            print("  -", x, "\n  +", y)
    print(f"{len(programlar)} program, {n} bozma: {len(fark)} fark, {kusur} kusur")
    sys.exit(bool(fark or kusur))


main()
