# Öneri 029 — `standart/matematik`

Durum: **uygulandı** (27.12.2026) · Dayanak: ilk kitle öğrenciler; okul programlarının yarısı (ebob, asal, faktöriyel, sapma) bu işlevleri elle yazıyor

| Konu | Fonksiyonlar |
|---|---|
| Bölünebilme | `ebob`, `ekok`, `tamKarekök`, `üsKalan` |
| Asal sayılar | `asalMı`, `asalÇarpanlar` |
| Sayma | `faktöriyel`, `permütasyon`, `kombinasyon` |
| İstatistik | `ortanca`, `varyans`, `standartSapma`, `örneklemVaryansı`, `örneklemSapması` |
| Geometri | `hipotenüs`, `radyan`, `derece` |

**Sözler.**
- Tam sayı fonksiyonları kesindir. Sonuç `tam`a sığmıyorsa panik; sığıyorsa ara çarpım yüzünden panik olmaz (`kombinasyon(66, 33)`, `üsKalan`).
- `asalMı` her `tam`da kesindir, "büyük olasılıkla asal" değildir: ilk 12 asalla sınama 2^64'e kadar kanıtlıdır (Sorenson, Webster 2015). 19 haneli sayı mikrosaniyelerde; `asalÇarpanlar` en kötü durumda (iki 31 bitlik asal) milisaniyede.
- Varyans ve sapma kesin değere en çok birkaç son basamak uzaktadır; büyük bir sayının çevresinde toplanmış veride de (`1e9 + 1, 1e9 + 2 …`) basamak kaybetmez, kareler taşsa da doğrudur.

**Sapmada iki ad.** Aynı kelimeye iki formül düşer: `n`e bölmek (verinin tamamı elde) ve `n - 1`e bölmek (veri bir örnek). NumPy birincisini, pandas ikincisini aynı adla (`std`) verir; iki kütüphane aynı veriye ayrı sonuç der.
Burada ad farkı söyler: `standartSapma`, `örneklemSapması`.

**Yapılmadı.** `ortalama`, `enBüyük`, `toplam` dizinin yöntemidir (öneri 027); ikinci yolu açılmadı (K4). Matris, karmaşık sayı, kesir: ayrı modül konusu.

Sınama: `sinav/deney/matmodul_bulanik.py` (Python'un `math`, `pow` ve kesin kesirleri).
