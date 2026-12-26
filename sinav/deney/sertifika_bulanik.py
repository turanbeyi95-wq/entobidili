#!/usr/bin/env python3
"""Sertifika zinciri denetimi (öneri 020, `standart/ic/sertifika.ent`) ↔ Python modeli ve `openssl verify`; sanal makine = yerel.

  python3 sinav/deney/sertifika_bulanik.py 400 <tohum>

Her vaka: kurallara uygun bir zincir (kök, 0–3 ara, sunucu) kurulur, çoğuna bir ya da iki kusur eklenir (`KUSURLAR`); kusursuz olan kabul, kusurlu olan red edilmelidir.
Aynı zincir `openssl verify`a da sorulur; bilerek ayrıldığımız yerler `OPENSSL_ESNEK` içindedir. Ayrıca:
- bozuk: zincirin baytları rastgele bozulur; program çökmez, imzalı bir baytı değişen zincir kabul edilmez.
- yapı: sunucu sertifikasının yazımı bozulup yeniden imzalanır; imzası doğru olduğu için onu yalnız yapı denetimi durdurabilir (`yapi`).
- kökler: bu bilgisayarın bütün kök sertifikaları okunur, alanları `cryptography`ninkilerle aynıdır.
"""

import datetime as dt
import ipaddress
import os
import random
import subprocess
import sys
import tempfile
import time
import warnings
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.asymmetric import ec, ed25519, padding, rsa
from cryptography.hazmat.primitives.serialization import Encoding
from cryptography.x509.oid import ExtendedKeyUsageOID as EKU
from cryptography.x509.oid import NameOID, ObjectIdentifier

from guvenli_bulanik import ENTOBI, ic_kopyala

warnings.filterwarnings("ignore")

SURUCU = r'''kullan "sertifika"
kullan standart/özet
fonksiyon ham(m: metin) -> dizi<bayt>
    döndür özet.onaltılıOku(m) yakala h => panik(h.mesaj())
son
döngü
    sabit satır = oku()
    eğer satır == yok ise
        dur
    son
    sabit p = satır.böl(" ")
    eğer p[0] == "oku" ise
        eşle sertifika.sertifikaOku(ham(p[1]))
            Tamam(c) => yaz(c.başlangıç, c.bitiş, c.verebilir, c.enUzunYol, c.adlar.uzunluk(), c.sayısallar.uzunluk(), özet.onaltılı(c.konu), özet.onaltılı(c.veren), c.kullanım)
            Hatalı(h) => yaz("hata: {h.mesaj()}")
        son
        devam
    son
    değişken z: dizi<dizi<bayt>> = []
    her x p[5].böl(",") içinde
        z.ekle(ham(x))
    son
    sabit kökler = dene dosyaOku(p[1])
    eşle sertifika.zinciriDenetle(z, kökler, eğer p[2] == "-" ise "" yoksa p[2] son, ham(p[3]), p[4].tam() yakala _ => 0)
        Tamam(_a) => yaz("tamam")
        Hatalı(h) => yaz("hata: {h.mesaj()}")
    son
son
'''
SIMDI = dt.datetime(2026, 12, 26, 12, 0, 0)
GUN = dt.timedelta(days=1)
B = {256: hashes.SHA256(), 384: hashes.SHA384(), 512: hashes.SHA512()}
KU = dict(digital_signature=False, content_commitment=False, key_encipherment=False, data_encipherment=False, key_agreement=False,
          key_cert_sign=False, crl_sign=False, encipher_only=False, decipher_only=False)
ANAHTAR = {}


