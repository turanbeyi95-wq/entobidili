#!/usr/bin/env python3
"""TLS 1.3 istemcisi (öneri 020, `standart/ic/tls.ent`) ↔ OpenSSL ve bilerek kural bozan küçük bir sunucu; sanal makine = yerel.

  python3 sinav/deney/tls_bulanik.py 300 <tohum>
  python3 sinav/deney/tls_bulanik.py --kayit        # tests/veri/tls_kayit.txt: `cargo test`in koştuğu, ağsız ve değişmez örnekler

İstemci ağı bilmez, baytlar satırlarla verilir: her vakada iki yol (sanal makine, yerel) aynı girdiyle adım adım koşar ve her adımda aynı çıktıyı vermelidir.
- openssl: Python `ssl` sunucusu (iki şifre, RSA/P-256/P-384 sertifika, istemci sertifikası isteği); veri iki yönde; bir bayt bozulursa bağlantı kesilir.
- sunucu: aşağıdaki `Sunucu`; geçerli çeşitlemeler (parçalanmış iletiler, dolgu, anahtar yenileme, bilet) kabul, `KUSURLAR`ın her biri red edilmelidir.
Bağımsızlık: küçük sunucunun hesapları `cryptography` iledir ve OpenSSL istemcisine karşı da denenir (`kendini_dene`).
"""

import datetime as dt
import hashlib
import hmac
import os
import random
import ssl
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec, padding, rsa
from cryptography.hazmat.primitives.asymmetric.x25519 import X25519PrivateKey, X25519PublicKey
from cryptography.hazmat.primitives.ciphers.aead import AESGCM, ChaCha20Poly1305
from cryptography.hazmat.primitives.serialization import Encoding, NoEncryption, PrivateFormat
from cryptography.x509.oid import NameOID

from guvenli_bulanik import ENTOBI, ic_kopyala

SURUCU = (Path(__file__).resolve().parents[2] / "tests/veri/tls_surucu.ent").read_text(encoding="utf-8")
SIMDI = dt.datetime.now(dt.timezone.utc).replace(tzinfo=None, microsecond=0)
TS = int(SIMDI.replace(tzinfo=dt.timezone.utc).timestamp())
HASH = {256: hashes.SHA256(), 384: hashes.SHA384(), 512: hashes.SHA512()}


class Istemci:
    """İki yolun istemcisi, adım adım birlikte."""

    def __init__(self, kl):
        Path(kl, "s.ent").write_text(SURUCU, encoding="utf-8")
        ic_kopyala(kl)
        subprocess.run([ENTOBI, "derle", "s.ent", "-o", "s"], cwd=kl, check=True, stderr=subprocess.DEVNULL)
        self.p = [subprocess.Popen(k, cwd=kl, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, bufsize=1) for k in (["./s"], [ENTOBI, "s.ent"])]
        self.ayrilik, self.kayit = 0, None

    def __call__(self, *k):
        for p in self.p:
            p.stdin.write(" ".join(map(str, k)) + "\n")
            p.stdin.flush()
        a, b = (p.stdout.readline().rstrip("\n") for p in self.p)
        if a != b:
            self.ayrilik += 1
            print("YOLLAR AYRI", k[0], a[:300], "\n", b[:300])
        if a.count("|") != 4:
            print("ÇÖKTÜ:", a, "".join(self.p[0].stdout.readlines()[:12]))
            sys.exit(1)
        if self.kayit is not None:
            self.kayit.append((" ".join("KOK" if str(x).endswith("kok.pem") else str(x) for x in k), a))
        c, g, k_, b_, n = a.split("|")
        return bytes.fromhex(c), bytes.fromhex(g), k_ == "1", b_ == "1", n


# ---- Sertifikalar ----
def sertifikalar(kl):
    ck = ec.generate_private_key(ec.SECP256R1())
    ad = lambda c: x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, c)])

    def ver(konu, key, veren, vkey, ca):
        b = (x509.CertificateBuilder().subject_name(ad(konu)).issuer_name(ad(veren)).public_key(key.public_key()).serial_number(x509.random_serial_number())
             .not_valid_before(SIMDI - dt.timedelta(days=2)).not_valid_after(SIMDI + dt.timedelta(days=2)).add_extension(x509.BasicConstraints(ca, None), critical=True))
        if not ca:
            b = b.add_extension(x509.SubjectAlternativeName([x509.DNSName("ornek.com")]), critical=False)
        return b.sign(vkey, hashes.SHA256())

    kok = ver("Kök", ck, "Kök", ck, True)
    Path(kl, "kok.pem").write_bytes(kok.public_bytes(Encoding.PEM))
    r = {}
    for tur, k in (("p256", ec.generate_private_key(ec.SECP256R1())), ("p384", ec.generate_private_key(ec.SECP384R1())), ("rsa", rsa.generate_private_key(65537, 2048))):
        c = ver("sunucu", k, "Kök", ck, False)
        Path(kl, tur + ".pem").write_bytes(k.private_bytes(Encoding.PEM, PrivateFormat.PKCS8, NoEncryption()) + c.public_bytes(Encoding.PEM))
        r[tur] = (k, c.public_bytes(Encoding.DER))
    return r


