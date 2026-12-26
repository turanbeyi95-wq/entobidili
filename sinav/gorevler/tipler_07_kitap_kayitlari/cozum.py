import sys


def tirnakla(m: str) -> str:
    # Entobi'nin iç içe metin yazımı: çift tırnak, \" \\ \n \t kaçışlı.
    return '"' + m.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t") + '"'


def cozumle(satir: str):
    p = [x.strip() for x in satir.split(";")]
    yil = int(p[2]) if p[2] else None
    etiketler = tuple(e.strip() for e in p[4].split(",") if e.strip())
    return (p[0], p[1], yil, float(p[3]), etiketler)


def kayit(k) -> str:
    ad, yazar, yil, fiyat, etiketler = k
    return (
        f"Kitap(ad: {tirnakla(ad)}, yazar: {tirnakla(yazar)}, yıl: {'yok' if yil is None else yil}, "
        f"fiyat: {fiyat!r}, etiketler: [{', '.join(tirnakla(e) for e in etiketler)}])"
    )


katalog = []
tekrar = 0
for satir in sys.stdin:
    if not satir.strip():
        continue
    k = cozumle(satir.rstrip("\n"))
    if k in katalog:  # demet eşitliği: alanlar tek tek, fiyat sayı olarak
        print(f"tekrar: {k[0]}")
        tekrar += 1
    else:
        katalog.append(k)
        print(kayit(k))
print(f"kitap: {len(katalog)}, tekrar: {tekrar}")
