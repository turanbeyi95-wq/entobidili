# Öneri 044 — 128 bitlik hazır parçalar: matris ve toplam

Durum: **öneri** (27.12.2026; araştırma hazır, derleyici kısmı yazılmadı) · Dayanak: topluluktan beklenen "C++ hızına yaklaşamazsınız" eleştirisi,
`belgeler/arastirma/bilim/olcumler.md` §7, kural B5, B7 · Kırıcı değil · Söz dizimi değişmez

**Kusur.** İşlemci iki ondalığı tek komutla işleyebiliyor; Entobi hep tek tek işliyor. Ölçüm (i5-11400H, 4096 öğe önbellekte, matris 200 × 200; öğe başına ns):

| iş | sanal makine | yerel | parçanın örneği | kazanç üst sınırı (sanal makine / yerel) |
|---|---|---|---|---|
| `Matris.çarp` iç döngüsü `c += x·b` | 17,5 | 0,45 | 0,18–0,25 | ~70–95× / ~2× |
| `Matris.topla` | 17,5 | 2,8–3,3 (tek koşu, bellek ayırma dahil) | 0,18–0,31 | ölçülecek |
| `tam` `toplam()` | 0,28 | **0,85** | 0,20 | 1,4× / 4× |
| `ondalık` `toplam()` | 1,32 | 1,37–1,39 | 0,44 | 3× / 3× |

Yan bulgu: `tam` dizide yerel `toplam()` sanal makineden 3 kat yavaş; düz C'nin örneği 0,34. Öneriden bağımsız düzeltilebilir.
**Düzeldi (27.12.2026, 4035d15, vektörsüz):** 0,56 → 0,28 ns/öğe (geliştirici oturumun ölçümü). Bu yüzden `tamToplam`ın beklenen kazancı 4 kattan ~1,4 kata indi; matris ve
`ondalık` hedefleri değişmedi.

**Ötekiler.** C++, Rust, Julia derleyicisi döngüyü kendisi vektörleştirir; ondalık toplamı ancak "sırayı değiştirebilirsin" izniyle (`-fassociative-math`)
vektörler ve sonuç değişir. NumPy, hazır parçayı kütüphanede tutar, kullanıcı döngü yazmaz.

**Kural.**
1. Parçalar derleyicinin içindedir, yalnız `standart/` çağırır. Kullanıcı `a.çarp(b)`, `d.toplam()` yazmayı sürdürür; "vektör" sözcüğünü görmez.
2. Sonuç bugünkünün bit bit aynısıdır: sanal makine = yerel = bugünkü sürüm, x86-64 = arm64. Hiçbir programın çıktısı değişmez.
3. Güvenlik denetimi kalkmaz: aralık denetimi parçaya girmeden bir kez yapılır, dışarıdaysa bugünkü ileti ve satırla panik.
4. Yalnız taban komutlar (SSE2, NEON; B28). Birleşik çarp-topla (FMA) yok: tek yuvarlama yapar, sonuç değişir.

**Parçalar.**

| parça | sağlar | x86-64 (SSE2) | arm64 (NEON) |
|---|---|---|---|
| `kat`: c[i] ← c[i] + x·b[i] | her öğe iki yuvarlama, sırayla çarpma ve toplama | `movupd`, `mulpd`, `addpd` | `ldr/str q`, `fmul`, `fadd` (`.2d`) |
| `öğe`: c[i] ← a[i] ∘ b[i], ∘ ∈ + − · ; c[i] ← c[i]·k | öğeler bağımsız | `addpd subpd mulpd` | `fadd fsub fmul` |
| `tamToplam`: 128 bit kesin toplam | bugünkü `Rt::Sum` ile aynı iki sözcük | `pand psrlq pxor paddq` | `and ssra add addv` |
| `ondalıkToplam`: `toplam.rs`nin ana döngüsü | (s, kalanlar, mutlak toplam); sonuç denetimi değişmez | `addpd subpd andnpd` | `fadd fsub fabs` |

**Neden doğru.**
- *Öğe öğe işler:* IEEE 754 işlemi şerit başına aynıdır, öğeler birbirine karışmaz. Tek ayrışma, iki işlenen de `SayıDeğil` iken hangisinin bitlerinin
  kaldığıdır; `bitleri()` hepsini tek değere çevirdiği için programdan görünmez (denendi).
