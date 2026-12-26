#!/usr/bin/env python3
"""`standart/sıkıştırma` (öneri 019) ↔ Python `zlib`, `zipfile`: iki yönde; sanal makine = yerel = Python.

  python3 sinav/deney/sikistirma_bulanik.py 1500 <tohum>

- yaz: Entobi'nin ham, zlib ve gzip çıktısını Python açar; boyların toplamı zlib'in varsayılan düzeyinden en çok %3, tek dosyada en
  çok %10 (ve 32 bayt) büyüktür (zlib'in sürümleri de tek dosyada birbirinden bu kadar ayrılır).
- aç: Python'un her düzey ve yöntemle sıkıştırdığı, yarısı bozulmuş veri: aynı sonuç ya da ikisinde de hata. Bir bölümü rastgele bitlerden kurulan bloklardır
  (geçerli başlıklı, bozuk kod çizelgeli). Sınır (`enÇok`) rastgeledir.
- zip: Entobi'nin zip'ini Python, Python'unkini Entobi açar; bozulmuşu kabul edilirse içerik özgün içeriktir.
"""

import io
import os
import random
import struct
import subprocess
import sys
import tempfile
import time
import warnings
import zipfile
import zlib
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))

SURUCU = r'''kullan standart/sıkıştırma
kullan standart/özet
fonksiyon ham(m: metin) -> dizi<bayt>
    döndür özet.onaltılıOku(m) yakala h => panik(h.mesaj())
son
fonksiyon dosyalar(d: harita<metin, dizi<bayt>>) -> metin
    değişken r = ""
    her ad, v d içinde
        r += özet.onaltılı(ad.baytlar()) + ":" + özet.onaltılı(v) + ","
    son
    döndür r
son
fonksiyon aç(tür: metin, v: dizi<bayt>, n: tam) -> metin fırlatır sıkıştırma.SıkıştırmaHatası
    döndür eşle tür
        "ham" => özet.onaltılı(dene sıkıştırma.hamAç(v, n))
        "zlib" => özet.onaltılı(dene sıkıştırma.zlibAç(v, n))
        "gzip" => özet.onaltılı(dene sıkıştırma.gzipAç(v, n))
        yoksa => dosyalar(dene sıkıştırma.zipAç(v, n))
    son
son
döngü
    değişken iş = oku()
    eğer iş == yok ise
        dur
    son
    sabit p = iş.böl(" ")
    eşle p[0]
        "yaz" =>
            sabit v = ham(p[1])
            yaz(özet.onaltılı(sıkıştırma.ham(v)), özet.onaltılı(sıkıştırma.zlib(v)), özet.onaltılı(sıkıştırma.gzip(v)))
        "zip" =>
            değişken d: harita<metin, dizi<bayt>> = [:]
            her x p[1].böl(",") içinde
                eğer x != "" ise
                    sabit y = x.böl(":")
                    d[ham(y[0]).metneÇevir() yakala _ => "?"] = ham(y[1])
                son
            son
            yaz(özet.onaltılı(sıkıştırma.zip(d)))
        yoksa =>
            eşle aç(p[0], ham(p[1]), p[2].tam() yakala _ => -1)
                Tamam(m) => yaz("[" + m + "]")
                Hatalı(h) => yaz(eşle h
                    sıkıştırma.SıkıştırmaHatası.ÇokBüyük(_) => "BÜYÜK"
                    sıkıştırma.SıkıştırmaHatası.BozukVeri(_) => "BOZUK"
                    yoksa => "DESTEK"
                son)
            son
    son
son
'''

# "Gerekli sürüm" alanı içeriği etkilemez; Entobi bakmaz.
zipfile.MAX_EXTRACT_VERSION = 1 << 16


