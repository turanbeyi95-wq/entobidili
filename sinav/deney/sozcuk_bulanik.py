#!/usr/bin/env python3
"""Entobi ile yazılmış sözcükleyici (ornekler/derleyici/sozcuk.ent) = derleyicininki (src/sozcuk.rs): simgeler, yerleri, girintileri ve
tanıların her harfi. Depodaki programlar, bozulmuş parçaları ve simge çorbası; sanal makine ve yerel.

    python3 sinav/deney/sozcuk_bulanik.py [kaynak sayısı] [tohum]     ENTOBI, DOK (Rust dökücüsü; yoksa derlenir)
    python3 sinav/deney/sozcuk_bulanik.py --denetle                   harf tabloları güncel mi
    python3 sinav/deney/sozcuk_bulanik.py --hız                       derlenmiş Entobi / Rust: sırayla koşan 15 çiftin ortancası
"""
import collections, os, random, re, statistics, subprocess, sys, tempfile
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
EXE = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
KLASOR = KOK / "ornekler/derleyici"
PARCALAR = (
    ["//", "// 2", " // 2", "//= 3", "/*", "*/", "/", "\n", "\r\n", "\t", " ", ".", "..", "..=", ".x", "\\", "\\u{", "\\u{e7}", "\\u{110000}", "\\u{d800}", "\\u{", "\\x", "\\ğ", "{", "}", "{{", "}}", '"', '""', '"{', '}"', '"{"']
    + ["'", "'a'", "'\\n'", "'\\u{41}'", "'\\u{zz}'", "'ab'", "''", "'\"'", "'ğ'", "'\\'", "(", ")", "[", "]", ",", ";", ":", "?", "??", "|", "||", "|=", "&", "&&", "&=", "^", "^=", "~", "<<", "<<=", "<", ">", ">=", "<=", "=", "==", "=>", "->", "-", "+", "+=", "-=", "*", "*=", "/=", "%", "%=", "!", "!=", "#", "$", "@", "`"]
    + ["0x", "0xff", "0xFFFFFFFFFFFFFFFF", "0x7fffffffffffffff", "0x1ffffffffffffffff", "0xgg", "0b", "0b102", "0b" + "1" * 64, "0b" + "1" * 65, "0B11", "9223372036854775807", "9223372036854775808", "09223372036854775808", "18446744073709551615", "18446744073709551616", "1_000", "1__", "1.5", "1.", "1.5e3", "1e", "1e+", "1E-5", "1e999", "1e-999", "2.5e-324", "0.1", "12abc", "3ğ", "1.5x", "7_"]
    + ["“", "”", "„", "‘", "’", "–", "—", "≤", "≥", "≠", "×", "÷", "…", "\u00a0", "\ufeff", "\u202e", "\u2066", "\u2069", "\u202f", "👍🏽", "а", "е", "ѕ", "О", "Τ", "ο", "ж", "λ", "ß", "é", "e\u0301", "ç", "Ⅷ", "²", "½", "٣", "नि", "漢", "𝒳", "\u0345", "\u000b", "\u0085", "\0"]
    + "değişken sabit eğer ise yoksa son döngü iken her içinde dur devam fonksiyon döndür yapı çeşit arayüz uygula eşle dene yakala fırlat fırlatır sarar doğru yanlış yok ve veya değil kullan öz".split()
    + ["x", "y", "a", "b", "n", "sonuç", "tam", "metin", "_", "_a1", "yaz(", "yaz(a // 2, b // 2)", "değişken q = a // b", "değişken a = 1\n", "a //= 2", "d[i] //= 2", "öz.x //= y", "döndür (n - 1) // 2", "eğer n // 2 == 0 ise", '"{a // 2}"', "yaz(\n  a // 2\n)", "// yarısı", "1440 // 24 * 60"]
)
KISA = ["x", "a", "b", "1", "2", "(", ")", ",", "//", "//", "/", "-", "+", "*", "ve", "==", " ", " ", "\n", "değişken", "=", "=", "[", "]", ".", "döndür", "eğer", "ise", "2.5", '"', "{", "}", "öz", ";", "//=", ":"]


def dokucu():
    if "DOK" in os.environ:
        return os.path.abspath(os.environ["DOK"])
    subprocess.run(["cargo", "build", "--release", "-q", "-j", "2", "--example", "simge_dok"], cwd=KOK, check=True)
    return str(Path(os.environ.get("CARGO_TARGET_DIR", KOK / "target")) / "release/examples/simge_dok")


