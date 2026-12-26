#!/usr/bin/env python3
"""`standart/şifre` (öneri 018) ↔ Python `cryptography` (OpenSSL): kutular ve parola kayıtları iki yönde; sanal makine = yerel = Python.

  python3 sinav/deney/sifre_bulanik.py 1500 <tohum>

- aç: Python'un kilitlediği kutu; çoğu bozulmuş (bayt, boy, anahtar, ek). Bozulan hiçbir kutu açılmaz. Yirmide biri imzanın köşesine denk getirilir (`kose`).
- kilitle: Entobi'nin kutusunu Python açar; tek kullanımlık sayılar yinelenmez.
- kayıt: her ayarda (bellek, tur, kol, boy) Python'un Argon2id kaydı, doğru ve yanlış parolayla; bozulmuş kayıt hatadır.
- parolaKaydı ve paroladanAnahtar: birkaç kez (yavaştır), Python doğrular.
`cryptography`de XChaCha yok: HChaCha20 aşağıda yazılıdır, taslağın sınama değeriyle denetlenir.
"""

import base64
import os
import random
import re
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from cryptography.exceptions import InvalidTag
from cryptography.hazmat.primitives.ciphers import Cipher
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
from cryptography.hazmat.primitives.ciphers.algorithms import ChaCha20
from cryptography.hazmat.primitives.kdf.argon2 import Argon2id

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))

SURUCU = r'''kullan standart/şifre
kullan standart/özet
fonksiyon ham(m: metin) -> dizi<bayt>
    döndür özet.onaltılıOku(m) yakala h => panik(h.mesaj())
son
döngü
    değişken tür = oku()
    eğer tür == yok ise
        dur
    son
    sabit p = (oku() ?? "").böl(" ")
    sabit parola = oku() ?? ""
    eşle tür
        "aç" =>
            eşle şifre.aç(ham(p[0]), ham(p[1]), ham(p[2]))
                Tamam(v) => yaz("[" + özet.onaltılı(v) + "]")
                Hatalı(h) => yaz(h.mesaj())
            son
        "kilitle" => yaz(özet.onaltılı(şifre.kilitle(ham(p[0]), ham(p[1]), ham(p[2]))))
        "kayıt" =>
            eşle şifre.parolaDoğruMu(parola, p[0])
                Tamam(d) => yaz(d)
                Hatalı(h) => yaz("HATA")
            son
        "yeni" => yaz(şifre.parolaKaydı(parola))
        "anahtar" => yaz(özet.onaltılı(şifre.paroladanAnahtar(parola, ham(p[0]))))
        yoksa => yaz("[" + özet.onaltılı(şifre.rastgeleBaytlar(p[0].tam() yakala _ => -1)) + "]")
    son
son
'''
AÇILMAZ = "kutu açılamadı: anahtar yanlış ya da veri değişmiş"


def hchacha(k, n):
    x = list(struct.unpack("<4I", b"expand 32-byte k") + struct.unpack("<8I", k) + struct.unpack("<4I", n))

    def c(a, b, c, d):
        for p, q, r, s in ((a, b, d, 16), (c, d, b, 12), (a, b, d, 8), (c, d, b, 7)):
            x[p] = (x[p] + x[q]) & 0xFFFFFFFF
            y = x[r] ^ x[p]
            x[r] = (y << s | y >> (32 - s)) & 0xFFFFFFFF

    for _ in range(10):
        for i in range(4):
            c(i, 4 + i, 8 + i, 12 + i)
        for i in range(4):
            c(i, 4 + (i + 1) % 4, 8 + (i + 2) % 4, 12 + (i + 3) % 4)
    return struct.pack("<8I", *x[:4], *x[12:])


assert hchacha(bytes(range(32)), bytes.fromhex("000000090000004a0000000031415927")).hex() == "82413b4227b27bfed30e42508a877d73a0f9e4d58a74a853c12ec41326d3ecdc"


def kilit(k, tek):
    return ChaCha20Poly1305(hchacha(k, tek[:16])), bytes(4) + tek[16:]


def kutula(k, tek, v, ek):
    a, n = kilit(k, tek)
    return tek + a.encrypt(n, v, ek)


def acar(k, kutu, ek):
    if len(kutu) < 40:
        return None
    a, n = kilit(k, kutu[:24])
    try:
        return a.decrypt(n, kutu[24:], ek)
    except InvalidTag:
        return None


