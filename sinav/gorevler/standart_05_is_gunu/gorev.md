# İş günüyle teslim tarihi

Bir kargo firması teslim tarihini iş günüyle verir. Standart girdinin her satırı iki türden biridir (parçalar tek
boşlukla ayrılır; boş satırlar atlanır):

- `tatil <tarih>`: o günü resmî tatil olarak kaydeder. Tatil satırı yalnız **kendisinden sonraki** siparişleri
  etkiler. Başarılı tatil satırı için çıktı yazılmaz.
- `<tarih> <n>`: `<tarih>` günü verilen ve `n` iş gününde teslim edilecek bir sipariş.

**İş günü:** Pazartesi–Cuma arasında olup tatil olarak kaydedilmemiş gün. Cumartesi ve Pazar iş günü değildir.
Teslim tarihi, sipariş gününden **sonraki** günlerden sayılarak `n`'inci iş günüdür (sipariş günü sayılmaz; sipariş
hafta sonu ya da tatil olabilir).

**Tarih yazımı:** ya `yyyy-aa-gg` (tireyle: yıl-ay-gün) ya da `gg.aa.yyyy` (noktayla: gün.ay.yıl). Parçalarda baştaki
sıfır yazılmayabilir (`2026-1-5` ve `5.1.2026` geçerlidir). Saat yazılmaz.

**Çıktı:** Her sipariş için bir satır:

```
<gg.aa.yyyy> <GÜN> + <n> iş günü → <gg> <AY> <yyyy> <GÜN> (<k> gün sonra)
```

İlk tarih sipariş günü, ikincisi teslim günüdür; `k`, iki tarih arasındaki takvim günü sayısıdır. Gün ve ay her
zaman iki basamaklı yazılır (`05`). Gün adları: Pazartesi, Salı, Çarşamba, Perşembe, Cuma, Cumartesi, Pazar. Ay
adları: Ocak, Şubat, Mart, Nisan, Mayıs, Haziran, Temmuz, Ağustos, Eylül, Ekim, Kasım, Aralık.

**Hatalar:** Hatalı satır için `<satır>: <neden>` yazılır (`<satır>`, girdideki satırın kendisi). Denetim sırası ve
nedenler:

1. Satır iki parça değilse: `satır biçimi hatalı`
2. Tarih üç tam sayı parçadan oluşmuyorsa (tire varsa tireyle, yoksa noktayla bölünür): `tarih biçimi hatalı`
3. Parçalar sayı ama takvimde öyle bir gün yoksa (ay 1–12 dışında, gün 1'den küçük ya da o ayın gün sayısından büyük;
   29 Şubat yalnız artık yılda vardır): `böyle bir tarih yok`
4. Siparişte `n` 1 ya da daha büyük bir tam sayı değilse: `gün sayısı hatalı`

Tatil satırında da 1–3 denetlenir.

Örnek girdi:
```
tatil 2026-10-29
28.10.2026 2
2026-10-30 3
2026-12-31 1
31.04.2026 2
2026/05/01 1
2026-11-02 0
```

Örnek çıktı:
```
28.10.2026 Çarşamba + 2 iş günü → 02 Kasım 2026 Pazartesi (5 gün sonra)
30.10.2026 Cuma + 3 iş günü → 04 Kasım 2026 Çarşamba (5 gün sonra)
31.12.2026 Perşembe + 1 iş günü → 01 Ocak 2027 Cuma (1 gün sonra)
31.04.2026 2: böyle bir tarih yok
2026/05/01 1: tarih biçimi hatalı
2026-11-02 0: gün sayısı hatalı
```
