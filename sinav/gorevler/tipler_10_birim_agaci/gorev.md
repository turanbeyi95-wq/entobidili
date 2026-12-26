# Birim ağacı

Bir kurumun birimleri ağaç biçimindedir: her birimin en çok bir üst birimi vardır. Birimler ve çalışanlar komutlarla
ekleniyor; programınız komutları sırayla işler.

**Girdi:** Her satır bir komuttur; boş satırlar atlanır, girdi dosya sonunda biter. Adlar boşluk içermez, `-` değildir;
maaşlar ve bütün ara sonuçlar 64 bitlik tam sayı sınırları içindedir.

- `BİRİM ad üst`: yeni birim. `üst` `-` ise birim bir köktür; değilse daha önce tanımlanmış bir birimin adıdır ve
  yeni birim onun alt birimi olur. Birim adları birbirinden farklıdır.
- `KİŞİ ad birim maaş`: birime bir çalışan eklenir (birim tanımlıdır, maaş en az 1). Farklı çalışanların adları
  aynı olabilir.
- `ZAM birim y`: yalnız o birime doğrudan bağlı çalışanların (alt birimlerdekiler değil) maaşı `maaş * (100 + y) /
  100` olur; bölmede kesir atılır. y -50 ile 100 arasındadır.
- `TOPLAM birim`: birim ve bütün alt birimleri (her derinlikte) birlikte: `birim: n kişi, toplam T` (n çalışan
  sayısı, T maaşları toplamı).
- `AĞAÇ`: kökler tanımlandıkları sırayla; her birim için `ad (n)` (n birime doğrudan bağlı çalışan sayısı), hemen
  ardından alt birimleri tanımlandıkları sırayla aynı biçimde; her derinlik düzeyi satır başına iki boşluk ekler.

Bir birime alt birim ya da çalışan, birim başka bir birimin altına eklendikten sonra da eklenebilir; bütün
komutlar o anki duruma göre yanıtlanır.

Örnek girdi:
```
BİRİM Genel -
BİRİM Satış Genel
BİRİM Bölge Satış
KİŞİ ece Bölge 30000
KİŞİ can Satış 40000
BİRİM Arge Genel
KİŞİ ayşe Genel 90000
KİŞİ deniz Arge 50000
TOPLAM Satış
ZAM Bölge 10
TOPLAM Genel
AĞAÇ
```

Örnek çıktı:
```
Satış: 2 kişi, toplam 70000
Genel: 4 kişi, toplam 213000
Genel (1)
  Satış (1)
    Bölge (1)
  Arge (1)
```
