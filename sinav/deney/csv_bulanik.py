#!/usr/bin/env python3
"""`standart/csv` (öneri 012) ↔ Python `csv`: rastgele tablolar ve metinler; sanal makine = yerel = Python.

  python3 sinav/deney/csv_bulanik.py 20000 <tohum>
  python3 sinav/deney/csv_bulanik.py --tipli 60 <tohum>     # `csv.oku<T>`, `csv.ayıkla<T>`, `csv.yaz`: 60 program, her birinde 5 tip ve 200 metin

- metni(t) = csv.writer; çözümle(metni(t)) = t.
- Rastgele metin: dilbilgisine (RFC 4180, aşağıdaki düzenli ifade) uyuyorsa sonuç csv.reader ile aynı, uymuyorsa CsvHatası.
- kayıtlar(): başlık + satırlar; alan sayısı tutmayan satırın numarası doğru.
"""

import csv
import io
import os
import random
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import tarih_modeli

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))

# Satır sonları girdide yer tutucuyla taşınır.
SURUCU = r'''kullan standart/csv
fonksiyon aç(m: metin) -> metin
    döndür m.değiştir("␤", "\n").değiştir("␍", "\r")
son
fonksiyon kapa(m: metin) -> metin
    döndür m.değiştir("\n", "␤").değiştir("\r", "␍")
son
fonksiyon tablo(t: dizi<dizi<metin>>) -> metin
    döndür t.dönüştür(fonksiyon(s: dizi<metin>) -> metin
        döndür "[" + s.birleştir("¦") + "]"
    son).birleştir("")
son
döngü
    değişken tür = oku()
    eğer tür == yok ise
        dur
    son
    değişken a = oku() ?? ""
    değişken m = aç(oku() ?? "")
    eşle tür
        "oku" =>
            eşle csv.çözümle(m, ayraç: a)
                Hatalı(h) => yaz("HATA {h.satır}")
                Tamam(t) => yaz(kapa(tablo(t)))
            son
        "yaz" =>
            değişken t: dizi<dizi<metin>> = []
            eğer m != "" ise
                her s m.böl("§") içinde
                    t.ekle(s.böl("¦"))
                son
            son
            değişken y = csv.metni(t, ayraç: a)
            değişken geri = csv.çözümle(y, ayraç: a) yakala h => panik(h.mesaj())
            yaz(kapa(y), geri == t)
        yoksa =>
            eşle csv.kayıtlar(m, ayraç: a)
                Hatalı(h) => yaz("HATA {h.satır}")
                Tamam(t) => yaz(kapa(t.dönüştür(fonksiyon(k: harita<metin, metin>) -> metin
                    döndür "[" + k.anahtarlar().birleştir("¦") + "=" + k.değerler().birleştir("¦") + "]"
                son).birleştir("")))
            son
    son
son
'''


def satir_no(m, i):
    return 1 + len(re.findall(r"\r\n|\r|\n", m[:i]))


def okunan(m, a):
    """(satırlar, satırların başladığı yer) ya da None."""
    m = m.removeprefix("\ufeff")
    e = re.escape(a)
    alan = rf'(?:"(?:[^"]|"")*"|(?:(?!{e})[^"\r\n])*)'
    kayit = re.compile(rf"({alan}(?:{e}{alan})*)(\r\n|\r|\n|\Z)")
    i, yer = 0, []
    while i < len(m):
        k = kayit.match(m, i)
        if not k:
            return None
        if k[1]:
            yer.append(satir_no(m, i))
        i = k.end()
    return [s for s in csv.reader(io.StringIO(m, newline=""), delimiter=a, strict=True) if s], yer


# ---- satırları kendi tipine çevirme (öneri 022): tip = [(ad, dış ad, tip, "?" mi, varsayılan)…]
TAMLAR = {"tam": (-(2**63), 2**63 - 1), "bayt": (0, 255), "tam16": (-(2**15), 2**15 - 1), "doğal32": (0, 2**32 - 1), "doğal64": (0, 2**64 - 1)}
DURUM = {"Az": "Az", "Çok": "a;b", "Hiç": "hiç yok"}
TARIH = "zaman.Tarih"
D = r"\d+(?:_\d+)*"
TAM = re.compile(rf"[+-]?{D}\Z", re.A)
OND = re.compile(rf"[+-]?(?:{D}(?:[.,](?:{D})?)?|[.,]{D})(?:[eE][+-]?{D})?\Z", re.A)


