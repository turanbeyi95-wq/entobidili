#!/usr/bin/env python3
"""Windows sürümü: her test programı gerçek Windows'ta koşulur; çıktısı ve çıkış kodu Linux'takiyle aynı olmalı.

python3 sinav/deney/windows_sina.py --ağ             dışarıya bağlanma (ad sunucusu, kök sertifika, HTTPS, tanınmayan kök); sanal makine = derlenen program; çıktısı ayrıca gözle okunur
python3 sinav/deney/windows_sina.py --derle [ad parçası]   `derle --hedef windows` çıktıları (öneri 045), Linux'taki yerel programla karşılaştırılır
python3 sinav/deney/windows_sina.py --derle sinav/deney/yerel_bulanik.py 700 <tohum>   aynısı, rastgele sınamanın ürettiği programlarla
python3 sinav/deney/windows_sina.py --burada [ad parçası]   Windows'ta `entobi derle`nin ürettiği dosya = Linux'ta üretilen, bayt bayt
python3 sinav/deney/windows_sina.py --dosya 300 <tohum>   rastgele dosya ve klasör işlemleri: derlenen program = `entobi.exe`
python3 sinav/deney/windows_sina.py --program 200 <tohum>   rastgele program çalıştırmaları (`standart/program`): `entobi.exe` = derlenen program = model
python3 sinav/deney/windows_sina.py --konsol [tohum]   derlenen programın komut satırı, girdisi, klavyesi, ekranı
python3 sinav/deney/windows_sina.py [ad parçası]     EXE=target/surum/entobi.exe, ISO=<Windows 10/11 kurulum diski>, SURE=900

Windows kurulmaz: kurulum diskinin kendi küçük ortamı (Windows PE) QEMU'da açılır, programlar orada koşar, makine kapanır; hiçbir şey kalıcı olmaz.
Koşulacak dosyalar ikinci bir (FAT) diskle gider, sonuç aynı diskten okunur.
"""
import collections, glob, itertools, json, os, random, re, resource, shutil, socket, subprocess, sys, tempfile, time, urllib.parse, zlib
from concurrent.futures import ThreadPoolExecutor

KOK = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
ENTOBI = os.path.abspath(os.environ.get("ENTOBI", os.path.join(KOK, "target/release/entobi")))
EXE = os.path.abspath(os.environ.get("EXE", os.path.join(KOK, "target/surum/entobi.exe")))
DOSYA = "sinav/deney/windows/dosya.ent"
SURE = int(os.environ.get("SURE", "900"))

# Kurulum ekranı gelmeden, Windows PE hazır olunca çalışan komut.
YANIT = """<?xml version="1.0" encoding="utf-8"?>
<unattend xmlns="urn:schemas-microsoft-com:unattend"><settings pass="windowsPE">
<component name="Microsoft-Windows-Setup" processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS"
 xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State"><RunSynchronous><RunSynchronousCommand wcm:action="add"><Order>1</Order>
<Path>cmd /c for %d in (C D E F G H I) do if exist %d:\\kos.cmd call %d:\\kos.cmd %d:</Path></RunSynchronousCommand></RunSynchronous></component>
</settings></unattend>
"""
KOS = r"""@echo off
chcp 65001 >nul
(echo select disk 0& echo create partition primary& echo format fs=ntfs quick& echo assign letter=W) >X:\dp.txt
diskpart /s X:\dp.txt >X:\dp.log || copy /y X:\dp.log %1\sonuc.txt
xcopy /e /i /q %1\is W:\is >nul
W:
cd \is
set ENTOBI_YEREL_DENETIM=1
AG_KOMUTU
mkdir W:\tmp W:\dev\shm
for /f "usebackq delims=" %%f in ("liste.txt") do call :bir "%%f"
copy /y X:\sonuc.txt %1\sonuc.txt >nul
wpeutil shutdown
ping -n 60 127.0.0.1 >nul
exit /b
:bir
>>X:\sonuc.txt echo @@@%~1
cd \is
AYRI_KLASOR
if "%~1"=="dosya.ent" cd bos
if "%~1"=="KUR" goto kur
if "%~1"=="SUNUCU" goto sunucu
W:\is\entobi.exe %~1 >>X:\sonuc.txt 2>&1 <nul
goto son
:sunucu
W:\is\entobi.exe sunucu >>X:\sonuc.txt 2>&1 <W:\is\oturum.txt
goto son
:kur
mkdir "W:\Kullanıcı Adı\ek"
xcopy /e /i /q W:\is "W:\Kullanıcı Adı\paket" >nul
set "LOCALAPPDATA=W:\Kullanıcı Adı\ek"
cmd /c "W:\Kullanıcı Adı\paket\kur.cmd" >>X:\sonuc.txt 2>&1 <nul
"W:\Kullanıcı Adı\ek\Programs\Entobi\entobi.exe" sürüm >>X:\sonuc.txt 2>&1 <nul
:son
>>X:\sonuc.txt echo @@@=%errorlevel%
"""


def iso_bul():
    v = os.environ.get("ISO") or next(iter(sorted(glob.glob(os.path.expanduser("~/Gelistirme/SanalMakineler/iso/Win1*.iso")))), None)
    if not v:
        sys.exit("Windows kurulum diski (.iso) yok: ISO=… verin")
    return v


def monitor(d, komut):
    with socket.socket(socket.AF_UNIX) as m:
        try:
            m.connect(os.path.join(d, "m"))
            m.sendall(komut.encode() + b"\n")
            time.sleep(0.3)
        except OSError:
            pass


