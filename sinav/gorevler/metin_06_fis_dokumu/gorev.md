# Hizalı fiş dökümü

Bir alışverişin kalemlerinden hizalı bir fiş yazın.

**Girdi:** Standart girdinin her satırı `ürün;miktar;birim fiyat` biçiminde bir kalemdir. Alanların başındaki ve
sonundaki boşluklar atılır; ürün adının içinde boşluk olabilir. Miktar ve birim fiyat tam ya da ondalık sayıdır,
ondalık ayracı virgüldür (`1,5`, `12,75`, `3`); miktar eksi olabilir (iade). Yalnız boşluklardan oluşan ya da boş
satırlar atlanır. Girdi dosya sonunda biter; hiç kalem olmayabilir.

**Hesap:** Kalemin tutarı miktar × birim fiyattır, kuruşa (virgülden sonra 2 basamağa) yuvarlanır. Tam yarım
**sıfırdan uzağa** yuvarlanır: `0,125` → `0,13`, `-0,125` → `-0,13`. Toplam, kalemlerin yuvarlanmış
tutarlarının toplamıdır.

**Tutar yazımı:** Türkçe biçim: virgülden sonra her zaman 2 basamak, binlik ayracı nokta, eksi sayıda başta `-`:
`1.234.567,50`, `-0,13`, `0,00`. Sıfır eksi sayı değildir: tutarı sıfır olan kalem, miktarı eksi olsa da `0,00` yazılır.

**Çıktı:** Kalemler girdideki sırayla, her biri bir satırda; sonra çizgi satırı; sonra toplam satırı:
- Ad sütununun genişliği `A`: ürün adlarının ve `TOPLAM` sözcüğünün en uzununun karakter sayısı (boşluklar dahil;
  Türkçe harfler birer karakterdir).
- Tutar sütununun genişliği `T`: bütün kalem tutarlarının ve toplamın yazımlarının en uzununun karakter sayısı.
- Kalem satırı: ürün adı, sağına boşluk eklenerek `A` karaktere tamamlanır; sonra iki boşluk; sonra tutar, soluna
  boşluk eklenerek `T` karaktere tamamlanır (sağa yaslı).
- Çizgi satırı: `A + 2 + T` tane `-`.
- Toplam satırı: kalem satırı gibidir; ad yerine `TOPLAM`, tutar yerine toplam yazılır.

Örnek girdi:
```
Domates;1,5;12,75
Ekmek;3;7,5
Ayçiçek yağı;2;104,125
```

Örnek çıktı:
```
Domates        19,13
Ekmek          22,50
Ayçiçek yağı  208,25
--------------------
TOPLAM        249,88
```
