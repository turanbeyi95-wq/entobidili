import sys

BUYUK = "ABCÇDEFGĞHIİJKLMNOÖPQRSŞTUÜVWXYZ"
KUCUK = "abcçdefgğhıijklmnoöpqrsştuüvwxyz"
SUZGECLER = ("büyük", "küçük", "başlık")


def tr_buyuk(m: str) -> str:
    # Entobi turkce::to_upper: i → İ, ı → I, gerisi Unicode büyük harfi.
    return "".join("İ" if c == "i" else "I" if c == "ı" else c.upper() for c in m)


def tr_kucuk(m: str) -> str:
    # Entobi turkce::to_lower: I → ı, İ → i, gerisi Unicode küçük harfi (girdide birleşik nokta yok).
    return "".join("ı" if c == "I" else "i" if c == "İ" else c.lower() for c in m)


def baslik(m: str) -> str:
    sonuc = []
    bas = True
    for c in m:
        sonuc.append(tr_buyuk(c) if bas else tr_kucuk(c))
        bas = c == " "
    return "".join(sonuc)


def suz(deger: str, suzgec: str | None) -> str:
    if suzgec == "büyük":
        return tr_buyuk(deger)
    if suzgec == "küçük":
        return tr_kucuk(deger)
    if suzgec == "başlık":
        return baslik(deger)
    return deger


def yer_tutucu(icerik: str):
    ad, cizgi, suzgec = icerik.partition("|")
    if cizgi and suzgec not in SUZGECLER:
        return None
    if not ad or " " in ad or "{" in ad:
        return None
    return ad, (suzgec if cizgi else None)


def doldur(satir: str, tanimlar: dict[str, str], eksikler: list[str]) -> str:
    out = []
    i = 0
    while i < len(satir):
        iki = satir[i : i + 2]
        if iki == "{{":
            out.append("{")
            i += 2
            continue
        if iki == "}}":
            out.append("}")
            i += 2
            continue
        if satir[i] == "{":
            j = satir.find("}", i + 1)
            if j >= 0:
                yt = yer_tutucu(satir[i + 1 : j])
                if yt is not None:
                    ad, suzgec = yt
                    if ad in tanimlar:
                        out.append(suz(tanimlar[ad], suzgec))
                    else:
                        if ad not in eksikler:
                            eksikler.append(ad)
                        out.append(satir[i : j + 1])
                    i = j + 1
                    continue
        out.append(satir[i])
        i += 1
    return "".join(out)


satirlar = sys.stdin.read().split("\n")
if satirlar and satirlar[-1] == "":
    satirlar.pop()  # dosya sonundaki satır sonu yeni bir satır değildir
satirlar = [s.rstrip("\r") for s in satirlar]
tanimlar: dict[str, str] = {}
i = 0
while i < len(satirlar) and satirlar[i] != "---":
    ad, _, deger = satirlar[i].partition("=")
    tanimlar[ad] = deger
    i += 1
eksikler: list[str] = []
for satir in satirlar[i + 1 :]:
    print(doldur(satir, tanimlar, eksikler))
print("eksik ad yok" if not eksikler else "eksik adlar: " + ", ".join(eksikler))
