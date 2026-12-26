# Sürücü (surucu/ana.ent) + kütüphane davranışının Python karşılığı: beklenen çıktının kaynağı.
import sys

ACIKLAMA = {1: "11 hane olmalı", 2: "yalnız rakam içermeli", 3: "ilk hane 0 olamaz", 4: "10. hane tutmuyor", 5: "11. hane tutmuyor"}


class KimlikHatasi(Exception):
    def __init__(self, no, kural):
        self.no, self.kural = no, kural
        super().__init__(f"'{no}': {ACIKLAMA[kural]}")


class GenelHata(Exception):
    pass


def denetle(no):
    if len(no) != 11:
        raise KimlikHatasi(no, 1)
    if any(c not in "0123456789" for c in no):
        raise KimlikHatasi(no, 2)
    h = [int(c) for c in no]
    if h[0] == 0:
        raise KimlikHatasi(no, 3)
    if (7 * (h[0] + h[2] + h[4] + h[6] + h[8]) - (h[1] + h[3] + h[5] + h[7])) % 10 != h[9]:
        raise KimlikHatasi(no, 4)
    if sum(h[:10]) % 10 != h[10]:
        raise KimlikHatasi(no, 5)
    return no


def liste_denetle(liste):
    if liste.strip() == "":
        raise GenelHata("liste boş")
    sonuc = []
    for i, ham in enumerate(liste.split(","), 1):
        no = ham.strip()
        if no == "":
            raise GenelHata(f"boş öğe: {i}. sıra")
        denetle(no)
        if no in sonuc:
            raise GenelHata(f"tekrarlanan numara: {no}")
        sonuc.append(no)
    return sonuc


def ayikla(liste):
    sonuc = []
    for ham in liste.split(","):
        try:
            sonuc.append(denetle(ham.strip()))
        except KimlikHatasi:
            pass
    return sonuc


for satir in sys.stdin:
    p = satir.rstrip("\n").strip()
    i = p.find(" ")
    komut, veri = (p[:i], p[i + 1 :]) if i >= 0 else (p, "")
    if komut == "tek":
        try:
            print(f"geçerli: {denetle(veri)}")
        except KimlikHatasi as h:
            print(f"geçersiz (kural {h.kural}): {h}")
    elif komut == "liste":
        try:
            print("liste geçerli: " + " ".join(liste_denetle(veri)))
        except KimlikHatasi as k:
            print(f"liste reddedildi: kural {k.kural} ihlali: {k.no}")
        except GenelHata as h:
            print(f"liste reddedildi: genel hata: {h}")
    elif komut == "ayıkla":
        print("ayıklandı: [" + " ".join(ayikla(veri)) + "]")
    else:
        print(f"bilinmeyen komut: {komut}")
