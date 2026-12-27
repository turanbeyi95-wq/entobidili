# Öneri 033 — Ondalık eşitlik: `x.yakınMı(y)` ve U023

Durum: **uygulandı** (27.12.2026) · Dayanak: `0.1 + 0.2 == 0.3` yanlıştır; bütün dillerde en sık sorulan sorulardandır

**Yöntem.** `x.yakınMı(y)`: fark, büyük olanın milyarda birini geçmiyorsa doğru. Pay değiştirilebilir: `x.yakınMı(y, 0.01)`. Birimli sayıda iki yan aynı birimde olur.

**Pay görelidir, sabit değil.** `(x - y).mutlak() < 0.000001` yazımı küçük sayılarda her şeyi eşit sayar: elektronun yükü 1,6 · 10⁻¹⁹'dur. Büyük sayılarda ise hiçbir şeyi: 10¹⁶'da komşu iki ondalığın arası 2'dir. Kural Python'daki `math.isclose` ile aynıdır.
Bedeli: 0'a yakınlık sorulamaz (hiçbir sayı 0'a göreli olarak yakın değildir); orada `x.mutlak() < sınır` yazılır.

**Uyarı (U023).** `==` ya da `!=`in bir yanı ondalık hesapsa (`a + b == c`). Uyarılmayanlar:

- Öteki yan ondalıkta aynen duran bir sabitse: `x % 1.0 == 0.0`, `a - b == 0.0`, `t * 0.5 == 2.5`. Bunlar bilerek kesin sorudur.
- `x == 1.0 / 0.0`: sonsuzun yazımı.
- Hesapsız karşılaştırma: `x == y`, `fiyat == 19.99`. Okunan ya da atanan değer aynen durur.

**Yanlış alarm ölçümü.** 7.577 programda (depodakiler ve sınavda modellerin yazdıkları) hiç çıkmadı; yalnız kendi sınamasında çıkar. Programlardaki ondalık eşitliklerin çoğu `kargo == 0.0` gibi kesin sorulardır, kural onları ayırır.
