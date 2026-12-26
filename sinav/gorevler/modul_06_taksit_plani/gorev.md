# Taksit planı

Bir mağaza satış tutarını taksitlere bölüyor. Taksit planını hesaplayan kütüphaneyi `moduller/taksit.ent` dosyasına
yazın; tarihler için standart kütüphanenin `zaman` modülünü kullanın. Ana program (`ana.ent`) hazırdır, kütüphaneyi
`kullan "moduller/taksit"` ile alır. Yalnız `moduller/taksit.ent` dosyasını yazın.

Kütüphanenin dışa açması gerekenler:

- `Taksit` yapısı, alanları dışa açık: `no: tam` (1'den başlar), `vade: zaman.Tarih`, `kuruş: tam`.
- `TaksitHatası` çeşidi, `HataTürü` arayüzünü uygular. Durumları ve `mesaj()` metinleri:
  - `Sayı(taksit: tam)`: `taksit sayısı 1 ile 36 arasında olmalı: 40`;
  - `Tutar(kuruş: tam)`: `tutar sıfırdan büyük olmalı: -5`.
- `plan(alış: zaman.Tarih, toplamKuruş: tam, taksitSayısı: tam) -> dizi<Taksit> fırlatır TaksitHatası`:
  - önce taksit sayısı (1 ile 36 arası, ikisi dahil), sonra tutar (sıfırdan büyük) denetlenir;
  - i. taksitin vadesi, alış tarihinden i ay sonraki aynı gündür; o ayda o gün yoksa ayın son günü alınır. Her
    vade alış tarihinden hesaplanır, bir öncekinden değil: 31 Ocak 2025 alışında vadeler 28 Şubat, 31 Mart,
    30 Nisan... olur. Bulunan gün Cumartesi ya da Pazarsa vade sonraki Pazartesidir;
  - her taksit `toplamKuruş / taksitSayısı` kuruştur (aşağı yuvarlanır); bölmeden kalan kuruşlar son taksite eklenir.
- `tl(kuruş: tam) -> metin`: kuruş tutarını Türkçe para biçiminde yazar: `123456` → `1.234,56 TL`, `5` → `0,05 TL`
  (binlik ayracı nokta, kuruş ayracı virgül, kuruş her zaman iki basamak).

Ana program:

```entobi
kullan standart/zaman
kullan "moduller/taksit"

// Satır: "gg.aa.yyyy toplamKuruş taksitSayısı"
fonksiyon işle(satır: metin) -> metin fırlatır Hata
    değişken p = satır.kırp().böl(" ")
    eğer p.uzunluk() != 3 ise
        fırlat "satır üç parçalı olmalı"
    son
    değişken alış = dene zaman.tarihÇözümle(p[0])
    değişken liste = taksit.plan(alış, dene p[1].tam(), dene p[2].tam()) yakala h
        taksit.TaksitHatası.Sayı(n) => döndür "{n} taksit yapılamaz: " + h.mesaj()
        taksit.TaksitHatası.Tutar(k) => döndür "{k} kuruş bölünemez: " + h.mesaj()
    son
    değişken çıktı = "{alış.biçimle("gg.aa.yyyy GÜN")}: {liste.uzunluk()} taksit"
    her t liste içinde
        çıktı += "\n  {t.no}. {t.vade.biçimle("gg.aa.yyyy GÜN")} {taksit.tl(t.kuruş)}"
    son
    döndür çıktı
son

döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    değişken s = işle(satır) yakala h
        zaman.TarihHatası(t) => "tarih: " + t.mesaj()
        SayıHatası(_) => "sayı hatası"
        yoksa => "hata: " + h.mesaj()
    son
    yaz(s)
son
```

Örnek girdi:
```
31.01.2024 100000 3
15.03.2026 12999 1
01.01.2026 0 2
10.10.2026 5000 40
```

Örnek çıktı:
```
31.01.2024 Çarşamba: 3 taksit
  1. 29.02.2024 Perşembe 333,33 TL
  2. 01.04.2024 Pazartesi 333,33 TL
  3. 30.04.2024 Salı 333,34 TL
15.03.2026 Pazar: 1 taksit
  1. 15.04.2026 Çarşamba 129,99 TL
0 kuruş bölünemez: tutar sıfırdan büyük olmalı: 0
40 taksit yapılamaz: taksit sayısı 1 ile 36 arasında olmalı: 40
```