def ac(tur, v):
    """Python'un açtığı veri; geçersizse None."""
    try:
        if tur != "gzip":
            d = zlib.decompressobj(-15 if tur == "ham" else 15)
            c = d.decompress(v)
            return c if d.eof and not d.unused_data else None
        r = b""
        while True:
            d = zlib.decompressobj(31)
            r += d.decompress(v)
            if not d.eof:
                return None
            v = d.unused_data.lstrip(b"\0")
            if not v:
                return r
    except zlib.error:
        return None


class Bitler:
    def __init__(self):
        self.x, self.n = 0, 0

    def yaz(self, x, n):
        self.x |= (x & ((1 << n) - 1)) << self.n
        self.n += n

    def bayt(self):
        return self.x.to_bytes((self.n + 7) // 8, "little")


def uydur(r):
    """Rastgele bitlerden DEFLATE: başlığı çoğu kez tutarlı, kodları rastgele."""
    b = Bitler()
    for son in [0] * r.choice([0, 0, 1]) + [1]:
        tur = r.choice([1, 1, 2, 2, 2, 2, 0, 3] if r.random() < 0.3 else [1, 2, 2])
        b.yaz(son | tur << 1, 3)
        if tur == 0:
            b.yaz(0, -b.n % 8)
            n = r.randrange(5)
            b.yaz(n, 16)
            b.yaz(n ^ 0xFFFF ^ (r.random() < 0.2), 16)
        elif tur == 2:
            b.yaz(r.choice([0, 0, 1, 29, 30, 31]), 5)
            b.yaz(r.choice([0, 0, 1, 29, 30]), 5)
            # Tam bir kod boyu ağacı: 1, 2, 3, … ya da hepsi eşit.
            k = r.choice([4, 14, 15])
            b.yaz(k, 4)
            boylar = [0] * (k + 4)
            z = r.random()
            if z < 0.8:
                yerler = r.sample(range(k + 4), min(k + 4, r.choice([2, 3, 4, 5, 8])))
                for i, y in enumerate(yerler):
                    boylar[y] = min(i + 1, len(yerler) - 1) if len(yerler) <= 8 else 3
            else:
                boylar = [r.randrange(8) for _ in boylar]
            for x in boylar:
                b.yaz(x, 3)
        b.yaz(r.getrandbits(400), r.choice([10, 60, 200, 400]))
    return b.bayt()


def veri(r):
    n = r.choice([0, 1, 2, 3, 4, 10, 100, r.randrange(300), r.randrange(3000), r.randrange(3000), r.randrange(80000) if r.random() < 0.15 else 50])
    z = r.random()
    if z < 0.15:
        return r.randbytes(n)
    if z < 0.3:
        return bytes([r.getrandbits(8)]) * n
    if z < 0.5:
        return bytes(r.choice(b"ab") for _ in range(n))
    if z < 0.6:
        # Çok çarpık sıklıklar: kod boyu sınırı.
        return b"".join(bytes([i]) * min(1 << i, 4000) for i in r.sample(range(20), 17))[: max(n, 200)]
    parca = [r.randbytes(r.randrange(1, 300)) if r.random() < 0.5 else "ağaç, kuş ve 12 elma\n".encode() for _ in range(r.randint(1, 12))]
    o = bytearray()
    while len(o) < n:
        o += r.choice(parca)[: r.randrange(1, 300)]
        if r.random() < 0.02:
            o += r.randbytes(r.choice([10, 32000, 32768, 33000]) if n > 30000 else 5)
    return bytes(o[: max(n, 1)])


def gzipbas(r):
    f = r.choice([0, 0, r.randrange(32), r.randrange(256) if r.random() < 0.2 else 0])
    b = bytes([0x1F, 0x8B, 8, f]) + r.randbytes(6)
    if f & 4:
        n = r.randrange(6)
        b += struct.pack("<H", n) + r.randbytes(n)
    if f & 8:
        b += b"ad.txt\0"
    if f & 16:
        b += b"not\0"
    if f & 2:
        b += struct.pack("<H", (zlib.crc32(b) & 0xFFFF) ^ (r.random() < 0.2))
    return b


def sikistir(r, tur, v):
    c = zlib.compressobj(r.choice([0, 1, 4, 6, 9]), zlib.DEFLATED, -r.choice([9, 12, 15, 15]), r.choice([1, 8, 9]), r.choice([0, 0, 0, 1, 2, 3, 4]))
    y = r.randrange(len(v) + 1)
    h = c.compress(v[:y]) + (c.flush(r.choice([zlib.Z_SYNC_FLUSH, zlib.Z_FULL_FLUSH, zlib.Z_NO_FLUSH])) if r.random() < 0.4 else b"") + c.compress(v[y:]) + c.flush()
    if tur == "ham":
        return h
    if tur == "zlib":
        return r.choice([b"\x78\x9c", b"\x78\x01", b"\x78\xda", b"\x78\x5e"]) + h + struct.pack(">I", zlib.adler32(v))
    return gzipbas(r) + h + struct.pack("<II", zlib.crc32(v), len(v))


def bozma(r, b):
    b = bytearray(b)
    for _ in range(r.choice([1, 1, 1, 2, 3])):
        z = r.random()
        if z < 0.6 and b:
            y = r.randrange(min(len(b), 40)) if r.random() < 0.6 else r.randrange(len(b))
            b[y] ^= 1 << r.randrange(8)
        elif z < 0.75:
            del b[r.randrange(len(b) + 1) :]
        elif z < 0.85:
            b += r.choice([b"\0", b"\0\0", r.randbytes(1)])
        elif b:
            y = r.randrange(len(b))
            del b[y : y + r.choice([1, 2, 5])]
    return bytes(b)


def zip_yap(r):
    """Python'un yazdığı zip ve içeriği."""
    d = {}
    f = io.BytesIO()
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        with zipfile.ZipFile(f, "w") as z:
            for _ in range(r.randrange(5)):
                ad = "/".join(r.choice(["a", "ş", "b.txt", "c d", "..", "x"] if r.random() < 0.1 else ["a", "ş", "b.txt", "c d", "e", "x"]) for _ in range(r.randint(1, 3)))
                if r.random() < 0.15:
                    z.writestr(ad + "/", b"")
                else:
                    d[ad] = veri(r)[:2000]
                    z.writestr(ad, d[ad], r.choice([0, 8, 8, 8, 12 if r.random() < 0.1 else 8]))
            if r.random() < 0.2:
                z.comment = r.choice([b"not", b"PK\5\6" + bytes(18)])
    return f.getvalue(), d


def zip_oku(v):
    try:
        with zipfile.ZipFile(io.BytesIO(v)) as z:
            return {i.filename: z.read(i) for i in z.infolist() if not i.is_dir()}
    except Exception:
        return None


def main():
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    r = random.Random(tohum)
    say = {}
    vakalar = []  # (iş, denetçi)
    boylar = [0, 0]  # Entobi, zlib

    def yaz_denet(v):
        def d(x):
            h, z, g = (bytes.fromhex(y) for y in x.split(" "))
            c = zlib.compressobj(6, zlib.DEFLATED, -15)
            en = len(c.compress(v) + c.flush())
            boylar[0] += len(h)
            boylar[1] += en
            return ac("ham", h) == v and ac("zlib", z) == v and ac("gzip", g) == v and len(h) <= en * 1.1 + 32
        return d

    def ac_denet(b, sinir):
        def d(x):
            if b is None:
                return x in ("BOZUK", "BÜYÜK", "DESTEK")
            return x == ("BÜYÜK" if len(b) > sinir else f"[{b.hex()}]")
        return d

    def zip_denet(o, saglam):
        def d(x):
            yazim = "[" + "".join(f"{a.encode().hex()}:{b.hex()}," for a, b in o.items()) + "]"
            if x.startswith("["):
                # Bozulmuşta içeriği CRC, adı iki yerde yazması korur.
                return x == yazim
            # Sağlam dosya ancak kötü ad, yinelenen ad, başka yöntem ya da açıklamaya gizlenmiş ikinci dizin sonu yüzünden reddedilir ("özel").
            return saglam is not True
        return d

    for _ in range(n):
        z = r.random()
        if z < 0.3:
            v = veri(r)
            vakalar.append((f"yaz {v.hex()}", yaz_denet(v)))
        elif z < 0.75:
            tur = r.choice(["ham", "ham", "zlib", "gzip"])
            if tur == "ham" and r.random() < 0.5:
                b = uydur(r)
            else:
                b = sikistir(r, tur, veri(r))
                if tur == "gzip" and r.random() < 0.3:
                    b += bytes(r.randrange(3)) + sikistir(r, tur, veri(r)[:500]) + bytes(r.randrange(3))
                if r.random() < 0.5:
                    b = bozma(r, b)
            c = ac(tur, b)
            say["geçerli" if c is not None else "bozuk"] = say.get("geçerli" if c is not None else "bozuk", 0) + 1
            sinir = r.choice([1 << 30, 1 << 30, 1 << 30, len(c or b""), max(0, len(c or b"") - 1), r.randrange(5000)])
            vakalar.append((f"{tur} {b.hex()} {sinir}", ac_denet(c, sinir)))
        elif z < 0.85:
            d = {f"{r.choice(['k/', ''])}{r.choice('abcşğ')}{i}.txt": veri(r)[:3000] for i in range(r.randrange(5))}
            vakalar.append(("zip " + ",".join(f"{a.encode().hex()}:{b.hex()}" for a, b in d.items()), lambda x, d=d: zip_oku(bytes.fromhex(x)) == d))
        else:
            b, d = zip_yap(r)
            with zipfile.ZipFile(io.BytesIO(b)) as q:
                adlar = [i.filename for i in q.infolist()]
                ozel = len(set(adlar)) != len(adlar) or any(p in ("..", "") for x in adlar for p in x.removesuffix("/").split("/")) or any(i.compress_type == 12 for i in q.infolist()) or b[-22:] == b"PK\5\6" + bytes(18) and len(b) > 22
            saglam = "özel" if ozel else True
            if r.random() < 0.6:
                b, saglam = bozma(r, b), False
            vakalar.append((f"açzip {b.hex()} {1 << 30}", zip_denet(d, saglam)))
    girdi = "".join(v[0] + "\n" for v in vakalar)
    fark = 0
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "s.ent").write_text(SURUCU)
        subprocess.run([ENTOBI, "derle", "s.ent", "-o", "s"], cwd=d, check=True, stdout=subprocess.DEVNULL)
        for ad, k in (("sanal makine", [ENTOBI, "s.ent"]), ("yerel", ["./s"])):
            t = time.time()
            o = subprocess.run(k, cwd=d, input=girdi, capture_output=True, text=True, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
            c = o.stdout.split("\n")[:-1]
            if o.returncode or len(c) != n:
                print(f"{ad}: çıkış {o.returncode}, {len(c)}/{n} satır; duran: {vakalar[min(len(c), n - 1)][0][:300]}\n{o.stderr[-500:]}")
                fark += 1
            for x, v in zip(c, vakalar):
                s = v[0].split(" ")[0] + ("" if x[:1] in "[0123456789abcdef" else " " + x)
                say[s] = say.get(s, 0) + 1
                if not v[1](x):
                    fark += 1
                    if fark <= 4:
                        print(f"✗ {ad} {v[0][:400]}\n  entobi: {x[:200]!r}")
            print(f"{ad}: {time.time() - t:.1f} sn")
    if boylar[0] > boylar[1] * 1.03:
        print(f"✗ toplam boy {boylar[0]}, zlib {boylar[1]}")
        fark += 1
    print(f"tohum {tohum}: {n} vaka {say}, boy/zlib {boylar[0] / max(boylar[1], 1):.3f}, {fark} fark")
    return fark > 0


if __name__ == "__main__":
    sys.exit(main())