def anahtar(r, tur=None):
    tur = tur or r.choice(["p256", "p256", "p384", "rsa2048"])
    havuz = ANAHTAR.setdefault(tur, [])
    if len(havuz) < 8:
        havuz.append({"p256": lambda: ec.generate_private_key(ec.SECP256R1()), "p384": lambda: ec.generate_private_key(ec.SECP384R1()),
                      "p521": lambda: ec.generate_private_key(ec.SECP521R1()), "ed": ed25519.Ed25519PrivateKey.generate,
                      "rsa2048": lambda: rsa.generate_private_key(65537, 2048), "rsa1024": lambda: rsa.generate_private_key(65537, 1024)}[tur]())
        return havuz[-1]
    return r.choice(havuz)


def isim(cn, **k):
    a = [x509.NameAttribute(NameOID.COUNTRY_NAME, "TR"), x509.NameAttribute(NameOID.ORGANIZATION_NAME, k.get("o", "Sınama Kurumu"))]
    return x509.Name(a + [x509.NameAttribute(NameOID.COMMON_NAME, cn)])


class Halka:
    """Sertifikanın bütün alanları; kusurlar bunları değiştirir, sonra `kur` üretir."""

    def __init__(self, r, cn, ca):
        self.cn, self.ca, self.key = cn, ca, anahtar(r)
        self.konu, self.veren = isim(cn), None
        self.bas, self.bit = SIMDI - r.choice([1, 100, 20000]) * GUN, SIMDI + r.choice([1, 300, 20000]) * GUN
        self.bc = (True, None) if ca else r.choice([None, (False, None)])
        self.ku = r.choice([["key_cert_sign", "crl_sign"], ["key_cert_sign", "digital_signature"], None]) if ca else r.choice([["digital_signature"], ["digital_signature", "key_encipherment"], None])
        self.eku = r.choice([None, None, [EKU.SERVER_AUTH], [EKU.CLIENT_AUTH, EKU.SERVER_AUTH]])
        self.san, self.kisit, self.ekler = [], None, []
        self.hash = B[r.choice([256, 384, 512])]
        self.imzaci = None  # None: üstteki halkanın anahtarı

    def kur(self, ust):
        k = ust.key if self.imzaci is None else self.imzaci
        b = (x509.CertificateBuilder().subject_name(self.konu).issuer_name(self.veren or ust.konu).public_key(self.key.public_key())
             .serial_number(x509.random_serial_number()).not_valid_before(self.bas).not_valid_after(self.bit))
        if self.bc:
            b = b.add_extension(x509.BasicConstraints(*self.bc), critical=True)
        if self.ku is not None:
            b = b.add_extension(x509.KeyUsage(**{**KU, **{a: True for a in self.ku}}), critical=True)
        if self.eku:
            b = b.add_extension(x509.ExtendedKeyUsage(self.eku), critical=False)
        if self.san:
            b = b.add_extension(x509.SubjectAlternativeName(self.san), critical=False)
        if self.kisit:
            b = b.add_extension(x509.NameConstraints(*self.kisit), critical=True)
        b = b.add_extension(x509.SubjectKeyIdentifier.from_public_key(self.key.public_key()), critical=False)
        for e, z in self.ekler:
            b = b.add_extension(e, critical=z)
        return b.sign(k, None if isinstance(k, ed25519.Ed25519PrivateKey) else self.hash)


BILINMEYEN = x509.UnrecognizedExtension(ObjectIdentifier("1.2.3.4.5"), b"\x05\x00")
dns, ipn = x509.DNSName, lambda a: x509.IPAddress(ipaddress.ip_address(a))
agn = lambda a: x509.IPAddress(ipaddress.ip_network(a))


# Kusur: (kök, aralar, sunucu, durum, r) → değiştirir; uygulanamıyorsa None verir, etkisizse False (zincir geçerli kalır).
def k_ad(k, a, s, d, r):
    s.san = [dns(r.choice(["baska.com", "x" + d["ad"], "alt." + d["ad"], "*." + d["ad"]]))]


def k_yildiz_iki(k, a, s, d, r):
    if d["ip"]:
        return None
    s.san, d["ad"] = [dns("*.ornek.com")], r.choice(["a.b.ornek.com", "ornek.com", ".ornek.com"])


