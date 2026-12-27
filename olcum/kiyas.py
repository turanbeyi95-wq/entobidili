#!/usr/bin/env python3
"""İki derleyicinin (önce ↔ sonra) hız farkı gerçek mi, gürültü mü?

    python3 olcum/kiyas.py ESKİ YENİ [--yerel] [-n 15] [program.ent…]

ESKİ, YENİ: iki `entobi` ikilisi. Olağan: sanal makinede koşar; --yerel: ikisiyle `derle`nip çıkan programlar koşar.
Program verilmezse olcum/*.ent (--yerel: olcum/rust/*.ent). İki taraf her turda rastgele sırayla koşar: bilgisayarın ısınması,
yanda çalışan iş ikisine de düşer. Ölçülen: işlemci döngüsü ve bitirilen komut (çekirdek sayaçları, yalnız program kipi);
sayaç yoksa işlemci süresi. Bildirilen: ortancaların oranı (sonra / önce) ve %95 güven aralığı (yüzdelikli yeniden örnekleme).
Karar: aralık 1'i içeriyorsa ya da fark %3'ten küçükse "fark yok"; kodun bellekteki yeri bile bu kadar oynatır.
Kaynaklar: belgeler/arastirma/bilim/4-olcum-dogruluk.md
"""
import argparse
import ctypes
import math
import os
import random
import statistics as ist
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

BU = Path(__file__).resolve().parent
ESIK = 0.03
CAGRI = {"x86_64": 298, "aarch64": 241}.get(os.uname().machine)
libc = ctypes.CDLL(None, use_errno=True)


def sayac(tur, olay):
    """Çocuk `exec` edince saymaya başlayan, torunları da sayan çekirdek sayacı; açılamazsa None."""
    if CAGRI is None:
        return None
    # disabled | inherit | exclude_kernel | exclude_hv | enable_on_exec
    bayrak = 1 | 2 | 1 << 5 | 1 << 6 | 1 << 12
    b = ctypes.create_string_buffer(struct.pack("IIQQQQQ", tur, 128, olay, 0, 0, 0, bayrak).ljust(128, b"\0"), 128)
    fd = libc.syscall(CAGRI, b, 0, -1, -1, 0)
    return fd if fd >= 0 else None


def kos(komut):
    """(döngü ya da nanosaniye, komut sayısı ya da None, çıktı)"""
    fd = [sayac(0, 0), sayac(0, 1)]
    once = os.times()
    r = subprocess.run(komut, capture_output=True, stdin=subprocess.DEVNULL)
    sonra = os.times()
    deger = []
    for f in fd:
        if f is not None:
            deger.append(struct.unpack("Q", os.read(f, 8))[0])
            os.close(f)
        else:
            deger.append(None)
    if r.returncode:
        sys.exit(f"{komut}: çıkış {r.returncode}\n{r.stderr.decode()[:500]}")
    if not deger[0]:
        deger[0] = round((sonra.children_user - once.children_user) * 1e9)
    return deger[0], deger[1], r.stdout


def aralik(a, b, rng, tur=2000):
    """Ortancaların oranı b/a ve %95 aralığı."""
    o = sorted(ist.median(rng.choices(b, k=len(b))) / ist.median(rng.choices(a, k=len(a))) for _ in range(tur))
    return ist.median(b) / ist.median(a), o[int(tur * 0.025)], o[int(tur * 0.975) - 1]


def karar(oran, alt, ust):
    if alt <= 1 <= ust or abs(oran - 1) < ESIK:
        return "fark yok"
    return "HIZLANDI" if oran < 1 else "YAVAŞLADI"


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("eski")
    p.add_argument("yeni")
    p.add_argument("program", nargs="*")
    p.add_argument("-n", type=int, default=15)
    p.add_argument("--yerel", action="store_true")
    a = p.parse_args()
    if a.n < 5:
        sys.exit("-n en az 5: daha azından aralık çıkmaz")
    dosya = [Path(x).resolve() for x in a.program] or sorted((BU / "rust" if a.yerel else BU).glob("*.ent"))
    rng = random.Random(1)
    yuk = os.getloadavg()[0]
    if yuk > os.cpu_count() / 2:
        print(f"UYARI: bilgisayar meşgul (yük {yuk:.1f}); aralıklar genişler", file=sys.stderr)
    print(f"{'program':14}{'döngü oranı':>12}{'%95 aralık':>17}{'komut oranı':>13}  karar")
    oranlar = []
    with tempfile.TemporaryDirectory() as d:
        for f in dosya:
            komut = {}
            for ad, e in (("a", a.eski), ("b", a.yeni)):
                e = str(Path(e).resolve())
                if a.yerel:
                    subprocess.run([e, "derle", f, "-o", f"{d}/{ad}"], check=True, capture_output=True)
                    komut[ad] = [f"{d}/{ad}"]
                else:
                    komut[ad] = [e, str(f)]
            olcum, cikti = {"a": [], "b": []}, set()
            for tur in range(a.n + 1):
                for ad in rng.sample("ab", 2):
                    s = kos(komut[ad])
                    cikti.add(s[2])
                    if tur:  # ilk tur ısınma: dosya önbelleğe girer
                        olcum[ad].append(s)
            if len(cikti) > 1:
                sys.exit(f"{f.name}: iki tarafın çıktısı farklı; hız kıyaslanmaz")
            o, alt, ust = aralik([s[0] for s in olcum["a"]], [s[0] for s in olcum["b"]], rng)
            oranlar.append(o)
            k = f"{ist.median(s[1] for s in olcum['b']) / ist.median(s[1] for s in olcum['a']):.3f}" if olcum["a"][0][1] else "—"
            print(f"{f.stem:14}{o:12.3f}{f'{alt:.3f}–{ust:.3f}':>17}{k:>13}  {karar(o, alt, ust)}", flush=True)
    print(f"{'geometrik ort.':14}{math.exp(ist.fmean(map(math.log, oranlar))):12.3f}")


if __name__ == "__main__":
    main()
