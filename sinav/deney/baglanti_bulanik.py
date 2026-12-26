#!/usr/bin/env python3
"""`standart/bağlantı`: ad çözme ve bağlanma, sahte (çoğu bozuk) yanıt veren ad sunucularına karşı; sanal makine = yerel = model.

  python3 sinav/deney/baglanti_bulanik.py <adet> <tohum>      (IS=4: yan yana süreç)

Ağı olmayan bir kutuda (bwrap) koşar: /etc/hosts ve /etc/resolv.conf üretilir, üç ad sunucusu 127.0.0.1-3 adreslerinin 53. kapısındadır.
"""
import os
import random
import re
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor

KOK = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ENTOBI = os.environ.get("ENTOBI", os.path.join(KOK, "target/release/entobi"))
SUNUCULAR = ["127.0.0.1", "127.0.0.2", "127.0.0.3"]
ACIK_KAPI = 7000

PROGRAM = r'''
kullan standart/bağlantı

fonksiyon tür(h: bağlantı.BağlantıHatası) -> metin
    döndür eşle h
        bağlantı.BağlantıHatası.AdBulunamadı(_) => "HATA AdBulunamadı"
        bağlantı.BağlantıHatası.Bağlanılamadı(_, _) => "HATA Bağlanılamadı"
        bağlantı.BağlantıHatası.SüreDoldu(_) => "HATA SüreDoldu"
        yoksa => "HATA ?"
    son
son

fonksiyon koş(ad: metin, bağ: mantık, süre: tam) -> metin
    eğer değil bağ ise
        döndür (bağlantı.adresler(ad, süre) yakala h => döndür tür(h)).birleştir(" ")
    son
    değişken b = bağlantı.bağlan(ad, 7000, süre) yakala h => döndür tür(h)
    b.yaz(ad.baytlar()) yakala h => döndür "yazma {h.mesaj()}"
    b.yazmayıBitir() yakala h => döndür "bitirme {h.mesaj()}"
    değişken tampon: dizi<bayt> = [0; 3]
    değişken gelen: dizi<bayt> = []
    döngü
        sabit n = b.oku(değiştir tampon) yakala h => döndür "okuma {h.mesaj()}"
        eğer n == 0 ise
            dur
        son
        gelen.ekleHepsi(tampon.dilim(0, n))
    son
    döndür "{b.adres()} {gelen == ad.baytlar()}"
son

döngü
    sabit s = oku()
    eğer s == yok veya s == "" ise
        dur
    son
    sabit p = s.böl("\t")
    yaz(koş(p[0], p[1] == "1", dene p[2].tam()))
son
'''

# ---------------------------------------------------------------- model


class Bozuk(Exception):
    pass


def ad_oku(v, i):
    """(etiketler, ardındaki yer)"""
    r, ardi, en_son = [], None, i
    while True:
        if i >= len(v):
            raise Bozuk
        n = v[i]
        if n == 0:
            return tuple(r), i + 1 if ardi is None else ardi
        if n >= 192:
            if i + 1 >= len(v):
                raise Bozuk
            ardi = i + 2 if ardi is None else ardi
            i = (n & 63) << 8 | v[i + 1]
            if i >= en_son or i < 12:
                raise Bozuk
            en_son = i
            continue
        if n > 63 or i + 1 + n > len(v):
            raise Bozuk
        e = v[i + 1 : i + 1 + n]
        r.append(e.lower())
        if sum(len(x) + 1 for x in r) > 254:
            raise Bozuk
        i += 1 + n


def benim_mi(v, soru):
    """Yanıt bu sorunun mu (numara ayrıca)?"""
    return len(v) >= len(soru) and v[2] & 0xF8 == 0x80 and v[4:6] == b"\0\1" and v[12 : len(soru)].lower() == soru[12:]


