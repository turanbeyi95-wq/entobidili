import sys

ALFABE = "abcçdefgğhıijklmnoöpqrsştuüvwxyz"
SIRA = {h: i for i, h in enumerate(ALFABE)}


def anahtar(k: str) -> tuple[int, ...]:
    # Yalnız küçük Türk harfleri: Türk alfabesi sırası (önek önce gelir).
    return tuple(SIRA[h] for h in k)


class Dugum:
    def __init__(self, kelime: str):
        self.kelime = kelime
        self.anahtar = anahtar(kelime)
        self.sayi = 1
        self.sol: "Dugum | None" = None
        self.sag: "Dugum | None" = None


kok: Dugum | None = None


def ekle(kelime: str) -> None:
    global kok
    a = anahtar(kelime)
    if kok is None:
        kok = Dugum(kelime)
        return
    d = kok
    while True:
        if a == d.anahtar:
            d.sayi += 1
            return
        if a < d.anahtar:
            if d.sol is None:
                d.sol = Dugum(kelime)
                return
            d = d.sol
        else:
            if d.sag is None:
                d.sag = Dugum(kelime)
                return
            d = d.sag


def sirali() -> list[Dugum]:
    # Yinelemeli ortadan dolaşma (zincirleşmiş ağaçta özyineleme sınırına takılmamak için).
    sonuc, yigin, d = [], [], kok
    while yigin or d is not None:
        while d is not None:
            yigin.append(d)
            d = d.sol
        d = yigin.pop()
        sonuc.append(d)
        d = d.sag
    return sonuc


def yukseklik() -> int:
    if kok is None:
        return 0
    en, yigin = 0, [(kok, 1)]
    while yigin:
        d, h = yigin.pop()
        en = max(en, h)
        for c in (d.sol, d.sag):
            if c is not None:
                yigin.append((c, h + 1))
    return en


def ara(kelime: str) -> str:
    a = anahtar(kelime)
    d, derinlik = kok, 0
    while d is not None:
        if a == d.anahtar:
            return f"{kelime}: {d.sayi} kez, derinlik {derinlik}"
        d = d.sol if a < d.anahtar else d.sag
        derinlik += 1
    # Önceki/sonraki tanımdan: sıralı listede k'den küçüklerin sonuncusu, büyüklerin ilki.
    liste = sirali()
    onceki = [x.kelime for x in liste if x.anahtar < a]
    sonraki = [x.kelime for x in liste if x.anahtar > a]
    o = onceki[-1] if onceki else "-"
    s = sonraki[0] if sonraki else "-"
    return f"{kelime} yok (önceki: {o}, sonraki: {s})"


for satir in sys.stdin:
    p = satir.rstrip("\r\n").split(" ")
    if p[0] == "ekle":
        for k in p[1:]:
            ekle(k)
    elif p[0] == "ara":
        print(ara(p[1]))
    elif p[0] == "sıralı":
        liste = sirali()
        print(" ".join(f"{d.kelime}({d.sayi})" for d in liste) if liste else "boş")
    elif p[0] == "yükseklik":
        print(yukseklik())