def windowsta(satirlar, dosyalar, sure=SURE, ag=False, exe=EXE, ayri=False):
    """`entobi.exe <satır>` (`exe` yoksa satırın kendisi, `is` klasöründe) sonuçları: {satır: (çıkış kodu, çıktı)}. `KUR` satırı kur.cmd dosyasını koşar. `dosyalar`: {diskteki yol: baytlar}. `ayri`: her satır kendi boş klasöründe koşar. `ag`: dışarıya bağlanılır; metinse QEMU'nun ek ağ ayarıdır (",hostfwd=…")."""
    os.makedirs(os.path.join(KOK, "target/windows"), exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="sina-", dir=os.path.join(KOK, "target/windows")) as d:
        for yol, v in {**dosyalar, "liste.txt": "\r\n".join(satirlar).encode() + b"\r\n", **({"entobi.exe": open(exe, "rb").read()} if exe else {})}.items():
            h = os.path.join(d, "is", yol)
            os.makedirs(os.path.dirname(h), exist_ok=True)
            open(h, "wb").write(v)
        open(os.path.join(d, "Autounattend.xml"), "w").write(YANIT)
        kos = KOS if exe else KOS.replace("W:\\is\\entobi.exe %~1", "call W:\\is\\%~1" if ayri else "%~1")
        kos = kos.replace("AYRI_KLASOR", "set /a no+=1 >nul\nmkdir W:\\b\\%no%\ncd W:\\b\\%no%" if ayri else "").replace("AG_KOMUTU", ("wpeutil InitializeNetwork" + "\nwpeutil DisableFirewall" * (ag is not True)) if ag else "")
        open(os.path.join(d, "kos.cmd"), "w", newline="").write(kos.replace("\n", "\r\n"))
        disk = os.path.join(d, "disk.img")
        with open(disk, "wb") as f:
            f.truncate(128 << 20)
        ortam = {**os.environ, "MTOOLS_SKIP_CHECK": "1", "LC_ALL": "C.UTF-8"}
        subprocess.run(["mformat", "-i", disk, "-F", "-v", "ENTOBI", "::"], check=True, env=ortam)
        subprocess.run(["mcopy", "-i", disk, "-s", "-Q", *(os.path.join(d, x) for x in ("is", "Autounattend.xml", "kos.cmd")), "::"], check=True, env=ortam)
        k = ["nice", "qemu-system-x86_64", "-machine", "q35,accel=kvm", "-cpu", "host", "-smp", "2", "-m", "2048", "-display", "none", "-no-reboot"]
        k += ["-drive", f"file={iso_bul()},media=cdrom,readonly=on", "-boot", "d", "-device", "qemu-xhci", "-drive", f"file={disk},format=raw,if=none,id=u"]
        # Programların koştuğu disk: boş gelir, NTFS olarak biçimlenir.
        with open(os.path.join(d, "ntfs.img"), "wb") as f:
            f.truncate(1 << 30)
        k += ["-drive", f"file={d}/ntfs.img,format=raw,if=none,id=n,cache=unsafe", "-device", "ide-hd,drive=n,bus=ide.4"]
        k += ["-device", "usb-storage,drive=u,removable=on", "-monitor", f"unix:{d}/m,server,nowait", "-nic", "user,model=e1000e" + (ag if isinstance(ag, str) else "") if ag else "none"]
        with subprocess.Popen(k, stdin=subprocess.DEVNULL) as p:
            try:
                # Kurulum diski açılmak için bir tuş bekler.
                for _ in range(12):
                    time.sleep(1)
                    monitor(d, "sendkey ret")
                p.wait(sure)
            except subprocess.TimeoutExpired:
                ekran = os.path.join(KOK, "target/windows/ekran.ppm")
                monitor(d, f"screendump {ekran}")
                p.kill()
                sys.exit(f"Windows {sure} saniyede bitmedi; son ekran: {ekran}")
        r = subprocess.run(["mtype", "-i", disk, "::sonuc.txt"], capture_output=True, env=ortam)
        if r.returncode:
            sys.exit(f"Windows sonuç yazmadan kapandı: {r.stderr.decode()}")
    open(os.path.join(KOK, "target/windows/sonuc.txt"), "wb").write(r.stdout)
    cikti = {}
    for m in re.finditer(rb"@@@([^=\r\n][^\r\n]*)\r\n(.*?)@@@=(-?\d+)\r\n", r.stdout, re.S):
        cikti[m[1].decode()] = (int(m[3]), m[2].decode(errors="replace"))
    return cikti


# VS Code sürücüyü böyle yazar: küçük harf, iki nokta kaçışlı.
BELGE = "file:///w%3A/is/sunucu/%C3%B6rnek/ana.ent"


def oturum():
    """Dil sunucusuna yollanacak hazır oturum (öneri 040): Windows yolları, klasörler arası `kullan`."""
    ana = 'kullan "ortak/para"\nyaz(para.topla(1, 2))\n'
    para = "açık fonksiyon topla(a: tam, b: tam) -> tam\n    döndür a + b\nson\n"
    yer = {"textDocument": {"uri": BELGE}, "position": {"line": 1, "character": 10}}
    iletiler = [
        {"id": 1, "method": "initialize", "params": {}},
        {"method": "textDocument/didOpen", "params": {"textDocument": {"uri": BELGE, "version": 1, "text": ana}}},
        {"id": 2, "method": "textDocument/definition", "params": yer},
        {"id": 3, "method": "textDocument/rename", "params": {**yer, "newName": "ekle"}},
        {"id": 4, "method": "shutdown"},
        {"method": "exit"},
    ]
    b = b""
    for i in iletiler:
        v = json.dumps({"jsonrpc": "2.0", **i}, ensure_ascii=False).encode()
        b += b"Content-Length: %d\r\n\r\n" % len(v) + v
    return {"oturum.txt": b, "sunucu/entobi.paket": b"", "sunucu/örnek/ana.ent": ana.encode(), "sunucu/ortak/para.ent": para.encode()}


