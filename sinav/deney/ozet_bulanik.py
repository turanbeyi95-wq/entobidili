#!/usr/bin/env python3
"""`standart/özet` (öneri 018) ↔ Python `hashlib`, `hmac`, `zlib`, `base64`: rastgele veri ve metinler; sanal makine = yerel = Python.

  python3 sinav/deney/ozet_bulanik.py 3000 <tohum>

- özet: iki özet, iki imza, CRC, iki base64 ve onaltılı yazım; aynı veri rastgele parçalarla ve ara sonuç alınarak da eklenir.
  0–300 arasındaki her uzunluk en az bir kez geçer.
- oku: rastgele (çoğu bozulmuş) onaltılı ve base64 metni. Kabul edilen, yalnız Python'un yazabileceği metindir.
"""

import base64
import hashlib
import hmac
import os
import random
import subprocess
import sys
import tempfile
import time
import zlib
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.environ.get("ENTOBI", str(KOK / "target/release/entobi"))

SURUCU = r'''kullan standart/özet
fonksiyon ham(m: metin) -> dizi<bayt>
    döndür özet.onaltılıOku(m) yakala h => panik(h.mesaj())
son
fonksiyon parçalı(v: dizi<bayt>, yerler: metin) -> metin
    değişken a = özet.yeniSha256()
    değişken b = özet.yeniSha512()
    değişken c: doğal32 = 0
    değişken önce = 0
    değişken ara = ""
    her y yerler.böl(",") içinde
        sabit s = y.tam() yakala _ => panik("yer")
        a.ekle(v[önce..s])
        b.ekle(v[önce..s])
        c = özet.crc32(v[önce..s], c)
        // Kopya sürdürülür: asıl özet etkilenmez.
        değişken a2 = a.kopya()
        a2.ekle(v[0..önce])
        değişken b2 = b.kopya()
        b2.ekle(v[0..önce])
        ara += özet.onaltılı(a2.sonuç()).parça(0, 8) + özet.onaltılı(b2.sonuç()).parça(0, 8)
        önce = s
    son
    döndür "{özet.onaltılı(a.sonuç())} {özet.onaltılı(b.sonuç())} {c} {özet.onaltılı(özet.sha256(ara.baytlar()))}"
son
fonksiyon okunan(tür: metin, m: metin) -> metin fırlatır özet.YazımHatası
    döndür "[" + özet.onaltılı(eğer tür == "16" ise dene özet.onaltılıOku(m) yoksa dene özet.taban64Oku(m, adres: tür == "64a") son) + "]"
son
döngü
    değişken tür = oku()
    eğer tür == yok ise
        dur
    son
    değişken a = oku() ?? ""
    değişken m = oku() ?? ""
    eşle tür
        "özet" =>
            sabit k = ham(a)
            sabit v = ham(m)
            yaz(özet.onaltılı(özet.sha256(v)), özet.onaltılı(özet.sha384(v)), özet.onaltılı(özet.sha512(v)), özet.onaltılı(özet.imza256(k, v)), özet.onaltılı(özet.imza512(k, v)), özet.crc32(v), özet.taban64(v), özet.taban64(v, adres: doğru), özet.aynıMı(k, v), özet.aynıMı(v, ham(m)))
        "parça" => yaz(parçalı(ham(m), a))
        "aynı" => yaz(özet.aynıMı(ham(a), ham(m)))
        yoksa => yaz(okunan(tür, m) yakala h => "HATA {h.sıra}")
    son
son
'''

STD = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"


def b64(v, adres):
    return base64.urlsafe_b64encode(v).decode().rstrip("=") if adres else base64.b64encode(v).decode()


def oku64(m, adres):
    """Tam ters: yazılınca `m` olan baytlar; yoksa ilk yanlış harfin sırası (harflerin hepsi doğruysa None)."""
    alfabe = STD + ("-_" if adres else "+/")
    govde = m
    if not adres:
        for _ in range(2):
            govde = govde.removesuffix("=")
    for i, h in enumerate(govde):
        if h not in alfabe:
            return i
    try:
        v = base64.b64decode(govde.replace("-", "+").replace("_", "/") + "=" * (-len(govde) % 4))
    except ValueError:
        return None
    return v if b64(v, adres) == m else None


