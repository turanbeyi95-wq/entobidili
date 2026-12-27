#!/usr/bin/env python3
"""İndirilebilir paketi kurar ve yalnız paketin olduğu boş bir ortamda dener.

python3 surum/paketle.py [--deneme] [ikili]     ikili: surum/derle.sh çıktısı (varsayılan target/surum/entobi)
python3 surum/paketle.py --windows              surum/windows/derle.sh çıktısından .zip; gerçek Windows ortamında dener (sinav/deney/windows_sina.py)

Lisans dosyalarından biri eksikse paket kurulmaz; --deneme bunu yalnız iç deneme için geçer ve dosyanın adına yazar.
Aynı kaynak ve aynı ikili her zaman aynı paketi verir (dosya tarihi: son kayıt).
"""
import gzip, hashlib, io, re, subprocess, sys, tarfile, tempfile, time, zipfile
from pathlib import Path

import vsix

KOK = Path(__file__).resolve().parent.parent
# Bundan yeni Linux çekirdeği isteyen ikili dağıtılmaz (Pardus 19, Ubuntu 20.04, Debian 10: 4.19 ve sonrası).
EN_COK_CEKIRDEK = (4, 19)
LISANSLAR = {"LICENSE": "LICENSE", "LISANS": "LISANS", "NOTICE": "NOTICE", "BASKA-PARCALAR.md": "surum/BASKA-PARCALAR.md", "LGPL-2.1.txt": "surum/LGPL-2.1.txt"}


def dur(ileti):
    sys.exit(f"PAKET KURULMADI: {ileti}")


def cikti(*k, **ek):
    return subprocess.run(k, capture_output=True, text=True, check=True, **ek).stdout


def ikiliyi_denetle(ikili):
    if "INTERP" in cikti("readelf", "-lW", str(ikili)):
        dur(f"{ikili} kütüphane istiyor; surum/derle.sh ile derleyin")
    m = re.search(r"ABI: (\d+)\.(\d+)", cikti("readelf", "-n", str(ikili)))
    if not m or (int(m[1]), int(m[2])) > EN_COK_CEKIRDEK:
        dur(f"ikili Linux {m and m[0]} istiyor, eski bilgisayarlarda açılmaz; daha eski bir dağıtımda derleyin")
    v = ikili.read_bytes()
    for iz in (b"/home/", b"/root/", b"/Users/"):
        if iz in v:
            i = v.index(iz)
            dur(f"ikilide klasör yolu var: {v[i : i + 60]!r}")


def dosyalar():
    """(paketteki yol, kaynak dosya ya da baytlar) çiftleri; depoda izlenmeyen dosya girmez."""
    yield "OKU.md", KOK / "surum/OKU.md"
    yield "kur.sh", KOK / "surum/kur.sh"
    yield "Entobi-Kullanim-Kilavuzu.pdf", KOK / "belgeler/kilavuz/Entobi-Kullanim-Kilavuzu.pdf"
    yield "Entobi-Yapay-Zeka-Rehberi.md", KOK / "belgeler/YAPAY_ZEKA_REHBERI.md"
    yield "entobi-vscode.vsix", vsix.uret()[0]
    for f in cikti("git", "ls-files", "-z", "ornekler", "editor/vscode", cwd=KOK).split("\0"):
        if f and "/test/" not in f:
            yield f, KOK / f


def paketle(ikili, ad, hedef):
    tarih = int(cikti("git", "log", "-1", "--format=%ct", cwd=KOK))
    hepsi = [("entobi", ikili), *dosyalar()]
    hepsi += [(yol, KOK / f) for yol, f in LISANSLAR.items() if (KOK / f).exists()]
    ham = io.BytesIO()
    with tarfile.open(fileobj=ham, mode="w", format=tarfile.PAX_FORMAT) as t:
        for yol, kaynak in sorted(hepsi, key=lambda x: x[0]):
            v = kaynak if isinstance(kaynak, bytes) else kaynak.read_bytes()
            # `/home/ad/…`: belgelerdeki örnek yol.
            if re.search(rb"/home/(?!ad/)", v):
                dur(f"{yol} içinde ev klasörü yolu var")
            b = tarfile.TarInfo(f"{ad}/{yol}")
            b.size, b.mtime, b.mode = len(v), tarih, 0o755 if yol in ("entobi", "kur.sh") else 0o644
            t.addfile(b, io.BytesIO(v))
    hedef.write_bytes(gzip.compress(ham.getvalue(), 9, mtime=0))


def dene(paket, ad):
    """Paket, içinde yalnız busybox benzeri kabuk araçları olan kapalı kutuda açılıp kurulur; Entobi'nin kendisi araçsız kutuda koşar."""
    with tempfile.TemporaryDirectory(prefix="entobi-surum-", dir=KOK / "target") as d:
        with tarfile.open(paket) as t:
            t.extractall(d, filter="data")
        kok = Path(d) / ad
        ev = Path(d) / "ev"
        ev.mkdir()
        bos = ["bwrap", "--unshare-all", "--die-with-parent", "--bind", str(kok), "/p", "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--chdir", "/p", "--clearenv"]

        def kos(*k, giris="", kod=0):
            r = subprocess.run([*bos, *k], input=giris, capture_output=True, text=True, timeout=60)
            if r.returncode != kod:
                dur(f"boş ortamda {' '.join(k)}: çıkış {r.returncode}\n{r.stdout[-500:]}{r.stderr[-1500:]}")
            return r.stdout + r.stderr

        surum = kos("/p/entobi", "sürüm").strip()
        if "Merhaba" not in kos("/p/entobi", "ornekler/merhaba.ent"):
            dur("merhaba.ent beklenen çıktıyı vermedi")
        kos("/p/entobi", "derle", "ornekler/merhaba.ent", "-o", "/p/m")
        if kos("/p/m") != kos("/p/entobi", "ornekler/merhaba.ent"):
            dur("derlenen program sanal makineyle aynı çıktıyı vermiyor")
        kos("/p/entobi", "derle", "--çekirdek", "ornekler/cekirdek/merhaba.ent", "-o", "/p/k")
        kos("/p/entobi", "sına", "ornekler/sinama.ent")
        if "3" not in kos("/p/entobi", giris="1 + 2\n"):
            dur("etkileşimli kabuk yanıt vermedi")
        r = subprocess.run(["sh", str(kok / "kur.sh")], capture_output=True, text=True, env={"HOME": str(ev), "PATH": "/usr/bin:/bin", "SHELL": "/bin/bash"})
        if r.returncode or not (ev / ".local/bin/entobi").exists() or ".bashrc" not in r.stdout:
            dur(f"kur.sh: {r.stdout}{r.stderr}")
        return surum


