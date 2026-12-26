# Alışveriş sepeti

Bir alışveriş sepetini komutlarla yöneten, iki dosyadan oluşan bir program yazın:

- `moduller/sepet.ent`: sepet kütüphanesi;
- `ana.ent`: komutları standart girdiden okuyup sepete uygulayan program (`entobi ana.ent` ile çalıştırılır).

Dosya adları tam olarak bunlar olmalıdır.

**Kütüphanenin dışa açması gerekenler** (sepet işlemlerini `Sepet`'in yöntemleri olarak siz tasarlayın):

- `Sepet` yapısı. Kalemleri kendi içinde tutar; bu iç bilgi dışa açık olmamalı, sepet yalnız `yeniSepet()` ile kurulur.
- `yeniSepet() -> Sepet`: boş bir sepet verir.
- `tl(tutar: ondalık) -> metin`: tutarı Türkçe para biçiminde yazar: iki basamağa yarım yukarı yuvarlanır, binlik
  ayracı nokta, ondalık ayracı virgül, sonunda ` TL` (`1234.5` → `1.234,50 TL`, `0.125` → `0,13 TL`).

**Sepet kuralları:** her kalemin ürün adı, adedi ve birim fiyatı vardır; kalemler eklenme sırasıyla tutulur. Sepette
olmayan ürün sona eklenir; olan ürünün adedi artar, birim fiyatı değişmez (ilk eklemedeki fiyat geçerlidir). Kalem
tutarı adet × birim fiyattır; ara toplam kalem tutarlarının toplamıdır. Kargo, ara toplam 500'den küçükse 49,90,
değilse 0'dır. Tutarlar yalnız yazılırken yuvarlanır; toplamlar yuvarlanmamış değerlerle hesaplanır.

**Girdi:** Her satırda bir komut; parçalar tek boşlukla ayrılır, satır başı/sonu boşlukları önemsizdir, boş satırlar
atlanır. Girdi dosya sonunda biter.

- `ekle ürün adet fiyat`: adet pozitif bir tam sayı, fiyat eksi olmayan bir ondalık sayıdır (ayraç nokta ya da
  virgül olabilir: `12.5`, `12,50`). Sayıların başında `+` işareti bulunabilir (`+2` ikidir). Başarılıysa çıktı yoktur.
- `sil ürün`: ürünü sepetten çıkarır; ürün sepette yoksa `sepette yok: ürün` yazılır, varsa çıktı yoktur.
- `göster`: sepet boşsa `sepet boş` yazılır. Değilse önce her kalem için eklenme sırasıyla
  `ürün: adet x birim fiyat = tutar`, ardından sırayla `ara toplam: ...`, `kargo: ...` (kargo 0 ise
  `kargo: ücretsiz`) ve `ödenecek: ...` (ara toplam + kargo) satırları yazılır; bütün tutarlar `tl` biçimindedir.

Komut adları yalnız yukarıdaki gibi küçük harfle tanınır. Parça sayısı uymayan, sayıları geçersiz olan ya da
bilinmeyen her komut için `geçersiz komut: ...` yazılır (`...` yerine satırın baş ve son boşlukları atılmış hali
gelir); sepet değişmez.

Örnek girdi:
```
ekle elma 3 12,50
ekle süt 2 34.9
ekle elma 1 99
göster
sil armut
ekle ekmek iki 10
sil süt
göster
```

Örnek çıktı:
```
elma: 4 x 12,50 TL = 50,00 TL
süt: 2 x 34,90 TL = 69,80 TL
ara toplam: 119,80 TL
kargo: 49,90 TL
ödenecek: 169,70 TL
sepette yok: armut
geçersiz komut: ekle ekmek iki 10
elma: 4 x 12,50 TL = 50,00 TL
ara toplam: 50,00 TL
kargo: 49,90 TL
ödenecek: 99,90 TL
```