- *`tam` toplamı:* alt 32 bitler işaretsiz, üst 32 bitler işaretli ayrı toplanır; 2^31 öğeden önce taşamaz, sonra 128 bitte birleşir. SSE2'de 64 bitlik
  işaretli kaydırma olmadığı için üst yarı 2^31 eklenmiş toplanır, sonda çıkarılır. `toplam()` yalnız sonuç sığmazsa panik verdiğinden (026) ara taşma sorunu yok.
- *Ondalık toplam:* 026'nın sözü "gerçek toplama en yakın ondalık"tır, yol değil. Dört şerit hatasız birleştirilir (TwoSum), sonra bugünkü pay denetimi
  aynen işler: payın iki ucu aynı ondalığa yuvarlanmıyorsa kesin yola düşülür. Yani şerit sayısı sonucu değiştiremez, yalnız kesin yola düşme sıklığını değiştirebilir.
  Bunun koşulu |gerçek − (s + c)| ≤ n²·2^-106·Σ|x|; kesin kesirlerle 80.000 düşmanca dizide aşılmadı, en büyük pay kullanımı düz biçimle aynı (0,08).
  Bu bir sınamadır, ispat değildir; kodda pay zaten iki katı alınıyor.

**Sınandı (örnek kodla).** `olc/parca/esit.cpp`: ±0, ±sonsuz, `SayıDeğil`, alt taşma yoğun 400.000 tur, 0–40 öğe; x86-64'te ve öykünücüde arm64'te fark 0;
beş bilinçli hatanın beşi yakalandı (az: B17'nin istediği 20, asıl kodda koşulacak).

**Başabaş.** 4 öğede kazanç yok, toplamlarda 8'e kadar zarar var. Öyleyse `kat` ve `öğe` her boyda, toplamlar 16 öğeden sonra vektörlü; altında düz döngü. Veri L3'ü
aşınca kazanç %10'a iner, bazen eksiye döner: darboğaz bellektir (2 milyon öğede `c = a+b` 0,87×).

**Kapsam dışı.**
- Elle yazılmış döngünün vektörlenmesi. Kullanıcı `s += a[i]` yazarsa bugünkü hızdadır; `toplam()` önerilir. Otomatik vektörleştirici ancak bu parçalar yayımlanıp
  gerçek programlarda döngü payı ölçülünce tartışılır (B7).
- `Matris.vektörleÇarp`: `t += …` sıralı yuvarlamadır, vektörlenirse sonuç değişir. AVX2: taban değil. Kullanıcıya açık vektör tipi: ayrı öneri ister.

**Uygulama sırası** (her adım kendi başına yayımlanabilir; kazanmayan adım geri alınır).
1. ~~`tam` `toplam()`ın yerel yavaşlığı~~ (4035d15).
2. `kat` + `Matris.çarp`: en büyük kazanç, iki yolda. Sanal makinede parça Rust'ın düz döngüsüdür (`std::arch` gerekmez, ölçülür).
3. `öğe` + `topla`, `çıkar`, `katı`. 4. `ondalıkToplam`. 5. `tamToplam` (kazancı ~1,4 kata indi; en sona, ölçüm gerektirirse).

**Bitti ölçütü.** `olcum/kiyas.py` ile yerelde 256 × 256 matris çarpımı en az 1,5×, sanal makinede en az 10× hızlı (aralık 1'i dışlayarak); 4 × 4 matris %3'ten çok
yavaşlamamış; ikili boyu artışı yazılmış. `matris_bulanik.py`, `toplam_bulanik.py`, `yerel_bulanik.py` iki yolda ve arm64 sarmalıyla temiz; en az 20 bilinçli hata.
**Vazgeçtirecek sonuç:** yerel çarpım 1,5×'in altında kalırsa parça yalnız sanal makineye girer.

**Yineleme.** `belgeler/arastirma/bilim/olc/parca/` içinde: `esit.cpp` (eşitlik), `hiz.cpp` (boya göre hız), `pay.py` (hata payı), `bugun.ent` (bugünkü hız); derleme satırları dosyaların başında.
