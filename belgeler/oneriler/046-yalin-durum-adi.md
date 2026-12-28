# Öneri 046 — başka modülün durumu, tip belliyken yalın yazılır

Durum: **kabul** (28.12.2026) · Öneri 002'nin açık bıraktığı S-1 sorusunun yanıtı · Dayanak: Entobi ile yazılan gerçek program, sınavın S-1(b) kaydı

**Sorun.** Başka modülün çeşit durumu her yerde uzun yazılıyordu, tipi belli olan yerde bile:

```entobi
eşle ilan.karar(i, h, şimdi)
    ilan.Karar.Gönder(d, _) => …          // eşlenen değer zaten ilan.Karar
    ilan.Karar.Bekle => …
son
fiyat.güvenliFiyat(a, m, k, fiyat.Kargo.SabitKargo(15.0))     // parametre zaten fiyat.Kargo
```

Gerçek programı yazarken aynı yanlış üç kez yapıldı; sınavda küçük bir modelin modül görevi de aynı yerde kaldı (`belgeler/LLM_SINAVI.md`, S-1).
Daha kötüsü: değeri bir modülden alıp eşleyen program, yalnız adı yazabilmek için tipin tanımlandığı ikinci modülü de `kullan`mak zorundaydı.

## Kural

- **Kalıpta** durum yalın yazılır: `Gönder(d, _) =>`. Ad yalnız eşlenen değerin çeşidinde aranır, başka hiçbir yerde. Çeşidin hangi modülden
  geldiği fark etmez, modülün `kullan`ılması da gerekmez.
- **İfadede**, konduğu yer bir çeşit (ya da `çeşit?`) bekliyorsa yalın ad önce o çeşitte aranır: argüman, alan, `döndür`, tipi yazılmış
  `değişken`, dizi ve harita öğesi, `==` işlecinin sağı.
- Aynı adlı durum bu dosyanın çeşidinde de varsa beklenen tip seçer (kendi çeşitleri arasında zaten böyleydi). Bu dosyanın aynı adlı
  **fonksiyonu, yapısı ya da değişkeni** ise öne geçer (kural değişmedi, U005).
- **Beklenen tip yoksa** ad bulunamaz ve A001 uzun yazımı önerir: `değişken k = SabitKargo(5)` → `fiyat.Kargo.SabitKargo`; `entobi düzelt` yazar.
- Genel `Hata` üzerindeki kol tipiyle yazılmayı sürdürür (`trendyol.ÇağrıHatası.Yavaşla(s) =>`): orada tip belli değildir.
- Uzun yazım her yerde geçerlidir. A007 kalkar.

## Neden önceki karar değişiyor

Öneri 002 iki gerekçeyle uzun yazımı istemiş, "gevşetmek sonradan kırmaz" diyerek ölçüme bırakmıştı.

| Gerekçe | Bugün |
|---|---|
| Kalıpta yalın ad modülü göstermez | Eşlenen değerin tipi gösteriyor; kalıpta başka çeşidin durumu zaten yazılamaz, karışacak ikinci anlam yok |
| İfadede anlam bağlama bağlı olur: `kimlik(Sayı(1))` çözülmez, atamada çözülür | Doğru, ama sonuç sessiz bir anlam farkı değil, uzun yazımı gösteren derleme hatası. `[]`, `yok`, `1` ve `(x) => …` de böyle çalışıyor |

Değişiklik yalnız eskiden derlenmeyen programları etkiler: beklenen tip bir çeşitken yerine başka çeşidin durumu konmuşsa program zaten hatalıydı.

## Öteki diller ve reddedilenler

| Seçenek | Kim | Neden değil |
|---|---|---|
| `.Gönder(d)`: baştaki nokta "beklenen tipten al" der | Swift, Zig, Dart 3.10 | Entobi'de satır başındaki nokta önceki satırı sürdürür; kol başında `eşle x` satırına yapışırdı. Kendi durumunu yalın, başkasınınkini noktalı yazmak da ikinci kuraldır |
| Seçmeli içe alma: `kullan fiyat.{Kargo}` | Rust `use`, Gleam | Adı dosyanın her yerine açar; asıl istenen yalnız tipin belli olduğu yer |
| Yalnız kalıpta yalın | Java `case` | İfadede de aynı yanlış yapıldı (12 kullanım); iki yer iki kural olurdu |
| Değiştirmemek | Rust | Rust'ta aynı istek yıllardır yinelenen öneri konusu |

Kotlin aynı yolu seçti (beklenen tipten yalın ad), ama ayraçlı durumları dışarıda bıraktı: aşırı yüklemede arama büyüyor. Entobi'de aşırı yükleme
yok, bir ad bir çeşitte tek kez geçer; arama bir tablo bakışıdır.

## Kanıt

`sinav/deney/durum_bulanik.py`: rastgele modüller, aynı adlı durumlar, beklenen tipli ve tipsiz konumlar. Uzun yazılmış program = yalın yazılmışı
(bayt kodu aynı); tipsiz konumda ret ve önerilen yazımın aslına dönmesi. `--depo`: depodaki her uzun yazım tek tek kısaltılır, iki sonuçtan biri.
