# Fatura dökümü

Bir faturanın kalemlerinden KDV dökümü çıkaran bir program yazın.

**Girdi:** Standart girdinin her satırında bir fatura kalemi vardır: `ürün adı;adet;birim fiyat;KDV oranı`.
Alanlar `;` ile ayrılır; her alanın başındaki ve sonundaki boşluklar atılır. Ürün adı boşluk içerebilir, `;`
içermez. Adet 1 ile 100000 arasında bir tam sayıdır. Birim fiyat TL cinsindendir: 0'dan büyüktür, ondalık ayıracı
virgüldür, en çok iki ondalık basamak taşır, binlik ayıracı kullanılmaz (`12,50`, `45`, `0,05`, `45999,90`).
KDV oranı 0 ile 100 arasında bir tam sayıdır (yüzde). Yalnız boşluktan oluşan ya da boş satırlar atlanır. Girdi bu
kurallara uyar; dosya sonunda biter.

**Hesap:**
- Satır tutarı = adet × birim fiyat.
- Satır KDV'si = satır tutarı × oran / 100. KDV **her satırda ayrı** kuruşa yuvarlanır; yarım kuruş bir üst
  kuruşa çıkar: 0,125 → 0,13; 0,124 → 0,12; 2,675 → 2,68.
- Oran özetlerindeki ve toplamlardaki KDV, satırlarda yuvarlanmış KDV'lerin toplamıdır; toplam yeniden
  yuvarlanmaz.

**Çıktı:**
1. Her kalem için, girdideki sırayla: `ad: adet x birim fiyat = satır tutarı TL, KDV %oran = satır KDV'si TL`
2. `ara toplam: X TL` (satır tutarlarının toplamı)
3. Faturada geçen her oran için, oranlar küçükten büyüğe: `KDV %oran (matrah M TL): K TL` (M o orandaki satır
   tutarlarının, K o orandaki satır KDV'lerinin toplamı)
4. `KDV toplamı: Y TL`
5. `genel toplam: Z TL` (ara toplam + KDV toplamı)

Bütün tutarlar (birim fiyat dahil) Türkçe para biçiminde yazılır: binlik ayıracı nokta, ondalık ayıracı virgül,
her zaman iki ondalık basamak (`45,00`, `1.234,50`, `0,00`). Adet ve oran ayıraçsız tam sayı olarak yazılır
(`2500 x 1,50`). Kalem yoksa yalnız 2., 4. ve 5. satırlar yazılır.

Örnek girdi:
```
Kalem;3;12,50;20
Defter;2;45;10
Silgi;1;1,25;10
Ekmek;4;7,75;1
```

Örnek çıktı:
```
Kalem: 3 x 12,50 = 37,50 TL, KDV %20 = 7,50 TL
Defter: 2 x 45,00 = 90,00 TL, KDV %10 = 9,00 TL
Silgi: 1 x 1,25 = 1,25 TL, KDV %10 = 0,13 TL
Ekmek: 4 x 7,75 = 31,00 TL, KDV %1 = 0,31 TL
ara toplam: 159,75 TL
KDV %1 (matrah 31,00 TL): 0,31 TL
KDV %10 (matrah 91,25 TL): 9,13 TL
KDV %20 (matrah 37,50 TL): 7,50 TL
KDV toplamı: 16,94 TL
genel toplam: 176,69 TL
```