def yanit_oku(v, soru, tur):
    """Adres listesi; None: sıradaki sunucuya geçilir."""
    kod = v[3] & 15
    if kod:
        return [] if kod == 3 else None
    try:
        i, k = len(soru), []
        for _ in range(struct.unpack(">H", v[6:8])[0]):
            ad, i = ad_oku(v, i)
            if i + 10 > len(v):
                raise Bozuk
            t, c, _, n = struct.unpack(">HHIH", v[i : i + 10])
            if i + 10 + n > len(v):
                raise Bozuk
            if c == 1:
                k.append((ad, t, i + 10, n))
            i += 10 + n
        ad = ad_oku(soru, 12)[0]
        for _ in range(9):
            r = [v[y : y + n] for a, t, y, n in k if a == ad and t == tur and n == (4 if tur == 1 else 16)]
            takma = [ad_oku(v, y)[0] for a, t, y, n in k if a == ad and t == 5]
            if r:
                return r
            if not takma:
                return []
            ad = takma[-1]
        return []
    except Bozuk:
        return None


def soru_paketi(ad, tur):
    return b"\0\0\1\0\0\1\0\0\0\0\0\0" + b"".join(bytes([len(x)]) + x.encode() for x in ad.split(".")) + b"\0" + struct.pack(">HH", tur, 1)


def cozucu(vaka, tur):
    """(liste ya da None, süren suskunluk var mı)"""
    soru = soru_paketi(vaka["ad"], tur)
    for s in range(3):
        y = vaka["yanitlar"][tur, s]
        if y["kapali"]:
            continue
        for p in y["paketler"]:
            if p["yanlisNo"] or not benim_mi(p["veri"], soru):
                continue
            v = p["veri"]
            if v[2] & 2:
                u = y["tcp"]
                if u is None or len(u) < 2 or len(u) < 2 + struct.unpack(">H", u[:2])[0]:
                    r = None
                else:
                    v = u[2 : 2 + struct.unpack(">H", u[:2])[0]]
                    r = yanit_oku(v, soru, tur) if len(v) >= len(soru) and benim_mi(v, soru) else None
            else:
                r = yanit_oku(v, soru, tur)
            break
        else:
            return "sus"
        if r is not None:
            return r
    # İkinci tur da aynı yanıtları alır.
    return "bitti"


def model(vaka):
    liste = []
    ulasilan = None
    for tur in (1, 28):
        r = cozucu(vaka, tur)
        if isinstance(r, str):
            return ("HATA SüreDoldu", r) if r == "sus" else ("HATA Bağlanılamadı", None)
        for a in r:
            m = socket.inet_ntop(socket.AF_INET if tur == 1 else socket.AF_INET6, a)
            liste.append(m)
            if vaka["bag"] and ulasilan is None and a in (b"\x7f\0\0\1", b"\0" * 15 + b"\1", b"\0" * 4, b"\0" * 16):
                return f"{m} doğru", None
    if vaka["bag"]:
        return "HATA Bağlanılamadı" if liste else "HATA AdBulunamadı", None
    return " ".join(yaz4in6(x) for x in liste) or "HATA AdBulunamadı", None


def yaz4in6(m):
    """inet_ntop "::1.2.3.4" yazar; biz hep onaltılı yazarız."""
    if ":" in m and "." in m:
        b = socket.inet_pton(socket.AF_INET6, m)
        bas, _, _ = m.rpartition(":")
        o = [f"{x:x}" for x in struct.unpack(">HH", b[12:])]
        return bas + ":" + (o[0] + ":" + o[1] if bas != ":" or o[0] != "0" else o[1])
    return m


# ---------------------------------------------------------------- üretici


def yaz_ad(r, ad, yerler, konum):
    """Adı, gelişigüzel sıkıştırarak yazar."""
    c, p = b"", ad.split(".")
    for i in range(len(p)):
        k = ".".join(p[i:])
        if k in yerler and r.random() < 0.7:
            return c + struct.pack(">H", 0xC000 | yerler[k])
        if konum + len(c) < 0x3FFF:
            yerler.setdefault(k, konum + len(c))
        e = p[i].encode()
        if r.random() < 0.2:
            e = e.upper()
        c += bytes([len(e)]) + e
    return c + b"\0"


