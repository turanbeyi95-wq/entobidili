"""`windows_sina.py --program`ın modeli: `standart/program` gerçek Windows'ta (öneri 047).

Rastgele işler ve beklenen yanıtları. Çalıştırılan program ve koşuları süren yardımcı `windows_program_sina.rs`tedir. Bakılanlar: argümanların Rust'ın ve
Windows'un kendi çözücüsüyle aynen geri okunması; hangi dosyanın çalıştığı (`PATH`: göreli, boş, tırnaklı, olmayan girdiler; `.exe`, `.com`, toplu iş);
ortam (büyük küçük harf ayrımı yok, sıralı); klasör, girdi, iki borudan büyük çıktı, sıfır baytlık yazma, bitiş kodu, çökme, süre, sınır, geride kalan
torunun beklenmediği ve yaşadığı; arada durdurulup sürdürülen programın çıktı yitirmediği; koşu sonunda açık kalan tutamaç ve süreç.
"""

import json
import ntpath
import random

from program_bulanik import PROGRAM, TORUN_MS, karma, veri

KOK = "W:\\t"
BIR_KOSUDA = 25
ISARET = [" ", "\"", "\\", "\\", "a", "%PATH%", "*", "ş", "İ", "\n", "\t", "^", "&", "|", "'", "/", "-", "😀", "=", "\\\"", "\u000b"]

KAYNAK = PROGRAM[: PROGRAM.index("fonksiyon açık()")].replace("kullan standart/dosya\n", "") + '''
fonksiyon bekle(ad: metin)
    yaz(ad)
    oku()
son

fonksiyon hepsi(işler: dizi<İş>, görevli: mantık) -> dizi<metin>
    eğer değil görevli ise
        döndür dizi_(işler)
    son
    sabit n = işler.uzunluk() / 3
    değişken y = başlat dizi_(işler.dilim(0, n))
    değişken z = başlat dizi_(işler.dilim(n, 2 * n))
    sabit son_ = dizi_(işler.dilim(2 * n, işler.uzunluk()))
    döndür y.sonuç() + z.sonuç() + son_
son

sabit a = argümanlar()
sabit işler = dene json.oku<dizi<İş>>(dene dosyaOku(a[0]))
// İlk tur ısınmadır: Windows'un bir kez açıp tuttukları (15 kadar tutamaç) sızıntı sayılmasın.
sabit önce = hepsi(işler, a[2] == "görevli")
bekle("hazır")
sabit sonuç = hepsi(işler, a[2] == "görevli")
sabit yazılan = eğer önce == sonuç ise sonuç yoksa önce + ["ikinci tur ayrı"] + sonuç son
dene dosyaYaz(a[1], yazılan.dönüştür((s) => s.değiştir("\\n", " ")).birleştir("\\n"))
bekle("bitti")
'''

TOPLU = "başlatılamadı toplu iş dosyası (.bat, .cmd); Windows onun argümanlarını kabuk komutu sayar. Argümanlara güveniyorsanız: çalıştır(\"cmd\", [\"/d\", \"/c\", \"{ad}\"])"
YANIT = {
    "izin": "başlatılamadı çalıştırma izni yok",
    "bozuk": "başlatılamadı çalıştırılabilir bir Windows programı değil",
    "toplu": TOPLU,
    "yok": "bulunamadı",
}


def metin(r):
    return "".join(r.choice(ISARET) for _ in range(r.randrange(7)))


def agac_kur(r):
    """{klasör: {dosya: tür}}"""
    d = {k: {} for k in ("bir", "iki", "uc", "çalış ma")}
    for k in ("bir", "iki", "uc"):
        for p in ("kukla", "kukla2", "python3.11"):
            t = r.choice(["yok", "exe", "exe", "com", "klasör", "bozuk", "cmd", "bat", "ikisi", "uzantısız"])
            d[k] |= {
                "exe": {f"{p}.exe": "program"},
                "com": {f"{p}.com": "program"},
                "klasör": {f"{p}.exe": "klasör"},
                "bozuk": {f"{p}.exe": "bozuk"},
                "cmd": {f"{p}.cmd": "toplu"},
                "bat": {f"{p}.bat": "toplu"},
                "ikisi": {f"{p}.exe": "program", f"{p}.com": "bozuk", f"{p}.cmd": "toplu"},
                "uzantısız": {p: "bozuk"},
            }.get(t, {})
    return d


