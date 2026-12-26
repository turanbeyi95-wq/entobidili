# Sürümler

## 0.3.0

**Windows 10 ve 11 için ilk sürüm.** Programlar Linux'takiyle aynı çalışır; `entobi derle` şimdilik yalnız Linux programı üretir.

Dil:

- Kısa isimsiz fonksiyon: `sayılar.süz((x) => x > 5)`, `ürünler.sırala((a, b) => a.fiyat < b.fiyat)`. Uzun biçim aynen geçerlidir.
- Dizilerde `varMı(f)` (biri bile uyuyor mu) ve `hepsiMi(f)` (hepsi uyuyor mu).
- Çağrıda fonksiyon tipi yazılabilir: `f<fonksiyon(dizi<tam>) -> tam>(…)`.

Yeni başlayana doğru öneri:

- `yaz "Kaldı"` → "değer ayraç içinde yazılır: `yaz("Kaldı")`". `entobi düzelt` kendisi düzeltir.
- `baskı("Merhaba")`, `Söyle(…)` → `yaz(…)`; `giriş(…)` → `oku()`.
- Başka dillerden kalan yöntem adları: `push` → `ekle`, `filter` → `süz`, `map` → `dönüştür`, `any` → `varMı`…

Araçlar:

- `entobi biçimle` satır içindeki boşlukları da düzeltir: `x=1+2` → `x = 1 + 2`.
- VS Code eklentisindeki eski kalıplar düzeltildi.

Bilinmesi gereken: `entobi biçimle --denetle` 0.2.0'da geçen bir dosyada artık boşluk farkı bulabilir; `entobi biçimle dosya.ent --yaz` düzeltir.

## 0.2.0

İlk açık sürüm (Linux).
