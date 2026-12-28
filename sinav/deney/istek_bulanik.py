#!/usr/bin/env python3
"""`standart/istek`: rastgele istekler ve (çoğu bozuk) yanıtlar; sanal makine = yerel = bu dosyadaki model.

  python3 sinav/deney/istek_bulanik.py <adet> <tohum>      (IS=4: yan yana süreç)
  python3 sinav/deney/istek_bulanik.py <adet> <tohum> --windows   program gerçek Windows'ta koşar (`windows_sina.py`nin makinesi, `windows_kopru.rs`):
      yarısı derlenen program, yarısı `entobi.exe`; kök sertifika Windows'un kendi listesine konur

Sınama sunucusu yanıtı rastgele parçalarla, arada bekleyerek yollar; ortasında keser, susar ya da bağlantıyı koparır. Karşılaştırılan:
durum, adres, başlıklar, gövde ya da hatanın türü; ayrıca sunucunun gördüğü isteklerin kendisi (yönlendirmelerde giriş bilgisi dahil).
Adreslerin üçte biri `https`tir: aynı kapı ilk bayta bakıp Python `ssl` ile konuşur. Sertifikası sınamanın kendi kökünden ve yalnız `SERTIFIKALI` adlar içindir;
kök, kutunun içinde işletim sisteminin listesinin yerine konur. Kapanış bildirimi olmadan kesilen şifreli yanıt, gövdesi belirsizse yarım sayılır.
"""
import gzip
import os
import random
import re
import socket
import ssl
import struct
import subprocess
import sys
import tempfile
import threading
import time
import zlib
from concurrent.futures import ThreadPoolExecutor

KOK = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ENTOBI = os.environ.get("ENTOBI", os.path.join(KOK, "target/release/entobi"))
SINIR = 65536
KOK_LISTESI = os.path.realpath("/etc/ssl/certs/ca-certificates.crt")

PROGRAM = r'''
kullan standart/istek
kullan standart/özet

fonksiyon tür(h: istek.İstekHatası) -> metin
    döndür eşle h
        istek.İstekHatası.AdresYanlış(_, _) => "AdresYanlış"
        istek.İstekHatası.Ulaşılamadı(_) => "Ulaşılamadı"
        istek.İstekHatası.SüreDoldu(_) => "SüreDoldu"
        istek.İstekHatası.YanıtBozuk(_, _) => "YanıtBozuk"
        istek.İstekHatası.ÇokBüyük(_, _) => "ÇokBüyük"
        istek.İstekHatası.ÇokYönlendirme(_) => "ÇokYönlendirme"
        yoksa => "?"
    son
son

fonksiyon koş(i: istek.İstek) -> metin
    sabit y = istek.yap(i) yakala h => döndür "HATA {tür(h)}\t{h.mesaj()}"
    değişken b: dizi<metin> = []
    her ad, değer y.başlıklar içinde
        b.ekle(özet.onaltılı("{ad}={değer}".baytlar()))
    son
    döndür "{y.durum}\t{y.adres}\t{b.birleştir(",")}\t{özet.onaltılı(y.gövde)}"
son

döngü
    sabit s = oku()
    eğer s == yok veya s == "" ise
        dur
    son
    sabit p = s.böl("\t")
    değişken b: harita<metin, metin> = [:]
    sabit başlar = p[5].böl("\u{1}")
    her x başlar içinde
        sabit k = x.bul("=") ?? 0
        b[x.parça(0, k)] = x.parça(k + 1, x.uzunluk())
    son
    sabit gövde = dene özet.onaltılıOku(p[6])
    yaz(koş(istek.İstek(p[0], p[1], b, gövde, dene p[2].tam(), dene p[3].tam(), dene p[4].tam())))
son
'''

# ---------------------------------------------------------------- model


class Eksik(Exception):
    """Bayt bitti, yanıt bitmedi."""


class Hata(Exception):
    pass


class Disari(Exception):
    """İstek sınama sunucusundan başka yere gidecek; vaka kullanılmaz."""


def adres_mi(ad):
    try:
        socket.inet_pton(socket.AF_INET6 if ":" in ad else socket.AF_INET, ad)
        return True
    except OSError:
        return False


def ag_adi(ad):
    if ad.endswith("."):
        ad = ad[:-1]
    r = []
    for p in ad.split("."):
        p = re.sub("[A-Z]", lambda m: m[0].lower(), p).replace("İ", "i").lower()
        if not p.isascii():
            p = "xn--" + p.encode("punycode").decode()
        if not re.fullmatch("[a-z0-9_-]{1,63}", p):
            raise Hata("AdresYanlış")
        r.append(p)
    if r[-1].isdigit() or len(".".join(r)) > 253:
        raise Hata("AdresYanlış")
    return ".".join(r)