class Hata(Exception):
    pass


def hucre(t, h):
    ne = lambda b: Hata(f"{b} bekleniyordu, " + (f"'{h}'" if h else "boş hücre") + " bulundu")
    if t == "metin":
        return h
    if t == "mantık":
        if h not in ("doğru", "yanlış"):
            raise ne("doğru ya da yanlış")
        return h == "doğru"
    if t == "Miktar":
        if h not in DURUM.values():
            raise Hata(f"'{h}' diye bir durum yok; olabilecekler: {', '.join(DURUM.values())}")
        return h
    if t == TARIH:
        x, ileti = tarih_modeli.oku(h)
        if ileti:
            raise Hata(ileti)
        return x
    s = h.strip()
    if t == "ondalık":
        x = float(s.replace("_", "").replace(",", ".")) if OND.match(s) else float("inf")
        if x in (float("inf"), float("-inf")):
            raise ne("sayı")
        return x
    alt, ust = TAMLAR[t]
    # `tam`a sığmayan sayı yalnız rakamlarla yazılır.
    if not TAM.match(s) or not alt <= int(s) <= ust or int(s) >= 2**63 and not s.isdigit():
        raise ne("tam sayı" if t == "tam" else f"{alt} ile {ust} arasında tam sayı")
    return int(s)


def yazi(t, x, kesir="."):
    if x is None:
        return ""
    if t == "mantık":
        return "doğru" if x else "yanlış"
    if t == TARIH:
        return tarih_modeli.iso(x, " ")
    return repr(x).replace(".", kesir) if t == "ondalık" else str(x)


def deger(r, t):
    if t == "metin":
        return "".join(r.choice('ab ğ";,\n\r') for _ in range(r.choice([0, 1, 1, 3])))
    if t == "mantık":
        return r.random() < 0.5
    if t == "Miktar":
        return r.choice(list(DURUM.values()))
    if t == TARIH:
        return tarih_modeli.rastgele(r, 0.25)
    if t == "ondalık":
        return r.choice([0.0, -0.0, 12.5, 1e300, 5e-324, 1e16, r.uniform(-1e4, 1e4)])
    alt, ust = TAMLAR[t]
    return r.choice([alt, ust, 0, 1, r.randint(alt, ust)])


def sabit(t, x):
    if x is None:
        return "yok"
    if t == "metin":
        return '"' + x.replace('"', '\\"').replace("\n", "\\n").replace("\r", "\\r") + '"'
    if t == TARIH:
        return tarih_modeli.sabit(x)
    if t == "Miktar":
        return "Miktar." + next(k for k, v in DURUM.items() if v == x)
    return "(-9223372036854775807 - 1)" if x == -(2**63) and t == "tam" else yazi(t, x)


def satirlar_oku(alanlar, m, a, bozuk=None):
    """Satırlar (değer demetleri) ya da (satır numarası, ileti). `bozuk` liste ise (`csv.ayıkla`) çevrilemeyen satırlar ona gider: (satır numarası, ileti, hücreler)."""
    o = okunan(m, a)
    if o is None:
        return None
    t, yer = o
    if not t:
        return []
    for i, ad in enumerate(t[0]):
        if ad in t[0][:i]:
            return yer[0], f"'{ad}' başlığı iki kez geçiyor"
    boy = lambda x: f"{len(t[0])} alan bekleniyordu, {len(x)} alan var"
    for x, y in zip(t, yer):
        if len(x) != len(t[0]) and bozuk is None:
            return y, boy(x)
    s = []
    for x, y in zip(t[1:], yer[1:]):
        if len(x) != len(t[0]):
            bozuk.append((y, boy(x), x))
            continue
        v, kusur = {}, None
        for bas, h in zip(t[0], x):
            z = next((z for z in alanlar if z[1] == bas), None)
            if z is None:
                continue
            try:
                v[bas] = None if z[3] and h == "" else hucre(z[2], h)
            except Hata as e:
                kusur = f"{bas}: {e}"
                break
        if kusur:
            if bozuk is None:
                return y, kusur
            bozuk.append((y, kusur, x))
            continue
        for _, dis, tip, belki, var in alanlar:
            if dis not in v:
                if var is None and not belki:
                    return y if bozuk is None else yer[0], f"{dis}: bu alan verilmemiş"
                v[dis] = var[0] if var is not None else None
        s.append(tuple(v[z[1]] for z in alanlar))
    return s


