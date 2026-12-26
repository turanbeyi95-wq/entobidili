#!/usr/bin/env python3
"""`standart/veritabanı` (öneri 021): rastgele işlemler, elektrik kesintisi, bozulmuş dosya; sanal makine ve yerel derleme.

  python3 sinav/deney/veritabani_bulanik.py 60 <tohum>             # oturum sayısı; her oturumda onlarca kaydetme
  SAKLA=<klasör> KUTUSUZ=1 …                                       # fark çıkaran dosyayı ve komutları yazar

Üç denetim, her oturumda:
1. Yanıtlar bellekteki modelle aynıdır; her oturum sonunda dosya, modülden habersiz bir okuyucuyla (`denetle`) baştan sona okunur: sıra,
   derinlik, denetim toplamları, her sayfa tam bir kez kullanılmış ya da boş listesinde, içerik = model.
2. Kesinti: programın gerçek yazma çağrıları `ptrace` ile kaydedilir. Rastgele kesinti anlarında, kesinleşmemiş yazmaların rastgele bir
   kısmı 512 baytlık parçalarla uygulanır. Kalan dosya son "tamam" denen kaydetmeyi içermeli, içeriği bir kaydetmenin tam sonucu olmalı.
   Bazı anlarda program yalnız durdurulmuş sayılır (disk önbelleği durur), ikinci oturum onun üstünden sürer, kesinti orada olur.
3. Bozulmuş baytlar: program ya doğru yanıt ya da hata verir; panik ve bitmeyen döngü yoktur. Yarısında denetim toplamları yeniden
   hesaplanır (bilerek hazırlanmış dosya): yanıt anlamsız olabilir, panik ve bitmeyen döngü yine yoktur.
4. Disk hatası: bir yazma ya da kesinleştirme hata döndürür; kesinleşmeyen yazmalar önbellekte görünür ama diske hiç geçmeyebilir.
"""

import ctypes
import os
import random
import shutil
import subprocess
import sys
import tempfile
import time
import zlib
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from dosya_bulanik import HATA, Regs, kutuda  # noqa: E402

ENTOBI = os.path.abspath(os.environ.get("ENTOBI", "target/release/entobi"))
SAYFA, SIGAN = 4096, 4088

PROGRAM = r'''
kullan standart/veritabanı
kullan standart/özet

fonksiyon değer(m: metin) -> dizi<bayt>
    sabit p = m.böl(":")
    sabit t = p[0].tam() yakala _ => 0
    sabit n = p[1].tam() yakala _ => 0
    değişken r: dizi<bayt> = []
    her i 0..n içinde
        r.ekle((((t * 167 + i * i * 31 + i * 7) >> 2) & 255).bayt())
    son
    döndür r
son
fonksiyon kısa(b: dizi<bayt>) -> metin
    döndür "{özet.crc32(b)}:{b.uzunluk()}"
son
fonksiyon mSınır(m: metin) -> metin?
    döndür eğer m == "-" ise yok yoksa m.parça(1, m.uzunluk()) son
son
fonksiyon tSınır(m: metin) -> tam?
    döndür eğer m == "-" ise yok yoksa m.parça(1, m.uzunluk()).tam() yakala _ => 0 son
son

sabit notlar = veritabanı.tablo<metin, metin>("notlar")
sabit sayılar = veritabanı.tablo<tam, dizi<bayt>>("sayılar")
sabit çizimler = veritabanı.tablo<metin, dizi<bayt>>("çizimler")
sabit yanlışTip = veritabanı.tablo<metin, tam>("notlar")

fonksiyon sor(vt: veritabanı.Veritabanı, p: dizi<metin>) -> metin fırlatır Hata
    değişken r: dizi<metin> = []
    eşle p[0]
        "a" =>
            eşle p[1]
                "sayılar" =>
                    sabit b = dene sayılar.al(vt, p[2].tam() yakala _ => 0)
                    döndür eğer b == yok ise "yok" yoksa kısa(b) son
                "çizimler" =>
                    sabit b = dene çizimler.al(vt, p[2])
                    döndür eğer b == yok ise "yok" yoksa kısa(b) son
                yoksa =>
                    sabit b = dene notlar.al(vt, p[2])
                    döndür eğer b == yok ise "yok" yoksa kısa(b.baytlar()) son
            son
        "r" =>
            sabit n = p[5].tam() yakala _ => 0
            eşle p[1]
                "sayılar" =>
                    her k dene sayılar.aralık(vt, baş: tSınır(p[2]), bitiş: tSınır(p[3]), sonra: tSınır(p[4]), enÇok: n, tersten: p[6] == "1") içinde
                        r.ekle("{k.anahtar}={kısa(k.değer)}")
                    son
                "çizimler" =>
                    her k dene çizimler.aralık(vt, baş: mSınır(p[2]), bitiş: mSınır(p[3]), sonra: mSınır(p[4]), enÇok: n, tersten: p[6] == "1") içinde
                        r.ekle("{k.anahtar}={kısa(k.değer)}")
                    son
                yoksa =>
                    her k dene notlar.aralık(vt, baş: mSınır(p[2]), bitiş: mSınır(p[3]), sonra: mSınır(p[4]), enÇok: n, tersten: p[6] == "1") içinde
                        r.ekle("{k.anahtar}={kısa(k.değer.baytlar())}")
                    son
            son
            döndür r.birleştir("\t")
        "n" => döndür "{dene notlar.sayısı(vt)} {dene sayılar.sayısı(vt)} {dene çizimler.sayısı(vt)}"
        "l" => döndür (dene vt.tablolar()).birleştir(",")
        "y" => döndür "{dene yanlışTip.sayısı(vt)}"
        yoksa => döndür "?"
    son
son

fonksiyon koş() fırlatır Hata
    değişken vt = dene veritabanı.aç(argümanlar()[0])
    yaz("açıldı")
    değişken d = veritabanı.değişiklik()
    döngü
        sabit s = oku()
        eğer s == yok ise
            döndür
        son
        sabit p = s.böl("\t")
        eşle p[0]
            "k" =>
                eşle p[1]
                    "sayılar" => sayılar.koy(değiştir d, p[2].tam() yakala _ => 0, değer(p[3]))
                    "çizimler" => çizimler.koy(değiştir d, p[2], değer(p[3]))
                    yoksa => notlar.koy(değiştir d, p[2], özet.onaltılı(değer(p[3])))
                son
            "s" =>
                eşle p[1]
                    "sayılar" => sayılar.sil(değiştir d, p[2].tam() yakala _ => 0)
                    "çizimler" => çizimler.sil(değiştir d, p[2])
                    yoksa => notlar.sil(değiştir d, p[2])
                son
            "b" =>
                eşle p[1]
                    "sayılar" => sayılar.hepsiniSil(değiştir d)
                    "çizimler" => çizimler.hepsiniSil(değiştir d)
                    yoksa => notlar.hepsiniSil(değiştir d)
                son
            "K" =>
                eşle vt.kaydet(d)
                    Tamam(_t) => yaz("tamam")
                    Hatalı(h) => yaz("HATA " + h.mesaj())
                son
                d = veritabanı.değişiklik()
            yoksa =>
                eşle sor(vt, p)
                    Tamam(y) => yaz(y)
                    Hatalı(h) => yaz("HATA " + h.mesaj())
                son
        son
    son
son
koş() yakala h => yaz("HATA " + h.mesaj())
'''


