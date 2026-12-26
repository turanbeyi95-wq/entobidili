# Oyun karakterleri

Sıra tabanlı küçük bir dövüş oyununun kayıt defterini yazın.

**Karakter** şu bilgileri taşır (parantez içinde başlangıç değeri): ad, can (100), güç (10), zırh (0),
galibiyet (0).

**Girdi:** Standart girdinin her satırı bir komuttur; öğeler tek boşlukla ayrılır, öğe sayısı her zaman doğrudur.
Boş satırlar atlanır. Girdi dosya sonunda biter. Adlar boşluk içermez, büyük/küçük harf ayrımı vardır.

- `yarat ad [alan=değer ...]`: yeni karakter. Ek parçalar başlangıç değerini değiştirir; alan `can`, `güç` ya
  da `zırh` olabilir, değer eksi olmayan bir tam sayıdır (can en az 1). Aynı alan iki kez verilirse sonuncusu
  geçerlidir. Başarılıysa karakterin kaydı yazılır.
- `saldır A B`: A, B'ye saldırır. Hasar = A'nın gücü − B'nin zırhı, ama en az 1. B'nin canı hasar kadar azalır,
  0'ın altına inmez. `A → B: H hasar, kalan can C` yazılır. B'nin canı 0 olursa ayrıca `B yenildi` yazılır ve
  A'nın galibiyeti 1 artar. Canı 0 olan karakter **savaş dışıdır**: saldıramaz, ona saldırılamaz.
- `göster ad`: karakterin kaydını yazar.

**Hatalar** (satıra yazılır, hiçbir karakter değişmez):
- `yarat` için önce ad denetlenir: var olan ad `hata: 'ad' zaten var`; sonra alanlar: bilinmeyen alan (soldan
  ilki) `hata: bilinmeyen alan 'alan'` (karakter oluşmaz).
- `saldır` için denetim sırası: A ile B aynıysa `hata: kendine saldıramaz`; A yoksa `hata: 'A' yok`; B yoksa
  `hata: 'B' yok`; A savaş dışıysa `hata: 'A' savaş dışı`; B savaş dışıysa `hata: 'B' savaş dışı`.
- `göster` ile olmayan ad: `hata: 'ad' yok`.
- Başka komut: `hata: bilinmeyen komut 'komut'`.

**Kayıt biçimi:** `Karakter(ad: "Mert", can: 95, güç: 60, zırh: 5, galibiyet: 1)` (ad çift tırnak içinde).

Girdi bitince iki satır yazılır:
- `ayakta: A, B, ...` — canı 0'dan büyük karakterler, yaratılma sırasıyla; hiç yoksa `ayakta: -`.
- `en çok galibiyet: ad (n)` — en çok galibiyeti olan karakter; eşitlikte önce yaratılan. Hiç galibiyet yoksa
  `en çok galibiyet: -`.

Örnek girdi:
```
yarat Ayşe
yarat Mert güç=60 zırh=5
yarat Ayşe
saldır Ayşe Mert
saldır Mert Ayşe
yarat Ece can=30 hız=3
saldır Mert Mert
saldır Mert Ayşe
saldır Ayşe Mert
göster Mert
```

Örnek çıktı:
```
Karakter(ad: "Ayşe", can: 100, güç: 10, zırh: 0, galibiyet: 0)
Karakter(ad: "Mert", can: 100, güç: 60, zırh: 5, galibiyet: 0)
hata: 'Ayşe' zaten var
Ayşe → Mert: 5 hasar, kalan can 95
Mert → Ayşe: 60 hasar, kalan can 40
hata: bilinmeyen alan 'hız'
hata: kendine saldıramaz
Mert → Ayşe: 60 hasar, kalan can 0
Ayşe yenildi
hata: 'Ayşe' savaş dışı
Karakter(ad: "Mert", can: 95, güç: 60, zırh: 5, galibiyet: 1)
ayakta: Mert
en çok galibiyet: Mert (1)
```
