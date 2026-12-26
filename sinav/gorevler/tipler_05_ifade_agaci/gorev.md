# İfade ağacı

Önek gösterimle (işleç önce) yazılmış aritmetik ifadeleri ağaca çevirin, ağacı okunur biçimde yazın ve
değerini hesaplayın.

**Girdi:** Standart girdinin her satırı bir ifadedir; parçalar tek boşlukla ayrılır. Boş satırlar atlanır.
Girdi dosya sonunda biter. Bir parça şunlardan biridir:
- **sayı:** isteğe bağlı eksi işaretiyle yazılmış bir tam sayı (`12`, `-3`, `0`);
- **işleç:** `+`, `-`, `*`, `/` ya da `%`. İşleç, ardından gelen iki ifadeye uygulanır: önce sol işlenen, sonra
  sağ işlenen gelir. Örneğin `+ 2 * 3 4`, 2 + (3 · 4) demektir; `- - 10 1 2` ise (10 − 1) − 2.

Satır **hatalıdır** eğer bir parça sayı da işleç de değilse (`x`, `3.5`), bir işlecin işleneni eksikse
(`+ 1`) ya da tam bir ifade bittikten sonra parça artıyorsa (`+ 1 2 3`).

**Hesap:** Tam sayılarla yapılır. `/` tam bölmedir ve sonucu aşağıya (eksi sonsuza doğru) yuvarlar:
`-7 / 2` = −4. `%` kalandır ve işareti bölenin işaretidir: `-7 % 3` = 2, `7 % -3` = −2. Ağacın herhangi
bir yerinde sıfıra bölme (`/` ya da `%` ile) varsa ifadenin değeri **tanımsızdır**. Ara sonuçların mutlak
değeri 10¹⁵'i geçmez.

**Derinlik:** Bir sayının derinliği 1'dir; bir işlemin derinliği, iki işleneninin derinliklerinden büyüğünün
1 fazlasıdır.

**Çıktı:** Boş olmayan her satır için, girdideki sırayla bir satır:
- satır hatalıysa `hatalı ifade`;
- değilse `Y = D (derinlik N)`. Y ifadenin yazımıdır: her işlem parantez içinde, işlecin iki yanında birer
  boşlukla yazılır, sayılar parantezsiz (`(2 + (3 * 4))`, tek sayı `42`, eksi sayı `(0 - -5)`). D değerdir ya
  da `tanımsız`.

Son satır: `geçerli: a, tanımsız: t, hatalı: h` (değeri hesaplanan, tanımsız ve hatalı satır sayıları).

Örnek girdi:
```
+ 2 * 3 4
- 10 / 7 2
% -7 3
* 5 / 1 0
42
+ 1
+ 1 2 3
- 0 -5
```

Örnek çıktı:
```
(2 + (3 * 4)) = 14 (derinlik 3)
(10 - (7 / 2)) = 7 (derinlik 3)
(-7 % 3) = 2 (derinlik 2)
(5 * (1 / 0)) = tanımsız (derinlik 3)
42 = 42 (derinlik 1)
hatalı ifade
hatalı ifade
(0 - -5) = 5 (derinlik 2)
geçerli: 5, tanımsız: 1, hatalı: 2
```
