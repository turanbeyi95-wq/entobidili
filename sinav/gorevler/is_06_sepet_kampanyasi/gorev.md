# Sepet kampanyaları

Bir alışveriş sepetine kampanyaları uygulayan bir program yazın.

**Girdi:** Standart girdinin her satırı bir kayıttır. Alanlar `;` ile ayrılır; her alanın başındaki ve sonundaki
boşluklar atılır. Boş ya da yalnız boşluktan oluşan satırlar atlanır. Ürün ve kampanya satırları herhangi bir
sırada gelebilir: bir kampanya kendisinden önce ya da sonra gelen ürünlere aynı biçimde uygulanır. Girdi bu
kurallara uyar.

- `ÜRÜN;ad;kategori;adet;birim fiyat`: sepetteki bir kalem. Ürün adları birbirinden farklıdır; adet 1 ile 10000
  arasındadır.
- `KAMPANYA;ÇOKLU;ürün adı;x;y`: "x al y öde". O ürünün her tam x adetlik grubunda yalnız y adedin parası ödenir
  (2 ≤ x ≤ 100, 1 ≤ y < x). Bir ürüne en çok bir ÇOKLU kampanyası tanımlanır.
- `KAMPANYA;YÜZDE;kategori;oran`: o kategorideki kalemlere yüzde indirim (1 ≤ oran ≤ 100). Bir kategoriye birden
  çok yüzde kampanyası tanımlanmışsa yalnız oranı en yüksek olan uygulanır.
- `KAMPANYA;SEPET;eşik;indirim`: ara toplam en az eşik kadarsa sepetten indirim düşülür.

Fiyat, eşik ve indirim TL cinsindendir: 0'dan büyük, ondalık ayıracı virgül, en çok iki ondalık basamak, binlik
ayıracı yok (`12,50`, `150`).

**Hesap:** Her kalem için:
1. Tutar = adet × birim fiyat.
2. ÇOKLU indirimi = (adetteki tam x'li grup sayısı) × (x − y) × birim fiyat.
3. YÜZDE indirimi = ÇOKLU indiriminden sonra kalan tutar × oran / 100; kuruşa yuvarlanır, yarım kuruş bir üst
   kuruşa çıkar (0,125 → 0,13; 0,124 → 0,12).
4. Net = tutar − ÇOKLU indirimi − YÜZDE indirimi.

Ara toplam, kalemlerin net tutarlarının toplamıdır. Eşiği ara toplamdan büyük olmayan SEPET kampanyalarından
yalnız indirimi en büyük olan uygulanır (eşitlikte girdide önce gelen); sepet indirimi ara toplamı aşamaz, aşarsa
ara toplam kadar olur. Ödenecek = ara toplam − sepet indirimi. Toplam indirim, bütün indirimlerin toplamıdır.

**Çıktı:** Her kalem için girdideki sırayla bir satır: `ad xADET: TUTAR TL`, ardından ` | x al y öde -İ TL` ve
` | %oran indirim -İ TL` (bu sırayla; tutarı 0 olan indirim yazılmaz), en sonda ` | net N TL`. Sonra sırayla:
- `ara toplam: A TL`
- yalnız bir sepet kampanyası uygulandıysa: `sepet indirimi (EŞİK TL ve üzeri): -İ TL`
- `ödenecek: Ö TL`
- `toplam indirim: T TL`

Tutarlar Türkçe para biçimindedir: binlik ayıracı nokta, ondalık ayıracı virgül, iki ondalık basamak (`1.234,50`).

Örnek girdi:
```
ÜRÜN;Kalem;kırtasiye;5;12,50
ÜRÜN;Defter;kırtasiye;2;45
ÜRÜN;Çay;gıda;1;62,50
KAMPANYA;ÇOKLU;Kalem;3;2
KAMPANYA;YÜZDE;kırtasiye;10
KAMPANYA;YÜZDE;gıda;5
KAMPANYA;SEPET;150;20
```

Örnek çıktı:
```
Kalem x5: 62,50 TL | 3 al 2 öde -12,50 TL | %10 indirim -5,00 TL | net 45,00 TL
Defter x2: 90,00 TL | %10 indirim -9,00 TL | net 81,00 TL
Çay x1: 62,50 TL | %5 indirim -3,13 TL | net 59,37 TL
ara toplam: 185,37 TL
sepet indirimi (150,00 TL ve üzeri): -20,00 TL
ödenecek: 165,37 TL
toplam indirim: 49,63 TL
```
