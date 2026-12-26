# Genel seçme ve gruplama kütüphanesi

Her tipten dizi üzerinde çalışan seçme ve gruplama fonksiyonlarını `moduller/toplu.ent` dosyasına yazın. Ana
program (`ana.ent`) hazırdır ve kütüphaneyi `kullan "moduller/toplu"` ile alır; onu siz yazmayacaksınız. Yalnız
`moduller/toplu.ent` dosyasını yazın. Fonksiyonlar genel (tip parametreli) olmalıdır: ana program onları `Ürün`,
`metin` ve `tam` öğeli dizilerle çağırır.

Kütüphanenin dışa açması gereken fonksiyonlar:

- `enİyisi<T>(d: dizi<T>, dahaİyi: fonksiyon(T, T) -> mantık) -> T?`: dizinin en iyi öğesi. Dizi baştan sona
  dolaşılır; ilk öğe aday olur, sonra o anki aday `a` iken sıradaki öğe `x` için `dahaİyi(x, a)` doğruysa `x`
  yeni aday olur. Sonuç son adaydır; dizi boşsa `yok`.
- `ilkUyan<T>(d: dizi<T>, koşul: fonksiyon(T) -> mantık) -> T?`: `koşul` doğru olan ilk öğe; yoksa `yok`.
- `grupla<T>(d: dizi<T>, anahtar: fonksiyon(T) -> metin) -> harita<metin, dizi<T>>`: öğeleri `anahtar`
  değerlerine göre gruplar. Haritanın anahtarları ilk görüldükleri sırayla, her gruptaki öğeler dizideki
  sırayla bulunur.

Ana program:

```entobi
kullan "moduller/toplu"

yapı Ürün
    ad: metin
    kategori: metin
    fiyat: ondalık
    puan: tam
son

fonksiyon dahaUcuz(a: Ürün, b: Ürün) -> mantık
    döndür a.fiyat < b.fiyat
son

değişken ürünler: dizi<Ürün> = []
döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    değişken p = satır.böl(";")
    ürünler.ekle(Ürün(p[0], p[1], dene p[2].ondalık(), dene p[3].tam()))
son

yaz("en ucuz: {toplu.enİyisi(ürünler, dahaUcuz)?.ad ?? "-"}")
değişken gruplar = toplu.grupla(ürünler, fonksiyon(ü: Ürün) -> metin
    döndür ü.kategori
son)
her kategori, grup gruplar içinde
    değişken beğenilen = toplu.enİyisi(grup, fonksiyon(a: Ürün, b: Ürün) -> mantık
        döndür a.puan > b.puan
    son)
    yaz("{kategori}: {grup.uzunluk()} ürün, en beğenilen {beğenilen?.ad ?? "-"}")
son
değişken adlar = ürünler.dönüştür(fonksiyon(ü: Ürün) -> metin
    döndür ü.ad
son)
değişken uzun = toplu.enİyisi(adlar, fonksiyon(a: metin, b: metin) -> mantık
    döndür a.uzunluk() > b.uzunluk()
son)
yaz("en uzun ad: {uzun ?? "-"}")
değişken puanlar = ürünler.dönüştür(fonksiyon(ü: Ürün) -> tam
    döndür ü.puan
son)
yaz("ilk düşük puan: {toplu.ilkUyan(puanlar, fonksiyon(p: tam) -> mantık
    döndür p < 3
son)}")
değişken pahalı = toplu.ilkUyan(ürünler, fonksiyon(ü: Ürün) -> mantık
    döndür ü.fiyat >= 1000
son)
yaz("ilk pahalı: {pahalı?.ad ?? "-"} {pahalı?.fiyat}")
```

Örnek girdi:
```
Kalem;kırtasiye;12.5;4
Defter;kırtasiye;30;5
Çanta;aksesuar;450;3
Silgi;kırtasiye;7.25;5
Şemsiye;aksesuar;199.9;2
Telefon;elektronik;15000;4
```

Örnek çıktı:
```
en ucuz: Silgi
kırtasiye: 3 ürün, en beğenilen Defter
aksesuar: 2 ürün, en beğenilen Çanta
elektronik: 1 ürün, en beğenilen Telefon
en uzun ad: Şemsiye
ilk düşük puan: 2
ilk pahalı: Telefon 15000.0
```