def adres_uret(r, tur):
    if tur == 1:
        return r.choice([b"\x7f\0\0\1", b"\x7f\0\0\x09", bytes(r.randrange(256) for _ in range(4)), b"\x7f\0\0\x09"])
    return r.choice([b"\0" * 15 + b"\1", b"\0" * 15 + b"\2", bytes(r.choice([0, 0, r.randrange(256)]) for _ in range(16))])


def yanit_uret(r, ad, tur):
    soru = soru_paketi(ad, tur)
    v = bytearray(soru)
    v[2] = 0x84 | r.choice([0, 1])
    v[3] = 0x80 | r.choice([0] * 14 + [2, 3, 3, 5])
    for i in range(12, len(v) - 5):
        if 97 <= v[i] <= 122 and r.random() < 0.2:
            v[i] -= 32
    yerler = {}
    for i in range(len(ad.split("."))):
        k = ".".join(ad.split(".")[i:])
        yerler[k] = 12 + len(ad) - len(k)
    zincir, x = [], ad
    for i in range(r.choice([0, 0, 0, 1, 2, 4, 8, 9, 10])):
        y = r.choice([f"t{i}.baska.test", f"uzun-{i}." + ad, f"t{i}." + "z" * 60 + ".test"])
        zincir.append((x, 5, y))
        x = y
    kayit = zincir + [(x, tur, adres_uret(r, tur)) for _ in range(r.choice([0, 1, 1, 2, 3, 30]))]
    for _ in range(r.randrange(3)):
        kayit.append(r.choice([("yabanci.test", tur, adres_uret(r, tur)), (x, 16, b"\3abc"), (x, 29 - tur, adres_uret(r, 29 - tur)), (x, tur, b"\1\2\3")]))
    if r.random() < 0.05:
        kayit.append((x, 5, ad))
    if r.random() < 0.3:
        r.shuffle(kayit)
    for a, t, d in kayit:
        v += yaz_ad(r, a, yerler, len(v))
        v += struct.pack(">HHI", t, 1 if r.random() < 0.97 else 3, 60)
        if t == 5:
            d = yaz_ad(r, d, yerler, len(v) + 2)
        v += struct.pack(">H", len(d)) + d
    v[6:8] = struct.pack(">H", len(kayit) + (r.random() < 0.03))
    if r.random() < 0.2:
        for _ in range(r.randrange(1, 4)):
            if len(v) <= 12:
                break
            i = r.randrange(len(soru), len(v)) if len(v) > len(soru) else r.randrange(2, len(v))
            k = r.randrange(4)
            if k == 0:
                v[i] = r.choice([0, 1, 63, 64, 192, 193, 255, r.randrange(256)])
            elif k == 1:
                del v[i:]
            elif k == 2:
                v[i : i + 2] = struct.pack(">H", 0xC000 | r.randrange(len(v)))
            else:
                v[2 + r.randrange(10)] = r.randrange(256)
    return bytes(v)


