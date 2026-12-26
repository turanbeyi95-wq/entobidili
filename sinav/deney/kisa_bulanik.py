#!/usr/bin/env python3
"""Kısa isimsiz fonksiyon (öneri 024): uzun biçimle yazılmış program = aynı programın kısa biçimlisi, sanal makinede ve yerelde.

  python3 sinav/deney/kisa_bulanik.py <adet> <tohum>     # tip_bulanik.py ve yerel_bulanik.py'nin rastgele programları
  python3 sinav/deney/kisa_bulanik.py --depo             # testler/, ornekler/, standart/ ve sınav çözümlerindeki geri çağrılar

Çağrı argümanındaki tek ifadelik `fonksiyon(x: T) -> U döndür ifade son`, `(x) => ifade` olur. Kısa biçimde dönüş tipi yazılmadığı için
`dönüştür` gibi yerlerde sonucun tipi değişebilir (`-> ondalık döndür 1`): o zaman ifade `aynı_<U>(…)` ile sarılıp yeniden denenir.
Reddedilebilecek tek durum tipin belli olmamasıdır (T130); hepsi sayılır.
"""
import collections
import glob
import os
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tip_bulanik
import yerel_bulanik

E = os.path.abspath(os.environ.get("ENTOBI", "target/release/entobi"))
ENV = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}
SIMGE = re.compile(r'//[^\n]*|"""[\s\S]*?"""|"(?:\\.|[^"\\\n])*"|\n|[ \t]+|[^\W\d]\w*|\d[\w.]*|=>|->|==|\S')
ACAN = {"eğer", "her", "iken", "sürekli", "eşle", "yapı", "çeşit", "arayüz", "bitler"}
SOZCUK = set("ve veya değil içinde döndür ise yoksa eğer iken eşle fonksiyon dene yakala fırlat yaz_ güvensiz ise".split()) - {"yaz_"}
AYNI = "\nfonksiyon aynı_<T_>(x_: T_) -> T_\n    döndür x_\nson\n"


def bos(t):
    return t.isspace() or t.startswith("//")


def cevir(kod, sar):
    """Kısaya çevrilmiş kod ve çevrilen fonksiyon sayısı. `sar`: dönüş tipi yazılıysa ifadeyi `aynı_<U>` ile sarar."""
    ts = SIMGE.findall(kod)
    n, i, cikti, yigin = 0, 0, [], []

    def sonraki(j):
        while j < len(ts) and bos(ts[j]):
            j += 1
        return j

    def kapat(j):
        """`(`ın eşi."""
        d = 0
        while True:
            d += (ts[j] in "([{") - (ts[j] in ")]}")
            if d == 0:
                return j
            j += 1

    def dene(i):
        a = sonraki(i + 1)
        if a >= len(ts) or ts[a] != "(":
            return None
        b = kapat(a)
        adlar, der, bas = [], 0, True
        for j in range(a + 1, b):
            t = ts[j]
            if bos(t):
                continue
            if bas:
                k = sonraki(j + 1)
                if not t.isidentifier() or t in ("değiştir", "taşı") or ts[k] != ":":
                    return None
                adlar.append(t)
                bas = False
            der += (t in "([{<") - (t in ")]}>")
            if t == "=":
                return None
            if t == "," and der == 0:
                bas = True
        j = sonraki(b + 1)
        tip = ""
        if ts[j] == "->":
            j = b = sonraki(j + 1)
            der = 0
            while not (der == 0 and (ts[j] in ("döndür", "\n", "fırlatır") or ts[j].startswith("//"))):
                der += (ts[j] in "([{<") - (ts[j] in ")]}>")
                j += 1
            tip = "".join(ts[b:j]).strip()
            j = sonraki(j)
        if ts[j] == "fırlatır" or bool(tip) != (ts[j] == "döndür"):
            return None
        bas = sonraki(j + 1) if tip else j
        der, j = 1, bas
        while True:
            t = ts[j]
            if t.isidentifier():
                once = next((x for x in reversed(ts[:j]) if not bos(x)), "")
                govdeli = t == "fonksiyon" and ts[sonraki(j + 1)] == "(" and (ts[sonraki(sonraki(j + 1) + 1)] == ")" or ts[sonraki(sonraki(sonraki(j + 1) + 1) + 1)] == ":" or ts[sonraki(sonraki(j + 1) + 1)] in ("değiştir", "taşı"))
                der += t in ACAN and once != "." and (t != "eğer" or once != "yoksa") or govdeli
                k = sonraki(j + 1)
                der += t == "yakala" and ts[k].isidentifier() and "\n" in ts[k + 1 : sonraki(k + 1)] and once != "."
                der -= t == "son"
                if der == 0:
                    break
            j += 1
        govde = "".join(ts[bas:j]).rstrip()
        ic = [t for t in ts[bas:j] if not bos(t)]
        # Deyimli gövde: birden çok satır (ayraçların dışında), atama, bildirim, döndür.
        d = b_ = 0
        for k in range(bas, bas + len(SIMGE.findall(govde))):
            t = ts[k]
            d += (t in "([{") - (t in ")]}")
            b_ += (t in ACAN and ts[k - 2] != "yoksa" or t == "fonksiyon") - (t == "son")
            if d == 0 and b_ <= 0 and (t == "\n" or t in ("=", "döndür", "değişken", "sabit", "fırlat")):
                return None
        if "//" in govde or not ic or ic[0] in ACAN and not tip or ic[0] in ("dene", "döndür", "değişken", "sabit"):
            return None
        govde = cevir(govde, sar)[0]
        if sar and tip:
            govde = f"aynı_<{tip}>({govde})"
        return f"({', '.join(adlar)}) => {govde}", j

    once = ""
    while i < len(ts):
        t = ts[i]
        if t == "(":
            yigin.append(i > 0 and not bos(ts[i - 1]) and bool(re.fullmatch(r"[^\W\d]\w*|[)\]>]", once)) and once not in SOZCUK)
        elif t in "[{":
            yigin.append(False)
        elif t in ")]}" and yigin:
            yigin.pop()
        if t == "fonksiyon" and yigin and yigin[-1] and once in ("(", ",", ":"):
            y = dene(i)
            if y and ts[sonraki(y[1] + 1)] not in (".", "[", "(", "?"):
                cikti.append(y[0])
                n += 1
                i, once = y[1] + 1, "son"
                continue
        cikti.append(t)
        if not bos(t):
            once = t
        i += 1
    return "".join(cikti), n


