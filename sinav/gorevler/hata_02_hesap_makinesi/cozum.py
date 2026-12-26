# Başvuru çözümü: beklenen çıktının kaynağı.
import re
import sys

SINIR = 1_000_000_000


class HesapHatasi(Exception):
    pass


def sayi_coz(m: str) -> int:
    if not re.fullmatch(r"[+-]?[0-9]+", m):
        raise HesapHatasi(f'sayı değil: "{m}"')
    x = int(m)
    if abs(x) > SINIR:
        raise HesapHatasi(f'sayı çok büyük: "{m}"')
    return x


def hesapla(s: str) -> int:
    p = s.split(" ")
    if len(p) != 3:
        raise HesapHatasi("biçim hatası")
    a = sayi_coz(p[0])
    islec = p[1]
    if islec not in ("+", "-", "*", "/", "%"):
        raise HesapHatasi(f'bilinmeyen işleç: "{islec}"')
    b = sayi_coz(p[2])
    if islec == "+":
        return a + b
    if islec == "-":
        return a - b
    if islec == "*":
        return a * b
    if b == 0:
        raise HesapHatasi("sıfıra bölme")
    return a // b if islec == "/" else a % b


basarili = hatali = 0
no = 0
for satir in sys.stdin:
    no += 1
    s = satir.rstrip("\n").strip(" ")
    if s == "":
        continue
    try:
        v = hesapla(s)
        basarili += 1
        print(f"{no}: {v}")
    except HesapHatasi as h:
        hatali += 1
        print(f"{no}: hata: {h}")
print(f"başarılı: {basarili}, hatalı: {hatali}")
