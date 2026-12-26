# Sıra numarasıyla liste düzenleyici

Bir metin listesini satır satır gelen komutlarla düzenleyen bir program yazın. Liste başta boştur. Öğelerin
**sırası 1'den başlar**: ilk öğe 1, son öğe uzunluk numaralıdır.

Standart girdinin her satırı bir komuttur; girdi dosya sonuna kadar okunur. Satırın başındaki ve sonundaki
boşluklar atılır, boş kalan satır atlanır. Komut sözcüğü satırın ilk boşluğa kadar olan kısmıdır.

- `ekle METİN`: METİN'i listenin sonuna ekler.
- `araya SIRA METİN`: METİN'i SIRA numaralı yere koyar (SIRA 1 ile uzunluk + 1 arasında olabilir).
- `değiştir SIRA METİN`: SIRA numaralı öğeyi METİN yapar.
- `sil SIRA`: SIRA numaralı öğeyi çıkarır.
- `taşı SIRA1 SIRA2`: SIRA1'deki öğeyi çıkarır, sonra kalan listede SIRA2 numaralı yere koyar.
- `göster SIRA`: `k. öğe: METİN` yazar (k sıranın sayı değeri).
- `yaz`: öğeleri aralarına ` | ` koyarak `liste: elma | armut` biçiminde yazar; liste boşsa `liste: (boş)`.

`ekle`'de METİN ilk boşluktan sonraki her şeydir; `araya` ve `değiştir`'de ikinci boşluğa kadar olan kısım SIRA,
ondan sonraki her şey METİN'dir. METİN boşluk içerebilir. `sil`, `göster`, `taşı` ve `yaz` tek boşluğa göre
parçalanır ve parça sayısı tam olarak 2, 2, 3 ve 1 olmalıdır (girdide art arda boşluk yalnız METİN içinde geçer).

**Hatalar.** Hatalı komut listeyi değiştirmez ve `n. satır: açıklama` yazar (n, boş satırlar dahil 1'den başlayan
satır numarası). Denetimler bu sırayla yapılır:

1. Bilinmeyen komut sözcüğü: `bilinmeyen komut: "SÖZCÜK"`.
2. Parça eksik ya da fazlaysa (METİN gereken komutta METİN yoksa da): `biçim hatası`.
3. Her SIRA için, yazıldığı sırayla: isteğe bağlı `+`/`-` işareti ve rakamlardan oluşmuyorsa
   `sıra sayı değil: "SIRA"`; sayıysa ama izin verilen aralıkta değilse (64 bite sığmayan sayılar dahil)
   `sıra dışı: "SIRA" (uzunluk U)`. Tırnak içine SIRA'nın yazıldığı metin, U'ya komuttan önceki uzunluk yazılır.
   `taşı`'da iki sıra da 1 ile uzunluk arasında olmalıdır.

En sona `hatalı satır: h, öğe sayısı: u` yazın. Program her girdide hatasız bitmelidir.

Örnek girdi:
```
ekle elma
ekle armut
araya 1 kara üzüm
göster 3
sil 0
taşı 1 3
yaz
değiştir 4 kiraz
göster iki
silgi 2
```

Örnek çıktı:
```
3. öğe: armut
5. satır: sıra dışı: "0" (uzunluk 3)
liste: elma | armut | kara üzüm
8. satır: sıra dışı: "4" (uzunluk 3)
9. satır: sıra sayı değil: "iki"
10. satır: bilinmeyen komut: "silgi"
hatalı satır: 4, öğe sayısı: 3
```
