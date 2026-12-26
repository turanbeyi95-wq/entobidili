import sys

# Türk alfabesinin 29 harfi + q, w, x; büyük harf → küçük harf eşlemesi Türkçe kurala göre (I → ı, İ → i).
BUYUK = "ABCÇDEFGĞHIİJKLMNOÖPQRSŞTUÜVWXYZ"
KUCUK = "abcçdefgğhıijklmnoöpqrsştuüvwxyz"
KUCULT = dict(zip(BUYUK, KUCUK))
KUCULT.update({c: c for c in KUCUK})

sayi = 0
for satir in sys.stdin:
    satir = satir.rstrip("\r\n")
    temiz = "".join(KUCULT[c] for c in satir if c in KUCULT)
    if not temiz:
        print("harf yok")
    elif temiz == temiz[::-1]:
        sayi += 1
        print(f"evet: {temiz}")
    else:
        print(f"hayır: {temiz}")
print(f"palindrom sayısı: {sayi}")
