# İki bölümlü fatura dökümü

Standart girdinin her satırı bir fatura kalemidir: `ÜRÜN;ADET;FİYAT`. Programınız girdiyi dosya sonuna kadar okusun,
önce geçerli kalemleri, sonra hatalı satırları ayrı bölümlerde yazsın. Program her girdide hatasız bitmelidir.

**Satırın çözümlenmesi.** Satırlar 1'den numaralanır (boş satırlar da sayılır). Satırın baş ve sonundaki boşluklar
atılır; boş kalan satır atlanır. Diğer satırlar `;` işaretine göre alanlara bölünür ve her alanın baş ve sonundaki
boşluklar atılır. Denetimler bu sırayla yapılır, ilk tutmayan denetim satırın hatasıdır:

1. Tam 3 alan olmalı; değilse `3 alan bekleniyordu, K alan var`.
2. Ürün adı boşsa `ürün adı boş`.
3. Adet boşsa `adet boş`. İsteğe bağlı `+`/`-` işareti ve rakamlardan oluşmuyorsa `adet tam sayı değil: "ADET"`.
   Tam sayıdır ama 1 ile 10000 arasında değilse (64 bite sığmayanlar dahil) `adet 1-10000 arasında değil: "ADET"`.
4. Fiyat boşsa `fiyat boş`. Fiyat ondalık bir sayıdır; ondalık ayıracı nokta ya da virgül olabilir (`2.5`, `12,50`,
   `+3`), binlik ayracı yoktur (`1.234,50` sayı değildir). Sayı değilse `fiyat sayı değil: "FİYAT"`; sıfırdan küçükse
   `fiyat negatif: "FİYAT"`. Girdideki geçerli fiyatlarda en çok 2 ondalık basamak bulunur; geçersiz fiyatlarda
   harf ya da fazladan ayraç vardır.

Tırnak içine alanın (boşlukları atılmış) metni yazılır. Geçerli kalemin tutarı `ADET × FİYAT`'tır.

**Çıktı.** Para tutarları Türkçe biçimde, iki ondalık basamakla yazılır: binlik ayracı nokta, ondalık ayracı
virgül (`1.234,50`, `25,00`, `0,07`).

```
kalemler:
  ÜRÜN: ADET x FİYAT = TUTAR
hatalı satırlar:
  N. satır: açıklama
toplam: TOPLAM (K kalem, H hatalı satır)
```

Kalemler ve hatalar girdideki sırayla yazılır; bölümü boş kalanın altına `  (yok)` yazılır. `TOPLAM` geçerli
kalemlerin tutarlarının toplamıdır. Satır başlarındaki iki boşluk çıktının parçasıdır.

Örnek girdi:
```
Defter;3;12,50
Kalem;10;2.5
;1;5
Silgi;iki;1,25
Silgi;2;
Cetvel;1;-4
Pergel;2
Boya kalemi;12;7,99
```

Örnek çıktı:
```
kalemler:
  Defter: 3 x 12,50 = 37,50
  Kalem: 10 x 2,50 = 25,00
  Boya kalemi: 12 x 7,99 = 95,88
hatalı satırlar:
  3. satır: ürün adı boş
  4. satır: adet tam sayı değil: "iki"
  5. satır: fiyat boş
  6. satır: fiyat negatif: "-4"
  7. satır: 3 alan bekleniyordu, 2 alan var
toplam: 158,38 (3 kalem, 5 hatalı satır)
```