def kose(r, bayt):
    """Poly1305'in son toplamı 2^130 - 5'in hemen çevresine düşen kutu: rastgele veride olasılığı 2^-128 olan sınır."""
    P, B = (1 << 130) - 5, 1 << 128
    while True:
        k, tek = bayt(32), bayt(24)
        a, n = kilit(k, tek)
        # İlk 16 bayt sıfırın şifrelisi akıştır; imza anahtarı 0. bloktadır, onu ham ChaCha20 verir.
        ilk = Cipher(ChaCha20(hchacha(k, tek[:16]), bytes(4) + n), None).encryptor().update(bytes(32))
        rr = int.from_bytes(ilk[:16], "little") & 0x0FFFFFFC0FFFFFFC0FFFFFFC0FFFFFFF
        ters = pow(rr, -1, P)
        boylar = (16 << 64) + B
        c = ((r.randrange(-6, 6) * ters - boylar) * ters) % P
        if B <= c < 2 * B:
            akis = a.encrypt(n, bytes(16), b"")[:16]
            v = bytes(x ^ y for x, y in zip(akis, (c - B).to_bytes(16, "little")))
            return k, tek, v


def argon(parola, tuz, m, t, p, boy):
    return Argon2id(salt=tuz, length=boy, iterations=t, lanes=p, memory_cost=m).derive(parola.encode())


def yaz64(b):
    return base64.b64encode(b).decode().rstrip("=")


def oku64(m):
    try:
        b = base64.b64decode(m + "=" * (-len(m) % 4), validate=True)
    except ValueError:
        return None
    return b if yaz64(b) == m else None


def kayit_dogru_mu(parola, kayit):
    """Kaydın kuralı; okunamayan kayıtta None."""
    k = re.fullmatch(r"\$argon2id\$v=19\$m=([1-9]\d*),t=([1-9]\d*),p=([1-9]\d*)\$([^$]*)\$([^$]*)", kayit, re.A)
    if not k:
        return None
    m, t, p = int(k[1]), int(k[2]), int(k[3])
    tuz, o = oku64(k[4]), oku64(k[5])
    if p > 16 or not 8 * p <= m <= 262144 or t > 32 or tuz is None or o is None or not 8 <= len(tuz) <= 64 or not 16 <= len(o) <= 64:
        return None
    return argon(parola, tuz, m, t, p, len(o)) == o


