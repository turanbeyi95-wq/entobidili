# Öneri 027 — dizide `ortalama()`, `enBüyük()`, `enKüçük()`

Durum: **uygulandı** (27.12.2026) · Dayanak: ilk kitle öğrenciler; ilk yazılan programlardan biri not ortalamasıdır

**Neden.** `d.toplam()` vardı, ötekiler yoktu; `d.toplam() / d.uzunluk()` `tam` dizide sessizce tabana yuvarlar (`[1, 2].toplam() / 2` → `1`). Ondalıkta da iki kez yuvarlanır: rastgele `n` tane eşit sayının ortalaması,
200.000 denemenin %12'sinde sayının kendisi çıkmıyordu.

**Kural.** Üçü de bütün sayı tiplerinde; boş dizide `ilk()` gibi panik (değer yok, uydurulmaz).

| Yöntem | Sonuç |
|---|---|
| `d.ortalama()` | hep `ondalık`; gerçek ortalamaya en yakın ondalık. Toplam `tam`a ya da `ondalık`a sığmasa da doğrudur |
| `d.enBüyük()`, `d.enKüçük()` | öğenin tipi; `enBüyük(a, b)` ile aynı kural (`SayıDeğil` yok sayılır, `-0.0 < 0.0`) |

Sonuçta: `n` eşit sayının ortalaması kendisidir, ortalama en küçükle en büyüğün dışına çıkmaz, öğelerin sırası önemsizdir.

**Yapılmadı.** Ortanca, sapma: her programda gerekmez, `standart/matematik`in işi (öneri 029). Boş dizide `T?` dönmek: `ilk()` ve `sonuncu()` ile ayrı kural olurdu; bilmeyen `boşMu()` ile sorar.

**Uygulama.** Öneri 026'nın toplamı bir bölen alır: hızlı aşama kalanlı böler, kesin aşama büyük tam sayıyı böler, kalan yuvarlamaya katılır. `tam` dizinin toplamı 128 bitte alınır.
