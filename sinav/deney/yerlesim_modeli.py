#!/usr/bin/env python3
"""Öneri 009, adım 2 (yerleşimi belli yapı) kurallarının çalıştırılabilir modeli. Hakem C derleyicisidir (gcc, x86-64).

python3 sinav/deney/yerlesim_modeli.py [adet] [tohum]   tablo + <elf.h> + rastgele tanımlar (400 tanım birkaç saniye)
python3 sinav/deney/yerlesim_modeli.py --boz            modele bilinçli hatalar koyar, kaçı yakalanıyor sayar

Rastgele tanımlarda sınanan sözler:
  1. Her alanın yeri, okunan değeri ve yazınca oluşan baytlar, aynı tanımın C'deki sıkışık (`packed`) hâliyle aynıdır.
  2. Yazma yalnız o alanın bitlerini değiştirir: ayrılmış bitler ve komşu alanlar korunur; yazılan geri okunur.
  3. Sığmayan değer, sınır dışı sıra ve kısa veri sessizce geçmez.
  4. Baytlar alan değerlerine açılıp geri paketlenince aynı kalır; alan değerleri eşitse (ayrılmışlar dahil) baytlar da eşittir.
     Uygulama değeri açılmış tutabilir: baytlar yalnız `baytlar`/`baytlardan`da görünür.
  5. `yeni()`: varsayılanı olan alan onu, ötekiler ve ayrılmışlar 0'ı alır; sıralı kurucu ayrılmış alanı atlar.
"""
import random
import subprocess
import sys
import tempfile
from pathlib import Path

SAYI = {"tam8": (8, 1), "tam16": (16, 1), "tam32": (32, 1), "tam": (64, 1), "bayt": (8, 0), "doğal16": (16, 0), "doğal32": (32, 0), "doğal64": (64, 0)}
C_TIP = {"tam8": "int8_t", "tam16": "int16_t", "tam32": "int32_t", "tam": "int64_t", "bayt": "uint8_t", "doğal16": "uint16_t", "doğal32": "uint32_t",
         "doğal64": "uint64_t"}
EN_BUYUK = 65536
BOZ = None  # bilinçli hatanın adı


class Hata(Exception):
    """Derleme hatası."""


class Panik(Exception):
    pass


# Tip: ("sayı", ad, büyük uçlu mu) | ("bitler", ad, taban, [(alan, bit | "mantık")], büyük uçlu mu) | ("yapı", ad, boy, [(alan, tip)]) | ("dizi", tip, adet)
def boy(t):
    if t[0] == "sayı":
        return SAYI[t[1]][0] // 8
    if t[0] == "bitler":
        return SAYI[t[2]][0] // 8
    return t[2] if t[0] == "yapı" else boy(t[1]) * t[2]


def bit_boyu(b):
    return 1 if b == "mantık" else b


def okunan_tip(n):
    """n bitlik alanın okunduğu tip: sığdığı en dar işaretsiz tip."""
    if BOZ == "okunan tip bir üst" and n == 8:
        n = 9
    return next(t for t in ("bayt", "doğal16", "doğal32", "doğal64") if n <= SAYI[t][0])


def denetle(t):
    if t[0] == "sayı":
        if t[2] and SAYI[t[1]][0] == 8:
            raise Hata("tek baytta uç sırası olmaz")
    elif t[0] == "dizi":
        if t[2] < 1:
            raise Hata("öğe sayısı en az 1")
        denetle(t[1])
    elif t[0] == "bitler":
        if SAYI[t[2]][1]:
            raise Hata("taban işaretsiz olmalı")
        if t[4] and t[2] == "bayt":
            raise Hata("tek baytta uç sırası olmaz")
        if any(b != "mantık" and not 1 <= b <= 64 for _, b in t[3]):
            raise Hata("alan 1 ile 64 bit arası")
        top = sum(bit_boyu(b) for _, b in t[3])
        if BOZ != "bit toplamı denetlenmez" and top != SAYI[t[2]][0]:
            raise Hata(f"bitler {top}, taban {SAYI[t[2]][0]}")
        adlar(t)
    else:
        for _, x in t[3]:
            denetle(x)
        top = sum(boy(x) for _, x in t[3])
        if top > t[2] or top < t[2] and BOZ != "kısa yapı kabul":
            raise Hata(f"alanlar {top} bayt, yazılan {t[2]}")
        adlar(t)
    if boy(t) > EN_BUYUK:
        raise Hata("çok büyük")


