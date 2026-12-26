# EBOB ve EKOK

Her satırdaki tam sayıların en büyük ortak bölenini (EBOB) ve en küçük ortak katını (EKOK) bulun.

**Girdi:** Her satırda tek boşlukla ayrılmış en az bir tam sayı vardır; sayılar eksi ya da sıfır olabilir,
|x| ≤ 10¹⁸. Boş ya da yalnız boşluktan oluşan satırlar atlanır. Girdi dosya sonunda biter.

**Çıktı:** Her girdi satırı için tek satır `ebob=G ekok=L`:

- G, satırdaki bütün sayıları bölen en büyük pozitif tam sayıdır; sayıların hepsi 0 ise G = 0.
- L, satırdaki bütün sayıların katı olan en küçük pozitif tam sayıdır; sayılardan biri 0 ise L = 0.
- Bölünebilirlik işaretten bağımsızdır: −12 ile 18 için G = 6, L = 36. Tek sayı x için G = L = |x|.
- Satırda 0 yoksa L'nin 10¹⁸'i aşmadığı garanti edilir. Program her girdide normal biçimde bitmelidir.

Örnek girdi:
```
12 18
-12 18 30
7
0 5
```

Örnek çıktı:
```
ebob=6 ekok=36
ebob=6 ekok=180
ebob=7 ekok=7
ebob=5 ekok=0
```
