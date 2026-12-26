# Bordro: kümülatif gelir vergisi

Bir çalışanın yıl içindeki aylık bordrosunu hesaplayan bir program yazın. Oranlar ve tarife bu görev için
belirlenmiştir; istisna ya da indirim yoktur.

**Girdi:** Standart girdinin her satırında bir ayın brüt ücreti (TL) vardır: ilk satır Ocak, ikincisi Şubat ve
böyle sürer; en çok 12 satır. Ücret 0'dan büyük, en çok 10000000'dur; ondalık ayıracı virgüldür, en çok iki
ondalık basamak taşır, binlik ayıracı kullanılmaz (`45000`, `76470,59`). Boş ya da yalnız boşluktan oluşan
satırlar atlanır ve ay sayılmaz.

**Hesap (her ay):** "Yuvarlanır", kuruşa yuvarlamak demektir; yarım kuruş bir üst kuruşa çıkar.
- SGK işçi payı = brüt × %14, yuvarlanır.
- İşsizlik sigortası = brüt × %1, yuvarlanır.
- Gelir vergisi matrahı = brüt − SGK − işsizlik. Kümülatif matrah, Ocak'tan bu aya kadarki matrahların toplamıdır.
- V(m): m kümülatif matrahı için yıllık tarifeyle bulunan vergi, yuvarlanır:

| Kümülatif matrah | V(m) |
|---|---|
| 150.000 TL'ye kadar | m'nin %15'i |
| 150.000 TL'den 400.000 TL'ye kadar | 22.500 TL + 150.000 TL'yi aşan kısmın %20'si |
| 400.000 TL'den 1.000.000 TL'ye kadar | 72.500 TL + 400.000 TL'yi aşan kısmın %27'si |
| 1.000.000 TL'den fazla | 234.500 TL + 1.000.000 TL'yi aşan kısmın %35'i |

  Sınır değerin kendisi alttaki dilimdedir: kümülatif matrah tam 150.000 TL ise dilim %15'tir.
- Gelir vergisi (GV) = V(bu ayki kümülatif matrah) − V(önceki ayki kümülatif matrah); Ocak'ta önceki 0'dır.
- Damga vergisi (DV) = brüt × binde 7,59, yuvarlanır.
- Net = brüt − SGK − işsizlik − GV − DV.

**Çıktı:** Her ay için bir satır:

`Ay: brüt B | SGK S | işsizlik İ | GV G | DV D | net N | dilim %O`

O, o ayki kümülatif matrahın düştüğü dilimin oranıdır (15, 20, 27 ya da 35). Ay adları: Ocak, Şubat, Mart, Nisan,
Mayıs, Haziran, Temmuz, Ağustos, Eylül, Ekim, Kasım, Aralık. Aylardan sonra iki satır daha yazılır:
`toplam: brüt B | SGK S | işsizlik İ | GV G | DV D | net N` (her kalemin aylık toplamı) ve
`kümülatif matrah: M`. Tutarlar Türkçe para biçimindedir: binlik ayıracı nokta, ondalık ayıracı virgül, iki
ondalık basamak (`45.000,00`, `0,00`); `TL` yazılmaz.

Örnek girdi:
```
45000
45000
45000
45000
52000
52000
```

Örnek çıktı:
```
Ocak: brüt 45.000,00 | SGK 6.300,00 | işsizlik 450,00 | GV 5.737,50 | DV 341,55 | net 32.170,95 | dilim %15
Şubat: brüt 45.000,00 | SGK 6.300,00 | işsizlik 450,00 | GV 5.737,50 | DV 341,55 | net 32.170,95 | dilim %15
Mart: brüt 45.000,00 | SGK 6.300,00 | işsizlik 450,00 | GV 5.737,50 | DV 341,55 | net 32.170,95 | dilim %15
Nisan: brüt 45.000,00 | SGK 6.300,00 | işsizlik 450,00 | GV 5.887,50 | DV 341,55 | net 32.020,95 | dilim %20
Mayıs: brüt 52.000,00 | SGK 7.280,00 | işsizlik 520,00 | GV 8.840,00 | DV 394,68 | net 34.965,32 | dilim %20
Haziran: brüt 52.000,00 | SGK 7.280,00 | işsizlik 520,00 | GV 8.840,00 | DV 394,68 | net 34.965,32 | dilim %20
toplam: brüt 284.000,00 | SGK 39.760,00 | işsizlik 2.840,00 | GV 40.780,00 | DV 2.155,56 | net 198.464,44
kümülatif matrah: 241.400,00
```