# ---- model
ALFABE = "abcçdefgğhıijklmnoöpqrsştuüvwxyz"


def harf(c):
    k = {"I": ("ı", 1), "İ": ("i", 1), "â": ("a", 0), "Â": ("a", 1), "î": ("i", 0), "Î": ("i", 1), "û": ("u", 0), "Û": ("u", 1)}.get(c)
    if not k:
        k = (c.lower(), 1) if c.isupper() else (c, 0)
    return (ALFABE.index(k[0]), k[1]) if len(k[0]) == 1 and k[0] in ALFABE else None


def sira(m):
    """Dilin `<` sırası: harf olmayan önce ve kendi numarasıyla; bütün harfler eşitse küçük harf önce; en son baytlar."""
    h = [harf(c) for c in m]
    return ([(1, x[0]) if x else (0, ord(c)) for x, c in zip(h, m)], [x[1] if x else 0 for x in h], m.encode())


def deger(s):
    t, n = map(int, s.split(":"))
    return bytes(((t * 167 + i * i * 31 + i * 7) >> 2) & 255 for i in range(n))


def kisa(b):
    return f"{zlib.crc32(b)}:{len(b)}"


TIP = {"notlar": (2, "metin → metin"), "sayılar": (1, "tam → dizi<bayt>"), "çizimler": (2, "metin → dizi<bayt>")}


# ---- modülden bağımsız okuyucu
class Bozuk(Exception):
    pass


def iste(k, ne):
    if not k:
        raise Bozuk(ne)


def basliklar(b):
    r = []
    for i in (0, 1):
        s = b[i * SAYFA : i * SAYFA + 64]
        if len(s) == 64 and s[:12] == b"Entobi vt 1\n" and int.from_bytes(s[60:64], "little") == zlib.crc32(s[:60]):
            no = int.from_bytes(s[16:24], "little")
            if no % 2 == i:
                r.append((no, int.from_bytes(s[24:32], "little"), *(int.from_bytes(s[32 + 4 * k : 36 + 4 * k], "little") for k in range(4))))
    return max(r) if r else None


def acik(tur, v):
    """Değerin ikili yazımı (standart/iç/ikili): biçim numarası, tür, boy, baytlar."""
    iste(v[:2] == bytes([1, tur]), "değerin türü")
    n = k = 0
    i = 2
    while True:
        n |= (v[i] & 127) << k
        i, k = i + 1, k + 7
        if v[i - 1] < 128:
            break
    iste(len(v) == i + n, "değerin boyu")
    return v[i:]


