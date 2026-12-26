# Sıralı liste kütüphanesi

Öğelerini her zaman küçükten büyüğe sıralı tutan genel bir liste kütüphanesini `moduller/sirali.ent` dosyasına
yazın. Ana program (`ana.ent`) hazırdır; onu siz yazmayacaksınız. Ana program kütüphaneyi `kullan "moduller/sirali"`
ile alır ve aynı listeyi hem tam sayılar hem metinler için kullanır. Yalnız `moduller/sirali.ent` dosyasını yazın.

Kütüphanenin dışa açması gerekenler:

- `SıralıListe<T>` yapısı. Öğeleri kendi içinde tutar; bu iç bilgi dışa açık olmamalı, liste yalnız `yeniListe()`
  ile kurulur.
- `yeniListe<T>() -> SıralıListe<T>`: boş bir liste verir (tip, sonucun beklendiği yerden çıkarılır; ana programa
  bakın).
- `SıralıListe<T>` yöntemleri. `T` tam sayı ya da metindir; öğeler `<` işleciyle karşılaştırılır (metinlerde Türk
  alfabesi sırası), eşitlik `==` ile denetlenir:
  - `ekle(öz, x: T)`: x'i sırayı bozmayacak yere ekler; eşit öğeler yan yana durur;
  - `sil(öz, x: T) -> mantık`: x'e eşit bir öğeyi listeden çıkarır; yoksa `yanlış` döndürür;
  - `uzunluk(öz) -> tam`: öğe sayısı;
  - `enKüçük(öz) -> T?` ve `enBüyük(öz) -> T?`: liste boşsa `yok`;
  - `küçükSayısı(öz, x: T) -> tam`: x'ten küçük öğelerin sayısı;
  - `ilkler(öz, n: tam) -> dizi<T>`: en küçük n öğe, sıralı; n öğe sayısından büyükse hepsi, n ≤ 0 ise boş dizi;
  - `hepsi(öz) -> dizi<T>`: bütün öğeler, sıralı.

`ilkler` ve `hepsi` yeni bir dizi döndürür: dönen dizi değiştirilirse liste etkilenmez.

Ana program:

```entobi
kullan "moduller/sirali"

değişken sayılar: sirali.SıralıListe<tam> = sirali.yeniListe()
değişken kelimeler: sirali.SıralıListe<metin> = sirali.yeniListe()

fonksiyon durum()
    yaz("sayılar: {sayılar.hepsi()} ({sayılar.uzunluk()}) en küçük {sayılar.enKüçük()}, en büyük {sayılar.enBüyük()}")
    yaz("kelimeler: {kelimeler.hepsi()} ({kelimeler.uzunluk()}) en küçük {kelimeler.enKüçük()}, en büyük {kelimeler.enBüyük()}")
son

döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    değişken p = satır.kırp().böl(" ")
    eşle p[0]
        "sayı" => sayılar.ekle(dene p[1].tam())
        "kelime" => kelimeler.ekle(p[1])
        "sil" =>
            eğer p[1] == "sayı" ise
                yaz("sil {p[2]}: {sayılar.sil(dene p[2].tam())}")
            yoksa
                yaz("sil {p[2]}: {kelimeler.sil(p[2])}")
            son
        "küçük" => yaz("küçük: {sayılar.küçükSayısı(dene p[1].tam())} {kelimeler.küçükSayısı(p[2])}")
        "ilk" =>
            değişken n = dene p[1].tam()
            yaz("ilk {n}: {sayılar.ilkler(n)} {kelimeler.ilkler(n)}")
        "değiştir" =>
            değişken d = sayılar.hepsi()
            d.ekle(-999)
            d.ters()
            değişken k = kelimeler.hepsi()
            k.temizle()
            değişken i = sayılar.ilkler(sayılar.uzunluk())
            i.temizle()
            yaz("kopyalar: {d.uzunluk()} {k.uzunluk()} {i.uzunluk()}")
        "durum" => durum()
        yoksa => yaz("bilinmeyen komut: {p[0]}")
    son
son
```

Örnek girdi:
```
sayı 5
sayı -2
kelime elma
sayı 9
kelime çay
kelime cam
sayı 5
durum
küçük 5 d
ilk 2
sil sayı 5
sil kelime armut
durum
```

Örnek çıktı:
```
sayılar: [-2, 5, 5, 9] (4) en küçük -2, en büyük 9
kelimeler: ["cam", "çay", "elma"] (3) en küçük cam, en büyük elma
küçük: 1 2
ilk 2: [-2, 5] ["cam", "çay"]
sil 5: doğru
sil armut: yanlış
sayılar: [-2, 5, 9] (3) en küçük -2, en büyük 9
kelimeler: ["cam", "çay", "elma"] (3) en küçük cam, en büyük elma
```