def satirlar_yaz(alanlar, s, a, kesir):
    o = io.StringIO(newline="")
    if s:
        satirlar = [[yazi(z[2], x, kesir) for z, x in zip(alanlar, y)] for y in s]
        for i, z in enumerate(alanlar):
            if z[2] == TARIH and not any(y[i] and any(y[i][3:]) for y in s):
                for y in satirlar:
                    y[i] = y[i].partition(" ")[0]
        csv.writer(o, delimiter=a).writerows([[z[1] for z in alanlar]] + satirlar)
    return o.getvalue()


def tipli(n, tohum):
    fark, say, ayiklanan = 0, [0, 0], 0
    duz = lambda m: m.replace("\n", "␤").replace("\r", "␍")
    for no in range(n):
        r = random.Random(f"{tohum}-{no}")
        kod = "kullan standart/csv\nkullan standart/zaman\nçeşit Miktar uygula Kaydedilebilir\n" + "".join(f'    {k} olarak "{v}"\n' for k, v in DURUM.items()) + "son\n"
        tipler = []
        for k in range(5):
            alanlar = []
            dis = r.sample(["first name", "a,b", 'x"y', "Ürün"], 4)
            for ad in r.sample(["ad", "x", "not", "ölçü", "s1", "h"], r.randint(1, 5)):
                t = r.choice([*TAMLAR, "metin", "ondalık", "ondalık", "mantık", "Miktar", TARIH, TARIH])
                belki = r.random() < 0.3
                var = (None if belki and r.random() < 0.3 else deger(r, t),) if r.random() < 0.3 else None
                alanlar.append((ad, dis.pop() if dis and r.random() < 0.3 else ad, t, belki, var))
            tipler.append(alanlar)
            kod += f"yapı T{k} uygula Kaydedilebilir\n"
            for ad, ds, t, belki, var in alanlar:
                kod += f"    {ad}: {t}{'?' if belki else ''}{'' if ds == ad else ' olarak ' + sabit('metin', ds)}{'' if var is None else ' = ' + sabit(t, var[0])}\n"
            kod += f"""son
fonksiyon sına{k}(m: metin, a: metin, kesir: metin)
    eşle csv.ayıkla<T{k}>(m, ayraç: a)
        Hatalı(h) => yaz("AH", h.satır, kapa(h.açıklama))
        Tamam(t) =>
            değişken s = "A " + t.başlık.birleştir("¦") + "§" + csv.yaz(t.satırlar, ayraç: a, kesirAyracı: kesir)
            her b t.bozuklar içinde
                s += "§{{b.satır}} {{b.açıklama}}§" + b.hücreler.birleştir("¦")
            son
            yaz(kapa(s))
    son
    eşle csv.oku<T{k}>(m, ayraç: a)
        Hatalı(h) => yaz("H", h.satır, kapa(h.açıklama))
        Tamam(s) =>
            yaz(kapa(csv.yaz(s, ayraç: a, kesirAyracı: kesir)))
            sabit s2 = csv.oku<T{k}>(csv.yaz(s, ayraç: a, kesirAyracı: kesir), ayraç: a) yakala h => panik(h.mesaj())
            yaz(s2 == s)
    son
son
"""
        kod += SURUCU[SURUCU.index("fonksiyon aç") : SURUCU.index("fonksiyon tablo")]
        kod += 'döngü\n    sabit k = oku()\n    eğer k == yok ise\n        dur\n    son\n    sabit a = oku() ?? ""\n    sabit kesir = oku() ?? ""\n    sabit m = aç(oku() ?? "")\n    eşle k\n'
        kod += "".join(f'        "{k}" => sına{k}(m, a, kesir)\n' for k in range(5)) + "        yoksa => panik(k)\n    son\nson\n"
        girdi, bek = "", []
        while len(bek) < 200:
            k, a, kesir = r.randrange(5), r.choice(",,;|"), r.choice(".,")
            al = tipler[k]
            s = [tuple(None if z[3] and r.random() < 0.3 else deger(r, z[2]) for z in al) for _ in range(r.randint(0, 3))]
            hucre_yaz = lambda t, x: tarih_modeli.yazim(r, x) if t == TARIH and x is not None else yazi(t, x, r.choice(".,"))
            t = [[z[1] for z in al]] + [[hucre_yaz(z[2], x) for z, x in zip(al, y)] for y in s]
            z = r.random()
            if z < 0.6:
                # Sütunlar karışır, eksilir, çoğalır; hücreler bozulur.
                sira = r.sample(range(len(al)), len(al) - (r.random() < 0.2))
                t = [[y[i] for i in sira] for y in t]
                if r.random() < 0.3:
                    j = r.randint(0, len(sira))
                    for i, y in enumerate(t):
                        y.insert(j, r.choice(["fazla", "ad"]) if i == 0 else r.choice(["", "1", "z"]))
                for y in t[1:]:
                    if y and r.random() < 0.3:
                        y[r.randrange(len(y))] = r.choice(["", " 7 ", "+7", "1_0", "x", "256", "-1", "1,5", "1.5", ".", "1e400", "18446744073709551616", "18446744073709551615", " 9223372036854775808", "+9223372036854775808", "1_0000000000000000000", "Az", "DOĞRU"])
                if len(t) > 1 and r.random() < 0.05:
                    t[r.randrange(len(t))].append("9")
            o = io.StringIO(newline="")
            csv.writer(o, delimiter=a, lineterminator=r.choice(["\n", "\r\n", "\n\n"])).writerows(t)
            m = o.getvalue()
            if z > 0.95:
                j = r.randrange(len(m) + 1)
                m = m[:j] + r.choice(['"', a, "\n"]) + m[j:]
            x = satirlar_oku(al, m, a)
            bozuk = []
            iyi = satirlar_oku(al, m, a, bozuk)
            if isinstance(iyi, list):
                o = okunan(m, a)[0]
                ayik = "A " + "¦".join(o[0] if o else []) + "§" + satirlar_yaz(al, iyi, a, kesir) + "".join(f"§{y} {ileti}§" + "¦".join(h) for y, ileti, h in bozuk)
                ayiklanan += len(bozuk)
            else:
                ayik = iyi and f"AH {iyi[0]} {iyi[1]}"
            if isinstance(x, list):
                b = [duz(satirlar_yaz(al, x, a, kesir)), None]
                # Boş metin `metin?` alanda `yok` döner: gidiş dönüş ancak böyle bir hücre yoksa aynıdır.
                yazilan = satirlar_oku(al, satirlar_yaz(al, x, a, kesir), a)
                b[1] = "doğru" if yazilan == x else "yanlış"
            else:
                b = [None if x is None else f"H {x[0]} {duz(x[1])}"]
            b.insert(0, ayik and duz(ayik))
            say[isinstance(x, list)] += 1
            girdi += f"{k}\n{a}\n{kesir}\n{duz(m)}\n"
            bek.append((k, m, b))
        with tempfile.TemporaryDirectory() as dd:
            (Path(dd) / "s.ent").write_text(kod)
            c = subprocess.run([ENTOBI, "derle", "s.ent", "-o", "s"], cwd=dd, capture_output=True, text=True)
            if c.returncode:
                fark += 1
                if fark <= 4:
                    print(f"✗ {no}: derlenmedi\n{c.stderr[:800]}")
                continue
            for ad, komut in (("sanal makine", [ENTOBI, "s.ent"]), ("yerel", ["./s"])):
                c = subprocess.run(komut, cwd=dd, input=girdi, capture_output=True, text=True)
                y = iter(c.stdout.split("\n")[:-1])
                for k, m, b in bek:
                    g = [next(y, "(bitti)"), next(y, "(bitti)")]
                    if not g[1].startswith("H "):
                        g.append(next(y, "(bitti)"))
                    if g != b and not (b == [None, None] and g[0].startswith("AH ") and g[1].startswith("H ")):
                        fark += 1
                        if fark <= 4:
                            print(f"✗ {no} {ad} {tipler[k]}\n  metin: {m!r}\n  entobi: {g}\n  model:  {b}\n{c.stderr[-300:]}")
                        break
    print(f"tohum {tohum}: {n} program, {say[1]} okunan ve {say[0]} reddedilen metin, {ayiklanan} ayıklanan satır, {fark} fark")
    return fark > 0


