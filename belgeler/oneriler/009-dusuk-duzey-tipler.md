# Öneri 009 — Düşük düzey tipler: dar sayılar, bit işlemleri, yerleşim, dilim, ham bellek

Durum: **adım 1, 2 ve 3 uygulandı** (25.12.2026; sonuçlar §4.9, §5.12–5.14, §6.7), adım 4 uygulandı (§7.9, §7.10) · Dayanak: tüzük K1, K3–K6, K8, K9, K16–K18; tartışma S3; TASARIM §11 B; araştırma `arastirma/yerel-derleme.md` §7,
`arastirma/rattle-2026-12-21.md` (üçüncü okuma) · Bağımlı: öneri 005 (değer anlamı), 008 (sözleşme, taslak)

B aşaması dört adımda gelir; her adım tek başına kullanılır. Dördü de burada bütünüyle tanımlıdır.

| Adım | Ne gelir | Ne yazılabilir olur |
|---|---|---|
| 1 | Dar sayılar, bit işlemleri, `dizi<bayt>`, ikili dosya | sıkıştırma, sağlama toplamı, resim ve ses dosyası, ağ paketi |
| 2 | Yerleşimi belli yapı, bit alanı, sabit boylu dizi | sayfa tablosu, kesme tablosu, dosya başlığı |
| 3 | `dilim<T>`: kopyasız parça | bellek ayırıcı, ayrıştırıcı |
| 4 | `güvensiz`, aygıt belleği (`aygıt<T>`), ham bellekten dilim (`bellek<T>`) | ekran belleği, donanım kaydı |

## 1. Bugün ne var, sorun ne

- Tek tam sayı tipi `tam` (64 bit). 50 milyon baytlık veri `dizi<tam>`da 382 MB tutuyor (ölçüldü); yarısından çoğu boş.
- Bit işlemi yok: `6 & 3`, `1 << 4`, `6 ^ 3`, `~5` sözdizimi hatası. Donanım kayıtları, bayraklar, sıkıştırma ve özet işlevleri yazılamıyor.
- İkili dosya okunamıyor; statik görsel sunma ve dosya yükleme bu yüzden bekliyor (ACIK_ISLER).

## 2. Ölçütler

1. Kabul edilen programda sayı hesabı ya matematikteki sonucu verir ya da panik olur; sessiz yanlış yoktur (K1, K6).
2. Dar sayı kullanmayan program değişmez: anlam, hız, tanı aynı kalır.
3. Öğrenilecek kural sayısı az olur; sık yapılan hatalar (işaretsiz çıkarma, iki baytı toplama, baytlardan sayı kurma) doğal yazımla doğru çalışır.
4. Sanal makine ile yerel derleme aynı sonucu verir (K17).

## 3. Emsal

