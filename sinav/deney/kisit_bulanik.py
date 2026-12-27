#!/usr/bin/env python3
"""Tip parametresine kısıt (öneri 014), iki yönlü: rastgele genel fonksiyonlar ↔ model.

Üretici her gövdenin hangi kısıtlara gerek duyduğunu bilir. Sınananlar:
1. Yazılı kısıt yetiyorsa şablon tanımda geçer ve kısıta uyan HER tiple derlenir; sanal makine = yerel.
2. Yetmiyorsa tam olarak eksik kısıtlar T125 olur; `entobi düzelt` ekleyince program geçer.
3. Kısıta uymayan tip kullanım yerinde T124 olur, başka hata çıkmaz.

    python3 sinav/deney/kisit_bulanik.py 1500 <tohum>   (IS=4: koşut iş; SAKLA=<klasör>: bulguları yazar)
"""

import os
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))

BASLIK = """arayüz Konuşan
    fonksiyon ses(öz) -> metin
    fonksiyon artır(değiştir öz, n: tam)
son
yapı Nokta
    x: tam
    y: tam
son
yapı Kedi uygula Konuşan
    ad: metin
    n: tam = 0
    fonksiyon ses(öz) -> metin
        döndür "{öz.ad}/{öz.n}"
    son
    fonksiyon artır(değiştir öz, n: tam)
        öz.n += n
    son
son
çeşit Zil uygula Konuşan
    Kapı
    Okul(ders: tam)
    fonksiyon ses(öz) -> metin
        döndür "zil {öz}"
    son
    fonksiyon artır(değiştir öz, n: tam)
        yazBitişik("[{n}]")
    son
son
yapı İşli
    f: fonksiyon(tam) -> tam
son
yapı Kayıt yerleşim 4
    a: doğal16
    b: tam8
    c: bayt
son
bitler Bayrak: bayt
    açık: mantık
    düzey: 3 bit
    _: 4 bit
son
yapı Kutu<T>
    içi: T
    yedek: dizi<T> = []
    fonksiyon koy(değiştir öz, x: T)
        öz.yedek.ekle(öz.içi)
        öz.içi = x
    son
son
yapı EşKutu<T: Eşitlenebilir>
    içi: T
    fonksiyon aynı(öz, x: T) -> mantık
        döndür öz.içi == x
    son
son
çeşit Belki<T>
    Var(değer: T)
    Hiç
son
fonksiyon kimlik<T>(x: T) -> T
    döndür x
son
fonksiyon taşı<T: Aktarılabilir>(x: T) -> T
    döndür x
son
fonksiyon ikiKat(x: tam) -> tam
    döndür x * 2
son
fonksiyon üçKat(x: tam) -> tam
    döndür x * 3
son
"""

ES, AN, SI, SA, AK, YE, KO = "Eşitlenebilir", "Anahtar", "Sıralanabilir", "Sayı", "Aktarılabilir", "Yerleşimli", "Konuşan"
VERIR = {AN: {ES}, SI: {ES}, SA: {ES, SI}, YE: {ES}}


def acik(k):
    """Kısıt kümesinin verdiği her şey."""
    return set(k).union(*(VERIR.get(x, set()) for x in k))


# tip → (iki ayrı değer, uyduğu kısıtlar)
TIPLER = {
    "tam": (["3", "-7"], {ES, AN, SI, SA, AK, YE}),
    "bayt": (["200", "0"], {ES, AN, SI, SA, AK, YE}),
    "doğal64": (["18446744073709551615", "1"], {ES, AN, SI, SA, AK, YE}),
    "ondalık": (["1.5", "-0.25"], {ES, SI, SA, AK}),
    "para": (["12.50<TL>", "-3<TL>"], {ES, AN, SI, AK}),
    "metin": (['"çığ"', '"a"'], {ES, AN, SI, AK}),
    "mantık": (["doğru", "yanlış"], {ES, AN, AK}),
    "Nokta": (["Nokta(1, 2)", "Nokta(1, 3)"], {ES, AK}),
    "Kedi": (['Kedi("p")', 'Kedi("b", 4)'], {ES, AK, KO}),
    "Zil": (["Kapı", "Okul(3)"], {ES, AK, KO}),
    "Konuşan": (['Kedi("k")', "Okul(1)"], {ES, KO}),
    "Kayıt": (["Kayıt(300, -1, 9)", "Kayıt(1, 2, 3)"], {ES, AK, YE}),
    "Bayrak": (["Bayrak(doğru, 5)", "Bayrak(yanlış, 2)"], {ES, AK, YE}),
    "dizi<tam>": (["[1, 2]", "[]"], {ES, AK}),
    "dizi<bayt, 2>": (["[1, 2]", "[0, 9]"], {ES, AK, YE}),
    "tam?": (["yok", "5"], {ES, AK}),
    "metin?": (['"m"', "yok"], {ES, AK}),
    "harita<metin, tam>": (['["a": 1]', "[:]"], {ES, AK}),
    "Kutu<tam>": (["Kutu(1)", "Kutu(2)"], {ES, AK}),
    "Belki<metin>": (['Var("v")', "Hiç"], {ES, AK}),
    "fonksiyon(tam) -> tam": (["ikiKat", "üçKat"], set()),
    "İşli": (["İşli(ikiKat)", "İşli(üçKat)"], set()),
    "dizi<fonksiyon(tam) -> tam>": (["[ikiKat]", "[]"], set()),
}