def denetle(b, bos_sayfa=True):
    """Dosyanın içeriği: {tablo: {anahtar: değer}}, bilgiler. Kuralı bozan her şey `Bozuk`."""
    bas = basliklar(b)
    iste(bas, "başlık yok")
    no, sayfalar, kno, ktop, lno, ltop = bas
    gorulen, ata = {0, 1}, {}
    yaprak = []

    def al(n, top, tur, nerede):
        iste(2 <= n < sayfalar, f"sayfa {n}")
        iste(n not in gorulen, f"sayfa {n} iki kez kullanılmış")
        gorulen.add(n)
        # Denetim toplamının durduğu yer: (sayfa, sayfadaki konum).
        ata[n] = nerede
        s = b[n * SAYFA : (n + 1) * SAYFA]
        iste(len(s) == SAYFA and zlib.crc32(s) == top, f"sayfa {n} denetim toplamı")
        iste(s[0] in tur, f"sayfa {n} türü {s[0]}")
        return s

    sy = lambda s, i, n: int.from_bytes(s[i : i + n], "little")

    def gez(n, top, anahtar, r, derin, nerede):
        s = al(n, top, (1, 2), nerede)
        k, yeri = [], []
        for j in range(sy(s, 2, 2)):
            i = sy(s, 8 + 2 * j, 2)
            a, g = sy(s, i, 2), sy(s, i + 2, 2)
            iste(6 + a + g <= 1020 and i + 4 + a + g <= SAYFA, "öğe boyu")
            yeri.append((n, i + 4 + a))
            k.append((s[i + 4 : i + 4 + a], s[i + 4 + a : i + 4 + a + g]))
        iste(k, "boş sayfa")
        sirali = [anahtar(x[0]) for x in k]
        iste(all(x < y for x, y in zip(sirali, sirali[1:])), "sıra bozuk")
        if s[0] == 1:
            yaprak.append(sum(6 + len(x) + len(y) for x, y in k))
            for (x, g), (_, gi) in zip(k, yeri):
                if g[0] == 0:
                    r.append((x, g[1:]))
                    if katalogda[0]:
                        katalogda.append((x, n, gi + 1))
                else:
                    iste(g[0] == 1 and len(g) == 13, "uzun gövde")
                    boy, u, ut, v = sy(g, 1, 4), sy(g, 5, 4), sy(g, 9, 4), b""
                    zincir = (n, gi + 9)
                    iste(6 + len(x) + 1 + boy > 1020, "kısa değer uzun yazılmış")
                    while len(v) < boy:
                        w = al(u, ut, (3,), zincir)
                        zincir = (u, 8)
                        u, ut, v = sy(w, 4, 4), sy(w, 8, 4), v + w[12 : 12 + min(4084, boy - len(v))]
                    iste(u == 0, "uzun değerin sonu")
                    r.append((x, v))
            return derin
        iste(len(k) > 1 or derin > 0, "kök dalın tek altı var")
        d = set()
        for (x, g), (_, gi) in zip(k, yeri):
            ilk = len(r)
            d.add(gez(sy(g, 0, 4), sy(g, 4, 4), anahtar, r, derin + 1, (n, gi + 4)))
            iste(r[ilk][0] == x, "dal anahtarı altının en küçüğü değil")
        iste(len(d) == 1, "yaprak derinlikleri farklı")
        return d.pop()

    m = lambda x: sira(x.decode())
    icerik, katalog, derin, katalogda = {}, [], 0, [True]
    if kno:
        gez(kno, ktop, m, katalog, 0, (no % 2, 36))
    katalogda[0] = False
    tabloyeri = {x: (n, i) for x, n, i in katalogda[1:]}
    for ad, v in katalog:
        nerede = tabloyeri[ad]
        ad, r = ad.decode(), []
        iste((v[0], v[17:].decode()) == TIP[ad], "tablo tipi")
        if sy(v, 1, 4):
            derin = max(derin, gez(sy(v, 1, 4), sy(v, 5, 4), m if v[0] == 2 else bytes, r, 0, (nerede[0], nerede[1] + 5)))
        iste(len(r) == sy(v, 9, 8), "kayıt sayısı")
        icerik[ad] = {(int.from_bytes(x, "big") - 2**63 if v[0] == 1 else x.decode()): acik(7 if ad == "notlar" else 8, y) for x, y in r}
    canli, liste = len(gorulen), 0
    nerede = (no % 2, 44)
    while lno and bos_sayfa:
        s = al(lno, ltop, (4,), nerede)
        nerede = (lno, 8)
        liste += 1
        for k in range(sy(s, 2, 2)):
            x = sy(s, 12 + 4 * k, 4)
            iste(2 <= x < sayfalar and x not in gorulen, f"boş sayfa {x} kullanımda")
            gorulen.add(x)
        lno, ltop = sy(s, 4, 4), sy(s, 8, 4)
    iste(not bos_sayfa or len(gorulen) == sayfalar, f"{sayfalar - len(gorulen)} sayfa sahipsiz")
    return icerik, {"no": no, "sayfa": sayfalar, "canlı": canli, "yaprak": yaprak, "derin": derin, "liste": liste, "ata": ata}


def sayfa_siniri(model):
    """Bu içeriğin tutabileceği en çok sayfa: yarı dolu yapraklar, dallar, uzun değerlerin kendi sayfaları."""
    n = 1
    for m in model.values():
        boy = [(len(str(a).encode()) + 14, len(v)) for a, v in m.items()]
        n += 2 + sum(3 * (a + min(v, 1020)) for a, v in boy) // SIGAN + sum(v // 4084 + 1 for a, v in boy if a + v > 1000)
    return n