def main():
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    r = random.Random(tohum)
    bayt = lambda k: bytes(r.choice([r.getrandbits(8), r.getrandbits(8), 0, 255]) for _ in range(k))
    boylar = list(range(301)) + [511, 512, 513, 1023, 1024, 1025, 5000]
    vakalar = []
    for i in range(max(n, 2 * len(boylar))):
        boy = boylar[i // 2] if i < 2 * len(boylar) else r.choice([r.randrange(300), r.randrange(300), r.randrange(3000)])
        v = bayt(boy)
        if i % 2 == 0:
            k = bayt(r.choice([0, 1, 20, 32, 63, 64, 65, 127, 128, 129, 200]))
            s = [hashlib.sha256(v).hexdigest(), hashlib.sha384(v).hexdigest(), hashlib.sha512(v).hexdigest(), hmac.digest(k, v, "sha256").hex(), hmac.digest(k, v, "sha512").hex()]
            b = " ".join(s + [str(zlib.crc32(v)), b64(v, False), b64(v, True), "doğru" if k == v else "yanlış", "doğru"])
            vakalar.append(("özet", k.hex(), v.hex(), b))
            continue
        z = r.random()
        if z < 0.4 or i < 2 * len(boylar):
            yer = sorted(r.randrange(boy + 1) for _ in range(r.randrange(6))) + [boy]
            ara, once = "", 0
            for y in yer:
                w = v[:y] + v[:once]
                ara += hashlib.sha256(w).hexdigest()[:8] + hashlib.sha512(w).hexdigest()[:8]
                once = y
            b = f"{hashlib.sha256(v).hexdigest()} {hashlib.sha512(v).hexdigest()} {zlib.crc32(v)} {hashlib.sha256(ara.encode()).hexdigest()}"
            vakalar.append(("parça", ",".join(map(str, yer)), v.hex(), b))
        elif z < 0.5:
            a, c = v[:40], bytearray(v[:40])
            if a and r.random() < 0.7:
                c[r.randrange(len(a))] ^= 1 << r.randrange(8)
            if r.random() < 0.2:
                c += bayt(1)
            vakalar.append(("aynı", a.hex(), bytes(c).hex(), "doğru" if a == c else "yanlış"))
        else:
            v, adres = v[: r.randrange(9)], r.random() < 0.5
            tur = r.choice(["16", "64", "64"])
            m = (v.hex() if r.random() < 0.6 else v.hex().upper()) if tur == "16" else b64(v, adres)
            for _ in range(r.choice([0, 0, 1, 1, 2])):
                y = r.randrange(len(m) + 1)
                h = r.choice("0123456789abcdefABCDEFgG/:@`" if tur == "16" else "AQgwZz09+/-_==.é \x00")
                m = r.choice([m[:y] + h + m[y:], m[:y] + m[y + 1 :], m[:y] + h + m[y + 1 :], m + "="])
            if tur == "16":
                k = next((i for i, h in enumerate(m) if h not in "0123456789abcdefABCDEF"), None)
                k = len(m) if k is None and len(m) % 2 else k
                b = f"HATA {k}" if k is not None else f"[{m.lower()}]"
            else:
                if adres:
                    tur = "64a"
                o = oku64(m, adres)
                b = "HATA" if o is None else f"HATA {o}" if isinstance(o, int) else f"[{o.hex()}]"
            vakalar.append((tur, "", m, b))
    n = len(vakalar)
    girdi = "".join(f"{t}\n{a}\n{m}\n" for t, a, m, _ in vakalar)
    fark = 0
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "s.ent").write_text(SURUCU)
        subprocess.run([ENTOBI, "derle", "s.ent", "-o", "s"], cwd=d, check=True, stdout=subprocess.DEVNULL)
        for ad, k in (("sanal makine", [ENTOBI, "s.ent"]), ("yerel", ["./s"])):
            t = time.time()
            o = subprocess.run(k, cwd=d, input=girdi, capture_output=True, text=True, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
            c = o.stdout.split("\n")[:-1]
            if o.returncode or len(c) != n:
                print(f"{ad}: çıkış {o.returncode}, {len(c)}/{n} satır; duran: {vakalar[min(len(c), n - 1)]}\n{o.stderr[-500:]}")
                fark += 1
            for x, v in zip(c, vakalar):
                # Harflerin hepsi doğruyken yanlışın yeri: metnin içinde ya da sonunda.
                ayni = x.startswith("HATA ") and 0 <= int(x[5:]) <= len(v[2]) if v[3] == "HATA" else x == v[3]
                if not ayni:
                    fark += 1
                    if fark <= 4:
                        print(f"✗ {ad} {v[0]} {v[1]!r}\n  girdi:  {v[2]!r}\n  entobi: {x!r}\n  model:  {v[3]!r}")
            print(f"{ad}: {time.time() - t:.1f} sn")
    say = {}
    for v in vakalar:
        ad = v[0] + (" (hatalı)" if v[3].startswith("HATA") else "")
        say[ad] = say.get(ad, 0) + 1
    print(f"tohum {tohum}: {n} vaka {say}, {fark} fark")
    return fark > 0


if __name__ == "__main__":
    sys.exit(main())
