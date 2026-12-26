# Sürücü (surucu/ana.ent) + kütüphane davranışının Python karşılığı: beklenen çıktının kaynağı.
import sys

KAPANIS = {"(": ")", "[": "]", "{": "}"}


def denetle(m: str) -> str:
    acik: list[tuple[str, int]] = []
    en_derin = 0
    for i, h in enumerate(m):
        if h in "([{":
            acik.append((h, i + 1))
            en_derin = max(en_derin, len(acik))
        elif h in ")]}":
            if not acik:
                return f"hata: {i + 1}. harfte beklenmeyen '{h}'"
            harf, _ = acik.pop()
            if KAPANIS[harf] != h:
                return f"hata: {i + 1}. harfte '{KAPANIS[harf]}' bekleniyordu, '{h}' bulundu"
    if acik:
        harf, konum = acik[-1]
        return f"hata: {konum}. harfteki '{harf}' kapanmadı ({len(acik)} açık)"
    return f"dengeli (en derin: {en_derin})"


for satir in sys.stdin:
    satir = satir.rstrip("\r\n")
    komut, _, kalan = satir.partition(" ")
    if komut == "denetle":
        print(denetle(kalan))
    else:
        kelimeler = kalan.split(" ")
        print(f"{' '.join(reversed(kelimeler))} | asıl: {' '.join(kelimeler)}")
