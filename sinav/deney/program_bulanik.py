#!/usr/bin/env python3
"""`standart/program` (öneri 047): rastgele program çalıştırmaları, sanal makine = yerel = model.

  python3 sinav/deney/program_bulanik.py 2000 <tohum>

Çalıştırılan, bu betiğin derlediği küçük bir C programıdır: aldığı argümanları, ortamı, klasörünü, girdisini ve açık dosyalarını yazar; istenen boyda çıktı
ve hata çıktısı verir, bekler, çıktısını kapatır, geride yazan bir torun bırakır, istenen kodla biter ya da kendini bir sinyalle durdurur.
Bakılanlar: sonuç, kod, çıktının her baytı, iletiler; hangi klasördeki programın çalıştığı (`PATH`: göreli, boş, olmayan, izinsiz girdiler);
torunun beklenmediği; ekranı kullananın bu programın çıktısına yazdığı; durdurulup sürdürülünce de sürdüğü; süresi dolanın torunlarıyla durduğu; aynı anda
koşan görevlerin borularının birbirine geçmediği; girdisi ya da çıktısı kapalı başlayan programda da çalıştığı; koşu sonunda açık dosya ve beklenmemiş
süreç kalmadığı. Yerel yol bellek denetimlidir.
ENTOBI: derleyici ikilisi (birden çok yol virgülle: hepsi). IS: aynı anda kaç koşu (4). GOSTER: kaç farkın ayrıntısı yazılır (4). gcc ister.
"""

import json
import os
import random
import resource
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = str(Path(os.environ.get("ENTOBI", KOK / "target/release/entobi")).resolve())
BIR_KOSUDA = 25
SINYALLER = [1, 2, 3, 6, 8, 9, 11, 13, 14, 15]
TORUN_MS = 400

KUKLA = r'''
#include <dirent.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
extern char **environ;
static void put(int fd, const char *p, size_t n) {
    while (n) { ssize_t r = write(fd, p, n); if (r <= 0) _exit(99); p += r; n -= r; }
}
static void hex(const char *k, const char *s) {
    char b[8]; put(1, k, strlen(k));
    for (; *s; s++) { sprintf(b, "%02x", (unsigned char)*s); put(1, b, 2); }
    put(1, "\n", 1);
}
int main(int argc, char **argv) {
    char *is = argc > 1 ? strdup(argv[1]) : "";
    for (char *t = strtok(is, ","); t; t = strtok(0, ",")) {
        long a = 0, b = 0; char c = t[0];
        sscanf(t + 1, ":%ld:%ld", &a, &b);
        if (c == 'a') {
            for (int i = 0; i < argc; i++) hex("a ", argv[i]);
            for (char **e = environ; *e; e++) hex("e ", *e);
            char w[4096]; ssize_t n = readlink("/proc/self/exe", w, 4095); w[n < 0 ? 0 : n] = 0; hex("p ", w);
            hex("k ", getcwd(w, 4096) ? w : "?");
            DIR *d = opendir("/proc/self/fd"); struct dirent *x; int fazla = 0;
            while ((x = readdir(d))) { int f = atoi(x->d_name); if (f > 2 && f != dirfd(d)) fazla += !OYKUNUCU; }
            closedir(d);
            hex("f ", fazla ? "fazla" : "");
        } else if (c == 'o' || c == 'h') {
            char *p = malloc(a + 1);
            for (long j = 0; j < a; j++) p[j] = (b * 31 + j * 7) % 251;
            put(c == 'o' ? 1 : 2, p, a); free(p);
        } else if (c == 'i') {
            unsigned h = 0; long n = 0; char w[4096]; ssize_t r;
            while ((r = read(0, w, 4096)) > 0) for (ssize_t j = 0; j < r; j++, n++) h = h * 33 + (unsigned char)w[j];
            char s[64]; sprintf(s, "g %ld %u\n", n, h); put(1, s, strlen(s));
        } else if (c == 'b') usleep(a * 1000);
        else if (c == 'c') close(a);
        else if (c == 't') { if (!fork()) { usleep(a * 1000); signal(SIGPIPE, SIG_IGN); if (write(1, "TORUN", 5)) {} _exit(0); } }
        else if (c == 'k') { signal(a, SIG_DFL); raise(a); }
        else if (c == 'x') _exit(a);
    }
    return 0;
}
'''