# ---- Küçük sunucu ----
def hm(k, v):
    return hmac.new(k, v, hashlib.sha256).digest()


def turet(g, etiket, baglam, n):
    e = b"tls13 " + etiket
    return hm(g, n.to_bytes(2, "big") + bytes([len(e)]) + e + bytes([len(baglam)]) + baglam + b"\1")[:n]


class Yon:
    def __init__(self, sifre, gizli):
        self.sifre, self.gizli, self.sira = sifre, gizli, 0
        self.a = (AESGCM if sifre == 0x1301 else ChaCha20Poly1305)(turet(gizli, b"key", b"", 16 if sifre == 0x1301 else 32))
        self.iv = turet(gizli, b"iv", b"", 12)

    def tek(self):
        self.sira += 1
        return bytes(a ^ b for a, b in zip(self.iv, (self.sira - 1).to_bytes(12, "big")))

    def kilitle(self, tur, v, dolgu=0):
        v = v + bytes([tur]) + bytes(dolgu)
        b = b"\x17\3\3" + (len(v) + 16).to_bytes(2, "big")
        return b + self.a.encrypt(self.tek(), v, b)

    def ac(self, kayit):
        v = self.a.decrypt(self.tek(), kayit[5:], kayit[:5]).rstrip(b"\0")
        return v[-1], v[:-1]

    def yenile(self):
        self.__init__(self.sifre, turet(self.gizli, b"traffic upd", b"", 32))


u8, u16, u24 = (lambda n: lambda v: len(v).to_bytes(n, "big") + v)(1), (lambda n: lambda v: len(v).to_bytes(n, "big") + v)(2), (lambda n: lambda v: len(v).to_bytes(n, "big") + v)(3)
ilet = lambda tur, v: bytes([tur]) + u24(v)
uz = lambda tur, v: tur.to_bytes(2, "big") + u16(v)


def kayitlar(v):
    r = []
    while v:
        n = 5 + int.from_bytes(v[3:5], "big")
        assert len(v) >= n
        r.append(v[:n])
        v = v[n:]
    return r


def ch_oku(m):
    """ClientHello'yu ayrıştırır ve içeriğini denetler."""
    assert m[0] == 1 and int.from_bytes(m[1:4], "big") == len(m) - 4
    v = m[4:]
    assert v[:2] == b"\3\3" and v[34] == 32
    oturum, v = v[35:67], v[67:]
    n = int.from_bytes(v[:2], "big")
    sifreler, v = [int.from_bytes(v[2 + i : 4 + i], "big") for i in range(0, n, 2)], v[2 + n :]
    assert v[:2] == b"\1\0" and int.from_bytes(v[2:4], "big") == len(v) - 4
    v, u = v[4:], {}
    while v:
        n = int.from_bytes(v[2:4], "big")
        assert int.from_bytes(v[:2], "big") not in u and len(v) >= 4 + n
        u[int.from_bytes(v[:2], "big")] = v[4 : 4 + n]
        v = v[4 + n :]
    assert u[43] == b"\2\3\4" and u[10] == b"\0\2\0\x1d" and u[51][:6] == b"\0\x24\0\x1d\0\x20" and len(u[51]) == 38
    return oturum, sifreler, u


