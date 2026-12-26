#!/usr/bin/env python3
"""Çekirdek hedefi (öneri 016): işletim sistemi istemeyen her test programı QEMU'da kendi başına açılır; seri kapıdan
çıkan yazı ve çıkış kodu, aynı programın Linux'taki yerel derlemesiyle aynı olmalı. Sızıntı denetimi iki yanda da açıktır.

python3 sinav/deney/cekirdek_sina.py [ad parçası]     IS=4 (aynı anda), MB=64 (makinenin belleği)
python3 sinav/deney/cekirdek_sina.py --ekran 0|N      0: ekran görüntüsünü ölçüt olarak saklar, N: onunla karşılaştırır (bilincli_hata.py)
"""
import glob, os, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor

KOK = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
ENTOBI = os.path.abspath(os.environ.get("ENTOBI", os.path.join(KOK, "target", "release", "entobi")))
ORTAM = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}
MB = os.environ.get("MB", "64")


def qemu(dosya, sure=60, ek=()):
    """(çıkış kodu, seri kapının yazdığı)"""
    k = ["qemu-system-x86_64", "-machine", "accel=kvm:tcg", "-cpu", "max", "-m", MB, "-display", "none", "-no-reboot", "-serial", "stdio"]
    k += ["-monitor", "none", "-device", "isa-debug-exit,iobase=0xf4,iosize=4", "-kernel", dosya, *ek]
    r = subprocess.run(k, stdin=subprocess.DEVNULL, capture_output=True, timeout=sure)
    if r.returncode & 1 == 0 or r.stderr:
        return f"makine durmadı ya da kapandı ({r.returncode}) {r.stderr.decode(errors='replace')[:200]}", r.stdout
    return r.returncode >> 1, r.stdout


def derle(kaynak, cikti, *ek):
    return subprocess.run([ENTOBI, "derle", *ek, kaynak, "-o", cikti], cwd=KOK, env=ORTAM, capture_output=True, text=True)


def beklenen(kaynak):
    """`testler/cekirdek/`: çıkış kodu ve seri kapının baş satırları kaynakta yazılıdır."""
    kod, satir = 0, []
    for x in open(os.path.join(KOK, kaynak), encoding="utf-8"):
        if x.startswith("//! çıkış: "):
            kod = int(x[11:])
        elif x.startswith("//> "):
            satir.append(x[4:])
    with tempfile.TemporaryDirectory(prefix="entobi-cekirdek-") as d:
        b = os.path.join(d, "cekirdek")
        r = derle(kaynak, b, "--çekirdek")
        if r.returncode:
            return "FARK", r.stderr[:1500]
        c, yazi = qemu(b)
        yazi = yazi.decode(errors="replace")
        if c != kod or not yazi.startswith("".join(satir)):
            return "FARK", f"beklenen {kod}: {''.join(satir)}\nçekirdek {c}: {yazi[:900]}"
    return "beklenen", ""


def dene(kaynak):
    if kaynak.startswith("testler/cekirdek/"):
        return beklenen(kaynak)
    with tempfile.TemporaryDirectory(prefix="entobi-cekirdek-") as d:
        a, b = os.path.join(d, "linux"), os.path.join(d, "cekirdek")
        if derle(kaynak, a).returncode:
            return "derlenmez", ""
        r = derle(kaynak, b, "--çekirdek")
        if r.returncode:
            return ("işletim sistemi ister", "") if "Y002" in r.stderr else ("FARK", r.stderr[:1500])
        try:
            n = subprocess.run([a], cwd=d, stdin=subprocess.DEVNULL, capture_output=True, timeout=60)
            kod, yazi = qemu(b)
        except subprocess.TimeoutExpired as e:
            return "FARK", f"süre doldu: {e.cmd[0]}"
        # Çekirdekte yığın gerçek bellektir: sınır daha erken gelir.
        if n.returncode == kod == 101 and all("panik: yığın taşması: ".encode() in x for x in (n.stderr, yazi)):
            return "aynı (yığın sınırı)", ""
        # Çıkış kodu işlemde bir bayttır, QEMU'nunkinden bir bit eksilir.
        if (n.returncode & 127, n.stdout + n.stderr) != (kod, yazi):
            return "FARK", f"linux {n.returncode}: {(n.stdout + n.stderr)[-700:].decode(errors='replace')}\nçekirdek {kod}: {yazi[-700:].decode(errors='replace')}"
        return ("aynı (panik)" if n.returncode == 101 else "aynı (hata)" if n.returncode else "aynı"), ""


def ekran(ad, olcut):
    """`testler/cekirdek/<ad>.ent`in ekranı saklanan ölçütle aynı mı? İmlecin hücresi yanıp söndüğü için sayılmaz."""
    sakla = os.path.join(KOK, "target", f"ekran_{ad}.ppm")
    with tempfile.TemporaryDirectory(prefix="entobi-cekirdek-") as d:
        b, seri, resim = (os.path.join(d, x) for x in ("cekirdek", "seri", "ekran.ppm"))
        r = derle(f"testler/cekirdek/{ad}.ent", b, "--çekirdek")
        if r.returncode:
            sys.exit(r.stderr)
        k = ["qemu-system-x86_64", "-machine", "accel=kvm:tcg", "-cpu", "max", "-m", MB, "-display", "none", "-no-reboot"]
        k += ["-serial", f"file:{seri}", "-monitor", "stdio", "-kernel", b]
        q = subprocess.Popen(k, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True)
        son = time.time() + 20
        while not (os.path.exists(seri) and open(seri, "rb").read().endswith(b"bitti")) and time.time() < son:
            time.sleep(0.05)
        time.sleep(0.3)
        q.communicate(f"screendump {resim}\nquit\n", timeout=20)
        p = bytearray(open(resim, "rb").read())
    if p[:11] != b"P6\n720 400\n":
        sys.exit("ekran metin kipinde değil")
    bas = len(p) - 720 * 400 * 3
    for y in range(24 * 16, 400):
        p[bas + 3 * (720 * y + 45) : bas + 3 * (720 * y + 54)] = bytes(27)
    if olcut:
        open(sakla, "wb").write(p)
    elif p != open(sakla, "rb").read():
        sys.exit(f"ekran değişti: {ad}")


def main():
    if sys.argv[1:2] == ["--ekran"]:
        return [ekran(ad, sys.argv[2] == "0") for ad in ("ekran", "duz")]
    desen = sys.argv[1] if len(sys.argv) > 1 else ""
    hepsi = [f for k in ("testler", "testler/cekirdek", "testler/yerel", "testler/deger", "ornekler") for f in glob.glob(f"{KOK}/{k}/*.ent")]
    hepsi = sorted(os.path.relpath(f, KOK) for f in hepsi if desen in f)
    say, fark = {}, 0
    with ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        for f, (s, ne) in zip(hepsi, h.map(dene, hepsi)):
            say[s] = say.get(s, 0) + 1
            if s == "FARK":
                fark += 1
                print(f"== {f}\n{ne}\n")
    print(f"{len(hepsi)} program: {say}")
    sys.exit(fark > 0)


if __name__ == "__main__":
    main()
