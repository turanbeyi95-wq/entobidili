# JSON birleştirme yaması

Bir ayar belgesine sırayla birleştirme yamaları (RFC 7386, "JSON Merge Patch") uygulanacak.

**Girdi:** Standart girdi, yalnız `---` içeren satırlarla belgelere bölünür. İlk belge **hedeftir**, sonrakilerin her
biri bir **yamadır** (hiç yama olmayabilir). Her belge birden çok satıra yayılabilir; `---` satırları belgeye dahil
değildir. Boş bir belge (iki `---` arasında hiçbir şey yoksa) geçersiz JSON'dur.

**Yamanın uygulanması** (hedef H, yama Y):

- Y bir nesne değilse sonuç Y'nin kendisidir (H tümüyle değişir).
- Y bir nesneyse: H nesne değilse boş nesne `{}` sayılır. Sonra Y'nin her alanı, Y'deki sırayla işlenir:
  - Değer `null` ise alan H'den silinir (H'de yoksa bir şey olmaz).
  - Değilse H'deki alanın yeni değeri, alanın H'deki eski değerine (alan yoksa `null` sayılır) bu değerin **aynı
    kuralla** yama olarak uygulanmasıdır. Böylece iç içe nesneler alan alan birleşir ve yeni eklenen bir nesnenin
    içindeki `null` alanlar da atılır. Diziler birleştirilmez, olduğu gibi değiştirilir (dizinin içindeki `null` ve
    nesneler korunur).
- Alan sırası: H'de kalan alanlar yerlerini korur; H'de olmayan yeni alanlar Y'deki sırayla sona eklenir. Silinip
  sonraki bir yamayla yeniden eklenen alan da sona eklenir.

**Çıktı:** Hedef geçerli JSON değilse yalnız `hedef geçersiz` yazın. Değilse önce hedefi, sonra her yamadan sonra
belgenin o anki halini birer satıra sıkışık JSON olarak yazın. Geçerli JSON olmayan yama için belgenin hali yerine
yalnız `yama N geçersiz` satırı yazılır (N yamanın sırası, 1'den başlar); belge değişmez ve sonraki yamalarla devam
edilir. Standart JSON dışı yazımlar geçersizdir: sondaki virgül, tek tırnaklı metin, `NaN` gibi.

**Sıkışık JSON yazımı:**

- Tek satır, hiç boşluk yok (`,` ve `:` yanında da). Boş dizi `[]`, boş nesne `{}`. Yinelenen alan adında son değer
  geçerlidir, alan ilk geçtiği yerde kalır.
- Sayılar 64 bit kayan noktalı okunur. Değeri tam ve mutlak değeri 10¹⁶'dan küçükse noktasız (`3e0` → `3`), değilse
  geri dönüşlü en kısa ondalık yazımla (`4.50` → `4.5`); mutlak değeri 0.0001'den küçük (sıfır değil) ya da 10¹⁶ ve
  üstüyse bilimsel gösterimle, üs işaretli ve en az iki basamaklı (`1e20` → `1e+20`, `0.000012` → `1.2e-05`).
- Metinler çift tırnak içinde; yalnız `"` → `\"`, `\` → `\\`, satır sonu → `\n`, satır başı → `\r`, sekme → `\t` ve
  kodu 32'den küçük diğer karakterler → `\u00XX` (küçük harfli onaltılık) kaçışlanır. Girdideki kaçışlar çözülür
  (`\u015e` → `Ş`); Türkçe harfler olduğu gibi yazılır.

Örnek girdi:
```
{
  "başlık": "Merhaba",
  "yazar": {"ad": "Ayşe", "eposta": "ayse@ornek.com"},
  "etiketler": ["ilk", "deneme"],
  "taslak": true
}
---
{"başlık": "Merhaba Dünya", "yazar": {"eposta": null}, "taslak": null}
---
{"etiketler": ["son"], "puan": 4.50}
```

Örnek çıktı:
```
{"başlık":"Merhaba","yazar":{"ad":"Ayşe","eposta":"ayse@ornek.com"},"etiketler":["ilk","deneme"],"taslak":true}
{"başlık":"Merhaba Dünya","yazar":{"ad":"Ayşe"},"etiketler":["ilk","deneme"]}
{"başlık":"Merhaba Dünya","yazar":{"ad":"Ayşe"},"etiketler":["son"],"puan":4.5}
```
