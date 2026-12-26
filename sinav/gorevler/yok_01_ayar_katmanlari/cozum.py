import sys

SIRA = ["oturum", "kullanıcı", "varsayılan"]
katman: dict[str, dict[str, str]] = {ad: {} for ad in SIRA}

for satir in sys.stdin:
    satir = satir.rstrip("\r\n")
    komut, _, kalan = satir.partition(" ")
    if komut == "sor":
        for ad in SIRA:
            if kalan in katman[ad]:
                print(f"{kalan} = {katman[ad][kalan]} ({ad})")
                break
        else:
            print(f"{kalan} tanımsız")
        continue
    anahtar, _, deger = kalan.partition("=")
    if deger == "":
        katman[komut].pop(anahtar, None)
    else:
        katman[komut][anahtar] = deger