def windows():
    """Metin dosyaları Windows'un satır sonuyla ve çift tıklanınca açılan adlarla girer."""
    ikili = KOK / "target/surum/entobi.exe"
    if not ikili.exists():
        dur(f"{ikili} yok; önce surum/windows/derle.sh")
    no = re.search(r'^version = "(.+)"', (KOK / "Cargo.toml").read_text(), re.M)[1]
    ad = f"entobi-{no}-windows-x86_64"
    hepsi = {y: k for y, k in dosyalar() if y not in ("OKU.md", "kur.sh") and not y.startswith("ornekler/cekirdek/")}
    hepsi |= {f"{x}.txt": KOK / x for x in ("LICENSE", "LISANS", "NOTICE")}
    hepsi |= {"entobi.exe": ikili, "OKU.txt": KOK / "surum/windows/OKU.md", **{x: KOK / "surum/windows" / x for x in ("kur.cmd", "kaldir.cmd")}}
    tarih = time.gmtime(int(cikti("git", "log", "-1", "--format=%ct", cwd=KOK)))[:6]
    icerik = {}
    for yol, kaynak in sorted(hepsi.items()):
        v = kaynak if isinstance(kaynak, bytes) else kaynak.read_bytes()
        if re.search(rb"/home/(?!ad/)", v):
            dur(f"{yol} içinde ev klasörü yolu var")
        if yol.endswith((".txt", ".cmd", ".md", ".ent")):
            v = v.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
        icerik[yol] = v
    paket = KOK / f"target/surum/{ad}.zip"
    with zipfile.ZipFile(paket, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for yol, v in icerik.items():
            z.writestr(zipfile.ZipInfo(f"{ad}/{yol}", tarih), v, zipfile.ZIP_DEFLATED)
    sys.path.insert(0, str(KOK / "sinav/deney"))
    import windows_sina

    komutlar = ["sürüm", "ornekler/merhaba.ent", "ornekler/siparis.ent", "ornekler/siparis_rapor.ent", "sına ornekler/sinama.ent", "derle ornekler/merhaba.ent -o m"]
    r = windows_sina.windowsta([*komutlar, "KUR"], icerik, exe=ikili)
    for k in komutlar:
        if k not in r or r[k][0] != 0:
            dur(f"Windows'ta entobi {k}: {r.get(k)}")
    if no not in r["sürüm"][1] or "Merhaba" not in r["ornekler/merhaba.ent"][1]:
        dur(f"Windows'ta beklenmeyen çıktı: {r}")
    if f"entobi {no}" not in r["KUR"][1]:
        dur(f"kur.cmd: {r['KUR']}")
    ozet = hashlib.sha256(paket.read_bytes()).hexdigest()
    paket.with_name(paket.name + ".sha256").write_text(f"{ozet}  {paket.name}\n")
    print(f"{paket.relative_to(KOK)}  {paket.stat().st_size / 1e6:.1f} MB\nsha256 {ozet}\nWindows ortamında denendi: {r['sürüm'][1].strip()}\n{r['KUR'][1].strip()}")


def main():
    arg = sys.argv[1:]
    if arg == ["--windows"]:
        return windows()
    deneme = "--deneme" in arg
    arg = [a for a in arg if a != "--deneme"]
    ikili = Path(arg[0] if arg else KOK / "target/surum/entobi")
    if not ikili.exists():
        dur(f"{ikili} yok; önce surum/derle.sh")
    eksik = [f for f in LISANSLAR.values() if not (KOK / f).exists()]
    if eksik and not deneme:
        dur(f"lisans dosyası yok: {', '.join(eksik)} (iç deneme: --deneme)")
    ikiliyi_denetle(ikili)
    no = re.search(r'^version = "(.+)"', (KOK / "Cargo.toml").read_text(), re.M)[1]
    ad = f"entobi-{no}{'-deneme' if deneme else ''}-linux-x86_64"
    paket = KOK / f"target/surum/{ad}.tar.gz"
    paketle(ikili, ad, paket)
    surum = dene(paket, ad)
    if no not in surum:
        dur(f"ikilinin sürümü {surum!r}, kaynağınki {no}")
    ozet = hashlib.sha256(paket.read_bytes()).hexdigest()
    paket.with_name(paket.name + ".sha256").write_text(f"{ozet}  {paket.name}\n")
    print(f"{paket.relative_to(KOK)}  {paket.stat().st_size / 1e6:.1f} MB\nsha256 {ozet}\nboş ortamda denendi: {surum}")


if __name__ == "__main__":
    main()