def tur(kok, agac, yol):
    """Tam yoldaki şeyin türü."""
    y = ntpath.normpath(yol).rstrip(". ")
    if y.lower() == kok.lower() + "\\kukla.exe":
        return "program"
    if not y.lower().startswith(kok.lower() + "\\"):
        return "yok"
    p = y[len(kok) + 1 :].split("\\")
    if len(p) == 1:
        return "klasör" if p[0].lower() in agac else "yok"
    if len(p) != 2 or p[0].lower() not in agac:
        return "yok"
    return {k.lower(): v for k, v in agac[p[0].lower()].items()}.get(p[1].lower(), "yok")


def hangisi(kok, agac, yollar, ad, burasi):
    """Çalışacak dosya: (sonuç, tam yolu)."""
    yolmu = any(c in ad for c in "/\\:")
    bitis = ad.lower().endswith((".exe", ".com", ".bat", ".cmd"))
    ekler = [""] if bitis else [".exe", ".com"] + [""] * yolmu
    if yolmu:
        aday = [ntpath.join(burasi, ad.replace("/", "\\")) + e for e in ekler]
    else:
        tam = [y.replace('"', "") for y in yollar]
        aday = [ntpath.join(y, ad) + e for y in tam if y[1:3] in (":\\", ":/") for e in ekler]
    izin = False
    for a in aday:
        t = tur(kok, agac, a)
        if t == "program":
            return "var", ntpath.normpath(a)
        if t == "klasör":
            izin = True
        elif t != "yok":
            # Toplu işi uzantısı belirler: `.exe`, `.com` ya da uzantısız olan bozuk dosyadır.
            return ("toplu" if ntpath.normpath(a).rstrip(". ").lower().endswith((".bat", ".cmd")) else "bozuk"), None
    if izin:
        return "izin", None
    if "." not in ad and any(tur(kok, agac, a[:-4] + u) == "toplu" for a in aday for u in (".cmd", ".bat")):
        return "toplu", None
    return "yok", None