def vaka_uret(r, i):
    # Türkçe adların punycode yazımı Python'unkiyle karşılaştırılır.
    e = r.choice(["ad", "çay", "İğne-ŞIK", "ağaçlıköy", "BÜYÜK", "日本", "a_b", "a-ı-ü-b", "ışığın"]) + str(i)
    if r.random() < 0.05:
        e = "u" * (63 - len(str(i))) + str(i)  # en uzun parça
    yazim = f"{e}.{r.choice(['test', 'Örnek.test', 'uzunca.bir.alan.test'])}{r.choice(['', '.'])}"
    if r.random() < 0.05:
        # En uzun ad: 253 harf.
        yazim = f"b{i}.uzun.test"
        yazim = "k" * ((253 - len(yazim)) % 60 - 1 or 1) + "." + yazim if (253 - len(yazim)) % 60 > 1 else yazim
        while len(yazim) + 60 <= 253:
            yazim = "m" * 59 + "." + yazim
    ad = ".".join(etiket(x) for x in yazim.rstrip(".").split("."))
    y = {}
    for t in (1, 28):
        for s in range(3):
            paketler = []
            for _ in range(r.choice([0] * 5 + [1, 2])):
                v = yanit_uret(r, ad, t)
                paketler.append(r.choice([{"veri": v, "yanlisNo": r.choice([0x101, 1, 0x100])}, {"veri": v[: r.randrange(12)], "yanlisNo": False},
                                          {"veri": yanit_uret(r, "x" + ad, t), "yanlisNo": False}, {"veri": v[:2] + b"\1" + v[3:], "yanlisNo": False}]))  # fmt: skip
            if r.random() < 0.98:
                v = yanit_uret(r, ad, t)
                if r.random() < 0.1:
                    v = v[:2] + bytes([v[2] | 2]) + v[3:]
                paketler.append({"veri": v, "yanlisNo": False})
            u = yanit_uret(r, ad, t)
            u = struct.pack(">H", len(u) + r.choice([0] * 9 + [1, -1])) + u
            u = r.choice([u] * 8 + [None, u[: r.randrange(len(u))]])
            y[t, s] = {"paketler": paketler, "tcp": u, "kapali": False, "tohum": r.random()}
    v = {"yazim": yazim, "ad": ad, "bag": r.random() < 0.3, "yanitlar": y}
    v["beklenen"], neden = model(v)
    v["sure"] = 250 if neden else 30000
    return v


def etiket(x):
    x = re.sub("[A-Z]", lambda m: m[0].lower(), x).replace("İ", "i").lower()
    return x if x.isascii() else "xn--" + x.encode("punycode").decode()


def durgun(r):
    """Ağa sorulmayan adlar: sayısal adresler, /etc/hosts, yanlış yazımlar. (ad, beklenen) ve hosts dosyası."""
    satir, bilinen, c = [], {}, []
    for i in range(30):
        a = socket.inet_ntop(*r.choice([(socket.AF_INET, adres_uret(r, 1)), (socket.AF_INET6, adres_uret(r, 28))]))
        adlar = [r.choice([f"ev{r.randrange(20)}", f"Ev{r.randrange(20)}.yerel"]) for _ in range(r.randrange(1, 4))]
        bozuk = r.random() < 0.1
        satir.append(("1.2.3 " if bozuk else a + r.choice([" ", "\t", "  \t"])) + r.choice([" ", "\t"]).join(adlar) + r.choice(["", " # ev99", "#x", "\r"]))
        for x in {re.sub("[A-Z]", lambda m: m[0].lower(), x) for x in adlar}:
            if not bozuk:
                bilinen.setdefault(x, []).append(yaz4in6(a))
    satir.insert(5, "# 9.9.9.9 ev0")
    for ad, l in bilinen.items():
        c.append((ad.capitalize(), " ".join(sorted(l, key=lambda x: ":" in x))))
    for _ in range(300):
        k = r.randrange(4)
        if k < 2:
            b = adres_uret(r, 28)
            m = socket.inet_ntop(socket.AF_INET6, b)
            if k:
                m = r.choice([":".join(f"{x:04X}" for x in struct.unpack(">8H", b)), ":".join(f"{x:x}" for x in struct.unpack(">6H", b[:12])) + ":" + socket.inet_ntoa(b[12:])])
            if r.random() < 0.4:
                m = list(m)
                m[r.randrange(len(m)) :][:1] = r.choice([":", "::", "g", "", "1", ".", "12345"])
                j = r.randrange(len(m) + 1)
                m[j:j] = r.choice([":", "::", "g", "", "1", ".", "12345"])
                m = "".join(m)
            if ":" not in m:
                continue
            aile = socket.AF_INET6
        else:
            m = ".".join(r.choice(["0", "1", "00", "01", "255", "256", "99", "", "a", "1000", "٣"][: r.choice([5, 11])]) for _ in range(r.choice([3, 4, 4, 4, 5])))
            if not re.fullmatch("[0-9.]*[0-9]", m):
                continue
            aile = socket.AF_INET
        try:
            c.append((m, yaz4in6(socket.inet_ntop(aile, socket.inet_pton(aile, m)))))
        except OSError:
            c.append((m, "HATA AdBulunamadı"))
    for m in ["", ".", "a..b", ".a", "a b", "a/b", "x" * 64, "x" * 64 + ".test", ".".join(["x" * 60] * 5), "é" * 60, "a\u0301?", "ev..yerel"]:
        c.append((m, "HATA AdBulunamadı"))
    c += [("localhost", "127.0.0.1"), ("LocalHost.", "127.0.0.1"), ("a.localhost", "127.0.0.1")]
    return "\n".join(satir) + "\n", c


