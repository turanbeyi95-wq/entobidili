# Aylık satış raporu

Bir mağazanın satış kayıtlarından aylık rapor çıkaran bir program yazın.

**Girdi:** Standart girdinin ilk satırı başlıktır; içeriğine bakılmadan atlanır. Sonraki her satır bir satıştır:
`tarih;müşteri;ürün;adet;birim fiyat`. Alanlar `;` ile ayrılır, her alanın başındaki ve sonundaki boşluklar atılır.
Satırlar 1'den numaralanır (başlık 1. satır). Boş ya da yalnız boşluktan oluşan satırlar atlanır ama numaralamada
sayılır. Müşteri ve ürün adları boş olmaz.

**Denetim:** Her satır bu sırayla denetlenir. İlk tutmayan kural için `satır N: ileti` yazılır, satır rapora katılmaz.
X, alanın kırpılmış yazımıdır.
1. Tam 5 alan olmalı: `alan sayısı yanlış`
2. Tarih `GG.AA.YYYY` biçiminde (gün ve ay iki, yıl dört rakam) geçerli bir takvim günü olmalı. Şubat artık yılda
   29 gündür; 4'e bölünen yıllar artıktır, 100'e bölünüp 400'e bölünmeyenler hariç: `geçersiz tarih 'X'`
3. Adet yalnız rakamlardan oluşmalı ve 1 ile 10000 arasında olmalı: `geçersiz adet 'X'`
4. Birim fiyat (TL) rakamlardan ve isteğe bağlı tek bir virgülden oluşur; virgülden önce en az bir, sonra bir ya da
   iki rakam bulunur (`12`, `12,5`, `0,99`); değeri 0'dan büyüktür: `geçersiz fiyat 'X'`

Satış tutarı = adet × birim fiyat.

**Çıktı:** Önce hatalı satırların iletileri, girdi sırasıyla. Sonra:
1. `aylar:` ve satışı olan her ay için eskiden yeniye `AyAdı YYYY: S satış, T TL` (S o ayın geçerli satır sayısı).
   Ay adları: Ocak, Şubat, Mart, Nisan, Mayıs, Haziran, Temmuz, Ağustos, Eylül, Ekim, Kasım, Aralık.
2. `müşteriler:` ve her müşteri için `ad: T TL`. Sıra Türk alfabesidir (a b c ç d e f g ğ h ı i j k l m n o ö p r
   s ş t u ü v y z): adlar büyük/küçük harf ayrımı gözetilmeden harf harf karşılaştırılır, boşluk her harften önce
   gelir, biri ötekinin başıysa kısa olan önce gelir.
3. `en çok satan ürün: ad (N adet)`: toplam adedi en büyük ürün; eşitlikte adı 2. maddedeki sıralamaya göre önce
   gelen. Geçerli satır yoksa `en çok satan ürün: yok`.
4. `genel toplam: T TL`
5. `geçerli satır: G, hatalı satır: H`

Müşteri ve ürün adları kırpılmış yazımlarıyla karşılaştırılır ve yazılır. Tutarlar Türkçe para biçimindedir:
binlik ayıracı nokta, ondalık ayıracı virgül, iki ondalık basamak (`1.234,50`).

Örnek girdi:
```
tarih;müşteri;ürün;adet;birim fiyat
05.01.2026;Cem Yılmaz;Kalem;10;12,50
17.01.2026;Çağla Demir;Defter;2;45
03.02.2026;Ayşe Kaya;Kalem;5;12,50
31.04.2026;Cem Yılmaz;Silgi;1;7,90
12.02.2026;Cem Yılmaz;Defter;1;45,5
20.12.2025;Ayşe Kaya;Ajanda;1;149,90
08.02.2026;Zeynep Ak;Silgi;0;7,90
```

Örnek çıktı:
```
satır 5: geçersiz tarih '31.04.2026'
satır 8: geçersiz adet '0'
aylar:
Aralık 2025: 1 satış, 149,90 TL
Ocak 2026: 2 satış, 215,00 TL
Şubat 2026: 2 satış, 108,00 TL
müşteriler:
Ayşe Kaya: 212,40 TL
Cem Yılmaz: 170,50 TL
Çağla Demir: 90,00 TL
en çok satan ürün: Kalem (15 adet)
genel toplam: 472,90 TL
geçerli satır: 5, hatalı satır: 2
```
