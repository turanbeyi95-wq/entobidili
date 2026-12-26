# Taban dönüşümü

Bir tam sayıyı bir sayı tabanından başka bir tabana çevirin. Tabanlar 2 ile 36 arasındadır (iki sınır dahil).
Rakamlar değer sırasıyla `0`–`9` ve Latin harfleri `A`–`Z`'dir: `A` = 10, `B` = 11, …, `Z` = 35. Bir tabanda
yalnız değeri tabandan küçük rakamlar kullanılır (16 tabanında `0`–`F`). Girdide harf rakamlar küçük de
yazılabilir (`a`–`z`, değerleri büyükleriyle aynı); çıktıda her zaman büyük harf kullanılır. `0`–`9`, `A`–`Z`
ve `a`–`z` dışındaki her karakter (örneğin `ç`, `ğ`, `#`, `-`) geçersiz rakamdır.

**Girdi:** Her satırda tek boşlukla ayrılmış üç parça vardır: sayı, kaynak taban ve hedef taban; örnek: `ff 16 2`.
Tabanlar onluk düzende yazılmış tam sayılardır (eksi de olabilir). Sayının başında bir eksi işareti (`-`)
olabilir, ardından en az bir karakter gelir; başta sıfırlar olabilir. Geçerli sayıların mutlak değeri en çok
10¹⁸'dir; geçersiz rakam içeren bir sayı çok daha uzun olabilir. Boş ya da yalnız boşluktan oluşan satırlar
atlanır. Girdi dosya sonunda biter. Program her girdide normal biçimde bitmelidir.

**Çıktı:** Her girdi satırı için tek satır:

- Tabanlardan biri 2–36 aralığında değilse `geçersiz taban` (önce tabanlar denetlenir).
- Sayıda kaynak tabana göre geçersiz bir rakam varsa `geçersiz rakam: x`; x, baştaki eksi işaretinden sonraki
  soldan ilk geçersiz karakterdir, girdide yazıldığı gibi.
- Yoksa sayının hedef tabandaki yazılışı: başta sıfır olmadan, eksi sayılarda başta `-` ile. Sıfır `0` yazılır
  (`-0` da `0` olur).

Örnek girdi:
```
ff 16 2
-255 10 16
zz 36 10
12 2 10
7 10 1
```

Örnek çıktı:
```
11111111
-FF
1295
geçersiz rakam: 2
geçersiz taban
```