def adlar(t):
    a = [x for x, _ in t[3] if x != "_"]
    if len(a) != len(set(a)):
        raise Hata("aynı ad iki kez")
    if not a:
        raise Hata("adlı alan yok")


def yer(t, yol):
    """Yolun gösterdiği tip ve bayt uzaklığı; bit alanında ayrıca (bit uzaklığı, genişlik). Yolda alan sırası ya da dizi numarası durur."""
    off = 0
    for k, i in enumerate(yol):
        if t[0] == "dizi":
            n = t[2]
            if not (-n <= i < n or BOZ == "sınır bir fazla" and i == n):
                raise Panik("sınır dışı")
            adim = boy(t[1])
            if BOZ == "adım 4'e yuvarlanır":
                adim = (adim + 3) // 4 * 4
            off += (i + n if i < 0 else i) * adim
            t = t[1]
        elif t[0] == "yapı":
            for _, x in t[3][:i]:
                if BOZ == "hiza boşluğu" and x[0] == "sayı":
                    off = (off + boy(x) - 1) // boy(x) * boy(x)
                off += boy(x)
            t = t[3][i][1]
        else:
            assert k == len(yol) - 1
            b0 = sum(bit_boyu(b) for _, b in t[3][:i])
            n = bit_boyu(t[3][i][1])
            if BOZ == "yüksek bitten başlar":
                b0 = SAYI[t[2]][0] - b0 - n
            return t, off, (b0, n)
    return t, off, None


def ham(b, off, n, be):
    return int.from_bytes(b[off:off + n], "big" if be else "little")