def oturum_kusuru(sonuc):
    kod, cikti = sonuc
    y = {m["id"]: m.get("result") for m in map(json.loads, re.findall(r"Content-Length: \d+\s+(\{.*?\})(?=Content-Length|\s*$)", cikti, re.S)) if "id" in m}
    yol = lambda u: urllib.parse.unquote(u).lower()
    para = "file:///w:/is/sunucu/ortak/para.ent"
    try:
        # Açık belge düzenleyicinin yazdığı adresle anılmalı; yoksa ikinci bir belge sanılır.
        tamam = kod == 0 and yol(y[2]["uri"]) == para and {k if k == BELGE else yol(k): len(v) for k, v in y[3]["changes"].items()} == {BELGE: 1, para: 1}
    except (KeyError, TypeError):
        tamam = False
    if not tamam:
        print(f"=== dil sunucusu: çıkış {kod}\n{cikti[-3000:]}")
    return int(not tamam)


def topla(komut, klasor):
    """Rastgele sınamanın derlediği programları toplar: `entobi`nin yerine, kaynağı saklayıp asıl ikiliyi koşan betik verilir."""
    sar = os.path.join(klasor, "entobi")
    open(sar, "w").write(f'#!/bin/sh\n[ "$1" = derle ] && for a; do case "$a" in *.ent) cp "$a" "{klasor}/$$.ent"; [ ! -f veri.bin ] || cp veri.bin "{klasor}/$$.bin";; esac; done\nexec "{os.path.abspath(ENTOBI)}" "$@"\n')
    os.chmod(sar, 0o755)
    subprocess.run([sys.executable, *komut], env={**os.environ, "ENTOBI": sar}, stdout=subprocess.DEVNULL, check=True, cwd=KOK)
    return [os.path.join(klasor, f) for f in sorted(os.listdir(klasor)) if f.endswith(".ent")]


def derlenmis(desen, komut=()):
    """`testler/`deki (`komut` verilirse o rastgele sınamanın ürettiği) programların `.exe`leri: gerçek Windows'ta koşar; çıktı ve çıkış kodu Linux'taki yerel programınkiyle aynı olmalı."""
    ortam, bas = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}, time.time()
    izlenen = subprocess.run(["git", "ls-files", "-coz", "--exclude-standard", "testler", "ornekler", "olcum"], capture_output=True, text=True, check=True, cwd=KOK).stdout.split("\0")
    os.makedirs(os.path.join(KOK, "target/windows"), exist_ok=True)
    gecici = tempfile.TemporaryDirectory(dir=os.path.join(KOK, "target/windows"))
    hepsi = topla(komut, gecici.name) if komut else sorted(f for f in izlenen if f.endswith(".ent") and desen in f)
    say, red, dosyalar, linux = collections.Counter(), collections.Counter(), {}, {}
    # `veri.bin` kullanan program (`testler/bellek`): dosya baştan verilir, program bitince içeriği de karşılaştırılır.
    dok = os.path.join(gecici.name, "dok")
    open(dok + ".txt", "w").write('değişken d = dosyaBaytOku("veri.bin") yakala _ => []\nher i 0..d.uzunluk() / 64 + 1 içinde\n    yaz(d.dilim(i * 64, enKüçük(i * 64 + 64, d.uzunluk())))\nson\n')
    os.rename(dok + ".txt", dok + ".kaynak")
    for ek in ([], ["--hedef", "windows"]):
        subprocess.run([ENTOBI, "derle", dok + ".kaynak", "-o", dok + ".exe" * bool(ek), *ek], check=True, capture_output=True)

    def veri(f):
        if b'"veri.bin"' not in open(os.path.join(KOK, f), "rb").read():
            return None
        return open(f[:-4] + ".bin", "rb").read() if komut else bytes(i % 251 for i in range(8192))

    def hazirla(f):
        with tempfile.TemporaryDirectory(dir=os.path.join(KOK, "target/windows")) as d:
            k = lambda *a: subprocess.run([ENTOBI, "derle", f, "-o", f"{d}/p", *a], capture_output=True, text=True, cwd=KOK, env=ortam)
            if k().returncode:
                return f, "Linux'ta da derlenmez", None, None
            if b"/proc/" in open(os.path.join(KOK, f), "rb").read():
                return f, "Linux'un /proc klasörünü okur", None, None
            w = k("--hedef", "windows")
            if w.returncode:
                n = re.search(r"\[Y002\]: (.*)", w.stderr)
                hata = re.search(r"(?m)^(hata.*|Entobi iç hatası.*)$", w.stderr)
                return f, n[1] if n else f"DERLENMEDİ {f}: {hata and hata[1]}", None, None
            b, v = f"{d}/bos", veri(f)
            os.mkdir(b)
            if v is not None:
                open(f"{b}/veri.bin", "wb").write(v)
            # Rastgele programın çıktısı katlanarak büyüyebilir.
            with open(f"{d}/c", "w+b") as c:
                try:
                    # Program dosya silebilir: yalnız kendi boş klasörü yazılır.
                    kutu = ["bwrap", "--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--bind", b, b, "--chdir", b, "--unshare-all", "--die-with-parent"]
                    r = subprocess.run([*kutu, f"{d}/p"], stdin=subprocess.DEVNULL, stdout=c, stderr=subprocess.STDOUT, timeout=5 if komut else 60,
                                       preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_FSIZE, (1 << 18, 1 << 18)) if komut else None)
                except subprocess.TimeoutExpired:
                    return f, "uzun", None, None
                if komut and c.tell() >= 1 << 18:
                    return f, "çıktısı büyük", None, None
                if v is not None:
                    subprocess.run([dok], stdout=c, check=True, cwd=b)
                c.seek(0)
                return f, None, open(f"{d}/p.exe", "rb").read(), (r.returncode, c.read().decode(errors="replace"))

    with ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        for f, neden, exe, sonuc in h.map(hazirla, hepsi):
            if neden:
                red[neden] += 1
            else:
                ad, v = f"p{len(dosyalar)}.exe", veri(f)
                dosyalar[ad] = [(ad, exe)]
                if v is not None:
                    n = ad[:-4]
                    betik = f"@echo off\r\ncopy W:\\is\\{n}.bin veri.bin >nul\r\nW:\\is\\{ad}\r\nset kod=%errorlevel%\r\nW:\\is\\dok.exe\r\nexit /b %kod%\r\n"
                    dosyalar[f"{n}.cmd"] = dosyalar.pop(ad) + [(f"{n}.bin", v), (f"{n}.cmd", betik.encode())]
                    ad = f"{n}.cmd"
                linux[ad] = (f, sonuc)
    adlar, w = list(dosyalar), {}
    for i in range(0, len(adlar), 800):
        w |= windowsta(adlar[i : i + 800], {"dok.exe": open(dok + ".exe", "rb").read()} | {y: b for a in adlar[i : i + 800] for y, b in dosyalar[a]}, exe=None, ayri=True)
    for ad, (f, l) in linux.items():
        b = w.get(ad)
        # Bilerek geçersiz adrese dokunan çekirdek programları iki sistemde de çöker; çökmenin kodu ayrıdır (139: SIGSEGV).
        if b and l[0] == 139 and b == (255, l[1]):
            say["ikisi de çöktü"] += 1
            continue
        # Eşlenen dosyanın adresini işletim sistemi seçer; iletide yazar.
        if b and (b[0], re.sub(r"adres \d{12,}", "adres", b[1])) == (l[0], re.sub(r"adres \d{12,}", "adres", l[1])):
            say["aynı"] += 1
            continue
        say["fark"] += 1
        if say["fark"] <= 12:
            if komut:
                shutil.copy(f, os.path.join(KOK, "target/windows/fark.ent"))
            print(f"=== {f}: çıkış {l[0]}, Windows'ta {b and b[0]}")
            ayri = [(x, y) for x, y in itertools.zip_longest(l[1].split("\n"), (b[1] if b else "").split("\n")) if x != y]
            for x, y in ayri[:3]:
                print(f"  Linux:   {str(x)[:300]!r}\n  Windows: {str(y)[:300]!r}")
    if not dosyalar:
        sys.exit("hiç program koşmadı: ad yanlış ya da sınama '--yerel' ister (gorev_bulanik.py 500 1 --yerel)")
    print(f"{len(dosyalar)} program: {dict(say)}, {time.time() - bas:.0f} sn")
    for n, k in red.most_common():
        print(f"  {k:4} {n}")
    return say["fark"] > 0 or any(n.startswith("DERLENMEDİ") for n in red)


