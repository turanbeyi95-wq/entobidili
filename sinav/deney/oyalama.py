#!/usr/bin/env python3
"""Programı bekletmeye ya da işlemciyi yormaya çalışan sunuculara karşı `istek` ve `bağlantı` (öneri 020), iki yolda.

  python3 sinav/deney/oyalama.py          # ağsız kapalı kutuda (bwrap), ~20 sn

Her saldırıda programın verdiği süre 1 saniyedir; beklenen ileti o sürenin az sonrasında gelmelidir. Saldırıların çoğunu 26.12.2026
güvenlik denetimi buldu: ilk sürümde boş kayıt, damla ve bilet programı sunucu bırakana dek, kısıt 20 saniye tutuyordu.
"""

import datetime as dt
import os
import random
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tls_bulanik as T  # noqa: E402

ENTOBI = os.path.abspath(os.environ.get("ENTOBI", "target/release/entobi"))
PAY = float(os.environ.get("PAY", "1.5"))  # süre dolduktan sonra tanınan saniye (yüklü bilgisayar)

PROGRAM = """
kullan standart/bağlantı
kullan standart/istek

değişken satır = oku()
döngü satır != yok iken
    sabit p = satır.böl(" ")
    sabit adres = p[1]
    eğer p[0] == "yarım" ise
        sabit kapı = p[1].tam() yakala _ => 0
        değişken b = dene bağlantı.güvenliBağlan("localhost", kapı, 1000)
        sabit veri: dizi<bayt> = [120; 20_000_000]
        b.süreVer(700)
        b.yaz(veri) yakala h => yaz("1", h.mesaj())
        b.yaz("devam".baytlar()) yakala h => yaz("2", h.mesaj())
        değişken t: dizi<bayt> = [0; 100]
        sabit n = b.oku(değiştir t) yakala h => 0
        yaz(t.dilim(0, n).metneÇevir() yakala _ => "?")
    yoksa
        değişken i = istek.İstek(adres, süre: 1000)
        eğer p[0] == "gönder" ise
            i.yöntem = "POST"
            i.gövde = [120; 20_000_000]
        son
        eşle istek.yap(i)
            Tamam(y) => yaz("yanıt {y.durum}")
            Hatalı(h) => yaz(h.mesaj())
        son
    son
    satır = oku()
son
"""


