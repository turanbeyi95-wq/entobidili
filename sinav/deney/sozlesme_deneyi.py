"""Öneri 008 ön deneyi: elle yazılmış örnek test mi, sözleşme (ister/sağlar) + üretilen girdi mi daha çok hata yakalar?

Aynı üç fonksiyona bilinçli hatalar konur. "Örnek": bir geliştiricinin yazacağı 4-5 sınama. "Sözleşme": koşul Entobi'de elle yazılır,
girdiler küçük değerlerin hepsidir (kapalı küme). Davranışı değiştirmeyen iki değişiklik (d[o] <= x, orta yerine üçte bir)
listeden çıkarıldı. Hataları da testleri de aynı kişi yazdı: sonuç yön gösterir, oran genellenemez. python3 sinav/deney/sozlesme_deneyi.py
"""
import os
import subprocess
import tempfile

E = os.environ.get("ENTOBI", "target/release/entobi")

ARA = """fonksiyon ara(d: dizi<tam>, x: tam) -> tam?
    değişken a = 0
    değişken b = d.uzunluk()
    döngü a < b iken
        değişken o = a + (b - a) / 2
        eğer d[o] == x ise
            döndür o
        son
        eğer d[o] < x ise
            a = o + 1
        yoksa
            b = o
        son
    son
    döndür yok
son
"""
BOL = """fonksiyon böl(toplam: tam, kişi: tam) -> dizi<tam>
    değişken r: dizi<tam> = []
    değişken pay = toplam / kişi
    değişken artan = toplam % kişi
    her i 0..kişi içinde
        r.ekle(seç(i < artan, pay + 1, pay))
    son
    döndür r
son
"""
BIR = """fonksiyon birleştir(a: dizi<tam>, b: dizi<tam>) -> dizi<tam>
    değişken r: dizi<tam> = []
    değişken i = 0
    değişken j = 0
    döngü i < a.uzunluk() ve j < b.uzunluk() iken
        eğer a[i] <= b[j] ise
            r.ekle(a[i])
            i += 1
        yoksa
            r.ekle(b[j])
            j += 1
        son
    son
    döngü i < a.uzunluk() iken
        r.ekle(a[i])
        i += 1
    son
    döngü j < b.uzunluk() iken
        r.ekle(b[j])
        j += 1
    son
    döndür r
son
"""
# Uzunluğu en çok 4, öğeleri 0..3 olan bütün sıralı diziler.
KUME = """fonksiyon sıralılar() -> dizi<dizi<tam>>
    değişken r: dizi<dizi<tam>> = [[]]
    değişken i = 0
    döngü i < r.uzunluk() iken
        değişken d = r[i]
        eğer d.uzunluk() < 4 ise
            her x (d.al(d.uzunluk() - 1) ?? 0)..4 içinde
                r.ekle(d + [x])
            son
        son
        i += 1
    son
    döndür r
son
"""
ISLER = {
    "ikili arama": (
        ARA,
        "doğrula(ara([1, 3, 5, 7], 3) == 1, \"\")\ndoğrula(ara([1, 3, 5, 7], 7) == 3, \"\")\ndoğrula(ara([1, 3, 5, 7], 4) == yok, \"\")\ndoğrula(ara([], 1) == yok, \"\")\n",
        KUME + "her d sıralılar() içinde\n    her x -1..5 içinde\n        değişken s = ara(d, x)\n        eğer s != yok ise\n            doğrula(d[s] == x, \"\")\n        yoksa\n            doğrula(değil d.içerir(x), \"\")\n        son\n    son\nson\n",
        [("a < b iken", "a < b - 1 iken"), ("a = o + 1", "a = o + 2"), ("b = o\n", "b = o - 1\n"), ("b = d.uzunluk()", "b = d.uzunluk() - 1"), ("değişken a = 0", "değişken a = 1"), ("d[o] < x", "d[o] < x - 1")],
    ),
    "tutar bölme": (
        BOL,
        "doğrula(böl(10, 2) == [5, 5], \"\")\ndoğrula(böl(10, 3) == [4, 3, 3], \"\")\ndoğrula(böl(0, 2) == [0, 0], \"\")\ndoğrula(böl(7, 1) == [7], \"\")\n",
        "her t -9..10 içinde\n    her k 1..6 içinde\n        değişken s = böl(t, k)\n        değişken top = 0\n        değişken az = s[0]\n        değişken çok = s[0]\n        her x s içinde\n            top += x\n            az = seç(x < az, x, az)\n            çok = seç(x > çok, x, çok)\n        son\n        doğrula(s.uzunluk() == k ve top == t ve çok - az <= 1, \"\")\n    son\nson\n",
        [("i < artan", "i <= artan"), ("i < artan", "i < 1 ve artan > 0"), ("toplam / kişi", "toplam.mutlak() / kişi"), ("pay + 1", "pay + artan"), ("0..kişi", "0..seç(toplam < kişi ve toplam > 0, toplam, kişi)"), ("i < artan", "i < artan ve pay >= 0"), ("toplam % kişi", "toplam % 3 % kişi")],
    ),
    "sıralı birleştirme": (
        BIR,
        "doğrula(birleştir([1, 3], [2, 4]) == [1, 2, 3, 4], \"\")\ndoğrula(birleştir([], [1]) == [1], \"\")\ndoğrula(birleştir([1], []) == [1], \"\")\ndoğrula(birleştir([1, 2], [3]) == [1, 2, 3], \"\")\n",
        KUME + "değişken hep = sıralılar()\nher a hep içinde\n    her b hep içinde\n        değişken s = birleştir(a, b)\n        değişken t = a + b\n        t.sırala()\n        doğrula(s == t, \"\")\n    son\nson\n",
        [("a[i] <= b[j]", "a[i] < b[j] veya i == j"), ("a[i] <= b[j]", "a[i] >= b[j]"), ("            r.ekle(b[j])\n            j += 1\n        son\n    son", "            r.ekle(b[j])\n            j += 1\n            i += seç(a[i] == b[j - 1] + 3, 1, 0)\n        son\n    son"), ("döngü j < b.uzunluk() iken\n        r", "döngü j < b.uzunluk() ve j < 3 iken\n        r"), ("döngü i < a.uzunluk() iken\n        r", "eğer i < a.uzunluk() ise\n        r"), ("a[i] <= b[j]", "a[i] <= b[j] + 0 * i ve i < 2")],
    ),
}


