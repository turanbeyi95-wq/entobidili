# Öneri 023 — Türkçe yazım: `standart/türkçe`

Durum: **uygulandı** (26.12.2026) · Dayanak: K2, kütüphane kararı (her şey Türkçe) · Hakem: ICU'nun Türkçe sayı yazımı, TDK Yazım Kuralları'nın örnekleri

## Sorun

Türkçe yazan her program iki işi elle yapıyor: sayıyı okunuşuyla yazmak (çek, senet, fatura) ve ada doğru eki getirmek. İkincisi çoğu kez atlanıyor: "Ayşe'e gönderildi", "Can'(y)a", "5'de".

## Karar

```
türkçe.yazıyla(1250)                       // bin iki yüz elli
türkçe.yazıyla(650, bitişik: doğru)        // altıyüzelli (çek, senet, para işlemi)
türkçe.yönelme("Ayşe")                     // Ayşe'ye
türkçe.bulunma("1985")                     // 1985'te
türkçe.yönelme("Google", okunuş: "gugıl")  // Google'a
```

1. **Altı ek, okuldaki adlarıyla:** `belirtme` (-i), `yönelme` (-e), `bulunma` (-de), `ayrılma` (-den), `tamlayan` (-in), `birliktelik` (ile). Sonuç adın bütünüdür.
2. **Yalnız özel ad, sayı ve kısaltma.** Kesmeyle ayrılan ekte adın yazımı değişmez (`Ahmet'i`). Cins addaki yumuşama (`kitap` → `kitabı`, ama `sepet` → `sepeti`) sözlük ister; kapsam dışıdır.
3. **Tahmin eden üç yer vardır, üçü de çağıranca düzeltilebilir:**
   - İnce ek alan sözcükler (`Kemal'e`, `saat'e`) listeyledir; `Vural'a`, `Ünal'a` listede değildir. Liste büyük ölçüde Zemberek sözlüğünün işaretlerinden seçildi; özel adda ve sık sözcükte rastlananlar alındı. `okunuş` listeyi aşar.
   - Büyük harfli kısaltma, Türkçe sözcük gibi bitmiyorsa harf harf okunur (`ABD'ye`, `ÖTV'ye`), bitiyorsa sözcük gibi (`NATO'ya`, `RTÜK'e`). Harf adlarının hepsi `e` ile biter (TDK: `TDK'den`). `MEB` gibi iki türlü okunabilende `okunuş` verilir.
   - Çok sözcüklü adın sonu bilinen bir tamlananla bitiyorsa araya `n` girer (`Van Gölü'ne`, ama `Ali Dağlı'ya`). `tamlama` bunu iki yönde de belirler.
4. **Ek her zaman verilir, hata yoktur:** ad çoğu kez kullanıcıdan gelir. Harfi ve rakamı olmayan ad `'e` alır.
5. Sayıda son okunan sözcüğe bakılır: `1.000'e`, `11.00'de` (on bir), `17.30'da`.
6. Para tutarını `türkçe.tutarYazıyla(x: para)` yazar (27.12, öneri 036 ile geldi): `on iki lira elli kuruş`; `bitişik: doğru` TDK'nin çek ve senet örneğidir (`altıyüzelliTL,otuzbeşkr.`).

## Kabul

- `turkce_bulanik.py`: sayılar ICU ile, ekler ayrı yazılmış modelle; sanal makine = yerel = model.
- TDK'nin sayfalarındaki örneklerin hepsi `testler/modul_turkce.ent`te.
- Ölçüm: 140 bin vaka (45 bini sayı), fark yok; bilinçli hatalar 40/40. Yerel derlemede ek başına 1,1 µs, sayı başına 0,8 µs.

Kaynaklar: [Sayıların Yazılışı](https://tdk.gov.tr/icerik/yazim-kurallari/sayilarin-yazilisi/), [Kesme İşareti](https://tdk.gov.tr/icerik/yazim-kurallari/kesme-isareti/), [Kısaltmalar](https://tdk.gov.tr/icerik/yazim-kurallari/kisaltmalar/),
[İle'nin Yazılışı](https://tdk.gov.tr/icerik/yazim-kurallari/ilenin-yazilisi/), [Zemberek](https://github.com/ahmetaa/zemberek-nlp).