class Govde:
    """`fonksiyon fN<T: …>(x: T, y: T, değiştir z: T, d: dizi<T>) -> metin`"""

    def __init__(s, r, once):
        s.r, s.once, s.gerek, s.n, s.satir = r, once, set(), 0, ["değişken s = \"\""]
        s.girinti = 0

    def ad(s):
        s.n += 1
        return f"v{s.n}"

    def t(s):
        """T tipinde ifade."""
        return s.r.choice(["x", "y", "z", "d[0]", "d[-1]", "kimlik(x)", "Kutu(y).içi", "(d.al(9) ?? y)", "[x, y][1]", "d.ilk()"])

    def bagli(s):
        """Yalnız T tipinin beklendiği yerde: genel çağrı, çıkarılan tip."""
        return s.t()

    def yaz(s, m):
        s.satir.append("    " * s.girinti + m)

    def deyim(s, d=2):
        r, t = s.r, s.t
        k = r.randrange(29)
        v = s.ad()
        if k == 0:
            s.yaz(f's += "{{{t()}}} "')
        elif k == 27:
            s.gerek.add(SA)
            s.yaz(f's += "{{{t()}.ondalık() * 0.5}} "')
        elif k == 28:
            s.gerek.add(SA)
            s.yaz(f's += "{{[{t()}, {t()}].{r.choice(["enBüyük", "enKüçük", "ortalama"])}()}} "')
        elif k == 1:
            s.gerek.add(ES)
            s.yaz(f's += "{{{t()} {r.choice(["==", "!="])} {t()}}} "')
        elif k == 2:
            s.gerek.add(SI)
            s.yaz(f's += "{{{t()} {r.choice(["<", "<=", ">", ">="])} {t()}}} "')
        elif k == 3:
            s.gerek.add(ES)
            s.yaz(f's += "{{d.{r.choice(["içerir", "bul"])}({t()})}} "')
        elif k == 4:
            s.gerek.add(AN)
            s.yaz(f"değişken {v}: harita<T, tam> = [{t()}: 1]")
            s.yaz(f"{v}[{t()}] = 2")
            s.yaz(f's += "{{{v}.içerir({t()})}} {{{v}}} "')
        elif k == 5:
            s.gerek.add(SI)
            s.yaz(f"değişken {v} = d.kopya()")
            s.yaz(f"{v}.sırala()")
            s.yaz(f's += "{{{v}}} "')
        elif k == 6:
            s.gerek.add(KO)
            s.yaz(f"s += {t()}.ses()")
        elif k == 7:
            s.gerek.add(KO)
            s.yaz(f"z.artır({r.randrange(5)})")
            s.yaz('s += "{z} "')
        elif k == 8:
            s.gerek.add(AK)
            s.yaz(f"değişken {v} = başlat taşı({t()})")
            s.yaz(f's += "{{{v}.sonuç()}} "')
        elif k == 9:
            s.gerek.add(AK)
            s.yaz(f"değişken {v} = başlat taşı([{t()}])")
            s.yaz(f's += "{{{v}.sonuç()}} "')
        elif k == 10:
            s.gerek.add(YE)
            s.yaz(f"değişken {v}: dizi<T, 2> = [{t()}, {t()}]")
            s.yaz(f"{v}[1] = {t()}")
            s.yaz(f's += "{{{v}}} "')
        elif k == 11:
            s.yaz(f"değişken {v} = Kutu({t()})")
            s.yaz(f"{v}.koy({t()})")
            s.yaz(f's += "{{{v}}} "')
        elif k == 12:
            s.gerek.add(ES)
            s.yaz(f's += "{{EşKutu({t()}).aynı({t()})}} "')
        elif k == 13:
            s.gerek.add(ES)
            s.yaz(f's += "{{EşKutu([{t()}]).aynı([{t()}])}} {{Kutu({t()}) == Kutu({t()})}} "')
        elif k == 14:
            s.yaz(f"değişken {v}: T? = {r.choice(['yok', t(), 'd.al(0)', 'd.al(7)'])}")
            s.yaz(f"eğer {v} != yok ise")
            s.yaz(f'    s += "{{{v}}} "')
            s.yaz("yoksa")
            s.yaz(f'    s += "boş "')
            s.yaz("son")
        elif k == 15:
            s.yaz(f'z = {r.choice([t(), f"kimlik({t()})"])}')
        elif k == 16:
            s.yaz(f"değişken {v}: Belki<T> = {r.choice([f'Var({t()})', 'Hiç'])}")
            s.yaz(f"eşle {v}")
            s.yaz(f'    Var(q) => s += "{{q}} "')
            s.yaz('    Hiç => s += "hiç "')
            s.yaz("son")
        elif k == 17:
            s.yaz(f"değişken {v} = d.kopya()")
            s.yaz(f"{v}.ekle({t()})")
            s.yaz(f"{v}.araya(0, {t()})")
            s.yaz(f"{v}.ters()")
            s.yaz(f's += "{{{v}}} {{{v}.uzunluk()}} "')
        elif k == 18:
            s.yaz(f"değişken {v}: harita<metin, T> = [\"a\": {t()}]")
            s.yaz(f'{v}["b"] = {t()}')
            s.yaz(f's += "{{{v}}} {{{v}.al("c") ?? {t()}}} "')
        elif k == 19:
            s.gerek.add(ES)
            s.yaz(f"değişken {v} = {t()}")
            s.yaz(f"s += \"{{d.süz(fonksiyon(q: T) -> mantık döndür q == {v} son)}} \"")
        elif k == 20 and s.once:
            ad, g = r.choice(s.once)
            # Bileşik tip yalnız eşitlik ve aktarma ister; ötekiler `T`nin kendisini.
            sar = r.random() < 0.4 and not g - {ES, AK}
            s.gerek |= g
            s.yaz(f"değişken {v} = {'[' + t() + ']' if sar else t()}")
            a, b = (f"[{t()}]", f"[{t()}]") if sar else (t(), t())
            s.yaz(f"s += {ad}({a}, {b}, değiştir {v}, [{'d' if sar else t()}])")
        elif k == 21 and d:
            s.yaz(f"her {v} d içinde")
            s.girinti += 1
            s.yaz(f'z = {v}')
            s.deyim(d - 1)
            s.girinti -= 1
            s.yaz("son")
        elif k == 22:
            s.gerek.add(ES)
            s.yaz(f"değişken {v}: T? = d.al(1)")
            s.yaz(f's += "{{{v} == {t()}}} "')
        elif k == 23:
            s.yaz(f"değişken {v} = fonksiyon(q: T) -> dizi<T>")
            s.yaz(f"    döndür [q, {r.choice(['x', 'q', 'kimlik(q)'])}]")
            s.yaz("son")
            s.yaz(f's += "{{{v}({t()})}} "')
        elif k == 24:
            s.yaz(f's += "{{d.dönüştür(fonksiyon(q: T) -> dizi<T> döndür [q] son)}} "')
        elif k == 25:
            s.gerek.add(KO)
            s.yaz(f"değişken {v}: Konuşan = {t()}")
            s.yaz(f"s += {v}.ses()")
        elif k == 26:
            s.gerek.add(ES)
            s.yaz(f's += "{{["k": {t()}] == ["k": {t()}]}} "')

    def metin(s, ad, kisit):
        k = f": {' ve '.join(kisit)}" if kisit else ""
        return "\n".join([f"fonksiyon {ad}<T{k}>(x: T, y: T, değiştir z: T, d: dizi<T>) -> metin", *("    " + a for a in s.satir), "    döndür s", "son\n"])