def bozuk(r, hepsi):
    t = r.random()
    if t < 0.25:
        return "".join(r.choice(PARCALAR) + r.choice(["", " "]) for _ in range(r.randint(1, 25)))
    if t < 0.45:
        # `//` adaylarına yakın: tanımlı adlar, kısa ifadeler.
        return "değişken a = 1\ndeğişken b = 2\n" + "".join(r.choice(KISA) + r.choice(["", " "]) for _ in range(r.randint(3, 20)))
    m = r.choice(hepsi)
    i = r.randrange(len(m) + 1)
    m = m[i : i + r.randint(1, 400)]
    for _ in range(r.randint(1, 6)):
        i = r.randrange(len(m) + 1)
        s = r.random()
        if s < 0.5:
            m = m[:i] + r.choice(PARCALAR) + m[i:]
        elif s < 0.8:
            m = m[:i] + m[i + r.randint(1, 3) :]
        else:
            j = r.randrange(len(m) + 1)
            m = m[:i] + m[j : j + r.randint(1, 20)] + m[i:]
    return m


def programlar():
    return [p.read_text(encoding="utf-8", errors="ignore") for k in ("testler", "ornekler", "standart", "olcum") for p in sorted((KOK / k).rglob("*.ent"))]


def hiz(dok):
    with tempfile.TemporaryDirectory() as t:
        subprocess.run([EXE, "derle", str(KLASOR / "simge_dok.ent"), "-o", f"{t}/dok"], check=True, capture_output=True)
        Path(t, "girdi").write_text("\n".join(x for x in programlar() if "\0" not in x), encoding="utf-8")
        sure = lambda k: int(subprocess.run([k, "--süre", f"{t}/girdi"], capture_output=True, text=True, check=True).stdout.split()[0])
        cift = [(sure(dok), sure(f"{t}/dok")) for _ in range(15)]
        r, e = (statistics.median(x) / 1000 for x in zip(*cift))
        print(f"{Path(t, 'girdi').stat().st_size / 1e6:.1f} MB: Rust {r:.1f} ms, Entobi {e:.1f} ms, oran {statistics.median(y / x for x, y in cift):.2f}")


def main():
    dok = dokucu()
    if "--denetle" in sys.argv:
        s = (KLASOR / "sozcuk.ent").read_text(encoding="utf-8")
        yazili = [re.search(rf'^sabit {a} = "(.*)"$', s, re.M)[1] for a in ("HARFLER", "RAKAMLAR")]
        guncel = subprocess.run([dok, "--harfler"], capture_output=True, text=True, check=True).stdout.split()
        return 0 if yazili == guncel else "tablolar güncel değil"
    if "--hız" in sys.argv:
        return hiz(dok)
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 20000
    tohum = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    r = random.Random(tohum)
    hepsi = programlar()
    kaynaklar = hepsi + [bozuk(r, hepsi) for _ in range(n)]
    say, kotu = collections.Counter(), 0
    with tempfile.TemporaryDirectory() as t:
        subprocess.run([EXE, "derle", str(KLASOR / "simge_dok.ent"), "-o", f"{t}/dok"], check=True, capture_output=True)
        Path(t, "girdi").write_bytes(b"\xff".join(k.encode() for k in kaynaklar))
        asil = subprocess.run([dok, f"{t}/girdi"], capture_output=True, check=True).stdout
        for x in asil.decode().split("\n"):
            if x.startswith(("hata ", "uyarı ")):
                say[x.split()[1]] += 1
        for ad, k in (("yerel", [f"{t}/dok"]), ("sanal makine", [EXE, str(KLASOR / "simge_dok.ent")])):
            s = subprocess.run(k + [f"{t}/girdi"], capture_output=True)
            if s.stdout == asil and s.returncode == 0:
                continue
            kotu += 1
            a, b, no = asil.split(b"\n"), s.stdout.split(b"\n"), 0
            for i, (x, y) in enumerate(zip(a, b + [b""] * len(a))):
                if x.startswith(b"== "):
                    no = int(x[3:])
                if x != y:
                    print(f"{ad}: {no}. kaynak ayrıştı\n  rust   {x.decode()[:300]}\n  entobi {y.decode(errors='replace')[:300]}\n  {kaynaklar[no][:600]!r}")
                    break
            print(s.stderr.decode()[:600])
    print(f"tohum {tohum}: {len(hepsi)} program, {n} bozuk kaynak, {asil.count(b'\n')} satır; tanılar {dict(sorted(say.items()))}; ayrışan yol {kotu}")
    return bool(kotu)


if __name__ == "__main__":
    sys.exit(main())
