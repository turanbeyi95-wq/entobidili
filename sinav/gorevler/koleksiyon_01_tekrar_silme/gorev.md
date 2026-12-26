# Tekrarları silme: ilk ve son geçiş

Bir listede aynı değer birden çok kez geçebilir. Tekrarlar iki yolla silinebilir:

- **ilk geçişi koruyarak:** her değerin yalnız ilk geçişi kalır;
- **son geçişi koruyarak:** her değerin yalnız son geçişi kalır.

İki yolda da kalan öğeler listedeki göreli sıralarını korur. Örneğin `3 1 3 2 1 3` için ilk geçişi koruyan
sonuç `[3, 1, 2]`, son geçişi koruyan sonuç `[2, 1, 3]` olur (son geçişlerine göre 2 dördüncü, 1 beşinci,
3 altıncı sıradadır).

**Girdi:** Standart girdinin her satırı bir listedir: tek boşlukla ayrılmış tam sayılar (eksi olabilir, 64 bitlik
tam sayı sınırları içinde). Boş satır boş listedir. Bir satırda en çok 10 000 sayı bulunur. Girdi dosya sonunda
biter.

**Çıktı:** Her satır için bir satıra `ilk: [...] son: [...]` yazın; liste öğeleri virgül ve bir boşlukla ayrılır,
boş liste `[]` yazılır. Bütün satırlardan sonra son satıra `satır: L, silinen: S` yazın. L liste sayısıdır,
S bütün listelerde silinen öğelerin toplam sayısıdır (iki yol da aynı sayıda öğe siler).

Örnek girdi:
```
3 1 3 2 1 3
5 5 5

-2 7 -2 0 7
```

Örnek çıktı:
```
ilk: [3, 1, 2] son: [2, 1, 3]
ilk: [5] son: [5]
ilk: [] son: []
ilk: [-2, 7, 0] son: [-2, 0, 7]
satır: 4, silinen: 7
```
