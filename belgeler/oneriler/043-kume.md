# Öneri 043 — küme: `küme([…])`, `Küme<T>`

Durum: **kabul** (27.12.2026) · Dayanak: gerçek bir programda "hangi kodlar görüldü"; bugünkü çare `harita<metin, mantık>`

**Sorun.** `görülen[kod] = doğru` yazan haritaya `yanlış` da koyabilir; `görülen.içerir(kod)` ile `görülen[kod]` o zaman ayrışır. Birleşim,
kesişim ve fark her programda elle yazılır.

## Kural

```entobi
değişken görülen = küme<metin>()
her kod kodlar içinde
    eğer değil görülen.ekle(kod) ise      // doğru: yeni girdi, yanlış: zaten vardı
        yaz("yinelenen: {kod}")
    son
son
yaz(küme([1, 2, 3]).kesişim(küme([2, 3, 4])))   // küme([2, 3])
```

- Dil değişmez: `Küme<T: Anahtar>` Entobi ile yazılmış genel yapıdır (`standart/kume.ent`), giriş modülünün parçasıdır; yalnız adı anılan programa yüklenir.
- Değerdir (öneri 005): atama ve argüman kopyadır. Öğe tipi harita anahtarı olabilen tiptir (`Anahtar`).
- Sıra ekleme sırasıdır, `==` sıraya bakmaz: ikisi de haritadan gelir. Rastgele sıra (Go, Rust) aynı programı her koşuda başka yazdırır.
- `her x k içinde` gezer; `küme([…])` biçiminde yazılır, o yazı program metni olarak geri okunur.
- `ekle` ve `sil` değişiklik olup olmadığını söyler (Rust, Java, C#). Python'un `add`i söylemez; "ikinci kez mi" sorusu iki arama olur.
- Yazım işareti yok (`{1, 2}`): `{` metin içi ifadenindir. İşleç yok (`a | b`): Türkçe yöntem adı okunur.
- `Kaydedilebilir` değildir: kaydedilen yapıda `dizi<T>` tutulur (`k.öğeler()`).

Yöntemler: `ekle`, `ekleHepsi`, `sil`, `içerir`, `uzunluk`, `boşMu`, `temizle`, `öğeler`, `birleşim`, `kesişim`, `fark`, `altKümeMi`, `kopya`.