# ---- elle yazılmış sertifikalar: imzaları geçersizdir, denetim oraya varmadan yorulmamalı
def L(n):
    if n < 128:
        return bytes([n])
    b = n.to_bytes((n.bit_length() + 7) // 8, "big")
    return bytes([128 + len(b)]) + b


def D(etiket, *v):
    x = b"".join(v)
    return bytes([etiket]) + L(len(x)) + x


ALG = bytes.fromhex("300a06082a8648ce3d040302")
NOKTA = bytes.fromhex("046b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c2964fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5")


def kisi(s):
    return D(0x30, D(0x31, D(0x30, bytes.fromhex("0603550403"), D(0x0C, s))))


def ek(no, v, zorunlu=False):
    return D(0x30, D(6, bytes.fromhex(no)), b"\1\1\xff" if zorunlu else b"", D(4, v))


def sert(konu, veren, ekler, son=b""):
    anahtar = D(0x30, bytes.fromhex("301306072a8648ce3d020106082a8648ce3d030107"), D(3, b"\0" + NOKTA[: len(NOKTA) - len(son)] + son))
    t = D(0x30, bytes.fromhex("a003020102"), D(2, b"\1"), ALG, kisi(veren), D(0x30, D(0x17, b"250101000000Z"), D(0x17, b"450101000000Z")), kisi(konu), anahtar, D(0xA3, D(0x30, *ekler)))
    return D(0x30, t, ALG, D(3, b"\0" + D(0x30, D(2, b"\1"), D(2, b"\1"))))


CA = ek("551d13", D(0x30, b"\1\1\xff"), True)


def adlar(n):
    return ek("551d11", D(0x30, D(0x82, b"localhost"), D(0x82, b"a") * n))


def yasaklar(n):
    return ek("551d1e", D(0x30, D(0xA1, D(0x30, D(0x82, b"b")) * n)), True)


ZINCIR = {
    "kısıt": lambda: [sert(b"o", b"X", [adlar(10000)]), sert(b"X", b"Y", [CA, yasaklar(8000)])],
    # Tek geçişte sınırın altında, yinelenince üstünde.
    "kısıt5": lambda: [sert(b"o", b"X", [adlar(3000)])] + [sert(b"X", b"X", [CA, yasaklar(3000)], bytes([i])) for i in range(5)],
    "ek": lambda: [sert(b"o", b"X", [adlar(1)] + [ek("2a%02x%02x%02x" % (0x81 + (i >> 14), 0x80 | (i >> 7 & 127), i & 127), b"") for i in range(12000)])],
}


def kayit_oku(c):
    def al(n):
        v = b""
        while len(v) < n:
            x = c.recv(n - len(v))
            if not x:
                raise ConnectionError("kapandı")
            v += x
        return v

    h = al(5)
    return h + al(int.from_bytes(h[3:], "big"))


class Kotu(T.Sunucu):
    zincir = None

    def ucus(self):
        if not self.zincir:
            return super().ucus()
        v = T.ilet(8, b"\0\0") + T.ilet(11, b"\0" + T.u24(b"".join(T.u24(x) + b"\0\0" for x in self.zincir)))
        return b"".join(self.yaz.kilitle(22, v[i : i + 16000]) for i in range(0, len(v), 16000))


def el_sikis(c, kimlik, zincir=None):
    s = Kotu(random.Random(1), kimlik, None)
    s.zincir = zincir
    s.r.random = lambda: 0.9
    c.sendall(s.karsila(kayit_oku(c)))
    return s


def sun(c, tur, kimlik):
    """Sunucunun sürdürdüğü saldırı en çok 12 saniye; istemci çoktan bırakmış olmalı."""
    bitis = time.time() + 12
    try:
        if tur == "puny":
            c.recv(9999)
            return c.sendall(b"HTTP/1.1 302 A\r\nLocation: http://" + "".join(map(chr, range(0x4E00, 0x4E00 + 20000))).encode() + b"/\r\n\r\n")
        if tur == "damla-http":
            c.recv(9999)
            for b in b"HTTP/1.1 200 OK\r\nContent-Length: 900\r\n\r\n" + b"x" * 900:
                c.sendall(bytes([b]))
                time.sleep(0.05)
        if tur == "az-oku-http":
            while time.time() < bitis:
                c.recv(20_000)
                time.sleep(0.05)
        if tur in ZINCIR:
            el_sikis(c, kimlik, ZINCIR[tur]())
            c.recv(99)
            return time.sleep(max(0, bitis - time.time()))
        s = el_sikis(c, kimlik)
        kayit_oku(c)
        s.istemci_bitisi(b"\x14\3\3\0\1\1" + kayit_oku(c))
        if tur == "az-oku":
            while time.time() < bitis:
                c.recv(20_000)
                time.sleep(0.05)
        if tur == "yarım":
            c.sendall(s.yaz.kilitle(23, b"sonra okunan"))
            return time.sleep(6)
        kayit_oku(c)
        uzun = s.yaz.kilitle(23, b"HTTP/1.1 200 OK\r\n\r\n" + b"x" * 9000) if tur == "damla" else b""
        i = 0
        while time.time() < bitis:
            if tur == "boş":
                c.sendall(s.yaz.kilitle(23, b""))
                time.sleep(0.2)
            elif tur == "bilet":
                c.sendall(s.yaz.kilitle(22, b"\4\0\0\0" * 4096))
            else:
                c.sendall(uzun[i : i + 1])
                i += 1
                time.sleep(0.2)
    except OSError:
        pass
    finally:
        c.close()


DOLDU = "süresinde yanıtını bitirmedi"
# Saldırı → (programın işi, iletide aranan)
SALDIRI = {
    "boş": ("al", DOLDU),
    "bilet": ("al", DOLDU),
    "damla": ("al", DOLDU),
    "damla-http": ("al", DOLDU),
    "az-oku": ("gönder", DOLDU),
    "az-oku-http": ("gönder", DOLDU),
    "kısıt": ("al", "çok ad kısıtı var"),
    "kısıt5": ("al", "çok ad kısıtı var"),
    "ek": ("al", "çok fazla ek"),
    "puny": ("al", "geçerli bir adres değil"),
    "dolu": ("al", "süresinde yanıtını bitirmedi"),
    "yarım": ("yarım", "süresinde yanıt vermedi 2 localhost:K ile bağlantı koptu: önceki yazma yarıda kaldı sonra okunan"),
}


def kimlik_kur(kl):
    from cryptography import x509
    from cryptography.hazmat.primitives import hashes
    from cryptography.hazmat.primitives.asymmetric import ec
    from cryptography.hazmat.primitives.serialization import Encoding
    from cryptography.x509.oid import NameOID

    simdi = dt.datetime.now(dt.timezone.utc).replace(tzinfo=None)

    def ver(konu, anahtar, veren, imzalayan, ca):
        b = x509.CertificateBuilder().subject_name(x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, konu)]))
        b = b.issuer_name(x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, veren)])).public_key(anahtar.public_key()).serial_number(5)
        b = b.not_valid_before(simdi - dt.timedelta(days=2)).not_valid_after(simdi + dt.timedelta(days=2)).add_extension(x509.BasicConstraints(ca, None), True)
        return (b if ca else b.add_extension(x509.SubjectAlternativeName([x509.DNSName("localhost")]), False)).sign(imzalayan, hashes.SHA256())

    kok, sunucu = ec.generate_private_key(ec.SECP256R1()), ec.generate_private_key(ec.SECP256R1())
    Path(kl, "kok.pem").write_bytes(ver("Kök", kok, "Kök", kok, True).public_bytes(Encoding.PEM))
    return sunucu, ver("s", sunucu, "Kök", kok, False).public_bytes(Encoding.DER)


