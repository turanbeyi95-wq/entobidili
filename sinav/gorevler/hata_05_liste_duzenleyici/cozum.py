# Başvuru çözümü: beklenen çıktının kaynağı.
import re
import sys


class Hata(Exception):
    pass


liste = []


def sira(m, ust):
    if not re.fullmatch(r"[+-]?[0-9]+", m):
        raise Hata(f'sıra sayı değil: "{m}"')
    v = int(m)
    if v < 1 or v > ust:
        raise Hata(f'sıra dışı: "{m}" (uzunluk {len(liste)})')
    return v


def komut(s):
    k = s.split(" ", 1)[0]
    n = len(liste)
    if k == "ekle":
        p = s.split(" ", 1)
        if len(p) < 2:
            raise Hata("biçim hatası")
        liste.append(p[1])
    elif k in ("araya", "değiştir"):
        p = s.split(" ", 2)
        if len(p) < 3:
            raise Hata("biçim hatası")
        if k == "araya":
            i = sira(p[1], n + 1)
            liste.insert(i - 1, p[2])
        else:
            i = sira(p[1], n)
            liste[i - 1] = p[2]
    elif k in ("sil", "göster", "taşı", "yaz"):
        p = s.split(" ")
        if len(p) != {"sil": 2, "göster": 2, "taşı": 3, "yaz": 1}[k]:
            raise Hata("biçim hatası")
        if k == "sil":
            del liste[sira(p[1], n) - 1]
        elif k == "göster":
            i = sira(p[1], n)
            print(f"{i}. öğe: {liste[i - 1]}")
        elif k == "taşı":
            i = sira(p[1], n)
            j = sira(p[2], n)
            x = liste.pop(i - 1)
            liste.insert(j - 1, x)
        else:
            print("liste: " + (" | ".join(liste) if liste else "(boş)"))
    else:
        raise Hata(f'bilinmeyen komut: "{k}"')


hatali = 0
no = 0
for satir in sys.stdin:
    no += 1
    s = satir.rstrip("\n").strip(" ")
    if s == "":
        continue
    try:
        komut(s)
    except Hata as h:
        hatali += 1
        print(f"{no}. satır: {h}")
print(f"hatalı satır: {hatali}, öğe sayısı: {len(liste)}")