# ---- izleme
def izle(komut, girdi, sure=60, oldur=None, hata=None):
    """Programı koşar; dönen: çıkış kodu, çıktı, hata, olaylar. Olay: ("y", konum, baytlar) · ("k",) kesinleşti · ("K",) klasör kesinleşti · ("c", çıktı baytları) · ("a",) yeniden adlandırma."""
    olay = []

    def once():
        HATA.ptrace(0, 0, None, None)

    with tempfile.TemporaryFile() as i, tempfile.TemporaryFile() as o, tempfile.TemporaryFile() as h:
        i.write(girdi)
        i.seek(0)
        p = subprocess.Popen(komut, stdin=i, stdout=o, stderr=h, preexec_fn=once)
        os.waitpid(p.pid, 0)
        HATA.ptrace(0x4200, p.pid, None, 1 | 8 | 0x100000)
        iceride, kod, sirada, son, sayac = {}, None, [(p.pid, 0)], time.time() + sure, 0
        # Girdi, kaydetme komutlarının ardında bölünerek verilir: beklemeden okuyan program çıktısını biriktirirdi, "tamam" geç görülürdü.
        okunan, boy, disk = 0, {}, 0
        while kod is None:
            for pid, sinyal in sirada:
                HATA.ptrace(24, pid, None, sinyal)
            pid, st = os.waitpid(-1, 0x40000000)
            sirada = []
            if os.WIFEXITED(st) or os.WIFSIGNALED(st):
                if pid == p.pid:
                    kod = os.waitstatus_to_exitcode(st)
                continue
            sinyal = os.WSTOPSIG(st)
            sirada = [(pid, 0 if sinyal in (5, 19, 0x85) else sinyal)]
            if sinyal != 0x85:
                continue
            iceride[pid] = not iceride.get(pid, False)
            r = Regs()
            HATA.ptrace(12, pid, None, ctypes.byref(r))
            sayac += 1
            if sayac == oldur or time.time() > son:
                # `p.kill()` önce durum sorar ve bekleyen durma bildirimini yutar.
                os.kill(p.pid, 9)
                continue
            if r.orig_rax == 0 and r.rdi == 0:
                if iceride[pid]:
                    boy[pid], j = r.rdx, girdi.find(b"\nK\n", max(0, okunan - 1))
                    r.rdx = min(r.rdx, max(1, (j + 3 if j >= 0 else len(girdi)) - okunan))
                else:
                    okunan += r.rax if r.rax < 1 << 32 else 0
                    r.rdx = boy[pid]
                HATA.ptrace(13, pid, None, ctypes.byref(r))
                continue
            if iceride[pid]:
                if r.orig_rax == 18 or r.orig_rax == 1 and r.rdi == 1:
                    with open(f"/proc/{pid}/mem", "rb", 0) as m:
                        m.seek(r.rsi)
                        v = m.read(r.rdx)
                    olay.append(("y", r.r10, v) if r.orig_rax == 18 else ("c", v))
                elif r.orig_rax in (82, 264, 316):
                    olay.append(("a",))
            elif r.orig_rax in (18, 74, 75):
                disk += 1
                if disk == hata:
                    # Giriş/çıkış hatası. Yazma sayfa önbelleğine girdi ama program bilmiyor: yarım yazma da böyle görünür.
                    r.rax = 2**64 - 5
                    HATA.ptrace(13, pid, None, ctypes.byref(r))
                    olay.append(("h", r.orig_rax))
                elif r.orig_rax != 18 and r.rax == 0:
                    olay.append(("K",) if os.path.isdir(f"/proc/{pid}/fd/{r.rdi}") else ("k",))
        p.returncode = kod
        o.seek(0)
        h.seek(0)
        return kod, o.read().decode(), h.read().decode(errors="replace"), olay, sayac


def yaz(b, konum, v):
    if len(b) < konum:
        b.extend(bytes(konum - len(b)))
    b[konum : konum + len(v)] = v


def kesinti(r, taban, olaylar):
    """Kesinti sonrası diskte kalan: son kesinleştirmeye dek olanın hepsi, sonrasının rastgele parçaları."""
    b = bytearray(taban)
    # Hata veren kesinleştirme: bekleyenlerin bir kısmı geçti, kalanı bir daha hiç denenmez.
    for i, o in enumerate(olaylar):
        if o[0] == "h" and o[1] != 18:
            return kesinti(r, kesinti(r, taban, olaylar[:i]), olaylar[i + 1 :])
    son = max((i for i, o in enumerate(olaylar) if o[0] == "k"), default=-1)
    for o in olaylar[: son + 1]:
        if o[0] == "y":
            yaz(b, o[1], o[2])
    bekleyen = [(o[1] + i, o[2][i : i + 512]) for o in olaylar[son + 1 :] if o[0] == "y" for i in range(0, len(o[2]), 512)]
    kip = r.random()
    if kip < 0.3:
        bekleyen = bekleyen[: r.randrange(len(bekleyen) + 1)]
    elif kip < 0.8:
        p = r.choice([0.1, 0.5, 0.9])
        bekleyen = [x for x in bekleyen if r.random() < p]
    for k, v in bekleyen:
        yaz(b, k, v)
    return bytes(b)


# ---- oturum
HARFLER = ALFABE + "ABCÇĞİIÖŞÜâîûÂ019 -.é中"