def k_yildiz_tld(k, a, s, d, r):
    if d["ip"]:
        return None
    s.san, d["ad"] = [dns("*.com")], "ornek.com"


def k_sanyok(k, a, s, d, r):
    s.san, s.konu = [], isim(d["ad"])


def k_gecmis(k, a, s, d, r):
    x = r.choice([k, *a, s])
    x.bas, x.bit = SIMDI - 50 * GUN, SIMDI - dt.timedelta(seconds=r.choice([1, 100000]))


def k_gelecek(k, a, s, d, r):
    x = r.choice([k, *a, s])
    x.bas = SIMDI + dt.timedelta(seconds=r.choice([1, 100000]))
    x.bit = max(x.bit, SIMDI + 2 * GUN)


def k_sinir(k, a, s, d, r):
    x = r.choice([k, *a, s])
    if r.random() < 0.5:
        x.bas = SIMDI
    else:
        x.bit = SIMDI
    return False


def k_ca_degil(k, a, s, d, r):
    if not a:
        return None
    r.choice(a).bc = r.choice([None, (False, None)])


def k_ku(k, a, s, d, r):
    r.choice([k, *a]).ku = ["crl_sign", "digital_signature"]


def k_ku_sunucu(k, a, s, d, r):
    s.ku = ["key_encipherment"]


def k_eku(k, a, s, d, r):
    r.choice([*a, s]).eku = [r.choice([EKU.CLIENT_AUTH, EKU.ANY_EXTENDED_KEY_USAGE])]


def k_yol(k, a, s, d, r):
    h = [k, *a]
    i = r.randrange(len(h))
    alt = len(a) - i
    if alt == 0:
        h[i].bc = (True, 0)
        return False
    h[i].bc = (True, r.randrange(alt))


def k_yol_tam(k, a, s, d, r):
    h = [k, *a]
    i = r.randrange(len(h))
    h[i].bc = (True, len(a) - i)
    return False


def k_imzaci(k, a, s, d, r):
    r.choice([*a, s]).imzaci = ec.generate_private_key(ec.SECP256R1())


def k_veren(k, a, s, d, r):
    r.choice([*a, s]).veren = isim("Başka")


def k_bilinmeyen(k, a, s, d, r):
    r.choice([k, *a, s]).ekler.append((BILINMEYEN, True))


def k_bilinmeyen_onemsiz(k, a, s, d, r):
    r.choice([k, *a, s]).ekler.append((x509.UnrecognizedExtension(ObjectIdentifier("1.2.3.4.6"), b"\x05\x00"), False))
    return False


def k_anahtar(k, a, s, d, r):
    r.choice([k, *a]).key = anahtar(r, r.choice(["rsa1024", "p521", "ed"]))


def k_eksik_ara(k, a, s, d, r):
    if not a:
        return None
    d["atla"] = r.randrange(len(a))


def k_kok_yok(k, a, s, d, r):
    d["kokyok"] = True


def kisit(iyi):
    def f(k, a, s, d, r):
        h = r.choice([k, *a])
        if iyi:
            s.san = s.san[-1:]  # kısıt bütün adlara uygulanır
        if d["ip"]:
            ag, dis = ("10.0.0.0/8", "11.0.0.0/8") if ":" not in d["ad"] else ("fd00::/16", "fe00::/16")
            h.kisit = r.choice([([agn(ag)], None), (None, [agn(dis)])] if iyi else [([agn(dis)], None), (None, [agn(ag)]), ([agn(ag)], [agn(ag)])])
        else:
            ust = d["ad"].split(".", 1)[1]
            i = [([dns(ust)], None), ([dns("baska.org"), dns(ust.upper())], None), (None, [dns("baska.org")]), ([dns("com")], [dns("x." + ust)] if "*" not in str(s.san) else None),
                 ([x509.DirectoryName(x509.Name(list(isim("x"))[:2]))], None), ([dns(ust)], [agn("0.0.0.0/0")])]
            o = [([dns("baska.org")], None), (None, [dns(ust)]), ([dns("com")], [dns(ust)]), ([dns("k" + ust)], None), (None, [dns("com")]),
                 ([x509.DirectoryName(x509.Name(list(isim("x", o="Başka Kurum"))[:2]))], None), ([dns("a.b." + ust)], None)]
            h.kisit = r.choice(i if iyi else o)
        return False if iyi else None if h is None else True

    f.__name__ = "k_kisit_" + ("iyi" if iyi else "kotu")
    return f