def kodla(m):
    return "".join("%%%02X" % b if b <= 32 or b >= 127 or chr(b) in '"<>^`{|}' else chr(b) for b in m.encode())


def noktasiz(yol):
    """RFC 3986 §5.2.4; `%2e` de noktadır."""
    p = yol.replace("\\", "/").split("/")[1:]
    r = []
    for i, x in enumerate(p):
        n = re.sub("%2[eE]", ".", x)
        if n == "..":
            r = r[:-1]
        if n in (".", ".."):
            if i == len(p) - 1:
                r.append("")
        else:
            r.append(x)
    return "/" + "/".join(r)


def coz(m, taban=None):
    """(güvenli, ad, kapı, yol); `taban`: göreli adresin tabanı."""
    m = m.split("#")[0]
    s = re.match(r"([^:/?#]*):", m)
    if not s and taban is None:
        raise Hata("AdresYanlış")
    if not s and not m.startswith("//"):
        g, ad, kapi, eski = taban
        eski = eski.split("?")[0]
        yol, _, sorgu = m.partition("?")
        sorgu = "?" + sorgu if "?" in m else ""
        if not m:
            return taban
        if not yol:
            yol = eski
        elif not yol.startswith("/"):
            yol = eski.rsplit("/", 1)[0] + "/" + yol
        return g, ad, kapi, kodla(noktasiz(yol) + sorgu)
    sema = re.sub("[A-Z]", lambda x: x[0].lower(), s[1]) if s else ("https" if taban[0] else "http")
    kalan = m[s.end():] if s else m
    if sema not in ("http", "https") or not kalan.startswith("//"):
        raise Hata("AdresYanlış")
    konak = re.match(r"[^/?#\\]*", kalan[2:])[0]
    kalan = kalan[2 + len(konak):]
    yol, _, sorgu = kalan.partition("?")
    sorgu = "?" + sorgu if "?" in kalan else ""
    k = re.fullmatch(r"(\[[^\]]*\]|[^:\[@]*)(?::([0-9]{0,5}))?", konak)
    if not k:
        raise Hata("AdresYanlış")
    kapi = int(k[2]) if k[2] else (443 if sema == "https" else 80)
    if not 1 <= kapi <= 65535:
        raise Hata("AdresYanlış")
    ad = k[1]
    if ad.startswith("["):
        ad = ad[1:-1].lower()
        if ":" not in ad or not adres_mi(ad):
            raise Hata("AdresYanlış")
    elif not adres_mi(ad):
        ad = ag_adi(ad)
    return sema == "https", ad, kapi, kodla(noktasiz(yol or "/") + sorgu)


def konak_yaz(a):
    ad = f"[{a[1]}]" if ":" in a[1] else a[1]
    return ad if a[2] == (443 if a[0] else 80) else f"{ad}:{a[2]}"


def adres_yaz(a):
    return ("https://" if a[0] else "http://") + konak_yaz(a) + a[3]


class Bayt:
    def __init__(self, v):
        self.v, self.i = v, 0

    def satir(self, pay):
        """Satır ve kalan pay."""
        j = self.v.find(b"\n", self.i)
        if (j < 0 and len(self.v) - self.i > pay) or j - self.i + 1 > pay:
            raise Hata("YanıtBozuk")
        if j < 0:
            raise Eksik
        s = self.v[self.i : j]
        pay -= j + 1 - self.i
        self.i = j + 1
        return (s[:-1] if s.endswith(b"\r") else s), pay

    def al(self, n):
        if len(self.v) - self.i < n:
            raise Eksik
        self.i += n
        return self.v[self.i - n : self.i]


def bas_oku(b, pay):
    s, pay = b.satir(pay)
    m = re.fullmatch(rb"HTTP/1\.[0-9] ([1-9][0-9]{2})( .*)?", s, re.S)
    if not m:
        raise Hata("YanıtBozuk")
    h = {}
    while True:
        s, pay = b.satir(pay)
        if not s:
            return int(m[1]), h, pay
        x = re.fullmatch(rb"([!#$%&'*+.^_`|~0-9A-Za-z-]+):[ \t]*(.*?)[ \t]*", s, re.S)
        if not x or b"\0" in x[2] or b"\r" in x[2]:
            raise Hata("YanıtBozuk")
        ad = x[1].decode().lower()
        try:
            d = x[2].decode()
        except UnicodeDecodeError:
            d = "".join(chr(c) if not 0x80 <= c < 0xA0 else bytes([c]).decode("cp1252", "replace").replace("\ufffd", chr(c)) for c in x[2])
        h[ad] = h[ad] + ("\n" if ad == "set-cookie" else ", ") + d if ad in h else d


