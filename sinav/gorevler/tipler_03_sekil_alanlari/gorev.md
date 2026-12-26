# Şekil alanları

Girdideki geometrik şekillerin alanını ve çevresini hesaplayın, sonra şekilleri alana göre sıralayın.

**Girdi:** Standart girdinin her satırı bir şekildir: şeklin adı ve ölçüleri, tek boşlukla ayrılmış.
Ölçüler tam (`3`) ya da noktalı ondalık (`2.5`) sayılardır. Boş satırlar atlanır. Girdi dosya sonunda biter.

| Satır | Alan | Çevre |
|---|---|---|
| `daire r` | π·r² | 2·π·r |
| `kare a` | a² | 4·a |
| `dikdörtgen en boy` | en·boy | 2·(en + boy) |
| `üçgen a b c` | Heron: s = (a + b + c) / 2, √(s·(s − a)·(s − b)·(s − c)) | a + b + c |

π için tam duyarlıklı değeri (3.141592653589793) kullanın.

Bir satır şu durumlarda **geçersizdir**: ad bu dördünden biri değil (harfi harfine; `Daire` geçersizdir), ölçü
sayısı yanlış, bir ölçü sayı değil ya da sıfırdan büyük değil, üçgende herhangi iki kenarın toplamı üçüncüden büyük
değil (`üçgen 1 2 3` geçersizdir).

**Çıktı:**
1. Boş olmayan her satır için, girdi sırasında: `N. ad: alan A, çevre Ç`; geçersiz satırda `N. geçersiz`.
   N, boş olmayan satırların 1'den başlayan sıra numarasıdır (boş satırlar sayılmaz).
2. `büyükten küçüğe: ad A, ad A, ...` — geçerli şekiller (yuvarlanmamış) alana göre büyükten küçüğe. Alanları
   tam olarak eşit şekiller girdideki sıralarını korur. Geçerli şekil yoksa `büyükten küçüğe: -`.
3. `toplam alan: T` — geçerli şekillerin (yuvarlanmamış) alanlarının toplamı.

Bütün A, Ç ve T değerleri ondalık ayracı nokta olarak, ayraçtan sonra tam iki basamakla yazılır
(`12.57`, `6.00`). Yuvarlamada tam ortadaki değer sıfırdan uzağa gider: 0.125 → `0.13`.

Örnek girdi:
```
daire 2
dikdörtgen 3 4
üçgen 3 4 5
altıgen 2
kare 2.5
üçgen 1 2 3
```

Örnek çıktı:
```
1. daire: alan 12.57, çevre 12.57
2. dikdörtgen: alan 12.00, çevre 14.00
3. üçgen: alan 6.00, çevre 12.00
4. geçersiz
5. kare: alan 6.25, çevre 10.00
6. geçersiz
büyükten küçüğe: daire 12.57, dikdörtgen 12.00, kare 6.25, üçgen 6.00
toplam alan: 36.82
```
