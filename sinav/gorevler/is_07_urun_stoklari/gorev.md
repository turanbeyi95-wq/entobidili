# Ürün stokları

Bir dükkânın ürün kayıtları komutlarla güncelleniyor. Programınız komutları sırayla işler.

**Girdi:** Her satır bir komuttur; boş satırlar atlanır, girdi dosya sonunda biter. Kodlar ve adlar boşluk
içermez, sayılar tam sayıdır ve bütün ara sonuçlar 64 bitlik tam sayı sınırları içindedir.

- `ÜRÜN kod ad fiyat`: yeni bir ürün tanımlar; adedi 0'dır, fiyatı en az 1'dir. Bu kodla tanımlı bir ürün zaten
  varsa `zaten var kod` yazılır ve başka bir şey yapılmaz.
- `GİRİŞ kod n`: ürünün adedi n artar (n en az 1).
- `ÇIKIŞ kod n`: adet yetiyorsa n azalır; yetmiyorsa `yetersiz kod: istenen n, var a` yazılır (a o anki adet) ve
  adet değişmez.
- `ZAM kod y`: fiyat `fiyat * (100 + y) / 100` olur; bölmede kesir atılır. y -50 ile 100 arasındadır.
- `RAPOR`: önce `--- rapor` satırı; sonra ürünler tanımlandıkları sırayla, her biri için `kod ad adet x fiyat =
  tutar` (tutar = adet × fiyat); en sonda `toplam T` (bütün tutarların toplamı). Hiç ürün yoksa yalnız `--- rapor`
  ve `toplam 0` yazılır.

`GİRİŞ`, `ÇIKIŞ` ya da `ZAM` tanımlı olmayan bir kod için gelirse `bilinmeyen kod` yazılır. Çıktı biçimlerinde
`kod`, `ad`, `n`, `a`, `fiyat`, `tutar` ve `T` yerine o anki değerler yazılır (örnek: `bilinmeyen K3`).

Örnek girdi:
```
ÜRÜN K1 kalem 12
ÜRÜN K2 silgi 5
GİRİŞ K1 10
GİRİŞ K2 4
ÇIKIŞ K1 3
ÇIKIŞ K2 9
ZAM K1 25
ÜRÜN K1 defter 7
GİRİŞ K3 1

RAPOR
ÇIKIŞ K2 4
ZAM K2 -50
RAPOR
```

Örnek çıktı:
```
yetersiz K2: istenen 9, var 4
zaten var K1
bilinmeyen K3
--- rapor
K1 kalem 7 x 15 = 105
K2 silgi 4 x 5 = 20
toplam 125
--- rapor
K1 kalem 7 x 15 = 105
K2 silgi 0 x 2 = 0
toplam 105
```