KUSURLAR = [k_ad, k_yildiz_iki, k_yildiz_tld, k_sanyok, k_gecmis, k_gelecek, k_sinir, k_ca_degil, k_ku, k_ku_sunucu, k_eku, k_yol, k_yol_tam, k_imzaci, k_veren, k_bilinmeyen,
            k_bilinmeyen_onemsiz, k_anahtar, k_eksik_ara, k_kok_yok, kisit(True), kisit(True), kisit(False), kisit(False)]
# openssl'in kabul edip bizim etmediklerimiz: kısa ve başka türden anahtar (OpenSSL destekler), TLS 1.3 için imza izni, SAN'sız ad, `*.com`, CA'nın amacı.
OPENSSL_ESNEK = {"k_anahtar", "k_ku_sunucu", "k_sanyok", "k_yildiz_tld", "k_kok_yok"}


def vaka(r, no, kl):
    while True:
        kok = Halka(r, f"Kök {no}", True)
        kok.eku = None
        aralar = [Halka(r, f"Ara {no}.{i}", True) for i in range(r.choice([0, 1, 1, 1, 2, 2, 3]))]
        s = Halka(r, "Sunucu", False)
        d = {"ip": r.random() < 0.2}
        if d["ip"]:
            d["ad"] = r.choice(["10.1.2.3", "fd00::5"])
            s.san = [ipn(d["ad"])]
        else:
            d["ad"] = r.choice(["www.ornek.com", "a.b.ornek.com"])
            s.san = r.choice([[dns(d["ad"])], [dns("*." + d["ad"].split(".", 1)[1])], [dns("bir.org"), ipn("10.9.9.9"), dns(d["ad"].upper())]])
        adlar, gecerli = [], True
        for f in r.sample(KUSURLAR, r.choice([0, 1, 1, 1, 1, 2])):
            onceki = d["ad"]
            c = f(kok, aralar, s, d, r)
            if c is None and f.__name__ in ("k_yildiz_iki", "k_yildiz_tld", "k_ca_degil", "k_eksik_ara", "k_imzaci") and (
                (f.__name__[2:8] == "yildiz" and d["ad"] == onceki) or (f.__name__ in ("k_ca_degil", "k_eksik_ara") and not aralar)):
                break
            adlar.append(f.__name__)
            gecerli = gecerli and c is False
        else:
            if len(adlar) == 2 and any(a.startswith("k_kisit") for a in adlar) and any(a in ("k_ad", "k_yildiz_iki", "k_yildiz_tld", "k_sanyok", "k_kisit_iyi", "k_kisit_kotu") for a in adlar if a != "k_kisit_iyi" or adlar.count(a) > 1):
                continue
            if adlar.count("k_yol") + adlar.count("k_yol_tam") + adlar.count("k_ca_degil") > 1:
                continue
            break
    ust, certs = kok, []
    kc = kok.kur(kok)
    for h in [*aralar, s]:
        certs.append(h.kur(ust))
        ust = h
    aracert = certs[:-1]
    if "atla" in d:
        del aracert[d["atla"]]
    if r.random() < 0.3:
        r.shuffle(aracert)
        aracert += r.sample(aracert, min(1, len(aracert)))
    d["ustkey"] = (aralar[-1] if aralar else kok).key
    gurultu = Halka(r, "Gürültü", True)
    kokler = [gurultu.kur(gurultu)] + ([] if d.get("kokyok") else [kc])
    r.shuffle(kokler)
    if r.random() < 0.3:
        aracert.append(kc)
    kf = Path(kl, f"k{no}.pem")
    kf.write_bytes(b"".join(b"# a\n" + c.public_bytes(Encoding.PEM) for c in kokler))
    ip = ipaddress.ip_address(d["ad"]).packed.hex() if d["ip"] else ""
    zincir = [certs[-1], *aracert]
    return d, adlar, gecerli, kf, ip, zincir