def kucuk(m):
    return re.sub("[A-Z]", lambda x: x[0].lower(), m)


def yanit_coz(v, yontem, en_cok, acilsin, bitti):
    """(durum, başlıklar, gövde). `bitti`: sunucu sonunda kapatıyor (yoksa susuyor)."""
    b = Bayt(v)
    pay = SINIR
    while True:
        durum, h, pay = bas_oku(b, pay)
        if durum == 101:
            raise Hata("YanıtBozuk")
        if durum >= 200:
            break
    if yontem == "HEAD" or durum in (204, 304):
        return durum, h, b""
    if "transfer-encoding" in h:
        if "content-length" in h or kucuk(h["transfer-encoding"]) != "chunked":
            raise Hata("YanıtBozuk")
        g = b""
        while True:
            s, _ = b.satir(4096)
            s = s.split(b";")[0].strip(b" \t")
            if not re.fullmatch(rb"[0-9a-fA-F]{1,15}", s):
                raise Hata("YanıtBozuk")
            n = int(s, 16)
            if n == 0:
                break
            if len(g) + n > en_cok:
                raise Hata("ÇokBüyük")
            g += b.al(n)
            if b.satir(2)[0]:
                raise Hata("YanıtBozuk")
        while True:
            s, pay = b.satir(pay)
            if not s:
                break
    elif "content-length" in h:
        ns = [x.strip(" \t") for x in h["content-length"].split(",")]
        if any(not re.fullmatch("[0-9]{1,15}", x) for x in ns) or len({int(x) for x in ns}) != 1:
            raise Hata("YanıtBozuk")
        if int(ns[0]) > en_cok:
            raise Hata("ÇokBüyük")
        g = b.al(int(ns[0]))
    else:
        g = v[b.i :]
        if len(g) > en_cok:
            raise Hata("ÇokBüyük")
        if not bitti:
            raise Eksik
    if acilsin and g and kucuk(h.get("content-encoding", "")) in ("gzip", "x-gzip"):
        r, kalan = b"", g
        try:
            while kalan:
                d = zlib.decompressobj(31)
                r += d.decompress(kalan, en_cok - len(r) + 1) + (d.flush() if d.eof else b"")
                if len(r) > en_cok:
                    raise Hata("ÇokBüyük")
                if not d.eof:
                    raise Hata("YanıtBozuk")
                kalan = d.unused_data
        except zlib.error:
            raise Hata("YanıtBozuk") from None
        g = r
    return durum, h, g


# Sertifikadaki adlar; 127.0.0.2, 0:0::1 dışındaki sınama adları.
SERTIFIKALI = {"127.0.0.1", "::1", "0:0::1", "localhost", "xn--ay-xka.localhost", "a_b-c.localhost"}


def model(vaka):
    """(beklenen çıktı satırının başı, beklenen istekler)"""
    istekler = []
    yontem, h, govde = vaka["yontem"], {kucuk(k): d for k, d in vaka["basliklar"]}, vaka["govde"]
    acilsin = "accept-encoding" not in h
    try:
        a = coz(vaka["adres"])
        for k in range(vaka["yon"] + 1 if vaka["yon"] else 1):
            if a[2] not in vaka["kapilar"] or not re.fullmatch(r"127\.0\.0\.[12]|::1|0:0::1|(.*\.)?localhost", a[1]):
                raise Disari
            g = {"host": konak_yaz(a), "user-agent": "entobi", "accept": "*/*", "connection": "close"}
            if acilsin:
                g["accept-encoding"] = "gzip"
            g |= h
            if govde or yontem in ("POST", "PUT", "PATCH"):
                g["content-length"] = str(len(govde))
            istekler.append((f"{yontem} {a[3]} HTTP/1.1", sorted(g.items()), govde))
            if a[0] and a[1] not in SERTIFIKALI:
                istekler.pop()
                raise Hata("Ulaşılamadı")
            y = vaka["yanitlar"][k]
            kes = a[0] and y["kes"] and y["son"] == "kapat"
            if y["son"] == "kopar":
                raise Hata("Ulaşılamadı")
            try:
                durum, bas, g = yanit_coz(y["veri"], yontem, vaka["enCok"], acilsin, y["son"] == "kapat" and not kes)
            except Eksik:
                if kes:
                    raise Hata("Ulaşılamadı") from None
                raise Hata("YanıtBozuk" if y["son"] == "kapat" else "SüreDoldu") from None
            if not vaka["yon"] or "location" not in bas or durum not in (301, 302, 303, 307, 308):
                b = ",".join(sorted(f"{x}={d}".encode().hex() for x, d in bas.items()))
                return f"{durum}\t{adres_yaz(a)}\t{b}\t{g.hex()}", istekler
            if k == vaka["yon"]:
                raise Hata("ÇokYönlendirme")
            yeni = coz(bas["location"], a)
            if a[0] and not yeni[0]:
                raise Hata("YanıtBozuk")
            if yeni[:3] != a[:3]:
                h = {x: d for x, d in h.items() if x not in ("authorization", "cookie", "proxy-authorization", "host")}
            if (durum == 303 and yontem != "HEAD") or (durum in (301, 302) and yontem == "POST"):
                yontem, govde = "GET", b""
                h = {x: d for x, d in h.items() if x not in ("content-type", "content-encoding", "content-language", "content-location")}
            a = yeni
    except Hata as e:
        return f"HATA {e}", istekler


