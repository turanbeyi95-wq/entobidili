#!/usr/bin/env python3
"""Windows sürümü: her test programı gerçek Windows'ta koşulur; çıktısı ve çıkış kodu Linux'takiyle aynı olmalı.

python3 sinav/deney/windows_sina.py --ağ             dışarıya bağlanma (ad sunucusu, kök sertifika, HTTPS); çıktısı gözle okunur
python3 sinav/deney/windows_sina.py [ad parçası]     EXE=target/surum/entobi.exe, ISO=<Windows 10/11 kurulum diski>, SURE=900

Windows kurulmaz: kurulum diskinin kendi küçük ortamı (Windows PE) QEMU'da açılır, programlar orada koşar, makine kapanır; hiçbir şey kalıcı olmaz.
Koşulacak dosyalar ikinci bir (FAT) diskle gider, sonuç aynı diskten okunur.
"""
import glob, itertools, json, os, re, socket, subprocess, sys, tempfile, time, urllib.parse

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


def windowsta(satirlar, dosyalar, sure=SURE, ag=False, exe=EXE):
    """`entobi.exe <satır>` sonuçları: {satır: (çıkış kodu, çıktı)}. `KUR` satırı kur.cmd dosyasını koşar. `dosyalar`: {diskteki yol: baytlar}."""
    os.makedirs(os.path.join(KOK, "target/windows"), exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="sina-", dir=os.path.join(KOK, "target/windows")) as d:
        for yol, v in {**dosyalar, "liste.txt": "\r\n".join(satirlar).encode() + b"\r\n", "entobi.exe": open(exe, "rb").read()}.items():
            h = os.path.join(d, "is", yol)
            os.makedirs(os.path.dirname(h), exist_ok=True)
            open(h, "wb").write(v)
        open(os.path.join(d, "Autounattend.xml"), "w").write(YANIT)
        open(os.path.join(d, "kos.cmd"), "w", newline="").write(KOS.replace("AG_KOMUTU", "wpeutil InitializeNetwork" if ag else "").replace("\n", "\r\n"))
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
        k += ["-device", "usb-storage,drive=u,removable=on", "-monitor", f"unix:{d}/m,server,nowait", "-nic", "user,model=e1000e" if ag else "none"]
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


def main():
    desen = sys.argv[1] if len(sys.argv) > 1 else ""
    if desen == "--ağ":
        ag = "sinav/deney/windows/ag.ent"
        print(windowsta([ag], {ag: open(os.path.join(KOK, ag), "rb").read()}, ag=True)[ag][1])
        return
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
