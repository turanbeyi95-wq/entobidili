#!/usr/bin/env python3
"""`toplam()` (öneri 026), `ortalama()`, `enBüyük()`, `enKüçük()` (öneri 027): toplam ve ortalamada sonuç gerçek değere en yakın ondalık. Model: Python'un sınırsız tam sayıları (birim 2^-1074).
Diziler birbirini götüren, iki komşunun tam ortasına düşen, taşan, alttan taşan ve sıradan sayılardan kurulur; aynı öğeler
başka sırayla da toplanır. `tam` dizilerde ara toplam taşar, sonuç sığarsa doğru olmalıdır.

    python3 sinav/deney/toplam_bulanik.py [dizi sayısı] [tohum]     ENTOBI
"""
import math, os, random, struct, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
EXE = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
ENB = 2**63 - 1
NAN = 0x7FF8 << 48


def bit(x):
    return NAN if x != x else struct.unpack("<Q", struct.pack("<d", x))[0]


def birim(x):
    p, q = x.as_integer_ratio()
    return p * (2**1074 // q)


def model(xs, k):
    """Öğeler k kez yinelenince toplam ve ortalama."""
    ozel = [x for x in xs if not math.isfinite(x)]
    if ozel:
        return sum(ozel), sum(ozel)
    n = sum(map(birim, xs)) * k
    return yuvarla(n, 1), yuvarla(n, k * len(xs)) if xs else 0.0


def yuvarla(n, d):
    # Yarıdan büyükse sonsuz: en büyük ondalık + son basamağının yarısı.
    if abs(n) >= d * (2**1024 - 2**970) << 1074:
        return math.inf if n > 0 else -math.inf
    return n / (d << 1074) if n else 0.0


def uc(xs, buyuk):
    """Sayılar içinde en büyük ya da en küçük: `SayıDeğil` yok sayılır, -0.0 < 0.0."""
    s = [x for x in xs if x == x]
    if not s:
        return math.nan
    return (max if buyuk else min)(s, key=lambda x: (x, math.copysign(1, x)))


def dizi(r):
    tur, n = r.randrange(9), r.choice([0, 1, 2, 3, 3, 4, 5, 8, 13, 30])
    ham = lambda a, b: math.ldexp(r.choice([-1, 1]) * (1 + r.random()), r.randrange(a, b))
    if tur == 0:
        x = [r.choice([0.1, 0.2, 0.3, 0.7, 1.1, -0.1, -0.3, 2.5]) for _ in range(n)]
    elif tur == 1:
        x = [ham(-1074, 1023) for _ in range(n)]
    elif tur == 2:
        # Birbirini götüren: öğeler, eksileri, bir de küçük kalan.
        x = [ham(-60, 60) for _ in range(n)]
        x += [-y for y in x] + [ham(-200, 0) for _ in range(r.randrange(3))]
    elif tur == 3:
        # Tam orta: M + yarım basamak, ± çok küçük.
        m = ham(-900, 900)
        y = math.ulp(m) / 2
        # Biriktiricinin 32 bitlik basamaklarının en alt biti.
        z = 2.0 ** (((math.frexp(y)[1] + 1074) // 32 - r.randrange(4)) * 32 - 1074)
        x = [m, r.choice([y, -y, y / 2, -y / 2])] + r.choice([[], [], [z], [-z]]) + r.choice([[], [y * 2.0**-r.randrange(1, 90)], [-y * 2.0**-r.randrange(1, 90)], [y / 2, y / 4, y / 4]])
        if r.random() < 0.6 and abs(m) < 1e250:
            # Hızlı aşamanın payını büyütür: kararı kesin aşama versin.
            g = m * 2.0 ** r.randrange(20, 60)
            x += [g, -g]
    elif tur == 4:
        x = [ham(1020, 1024) if r.random() < 0.7 else ham(900, 1020) for _ in range(n)]
        if r.random() < 0.3:
            x += [sys.float_info.max, r.choice([2.0**970, math.nextafter(2.0**970, 0), 2.0**969])]
    elif tur == 5:
        x = [math.ldexp(r.randrange(-9, 10), r.randrange(-1074, -1015)) for _ in range(n)]
    elif tur == 6:
        x = [float(r.randrange(-100, 1000)) for _ in range(n)]
    elif tur == 7:
        x = [ham(-5, 5) for _ in range(n)] + r.choice([[math.inf], [-math.inf], [math.inf, -math.inf], [math.nan], [-0.0], [0.0, -0.0]])
    else:
        x = [struct.unpack("d", r.randbytes(8))[0] for _ in range(n)]
    r.shuffle(x)
    return x


def tamlar(r):
    n = r.randrange(1, 12)
    x = [r.choice([ENB, -ENB, -ENB - 1, r.randrange(-ENB, ENB), r.randrange(-9, 10)]) for _ in range(n)]
    if not -(2**63) <= sum(x) <= ENB:
        x += [-y if y > -(2**63) else ENB for y in x]
    r.shuffle(x)
    return x


def program(r, adet):
    bek, veri = [], []
    for _ in range(adet):
        if r.random() < 0.2:
            ad = r.choice(["t", "t", "b", "g", "i", "u"])
            x = tamlar(r)
            if ad == "t" and r.random() < 0.5:
                # Toplam sığmaz, ortalama sığar.
                x = [r.choice([ENB, -ENB - 1, ENB - r.randrange(99), r.randrange(-ENB, ENB), 5]) for _ in range(r.randrange(1, 9))]
            elif ad == "b":
                x = [r.randrange(256) for _ in x]
            elif ad in "iu":
                e, y = (-(2**31), 2**31 - 1) if ad == "i" else (0, 2**32 - 1)
                x = [r.choice([e, y, y, r.randint(e, y)]) for _ in x]
            elif ad == "g":
                x = [r.choice([2**64 - 1, r.getrandbits(64), r.getrandbits(40)]) for _ in x]
            veri.append(f"{ad} " + " ".join(map(str, x)))
            y = sum(v >> 4 for v in x)
            t = str(sum(x)) if ad in "biu" or ad == "t" and -(2**59) < y < 2**59 - 8 else "-"
            bek.append(f"{t} {bit(sum(x) / len(x))} {max(x)} {min(x)}")
            continue
        x = dizi(r)
        # Tekrar: uzun diziler; pay n² ile büyür.
        k = r.choice([1] * 40 + [100, 100, 3000])
        veri.append(f"{k} " + " ".join(str(bit(y)) for y in x))
        t, o = model(x, k)
        bek.append(f"{bit(t)} {bit(t)}" + (f" {bit(o)} {bit(o)} {bit(uc(x, True))} {bit(uc(x, False))}" if x else ""))
    return "\n".join(veri) + "\n", "\n".join(bek) + "\n"


KOD = """her satır (dosyaOku("veri") yakala _ => "").satırlar() içinde
    sabit p = satır.böl(" ")
    eğer p[0] == "t" ise
        değişken t: dizi<tam> = []
        // Toplamın sığıp sığmadığı: yarımların toplamından.
        değişken yarım = 0
        her i 1..p.uzunluk() içinde t.ekle(p[i].tam() yakala _ => 0) son
        her y t içinde yarım += y >> 4 son
        sabit sığar = yarım > -576460752303423488 ve yarım < 576460752303423480
        yaz(eğer sığar ise "{t.toplam()}" yoksa "-" son, bit(t.ortalama()), t.enBüyük(), t.enKüçük())
    yoksa eğer p[0] == "b" ise
        değişken t: dizi<bayt> = []
        her i 1..p.uzunluk() içinde t.ekle((p[i].tam() yakala _ => 0).bayt()) son
        yaz(t.toplam(), bit(t.ortalama()), t.enBüyük(), t.enKüçük())
    yoksa eğer p[0] == "i" ise
        değişken t: dizi<tam32> = []
        her i 1..p.uzunluk() içinde t.ekle((p[i].tam() yakala _ => 0).tam32()) son
        yaz(t.toplam(), bit(t.ortalama()), t.enBüyük(), t.enKüçük())
    yoksa eğer p[0] == "u" ise
        değişken t: dizi<doğal32> = []
        her i 1..p.uzunluk() içinde t.ekle((p[i].tam() yakala _ => 0).doğal32()) son
        yaz(t.toplam(), bit(t.ortalama()), t.enBüyük(), t.enKüçük())
    yoksa eğer p[0] == "g" ise
        değişken t: dizi<doğal64> = []
        her i 1..p.uzunluk() içinde t.ekle(doğal(p[i])) son
        yaz("-", bit(t.ortalama()), t.enBüyük(), t.enKüçük())
    yoksa
        değişken x: dizi<ondalık> = []
        her k 0..(p[0].tam() yakala _ => 0) içinde
            her i 1..p.uzunluk() içinde
                eğer p[i] != "" ise x.ekle(doğal(p[i]).bitlerdenOndalık()) son
            son
        son
        sabit a = x.toplam()
        eğer x.boşMu() ise
            yaz(bit(a), bit(x.toplam()))
            devam
        son
        sabit o = x.ortalama()
        x.ters()
        yaz(bit(a), bit(x.toplam()), bit(o), bit(x.ortalama()), bit(x.enBüyük()), bit(x.enKüçük()))
    son
son

fonksiyon bit(x: ondalık) -> doğal64
    eğer x != x ise döndür 0x7ff8_0000_0000_0000 son
    döndür x.bitleri()
son

fonksiyon doğal(m: metin) -> doğal64
    değişken r: doğal64 = 0
    her b m.baytlar() içinde r = r * 10 + (b.tam() - 48).doğal64() son
    döndür r
son
"""


def dene(a):
    klasor, tohum, adet = a
    veri, bek = program(random.Random(tohum), adet)
    y = Path(klasor, str(tohum))
    y.mkdir()
    (y / "veri").write_text(veri)
    for ad, k in (("sanal makine", [EXE, "../a.ent"]), ("yerel", ["../a"]), ("yerel, uzun dizi yolu", ["../u"])):
        s = subprocess.run(k, cwd=y, capture_output=True, text=True, timeout=100)
        if s.stdout != bek:
            c, b, v = s.stdout.split("\n"), bek.split("\n"), veri.split("\n")
            i = next((i for i, (p, q) in enumerate(zip(c, b)) if p != q), len(c) - 1)
            return f"{tohum} {ad}: {v[i][:300]}\n  çıkan {c[i]}\n  beklenen {b[i]}\n{s.stderr[:300]}"


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 20000
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    parca = 500
    with tempfile.TemporaryDirectory() as t, ThreadPoolExecutor(int(os.environ.get("IS", "2"))) as h:
        Path(t, "a.ent").write_text(KOD, encoding="utf-8")
        d = subprocess.run([EXE, "derle", "a.ent", "-o", "a"], cwd=t, capture_output=True, text=True)
        u = subprocess.run([EXE, "derle", "a.ent", "-o", "u"], cwd=t, capture_output=True, text=True, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
        if d.returncode or u.returncode:
            sys.exit(d.stderr + u.stderr)
        kotu = [x for x in h.map(dene, ((t, tohum * 1000 + i, parca) for i in range(max(1, n // parca)))) if x]
    print("\n".join(kotu[:4]))
    print(f"{n} dizi, fark {len(kotu)}")
    return bool(kotu)


if __name__ == "__main__":
    sys.exit(main())