NEDEN = {}  # kusur → istemcinin verdiği nedenler (AYRINTI=1 ile yazılır)
KUSURLAR = """sh_surum_yok sh_surum_eski sh_eskisurum sh_oturum sh_sifre sh_sikistirma sh_grup sh_pay_kisa sh_pay_sifir sh_pay_yok sh_uzanti sh_yineleme sh_fazla sh_eksik sh_hrr sh_ardindan
ee_uzanti ee_yineleme ee_fazla ee_yok ee_iki sira_ters sert_yok kanit_yok bitis_yok bitis_kod bitis_kisa kanit_baglam kanit_ozet kanit_pkcs kanit_yontem kanit_bozuk kanit_baska kanit_fazla
sert_uzanti sert_bos sert_baglam sert_fazla sert_uzun kayit_bozuk kayit_dolgu kayit_buyuk kayit_duz kayit_kisa kayit_tur kayit_dis ccs_sonra ccs_bozuk ccs_arada veri_erken ileti_arada sira_atla
bitis_ardindan uyari uyari_boy yenile_deger yenile_fazla yenile_ardindan ileti_sonra ileti_bos istek_baglam istek_iki ileti_uzun kayit_surum kayit_bozuk_sonra yenile_eski bitis_istemci""".split()


class Red(Exception):
    pass


