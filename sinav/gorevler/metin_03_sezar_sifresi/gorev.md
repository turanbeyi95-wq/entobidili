# Türk alfabesinde Sezar şifresi

Sezar şifresinde her harf alfabede belli sayıda ilerideki harfle değiştirilir; alfabenin sonundan taşan baştan
devam eder. Bu görevde 29 harfli Türk alfabesi kullanılır:

```
a b c ç d e f g ğ h ı i j k l m n o ö p r s ş t u ü v y z
A B C Ç D E F G Ğ H I İ J K L M N O Ö P R S Ş T U Ü V Y Z
```

**Kural:** Kaydırma miktarı `k` olsun. Küçük harf, küçük harf alfabesinde `k` sıra ileriye; büyük harf, büyük harf
alfabesinde `k` sıra ileriye taşınır (alfabe döngüseldir: `z`'den sonra `a` gelir). `k` eksiyse geriye taşınır;
`k` 29'dan büyük ya da çok büyük olabilir. Örnek: `k = 1` için `h` → `ı`, `ı` → `i`, `H` → `I`, `I` → `İ`, `z` → `a`.
Alfabede olmayan her karakter (boşluk, rakam, noktalama, `q`, `w`, `x` ...) olduğu gibi kalır.

**Girdi:** Standart girdinin her satırı bir tam sayıyla (`k`, mutlak değeri en çok 10¹²) başlar. Satırda boşluk
varsa ilk boşluktan sonraki her şey (başka boşluklar dahil) şifrelenecek metindir; boşluk yoksa metin boştur.
Girdi dosya sonunda biter.

**Çıktı:** Her satır için metnin kaydırılmış hâlini ayrı bir satıra yazın (metin boşsa boş satır).

Örnek girdi:
```
3 Merhaba Dünya!
-3 Öğtjçdç Gzpbç!
```

Örnek çıktı:
```
Öğtjçdç Gzpbç!
Merhaba Dünya!
```
