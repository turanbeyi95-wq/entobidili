#!/usr/bin/env python3
"""src/matematik/cizelge.rs üretici: matematik kütüphanesinin sabitleri ve çizelgeleri (yalnız Python tam sayılarıyla).

python3 sinav/deney/matematik_cizelge.py            # dosyayı yazar
python3 sinav/deney/matematik_cizelge.py --denetle  # depodaki dosya aynı mı
"""
import struct
import sys
from fractions import Fraction
from pathlib import Path

HEDEF = Path(__file__).resolve().parents[2] / "src/matematik/cizelge.rs"
B = 1700
BIR = 1 << B


def atan_ters(n):
    t = s = BIR // n
    k = 1
    while t:
        t //= n * n
        k += 2
        s += -(t // k) if k % 4 == 3 else t // k
    return s


PI = 4 * (4 * atan_ters(5) - atan_ters(239))


def ln(o):
    """ln(o), o ~ 1 kesir: 2 atanh((o-1)/(o+1))."""
    z = (o - 1) / (o + 1)
    z = (z.numerator << B) // z.denominator
    z2 = z * z >> B
    s, t, k = 0, z, 1
    while t not in (0, -1):
        s += t // k
        t = t * z2 >> B
        k += 2
    return 2 * s


LN2 = ln(Fraction(2))


LN10 = 3 * LN2 + ln(Fraction(5, 4))


def us(x):
    x >>= 8
    s = t = BIR
    k = 1
    while t:
        t = (t * x >> B) // k
        s += t
        k += 1
    for _ in range(8):
        s = s * s >> B
    return s


def sinus(x):
    x2 = x * x >> B
    s, t, k = 0, x, 1
    while t:
        s += t
        t = -((t * x2 >> B) // ((k + 1) * (k + 2)))
        k += 2
        if t == -1:
            break
    return s


def bit(f):
    return struct.unpack("<Q", struct.pack("<d", f))[0]


def cift(x):
    """Sabit noktalı değer → en yakın ondalık ve kalanın en yakını."""
    f = Fraction(x, BIR)
    h = float(f)
    return h, float(f - Fraction(h))


def parca(x, *boylar):
    """İlk parçalar verilen sayıda bit taşır (küçük tamla çarpımı kesindir), sonuncusu kalan."""
    f, out = Fraction(x, BIR), []
    for n in boylar:
        e = abs(f)
        k = 0
        while e >= 2:
            e, k = e / 2, k + 1
        while e < 1:
            e, k = e * 2, k - 1
        u = Fraction(2) ** (k - n + 1)
        p = round(f / u) * u
        assert Fraction(float(p)) == p
        out.append(float(p))
        f -= p
    return out + [float(f)]


def dizi(ad, aciklama, ws, onalti=True):
    s = f"/// {aciklama}\npub static {ad}: [u64; {len(ws)}] = [\n"
    for i in range(0, len(ws), 6):
        s += "    " + " ".join(f"0x{w:x}," for w in ws[i : i + 6]) + "\n"
    return s + "];\n"


def sabit(ad, fs):
    return "".join(f"pub const {ad}{i + 1 if len(fs) > 1 else ''}: f64 = f64::from_bits(0x{bit(f):x});\n" for i, f in enumerate(fs))


def ustler(x, n):
    """Sabit noktalı x (< 2^32): 32 bitlik n basamak, sonuncusu tam kısım."""
    x >>= B - 32 * (n - 1)
    return [(x >> 32 * i) & 0xFFFFFFFF for i in range(n)]


def uret():
    s = "// Bu dosyayı `sinav/deney/matematik_cizelge.py` üretir; elle değiştirilmez.\n#![cfg_attr(rustfmt, rustfmt_skip)]\n\n"
    adim = PI // 128
    s += "// π/128: ilk üçü 30 bit (2^23'ten küçük tamla çarpımı kesin); yüksek ve düşük yarı; tersi.\n"
    s += sabit("ADIM", parca(adim, 30, 30, 30)) + sabit("ADIM_H", [cift(adim)[0]]) + sabit("ADIM_L", [cift(adim)[1]])
    s += sabit("ADIM_TERS", [cift(BIR * BIR // adim)[0]])
    s += "// ln 2: ilk parça 42 bit.\n" + sabit("LN2_H", parca(LN2, 42)[:1]) + sabit("LN2_L", parca(LN2, 42)[1:]) + sabit("LN2_TERS", [cift(BIR * BIR // LN2)[0]])
    s += "// 1/ln 2'nin kalanı; 1/ln 10.\n" + sabit("LN2_TERS_L", [cift(BIR * BIR // LN2)[1]]) + sabit("LN10_TERS", [cift(BIR * BIR // LN10)[0]]) + sabit("LN10_TERS_L", [cift(BIR * BIR // LN10)[1]])
    s += "// ln 2 / 64: ilk ikisi 36 bit.\n" + sabit("LN2_64_", parca(LN2 // 64, 36, 36)) + sabit("LN2_64_TERS", [cift(BIR * BIR // (LN2 // 64))[0]])
    s += "\n"
    ws = []
    for j in range(65):
        ws += [bit(f) for f in cift(sinus(adim * j) if j else 0)]
    s += dizi("SINUS", "sin(jπ/128), j = 0..=64: yüksek, düşük.", ws)
    ws = []
    for j in range(64):
        ws += [bit(f) for f in cift(us(LN2 * j // 64))]
    s += dizi("USSEL", "2^(j/64), j = 0..64: yüksek, düşük.", ws)
    ws = []
    for i in range(90, 182):
        c = 128 / i
        ws += [bit(c)] + [bit(f) for f in cift(-ln(Fraction(c)) if i != 128 else 0)]
    s += dizi("LOGARITMA", "i = 90..=181: c = 128/i (yuvarlanmış), -ln c: yüksek, düşük.", ws)
    iki_pi = 2 * BIR * BIR // PI
    s += dizi("IKI_PI", "2/π, 32 bitlik basamaklar (en yükseği önce); başında dört sıfır.", [0] * 4 + [(iki_pi >> (B - 32 * i)) & 0xFFFFFFFF for i in range(0, 45)])
    s += dizi("YARIM_PI", "π/2, 288 kesir biti: 32 bitlik on basamak (en düşüğü önce).", ustler(PI // 2, 10))
    s += dizi("LN2", "ln 2, aynı düzen.", ustler(LN2, 10))
    s += dizi("LN10", "ln 10, aynı düzen.", ustler(LN10, 10))
    return s


if __name__ == "__main__":
    metin = uret()
    if "--denetle" in sys.argv:
        ayni = HEDEF.read_text() == metin
        print("çizelge aynı" if ayni else "çizelge FARKLI")
        sys.exit(not ayni)
    HEDEF.write_text(metin)
    print(f"{HEDEF}: {len(metin)} bayt")
