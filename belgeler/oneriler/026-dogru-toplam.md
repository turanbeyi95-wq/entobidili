# Öneri 026 — `toplam()` gerçek toplamı verir

Durum: **uygulandı** (27.12.2026) · Dayanak: `sin`, `cos`, `log`, `üs` için verilen söz (sonuç gerçek değere en yakın ondalık) · Kırıcı değil

**Kusur.**

```entobi
yaz([0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.1].toplam())   // 0.9999999999999999
yaz([1.0e16, 1.0, -1.0e16].toplam())                               // 0.0, sırası değişince 1.0
yaz([9223372036854775807, 1, -1].toplam())                         // panik, oysa toplam sığıyor
```

Aynı ölçümler başka sırayla gelince başka sonuç çıkıyor; ortalama, sapma, denge hesabı bundan kuruluyor.

**Ötekiler.** Python 3.12'nin `sum`ı düzeltmeli toplar (Neumaier), kesin sonuç için ayrı `math.fsum` vardır. Julia ve NumPy ikili ağaç biçiminde toplar (hata küçülür, bitmez, sıraya bağlı kalır). C, Rust, Go, Java düz toplar.

**Kural.** `toplam()` öğelerin gerçek toplamına en yakın ondalıktır (tam ortada çift olan). Sonuç öğelerin sırasından bağımsızdır, her makinede aynıdır. Ara toplam taşsa da sonuç doğrudur; gerçek toplam ondalığa sığmıyorsa `sonsuz`.
Öğelerden biri `SayıDeğil` ise ya da iki işaretli sonsuz varsa `SayıDeğil`. Boş dizide `0.0`; sonuç sıfırsa hep `0.0` (eksi sıfır değil). `tam` dizide yalnız sonucun kendisi sığmıyorsa panik.

`+` ile elle yazılan döngü eskisi gibidir: her `+` kendi başına yuvarlanır. İki ayrı ad (`toplam`, `kesinToplam`) açılmadı: kullanıcı doğru olanı aramak zorunda kalmamalı (K4).

**Uygulama** (`src/matematik/toplam.rs`; iki yol da aynı kaynaktan).
1. Hızlı: `s` ve her adımın kesin kalanlarının toplamı `c` (Ogita, Rump, Oishi 2005). Gerçek toplam ile `s + c` farkı en çok n²·2^-106·Σ|x|; iki katı pay alınır. Payın iki ucu aynı ondalığa yuvarlanıyorsa sonuç odur.
2. Değilse kesin: her öğe, ondalığın bütün aralığını kaplayan (2^-1074 … 2^1088) 32 bitlik basamaklı tam sayıya eklenir, sonuç bir kez yuvarlanır (Neal 2015'in küçük biriktiricisi).