def taninmayan(d):
    """Kendi köküyle imzalı, kökünü de yollayan `https` sunucusu: (kapı, kökün DER'i)."""
    import datetime, ipaddress, random, ssl, threading
    sys.path.insert(0, os.path.join(KOK, "sinav/deney"))
    from cryptography.hazmat.primitives.serialization import Encoding, NoEncryption, PrivateFormat
    from sertifika_bulanik import Halka, x509

    r, simdi = random.Random(2), datetime.datetime.now()
    kok, sun = Halka(r, "Tanınmayan Kök", True), Halka(r, "Sunucu", False)
    for h in (kok, sun):
        h.bas, h.bit, h.eku = simdi - datetime.timedelta(days=2), simdi + datetime.timedelta(days=2), None
    sun.san = [x509.IPAddress(ipaddress.ip_address("127.0.0.1"))]
    k = kok.kur(kok)
    with open(f"{d}/taninmayan.pem", "wb") as f:
        f.write(sun.key.private_bytes(Encoding.PEM, PrivateFormat.PKCS8, NoEncryption()) + sun.kur(kok).public_bytes(Encoding.PEM) + k.public_bytes(Encoding.PEM))
    c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    c.load_cert_chain(f"{d}/taninmayan.pem")
    dinle = socket.create_server(("127.0.0.1", 0))

    def yanitla(s):
        try:
            with c.wrap_socket(s, server_side=True) as t:
                t.recv(4096)
                t.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\ntamam\n")
        except OSError:
            pass  # istemci sertifikayı geri çevirdi

    def sun_():
        while True:
            threading.Thread(target=yanitla, args=(dinle.accept()[0],), daemon=True).start()

    threading.Thread(target=sun_, daemon=True).start()
    return dinle.getsockname()[1], k.public_bytes(Encoding.DER)


def yardimci(ad="windows_konsol"):
    """Windows'ta koşan yardımcı program."""
    k = os.path.join(KOK, f"target/windows/{ad}.exe")
    subprocess.run(["rustc", "--edition", "2024", "-O", "-C", "panic=abort", "--target", "x86_64-pc-windows-gnu", "-C", f"linker={KOK}/surum/windows/bagla.sh",
                    "-C", "dlltool=llvm-dlltool", os.path.join(KOK, f"sinav/deney/{ad}.rs"), "-o", k], check=True)
    return open(k, "rb").read()