class Oturum:
    def __init__(self, r):
        self.r, self.model = r, {}
        self.kip = r.choice(["küçük", "küçük", "sıralı", "uzun", "sil", "büyük", "derin", "derin"])
        self.alan = r.choice([20, 200, 5000])

    def anahtar(self, t):
        r = self.r
        if t == "sayılar":
            if self.kip == "sıralı":
                self.say = getattr(self, "say", 0) + 1
                return self.say
            return r.choice([r.randrange(self.alan), r.randrange(self.alan), -r.randrange(self.alan), r.choice([2**63 - 1, -(2**63), 0, 255, 256, -1])])
        q = random.Random(r.randrange(self.alan))
        if self.kip == "derin":
            # Sayfaya dört anahtar sığar, ağaç hızla derinleşir; en uzun anahtar 1000 bayt.
            return ("".join(q.choice(HARFLER) for _ in range(9)).strip() + "x" * 1000).encode()[: q.choice([1000, 999, 990])].decode()
        n = q.choice([1, 2, 3, 6, 12]) if self.kip != "uzun" else q.choice([1, 30, 300, 499])
        return "".join(q.choice(HARFLER) for _ in range(n)).strip() or "a"

    def deger(self):
        r = self.r
        # Kayıtta değerin önünde 4 bayt daha vardır (biçim, tür, iki baytlık boy): 4080 uzun değerin bir sayfasını tam doldurur.
        boy = r.choice([0, 1, 5, 20]) if self.kip in ("küçük", "sıralı", "sil", "derin") else r.choice([0, 100, 400, 1000, 1009, 1010, 1011, 4080, 4081, 8164, 8165, 20000])
        return f"{r.randrange(1000)}:{boy}"

    def is_(self, model):
        """Bir kaydetmelik değişiklik ve modeldeki sonucu."""
        r, k = self.r, []
        yeni = {t: dict(v) for t, v in model.items()}
        t = r.choice(list(TIP))
        n = r.choice([1, 2, 10, 60, 400]) if self.kip in ("küçük", "sıralı", "sil", "derin") else r.choice([1, 3, 12])
        silme = 0.75 if self.kip in ("sil", "derin") and r.random() < 0.6 else 0.25 if self.kip != "sıralı" else 0.02
        if r.random() < 0.04:
            k.append(f"b\t{t}")
            yeni.pop(t, None)
        dokunulan = set()
        for _ in range(0 if k and r.random() < 0.5 else n):
            if r.random() < 0.1:
                t = r.choice(list(TIP))
            if r.random() < silme:
                var = yeni.get(t)
                a = r.choice(list(var)) if var and r.random() < 0.9 else self.anahtar(t)
                k.append(f"s\t{t}\t{a}")
                dokunulan.add(t)
                yeni.get(t, {}).pop(a, None)
            else:
                a, v = self.anahtar(t), self.deger()
                k.append(f"k\t{t}\t{a}\t{v}")
                yeni.setdefault(t, {})[a] = deger(v).hex().encode() if t == "notlar" else deger(v)
        # Var olmayan tablodan silmek de tabloyu kurar.
        for x in dokunulan:
            yeni.setdefault(x, {})
        return k + ["K"], yeni

    def soru(self, model):
        r = self.r
        t = r.choice(list(TIP))
        var = model.get(t, {})
        s = sorted(var, key=sira if t != "sayılar" else None)
        x = r.random()
        if x < 0.35:
            a = r.choice(s) if s and r.random() < 0.7 else self.anahtar(t)
            return f"a\t{t}\t{a}", kisa(var[a]) if a in var else "yok"
        if x < 0.8:
            sec = lambda p: (r.choice(s) if s and r.random() < 0.6 else self.anahtar(t)) if r.random() < p else None
            bas, bit, sonra, n, ters = sec(0.5), sec(0.5), sec(0.2), r.choice([0, 1, 3, 10, 10**6]), r.random() < 0.4
            k = sira if t != "sayılar" else lambda v: v
            u = [a for a in s if (bas is None or k(a) >= k(bas)) and (bit is None or k(a) < k(bit)) and (sonra is None or k(a) > k(sonra))]
            u = (u[::-1] if ters else u)[:n]
            y = lambda v: "-" if v is None else f"+{v}"
            return f"r\t{t}\t{y(bas)}\t{y(bit)}\t{y(sonra)}\t{n}\t{int(ters)}", "\t".join(f"{a}={kisa(var[a])}" for a in u)
        if x < 0.9:
            return "n", " ".join(str(len(model.get(t, {}))) for t in ("notlar", "sayılar", "çizimler"))
        if x < 0.97:
            return "l", ",".join(sorted(model, key=sira))
        return "y", "HATA 'notlar' tablosu metin → metin saklıyor, metin → tam değil" if "notlar" in model else "0"

    def betik(self, model, adim):
        """Komutlar, beklenen yanıtlar, her kaydetmeden sonraki modeller."""
        komut, bek, haller = [], ["açıldı"], [model]
        for _ in range(adim):
            for _ in range(self.r.randrange(4)):
                k, y = self.soru(haller[-1])
                komut.append(k)
                bek.append(y)
            k, yeni = self.is_(haller[-1])
            komut += k
            bek.append("tamam")
            haller.append(yeni)
        return "\n".join(komut).encode() + b"\n", bek, haller


def uygula(model, satirlar):
    yeni = {t: dict(v) for t, v in model.items()}
    for s in satirlar:
        k, t, *p = s.split("\t")
        if k == "b":
            yeni.pop(t, None)
            continue
        a = int(p[0]) if t == "sayılar" else p[0]
        if k == "s":
            yeni.setdefault(t, {}).pop(a, None)
        else:
            yeni.setdefault(t, {})[a] = deger(p[1]).hex().encode() if t == "notlar" else deger(p[1])
    # "b" sonrası dokunulmayan tablo yoktur; yalnız "b" ise de.
    return yeni


