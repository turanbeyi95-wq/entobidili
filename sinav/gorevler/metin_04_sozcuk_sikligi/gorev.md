# Sözcük sıklığı

Bir metinde en çok geçen sözcükleri bulun.

**Sözcük:** Harflerden oluşan, iki yanında harf olmayan en uzun dizidir. Harf, Türk alfabesinin 29 harfi ile `q`,
`w`, `x`'tir (büyük ya da küçük); girdide başka harf (é, â gibi) yoktur. Harf olmayan her karakter (boşluk,
noktalama, kesme işareti, tire, rakam ...) sözcükleri ayırır: `Ankara'da` iki sözcüktür (`ankara`, `da`).
Sözcükler sayılmadan önce **Türkçe kurala göre** küçük harfe çevrilir (`I` → `ı`, `İ` → `i`); böylece `Çay`,
`ÇAY` ve `çay` aynı sözcüktür, `ILIK` ile `ilik` ise farklıdır.

**Girdi:** İlk satırda bir tam sayı `N` (1 ≤ N ≤ 1000) vardır. Sonraki satırların hepsi metindir; girdi dosya
sonunda biter. Metin hiç olmayabilir.

**Çıktı:**
- İlk satır: `toplam: T sözcük, F farklı` (T: bütün sözcüklerin sayısı, F: farklı sözcüklerin sayısı).
- Sonra en çok geçen `N` sözcük, her biri ayrı satırda `sözcük: sayı` biçiminde. Sıralama: geçme sayısı
  büyükten küçüğe; sayıları eşit olanlar **Türk alfabesi sırasıyla**
  (`a b c ç d e f g ğ h ı i j k l m n o ö p q r s ş t u ü v w x y z`); biri ötekinin başı olan sözcüklerde kısa
  olan önce gelir (`kar`, `kara`, `karar`). Farklı sözcük sayısı `N`'den azsa hepsi yazılır.

Örnek girdi:
```
3
Çay, simit ve çay. Simit mi? ÇAY!
Zeytin ve peynir; zeytin ya da bal.
```

Örnek çıktı:
```
toplam: 14 sözcük, 9 farklı
çay: 3
simit: 2
ve: 2
```
