# Kayan pencere

Bir sayı listesi üzerinde `k` uzunluklu bir pencere soldan sağa birer adım kaydırılıyor. `i` başlangıçlı pencere,
listenin `i`'den başlayan `k` ardışık öğesidir (konumlar 0'dan başlar). Liste `n` öğeliyse `n - k + 1` pencere
vardır; `n < k` ise hiç pencere yoktur.

**Girdi:** İlk satırda pencere uzunluğu `k` (1 ≤ k ≤ 2000) vardır. İkinci satır listedir: tek boşlukla ayrılmış
tam sayılar (eksi olabilir, mutlak değeri en çok 10¹²); boş olabilir. Listede en çok 2000 sayı vardır.

**Çıktı:** Her pencere için başlangıç sırasıyla ayrı bir satıra `i: toplam T, en büyük B` yazın (T: penceredeki
sayıların toplamı, B: penceredeki en büyük sayı). Bütün pencerelerden sonra son satıra
`en büyük toplamlı pencere: i [...]` yazın: toplamı en büyük olan pencerenin başlangıcı ve öğeleri (öğeler virgül ve
bir boşlukla ayrılır). Birden çok pencerenin toplamı en büyükse başlangıcı en küçük olanı seçin.

Hiç pencere yoksa yalnız `pencere yok` yazın.

Örnek girdi:
```
3
1 2 3 4 -10 5 2
```

Örnek çıktı:
```
0: toplam 6, en büyük 3
1: toplam 9, en büyük 4
2: toplam -3, en büyük 4
3: toplam -1, en büyük 5
4: toplam -3, en büyük 5
en büyük toplamlı pencere: 1 [2, 3, 4]
```
