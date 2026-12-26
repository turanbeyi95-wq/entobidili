# JSON menü kütüphanesi

Lokanta menülerini (her satırda bir JSON nesnesi) çözümleyip denetleyen kütüphaneyi `moduller/menu.ent` dosyasına
yazın; JSON için standart `json` modülünü kullanın. Aşağıdaki ana program (`ana.ent`) hazırdır; yalnız
`moduller/menu.ent` dosyasını yazın.

Menü: kök bir nesnedir; `lokanta` (boş olmayan metin) ve `yemekler` (dizi) zorunludur. Her yemek bir nesnedir: `ad`
(boş olmayan metin, menüde tek) ve `fiyat` (sıfırdan büyük sayı) zorunlu, `etiketler` (metin dizisi) isteğe bağlı.
Değeri `null` olan alan yazılmamış sayılır; başka alanlar yok sayılır.

Kütüphanenin dışa açması gerekenler:

- `Yemek` yapısı, alanları dışa açık: `ad: metin`, `fiyat: ondalık`, `etiketler: dizi<metin>` (yazılmamışsa boş).
- `Menü` yapısı, alanları dışa açık: `lokanta: metin`, `yemekler: dizi<Yemek>` (sırayla). Yöntemleri:
  `etiketli(öz, etiket: metin) -> dizi<metin>` (o etiketli yemeklerin adları, sırayla); `enUcuz(öz) -> Yemek?` (en
  düşük fiyatlı, eşitlikte önce gelen; boş menüde `yok`); `jsonMetni(öz) -> metin` (`json.metni` ile; alanlar
  `lokanta`, `yemekler`, her yemekte `ad`, `fiyat`, `etiketler` sırasıyla; boş etiketler de yazılır).
- `MenüHatası` çeşidi, `HataTürü`'nü uygular; durumlar ve `mesaj()` metinleri:
  `Biçim(hata: json.ÇözümlemeHatası)` → `geçersiz JSON: ` + JSON hatasının mesajı;
  `Yapı(yol: metin, beklenen: metin)` (değer yok ya da tipi yanlış; `beklenen`: `nesne`, `metin`, `dizi`, `sayı`)
  → `'yemekler[1].fiyat' sayı olmalı`; `Değer(yol: metin, açıklama: metin)` → `'lokanta' boş olamaz` (`açıklama`:
  `boş olamaz`, `tekrar ediyor` (önceki bir yemekle aynı ad) ya da `sıfırdan büyük olmalı` (fiyat)).
- `çözümle(m: metin) -> Menü fırlatır MenüHatası`.

Yol, değerin yeridir (sıralar 0'dan): `kök`, `lokanta`, `yemekler`, `yemekler[0]`, `yemekler[0].ad`,
`yemekler[1].etiketler`, `yemekler[1].etiketler[0]`. Denetim sırası (ilk sorun döner): JSON, kök, `lokanta`,
`yemekler`, sonra yemekler sırayla; her yemekte nesne mi, `ad` (yokluk/tip, boşluk, tekrar), `fiyat` (yokluk/tip,
değer), `etiketler` (tip, sonra öğeler sırayla).

```entobi
kullan "moduller/menu"

fonksiyon rapor(m: metin) -> metin
    değişken okunan = menu.çözümle(m) yakala h
        menu.MenüHatası.Biçim(j) => döndür "bozuk JSON ({j.konum}. harf): " + h.mesaj()
        menu.MenüHatası.Yapı(yol, beklenen) => döndür "yapı ({yol}, {beklenen}): " + h.mesaj()
        menu.MenüHatası.Değer(yol, açıklama) => döndür "değer ({yol}, {açıklama}): " + h.mesaj()
    son
    değişken ucuz = "-"
    değişken e = okunan.enUcuz()
    eğer e != yok ise
        ucuz = "{e.ad} {e.fiyat.biçimle(2)}"
    son
    değişken etiket = 0
    her y okunan.yemekler içinde
        etiket += y.etiketler.uzunluk()
    son
    değişken vegan = okunan.etiketli("vegan")
    değişken özet = "{okunan.lokanta}: {okunan.yemekler.uzunluk()} yemek, {etiket} etiket, en ucuz {ucuz}, vegan {vegan.uzunluk()}"
    eğer değil vegan.boşMu() ise
        özet += " (" + vegan.birleştir(", ") + ")"
    son
    döndür özet + "\n  " + okunan.jsonMetni()
son

döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    eğer değil satır.kırp().boşMu() ise
        yaz(rapor(satır))
    son
son
```

Örnek girdi:
```
{"lokanta": "Çınar", "yemekler": [{"ad": "Mercimek", "fiyat": 45, "etiketler": ["çorba", "vegan"]}, {"ad": "Kebap", "fiyat": 240.5}, {"ad": "Salata", "fiyat": 60, "etiketler": ["vegan"]}]}
{"lokanta": "Deniz", "yemekler": [{"ad": "Hamsi", "fiyat": "90"}]}
{"lokanta": "Yarım", "yemekler": [
```

Örnek çıktı:
```
Çınar: 3 yemek, 3 etiket, en ucuz Mercimek 45.00, vegan 2 (Mercimek, Salata)
  {"lokanta":"Çınar","yemekler":[{"ad":"Mercimek","fiyat":45,"etiketler":["çorba","vegan"]},{"ad":"Kebap","fiyat":240.5,"etiketler":[]},{"ad":"Salata","fiyat":60,"etiketler":["vegan"]}]}
yapı (yemekler[0].fiyat, sayı): 'yemekler[0].fiyat' sayı olmalı
bozuk JSON (35. harf): geçersiz JSON: JSON hatası (35. harf): değer bekleniyordu, metin bitti
```
