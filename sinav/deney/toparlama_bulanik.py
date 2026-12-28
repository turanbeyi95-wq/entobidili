#!/usr/bin/env python3
"""Söz dizimi hatası yalnız yazıldığı satırda görünür: depodaki programlardan birinin rastgele bir satırına yazılamayacak bir
simge konur; `entobi denetle` o satırdan başka satır göstermemeli. Gösterirse ardıl hatadır (örneğin "fazladan 'son'"): acemi onu düzeltmeye kalkar.
Yedide birinde simge konmaz, `eğer` ya da `döngü` sözcüğü silinir: tek hata verilmeli, önerilen düzeltme satırı aynen geri getirmeli.

    python3 sinav/deney/toparlama_bulanik.py [bozuk program sayısı] [tohum]     ENTOBI, IS
"""
import json, os, random, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
EXE = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
UNUT = re.compile(r"^(\s*(?:yoksa )?|.*(?: = |döndür |\(|, ))eğer (?!var\b)(?=[^\"]* ise\b)|^(\s*)döngü (?=[^\"]* iken$)")
BLOK = re.compile(r"\b(eğer|döngü|her|eşle|fonksiyon|yakala|dene)\b")


def yerler(satir):
    """Metin, yorum ve ayraç içinde olmayan boşluklar."""
    # `bitler` özel sözcük değildir: ardına ad gelmeyince sıradan bir addır, altındaki satırların onun olduğu bilinemez.
    if '"' in satir or "'" in satir or "//" in satir or "bitler " in satir:
        return []
    return [i for i, c in enumerate(satir) if c == " " and satir[:i].strip() and satir[:i].count("(") == satir[:i].count(")") and satir[:i].count("[") == satir[:i].count("]")]


def programlar():
    for k in ("testler", "ornekler", "standart", "olcum"):
        for p in sorted((KOK / k).rglob("*.ent")):
            m = p.read_text(encoding="utf-8")
            # `yabanci_*`: `end`, `if` gibi sözcükler orada addır; başka satırdaki hata onları deyim sanır.
            if "//! hata" not in m and "\n" in m and not p.name.startswith("yabanci_"):
                yield p, m.split("\n")


def dene(a):
    # S031 (`yazdır` yerine `yaz`) ardıl sayılmaz: bozulan satır `yazdır` adlı fonksiyonun tanımıysa ad artık yabancı sözcüktür.
    klasor, i, ad, satirlar, no, asil = a
    y = Path(klasor, f"{i}.ent")
    y.write_text("\n".join(satirlar), encoding="utf-8")
    s = subprocess.run([EXE, "denetle", "--json", str(y)], capture_output=True, text=True, timeout=60)
    y.unlink()
    h = [json.loads(x) for x in s.stdout.splitlines() if x.startswith("{")]
    h = [x for x in h if x["duzey"] == "hata" and x["kod"][0] == "S"]
    if asil is not None:
        if len(h) == 1 and h[0]["satir"] == no + 1 and len(h[0]["duzeltmeler"]) == 1:
            z, s = h[0]["duzeltmeler"][0], satirlar[no]
            if s[: z["sutun"] - 1] + z["metin"] + s[z["bitis_sutun"] - 1 :] == asil:
                return "geri geldi", None
        return "geri gelmedi", f"{ad}:{no + 1}: {satirlar[no].strip()}\n    " + "; ".join(f"{x['satir']}: {x['kod']} {x['mesaj']}" for x in h[:3])
    if not h:
        return ("kabul", None) if s.returncode in (0, 1) else ("çöktü", f"{ad}:{no + 1} {s.stderr[-300:]}")
    ayri = [x for x in h if x["satir"] != no + 1 and x["kod"] != "S031"]
    if ayri:
        return "ardıl", f"{ad}:{no + 1}: {satirlar[no].strip()}\n    {ayri[0]["satir"]}: {ayri[0]['kod']} {ayri[0]["mesaj"]}"
    return "tek satır", None


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 3000
    r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
    hepsi = list(programlar())
    bas = [(p, s, i) for p, s in hepsi for i, x in enumerate(s) if yerler(x) and BLOK.search(x)]
    diger = [(p, s, i) for p, s in hepsi for i, x in enumerate(s) if yerler(x) and not BLOK.search(x)]
    silinir = [(p, s, i, m) for p, s in hepsi for i, x in enumerate(s) if (m := UNUT.match(x))]
    # Bozulmamış hâlleri hatasız olmalı: yoksa her bozuk satır "ardıl" sayılırdı.
    for p, _ in hepsi:
        s = subprocess.run([EXE, "denetle", "--json", str(p)], capture_output=True, text=True, timeout=60).stdout
        if any('"kod":"S' in x and '"duzey":"hata"' in x for x in s.splitlines()):
            print(f"{p.relative_to(KOK)}: geçerli program reddedildi\n{s[:300]}")
            return 1
    isler = []
    with tempfile.TemporaryDirectory() as t, ThreadPoolExecutor(int(os.environ.get("IS", "2"))) as h:
        for k in range(n):
            if k % 7 == 0:
                p, s, i, m = r.choice(silinir)
                isler.append((t, k, p.relative_to(KOK), s[:i] + [(m[1] or m[2] or "") + s[i][m.end() :]] + s[i + 1 :], i, s[i]))
                continue
            p, s, i = r.choice(bas if r.random() < 0.7 else diger)
            j = r.choice(yerler(s[i]))
            isler.append((t, k, p.relative_to(KOK), s[:i] + [s[i][:j] + r.choice([" * / ", " ? ", " ] "]) + s[i][j + 1 :]] + s[i + 1 :], i, None))
        say, kotu = {}, []
        for d, m in h.map(dene, isler):
            say[d] = say.get(d, 0) + 1
            if m:
                kotu.append(m)
    for m in kotu[: int(os.environ.get("GOSTER", "8"))]:
        print(m)
    print(f"{n} bozuk program: {say}")
    return bool(kotu)


if __name__ == "__main__":
    sys.exit(main())