| Dil | Dar sayıda `a + b` | Dönüşüm | Çıkan ders |
|---|---|---|---|
| C | `int`e yükselir, taşma tanımsız | sessiz kırpma | Yükseltme kullanışlı, sessiz kırpma kusur kaynağı |
| Rust, Swift | işlenenin tipinde; taşma panik (Rust'ta yayın derlemesinde sarar) | açık; Rust `as` sessiz kırpar | `u32`de `3 - 5` panik verir |
| Zig | geniş işlenenin tipinde; `+%` sarar, `+\|` doyar | kayıpsızsa örtük | Kayıpsız genişletme örtük olabilir |
| Ada | taban tipte hesaplanır, **yere koyarken** aralık denetlenir | atamada denetim | Ara hesap taşmaz; önerinin çekirdeği |
| Rattle | sığdığı ispatlanır | `as` için sığdığı ispatlanır | Sözleşme matematiksel sayıyla konuşur; kodun `+`sı da öyle olursa ikisi birleşir |

`&`in önceliği: C'de `a & b == c`, `a & (b == c)` demektir. Go bunu düzeltti (`&`, `<<` çarpma düzeyinde).
Boy ve sıra numarası işaretli kalır (`uzunluk()` → `tam`); C++ kurulundaki P1428 işaretsiz boyun karışık ifadelerde yarattığı hataları anlatır, Go ve Swift de işaretlidir.

## 4. Adım 1: dar sayılar ve bit işlemleri

### 4.1 Tipler

| | 8 bit | 16 bit | 32 bit | 64 bit |
|---|---|---|---|---|
| işaretli | `tam8` | `tam16` | `tam32` | `tam` |
| işaretsiz | `bayt` | `doğal16` | `doğal32` | `doğal64` |

Her tipin tek adı vardır (K4). `tam64` yazan `tam`a, `doğal8` yazan `bayt`a, `u8`/`int32`/`uint64_t` yazan karşılığına makine düzeltmesiyle yönlendirilir.
Dar ondalık (`ondalık32`) bu önerinin dışındadır.

### 4.2 Aritmetik değerle çalışır: dar sayı saklanır, hesap genişte yapılır

```
değişken a: bayt = 200
değişken b: bayt = 100
yaz(a + b, b - a, (a + b) / 2)      // 300 -100 150
değişken ort: bayt = (a + b) / 2    // 150, sığar
a += b                              // panik: taşma: 300, 'bayt' en çok 255 olabilir
```

1. `+ - * / % <<` ve tekli eksi `tam`da hesaplanır. 32 bitten dar iki sayının toplamı ve farkı hiç taşmaz.
2. **Kayıpsız genişleme örtüktür** (`bayt` → `doğal16`, `tam32`, `tam`, `doğal64`…). Kayıp olabilecek yön açık yazılır: `x.bayt()`, sığmazsa panik.
3. **Geri koyma:** işlem ifadesinin bütün işlenenleri (yazılı sayılar ve kaydırma sayısı dışında) hedefe örtük geçebiliyorsa sonuç da konabilir; sığmazsa taşma
   paniğidir (K6). `b += e`, `b = b + e` demektir. `b = uzunluk + 1` derleme hatasıdır; öneri `(uzunluk + 1).bayt()`.
4. **Yazılı sayının tipi yoktur**: yalnız yazılı sayılardan kurulu ifade sınırsız hesaplanır ve konduğu tipe sığmalıdır (`değişken b: bayt = 300 - 100` geçerli, `= 300`
   derleme hatası). Tipi yazılmamış, değeri derlemede belli `sabit` de böyledir (Go gibi): `sabit VAR = 4` her genişlikte kullanılır.
5. **`doğal64` `tam`a sığmaz.** İfadede ya da hedefte `doğal64` varsa bütün hesap `doğal64`te yapılır; ara sonuç eksiye düşerse paniktir. İşaretsiz dar tipler ve
   yazılı sayılar katılabilir, `tam` ve işaretli tipler katılamaz (`x.doğal64()` ya da `x.tam()` yazılır). Hesap tipi ifadenin tamamına bakılarak seçilir, işlenen sırası
   fark etmez.
6. **Karşılaştırma** bütün tam sayı tipleri arasında serbesttir ve matematikteki sonucu verir; iki yanı ayrı ayrı hesaplanır.

`değişken c = a + b` yazılırsa `c` `tam`dır.

### 4.3 Bit işlemleri genişlikle çalışır

| Yazım | Anlam | Sonucun tipi |
|---|---|---|
| `a & b`, `a \| b`, `a ^ b` | ve, veya, farklı | ikisini de kayıpsız alan en dar tip; hiç taşmaz |
| `~a` | bütün bitleri çevirir | `a`nın tipi (`~bayt` 0–255 kalır) |
| `a >> n` | `a / 2ⁿ`, tabana yuvarlanır (dilin `/`si gibi) | `a`nın tipi |
| `a << n` | `a × 2ⁿ`; sığmazsa taşma paniği | aritmetik (4.2) |

- **Kaydırma sayısı** her tam sayı tipi olabilir ve tip kuralına girmez. Eksiyse panik; bit sayısından büyükse de tanımlıdır (`>>` 0 ya da -1 verir). C'de bu tanımsızdır,
  x86 `n mod 64` alır; ikisi de sessiz yanlıştır.
- `<<` öteki dillerde üst bitleri sessizce atar. Burada aritmetikle aynı kurala uyar; bit atmak isteyen `sarmalıKaydır` yazar. Panik iletisi bunu önerir.
- Yazılı sayı karşısındaki işlenenin tipini alır: `kayıt & ~4`te `~4` kaydın genişliğindedir. Sığmıyorsa `tam`dır (`bayt | 300`).
- **`~` sonucu örtük genişlemez.** `r: doğal32`, `m: bayt` iken `r & ~m` derleme hatasıdır: `~m`nin üst bitleri 0 mı 1 mi olmalıydı, belli değildir. Öneri `~m.doğal32()`.
  `x & ~m` (x de `bayt`) üst bitleri zaten 0 yapar, serbestçe genişler. `>>`ten geçmiş `~` ise genişlemez (`(~m >> 1) & 15`; C'nin bilinen tuzağı).
- Genişliği belli olmayan `~` yazılamaz: `yaz(~5)`, `~0 >> 8`, `~(a + b)`. Sayı açık yazılır (`0xFF_FFFF`) ya da dönüştürülür (`~(a + b).doğal16()`).
- **Öncelik:** karşılaştırmadan sıkıdır (`a & 4 != 0` beklendiği gibidir). Bit işleçleri birbirleriyle ve `+ - * / %` ile **ayraçsız karışamaz**
  (`(a << 8) | b`): C, Go ve Python burada ayrıştığı için okuyan yanılabilir. Derleyici ayracı koyan düzeltmeyi verir.
- `&=`, `|=`, `^=`, `<<=`, `>>=` vardır. `ve`/`veya`/`değil` yalnız mantık değerleri içindir.

### 4.4 Genişliğe bağlı yöntemler

Alıcının tipinde çalışır, güvensiz sayılmaz (K6). Dar sayılardan hesaplanmış ifadede yazılamaz (`(a + b).sarmalıTopla(c)`: 8 bitte mi 64 bitte mi?); `a.sarmalıTopla(b)` yazılır.

- Sarma: `sarmalıTopla`, `sarmalıÇıkar`, `sarmalıÇarp`, `sarmalıKaydır`; bit atarak çevirme `x.sarmalıBayt()`, `x.sarmalıDoğal32()`, `x.sarmalıTam()`….
- Doyma: `doyumluTopla`, `doyumluÇıkar`. Taşıma: `taşmalıTopla`, `taşmalıÇıkar` → `değer` ve `taştı` alanlı yapı (çok sözcüklü hesap için).
- Bitler: `bitDöndürSola(n)`, `bitDöndürSağa(n)`, `birSayısı()`, `baştakiSıfır()`, `sondakiSıfır()`, `baytlarıÇevir()` (ağ sırası).

```
fonksiyon fnv(veri: dizi<bayt>) -> doğal32
    değişken h: doğal32 = 0x811c_9dc5
    her b veri içinde
        h = (h ^ b).sarmalıÇarp(0x0100_0193)
    son
    döndür h
son
```

### 4.5 Kaplar, metin, dosya

- `dizi<bayt>` öğe başına 1, `dizi<doğal16>` 2, `dizi<tam32>` 4 bayt tutar (yerel derleme). Sanal makine sonucu aynı verir, belleği küçültmesi sonraya kalabilir.
- `d.toplam()` dar tiplerde `tam` döner. `[a, b]`nin öğesi ikisini de kayıpsız alan en dar tiptir. Harita anahtarı her tam sayı tipi olabilir.
- `metin.baytlar() -> dizi<bayt>`; `d.metneÇevir() -> metin fırlatır Hata` (geçersiz UTF-8 hatadır). `dosyaBaytOku(yol)`, `dosyaBaytYaz(yol, veri)`.
- `x.metin()` onlu yazar; `x.onaltılı()` → `"ff"`, `x.ikili()` → `"1111"`, istenirse en az basamak sayısıyla: `x.onaltılı(2)`.
- Örtük genişleme yalnız tek sayıdadır: `dizi<bayt>` ile `dizi<tam>` karşılaştırılamaz (T056), `değiştir x: tam`a `bayt` verilemez (T098); bugün `tam`/`ondalık` nasılsa öyle.
- `eşle b`de `b`nin tipine sığmayan kalıp derleme hatasıdır. `her i 0..n`: `n` `doğal64` ise `i` de, değilse `tam`. Dizi ve metin sırası her tam sayı tipi olabilir; `tam`a sığmayan
  `doğal64` sıra panik (adım 2'de eklendi, §5.14).
- Genel gövdede hesap sonucunu saklayan tipi yazar: `değişken t: T = a + b`. Yazmazsa `T = bayt` için derlenmez (bugün `tam` ve `ondalık` ile çalışan gövde çalışmayı sürdürür).
- `doğal64` → `ondalık` açık yazılır (kayıp olabilir, K5).

### 4.6 Uyum

`bayt`, `tam8`… yeni yerleşik tip adlarıdır; bu adla değişken tanımlayan program A004 alır. Depodaki `.ent` dosyalarında `bayt` yalnız yorumlarda geçiyor, ötekiler hiç.
`& ^ ~ << >>` bugün sözdizimi hatasıdır; `|` sözcükleyicide var, dilde kullanılmıyor. `>>` tek simge yapılmaz: `dizi<dizi<tam>>` kapanışı bozulur; ayrıştırıcı ifade içinde
bitişik iki `>`i birleştirir.

### 4.7 Uygulama

1. `Ty::Int` → `Ty::Int(Sayı)`; önce yalnız `tam` açık, var olan testler aynı bayt kodunu üretmeli.
2. Denetçi: 4.2–4.4'ün kuralı tek işlevde, modeldeki `coz`/`koy` ile aynı ayrımda; T kodları ve düzeltmeler.
3. Sanal makine: değer yine 64 bit. Yeni komut yalnız sığma denetimi, `doğal64` işlemleri ve bit işlemleri; ana döngü yavaşlarsa birleştirilir (24.12 dersi).
4. Yerel: dizide 1/2/4 baytlık yükleme ve saklama; yazmaçta hep 64 bit. Sığma denetimi tek karşılaştırma ve dallanmadır.
5. Kitaplık (4.4, 4.5), rehber, kılavuz.

### 4.8 Modelle sınama

`sinav/deney/sayi_modeli.py` kuralın çalışan hâlidir: elle yazılmış 106 beklenti ve rastgele ifadeler. 2 000 000 ifadede (tohum 1–8, 250 000'er) kabul edilen her ifade ya
matematikteki sonucu ya da haklı bir panik verdi; işlenen sırası sonucu değiştirmedi; işlenenleri baştan genişletmek sonucu değiştirmedi. Modele konan 26 bilinçli hatanın
26'sı yakalandı (`--boz`). Sınanmayanlar: karşılaştırma, tipsiz `sabit`, doyumlu ve taşmalı yöntemler, kaplar.

İlk taslak bu sınamadan geçmedi. Bağımsız denetim (1 tur, 24.12) şunları buldu: `r & ~m` üst bitleri sessizce siliyordu; `a & b`nin tipi yazılı değildi; 32 bitlik sarmalı çarpma
ara ifadede 64 bitte sarıyordu; `doğal64` hedefte ara hesap `tam`da kalıp gereksiz panik veriyordu; ilk model 14 bilinçli hatanın 10'unu kaçırıyordu. Yeni model
`~0 >> 8` ile `(~x >> 31) & 15`i de buldu. Çözüm, aritmetiği değere, bit işlemini genişliğe bağlayan bugünkü ayrımdır.

### 4.9 Uygulama sonucu (25.12.2026)

| Ölçüt (§10) | Sonuç |
|---|---|
| 1. Eski programlar | aynı bayt kodu, hız değişmedi |
| 2. Model = sanal makine = yerel | `sayi_bulanik.py`: 0 fark |
| 3. Bilinçli hatalar | 128 mutantın 122'si yakalandı (%95). Kalan 6: ikisine test eklendi; üçü eşdeğer; biri yalnız 2^100 sabitinde ayrışır (sınanmıyor) |
| 4. 50 milyon baytlık dizi | yerelde 382 MB → 48 MB, 0,204 sn → 0,073 sn; sanal makinede öğe başına 8 bayt sürüyor |
| 5. CRC-32, SHA-256, Base64 | Python ile aynı, iki yolda (`testler/ozetler.ent`) |

Taslaktan ayrılanlar:

- `metneÇevir` genel `Hata` değil `MetinHatası.GeçersizBayt(sıra)` fırlatır: hatanın yeri kaybolmaz.
- `sarmalı…` yöntemlerinin argümanı da geri koyma kuralına (4.2/3) uyar.
- `her i 0..h`de `h` `doğal64` olamaz; `h.tam()` yazılır (4.5 `i`nin de `doğal64` olmasını istiyordu).
- `doğal64` kaydırma sayısı 2^63 ve üstündeyse panik olur.
- Yalnız yazılı sayılardan kurulu düz ifadede (`yaz(100 % 0)`) sıfıra bölme çalışma anı paniğidir; dar bir hedefe konuyorsa derleme hatası.
- `taşmalıTopla`, `taşmalıÇıkar` ertelendi: tek kullanımı çok sözcüklü hesap, adım 2'nin yapılarıyla birlikte ele alınır.
- Yerelde `değiştir d[i]` ile geçen dar öğe geçici bir sözcükle gider, çağrıdan sonra geri yazılır.

## 5. Adım 2: yerleşimi belli yapı

Durum: uygulandı (25.12.2026). Modeli C derleyicisiyle sınandı (§5.9); uygulama: `bitler` §5.12, `dizi<T, N>` §5.13, `yerleşim` §5.14.

### 5.1 Ne işe yarar

Bugün bir dosya başlığını okumak için her alanın kaçıncı baytta olduğu elle hesaplanır (`v[24].doğal16() | (v[25].doğal16() << 8)`). Bir sayı kayarsa program çalışır ve
yanlış okur. İşlemcinin tabloları (kesme, sayfa) da baytların tam yerini ister. Bu adım yeri tanıma yazdırır, gerisini derleyici hesaplar ve denetler:

```
yapı KesmeGirdisi yerleşim 16
    adresDüşük: doğal16
    seçici: doğal16
    yığın: bayt
    bayraklar: KesmeBayrakları
    adresOrta: doğal16
    adresYüksek: doğal32
    _: doğal32
son

bitler KesmeBayrakları: bayt
    tür: 4 bit
    _: 1 bit
    düzey: 2 bit
    var: mantık
son

sabit KESME_KAPISI = 14

değişken g = KesmeGirdisi.yeni()
g.bayraklar.tür = KESME_KAPISI
g.bayraklar.var = doğru
yaz(g.bayraklar.sayı().onaltılı())    // 8e
dene dosyaBaytYaz("tablo.bin", g.baytlar())
```

### 5.2 `yerleşim`: baytların yeri

1. **Boy zorunludur** ve alanların toplamına eşit olmalıdır; değilse derleme hatası her alanın başladığı baytı listeler. Sayı donanım kitabından ya da biçim tanımından
   gelir, alanlar elle yazılır; ikisi birbirini denetler.
2. Alanlar bildirim sırasıyla bitişiktir, **gizli boşluk yoktur**. C'nin hizalamak için bıraktığı boşluk `_` alanı olarak yazılır (unutulursa toplam tutmaz). Hizasız alan
   serbesttir. "C düzeni" ve "sıkışık" diye iki kavram olmaz.
3. Alan tipi: tam sayı tipleri, `bitler`, yerleşimli yapı ve bunların sabit boylu dizisi. `mantık` yalnız `bitler`de yazılır (bir baytta 0 ve 1 dışındaki değerler anlamsız
   kalırdı); `ondalık` sonraya kalır. Metin, dizi, harita, `T?` ve çeşit olamaz. Sonuç: **her bayt dizilimi geçerli bir değerdir**; okuma hata üretmez.
4. **Uç sırası dilin tanımıdır**: çok baytlı sayı küçük uçludur, makineye göre değişmez. Ağ ve bazı dosya biçimleri terstir; orada alana yazılır:
   `kaynakKapısı: büyükUçlu doğal16`. Yöntemle çevirmek (`baytlarıÇevir()`) unutulunca sessiz yanlış olurdu (K6).
   `büyükUçlu` **yerin** özelliğidir, tipin değil: çevirme yalnız değer baytlara yazılırken ve baytlardan okunurken yapılır, alanı kullanan kod olağan sayı görür. Bu yüzden
   `adres: dizi<büyükUçlu doğal16, 8>` alanının değeri olağan bir `dizi<doğal16, 8>`dir. 16, 32 ve 64 bitlik sayının ve `bitler`in önüne yazılır; `bitler`de önce bütün
   sayı çevrilir, bitler o sayıda sayılır (IPv4 parça sözcüğü `40 00` → 0x4000 → bit 14). Değişken, parametre ve dönüş tipinde yazılamaz.
5. `_` ayrılmış alandır, birden çok olabilir, okunamaz ve yazılamaz; kurucuda yeri yoktur (sıralı argümanlar onu atlar). Yeni değerde 0'dır; baytlardan gelen değerde ne ise
   **korunur**. Donanımın 1 istediği ayrılmış bite ad ve varsayılan verilir (`hep1: 1 bit = 1`).
6. Yöntem, `uygula` ve alan varsayılanı olağan yapıdaki gibidir. Tip parametresi alamaz (boy bilinmezdi). En az bir adlı alan ister. En büyük boy 65 536 bayttır; sınır
   sonra yükseltilebilir.

`yerleşim` yazılmayan yapının bellek düzeni söz değildir; derleyici değiştirebilir.

### 5.3 `bitler`: bir sayının içindeki alanlar

1. Taban `bayt`, `doğal16`, `doğal32` ya da `doğal64`tür. Alanlar **düşük bitten yükseğe** yazılır; genişliklerin toplamı tabana eşit olmalıdır (hata her alanın bit aralığını
   listeler: `düzey: 5–6`). Intel ve AMD kitapları tabloyu yüksek bitten çizer; tanı bunu hatırlatır.
2. Alan `n bit` ya da `mantık`tır (1 bit). `n bit` alan, sığdığı en dar işaretsiz tipte okunur: 4 bit → `bayt`, 12 bit → `doğal16`, 40 bit → `doğal64`.
3. Alana koymak, okunduğu tipe koymak gibidir (§4.2), üstüne genişlik denetlenir: `tür = 16` derleme hatası, `tür = x` sığmazsa panik. Bit atılmaz.
4. Alan yazmak ötekileri ve ayrılmış bitleri değiştirmez. Bit sayan ve döndüren yöntemler (`baştakiSıfır`, `bitDöndürSola`) alanın genişliğinde değil, okunduğu tipte çalışır.
5. `x.sayı()` taban tipteki sayıyı, `Tip.sayıdan(n)` o sayının değerini verir; her sayı geçerlidir.
6. Kurucu, alan varsayılanı, `açık` ve yöntem yapıdaki gibidir: `KesmeBayrakları(tür: 14, düzey: 0, var: doğru)`.
7. Olağan tip olarak kullanılır: değişken, parametre, dizi öğesi, `T?`, görev argümanı. Harita anahtarı olamaz (`b.sayı()` olur), `eşle`de kalıp değildir.

### 5.4 `dizi<T, N>`: boyu tipte yazılı dizi

`girdiler: dizi<SayfaGirdisi, 512>`. `N` yazılı sayı ya da değeri derlemede belli `sabit`tir, en az 1. `T`, yerleşimde yazılabilen bir tiptir.

- `d[i]` (eksi numara sondan), `d[i] = x`, `d[i].alan = x`, `d.uzunluk()`, `her x d içinde`, `her değiştir x d içinde`, `==` çalışır. Sınır dışı panik; sıra derlemede
  belliyse derleme hatası.
- Boyu değiştiren yöntem yoktur; tanı `dizi<T>`yi gösterir.
- `N` tipin parçasıdır; genel fonksiyon `T` yerine `dizi<bayt, 16>` alabilir ama `N` için parametre yazamaz.
- `[değer; n]`, değerin `n` kopyasıdır (uygulamada eklendi: `dizi<bayt, 4096>`i tek başına kurmanın başka yolu yoktu). Beklenen tip `dizi<T, N>` ise `n` derlemede belli ve
  `N`ye eşit olmalıdır; değilse sonuç olağan `dizi<T>`dir ve `n` çalışırken belli olabilir.
- `[1, 2, 3]` yazımı, beklenen tip `dizi<T, 3>` ise ona dönüşür; öğe sayısı tutmazsa derleme hatası. `d.dizi()` öğeleri `dizi<T>`ye kopyalar. Kendiliğinden dönüşüm yoktur.

### 5.5 Baytlarla alışveriş

| Yazım | Sonuç |
|---|---|
| `x.baytlar() -> dizi<bayt>` | değerin baytları, tam `boy` tane |
| `Tip.baytlardan(veri, sıra) -> Tip?` | `veri[sıra]`dan başlayan değer; veri yetmiyorsa ya da `sıra` eksiyse `yok`. `sıra` her tam sayı tipi olabilir (dosyadaki `doğal64` uzaklık), yazılmazsa 0. `veri` `dizi<bayt, N>` de olabilir |
| `Tip.yeni() -> Tip` | varsayılanı olan alan onu, ötekiler 0 alır. Kurucu ise bugünkü gibi varsayılansız her alanı ister |
| `Tip.boy -> tam` | bayt sayısı (derlemede belli) |
| `b.sayı()`, `Tip.sayıdan(n)` | yalnız `bitler`; üsttekiler `bitler`de de vardır |

`Tip.ad` yazımı bugün çeşitlerde var (`DosyaHatası.Bulunamadı`), genişletilir. Kısa veri dosyadan gelen girdidir, programcı hatası değildir (K3): bu yüzden panik değil `yok`.
Bu adlarda yöntem tanımlanamaz; alan adı olabilirler.

**Gizli alan gizli kalır.** Kullanan modülün göremediği bir alan varsa (iç tiplerde de), `yeni`, `baytlardan`, `baytlar`, `sayı` ve `sayıdan` o modülde kullanılamaz (A006);
yoksa kurucunun koruduğu değişmez baytlarla delinirdi. Tanımlayan modül isterse açık bir işlev verir. `_` gizli alan sayılmaz, `boy` hep açıktır.

```
yapı ElfBaşlığı yerleşim 64
    kimlik: dizi<bayt, 16>
    tür: doğal16
    makine: doğal16
    …
son

değişken b = ElfBaşlığı.baytlardan(dene dosyaBaytOku("/bin/true"))
eğer b != yok ise
    yaz(b.makine)      // 62: x86-64
son
```

### 5.6 Değer anlamı

- Yerleşimli yapı, `bitler` ve `dizi<T, N>` değerdir (öneri 005): atama ve argüman kopyadır, `değiştir` ödünçtür.
- `==` **bütün bitlere** bakar, ayrılmışlar dahil. Böylece `a == b` ile `a.baytlar() == b.baytlar()` hep aynı sonucu verir. Farkı görünmez kalmasın diye `yaz(x)` sıfır olmayan
  ayrılmış alanı `_: 1` diye yazar.
- `değiştir g.seçici` serbesttir; **Bit alanı `değiştir` ile verilemez**,
  yerel ödünçle de bağlanamaz (`değiştir t = g.bayraklar.tür`): çağrılan `bayt` görür, 200 yazabilir, hata alanın genişliğini bilmeyen kodun dönüşünde çıkardı. Tanı yerel değişken önerir. `g.bayraklar.tür += 1` serbesttir.

### 5.7 Tanılar

| Yanlış | Tanı |
|---|---|
| Toplam tutmuyor | her alanın başladığı bayt, toplam ve fark; fark hizalama boşluğuna denk geliyorsa `_: …` önerisi |
| Bit toplamı tutmuyor | her alanın bit aralığı, eksik ya da fazla bit sayısı |
| `yerleşim` yazılmamış yapıda `.baytlar()` | `yapı X yerleşim n` önerisi |
| Alanda `mantık`, `metin`, `dizi<T>` | yerine yazılacak: `bayt` ya da `bitler`, `dizi<bayt, n>` |
| `x.alan`da `_` | ayrılmış alanın okunamadığı; ad vermek önerilir |

### 5.8 Uygulama notları

- Ham bellek gelene kadar (adım 4) baytlar yalnız `baytlar`, `baytlardan`, `sayı` ve `sayıdan`da görünür. Bu yüzden değer **açılmış** tutulur: yerleşimli yapı bugünkü yapı
  (`_` gizli alan), `dizi<T, N>` bugünkü dizi, `bitler` tek sayı. Paketleme ve açma derleyicinin ürettiği işlevdir. Alan erişimi, kopya, ödünç ve eşitlik için yeni yol
  gerekmez; modelin 4. sözü iki gösterimin eş olduğunu sınar. Adım 4'te adres üzerinden erişim aynı uzaklık çizelgesini kullanır.
- Yeni sözcükler (`bitler`, `yerleşim`, `bit`, `büyükUçlu`) bağlamsaldır; bu adda değişkeni olan program kırılmaz. Tek kırılma `_` adlı alanı `yerleşim`e taşımaktır; olağan
  yapıda `_` bugünkü gibi kalır.

### 5.9 Modelle sınama

`sinav/deney/yerlesim_modeli.py` kuralın çalışan hâlidir. Hakem gcc'dir: her rastgele tanım C'de `packed` yapı olarak da derlenir; alan okuma ve yazma bayt bayt karşılaştırılır.
3 200 rastgele tanımda (tohum 21–24) okunup yazılan 23 819 alanın hepsi aynı. `<elf.h>`nin alan yerleri, `/bin/true` başlığı, kesme kapısının `8e` baytı ve sayfa girdisi
elle yazılmış tablodadır. Modele konan 22 bilinçli hatanın 22'si yakalandı (`--boz`). Modelin sınamadıkları: görünürlük, `değiştir` ve kopya, dönüşüm kuralları, tanı metinleri;
bunlar uygulamada testle sınanır.

Bağımsız denetim (1 tur, 25.12) ilk taslakta altı boşluk buldu, hepsi düzeltildi: gizli alan baytlarla deliniyordu; `dizi<büyükUçlu …>` tanımsızdı; `sıfır()` varsayılanları
atlıyordu (yerine `yeni()`); büyük uçlu `bitler` yazılamadığı için IPv4 parça sözcüğü sessizce yanlış okunuyordu; bit alanından yerel ödünç açıktı; dosyadan gelen dev uzaklık
`yok` yerine panik veriyordu. İlk modelin eşitlik sınaması boştu: değeri zaten bayt olarak tutuyordu.

Emsal: Zig'de `packed struct` alanları düşük bitten yükseğe dizilir, yazılan taban toplam genişliğe derlemede eşit olmak zorundadır, eşitlik taban sayıya bakar
([langref değişikliği](https://git.jakstys.lt/motiejus/zig/commit/a8621731ec9726288614c8c1b88ae8293ebbf606/); dil başvurusunun güncel hâli okunmadı). Ada uç sırasını tipe yazar ve iç
tipe kendiliğinden geçirmez ([Scalar_Storage_Order](https://gcc.gnu.org/onlinedocs/gcc-16.1.0/gnat_rm/Attribute-Scalar_005fStorage_005fOrder.html)). Rust'ta zerocopy'nin `FromBytes`ı her bayt
dizilimi geçerli olan tipler içindir ([belge](https://rust.docs.kernel.org/zerocopy/trait.FromBytes.html)); 5.2/3 bunu her yerleşimli tipte zorunlu kılar.

### 5.10 Reddedilenler

| Seçenek | Neden |
|---|---|
| Boyu yazmamak, derleyicinin hesaplaması | Eksik alan sessiz kayma olur; boy tek bağımsız denetimdir |
| Alan başına uzaklık yazmak (Ada `at … range`) | Uzun; iki alan üst üste yazılabilir; toplam denetimi aynı hatayı yakalar |
| `birleşim` (union) | `Tip.baytlardan(x.baytlar())` aynı işi görür, neyin okunduğu belli |
| Bit alanında `çeşit` | Tanımsız bit dizilimi geçersiz değer olurdu; `sabit` adlar yeter, sonra yeniden bakılır |
| Eşitlikte ayrılmış bitleri atlamak | Eşit iki değerin baytları farklı olurdu |
| Bit alanını `n bit` adlı bir tip yapmak | Zig'in `u4`ü gibi 64 yeni tip; K4 ve rehberin boyu |

### 5.11 Kabul ölçütü

1. Modelin rastgele tanımlarında sanal makine ve yerel derleme modelle aynıdır (okunan değer, yazılan baytlar, panik).
2. Yerleşim kullanmayan programların bayt kodu ve hızı değişmez.
3. Derleyiciye bilerek konan kural hatalarının en az %90'ı yakalanır.
4. Entobi ile yazılmış ELF ve BMP başlık okuyucusu gerçek dosyalarda `readelf` ve Python ile aynı sonucu verir.
5. Sayfa tablosu örneği (4 düzey, adres çevirme) yazılır; kaç `.doğal64()` / `.tam()` dönüşümü gerektiği sayılır (§9, soru 2).

### 5.12 Uygulama: `bitler`

- Değer her iki yolda taban sayının kendisidir (`Ty::Bits`). Alan okuma ve yazma denetçide kaydırma ve maskeye çevrilir (`src/bitler.rs`); sanal makine ve yerel derleme bit
  alanını bilmez, yalnız genişlik denetimi (`FitBits`) ve gösterim eklendi. `dizi<Bitler>` yerelde tabanın boyunda sıkışıktır.
- `x.alan = v` yeri iki kez kullanır (öteki bitler okunur, sonuç yazılır). `v`nin yan etkisi varsa önce indisler, sonra değer sabitlenir, öteki bitler en son okunur.
- `bitler` arayüz uygulayamaz: değeri yığın nesnesi değildir. `.kopya()` ve kopya uyarısı (U014) yapıdaki gibidir.
- Sınama: `bitler_bulanik.py`, 2 500 rastgele program: sanal makine = yerel = model, panik iletisi dahil. Bu sınama 64 bitlik tek alanda gereksiz panik buldu; düzeltildi.
- Bilinçli hata sınaması ilk turda testlerin kaçırdığı bir hatayı gösterdi: `değiştir y = b` ödüncünde `y.alan = v` yersiz T102 veriyordu (alan yazmak bütün sayıyı yazar,
  bu yazma ödünç adına sayılmıyordu). Düzeltildi; ödünç adıyla yazma `testler/bitler.ent` ve `bitler_bulanik.py`de. Hata testleri `//! hata sayısı: n` ile yersiz ikinci
  hatayı da yakalar.
- Testlerin gücü (`bilincli_hata.py bitler 60`, iki tohum): ilk turda 59 hatanın 37'si, testler güçlendirildikten sonra 47'si yakalandı; kalan 12'nin 9'u davranışı
  değiştirmeyen değişiklik (sıfır kaydırma, fazladan maske, erişilemeyen kol), 3'ü test eksiğiydi ve eklendi.
- Hız (20 milyon alan yazma + okuma): `bitler` yerelde 0,037 sn, sanal makinede 0,37 sn; elle yazılan kaydırma ve maske 0,044 ve 0,50 sn. `bitler` kullanmayan 430 programın bayt
  kodu değişmedi.
- Yolda bulunan eski hata: yerel derlemede `i.tam() + f(değiştir i)` soldaki değeri `f`den sonra okuyordu (4 yerine 101); düzeltildi, `testler/bitler.ent`.

### 5.13 Uygulama: `dizi<T, N>`

- Boy, dizi tipinin içindedir (`Ty::Array(T, N)`, 0: yazılı değil) ve yalnız denetçide yaşar (`src/sabit_dizi.rs`). Üretilen bayt kodu olağan diziyle aynıdır; çalışırken boy
  denetimi gerekmez, çünkü boyu değiştiren her yol tiple kapalıdır.
- `N` yerine yazılan `sabit`, tipler sabitlerden önce çözüldüğü için söz dizimi ağacından hesaplanır (`+ - * / <<`, modülden `m.BOY`).
- `ilk([1, 2])` çağrısında `ilk<T>(d: dizi<T, 2>)`nin `T`si çıkarılamaz: yazılı dizinin tipi beklenen tip olmadan `dizi<tam>`dır.
- Kütüphane dosyasında sabit yalnız yazılı tek değerdir (`açık sabit BOY = 4096`); `1 << 12` orada yazılamaz (öneri 002'nin kuralı).
- Yolda düzeltilen eski eksik: `değişken o: dizi<bayt>? = [1, 2]` reddediliyordu.
- Sınama: `tip_bulanik.py` artık bu tipi her konumda üretiyor (16 000 program, sanal makine = yerel); `testler/sabit_dizi.ent`, `sabit_dizi_hata.ent` (30 tanı).
- Testlerin gücü (`bilincli_hata.py sabit_dizi`, 61 adayın tamamı): 37 → 46 → 49 → 52. Kalan 9'u davranışı değiştirmiyor (iç içe sabitin derinlik sınırı, iç tip etiketi).

### 5.14 Uygulama: `yerleşim`

- Değer iki yolda da olağan yapıdır; ayrılmış alan kodun göremediği bir alandır. Baytlara çevirme ve okuma derleyicinin ürettiği işlevlerdir (`src/yerlesim.rs`);
  sanal makine ve yerel derleme yerleşimi ayrıca bilmez, yalnız gösterime sıfır olmayan ayrılmış alan eklendi. Yerleşim kullanmayan programların bayt kodu değişmedi.
- `baytlar`, `baytlardan`, `yeni` ve `boy` `bitler`de de vardır; `baytlardan` `dizi<bayt, N>` de alır.
- **Dizi ve metin sırası `doğal64` olabilir** (§9/2'nin ölçümü): 4 düzeyli sayfa tablosunda 25 satırda 9 dönüşüm yazmak gerekiyordu, 8'i yalnız dizi sırası içindi. Sıra
  `tam`a sığmazsa panik. Geriye 1 dönüşüm kaldı; `doğal64` ile `tam`ın hesapta karışmaması kuralı değişmedi.
- Yalnız yazılı sayı boy olabilir (`yerleşim SAYFA` yok): sayı biçim tanımından gelir, okuyan onu orada arar.
- Sınama: `yerlesim_bulanik.py` (rastgele tanımlar: sanal makine = yerel = model), `dosya_basliklari.py` (`ornekler/elf.ent` ile `readelf`, `ornekler/bmp.ent` ile ffmpeg: 300 ELF
  dosyasının 12 723 satırı ve 192 resim noktası aynı), `testler/sayfa_tablosu.ent` (beklentiler bayt bayt yürüyen ayrı bir Python betiğiyle), `yerlesim_hata.ent` (50 tanı).
  `tip_bulanik.py` yerleşimli yapıyı her konumda üretiyor.
- Hız: 32 baytlık başlığı bir milyon kez okumak yerelde 0,032 sn, sanal makinede 0,39 sn. Yalnız bir `doğal64` alanı elle, kaydırmayla okumak 0,009 ve 0,09 sn; `baytlardan` bütün alanları açar.
  Tek alan için kopyasız okuma adım 3 ve 4'ün işidir.

- Testlerin gücü (`bilincli_hata.py yerlesim`): 184'te 138 → 187'de 151. Kalan 36 davranışı değiştirmiyor (iç tip etiketi, hız tercihi,
  tanıdan sonraki yer tutucu). İkisini yerleşim testleri değil `testler/dilim.ent` yakalıyor.

## 6. Adım 3: `dilim<T>`

Durum: uygulandı (25.12.2026, sonuçlar §6.7).

### 6.1 Ne işe yarar (ölçüm)

Bugün bir fonksiyona dizinin parçasını vermenin iki yolu var: `v.dilim(a, b)` ile kopyalamak ya da `a` ve `b`yi her çağrıda elle taşımak. Sürüm derlemesi, en iyi 3 koşu:

| İş | Kopya, elle taşımaya göre (sanal makine) | (yerel derleme) |
|---|---|---|
| Parçayı baştan sona toplamak, 4–4096 öğe | 1,2–1,6 kat yavaş | 0,7–1,1 kat: fark yok |
| 100 000 öğede özyinelemeli ikili arama | 56 kat | 29 kat |
| 200 000 sayıyı hızlı sıralama (yerinde yazım karşısında) | 6 kat | 4 kat |

Kazanç "kopyadan kaçınmak"ta değil, iki yerdedir: büyük parçanın **az yerine bakan** kod ve parçanın **içine yazan** kod. İkincisi bugün kopyala, değiştir, geri yaz
demektir. Elle taşınan `a, b` ise her indiste eklenir; unutulursa komşu parçadan sessizce okur.

```
fonksiyon sırala(değiştir d: dilim<tam>)
    eğer d.uzunluk() < 2 ise
        döndür
    son
    değişken m = böl(değiştir d)
    sırala(değiştir d[0..m])
    sırala(değiştir d[m..d.uzunluk()])
son

sırala(değiştir sayılar)              // bütün dizi
sırala(değiştir sayılar[10..20])      // yalnız bu on öğe
yaz(topla(paket[8..24]))              // okuma: kopya yok
```

(`böl`, öğeleri ikiye ayırıp ayrım yerini döndüren olağan bir fonksiyondur.)

### 6.2 Kural

1. `dilim<T>` **yalnız adlı fonksiyonun ve yöntemin parametre tipidir**: `d: dilim<T>` okur, `değiştir d: dilim<T>` öğelere yazar. Değişken, alan, dönüş, öğe, `T?` ve tip
   argümanı olamaz; isimsiz fonksiyona yakalanamaz, `başlat` ile göreve verilemez. Bu yüzden sahibinden uzun yaşayamaz, ömür yazılmaz. İsimsiz fonksiyonda, arayüz
   yönteminde ve `fonksiyon(…)` tipinde şimdilik yazılamaz, dilim alan fonksiyon değer olarak kullanılamaz (`değiştir` parametresinin bugünkü kuralı).
2. Argüman `dizi<T>`, `dizi<T, N>`, `dilim<T>` ya da bunların **parçası** `v[a..b]`dir. Öğe tipi birebir aynıdır (`dizi<bayt>`, `dilim<tam>` olmaz). Dizinin tamamı
   kendiliğinden verilir. `değiştir` ile verilen parçanın kökü bir yer olmalıdır (`değiştir h[k][1..3]` olur, `değiştir f()[1..3]` olmaz).
3. `v[a..b]`: `a` dahil, `b` hariç, `v.dilim(a, b)` ile aynı sınırlar (eksi sıra sondan sayar; `0 ≤ a ≤ b ≤ uzunluk` değilse panik; `a == b` boş parçadır). `a..=b` yazılamaz:
   `0..=-1` "sonuncu dahil" mi, boş mu belli olmazdı. Sıra her tam sayı tipi olabilir (§5.14). Sınır derlemede belliyse ve `dizi<T, N>`ye sığmıyorsa derleme hatası.
4. **Sınır, bütün argümanlar hesaplandıktan sonra, çağrıdan hemen önce denetlenir.** Sıra: argümanlar soldan sağa (parçada `a`, sonra `b`), sonra sınırlar soldan sağa.
   Okunan parça, yazıldığı andaki diziye; `değiştir` parçası çağrı anındaki diziye bakar. Böylece `f(değiştir w[0..4], boşalt(değiştir w))` gövdeye girmeden panik verir.
   Çağrı başladıktan sonra boy değişemez: `değiştir` özel erişimdir, okunan dilim görüntüdür.
5. `v[a..b]` **yalnız `dilim<T>` bekleyen argümanda** yazılır. Başka yerde tanı `v.dilim(a, b)`yi gösterir: orada sonuç saklanacaktır, kopya görünür kalmalıdır.
   Metnin parçası dilim değildir (`m.parça(a, b)`).
6. Dilimde yalnız şunlar vardır: `d[i]`, `d[i] = x`, `d[i].alan = x`, `değiştir d[i]`, `d.uzunluk()`, `d.boşMu()`, `her x d içinde`, `her değiştir x d içinde`, `d[a..b]` (yine parça),
   `d.dizi()` (kopya). Sıra **dilimin başından** sayılır; dilimin dışı, dizinin içinde kalsa da paniktir. Ötekiler `d.dizi()` üstünden yazılır (`yaz(d.dizi())`, `d.dizi() == e`);
   `sırala` ve `ters` parçada yerinde çalışması beklenen yöntemlerdir, `d.dizi().sırala()` sessizce boşa giderdi: tanı bunu söyler, sonra eklenir.
7. `dilim<T>`, `dizi<T>` bekleyen yere kendiliğinden geçmez; tanı `d.dizi()`yi gösterir.
8. Okunan dilim, her okunur parametre gibi görüntüdür (öneri 005, 4.3): `f(değiştir v[0..2], v[1..3])`te ikincisi `v`nin eski hâlini görür, `f(değiştir v, v)`de bugün olduğu gibi.
9. `değiştir v[a..b]` **bütün `v`ye** özel erişimdir (öneri 005, 4.4): `f(değiştir v[0..m], değiştir v[m..n])` derlenmez, sınırlar ayrı görünse de. İki parçayı birlikte
   işleyen fonksiyon bütün dilimi ve `m`yi alır.
10. `Tip.baytlardan(veri, sıra)`nın `veri`si `dilim<bayt>` de olur. Orada parça yazılmaz (`dosya[0..64]` kısa dosyada panik verirdi, §5.5 ise `yok` ister): yer `sıra` ile söylenir.

### 6.3 Uygulama

Dilim iki yolda da yeni bir değer değildir. Denetçi parametreyi üçe açar: dizi, başlangıç, uzunluk (`src/dilim.rs`). Son ikisi imzanın **sonuna** eklenen gizli parametrelerdir;
sınırlar bu yüzden kendiliğinden bütün argümanlardan sonra hesaplanır (kural 4). `d[i]` sınır denetimi ve toplama olur, denetim dizidekiyle aynı anda yapılır: parametreyi
`dizi<T>`den `dilim<T>`ye çevirmek hangi paniğin önce geldiğini değiştirmez. `değiştir` ve kopya-yazınca kuralları dizininkidir. Bedeli çift sınır denetimidir (dilim, sonra dizi). Dizinin kendi denetimi **silinmez**: üçlünün
bayatladığı bir yol kalmışsa sonuç bellek hatası değil panik olur.

Bağımsız denetim (1 tur, 25.12) ilk taslakta yedi boşluk buldu, hepsi yukarıda düzeltildi: sonraki argüman diziyi küçültünce uzunluk bayatlıyordu ve belge ikinci denetimi
silmeyi öneriyordu; `dosya[0..64]` örneği kısa dosyada panikti; yöntem listesi, `..=` ve okunan parçayla `değiştir` parçanın birlikteliği tanımsızdı.

### 6.4 Tanılar

| Yanlış | Tanı |
|---|---|
| `değişken p = v[1..3]` | saklanacak parça kopyadır: `v.dilim(1, 3)` |
| `dilim<T>` alanda, dönüşte, değişkende | yalnız parametre olur; saklamak için `dizi<T>` |
| `dilim<T>`yi `dizi<T>` bekleyen yere vermek | `d.dizi()` (kopyalar) ya da öteki parametreyi `dilim<T>` yapmak |
| `v[a..=b]` | `v[a..b + 1]` |
| `d.sırala()`, `yaz(d)` | dilimde yok; kopyası: `d.dizi()` |
| `d.ekle(x)` | dilim boyunu değiştiremez: `değiştir d: dizi<T>` |
| Aynı dizinin iki parçasına birlikte `değiştir` | bütün dilimi ve bölme yerini verin |

### 6.5 Reddedilenler

| Seçenek | Neden |
|---|---|
| Saklanabilen dilim (Go, Rust) | Go'da `append` paylaşılan belleği sessizce değiştirir; Rust ömür yazdırır. İkisi de değer anlamıyla çelişir |
| `v[a..b]` her yerde, kopya olarak | `v.dilim(a, b)`nin ikinci yazımı; kopya görünmez olur |
| `v.dilim(a, b)`yi sessizce kopyasız yapmak | Okumada olur, yazmada olmaz: aynı yazım iki anlama gelirdi |
| `dizi<T>` parametresinin parçayı da alması | Her dizi erişimi başlangıç toplardı; boyu değiştiren yöntemler anlamsız kalırdı |
| Uçları aynı adla yazılan iki parçaya birlikte `değiştir` | Kural kolay ama tek örneği (birleştirme) `m` alarak yazılıyor; gerek görülürse eklenir, eklemek program bozmaz |

### 6.6 Kabul ölçütü

1. Rastgele programlarda (iç içe parçalar, `değiştir`, küresel kök, eksi ve sınır dışı sıra) sanal makine, yerel derleme ve Python modeli aynıdır: değer, panik ve ileti.
2. §6.1'deki ikili arama ve sıralama `dilim` ile yazıldığında, elle sınır taşıyan yazımın en çok 1,3 katı sürer.
3. Dilim kullanmayan programların bayt kodu değişmez.
4. Bilinçli hataların davranış değiştirenlerinin en az %90'ı yakalanır.

### 6.7 Sonuç (25.12.2026)

- Rastgele programlar (`sinav/deney/dilim_bulanik.py`): 37 000 program, 150 000 parça, çoğu panikli; sanal makine, yerel derleme ve Python modeli aynı (değer, panik,
  ileti; iki yol arasında satır ve çağrı yığını da). Çöp toplayıcı stres kipinde 600 program daha aynı. Sınama beş derleyici hatası buldu: önceki argümanın geçicisi
  çağrı bitmeden başka değere veriliyordu, dilimin sıra denetimi yazılacak değerden önce yapılıyordu, `değiştir k[i][a..b]` yerinin sınır
  denetimi `a` ve `b` hesabından önce yapılabiliyordu (`testler/panik_dilim_yer.ent`, `panik_dilim_sira.ent`), önceki `değiştir` yerinin denetimi sonraki parçanın
  hesabından önce gelebiliyordu, bekleyen yan etkili hesaptan sonraki yerin indisi iki kez çalışıyordu (`testler/dilim_uc.ent`). Son ikisini, genel programlar değil, yalnız
  argüman sırasını zorlayan ayrı program türü (`Sira`) yakaladı; o tür bilinçli hata turu testlerin burada zayıf olduğunu gösterince eklendi.
- Testlerin gücü (`bilincli_hata.py dilim`, adayların tamamı): 198'de 117 → 200'de 151 → 162 → 202'de 171. Kalan 31 tek tek incelendi, hiçbiri sonucu değiştirmiyor (iç tip
  etiketi 10, yazmaç ipucu 1, yer tutucu ve erişilmeyen değer 8, yalnız fazladan geçici açan temkinli koşul 12): davranış değiştirenlerin tamamı yakalanıyor (ölçüt %90). İlk turların zayıf
  kalmasının nedeni `Sira` programlarının %94'ünün ilk çağrıda panikle bitmesiydi: sonuç değerleri karşılaştırılmıyordu. Panik veren çağrılar üretim sırasında elenince altıncı
  hata bulundu: `f(değiştir k[k.çıkar()..1], v, değiştir w[v.çıkar()])`te sanal makine `v`yi kısalmış hâliyle veriyordu (`e726274`, `testler/dilim_uc.ent`). Hata, bilinçli
  hataların en çok kaçtığı koşulun içindeydi.
- Hız, elle sınır taşıyan yazıma göre (ölçüt en çok 1,3 kat):

| İş | Sanal makine | Yerel derleme |
|---|---|---|
| Özyinelemeli ikili arama | 1,12 | 1,22 |
| Yerinde hızlı sıralama | 1,16 | 1,12 |

- İlk biçim ölçütü tutmuyordu (sanal makinede 2,2 kat): sıra ve parça denetimi genel yerleşik çağrısıydı, iki komut oldu (`SliceAt`, `SliceCut`). Yerelde fark, ikinci denetimin
  geçici sayısından geliyordu.
- Dilim kullanmayan 454 programın bayt kodu aynı.

## 7. Adım 4: ham bellek

Durum: uygulandı (25.12.2026; sonuçlar §7.9 ve §7.10). İlk taslaktan iki fark: ayrı `adres<T>` tipi yok (adres `doğal64`tür), `güvensiz` her erişimde değil **adresin geçerli olduğu
söylenen yerde** yazılır.

### 7.1 Ne işe yarar

Çekirdek iki tür belleğe dokunur ve ikisi ayrı davranır:

| | Aygıt belleği | Olağan bellek |
|---|---|---|
| Örnek | seri kapı, zamanlayıcı, kesme denetleyicisi | ekran belleği, sayfa tablosu, önyükleyicinin bıraktığı tablo |
| Okuma | değer her okumada başka olabilir, okumak aygıtı değiştirebilir | son yazılan okunur |
| Derleyici | erişimi atlayamaz, birleştiremez, bölemez, sırasını değiştiremez | sonuç aynı kaldıkça serbesttir |
| Entobi | `aygıt<T>` | `dilim<T>` (adım 3) |

```
yapı SeriKapı yerleşim 12
    veri: doğal32
    durum: SeriDurumu
    denetim: SeriDenetimi
son

fonksiyon gönder(kapı: aygıt<SeriKapı>, b: bayt)
    döngü değil kapı.durum.boş iken     // her turda yeniden okunur
    son
    kapı.veri = b                       // tek yazma, 32 bit
son

sabit EKRAN: doğal64 = 0xfd000000

fonksiyon temizle(değiştir noktalar: dilim<doğal32>)
    her değiştir n noktalar içinde
        n = 0
    son
son

değişken kapı = güvensiz "kart kitabı §4.2: seri kapı bu adreste, hep eşli" aygıt<SeriKapı>(0x10000000)
gönder(kapı, 65)
temizle(değiştir güvensiz "önyükleyici 1024×768 noktayı buraya eşledi" bellek<doğal32>(EKRAN, 1024 * 768))
```

### 7.2 `güvensiz "gerekçe" ifade`

1. Derleyicinin denetleyemediği bir **iddiayı** programcının üstlendiği yerdir. Sağındaki ifadenin tamamını kapsar, **içindeki isimsiz
   fonksiyonun gövdesi hariç**: o gövde sonra, başka adreslerle çalışabilir, kendi `güvensiz`ini ister. Gerekçe boş olamaz ve yazılı metindir.
2. Yalnız üç şey onu ister: `aygıt<T>(adres)`, `bellek<T>(adres, n)` ve `güvensiz fonksiyon` çağrısı. Üçü de `güvensiz` olmadan derlenmez. İçinde bunlardan biri yoksa
   `güvensiz` de hatadır (bayat gerekçe kalmasın).
3. `güvensiz fonksiyon f(…)`: doğruluğu çağırana bağlı olan, bunu kendisi denetleyemeyen fonksiyon. Gövdesi ayrıcalıklı değildir; içindeki iddia yine `güvensiz "…"` ister.
   Fonksiyon değeri olarak verilemez ve arayüz yöntemi olamaz (çağrı yerinde görünmezdi, K18).
4. Sınır, sıra, taşma ve ödünç denetimleri `güvensiz` içinde de aynen çalışır. Kapatılan bir denetim yoktur.
5. İddia, yazıldığı satırın **her çalışmasında** doğru olmalıdır: iki görevden ve iç içe çağrıldığında da. Bir fonksiyon bunu kendi başına sağlayamıyorsa (adresi ya da
   belleğin boşta olduğunu çağıran biliyorsa) `güvensiz fonksiyon` yazılır.
6. Atamanın solunda yazılamaz (`güvensiz "…" aygıt<K>(x).veri = 1`): aygıt önce adlandırılır.
7. `entobi denetle --güvensiz dosya.ent` bütün iddiaları yeri ve gerekçesiyle listeler.

İddia adresin kurulduğu yerdedir, çünkü bilgi oradadır: hangi kitap, hangi eşleme. Her erişimde istenseydi (ilk taslak) aynı gerekçe yüzlerce kez kopyalanır, kimse okumazdı.
İddia doğruysa geri kalan kod K1'e uyar.

### 7.3 `aygıt<T>`

1. Bir adresi tutan küçük değerdir. Kopyası aynı aygıtı gösterir (içerik kopyalanmaz); alan, parametre, dizi öğesi ve dönüş olabilir.
   **Aktarılamaz** (öneri 007 §3.2): göreve verilemez, görevde çalışan kod aygıt tutan `sabit`e de dokunamaz. Yoksa iki görev güvenli kodla aynı kayıtlara yazardı (K16).
   Aygıtla konuşan görev kendi `güvensiz` iddiasını yazar; çekirdekte kesmeyle paylaşım C aşamasının işidir.
2. `T`, `yerleşim`li yapı ya da `dizi<K, N>`dir. **Kayıt**, yolun sonundaki sayı ya da `bitler`dir. `T` somut yazılır, tip parametresi olamaz.
   Tanımın kullanan modülden görünmeyen alanı varsa `aygıt<T>(…)` orada kurulamaz (§5.5, A006).
3. **Kaynakta bir kayıt okuması ya da yazması = donanımda, kaydın genişliğinde, tam bir erişim.** Aygıt erişimleri kaynaktaki sırayla yapılır, sonucu kullanılmayan okuma da yapılır.
   Kayıt okuması nerede yazılırsa yazılsın (dizi sırası, parça sınırı, koşul, metin içi ifade, argüman) bir kez hesaplanır; derleyici o değeri iki kez kullanacaksa
   saklar, yeniden okumaz.
4. `a.durum` kaydı okur; `a.durum.boş` kaydı bir kez okur, biti ondan alır. `a.kanal[i].veri = v`: önce sıralar soldan sağa, sonra `v`, en son yazma (dilin olağan sırası).
5. **Gizli okuma yoktur:** `a.denetim.etkin = doğru` ve `a.sayaç += 1` derlenmez, çünkü önce okuyup sonra yazarlar; okunması aygıtı değiştiren ya da yalnız yazılabilen kayıtta
   sessiz hatadır. Tanı üç satırı verir:

   ```
   değişken d = a.denetim
   d.etkin = doğru
   a.denetim = d
   ```
6. Yol bir kayıtta bitmiyorsa sonuç o parçanın aygıtıdır: `kart.kanal[2]`, `aygıt<Kanal>`dır, bellek okunmaz. Yeni `güvensiz` gerekmez.
   `büyükUçlu` sayıların dizisinde yol öğeye kadar yazılır: `aygıt<dizi<doğal16, 8>>` çevirme bilgisini taşıyamaz, parça olarak verilseydi sessizce ters yazardı.
7. Dizi sırası olağan dizideki gibi denetlenir. `değiştir a.veri` verilemez (kaç kez yazılacağı görünmezdi); `her x a.tampon içinde` yazılmaz, sırayla döngü kurulur.
   `T`nin yöntemleri aygıtta çağrılamaz (bütün yapıyı kaç erişimle okuyacağı belli değildir); `bitler` yöntemi okunan kayıtta çağrılır: `a.durum.hazırMı()` bir okumadır.
8. Kaydın yeri kendi genişliğine hizalı olmalıdır; `yerleşim`de değilse `aygıt<T>` derlenmez, adres değilse kurarken panik. Hizasız erişim donanımda ikiye bölünürdü.
9. `büyükUçlu` kayıt çevrilerek okunur ve yazılır.
10. `a.adres()` adresi verir. `==` adresi karşılaştırır, `yaz(a)` adresi yazar, aygıtı okumaz.

### 7.4 `bellek<T>(adres, n)`

1. **Yalnız `dilim<T>` bekleyen argümanda** yazılır (`v[a..b]` gibi): `n` öğelik olağan belleği kopyalamadan dilim yapar. İddia yalnız çağrı boyuncadır: "bu çağrı bitene kadar bu
   baytlar benim; başka kimse yazmıyor (`değiştir` ise okumuyor da)". Dilim saklanamadığı için iddia süresinden uzun yaşayamaz; geri verilmiş belleğe bakan değer kurulamaz.
2. `T` dar ya da geniş tam sayı, `ondalık` ya da `bitler`dir: her bit dizilimi geçerli bir değerdir. Yerleşimli yapı `bellek<bayt>` ve `Tip.baytlardan(d, sıra)` ile okunur. `T` somut yazılır:
   tip parametresi olsaydı `metin`le örneklenip baytlardan sahte bir metin kurulabilirdi.
3. `n` eksiyse, adres `T`ye hizalı değilse ya da `adres + n * boy` 64 bite sığmıyorsa panik.
4. Çağrılan fonksiyon olağan dilim alır: belleğin ham olduğunu bilmez, dizi ile sınanabilir.
5. Derleyici için bu dilimin sahibi yoktur: tampon hiç kopyalanmaz, büyütülmez ve ayırıcıya **bırakılmaz**. Yerelde kapasitesi 0 olan dizi gibi gösterilir; dilim
   argümanının geçici değişkene alındığı yollar (`finish_slices`) buna göre ayrılır. `d.dizi()` olağan, sahipli kopya verir.

### 7.5 Sanal makine ve sınama

- Sanal makinede dizi öğeleri 64 bitlik gözlerdir; ham bellek dilim olarak gösterilemez. Bu yüzden `güvensiz` ham bellek kullanan program sanal makinede **çalıştırılmaz**, tanı
  `entobi derle`yi gösterir (K17: farklı sonuç yerine ret). `denetle` çalışır. Yerel derlemede dizi başlıksız (adres, uzunluk, kapasite) olduğundan `bellek` ek bedel getirmez.
- `dosyaEşle(yol, konum, boy) -> doğal64 fırlatır DosyaHatası`: Linux'ta dosyayı belleğe okunur ve yazılır biçimde, ortak (`MAP_SHARED`) eşler; yazılan dosyaya geçer, eşleme program
  bitene kadar durur. Olağan dosyada `konum + boy` dosyanın boyunu aşıyorsa hata. Gerçek işi de vardır (`/dev/fb0`, `/dev/mem`, UIO); sınama bununla yapılır. Sonucu bir
  sayıdır, kendisi güvenlidir. Dosyanın sonradan kısalmaması `güvensiz` iddiasının parçasıdır (kısalırsa işletim sistemi programı durdurur).

### 7.6 Emsal

| Dil | Ne yapıyor | Buradaki sonuç |
|---|---|---|
| Rust | `read_volatile` Rust'ın ayırmadığı belleğe, aygıt için; ama aarch64'te sanallaştırılamayan komut üretebiliyor. Aygıt belleğine başvuru (`&`) kurmak bile tanımsız davranış olabilir (safe-mmio) | Komut genişliği dilin sözüdür (7.3/3). Başvuru kavramı yok |
| Zig | Özellik işaretçinin tipinde (`*volatile T`). Dil başvurusundaki değişiklik (04.2025) alan alan yazmayı kötü örnek gösterir: değer önce bütün kurulur, sonra yazılır | Aynı öğüt burada derleme kuralıdır (7.3/5) |
| Swift 6.2 | İddia ifadeye yazılan `unsafe` ile üstlenilir (SE-0458) | İfade biçimi; üstüne zorunlu gerekçe |
| Tock, swift-mmio | `modify` bir okuma ve bir yazma yapar; belgesi bazı korumalı kayıtlarda uygun olmadığını söyler | Oku–değiştir–yaz görünür kalır |

Kaynaklar (25.12.2026): doc.rust-lang.org/std/ptr/fn.read_volatile.html · docs.rs/crate/safe-mmio · google.github.io/comprehensive-rust/bare-metal/aps/mmio.html ·
git.jakstys.lt/motiejus/zig `bd38c417` (Zig dil başvurusu değişikliği; çatal depodan okundu) · forums.swift.org/t/78116 · docs.rs/crate/tock-registers

### 7.7 Reddedilenler

| Seçenek | Neden |
|---|---|
| `adres<T>` ve onu çözmek | Geri verilmiş belleği gösteren adres saklanabilirdi; her çözme `güvensiz` isterdi. Aynı işi `bellek` dilimi sınır denetimiyle yapar |
| `güvensiz … son` bloğu | İçindeki değişken dışarıda görünmez, küresel değerde yazılamaz, zararsız satırlar da içine girer |
| `a.denetim.değiştir(…)` kısaltması | Aynı işin ikinci yazımı (K4) ve gizli okuma |
| Kayda "yalnız okunur / yalnız yazılır" işareti | Yararlı (yazılamayan kayda yazma derlemede yakalanır), ama `yerleşim`in tanımını büyütür; ilk gerçek sürücülerden sonra bakılır |
| Boyu çalışırken belli `aygıt<dizi<T>>` | İhtiyaç ekran belleğidir, o olağan bellektir |

### 7.8 Kabul ölçütü

1. Her kayıt erişimi makine kodunda doğru genişlikte tam bir komuttur ve sıra kaynaktakidir: rastgele programların erişimleri dışarıdan izlenir ve Python modeliyle
   karşılaştırılır. Sayfa kapalı tutulur; her dokunuşta `ptrace` adresi, yönü ve hatayı veren komutu yazar, sayfayı açar, tek adım yürütür, kapatır. Genişlik komutun
   çözülmesinden gelir. Kayıttan gelen dizi sırası ve parça sınırı programlarda bulunur.
2. `bellek` ile çağrılan fonksiyon, aynı baytları taşıyan diziyle çağrıldığındaki sonucu verir; yazılanlar eşlenen dosyada Python'la okunur.
3. Üç işlem `güvensiz` olmadan hiçbir konumda derlenmez: gövde, küresel, varsayılan alan değeri, isimsiz fonksiyon, genel fonksiyon, modül, metin içi ifade; aygıtın göreve
   ulaşan her yolu da hatadır. Her biri için test.
4. Ham bellek kullanmayan programların bayt kodu ve yerel çıktısı değişmez. `bellek` dilimini doldurmak, dizi dilimini doldurmanın
   en çok 1,05 katı sürer. `bellek` kullanan program bellek denetimi açıkken (`ENTOBI_YEREL_DENETIM=1`) sızıntısız biter.
5. Bilinçli hataların davranış değiştirenlerinin en az %90'ı yakalanır.

Bağımsız denetim (1 tur, 25.12) ilk yazımda sekiz boşluk buldu, hepsi yukarıda düzeltildi. En önemlileri: isimsiz fonksiyon `güvensiz`i atlatıyordu, aygıt iki göreve
verilebiliyordu, `büyükUçlu` dizi parça olarak verilince çevirme kayboluyordu, `bellek` dilimi geçici değişkenden ayırıcıya bırakılabilirdi.

C aşamasına (makine kodu, kesme, G/Ç kapısı) not: Rattle'da makine kodu fonksiyonu aynı işi yapan olağan gövdesiyle birlikte yazılır. Entobi'de sanal makine o gövdeyi,
yerel derleme makine kodunu koşar ve ikisi karşılaştırılırsa K17 makine kodunda da sınanabilir olur. Bellek engeli (`fence`) komutları da oradadır: x86-64'te kaynaktaki sıra yeter,
sonraki işlemcilerde yetmez.

### 7.9 Sonuç: 1. parça (25.12.2026)

`güvensiz "gerekçe"`, `güvensiz fonksiyon`, `bellek<T>(adres, n)`, `dosyaEşle` ve `entobi denetle --güvensiz` uygulandı. `güvensiz` ve `bellek` anahtar sözcük değildir;
yalnız bu yazımlarda anlam taşır, eski programlarda ad olarak çalışmaya devam eder.

| Ölçüt (§7.8) | Sonuç |
|---|---|
| 2. Dizi gibi davranır, yazılan dosyada okunur | `bellek_bulanik.py`: 9000 program, 57 bin ham bellek argümanı, 2137 panik; çıktı, panik ve dosyanın 12288 baytı modelle aynı |
| 3. `güvensiz`siz derlenmez | `testler/guvensiz_hata.ent` ve `guvensiz_yazim_hata.ent`: 37 yanlış yazım, her biri kendi tanısıyla |
| 4. Eski programlar değişmez, hız | 470 programın bayt kodu aynı; doldurma ve okuma dizinin 1,04 katı (sınır 1,05); sızıntı 0 |
| 5. Bilinçli hatalar | 48 hata denendi, 37'si yakalandı. Yaşayan 11'in 6'sı davranışı değiştirmiyor, 2'sini yalnız `cargo test` yakalıyor (gerekçe listesi), 1'i yalnız ek açıklama satırını etkiliyor; 2'si test eksiğiydi (2 baytlık hiza, adres alanının son baytı), testleri eklendi. Davranış değiştirenlerin %93'ü |

Sınama sırasında bulunan hata: okunan ham bellek, fonksiyona verilmeden önce gizlice kopyalanıyordu. Değerler aynı çıktığı için rastgele programlar bunu göstermedi; adres
alanının sonundaki, okunamayan bir adresi vermek gösterdi. Rastgele sınama artık okunamayan adresler de veriyor.

### 7.10 Sonuç: `aygıt<T>` (25.12.2026)

§7.3 bütünüyle uygulandı (`src/aygit.rs`, `src/yerel/aygit.rs`). Kayıt erişimi yerel ara dilde ayrı iki komuttur (`DevLoad`, `DevStore`); hiçbir geçiş onlara dokunmaz.

| Ölçüt (§7.8) | Sonuç |
|---|---|
| 1. Kaynakta görünen erişim = donanımda tek erişim | `aygit_bulanik.py`: 20.000 programda 404.429 erişim `ptrace` ile tek tek izlendi; yön, yer, genişlik, değer ve sıra modelle aynı |
| 3. `güvensiz`siz kurulmaz, göreve ulaşmaz, gizli okuma yok | `testler/aygit_hata.ent`, `aygit_gorev_hata.ent`, `aygit_sabit_hata.ent`: 45 yanlış yazım, her biri kendi tanısıyla |
| 4. Eski programlar değişmez, hız | eski testlerin bayt kodu aynı; `olcum/calistir.py` çıktıları aynı |
| 5. Bilinçli hatalar | olası 69 hatanın 67'si derlendi, 57'si yakalandı. Yaşayan 10'un 3'ü test eksiğini gösterdi: ikisinin testi eklendi ve hata yeniden konunca yakalandığı görüldü, üçüncüsünün ardından aşağıdaki gerçek hata çıktı. 1'ini `dilim` testleri yakalıyor (denendi). Kalan 6'sı kod okunarak eşdeğer sayıldı |

Her okuma, izleyicinin o an koyduğu yeni bir rastgele değeri görür. Bu yüzden iki kez okuyan, okumayı atlayan ya da eski değeri kullanan derleme ilk erişimde ayrışır.

Sınama sırasında bulunan hata: aygıtın ilk kaydına yazarken (`k.v = f(değiştir k)`) ve aygıt kurarken adres, değişkenin kendi yazmacında kalıyordu; ifadenin gerisi değişkeni değiştirince
erişim yeni aygıta gidiyordu. Adres artık ayrı yere alınır (`own`). `aygit_bulanik.py` bunu göstermemişti, çünkü aygıt değişkenini ifadenin ortasında değiştirmiyordu; artık değiştiriyor:
düzeltmeden önceki derleyicide 2000 programın 24'ü ayrıştı, sonra 15.000 programda 0.

Tasarımda açık kalan iki nokta: dizi sırası, yazılacak değer hesaplanmadan denetlenir; sonucu kullanılmayan kayıt okuması (`k.durum` satırı) uyarı vermez, çünkü okumanın kendisi iştir.

## 8. Reddedilenler

| Seçenek | Neden |
|---|---|
| Sonuç işlenenin tipinde (Rust, Swift, Zig) | Ara hesap gereksiz panik verir; işaretsiz çıkarma tuzağı; sözleşme dili koddan ayrılır |
| C gibi sessiz kırpma | K1, K5, K6 |
| Taşmayı ispatlatmak (Rattle) | K9; ispatın yeri öneri 008'in sonraki aşamalarıdır, orada denetim silinir |
| `+%`, `+\|` işleçleri | Aranamaz, yeni öğrenen okuyamaz; seyrek kullanılır |
| `~m`i sessizce genişletmek (C) ya da sıfırla doldurmak (ilk taslak) | İkisi de yarısında yanlış; derleyici sorar |
| Bit işlemleri için `bitVe(…)` yöntemi | İç içe geçince okunmaz; işaretler her dilde aynı |
| `bayt` ile `doğal8`in ikisi | K4 |
| Yalnız `sıkışık` ve `C düzeni` işaretleri | Gizli boşluk kalır, boy hatası sessiz olur |

## 9. Açık sorular

1. `<<` taşınca panik, öteki dillerden taşınan özet işlevlerini durdurur. İleti `sarmalıKaydır`ı gösterir; LLM sınavında ölçülecek, sürekli takılıyorsa yeniden bakılır.
2. ~~`doğal64` ile `tam`ın karışmaması çekirdek kodunda çok dönüşüm yazdırır mı?~~ Ölçüldü (25.12): sayfa tablosunun 25 satırında 9 dönüşüm, 8'i yalnız dizi sırası için.
   Dizi sırası `doğal64` olabilir yapıldı, 1 dönüşüm kaldı (§5.14).
3. `metneÇevir`, `onaltılı`, `yerleşim`, `bitler`, `aygıt` adları kesin değildir.

## 10. Adım 1'in kabul ölçütü

1. Dar sayı kullanmayan bütün test, örnek ve sınav çözümleri aynı bayt kodunu üretir; ölçüm programları yavaşlamaz.
2. `sayi_modeli.py`nin ürettiği ifadelerde denetçi, sanal makine ve yerel derleme modelle aynıdır (kabul, değer, panik).
3. Derleyiciye bilerek konan kural hatalarının en az %90'ı testlerle yakalanır.
4. `dizi<bayt>`ta 50 milyon öğe 100 MB'ın altında kalır (bugün 382 MB).
5. Entobi ile yazılmış CRC-32, SHA-256 ve Base64, Python'un sonuçlarıyla aynıdır.