PROGRAM = r'''
kullan standart/program
kullan standart/json
kullan standart/dosya

yapı İş uygula Kaydedilebilir
    ad: metin
    argümanlar: dizi<metin>
    girdiBoy: tam
    tohum: tam
    klasör: metin
    ortam: harita<metin, metin>
    süre: tam?
    enÇok: tam
    ekran: mantık
son

fonksiyon karma(b: dizi<bayt>) -> tam
    değişken h = 7
    her x b içinde
        h = (h * 257 + x.tam()) % 1_000_000_007
    son
    döndür h
son

fonksiyon yap(i: İş) -> metin
    değişken g: dizi<bayt> = []
    her j 0..i.girdiBoy içinde
        g.ekle(((i.tohum * 31 + j * 7) % 251).bayt())
    son
    eşle program.çalıştır(i.ad, i.argümanlar, girdi: g, klasör: i.klasör, ortam: i.ortam, süre: i.süre, enÇok: i.enÇok, ekran: i.ekran)
        Tamam(ç) => döndür "tamam {ç.çıkan.uzunluk()} {karma(ç.çıkan)} {ç.hata.uzunluk()} {karma(ç.hata)}"
        Hatalı(h) =>
            eşle h
                Bulunamadı(_ad) => döndür "bulunamadı"
                Başlatılamadı(_ad, a) => döndür "başlatılamadı {a}"
                Başarısız(_ad, k, ç) => döndür "başarısız {k} {ç.çıkan.uzunluk()} {karma(ç.çıkan)} {ç.hata.uzunluk()} {karma(ç.hata)}"
                SüreDoldu(_ad, _s, ç) => döndür "süre {ç.çıkan.uzunluk()} {karma(ç.çıkan)} {ç.hata.uzunluk()} {karma(ç.hata)}"
                ÇokÇıktı(_ad, s) => döndür "çok {s}"
                yoksa => döndür "?"
            son
    son
son

fonksiyon dizi_(işler: dizi<İş>) -> dizi<metin>
    döndür işler.dönüştür((i) => yap(i))
son

fonksiyon açık() -> tam fırlatır DosyaHatası
    döndür (dene dosya.listele("/proc/self/fd")).uzunluk()
son

sabit a = argümanlar()
sabit işler = dene json.oku<dizi<İş>>(dene dosyaOku(a[0]))
sabit önce = dene açık()
değişken sonuç: dizi<metin> = []
eğer a[2] == "görevli" ise
    sabit n = işler.uzunluk() / 3
    değişken x = başlat dizi_(işler.dilim(0, n))
    değişken y = başlat dizi_(işler.dilim(n, 2 * n))
    sabit z = dizi_(işler.dilim(2 * n, işler.uzunluk()))
    sonuç.ekleHepsi(x.sonuç())
    sonuç.ekleHepsi(y.sonuç())
    sonuç.ekleHepsi(z)
yoksa
    sonuç = dizi_(işler)
son
sonuç.ekle("açık {(dene açık()) - önce} çocuk '{(dosyaOku("/proc/thread-self/children") yakala _ => "").kırp()}'")
dene dosyaYaz(a[1], sonuç.birleştir("\n"))
'''


