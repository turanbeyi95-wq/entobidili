# Kargo ücreti

Bir kargo firması gönderinin ücretini **ücretli ağırlığa** göre hesaplıyor.

- **Desi** = en × boy × yükseklik / 3000 (ölçüler santimetre). Küsurat bir üst tam sayıya tamamlanır:
  hacim 6000 ise desi 2, hacim 6001 ise desi 3.
- Gerçek ağırlık (kilogram) da bir üst tam kilograma tamamlanır: 2,4 → 3; 5 → 5; 5,001 → 6.
- **Ücretli ağırlık** bu iki tam sayının büyüğüdür.

Tarife, ücretli ağırlığa göre:

| Ücretli ağırlık | Ücret |
|---|---|
| 1–2 kg | 39,90 TL |
| 3–5 kg | 54,90 TL |
| 6–10 kg | 79,90 TL |
| 11–20 kg | 129,90 TL |
| 21–30 kg | 179,90 TL |
| 30 kg'dan fazla | 179,90 TL + 30 kg'ı aşan her kilogram için 6,50 TL |

**Girdi:** Standart girdinin her satırında bir gönderi vardır: `kod ağırlık en boy yükseklik`. Alanlar tek boşlukla
ayrılır. `kod` boşluk içermez. `ağırlık` 0'dan büyük, en çok 1000 olan bir sayıdır; ondalık ayıracı virgüldür ve
en çok üç ondalık basamak taşır (`2,4`, `0,001`, `12`). `en`, `boy`, `yükseklik` 1 ile 300 arasında tam sayıdır.
Yalnız boşluktan oluşan ya da boş satırlar atlanır. Girdi bu kurallara uyar; dosya sonunda biter.

**Çıktı:** Her gönderi için girdideki sırayla bir satır:

`kod: desi D, ücretli A kg, Ü TL`

Bütün gönderilerden sonra son satır: `toplam: N gönderi, T TL` (N gönderi sayısı, T ücretlerin toplamı).
Tutarlar Türkçe para biçiminde yazılır: binlik ayıracı nokta, ondalık ayıracı virgül, her zaman iki ondalık
basamak (`39,90`, `1.234,50`, `0,00`).

Örnek girdi:
```
K-101 2,4 30 20 10
K-102 0,5 60 50 40
K-103 12 40 40 40
```

Örnek çıktı:
```
K-101: desi 2, ücretli 3 kg, 54,90 TL
K-102: desi 40, ücretli 40 kg, 244,90 TL
K-103: desi 22, ücretli 22 kg, 179,90 TL
toplam: 3 gönderi, 479,70 TL
```
