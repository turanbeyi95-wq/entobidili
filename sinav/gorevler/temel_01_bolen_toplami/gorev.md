# Bölenler toplamı

Bir sayının kendisi dışındaki pozitif bölenlerinin toplamı sayıya eşitse sayı **mükemmel**, sayıdan küçükse
**eksik**, büyükse **artık** sayıdır. Örneğin 12'nin bölenleri 1, 2, 3, 4 ve 6'dır; toplamları 16 olduğu için
12 artık sayıdır. 1'in kendisi dışında böleni yoktur (toplam 0).

**Girdi:** Standart girdinin her satırında bir pozitif tam sayı vardır (1 ≤ n ≤ 10¹²). Boş satırlar atlanır.
Girdi dosya sonunda biter.

**Çıktı:** Her sayı için ayrı bir satıra `n: toplam tür` yazın; `tür` `mükemmel`, `eksik` ya da `artık` olur.
Bütün sayılardan sonra son satıra `mükemmel sayısı: k` yazın (k: mükemmel sayıların adedi).

Her vaka 10 saniye sınırıyla çalıştırılır; 10¹²'ye kadar sayılarda da bu sürede bitmelidir.

Örnek girdi:
```
6
12
8
```

Örnek çıktı:
```
6: 6 mükemmel
12: 16 artık
8: 7 eksik
mükemmel sayısı: 1
```
