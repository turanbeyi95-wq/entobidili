# Öneri 019 — Sıkıştırma: `standart/sıkıştırma`

Durum: **uygulandı** (26.12.2026) · Dayanak: kütüphane sırası 4 (TASARIM), K2, K15 · Hakem: Python `zlib`, `gzip`, `zipfile`

## Sorun

`.zip`, `.gz` ve `.png` dosyaları, web yanıtları ve kayıt yedekleri aynı yöntemle (DEFLATE) sıkıştırılır. Entobi bunların hiçbirini açamıyor; hesap tablosu dosyası (`.xlsx`) bile bir zip'tir.

## Karar

```
kullan standart/sıkıştırma

değişken küçük = sıkıştırma.gzip(dene dosyaBaytOku("kayıt.log"))
değişken geri = dene sıkıştırma.gzipAç(küçük)

dene dosyaBaytYaz("yedek.zip", sıkıştırma.zip(["notlar/bugün.txt": "merhaba".baytlar(), "a.csv": b]))
her ad, veri dene sıkıştırma.zipAç(dene dosyaBaytOku("yedek.zip")) içinde
    yaz(ad, veri.uzunluk())
son
```

| Ad | Verdiği |
|---|---|
| `gzip(veri)`, `gzipAç(veri, enÇok)` | `.gz` dosyası; art arda eklenmiş parçalar da açılır |
| `zlib(veri)`, `zlibAç(veri, enÇok)` | png ve ağ protokollerindeki sarma |
| `ham(veri)`, `hamAç(veri, enÇok)` | sarmasız DEFLATE |
| `zip(dosyalar)`, `zipAç(veri, enÇok)` | ad → içerik haritası; klasörler adın içindedir (`"a/b.txt"`) |

1. **Tek düzey vardır.** Hız ile boy arasında zlib'in varsayılanına yakın bir denge; ayar düğmesi eklemek kolay, kaldırmak zordur.
2. **`enÇok` açılan verinin üst sınırıdır** (varsayılan 1 GB). 10 KB'lık bir dosya 10 MB'a açılabilir; dışarıdan gelen dosya belleği bitirmesin. Aşılınca hata verir. Yer, başlıkta yazan boya
   göre değil açıldıkça ayrılır.
3. **Denetim sonuna kadardır:** gzip'te CRC-32 ve boy, zlib'te Adler-32, zip'te CRC-32 ve boy tutmazsa veri verilmez. Yarım dosya hatadır.
4. **Zip adları güvenlidir:** `..`, mutlak yol, ters bölü ve yinelenen ad `BozukVeri`dir; açtığı adı dosya yolu yapan program klasörünün dışına yazamaz. UTF-8 olmayan ad, parolalı ve başka
   yöntemle sıkıştırılmış girdi açıkça söylenerek reddedilir (`Desteklenmiyor`).
5. Aynı girdi her zaman aynı baytları verir: gzip ve zip'e saat yazılmaz.

Hata: `çeşit SıkıştırmaHatası genişler`: `BozukVeri(açıklama)`, `ÇokBüyük(enÇok)`, `Desteklenmiyor(açıklama)`.

## Uygulama

- Açma: Huffman kodları 10 bitlik ilk çizelge + taşanlar için sayma yöntemiyle; bit deposu 64 bit. Eksik ya da fazla kodlu ağaç RFC 1951'in izin verdiği tek durum (tek uzaklık kodu) dışında hatadır.
- Sıkıştırma: 32 KB pencere, üç baytlık öbeklerin zinciri, bir adım ileriye bakan eşleme (her yerde en çok 32 aday denenir); her blokta düz, sabit ve değişken kodun en kısası seçilir. Kod uzunluğu sınırı
  (15 ve 7 bit) paket birleştirme ile en iyi biçimde bulunur.

## Kabul

- Bizim sıkıştırdığımızı Python, Python'un her düzeyde sıkıştırdığını biz açarız; bayt bayt aynı, sanal makine = yerel.
- Rastgele bozulan verinin sonucu Python'unkiyle aynıdır (ya aynı veri ya hata); çökmez, sınırı aşan bellek istemez.
- Boy, zlib'in varsayılan düzeyinden en çok %3 büyük (metin, kod, ikili dosyada ayrı ayrı).
- Yerelde açma en az 100 MB/sn, sıkıştırma en az 15 MB/sn. Bilinçli hataların en az %90'ı yakalanır.

## Dışarıda bırakılanlar

Parça parça (akış) sıkıştırma: dosya ve ağ istemcisi isteyince eklenir. Şifreli zip: eski yöntemi kırılmıştır, `standart/şifre` kullanılır. 4 GB'ı aşan zip (zip64).

## Sonuç

- Doğruluk: `sikistirma_bulanik.py` ile 60 binden çok vaka (iki yönde, yarısı bozulmuş veri; zip dahil), sanal makine = yerel = Python, 0 fark.
- Boy, zlib'in varsayılan düzeyine göre: metin %0,0, kaynak kod +%1,6, işlemci kodu −%1,1, tablo −%6,0; rastgele veriler toplamında ±%0,3. (Karşılaştırılan zlib-ng 1.3.1; tek dosyada sürümler arası fark %6'yı bulur.)
- **Hız hedefinin altında:** başka işlerle dolu bir makinede açma 52–88 MB/sn, sıkıştırma 10–18 MB/sn ölçüldü (aynı anda zlib-ng 370–510 ve 46–51). Yöntemden çok derleyiciden: hata yolları ve çağrılar döngünün
  içinde kaldığı için bit deposu yazmaçta tutulamıyor. Derleyicinin yaşam aralığını bölmesi (ACIK_ISLER) buna da yarar; dilimin ikinci sınır denetimi (öneri 009, §6) güvenlik için kalır.
- 128 aday denemek çıktıyı yalnız %1 küçültüp süreyi bir buçuk katına çıkarıyordu; 32'ye indirildi. Kısa veride karma tablosu küçüktür: 30 baytlık çağrı 155 yerine 54 µs.
- Bilinçli hatalar: 90 hatanın 14'ü yanlış sonuç vermez (kullanılmayan başlangıç değeri, birkaç baytlık boy, süre). Kalan 76'nın 69'u ilk turda, 5'i eklenen testlerle (kesin boylar, `enÇok: 0`, zip64)
  yakalandı; 2'sinin durduğu denetimler gereksiz çıktı ve silindi.

Kaynaklar: RFC 1950 (zlib), RFC 1951 (DEFLATE), RFC 1952 (gzip), PKWARE APPNOTE 6.3 (zip).