# ---------------------------------------------------------------- kutunun içi


BOZUK_SORU = []


def sunucu(ip, sira, vakalar):
    bul = {v["ad"]: v for v in vakalar}
    udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    udp.bind((ip, 53))
    tcp = socket.create_server((ip, 53), backlog=128)

    def sor(q):
        ad, i = ad_oku(q, 12)
        # Sorunun her baytı bellidir (numarası dışında).
        if q[2:] != soru_paketi(b".".join(ad).decode(), struct.unpack(">H", q[i : i + 2])[0])[2:]:
            BOZUK_SORU.append(q.hex())
        return bul[b'.'.join(ad).decode()]["yanitlar"][struct.unpack(">H", q[i : i + 2])[0], sira]

    def dinle_udp():
        while True:
            q, kim = udp.recvfrom(4096)
            for p in sor(q)["paketler"]:
                no = struct.pack(">H", struct.unpack(">H", q[:2])[0] ^ p["yanlisNo"])
                udp.sendto((no + p["veri"][2:])[: len(p["veri"])], kim)

    def karsila(s):
        with s:
            q = s.recv(4096)
            y = sor(q[2:])
            if y["tcp"] is None:
                return
            v, r = y["tcp"][:2] + q[2:4] + y["tcp"][4:], random.Random(y["tohum"])
            v = v[: len(y["tcp"])]
            i = 0
            try:
                while i < len(v):
                    n = r.choice([1, 2, 50, 5000])
                    s.sendall(v[i : i + n])
                    i += n
                    time.sleep(0.0005)
            except OSError:
                pass

    def dinle_tcp():
        while True:
            threading.Thread(target=karsila, args=(tcp.accept()[0],), daemon=True).start()

    for f in (dinle_udp, dinle_tcp):
        threading.Thread(target=f, daemon=True).start()


def yanki(aile, ip):
    s = socket.create_server((ip, ACIK_KAPI), family=aile, backlog=128)
    while True:
        c, _ = s.accept()
        with c:
            v = b""
            while p := c.recv(100):
                v += p
            c.sendall(v)


def icerde(adet, tohum, d):
    r = random.Random(tohum)
    _, sabit = durgun(random.Random(tohum + "d"))
    vakalar = [vaka_uret(r, i) for i in range(adet)]
    for i, ip in enumerate(SUNUCULAR):
        sunucu(ip, i, vakalar)
    for a in ((socket.AF_INET, "127.0.0.1"), (socket.AF_INET6, "::1")):
        threading.Thread(target=yanki, args=a, daemon=True).start()
    time.sleep(0.05)
    hepsi = [(m, 0, 5000, b, None) for m, b in sabit] + [(v["yazim"], int(v["bag"]), v["sure"], v["beklenen"], v) for v in vakalar]
    girdi = "".join(f"{a}\t{b}\t{s}\n" for a, b, s, _, _ in hepsi)
    fark = 0
    for ad, k in (("sanal makine", [os.path.join(d, "entobi"), os.path.join(d, "p.ent")]), ("yerel", [os.path.join(d, "p")])):
        o = subprocess.run(k, input=girdi, capture_output=True, text=True)
        c = o.stdout.split("\n")[:-1]
        if o.returncode or len(c) != len(hepsi):
            fark += 1
            print(f"✗ {ad}: çıkış {o.returncode}, {len(c)}/{len(hepsi)} satır, duran {hepsi[min(len(c), len(hepsi) - 1)][:3]}\n{o.stderr[-500:]}")
        for x, h in zip(c, hepsi):
            if x != h[3]:
                fark += 1
                if fark < 4:
                    print(f"✗ {ad} {h[:3]}\n  entobi: {x[:300]}\n  model:  {h[3][:300]}\n  {str(h[4] and h[4]['yanitlar'])[:1500]}")
    if BOZUK_SORU:
        fark += 1
        print("✗ ad sorgusu yanlış yazılmış:", BOZUK_SORU[0])
    tur = {}
    for h in hepsi:
        k = h[3] if h[3].startswith("HATA") else "bulundu"
        tur[k] = tur.get(k, 0) + 1
    print("SONUÇ", len(hepsi), fark, repr(tur))


