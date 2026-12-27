# Öneri 038 — Metnin birimi: kod noktası

Durum: **uygulandı** (27.12.2026) · Dayanak: 1.0 öncesi kararlar #9, tüzük K17 (aynı program her yerde aynı sonucu verir)

## Karar

`uzunluk()`, `m[i]`, `parça`, `bul`, `harfler`, `her h m içinde` aynı birimi sayar: **Unicode kod noktası**. Değişmez.

| Metin | `uzunluk()` |
|---|---|
| `"çığ"`, `"İstanbul"` | 3, 8 |
| `"👍🏽"`, `"🇹🇷"` | 2 |
| `"👨‍👩‍👧"` | 5 |
| `"ç"`, `c` ile ayrı çengel olarak yazılmışsa | 2 |

Türkçe yazılmış her metinde sayı, görünen harf sayısıdır. Ayrıldığı üç yer: birleşik emoji, Hint ve benzeri yazılar, ayrık yazılmış harf.

## Neden "görünen harf" değil?

- **Sonuç sabit değildir.** Görünen harfin sınırını Unicode Ek 29 çizer ve kural sürümle değişir: Unicode 8 bayraklarda, 15.1 Hint yazılarında
  değiştirdi. Swift'te `count` bu yüzden aynı programda işletim sisteminin sürümüne göre farklı çıkabildi. K17 buna izin vermez.
- **Pahalıdır:** her uzunluk ve her sıra, metni tabloyla baştan okumak demektir.
- **Yine de her soruya yanıt değildir:** ekranda kapladığı yer, veritabanı alanının boyu, imlecin duracağı yer ayrı sorulardır.

Bayt saymak (Go, Rust) hızlıdır ama Türkçede yanlış alışkanlık kurar: `"çığ".uzunluk()` 6 olurdu, `m[1]` harfin ortasına düşerdi.
UTF-16 (Java, JavaScript) tek emojiyi bile ikiye böler. Kod noktası (Python) Türkçe için doğru, sonucu sabit, ASCII metinde tek adımdır.

## Asıl Türkçe sorunu: ayrık harf

macOS dosya adlarında ve PDF'ten kopyalanan metinde `ç` tek harf değil, `c` ile ayrı bir çengeldir. Aynı görünür, eşit değildir:

```entobi
kullan standart/türkçe

sabit a = "çay"
sabit b = "c\u{327}ay"                         // aynı görünür
yaz(a == b, a.uzunluk(), b.uzunluk())          // yanlış 3 4
yaz(a == türkçe.harfleriBirleştir(b))          // doğru
```

`türkçe.harfleriBirleştir(m)` yalnız Türkçenin harflerini birleştirir: `ç ğ ı i ö ş ü` ile `â î û`, küçük ve büyük. `==` bunu kendiliğinden
yapmaz: eşit sayılan iki metnin baytları, uzunluğu ve özeti farklı olurdu. Kaynak dosyada ayrık yazılmış harfi derleyici zaten birleştirir.

## Açık

Görünen harfe göre bölme (`görünenHarfler()`), Unicode sürümü adında yazan ayrı bir modülle sonradan eklenebilir; var olan programı bozmaz.
