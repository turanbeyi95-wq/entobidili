# Genel yığın kütüphanesi

Her tipten öğe tutabilen bir yığın (son giren ilk çıkar) kütüphanesini `moduller/yigin.ent` dosyasına yazın.
Ana program (`ana.ent`) hazırdır ve kütüphaneyi `kullan "moduller/yigin"` ile alır; onu siz yazmayacaksınız.
Yalnız `moduller/yigin.ent` dosyasını yazın. Ana program yığını hem kendi `Açılış` yapısıyla hem `metin` ile
kullanır.

Kütüphanenin dışa açması gerekenler:

- `Yığın<T>` yapısı. Öğeleri kendi içinde tutar; bu iç alan dışa açık olmamalı, yığın yalnız aşağıdaki iki
  fonksiyonla kurulur.
- `yeniYığın<T>() -> Yığın<T>`: boş bir yığın.
- `dizidenYığın<T>(d: dizi<T>) -> Yığın<T>`: `d`'nin öğeleri baştan sona sırayla itilmiş bir yığın (son öğe en
  üstte). Verilen dizi değişmemeli; yığın üzerindeki işlemler de o diziyi etkilememelidir.
- `Yığın` yöntemleri:
  - `it(öz, x: T)`: öğeyi en üste koyar.
  - `çek(öz) -> T?`: en üstteki öğeyi yığından çıkarıp döndürür; yığın boşsa `yok`.
  - `üst(öz) -> T?`: en üstteki öğeyi çıkarmadan döndürür; yığın boşsa `yok`.
  - `boyut(öz) -> tam`: öğe sayısı.
  - `boşMu(öz) -> mantık`.

Ana program:

```entobi
kullan "moduller/yigin"

yapı Açılış
    harf: metin
    konum: tam
son

fonksiyon kapanışı(açılış: metin) -> metin
    eşle açılış
        "(" => döndür ")"
        "[" => döndür "]"
        yoksa => döndür "\}"
    son
son

fonksiyon denetle(m: metin) -> metin
    değişken açıklar: yigin.Yığın<Açılış> = yigin.yeniYığın()
    değişken enDerin = 0
    her i, h m.harfler() içinde
        eğer h == "(" veya h == "[" veya h == "\{" ise
            açıklar.it(Açılış(h, i + 1))
            enDerin = enBüyük(enDerin, açıklar.boyut())
        yoksa eğer h == ")" veya h == "]" veya h == "\}" ise
            değişken a = açıklar.çek()
            eğer a == yok ise
                döndür "hata: {i + 1}. harfte beklenmeyen '{h}'"
            son
            eğer kapanışı(a.harf) != h ise
                döndür "hata: {i + 1}. harfte '{kapanışı(a.harf)}' bekleniyordu, '{h}' bulundu"
            son
        son
    son
    değişken kalan = açıklar.üst()
    eğer kalan != yok ise
        döndür "hata: {kalan.konum}. harfteki '{kalan.harf}' kapanmadı ({açıklar.boyut()} açık)"
    son
    döndür "dengeli (en derin: {enDerin})"
son

döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    değişken boşluk = satır.bul(" ") ?? satır.uzunluk()
    değişken komut = satır.parça(0, boşluk)
    değişken kalan = satır.parça(boşluk + 1, satır.uzunluk())
    eğer komut == "denetle" ise
        yaz(denetle(kalan))
    yoksa
        değişken kelimeler = kalan.böl(" ")
        değişken y = yigin.dizidenYığın(kelimeler)
        değişken ters: dizi<metin> = []
        döngü değil y.boşMu() iken
            ters.ekle(y.çek() ?? "?")
        son
        yaz("{ters.birleştir(" ")} | asıl: {kelimeler.birleştir(" ")}")
    son
son
```

Örnek girdi:
```
denetle (a[b]{c})
denetle f(x[1)]
denetle [[(x)
denetle a)b
ters bir iki üç
denetle düz metin
```

Örnek çıktı:
```
dengeli (en derin: 2)
hata: 6. harfte ']' bekleniyordu, ')' bulundu
hata: 2. harfteki '[' kapanmadı (2 açık)
hata: 2. harfte beklenmeyen ')'
üç iki bir | asıl: bir iki üç
dengeli (en derin: 0)
```
