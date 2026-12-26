# Saat kaydırma

Bir saate dakika ekleyen ya da ondan dakika çıkaran bir hesaplayıcı yazın. Bir gün 1440 dakikadır; gün gece
yarısı `00:00`'da başlar, `23:59` son dakikasıdır.

**Girdi:** Her satırda tek boşlukla ayrılmış iki parça vardır: `SS:DD` biçiminde bir saat ve bir dakika miktarı k.
SS ve DD her zaman iki basamaklıdır (`07:05`). k bir tam sayıdır; önünde `+` ya da `-` işareti olabilir,
|k| ≤ 10¹². Boş ya da yalnız boşluktan oluşan satırlar atlanır. Girdi dosya sonunda biter.

**Çıktı:** Her girdi satırı için tek satır:

- Saat 23'ten ya da dakika 59'dan büyükse `geçersiz saat`.
- Yoksa saate k dakika eklenince (k eksiyse çıkarılınca) ulaşılan saat, `SS:DD` biçiminde (gerekirse başta
  sıfırla iki basamak). Ulaşılan an başka bir gündeyse saatten sonra bir boşluk ve parantez içinde gün farkı
  yazılır: sonraki günler için `(+1 gün)`, `(+2 gün)`…, önceki günler için `(-1 gün)`, `(-2 gün)`… Aynı
  gündeyse yalnız saat yazılır.

Örnek girdi:
```
23:30 +90
00:15 -30
12:00 2880
08:05 0
24:00 10
```

Örnek çıktı:
```
01:00 (+1 gün)
23:45 (-1 gün)
12:00 (+2 gün)
08:05
geçersiz saat
```