def main():
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    r = random.Random(tohum)
    bayt = lambda k: bytes(r.choice([r.getrandbits(8), r.getrandbits(8), 0, 255]) for _ in range(k))
    boy = lambda: r.choice([0, 1, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129, r.randrange(300), r.randrange(1500)])
    soz = lambda: "".join(r.choice("abğİı şç09$=, 😀") for _ in range(r.choice([0, 1, 5, 12, 40, 130])))
    vakalar = []  # (tür, alanlar, parola, denetçi)
    esit = lambda b: lambda x: x == b
    for i in range(n):
        z = r.random()
        if i < 2:
            parola = soz()
            if i % 2:
                tuz = bayt(r.choice([16, 24]))
                vakalar.append(("anahtar", [tuz.hex()], parola, esit(argon(parola, tuz, 19456, 2, 1, 32).hex())))
            else:
                vakalar.append(("yeni", [], parola, lambda x, p=parola: x.startswith("$argon2id$v=19$m=19456,t=2,p=1$") and kayit_dogru_mu(p, x) is True))
        elif z < 0.05:
            k, tek, v = kose(r, bayt)
            vakalar.append(("aç", [k.hex(), kutula(k, tek, v, b"").hex(), ""], "", esit(f"[{v.hex()}]")))
        elif z < 0.45:
            k, v, ek = bayt(32), bayt(boy()), bayt(r.choice([0, 0, 5, 16, 20, 33]))
            kutu = bytearray(kutula(k, bayt(24), v, ek))
            bozuk = r.random()
            if bozuk < 0.35:
                for _ in range(r.choice([1, 1, 2])):
                    kutu[r.randrange(len(kutu))] ^= 1 << r.randrange(8)
            elif bozuk < 0.45:
                kutu = kutu[: r.randrange(len(kutu))]
            elif bozuk < 0.5:
                kutu += bayt(1)
            elif bozuk < 0.55:
                k = bytes([k[0] ^ 1]) + k[1:]
            elif bozuk < 0.6:
                ek = ek + b"\0"
            b = acar(k, bytes(kutu), ek)
            vakalar.append(("aç", [k.hex(), kutu.hex(), ek.hex()], "", esit(AÇILMAZ if b is None else f"[{b.hex()}]")))
        elif z < 0.65:
            k, v, ek = bayt(32), bayt(boy()), bayt(r.choice([0, 0, 5, 16, 20, 33]))
            vakalar.append(("kilitle", [k.hex(), v.hex(), ek.hex()], "", lambda x, k=k, v=v, ek=ek: acar(k, bytes.fromhex(x), ek) == v))
        elif z < 0.7:
            k = r.randrange(70)
            vakalar.append(("rastgele", [str(k)], "", lambda x, k=k: re.fullmatch(rf"\[[0-9a-f]{{{2 * k}}}\]", x) is not None))
        else:
            p = r.choice([1, 1, 1, 2, 3, 4, 5])
            m, t = 8 * p + r.choice([0, 1, 3, r.randrange(60), r.randrange(600)]), r.choice([1, 1, 2, 3, 4])
            parola, tuz, o = soz(), bayt(r.choice([8, 16, 16, 16, 20, 48, 63, 64, 65])), r.choice([15, 16, 24, 32, 32, 32, 63, 64, 65])
            kayit = f"$argon2id$v=19$m={m},t={t},p={p}${yaz64(tuz)}${yaz64(argon(parola, tuz, m, t, p, o))}"
            if r.random() < 0.25:
                parola += r.choice("a ")
            elif r.random() < 0.4:
                y = r.randrange(len(kayit))
                h = r.choice("0129$=,mtpA+/ -")
                kayit = r.choice([kayit[:y] + h + kayit[y:], kayit[:y] + kayit[y + 1 :], kayit[:y] + h + kayit[y + 1 :], kayit + "=", kayit.replace("$", "=$")]).replace(" ", "")
            # Bozulan ayar sınırın içinde kalsa da sınamayı yavaşlatmasın.
            if (k := re.search(r"m=(\d+)", kayit)) and int(k[1]) > 6000 and int(k[1]) <= 262144:
                continue
            b = kayit_dogru_mu(parola, kayit)
            vakalar.append(("kayıt", [kayit], parola, esit("HATA" if b is None else "doğru" if b else "yanlış")))
    n = len(vakalar)
    girdi = "".join(f"{t}\n{' '.join(a)}\n{p}\n" for t, a, p, _ in vakalar)
    fark, say = 0, {}
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "s.ent").write_text(SURUCU)
        subprocess.run([ENTOBI, "derle", "s.ent", "-o", "s"], cwd=d, check=True, stdout=subprocess.DEVNULL)
        for ad, k in (("sanal makine", [ENTOBI, "s.ent"]), ("yerel", ["./s"])):
            t = time.time()
            o = subprocess.run(k, cwd=d, input=girdi, capture_output=True, text=True, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
            c = o.stdout.split("\n")[:-1]
            if o.returncode or len(c) != n:
                print(f"{ad}: çıkış {o.returncode}, {len(c)}/{n} satır; duran: {vakalar[min(len(c), n - 1)][:3]}\n{o.stderr[-500:]}")
                fark += 1
            tekler = [x[:48] for x, v in zip(c, vakalar) if v[0] == "kilitle"]
            if len(set(tekler)) != len(tekler):
                print(f"✗ {ad}: tek kullanımlık sayı yinelendi")
                fark += 1
            for x, v in zip(c, vakalar):
                s = v[0] + {"doğru": " doğru", "yanlış": " yanlış", "HATA": " bozuk", AÇILMAZ: " bozuk"}.get(x, "")
                say[s] = say.get(s, 0) + 1
                if not v[3](x):
                    fark += 1
                    if fark <= 4:
                        print(f"✗ {ad} {v[0]} {v[1]} {v[2]!r}\n  entobi: {x!r}")
            print(f"{ad}: {time.time() - t:.1f} sn")
    print(f"tohum {tohum}: {n} vaka {say}, {fark} fark")
    return fark > 0


if __name__ == "__main__":
    sys.exit(main())
