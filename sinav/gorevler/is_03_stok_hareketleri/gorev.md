# Stok hareketleri ve kritik stok uyarısı

Bir deponun hareket kayıtlarını işleyen bir program yazın.

**Girdi:** Standart girdinin her satırı bir kayıttır. Alanlar `;` ile ayrılır; her alanın başındaki ve sonundaki
boşluklar atılır. İlk alan kaydın türüdür:

- `ÜRÜN;kod;ad;kritik seviye`: yeni bir ürün tanımlar, stoğu 0'dır.
- `GİRİŞ;kod;adet`: stoğu artırır.
- `ÇIKIŞ;kod;adet`: stoğu azaltır.

Tür ve kod büyük/küçük harf duyarsızdır ve Türkçe kurallarla karşılaştırılır (`i` ↔ `İ`, `ı` ↔ `I`): `giriş`,
`Giriş`, `GİRİŞ` aynı türdür; `k-01` ile `K-01` aynı, `i-1` ile `I-1` farklı ürünlerdir. Kod çıktıda her zaman
Türkçe kurallarla büyük harfe çevrilmiş yazılır (`i-1` → `İ-1`). Kod ve ad boş olmaz, kod boşluk içermez.

Satırlar 1'den numaralanır. Boş ya da yalnız boşluktan oluşan satırlar atlanır ama numaralamada sayılır.

**Denetim:** Her satırda aşağıdakiler bu sırayla denetlenir. İlk tutmayan için `satır N: ileti` yazılır ve satırın
başka hiçbir etkisi olmaz:

1. Tür bu üçünden biri değilse: `bilinmeyen hareket 'X'` (X türün girdideki yazımı).
2. Alan sayısı tutmuyorsa (ÜRÜN için 4, GİRİŞ ve ÇIKIŞ için 3): `alan sayısı yanlış`.
3. ÜRÜN'de kritik seviye 0 ile 1000000 arasında (sınırlar dahil) bir tam sayı değilse:
   `geçersiz kritik seviye 'X'`. GİRİŞ ve ÇIKIŞ'ta adet 1 ile 1000000 arasında bir tam sayı değilse:
   `geçersiz adet 'X'`. X alanın kırpılmış yazımıdır.
4. ÜRÜN'de kod zaten tanımlıysa: `KOD zaten tanımlı`. GİRİŞ ve ÇIKIŞ'ta kod tanımlı değilse: `KOD tanımlı değil`.
5. ÇIKIŞ'ta adet mevcut stoktan büyükse: `KOD için yetersiz stok (istenen A, mevcut M)`.

**Kritik stok uyarısı:** Başarılı bir ÇIKIŞ stoğu kritik seviyenin üstünden kritik seviyeye ya da altına
indirirse hemen `uyarı: KOD kritik seviyede (kalan K, kritik S)` yazılır. Stok zaten kritik seviyede ya da
altındayken yapılan çıkış uyarı vermez. GİRİŞ ile stok yeniden kritik seviyenin üstüne çıkıp tekrar inerse yine
uyarı verilir.

**Çıktı:** Satır iletileri ve uyarılar girdi sırasıyla yazılır. Girdi bitince önce `stok durumu:` satırı, sonra
her ürün için tanımlanma sırasıyla `KOD ad: stok` yazılır; stok kritik seviyede ya da altındaysa satırın sonuna
` (kritik)` eklenir. Son satır `hatalı satır: H` olur (H, `satır N:` iletisi yazılan satırların sayısı).

Örnek girdi:
```
ÜRÜN;K-01;Kalem;5
ÜRÜN;K-02;Defter;3
giriş;k-01;10
GİRİŞ;K-02;4
ÇIKIŞ;K-01;4
çıkış;K-01;2
ÇIKIŞ;K-02;7
SAYIM;K-01;8
ÇIKIŞ;K-03;1
GİRİŞ;K-02;beş
ÇIKIŞ;K-02
```

Örnek çıktı:
```
uyarı: K-01 kritik seviyede (kalan 4, kritik 5)
satır 7: K-02 için yetersiz stok (istenen 7, mevcut 4)
satır 8: bilinmeyen hareket 'SAYIM'
satır 9: K-03 tanımlı değil
satır 10: geçersiz adet 'beş'
satır 11: alan sayısı yanlış
stok durumu:
K-01 Kalem: 4 (kritik)
K-02 Defter: 4
hatalı satır: 5
```
