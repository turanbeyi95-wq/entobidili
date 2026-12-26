# Hayat oyunu: döngü bulma

Conway'in hayat oyununda dikdörtgen bir ızgaranın her hücresi canlı (`#`) ya da ölüdür (`.`). Bir adımda bütün
hücreler **aynı anda** güncellenir. Bir hücrenin komşuları onu çevreleyen 8 hücredir; ızgaranın dışındaki hücreler
ölü sayılır (kenarlar karşı kenara bağlanmaz).

- Canlı hücre, 2 ya da 3 canlı komşusu varsa canlı kalır; yoksa ölür.
- Ölü hücre, tam 3 canlı komşusu varsa canlanır; yoksa ölü kalır.

Durum 0 girdideki ızgaradır; durum t+1, durum t'ye bir adım uygulanınca elde edilir.

**Döngü:** Durum 1, 2, 3, ... sırayla üretilirken, kendinden önceki bir durumla (durum s, s < t) aynı olan ilk
durum t olsun. Bundan sonra durumlar `p = t - s` uzunluklu bir döngüde tekrarlanır. Bu görevin bütün girdilerinde
t en çok 300'dür.

**Girdi:** İlk satırda adım sayısı `n` (0 ≤ n ≤ 10⁹) vardır. Sonraki satırlar ızgaradır: en az 1, en çok 40 satır;
her satır aynı uzunlukta (en az 1, en çok 40 harf) ve yalnız `#` ile `.` içerir. Girdi dosya sonunda biter.

**Çıktı:** Durum n'yi satır satır yazın. Sonraki satıra durum n'deki canlı hücre sayısını `canlı: k` biçiminde
yazın. Son satıra, yukarıdaki t için `t ≤ n` ise `döngü: durum s = durum t (periyot p)`, değilse (durum 0'dan durum
n'ye kadar hiçbir durum tekrarlanmıyorsa) `döngü yok` yazın.

Her vaka 10 saniye sınırıyla çalıştırılır; n çok büyük (10⁹) olduğunda da bu sürede bitmelidir.

Örnek girdi:
```
5
.......
.#.....
.#...##
.#...##
.......
.......
```

Örnek çıktı:
```
.......
.......
###..##
.....##
.......
.......
canlı: 7
döngü: durum 0 = durum 2 (periyot 2)
```
