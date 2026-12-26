# Geri al ve yinele

Kelimelerden oluşan bir belge üzerinde çalışan, değişiklikleri geri alıp yineleyebilen küçük bir düzenleyici
yazın.

**Belge** sıralı bir kelime listesidir; başta boştur. Kelimelerin sırası 0'dan başlar.

**Girdi:** Standart girdinin her satırı bir komuttur; öğeler tek boşlukla ayrılır. Boş satırlar atlanır. Girdi
dosya sonunda biter. Kelimeler boşluk içermez; K ve A her zaman tam sayıdır (eksi olabilir).

| Komut | Anlamı |
|---|---|
| `ekle k1 k2 ...` | kelimeleri (en az bir tane) belgenin sonuna ekler |
| `araya K k1 k2 ...` | kelimeleri (en az bir tane) K. sıraya yerleştirir; K, 0 ile kelime sayısı arasında (ikisi dahil) olmalı |
| `sil K A` | K. sıradan başlayarak A kelimeyi siler; K ≥ 0, A ≥ 1 ve K + A ≤ kelime sayısı olmalı |
| `büyüt K` | K. kelimeyi **Türkçe kurallarla** büyük harfe çevirir (`i` → `İ`, `ı` → `I`); 0 ≤ K < kelime sayısı |
| `geri` | son değişikliği geri alır |
| `ileri` | en son geri alınan değişikliği yeniden yapar |
| `göster` | belgeyi yazar |

`ekle`, `araya`, `sil` ve `büyüt` **değişikliktir**. Hata vermeyen her değişiklik geçmişe eklenir (kelime zaten
büyük harfliyse `büyüt` de) ve yinelenecekler listesini boşaltır. `geri`, geçmişteki son değişikliği geri alıp
yinelenecekler listesine koyar; `ileri`, yinelenecekler listesine en son konanı yeniden yapıp geçmişe geri koyar.
Geri alınan `büyüt`, kelimeyi büyütmeden önceki haline (harfi harfine) döndürür.

**Hatalar** (belge, geçmiş ve yinelenecekler değişmez):
- `araya` ya da `büyüt` için geçersiz K: `hata: geçersiz konum K`
- `sil` için geçersiz K/A: `hata: geçersiz aralık K A`
- geçmiş boşken `geri`: `hata: geri alınacak değişiklik yok`
- yinelenecek yokken `ileri`: `hata: yinelenecek değişiklik yok`
- başka komut: `hata: bilinmeyen komut 'komut'`

Hata iletisindeki K ve A girdide yazıldığı gibidir. Başarılı komutlar `göster` dışında hiçbir şey yazmaz.

**Belgenin yazımı:** kelimeler tek boşlukla birleştirilip çift tırnak içine alınır, ardından kelime sayısı:
`"bugün HAVA güzel" (3 kelime)`; boş belge `"" (0 kelime)`. `göster` bu yazımı basar. Girdi bitince son satır
`son: Y, geri: g, ileri: i` yazılır (Y belgenin yazımı, g geçmişteki, i yinelenecekler listesindeki değişiklik
sayısı).

Örnek girdi:
```
ekle bugün hava çok güzel
büyüt 1
sil 2 1
göster
geri
göster
araya 0 istanbul
büyüt 0
göster
geri
geri
ileri
göster
ileri
ileri
sil 3 9
kaydet
```

Örnek çıktı:
```
"bugün HAVA güzel" (3 kelime)
"bugün HAVA çok güzel" (4 kelime)
"İSTANBUL bugün HAVA çok güzel" (5 kelime)
"istanbul bugün HAVA çok güzel" (5 kelime)
hata: yinelenecek değişiklik yok
hata: geçersiz aralık 3 9
hata: bilinmeyen komut 'kaydet'
son: "İSTANBUL bugün HAVA çok güzel" (5 kelime), geri: 4, ileri: 0
```
