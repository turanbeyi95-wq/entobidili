# Öneri 037 — Dosyada dil sürümü: `entobi 1`

Durum: **uygulandı** (27.12.2026) · Dayanak: tüzük K14 (edisyonlu evrim), 1.0 öncesi kararlar #11

```entobi
entobi 1                 // isteğe bağlı; dosyanın ilk satırı

yaz("merhaba")
```

## Kural

1. Dil sürümü tam sayıdır: 1, 2, 3… Entobi'nin yayın numarasından (0.3.0) ayrıdır ve yalnız eski programı bozan bir dil değişikliğinde artar.
2. Satır yoksa dosya **1. sürümdür**, sonsuza dek. Bugün yazılmış hiçbir program sonradan anlam değiştirmez.
3. Dosya başınadır. Bir program farklı sürümlü dosyalardan oluşabilir; modüller tek tek taşınır.
4. Derleyici bilmediği sürümü tek hatayla geri çevirir (S039): "derleyicinizi yenileyin". Dosyanın geri kalanı için ileti yazılmaz, çünkü o
   satırları okuyacak kuralları bilmez.
5. `entobi` ayrılmış sözcük değildir; yalnız dosyanın başında, ardında sayı varken özeldir.
6. Sürüm yazımı ve anlamı belirler; standart kütüphanedeki adlar sürüme bağlı değildir (ekleme zaten eski programı bozmaz).

Bugün tek sürüm vardır, satırı yazmanın bir etkisi yoktur. Kural şimdi konur çünkü 4. madde ancak **eski** derleyici satırı tanıyorsa işler:
2. sürüm çıktığında, bugünkü derleyiciyi kullanan biri onlarca yabancı söz dizimi hatası yerine nedeni görür.

## Başka diller

- Rust: `edition` eksikse 2015 sayılır; bu yüzden eski kod bozulmadı. Bedeli: yeni başlayan, dosyayı araçsız derlerse yanlışlıkla eski sürümü kullanır
  (derleyiciye uyarı eklenmesi iki kez önerildi). Entobi'de aynı bedel 2. sürümle gelir; o gün `yeni dosya` kalıbı satırı yazar.
- Go: `go.mod`da `go` satırı yoksa 1.16 sayılır; derleyici dosyanın gerçekten hangi sürümle yazıldığını bilemediği için kimi davranışı kapalı tutar.
  Buradaki ders: varsayılan ilk günden belli olmalı.
- Python 2 → 3: aynı `.py` dosyasının hangisi olduğu yazılı değildi; iki sürüm bir programda birleşemedi. Madde 3 bunun içindir.
- C, C++: sürüm dosyada değil derleme komutundadır (`-std=`); aynı dosya iki komutla iki anlama gelir (K17'ye aykırı).

Kaynaklar: Cargo Reference "The Manifest Format"; internals.rust-lang.org 10666 ve 20309; go.dev `mod_go_version_missing.txt`.

## Seçilmeyenler

- Proje dosyasında tutmak (Rust, Go): paket dosyası henüz yok; tek dosyalık program Entobi'nin asıl kullanımı.
- Yorum biçimi (`//# entobi 1`): yorumun anlam taşıması dilin başka yerinde yok.
- Yıl (`entobi 2027`): sırası belli değil, "hangi yıllar var?" sorusunu doğurur.
- Satırı zorunlu tutmak: ilk programın ilk satırı açıklanamayan bir satır olurdu.
