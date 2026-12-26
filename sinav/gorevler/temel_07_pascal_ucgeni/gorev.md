# Pascal üçgeni

Pascal üçgeninin satırları 0'dan numaralanır; n. satırda n + 1 sayı vardır: C(n, 0), C(n, 1), …, C(n, n).
C(n, k), n öğe arasından k tanesinin kaç farklı biçimde seçilebileceğidir. Her satırın ilk ve son sayısı 1'dir;
aradaki her sayı bir üst satırdaki iki komşusunun toplamıdır:

```
satır 0:     1
satır 1:    1 1
satır 2:   1 2 1
satır 3:  1 3 3 1
```

**Girdi:** Her satırda ya tek bir tam sayı n ya da tek boşlukla ayrılmış iki tam sayı n ve k vardır. Boş ya da
yalnız boşluktan oluşan satırlar atlanır. Girdi dosya sonunda biter.

**Çıktı:** Her girdi satırı için tek satır:

- n 0 ile 66 arasında (iki sınır dahil) değilse `geçersiz`.
- Tek sayılı satırda Pascal üçgeninin n. satırı: sayılar soldan sağa, aralarında birer boşlukla.
- İki sayılı satırda C(n, k); k < 0 ya da k > n ise `0`.

Bu sınırlarda bütün sonuçlar 64 bit tam sayıya sığar; en büyüğü C(66, 33) = 7219428434016265740. Program her
girdide normal biçimde bitmelidir.

Örnek girdi:
```
4
5 2
66 33
7 9
67
```

Örnek çıktı:
```
1 4 6 4 1
10
7219428434016265740
0
geçersiz
```