def main():
    if sys.argv[1] == "--tipli":
        return tipli(int(sys.argv[2]), int(sys.argv[3]))
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    r = random.Random(tohum)
    duz = lambda m: m.replace("\n", "␤").replace("\r", "␍")
    tablo = lambda t: duz("".join("[" + "¦".join(s) + "]" for s in t))
    vakalar, gecerli = [], 0
    while len(vakalar) < n:
        a = r.choice([",", ",", ";", "\t", "|", "é"])
        harf = lambda k: "".join(r.choice(f'ab ğç"\n\r{a}{a}') for _ in range(r.choice(k)))
        z = r.random()
        if z < 0.3:
            t = [[harf([0, 1, 2, 5]) for _ in range(r.randint(1, 4))] for _ in range(r.randint(0, 4))]
            if t == [[""]]:
                continue
            o = io.StringIO(newline="")
            csv.writer(o, delimiter=a).writerows(t)
            # Python tırnaksız \r'yi de tırnaklar; tek boş alanlı satır "" yazılır: kural aynı.
            vakalar.append(("yaz", a, "§".join("¦".join(s) for s in t), duz(o.getvalue()) + " doğru"))
            continue
        if z < 0.65:
            m = "".join(r.choice(['"', '"', '""', a, a, "\n", "\r\n", "\r", "a", "b", "ğ", "ç", " "]) for _ in range(r.randint(0, 12)))
        else:
            tirnak = lambda x: '"' + x.replace('"', '""') + '"' if r.random() < 0.4 or set(x) & {'"', "\n", "\r", a} else x
            en = r.randint(1, 3)
            m = "".join(a.join(tirnak(harf([0, 1, 1, 3])) for _ in range(en if r.random() < 0.9 else r.randint(1, 4))) + r.choice(["\n", "\n", "\r\n", "\r", "\n\n"]) for _ in range(r.randint(0, 4)))
            m = m[: len(m) - r.choice([0, 0, 1])]
        if r.random() < 0.1:
            m = "\ufeff" + m
        o = okunan(m, a)
        gecerli += o is not None
        if z < 0.8:
            vakalar.append(("oku", a, m, "HATA" if o is None else tablo(o[0])))
            continue
        if o is None or not o[0]:
            b = "HATA" if o is None else ""
        else:
            bas, s = o[0][0], ""
            yanlis = [y for x, y in zip(o[0], o[1]) if len(x) != len(bas)]
            if len(set(bas)) != len(bas):
                b = f"HATA {o[1][0]}"
            elif yanlis:
                b = f"HATA {yanlis[0]}"
            else:
                b = duz("".join("[" + "¦".join(bas) + "=" + "¦".join(x) + "]" for x in o[0][1:]))
        vakalar.append(("kayıt", a, m, b))
    girdi = "".join(f"{t}\n{a}\n{duz(m)}\n" for t, a, m, _ in vakalar)
    fark = 0
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "s.ent").write_text(SURUCU)
        subprocess.run([ENTOBI, "derle", "s.ent", "-o", "s"], cwd=d, check=True, capture_output=True)
        for ad, k in (("sanal makine", [ENTOBI, "s.ent"]), ("yerel", ["./s"])):
            t = time.time()
            o = subprocess.run(k, cwd=d, input=girdi, capture_output=True, text=True)
            c = o.stdout.split("\n")[:-1]
            if o.returncode or len(c) != n:
                print(f"{ad}: çıkış {o.returncode}, {len(c)}/{n} satır; duran: {vakalar[min(len(c), n - 1)]}\n{o.stderr[-500:]}")
                fark += 1
            for x, v in zip(c, vakalar):
                if v[3] == "HATA":
                    ayni = x.startswith("HATA ") and 1 <= int(x[5:]) <= satir_no(v[2], len(v[2]))
                else:
                    ayni = x == v[3]
                if not ayni:
                    fark += 1
                    if fark <= 4:
                        print(f"✗ {ad} {v[0]} {v[1]!r}\n  metin: {v[2]!r}\n  entobi: {x!r}\n  model:  {v[3]!r}")
            print(f"{ad}: {time.time() - t:.1f} sn")
    print(f"tohum {tohum}: {n} vaka ({gecerli} geçerli metin), {fark} fark")
    return fark > 0


if __name__ == "__main__":
    sys.exit(main())
