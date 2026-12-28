#!/usr/bin/env python3
"""Web sunucusu: aynı istekler (çoğu bozuk) sunuculara yan yana gönderilir, yanıtlar bayt bayt aynı olmalı.

  python3 sinav/deney/web_bulanik.py <adet> <tohum> [--karsi <entobi ikilisi>]

  python3 sinav/deney/web_bulanik.py <adet> <tohum> --windows   aynı istekler gerçek Windows'ta koşan iki sunucuya da gider (`windows_sina.py`nin
      makinesi, `windows_kopru.rs`): derlenen program ve `entobi.exe`; ölçüt buradaki yerel sunucu

Sunucular: sanal makine ve yerel derleme (`entobi derle`); `--karsi` verilirse o ikilinin sanal makinesi de katılır (eski sürümle
karşılaştırma). İstekler parça parça da gönderilir; sonda zaman aşımı ve kalabalık bağlantı senaryoları koşar (yaklaşık 12 sn).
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
IKILI = os.environ.get("ENTOBI") or os.path.join(KOK, "target/release/entobi")

PROGRAM = r'''
kullan standart/web

fonksiyon karşıla(i: web.İstek) -> web.Yanıt fırlatır Hata
    eğer i.yol == "/hata" ise
        fırlat "bilinçli: {i.sorgu}"
    son
    eğer i.yol == "/uyu" ise
        uyu(300)
    son
    eğer i.yol == "/panik" ise
        panik("bilinçli")
    son
    değişken y = web.metinYanıt("{i.yöntem}|{i.yol}|{i.parçalar}|{i.sorgu}|{i.form}|{i.başlıklar}|{i.gövde}")
    değişken d = i.sorgu.al("durum")
    eğer d != yok ise
        y.durum = d.tam() yakala _ => 777
    son
    değişken a = i.sorgu.al("ad")
    eğer a != yok ise
        y.başlıklar[a] = i.sorgu.al("değer") ?? ""
    son
    döndür y
son

dene web.sunucuBaşlat(0, karşıla)
'''


class Sunucu:
    def __init__(self, ad, komut):
        self.ad = ad
        self.surec = subprocess.Popen(komut, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        satir = self.surec.stdout.readline()
        m = re.search(r"localhost:(\d+)", satir)
        if not m:
            sys.exit(f"{ad}: sunucu başlamadı: {satir!r} {self.surec.stderr.read()[:500]}")
        self.port = self.kapi = int(m.group(1))
        self.gunluk = []
        threading.Thread(target=lambda: self.gunluk.extend(self.surec.stdout), daemon=True).start()

    def ac(self):
        return socket.create_connection(("127.0.0.1", self.kapi))

    def gonder(self, parcalar, kapat=False, bekle=20.0):
        """Parçaları gönderir, bağlantı kapanana dek okur. Portlar farklı olduğu için istekte @PORT@ yer tutucusu kullanılır."""
        s = self.ac()
        s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        s.settimeout(bekle)
        try:
            for i, p in enumerate(parcalar):
                if i:
                    time.sleep(0.002)
                s.sendall(p.replace(b"@PORT@", b"%05d" % self.port))
            if kapat:
                s.shutdown(socket.SHUT_WR)
        except OSError:
            pass
        out = b""
        try:
            while True:
                b = s.recv(65536)
                if not b:
                    break
                out += b
        except ConnectionResetError:
            out += b"<SIFIRLANDI>"
        except TimeoutError:
            out += b"<BEKLEDI>"
        s.close()
        return out.replace(b"%05d" % self.port, b"@PORT@")


class Uzak(Sunucu):
    """Sanal makinedeki sunucu: `port` onun dinlediği, `kapi` burada ona açılan kapı."""

    def __init__(self, ad, kapi, bilgi):
        self.ad, self.kapi, self.surec, self.kod, self.gunluk = ad, kapi, self, None, []
        c = bilgi.accept()[0]
        f = c.makefile(encoding="utf-8", errors="replace")
        self.port = int(re.search(r"localhost:(\d+)", f.readline()).group(1))
        self.bitti, self.kes = threading.Event(), lambda: c.shutdown(socket.SHUT_RDWR)
        threading.Thread(target=self.dinle, args=(f,), daemon=True).start()

    def dinle(self, f):
        for x in f:
            if x.startswith("çıkış "):
                self.kod = int(x.split()[1])
            else:
                self.gunluk.append(x)
        self.bitti.set()

    def poll(self):
        return self.kod

    def wait(self, sure):
        self.bitti.wait(sure)
        return self.kod

    def kill(self):
        try:
            self.kes()
        except OSError:
            pass


def windows_ac(d, kaynak):
    """Sanal makineyi açar; (sunucular, makinenin kapanmasını bekleyen)."""
    import windows_sina as w

    subprocess.run([IKILI, "derle", kaynak, "--hedef", "windows", "-o", f"{d}/yanki"], env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"}, check=True, capture_output=True)
    dosyalar = {"kopru.exe": w.yardimci("windows_kopru"), "yanki.exe": open(f"{d}/yanki.exe", "rb").read(), "yanki.ent": open(kaynak, "rb").read(), "entobi.exe": open(w.EXE, "rb").read()}
    yer = [socket.create_server(("127.0.0.1", 0)) for _ in range(4)]
    (b1, b2), kapilar = yer[:2], [x.getsockname()[1] for x in yer[2:]]
    [x.close() for x in yer[2:]]
    # Köprü istek başına bir kapı harcar; Windows'un olağan 16.000 kapısı binlerce istekte tükenir.
    s = ["netsh int ipv4 set dynamicport tcp start=10000 num=55000 >nul", f"start /b kopru.exe --sunucu 10.0.2.2:{b1.getsockname()[1]} 5001 yanki.exe", f"kopru.exe --sunucu 10.0.2.2:{b2.getsockname()[1]} 5002 entobi.exe yanki.ent"]
    dosyalar["kos.bat"] = ("@echo off\r\n" + "\r\n".join(s) + "\r\n").encode()
    ag = "".join(f",hostfwd=tcp:127.0.0.1:{k}-:{i}" for k, i in zip(kapilar, (5001, 5002)))
    h = ThreadPoolExecutor(1)
    is_ = h.submit(w.windowsta, ["cmd /c kos.bat"], dosyalar, 600, ag, None)
    b1.settimeout(180)
    b2.settimeout(180)
    return [Uzak("windows yerel", kapilar[0], b1), Uzak("windows vm", kapilar[1], b2)], is_


AD = ["Host", "host", "Origin", "Sec-Fetch-Site", "Content-Length", "Transfer-Encoding", "Expect", "Accept", "Cookie", "X-I", "Content-Type",
      "X Bad", "", "Ünlü", "a:b", "X\x01", "!#$%&'*+-.^_`|~", "CONNECTION", "content-length"]
DEGER = {
    "host": ["localhost", "localhost:@PORT@", "127.0.0.1", "[::1]:80", "[::1", "[::1]x", "[::2]", "LOCALHOST:1", "a.localhost", ".localhost", "x.LocalHost:2",
             "evil.com", "localhost.evil.com", "127.0.0.2", "a:b:c", "localhost:", ":", "", "LOCALHOſT", "[]", "][", "kötülocalhost", "xlocalhost:1"],
    "origin": ["http://localhost:@PORT@", "HTTP://LOCALHOST:@PORT@", "null", "http://evil.com", "https://localhost", "http://localhost", "", "http://"],
    "sec-fetch-site": ["cross-site", "Cross-Site", "same-origin", "none", ""],
    "content-length": ["0", "3", "5", "3,3", "3, 3", "3,4", "0,3", "0,0", "-1", "+3", "", ",", "3 3", "٣", "1048576", "1048577", "99999999999999999999", "003",
                       "18446744073709551615,18446744073709551616", "3\t", "\u00a03", "9223372036854775807"],
    "transfer-encoding": ["chunked", "identity", ""],
    "expect": ["100-continue", "100-Continue", "200-ok", ""],
    "content-type": ["application/x-www-form-urlencoded", "Application/X-WWW-FORM-urlencoded; charset=utf-8", "text/plain", "APPLİCATION/x-www-form-urlencoded"],
}
GENEL = ["a", "ç ş", "\ta\t ", "x\x01y", "x\x7fy", "x\u0085y", "x\ty", "", "  ", "a\rb", "İIıi", "\u00a0a\u00a0", "😀"]
HEDEF = ["/", "/a/b", "/%C5%9F/x", "/çay?ad=ş", "/?a=1&b=2&a=3", "/%zz%4", "/%FF", "/%EF%BF%BD", "/a+b?c+d=e%20f", "/?ad=X-A&de%C4%9Fer=1%0d%0aB:2",
         "/?ad=Content-Length&de%C4%9Fer=5", "/?ad=X-Frame-Options&de%C4%9Fer=SAMEORIGIN", "/?ad=Content-Type&de%C4%9Fer=x/y", "/?durum=404",
         "/?durum=599&x", "/?durum=204", "/?durum=304&ad=content-type&de%C4%9Fer=a/b", "/?durum=600", "/?durum=199", "/?durum=299", "/?durum=abc", "/hata?x=%3Cb%3E", "/a\x01", "/a\x7f", "/a\u0085b", "http://x/",
         "*", "", "//a///b/", "/?%FF%E2%82=1", "/?=&&=x&y", "/a?b?c", "/?ad=X&de%C4%9Fer=%C2%85", "/%", "/%4", "/%41%", "/?ad=%C3%BC", "/%2B+", "/%00"]
YONTEM = ["GET", "GET", "POST", "POST", "HEAD", "PUT", "DELETE", "OPTIONS", "TRACE", "get", "G@T", "", "ÇEK", "PATCH"]
SURUM = ["HTTP/1.1"] * 12 + ["HTTP/1.0", "HTTP/1.0", "HTTP/2.0", "HTTP/", "http/1.1", "", "HTTP/1.1 ", "XTTP/1.1"]
GOVDE = ["", "abc", "ad=%C3%87a+b&c", "ç", "a=1&a=2&=3&&d", "çç", "0123456789", "a=\xff"]


def uret(r):
    """(parçalar, gönderim kapatılsın mı)"""
    if r.random() < 0.02:
        ham = bytes(r.choice(b"GET /\r\n: H\x00\xff") for _ in range(r.randint(1, 60)))
        return bol(r, ham), True
    son = lambda: r.choice(["\r\n"] * 9 + ["\n"])
    temiz = r.random() < 0.5
    y = r.choice(YONTEM[:8] if temiz else YONTEM)
    h = r.choice(HEDEF)
    s = "HTTP/1.1" if temiz else r.choice(SURUM)
    ham = r.choice(["", "", "", "", "\r\n", "\n\r\n"]) + r.choice([" "] * 30 + ["  "]).join([y, h, s]) + son()
    if temiz or r.random() < 0.8:
        ham += "Host:" + r.choice(["", " "]) + (r.choice(["localhost", "localhost:@PORT@"]) if temiz else r.choice(DEGER["host"])) + son()
    govde = r.choice(GOVDE).encode("latin-1" if r.random() < 0.1 else "utf-8", "replace")
    for _ in range(r.choice([0, 1, 1, 2, 3])):
        a = r.choice(AD[2:11] if temiz else AD)
        d = r.choice(DEGER.get(a.lower(), GENEL))
        if a.lower() == "content-length" and r.random() < 0.7:
            d = str(len(govde))
        ham += a + r.choice([":"] * 20 + ["", " :"]) + r.choice(["", " ", "\t"]) + d + son()
        if r.random() < 0.02:
            ham += " katlı: 1" + son()
    if r.random() < 0.3:
        ham += f"Content-Length: {len(govde)}" + son()
    if r.random() < 0.01:
        ham += "".join(f"X-{i}: {i}\r\n" for i in range(r.choice([95, 98, 99, 100, 101])))
    if r.random() < 0.02:
        ham += "X-Uzun: " + "a" * r.choice([8000, 16000, 25000, 40000]) + "b" * r.randint(0, 400) + "\r\n"
    ham = ham.encode() + r.choice([b"\r\n"] * 9 + [b"\n"]) + govde
    if r.random() < 0.03:
        i = r.randrange(len(ham))
        ham = ham[:i] + bytes([r.randrange(256)]) + ham[i + 1:]
    if r.random() < 0.03:
        ham = ham[: r.randrange(1, len(ham) + 1)]
    # Eksik kalan istekte sunucu beklemesin: gönderim yönü kapatılır.
    return bol(r, ham), True


def bol(r, ham):
    k = r.choice([0, 0, 0, 1, 2, 5])
    yer = sorted(r.randrange(1, len(ham)) for _ in range(k)) if len(ham) > 1 else []
    # Yer tutucu bölünürse sunucuya göre farklı boy çıkmasın.
    yer = [y for y in yer if b"@PORT@" not in ham[max(0, y - 5): y + 5]]
    return [ham[a:b] for a, b in zip([0] + yer, yer + [len(ham)]) if a < b] or [ham]


def senaryolar(s):
    """Zamana bağlı davranışlar; hepsi aynı anda koşar."""
    ist = b"GET /tamam HTTP/1.1\r\nHost: localhost\r\n\r\n"

    def sessiz():
        t = time.time()
        return s.gonder([]), 9 < time.time() - t < 14

    def yarim():
        t = time.time()
        return s.gonder([b"GET / HTTP/1.1\r\nHos"]), 9 < time.time() - t < 14

    def yarim_govde():
        t = time.time()
        return s.gonder([b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 9\r\n\r\nabc"]), 9 < time.time() - t < 14

    def surdur():
        c = s.ac()
        c.settimeout(5)
        c.sendall(b"POST / HTTP/1.1\r\nHost: localhost\r\nExpect: 100-continue\r\nContent-Length: 3\r\n\r\n")
        ilk = c.recv(100)
        c.sendall(b"abc")
        son = b""
        while b := c.recv(9999):
            son += b
        return ilk, son

    def buyuk(n):
        g = b"\xc3\xa7" * (n // 2)
        return s.gonder([b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: %d\r\n\r\n" % len(g) + g])

    def gec_govde():
        # Reddedilen isteğin gövdesi yanıttan sonra gelir: bağlantı sıfırlanmamalı.
        c = s.ac()
        c.settimeout(5)
        c.sendall(b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 9000000\r\n\r\n")
        out = b""
        try:
            for _ in range(5):
                time.sleep(0.1)
                c.sendall(b"a" * 50000)
            c.shutdown(socket.SHUT_WR)
            while b := c.recv(9999):
                out += b
        except OSError as e:
            out += b"<" + type(e).__name__.encode() + b">"
        return out

    def giden():
        # İstemci yanıtı beklemeden bağlantıyı sıfırlar; sunucu ayakta kalmalı.
        for _ in range(3):
            c = s.ac()
            c.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))
            c.sendall(b"GET /uyu HTTP/1.1\r\nHost: localhost\r\n\r\n")
            time.sleep(0.05)
            c.close()
        return s.gonder([ist])

    def sinirda():
        # Tam sınır kadar bitmemiş başlık hemen reddedilir, süre dolması beklenmez.
        b = b"GET / HTTP/1.1\r\nX: "
        t = time.time()
        return s.gonder([b + b"a" * (16384 - len(b))]), time.time() - t < 8

    def fazlalik():
        return s.gonder([b"POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 1\r\n\r\n" + b"z" * 8000])

    with ThreadPoolExecutor(12) as h:
        isler = [h.submit(f) for f in (sessiz, yarim, yarim_govde, surdur, gec_govde, giden, sinirda, fazlalik)] + [h.submit(buyuk, n) for n in (1 << 20, (1 << 20) + 2, 3 << 20)]
        out = [i.result() for i in isler]
    # Sessiz bağlantılar dururken çalışan istek; 64'ten sonrası 503.
    bos = [s.ac() for _ in range(60)]
    time.sleep(0.2)
    out.append(s.gonder([ist]))
    bos += [s.ac() for _ in range(4)]
    time.sleep(0.2)
    out.append(s.gonder([ist]))
    for b in bos:
        b.close()
    time.sleep(0.3)
    out.append(s.gonder([ist]))
    # Aynı anda 100 istek; ilki işlenirken ötekiler sıraya girer.
    with ThreadPoolExecutor(100) as h:
        out.append(sorted(h.map(lambda i: s.gonder([b"GET /uyu HTTP/1.1\r\nHost: localhost\r\n\r\n" if i == 0 else ist]), range(100))))
    # Panik: açık isteğe 500, süreç 101.
    p = s.gonder([b"GET /panik HTTP/1.1\r\nHost: localhost\r\n\r\n"]) if s.surec.poll() is None else None
    out.append((p, s.surec.wait(5)))
    return out


# Yön ve satır işaretleri: günlüğü okuyanı yanıltır.
GIZLI = re.compile("[\x00-\x1f\x7f-\x9f\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069]")
SATIR = re.compile(r"\S+ .* → \d{3} \(\d+ ms\)|  hata: .*")


def gunluk_denetle(ss, r):
    """Günlükte istek başına tek satır: yolda satır sonu, uçbirim komutu, yön işareti olsa da."""
    kotu = 0
    for s in ss:
        once = len(s.gunluk); n = 200
        for _ in range(n):
            parca = [r.choice(["%0A", "%0D", "%1B[31m", "%C2%9B", "%E2%80%AE", "%E2%80%A8", "%5Cx0a", "%00", "%7F", "GET%20/x%20→%20200%20(0%20ms)", "ş", "a", "%F0%9F%98%80"]) for _ in range(r.randint(1, 5))]
            s.gonder([f"GET /{''.join(parca)} HTTP/1.1\r\nHost: localhost\r\n\r\n".encode()])
        time.sleep(0.3)
        yeni = [x.rstrip("\n") for x in s.gunluk[once:]]
        bozuk = [x for x in (y.rstrip("\n") for y in s.gunluk) if GIZLI.search(x) or not SATIR.fullmatch(x)]
        istek = sum(not x.startswith("  ") for x in yeni)
        if bozuk or not 0 < istek <= n:
            kotu += 1
            print("GÜNLÜK", s.ad, f"{n} istek, {istek} satır; bozuk {len(bozuk)}:", bozuk[:3])
        else:
            print(f"günlük ({s.ad}): {len(s.gunluk)} satır, {n} istekten {istek} satır, bozuk 0")
    return kotu


def main():
    adet, tohum = int(sys.argv[1]), int(sys.argv[2])
    karsi = sys.argv[sys.argv.index("--karsi") + 1] if "--karsi" in sys.argv else None
    with tempfile.TemporaryDirectory() as d:
        kaynak = os.path.join(d, "yanki.ent")
        open(kaynak, "w").write(PROGRAM)
        komutlar = [("vm", [IKILI, kaynak])]
        if "--yalniz-vm" not in sys.argv:
            p = os.path.join(d, "yanki")
            c = subprocess.run([IKILI, "derle", kaynak, "-o", p], env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"}, capture_output=True, text=True)
            if c.returncode:
                sys.exit(f"yerel derleme başarısız:\n{(c.stdout + c.stderr)[:1500]}")
            komutlar.append(("yerel", [p]))
        if karsi:
            komutlar.append(("karşı", [karsi, kaynak]))
        ss, makine = [Sunucu(*k) for k in komutlar], None
        if "--windows" in sys.argv:
            uzak, makine = windows_ac(d, kaynak)
            ss = ss[1:] + uzak
        try:
            fark, durum = 0, {}
            r = random.Random(tohum)
            istekler = [uret(r) for _ in range(adet)]

            def kos(i):
                return [s.gonder(*istekler[i]) for s in ss]

            with ThreadPoolExecutor(16) as h:
                for i, y in enumerate(h.map(kos, range(adet))):
                    # 24.12.2026'dan önceki sürümlerde başlık sınırı paketlerin bölünüşüne göre 24 KiB'a dek esniyordu.
                    if karsi and b"16 KiB" in y[0]:
                        y.pop()
                    durum[y[0][9:12]] = durum.get(y[0][9:12], 0) + 1
                    # Parçalı istekte ara yanıt gövdenin o ana dek yetişip yetişmediğine bağlıdır: ikisi de doğrudur.
                    if len(istekler[i][0]) > 1:
                        y = [x.removeprefix(b"HTTP/1.1 100 Continue\r\n\r\n") for x in y]
                    if len(set(y)) > 1:
                        fark += 1
                        if fark <= 5:
                            print("FARK", b"".join(istekler[i][0])[:400])
                            for s, x in zip(ss, y):
                                print("  ", s.ad, x[:400])
            print(f"{adet} istek, fark {fark}; durumlar:", " ".join(f"{(k or b'-').decode('latin-1')}:{v}" for k, v in sorted(durum.items())))
            fark += gunluk_denetle(ss, r)
            with ThreadPoolExecutor(len(ss)) as h:
                sen = list(h.map(senaryolar, ss))
            for k, y in enumerate(zip(*sen)):
                if any(x != y[0] for x in y):
                    fark += 1
                    print("SENARYO FARKI", k)
                    for s, x in zip(ss, y):
                        print("  ", s.ad, str(x)[:500])
            print(f"{len(sen[0])} senaryo bitti")
        finally:
            for s in ss:
                s.surec.kill()
            if makine and (kalan := makine.result()["cmd /c kos.bat"][1].strip()):
                print("Windows:", kalan[:1500])
    sys.exit(1 if fark else 0)


main()