def toplamlari_duzelt(b, ata, n):
    """n. sayfanın baytları değişti: onu gösteren toplamlar köke dek yenilenir."""
    while True:
        if n < 2:
            b[n * SAYFA + 60 : n * SAYFA + 64] = zlib.crc32(b[n * SAYFA : n * SAYFA + 60]).to_bytes(4, "little")
            return
        s, i = ata[n]
        b[s * SAYFA + i : s * SAYFA + i + 4] = zlib.crc32(b[n * SAYFA : (n + 1) * SAYFA]).to_bytes(4, "little")
        n = s


def ayni(icerik, model):
    return icerik == model


def oturum(is_):
    try:
        return oturum_(is_)
    except (Bozuk, IndexError, KeyError, UnicodeDecodeError, StopIteration) as e:
        return [f"{is_[0]} DOSYA {type(e).__name__} {e} (satır {e.__traceback__.tb_next.tb_lineno})"], {}


def oturum_(is_):
    tohum, prog = is_
    r = random.Random(tohum)
    hata, say = [], {"kaydetme": 0, "kesinti": 0, "ikinci oturum": 0, "bozulma": 0, "hileli": 0, "bozulma hatası": 0, "disk hatası": 0, "derinlik": 0}
    with tempfile.TemporaryDirectory(dir=os.path.dirname(prog)) as d:
        yol = os.path.join(d, "a.vt")
        yollar = {"yerel": [prog, yol], "sanal makine": [ENTOBI, prog + ".ent", yol]}
        o = Oturum(r)
        model, durgun, tepe, yarim, onceki = {}, b"", 0, [], {}

        def dosya():
            return Path(yol).read_bytes() if os.path.exists(yol) else b""

        def bildir(ne, *ek):
            hata.append(f"{tohum} {ne} " + " ".join(str(x)[:300] for x in ek))
            if s := os.environ.get("SAKLA"):
                os.makedirs(s, exist_ok=True)
                Path(s, f"{tohum}.vt").write_bytes(ek[-1] if isinstance(ek[-1], bytes) else dosya())

        for tur in range(r.randrange(2, 6)):
            ad = r.choice(["yerel", "yerel", "sanal makine"])
            girdi, bek, haller = o.betik(model, r.randrange(1, 9 if ad == "yerel" else 4))
            kod, cikti, hatali, olay, _ = izle(yollar[ad], girdi)
            satir = cikti.split("\n")[:-1]
            if kod or satir != bek:
                i = next((i for i, (x, y) in enumerate(zip(satir, bek)) if x != y), min(len(satir), len(bek)))
                bildir(f"YANIT ({ad}, tur {tur}, çıkış {kod})", i, satir[i : i + 1], bek[i : i + 1], hatali[-300:])
                if SAK := os.environ.get("SAKLA"):
                    Path(SAK, f"{tohum}.komut").write_bytes(girdi)
                return hata, say
            say["kaydetme"] += len(haller) - 1
            # Kurulurken geçici dosyaya yazılan başlangıç, yerine konunca dosyanın ilk hâlidir.
            if any(x[0] == "a" for x in olay):
                j = next(i for i, x in enumerate(olay) if x[0] == "a")
                b = bytearray()
                for x in olay[:j]:
                    if x[0] == "y":
                        yaz(b, x[1], x[2])
                if not any(x[0] == "k" for x in olay[:j]) or "K" not in [x[0] for x in olay[j : next((i for i, x in enumerate(olay) if x[0] == "c"), 0)]]:
                    bildir("KURULUŞ kesinleşmeden yerine kondu")
                durgun, olay = bytes(b), olay[j + 1 :]
            try:
                icerik, bilgi = denetle(dosya())
            except (Bozuk, IndexError, KeyError, UnicodeDecodeError) as e:
                bildir(f"DOSYA ({ad}, tur {tur})", type(e).__name__, e)
                return hata, say
            if not ayni(icerik, haller[-1]):
                bildir(f"İÇERİK ({ad}, tur {tur})")
                return hata, say
            say["derinlik"] = max(say["derinlik"], bilgi["derin"])
            tepe = max(tepe, bilgi["canlı"], *map(sayfa_siniri, haller))
            y = bilgi["yaprak"]
            if len(y) > 20 and sum(y) < 0.3 * SIGAN * len(y):
                bildir("DOLULUK", sum(y) / SIGAN / len(y), len(y))
            # Eski hâlin sayfaları + yeni hâl + liste: işlem başına yer tepenin birkaç katını aşmaz.
            if bilgi["sayfa"] > 4 * tepe + 60:
                bildir("DOSYA ŞİŞTİ", bilgi, tepe)

            # Kesinti: önceki oturum yalnız durdurulmuşsa onun kesinleşmemiş yazmaları da bekliyordur.
            butun = yarim + olay
            for _ in range(12):
                an = r.randrange(len(yarim), len(butun) + 1)
                bellek = kesinti(r, durgun, butun[:an])
                acildi = any(x[0] == "c" for x in butun[len(yarim) : an])
                onay = sum(x[1].count(b"tamam") for x in butun[len(yarim) : an] if x[0] == "c")
                say["kesinti"] += 1
                try:
                    icerik, _ = denetle(bellek)
                except (Bozuk, IndexError, KeyError, UnicodeDecodeError) as e:
                    bildir(f"KESİNTİ ({ad}, tur {tur}, an {an}/{len(butun)})", type(e).__name__, e, bellek)
                    return hata, say
                if not any(ayni(icerik, h) for h in haller[onay : onay + 2]) and (acildi or not ayni(icerik, onceki)):
                    bildir(f"KESİNTİ içerik ({ad}, tur {tur}, an {an}, onay {onay})", [ayni(icerik, h) for h in haller], bellek)
                    return hata, say

            # Bozulma: rastgele baytları değişmiş kopya.
            b = bytearray(dosya())
            for _ in range(r.choice([1, 1, 5, 200])):
                i = r.randrange(len(b)) if r.random() < 0.7 else r.randrange(64) + 4096 * r.randrange(2)
                b[i] ^= 1 << r.randrange(8)
            if r.random() < 0.2:
                del b[r.randrange(len(b)) :]
            hileli = r.random() < 0.5
            if hileli:
                b = bytearray(dosya())
                for _ in range(r.choice([1, 1, 3])):
                    n = r.choice([*bilgi["ata"], bilgi["no"] % 2])
                    # Öğelerin başı, sayfa başı ve başlık alanları daha çok kural taşır.
                    i = r.choice([r.randrange(4096), r.randrange(16), sum(b[n * SAYFA + 8 + 2 * r.randrange(4) + k] << 8 * k for k in (0, 1)) % 4090 + r.randrange(6)])
                    i = r.randrange(16, 48) if n < 2 else i
                    b[n * SAYFA + i] = r.choice([0, 1, 2, 255, b[n * SAYFA + i] ^ 1 << r.randrange(8)])
                    if n >= 2 and r.random() < 0.15:
                        # Öğenin yeri sayfanın sonunda.
                        i = 8 + 2 * r.randrange(4)
                        b[n * SAYFA + i : n * SAYFA + i + 2] = (SAYFA - r.randrange(6)).to_bytes(2, "little")
                    toplamlari_duzelt(b, bilgi["ata"], n)
            with open(os.path.join(d, "b.vt"), "wb") as f:
                f.write(b)
            sorular = [o.soru(haller[-1]) for _ in range(12)] + [(x, None) for x in o.is_(haller[-1])[0]]
            say["hileli" if hileli else "bozulma"] += 1
            try:
                c = subprocess.run([*yollar[ad][:-1], os.path.join(d, "b.vt")], input="\n".join(s[0] for s in sorular) + "\n", capture_output=True, text=True, timeout=60)
            except subprocess.TimeoutExpired:
                bildir("BOZULMA süre", bytes(b))
                return hata, say
            y = c.stdout.split("\n")[:-1]
            if c.returncode or "panik" in c.stderr:
                bildir(f"BOZULMA ({ad}, tur {tur})", c.returncode, c.stderr[-300:], bytes(b))
                return hata, say
            if y[0] == "açıldı" and not hileli:
                # Son başlık bozulduysa önceki hâl görünür; o da bir kaydetmenin sonucudur ama elimizdeki yanıtlarla karşılaştırılamaz.
                if basliklar(bytes(b)) == basliklar(dosya()):
                    for (k, v), z in zip(sorular[:12], y[1:]):
                        if z != v and not z.startswith("HATA"):
                            bildir(f"BOZULMA yanlış yanıt ({ad})", k, z, v, bytes(b))
                            return hata, say
                        say["bozulma hatası"] += z.startswith("HATA") and z != v

            # Sonraki oturum: ya olağan bitmiş, ya kesintiden, ya da ortada durdurulmuş programın bıraktığı hâlden.
            z = r.random()
            if z < 0.4:
                an = r.randrange(len(yarim), len(butun) + 1)
                son = max((i for i, x in enumerate(butun[:an]) if x[0] == "k"), default=-1)
                if z < 0.2:
                    yeni = kesinti(r, durgun, butun[:an])
                    durgun, yarim = yeni, []
                else:
                    # Durdurulan program: yazdıklarının hepsi görünür, diske geçtiği belli değildir.
                    gorunen, kalici = bytearray(durgun), bytearray(durgun)
                    for i, x in enumerate(butun[:an]):
                        if x[0] == "y":
                            yaz(gorunen, x[1], x[2])
                            if i <= son:
                                yaz(kalici, x[1], x[2])
                    yeni, durgun, yarim = bytes(gorunen), bytes(kalici), [x for x in butun[son + 1 : an] if x[0] == "y"]
                    say["ikinci oturum"] += 1
                Path(yol).write_bytes(yeni)
                # Kesinleşmemiş başlık, sonraki program açana dek geri gidebilir; "açıldı" denince görülen kalıcıdır.
                model, onceki = denetle(yeni)[0], denetle(durgun)[0]
            else:
                model, durgun, yarim, onceki = haller[-1], dosya(), [], haller[-1]

        # Disk hatası, sonra yeniden açma, sonra elektrik kesintisi.
        if not yarim and durgun:
            for _ in range(3):
                Path(yol).write_bytes(durgun)
                ad = r.choice(["yerel", "yerel", "sanal makine"])
                girdi, _, _ = o.betik(model, 3)
                kod, cikti, hatali, olay, _ = izle(yollar[ad], girdi, hata=r.randrange(1, 30) if r.random() < 0.5 else r.randrange(1, 8))
                say["disk hatası"] += 1
                if kod:
                    bildir(f"DİSK HATASI çıkış ({ad})", kod, hatali[-300:])
                    return hata, say
                # Her kaydetmenin sonucu; belirsiz kalan bir sonraki açılışta iki hâlden biridir, ondan sonraki kaydetme kabul edilmez.
                hal, haller, aday, satirlar, y, belirsiz = model, [model], [], [], iter(cikti.split("\n")[1:-1]), False
                for s in girdi.decode().split("\n")[:-1] if cikti.startswith("açıldı") else []:
                    if s[0] in "ksb":
                        satirlar.append(s)
                    elif (z := next(y)) == "tamam" and s == "K":
                        hal = uygula(hal, satirlar)
                        haller.append(hal)
                        if belirsiz:
                            bildir(f"DİSK HATASI belirsizken kaydetti ({ad})")
                    elif s == "K":
                        aday.append(uygula(hal, satirlar))
                        belirsiz = belirsiz or "yarım kaldı" in z
                    satirlar = [] if s == "K" else satirlar
                kabul = [hal, *aday[:1]]
                # Yeniden açan program önbellektekini görür; diske geçen başka olabilir.
                gorunen = dosya()
                icerik, _ = denetle(gorunen)
                if not any(ayni(icerik, h) for h in kabul):
                    bildir(f"DİSK HATASI içerik ({ad})")
                    return hata, say
                diskte = kesinti(r, durgun, olay)
                icerik2, _ = denetle(diskte)
                if not any(ayni(icerik2, h) for h in kabul):
                    bildir(f"DİSK HATASI diskteki içerik ({ad})", diskte)
                    return hata, say
                for _ in range(6):
                    an = r.randrange(len(olay) + 1)
                    bellek, onay = kesinti(r, durgun, olay[:an]), sum(x[1].count(b"tamam") for x in olay[:an] if x[0] == "c")
                    if not any(ayni(denetle(bellek)[0], h) for h in haller[onay : onay + 2] + aday[:1]):
                        bildir(f"DİSK HATASI sırasında kesinti ({ad}, an {an})", bellek)
                        return hata, say
                girdi, bek, haller = o.betik(icerik, 3)
                kod, cikti, hatali, olay2, _ = izle(yollar[ad], girdi)
                if kod or cikti.split("\n")[:-1] != bek:
                    bildir(f"DİSK HATASI sonraki oturum ({ad})", hatali[-300:])
                    return hata, say
                for _ in range(8):
                    an = r.randrange(len(olay2) + 1)
                    bellek = kesinti(r, diskte, olay2[:an])
                    onay = sum(x[1].count(b"tamam") for x in olay2[:an] if x[0] == "c")
                    try:
                        z = denetle(bellek)[0]
                    except (Bozuk, IndexError, KeyError, UnicodeDecodeError) as e:
                        bildir(f"DİSK HATASI sonrası kesinti ({ad}, an {an})", type(e).__name__, e, bellek)
                        return hata, say
                    if not any(ayni(z, h) for h in haller[onay : onay + 2]) and (any(x[0] == "c" for x in olay2[:an]) or not ayni(z, icerik2)):
                        bildir(f"DİSK HATASI sonrası kesinti içerik ({ad}, an {an})", bellek)
                        return hata, say
                model, durgun = haller[-1], dosya()

        # Kurulurken ya da kaydederken öldürülen program: dosya ya yoktur ya sağlamdır, kilit kalmaz.
        yeni = os.path.join(d, "c.vt")
        ad = r.choice(list(yollar))
        komut = [*yollar[ad][:-1], yeni]
        girdi, bek, haller = Oturum(r).betik({}, 2)
        *_, toplam = izle(komut, girdi)
        os.unlink(yeni)
        izle(komut, girdi, oldur=r.randrange(1, toplam))
        if os.path.exists(yeni):
            icerik, _ = denetle(Path(yeni).read_bytes())
            if not any(ayni(icerik, h) for h in haller):
                bildir("ÖLDÜRME içerik")
        c = subprocess.run(komut, input=b"n\n", capture_output=True)
        if not c.stdout.startswith("açıldı".encode()):
            bildir("ÖLDÜRME sonrası", c.stdout[-300:])
    return hata, say


