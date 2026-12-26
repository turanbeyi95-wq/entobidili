# Metin tablosu

Satırları sütunlara hizalayıp metin tablosu yazan kütüphaneyi `moduller/tablo.ent` dosyasına yazın. Ana program
(`ana.ent`) hazırdır, kütüphaneyi `kullan "moduller/tablo"` ile alır; kendi yapılarını kütüphanenin arayüzüyle tabloya
satır yapar. Yalnız `moduller/tablo.ent` dosyasını yazın.

Kütüphanenin dışa açması gerekenler:

- `Satır` arayüzü: tek yöntemi `hücreler(öz) -> dizi<metin>` (satırın hücreleri, soldan sağa).
- `biçimle(başlıklar: dizi<metin>, satırlar: dizi<Satır>, ayraç: metin = " | ") -> metin`. Tablonun sütun sayısı
  başlık sayısıdır (en az bir başlık olur). Bir satır başlıktan az hücre verirse eksik hücreler boş metin sayılır;
  fazla hücreler atılır.
  - Bir sütunun genişliği, o sütundaki başlığın ve hücrelerin en uzununun harf sayısıdır.
  - Her hücre sütun genişliğine sağına boşluk eklenerek tamamlanır; bir satırın hücreleri `ayraç` ile birleştirilir.
  - Sonuç satırları: önce başlık satırı, sonra ayırıcı satır, sonra `satırlar` sırayla. Ayırıcı satır yalnız `-`
    harfinden oluşur; uzunluğu, genişliklerin toplamı + ayracın harf sayısı × (sütun sayısı − 1) kadardır.
  - Satırlar `\n` ile birleştirilir; sonda satır sonu yoktur. Satır sonundaki boşluklar önemsizdir (karşılaştırmada
    atılır).

Ana program:

```entobi
kullan "moduller/tablo"

yapı Ürün uygula tablo.Satır
    ad: metin
    adet: tam
    fiyat: ondalık

    fonksiyon hücreler(öz) -> dizi<metin>
        döndür [öz.ad, öz.adet.metin(), (öz.adet * öz.fiyat).yerelBiçim(2)]
    son
son

yapı Toplam uygula tablo.Satır
    adet: tam
    tutar: ondalık

    fonksiyon hücreler(öz) -> dizi<metin>
        döndür ["TOPLAM", öz.adet.metin(), öz.tutar.yerelBiçim(2)]
    son
son

yapı Açıklama uygula tablo.Satır
    yazı: metin

    fonksiyon hücreler(öz) -> dizi<metin>
        döndür [öz.yazı]
    son
son

değişken satırlar: dizi<tablo.Satır> = []
değişken toplamAdet = 0
değişken toplamTutar = 0.0
döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    değişken p = satır.kırp().böl(" ")
    eğer p.uzunluk() == 3 ise
        değişken adet = p[1].tam() yakala _ => 0
        değişken fiyat = p[2].ondalık() yakala _ => 0.0
        satırlar.ekle(Ürün(p[0], adet, fiyat))
        toplamAdet += adet
        toplamTutar += adet * fiyat
    yoksa
        satırlar.ekle(Açıklama(satır.kırp()))
    son
son
satırlar.ekle(Toplam(toplamAdet, toplamTutar))
yaz(tablo.biçimle(["ürün", "adet", "tutar"], satırlar))
yaz("")
yaz(tablo.biçimle(["ürün", "adet"], satırlar, ayraç: " :: "))
```

Örnek girdi:
```
çay 3 12,5
kahve 1 85
--- indirim yok ---
su 12 5
```

Örnek çıktı:
```
ürün                | adet | tutar
-----------------------------------
çay                 | 3    | 37,50
kahve               | 1    | 85,00
--- indirim yok --- |      |
su                  | 12   | 60,00
TOPLAM              | 16   | 182,50

ürün                :: adet
---------------------------
çay                 :: 3
kahve               :: 1
--- indirim yok --- ::
su                  :: 12
TOPLAM              :: 16
```