def is_uret(r, kok, agac, yollar, burasi, ortam, ilk):
    ad = r.choice(["kukla", "kukla", "kukla", kok + "\\kukla", kok + "\\kukla", ".\\kukla", "KUKLA.exe", "kukla2", "python3.11", kok + "\\kukla", kok + "\\kukla.exe", kok.replace("\\", "/") + "/kukla", ".\\kukla", "bir/kukla", "bir\\..\\kukla",
                   "kukla.cmd", "bir\\kukla.cmd", "bir/kukla.bat. ", "olmayan", "olmayan/kukla", "ol\"mayan", "dir"])
    klasor = r.choice(["", "", "", "", "", "", kok + "\\iki", kok + "\\çalış ma", "uc", ".", r.choice(["olmayan", kok + "\\kukla.exe", ""])])
    if ilk:
        ad, klasor = kok + "\\kukla", ""
    adim, cikan, hata, kod = [], b"", b"", 0
    ek = {}
    for _ in range(r.choice([0, 0, 1, 2])):
        k = r.choice(["X", "x", "Y", "uzun", "ÇAĞ", "çağ"])
        if k.upper() not in {x.upper() for x in ek}:
            ek[k] = metin(r)
    arg = [metin(r) for _ in range(r.randrange(5))]
    girdi, tohum = r.choice([0, 0, 1, 5, 4096, 70_000, 300_000]), r.randrange(1000)
    sure, son = r.choice([None, None, 60_000]), "tamam"
    for _ in range(r.randrange(1, 5)):
        k = r.choice("aohitz" if "a" not in adim else "ohitz")
        if k == "a":
            adim.append("a")
            cikan += b"\0A"
        elif k == "z":
            adim.append("z")
        elif k in "oh":
            n, t = r.choice([0, 1, 100, 5000, 65_536, 65_537, 200_000]), r.randrange(1000)
            adim.append(f"{k}:{n}:{t}")
            if k == "o":
                cikan += veri(n, t)[:n]
            else:
                hata += veri(n, t)[:n]
        elif k == "i" and "i" not in adim:
            adim.append("i")
            h = 0
            for x in veri(girdi, tohum)[:girdi]:
                h = (h * 33 + x) & 0xFFFFFFFF
            cikan += f"g {girdi} {h}\n".encode()
        elif k == "t" and r.random() < 0.3:
            adim.append(f"t:{TORUN_MS}")
    s = r.random()
    if s < 0.2:
        kod = r.choice([1, 2, 127, 255, 256, 4294967295, 0xC000013A])
        adim.append(f"x:{kod}")
    elif s < 0.3:
        c = r.randrange(3)
        kod = [0xC0000005, 0xC0000094, 0xC000001D][c]
        adim.append(f"k:{c}")
    elif s < 0.37:
        adim += ["c:1", "c:2", f"b:{r.randrange(30)}", "x:3"]
        kod = 3
    elif s < 0.42 and not ilk:
        adim = [x for x in adim if x[0] != "t"] + [f"t:{TORUN_MS * 50}", "b:19000"]
        # Süreç başlatmak burada Linux'takinden yavaştır.
        sure, son = 2500, "süre"
    arg = [",".join(adim), *arg]
    sonuc, dosya = hangisi(kok, agac, yollar, ad, burasi)
    nerede = ntpath.normpath(ntpath.join(burasi, klasor)) if klasor else burasi
    if klasor and nerede != kok and tur(kok, agac, nerede) not in ("yok", "klasör"):
        beklenen = f"başlatılamadı '{klasor}' klasör değil"
    elif klasor and nerede != kok and tur(kok, agac, nerede) == "yok":
        beklenen = f"başlatılamadı '{klasor}' klasörü yok"
    elif sonuc != "var":
        beklenen = YANIT[sonuc].replace("{ad}", ad)
    else:
        satir = [b"a " + x.encode().hex().encode() for x in [ad, *arg]] + ["w aynı".encode()]
        hepsi = {k: v for k, v in ortam.items() if k != "PATH" and k.upper() not in {x.upper() for x in ek}} | ek
        satir += [f'e "{k}"='.encode() + v.encode().hex().encode() for k, v in sorted(hepsi.items(), key=lambda x: x[0].upper())]
        satir += ["s sıralı".encode(), b"r var", b"p " + dosya.lower().encode().hex().encode(), b"k " + nerede.lower().encode().hex().encode()]
        cikan = cikan.replace(b"\0A", b"\n".join(satir) + b"\n")
        toplam = len(cikan) + len(hata)
        parca = f"{len(cikan)} {karma(cikan)} {len(hata)} {karma(hata)}"
        beklenen = f"{son} {parca}" if son == "süre" else f"tamam {parca}" if kod == 0 else f"başarısız {kod} {parca}"
    enc = 100_000_000
    if sonuc == "var" and not beklenen.startswith("başlat") and r.random() < 0.2 and not ilk:
        enc = max(0, toplam + r.choice([-1, 0, 1, -1000, 1000]))
        if toplam > enc:
            beklenen = f"çok {enc}"
    return dict(ad=ad, argümanlar=arg, girdiBoy=girdi, tohum=tohum, klasör=klasor, ortam=ek, süre=sure, enÇok=enc, ekran=False), beklenen