def oku(t, b, yol):
    x, off, bit = yer(t, yol)
    if bit:
        v = ham(b, off, boy(x), x[4] and BOZ != "bitler okurken uç sırası unutulur") >> bit[0] & (1 << bit[1]) - 1
        return bool(v) if x[3][yol[-1]][1] == "mantık" else v
    w, isaret = SAYI[x[1]]
    v = ham(b, off, w // 8, x[2] and BOZ != "okurken uç sırası unutulur")
    return v - (1 << w) if isaret and v >> w - 1 and BOZ != "işaret unutulur" else v


def yaz(t, b, yol, v):
    x, off, bit = yer(t, yol)
    y = bytearray(b)
    n = boy(x)
    if bit:
        ust = (1 << bit[1]) - 1
        if not 0 <= int(v) <= ust + (BOZ == "bit sınırı bir fazla"):
            raise Panik("bit alanına sığmıyor")
        s = ham(b, off, n, x[4])
        if BOZ != "eski bit silinmez":
            s &= ~(ust << bit[0])
        if BOZ == "yazınca ayrılmış silinir":
            k = 0
            for ad, bb in x[3]:
                s &= ~(((1 << bit_boyu(bb)) - 1) << k) if ad == "_" else -1
                k += bit_boyu(bb)
        s |= int(v) << bit[0]
        y[off:off + n] = (s & (1 << 8 * n) - 1).to_bytes(n, "big" if x[4] else "little")
        return bytes(y)
    w, isaret = SAYI[x[1]]
    lo, hi = (-(1 << w - 1), (1 << w - 1) - 1) if isaret else (0, (1 << w) - 1)
    if not lo <= v <= hi:
        raise Panik("sığmıyor")
    if BOZ == "4 bayt yazılır" and n < 4 and off + 4 <= len(y):
        n = 4
    y[off:off + n] = (v & (1 << 8 * n) - 1).to_bytes(n, "big" if x[2] and BOZ != "yazarken uç sırası unutulur" else "little")
    return bytes(y)


def baytlardan(t, veri, sira=0):
    """Veride `sira`dan başlayan değer; veri yetmiyorsa ya da sıra eksiyse `yok`."""
    son = len(veri) - boy(t) + (BOZ == "kısa veri kabul")
    if sira > son or sira < 0 and BOZ != "eksi sıra kabul":
        return None
    return bytes(veri[sira:sira + boy(t)])


def esit(t, a, b):
    """Alan alan karşılaştırma."""
    return ac(t, a, BOZ != "eşitlik ayrılmışa bakmaz") == ac(t, b, BOZ != "eşitlik ayrılmışa bakmaz")


def ac(t, b, ayrilmis=True):
    """Açılmış değer: yol → sayı."""
    return {y: oku(t, b, y) for y in uclar(t, ayrilmis)}


def paketle(t, deger):
    """Açılmış değerin baytları."""
    b = bytes(boy(t))
    for y, v in deger.items():
        if BOZ != "paketlerken ayrılmış atlanır" or y in uclar(t):
            b = yaz(t, b, y, v)
    return b


def yeni(t, varsayilan):
    return kur(t, [(y, 0 if BOZ == "yeni() varsayılanı atlar" else varsayilan.get(y, 0)) for y in uclar(t)])


def sirali(t, argumanlar):
    """Sıralı kurucu: argümanlar adlı alanlara sırayla gider."""
    yollar = uclar(t, BOZ == "sıralı kurucu ayrılmışa da verir")
    return kur(t, list(zip(yollar, argumanlar)))


def kur(t, degerler):
    """Kurucu: adlı uçlar verilir, ayrılmış bitler 0'dır."""
    b = bytes([255 if BOZ == "ayrılmış 1 kurulur" else 0]) * boy(t)
    for y, v in degerler:
        b = yaz(t, b, y, v)
    return b


def uclar(t, ayrilmis=False):
    """Sayıya inen bütün yollar."""
    if t[0] == "sayı":
        return [()]
    if t[0] == "dizi":
        return [(i, *y) for i in range(t[2]) for y in uclar(t[1], ayrilmis)]
    if t[0] == "bitler":
        return [(i,) for i, (a, _) in enumerate(t[3]) if a != "_" or ayrilmis]
    return [(i, *y) for i, (a, x) in enumerate(t[3]) if a != "_" or ayrilmis for y in uclar(x, ayrilmis)]


# ---- rastgele tanım ----
def r_tip(r, derin, no):
    z = r.random()
    if derin == 0 or z < 0.45:
        ad = r.choice(list(SAYI))
        return ("sayı", ad, SAYI[ad][0] > 8 and r.random() < 0.25)
    if z < 0.7:
        no[0] += 1
        taban = r.choice(["bayt", "doğal16", "doğal32", "doğal64"])
        kalan, ad, alan = SAYI[taban][0], f"B{no[0]}", []
        while kalan:
            n = min(kalan, r.choice([1, 1, 2, 3, 4, 5, 7, 8, 9, 12, 20, 33, 40, 64]))
            alan.append(("_" if alan and r.random() < 0.25 else f"a{len(alan)}", "mantık" if n == 1 and r.random() < 0.5 else n))
            kalan -= n
        return ("bitler", ad, taban, alan, taban != "bayt" and r.random() < 0.3)
    if z < 0.85:
        return ("dizi", r_tip(r, derin - 1, no), r.randint(1, 5))
    return r_yapi(r, derin - 1, no)


def r_yapi(r, derin, no):
    no[0] += 1
    ad = f"Y{no[0]}"
    alan = [("_" if i and r.random() < 0.15 else f"a{i}", r_tip(r, derin, no)) for i in range(r.randint(1, 5))]
    return ("yapı", ad, sum(boy(x) for _, x in alan), alan)


# ---- C karşılığı ----
def c_tanim(t, cikti):
    """Tipin C adı ve dizi ekleri; gereken tanımlar `cikti`ya eklenir."""
    if t[0] == "sayı":
        return C_TIP[t[1]], ""
    if t[0] == "dizi":
        a, ek = c_tanim(t[1], cikti)
        return a, f"[{t[2]}]{ek}"
    if t[0] == "bitler":
        satir = [f"{C_TIP[t[2]]} f{i}:{bit_boyu(b)};" for i, (_, b) in enumerate(t[3])]
    else:
        satir = []
        for i, (_, x) in enumerate(t[3]):
            a, ek = c_tanim(x, cikti)
            satir.append(f"{a} f{i}{ek};")
    cikti.append(f"typedef struct __attribute__((packed)) {{ {' '.join(satir)} }} {t[1]};")
    return t[1], ""


def c_yol(t, yol):
    s = ""
    for i in yol:
        s += f"[{i}]" if t[0] == "dizi" else f".f{i}"
        t = t[1] if t[0] == "dizi" else t[3][i][1]
    return s


def c_kos(govde, tanimlar):
    kod = "#include <stdint.h>\n#include <stdio.h>\n#include <string.h>\n#include <stddef.h>\n#include <elf.h>\n" + "\n".join(tanimlar)
    kod += "\nstatic void d(void*p,int n){for(int i=0;i<n;i++)printf(\"%02x\",((unsigned char*)p)[i]);puts(\"\");}\n" + "\n".join(govde)
    with tempfile.TemporaryDirectory() as g:
        (Path(g) / "a.c").write_text(kod)
        subprocess.run(["gcc", "-O0", "-w", "-o", f"{g}/a", f"{g}/a.c"], check=True)
        return subprocess.run([f"{g}/a"], check=True, capture_output=True, text=True).stdout.splitlines()


def c_oku(t, yol):
    """Alanı okuyan C ifadesi (x: değişken). Büyük uçlu bit alanında bütün sayı çevrilip bakılır."""
    x, _, bit = yer(t, yol)
    if bit and x[4]:
        w = SAYI[x[2]][0]
        return f"({{ {C_TIP[x[2]]} n; {x[1]} k; memcpy(&n,&x{c_yol(t, yol[:-1])},{w // 8}); n=__builtin_bswap{w}(n); memcpy(&k,&n,{w // 8}); k.f{yol[-1]}; }})"
    ifade = f"x{c_yol(t, yol)}"
    return f"__builtin_bswap{SAYI[x[1]][0]}({ifade})" if not bit and x[2] else ifade


def c_yaz(t, yol, harf):
    x, _, bit = yer(t, yol)
    if bit and x[4]:
        w, p = SAYI[x[2]][0], f"&x{c_yol(t, yol[:-1])}"
        tak = f"n=__builtin_bswap{w}(n);"
        return f"{{ {C_TIP[x[2]]} n; {x[1]} k; memcpy(&n,{p},{w // 8}); {tak} memcpy(&k,&n,{w // 8}); k.f{yol[-1]}={harf}; memcpy(&n,&k,{w // 8}); {tak} memcpy({p},&n,{w // 8}); }}"
    return f"x{c_yol(t, yol)}=" + (f"__builtin_bswap{SAYI[x[1]][0]}({harf});" if not bit and x[2] else f"{harf};")


def r_deger(r, t, yol):
    x, _, bit = yer(t, yol)
    lo, hi = (0, (1 << bit[1]) - 1) if bit else ((-(1 << SAYI[x[1]][0] - 1), (1 << SAYI[x[1]][0] - 1) - 1) if SAYI[x[1]][1] else (0, (1 << SAYI[x[1]][0]) - 1))
    return r.choice([lo, hi, r.randint(lo, hi), r.randint(lo, hi)]), lo, hi


def rastgele(adet, tohum):
    """Sözlerin sınandığı yer. İlk ayrışmada AssertionError."""
    r = random.Random(tohum)
    tanimlar, govde, beklenen, ana = [], [], [], []
    yol_sayisi = 0
    for k in range(adet):
        no = [k * 100]
        t = r_yapi(r, 3, no)
        while boy(t) > 400 or not uclar(t):
            t = r_yapi(r, 3, no)
        denetle(t)
        ad, _ = c_tanim(t, tanimlar)
        b = r.randbytes(boy(t))
        satir = [f"static void t{k}(void){{ {ad} x; static const unsigned char b[]={{{','.join(map(str, b))}}}; printf(\"%zu\\n\",sizeof x);"]
        beklenen.append(str(boy(t)))
        hepsi = uclar(t, True)
        for y in r.sample(hepsi, min(12, len(hepsi))):
            yol_sayisi += 1
            x, _, bit = yer(t, y)
            isaretli = not bit and SAYI[x[1]][1]
            o = c_oku(t, y)
            o = f"({C_TIP[x[1]]}){o}" if isaretli else o
            satir.append(f"memcpy(&x,b,sizeof x); printf(\"{'%ld' if isaretli else '%lu'}\\n\",({'long' if isaretli else 'unsigned long'}){o});")
            beklenen.append(str(int(oku(t, b, y))))
            v, lo, hi = r_deger(r, t, y)
            harf = f"{v & (1 << 64) - 1}UL"
            satir.append(f"{c_yaz(t, y, harf)} d(&x,sizeof x);")
            yeni_b = yaz(t, b, y, v)
            beklenen.append(yeni_b.hex())
            # 2. söz: C'den bağımsız olarak da
            assert int(oku(t, yeni_b, y)) == v, "yazılan geri okunmadı"
            for z in hepsi:
                assert z == y or oku(t, yeni_b, z) == oku(t, b, z), f"komşu alan bozuldu: {t} {y} {z}"
            # 3. söz
            for kotu in (lo - 1, hi + 1):
                try:
                    yaz(t, b, y, kotu)
                except Panik:
                    continue
                raise AssertionError(f"sığmayan değer yazıldı: {kotu}")
            if bit:
                o_tip = okunan_tip(bit[1])
                assert hi <= (1 << SAYI[o_tip][0]) - 1 and (o_tip == "bayt" or bit[1] > SAYI[o_tip][0] // 2), "okunan tip en dar değil"
            # 4. söz
            assert esit(t, yeni_b, b) == (yeni_b == b), "eşitlik baytlarla ayrıştı"
        assert paketle(t, ac(t, b)) == b, "açılıp paketlenen değer değişti"
        satir.append("}")
        govde.append(" ".join(satir))
        ana.append(f"t{k}();")
        # kısa veri, eksi sıra, tam sığan
        veri = r.randbytes(3) + b
        assert baytlardan(t, veri, 3) == b and baytlardan(t, veri, 4) is None and baytlardan(t, veri, -1) is None and baytlardan(t, b[:-1]) is None
        # kurucu: ayrılmışlar 0, adlılar verilen
        dv = [(y, r_deger(r, t, y)[0]) for y in uclar(t)]
        kb = kur(t, dv)
        for y, v in dv:
            assert int(oku(t, kb, y)) == v
        for y in set(uclar(t, True)) - set(uclar(t)):
            assert oku(t, kb, y) == 0, "ayrılmış alan 0 kurulmadı"
        assert sirali(t, [v for _, v in dv]) == kb, "sıralı kurucu adlıdan farklı"
        vars_ = dict(r.sample(dv, len(dv) // 2))
        yb = yeni(t, vars_)
        for y in uclar(t, True):
            assert int(oku(t, yb, y)) == vars_.get(y, 0), "yeni() yanlış"
        # sınır dışı dizi numarası; eksi numara sondan
        for y in hepsi[:4] + hepsi[-4:]:
            x = t
            for i, s in enumerate(y):
                if x[0] == "dizi":
                    assert yer(t, (*y[:i], s - x[2], *y[i + 1:]))[1:] == yer(t, y)[1:]
                    for kotu in (x[2], -x[2] - 1):
                        try:
                            yer(t, (*y[:i], kotu, *y[i + 1:]))
                        except Panik:
                            continue
                        raise AssertionError("sınır dışı numara kabul")
                x = x[1] if x[0] == "dizi" else x[3][s][1]
        # yanlış boy ve yanlış bit toplamı reddedilir
        for fark in (-1, 1):
            hatali(("yapı", t[1], t[2] + fark, t[3]))
        for _, x in t[3]:
            if x[0] == "bitler":
                hatali((*x[:3], x[3] + [("fazla", 1)], x[4]))
                if len(x[3]) > 1:
                    hatali((*x[:3], x[3][:-1], x[4]))
    govde.append("int main(void){" + "".join(ana) + "}")
    cikti = c_kos(govde, tanimlar)
    assert len(cikti) == len(beklenen), "C çıktısının satır sayısı farklı"
    for i, (a, c) in enumerate(zip(beklenen, cikti)):
        assert a == c, f"C ile fark ({i}. satır): model {a}, C {c}"
    return yol_sayisi


def hatali(t):
    try:
        denetle(t)
    except Hata:
        return
    raise AssertionError(f"yanlış tanım kabul edildi: {t}")


# ---- elle yazılmış gerçek tablolar ----
def S(ad, be=False):
    return ("sayı", ad, be)


ELF = ("yapı", "ElfBaşlığı", 64, [
    ("kimlik", ("dizi", S("bayt"), 16)), ("e_type", S("doğal16")), ("e_machine", S("doğal16")), ("e_version", S("doğal32")), ("e_entry", S("doğal64")),
    ("e_phoff", S("doğal64")), ("e_shoff", S("doğal64")), ("e_flags", S("doğal32")), ("e_ehsize", S("doğal16")), ("e_phentsize", S("doğal16")),
    ("e_phnum", S("doğal16")), ("e_shentsize", S("doğal16")), ("e_shnum", S("doğal16")), ("e_shstrndx", S("doğal16"))])
KESME_BAYRAK = ("bitler", "KesmeBayrakları", "bayt", [("tür", 4), ("_", 1), ("düzey", 2), ("var", "mantık")], False)
KESME = ("yapı", "KesmeGirdisi", 16, [("adresDüşük", S("doğal16")), ("seçici", S("doğal16")), ("yığın", S("bayt")), ("bayraklar", KESME_BAYRAK),
                                   ("adresOrta", S("doğal16")), ("adresYüksek", S("doğal32")), ("_", S("doğal32"))])
SAYFA = ("bitler", "SayfaGirdisi", "doğal64", [("var", "mantık"), ("yazılır", "mantık"), ("kullanıcı", "mantık"), ("doğrudanYaz", "mantık"), ("önbelleksiz", "mantık"),
                                          ("erişildi", "mantık"), ("kirli", "mantık"), ("büyük", "mantık"), ("genel", "mantık"), ("_", 3), ("çerçeve", 40), ("_", 11),
                                          ("çalıştırılmaz", "mantık")], False)
TABLO = ("yapı", "SayfaTablosu", 4096, [("girdiler", ("dizi", SAYFA, 512))])
TCP = ("yapı", "TcpBaşı", 8, [("kaynak", S("doğal16", True)), ("hedef", S("doğal16", True)), ("sıra", S("doğal32", True))])


def ada(t, *adlar_):
    """Adlarla yazılmış yolu sıralara çevirir."""
    yol = []
    for a in adlar_:
        if t[0] == "dizi":
            yol.append(a)
            t = t[1]
        else:
            i = [x for x, _ in t[3]].index(a)
            yol.append(i)
            t = t[3][i][1]
    return tuple(yol)


def tablo():
    n = 0

    def esitse(a, b):
        nonlocal n
        n += 1
        assert a == b, f"tablo {n}: {a} != {b}"

    for t, b in ((ELF, 64), (KESME, 16), (TABLO, 4096), (TCP, 8)):
        denetle(t)
        esitse(boy(t), b)
    # <elf.h>nin kendi yerleşimiyle: C'nin hizalı yapısı, bizim boşluksuz tanımımız
    adl = [a for a, _ in ELF[3]]
    c = c_kos(["int main(void){printf(\"%zu\\n\",sizeof(Elf64_Ehdr));" + "".join(
        f"printf(\"%zu\\n\",offsetof(Elf64_Ehdr,{'e_ident' if a == 'kimlik' else a}));" for a in adl) + "}"], [])
    esitse([64] + [sum(boy(x) for _, x in ELF[3][:i]) for i in range(len(adl))], [int(s) for s in c])
    kendisi = Path("/bin/true").resolve().read_bytes()
    e = baytlardan(ELF, kendisi)
    esitse((bytes(oku(ELF, e, ada(ELF, "kimlik", i)) for i in range(4)), oku(ELF, e, ada(ELF, "e_machine")), oku(ELF, e, ada(ELF, "e_ehsize"))), (b"\x7fELF", 62, 64))
    # Kesme kapısı: 0x8E = var, düzey 0, tür 14
    k = kur(KESME, [(ada(KESME, "bayraklar", "tür"), 14), (ada(KESME, "bayraklar", "var"), True), (ada(KESME, "adresYüksek"), 0xffffffff)])
    esitse(k.hex(), "0000000000" + "8e" + "0000" + "ffffffff" + "00000000")
    # Sayfa girdisi: var + yazılır + çerçeve 0x12345 + çalıştırılmaz
    s = kur(SAYFA, [(ada(SAYFA, "var"), 1), (ada(SAYFA, "yazılır"), 1), (ada(SAYFA, "çerçeve"), 0x12345), (ada(SAYFA, "çalıştırılmaz"), 1)])
    esitse(int.from_bytes(s, "little"), 1 << 63 | 0x12345 << 12 | 3)
    esitse(yer(TABLO, (0, 511, 10))[1:], (4088, (12, 40)))
    esitse(yer(TABLO, (0, -1, 0))[1:], (4088, (0, 1)))
    # Ağ sırası: 443 → 01 bb
    esitse(kur(TCP, [((0,), 443), ((1,), 80), ((2,), 1)]).hex(), "01bb0050" + "00000001")
    # IPv4 parça sözcüğü: kablodaki 40 00 = parçalama yasak, kayma 0
    parca = ("bitler", "Parça", "doğal16", [("kayma", 13), ("daha", "mantık"), ("parçalama", "mantık"), ("_", 1)], True)
    esitse([oku(parca, bytes.fromhex(x), (i,)) for x in ("4000", "20b9") for i in range(3)], [0, False, True, 0xb9, True, False])
    esitse(yaz(parca, bytes.fromhex("4000"), (0,), 185).hex(), "40b9")
    # Ayrılmış bit korunur, eşitlik ona da bakar
    a, b = bytes([0x10]), yaz(KESME_BAYRAK, bytes([0x10]), (0,), 14)
    esitse(b, bytes([0x1e]))
    esitse(esit(KESME_BAYRAK, a, bytes([0])), False)
    esitse([okunan_tip(n) for n in (1, 8, 9, 16, 17, 32, 33, 64)], ["bayt", "bayt", "doğal16", "doğal16", "doğal32", "doğal32", "doğal64", "doğal64"])
    for t in (("sayı", "bayt", True), ("dizi", S("bayt"), 0), ("bitler", "B", "tam8", [("a", 8)], False), ("bitler", "B", "bayt", [("a", 0), ("b", 8)], False), ("bitler", "B", "bayt", [("a", 8)], True),
              ("bitler", "B", "bayt", [("a", 4), ("a", 4)], False), ("bitler", "B", "bayt", [("_", 8)], False), ("yapı", "Y", 2, [("a", S("bayt")), ("a", S("bayt"))]),
              ("yapı", "Y", 5, [("a", S("bayt")), ("b", S("doğal32")), ("c", S("bayt"))]), ("yapı", "Y", 8, [("a", S("bayt")), ("b", S("doğal32"))]),
              ("yapı", "Y", 65537, [("a", ("dizi", S("bayt"), 65537))])):
        hatali(t)
        n += 1
    return n


HATALAR = ["yüksek bitten başlar", "okurken uç sırası unutulur", "yazarken uç sırası unutulur", "yazınca ayrılmış silinir", "eski bit silinmez",
           "bit sınırı bir fazla", "işaret unutulur", "hiza boşluğu", "adım 4'e yuvarlanır", "kısa veri kabul", "eksi sıra kabul", "kısa yapı kabul",
           "eşitlik ayrılmışa bakmaz", "ayrılmış 1 kurulur", "bit toplamı denetlenmez", "4 bayt yazılır", "okunan tip bir üst", "sınır bir fazla",
           "bitler okurken uç sırası unutulur", "paketlerken ayrılmış atlanır", "yeni() varsayılanı atlar", "sıralı kurucu ayrılmışa da verir"]


def main():
    global BOZ
    if "--boz" in sys.argv:
        yakalanan = 0
        for BOZ in HATALAR:
            nerede = []
            for ad, f in (("tablo", tablo), ("rastgele", lambda: rastgele(60, 1))):
                try:
                    f()
                except Exception:
                    nerede.append(ad)
            yakalanan += bool(nerede)
            print(f"{'yakalandı' if nerede else 'KAÇTI':10} {BOZ:32} {', '.join(nerede)}")
        print(f"{yakalanan}/{len(HATALAR)} yakalandı")
        sys.exit(yakalanan != len(HATALAR))
    adet = int(sys.argv[1]) if len(sys.argv) > 1 else 400
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    print(f"tablo: {tablo()} beklenti tuttu")
    y = 0
    for i in range(0, adet, 200):
        y += rastgele(min(200, adet - i), tohum * 1000 + i)
    print(f"tohum {tohum}: {adet} rastgele tanım, {y} alan okundu ve yazıldı; model = C")


if __name__ == "__main__":
    main()