def burada(desen):
    """`entobi derle` Windows'un kendisinde: ürettiği dosya, üç hedefte de Linux'ta üretilenle bayt bayt aynı olmalı."""
    izlenen = subprocess.run(["git", "ls-files", "-coz", "--exclude-standard", "testler", "ornekler", "olcum"], capture_output=True, text=True, check=True, cwd=KOK).stdout.split("\0")
    dosyalar = {f: open(os.path.join(KOK, f), "rb").read() for f in izlenen if f}
    dosyalar |= {"konsol.exe": yardimci(), "entobi.exe": open(EXE, "rb").read(), "b.cmd": b"@echo off\r\nkonsol.exe --derle kaynaklar.txt\r\n"}
    kaynaklar = []
    with tempfile.TemporaryDirectory(dir=os.path.join(KOK, "target/windows")) as d, ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:

        def bir(is_):
            h, f = is_
            o = f"{d}/{h}{f.replace('/', '_')}.exe"
            r = subprocess.run([ENTOBI, "derle", f, "--hedef", h, "-o", o], capture_output=True, cwd=KOK, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
            if r.returncode:
                return None
            b = open(o, "rb").read()
            os.unlink(o)
            return f"{h}\t{f}\t{len(b)}\t{zlib.crc32(b)}"

        isler = [(h, f) for h in ("windows", "x86-64", "arm64") for f in sorted(izlenen) if f.endswith(".ent") and desen in f]
        kaynaklar += filter(None, h.map(bir, isler))
    dosyalar["kaynaklar.txt"] = "\n".join(kaynaklar).encode()
    kod, cikti = windowsta(["cmd /c b.cmd"], dosyalar, exe=None).get("cmd /c b.cmd", (1, "sonuç yok"))
    print(cikti.rstrip())
    return kod or f"{len(kaynaklar)} aynı, 0 farklı" not in cikti


def dosya(n, tohum):
    """Rastgele dosya işlemleri gerçek NTFS'te: derlenen program = aynı programı koşan `entobi.exe` (yanıtlar, hatalar, ağacın son hâli)."""
    sys.path.insert(0, os.path.join(KOK, "sinav/deney"))
    from dosya_bulanik import PROGRAM

    ek = '''
        "oku" => döndür (dene dosyaBaytOku(p[1])).birleştir(",")
        "yaz" => dene dosyaYaz(p[1], p[2])
        "ekle" => dene dosyaEkle(p[1], p[2])
        "güvenli" => dene dosyaYazGüvenli(p[1], p[2])
        "varMı" => döndür "{dosyaVarMı(p[1])}"
        "bilgi" =>'''
    kaynak = PROGRAM.replace('\n        "bilgi" =>', ek, 1)
    assert kaynak != PROGRAM
    k = os.path.join(KOK, "target/windows/d.ent")
    open(k, "w").write(kaynak)
    subprocess.run([ENTOBI, "derle", "d.ent", "--hedef", "windows", "-o", "d"], cwd=os.path.dirname(k), check=True, capture_output=True, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
    dosyalar = {"d.ent": kaynak.encode(), "d.exe": open(k[:-4] + ".exe", "rb").read(), "entobi.exe": open(EXE, "rb").read(), "dosya.exe": yardimci("windows_dosya_sina")}
    satir = f"dosya.exe {n} {tohum}"
    y = os.path.join(KOK, "target/windows/yollar.ent")
    open(y, "w").write(YOLLAR)
    subprocess.run([ENTOBI, "derle", y, "--hedef", "windows", "-o", y[:-4]], check=True, capture_output=True)
    girdi, beklenen = yollar(20000, tohum)
    dosyalar |= {"yollar.txt": girdi.encode(), "yollar.ent": YOLLAR.encode(), "yollar.exe": open(y[:-4] + ".exe", "rb").read()}
    yol_kosulari = ["entobi.exe yollar.ent", "yollar.exe"]
    yaris, koruma = "dosya.exe yarış 40", "dosya.exe koruma"
    sonuc = windowsta([*yol_kosulari, koruma, yaris, satir], dosyalar, exe=None)
    kotu = 0
    for k in yol_kosulari:
        c = sonuc.get(k, (1, ""))[1].replace("\r", "").splitlines()
        fark = [(g, b, c[i : i + 1]) for i, (g, b) in enumerate(zip(girdi.split("\n"), beklenen)) if c[i : i + 1] != [b]]
        print(f"{k}: {len(beklenen)} yol, Python'un ntpath'inden farklı: {len(fark)}", *fark[:4], sep="\n  ")
        kotu += len(fark)
    for k, beklenen in ((koruma, "silinen: 0"), (yaris, "dokunulan: 0\n")):
        y = sonuc.get(k, (1, f"{k}: sonuç yok"))[1].replace("\r", "")
        print(y.rstrip())
        kotu += y.count(beklenen) != (1 if k == koruma else 2)
    kod, cikti = sonuc.get(satir, (1, "sonuç yok"))
    print(cikti.rstrip())
    return kotu or kod or ": 0 fark" not in cikti


YOLLAR = '''
kullan standart/dosya
her s (dene dosyaOku("yollar.txt")).böl("\\n") içinde
    sabit p = s.böl("|")
    yaz("{dosya.ad(p[0])}|{dosya.üst(p[0])}|{dosya.birleştir(p[0], p[1])}")
son
'''


def yollar(n, tohum):
    """(girdi, beklenen): `dosya.ad`, `dosya.üst`, `dosya.birleştir` = Python'un `ntpath`i."""
    import ntpath
    import random

    r = random.Random(tohum)
    parca = ["/", "\\", "\\", "C:", "d:", "ş", "a.b", "..", ".", "?", "UNC", ":", "\\\\"]
    yol = lambda: "".join(r.choice(parca) for _ in range(r.randrange(7)))
    girdi, beklenen = [], []
    for _ in range(n):
        a, b = yol(), yol()
        s, k = ntpath.splitdrive(a)
        ad = ntpath.basename(a)
        bas = k[: len(k) - len(ad)]
        # Aynı sürücü yazılmışsa ntpath onu atıp ekler; biz sürücülü yolu hep olduğu gibi alırız.
        bir = b if ntpath.splitdrive(b)[0] else ntpath.join(a, b)
        # Araya "/" konur; ağdaki klasörün kendisine de (ntpath orada boş b'yi yok sayar).
        if not b and s and not k and s[-1] not in ":/\\":
            bir = a + "/"
        if bir == f"{a}\\{b}":
            bir = f"{a}/{b}"
        girdi.append(f"{a}|{b}")
        beklenen.append(f"{ad}|{s + (bas.rstrip('\\/') or bas)}|{bir}")
    return "\n".join(girdi), beklenen


def konsol(tohum):
    """Derlenen programın Windows'la konuştuğu yerler: komut satırı, dosyadan ve borudan girdi, gerçek konsolda klavye ve ekran. Ölçüt: aynı
    programı koşan `entobi.exe` (sanal makine; komut satırını ve konsolu Rust'ın ölçünlü kütüphanesi okur)."""
    k = os.path.join(KOK, "target/windows")
    os.makedirs(k, exist_ok=True)
    programlar = {
        "arg": 'sabit a = argümanlar()\nyaz(a.uzunluk())\nher x a içinde\n    yaz("[{x}]")\nson\n',
        "girdi": 'değişken n = 0\ndöngü\n    sabit s = oku() ?? dur\n    n += 1\n    yaz("{n} {s.uzunluk()} [{s}]")\nson\nyaz("bitti")\n',
        "sor": 'yazBitişik("Adın ne? ")\nsabit ad = oku() ?? "yok"\nyaz("Merhaba {ad}, {ad.uzunluk()} harf")\nyazBitişik("Yaşın? ")\n'
               'sabit y = (oku() ?? "").tam() yakala _ => 0\nyaz("Seneye {y + 1}")\n',
        "hata": 'yaz("merhaba ğüş")\nçık(7)\n',
        "cok": 'her i 0..3000 içinde\n    yazBitişik("ğüşıöç€𝄞İ")\nson\nyaz()\nyaz("son")\n',
        # Başlattığı program aynı ekranı ve klavyeyi kullanır (öneri 047); yazılanların sırası bozulmaz.
        "ekran": 'kullan standart/program\n\nyazBitişik("önce ")\nsabit ç = dene program.çalıştır("cmd", ["/d", "/v:on", "/c", "set /p a=ad? & echo [!a!]"], ekran: doğru)\n'
                 'yaz("sonra", ç.çıkan.uzunluk(), ç.hata.uzunluk())\nyaz(oku() ?? "yok")\n',
        # Görevler: girdiyi birlikte okurlar (kilit), çok sayıda açılıp kapanınca bellek ve tutamaç birikmez.
        "kilit": 'fonksiyon say(k: tam) -> dizi<tam>\n    değişken y = [0, 0]\n    döngü\n        sabit s = oku() ?? dur\n        y[0] += 1\n        y[1] = (y[1] + s.uzunluk() * s.uzunluk() + k - k) % 1000003\n    son\n    döndür y\nson\n'
                 + "".join(f"değişken g{i} = başlat say({i})\n" for i in range(6)) + "değişken n = 0\ndeğişken h = 0\n" + "".join(f"n += g{i}.sonuç()[0]\nh += g{i}.sonuç()[1]\n" for i in range(6)) + 'yaz(n, h % 1000003)\n',
        "gorev": 'fonksiyon üret(n: tam, d: dizi<metin>) -> dizi<metin>\n    değişken y = d\n    her i 0..50 içinde\n        y.ekle("öğe {n} {i}".tekrarla(100))\n    son\n    döndür y\nson\ndeğişken t = 0\nher n 0..10000 içinde\n'
                 '    değişken g = başlat üret(n, ["a", "b{t}"])\n    değişken r = g.sonuç()\n    t += r.uzunluk() + r[51].uzunluk()\nson\nyaz(t)\n',
    }
    r, dosyalar = random.Random(tohum), {"konsol.exe": yardimci(), "entobi.exe": open(EXE, "rb").read()}
    for ad, m in programlar.items():
        kaynak = f"{k}/{ad}.ent"
        open(kaynak, "w").write(m)
        subprocess.run([ENTOBI, "derle", kaynak, "--hedef", "windows", "-o", f"{k}/{ad}.exe"], check=True, capture_output=True)
        dosyalar[f"{ad}.ent"], dosyalar[f"{ad}.exe"] = m.encode(), open(f"{k}/{ad}.exe", "rb").read()
    # Komut satırları: tırnak, ters bölü, boşluk, Türkçe harf. cmd'nin kendi anlam verdiği imler yazılmaz.
    satirlar = ["", '""', '"a b" c', 'a\\\\"b c" d', '"a\\"b"', 'a"b""c d"e', '"son', '\\', '"\\\\"', 'ğüş "İ ı" 𝄞', "\t a \t b "]
    satirlar += ["".join(r.choice('"\\ \tabİ"\\ ') for _ in range(r.randint(1, 24))) for _ in range(150)]
    bat = lambda ne: ("@echo off\r\nchcp 65001 >nul\r\n" + "".join(f"{ne} {s}\r\n" for s in satirlar)).encode()
    dosyalar["arg_v.cmd"], dosyalar["arg_y.cmd"] = bat("entobi.exe arg.ent"), bat("arg.exe")
    # Girdi: satır sonu türleri, uzun satır, boş dosya, sonunda satır sonu olmayan.
    uzun = "ş" * 70000
    dosyalar["g1"], dosyalar["g2"] = f"bir\r\niki\n\nğüş\r\n{uzun}\r\nson".encode(), b""
    dosyalar["g3"] = "".join("".join(r.choice("aşİ€𝄞 ") for _ in range(r.randint(0, 300))) + r.choice(["\n", "\r\n"]) for _ in range(2000)).encode()
    for ad, ne in (("v", "entobi.exe girdi.ent"), ("y", "girdi.exe")):
        dosyalar[f"g_{ad}.cmd"] = ("@echo off\r\n" + "".join(f"{ne} <{g}\r\ntype {g} | {ne}\r\n" for g in ("g1", "g2", "g3"))).encode()
        dosyalar[f"kilit_{ad}.cmd"] = ("@echo off\r\n" + "".join(f"{ne.replace('girdi', 'kilit')} <{g}\r\ntype {g} | {ne.replace('girdi', 'kilit')}\r\n" for g in ("g1", "g2", "g3"))).encode()
    tuslar = {"ad": ("sor", "Işıl Çağlayan\\n41\\n"), "vekil": ("girdi", "a𝄞b\\n\\nİ€\\n\\z\\n"), "yarim": ("girdi", "abc\\z\\n\\z\\n"), "uzun": ("girdi", "ş" * 1500 + "\\n" + "\\z\\n"), "cok": ("cok", ""), "ekran": ("ekran", "Işıl\\nVeli\\n")}
    ciftler = [("cmd /c arg_v.cmd", "cmd /c arg_y.cmd"), ("cmd /c g_v.cmd", "cmd /c g_y.cmd"), ("cmd /c kilit_v.cmd", "cmd /c kilit_y.cmd")]
    for ad, (p, t) in tuslar.items():
        for y, ne in (("v", f"entobi.exe {p}.ent"), ("y", f"{p}.exe")):
            dosyalar[f"k_{ad}_{y}.cmd"] = f'@echo off\r\nchcp 65001 >nul\r\nkonsol.exe "{t}" {ne}\r\n'.encode()
        ciftler.append((f"cmd /c k_{ad}_v.cmd", f"cmd /c k_{ad}_y.cmd"))
    # Çift tıklanmış gibi: pencere kapanmadan bekler, Enter ile kapanır, çıkış kodu değişmez.
    dosyalar["p.cmd"] = b"@echo off\r\nchcp 65001 >nul\r\nkonsol.exe --pencere hata.exe\r\n"
    # Adresi Windows seçer (ASLR): dosya başına bir kez, dosya bellekte kaldıkça aynı. Kopyalar ayrı dosyadır.
    dosyalar |= {f"adres{i}.exe": dosyalar["hata.exe"] for i in range(6)}
    adres = "konsol.exe --adres " + " ".join(f"adres{i}.exe" for i in range(6))
    w, kotu = windowsta([x for c in ciftler for x in c] + ["cmd /c p.cmd", "konsol.exe --ölç gorev.exe", adres], dosyalar, exe=None), 0
    yer = re.findall(r"adres (0x\w+) çıkış 7", w.get(adres, (0, ""))[1])
    tamam = len(set(yer)) == 6 and "0x140000000" not in yer
    kotu += not tamam
    print(f"{'aynı' if tamam else 'FARK'}: altı kopyanın adresi {yer}")
    pencere = w.get("cmd /c p.cmd", (0, ""))[1].strip().split("\n")
    bekle = ["açık bekliyor", "merhaba ğüş", "", "Kapatmak için Enter'a basın.", "Enter kapattı çıkış 7"]
    kotu += pencere != bekle
    print(f"{'aynı' if pencere == bekle else 'FARK'}: çift tıklama\n   " + "\n   ".join(pencere))
    olcu = w.get("konsol.exe --ölç gorev.exe", (0, ""))[1].split()
    tamam = olcu[1:4] == ["çıkış", "0", "ölçü"] and int(olcu[4]) < 100 and int(olcu[5]) < 100
    kotu += not tamam
    print(f"{'aynı' if tamam else 'FARK'}: 10.000 görev (sonuç, en çok bellek MB, tutamaç, ms): {olcu}")
    for v, y in ciftler:
        a, b = w.get(v), w.get(y)
        ayni = a == b and a is not None and a[1] != ""
        kotu += not ayni
        print(f"{'aynı' if ayni else 'FARK'}: {y} ({len(b[1]) if b else 0} harf)")
        if not ayni:
            for x, z in [(x, z) for x, z in itertools.zip_longest((a or (0, ""))[1].split("\n"), (b or (0, ""))[1].split("\n")) if x != z][:4]:
                print(f"   makine: {str(x)[:160]!r}\n   yerel:  {str(z)[:160]!r}")
        elif " /c k_" in y and len(b[1]) < 400:
            print("   " + b[1].strip().replace("\n", "\n   "))
    ekran = w.get("cmd /c k_ekran_y.cmd", (0, ""))[1]
    if "önce ad? Işıl\n[Işıl]\nsonra 0 0\nVeli\nVeli" not in re.sub(r"[ \r]*\n", "\n", ekran):
        kotu += 1
        print(f"FARK: başlatılan program ekranı ve klavyeyi kullanamadı: {ekran!r}")
    return kotu > 0


def program(n, tohum):
    """Rastgele program çalıştırmaları (öneri 047), modeli `program_windows.py`de."""
    sys.path.insert(0, os.path.join(KOK, "sinav/deney"))
    import program_windows as m

    k = os.path.join(KOK, "target/windows/p.ent")
    open(k, "w").write(m.KAYNAK)
    subprocess.run([ENTOBI, "derle", "p.ent", "--hedef", "windows", "-o", "p"], cwd=os.path.dirname(k), check=True, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"}, stdout=subprocess.DEVNULL)
    kosular, model = m.uret(n, tohum)
    dosyalar = {"p.ent": m.KAYNAK.encode(), "p.exe": open(k[:-4] + ".exe", "rb").read(), "entobi.exe": open(EXE, "rb").read(), "kukla.exe": yardimci("windows_program_sina"), "kosular.txt": kosular.encode()}
    satir, bas = f"kukla.exe sür {m.KOK}", time.time()
    kod, cikti = windowsta([satir], dosyalar, exe=None).get(satir, (1, "sonuç yok"))
    fark = m.karsilastir(cikti, model)
    print("\n".join(fark[: int(os.environ.get("GOSTER", "6"))]))
    baslayan = sum(b.startswith(("tamam", "başarısız", "süre", "çok")) for _, bb, *_ in model.values() for b in bb)
    print(f"{len(model) * m.BIR_KOSUDA} çalıştırma ({baslayan} programı başlatan), iki yolda; fark {len(fark)}, {time.time() - bas:.0f} sn")
    return kod or bool(fark)


def main():
    if sys.argv[1:2] == ["--program"]:
        sys.exit(program(int(sys.argv[2]), sys.argv[3]))
    if sys.argv[1:2] == ["--konsol"]:
        sys.exit(konsol(int(sys.argv[2]) if len(sys.argv) > 2 else 1))
    if sys.argv[1:2] == ["--dosya"]:
        sys.exit(dosya(int(sys.argv[2]), int(sys.argv[3])))
    if sys.argv[1:2] == ["--burada"]:
        sys.exit(burada(sys.argv[2] if len(sys.argv) > 2 else ""))
    desen = sys.argv[1] if len(sys.argv) > 1 else ""
    if desen == "--derle":
        bulanik = len(sys.argv) > 2 and sys.argv[2].endswith(".py")
        sys.exit(derlenmis("", sys.argv[2:]) if bulanik else derlenmis(sys.argv[2] if len(sys.argv) > 2 else ""))
    if desen == "--ağ":
        ag = os.path.join(KOK, "sinav/deney/windows/ag.ent")
        subprocess.run([ENTOBI, "derle", ag, "--hedef", "windows", "-o", f"{KOK}/target/windows/ag"], check=True, capture_output=True)
        dosyalar = {"ag.ent": ag, "ag.exe": f"{KOK}/target/windows/ag.exe", "entobi.exe": EXE}
        for ad in ("damla", "guven", "ilk"):
            kaynak = os.path.join(KOK, f"sinav/deney/windows/{ad}.ent")
            subprocess.run([ENTOBI, "derle", kaynak, "--hedef", "windows", "-o", f"{KOK}/target/windows/{ad}"], check=True, capture_output=True)
            dosyalar |= {f"{ad}.ent": kaynak, f"{ad}.exe": f"{KOK}/target/windows/{ad}.exe"}
        kapi, dosyalar["kok.der"] = taninmayan(f"{KOK}/target/windows")
        dosyalar["adres.txt"] = f"https://127.0.0.1:{kapi}/\n".encode()
        # Windows bir kökü ilk istendiğinde indirip saklar: aradaki silme olmasa ikinci program kökü hazır bulur, kendi isteme kodu koşmaz.
        dosyalar["kok_sil.cmd"] = b"@reg delete HKLM\\SOFTWARE\\Microsoft\\SystemCertificates\\AuthRoot\\Certificates /f\r\n"
        dosyalar["ilk.cmd"] = b"@for /l %%i in (1,1,25) do @ilk.exe\r\n"
        satirlar = ["ag.exe", "cmd /c kok_sil.cmd", "entobi.exe ag.ent", "kopru.exe --damla 1500 entobi.exe damla.ent", "kopru.exe --damla 1500 damla.exe", "cmd /c ilk.cmd"]
        guven = [f"kopru.exe --istemci {kapi} {kok} adres.txt {p}" for kok in ("-", "kok.der") for p in ("guven.exe", "entobi.exe guven.ent")]
        satirlar += guven
        w = windowsta(satirlar, {k: v if isinstance(v, bytes) else open(v, "rb").read() for k, v in dosyalar.items()} | {"kopru.exe": yardimci("windows_kopru")}, ag=True, exe=None)
        [print(f"=== {k}: çıkış {c}\n{m}") for k, (c, m) in w.items()]
        s = [w.get(k) for k in satirlar]
        iyi = s[0] and s[0] == s[2] and s[1] and s[1][0] == 0 and s[3] == s[4] == (0, '["1500 bayt, sırası bozuk 0, süresi dolan okuma oldu mu doğru": 8]\n')
        ilk = (s[5] or (1, ""))[1].split("\n")
        if ilk != ['["127.0.0.1:9: bağlanılamadı, bu kapıda dinleyen yok": 16]'] * 25 + [""]:
            sys.exit("✗ ilk bağlantısını aynı anda kuran görevlerden biri başka sonuç aldı")
        ret = [w.get(k) or (1, "") for k in guven]
        if not (ret[0] == ret[1] and ret[0][0] == 0 and "sertifikayı veren tanınmıyor" in ret[0][1] and ret[2] == ret[3] and ret[2][0] == 0 and ret[2][1].split() == ["200", "tamam"]):
            sys.exit("✗ kökü tanınmayan sunucu geri çevrilmedi ya da kök listeye konunca bağlanılamadı")
        sys.exit(0 if iyi else "✗ iki yol aynı değil ya da damla damla gelen veri eksik")
    programlar = sorted(f for f in (os.path.relpath(x, KOK) for x in glob.glob(os.path.join(KOK, "testler/*.ent"))) if desen in f)
    izlenen = subprocess.run(["git", "ls-files", "-coz", "--exclude-standard", "testler"], capture_output=True, text=True, check=True, cwd=KOK).stdout.split("\0")
    dosyalar = {f: open(os.path.join(KOK, f), "rb").read() for f in izlenen if f}
    if desen in "SUNUCU":
        dosyalar |= oturum()
    # Dosya oluşturup silen program kendi boş klasöründe koşar; Linux'ta kapalı kutuda.
    if desen in DOSYA:
        programlar.append("dosya.ent")
        dosyalar["bos/dosya.ent"] = open(os.path.join(KOK, DOSYA), "rb").read()
    bas = time.time()
    w = windowsta([*programlar, *(["SUNUCU"] if desen in "SUNUCU" else [])], dosyalar)
    fark = 0 if desen not in "SUNUCU" else oturum_kusuru(w.get("SUNUCU", (None, "")))
    for p in programlar:
        k = [ENTOBI, p]
        if p == "dosya.ent":
            k = ["bwrap", "--unshare-all", "--die-with-parent", "--ro-bind", "/", "/", "--tmpfs", "/tmp", "--ro-bind", os.path.join(KOK, DOSYA), "/tmp/bos/dosya.ent"]
            k += ["--chdir", "/tmp/bos", ENTOBI, p]
        r = subprocess.run(k, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, cwd=KOK, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
        l, b = (r.returncode, r.stdout.decode(errors="replace").replace(KOK, "<kök>")), w.get(p)
        if b:
            # Yol iki sistemde ayrı yazılır; programın geri kalan çıktısı aynı olmalı.
            b = (b[0], re.sub(r"W:\\is[\\\w./-]*", lambda m: m[0].replace("W:\\is", "<kök>").replace("\\", "/"), b[1]))
        if b != l:
            fark += 1
            if fark <= 15:
                print(f"=== {p}: çıkış {l[0]}, Windows'ta {b and b[0]}")
                ayri = [(x, y) for x, y in itertools.zip_longest(l[1].split("\n"), (b[1] if b else "").split("\n")) if x != y]
                for x, y in ayri[:4]:
                    print(f"  Linux:   {x!r}\n  Windows: {y!r}")
    print(f"{len(programlar)} program, {fark} fark, {time.time() - bas:.0f} sn")
    sys.exit(fark > 0)


if __name__ == "__main__":
    main()
