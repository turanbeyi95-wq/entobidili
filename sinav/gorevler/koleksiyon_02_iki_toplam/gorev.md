# İki toplam

Bir sayı listesi ve hedef sayılar veriliyor. Her hedef için listede toplamı hedefe eşit olan iki farklı konumu
bulun: `i < j` ve `a[i] + a[j] = hedef` (konumlar 0'dan başlar; aynı konum iki kez kullanılamaz, ama aynı değer
iki ayrı konumda bulunabilir).

Birden çok uygun çift varsa **j'si en küçük** olan çifti seçin; aynı j için birden çok i varsa **en küçük i**'yi
seçin. Ayrıca bu hedef için uygun çiftlerin **toplam sayısını** da bulun (her `i < j` çifti bir kez sayılır).

**Girdi:** İlk satır listedir: tek boşlukla ayrılmış tam sayılar; boş olabilir (boş liste). Listede en çok
20 000 sayı vardır ve her sayının mutlak değeri en çok 10⁹'dur. Sonraki her satırda bir hedef tam sayı vardır
(mutlak değeri en çok 2·10⁹); en çok 20 hedef verilir. Boş satırlar atlanır. Girdi dosya sonunda biter.

**Çıktı:** Her hedef için, girdideki sırayla ayrı bir satıra uygun çift varsa `hedef: i j (k çift)`, yoksa
`hedef: yok` yazın (k: uygun çiftlerin sayısı).

Her vaka 10 saniye sınırıyla çalıştırılır; en büyük girdide (20 000 sayı, 20 hedef) de bu sürede bitmelidir.

Örnek girdi:
```
1 2 4 5 3 3
6
7
8
100
```

Örnek çıktı:
```
6: 1 2 (3 çift)
7: 1 3 (3 çift)
8: 3 4 (2 çift)
100: yok
```
