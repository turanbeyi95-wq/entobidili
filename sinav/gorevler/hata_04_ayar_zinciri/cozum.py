# Sürücü (surucu/ana.ent) + kütüphane davranışının Python karşılığı: beklenen çıktının kaynağı.
# Türkçe küçük harf src/turkce.rs to_lower() ile aynı (I → ı, İ → i).
import re
import sys


def kucuk_harf(s):
    out = []
    i = 0
    while i < len(s):
        c = s[i]
        if c == "I":
            out.append("ı")
        elif c == "İ":
            out.append("i")
        elif c == "i" and i + 1 < len(s) and s[i + 1] == "̇":
            out.append("i")
            i += 1
        else:
            out.append(c.lower())
        i += 1
    return "".join(out)


class AyarHatasi(Exception):
    def __init__(self, mesaj, nedenler, ipucu):
        super().__init__(mesaj)
        self.mesaj = mesaj
        self.nedenler = list(nedenler)
        self.ipucu = ipucu


def satir_hatasi(m, ipucu):
    return AyarHatasi("ayar dosyası hatalı", [m], ipucu)


def deger_hatasi(no, alan, aciklama):
    return AyarHatasi(
        "ayar dosyası hatalı",
        ["geçersiz değer", f"{no}. satır: '{alan}' {aciklama}"],
        f"{no}. satırdaki '{alan}' değerini düzeltin: {aciklama}",
    )


def tam_deger(no, alan, m, alt, ust):
    if not re.fullmatch(r"[+-]?[0-9]+", m):
        raise deger_hatasi(no, alan, "tam sayı olmalı")
    x = int(m)
    if x < alt or x > ust:
        raise deger_hatasi(no, alan, f"{alt}-{ust} aralığında olmalı")
    return x


def cozumle(satirlar):
    ayar = {"ad": "", "port": 0, "işçi": 4, "kip": "geliştirme"}
    gorulen = []
    for no, ham in enumerate(satirlar, 1):
        s = ham.strip()
        if s == "" or s.startswith("#"):
            continue
        i = s.find("=")
        if i < 0 or s[:i].strip() == "":
            raise satir_hatasi(f"{no}. satır: '=' yok", f"{no}. satırı 'alan = değer' biçiminde yazın")
        alan, deger = s[:i].strip(), s[i + 1 :].strip()
        if alan not in ("ad", "port", "işçi", "kip"):
            raise satir_hatasi(f"{no}. satır: bilinmeyen alan '{alan}'", f"{no}. satırdaki '{alan}' alanını silin")
        if alan in gorulen:
            raise satir_hatasi(f"{no}. satır: '{alan}' daha önce yazılmış", f"{no}. satırdaki ikinci '{alan}' satırını silin")
        gorulen.append(alan)
        if alan == "ad":
            if deger == "":
                raise deger_hatasi(no, alan, "boş olamaz")
            ayar["ad"] = deger
        elif alan == "port":
            ayar["port"] = tam_deger(no, alan, deger, 1, 65535)
        elif alan == "işçi":
            ayar["işçi"] = tam_deger(no, alan, deger, 1, 64)
        else:
            k = kucuk_harf(deger)
            if k not in ("geliştirme", "üretim"):
                raise deger_hatasi(no, alan, "'geliştirme' ya da 'üretim' olmalı")
            ayar["kip"] = k
    for alan in ("ad", "port"):
        if alan not in gorulen:
            raise AyarHatasi(f"zorunlu alan eksik: {alan}", [], f"'{alan} = ...' satırını ekleyin")
    return ayar


satirlar = [s.rstrip("\n") for s in sys.stdin]
try:
    a = cozumle(satirlar)
    print(f"ad={a['ad']} port={a['port']} işçi={a['işçi']} kip={a['kip']}")
except AyarHatasi as h:
    print("hata: " + h.mesaj)
    for n in h.nedenler:
        print("  neden: " + n)
    print("ipucu: " + h.ipucu)