def en_az(g):
    """Gereken kısıtlardan başkasının verdiği düşülür."""
    return {x for x in g if not any(x in VERIR.get(y, ()) for y in g)}


def kos(*a, **k):
    try:
        p = subprocess.run(a, capture_output=True, text=True, timeout=60, **k)
        return p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired:
        return 124, "", "süre doldu"


def hatalar(m):
    return re.findall(r"^hata\[(\w+)\]: (.*)$", m, re.M)


def sina(tohum):
    r = random.Random(tohum)
    say = {"şablon": 0, "eksik": 0, "örnek": 0, "ret": 0}
    once, eksikler, taslak = [], [], []
    for i in range(r.randint(1, 3)):
        g = Govde(r, once)
        for _ in range(r.randint(1, 5)):
            g.deyim()
        gerek = en_az(g.gerek)
        yazili = set(gerek)
        for x in (ES, AN, SI, SA, AK, YE, KO):
            if r.random() < 0.06:
                yazili.add(x)
        cikan = {x for x in gerek if r.random() < 0.12}
        yazili -= cikan
        eksik = g.gerek - acik(yazili)
        once.append((f"f{i}", acik(yazili) if not eksik else acik(yazili) | g.gerek))
        eksikler.append(eksik)
        sira = sorted(yazili)
        r.shuffle(sira)
        taslak.append(g.metin(f"f{i}", sira))
        say["şablon"] += 1
    # Eksik kısıt çağıranlara da yayılır: çağıranın yazılı kısıtı kendi gereğinden hesaplandı, çağrılanınki değişmez.
    kaynak = BASLIK + "\n".join(taslak)
    with tempfile.TemporaryDirectory() as d:
        p = f"{d}/a.ent"
        Path(p).write_text(kaynak)
        c, o, e = kos(ENTOBI, "denetle", p)
        h = hatalar(o + e)
        if any(eksikler):
            say["eksik"] += 1
            if {k for k, _ in h} != {"T125"}:
                return say, "T125 bekleniyordu", kaynak, o + e
            c, o, e = kos(ENTOBI, "düzelt", p)
            if c or hatalar(o + e):
                return say, "düzeltilen program geçmiyor", Path(p).read_text(), o + e
            yeni = re.findall(r"^fonksiyon f\d<T(?:: ([^>]*))?>", Path(p).read_text(), re.M)
            for (ad, _), y, es, (_, tam) in zip(once, yeni, eksikler, once):
                if en_az(acik(set(y.split(" ve ")) if y else set())) != en_az(acik(tam)):
                    return say, f"{ad}: düzeltme {y!r}, beklenen {sorted(en_az(tam))}", Path(p).read_text(), o + e
            kaynak = Path(p).read_text()
        elif h:
            return say, "geçmesi gereken şablon reddedildi", kaynak, o + e
        # Örnekler: uyan tiplerin hepsi tek programda, uymayanlar ayrı ayrı.
        uyan, uymayan = [], []
        for ad, k in once:
            for t, (dd, var) in TIPLER.items():
                (uyan if k <= var else uymayan).append((ad, t, dd))
        n = 0
        cagri = []
        for ad, t, (a, b) in uyan:
            n += 1
            cagri.append(f"değişken a{n}: {t} = {a}\ndeğişken b{n}: {t} = {b}\ndeğişken c{n} = a{n}\ndeğişken d{n}: dizi<{t}> = [a{n}, b{n}, a{n}]")
            cagri.append(f'yaz("{ad} {n}", {ad}(a{n}, b{n}, değiştir c{n}, d{n}), c{n})')
        say["örnek"] += n
        Path(p).write_text(kaynak + "\n".join(cagri) + "\n")
        c, o, e = kos(ENTOBI, p)
        if hatalar(o + e) or c not in (0,) or "panik" in e:
            return say, "uyan tip çalışmadı", Path(p).read_text(), (o + e)[-3000:]
        c, o2, e2 = kos(ENTOBI, "derle", p, "-o", f"{d}/x")
        if c:
            return say, "yerel derlenmedi", Path(p).read_text(), o2 + e2
        c, o2, e2 = kos(f"{d}/x", env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
        if c or o2 != o:
            return say, f"yerel farklı (çıkış {c})", Path(p).read_text(), f"vm:\n{o}\nyerel:\n{o2}{e2}"
        for ad, t, (a, b) in r.sample(uymayan, min(3, len(uymayan))):
            say["ret"] += 1
            Path(p).write_text(f"{kaynak}değişken a: {t} = {a}\ndeğişken b: {t} = {b}\ndeğişken c = a\nyaz({ad}(a, b, değiştir c, [a, b]))\n")
            c, o, e = kos(ENTOBI, "denetle", p)
            if {k for k, _ in hatalar(o + e)} != {"T124"}:
                return say, "yalnız T124 bekleniyordu", Path(p).read_text(), o + e
    return say, None, None, None


def main():
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    toplam, fark = {}, 0
    with ThreadPoolExecutor(int(os.environ.get("IS", "2"))) as h:
        for i, (say, neden, kaynak, cikti) in enumerate(h.map(sina, range(tohum * 10**6, tohum * 10**6 + n))):
            for k, v in say.items():
                toplam[k] = toplam.get(k, 0) + v
            if neden:
                fark += 1
                if k := os.environ.get("SAKLA"):
                    os.makedirs(k, exist_ok=True)
                    Path(k, f"{i}.ent").write_text(kaynak)
                if fark <= 3:
                    print(f"FARK {i}: {neden}\n{cikti[:1800]}\n--- kaynak (başlıksız)\n{kaynak[kaynak.index('fonksiyon f0'):][:1800]}")
    print(f"tohum {tohum}: {n} program, {toplam}, fark {fark}")
    sys.exit(fark > 0)


if __name__ == "__main__":
    main()
