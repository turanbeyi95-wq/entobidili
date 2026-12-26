#!/usr/bin/env python3
"""Güvenli bağlantının yapı taşları (öneri 020, adım 2: `standart/ic/`) ↔ Python: sanal makine = yerel = model.

  python3 sinav/deney/guvenli_bulanik.py 1500 <tohum>

- aes: AES-128-GCM, her boyda veri ve ek ↔ `cryptography` (OpenSSL).
- x25519: rastgele ve köşe noktalar (0, 1, p - 1, p, p + 1, 2^255 - 1, düşük dereceli) ↔ aşağıdaki düz tam sayı merdiveni; model RFC 7748 ve OpenSSL ile denetlenir.
- rsa, pss: OpenSSL'in imzaları ve elle kurulmuş kutular (kısa dolgu, fazla bayt, yanlış özet adı, yanlış tuz) ↔ düz model.
- ec: OpenSSL'in imzaları ve köşeler (r ya da s = 0, n, n + r; sonsuzda biten toplam; Q = ±G, 2G; x ≥ n olan nokta; eğri dışı anahtar) ↔ düz model.
İç modüller programa kapalıdır: sınama onları kendi projesine kopyalar (`ic_kopyala`).
"""

import hashlib
import os
import random
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec, padding, rsa, x25519
from cryptography.hazmat.primitives.asymmetric.utils import decode_dss_signature
from cryptography.hazmat.primitives.ciphers.aead import AESGCM

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))


def ic_kopyala(klasor):
    """`standart/iç/x`i kullanan modülleri klasöre koyar: `kullan standart/iç/x` → `kullan "x"`."""
    for f in (KOK / "standart/ic").glob("*.ent"):
        m = f.read_text(encoding="utf-8")
        (Path(klasor) / f.name).write_text(re.sub(r"^kullan standart/iç/(\w+)", r'kullan "\1"', m, flags=re.M), encoding="utf-8")


SURUCU = r'''kullan "aes"
kullan "imza"
kullan "x25519" olarak anlaşma
kullan standart/özet
fonksiyon ham(m: metin) -> dizi<bayt>
    döndür özet.onaltılıOku(m) yakala h => panik(h.mesaj())
son
fonksiyon sayı(m: metin) -> tam
    döndür m.tam() yakala _ => panik("sayı değil")
son
döngü
    sabit satır = oku()
    eğer satır == yok ise
        dur
    son
    sabit p = satır.böl(" ")
    eşle p[0]
        "aes" =>
            sabit k = aes.aesAnahtarı(ham(p[1]))
            değişken v = ham(p[4])
            aes.aesAkışı(değiştir v, k, ham(p[2]), 2)
            yaz(özet.onaltılı(v) + özet.onaltılı(aes.aesİmzası(k, ham(p[2]), ham(p[3]), v)))
        "x" => yaz(özet.onaltılı(anlaşma.x25519(ham(p[1]), ham(p[2]))))
        "xa" => yaz(özet.onaltılı(anlaşma.x25519Açığı(ham(p[1]))))
        "rsa" => yaz(imza.rsaDoğruMu(ham(p[2]), ham(p[3]), sayı(p[1]), ham(p[4]), ham(p[5])))
        "pss" => yaz(imza.rsaPssDoğruMu(ham(p[2]), ham(p[3]), sayı(p[1]), ham(p[4]), ham(p[5])))
        yoksa => yaz(imza.ecdsaDoğruMu(sayı(p[1]), ham(p[2]), sayı(p[3]), ham(p[4]), ham(p[5]), ham(p[6])))
    son
son
'''

HASH = {256: (hashlib.sha256, hashes.SHA256()), 384: (hashlib.sha384, hashes.SHA384()), 512: (hashlib.sha512, hashes.SHA512())}
P25519 = 2**255 - 19