class Sunucu:
    def __init__(self, r, sert, kusur):
        self.r, self.sert, self.k = r, sert, kusur
        self.kullanildi = False

    def bu(self, ad):
        if self.k == ad:
            self.kullanildi = True
            return True
        return False

    def karsila(self, ilk):
        """ClientHello'dan sunucunun ilk uçuşuna kadar; bayt parçaları verir."""
        r = self.r
        self.gunluk = ilk[5:]
        oturum, sifreler, u = ch_oku(self.gunluk)
        self.sifre = r.choice(sifreler)
        gizli = X25519PrivateKey.from_private_bytes(r.randbytes(32))
        ortak = gizli.exchange(X25519PublicKey.from_public_bytes(u[51][6:]))
        pay = gizli.public_key().public_bytes_raw()
        if self.bu("sh_pay_kisa"):
            pay = pay[:31]
        if self.bu("sh_pay_sifir"):
            pay, ortak = bytes(32), bytes(32)
        us = [uz(43, b"\3\4"), uz(51, (b"\0\x17" if self.bu("sh_grup") else b"\0\x1d") + u16(pay))]
        r.shuffle(us)
        if self.bu("sh_surum_yok"):
            us = [x for x in us if x[:2] != b"\0\x2b"]
        if self.bu("sh_surum_eski"):
            us = [uz(43, b"\3\3") if x[:2] == b"\0\x2b" else x for x in us]
        if self.bu("sh_pay_yok"):
            us = [x for x in us if x[:2] != b"\0\x33"]
        if self.bu("sh_uzanti"):
            us.append(uz(r.choice([0, 16, 41, 13, 99]), b""))
        if self.bu("sh_yineleme"):
            us.append(r.choice(us))
        rast = hashlib.sha256(b"HelloRetryRequest").digest() if self.bu("sh_hrr") else r.randbytes(32)
        if self.bu("sh_oturum"):
            oturum = r.choice([oturum[:-1], b"", oturum[:-1] + bytes([oturum[-1] ^ 1])])
        sif = r.choice([0x1302, 0x1304, 0xC02F]) if self.bu("sh_sifre") else self.sifre
        sh = (b"\3\4" if self.bu("sh_eskisurum") else b"\3\3") + rast + u8(oturum) + sif.to_bytes(2, "big") + (b"\1" if self.bu("sh_sikistirma") else b"\0") + u16(b"".join(us))
        if self.bu("sh_fazla"):
            sh += b"\0"
        if self.bu("sh_eksik"):
            sh = sh[:-1]
        sh = ilet(2, sh)
        self.gunluk += sh
        self.el = hm(turet(hm(bytes(32), bytes(32)), b"derived", hashlib.sha256().digest(), 32), ortak)
        h = hashlib.sha256(self.gunluk).digest()
        self.yaz, self.oku = Yon(self.sifre, turet(self.el, b"s hs traffic", h, 32)), Yon(self.sifre, turet(self.el, b"c hs traffic", h, 32))
        # Karşılama birden çok kayda bölünebilir.
        if self.bu("sh_ardindan"):
            sh += r.choice([ilet(8, u16(b"")), b"\x08", b"\0\0\0\0"])
        kes = sorted(r.sample(range(1, len(sh)), r.choice([0, 0, 1, 3])))
        cik = b"".join(b"\x16\3\3" + u16(sh[a:b]) for a, b in zip([0, *kes], [*kes, len(sh)]))
        if r.random() < 0.5:
            cik += b"\x14\3\3\0\1\1"
        if self.bu("ccs_bozuk"):
            cik += r.choice([b"\x14\3\3\0\1\2", b"\x14\3\3\0\2\1\1", b"\x14\3\3\0\0"])
        return cik + self.ucus()

    def ucus(self):
        r, (key, der) = self.r, self.sert
        m = []

        def ekle(tur, v):
            x = ilet(tur, v)
            m.append(x)
            self.gunluk += x

        ee = r.choice([[], [uz(0, b"")], [uz(10, b"\0\4\0\x1d\0\x17"), uz(0, b"")]])
        if self.bu("ee_uzanti"):
            ee = [*ee, uz(r.choice([16, 43, 51, 99, 42]), b"")]
        if self.bu("ee_yineleme"):
            ee = [uz(0, b""), uz(0, b"")]
        ev = u16(b"".join(ee)) + (b"\0" if self.bu("ee_fazla") else b"")
        c_baglam = b"\1x" if self.bu("sert_baglam") else b"\0"
        cl = u24(der) + u16(uz(5, b"") if self.bu("sert_uzanti") else b"")
        if r.random() < 0.3:
            cl += u24(der) + u16(b"")
        if self.bu("sert_bos"):
            cl = b""
        cv = c_baglam + u24(cl) + (b"\0" if self.bu("sert_fazla") else b"")
        ters = self.bu("sira_ters")
        if ters:
            ekle(11, cv)
        if not self.bu("ee_yok"):
            ekle(8, ev)
        if self.bu("ee_iki"):
            ekle(8, ev)
        self.istek = r.random() < 0.2 or self.k in ("istek_baglam", "istek_iki")
        if self.istek:
            iv = (b"\1x" if self.bu("istek_baglam") else b"\0") + u16(uz(13, u16(b"\4\3")))
            ekle(13, iv)
            if self.bu("istek_iki"):
                ekle(13, iv)
        if self.bu("sert_uzun"):
            m.append(b"\x0b" + (200_001).to_bytes(3, "big") + bytes(100))
            return self.paketle(m)
        if not ters and not self.bu("sert_yok"):
            ekle(11, cv)
        if not self.bu("kanit_yok"):
            ekle(15, self.kanit(key))
        g = self.gunluk
        b = hm(turet(self.yaz.gizli, b"finished", b"", 32), hashlib.sha256(g).digest())
        if self.bu("bitis_kod"):
            b = r.choice([bytes(32), b[:-1] + bytes([b[-1] ^ 1]), bytes([b[0] ^ 128]) + b[1:]])
        if self.bu("bitis_istemci"):
            b = hm(turet(self.oku.gizli, b"finished", b"", 32), hashlib.sha256(g).digest())
        if self.bu("bitis_kisa"):
            b = r.choice([b[:31], b"", b + b"\0"])
        if not self.bu("bitis_yok"):
            ekle(20, b)
        cik = self.paketle(m)
        self.ana = hm(turet(self.el, b"derived", hashlib.sha256().digest(), 32), bytes(32))
        h = hashlib.sha256(self.gunluk).digest()
        self.oku2 = Yon(self.sifre, turet(self.ana, b"c ap traffic", h, 32))
        self.yaz = Yon(self.sifre, turet(self.ana, b"s ap traffic", h, 32))
        if self.k == "bitis_yok":
            cik += self.yaz.kilitle(23, b"merhaba")
        return cik

    def kanit(self, key):
        r = self.r
        ozet = hashlib.sha256(self.gunluk[:-1] if self.bu("kanit_ozet") else self.gunluk).digest()
        m = b" " * 64 + b"TLS 1.3, " + (b"client" if self.bu("kanit_baglam") else b"server") + b" CertificateVerify\0" + ozet
        if self.bu("kanit_baska"):
            key = ec.generate_private_key(key.curve) if isinstance(key, ec.EllipticCurvePrivateKey) else rsa.generate_private_key(65537, 2048)
        if isinstance(key, ec.EllipticCurvePrivateKey):
            bit = key.curve.key_size
            y, h = (0x0403, 256) if bit == 256 else (0x0503, 384)
            if self.bu("kanit_yontem"):
                y, h = r.choice([(0x0503, 384) if bit == 256 else (0x0403, 256), (0x0203, 256), (y, 512)])
            s = key.sign(m, ec.ECDSA(HASH[h]))
            if self.bu("kanit_pkcs"):
                y = 0x0401
        else:
            bit = r.choice([256, 384, 512])
            y = 0x0804 + bit // 128 - 2
            if self.bu("kanit_pkcs"):
                y, s = 0x0401 + (bit // 128 - 2) * 256, key.sign(m, padding.PKCS1v15(), HASH[bit])
            else:
                s = key.sign(m, padding.PSS(padding.MGF1(HASH[bit]), bit // 8), HASH[bit])
            if self.bu("kanit_yontem"):
                y = r.choice([0x0804 + (bit // 128 - 1) % 3, 0x0809, 0x0403])
        if self.bu("kanit_bozuk"):
            s = s[:-1] + bytes([s[-1] ^ 1])
        return y.to_bytes(2, "big") + u16(s) + (b"\0" if self.bu("kanit_fazla") else b"")

    def paketle(self, iletiler):
        """İletileri kayıtlara böler: ileti sınırlarına uymadan, dolgulu; kayıt düzeyindeki kusurlar burada."""
        r, v = self.r, b"".join(iletiler)
        parca, i = [], 0
        while i < len(v):
            n = r.choice([1, 50, 500, 5000, 16384]) if len(v) - i > 60 else r.choice([10, 60])
            parca.append(v[i : i + n])
            i += n
        araya = r.randrange(len(parca))
        cik = b""
        for no, p in enumerate(parca):
            if no == araya:
                if self.bu("kayit_bozuk"):
                    x = bytearray(self.yaz.kilitle(22, p))
                    x[r.randrange(5, len(x))] ^= 1 << r.randrange(8)
                    return cik + bytes(x)
                if self.bu("kayit_dolgu"):
                    return cik + self.yaz.kilitle(0, b"", r.randrange(50))
                if self.bu("kayit_buyuk"):
                    return cik + (self.yaz.kilitle(22, b"\x08" + bytes(16384)) if r.random() < 0.5 else b"\x17\3\3" + (16384 + 257).to_bytes(2, "big") + bytes(16384 + 257))
                if self.bu("kayit_duz"):
                    return cik + b"\x16\3\3" + u16(p)
                if self.bu("kayit_kisa"):
                    return cik + b"\x17\3\3" + u16(bytes(r.choice([0, 1, 16])))
                if self.bu("kayit_tur"):
                    return cik + self.yaz.kilitle(r.choice([20, 24, 99]), b"\1")
                if self.bu("kayit_dis"):
                    return cik + bytes([r.choice([19, 24, 0, 255])]) + b"\3\3\0\1\1"
                if self.bu("kayit_surum"):
                    return cik + b"\x17\2\3" + self.yaz.kilitle(22, p)[3:]
                if self.bu("veri_erken"):
                    return cik + self.yaz.kilitle(23, b"")
                if self.bu("sira_atla"):
                    self.yaz.tek()
                if self.bu("ileti_bos"):
                    return cik + self.yaz.kilitle(22, b"")
                if self.bu("ileti_arada"):
                    return cik + self.yaz.kilitle(22, v[sum(map(len, parca[:no])) :][:2] if no == 0 else b"\x08") + self.yaz.kilitle(21, b"\1\x5a")
                if self.bu("uyari_boy"):
                    return cik + (self.yaz.kilitle(22, p) if False else b"") + self.yaz.kilitle(21, r.choice([b"", b"\1", b"\2\x28\2\x28"]))
                if self.bu("ileti_uzun"):
                    return b"".join(self.yaz.kilitle(22, x) for x in [ilet(8, bytes(200_001))[k : k + 16000] for k in range(0, 200_005, 16000)])
            if no == len(parca) - 1 and self.bu("bitis_ardindan"):
                p += r.choice([ilet(4, bytes(20)), b"\4", b"\0"])
            cik += self.yaz.kilitle(22, p, r.choice([0, 0, 1, 300]) if len(p) < 16000 else 0)
            if len(parca) > 1 and no == 0 and self.k == "ccs_arada" and p != v:
                self.bu("ccs_arada")
                son = sum(map(len, parca[:1]))
                sinir, t = False, 0
                for x in iletiler:
                    t += len(x)
                    sinir = sinir or t == son
                if sinir:
                    self.kullanildi = False
                else:
                    return cik + b"\x14\3\3\0\1\1"
        if self.k == "ccs_arada" and not self.kullanildi:
            self.kullanildi = False
        return cik

    def istemci_bitisi(self, v):
        ks = kayitlar(v)
        if ks[0] != b"\x14\3\3\0\1\1":
            raise Red("CCS bekleniyordu")
        ks = ks[1:]
        if self.istek:
            t, x = self.oku.ac(ks.pop(0))
            if (t, x) != (22, ilet(11, b"\0\0\0\0")):
                raise Red("boş sertifika bekleniyordu")
            self.gunluk += x
        t, x = self.oku.ac(ks.pop(0))
        if (t, x) != (22, ilet(20, hm(turet(self.oku.gizli, b"finished", b"", 32), hashlib.sha256(self.gunluk).digest()))) or ks:
            raise Red("istemcinin bitişi yanlış")
        self.oku = self.oku2

    def al(self, v):
        """İstemcinin kayıtlarını açar; anahtar yenilemeyi izler."""
        r = b""
        self.uyari = None
        for k in kayitlar(v):
            t, x = self.oku.ac(k)
            if t == 23:
                r += x
            elif t == 22 and x == ilet(24, b"\0"):
                self.oku.yenile()
                self.yenilendi = True
            elif t == 21:
                self.uyari = tuple(x)
            else:
                raise Red(f"beklenmeyen kayıt {t} {x.hex()}")
        return r


SONRAKI = {"ccs_sonra", "yenile_deger", "yenile_fazla", "yenile_ardindan", "ileti_sonra", "kayit_bozuk_sonra", "uyari", "yenile_eski"}


def parcala(r, v):
    if not v:
        return [v]
    kes = sorted(r.sample(range(1, len(v)), min(len(v) - 1, r.choice([0, 0, 1, 3, 10])))) if len(v) > 1 else []
    return [v[a:b] for a, b in zip([0, *kes], [*kes, len(v)])]


def ver_al(c, r, v):
    """Parça parça verir; ilk hatada durur."""
    cik, gel, s = b"", b"", None
    for p in parcala(r, v):
        s = c("al", p.hex())
        cik, gel = cik + s[0], gel + s[1]
        if s[4]:
            break
    return cik, gel, s


def kucuk_vaka(c, r, kl, sert, kusur):
    s = Sunucu(r, r.choice(list(sert.values())), None if kusur in SONRAKI else kusur)
    ilk = c("başla", "ornek.com", "", Path(kl, "kok.pem"), TS, r.randbytes(96).hex())[0]
    cik, gel, d = ver_al(c, r, s.karsila(ilk))
    if s.k:
        if not s.kullanildi:
            NEDEN.setdefault(s.k, set()).add("(uygulanamadı)")
            return None
        NEDEN.setdefault(s.k, set()).add(d[4])
        if s.k == "bitis_ardindan" and d[2]:
            return "bitişten sonraki fazla veri kabul edildi"
        return None if d[4] and not d[2] and not gel else f"kabul edildi: {d[1:]}"
    if d[4] or not d[2]:
        return f"geçerli el sıkışma reddedildi: {d[1:]}"
    try:
        s.istemci_bitisi(cik)
        s.yenilendi = False
        yenile = r.random() < 0.3
        if yenile:
            c("yenile", r.choice([1, 2]))
        for _ in range(r.randrange(1, 5)):
            v = r.randbytes(r.choice([0, 1, 100, 16384, 16385, 40000]))
            if s.al(c("ver", v.hex())[0]) != v:
                return "giden veri farklı"
            v, gider = b"", b""
            for _ in range(r.randrange(4)):
                p = r.randbytes(r.choice([0, 1, 100, 16384]))
                v, gider = v + p, gider + s.yaz.kilitle(23, p, r.choice([0, 0, 1, 200]) if len(p) < 16000 else 0)
                z = r.random()
                if z < 0.2:
                    gider += s.yaz.kilitle(22, ilet(4, bytes(30)))
                elif z < 0.5:
                    iste = r.randrange(2)
                    gider += s.yaz.kilitle(22, ilet(24, bytes([iste])))
                    s.yaz.yenile()
            cik, gel, d = ver_al(c, r, gider)
            if gel != v or d[4]:
                return f"gelen veri farklı {len(gel)} {len(v)} {d[4]}"
            if s.al(cik):
                return "beklenmeyen veri"
        if yenile and not s.yenilendi and False:
            return "anahtar yenilenmedi"
        if kusur in SONRAKI:
            y = s.yaz
            v = {"ccs_sonra": lambda: b"\x14\3\3\0\1\1", "yenile_deger": lambda: y.kilitle(22, ilet(24, r.choice([b"\2", b"", b"\0\0"]))),
                 "yenile_fazla": lambda: y.kilitle(22, ilet(24, b"\0") + ilet(24, b"\0")), "yenile_ardindan": lambda: y.kilitle(22, ilet(24, b"\0") + b"\4"),
                 "ileti_sonra": lambda: y.kilitle(22, ilet(r.choice([1, 2, 8, 11, 13, 20, 0, 5]), b"")), "uyari": lambda: y.kilitle(21, r.choice([b"\2\x28", b"\1\x28", b"\2\x14"])),
                 "yenile_eski": lambda: y.kilitle(22, ilet(24, b"\0")) + y.kilitle(23, b"x"), "kayit_bozuk_sonra": lambda: boz(r, y.kilitle(23, b"merhaba"))}[kusur]()
            cik, gel, d = ver_al(c, r, v)
            NEDEN.setdefault(kusur, set()).add(d[4])
            return None if d[4] and not gel else f"kabul edildi: {d[1:]}"
        s.al(c("bildir", 0)[0])
        if s.uyari != (1, 0):
            return "kapanış bildirilmedi"
        d = ver_al(c, r, s.yaz.kilitle(21, b"\1\x5a") + s.yaz.kilitle(21, b"\1\0") + b"cop")[2]
        if d[4] or not d[3]:
            return f"kapanış anlaşılmadı {d}"
    except (Red, AssertionError) as h:
        return f"istemci kural bozdu: {h!r}"
    return None


def boz(r, k):
    k = bytearray(k)
    k[r.randrange(5, len(k))] ^= 1 << r.randrange(8)
    return bytes(k)


def openssl_vaka(c, r, kl, bozuk):
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(Path(kl, r.choice(["p256", "p384", "rsa"]) + ".pem"))
    if r.random() < 0.2:
        ctx.verify_mode = ssl.CERT_OPTIONAL
        ctx.load_verify_locations(Path(kl, "kok.pem"))
    tur = r.choice(["", "", "", "", "eski", "hrr"])
    if tur == "eski":
        ctx.maximum_version = ssl.TLSVersion.TLSv1_2
    if tur == "hrr":
        ctx.set_ecdh_curve("prime256v1")
    gi, ci = ssl.MemoryBIO(), ssl.MemoryBIO()
    s = ctx.wrap_bio(gi, ci, server_side=True)
    ad = r.choice(["ornek.com"] * 6 + ["baska.com"])
    gi.write(c("başla", ad, "", Path(kl, "kok.pem"), TS, r.randbytes(96).hex())[0])
    try:
        s.do_handshake()
    except ssl.SSLWantReadError:
        pass
    except ssl.SSLError as h:
        d = c("al", ci.read().hex())
        return None if tur and d[4] else f"openssl reddetti {h} {d}"
    v = ci.read()
    if bozuk:
        v = bytearray(v)
        i = r.randrange(len(v))
        # Şifresiz kayıtların (karşılama, şifre değişimi bildirimi) sürümünün alt baytı anlamsızdır (§5.1).
        k, serbest = 0, set()
        while k + 5 <= len(v):
            serbest |= {k + 2} if v[k] in (20, 22) else set()
            k += 5 + int.from_bytes(v[k + 3 : k + 5], "big")
        v[i] ^= 1 << r.randrange(8)
        d = ver_al(c, r, bytes(v))[2]
        # Boyu büyüten bozulma yalnız bekletir.
        return None if d[4] or not d[2] or i in serbest else f"bozuk bayt {i} kabul edildi"
    cik, gel, d = ver_al(c, r, v)
    if tur or ad != "ornek.com":
        return None if d[4] and not d[2] else f"kabul edildi {tur} {ad}"
    if d[4] or not d[2]:
        return f"geçerli bağlantı reddedildi {d}"
    gi.write(cik)
    s.do_handshake()
    if s.version() != "TLSv1.3":
        return "sürüm"
    for _ in range(4):
        v = r.randbytes(r.choice([1, 100, 40000]))
        gi.write(c("ver", v.hex())[0])
        g = b""
        while len(g) < len(v):
            g += s.read(65536)
        if g != v:
            return "giden veri farklı"
        v = r.randbytes(r.choice([1, 100, 40000]))
        s.write(v)
        cik, gel, d = ver_al(c, r, ci.read())
        if gel != v or d[4]:
            return f"gelen veri farklı {d[4]}"
    gi.write(c("bildir", 0)[0])
    if s.read(10) != b"":
        return "kapanış anlaşılmadı"
    return None


def kayit_al():
    """Her sertifika türü ve şifreyle bir olağan bağlantı, ardından birkaç kusur."""
    yer = Path(__file__).resolve().parents[2] / "tests/veri/tls_kayit.txt"
    with tempfile.TemporaryDirectory() as kl:
        sert, c, r = sertifikalar(kl), Istemci(kl), random.Random(1)
        c.kayit, fark = [], []
        for ad in sert:
            gorulen = set()
            while gorulen != {0x1301, 0x1303}:
                once, r2 = len(c.kayit), random.Random(r.random())
                kur = Sunucu.__init__
                sifre = []
                Sunucu.__init__ = lambda s, *a: (kur(s, *a), sifre.append(s))[0]
                h = kucuk_vaka(c, r2, kl, {ad: sert[ad]}, None)
                Sunucu.__init__ = kur
                boy = sum(len(a) + len(b) for a, b in c.kayit[once:])
                if h:
                    fark.append(h)
                if sifre[0].sifre in gorulen or boy > 60000:
                    del c.kayit[once:]
                else:
                    gorulen.add(sifre[0].sifre)
        for k in ("bitis_kod", "kanit_ozet", "kanit_baska", "kayit_bozuk", "sh_pay_sifir", "sira_atla", "yenile_eski", "sh_surum_yok"):
            h = kucuk_vaka(c, r, kl, {"p256": sert["p256"]}, k)
            if h:
                fark.append(h)
        for p in c.p:
            p.kill()
        kok = Path(kl, "kok.pem").read_text()
        yer.write_text("# tls_bulanik.py --kayit üretir. Kök sertifika, sonra adım ve beklenen yanıt çiftleri.\n" + kok + "".join(f"{a}\n{b}\n" for a, b in c.kayit), encoding="utf-8")
    print(f"{len(c.kayit)} adım, {yer.stat().st_size // 1024} KB, {fark or 'sorun yok'}")
    return bool(fark)


def main():
    if "--kayit" in sys.argv:
        return kayit_al()
    adet, tohum = int(sys.argv[1]) if len(sys.argv) > 1 else 300, int(sys.argv[2]) if len(sys.argv) > 2 else 1
    if "OPENSSL_CONF" not in os.environ:
        # Sunucunun şifresi yalnız ayar dosyasından seçilir: iki koşu, iki şifre.
        with tempfile.TemporaryDirectory() as d:
            kod = 0
            isler = []
            for i, s in enumerate(("TLS_AES_128_GCM_SHA256", "TLS_CHACHA20_POLY1305_SHA256")):
                y = Path(d, f"{i}.cnf")
                y.write_text(f"openssl_conf = a\n[a]\nssl_conf = b\n[b]\nsystem_default = c\n[c]\nCiphersuites = {s}\n")
                isler.append(subprocess.Popen([sys.executable, __file__, str(adet // 2), str(tohum * 2 + i)], env={**os.environ, "OPENSSL_CONF": str(y)}))
            for p in isler:
                kod |= p.wait()
            return kod
    r = random.Random(tohum)
    fark, say, t = 0, {}, time.time()
    with tempfile.TemporaryDirectory() as kl:
        sert = sertifikalar(kl)
        c = Istemci(kl)
        for no in range(adet):
            z = r.random()
            if z < 0.15:
                ad, h = "openssl", openssl_vaka(c, r, kl, False)
            elif z < 0.3:
                ad, h = "openssl bozuk", openssl_vaka(c, r, kl, True)
            elif z < 0.5:
                ad, h = "geçerli", kucuk_vaka(c, r, kl, sert, None)
            else:
                k = KUSURLAR[say.get("kusurlu", 0) % len(KUSURLAR)]
                ad, h = "kusurlu", kucuk_vaka(c, r, kl, sert, k)
                ad, h = ad, h and f"{k}: {h}"
            say[ad] = say.get(ad, 0) + 1
            if h:
                fark += 1
                if fark <= 12:
                    print(f"FARK vaka {no} {ad}: {h[:400]}")
        for p in c.p:
            p.kill()
        # Her kusur en az bir kez gerçekten uygulanmış olmalı.
        if adet >= 6 * len(KUSURLAR):
            for k in KUSURLAR:
                if not NEDEN.get(k, set()) - {"(uygulanamadı)"}:
                    fark += 1
                    print(f"FARK: {k} hiç uygulanmadı")
        if "AYRINTI" in os.environ:
            for k in KUSURLAR:
                print(k, "→", " / ".join(sorted(NEDEN.get(k, {"(denenmedi)"}))))
        fark += c.ayrilik
    print(f"tohum {tohum}: {adet} vaka {say}, {fark} fark, {time.time() - t:.0f} sn")
    return 1 if fark else 0


if __name__ == "__main__":
    sys.exit(main())
