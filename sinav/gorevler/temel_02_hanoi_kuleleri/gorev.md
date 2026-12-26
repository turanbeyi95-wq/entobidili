# Hanoi kuleleri

Üç çubuk vardır: `A`, `B` ve `C`. Bir çubukta n disk büyükten küçüğe dizilidir; diskler küçükten büyüğe 1'den
n'ye numaralıdır. Bir hamlede bir çubuğun en üstündeki disk başka bir çubuğa taşınır; hiçbir disk kendisinden
küçük bir diskin üstüne konamaz.

n diski bir çubuktan başka bir çubuğa en az hamleyle taşıyan hamle listesini yazın. En az hamleli yol tektir:
n diski X'ten Y'ye taşımak için önce üstteki n−1 disk X'ten üçüncü çubuğa, sonra n numaralı disk X'ten Y'ye,
en son n−1 disk üçüncü çubuktan Y'ye taşınır. n = 0 ise hamle yoktur.

**Girdi:** Her satırda tek boşlukla ayrılmış üç parça vardır: disk sayısı n (bir tam sayı), kaynak çubuk ve hedef
çubuk; örnek: `3 A C`. Boş ya da yalnız boşluktan oluşan satırlar atlanır. Girdi dosya sonunda biter.

**Çıktı:** Her girdi satırı için:

- n 0 ile 10 arasında (iki sınır dahil) değilse, kaynak ya da hedef `A`, `B`, `C` dışında bir şeyse ya da kaynak
  ile hedef aynıysa tek satır `geçersiz` yazın.
- Yoksa hamleleri sırayla, her birini ayrı satırda `k. disk d: X -> Y` biçiminde yazın: k hamlenin numarasıdır
  (her girdi satırında 1'den yeniden başlar), d taşınan diskin numarası, X ve Y çubuklardır. Hamlelerden sonra
  `toplam: h hamle` satırını yazın (h: hamle sayısı).

Örnek girdi:
```
2 A C
1 C B
3 B B
```

Örnek çıktı:
```
1. disk 1: A -> B
2. disk 2: A -> C
3. disk 1: B -> C
toplam: 3 hamle
1. disk 1: C -> B
toplam: 1 hamle
geçersiz
```