# ---------------------------------------------------------------- üretici


def govde_uret(r):
    n = r.choice([0, 1, 5, 40, 300, r.randrange(3000), r.randrange(200000) if r.random() < 0.1 else 9])
    return r.choice([bytes(r.randrange(256) for _ in range(n)), (b"merhaba " * (n // 8 + 1))[:n]])


def yanit_uret(r, kapilar, hop):
    """Yanıtın baytları; `düzgün` ise gövdesi de bilinir."""
    g = govde_uret(r)
    durum = r.choice([200, 200, 200, 200, 201, 404, 500, 204, 304, 206])
    h = []
    ad = lambda s: r.choice([s, s.lower(), s.upper()])
    ayrac = lambda: r.choice([": ", ":", ":  ", ":\t"])
    if hop:
        durum = r.choice([301, 302, 303, 307, 308])
        h.append(("Location", yer_uret(r, kapilar)))
    bosluksuz = durum in (204, 304)
    veri = g
    if r.random() < 0.3:
        veri = r.choice([gzip.compress(g, r.randrange(1, 10)), gzip.compress(g), gzip.compress(g[:3]) + gzip.compress(g[3:])])
        h.append(("Content-Encoding", r.choice(["gzip", "GZIP", "x-gzip"])))
        if r.random() < 0.15 and veri:
            i = r.randrange(len(veri))
            veri = veri[:i] + bytes([veri[i] ^ 1 << r.randrange(8)]) + veri[i + 1 :]
            g = None
    bicim = r.choice(["boy", "boy", "parça", "parça", "kapan"])
    if bicim == "boy":
        h.append(("Content-Length", r.choice([str(len(veri))] * 5 + [f"0{len(veri)}", f"{len(veri)}, {len(veri)}"])))
    elif bicim == "parça":
        h.append(("Transfer-Encoding", r.choice(["chunked", "chunked", "Chunked"])))
        p, i = b"", 0
        while i < len(veri):
            n = min(r.choice([1, 7, 100, 5000, 100000]), len(veri) - i)
            n = max(n, len(veri) // 40 + 1)
            n = min(n, len(veri) - i)
            p += r.choice([b"%x", b"%X", b"00%x"]) % n + r.choice([b"", b"", b";a=b", b" "]) + b"\r\n" + veri[i : i + n] + b"\r\n"
            i += n
        veri = p + b"0\r\n" + r.choice([b"", b"", b"X-Ek: 1\r\n"]) + b"\r\n"
    for _ in range(r.randrange(4)):
        h.append((r.choice(["X-Bir", "X-Bir", "Set-Cookie", "Vary", "Content-Type"]), r.choice(["", "a", "a b\tc", "çay", "x=1; y=2"])))
    r.shuffle(h)
    satir = r.choice([b"\r\n"] * 6 + [b"\n"])
    bas = r.choice([b"HTTP/1.1 %d OK", b"HTTP/1.1 %d OK", b"HTTP/1.0 %d Tamam", b"HTTP/1.1 %d", b"HTTP/1.1 %d "]) % durum + satir
    for k, d in h:
        bas += ad(k).encode() + ayrac().encode() + d.encode(r.choice(["utf8", "utf8", "latin5"]), "replace") + r.choice([b"", b"", b" ", b"\t"]) + satir
    on = b"".join(r.choice([b"HTTP/1.1 100 Continue\r\n\r\n", b"HTTP/1.1 103 Early\r\nLink: a\r\n\r\n"]) for _ in range(r.choice([0] * 8 + [1, 2])))
    return on + bas + satir + (b"" if bosluksuz else veri), (b"" if bosluksuz else g), bicim


def yer_uret(r, kapilar):
    kapi = r.choice(kapilar)
    p = lambda: r.choice(["a", "b", ".", "..", "%2e", "%2E.", "", "çay", "x y", "a:b", "ş%20", "{}", "...", "b;c", "\\", "a\\..\\c"])
    yol = "/".join(p() for _ in range(r.randrange(1, 6)))
    sorgu = r.choice(["", "", "?", "?a=1&b=ç", "?x/../y", "?a?b", "#p", "?q#z", "#a?b/.."])
    k = r.random()
    if k < 0.3:
        return "/" + yol.lstrip("/") + sorgu
    if k < 0.55:
        return (yol.lstrip("/") if not re.match("[^/?#]*:", yol) else "./" + yol) + sorgu
    if k < 0.6:
        return sorgu
    konak = r.choice(
        ["127.0.0.1", "127.0.0.2", "localhost", "LOCALHOST", "Çay.localhost", "İĞNE.Localhost", "[::1]", "a_b-c.localhost.", "[0:0::1]"]
    )
    if k < 0.93:
        return r.choice(["http:", "HTTP:", "https:", "HTTPS:", "", ""]) + f"//{konak}:{kapi}" + r.choice(["", "/" + yol]) + sorgu
    return r.choice(
        ["https://127.0.0.1/", "ftp://a/", "http:/a", "http://", "http://a@127.0.0.1/", "http://[::1/", "http://a b/", "http://1.2.3/",
         "http://127.0.0.1:0/", "http://127.0.0.1:70000/", "http://[1.2.3.4]/", "x:y", "http://a..b/", "http://127.0.0.1:8x/", "http://a!b/"]
    )  # fmt: skip


def boz(r, v):
    v = bytearray(v)
    k = r.random()
    if k < 0.06:  # durum satırı
        v[r.randrange(14)] = r.choice(b"0159aH/. ")
        return bytes(v)
    if k < 0.12:  # boş kalan sayı: "Content-Length: ", öbek boyu
        yerler = [m.span(1) for m in re.finditer(rb"(?:: |\r\n)([0-9a-fA-F]+)(?=[\r;])", v)]
        if yerler:
            i, j = r.choice(yerler)
            del v[i:j]
            return bytes(v)
    for _ in range(r.choice([1, 1, 2])):
        son = v.find(b"\r\n\r\n") + 4 if r.random() < 0.8 else len(v)
        i = r.randrange(max(1, min(son, len(v))))
        k = r.randrange(5)
        if k == 0:
            v[i : i + 1] = bytes([r.choice(b"\0\r\n :,;0fZ\x80\t")])
        elif k == 1:
            del v[i : i + r.choice([1, 2, 5])]
        elif k == 2:
            v[i:i] = r.choice([b"\r\n", b" ", b"0", b"Content-Length: 5\r\n", b"Transfer-Encoding: chunked\r\n", b"\n x", b"HTTP/1.1 200 OK\r\n"])
        elif k == 3:
            for eski, yeni in r.sample([(b"Content-Length", b"Content-Length: 3\r\nContent-Length"), (b"chunked", b"gzip, chunked"), (b"HTTP/1.1", b"HTTP/2"),
                                        (b"\r\n\r\n", b"\r\nX: " + b"a" * r.choice([100, 65300, 65536, 70000]) + b"\r\n\r\n"), (b": ", b" : ")], 2):  # fmt: skip
                v = bytearray(bytes(v).replace(eski, yeni, 1))
        else:
            del v[i:]
    return bytes(v)


def vaka_uret(r, no, kapilar):
    kapi = kapilar[0]
    yon = r.choice([5, 5, 5, 0, 1, 2])
    zincir = r.choice([0, 0, 0, 1, 1, 2, 3, 6])
    yanitlar = []
    for k in range(7):
        v, g, bicim = yanit_uret(r, kapilar, k < zincir)
        duzgun = r.random() < 0.6
        if not duzgun:
            v = boz(r, v)
        son = r.choice(["kapat"] * 8 + ["sus", "sus"]) if r.random() < 0.985 else "kopar"
        if duzgun and son == "sus" and bicim == "kapan":
            son = "kapat"
        yanitlar.append({"veri": v, "son": son, "govde": g if duzgun else None, "tohum": r.random(), "kes": r.random() < 0.3})
    b = [("X-No", str(no))]
    for ad, d in [("Authorization", "Bearer gizli"), ("Cookie", "a=1"), ("User-Agent", "sınama/1"), ("Accept", "text/html"), ("Host", "baska.site"),
                  ("Content-Type", "application/json"), ("Accept-Encoding", "identity"), ("X-Türü".replace("ü", "u"), "çok güzel\ttamam")]:  # fmt: skip
        if r.random() < 0.15:
            b.append((r.choice([ad, ad.lower()]), d))
    r.shuffle(b)
    yontem = r.choice(["GET", "GET", "GET", "POST", "PUT", "HEAD", "DELETE", "SOR"])
    sema = r.choice(["http", "http", "https"])
    yol = yer_uret(r, kapilar) if r.random() < 0.5 else f"{sema}://127.0.0.1:{kapi}/a/b?c"
    v = {
        "adres": yol if "://" in yol else f"{sema}://127.0.0.1:{kapi}/" + yol,
        "yontem": yontem,
        "govde": govde_uret(r) if yontem in ("POST", "PUT") or r.random() < 0.05 else b"",
        "basliklar": b,
        "yon": yon,
        "enCok": r.choice([10**8] * 5 + [0, 10, 300, 2999]),
        "yanitlar": yanitlar,
        "kapilar": kapilar,
    }
    try:
        v["beklenen"], v["istekler"] = model(v)
    except Disari:
        return vaka_uret(r, no, kapilar)
    # Yanıtı gelmeyecek istek az beklesin; öbürleri doluluktan etkilenmesin.
    v["sure"] = (1500 if yol.lower().startswith("https") or sema == "https" else 200) if v["beklenen"] == "HATA SüreDoldu" else 30000
    return v


# ---------------------------------------------------------------- sunucu


class Sunucu:
    def __init__(self, sertifika):
        self.ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.ctx.load_cert_chain(sertifika)
        # Üç kapı: yönlendirme yalnız kapıyı değiştirebilsin.
        self.kapilar, self.uclar = [], []
        while len(self.kapilar) < 3:
            ilk = socket.create_server(("127.0.0.1", 0), backlog=64)
            k = ilk.getsockname()[1]
            try:
                self.uclar += [ilk, socket.create_server(("127.0.0.2", k)), socket.create_server(("::1", k), family=socket.AF_INET6)]
                self.kapilar.append(k)
            except OSError:
                ilk.close()
        self.vakalar, self.gorulen = {}, {}
        for u in self.uclar:
            threading.Thread(target=self.dinle, args=(u,), daemon=True).start()

    def dinle(self, u):
        while True:
            try:
                s, _ = u.accept()
            except OSError:
                return
            threading.Thread(target=self.karsila, args=(s,), daemon=True).start()

    def karsila(self, s):
        s.settimeout(40)
        try:
            guvenli = s.recv(1, socket.MSG_PEEK) == b"\x16"
            if guvenli:
                s = self.ctx.wrap_socket(s, server_side=True)
            v = b""
            while b"\r\n\r\n" not in v:
                p = s.recv(65536)
                if not p:
                    return
                v += p
            bas, govde = v.split(b"\r\n\r\n", 1)
            satirlar = bas.decode().split("\r\n")
            h = [tuple(x.split(": ", 1)) for x in satirlar[1:]]
            sozluk = {k.lower(): d for k, d in h}
            while len(govde) < int(sozluk.get("content-length", 0)):
                govde += s.recv(65536)
            no = int(sozluk["x-no"])
            k = self.gorulen.setdefault(no, [])
            k.append((satirlar[0], sorted(h), govde))
            y = self.vakalar[no]["yanitlar"][min(len(k) - 1, 6)]
            r = random.Random(y["tohum"])
            if y["son"] == "kopar":
                if "--windows" in sys.argv:
                    # Sıfırlamayı köprü yapar (`windows_kopru.rs`, `RESET`); şifrelenmeden yazılır.
                    os.write(s.fileno(), b"\0KOPAR")
                    s.recv(1)
                    return
                s.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))
                return
            s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
            veri, i, parca = y["veri"], 0, 0
            while i < len(veri):
                n = r.choice([1, 2, 10, 1000, 70000]) if parca < 12 else 10**9
                s.sendall(veri[i : i + n])
                i, parca = i + n, parca + 1
                if r.random() < 0.2:
                    time.sleep(0.001)
            if y["son"] == "sus":
                s.recv(1)
            elif guvenli and not y["kes"]:
                s.unwrap()
            else:
                s.shutdown(socket.SHUT_WR)
                while s.recv(65536):
                    pass
        except OSError:
            pass
        finally:
            s.close()


def duzle(satir):
    p = satir.split("\t")
    if p[0].startswith("HATA"):
        return p[0]
    p[2] = ",".join(sorted(p[2].split(",")))
    return "\t".join(p)


def girdi(vakalar):
    return "".join(
        "\t".join([v["adres"], v["yontem"], str(v["sure"]), str(v["enCok"]), str(v["yon"]), "\x01".join(f"{k}={d.replace(chr(9), ' ')}" for k, d in v["basliklar"]), v["govde"].hex()]) + "\n"
        for v in vakalar
    )  # fmt: skip


def kos(ad, komut, vakalar, sunucu):
    sunucu.gorulen = {}
    o = subprocess.run(komut, input=girdi(vakalar), capture_output=True, text=True, timeout=600)
    return kiyasla(ad, o.returncode, o.stdout, o.stderr, vakalar, sunucu)


def kiyasla(ad, kod, cikti, hata, vakalar, sunucu):
    c = cikti.split("\n")[:-1]
    fark = []
    if kod or len(c) != len(vakalar):
        fark.append(f"{ad}: çıkış {kod}, {len(c)}/{len(vakalar)} satır; duran: {vakalar[min(len(c), len(vakalar) - 1)]}\n{hata[-600:]}")
    for v, x in zip(vakalar, c):
        no = int(dict(v["basliklar"])["X-No"])
        if duzle(x) != v["beklenen"]:
            fark.append(f"{ad} {no} {v['adres']!r} {v['yontem']}\n  entobi: {x[:400]}\n  model:  {v['beklenen'][:400]}\n  yanıtlar: {[y['veri'][:300] for y in v['yanitlar'][:len(v['istekler'])]]}")
        elif sunucu.gorulen.get(no, []) != v["istekler"]:
            fark.append(f"{ad} {no} istek farklı\n  görülen: {str(sunucu.gorulen.get(no))[:600]}\n  model:   {str(v['istekler'])[:600]}")
    return c, fark


def sertifika_kur(d):
    """Sınamanın kökü ve sunucusu; kök, kutudaki kök listesinin yerine geçer."""
    from sertifika_bulanik import Halka, dt, x509
    from cryptography.hazmat.primitives.serialization import Encoding, NoEncryption, PrivateFormat
    import ipaddress

    r = random.Random(1)
    kok, sun = Halka(r, "Sınama Kökü", True), Halka(r, "Sunucu", False)
    for h in (kok, sun):
        h.bas, h.bit, h.eku = dt.datetime.now() - dt.timedelta(days=2), dt.datetime.now() + dt.timedelta(days=2), None
    sun.san = [x509.IPAddress(ipaddress.ip_address(a)) if adres_mi(a) else x509.DNSName(a) for a in sorted(SERTIFIKALI - {"0:0::1"})]
    with open(os.path.join(d, "sunucu.pem"), "wb") as f:
        f.write(sun.key.private_bytes(Encoding.PEM, PrivateFormat.PKCS8, NoEncryption()) + sun.kur(kok).public_bytes(Encoding.PEM))
    with open(KOK_LISTESI, "wb") as f:
        f.write(kok.kur(kok).public_bytes(Encoding.PEM))


def vakalar_kur(is_no, adet, tohum, d):
    r = random.Random(f"{tohum}-{is_no}")
    s = Sunucu(os.path.join(d, "sunucu.pem"))
    vakalar = [vaka_uret(r, i, s.kapilar) for i in range(adet)]
    for v in vakalar:
        # Sekme girdinin ayracıdır; modelde de boşluktur.
        v["basliklar"] = [(k, x.replace("\t", " ")) for k, x in v["basliklar"]]
        v["istekler"] = [(a, [(k, x.replace("\t", " ")) for k, x in h], g) for a, h, g in v["istekler"]]
        y = v["yanitlar"][len(v["istekler"]) - 1] if v["istekler"] else None
        # Bozulmamış yanıtın gövdesi üreticiden de bilinir: modelin kendisini denetler.
        if y and y["govde"] is not None and y["son"] != "kopar" and v["yontem"] != "HEAD" and not v["beklenen"].startswith("HATA"):
            if "accept-encoding" not in {k.lower() for k, _ in v["basliklar"]}:
                assert v["beklenen"].split("\t")[3] == y["govde"].hex(), v
    s.vakalar = dict(enumerate(vakalar))
    return s, vakalar


def turler(vakalar):
    tur = {}
    for v in vakalar:
        k = v["beklenen"].split("\t")[0]
        guvenli = sum(1 for _, h, _ in v["istekler"][:1] if v["adres"].lower().startswith("https"))
        tur["(https)"] = tur.get("(https)", 0) + guvenli
        tur[k if k.startswith("HATA") else "yanıt"] = tur.get(k if k.startswith("HATA") else "yanıt", 0) + 1
    return tur


def windowsta(adet, tohum, d):
    import windows_sina as w

    subprocess.run([ENTOBI, "derle", f"{d}/p.ent", "--hedef", "windows", "-o", f"{d}/p"], check=True, capture_output=True, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
    der = ssl.PEM_cert_to_DER_cert(open(KOK_LISTESI).read())
    oku = lambda y: open(y, "rb").read()
    dosyalar = {"kopru.exe": w.yardimci("windows_kopru"), "p.exe": oku(f"{d}/p.exe"), "p.ent": oku(f"{d}/p.ent"), "entobi.exe": oku(w.EXE), "kok.der": der}
    isler = []
    for i, program in enumerate(["p.exe", "entobi.exe p.ent"]):
        s, vakalar = vakalar_kur(i, adet // 2, tohum, d)
        dosyalar[f"girdi{i}.txt"] = girdi(vakalar).encode()
        isler.append((program, f"kopru.exe --istemci {','.join(map(str, s.kapilar))} kok.der girdi{i}.txt {program}", s, vakalar))
    sonuc = w.windowsta([k for _, k, _, _ in isler], dosyalar, 900, True, None)
    out = []
    for program, k, s, vakalar in isler:
        kod, cikti = sonuc.get(k, (-1, ""))
        out.append((kiyasla(f"windows {program}", kod, cikti, cikti, vakalar, s)[1], turler(vakalar)))
    return out


def obek(is_no, adet, tohum, d):
    s, vakalar = vakalar_kur(is_no, adet, tohum, d)
    a, f1 = kos("sanal makine", [ENTOBI, os.path.join(d, "p.ent")], vakalar, s)
    b, f2 = kos("yerel", [os.path.join(d, "p")], vakalar, s)
    f3 = [f"iletiler farklı:\n  {x}\n  {y}" for x, y in zip(a, b) if x.startswith("HATA") and x != y]
    return f1 + f2 + f3, turler(vakalar)


def main():
    if "--icerde" not in sys.argv:
        # Ağı olmayan kutu: yanlış bir adres gerçek internete sorulmasın.
        with tempfile.NamedTemporaryFile() as kok:
            kutu = ["bwrap", "--bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--bind", kok.name, KOK_LISTESI, "--dev-bind-try", "/dev/kvm", "/dev/kvm", "--unshare-net", "--unshare-pid", "--die-with-parent"]
            return subprocess.run(kutu + [sys.executable, os.path.abspath(__file__), *sys.argv[1:], "--icerde"]).returncode
    adet, tohum = int(sys.argv[1]), sys.argv[2]
    isci = int(os.environ.get("IS", 4))
    t = time.time()
    with tempfile.TemporaryDirectory() as d:
        sertifika_kur(d)
        with open(os.path.join(d, "p.ent"), "w") as f:
            f.write(PROGRAM)
        if "--windows" in sys.argv:
            s = windowsta(adet, tohum, d)
        else:
            subprocess.run([ENTOBI, "derle", os.path.join(d, "p.ent"), "-o", os.path.join(d, "p")], check=True, capture_output=True)
            with ThreadPoolExecutor(isci) as h:
                s = list(h.map(lambda i: obek(i, adet // isci, tohum, d), range(isci)))
    farklar = [x for f, _ in s for x in f]
    tur = {}
    for _, x in s:
        for k, n in x.items():
            tur[k] = tur.get(k, 0) + n
    for x in farklar[:4]:
        print("✗", x)
    print(f"tohum {tohum}: {sum(n for k, n in tur.items() if k != '(https)')} istek ({', '.join(f'{k}: {n}' for k, n in sorted(tur.items()))}), {len(farklar)} fark, {time.time() - t:.1f} sn")
    return bool(farklar)


if __name__ == "__main__":
    sys.exit(main())
