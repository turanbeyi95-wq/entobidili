# Öneri 025 — `tam` ile `ondalık` arasında sessiz değer kaybı

Durum: **uygulandı** (27.12.2026) · Dayanak: tüzük K5, "1.0 öncesi kırıcı kararlar" 6. madde · Kırıcı (yalnız 2^53'ten büyük tam sayılarda)

**Kusur.** `ondalık` 53 bitliktir; 2^53'ten (9.007.199.254.740.992) büyük tam sayıların hepsi onda yoktur. Bugün:

```entobi
yaz(9007199254740993 == 9007199254740992.0)      // doğru (!)
sabit n = 9007199254740993
değişken x: ondalık = n                          // 9007199254740992.0, haber yok
```

Birincisi eşitliği bozar: `a == x`, `x == b` iken `a != b` olabilir. İkincisi 17 haneli bir numaranın son hanesini sessizce değiştirir.

**Ötekiler.** Python karşılaştırmayı bilerek kesin yapar, hesabı yuvarlar (bugs.python.org/issue44054: çevirip karşılaştırmak geçişliliği bozardı). C, Java ve C# çevirip karşılaştırır. Rust, Go ve Swift iki tipi hiç
karıştırmaz, her çeviri yazılır. Bizde `toplam / 2.0` yazabilmek değerlidir (ilk kitle öğrenciler); bedelini sessiz yanlışla ödemek değildir.

**Kural.** Üç durum, üç cevap:

| Yer | Örnek | Kural | Neden |
|---|---|---|---|
| Karşılaştırma | `n == x`, `n < 0.5` | **kesin**: iki sayının gerçek değerleri karşılaştırılır | sonucu evet/hayırdır, "biraz yanlış" olamaz |
| Hesap | `n / 1e9`, `n * 1.5` | en yakın ondalığa yuvarlanır (bugünkü gibi) | ondalık hesabın her adımı zaten yuvarlar; aynı büyüklükte bir yuvarlama daha yeni bir hata türü değildir |
| Saklama | `değişken x: ondalık = n`, argüman, `döndür`, alan, dizi öğesi | değer aynen sığmıyorsa **panik** | `tam` taşmasıyla aynı söz: değer sessizce değişmez |

Yuvarlamak istenen yerde `n.ondalık()` yazılır; o en yakınını verir, panik vermez. Kaynakta yazılı sayı aynen sığmıyorsa derleme hatasıdır (T131).

`SayıDeğil` ile karşılaştırma eskisi gibidir: `!=` doğru, ötekiler yanlış.

`karekök(n)` da saklama sayılır (argüman). Bilerek: `n` 2^53'ü geçince `karekök(n).tam()` bir eksik ya da fazla çıkabilen ünlü bir hatadır.

**Uygulama.** Karşılaştırma: `CmpIF`, `CmpFI` (−1, 0, 1; `SayıDeğil`de 2). `tam`ın çevrilmişi `c` olsun. Yuvarlama sırayı bozmadığı için `c < x` ise `n < x`tir; yalnız `c == x` iken ve |n| > 2^53 ise iki tam sayı
karşılaştırılır (`x` = 2^63 ayrıca). Dar tipler ve yazılı küçük sayılar (`x > 0`) eskisi gibi tek ondalık karşılaştırmadır. Saklama: `Fit`, hedef `ondalık`.
