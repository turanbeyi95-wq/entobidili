# Ay takvimi

Standart girdinin her satırında bir yıl ve bir ay vardır: tek boşlukla ayrılmış iki tam sayı (`2026 2`). Boş ya da
yalnız boşluktan oluşan satırlar atlanır. Her satır için o ayın duvar takvimini yazın.

Takvim bloğu:

1. Başlık: `<ay adı> <yıl>` (yıl başına sıfır eklenmeden: `Ocak 1`, `Şubat 2026`). Ay adları: Ocak, Şubat, Mart,
   Nisan, Mayıs, Haziran, Temmuz, Ağustos, Eylül, Ekim, Kasım, Aralık.
2. Gün başlıkları: `Pt Sa Ça Pe Cu Ct Pz` (hafta Pazartesi başlar).
3. Haftalar: her hafta bir satır. Her gün iki harf genişliğinde sağa yaslı yazılır (`" 1"`, `"10"`), günler arasında
   tek boşluk vardır. İlk haftada ayın ilk gününden önceki günlerin yeri iki boşlukla doldurulur; böylece her gün
   kendi gün başlığının altına düşer. Son hafta ayın son gününde biter.
4. Özet: `<gün sayısı> gün, artık yıl` ya da `<gün sayısı> gün, artık yıl değil`.

Artık yıl: 4'e bölünen yıllar artıktır; ancak 100'e bölünüp 400'e bölünmeyenler artık değildir (1900 değil, 2000
artık). Bugünkü takvim kuralları bütün yıllara uygulanır (1582 öncesi dahil).

Satır geçerli değilse (tam iki parça değilse, parçalardan biri tam sayı değilse, yıl 1–9999 ya da ay 1–12 dışındaysa)
takvim yerine tek satır `geçersiz satır: <satır>` yazın (`<satır>` girdideki satırın kendisi).

Her bloğun (takvim ya da hata satırı) ardından bir boş satır yazın. Satır sonlarındaki boşluklar önemsizdir.

Örnek girdi:
```
2026 2
2024 2
2026 13
```

Örnek çıktı:
```
Şubat 2026
Pt Sa Ça Pe Cu Ct Pz
                   1
 2  3  4  5  6  7  8
 9 10 11 12 13 14 15
16 17 18 19 20 21 22
23 24 25 26 27 28
28 gün, artık yıl değil

Şubat 2024
Pt Sa Ça Pe Cu Ct Pz
          1  2  3  4
 5  6  7  8  9 10 11
12 13 14 15 16 17 18
19 20 21 22 23 24 25
26 27 28 29
29 gün, artık yıl

geçersiz satır: 2026 13
```