# ---- yazımı bozup yeniden imzalama: ağaç [etiket, içerik ya da çocuklar]; boyu yanlış yazılacak öğenin üçüncü değeri vardır
def coz(b):
    r, i = [], 0
    while i < len(b):
        e, n, i = b[i], b[i + 1], i + 2
        if n >= 128:
            n, i = int.from_bytes(b[i : i + n - 128], "big"), i + n - 128
        r.append([e, coz(b[i : i + n]) if e & 0x20 else b[i : i + n]])
        i += n
    return r


def yaz(o):
    v = o[1] if isinstance(o[1], (bytes, bytearray)) else b"".join(map(yaz, o[1]))
    n = len(v)
    boy = bytes([n]) if n < 128 else (lambda x: bytes([128 + len(x)]) + x)(n.to_bytes((n.bit_length() + 7) // 8, "big"))
    if len(o) > 2:
        boy = b"\x81" + boy if n < 128 else bytes([boy[0] + 1, 0]) + boy[1:]
    return bytes([o[0]]) + boy + bytes(v)


EC_IMZA = [0x30, [[6, bytes.fromhex("2a8648ce3d040302")]]]
RSA_IMZA = [0x30, [[6, bytes.fromhex("2a864886f70d01010b")], [5, b""]]]


def yapi(r, cert, key):
    """(ad, yeniden imzalanmış baytlar, geçerli mi)"""
    kok = coz(cert.public_bytes(Encoding.DER))[0]
    tbs = kok[1][0]
    a = tbs[1]
    ecmi = isinstance(key, ec.EllipticCurvePrivateKey)
    if not isinstance(key, (ec.EllipticCurvePrivateKey, rsa.RSAPrivateKey)):
        return None
    a[2] = kok[1][1] = EC_IMZA if ecmi else RSA_IMZA
    ad = r.choice(["olduğu gibi", "numaralar", "boy", "tarih ayracı", "tarih rakamı", "ek eksik", "ek fazla", "ek türü", "anahtar boş", "anahtar türü", "imza türü", "imza", "imza"])
    gecerli = ad in ("olduğu gibi", "numaralar")
    ekler = a[-1][1][0][1]
    if ad == "numaralar":
        a[7:7] = r.choice([[[0x81, b"\0\1"]], [[0x82, b"\0\2"]], [[0x81, b"\0\1"], [0x82, b"\0\2"]]])
    elif ad == "boy":
        r.choice([tbs, a[1], a[3], a[4], a[6], a[6][1][1], a[-1], ekler[0], a[4][1][0]]).append(True)
    elif ad.startswith("tarih"):
        z = a[4][1][r.randrange(2)]
        v = bytearray(z[1])
        if ad == "tarih ayracı":
            v[-1] = ord(r.choice("+z0"))
        else:
            v[r.randrange(len(v) - 1)] = ord(r.choice("/:"))
        z[1] = bytes(v)
    elif ad == "ek eksik":
        r.choice(ekler)[1] = [[4, b"\5\0"]] if r.random() < 0.5 else [[6, b"\x2a\3"]]
    elif ad == "ek fazla":
        ekler.append([0x30, [[6, b"\x2a\3"], [1, b"\xff"], [4, b""], [4, b""]]])
    elif ad == "ek türü":
        r.choice(ekler)[0] = 0x31
    elif ad == "anahtar boş":
        a[6][1][1] = r.choice([[3, b""], [4, a[6][1][1][1]], [3, b"\1" + a[6][1][1][1][1:]]])
    elif ad == "anahtar türü":
        a[6][1][0][0] = 0x31
    elif ad == "imza türü":
        # Anahtar RSA iken EC (ya da tersi) imzası olduğu söyleniyor.
        a[2] = kok[1][1] = RSA_IMZA if ecmi else EC_IMZA
    veri = yaz(tbs)
    imza = key.sign(veri, ec.ECDSA(hashes.SHA256())) if ecmi else key.sign(veri, padding.PKCS1v15(), hashes.SHA256())
    if ad == "imza":
        if ecmi:
            s = coz(imza)[0]
            x = r.randrange(6)
            if x == 0:
                s[1][r.randrange(2)][1] = b"\0" + s[1][0][1]
            elif x == 1:
                s[1].append([2, b"\1"])
            elif x == 2:
                s[1][0][0] = 4
            elif x == 3:
                s[0] = 0x31
            elif x == 4:
                # Eksi yazılmış sayı: baştaki sıfır atılmış.
                k = next((q for q in s[1] if q[1][0] == 0), None)
                if k is None:
                    return None
                k[1] = k[1][1:]
            imza = yaz(s) + (b"\0" if x == 5 else b"")
        else:
            imza = r.choice([imza + b"\0", b"\0" + imza, imza[:-1]])
    kok[1][2] = [3, b"\0" + imza]
    return ad, yaz(kok), gecerli


def openssl(kl, d, kf, zincir):
    Path(kl, "s.pem").write_bytes(zincir[0].public_bytes(Encoding.PEM))
    Path(kl, "a.pem").write_bytes(b"".join(c.public_bytes(Encoding.PEM) for c in zincir[1:]) or b"\n")
    k = ["openssl", "verify", "-CAfile", str(kf), "-no-CApath", "-no-CAstore", "-attime", str(int(SIMDI.replace(tzinfo=dt.timezone.utc).timestamp())),
         "-purpose", "sslserver", "-verify_ip" if d["ip"] else "-verify_hostname", d["ad"]]
    if len(zincir) > 1:
        k += ["-untrusted", str(Path(kl, "a.pem"))]
    c = subprocess.run([*k, str(Path(kl, "s.pem"))], capture_output=True, text=True)
    return c.returncode == 0, c.stderr


def main():
    adet, tohum = int(sys.argv[1]) if len(sys.argv) > 1 else 400, int(sys.argv[2]) if len(sys.argv) > 2 else 1
    r = random.Random(tohum)
    ts = int(SIMDI.replace(tzinfo=dt.timezone.utc).timestamp())
    fark, girdi, beklenen, say = 0, [], [], {}
    with tempfile.TemporaryDirectory() as kl:
        for no in range(adet):
            d, adlar, gecerli, kf, ip, zincir = vaka(r, no, kl)
            os_, neden = openssl(kl, d, kf, zincir)
            # OpenSSL noktayla başlayan adı "bütün alt adlar" diye okur; ad olarak geçersizdir.
            if os_ != gecerli and not (os_ and (OPENSSL_ESNEK & set(adlar) or d["ad"].startswith("."))):
                fark += 1
                print(f"MODEL ≠ openssl: vaka {no} {adlar} {d} model {gecerli}\n{neden}")
            ham = [c.public_bytes(Encoding.DER) for c in zincir]
            satir = lambda h: f"zincir {kf} {'-' if ip else d['ad']} {ip} {ts} {','.join(x.hex() for x in h)}"
            girdi.append(satir(ham))
            beklenen.append("tamam" if gecerli else "hata")
            for a in adlar or ["kusursuz"]:
                say[a] = say.get(a, 0) + 1
            for _ in range(3 if gecerli else 0):
                if y := yapi(r, zincir[0], d["ustkey"]):
                    girdi.append(satir([y[1], *ham[1:]]))
                    beklenen.append("tamam" if y[2] else "hata")
                    say["yapı: " + y[0]] = say.get("yapı: " + y[0], 0) + 1
            for _ in range(3):
                h = [bytearray(x) for x in ham]
                i = r.choice([0, r.randrange(len(h))])
                x = h[i]
                s = r.randrange(4)
                if s < 2:
                    x[r.randrange(len(x))] ^= 1 << r.randrange(8)
                elif s == 2:
                    p = r.randrange(len(x))
                    del x[p : p + r.choice([1, 5, 1000])]
                else:
                    p = r.randrange(len(x))
                    x[p:p] = r.randbytes(r.choice([1, 2]))
                girdi.append(satir(h))
                beklenen.append("hata" if i == 0 or not gecerli else "?")
        for c in x509.load_pem_x509_certificates(Path("/etc/ssl/certs/ca-certificates.crt").read_bytes()):
            e = {x.oid.dotted_string: x.value for x in c.extensions}
            bc, san, ku = e.get("2.5.29.19"), e.get("2.5.29.17"), e.get("2.5.29.15")
            kb = 255 if ku is None else sum(128 >> i for i, a in enumerate(list(KU)[:8]) if (getattr(ku, a) if i < 7 else ku.key_agreement and ku.encipher_only))
            al = lambda t: len(san.get_values_for_type(t)) if san else 0
            girdi.append(f"oku {c.public_bytes(Encoding.DER).hex()}")
            beklenen.append(" ".join(map(str, [int(c.not_valid_before_utc.timestamp()), int(c.not_valid_after_utc.timestamp()), "doğru" if bc and bc.ca else "yanlış",
                                               1000 if bc is None or bc.path_length is None else bc.path_length, al(x509.DNSName), al(x509.IPAddress),
                                               c.subject.public_bytes().hex(), c.issuer.public_bytes().hex(), kb])))
        ic_kopyala(kl)
        Path(kl, "s.ent").write_text(SURUCU, encoding="utf-8")
        subprocess.run([ENTOBI, "derle", "s.ent", "-o", "s"], cwd=kl, check=True, stderr=subprocess.DEVNULL)
        sonuc = {}
        for ad, k in (("yerel", ["./s"]), ("sanal makine", [ENTOBI, "s.ent"])):
            t = time.time()
            c = subprocess.run(k, cwd=kl, input="\n".join(girdi) + "\n", capture_output=True, text=True, timeout=900)
            sonuc[ad] = (c.stdout + c.stderr).split("\n")
            print(f"{ad}: {time.time() - t:.1f} sn")
        for i, (g, b) in enumerate(zip(girdi, beklenen)):
            y, v = ((sonuc[a] + [""] * len(girdi))[i] for a in ("yerel", "sanal makine"))
            tamam = y == b if g.startswith("oku") or b == "tamam" else y.startswith("hata: ") if b == "hata" else y == "tamam" or y.startswith("hata: ")
            if y != v or not tamam:
                fark += 1
                if fark <= 8:
                    print(f"FARK satır {i} beklenen {b[:300]}\n  yerel {y[:300]}\n  sanal {v[:300]}\n  {g[:160]}")
        nedenler = {}
        for y in sonuc["yerel"]:
            if y.startswith("hata: "):
                n = y.split("'")[2] if y.count("'") >= 2 else y[6:].split("(")[0]
                nedenler[n.strip()] = nedenler.get(n.strip(), 0) + 1
    print(nedenler)
    print(f"tohum {tohum}: {adet} zincir, {len(girdi)} satır {say}, {fark} fark")
    return 1 if fark else 0


if __name__ == "__main__":
    sys.exit(main())
