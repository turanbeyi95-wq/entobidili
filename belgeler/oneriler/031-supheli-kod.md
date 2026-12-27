# Öneri 031 — Şüpheli kod: derlenen ama istenmeyeni yapan satırlar

Durum: **uygulandı** (27.12.2026) · Dayanak: öteki dillerde yaşanmış hataların Entobi'de denenmesi ([DIL_DERSLERI.md](../DIL_DERSLERI.md))

Denenen hataların çoğu zaten derlemede ya da açık panikle duruyordu. Sessiz geçenler bu öneriyle kapandı.

| Kod | Ne |
|---|---|
| U016 | yalnız değer veren yerleşiğin sonucu kullanılmıyor: `s.büyükHarf()` |
| U017 | yerel değişken hiç okunmuyor |
| U018 | `döndür`, `fırlat`, `dur`, `devam`dan sonraki satır |
| U019 | zincirde aynı koşul, `x = x`, `x == x`, `a ve a` |
| U020 | `-5.mutlak()`: eksi sonuca uygulanır |
| U021 | `2 ^ 10`, `x ^ 2`: üs sanılan bit işlemi |
| U022 | `yaz(3,14)` |
| U002 | genişledi: `eşle`de aynı ya da önceki aralığın içinde kalan kalıp |
| T132 | harita yazımında aynı sabit anahtar |
| S036 | kaynakta görünmez yön karakteri (CVE-2021-42574) |
| S037 | adda Latin harfe benzeyen Kiril ya da Yunan harfi |

`değişken x = 3,14` ve `karekök(2,5)` hataları artık noktayı önerir; ilkini `entobi düzelt` düzeltir.

**Hata mı, uyarı mı.** Hiçbir doğru programda yeri olmayan hatadır: yinelenen anahtar (bir değer silinir), görünmez karakter, ikiz harf. Ötekiler yarım kalmış programda olağandır; Go'daki gibi kullanılmayan değişkeni hata yapmak denerken engel olur.

**Yanlış alarm ölçütü.** Uyarı ancak gürültü yapmazsa okunur. 6.891 programda (depodakiler ve sınavda modellerin yazdıkları) U017 26, U019 2, U020 1 kez çıktı, ötekiler hiç çıkmadı. Çıkanlardan bakılanlar gerçekten ölü ya da gereksiz satırdı.

**Bilerek uyarılmayanlar.**

- Parametre, döngü adı, kalıp adı, en dış düzeydeki değişken: okunmaması olağandır. Bilerek okunmayan ad `_` ile başlar.
- Kopyasız değer (açık dosya): okunmasa da bloğun sonunda kapanır.
- Alana ya da öğeye yazılan yerel okunmuş sayılır; `k.x = 1` tuzağı U014'ündür.
- İki sabit: `3 == 3`, `doğru ve doğru` ders örneğidir.
- `ondalık`ta `x == x`: SayıDeğil denetimidir. Çağrı içeren koşul: ikinci çağrı başka değer verebilir.
- Kullanıcının kendi fonksiyonunun sonucu: yan etkisi olabilir.
- Onaltılı yazılmış sayıyla `^`; `π`, `Δ` gibi Latin'e benzemeyen harfler.
- Etkileşimli kabukta ağaca bakan uyarılar (U017–U022): tanım sonraki girdide kullanılabilir.

**Yapı.** Tip istemeyenler `src/supheli.rs`te tek ağaç geçişidir ve yalnız hatasız dosyada koşar; tipe bağlı U016 ve `x == x` denetçidedir.

Sınama: `testler/uyari_supheli*.ent` (uyarı beklenmeyen satırlar da), beş hata testi, `sinav/deney/dil_dersleri.py`. Bilerek konan 94 hatanın 87'si yakalandı.