def veri(boy, tohum):
    return bytes((tohum * 31 + j * 7) % 251 for j in range(min(boy, 251))) * (boy // 251 + 1)


def karma(b):
    h = 7
    for x in b:
        h = (h * 257 + x) % 1_000_000_007
    return h


def rasgele_metin(r):
    return "".join(r.choice(["a", " ", "\"", "'", "\\", "$X", "*", "ş", "İ", "\n", "\t", "%", ";", "|", "-", "&", "😀", "="]) for _ in range(r.randrange(7)))


def kur(kok, r):
    """Klasörler: PATH'te görünecek ve çalışılacak olanlar. Dönen: PATH'in girdileri (yazılışı, gerçek yolu ya da None)."""
    d = {}
    for ad in ["bir", "iki", "uc", "çalış ma"]:
        (kok / ad).mkdir()
    d["bir"], d["iki"], d["uc"] = {}, {}, {}
    for k in ["bir", "iki", "uc"]:
        for p in ["kukla", "kukla2"]:
            t = r.choice(["yok", "var", "izinsiz", "klasor", "bozuk", "yorumlayicisiz"] if r.random() < 0.3 else ["yok", "var", "var"])
            d[k][p] = t
            y = kok / k / p
            if t in ("var", "izinsiz"):
                os.link(kok / "kukla", y) if t == "var" else shutil.copy(kok / "kukla", y)
                if t == "izinsiz":
                    y.chmod(0o644)
            elif t == "klasor":
                y.mkdir()
            elif t == "bozuk":
                y.write_text("merhaba")
                y.chmod(0o755)
            elif t == "yorumlayicisiz":
                y.write_text("#!/olmayan/yorumlayici\n")
                y.chmod(0o755)
    return d


def ara(kok, agac, yol, ad):
    """execve'nin sırayla denemesi: (sonuç, tam yol)."""
    izin = yorum = False
    for g in yol:
        if not g.startswith("/"):
            continue
        k = Path(g)
        t = agac.get(k.name, {}).get(ad, "yok") if k.parent == kok else "yok"
        if t == "var":
            return "var", str(k / ad)
        if t == "bozuk":
            return "bozuk", None
        izin |= t in ("izinsiz", "klasor")
        yorum |= t == "yorumlayicisiz"
    return "izin" if izin else "yorum" if yorum else "yok", None


ACIKLA = {
    "izin": "başlatılamadı çalıştırma izni yok",
    "bozuk": "başlatılamadı çalıştırılabilir bir dosya değil; betikse ilk satırı yorumlayıcısını söylemeli, örneğin #!/bin/sh",
    "yorum": "başlatılamadı dosya var ama ilk satırındaki yorumlayıcı ya da istediği bir sistem dosyası yok",
    "yok": "bulunamadı",
}


def is_uret(r, kok, agac, yol, burasi, ortam):
    """(iş, beklenen)."""
    ad = r.choice(["kukla", "kukla", "kukla", "kukla2", "kukla2", str(kok / "kukla"), str(kok / "kukla"), "./kukla", "bir/kukla", r.choice(["olmayan", "olmayan/kukla"])])
    if burasi == Path("/"):
        # Kökten başlayan göreli yol.
        ad = r.choice(["kukla", str(kok / "kukla")[1:]])
    klasor = r.choice(["", "", "", "", str(kok / "iki"), str(kok / "çalış ma"), "uc", *r.choice([[], [], [str(kok / "olmayan"), str(kok / "kukla")]])])
    adim, cikan, hata, kod = [], b"", b"", 0
    ek = {r.choice(["X", "Y", "UZUN", "ÇAĞ", "BOZUK"]): rasgele_metin(r) for _ in range(r.choice([0, 0, 1, 2]))}
    arg = [rasgele_metin(r) for _ in range(r.randrange(4))]
    girdi, tohum = r.choice([0, 0, 1, 5, 4096, 70_000]), r.randrange(1000)
    sure = r.choice([None, None, 60_000])
    son = "tamam"
    for _ in range(r.randrange(1, 5)):
        k = r.choice("aohit" if "a" not in adim else "ohit")
        if k == "a":
            adim.append("a")
            cikan += b"\0A"
        elif k in "oh":
            n, t = r.choice([0, 1, 100, 5000, 65_536, 65_537, 200_000]), r.randrange(1000)
            adim.append(f"{k}:{n}:{t}")
            if k == "o":
                cikan += veri(n, t)[:n]
            else:
                hata += veri(n, t)[:n]
        elif k == "i" and "i" not in adim:
            adim.append("i")
            h = 0
            for x in veri(girdi, tohum)[:girdi]:
                h = (h * 33 + x) & 0xFFFFFFFF
            cikan += f"g {girdi} {h}\n".encode()
        elif k == "t" and r.random() < 0.3:
            adim.append(f"t:{TORUN_MS}")
    s = r.random()
    if s < 0.2:
        kod = r.choice([1, 2, 127, 255])
        adim.append(f"x:{kod}")
    elif s < 0.35:
        kod = -r.choice(SINYALLER)
        adim.append(f"k:{-kod}")
    elif s < 0.42:
        # Çıktısını kapatıp süren program: borunun kapanması bitiş değildir.
        adim += ["c:1", "c:2", f"b:{r.randrange(30)}", "x:3"]
        kod = 3
    elif s < 0.47:
        # Kısa ömürlü torun süre dolmadan yazardı.
        adim = [x for x in adim if x[0] != "t"] + [f"t:{TORUN_MS * 20}", "b:9000"]
        sure, son = 500, "süre"
    arg = [",".join(adim), *arg]

    if "/" in ad:
        gercek = Path(os.path.normpath(ad if ad.startswith("/") else burasi / ad))
        if gercek == kok / "kukla":
            bul = "var", str(gercek)
        else:
            t = agac.get(gercek.parent.name, {}).get(gercek.name, "yok") if gercek.parent.parent == kok else "yok"
            bul = {"var": "var", "bozuk": "bozuk", "yok": "yok", "yorumlayicisiz": "yorum"}.get(t, "izin"), str(gercek)
    else:
        bul = ara(kok, agac, yol, ad)
    nerede = Path(klasor) if klasor.startswith("/") else burasi / klasor
    if klasor and nerede == kok / "kukla":
        beklenen = f"başlatılamadı '{klasor}' klasör değil"
    elif klasor and not nerede.is_dir():
        beklenen = f"başlatılamadı '{klasor}' klasörü yok"
    elif bul[0] != "var":
        beklenen = ACIKLA[bul[0]]
    else:
        satir = [b"a " + x.encode().hex().encode() for x in [ad, *arg]]
        satir += [b"e " + (k + b"=" + v).hex().encode() for k, v in ortam.items() if k.decode() not in ek]
        satir += [b"e " + f"{k}={v}".encode().hex().encode() for k, v in ek.items()]
        # Aynı dosyanın iki adı varsa çekirdek açılanı söyler.
        satir += [b"p " + bul[1].encode().hex().encode(), b"k " + str(nerede if klasor else burasi).encode().hex().encode(), b"f "]
        cikan = cikan.replace(b"\0A", b"\n".join(satir) + b"\n") if "a" in adim else cikan
        toplam = len(cikan) + len(hata)
        parca = f"{len(cikan)} {karma(cikan)} {len(hata)} {karma(hata)}"
        beklenen = f"{son} {parca}" if son == "süre" else f"tamam {parca}" if kod == 0 else f"başarısız {kod} {parca}"
    enc = 100_000_000
    if bul[0] == "var" and not beklenen.startswith("başlat") and r.random() < 0.2:
        enc = max(0, toplam + r.choice([-1, 0, 1, -1000, 1000]))
        if toplam > enc:
            beklenen = f"çok {enc}"
    is_ = dict(ad=ad, argümanlar=arg, girdiBoy=girdi, tohum=tohum, klasör=klasor, ortam=ek, süre=sure, enÇok=enc, ekran=False)
    # Ekranı kullanan program: yazdıkları bu programın çıktısına gider. Geride yazan torun ötekilerin çıktısına karışırdı.
    if beklenen.startswith(("tamam", "başarısız")) and girdi and not any(x[0] == "t" for x in adim) and r.random() < 0.3:
        bos = f"0 {karma(b'')} 0 {karma(b'')}"
        return is_ | dict(ekran=True), "tamam " + bos if kod == 0 else f"başarısız {kod} {bos}", cikan, hata
    return is_, beklenen, b"", b""


def kosu(no, tohum, yollar, taban):
    r = random.Random(f"{tohum}/{no}")
    kok = taban / f"k{no}"
    kok.mkdir()
    try:
        os.link(taban / "kukla", kok / "kukla")
        agac = kur(kok, r)
        burasi = r.choice([kok, kok, kok / "iki", Path("/")])
        yol = [r.choice([str(kok / "bir"), str(kok / "iki"), str(kok / "uc"), "", ".", "bir", str(kok / "olmayan"), "/usr/lib"]) for _ in range(r.randrange(1, 6))]
        # arm64 sarmalı öykünücüyü burada bulur.
        yol.append("/usr/bin")
        ortam = {b"PATH": ":".join(yol).encode(), b"X": b"eski", b"BOZUK": b"\xff\xfe", b"BOS": b"", b"UZUN": b"u" * r.choice([1, 5000]), b"ENTOBI_YEREL_DENETIM": b"1"}
        isler = [is_uret(r, kok, agac, yol, burasi, ortam) for _ in range(BIR_KOSUDA)]
        gorev, kapali = r.choice(["görevli", "tek", "tek"]), [f for f in range(3) if r.random() < 0.15]
        # Ekranı görevler paylaşırsa sıra belli değildir; kapalıysa program yazamaz.
        ekranli = gorev == "tek" and not kapali
        (kok / "is.json").write_text(json.dumps([i | dict(ekran=i["ekran"] and ekranli) for i, *_ in isler], ensure_ascii=False))
        if not ekranli:
            isler = [(i, f"{b.split()[0]} {b.split()[1] + ' ' if b.startswith('b') else ''}{len(c)} {karma(c)} {len(h)} {karma(h)}" if i["ekran"] else b, b"", b"") for i, b, c, h in isler]
        ekran = [b"".join(x[k] for x in isler) for k in (2, 3)]
        farklar = []
        for adi, komut in yollar:
            cik = kok / "sonuc.txt"
            cik.unlink(missing_ok=True)
            t0 = time.monotonic()

            def once():
                resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
                for f in kapali:
                    os.close(f)

            # Girdisi verilmeyen program bu programın girdisini okumamalı.
            with subprocess.Popen([*komut, str(kok / "is.json"), str(cik), gorev], env=ortam, cwd=burasi, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, preexec_fn=once) as p:
                kes = threading.Thread(target=durakla, args=(p, random.Random(f"{no}{adi}")))
                kes.start()
                try:
                    cikti, yanlis = p.communicate(b"BU OKUNMAMALI", timeout=120)
                except BrokenPipeError:
                    cikti, yanlis = p.stdout.read(), p.stderr.read()
                finally:
                    kes.join()
            gecen = time.monotonic() - t0
            satirlar = cik.read_text().split("\n") if cik.exists() else []
            beklenen = [x[1] for x in isler] + ["açık 0 çocuk ''"]
            if not p.returncode and satirlar == beklenen and [cikti, yanlis] != ekran:
                farklar.append(f"✗ koşu {no} {adi} ekran: çıkan {len(cikti)} + {len(yanlis)} bayt, beklenen {len(ekran[0])} + {len(ekran[1])}")
            if p.returncode or satirlar != beklenen:
                i = next((i for i, b in enumerate(beklenen) if i >= len(satirlar) or satirlar[i] != b), None)
                farklar.append(f"✗ koşu {no} {adi} {gorev} kapalı={kapali} çıkış={p.returncode} sıra={i}\n   iş: {isler[i][0] if i is not None and i < len(isler) else ''}\n"
                               f"   PATH={yol} ağaç={agac} klasör={burasi}\n   beklenen: {beklenen[i] if i is not None else ''}\n   çıkan:    {satirlar[i] if i is not None and i < len(satirlar) else '—'}\n   {yanlis.decode(errors='replace')[:600]}")
            # Torunun ömrü kadar beklenmiş mi: 9 saniyelik torunlar yalnız süresi dolan işlerdedir, onlarla durdurulmuş olmalıdır.
            sag = [x for x in Path("/proc").iterdir() if x.name.isdigit() and kalan(x, str(kok))]
            if sag or gecen > 60:
                farklar.append(f"✗ koşu {no} {adi}: geride kalan süreç {[x.name for x in sag]}, {gecen:.1f} sn")
        return farklar, sum(b.startswith(("tamam", "başarısız", "süre", "çok")) for _, b, *_ in isler)
    finally:
        shutil.rmtree(kok, ignore_errors=True)


def durakla(p, r):
    """Kullanıcının durdurup (Ctrl+Z) sürdürdüğü program kaldığı yerden sürmeli."""
    for _ in range(3):
        time.sleep(r.random() * 0.3)
        if p.poll() is None:
            p.send_signal(signal.SIGSTOP)
            time.sleep(0.01)
            p.send_signal(signal.SIGCONT)


def kalan(p, iz):
    """Uzun ömürlü torun (süresi dolan işin) hâlâ yaşıyor mu."""
    try:
        k = (p / "cmdline").read_bytes().split(b"\0")
        return any(f"t:{TORUN_MS * 20}".encode() in x for x in k[1:2]) and iz in os.readlink(p / "exe") and "Z" not in (p / "stat").read_text().rsplit(")", 1)[1][:3]
    except OSError:
        return False


def main():
    adet, tohum = int(sys.argv[1]), sys.argv[2]
    taban = Path(tempfile.mkdtemp(prefix="program-"))
    try:
        (taban / "kukla.c").write_text(KUKLA)
        # Öykünücü (arm64_sarmal.sh) kendi açtığı dosyaları başlattığı programa geçirir.
        with open(ENTOBI, "rb") as f:
            f.seek(-4, 2)
            sarmal = f.read() == b"ENTA"
        subprocess.run(["gcc", "-O1", "-static", f"-DOYKUNUCU={int(sarmal)}", "-o", taban / "kukla", taban / "kukla.c"], check=True)
        (taban / "p.ent").write_text(PROGRAM)
        subprocess.run([ENTOBI, "derle", taban / "p.ent", "-o", taban / "p"], check=True, stdout=subprocess.DEVNULL)
        yollar = [("sanal", [ENTOBI, str(taban / "p.ent")]), ("yerel", [str(taban / "p")])]
        n = (adet + BIR_KOSUDA - 1) // BIR_KOSUDA
        with ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
            sonuc = list(h.map(lambda i: kosu(i, tohum, yollar, taban), range(n)))
    finally:
        shutil.rmtree(taban, ignore_errors=True)
    farklar = [f for fs, _ in sonuc for f in fs]
    print("\n".join(farklar[: int(os.environ.get("GOSTER", "4"))]))
    print(f"{n * BIR_KOSUDA} çalıştırma ({sum(k for _, k in sonuc)} programı başlatan), iki yolda; fark {len(farklar)}")
    sys.exit(bool(farklar))


if __name__ == "__main__":
    main()
