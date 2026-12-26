# Sayı istatistikleri

Standart girdideki tam sayıların özet istatistiklerini yazın.

**Girdi:** Her satırda bir tam sayı vardır (eksi olabilir, |x| ≤ 10⁶); en çok 10 000 sayı. Boş ya da yalnız
boşluktan oluşan satırlar atlanır. Girdi dosya sonunda biter.

**Çıktı:** Hiç sayı yoksa tek satır `veri yok` yazın. Yoksa şu yedi satırı bu sırayla yazın:

```
adet: n
toplam: t
en küçük: a
en büyük: b
ortalama: o
medyan: m
standart sapma: s
```

- n sayıların adedi, t toplamı, a en küçüğü, b en büyüğüdür (tam sayı olarak).
- o aritmetik ortalamadır (toplamın adede bölümü); ondalık kısmı **iki** basamakla yazılır.
- m medyandır: sayılar küçükten büyüğe sıralandığında n tekse ortadaki sayı, n çiftse ortadaki iki sayının
  ortalaması; ondalık kısmı **bir** basamakla yazılır (`4.0`, `-1.5`).
- s anakütle standart sapmasıdır (n − 1'e değil n'ye bölünür): s = √( Σ (x − o)² / n ), burada o yuvarlanmamış
  ortalamadır; ondalık kısmı **iki** basamakla yazılır.

Ondalık ayırıcı noktadır (`2.80`). Yuvarlama en yakın değere yapılır; tam ortadaki değer sıfırdan uzağa yuvarlanır:
2.125 → `2.13`, −2.125 → `-2.13`.

Örnek girdi:
```
4
-2
7
4
1
```

Örnek çıktı:
```
adet: 5
toplam: 14
en küçük: -2
en büyük: 7
ortalama: 2.80
medyan: 4.0
standart sapma: 3.06
```