SEC = """fonksiyon seç(k: mantık, a: tam, b: tam) -> tam
    eğer k ise
        döndür a
    son
    döndür b
son
"""


def gecer(kod):
    kod = SEC + kod
    with tempfile.NamedTemporaryFile("w", suffix=".ent") as f:
        f.write(kod)
        f.flush()
        try:
            r = subprocess.run([E, f.name], capture_output=True, text=True, timeout=10)
        except subprocess.TimeoutExpired:
            return False
        if "hata[" in r.stderr:
            raise SystemExit("derlenmedi:\n" + kod + r.stderr[:500])
        return r.returncode == 0


top = [0, 0, 0]
for ad, (kod, ornek, sozlesme, hatalar) in ISLER.items():
    assert gecer(kod + ornek) and gecer(kod + sozlesme), ad
    say = [0, 0]
    for x, y in hatalar:
        assert kod.count(x) >= 1, (ad, x)
        k = kod.replace(x, y, 1)
        o, s = not gecer(k + ornek), not gecer(k + sozlesme)
        say[0] += o
        say[1] += s
        print(f"  {ad}: {x.strip()[:24]!r} → {y.strip()[:34]!r}: örnek {'yakaladı' if o else 'KAÇIRDI'}, sözleşme {'yakaladı' if s else 'KAÇIRDI'}")
    print(f"{ad}: örnek {say[0]}/{len(hatalar)}, sözleşme {say[1]}/{len(hatalar)}")
    top = [top[0] + say[0], top[1] + say[1], top[2] + len(hatalar)]
print(f"toplam: örnek {top[0]}/{top[2]}, sözleşme {top[1]}/{top[2]}")
