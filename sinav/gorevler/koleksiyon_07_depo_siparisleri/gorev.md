# Depo envanteri ve siparişler

Bir şirketin birkaç deposu var. Önce depoların stokları, sonra siparişler veriliyor.

**Girdi:** Satırlar şu biçimlerdedir (boş satırlar atlanır, girdi dosya sonunda biter):

- `DEPO ad`: yeni bir depo başlatır; sonraki ürün satırları bu depoya aittir. Depo adları birbirinden farklıdır.
- `ürün adet`: o anki depoya ürün ekler. Aynı ürün aynı depoda birden çok kez geçebilir, adetler toplanır. Adet eksi
  olabilir (sayım düzeltmesi). Ürün adı boşluk içermez; `DEPO` ya da `SİPARİŞ` değildir.
- `SİPARİŞ ürün adet` ya da `SİPARİŞ ürün adet tercih`: bir sipariş (adet en az 1). Siparişler bütün depo
  satırlarından sonra gelir; hiç sipariş olmayabilir.

İlk satır bir `DEPO` satırıdır. Bütün adetler ve toplamları 64 bitlik tam sayı sınırları içindedir.

**Kurallar:**

1. Depo satırları okunduktan sonra, siparişlerden önce, bir depoda toplam adedi 0 ya da eksi olan ürün o depodan
   çıkarılır.
2. Siparişler sırayla karşılanır. Depoların kullanılma sırası: `tercih` verilmişse ve bu adda bir depo varsa önce o
   depo, sonra diğerleri girdi sırasıyla; tercih yoksa ya da bilinmeyen bir adsa bütün depolar girdi sırasıyla. Her
   depodan, siparişin kalan miktarı ile o depodaki adedin küçüğü kadar alınır; sipariş tamamlanınca sonraki depolara
   bakılmaz. Adedi 0'a inen ürün o depodan çıkarılır.
3. Bir depodaki ürünlerin sırası, ürünün o depoda ilk geçtiği satırın sırasıdır.

**Çıktı:**

- Her sipariş için bir satır: `ürün adet: depo1 a1, depo2 a2`. Siparişe ürün veren her depo, kullanıldığı
  sırayla, verdiği miktarla yazılır. Sipariş tamamlanamadıysa sona `eksik k` eklenir; öncesinde depo varsa virgül
  ve boşlukla ayrılır (`zımba 9: Ankara 5, eksik 4`), hiçbir depo veremediyse yalnız o yazılır (`zımba 1: eksik 1`).
- Siparişlerden sonra, depolar girdi sırasıyla, her depo için bir satır: `ad: ürün=adet, ürün=adet` (deponun kalan
  ürünleri, kural 3'teki sırayla); depoda ürün kalmadıysa `ad: boş`.
- Son satır `toplam: ürün=adet, ... (genel G)`: her ürünün bütün depolarda kalan adetlerinin toplamı. Ürünler,
  depolar girdi sırasıyla ve her deponun ürünleri bir önceki maddedeki sırayla dolaşıldığında ilk görüldükleri sırayla
  yazılır. G, kalan bütün adetlerin toplamıdır. Hiç ürün kalmadıysa `toplam: boş (genel 0)`.

Örnek girdi:
```
DEPO Ankara
kalem 10
silgi 5
kalem 3
DEPO İzmir
silgi 2
defter 7
DEPO Bursa
kalem 4
silgi -2
defter 1
SİPARİŞ kalem 15 İzmir
SİPARİŞ silgi 9
SİPARİŞ defter 7 Bursa
SİPARİŞ cetvel 1
```

Örnek çıktı:
```
kalem 15: Ankara 13, Bursa 2
silgi 9: Ankara 5, İzmir 2, eksik 2
defter 7: Bursa 1, İzmir 6
cetvel 1: eksik 1
Ankara: boş
İzmir: defter=1
Bursa: kalem=2
toplam: defter=1, kalem=2 (genel 3)
```