def icerde():
    kimlik = kimlik_kur("/yaz")
    fark = 0
    kilit = threading.Lock()
    kapi = threading.Semaphore(4)

    def biri(tur, yol, komut):
        nonlocal fark
        is_, aranan = SALDIRI[tur]
        # "dolu": sırası dolmuş kapı, bağlantı isteğini yanıtsız bırakır.
        with kapi, socket.create_server(("127.0.0.1", 0), backlog=0 if tur == "dolu" else 5) as l:
            bekleyen = []
            for _ in range(3 if tur == "dolu" else 0):
                s = socket.socket()
                s.setblocking(False)
                s.connect_ex(l.getsockname())
                bekleyen.append(s)
            if tur.startswith("az-oku") or tur == "yarım":
                l.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 4096)
            k = l.getsockname()[1]
            if tur != "dolu":
                threading.Thread(target=lambda: sun(l.accept()[0], tur, kimlik), daemon=True).start()
            adres = str(k) if is_ == "yarım" else f"{'http' if tur.endswith('http') or tur == 'puny' else 'https'}://localhost:{k}/"
            t = time.time()
            o = subprocess.run(komut, input=f"{is_} {adres}\n", capture_output=True, text=True)
            t = time.time() - t
            yanit = " ".join(o.stdout.split()).replace(str(k), "K")
        with kilit:
            if aranan not in yanit or t > 1 + PAY + (0.5 if is_ == "yarım" else 0):
                fark += 1
                print("✗", end=" ")
            print(f"{tur} ({yol}): {t:.2f} sn, {yanit[-200:]}{o.stderr[-300:]}")

    isler = [threading.Thread(target=biri, args=(tur, *y)) for tur in SALDIRI for y in (("yerel", ["/is/p"]), ("sanal makine", ["/is/entobi", "/is/p.ent"]))]
    [x.start() for x in isler]
    [x.join() for x in isler]
    print(f"{len(isler)} saldırı, {fark} fark")
    return bool(fark)


def main():
    if "--icerde" in sys.argv:
        return icerde()
    with tempfile.TemporaryDirectory() as d, tempfile.TemporaryDirectory() as y:
        Path(d, "p.ent").write_text(PROGRAM, encoding="utf-8")
        subprocess.run([ENTOBI, "derle", "p.ent", "-o", "p"], cwd=d, check=True, stdout=subprocess.DEVNULL)
        Path(d, "entobi").touch()
        Path(y, "kok.pem").touch()
        depo = Path(__file__).resolve().parents[2]
        komut = ["bwrap", "--unshare-user", "--unshare-net", "--unshare-pid", "--die-with-parent", "--ro-bind", "/usr", "/usr",
                 "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib", "/lib64", "--symlink", "usr/bin", "/bin", "--dev", "/dev", "--proc", "/proc",
                 "--ro-bind", d, "/is", "--ro-bind", ENTOBI, "/is/entobi", "--bind", y, "/yaz", "--ro-bind", str(depo / "sinav"), "/depo/sinav", "--ro-bind", str(depo / "tests/veri"), "/depo/tests/veri",
                 "--ro-bind", str(depo / "standart"), "/depo/standart", "--dir", "/tmp", "--ro-bind", str(Path(y, "kok.pem")), "/etc/ssl/certs/ca-certificates.crt", "--ro-bind", "/etc/hosts", "/etc/hosts",
                 "--setenv", "PYTHONDONTWRITEBYTECODE", "1", "--setenv", "TMPDIR", "/tmp", "--setenv", "PAY", str(PAY), "python3", "/depo/sinav/deney/oyalama.py", "--icerde"]  # fmt: skip
        return subprocess.run(komut).returncode


if __name__ == "__main__":
    sys.exit(main())