def bayt(n, boy=None):
    return n.to_bytes(boy or max(1, (n.bit_length() + 7) // 8), "big")


# ---- X25519 modeli ----
def x_model(k, u):
    k = int.from_bytes(k, "little") & ~7 & (2**255 - 1) | 2**254
    x1 = (int.from_bytes(u, "little") & (2**255 - 1)) % P25519
    p = P25519
    x2, z2, x3, z3 = 1, 0, x1, 1
    for t in range(254, -1, -1):
        b = k >> t & 1
        if b:
            x2, z2, x3, z3 = x3, z3, x2, z2
        a, c = x2 + z2, x2 - z2
        aa, cc = a * a % p, c * c % p
        e = aa - cc
        da, cb = (x3 - z3) * a, (x3 + z3) * c
        x3, z3 = (da + cb) ** 2 % p, x1 * (da - cb) ** 2 % p
        x2, z2 = aa * cc % p, e * (aa + 121665 * e) % p
        if b:
            x2, z2, x3, z3 = x3, z3, x2, z2
    return (x2 * pow(z2, p - 2, p) % p).to_bytes(32, "little")


# ---- RSA modeli ----
DER = {256: bytes.fromhex("3031300d060960864801650304020105000420"), 384: bytes.fromhex("3041300d060960864801650304020205000430"),
       512: bytes.fromhex("3051300d060960864801650304020305000440")}


def pkcs(h, m, boy):
    s = DER[h] + HASH[h][0](m).digest()
    return b"\0\1" + b"\xff" * (boy - 3 - len(s)) + b"\0" + s


def mgf(h, tohum, n):
    r = b""
    for i in range(n // (h // 8) + 1):
        r += HASH[h][0](tohum + i.to_bytes(4, "big")).digest()
    return r[:n]


def pss_kur(h, m, bit, tuz, son=0xBC, ayrac=1, dolgu=0):
    boy, hb = (bit + 7) // 8, h // 8
    H = HASH[h][0](bytes(8) + HASH[h][0](m).digest() + tuz).digest()
    db = bytearray(bytes(boy - hb - 2 - len(tuz)) + bytes([ayrac]) + tuz)
    if dolgu and len(tuz) < boy - hb - 3:
        db[len(db) - len(tuz) - 2] ^= dolgu
    m2 = bytes(a ^ b for a, b in zip(db, mgf(h, H, len(db))))
    return bytes([m2[0] & 0xFF >> (8 * boy - bit)]) + m2[1:] + H + bytes([son])


def pss_mi(h, m, em, bit):
    boy, hb = (bit + 7) // 8, h // 8
    if em[-1] != 0xBC or em[0] >> (8 - (8 * boy - bit)):
        return False
    d, H = em[: boy - hb - 1], em[boy - hb - 1 : -1]
    db = bytearray(a ^ b for a, b in zip(d, mgf(h, H, len(d))))
    db[0] &= 0xFF >> (8 * boy - bit)
    if any(db[: -hb - 1]) or db[-hb - 1] != 1:
        return False
    return HASH[h][0](bytes(8) + HASH[h][0](m).digest() + bytes(db[-hb:])).digest() == H


def rsa_ac(n, e, s):
    bit = n.bit_length()
    if not 2048 <= bit <= 8192 or n % 2 == 0 or e % 2 == 0 or not 3 <= e < 2**32 or len(s) != (bit + 7) // 8:
        return None
    x = int.from_bytes(s, "big")
    return None if x >= n else pow(x, e, n)


def rsa_model(tur, h, n, e, m, s):
    x = rsa_ac(n, e, s)
    if x is None:
        return False
    if tur == "rsa":
        return bayt(x, (n.bit_length() + 7) // 8) == pkcs(h, m, (n.bit_length() + 7) // 8)
    bit = n.bit_length() - 1
    return x < 1 << (bit + 7) // 8 * 8 and pss_mi(h, m, bayt(x, (bit + 7) // 8), bit)


# ---- ECDSA modeli ----
EGRI = {
    256: (2**256 - 2**224 + 2**192 + 2**96 - 1, 0xFFFFFFFF00000000FFFFFFFFFFFFFFFFBCE6FAADA7179E84F3B9CAC2FC632551,
          0x5AC635D8AA3A93E7B3EBBD55769886BC651D06B0CC53B0F63BCE3C3E27D2604B,
          (0x6B17D1F2E12C4247F8BCE6E563A440F277037D812DEB33A0F4A13945D898C296, 0x4FE342E2FE1A7F9B8EE7EB4A7C0F9E162BCE33576B315ECECBB6406837BF51F5)),
    384: (2**384 - 2**128 - 2**96 + 2**32 - 1, 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFC7634D81F4372DDF581A0DB248B0A77AECEC196ACCC52973,
          0xB3312FA7E23EE7E4988E056BE3F82D19181D9C6EFE8141120314088F5013875AC656398D8A2ED19D2A85C8EDD3EC2AEF,
          (0xAA87CA22BE8B05378EB1C71EF320AD746E1D3B628BA79B9859F741E082542A385502F25DBF55296C3A545E3872760AB7,
           0x3617DE4A96262C6F5D9E98BF9292DC29F8F41DBD289A147CE9DA3113B5F0B8C00A60B1CE1D7E819D7A431D7C90EA0E5F)),
}


def topla(p, a, b):
    if a is None or b is None:
        return b if a is None else a
    if a[0] == b[0]:
        if (a[1] + b[1]) % p == 0:
            return None
        l = (3 * a[0] * a[0] - 3) * pow(2 * a[1], -1, p)
    else:
        l = (b[1] - a[1]) * pow(b[0] - a[0], -1, p)
    x = (l * l - a[0] - b[0]) % p
    return x, (l * (a[0] - x) - a[1]) % p


def g_kati(bit, k):
    a = ec.derive_private_key(k, ec.SECP256R1() if bit == 256 else ec.SECP384R1()).public_key().public_numbers()
    return a.x, a.y


def iki_kat(p, u1, a, u2, b):
    """u1·a + u2·b"""
    ab, r = topla(p, a, b), None
    for i in range(max(u1.bit_length(), u2.bit_length()) - 1, -1, -1):
        r = topla(p, r, r)
        r = topla(p, r, (None, a, b, ab)[(u1 >> i & 1) + 2 * (u2 >> i & 1)])
    return r


def e_degeri(bit, h, m):
    return int.from_bytes(HASH[h][0](m).digest()[: bit // 8], "big")


def ec_model(bit, q, h, m, r, s):
    p, n, b, g = EGRI[bit]
    boy = bit // 8
    if len(q) != 2 * boy + 1 or q[0] != 4:
        return False
    x, y = int.from_bytes(q[1 : 1 + boy], "big"), int.from_bytes(q[1 + boy :], "big")
    if x >= p or y >= p or (y * y - x**3 + 3 * x - b) % p or not 0 < r < n or not 0 < s < n:
        return False
    w = pow(s, -1, n)
    t = iki_kat(p, e_degeri(bit, h, m) * w % n, g, r * w % n, (x, y))
    return t is not None and t[0] % n == r


# ---- Vakalar ----
def boz(r, b):
    b = bytearray(b)
    if b:
        b[r.randrange(len(b))] ^= 1 << r.randrange(8)
    return bytes(b)


def uc_sayi(r, bit):
    """Parça sınırlarında dolu ya da boş bitleri olan sayı: eldelerin köşeleri."""
    x = 0
    for i in range(0, bit, 28):
        x |= r.choice([0, 0xFFFFFFF, 1, 0x8000000, r.getrandbits(28)]) << i
    return x & (1 << bit) - 1


def aes_vaka(r):
    dolgu = lambda n: r.choice([bytes(n), b"\xff" * n, r.randbytes(n), r.randbytes(n)])
    k, t, ek, v = dolgu(16), dolgu(12), dolgu(r.choice([0, 1, 5, 13, 15, 16, 17, 40])), dolgu(r.choice([0, 1, 15, 16, 17, 63, 64, 65, r.randrange(300)]))
    return f"aes {k.hex()} {t.hex()} {ek.hex()} {v.hex()}", AESGCM(k).encrypt(t, v, ek or None).hex()


def x_vaka(r):
    k = r.choice([r.randbytes(32)] * 4 + [bytes(32), b"\xff" * 32])
    if r.random() < 0.3:
        s = x_model(k, (9).to_bytes(32, "little"))
        assert s == x25519.X25519PrivateKey.from_private_bytes(k).public_key().public_bytes_raw()
        return f"xa {k.hex()}", s.hex()
    dusuk = [0, 1, 325606250916557431795983626356110631294008115727848805560023387167927233504,
             39382357235489614581723060781553021112529911719440698176882885853963445705823]
    u = r.choice([r.getrandbits(256), r.getrandbits(256), uc_sayi(r, 256), P25519 + r.randrange(-3, 19), 2**255 - 1 - r.randrange(3), 2**256 - 1, r.choice(dusuk)])
    u = u.to_bytes(32, "little")
    return f"x {k.hex()} {u.hex()}", x_model(k, u).hex()


ANAHTARLAR = []


def rsa_anahtari(bit, e):
    """Kitaplık 8'in katı olmayan boyda anahtar üretmez: asallar `openssl prime`dan."""
    asal = lambda b: int(subprocess.run(["openssl", "prime", "-generate", "-bits", str(b)], check=True, capture_output=True, text=True).stdout)
    while True:
        p, q = asal((bit + 1) // 2), asal(bit // 2)
        n, f = p * q, (p - 1) * (q - 1)
        if n.bit_length() == bit and f % e:
            break
    d = pow(e, -1, f)
    a = rsa.RSAPrivateNumbers(p, q, d, d % (p - 1), d % (q - 1), pow(q, -1, p), rsa.RSAPublicNumbers(e, n))
    return a.private_key(), n, e, d


def rsa_vaka(r):
    if not ANAHTARLAR:
        for bit, e in ((2048, 65537), (2049, 3), (2055, 65537), (2056, 65537), (2057, 65537), (3072, 65537), (4096, 65537), (1536, 65537)):
            ANAHTARLAR.append(rsa_anahtari(bit, e))
    k, n, e, d = r.choice(ANAHTARLAR)
    tur, h, m = r.choice(["rsa", "pss"]), r.choice([256, 384, 512]), r.randbytes(r.randrange(80))
    bit = n.bit_length()
    boy = (bit + 7) // 8
    secim = r.randrange(12)
    if secim < 5:
        s = k.sign(m, padding.PKCS1v15() if tur == "rsa" else padding.PSS(padding.MGF1(HASH[h][1]), h // 8), HASH[h][1])
        if secim == 1:
            s = boz(r, s)
        elif secim == 2:
            m = boz(r, m)
        elif secim == 3:
            s = r.choice([s[1:], b"\0" + s, bayt(int.from_bytes(s, "big") + n), b"", bytes(boy), bayt(n - 1, boy), bayt(n, boy)])
        elif secim == 4:
            h = r.choice([256, 384, 512])
    elif tur == "rsa":
        em = pkcs(h, m, boy)
        em = r.choice([
            em, em[:2] + em[3:] + b"\0", b"\0\2" + em[2:], em.replace(b"\xff", b"\xfe", 1), em[:1] + b"\1" + em[1:-1],
            b"\0\1" + b"\xff" * 8 + b"\0" + DER[h] + HASH[h][0](m).digest() + bytes(boy),
            em.replace(b"\x05\x00\x04", b"\x05\x01\x04"), b"\1\1" + em[2:],
        ])[:boy]
        s = bayt(pow(int.from_bytes(em, "big") % n, d, n), boy)
    else:
        tuz = r.choice([h // 8] * 4 + [0, h // 8 - 1, h // 8 + 1])
        em = pss_kur(h, m, bit - 1, r.randbytes(tuz), r.choice([0xBC] * 5 + [0xCC]), r.choice([1] * 5 + [2]), r.choice([0] * 5 + [1, 128]))
        if r.random() < 0.2:
            em = boz(r, em[:1]) + em[1:]
        s = bayt(pow(int.from_bytes(em, "big") % n, d, n), boy)
    nb = bayt(n)
    if r.random() < 0.1:
        nb = b"\0" + nb
    if r.random() < 0.05:
        n = r.choice([n + 1, n | 1 << 8200, uc_sayi(r, 2048) | 1 << 2047 | 1])
        nb = bayt(n)
    if r.random() < 0.05:
        e = r.choice([1, 2, 65536, 2**32 + 1, 0, 2**32 - 1])
    return f"{tur} {h} {nb.hex()} {bayt(e).hex()} {m.hex()} {s.hex()}", "doğru" if rsa_model(tur, h, n, e, m, s) else "yanlış"


def ec_vaka(r):
    bit, h, m = r.choice([256, 384]), r.choice([256, 384, 512]), r.randbytes(r.randrange(60))
    p, n, b, g = EGRI[bit]
    boy = bit // 8
    e = e_degeri(bit, h, m) % n
    d = r.choice([r.randrange(1, n)] * 5 + [1, 2, 3, n - 1, n - 2, uc_sayi(r, bit) % n or 1])
    q = g_kati(bit, d)
    k = r.choice([r.randrange(1, n)] * 5 + [1, 2, n - 1, uc_sayi(r, bit) % n or 1])
    rr = g_kati(bit, k)[0] % n
    s = pow(k, -1, n) * (e + rr * d) % n
    secim = r.randrange(12)
    if secim == 0:
        c = ec.SECP256R1() if bit == 256 else ec.SECP384R1()
        a = ec.generate_private_key(c)
        rr, s = decode_dss_signature(a.sign(m, ec.ECDSA(HASH[h][1])))
        q = (lambda a: (a.x, a.y))(a.public_key().public_numbers())
    elif secim == 1:
        rr = r.choice([0, n, rr + n, rr ^ 1, r.randrange(1, n), 2 ** (bit + 8) + rr])
    elif secim == 2:
        s = r.choice([0, n, s + n, n - s, r.randrange(1, n)])
    elif secim == 3:
        rr = -e * pow(d, -1, n) % n  # u1·G + u2·Q = sonsuzdaki nokta
    elif secim == 4:  # u1·G = u2·Q: son toplam ikiye katlamadır
        rr = e * pow(d, -1, n) % n
    elif secim == 5:  # x ≥ n olan nokta: r = x - n
        x = r.randrange(n, n + 2**40)
        while pow(yy := (x**3 - 3 * x + b) % p, (p - 1) // 2, p) != 1:
            x += 1
        s = r.randrange(1, n)
        rr = x - n + (n if r.random() < 0.2 else 0)
        if rr % n:
            w = pow(rr, -1, n)
            q = iki_kat(p, s * w % n, (x, pow(yy, (p + 1) // 4, p)), -e * w % n, g)
    elif secim == 6:
        m = boz(r, m)
    elif secim == 9:
        rr = s = 0
    qb = b"\4" + bayt(q[0], boy) + bayt(q[1], boy)
    if secim == 7:
        qb = r.choice([boz(r, qb), qb[:-1], b"\2" + qb[1 : 1 + boy], qb + b"\0", b"\4" + bytes(2 * boy), b"\4" + b"\xff" * (2 * boy), b"", b"\3" + qb[1:]])
    if secim == 8 and q[0] + p < 1 << bit:
        qb = b"\4" + bayt(q[0] + p, boy) + bayt(q[1], boy)
    rb, sb = (b"\0" * r.randrange(3) + bayt(v) for v in (rr, s))
    return f"ec {bit} {qb.hex()} {h} {m.hex()} {rb.hex()} {sb.hex()}", "doğru" if ec_model(bit, qb, h, m, rr, s) else "yanlış"


def main():
    adet, tohum = int(sys.argv[1]) if len(sys.argv) > 1 else 1500, int(sys.argv[2]) if len(sys.argv) > 2 else 1
    r = random.Random(tohum)
    rfc = "a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4", "e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c"
    assert x_model(*map(bytes.fromhex, rfc)).hex() == "c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552"
    vakalar = [r.choices([aes_vaka, x_vaka, rsa_vaka, ec_vaka], [4, 2, 3, 3])[0](r) for _ in range(adet)]
    girdi = "\n".join(g for g, _ in vakalar) + "\n"
    with tempfile.TemporaryDirectory() as d:
        ic_kopyala(d)
        Path(d, "s.ent").write_text(SURUCU, encoding="utf-8")
        subprocess.run([ENTOBI, "derle", "s.ent", "-o", "s"], cwd=d, check=True, stderr=subprocess.DEVNULL)
        bas = {"sanal makine": [ENTOBI, "s.ent"], "yerel": ["./s"]}
        islem = {ad: (time.time(), subprocess.Popen(k, cwd=d, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)) for ad, k in bas.items()}
        fark = 0
        for ad, (t, i) in reversed(list(islem.items())):
            cikti = i.communicate(girdi, timeout=900)[0].split("\n")
            print(f"{ad}: {time.time() - t:.1f} sn")
            for no, (g, b) in enumerate(vakalar):
                c = cikti[no] if no < len(cikti) else "(çıktı bitti)"
                if c != b:
                    fark += 1
                    if fark <= 5:
                        print(f"FARK {ad} vaka {no}\n  {g[:600]}\n  beklenen {b[:200]}\n  çıkan    {c[:200]}")
                    if c == "(çıktı bitti)" or fark > 50:
                        print("\n".join(cikti[-6:]))
                        break
    say = {}
    for g, b in vakalar:
        a = g.split(" ")[0] + (" " + b if b in ("doğru", "yanlış") else "")
        say[a] = say.get(a, 0) + 1
    print(f"tohum {tohum}: {adet} vaka {say}, {fark} fark")
    return 1 if fark else 0


if __name__ == "__main__":
    sys.exit(main())
