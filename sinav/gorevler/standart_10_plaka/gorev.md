# Plaka denetimi

Her satırda bir araç plakası yazımı vardır. Her satır için `geçerli: <düzgün yazım>` ya da `geçersiz` yazın.

Geçerli plaka, satırın bütünüdür (başında ya da sonunda boşluk bile olamaz) ve şu parçalardan oluşur:

- iki rakamlı il kodu; `00` geçersizdir, üst sınır 81'dir;
- en çok bir boşluk;
- 1 ile 3 arasında harf: yalnız `A`–`Z` ya da `a`–`z`;
- en çok bir boşluk;
- 2 ile 4 arasında rakam.

Düzgün yazım: il kodu, harfler (büyük harfle; `i` → `I`) ve rakamlar, aralarında birer boşlukla. Boşluk yalnız boşluk karakteridir (sekme değil).

Bu görevde metni harf harf gezmek yerine dilin kalıpla (desenle) arama kolaylığını kullanın.

Örnek girdi 1:
```
34ABC123
06 b 1234
34 ABCD 12
```

Örnek çıktı 1:
```
geçerli: 34 ABC 123
geçerli: 06 B 1234
geçersiz
```
