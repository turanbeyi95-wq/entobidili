# Banka hesapları

Küçük bir bankanın hesap işlemleri komutlarla veriliyor. Programınız komutları sırayla işler.

**Girdi:** Her satır bir komuttur; boş satırlar atlanır, girdi dosya sonunda biter. Hesap adları boşluk içermez;
tutarlar en az 1, açılış bakiyesi en az 0 olan tam sayılardır ve bütün ara sonuçlar 64 bitlik sınırlar içindedir.

- `AÇ ad bakiye`: yeni hesap açar; işlem sayısı 0'dır. Bu adla açık bir hesap varsa `zaten açık: ad` yazılır ve
  başka bir şey yapılmaz.
- `YATIR ad t`: bakiye t artar.
- `ÇEK ad t`: bakiye yetiyorsa t azalır; yetmiyorsa `yetersiz bakiye: ad` yazılır, bakiye değişmez.
- `AKTAR kimden kime t`: iki ad birbirinden farklıdır. `kimden`in bakiyesi yetiyorsa t ondan alınıp `kime`ye
  eklenir; yetmiyorsa `yetersiz bakiye: kimden` yazılır ve iki hesap da değişmez.
- `FAİZ y`: her hesabın bakiyesine `bakiye * y / 100` eklenir (bölmede kesir atılır).
- `DÖKÜM`: önce `--- döküm`, sonra hesaplar açıldıkları sırayla `ad: bakiye (işlem n)`.

İşlem sayısı: başarılı her `YATIR` ve `ÇEK` o hesabın, başarılı her `AKTAR` iki hesabın da işlem sayısını 1 artırır.
`FAİZ` işlem sayılmaz.

Komuttaki bir hesap açık değilse `hesap yok: ad` yazılır ve komut yapılmaz. `AKTAR`da önce `kimden`, sonra `kime`
denetlenir; ilk bulunamayan yazılır.

Örnek girdi:
```
AÇ ayşe 100
AÇ can 50
YATIR ayşe 30
AKTAR ayşe can 80
ÇEK can 200
AÇ ayşe 5
FAİZ 10
AKTAR can deniz 1
DÖKÜM
ÇEK ayşe 55
DÖKÜM
```

Örnek çıktı:
```
yetersiz bakiye: can
zaten açık: ayşe
hesap yok: deniz
--- döküm
ayşe: 55 (işlem 2)
can: 143 (işlem 1)
--- döküm
ayşe: 0 (işlem 3)
can: 143 (işlem 1)
```
