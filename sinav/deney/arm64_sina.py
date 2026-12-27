#!/usr/bin/env python3
"""`entobi derle --hedef arm64`: depodaki her program öykünücüde (qemu-user), çıktı = bu bilgisayarın işlemcisine derlenmişi.

python3 sinav/deney/arm64_sina.py [--eski] [ad parçası]        IS=8

--eski: hedef arm64 değil, en eski x86-64 (SSE2'den ötesi yok, 2003); derlenen program her 64 bit bilgisayarda çalışmalı.

Programlar kapalı kutuda koşar (bwrap): yazılabilen tek yer kendi boş klasörü, ağ yalnız kutunun içi. Çıkış kodu, çıktı ve hata
iletisi bayt bayt karşılaştırılır; saat ya da rastgele sayı yazan program iki x86 koşusu da farklıysa atlanır ve sayılır.
"""
import glob, os, re, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parent.parent.parent
E = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
SURE = 20
ESKI = "--eski" in sys.argv
HEDEF, OYKUNUCU = ([], ["qemu-x86_64", "-cpu", "qemu64,-sse3,-ssse3,-cx16"]) if ESKI else (["--hedef", "arm64"], ["qemu-aarch64"])
# Kendi bellek kullanımını yazan program: öykünücü her görev için kendi belleğini de ayırır. (`-strace`: program 1000 görevde 5 mmap yapıyor.)
OLCEN = {"testler_yerel_gorev_bellek"}
ORTAM = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}


def kutuda(ikili, ek, girdi):
    with tempfile.TemporaryDirectory(dir=KOK / "target") as d:
        kutu = ["bwrap", "--unshare-all", "--die-with-parent", "--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp"]
        kutu += ["--bind", d, "/tmp/is", "--ro-bind", str(ikili), "/tmp/p", "--chdir", "/tmp/is"]
        for v in filter(os.path.isdir, ("testler", "ornekler", "olcum")):
            kutu += ["--ro-bind", str(KOK / v), f"/tmp/is/{v}"]
        try:
            r = subprocess.run([*kutu, *ek, "/tmp/p"], input=girdi, capture_output=True, timeout=SURE)
        except subprocess.TimeoutExpired:
            return ("süre", b"", b"")
        # Yakalanmayan sinyalde öykünücü kendi satırını da yazar.
        return (r.returncode, r.stdout, re.sub(rb"qemu: uncaught target signal .*\n", b"", r.stderr))


def biri(kaynak, d):
    ad = str(kaynak.relative_to(KOK)).replace("/", "_")[:-4]
    x, a = Path(d, ad + ".x86"), Path(d, ad + ".arm")
    c = [subprocess.run([E, "derle", str(kaynak), "-o", str(o), *h], cwd=KOK, env=ORTAM, capture_output=True) for o, h in ((x, []), (a, HEDEF))]
    if c[0].returncode != c[1].returncode:
        return ad, "fark", f"derleme: {c[1].stderr.decode()[-300:]}"
    if c[0].returncode:
        return ad, "derlenmiyor", ""
    girdiler = [p.read_bytes() for p in sorted(kaynak.parent.glob("vakalar/*.girdi"))] or [b"5\nali\n7\n"]
    son = "aynı"
    if ad in OLCEN:
        return ad, "değişken", ""
    for g in girdiler:
        bx, ba = kutuda(x, [], g), kutuda(a, OYKUNUCU, g)
        if bx[0] == ba[0] == "süre":
            son = "bitmeyen"
        elif bx != ba:
            if kutuda(x, [], g) != bx:
                son = "değişken"
                continue
            return ad, "fark", f"x86: {bx[0]} {bx[1][-150:].decode(errors='replace')!r} {bx[2][-150:].decode(errors='replace')!r}\n  öykünücü: {ba[0]} {ba[1][-150:].decode(errors='replace')!r} {ba[2][-150:].decode(errors='replace')!r}"
    x.unlink(), a.unlink()
    return ad, son, ""


def main():
    for k in (OYKUNUCU[0], "bwrap"):
        if not shutil.which(k):
            sys.exit(f"{k} yok")
    desenler = ("testler/**/*.ent", "ornekler/*.ent", "olcum/*.ent", "sinav/gorevler/*/cozum.ent")
    parca = next((a for a in sys.argv[1:] if a != "--eski"), "")
    hepsi = [Path(f) for p in desenler for f in sorted(glob.glob(str(KOK / p), recursive=True)) if parca in f]
    with tempfile.TemporaryDirectory(dir=KOK / "target") as d, ThreadPoolExecutor(int(os.environ.get("IS", "8"))) as h:
        sonuc = list(h.map(lambda f: biri(f, d), hepsi))
    say = {k: sum(1 for s in sonuc if s[1] == k) for k in ("aynı", "fark", "değişken", "bitmeyen", "derlenmiyor")}
    for ad, k, ileti in sonuc:
        if k == "fark":
            print(f"FARK {ad}\n  {ileti}")
    print(", ".join(f"{v} {k}" for k, v in say.items()), "| değişken, bitmeyen:", *[s[0] for s in sonuc if s[1] in ("değişken", "bitmeyen")])
    sys.exit(bool(say["fark"]) or not say["aynı"])


if __name__ == "__main__":
    main()
