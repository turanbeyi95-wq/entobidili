#!/usr/bin/env python3
"""Başka modülün durumu, tip belliyken yalın (öneri 046): uzun yazılmış program = kısaltılmışı, bayt bayt aynı bayt koduyla.

  python3 sinav/deney/durum_bulanik.py <adet> <tohum>    # rastgele modüller; aynı durum adı birkaç çeşitte
  python3 sinav/deney/durum_bulanik.py --depo            # depodaki her uzun yazım tek tek kısaltılır (EK=<dosya ya da klasör>:…: yalnız onlar)

Her konumun beklenen tipi var mı, burada elle yazılı (`KONUM`); derleyiciye sorulmaz. İki yönlü denetlenir:
  tip belli    → yalın yazım derlenir, bayt kodu uzun yazımınkiyle aynı (bu dosyada aynı adlı başka durum olsa da)
  tip belli değil → reddedilir (A001) ve `entobi düzelt` uzun yazımı aynen geri getirir; ad birkaç çeşitte varsa seçmez, hepsini önerir
  aynı adlı durum bu dosyada ya da girişte, tip belli değil → yalın ad odur (`Kendi.Boş`)
  aynı adlı fonksiyon ya da yapı bu dosyada → yalın ad onu gösterir, çeşit beklenen yerde hatadır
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

E = os.path.abspath(os.environ.get("ENTOBI", "target/release/entobi"))
IS = int(os.environ.get("IS", "4"))
ADLAR = ["Boş", "Tamam", "Bekle", "Gönder", "Yolda", "Geçersiz", "Kapalı", "Şarj", "İptal"]
GIRIS = {"Boş", "Tamam", "Geçersiz"}  # giriş modülünün durumlarıyla aynı adlılar
# konum → (tip belli mi, satırlar); {D}: durum, {T}: tip, {t}: tipin küçük harfli eki, {n}: sayaç, {M}: modül
KONUM = {
    "tipli değişken": (1, ["değişken a{n}: {T} = {D}", "yaz(a{n})"]),
    "argüman": (1, ["yaz({M}.kod{t}({D}))"]),
    "adlı argüman": (1, ["yaz({M}.kod{t}(e: {D}))"]),
    "alan": (1, ["yaz({M}.Kutu{t}(içi: {D}).içi)"]),
    "alana atama": (1, ["değişken k{n} = {M}.Kutu{t}({U})", "k{n}.içi = {D}", "yaz(k{n}.içi)"]),
    "atama": (1, ["değişken a{n} = {U}", "a{n} = {D}", "yaz(a{n})"]),
    "dizi": (1, ["değişken d{n}: dizi<{T}> = [{D}, {U}]", "yaz(d{n})"]),
    "tipsiz dizinin ikinci öğesi": (0, ["yaz([{U}, {D}])"]),
    "ekle": (1, ["değişken d{n}: dizi<{T}> = []", "d{n}.ekle({D})", "yaz(d{n})"]),
    "harita": (1, ['değişken h{n}: harita<metin, {T}> = ["a": {D}]', "yaz(h{n})"]),
    "haritaya yazma": (1, ["değişken h{n}: harita<metin, {T}> = [:]", 'h{n}["b"] = {D}', "yaz(h{n})"]),
    "eşit": (1, ["yaz({M}.ver{t}() == {D})"]),
    "eşit değil": (1, ["yaz({M}.ver{t}() != {D})"]),
    "belki yok": (1, ["değişken b{n}: {T}? = {D}", "yaz(b{n})"]),
    "belki yok ile eşit": (1, ["değişken b{n}: {T}? = {U}", "yaz(b{n} == {D})"]),
    "yoksa değeri": (1, ["değişken b{n}: {T}? = yok", "yaz(b{n} ?? {D})"]),
    "koşullu ifade": (1, ["değişken a{n}: {T} = eğer {M}.ver{t}() == {U} ise {D} yoksa {U} son", "yaz(a{n})"]),
    "döndür": (1, ["fonksiyon f{n}() -> {T}", "    döndür {D}", "son", "yaz(f{n}())"]),
    "belki yok döndür": (1, ["fonksiyon f{n}() -> {T}?", "    döndür {D}", "son", "yaz(f{n}())"]),
    "varsayılan parametre": (1, ["fonksiyon f{n}(e: {T} = {D}) -> tam", "    döndür {M}.kod{t}(e)", "son", "yaz(f{n}())"]),
    "yakala": (1, ['yaz({M}.bozuk{t}() yakala _ => {D})']),
    "geri çağrı": (1, ["yaz({M}.çağır{t}(() => {D}))"]),
    "tipsiz değişken": (0, ["değişken a{n} = {D}", "yaz(a{n})"]),
    "yaz": (0, ["yaz({D})"]),
    "metin içi": (0, ['yaz("<{{D}}>")']),
    "eşitin solu": (0, ["yaz({D} == {M}.ver{t}())"]),
    "genel fonksiyon": (0, ["yaz(kimlik({D}))"]),
    "tipsiz dizi": (0, ["yaz([{D}])"]),
}


class Cesit:
    def __init__(self, r, ad, modul, adlar):
        self.ad, self.modul = ad, modul
        self.durumlar = [(a, [f"a{i}" for i in range(r.choice((0, 0, 1, 2)))]) for a in adlar]

    def tanim(self, acik):
        o = [f"{acik}çeşit {self.ad}"]
        return o + [f"    {a}" + (f"({', '.join(x + ': tam' for x in f)})" if f else "") for a, f in self.durumlar] + ["son", ""]


def deger(r, d):
    return d[0] + (f"({', '.join(str(r.randrange(9)) for _ in d[1])})" if d[1] else "")


def modul(r, ad, cesitler):
    o = []
    for c in cesitler:
        t, u = c.ad, deger(r, r.choice(c.durumlar))
        o += c.tanim("açık ")
        o += [f"açık yapı Kutu{t}", f"    açık içi: {t}", "son", ""]
        o += [f"açık fonksiyon ver{t}() -> {t}", f"    döndür {t}.{u}", "son", ""]
        o += [f"açık fonksiyon bozuk{t}() -> {t} fırlatır Hata", '    fırlat "bozuk"', "son", ""]
        o += [f"açık fonksiyon çağır{t}(f: fonksiyon() -> {t}) -> {t}", "    döndür f()", "son", ""]
        o += [f"açık fonksiyon kod{t}(e: {t}) -> tam", "    eşle e"]
        for i, (a, f) in enumerate(c.durumlar):
            o.append(f"        {a}{'(' + ', '.join(f) + ')' if f else ''} => döndür {' + '.join([str(i * 100)] + f)}")
        o += ["    son", "son", ""]
    return "\n".join(o)


def kalip(r, c, uzun, n):
    """`eşle` deyimi: kolların her biri; `uzun` önek ya da boş."""
    o, ds = [f"eşle {c.modul}.ver{c.ad}()"], list(c.durumlar)
    r.shuffle(ds)
    if len(ds) > 1 and r.random() < 0.4:
        k = r.randrange(1, len(ds))
        ds, kalan = ds[:k], ds[k:]
        if r.random() < 0.5:
            adlar = ", ".join(uzun + a + (f"({', '.join('_' for _ in f)})" if f else "") for a, f in kalan)
            son = [f"    {adlar} => yaz({n})"]
        else:
            son = [f"    yoksa => yaz({n})"]
    else:
        son = []
    for a, f in ds:
        ad = [f"v{i}_{n}" for i in range(len(f))]
        o.append(f"    {uzun}{a}{'(' + ', '.join(ad) + ')' if f else ''} => yaz({', '.join([str(n)] + ad)})")
    return o + son + ["son"]


def uret(tohum):
    """(dosyalar, uzun program, kısa program, [(tek satırı kısaltılmış program, beklenen, konum)])"""
    r = random.Random(tohum)
    mods, cesitler = {}, []
    for m in range(r.choice((1, 2))):
        cs = [Cesit(r, f"{x}{m}", f"mod{m}", r.sample(ADLAR, r.randrange(1, 5))) for x in "AB"[: r.choice((1, 2))]]
        mods[f"mod{m}"] = modul(r, f"mod{m}", cs)
        cesitler += cs
    bas = [f'kullan "{m}"' for m in mods]
    bas += ["fonksiyon kimlik<T>(x: T) -> T", "    döndür x", "son"]
    kendi = Cesit(r, "Kendi", "", r.sample(ADLAR, r.randrange(1, 4))) if r.random() < 0.6 else None
    kendi_adlar = {a for a, _ in kendi.durumlar} if kendi else set()
    if kendi:
        bas += kendi.tanim("")[:-1]
    golge = {}
    if r.random() < 0.3:
        a = r.choice([x for x in ADLAR if x not in kendi_adlar and x not in GIRIS])
        golge[a] = r.choice(("fonksiyon", "yapı"))
        bas += [f"fonksiyon {a}() -> tam", "    döndür 7", "son"] if golge[a] == "fonksiyon" else [f"yapı {a}", "    x: tam = 1", "son"]
    parca, sayim = [], collections.Counter()  # (uzun satırlar, kısa satırlar | None, beklenen ret kısaltması | None)
    for n in range(r.randrange(4, 10)):
        c = r.choice(cesitler)
        onek = f"{c.modul}.{c.ad}."
        if r.random() < 0.3:
            s = r.getrandbits(32)
            parca.append((kalip(random.Random(s), c, onek, n), kalip(random.Random(s), c, "", n), None, "kalıp"))
            continue
        ad = r.choice(list(KONUM))
        belli, satirlar = KONUM[ad]
        d = r.choice(c.durumlar)
        D, U = deger(r, d), onek + deger(r, r.choice(c.durumlar))
        yer = {"{T}": f"{c.modul}.{c.ad}", "{M}": c.modul, "{t}": c.ad, "{n}": str(n), "{U}": U}

        def yaz(durum):
            o = []
            for s in satirlar:
                s = s.replace("{{D}}", "{" + durum + "}").replace("{D}", durum)
                for k, v in yer.items():
                    s = s.replace(k, v)
                o.append(s)
            return o

        uzun, yalin = yaz(onek + D), yaz(D)
        if belli and d[0] not in golge:
            parca.append((uzun, yalin, None, ad))
        elif d[0] in golge:
            parca.append((uzun, None, (yalin, "ret") if belli else None, ad))
        elif d[0] in kendi_adlar or d[0] in GIRIS:
            # Yalın ad bu dosyanın, yoksa girişin durumudur.
            if d[0] in kendi_adlar:
                oz = ("Kendi.", deger(r, next(x for x in kendi.durumlar if x[0] == d[0])))
            else:
                oz = ("SayıHatası.", "Boş") if d[0] == "Boş" else None
            if oz and ad not in ("eşitin solu", "tipsiz dizinin ikinci öğesi"):
                parca.append((yaz(oz[0] + oz[1]), yaz(oz[1]), None, ad + ", kendi" if d[0] in kendi_adlar else ad + ", giriş"))
            else:
                parca.append((uzun, None, None, ad))
        else:
            hepsi = sorted(f"{x.modul}.{x.ad}.{d[0]}" for x in cesitler if d[0] in [a for a, _ in x.durumlar])
            parca.append((uzun, None, (yalin, "düzelt" if len(hepsi) == 1 else hepsi), ad))
    birlestir = lambda p: "\n".join(bas + [s for x in p for s in x]) + "\n"
    uzun = birlestir([p[0] for p in parca])
    kisa = birlestir([p[1] or p[0] for p in parca])
    tek = [
        (birlestir([(q[2][0] if q is p else q[0]) for q in parca]), p[2][1], p[3]) for p in parca if p[2]
    ]
    for p in parca:
        sayim[p[3] + (" (yalın)" if p[1] else " (ret)" if p[2] else " (atlandı)")] += 1
    return mods, uzun, kisa, tek, sayim


def kos(*a, cwd=None):
    r = subprocess.run([E, *a], capture_output=True, text=True, timeout=60, cwd=cwd)
    return r.returncode, r.stdout, r.stderr


def sina(tohum):
    mods, uzun, kisa, tek, sayim = uret(tohum)
    sorun = []
    with tempfile.TemporaryDirectory() as d:
        for m, k in mods.items():
            open(f"{d}/{m}.ent", "w", encoding="utf-8").write(k)

        def dene(kod, *komut):
            open(f"{d}/ana.ent", "w", encoding="utf-8").write(kod)
            return kos(*komut, "ana.ent", cwd=d)

        c, taban, h = dene(uzun, "sök")
        if c:
            return [f"tohum {tohum}: uzun yazılmış program derlenmedi\n{h[:900]}\n{uzun}"], sayim
        c2, cikti, h = kos("ana.ent", cwd=d)
        if c2 not in (0,):
            return [f"tohum {tohum}: uzun yazılmış program durdu\n{h[:900]}\n{uzun}"], sayim
        c, yeni, h = dene(kisa, "sök")
        if c or yeni != taban:
            sorun.append(f"tohum {tohum}: yalın yazım {'derlenmedi' if c else 'başka bayt kodu verdi'}\n{h[:900]}\n{kisa}")
        for kod, beklenen, konum in tek:
            c, _, h = dene(kod, "sök")
            if c == 0:
                sorun.append(f"tohum {tohum}: {konum}: yalın yazım kabul edildi, reddedilmeliydi\n{kod}")
            elif beklenen == "düzelt":
                dene(kod, "düzelt")
                geri = open(f"{d}/ana.ent", encoding="utf-8").read()
                if "A001" not in h or geri != uzun:
                    sorun.append(f"tohum {tohum}: {konum}: 'düzelt' uzun yazımı geri getirmedi\n{h[:700]}\n{geri}")
            elif beklenen != "ret":
                dene(kod, "düzelt")
                geri = open(f"{d}/ana.ent", encoding="utf-8").read()
                if "A001" not in h or not all(b in h for b in beklenen) or geri != kod:
                    sorun.append(f"tohum {tohum}: {konum}: birden çok aday: hepsi önerilmeli, dosya değişmemeli\n{h[:700]}\n{geri}")
    return sorun, sayim


UZUN = re.compile(r"(?<![\w.])([a-zçğıöşü]\w*)\.([A-ZÇĞİÖŞÜ]\w*)\.(?=[A-ZÇĞİÖŞÜ])")


def depo():
    dosyalar = sorted(set(glob.glob("ornekler/**/*.ent", recursive=True) + glob.glob("testler/*.ent") + glob.glob("standart/**/*.ent", recursive=True)))
    ek = os.environ.get("EK")
    if ek:
        dosyalar = [f for k in ek.split(":") for f in sorted(glob.glob(f"{k}/**/*.ent", recursive=True) if os.path.isdir(k) else [k])]
    isler = []
    for f in dosyalar:
        kod = open(f, encoding="utf-8").read()
        isler += [(f, kod, m) for m in UZUN.finditer(kod) if "//" not in kod[kod.rfind("\n", 0, m.start()) + 1 : m.start()]]
    say, taban = collections.Counter(), {}

    def tek(i):
        f, kod, m = i
        yol = os.path.join(os.path.dirname(f), f".durum_{os.getpid()}_{m.start()}_{os.path.basename(f)}")
        try:
            open(yol, "w", encoding="utf-8").write(kod)
            c0, t, _ = kos("sök", yol)
            if c0:
                return "derlenmeyen dosya (atlandı)", None
            open(yol, "w", encoding="utf-8").write(kod[: m.start()] + kod[m.end() :])
            c, y, h = kos("sök", yol)
            if c == 0:
                return ("yalın yazıldı", None) if y == t else ("BAŞKA KOD", f"{f}: {m.group()}")
            kos("düzelt", yol)
            geri = open(yol, encoding="utf-8").read()
            satir = kod.count("\n", 0, m.start()) + 1
            derlendi = kos("sök", yol)[0] == 0
            return ("uzun istedi, düzelt " + ("geri getirdi" if geri == kod else "başka yerleri de uzattı" if derlendi else "ÇÖZEMEDİ")), f"{f}:{satir} {re.search(r'hata.*', h).group()}"
        finally:
            if os.path.exists(yol):
                os.remove(yol)

    with ThreadPoolExecutor(IS) as p:
        for sonuc, not_ in p.map(tek, isler):
            say[sonuc] += 1
            if not_:
                print(f"  {sonuc}: {not_}")
    print(dict(say))
    return say["BAŞKA KOD"]


def main():
    if "--depo" in sys.argv:
        sys.exit(1 if depo() else 0)
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    sorunlar, say = [], collections.Counter()
    with ThreadPoolExecutor(IS) as p:
        for s, c in p.map(sina, range(tohum * 1_000_000, tohum * 1_000_000 + n)):
            sorunlar += s
            say += c
    for s in sorunlar[:3]:
        print(s, "\n")
    for k, v in sorted(say.items()):
        print(f"  {k}: {v}")
    print(f"{n} program, fark: {len(sorunlar)}")
    sys.exit(1 if sorunlar else 0)


main()