def main():
    adet, tohum = int(sys.argv[1]) if len(sys.argv) > 1 else 60, sys.argv[2] if len(sys.argv) > 2 else "1"
    # Sınanan kod dosya siler ve bilerek bozulmuş olabilir: kapalı kutuda koşar.
    if "KUTUSUZ" not in os.environ:
        kutuda(__file__)
    t = time.time()
    yer = "/dev/shm" if shutil.disk_usage("/dev/shm").free > 1 << 30 else None
    with tempfile.TemporaryDirectory(dir=yer) as d:
        prog = os.path.join(d, "p")
        Path(prog + ".ent").write_text(PROGRAM, encoding="utf-8")
        subprocess.run([ENTOBI, "derle", prog + ".ent", "-o", prog], check=True, stdout=subprocess.DEVNULL)
        toplam, fark = {}, 0
        with ProcessPoolExecutor(int(os.environ.get("IS", 4))) as h:
            for hata, say in h.map(oturum, [(f"{tohum}-{i}", prog) for i in range(adet)]):
                for x in hata:
                    fark += 1
                    if fark <= 5:
                        print("✗", x)
                for k, v in say.items():
                    toplam[k] = max(toplam.get(k, 0), v) if k == "derinlik" else toplam.get(k, 0) + v
    print(f"tohum {tohum}: {adet} oturum {toplam}, {fark} fark, {time.time() - t:.0f} sn")
    return bool(fark)


if __name__ == "__main__":
    sys.exit(main())