def uret(adet, tohum):
    """(koşular.txt, {koşu: (işler, beklenenler, açıklama)})"""
    dosya, model = [], {}
    for no in range((adet + BIR_KOSUDA - 1) // BIR_KOSUDA):
        r = random.Random(f"{tohum}/{no}")
        kok = f"{KOK}\\k{no}"
        agac = agac_kur(r)
        burada = r.choice([".", ".", "iki"])
        burasi = kok if burada == "." else kok + "\\iki"
        yollar = [r.choice([kok + "\\bir", kok + "\\iki", '"' + kok + '\\uc"', kok.replace("\\", "/") + "/bir", "", ".", "bir", kok + "\\olmayan", "W:bir", kok + "\\uc\\"]) for _ in range(r.randrange(1, 6))]
        yollar += ["X:\\Windows\\System32"]
        ortam = {"PATH": ";".join(yollar), "X": "eski", "BOŞ": "b", "UZUN": "u" * r.choice([1, 5000])}
        isler = [is_uret(r, kok, agac, yollar, burasi, ortam, i == 0) for i in range(BIR_KOSUDA)]
        s = [f"koşu\t{no}\t{burada}\t{r.choice(['görevli', 'tek', 'tek'])}", "ağaç\tprogram\tkukla.exe"]
        for k, f in agac.items():
            s.append(f"ağaç\tklasör\t{k}")
            s += [f"ağaç\t{t}\t{k}\\{d}" for d, t in f.items()]
        s += [f"ortam\t{k}={v}" for k, v in ortam.items()]
        s.append("iş\t" + json.dumps([i for i, _ in isler], ensure_ascii=False))
        dosya += s
        model[no] = ([i for i, _ in isler], [b for _, b in isler], f"PATH={yollar}\n   ağaç={agac} burası={burasi}")
    return "\n".join(dosya) + "\n", model


def karsilastir(cikti, model, yollar=("sanal", "yerel")):
    """Farkların listesi."""
    fark, gorulen = [], set()
    parcalar = cikti.replace("\r", "").split("%% ")[1:]
    for p in parcalar:
        bas, _, govde = p.partition("\n")
        b = bas.split(" ", 4)
        if b[0] == "torun":
            # Olağan biten programın geride bıraktığı yaşar; her iş iki tur koşar. Çıktı sınırını aşanınki, onu durdurmadan önce bitmiş olabilir.
            no, kac = int(b[1]), int(b[2])
            tam, belki = (sum(is_["argümanlar"][0].split(",").count(f"t:{TORUN_MS}") for is_, x in zip(*model[no][:2]) if x.startswith(bas_)) for bas_ in (("tamam", "başarısız"), "çok"))
            if not 2 * len(yollar) * tam <= kac <= 2 * len(yollar) * (tam + belki):
                fark.append(f"✗ koşu {no}: geride bırakılan {2 * len(yollar) * tam} torunun {kac}'i yaşadı")
            continue
        if b[0] == "geride":
            gorulen.add("geride")
            if b[1] != "0":
                fark.append(f"✗ geride kalan kukla: {b[1]}")
            continue
        no, yol, kod, tutamac = int(b[0]), b[1], b[2], b[3]
        gorulen.add((no, yol))
        isler, beklenen, aciklama = model[no]
        satir = govde.strip("\n").split("\n")
        for i, x in enumerate(beklenen):
            c = satir[i] if i < len(satir) else "—"
            if c != x:
                fark.append(f"✗ koşu {no} {yol} iş {i}: {json.dumps(isler[i], ensure_ascii=False)[:600]}\n   {aciklama}\n   beklenen: {x}\n   çıkan:    {c}")
                break
        if kod != "0" or abs(int(tutamac)) > 2:
            fark.append(f"✗ koşu {no} {yol}: çıkış {kod}, artan tutamaç {tutamac}, {b[4] if len(b) > 4 else ''}")
    eksik = [(n, y) for n in model for y in yollar if (n, y) not in gorulen] + [g for g in ["geride"] if g not in gorulen]
    return fark + [f"✗ yanıtı gelmeyen: {eksik}"] * bool(eksik)
