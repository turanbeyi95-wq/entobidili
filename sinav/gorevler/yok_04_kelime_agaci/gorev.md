# Kelime ağacı

Kelimeleri bir ikili arama ağacında tutan ve sorulara yanıt veren bir program yazın.

Kelimeler yalnız Türk alfabesinin küçük harflerinden oluşur. Kelimeler Türk alfabesi sırasıyla karşılaştırılır:
`a b c ç d e f g ğ h ı i j k l m n o ö p q r s ş t u ü v w x y z`. İlk farklı harf hangisinde alfabede önce
geliyorsa o kelime önce gelir; bir kelime ötekinin başıysa (`kar`, `kara`) kısa olan önce gelir.

**Ağaç:** Başlangıçta ağaç boştur. Her düğümde bir kelime ve o kelimenin kaç kez eklendiği tutulur. Boş ağaca
eklenen kelime kök olur. Yeni bir kelime kökten başlanarak yerleştirilir: kelime düğümdeki kelimeyle aynıysa o
düğümün sayısı bir artar; alfabede önce geliyorsa sol alt ağaca, sonra geliyorsa sağ alt ağaca inilir; inilecek
alt ağaç yoksa kelime oraya sayısı 1 olan yeni bir düğüm olarak eklenir. Kökün derinliği 0'dır; bir düğümün
çocuklarının derinliği onun derinliğinden 1 fazladır.

**Girdi:** Standart girdinin her satırı bir komuttur; girdi dosya sonunda biter. Parçalar tek boşlukla ayrılır.
Bütün satırlar geçerlidir.

- `ekle K1 K2 ...`: bir ya da daha çok kelimeyi verildikleri sırayla ağaca ekler. Çıktı vermez.
- `ara K`: kelime ağaçta varsa `K: n kez, derinlik d` yazar. Yoksa `K yok (önceki: A, sonraki: B)` yazar; A,
  ağaçtaki kelimelerden alfabede K'den önce gelenlerin en sonuncusu, B ise K'den sonra gelenlerin ilkidir.
  Böyle bir kelime yoksa yerine `-` yazılır.
- `sıralı`: ağaçtaki bütün kelimeleri alfabe sırasıyla, her birini `kelime(n)` biçiminde, aralarında birer
  boşlukla tek satıra yazar. Ağaç boşsa `boş` yazar.
- `yükseklik`: kökten en uzak yaprağa giden yoldaki düğüm sayısını yazar (boş ağaç 0, tek düğümlü ağaç 1).

Örnek girdi:
```
ekle elma armut çilek
ekle dut ılgın incir
ekle elma
ara elma
ara dut
ara ceviz
ara zeytin
sıralı
yükseklik
```

Örnek çıktı:
```
elma: 2 kez, derinlik 0
dut: 1 kez, derinlik 3
ceviz yok (önceki: armut, sonraki: çilek)
zeytin yok (önceki: incir, sonraki: -)
armut(1) çilek(1) dut(1) elma(2) ılgın(1) incir(1)
4
```
