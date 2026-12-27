# Öneri 028 — `Sayı` kısıtı

Durum: **uygulandı** (27.12.2026) · Dayanak: öneri 014 (kısıtlar), öneri 029'un gereği (`ortanca`, `standartSapma` hem `tam` hem `ondalık` diziyle)

```entobi
fonksiyon yayılım<T: Sayı>(d: dizi<T>) -> ondalık
    döndür d.enBüyük().ondalık() - d.enKüçük().ondalık()
son
yaz(yayılım([3, 9]), yayılım([2.5, 4.0]))      // 6.0 1.5
```

**Neden.** Sayı dizisi alan bir fonksiyon iki kez yazılıyordu: `dizi<tam>` için, `dizi<ondalık>` için.

**Kural.** `Sayı` olan tipler tam sayıların hepsi ve `ondalık`. Verdikleri: `Sıralanabilir`in verdikleri; `x.ondalık()`; dizide `ortalama()`, `enBüyük()`, `enKüçük()`.
`x.ondalık()` her sayı tipinde vardır (`ondalık`ta kendisi).

**Aritmetik yok.** `T + T` bilerek verilmedi. Aynı işaret tipe göre başka iş yapar: `7 / 2` tamda `3`, ondalıkta `3.5`; `bayt + bayt` `bayt` değildir; `tam` taşınca panik verir, `ondalık` sonsuza gider. Böyle bir gövde tanımda bir kez
okunup her tipte başka şey hesaplar. Gövde `x.ondalık()` ile hangi hesabı istediğini söyler. Aynı tipte kalan hesap için işlem parametre olarak alınır (öneri 014). Rust'ın sayı arayüzleri ile Haskell'in `Num` sınıfı bu karmaşayı
tam çözmeye çalışır; ilk okuyanın anlayamadığı imzalar doğurur (K4, K9).
