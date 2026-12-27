# Öneri 036 — Kesin para: `12.50<TL>`

Durum: **uygulandı** (27.12.2026) · Dayanak: ürün kararı (31.10.2026, TASARIM §0); 5083 sayılı kanun, madde 2 (mevzuat.gov.tr)

```entobi
sabit fiyat = 1249.90<TL>            // para
sabit ara = fiyat * 3                // 3749.70 TL, kesin
sabit indirim = ara.çarp(0.15)       // 562.46 TL, yuvarlama burada ve bir kez
sabit ödenecek = ara - indirim
sabit matrah = ödenecek.böl(1.2)     // KDV'siz tutar
yaz(ödenecek, ödenecek - matrah)     // KDV: ikisinin toplamı her zaman ödenecek
yaz(100<TL>.paylaştır(3))            // [33.34 TL, 33.33 TL, 33.33 TL]
```

## Sorun (ölçüldü)

`ondalık` kuruşu kesin tutmaz. 0,01–1000,00 lira arası tutarlarda `yuvarla(tutar * oran, 2)` ile kesin sonucun ayrıştığı durumlar:

| Hesap | Deneme | Yanlış kuruş |
|---|---:|---:|
| %5, %15, %35 indirim | 300.000 | 3.425 |
| %1, %10, %20 KDV | 300.000 | 225 |

Kuruşu `tam`da tutmak toplamı düzeltir, ama tutarla adet aynı tip olur ve yuvarlama yine elle yazılır.

## Kural

1. **`para` bir kuruş sayısıdır**, 64 bit; en çok ±92 katrilyon lira. Sığmazsa program durur, sessizce sarmaz.
2. `12.50<TL>` para sabitidir. Kuruştan küçük parça derlenmez (`0.125<TL>`). Sayıdan para: `n * 1<TL>`, kuruştan para: `n * 0.01<TL>`.
3. **Kesin olan işleçle yazılır:** `para ± para`, `-para`, `para * tam`, `para % para`, karşılaştırma.
4. `para / para` orandır: `ondalık`.
5. **Kesin olmayan adıyla yazılır:** `x.çarp(oran)`, `x.böl(oran)`. Sonuç gerçek değere en yakın kuruştur, yarım kuruş yukarı (eksi tutarda aşağı) tamamlanır. Tek yuvarlama yapılır. `para * 0.2` ve `para / 3` derlenmez (T135); ileti iki yolu da gösterir.
6. `x.paylaştır(n)` ve `x.paylaştır([70, 30])` parçalara böler: parçaların toplamı **her zaman** `x`tir, her parça tam payından bir kuruştan az ayrılır. Artan kuruşlar en çok kesri kalana, eşitlikte önce gelene verilir.
7. `x.kuruş()` → `tam`; `x.mutlak()`; `x.yerelBiçim()` → `1.249,90 TL`; `x.metin()` → `1249.90 TL`. Metinden: `"1249,90".para()` (SayıHatası). Dizide `toplam`, `enBüyük`, `enKüçük`, `sırala`; harita anahtarı olur; `Kaydedilebilir`dir.

### Sözleşme

    çarp(k, r):  ister  r sonlu                sağlar |sonuç − k·R| ≤ ½ kuruş, tam yarımda sıfırdan uzak
    böl(k, r):   ister  r sonlu, r ≠ 0         sağlar |sonuç − k/R| ≤ ½ kuruş, aynı
    paylaştır:   ister  ağırlık ≥ 0, toplamı > 0   sağlar toplam(sonuç) = k, |parçaᵢ − k·wᵢ/W| < 1 kuruş, wᵢ = 0 ise parça 0
    R = r'nin 15 anlamlı basamağa yuvarlanmışı

**Neden 15 basamak:** `0.3` ikilide 0.299999999999999988'dir; olduğu gibi çarpılsa 0,15 liranın onda üçü 4 kuruş çıkar, doğrusu 4,5 → 5. En çok 15 basamaklı her sayı `ondalık`tan aynen geri okunur. Hesapla bulunan oranda da (`1 - 0.9`) sondaki gürültü düşer: 299.008 denemede yanlış kuruş, ikili değerle 11.699, yazılan en kısa biçimle 4.755, 15 basamakla 235.

## Kararlar

**Yuvarlama yazıldığı yerde ve bir kez.** Kanun yarım kuruşu "sonuçlarında ve ödeme aşamalarında" tamamlatır, ara işlemde değil. Tersi örnekler: SQL Server `money` ara sonucu dört basamakta keser; her çarpımda sessizce yuvarlayan kitaplıklarda sonucun sırası önem kazanır ve bu kodda görünmez. Joda-Money de çarpmada yuvarlamayı yazdırır.

**Yarım yukarı, banker yuvarlaması değil.** Kanun böyledir. Yuvarlama biçimi seçeneği yok: ihtiyaç ölçülünce eklenir.

**Basamak sayısı değerde taşınmaz.** Java'da `2.0` ile `2.00` eşit değildir, `1/3` program durdurur. Burada bir tutarın tek yazımı vardır.

**Para birimi `TL`dir.** `para` lira demektir; başka para birimi eklenirse `para<USD>` ayrı tip olur, bu programlar değişmez. Kur çevrimi bugün: `1<TL>.çarp(dolar * kur)`.

**Yazılışı ölçü birimiyle aynıdır** (öneri 032): `5<kg>`, `5<TL>`. `TL` birimlerle birleşmez (`TL/kg` yok): birim fiyat kuruştan küçük olabilir, kesin tutulamaz.

**Kayıtta sayı, ikili kayıtta metin.** JSON ve CSV'de `1249.90`; okurken kuruştan küçük parça hatadır. Metinden okurken ikiden çok kesir basamağı, sıfır da olsa, hatadır: `"1.250"` Türkçede bin iki yüz ellidir. Veritabanında `tam`dan ayrı saklanır: alanın tipi `tam`dan `para`ya değişirse eski sayı lira sanılmaz, hata verir.

## Bilinen sınırlar

- Birim fiyat dört basamaklıysa (elektrik, kur) `ondalık` kalır; tutara çevrilirken yuvarlanır.
- Çok işlemli oranda önce oranı kurun: `x.çarp(1.2 * 0.9)` bir kez, `x.çarp(1.2).çarp(0.9)` iki kez yuvarlar. Kesirde payı önce çarpın: `(x * 5).böl(6)`.
- `ortalama` yoktur (kesin değil): `d.toplam().böl(d.uzunluk())`.