def kos(kl, ad, kod, yerel, dizin=None):
    """(derlendi mi, hata kodları, çıktı)"""
    p = os.path.join(dizin or kl, f"kisa_{ad}.ent" if dizin else f"{ad}.ent")
    open(p, "w").write(kod)
    try:
        d = subprocess.run([E, "derle", p, "-o", f"{kl}/{ad}"], capture_output=True, text=True, env=ENV, timeout=60)
        if d.returncode:
            return False, sorted(set(re.findall(r"^hata\[(\w+)\]", d.stderr, re.M))) or [d.stderr[:300]], d.stderr
        c = []
        for k in [[E, p]] + [[f"{kl}/{ad}"]] * yerel:
            y = yerel_bulanik.sinirli(k, sure=5)
            if y is None:
                return True, [], None
            # Panik iletisinin konumu değişir: ilk satırı yeter.
            pan = re.search(r"^(panik|hata): .*", y.stderr, re.M)
            c.append((y.returncode, re.sub(r"\S+\.ent:\d+", "KONUM", y.stdout), pan[0] if pan and y.returncode else ""))
        os.unlink(f"{kl}/{ad}")
        return True, [], c
    finally:
        if dizin:
            os.unlink(p)


def karsilastir(kl, ad, kod, dizin=None):
    kisa, n = cevir(kod, False)
    if n == 0:
        return "geri çağrı yok", 0, None
    uz = kos(kl, f"{ad}u", kod, True, dizin=dizin)
    if not uz[0]:
        return "uzunu da derlenmiyor", 0, None
    if uz[2] is None:
        return "büyük (atlandı)", 0, None
    k = kos(kl, f"{ad}k", kisa, True, dizin=dizin)
    if k[0] and k[2] == uz[2]:
        return "aynı", n, None
    kisa = cevir(kod, True)[0] + AYNI
    s = kos(kl, f"{ad}s", kisa, True, dizin=dizin)
    if s[0] and s[2] == uz[2]:
        return "aynı (dönüş tipi yazılınca)", n, None
    if not s[0] and "T130" in s[1]:  # ötekiler onun ardından gelir
        return "tipi belli değil (T130)", 0, s[2] if os.environ.get("RED") else None
    if s[1] == ["T002"] and "birikimin tipi başlangıç" in s[2]:
        return "birikimin tipi başlangıçtan dar", 0, None
    if s[0]:
        bilgi = f"uzun {str(uz[2])[:800]}\nkısa {str(s[2])[:800]}"
    else:
        # Ortak başlık yüzlerce satır: ilk hatanın çevresi yeter.
        yer = int(re.search(r":(\d+):\d+$", s[2], re.M)[1])
        bilgi = "\n".join(kisa.split("\n")[max(0, yer - 6) : yer + 2]) + f"\n--- {s[2][:900]}"
    return "FARK", 0, bilgi


def bir(a):
    tohum, kl = a
    r = random.Random(tohum)
    if tohum % 2:
        kod = tip_bulanik.U(r).program()
    else:
        kod = (yerel_bulanik.Uret, yerel_bulanik.Deger, yerel_bulanik.Hata)[tohum // 2 % 3](r).program()
    return karsilastir(kl, str(tohum), kod)


def dosya(a):
    p, kl = a
    kod = open(p).read()
    beklenen = len(re.findall(r"(?<=[(,:] )fonksiyon\(\w+:|(?<=\()fonksiyon\(\w+:", kod))
    if not beklenen:
        return "geri çağrı yok", 0, None
    if "//! hata" in kod or re.search(r"^kullan standart/(dosya|istek|web|soket)", kod, re.M):
        return "atlandı", 0, None
    s = karsilastir(kl, re.sub(r"\W", "_", p), kod, dizin=os.path.dirname(p))
    return s[0], s[1], s[2] and f"{p}\n{s[2]}"


if __name__ == "__main__":
    say, fonk, ornek = collections.Counter(), 0, []
    os.dup2(os.open(os.devnull, os.O_RDONLY), 0)
    ps = [os.path.abspath(p) for d in ("testler/*.ent", "ornekler/*.ent", "sinav/gorevler/**/*.ent") for p in glob.glob(d, recursive=True)]
    with tempfile.TemporaryDirectory() as kl, ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        if sys.argv[1] == "--depo":
            os.chdir(kl)  # dosya yazan örnek depoya bırakmasın
            sonuc = h.map(dosya, [(p, kl) for p in sorted(ps)])
        else:
            n, tohum = int(sys.argv[1]), int(sys.argv[2])
            sonuc = h.map(bir, [(tohum * 100003 + i, kl) for i in range(n)])
        for ad, n, bilgi in sonuc:
            say[ad] += 1
            fonk += n
            if bilgi:
                ornek.append(bilgi)
    print(f"{sum(say.values())} program, kısaya çevrilip aynı çıkan {fonk} fonksiyon: {dict(say)}")
    for x in sorted(ornek, key=len)[:5]:
        print("=" * 60 + "\n" + x)
    sys.exit(bool(say["FARK"]))