def main():
    if sys.argv[1] == "--icerde":
        return icerde(int(sys.argv[2]), sys.argv[3], sys.argv[4])
    adet, tohum = int(sys.argv[1]), sys.argv[2]
    isci, t = int(os.environ.get("IS", 4)), time.time()
    with tempfile.TemporaryDirectory() as d:
        with open(os.path.join(d, "p.ent"), "w") as f:
            f.write(PROGRAM)
        subprocess.run([ENTOBI, "derle", os.path.join(d, "p.ent"), "-o", os.path.join(d, "p")], check=True, stdout=subprocess.DEVNULL)
        with open(os.path.join(d, "resolv.conf"), "w") as f:
            f.write("# sınama\noptions edns0\n" + "".join(f"nameserver\t{x}\n" for x in SUNUCULAR) + "nameserver 127.0.0.4\nsearch yok.test\n")

        def biri(i):
            k = f"{tohum}-{i}"
            hosts = os.path.join(d, f"hosts{i}")
            with open(hosts, "w", newline="") as f:
                f.write(durgun(random.Random(k + "d"))[0])
            komut = ["bwrap", "--unshare-user", "--unshare-net", "--unshare-pid", "--die-with-parent", "--uid", "0", "--gid", "0", "--cap-add", "CAP_NET_BIND_SERVICE",
                     "--ro-bind", "/usr", "/usr", "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib", "/lib64", "--symlink", "usr/bin", "/bin",
                     "--dev", "/dev", "--proc", "/proc", "--ro-bind", d, "/is", "--ro-bind", ENTOBI, "/is/entobi", "--ro-bind", os.path.abspath(__file__), "/is/s.py",
                     "--ro-bind", hosts, "/etc/hosts", "--ro-bind", os.path.join(d, "resolv.conf"), "/etc/resolv.conf",
                     "--setenv", "PYTHONDONTWRITEBYTECODE", "1", "python3", "/is/s.py", "--icerde", str(adet // isci), k, "/is"]  # fmt: skip
            return subprocess.run(komut, capture_output=True, text=True)

        # Bağlama noktaları önceden bulunmalı: klasör salt okunur bağlanır.
        for x in ("entobi", "s.py"):
            open(os.path.join(d, x), "w").close()
        with ThreadPoolExecutor(isci) as h:
            s = list(h.map(biri, range(isci)))
    n = fark = 0
    tur = {}
    for o in s:
        m = re.search(r"SONUÇ (\d+) (\d+) (.*)", o.stdout)
        if not m:
            fark += 1
            print("✗ kutu:", o.stdout[-500:], o.stderr[-1500:])
            continue
        if int(m[2]):
            print(o.stdout[:4000])
        n, fark = n + int(m[1]), fark + int(m[2])
        for k, a in eval(m[3]).items():
            tur[k] = tur.get(k, 0) + a
    print(f"tohum {tohum}: {n} ad ({', '.join(f'{k}: {a}' for k, a in sorted(tur.items()))}), {fark} fark, {time.time() - t:.1f} sn")
    return bool(fark)


if __name__ == "__main__":
    sys.exit(main())
