# Stok kütüphanesi

Bir depo programının kullanacağı stok kütüphanesini `moduller/stok.ent` dosyasına yazın. Ana program (`ana.ent`)
hazırdır; onu siz yazmayacaksınız. Ana program kütüphaneyi `kullan "moduller/stok"` ile alır ve girdideki
komutları ona iletir. Yalnız `moduller/stok.ent` dosyasını yazın.

Kütüphanenin dışa açması gerekenler:

- `Depo` yapısı. Ürün adetlerini kendi içinde tutar; bu iç tablo dışa açık olmamalı, depo yalnız `yeniDepo()` ile kurulur.
- `yeniDepo() -> Depo`: boş bir depo verir.
- `Depo` yöntemleri:
  - `ekle(öz, kod: metin, adet: tam)`: ürünün adedini artırır (yeni ürünse ekler).
  - `çıkar(öz, kod: metin, adet: tam) -> tam fırlatır StokHatası`: adedi azaltır ve kalan adedi döndürür. Ürün hiç
    eklenmemişse `Bilinmeyen`, mevcut adet istenenden azsa `Yetersiz` hatası verir; hata durumunda adet değişmez.
  - `adet(öz, kod: metin) -> tam`: ürünün adedi (hiç eklenmemişse 0).
  - `kodlar(öz) -> dizi<metin>`: ürün kodları, ilk eklenme sırasıyla.
- `StokHatası` çeşidi; `HataTürü` arayüzünü uygular. Durumları ve mesajları:
  - `Yetersiz(kod: metin, istenen: tam, mevcut: tam)`, mesajı `'K-02' için yetersiz stok: istenen 7, mevcut 3` biçiminde;
  - `Bilinmeyen(kod: metin)`, mesajı `'X-9' adlı ürün yok` biçiminde.

Ana program:

```entobi
kullan "moduller/stok"

değişken d = stok.yeniDepo()

fonksiyon çıkarRaporu(kod: metin, adet: tam) -> metin
    değişken kalan = d.çıkar(kod, adet) yakala h
        stok.StokHatası.Yetersiz(_, _, m) => döndür h.mesaj() + " (en çok {m})"
        yoksa => döndür "hata: " + h.mesaj()
    son
    döndür "{kod} kalan: {kalan}"
son

döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    değişken p = satır.kırp().böl(" ")
    eşle p[0]
        "ekle" => d.ekle(p[1], dene p[2].tam())
        "çıkar" => yaz(çıkarRaporu(p[1], dene p[2].tam()))
        "adet" => yaz("{p[1]}: {d.adet(p[1])}")
        "liste" => yaz("[" + d.kodlar().birleştir(", ") + "]")
        yoksa => yaz("bilinmeyen komut: {p[0]}")
    son
son
```

Örnek girdi:
```
ekle K-01 10
ekle K-02 3
ekle K-01 5
çıkar K-01 4
çıkar K-02 7
çıkar X-9 1
adet K-01
adet Z
liste
```

Örnek çıktı:
```
K-01 kalan: 11
'K-02' için yetersiz stok: istenen 7, mevcut 3 (en çok 3)
hata: 'X-9' adlı ürün yok
K-01: 11
Z: 0
[K-01, K-02]
```
