import sys


def tirnakla(m: str) -> str:
    # Entobi'nin iç içe metin yazımı: çift tırnak, \" \\ \n \t kaçışlı.
    return '"' + m.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t") + '"'


class Karakter:
    def __init__(self, ad: str):
        self.ad, self.can, self.guc, self.zirh, self.galibiyet = ad, 100, 10, 0, 0

    def kayit(self) -> str:
        return f"Karakter(ad: {tirnakla(self.ad)}, can: {self.can}, güç: {self.guc}, zırh: {self.zirh}, galibiyet: {self.galibiyet})"


karakterler: dict[str, Karakter] = {}


def yarat(p):
    if p[1] in karakterler:
        print(f"hata: '{p[1]}' zaten var")
        return
    k = Karakter(p[1])
    for parca in p[2:]:
        alan, deger = parca.split("=")
        if alan == "can":
            k.can = int(deger)
        elif alan == "güç":
            k.guc = int(deger)
        elif alan == "zırh":
            k.zirh = int(deger)
        else:
            print(f"hata: bilinmeyen alan '{alan}'")
            return
    karakterler[k.ad] = k
    print(k.kayit())


def saldiri(a: str, b: str):
    if a == b:
        print("hata: kendine saldıramaz")
        return
    for ad in (a, b):
        if ad not in karakterler:
            print(f"hata: '{ad}' yok")
            return
    x, y = karakterler[a], karakterler[b]
    for k in (x, y):
        if k.can == 0:
            print(f"hata: '{k.ad}' savaş dışı")
            return
    hasar = max(1, x.guc - y.zirh)
    y.can = max(0, y.can - hasar)
    print(f"{x.ad} → {y.ad}: {hasar} hasar, kalan can {y.can}")
    if y.can == 0:
        x.galibiyet += 1
        print(f"{y.ad} yenildi")


for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    p = s.split(" ")
    if p[0] == "yarat":
        yarat(p)
    elif p[0] == "saldır":
        saldiri(p[1], p[2])
    elif p[0] == "göster":
        if p[1] in karakterler:
            print(karakterler[p[1]].kayit())
        else:
            print(f"hata: '{p[1]}' yok")
    else:
        print(f"hata: bilinmeyen komut '{p[0]}'")

ayakta = [k.ad for k in karakterler.values() if k.can > 0]
print("ayakta: " + (", ".join(ayakta) if ayakta else "-"))
en_iyi = None
for k in karakterler.values():
    if k.galibiyet > (en_iyi.galibiyet if en_iyi else 0):
        en_iyi = k
print(f"en çok galibiyet: {en_iyi.ad} ({en_iyi.galibiyet})" if en_iyi else "en çok galibiyet: -")
