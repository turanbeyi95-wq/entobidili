import sys


def buyuk_harf(m: str) -> str:
    # Entobi büyükHarf: i → İ, ı → I, gerisi Unicode büyük harf.
    return m.replace("i", "İ").replace("ı", "I").upper()


kelimeler: list[str] = []
gecmis: list[tuple] = []  # ("ekle", k, [kelimeler]) / ("sil", k, [kelimeler]) / ("büyüt", k, önceki)
ileri: list[tuple] = []


def yap(d):
    tur, k, x = d
    if tur == "ekle":
        kelimeler[k:k] = x
    elif tur == "sil":
        del kelimeler[k : k + len(x)]
    else:
        kelimeler[k] = buyuk_harf(kelimeler[k])


def geri_al(d):
    tur, k, x = d
    if tur == "ekle":
        del kelimeler[k : k + len(x)]
    elif tur == "sil":
        kelimeler[k:k] = x
    else:
        kelimeler[k] = x


def kaydet(d):
    yap(d)
    gecmis.append(d)
    ileri.clear()


def yazim() -> str:
    return f'"{" ".join(kelimeler)}" ({len(kelimeler)} kelime)'


for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    p = s.split(" ")
    n = len(kelimeler)
    c = p[0]
    if c == "ekle":
        kaydet(("ekle", n, p[1:]))
    elif c == "araya":
        k = int(p[1])
        if k < 0 or k > n:
            print(f"hata: geçersiz konum {p[1]}")
        else:
            kaydet(("ekle", k, p[2:]))
    elif c == "sil":
        k, a = int(p[1]), int(p[2])
        if k < 0 or a < 1 or k + a > n:
            print(f"hata: geçersiz aralık {p[1]} {p[2]}")
        else:
            kaydet(("sil", k, kelimeler[k : k + a]))
    elif c == "büyüt":
        k = int(p[1])
        if k < 0 or k >= n:
            print(f"hata: geçersiz konum {p[1]}")
        else:
            kaydet(("büyüt", k, kelimeler[k]))
    elif c == "geri":
        if not gecmis:
            print("hata: geri alınacak değişiklik yok")
        else:
            d = gecmis.pop()
            geri_al(d)
            ileri.append(d)
    elif c == "ileri":
        if not ileri:
            print("hata: yinelenecek değişiklik yok")
        else:
            d = ileri.pop()
            yap(d)
            gecmis.append(d)
    elif c == "göster":
        print(yazim())
    else:
        print(f"hata: bilinmeyen komut '{c}'")
print(f"son: {yazim()}, geri: {len(gecmis)}, ileri: {len(ileri)}")
