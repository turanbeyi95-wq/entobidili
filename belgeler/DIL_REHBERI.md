# Entobi Dil Rehberi

Entobi tamamen Türkçe, statik tipli, hızlı bir programlama dilidir. Anahtar kelimeler, hata mesajları
ve standart kütüphane Türkçedir. Tipler derleme anında denetlenir; çoğu yerde tip yazmanız gerekmez,
derleyici çıkarır.

```entobi
yaz("Merhaba Dünya!")
```

Çalıştırmak için: `entobi merhaba.ent`

Söz diziminin tam ve kesin tanımı: `DILBILGISI.md`. Bu rehber örneklerle anlatır.

---

## 1. Temel kurallar

- Kaynak dosyalar `.ent` uzantılı UTF-8 metindir. Adlarda Türkçe harfler kullanılabilir: `değişken öğrenciSayısı = 30`.
- İlk satıra dil sürümü yazılabilir: `entobi 1`. Yazılmazsa 1 sayılır ve bu hiç değişmez: dil ileride değişse de satırı olmayan dosya aynı anlama gelir.
  Yayın numarası değildir; bugün tek sürüm vardır, yazmanız gerekmez. Bilinmeyen sürüm S039 (öneri 037).
- Her deyim ayrı satıra yazılır. Aynı satırda iki deyim için `;` kullanılır.
- Bloklar `son` ile kapanır; girinti zorunlu değildir ama okunurluk için önerilir (4 boşluk).
- Yorumlar: `// satır sonuna kadar` ve `/* çok satırlı */` (iç içe olabilir).
- Bir satır işleç (`+`, `ve`, `,` ...) ya da açık parantezle bitiyorsa sonraki satırda devam eder.
  Bir satır `.` ile başlıyorsa önceki satırın devamıdır (zincirleme çağrı).

### Anahtar kelimeler

| Kelime | Görevi | | Kelime | Görevi |
|---|---|---|---|---|
| `değişken` | değişken tanımı | | `yapı` | yapı (nesne) tipi |
| `sabit` | değişmez değer | | `çeşit` | seçenekli tip (enum) |
| `eğer` … `ise` | koşul | | `arayüz` | arayüz |
| `yoksa`, `yoksa eğer` | değilse | | `uygula` | arayüz uygulama |
| `son` | blok sonu | | `eşle` | kalıp eşleme |
| `döngü` | döngü | | `dene` / `yakala` | hatayı ilet / ele al |
| `iken` | koşullu döngü | | `fırlat` / `fırlatır` | hata döndür / imzada hata tipi |
| `her` … `içinde` | dolaşma | | `doğru` / `yanlış` | mantık değerleri |
| `dur` | döngüden çık | | `yok` | değer yok |
| `devam` | sonraki tur | | `ve` / `veya` / `değil` | mantık işleçleri |
| `fonksiyon` | fonksiyon | | `kullan` | başka dosyayı al |
| `döndür` | değer döndür | | `öz` | yöntemde nesnenin kendisi |

Anahtar kelimeler değişken adı olamaz (`son` yasak, `sonuç` serbest). Noktadan sonra ise ad olabilir:
`liste.son()` gibi. Türkçe harfsiz ya da büyük harfle başlayan yazım (`eger`, `Eğer`) hata verir ve doğru yazımı önerir (S024);
başka dilin sözcüğü de (`if`, `let`, `return`, `x++`) karşılığını söyler (S031). İkisini de `düzelt` çevirir. Bu sözcükler ayrılmış değildir: `değişken let = 0` serbest.
`açık` (tanımın başında, §13), `olarak` (`kullan` satırında; kaydedilen tipin alanında, §15), `başlat` (`değişken g = başlat f(x)`, §17) ve `bitler`, `bit`,
`yerleşim`, `büyükUçlu`, `kopyasız`, `taşı` (§8), `ister`, `sağlar` (§15) yalnız orada özel anlam taşır; başka yerde sıradan addır: `değişken açık = 0` serbest.

### Python'dan gelenler için

| Python | Entobi |
|---|---|
| `x = 0` (ilk atama) | `değişken x = 0`; değersiz tanım yok: `değişken ad = ""`, `değişken d: dizi<tam> = []`, `değişken y: tam? = yok` |
| `while True:` / `while k < 5:` | `döngü … son` / `döngü k < 5 iken … son` (`iken` şart) |
| `for x in d:` / `for i, x in enumerate(d):` | `her x d içinde` / `her i, x d içinde` |
| `for k, v in h.items():` | `her k, v h içinde` |
| `'a'`, `True`, `None` | `"a"` (tek tırnak metin değildir, aşağıda), `doğru` / `yanlış`, `yok` |
| `ord("a")`, `b == 97` | `'a'`: harfin sayısı (§2, Sayılar) |
| `f"{x}"`, `"{"`, `'{"ad": 1}'` | `"{x}"` (her metin), `"\{"`, `"\{\"ad\": 1\}"`: düz süslü parantez hep `\{` `\}` |
| `not x`, `a and b`, `a or b` (`!`, `&&`, `\|\|` yok) | `değil x`, `a ve b`, `a veya b` |
| `x if c else y` (`c ? x : y` yok) | `eğer c ise x yoksa y son`: `yoksa` ve `son` şart (§3) |
| `7 // 2`, `7 / 2` | `7 / 2` → `3` (tam bölme; `//` yorumdur), `7.ondalık() / 2` → `3.5` |
| `2 ** 3`, `len(d)` | `üs(2, 3)` → `8.0`, `d.uzunluk()` |
| `x == int(x)`, büyük tam sayı | `x % 1.0 == 0.0`; `tam` 64 bittir, taşma paniktir: ara sonucu da sığdırın (§2) |
| `int(s)`, `float(s)` | `s.tam()`, `s.ondalık()`: hata verebilir, açın: `s.tam() yakala _ => 0` ya da `dene s.tam()` |
| `try: … except: return None` | `döndür s.tam() yakala _ => yok` (dönüş tipi `tam?`) |
| `d.sort()` / `sorted(d)` | `d.sırala()`: yerinde sıralar, değer döndürmez; sıralı kopya: `değişken s = d` sonra `s.sırala()` |
| `b = a` (aynı liste), `x = h[k]; x.append(v)` | `değişken b = a` kopyadır; kaptakini yerinde: `h[k].ekle(v)` (§6) |
| `def f(d): d.append(x)` | `fonksiyon f(değiştir d: dizi<tam>)`, çağrı `f(değiştir d)` (§5) |
| `self.n += 1` | yöntem `fonksiyon artır(değiştir öz)` (§8) |
| `for o in d: o.n += 1` | `her değiştir o d içinde` … `son` |
| `reduce(f, d, [])` ile liste biriktirmek | `d.indirge([], fonksiyon(değiştir t: dizi<tam>, x: tam)` … `t.ekle(x)` … `son)` (§14) |
| `s.split()` | `s.böl(" ")`: art arda boşluk boş parça bırakır, gerekirse `süz` ile atın |
| `s.strip()` / `s.rstrip()` | `s.kırp()` iki yandan atar; yalnız sağdan kırpma yok |
| `s.partition("=")` | `değişken i = s.bul("=")`; `eğer i != yok ise` kolunda `s.parça(0, i)`, `s.parça(i + 1, s.uzunluk())` |
| `s[a:b]` / `d[a:b]` | `s.parça(a, b)` / `d.dilim(a, b)` |
| `q.popleft()` | `çıkar()` son öğeyi alır; kuyruk için dizin tutun: `q[baş]`, `baş += 1` |
| `sys.stdin.read()`, `input()` | `oku()` bir satır verir, girdi bitince `yok`: döngüde okuyup `"\n"` ile birleştirin |
| `def main(): …` + `main()` | giriş fonksiyonu yok; program en dış düzeydeki koddan başlar |

---

## 2. Değişkenler ve tipler

```entobi
değişken isim = "Ayşe"          // tipi metin olarak çıkarılır
değişken yaş: tam = 30           // tipi açıkça yazılabilir
sabit KDV = 20                   // değiştirilemez
yaş += 1
```

| Tip | Açıklama | Örnek |
|---|---|---|
| `tam` | 64 bit tam sayı (taşma hatadır) | `42`, `-7`, `1_000_000`, `0xff`, `0b1010` |
| `bayt`, `tam8`, `tam16`, `tam32`, `doğal16`, `doğal32`, `doğal64` | dar tam sayılar (aşağıda) | `değişken b: bayt = 0xff` |
| `ondalık` | 64 bit kayan noktalı | `3.14`, `2.5e-3` |
| `para` | kesin tutar (kuruş), Türk lirası | `12.50<TL>` |
| `mantık` | doğru/yanlış | `doğru` |
| `metin` | UTF-8 metin | `"merhaba"` |
| `dizi<T>` | dinamik dizi | `[1, 2, 3]`, `[0; n]` (n tane 0) |
| `dizi<T, N>` | boyu tipte yazılı dizi (§6) | `değişken d: dizi<bayt, 16> = [0; 16]` |
| `dilim<T>` | dizinin kopyalanmadan verilen parçası; yalnız parametrede (§6) | `fonksiyon topla(d: dilim<tam>)` |
| `aygıt<T>` | donanım kayıtları; her erişim tam bir okuma ya da yazmadır (§6) | `fonksiyon kur(k: aygıt<SeriKapı>)` |
| `harita<A, D>` | anahtar → değer (ekleme sırasını korur) | `["elma": 3]` |
| `Küme<T>` | her öğesi bir kez bulunan topluluk (§14) | `küme(["a", "b"])` |
| `T?` | T ya da `yok` | `değişken x: tam? = yok` |
| `fonksiyon(T1, T2) -> D` | fonksiyon değeri | |
| yapı, çeşit, arayüz adları | kullanıcı tipleri | `Nokta`, `Şekil` |

Yerel değişken hiç okunmuyorsa derleyici uyarır (U017); bilerek okunmayan adı `_` ile başlatın: `değişken _eski = yığın.çıkar()`.
Aynı görünen iki ad olamaz: addaki Kiril `а` gibi harfler ve kaynaktaki görünmez yön karakterleri hatadır.

### Sayılar
- `'a'` harfin sayısıdır (Unicode kodu, 97) ve yazılı sayı gibi konduğu yerin tipini alır: `c >= '0' ve c <= '9'`, `sayı * 10 + (c - '0')`, `değişken b: bayt = '\n'`,
  kalıpta `'a'..='z' =>`. Kaçışlar metindekiler ve `\'`. Sayı beklenmeyen yerde hatadır (T137): `değişken ad = 'A'` değil `"A"` yazılır; sayı isteyen tipini yazar
  (`değişken k: tam = 'A'`). `bayt` ile yalnız ASCII harf yazılır (`ç` UTF-8'de iki bayttır).
- `tam` ile `ondalık` karışınca sonuç ondalıktır: `2 + 0.5` → `2.5`. Ondalıktan tama dönüşüm hiçbir zaman
  kendiliğinden olmaz: `x.tam()`, `x.yuvarla()`, `x.taban()`, `x.tavan()`.
- Tam sayı bölmesi tabana yuvarlar (Python'daki `a // b`): `7 / 2` → `3`, `-7 / 2` → `-4`; kalan bölenin işaretini alır:
  `-7 % 3` → `2`. `//` yorum başlatır: `q = a // 5` sessizce `q = a` olur (derleyici uyarır).
  Sonuç ondalık bir yere ya da ondalıklı işleme girse de önce yuvarlanır (`değişken o: ondalık = 7 / 2` → `3.0`,
  `0.5 + 7 / 2` → `3.5`, `7 / 2 * 100` ondalık yerde `300.0`; derleyici uyarır);
  ondalık bölme için bir tarafı çevirin: `t.ondalık() / n` (7 ve 2 için `3.5`); zincirde ilk bölmeyi: `t.ondalık() / n / c`.
- `^` üs almaz, bit işlemidir: `2 ^ 10` → `8`; kuvvet `2.üs(10)`. Eksi sayının yöntemi ayraç ister: `(-5).mutlak()`
  (`-5.mutlak()` → `-5`). Ondalık sayı noktayla yazılır: `yaz(3,14)` iki sayı yazar. Üçünde de derleyici uyarır.
- Sıfıra bölme ve tam sayı taşması paniktir (sessizce yanlış sonuç vermez; §12). Büyük tam sayı yok: `tam` 64 bittir
  (en çok `9223372036854775807` ≈ 9,2·10^18) ve **ara sonuç da sığmalı**. EKOK'u `a / ebob(a, b) * b` diye önce bölerek
  hesaplayın; çarpımla büyüyen döngüde çarpmadan önce `x > 9223372036854775807 / k` ile denetleyin.
- `x.tam()`, `yuvarla()`, `taban()`, `tavan()` bu aralığın dışında panik verir: ondalığın tam değerli olup olmadığına
  `x % 1.0 == 0.0` ile bakın (`x == x.taban()` `1e20`'de çöker). Metinden `"…".tam()` sınır dışında
  `SayıHatası.Taşma` verir.
- `yuvarla()`, `biçimle(n)` ve `yerelBiçim(n)` yarımı sıfırdan uzağa yuvarlar (okul/Excel kuralı): `2.5.yuvarla()`
  → `3`, `0.125.biçimle(2)` → `"0.13"`. Python'un `round`'u bankacı yuvarlaması yapar (2); Entobi bilerek ayrılır. Sonsuz ve
  `SayıDeğil` `biçimle` ile o adla yazılır, `yerelBiçim` ile panik olur.
- `ondalık`, 2^53'ten (`9007199254740992`) büyük tam sayıların hepsini tutamaz. Karşılaştırma yine de kesindir: iki sayının gerçek değerlerine bakar
  (`9007199254740993 == 9007199254740992.0` → `yanlış`). Hesap en yakına yuvarlar (`n / 2.0`). Saklarken (`değişken x: ondalık = n`, argüman, `döndür`)
  değer değişecekse panik verir; en yakını yeterliyse `n.ondalık()` yazın.
- Ondalıklar Python gibi yazılır: aynı sayıya geri dönen en kısa gösterim, tam değerse `.0` eki (`100.0`),
  çok büyük ya da küçükse üslü (`1e+16`, `2.5e-07`).

### Ölçü birimleri: `9.81<m/sn2>`
Sayıya bitişik `<birim>` birimli ondalık verir; tipi `ondalık<birim>`dir. Derleyici birimleri de hesaplar, karışanı derlemez. Çalışırken bedeli yoktur.
```entobi
fonksiyon ortalamaHız(yol: ondalık<km>, süre: ondalık<saat>) -> ondalık<km/saat>
    döndür yol / süre                    // km bölü saat: birim kendiliğinden tutar
son
sabit v = ortalamaHız(150<km>, 2<saat>)
yaz(v, v.çevir<m/sn>())                  // 75.0 km/saat 20.833333333333332 m/sn
yaz(v / 1<km/saat>)                      // 75.0 (birimsiz sayı)
sabit okunan = 3.5
yaz(okunan * 1<kg> * 9.81<m/sn2>)        // 34.335 N
yaz(sin(90<derece>.çevir<radyan>()))     // 1.0
yaz(karekök(2 * 20<m> * 9.81<m/sn2>))    // 19.809088823063014 m/sn
```
- `+`, `-`, `%`, karşılaştırma, atama aynı birimi ister: `1<km> + 1<m>` hatadır (T134); önce `x.çevir<m>()`. `*` ve `/` birimleri çarpar, böler.
- Birim vermek: `x * 1<m>`; birimden ayırmak: `x / 1<m>`. `yuvarla()`, `tam()` gibi yöntemler ayrılmış sayı ister: `(x / 1<m>).yuvarla()`.
- Üs, birimin ardındaki rakamdır: `m2`, `sn2`. `/` yalnız ardındakini böler: `J/kg/K`. Birimin tersi: `5<1/sn>`.
- Birimler: `m kg sn A K mol cd`; `N Pa J W V C ohm F H T Wb Hz`; `g ton L dk saat gün inç bar atm eV derece radyan`; ön ekler `p n µ m k M G T`
  (`km`, `cm`, `mm`, `dm`, `msn`, `mg`, `mL`, `kN`, `MW`, `kHz`). Saniye `sn`dir; `s` yoktur, "km/s" saatle karışır.
- `N` ile `kg*m/sn2` aynı tiptir. `km` ile `m` ayrı tiptir: sayı yazdığınız birimde kalır, sessizce çevrilip yuvarlanmaz.
- Radyan birimsiz sayıdır: `açı.çevir<derece>()` düz `ondalık`ta da çalışır. Oranı sayıya çevirmek: `(5<g> / 2<kg>).çevir<1>()`.
- Dizide `toplam()`, `ortalama()`, `enBüyük()`, `sırala()`; `mutlak()`, `biçimle(n)`, `yaz` birimi korur. `Kaydedilebilir` değildir: sayıyı ayırıp birimi alan adına yazın.

### Para: `12.50<TL>`
`para` kuruşu kuruşuna doğrudur: içinde kuruş sayısı durur, `ondalık` gibi yuvarlanmaz. Fiyat, tutar, bakiye için `ondalık` değil `para` kullanın.
```entobi
sabit ara = 1249.90<TL> * 3              // 3749.70 TL, kesin
sabit indirim = ara.çarp(0.15)           // 562.46 TL: yuvarlama burada, bir kez
sabit ödenecek = ara - indirim
sabit matrah = ödenecek.böl(1.2)         // %20 KDV'siz tutar
yaz(ödenecek, ödenecek - matrah)         // 3187.24 TL 531.21 TL
yaz(100<TL>.paylaştır(3))                // [33.34 TL, 33.33 TL, 33.33 TL]
yaz(30<TL>.paylaştır([120<TL>, 80<TL>])) // [18.00 TL, 12.00 TL]: tutarla orantılı
yaz(ödenecek.yerelBiçim())               // 3.187,24 TL
```
- Kesin olan işleçledir: `+`, `-`, `%`, karşılaştırma iki yanda para ister (`x > 0<TL>`); `*` tam sayıyladır. `para / para` orandır (`ondalık`).
- Kesin olmayan adıyla yazılır: `x.çarp(oran)`, `x.böl(sayı)`. Sonuç en yakın kuruştur, yarım kuruş yukarı (eksi tutarda aşağı). `x * 0.2` ve `x / 3` derlenmez (T135).
- `x.paylaştır(n)`, `x.paylaştır(paylar)`: parçaların toplamı her zaman `x`tir, kuruş yitmez. Paylar `dizi<tam>` ya da `dizi<para>`; eksi olamaz, toplamı sıfır olamaz (panik).
- Oran ilk 15 basamağıyla okunur: `0.3` tam onda üçtür, `1 - 0.9` tam onda birdir. `x.çarp(20 / 100)` sıfırdır, tam bölmedir (U012): `0.2` yazın.
- Çevirme: `n * 1<TL>` (lira sayısı), `n * 0.01<TL>` (kuruş sayısı), `x.kuruş()`, `x / 1<TL>` (`ondalık`), `1<TL>.çarp(o)` (ondalıktan, yuvarlar).
- Metinden: `"12,50".para()` (SayıHatası). En çok iki kesir basamağı okunur; `"1.250"` hatadır, bin iki yüz elli demek olabilir.
- Dizide `toplam()`, `enBüyük()`, `enKüçük()`, `sırala()`; `ortalama()` yerine `d.toplam().böl(d.uzunluk())`. Harita anahtarı olur, `Kaydedilebilir`dir (JSON'da sayı: `1249.90`).
- Yalnız Türk lirasıdır. En çok 92 katrilyon lira; aşan hesap panik olur.

### Dar tam sayılar ve bit işlemleri

| | 8 bit | 16 bit | 32 bit | 64 bit |
|---|---|---|---|---|
| işaretli | `tam8` | `tam16` | `tam32` | `tam` |
| işaretsiz | `bayt` | `doğal16` | `doğal32` | `doğal64` |

Sayacınız, tutarınız, sıra numaranız `tam` olsun. Dar tipler dosya biçimi, ağ paketi, özet (CRC, SHA) ve çok büyük diziler içindir
(`entobi derle` ile `dizi<bayt>` öğe başına 1 bayt tutar).

```entobi
değişken a: bayt = 200
değişken b: bayt = 100
yaz(a + b, b - a, (a + b) / 2)     // 300 -100 150
değişken ort: bayt = (a + b) / 2   // sonuç sığar
değişken t: tam = a                // genişleme kendiliğinden
değişken d: bayt = (t + 1).bayt()  // daraltma yazılır; sığmazsa panik
yaz(ort, t, d)
```
- **Aritmetik değerle çalışır**: dar sayı saklanır, hesap `tam`da yapılır; `değişken c = a + b` `tam`dır. İşlenenlerin hepsi hedefe
  kayıpsız geçebiliyorsa sonuç dönüştürmeden konur (`b += a`, `ort = (a + b) / 2`), sığmazsa **taşma paniği**. `b = uzunluk + 1` derlenmez:
  `(uzunluk + 1).bayt()`.
- Yazılı sayının (ve tipi yazılmamış `sabit`in) tipi yoktur: `b & 0xf0`, `b + 1` her genişlikte olur; `değişken b: bayt = 300` derleme hatasıdır.
- `doğal64` işaretli tiplerle aynı hesaba girmez: `x.doğal64()` ya da `x.tam()` yazın. Hesap eksiye düşerse panik.
- Karşılaştırma bütün tam sayı tipleri arasında serbesttir, matematikteki sonucu verir.
- Kaplar genişlemez: `dizi<bayt>`, `dizi<tam>` yerine geçmez; `dönüştür` ile çevirin.

| Bit işlemi | Anlam |
|---|---|
| `a & b`, `a \| b`, `a ^ b` | ve, veya, farklı; sonuç ikisini de alan en dar tip |
| `~a` | bütün bitleri çevirir, tip `a`nınki |
| `a >> n` | sağa kaydırır: 2ⁿ'ye tabana yuvarlayarak bölme |
| `a << n` | 2ⁿ ile çarpma: bit düşecekse **panik**; bit atmak için `sarmalıKaydır(n)` |

`&=`, `|=`, `^=`, `<<=`, `>>=` de vardır. Bit işleçleri birbirleriyle ve `+ - * / %` ile **ayraçsız karışmaz** (S029): `(a << 8) | b`.
Karşılaştırmadan sıkıdırlar: `a & 4 != 0`, `(a & 4) != 0` demektir. `~` sonucu kendiliğinden genişlemez: `r & ~m.doğal32()`.
`ve`, `veya`, `değil` yalnız mantık değerleri içindir.

```entobi
fonksiyon fnv(veri: dizi<bayt>) -> doğal32
    değişken h: doğal32 = 0x811c_9dc5
    her b veri içinde
        h = (h ^ b).sarmalıÇarp(0x0100_0193)
    son
    döndür h
son
yaz(fnv("merhaba".baytlar()).onaltılı(8))
```

### Metinler
```entobi
değişken ad = "Can"
yaz("Merhaba {ad}, adının uzunluğu {ad.uzunluk()}")   // metin içi ifade
yaz("Süslü parantez için: \{ \}")
yaz("satır\nsonu\tsekme \"tırnak\" \\ ters bölü")
```
Metin içinde `{ifade}` yazılan her şey değerlendirilip metne çevrilir. `{` her zaman ifade başlatır; süslü parantezin
kendisi `\{` ve `\}` yazılır: `"\{" + x + "\}"`, `"\{\"ad\": 1\}"`. `"{"`, `"{}"`, `"{{"` hatadır (S028; `düzelt` kaçışlar).
Metinler değişmezdir; `+` ile birleştirilir.
Döngüde `s += "x"` hızlıdır (doğrusal zaman).

Büyük/küçük harf ve sıralama Türkçe kurallarla yapılır:
```entobi
yaz("istanbul ılık".büyükHarf())   // İSTANBUL ILIK
yaz("cam" < "çay")                 // doğru (Türk alfabesi: c, ç, d ...)
```

---

## 3. Koşullar

```entobi
eğer puan >= 85 ise
    yaz("pekiyi")
yoksa eğer puan >= 50 ise
    yaz("geçti")
yoksa
    yaz("kaldı")
son
```
Koşul `mantık` olmalıdır (`eğer sayı ise` geçersiz; `eğer sayı != 0 ise` yazın). Koşulda `=` yazarsanız
derleyici `==` önerir. Karşılaştırmalar zincirlenmez: `0 < x ve x < 10`.

### Değer veren `eğer`

`eğer`, değer beklenen yerde yazılırsa seçilen kolun değerini verir (öneri 017):
```entobi
değişken puan = 70
değişken durum = eğer puan >= 50 ise "geçti" yoksa "kaldı" son
değişken harf = eğer puan >= 85 ise
    "A"
yoksa eğer puan >= 50 ise
    "C"
yoksa
    "F"
son
yaz(durum, harf, "bonus: {eğer puan > 90 ise 10 yoksa 0 son}")
```
- `yoksa` zorunludur, `son` her zaman yazılır; `yoksa eğer` zincirinde tek `son` yeter.
- Kol ya tek bir değerdir ya da akışı bitirir: `döndür`, `fırlat`, `dur`, `devam`. `değişken n = eğer x != yok ise x yoksa döndür 0 son`
  satırından sonra `n` `tam`dır. Kolda birden çok deyim gerekiyorsa olağan `eğer` yazılır.
- Yerin tipi yazılıysa kollar ona uyar; değilse ortak tipleri alınır: `tam` ile `ondalık` → `ondalık`, `T` ile `yok` → `T?`.
- Yalnız seçilen kol çalışır. Satır başındaki `eğer` hep deyimdir, değeri kullanılmaz.
- İşlecin sağında `son`a kadar uzanır: `1 + eğer k ise 2 yoksa 3 son`; solunda ayraçla da yazılabilir: `(eğer k ise 2 yoksa 3 son) * 10`.
- `eşle` de değer verir (§9).

---

## 4. Döngüler

```entobi
// Sayaçlı: 0'dan 9'a (10 hariç)
her i 0..10 içinde
    yaz(i)
son

// 1'den 10'a (10 dahil)
her i 1..=10 içinde
    yaz(i)
son

// Dizi üzerinde; sıra numarasıyla birlikte
değişken meyveler = ["elma", "armut"]
her meyve meyveler içinde
    yaz(meyve)
son
her sıra, meyve meyveler içinde
    yaz("{sıra}: {meyve}")
son

// Harita: anahtar, değer
her ürün, adet ["kalem": 3, "silgi": 5] içinde
    yaz("{ürün} → {adet}")
son

// Metnin harfleri
her harf "çiçek" içinde
    yaz(harf)
son

// Koşullu döngü
değişken n = 0
döngü n < 5 iken
    n += 1
son

// Sonsuz döngü: 'dur' ile çıkılır (`döngü doğru iken` de aynıdır)
döngü
    n -= 1
    eğer n == 0 ise
        dur
    son
son
```
`dur` döngüden çıkar, `devam` sonraki tura geçer. `döngü (x ?? dur) > 3 iken` gibi koşulun içine yazılırsa dıştaki döngünündür. Döngü değişkenleri (`her` ile tanımlananlar) öğenin kopyasıdır,
değiştirilemez; öğeleri yerinde değiştirmek için `her değiştir x d içinde` (§6).

---

## 5. Fonksiyonlar

```entobi
fonksiyon topla(a: tam, b: tam) -> tam
    döndür a + b
son

fonksiyon selamla(ad: metin)          // dönüş tipi yoksa değer döndürmez
    yaz("Merhaba {ad}")
son

yaz(topla(2, 3))
yaz(topla(b: 10, a: 1))               // adlandırılmış argümanlar
```
- Parametre tipleri zorunludur, dönüş tipi `->` ile yazılır.
- Dönüş tipi olmayan fonksiyonun sonucu bir değer değildir: `değişken x: tam? = selamla("a")` ya da
  `[selamla("a")]` derleme hatasıdır (T079). Bu, `yok` değerinden farklıdır: `yaz(yok)` `yok` yazar.
- Parametreler varsayılan değer alabilir: `fonksiyon fiyat(t: ondalık, kdv: tam = 20)`. Varsayılan her çağrıda
  yeniden hesaplanır (Python'daki paylaşılan değişken liste tuzağı yoktur) ve yalnız dosya düzeyindeki adları görür.
  Varsayılanın kendini yeniden gerektirmesi (`fonksiyon f(a: tam = f())`) derleme hatasıdır (T076).
- Değer döndüren fonksiyonun her yolu `döndür` ile bitmelidir; derleyici denetler.
- Parametreler **okunurdur**: fonksiyon argümanını değiştirmez. Değiştirecekse parametre `değiştir` ile yazılır,
  çağrıda da `değiştir` yazılır; değişiklik çağıranın değişkenine geçer:
  `fonksiyon ekle(değiştir d: dizi<tam>, x: tam)` … `ekle(değiştir sayılar, 5)`. Argüman bir yer olmalıdır
  (`değiştir h["a"]`, `değiştir k.öğeler`). Yalnız fonksiyonun içinde kullanılacak bir değişiklikse yerel kopya
  alın: `değişken d2 = d`.
- İşlenenler ve argümanlar **soldan sağa** okunur: `x + artır(değiştir x)` soldaki `x`'in eski değerini kullanır.
- Fonksiyonlar dosyanın herhangi bir yerinde tanımlanabilir, önce kullanılabilir.

### İsimsiz fonksiyonlar ve kapanışlar
```entobi
değişken iki_kat = fonksiyon(x: tam) -> tam
    döndür x * 2
son
yaz(iki_kat(21))

fonksiyon toplayıcı(n: tam) -> fonksiyon(tam) -> tam
    döndür fonksiyon(x: tam) -> tam
        döndür x + n          // n yakalanır
    son
son
```
İsimsiz fonksiyon dıştaki yerel değişkenlerin **kopyasını** yakalar; yakalanan değişkene atama yapılamaz,
içine yazmak da (`d.ekle(x)`, `s.alan = 1`) yasaktır. Değişen durum için en dış düzeydeki bir değişkeni
kullanın ya da sonucu döndürün: en dış düzeydeki değişkenler her yerden doğrudan erişilir ve değiştirilebilir.

Çağrının argümanında tek ifadelik fonksiyon **kısa** yazılır: `(x) => ifade`.
```entobi
değişken sayılar = [3, 8, 5, 12]
yaz(sayılar.süz((x) => x > 5))                    // [8, 12]
yaz(sayılar.indirge(0, (toplam, x) => toplam + x)) // 28
sayılar.sırala((a, b) => a > b)
```
- Parametreye tip yazılmaz, tipler çağrılan fonksiyondan gelir; ayraç hep yazılır (`() => …`, `(x) => …`). Belli olmayan tip hatadır (T130).
- Sağdaki tek ifadenin değeri döner, `döndür` yazılmaz; `eğer … son` ve `eşle … son` ifade olarak olabilir. Değer vermeyen iş de olur: `d.herBiri((x) => yaz(x))`.
- Yalnız çağrının argümanında yazılır (S034): değişkende, `döndür`de ve birden çok adımda uzun biçim gerekir.
- Genel fonksiyonda `T` öteki argümanlardan, `U` ifadeden çıkar: `f([1, 2], (x) => "{x}")`; çıkmıyorsa `f<tam, metin>(…)`.
- `indirge`de birikimin tipi başlangıç değerininkidir: ondalık toplamak için `0.0` ile başlanır.
- Yakalama kuralları uzun biçimdekiyle aynıdır.

---

## 6. Diziler ve haritalar

```entobi
değişken d = [5, 3, 8]
d.ekle(1)
yaz(d[0], d[-1], d.uzunluk())      // 5 1 4   (negatif sıra sondan sayar)
d.sırala()
yaz(d.dönüştür((x) => x * x))       // [1, 9, 25, 64]

değişken boşDizi: dizi<metin> = []  // boş dizinin tipi yazılmalı

değişken stok = ["elma": 10, "armut": 5]
stok["kiraz"] = 20
yaz(stok["elma"])                   // anahtar yoksa panik
yaz(stok.al("muz") ?? 0)            // güvenli okuma
değişken boşHarita: harita<metin, tam> = [:]
```
Tipi yazılmayan dizi ve haritanın öğe tipi bütün öğelerin ortak tipidir: `[1, 2.5]` ondalık, `[1, yok]` `dizi<tam?>`, `[[], [1]]`
`dizi<dizi<tam>>`. Hiçbir öğeden belli olmuyorsa (`değişken d = [[]]`, `[:].al("a")`) derleyici tipi yazmanızı ister (T003).

Dizi ve metin sırası her tam sayı tipi olabilir; `tam`a sığmayan `doğal64` sıra paniktir.

`[değer; n]`, değerin `n` kopyasından dizi kurar: `[0; 256]`, `[[0; 3]; 3]`. `n` çalışırken belli olabilir; eksiyse panik.

**Boyu tipte yazılı dizi**, `dizi<T, N>`: tablo, tampon ve sayfa gibi öğe sayısı hiç değişmeyen veriler için.

```entobi
sabit GİRDİ_SAYISI = 4

fonksiyon topla(t: dizi<bayt, GİRDİ_SAYISI>) -> tam
    değişken s = 0
    her x t içinde
        s += x
    son
    döndür s
son

değişken t: dizi<bayt, GİRDİ_SAYISI> = [0; GİRDİ_SAYISI]
t[0] = 7
t[-1] = 3
yaz(t, topla(t), t.dizi() + [1])    // [7, 0, 0, 3] 10 [7, 0, 0, 3, 1]
```

- `N` yazılı sayı ya da yazılı sayılardan hesaplanan bir `sabit`tir. `T` bir tam sayı tipi, `bitler`, yerleşimli yapı (§8) ya da boyu yazılı başka bir dizidir.
- Öğe sayısı tutmazsa (`[1, 2]`) ya da yazılı sıra dışarıdaysa (`t[4]`) program derlenmez (T116); sıra çalışırken belli oluyorsa panik.
- `dizi<bayt, 4>`, `dizi<bayt, 8>` ve `dizi<bayt>` ayrı tiplerdir, kendiliğinden dönüşmez. `ekle`, `sil`, `+` gibi boyu değiştirenler yoktur; `t.dizi()` olağan diziye kopyalar.

**Dizinin parçası**, `dilim<T>`: fonksiyona diziyi ya da bir parçasını kopyalamadan verir.

```entobi
fonksiyon topla(d: dilim<tam>) -> tam
    değişken s = 0
    her x d içinde
        s += x
    son
    döndür s
son

fonksiyon sıfırla(değiştir d: dilim<tam>)
    her değiştir x d içinde
        x = 0
    son
son

değişken v = [5, 8, 3, 9, 1]
yaz(topla(v), topla(v[1..4]), topla(v[-2..5]))    // 26 20 10
sıfırla(değiştir v[0..2])
yaz(v)                                            // [0, 0, 3, 9, 1]
```

- `v[a..b]`: `a` dahil, `b` hariç; eksi sınır sondan sayar, dizinin dışı panik. `..=` yazılamaz. Parça yalnız `dilim<T>` bekleyen argümanda yazılır; saklanacak parça
  kopyadır: `v.dilim(a, b)`.
- Argüman `dizi<T>`, `dizi<T, N>`, `dilim<T>` ya da bunların parçasıdır; öğe tipi aynı olmalıdır.
- Dilimde yalnız `d[i]`, `d[a..b]`, `d.uzunluk()`, `d.boşMu()`, `her … d içinde` ve `d.dizi()` (kopya) vardır; `değiştir` dilimde öğelere yazılır. Sıra dilimin başından
  sayılır, dilimin dışı paniktir. Boyu değiştiren yöntemler yoktur.
- `dilim<T>` yalnız adlı fonksiyonun ve yöntemin parametresinde yazılır (T118): değişkende, alanda, dönüşte, isimsiz fonksiyonda ve görevde olmaz.
- `değiştir v[a..b]` bütün `v`ye erişimdir: aynı çağrıda `v`nin iki parçası birlikte değiştirilemez.
- Sınırlar bütün argümanlar hesaplandıktan sonra denetlenir. Okunan dilim, yazıldığı andaki dizinin görüntüsüdür.

**Ham bellek**, `güvensiz`, `bellek<T>`, `dosyaEşle`: adresi bilinen belleği dilim olarak kullanır (ekran belleği, dosyanın belleğe eşlenmiş hali, önyükleyicinin bıraktığı tablo).

```
fonksiyon boya(değiştir d: dilim<doğal32>, renk: doğal32)
    her değiştir n d içinde
        n = renk
    son
son
fonksiyon ana() fırlatır Hata
    değişken a = dene dosyaEşle("ekran.bin", 0, 4096)      // dosyanın baytları artık bellekte, a adresinde
    boya(değiştir güvensiz "az önce 4096 bayt eşlendi" bellek<doğal32>(a, 1024), 0x00ff00)
son
```

- `güvensiz "gerekçe" ifade`: derleyicinin denetleyemediği bir şeyi (adres geçerli, bellek başkasının değil) sizin üstlendiğiniz yer. Gerekçe düz metindir, boş olamaz.
  Yalnız `bellek<T>(…)`, `aygıt<T>(…)` ve `güvensiz fonksiyon` çağrısı ister; başka yerde yazmak da hatadır (T119). İfadenin başına yazılır, sağındakinin tamamını kapsar
  (isimsiz fonksiyonun gövdesi hariç); ortada gerekirse ayraç: `2 * (güvensiz "…" f(a)) + 1`.
- `güvensiz fonksiyon f(…)`: doğruluğu çağırana bağlı fonksiyon; çağıran `güvensiz` yazar. Fonksiyon değeri ya da arayüz yöntemi olamaz.
- `bellek<T>(adres, n)`: `adres`teki `n` öğe, kopyalanmadan. Yalnız `dilim<T>` bekleyen argümanda yazılır; `T` tam sayı, `ondalık` ya da `bitler` olur (T120). Yerleşimli
  yapı için `bellek<bayt>` verip `Tip.baytlardan(d, sıra)` ile okuyun. Eksi `n`, öğenin boyuna hizalı olmayan adres ve 64 bite sığmayan son paniktir; dilimin sınırları her zamanki gibi denetlenir.
- `dosyaEşle(yol, konum, boy) -> doğal64` (`fırlatır DosyaHatası`): dosyanın o aralığını okunur ve yazılır biçimde belleğe eşler, adresini verir. Yazılan dosyaya geçer.
  Eşleme program bitene dek sürer; Windows o süre boyunca dosyanın kısaltılmasına izin vermez.
- Ham bellek kullanan program yalnız `entobi derle` ile çalışır; `entobi dosya.ent` onu çalıştırmaz.
- `kapıOku8/16/32(kapı)`, `kapıYaz8/16/32(kapı, değer)`: x86'nın giriş/çıkış kapıları. `güvensiz` ister, yalnız `--çekirdek` ile derlenir (§16).
- `entobi denetle --güvensiz dosya.ent`: programdaki ve modüllerindeki bütün gerekçeleri yerleriyle listeler.

**Aygıt**, `aygıt<T>`: donanım kayıtları (seri kapı, zamanlayıcı). Kaynakta görünen her okuma ve yazma, kaydın genişliğinde tam bir erişimdir; atlanmaz, birleştirilmez, sırası değişmez.

```
bitler Durum: doğal32
    boş: mantık
    _: 31 bit
son
yapı SeriKapı yerleşim 8
    veri: doğal32
    durum: Durum
son
fonksiyon gönder(kapı: aygıt<SeriKapı>, b: bayt)
    döngü değil kapı.durum.boş iken        // her turda yeniden okunur
    son
    kapı.veri = b                          // tek yazma, 32 bit
son
fonksiyon seriKapı() -> aygıt<SeriKapı>
    döndür güvensiz "kart kitabı §4.2: seri kapı bu adreste" aygıt<SeriKapı>(0x10000000)
son
```

- `T` yerleşimli yapı ya da `dizi<K, N>`dir. Yol sayıda ya da `bitler`de bitince **kayıttır** (okunur, yazılır); ortasında kalırsa o parçanın aygıtıdır: `kart.kanal[2]`.
- Aygıt küçük bir değerdir: kopyası aynı donanımı gösterir; alan, parametre, dönüş, dizi öğesi olabilir. Göreve verilemez (T109).
- Gizli okuma yoktur (T121): `k.denetim.etkin = doğru` ve `k.sayaç += 1` derlenmez. Açık yazın: `değişken d = k.denetim`, `d.etkin = doğru`, `k.denetim = d`.
- Yapı ya da dizi topluca okunup yazılmaz, `değiştir k.veri` verilmez, parça (`k.d[a..b]`) alınmaz, `T`nin yöntemleri çağrılmaz. `k.adres()` adresi verir; `==` ve `yaz(k)` adrese bakar, donanımı okumaz.
- Her kayıt kendi genişliğine hizalı olmalıdır (T121; adres hizasızsa panik). `büyükUçlu` kayıt çevrilerek okunur ve yazılır.

**Diziler, haritalar ve yapılar değerdir** (Python'dan farklı): `değişken b = a`, atama, argüman, dönüş, diziye
ya da haritaya koymak değeri kopyalar; sonra birini değiştirmek ötekini etkilemez. Kopya ilk yazmaya kadar
ertelenir, okumak ucuzdur. Değiştireceğiniz bir kopyayı açıkça alın (`a.kopya()`): örtük kopyayı değiştirmek
çoğu zaman kaynağı değiştirmek sanılarak yazılır, derleyici U014 ile uyarır.
```entobi
değişken a = [1, 2]
değişken b = a.kopya()
b.ekle(3)
yaz(a, b)                          // [1, 2] [1, 2, 3]

yapı Kalem
    ad: metin
    adet: tam
son
değişken depo = [Kalem("silgi", 2), Kalem("kalem", 5)]
depo[0].adet += 1                  // kaptaki öğeyi yerinde değiştirmek: yolu yazın
her değiştir k depo içinde         // her öğeyi yerinde değiştirmek
    k.adet *= 10
son
değişken gruplar = ["a": [1]]
gruplar["a"].ekle(2)
her g, değiştir d gruplar içinde   // haritada: anahtar, değiştir değer
    d.ekle(0)
son
yaz(depo[0].adet, gruplar)         // 30 ["a": [1, 2, 0]]
```
- Kaptan alıp değiştirmek kaynağı değiştirmez: `değişken k = depo[0]` sonra `k.adet = 0` yalnız kopyayı
  değiştirir (derleyici U014 uyarır). Ya yolu yazın (`depo[0].adet = 0`), ya kopyayı geri koyun (`depo[0] = k`),
  ya da bir blok içinde yerel ödünç alın: `değiştir k = depo[0]`; `k` öğenin kendisidir, ödünç sürerken
  `depo`ya başka yoldan dokunulmaz.
- Döngü değişkeni öğenin kopyasıdır ve değiştirilemez; değiştirmek için `her değiştir x d içinde`.
- Birden çok yerden görülen ortak durum (ağaçta üst düğüm, çalışanın bölümü) nesne olarak paylaşılmaz: her
  kayıt bir kez, bir dizide ya da haritada durur; ötekiler onun anahtarını ya da sırasını (`tam`, `metin`) tutar.
Harita anahtarları `tam`, `metin` ya da `mantık` olabilir.
`her k, v h içinde` dolaşma döngü başındaki haritanın üzerindendir: döngüde eklenen ya da silinen anahtar o
dolaşmayı etkilemez.

---

## 7. `yok` güvenliği

Bir değer yalnızca tipi `T?` ise `yok` olabilir. Derleyici, kontrol edilmemiş bir `T?` değerin `T` gibi
kullanılmasına izin vermez:

```entobi
fonksiyon bul(d: dizi<metin>, aranan: metin) -> tam?
    her i, x d içinde
        eğer x == aranan ise
            döndür i
        son
    son
    döndür yok
son

değişken sıra = bul(["a", "b"], "b")
eğer sıra != yok ise
    yaz(sıra + 1)        // burada sıra: tam
son
yaz(sıra ?? -1)          // yoksa varsayılan

fonksiyon uzunluğu(m: metin?) -> tam
    eğer m == yok ise
        döndür 0         // erken çıkış
    son
    döndür m.uzunluk()   // buradan sonra m: metin
son
```
Güvenli zincirleme `?.`: değer `yok` ise sonuç `yok`, değilse alana ya da yönteme erişilir; sonucun tipi `T?` olur:
```entobi
yapı Adres
    şehir: metin
son
yapı Müşteri
    adres: Adres?
son
değişken m: Müşteri? = Müşteri(yok)
yaz(m?.adres?.şehir ?? "bilinmiyor")
```
`a ?? b`de iki yan da `T?` ise sonuç `T?`dir: `ilk(x) ?? ikinci(x) ?? 0`.

`??`nin sağına çıkış da yazılır: `döndür`, `fırlat`, `dur`, `devam`. Değer `yok` ise o satır çalışır, değilse sonuç `T`dir:
```entobi
fonksiyon anahtar(satır: metin) -> metin?
    sabit i = satır.bul("=") ?? döndür yok
    döndür satır.parça(0, i)        // i: tam
son
yaz(anahtar("renk=mavi"), anahtar("boş"))
değişken toplam = 0
her x [3, yok, 4] içinde
    toplam += x ?? devam
son
yaz(toplam)
```

Metnin ve dizinin `bul` yöntemi de `tam?` verir; `-1` "bulunamadı" demek değildir. Sonucu `i < 0` ya da `i == -1` diye sınamak T123
hatasıdır (`entobi düzelt` `i == yok` yazar). Bulunamayınca sona dek almak için: `s.parça(0, s.bul("=") ?? s.uzunluk())`.

`x?.ekle(3)` gibi alıcısını değiştiren çağrı `x`in kendisini değiştirir (`yok` ise bir şey yapmaz); bunun için `x` değiştirilebilir
bir yer olmalıdır. Zincirin ortasından değiştirilemez (`x?.d?.ekle(3)` hatadır): önce `eğer x != yok ise` ile daraltın.

Derleyici, bir yerin `yok` olmadığını satır satır izler (öneri 039). Yer: ad, alan (`k.ad`, `öz.adres.şehir`), öğe (`d[0]`, `d[i]`, `h["a"]`; `d[i + 1]` izlenmez).
- **Öğrenir:** sınamadan (`ve`, `veya`, `değil` ve döngü koşulu dahil) ve `yok` olmayan değer yazmaktan:
```entobi
fonksiyon topla(x: tam?, y: tam?) -> tam
    değişken a = x
    eğer a == yok ise
        a = 0
    son
    eğer y == yok ise
        döndür a
    son
    döndür a + y                    // ikisi de tam
son
yaz(topla(yok, 5), topla(2, yok))
```
- **Unutur:** yere `yok` olabilen değer yazılınca, `değiştir` ile `T?` parametreye verilince, taşıyanı değişince. Döngüde sonraki tur da hesaba katılır. Hata iletisi unutulduğu satırı gösterir.
- Fonksiyonların da değiştirdiği en dış düzey değişken her çağrıda unutulur: çağrı onu `yok` yapmış olabilir. Sınamadan önce ada alın: `sabit y = oturum`, `eğer y != yok ise`.
- `değişken a: tam? = 3` dolu bilinir ama tipi `tam?` kalır; `değişken b = a` da `tam?`dır. Zaten sınanmış değeri yeniden sınamak uyarıdır (U024).
- Varsayılan parametre değerinde ve sözleşmede `döndür`, `fırlat` yazılmaz (S041).

---

## 8. Yapılar

```entobi
yapı Hesap
    sahip: metin
    bakiye: ondalık = 0        // varsayılan değer

    fonksiyon yatır(değiştir öz, tutar: ondalık)
        öz.bakiye += tutar
    son

    fonksiyon özet(öz) -> metin
        döndür "{öz.sahip}: {öz.bakiye}"
    son
son

değişken h = Hesap("Ayşe")              // sıralı alanlar
değişken k = Hesap(sahip: "Can", bakiye: 50)
h.yatır(100)
yaz(h.özet())
yaz(h)                                    // Hesap(sahip: "Ayşe", bakiye: 100.0)
```
Yöntemlerin ilk parametresi `öz`'dür ve okunurdur; `öz`'ü değiştiren yöntem `değiştir öz` yazılır. Çağrısı
işaretsizdir (`h.yatır(100)`) ama bir değişken ya da yer üzerinde olmalıdır (`hesaplar[0].yatır(5)`), geçici bir
değer üzerinde olamaz. Yapılar değerdir (§6). `==` yapısal eşitliktir (alanlar karşılaştırılır; `SayıDeğil` hiçbir değere, kendine de eşit değildir).
Alan varsayılanı her oluşturmada yeniden hesaplanır (`c: dizi<tam> = []` her nesneye ayrı dizi verir) ve dosya
düzeyindeki sabit/değişkenleri görür.
Değiştirilecek kopya açıkça alınır: `değişken k = h.kopya()` (§6).
Yapı kendi tipini doğrudan alan yapamaz (`yapı Düğüm` içinde `sonraki: Düğüm`: ilk düğümü oluşturmak için bir düğüm gerekirdi, T111);
`Düğüm?`, `dizi<Düğüm>` ya da harita kullanılır.
Entobi'de kalıtım yoktur; ortak davranış arayüzlerle kurulur.

### Tek sahipli değer: `kopyasız yapı`

Açık dosya, bağlantı, kilit gibi kaynaklar kopyalanamaz: iki kopya aynı kaynağı iki kez kapatırdı. `kopyasız yapı`nın her an tek sahibi vardır; sahibi
gidince kaynak kendiliğinden, tam bir kez kapanır.

```entobi
kopyasız yapı Kilit
    ad: metin

    fonksiyon kapanırken(değiştir öz)          // sahibi gidince kendiliğinden çalışır
        yaz("{öz.ad} bırakıldı")
    son
son

fonksiyon bak(k: Kilit)                        // yalnız kullanır
    yaz(k.ad)
son

fonksiyon devral(taşı k: Kilit)                // sahibi olur; bitince k kapanır
    yaz("{k.ad} devralındı")
son

fonksiyon ana()
    değişken a = Kilit("a")
    değişken b = Kilit("b")
    bak(a)
    devral(taşı a)                             // a'nın sahipliği geçti; a artık kullanılamaz
    a = Kilit("yeni a")                        // yeniden değer verilebilir
son                                            // son açılan ilk kapanır: b, sonra yeni a
ana()
```

- `değişken d = c` hatadır (T122); devretmek için `taşı c` yazılır. Taşınan adı kullanmak derlenmez (T127).
- `döndür d` ve `taşı öz` alan yöntemin alıcısı (`d.bitir()`) `taşı` istemez: ad orada biter.
- Alanında kopyasız değer taşıyan yapı da `kopyasız` yazılır; alanlar tanım sırasının tersine kapanır. Alan tek başına dışarı alınamaz, yerinde kullanılır.
- Blok nasıl biterse bitsin (`döndür`, `dene`, `fırlat`, `dur`, `devam`) kapanış çalışır; `panik` ve `çık` çalıştırmaz. `x = yeni` eskisini kapatır.
- Bir dalda taşınan değer dallar birleşince artık yoktur; öteki dalın sonunda kapanır. Döngüden önce tanımlanan değer döngüde ancak `döndür` ya da `fırlat` ile
  biten kolda, ya da aynı turda yeniden değer verilirse taşınır.
- `kapanırken` elle çağrılamaz, hata veremez. Hatayı bildirmek için `bitir(taşı öz) fırlatır …` gibi bir yöntem yazılır.
- Şimdilik `T?`, dizi, harita, çeşit ve genel tip içine konamaz, isimsiz fonksiyona ve göreve geçmez; `==` ve metne çevirme yoktur.

Uzun örnek: `ornekler/depo.ent` (veriyi dosyada tutan anahtar-değer deposu).

### Bir sayının içindeki alanlar: `bitler`

Donanım ve dosya biçimleri birkaç bilgiyi tek sayıya sıkıştırır. `bitler` bu alanlara ad verir; kaydırma ve maske yazılmaz:

```entobi
bitler KesmeBayrakları: bayt        // taban: bayt, doğal16, doğal32 ya da doğal64
    tür: 4 bit                      // ilk alan en düşük bitlerdedir
    _: 1 bit                        // ayrılmış: okunamaz, yazılamaz, değeri korunur
    düzey: 2 bit
    var: mantık                     // 1 bit
son

değişken b = KesmeBayrakları(tür: 14, düzey: 0, var: doğru)
yaz(b.sayı().onaltılı())            // 8e
b.düzey = 3
b.tür -= 1
yaz(b)                              // KesmeBayrakları(tür: 13, düzey: 3, var: doğru)
değişken o = KesmeBayrakları.sayıdan(0x8e)
yaz(o.tür, o.var, o == b)           // 14 doğru yanlış
```

- Genişliklerin toplamı tabana eşit olmalıdır, değilse derlenmez. `n bit` alan, sığdığı en dar işaretsiz tipte okunur (4 bit → `bayt`, 12 bit → `doğal16`).
- Sığmayan değer yazılmaz: `b.tür = 16` derleme hatası, `b.tür = x` paniktir. Alan yazmak öteki bitleri değiştirmez.
- `b.sayı()` taban sayıyı, `Tip.sayıdan(n)` o sayının değerini verir. `Tip.yeni()`: varsayılanı olan alan (`hep1: 1 bit = 1`) onu, ötekiler 0 alır. `Tip.boy` bayt sayısıdır.
- Yapı gibi değerdir, yöntemi ve `açık` alanı olabilir; arayüz uygulayamaz, harita anahtarı olamaz. `==` ayrılmış bitlere de bakar; sıfır olmayan ayrılmış alan `_: 1` diye yazılır.
- Bit alanı `değiştir` ile verilemez; `b.tür += 1` serbesttir. Gizli alanı olan tipte `sayı`, `sayıdan`, `yeni`, `baytlar` ve `baytlardan` yalnız tanımlayan modülde kullanılır.

### Baytlardaki yeri belli yapı: `yerleşim`

Dosya başlığı, ağ paketi ve donanım tablosu gibi her alanın kaçıncı baytta durduğu belli olan veriler için:

```entobi
yapı Paket yerleşim 8
    sürüm: bayt
    _: bayt                         // ayrılmış: okunamaz, yazılamaz, değeri korunur
    boy: büyükUçlu doğal16          // yüksek bayt önde (ağ sırası)
    adres: dizi<bayt, 4> = [127, 0, 0, 1]
son

değişken p = Paket.yeni()
p.sürüm = 4
p.boy = 300
yaz(p.baytlar())                    // [4, 0, 1, 44, 127, 0, 0, 1]

değişken veri: dizi<bayt> = [9, 9, 6, 0, 0, 20, 10, 0, 0, 7]
değişken gelen = Paket.baytlardan(veri, 2)      // 2. bayttan başla; veri yetmezse yok
eğer gelen != yok ise
    yaz(gelen.boy, gelen.adres)     // 20 [10, 0, 0, 7]
son
```

- `yerleşim` sonrasındaki bayt sayısı alanların toplamına eşit olmalıdır, değilse derlenmez (T117; ileti her alanın başladığı baytı yazar). Alanlar bitişiktir, gizli
  boşluk yoktur: C'nin hizalamak için bıraktığı boşluk `_: dizi<bayt, 3>` gibi yazılır.
- Alan tipi tam sayı, `bitler`, başka bir yerleşimli yapı ya da bunların `dizi<T, N>`sidir. `mantık` için `bitler` ya da `bayt` kullanılır.
- Çok baytlı sayı düşük bayttan başlar; `büyükUçlu` sırayı çevirir. Yalnız yeri etkiler: `p.boy` olağan bir `doğal16`dır.
- `x.baytlar()`, `Tip.baytlardan(veri, sıra) -> Tip?` (`sıra` yazılmazsa 0), `Tip.yeni()` ve `Tip.boy` `bitler`de de vardır.
- Bunun dışında olağan yapıdır: kurucu (ayrılmış alanı atlar), yöntem, `uygula`, varsayılan, `değiştir`. Tip parametresi alamaz. `==` ayrılmış alanlara da bakar.

---

## 9. Çeşitler (seçenekli tipler) ve `eşle`

```entobi
çeşit Şekil
    Daire(yarıçap: ondalık)
    Dikdörtgen(en: ondalık, boy: ondalık)
    Nokta

    fonksiyon alan(öz) -> ondalık
        eşle öz
            Daire(r) => döndür PI * r * r
            Dikdörtgen(e, b) => döndür e * b
            Nokta => döndür 0.0
        son
    son
son

değişken ş = Daire(2.0)          // ya da Şekil.Daire(2.0)
yaz(ş.alan())
```
Bir çeşit üzerindeki `eşle`, tüm durumları ele almak zorundadır; eksik durum derleme hatasıdır
(ya da `yoksa =>` kolu yazılır). `_` bir alanı yok sayar: `Teslim(_), İptal(_) => ...`.
Kütüphanenin büyüyecek çeşidi `açık çeşit Olay genişler` diye işaretlenir: kendi modülünde kural aynıdır, başka modülde
`eşle` ve çok kollu `yakala` bütün durumları yazsa da `yoksa =>` ister; böylece sonradan eklenen durum kullananı kırmaz.
`DosyaHatası`, `web.AğHatası` ve `zaman.TarihHatası` böyledir (öneri 015).
İç içe kalıp yoktur: kalıbın içine durum yazılmaz (`Hatalı(Boş)` hatadır); önce ada bağlayıp kolda ayırın:
`Hatalı(h) => eşle h`, alt satırlarda `Boş => ...`.
Aynı durum adı iki çeşitte varsa yalın ad beklenen tipe göre çözülür; bağlam yoksa `Şekil.Daire` diye yazılmalıdır.
Durumla aynı adlı bir fonksiyon ya da değişken tanımlanırsa yalın ad onu gösterir (derleyici uyarır).

`eşle` tam sayı, ondalık, metin ve mantık değerlerinde de çalışır:
```entobi
eşle puan
    90..=100 => yaz("pekiyi")
    70..90 => yaz("iyi")
    50, 51, 52 => yaz("sınırda")
    yoksa => yaz("diğer")
son

eşle komut
    "başla" =>
        yaz("başlatılıyor")
        yaz("tamam")
    "dur" => yaz("durduruluyor")
    yoksa => yaz("bilinmeyen komut")
son
```

Değer beklenen yerde `eşle`, uyan kolun değerini verir (öneri 017). Kural değer veren `eğer`inkiyle aynıdır: kol, `=>` ile aynı
satırda tek bir değerdir ya da akışı bitirir. Bütün durumlar ele alınır ya da `yoksa =>` yazılır; sayı ve metinde `yoksa =>` hep gerekir:
```entobi
değişken puan = 75
değişken harf = eşle puan
    90..=100 => "A"
    70..90 => "B"
    yoksa => "C"
son
yaz(harf)
```

---

## 10. Arayüzler

```entobi
arayüz Konuşan
    fonksiyon ses(öz) -> metin
son

yapı Kedi uygula Konuşan
    fonksiyon ses(öz) -> metin
        döndür "Miyav!"
    son
son

fonksiyon konuştur(k: Konuşan)
    yaz(k.ses())
son
konuştur(Kedi())
değişken hayvanlar: dizi<Konuşan> = [Kedi()]
```
Bir yapı ya da çeşit (`çeşit Şekil uygula Konuşan`) `uygula` ile bildirdiği arayüzün tüm yöntemlerini aynı imzayla
tanımlamalıdır; eksik yöntem derleme hatasıdır.

---

## 11. Genel tipler

Bir fonksiyon, yapı ya da çeşit tip parametresi alabilir. Tip parametresi kullanıldığı yerden
çıkarılır; derleyici her farklı tip için ayrı, tam tipli bir kopya üretir (çalışma anında ek maliyet yoktur).

```entobi
fonksiyon enBüyüğü<T: Sıralanabilir>(d: dizi<T>) -> T
    değişken en = d[0]
    her x d içinde
        eğer x > en ise
            en = x
        son
    son
    döndür en
son
yaz(enBüyüğü([3, 9, 2]), enBüyüğü(["armut", "elma"]))

yapı Yığın<T>
    öğeler: dizi<T> = []
    fonksiyon it(değiştir öz, x: T)
        öz.öğeler.ekle(x)
    son
    fonksiyon çek(değiştir öz) -> T?
        eğer öz.öğeler.boşMu() ise
            döndür yok
        son
        döndür öz.öğeler.çıkar()
    son
son
değişken y: Yığın<tam> = Yığın()
y.it(5)

çeşit Cevap<T>
    Var(değer: T)
    Boş(neden: metin)
son
fonksiyon bul(d: dizi<tam>, x: tam) -> Cevap<tam>
    her i, v d içinde
        eğer v == x ise
            döndür Var(i)
        son
    son
    döndür Boş("bulunamadı")
son
```
Tip çıkarılamıyorsa (örneğin `Yığın()` tek başına) çağrıda yazılır: `değişken y = Yığın<tam>()`, `oku<Ayar>(m)` (öneri 022).
Hepsi yazılır ya da hiçbiri. Beklenen tip `dene` ve `yakala`dan da geçer: `sabit a: Ayar = dene oku(m)`.
Argüman listesinde yan yana iki karşılaştırma (`f(x < A, B > (c))`) tip argümanı gibi okunur; ayraç içine alınır: `f((x < A), (B > (c)))`.

**Kısıt** (öneri 014): genel gövde tanımda, bir kez, `T` her tip olabilirmiş gibi denetlenir. `T` ile daha fazlasını yapmak için kısıt yazılır:
`<T: Sıralanabilir>`; birden çoğu `ve` ile bağlanır: `<T: Anahtar ve Konuşan>`.

| Kısıt | Verdiği | Uyan tipler |
|---|---|---|
| (yok) | saklamak, geçirmek, döndürmek, yazdırmak (`"{x}"`) | hepsi |
| `Eşitlenebilir` | `==`, `!=`, dizide `içerir` ve `bul` | fonksiyon taşımayan her tip |
| `Anahtar` | harita anahtarı; eşitlik de | tam sayılar, `metin`, `mantık` |
| `Sıralanabilir` | `<`, `<=`, `>`, `>=`, dizide `sırala()`; eşitlik de | tam sayılar, `ondalık`, `para`, `metin` |
| `Sayı` | `x.ondalık()`, dizide `ortalama()`, `enBüyük()`, `enKüçük()`; `Sıralanabilir`in verdikleri de | tam sayılar, `ondalık` |
| `Yerleşimli` | boyu yazılı dizinin öğesi (`dizi<T, 4>`); eşitlik de | tam sayılar, `bitler`, yerleşimli yapılar ve bunların boyu yazılı dizileri |
| `Aktarılabilir` | `başlat` ile göreve geçmek | göreve geçebilen tipler |
| `Kaydedilebilir` | veriye çevrilmek ve veriden kurulmak (`json.yaz`, `json.oku<T>`, §15) | sayılar, `mantık`, `metin`, `zaman.Tarih`; `uygula Kaydedilebilir` yazan yapı ve çeşitler; bunların `T?`, dizi ve haritaları |
| arayüz adı | arayüzün yöntemleri; `T` o arayüzün beklendiği yere verilebilir | arayüzü `uygula`yan yapı ve çeşitler |

- Eksik kısıt tanımda T125'tir (`entobi düzelt` ekler); uymayan tip kullanıldığı yerde T124: `enBüyüğü([Nokta(1, 2)])`.
- Yapının kısıtı onu anan genel imzada da yazılır: `fonksiyon yeni<T: Sıralanabilir>() -> SıralıListe<T>`.
- `T`nin alanı ve aritmetiği yoktur. Hesap isteyen genel kod `Sayı` kısıtıyla `x.ondalık()` yazar ya da işlemi parametre olarak alır:
  `işlem: fonksiyon(T, T) -> T`.

## 12. Hatalar

Entobi iki tür sorunu ayırır (ayrıntı: `belgeler/oneriler/001-hata-modeli.md`):
- **Hata**: beklenen durum (dosya yok, geçersiz girdi). Fonksiyon bunu imzasında `fırlatır` ile söyler;
  çağıran ele alır.
- **Panik**: programcı hatası (taşma, dizi sınırı, `panik(...)`). Program durur, yeri ve nedeni gösterilir.

```entobi
yapı GirdiHatası uygula HataTürü
    girdi: metin
    fonksiyon mesaj(öz) -> metin
        döndür "geçersiz yaş: \"{öz.girdi}\""
    son
son

fonksiyon yaşÇöz(m: metin) -> tam fırlatır GirdiHatası
    değişken yaş = m.tam() yakala _ => fırlat GirdiHatası(m)
    eğer yaş < 0 ise
        fırlat GirdiHatası(m)
    son
    döndür yaş
son

fonksiyon yaşRaporu(m: metin) -> metin fırlatır GirdiHatası
    değişken yaş = dene yaşÇöz(m)          // hata varsa çağırana iletilir
    döndür "yaş: {yaş}"
son

yaz(yaşÇöz("") yakala _ => 0)              // yerinde ele al: varsayılan değer
değişken r = yaşRaporu("") yakala h => "hata: " + h.mesaj()
yaz(r)
eşle yaşÇöz("42")                          // sonuç bir değerdir: Tamam ya da Hatalı
    Tamam(y) => yaz(y)
    Hatalı(h) => yaz(h.mesaj())
son
```
- `-> T fırlatır H`: fonksiyon başarıda `T`, hatada `H` verir. `döndür` her zaman başarıdır, `fırlat` her
  zaman hatadır. Hata tipi `HataTürü` arayüzünü uygular (`mesaj()` Türkçe açıklama) ya da genel `Hata`dır:
  `fırlatır Hata` yazan fonksiyonda `fırlat "metin"` yeterlidir.
- Çağrının sonucu `Sonuç<T, H>` değeridir (`Tamam(değer)` / `Hatalı(hata)`). Değeri almanın yolları:
  `dene f()` (hatayı iletir; yalnız hata döndürebilen fonksiyonda ya da en dış düzeyde), `f() yakala h => …`
  (yerinde ele alır; kol bir değer ya da `döndür`, `fırlat`, `dur`, `devam` olabilir), `eşle f()` (`Tamam`/`Hatalı`
  kolları; `eşle dene f()` ve `eşle f() yakala …` ise açılmış değeri eşler, orada bu kollar yazılmaz).
- `dene`, zincirdeki her halkayı açar (`dene oku(yol).uzunluk()`), argümanlara dokunmaz:
  `dene ayrıştır(dene oku(yol))`.
- Hatayı görmezden gelmek derleme hatasıdır; bilerek yok saymak açıkça yazılır: `kaydet(x) yakala _ => yok`.
  Sonucu değişkene koyup hiç okumamak da aynı hatadır (`değişken s = kaydet(x)`).
  Değeri kullanılmayan (deyim olarak yazılan) `yakala`nın kolu bir eylem de olabilir: `kaydet(x) yakala h => yaz(h.mesaj())`.
- Hatada değer yoksa `yok`: kolu `yok` olan `yakala` `T?` verir (Python'da `try/except` ile `None`, Swift `try?`):
  `değişken n = m.tam() yakala _ => yok` → `n` `tam?`; `-> tam?` fonksiyonda `döndür m.tam() yakala _ => yok`.
  Yer `tam` istiyorsa (`değişken n: tam = …`) hatadır; varsayılan verin: `yakala _ => 0`.
- `yakala` zinciri açmaz: `f().g() yakala …` değil, `(f() yakala h => …).g()` ya da `dene f().g()` yazılır.
- Hata verebilen yerleşikler: `dosyaOku/Yaz/Ekle/YazGüvenli` → `DosyaHatası` (`Bulunamadı(yol)`, `İzinYok(yol)`,
  `ZatenVar(yol)`, `Diğer(yol, açıklama)`); metinde `tam()`, `ondalık()` → `SayıHatası` (`Boş`, `Geçersiz(girdi, tip)`, `Taşma(girdi)`).
  Bu tipler giriş modülündedir, her programda tanımlıdır.
- Tipli hata, `fırlatır Hata` olan fonksiyonda `dene`/`fırlat` ile kendiliğinden genel `Hata`ya çevrilir.
- Hata tipi bir çeşit de olabilir; çok kollu `yakala` durumlara göre ayırır (tek kollu `yakala h =>` ayırmaz, `h` hatanın
  adıdır: `yakala Boş => 0` hatadır). `sarar` işaretli durum, o tipteki hatayı `dene`/`fırlat` sırasında
  kendiliğinden sarar (aynı tipi iki durum saramaz):

```entobi
çeşit AyarHatası uygula HataTürü
    sarar Dosya(hata: DosyaHatası)
    Eksik(alan: metin)
    fonksiyon mesaj(öz) -> metin
        eşle öz
            Dosya(h) => döndür "ayar dosyası: " + h.mesaj()
            Eksik(a) => döndür "ayarda '{a}' yok"
        son
    son
son
fonksiyon ayarAdı(yol: metin) -> metin fırlatır AyarHatası
    değişken m = dene dosyaOku(yol)         // DosyaHatası → AyarHatası.Dosya
    eğer değil m.içerir("ad=") ise
        fırlat Eksik("ad")
    son
    döndür m
son
değişken ad = ayarAdı("") yakala h
    Dosya(_) => "varsayılan"
    yoksa => fırlat h
son
yaz(ad)
```
- Genel `Hata` asıl hatanın tipini unutmaz. Kol tip adıyla (`Tip(h)`: o tipteki hatayı `h` olarak alır) ya da
  tip + durum adıyla (`Tip.Durum(alanlar)`) yazılır. Genel Hata her tipten hata taşıyabildiği için `yoksa` zorunludur.
  `h.neden()` sarılmış alt hatayı (`sarar` durumunun taşıdığı) `Hata?` olarak, `h.iz()` hata izini metin olarak verir:

```entobi
yapı ZamanAşımı uygula HataTürü
    süre: tam
    fonksiyon mesaj(öz) -> metin
        döndür "{öz.süre} sn içinde yanıt yok"
    son
son
fonksiyon bağlan() -> metin fırlatır ZamanAşımı
    fırlat ZamanAşımı(30)
son
fonksiyon başlat(n: tam) -> metin fırlatır Hata
    eğer n == 0 ise
        döndür dene ayarAdı("")             // AyarHatası → Hata
    son
    döndür dene bağlan()                    // ZamanAşımı → Hata
son
her n 0..2 içinde
    değişken s = başlat(n) yakala h
        AyarHatası.Dosya(d) => "ayar yok: " + d.mesaj()
        ZamanAşımı(z) => "{z.süre} sn beklendi"
        yoksa => fırlat h
    son
    yaz(s)
son
yaz(başlat(0) yakala h => h.neden()?.mesaj() ?? "-")    // '' bulunamadı
```
- En dış düzeyde `dene` ile iletilen hata programı "hata: …" iletisiyle bitirir (çıkış kodu 1) ve **hata izini**
  gösterir: hatanın fırlatıldığı satır ve iletildiği her `dene` satırı. `panik` çıkış kodu 101'dir ve hiçbir
  `yakala` tutamaz. İz, en son 16 hata için tutulur.

- `fırlat` yalnız `fırlatır` ile bildirilmiş fonksiyonda ve en dış düzeyde yazılır (en dış düzeyde programı
  "hata: …" ile bitirir). Eski `dene … yakala … son` bloğu kaldırıldı (T089); yerine `yakala` ya da `dene` yazılır.
- Programcı hataları **paniktir**, tutulamaz, programı çıkış kodu 101 ile bitirir: dizi sınırı, olmayan harita
  anahtarı, sıfıra bölme, tam sayı taşması, `doğrula` başarısızlığı, sonsuz özyineleme, `panik(...)`. Girdiye bağlı
  durumlar için panik etmeyen kardeşleri kullanın: `d.al(i)`, `h.al(k)` (`yok` döner).

---

## 13. Modüller: `kullan` ve `açık`

Her dosya bir modüldür. Başka dosyanın adları **modül adıyla** yazılır; dışa açılan her şey `açık` ile işaretlenir.
```entobi
// moduller/para.ent: kütüphane
açık sabit KDV_ORANI = 20

açık fonksiyon kdvli(tutar: ondalık) -> ondalık
    döndür kuruşaYuvarla(tutar * (1 + KDV_ORANI / 100.0))
son

fonksiyon kuruşaYuvarla(x: ondalık) -> ondalık      // gizli: yalnız bu dosyada
    döndür (x * 100).yuvarla() / 100.0
son
```
```entobi
// ana.ent: program
kullan "moduller/para"                      // bu projenin dosyası: tırnak içinde, uzantısız
kullan standart/zaman                       // standart kütüphane
yaz(para.kdvli(100), para.KDV_ORANI, zaman.artıkYılMı(2028))
```
Erişim adını kendiniz de verebilirsiniz: `kullan "moduller/kdv-hesap" olarak kdv` (dosya adı bir ad olamıyorsa
gereklidir).
- **Erişim:** `para.kdvli(1)`, tipte `zaman.Tarih`, çeşit durumunda `json.Değer.Sayı(1)`. Tipin belli olduğu yerde
  durumun yalnız adı yeter: `eşle`de `Sayı(x) =>`, argüman, alan, `döndür`, tipi yazılmış değişken ve kapta `Sayı(1)`,
  `==` işlecinin sağında `d == Yok`. Tip belli değilse (`değişken k = Sayı(1)`) uzun yazılır; derleyici söyler, `entobi düzelt` yazar (öneri 046). Alan ve yöntem değerin tipinden gelir: `t.günEkle(3)`. Erişim adı yolun son
  parçasıdır (`para`); aynı adda yerel değişken tanımlamayın.
- **Görünürlük:** varsayılan gizli. `açık` dışa açar: `fonksiyon`, `yapı`, `çeşit`, `arayüz`, `sabit`; yapının
  içinde alan ve yöntem tek tek (`açık ad: metin`). Gizli alanı olan yapı başka dosyada kurucuyla oluşturulamaz;
  modül bir `açık` fonksiyonla verir. Açık çeşidin durumları onunla açıktır. Açık bir tanımın imzasında gizli tip
  kullanılamaz; açık fonksiyonun varsayılan değeri gizli ada başvuramaz.
- **Kütüphane ve program:** en dış düzeyde `açık` bir tanımı olan dosya kütüphanedir. Kütüphanede kendiliğinden
  çalışan kod yoktur: en dış düzeyde yalnız tanımlar ve tek bir sayı, metin ya da mantık değerli `sabit`
  bulunur (değişken, `yaz(...)`, dizi sabiti olmaz; gerekirse bir fonksiyon döndürür). Kurulum isteyen
  kütüphane, kurulmuş değeri döndüren bir fonksiyon sunar. `açık` tanımı olmayan dosya programdır,
  `kullan` edilemez.
- **Yol:** proje kökünden yazılır (ana dosyanın klasörü; üst klasörlerden birinde `entobi.paket` varsa orası),
  harfi harfine diskteki adla. İki modül birbirini kullanamaz; ortak parçayı üçüncü bir modüle taşıyın.
- **Giriş modülü** (`Sonuç`, `Hata`, `HataTürü`, `DosyaHatası`, `SayıHatası`, yerleşik fonksiyonlar) her dosyada
  modül adı olmadan yazılır; aynı adı kendi dosyanızda tanımlarsanız sizinki geçerlidir.
- **Testler:** `entobi sına dosya.ent` yalnız o dosyanın `sına…` fonksiyonlarını koşar; kütüphanenin testleri
  kendi dosyasında yazılırsa gizli adlara da erişir.
- **Eski yazım:** `entobi düzelt dosya.ent`, eski yazımı (`kullan "json"`, modül adı olmadan kullanılan adlar)
  yeni yazıma çevirir.

---

## 14. Yerleşik fonksiyonlar

### Genel
| Fonksiyon | Açıklama |
|---|---|
| `yaz(a, b, ...)` | değerleri boşlukla ayırıp satır olarak yazar |
| `yazBitişik(m)` | satır sonu eklemeden yazar |
| `oku() -> metin?` | standart girdiden bir satır (girdi bitince `yok`; UTF-8 olmayan satırda panik) |
| `rastgele(alt, üst) -> tam` | iki sınır dahil rastgele tam sayı |
| `rastgeleOndalık() -> ondalık` | [0, 1) aralığında |
| `şimdi() -> ondalık` | Unix zamanı (saniye) |
| `geçenSüre() -> ondalık` | program başından beri geçen saniye (ölçüm için) |
| `karekök`, `üs`, `sin`, `cos`, `tan`, `log` | matematik (`log` doğal logaritma, açılar radyan); sonuç gerçek değere en yakın ondalıktır, her makinede aynıdır |
| `enBüyük(a, b)`, `enKüçük(a, b)` | tam ya da ondalık; `SayıDeğil` yok sayılır, `-0.0 < 0.0` |
| `PI`, `E` | sabitler |
| `doğrula(koşul, mesaj)` | koşul yanlışsa panik |
| `panik(mesaj)` | programcı hatası: programı durdurur, hiçbir `yakala` tutmaz (çıkış kodu 101) |
| `çık(kod)` | programı bitirir |
| `dosyaOku(yol)`, `dosyaYaz(yol, m)`, `dosyaEkle(yol, m)`, `dosyaVarMı(yol)` | dosya işlemleri; okuma/yazma `fırlatır DosyaHatası` (§12) |
| `dosyaBaytOku(yol) -> dizi<bayt>`, `dosyaBaytYaz(yol, b)` | ikili dosya; `fırlatır DosyaHatası` |
| `dosyaEşle(yol, konum, boy) -> doğal64` | dosyayı belleğe eşler, adresini verir; `fırlatır DosyaHatası`; yalnız `entobi derle` ile (§6, ham bellek) |
| `dosyaYazGüvenli(yol, m)` | yarım dosya bırakmadan yazar: geçici dosyaya yazıp diske kesinleştirir, sonra tek adımda eskisinin yerine koyar. Kesinti olursa dosya ya eski ya yeni haliyle kalır; kayıt dosyaları için bunu kullanın |
| `argümanlar() -> dizi<metin>` | komut satırı argümanları |
| `harfKodundan(kod) -> metin` | Unicode koddan harf (`harfKodundan(231)` → `ç`); geçersiz kodda (eksi, vekil, 1114111 üstü) panik |
| `uyu(ms)` | bekler |
| `kapıOku8(kapı) -> doğal8`, `kapıOku16`, `kapıOku32`; `kapıYaz8(kapı, değer)`, `kapıYaz16`, `kapıYaz32` | giriş/çıkış kapısı; `kapı` `doğal16`dır, `güvensiz` ister, yalnız `entobi derle --çekirdek` ile (§16) |
| `urlKodla(m)`, `urlÇöz(m)` | adres kodlaması: harf, rakam ve `-._~` dışı her bayt `%XX` olur; çözerken `+` boşluktur |
| `ağDinle`, `ağPort`, `ağBekle`, `ağMetin`, `ağGövde`, `ağYanıtla`, `ağBoy` | web sunucusunun alt katmanı; yalnız `web` modülünün içinde görünür |
| `dosyaBilgisi`, `klasörOku`, `klasörAç`, `yolSil`, `ağaçSil`, `yolTaşı`, `dosyaAç`, `dosyaParçaOku`, `dosyaParçaYaz`, `dosyaİşi`, `dosyaKapat` | klasör ve açık dosya işlemlerinin alt katmanı; yalnız `dosya` modülünün içinde görünür (§15) |

Yerleşik adlar gölgelenebilir: kendi `sayaç` değişkeninizi tanımlayabilirsiniz.

### Her tipte
| Yöntem | Açıklama |
|---|---|
| `metin()` | değeri metne çevirir |

### `tam`
Hepsi her tam sayı tipinde vardır (genişlik alıcının tipidir); yalnız `mutlak`, `üs`, `yerelBiçim` `doğal64`te yoktur.

| Yöntem | Açıklama |
|---|---|
| `ondalık()` | en yakın ondalığa çevirir |
| `mutlak()`, `üs(n)` | mutlak değer; `n`. kuvvet (`2.üs(10)` → `1024`) |
| `yerelBiçim() -> metin` | Türkçe binlik ayraçlı: `1234567` → `1.234.567` |
| `tam()`, `bayt()`, `tam8()`, `tam16()`, `tam32()`, `doğal16()`, `doğal32()`, `doğal64()` | o tipe çevirir; sığmazsa panik |
| `sarmalıTam()`, `sarmalıBayt()`, `sarmalıTam8()`, `sarmalıTam16()`, `sarmalıTam32()`, `sarmalıDoğal16()`, `sarmalıDoğal32()`, `sarmalıDoğal64()` | o tipe çevirir; sığmayan üst bitleri atar |
| `sarmalıTopla(y)`, `sarmalıÇıkar(y)`, `sarmalıÇarp(y)`, `sarmalıKaydır(n)` | taşan bitleri atar |
| `doyumluTopla(y)`, `doyumluÇıkar(y)` | taşınca tipin sınırında kalır |
| `bitDöndürSola(n)`, `bitDöndürSağa(n)`, `baytlarıÇevir()` | bitleri döndürür; bayt sırasını ters çevirir |
| `birSayısı()`, `baştakiSıfır()`, `sondakiSıfır()` | bit sayar |
| `onaltılı(n)`, `ikili(n)` | metin; `n`: en az basamak (yazılmayabilir). `255.onaltılı()` → `"ff"`. Tersi: `"ff".tam(16)` |

### `ondalık`
| Yöntem | Açıklama |
|---|---|
| `tam() -> tam` | kesri atar: `2.9` → `2` |
| `yuvarla() -> tam`, `taban() -> tam`, `tavan() -> tam` | en yakın tam sayı (yarım sıfırdan uzağa: `2.5` → `3`); altındaki; üstündeki |
| `mutlak()` | mutlak değer |
| `biçimle(basamak) -> metin` | noktadan sonra `basamak` rakamla yazar: `1234.5.biçimle(2)` → `1234.50` |
| `yerelBiçim(basamak) -> metin` | Türkçe yazımla: `1234.5.yerelBiçim(2)` → `1.234,50` |
| `yakınMı(y, pay: 1e-9) -> mantık` | fark, büyük olanın `pay` katını geçmiyor mu; `a + b == 0.3` yerine (U023) |
| `bitleri() -> doğal64` | IEEE 754 yazımı; dosyaya ya da ağa ikili yazmak için. Geri: `b.bitlerdenOndalık()` (`doğal64`te) |
| `ondalık()` | kendisi (genel fonksiyonda her sayı tipi için yazılabilsin diye) |

### `metin`
| Yöntem | Açıklama |
|---|---|
| `uzunluk()` | harf sayısı; bayt değil, Unicode kod noktası sayılır: birleşik emoji (`"👍🏽"`) 2 (öneri 038). Ayrık yazılmış harf (`c` + çengel) için `türkçe.harfleriBirleştir` |
| `büyükHarf()`, `küçükHarf()` | Türkçe kurallı |
| `kırp()` | baştaki/sondaki boşlukları atar |
| `içerir(m)`, `ileBaşlar(m)`, `ileBiter(m)` | arama |
| `bul(m) -> tam?` | ilk konum (harf sırası); yoksa `yok` |
| `böl(ayraç) -> dizi<metin>` | parçalara ayırır |
| `değiştir(eski, yeni)` | tüm geçişleri değiştirir |
| `harfler()`, `satırlar()` | dizi olarak |
| `baytlar() -> dizi<bayt>` | UTF-8 baytları; geri: `b.metneÇevir()` |
| `tam()`, `ondalık()` | sayıya çevirir (`"3,5".ondalık()`, `"1e3"`, `"1_000"` de olur; `"nan"`, `"inf"` sayı değildir); sınır dışı `Taşma`; `fırlatır SayıHatası` (§12) |
| `para() -> para` | `"12,50".para()` → `12.50 TL`; `fırlatır SayıHatası` |
| `tam(taban)` | 2 ile 16 arasında bir tabanda yazılmış sayı: `"01000001".tam(2)` → `65`, `"ff".tam(16)` → `255`; harfler büyük de olur, `0x` gibi önek yazılmaz. Tersi: `ikili()`, `onaltılı()` |
| `tekrarla(n)`, `ters()`, `parça(baş, son)` | |
| `boşMu()`, `karşılaştır(m) -> tam`, `harfKodu() -> tam` | |
| `m[i]` | i. harf (negatif sondan) |

### `dizi<T>`
`dizi<T, N>`de yalnız `uzunluk`, `içerir`, `bul`, `kopya`, `metin` ve `dizi() -> dizi<T>` (öğelerin olağan diziye kopyası) vardır.

| Yöntem | Açıklama |
|---|---|
| `uzunluk()`, `boşMu()` | öğe sayısı; boş mu |
| `ilk() -> T`, `sonuncu() -> T` | boş dizide panik |
| `al(i) -> T?` | `i`. öğe; sınır dışında `yok` |
| `ekle(x)`, `araya(i, x)`, `ekleHepsi(d)` | sona ekler; araya koyar (eksi `i` sondan sayar); bir dizinin öğelerini sona ekler |
| `çıkar() -> T`, `sil(i) -> T`, `temizle()` | son öğeyi, `i`. öğeyi alıp siler; hepsini siler |
| `içerir(x) -> mantık`, `bul(x) -> tam?` | arama |
| `sırala()`, `sırala((a, b) => a > b)` | yerinde sıralar (tam, ondalık, metin; `SayıDeğil` en sonda); ikincisi verilen ölçütle |
| `ters()` | yerinde ters çevirir |
| `birleştir(ayraç) -> metin` | öğeleri araya `ayraç` koyarak metin yapar |
| `dönüştür(f)`, `süz(f)` | her öğeye `f` uygulanmış dizi; `f`nin doğru dediği öğeler |
| `varMı(f) -> mantık`, `hepsiMi(f) -> mantık` | biri bile uyuyor mu; hepsi uyuyor mu. Sonuç belli olunca dururlar |
| `indirge(başlangıç, f)` | biriktirir. Kap biriktirirken ilk parametre `değiştir`dir, dönüş tipi ve `döndür` yazılmaz: `fonksiyon(değiştir t: dizi<tam>, x: tam)` … `t.ekle(x)` … `son` |
| `herBiri(f)` | her öğe için çağırır |
| `dilim(baş, son)`, `kopya()` | parçasının kopyası; hepsinin kopyası |
| `toplam()`, `ortalama()`, `enBüyük()`, `enKüçük()` | sayı dizilerinde. `ondalık`ta `toplam` gerçek toplama en yakın sayıdır (on tane `0.1` → `1.0`); `ortalama` hep `ondalık`tır (`[1, 2]` → `1.5`); son üçü boş dizide panik |
| `metneÇevir() -> metin` | `dizi<bayt>`ta; geçersiz UTF-8: `fırlatır MetinHatası`, `GeçersizBayt(sıra)` |

İki dizi `+` ile birleşir. Uzun biçimde yazılan fonksiyonun öğe parametresi öğenin tipiyle birebir aynı yazılır (`dizi<tam>` için `x: tam`; `ondalık` ya da `tam?` olmaz).

### `harita<A, D>`
| Yöntem | Açıklama |
|---|---|
| `uzunluk()`, `boşMu()` | anahtar sayısı; boş mu |
| `al(a) -> D?`, `içerir(a) -> mantık` | değeri (yoksa `yok`); anahtar var mı |
| `sil(a) -> mantık`, `temizle()` | anahtarı siler, var mıydı döner; hepsini siler |
| `anahtarlar()`, `değerler()` | dizi olarak, eklenme sırasıyla |
| `kopya()` | hepsinin kopyası |

### `Küme<T>`
Her öğesi bir kez bulunan topluluk (öneri 043). `küme([1, 2, 2])` öğeleriyle, `küme<metin>()` boş kurar. Harita gibi değerdir ve ekleme sırasını korur;
`==` sıraya bakmaz. Öğe tipi harita anahtarı olabilen tiptir (`Anahtar`).
```entobi
değişken görülen = küme<metin>()
her ad ["Ali", "Ece", "Ali"] içinde
    eğer değil görülen.ekle(ad) ise              // yeni girdiyse doğru, zaten varsa yanlış
        yaz("yinelenen: {ad}")                   // yinelenen: Ali
    son
son
yaz(görülen, görülen.içerir("Ece"))              // küme(["Ali", "Ece"]) doğru
yaz(küme([1, 2, 3]).fark(küme([2])))             // küme([1, 3])
```
| Yöntem | Açıklama |
|---|---|
| `ekle(x) -> mantık`, `ekleHepsi(d)` | ekler, yeni mi girdi döner; dizinin öğelerini ekler |
| `sil(x) -> mantık`, `temizle()` | siler, var mıydı döner; hepsini siler |
| `içerir(x) -> mantık`, `uzunluk()`, `boşMu()` | içinde mi; öğe sayısı; boş mu |
| `birleşim(b)`, `kesişim(b)`, `fark(b)` | ikisinden birinde, ikisinde de, yalnız bunda olanlar (yeni küme) |
| `altKümeMi(b) -> mantık` | her öğesi `b`de de var mı |
| `öğeler() -> dizi<T>`, `kopya()` | dizi olarak, ekleme sırasıyla; kopyası |

`her x k içinde` ve `her sıra, x k içinde` ile gezilir. `Kaydedilebilir` değildir: kaydedilen tipte `dizi<T>` tutulur (`k.öğeler()`).

---

## 15. Standart kütüphane modülleri

Entobi ile yazılmış, derleyiciye gömülü modüller `kullan standart/ad` ile alınır; adları modül adıyla yazılır
(`json.çözümle`, `zaman.Tarih`, `web.htmlYanıt`). Aynı adlı yerel dosya standart modülü gizlemez: o dosya
`kullan "ad"` ile ayrıca alınır.

### `json`
Kendi tipiniz tek satırla JSON'a gider ve geri gelir (öneri 022): tipe `uygula Kaydedilebilir` yazılır.
```entobi
kullan standart/json

yapı Öğrenci uygula Kaydedilebilir
    ad: metin
    not: tam
    veli: metin? = yok
son

sabit m = json.yaz([Öğrenci("Ayşe", 90)])
yaz(m)                                            // [{"ad":"Ayşe","not":90,"veli":null}]
sabit ö = dene json.oku<dizi<Öğrenci>>(m)
yaz(ö[0].ad)                                      // Ayşe

json.oku<Öğrenci>("\{\"ad\": \"Can\", \"not\": \"iyi\"\}") yakala h => yaz(h.mesaj())
// not: tam sayı bekleniyordu, metin bulundu
```
- `json.yaz(x, girinti: 2)` girintili yazar. Çevirme kodunu derleyici yazar; içteki tipler de `Kaydedilebilir` olmalıdır (T129).
- `json.oku<T>(m)` `fırlatır KayıtHatası` (giriş tipi: `yol`, `açıklama`); mesaj yeri söyler: `öğrenciler[3].not: …`. Metin JSON değilse yer harfle verilir.
- Eksik alan varsayılanını alır, `T?` ise `yok` olur, değilse hatadır. Fazla alan atlanır; alan sırası önemsizdir, adı birebir aynı olmalıdır. İki kez verilen alan ve sessiz tip çevirme (`"90"` → 90, `2.0` → 2) hatadır.
- Verideki ad başkaysa `olarak "…"`: `ad: metin olarak "first_name" = ""` (varsayılandan önce). Yalnız dış ad okunur ve yazılır; hata yolu da onu söyler. Durumda ve durum alanında da: `Kırmızı olarak "red"`, `Daire(yarıçap: ondalık olarak "radius") olarak "circle"`.
  Alanın programdaki adını değiştirirken eski kayıtları okumayı sürdürmek de böyledir: `isim: metin olarak "ad"`. `Kaydedilebilir` olmayan tipte ve yinelenen adda hata verir (S033).
- Çeşit: alansız durum adıyla (`"Kırmızı"`), alanlı durum `{"Daire": {"yarıçap": 2.0}}`. Harita anahtarı metin olarak yazılır: `{"3": …}`. NaN ve sonsuz `null` yazılır.

Biçimi önceden belli olmayan JSON `json.Değer` ile gezilir:
```entobi
kullan standart/json

değişken j = dene json.çözümle("\{\"ad\": \"Ayşe\", \"puanlar\": [90, 85]\}")
yaz(j.al("ad").metinDeğeri() ?? "?")            // Ayşe
yaz(j.al("puanlar").öğe(0).tamDeğeri() ?? 0)     // 90

değişken ürün: json.Değer = Nesne(["kod": Metin("K-01"), "fiyat": Sayı(12.5)])
yaz(json.metni(ürün))     // {"kod":"K-01","fiyat":12.5}
yaz(json.güzel(ürün))     // iki boşluk girintili
```
`json.Değer` bir çeşittir: `Yok`, `Mantık`, `Sayı`, `Metin`, `Dizi`, `Nesne`; `eşle` ile de çözülebilir.
Yöntemler: `al(anahtar)`, `öğe(i)` (bulunamazsa `json.Değer.Yok`), `metinDeğeri()`, `sayıDeğeri()`, `tamDeğeri()`,
`mantıkDeğeri()`, `diziDeğeri()`, `nesneDeğeri()` (tip uymazsa `yok`), `yokMu()`, `uzunluk()`.
`json.çözümle` `fırlatır json.ÇözümlemeHatası` (`konum`: harf sırası, `açıklama`); mesajı `JSON hatası (7. harf): ...`. Ayrıştırma RFC 8259'a
uyar (`01`, `1.`, `+1`, metin içinde kaçışsız satır sonu ve eşi olmayan vekil kaçışı `\udc00` geçersizdir).
İç içe dizi ve nesne en çok 1000 düzey olabilir; daha derin girdi de konumlu `ÇözümlemeHatası` verir.
Sayılar ondalıktır; 1e16'dan küçük tam değerler `12` gibi, diğerleri `1e+20` gibi yazılır.

### `csv`
Hesap tablosu metni (RFC 4180). `satır.böl(",")` yerine bu kullanılır: tırnaklı alanın içinde ayraç ve satır sonu olabilir.
```entobi
kullan standart/csv

yaz(dene csv.çözümle("ad,not\n\"Kaya, Ada\",90\n"))              // [["ad", "not"], ["Kaya, Ada", "90"]]
her k dene csv.kayıtlar("ad;fiyat\nDefter;12,50\n", ayraç: ";") içinde
    yaz(k["ad"], k["fiyat"])                                     // Defter 12,50
son
yaz(csv.metni([["Defter, kareli", "3"]]).kırp())                 // "Defter, kareli",3
```
- `csv.çözümle(m, ayraç = ",") -> dizi<dizi<metin>>`: bütün satırlar; boş satır atlanır. `csv.kayıtlar(m, ayraç = ",") -> dizi<harita<metin, metin>>`: ilk satır başlıktır;
  alan sayısı tutmayan satır ve yinelenen başlık hatadır. İkisi de `fırlatır csv.CsvHatası` (`satır`: metindeki satır numarası, `açıklama`).
- `csv.metni(tablo, ayraç = ",") -> metin`: gereken alanları tırnaklar, satırları `\r\n` ile bitirir.
- Alanlar metindir; sayı için `.tam()`, `.ondalık()`. Türkçe hesap tabloları çoğu kez `;` ayracı ve `12,50` yazımı kullanır. Dosya: `dene csv.çözümle(dene dosyaOku("a.csv"))`.
- **Satırları kendi tipinize çevirme** (tip `Kaydedilebilir` olmalı, `json` ile aynı kural): `dene csv.oku<Ürün>(m, ayraç: ";")` → `dizi<Ürün>`, `csv.yaz(ürünler, ayraç: ";", kesirAyracı: ",")` → metin.
```entobi
kullan standart/csv

yapı Ürün uygula Kaydedilebilir
    ad: metin olarak "ürün"
    fiyat: ondalık
    raf: tam? = yok
son

sabit ürünler = dene csv.oku<Ürün>("fiyat;ürün;raf\n12,50;Defter;\n4;Kalem;7\n", ayraç: ";")
yaz(ürünler[0].fiyat, ürünler[0].raf)                            // 12.5 yok
csv.oku<Ürün>("ürün,fiyat\nSilgi,üç\n") yakala h => yaz(h.mesaj())
// CSV hatası (2. satır): fiyat: sayı bekleniyordu, 'üç' bulundu
```
  İlk satır alan adlarıdır; sütun sırası önemsizdir, fazlası atlanır, eksiği varsayılanı alır. Boş hücre yalnız `T?` alanda (`yok`) ve `metin`de geçerlidir. Alanlar tek hücreye sığmalıdır: sayı, `metin`, `mantık` (`doğru`/`yanlış`), alansız durum; başkası paniktir.
- **Kirli tablo:** `dene csv.ayıkla<Ürün>(m)` bozuk satırda durmaz. Sonucu `csv.Ayıklanan<Ürün>`: `satırlar` (`dizi<Ürün>`), `bozuklar` (`satır`, `açıklama`, `hücreler`: satır okunduğu gibi) ve `başlık`.
```entobi
kullan standart/csv
kullan standart/zaman

yapı Satış uygula Kaydedilebilir
    şehir: metin
    tutar: ondalık
    tarih: zaman.Tarih
son

sabit a = dene csv.ayıkla<Satış>("şehir,tutar,tarih\nVan,5,1.2.2026\nMuş,üç,2026-02-01\n")
yaz(csv.yaz(a.satırlar).kırp())                                   // şehir,tutar,tarih ve Van,5.0,2026-02-01
her b a.bozuklar içinde
    yaz(b.satır, b.açıklama)                                     // 3 tutar: sayı bekleniyordu, 'üç' bulundu
son
```
  Kapanmayan tırnak, yinelenen başlık ve varsayılanı olmayan eksik sütun satırın değil tablonun kusurudur; yine `CsvHatası`dır. Satırın yalnız ilk kusuru söylenir.
- Tarih sütunu `zaman.Tarih`: `1.2.2026` ve `2026-02-01` okunur; `yyyy-aa-gg` yazılır, sütunda bir tek saat bile varsa hepsine ` ss:dd:sn` eklenir.
- Hesap tablosu programı `=` ile başlayan alanı formül sayar; dışarıdan gelen metni yazarken göz önünde tutun.

### `özet`
Verinin parmak izi, imza ve baytların metin yazımı (öneri 018).
```entobi
kullan standart/özet

yaz(özet.onaltılı(özet.sha256("merhaba".baytlar())).parça(0, 16))      // 4c6bcdd55f3153e1
değişken s = özet.yeniSha256()                                         // parça parça: büyük dosya
s.ekle("mer".baytlar())
s.ekle("haba".baytlar())
yaz(s.sonuç() == özet.sha256("merhaba".baytlar()))                     // doğru
yaz(özet.taban64("merhaba".baytlar()))                                 // bWVyaGFiYQ==
yaz((dene özet.taban64Oku("bWVyaGFiYQ==")).uzunluk())                  // 7
yaz(özet.crc32("merhaba".baytlar()).onaltılı(8))
```
- `sha256(veri)`, `sha384(veri)`, `sha512(veri)`, `imza256(anahtar, veri)`, `imza512(anahtar, veri) -> dizi<bayt>`. İmza (HMAC), verinin anahtarı bilen birinden geldiğini gösterir; `==` ile değil
  `özet.aynıMı(a, b)` ile karşılaştırılır: onun süresi içeriği ele vermez.
- `yeniSha256()`, `yeniSha512()`: `ekle(veri)`, `sonuç()`. `sonuç` durumu değiştirmez. `s.kopya()` ortak başlangıçtan ayrı sürer.
- `crc32(veri, önceki = 0) -> doğal32` bozulmayı yakalar, kasıtlı değişikliği yakalamaz.
- `onaltılı(veri)`, `taban64(veri, adres = yanlış) -> metin`; `onaltılıOku(m)`, `taban64Oku(m, adres = yanlış) -> dizi<bayt>`, `fırlatır özet.YazımHatası` (`sıra`: 0'dan başlar, `açıklama`). `adres: doğru`: web
  adresinde geçebilen, dolgusuz yazım. `taban64Oku` yalnız `taban64`ün yazabileceği metni kabul eder; boşluk ve satır sonu hatadır.
- Girdiler `dilim<bayt>`tır; metin için `.baytlar()`. MD5 ve SHA-1 güvenli olmadıkları için yoktur. Parola özetle saklanmaz: özet hızlı olduğu için saniyede milyarlarcası denenebilir.

### `şifre`
Güvenli rastgele, parola saklama, veriyi kilitleme (öneri 018).
```entobi
kullan standart/şifre

değişken kayıt = şifre.parolaKaydı("gizli")                   // saklanacak metin: $argon2id$v=19$m=19456,t=2,p=1$…
yaz(dene şifre.parolaDoğruMu("gizli", kayıt), dene şifre.parolaDoğruMu("Gizli", kayıt))      // doğru yanlış

değişken anahtar = şifre.yeniAnahtar()
değişken kutu = şifre.kilitle(anahtar, "yalnız sana".baytlar())
yaz(dene (dene şifre.aç(anahtar, kutu)).metneÇevir())         // yalnız sana
kutu[30] = kutu[30] ^ 1
eşle şifre.aç(anahtar, kutu)
    Tamam(_) => yaz("açıldı")
    Hatalı(h) => yaz(h.mesaj())                               // kutu açılamadı: anahtar yanlış ya da veri değişmiş
son
```
- `parolaKaydı(parola: metin) -> metin`: Argon2id (19 MB, 2 tur); tuz kendiliğinden rastgeledir, aynı parolanın iki kaydı farklıdır. Yerelde 0,2, sanal makinede 2,5 saniye sürer: yavaşlık bilerektir.
  `parolaDoğruMu(parola, kayıt) -> mantık`: başka programların `$argon2id$` kayıtlarını da tanır; okunamayan kayıt hatadır.
- `kilitle(anahtar, veri, ek = []) -> dizi<bayt>`, `aç(anahtar, kutu, ek = []) -> dizi<bayt>`: XChaCha20-Poly1305. Kutu veriden 40 bayt uzundur; aynı veri her seferinde başka kutu olur.
  `ek`: gizlenmeyen ama kutuya bağlanan bilgi (kime ait, hangi sürüm); açarken aynısı verilmelidir. Yanlış anahtar ile değişmiş kutu aynı hatadır (`Açılamadı`).
- `yeniAnahtar()`: 32 rastgele bayt. `paroladanAnahtar(parola, tuz)`: parolayla kilitlemek için; tuz (`rastgeleBaytlar(16)`) kutuyla birlikte saklanır, gizli değildir.
- `rastgeleBaytlar(n)` işletim sisteminden gelir. `rastgele` ve `rastgeleOndalık` tahmin edilebilir: anahtar, oturum kimliği, tek kullanımlık kod için kullanılmaz.
- `fırlatır şifre.ŞifreHatası`: `Açılamadı`, `BozukKayıt(açıklama)`. Uzunluğu yanlış anahtar paniktir. Anahtarını kaybettiğiniz kutu açılamaz. Modül bağımsız bir güvenlik incelemesinden geçmedi.

### `sıkıştırma`
`.gz` ve `.zip` dosyaları; web yanıtlarındaki ve png'deki sarmalar.
```entobi
kullan standart/sıkıştırma

değişken metni = "Bir varmış bir yokmuş. ".tekrarla(100).baytlar()
değişken küçük = sıkıştırma.gzip(metni)
yaz(metni.uzunluk(), küçük.uzunluk(), (dene sıkıştırma.gzipAç(küçük)) == metni)     // 2600 66 doğru

değişken paket = sıkıştırma.zip(["notlar/bugün.txt": "merhaba".baytlar(), "a.csv": "x,y".baytlar()])
her ad, veri dene sıkıştırma.zipAç(paket) içinde
    yaz(ad, dene veri.metneÇevir())                          // notlar/bugün.txt merhaba · a.csv x,y
son
```
- `gzip(veri)` / `gzipAç(veri, enÇok)`, `zlib(veri)` / `zlibAç(…)`, `ham(veri)` / `hamAç(…)` (sarmasız DEFLATE): `dizi<bayt>` verir. Art arda eklenmiş gzip parçaları birlikte açılır.
- `zip(dosyalar)`: `harita<metin, dizi<bayt>>`, ad → içerik; klasör adın içindedir. `zipAç` aynı haritayı verir, klasör girdilerini atlar. Güvenli olmayan ad (`..`, mutlak yol, ters bölü) `zip`te
  panik, `zipAç`ta hatadır: açtığı adı dosya yolu yapan program klasörünün dışına yazamaz.
- `enÇok`: açılan verinin üst sınırı, varsayılan `sıkıştırma.BİR_GB`; küçük bir dosya belleği dolduracak kadar büyüyebilir. Dışarıdan gelen dosyada beklediğiniz boyu verin.
- `fırlatır sıkıştırma.SıkıştırmaHatası`: `BozukVeri(açıklama)`, `ÇokBüyük(enÇok)`, `Desteklenmiyor(açıklama)` (parolalı zip, 4 GB'ı aşan zip, başka yöntem). Boy ve denetim toplamı tutmayan veri
  verilmez.
- Aynı veri her zaman aynı baytları verir (saat yazılmaz). Veri bir bütün olarak bellekte durur; parça parça sıkıştırma yoktur.

### `istek` ve `bağlantı`
```entobi
kullan standart/istek

fonksiyon sayfa(adres: metin) -> metin fırlatır Hata
    sabit y = dene istek.al(adres)
    döndür eğer y.başarılıMı() ise dene y.metni() yoksa "durum {y.durum}" son
son
yaz(sayfa("http://localhost:1/") yakala h => h.mesaj())     // localhost:1: bağlanılamadı, bu kapıda dinleyen yok
```
- `istek.al(adres, başlıklar = [:])`, `istek.gönder(adres, gövde: dizi<bayt>, türü, başlıklar = [:])`, `istek.yap(istek.İstek(adres, yöntem: "GET", başlıklar: [:], gövde: [], süre: 60_000, enÇok: istek.YÜZ_MB, yönlendirme: 5))`
  → `istek.Yanıt`: `durum`, `başlıklar` (küçük harfli adlar), `gövde: dizi<bayt>`, `adres`; `metni()`, `başarılıMı()`, `başlık(ad)`.
- Durum kodu hata değildir (404 bir yanıttır). `fırlatır istek.İstekHatası`: `AdresYanlış(adres, açıklama)`, `Ulaşılamadı(hata)`, `SüreDoldu(adres)`, `YanıtBozuk(adres, açıklama)`, `ÇokBüyük(adres, sınır)`, `ÇokYönlendirme(adres)`.
- `süre` (ms) isteğin tamamınındır. `enÇok` gövdenin (sıkıştırılmışsa açılmış) boy sınırıdır; gzip kendiliğinden açılır. Boyu iki türlü okunabilen yanıt reddedilir.
- Yönlendirmede başka siteye `authorization`, `cookie`, `proxy-authorization` gitmez. Başlıkta satır sonu ve `content-length`, `transfer-encoding`, `connection` vermek paniktir.
- `https://`: TLS 1.3, yalnız. Sertifika işletim sisteminin kök listesine karşı, adı ve tarihiyle denetlenir; denetimi kapatan ayar yoktur. Geçmezse `Ulaşılamadı`, nedeni iletidedir. `https`ten `http`ye yönlendirme izlenmez. İptal edilmiş sertifika anlaşılmaz; modül bağımsız bir güvenlik incelemesinden geçmedi.
- Her istek ayrı bağlantıdır; çerez saklanmaz, vekil sunucu kullanılmaz.
- `standart/bağlantı`, alt kat: `bağlan(ad, kapı, süre = 10_000)` → `kopyasız` `Bağlantı`: `oku(değiştir tampon) -> tam` (0: karşı taraf bitirdi), `yaz(veri)`, `yazmayıBitir()`, `süreVer(ms)`, `adres()`; `adresler(ad) -> dizi<metin>`. `güvenliBağlan(ad, kapı, süre = 10_000)` aynı `Bağlantı`yı şifreli verir (TLS 1.3).
  `fırlatır BağlantıHatası`: `AdBulunamadı`, `Bağlanılamadı`, `SüreDoldu`, `Koptu`, `GüvenliDeğil(adres, açıklama)`. Adlar `hosts` dosyasından, sonra işletim sisteminin ad sunucularından çözülür (Linux'ta `/etc/resolv.conf`; oradaki `search` satırı kullanılmaz).

### `program`
Başka bir programı çalıştırır, bitmesini bekler, yazdıklarını verir:
```entobi
kullan standart/program

sabit ç = dene program.çalıştır("sort", girdi: "kiraz\narmut\nelma\n".baytlar())
yaz((dene ç.metni()).kırp().böl("\n").uzunluk())              // 3

eşle program.çalıştır("ls -l")
    Tamam(_ç) => yaz("çalıştı")
    Hatalı(h) => yaz(h.mesaj())                              // 'ls -l' adında bir program yok; argümanlar ayrı yazılır: çalıştır("ls", ["-l"])
son
```
- `program.çalıştır(ad, argümanlar: dizi<metin> = [], girdi: dizi<bayt> = [], klasör = "", ortam: harita<metin, metin> = [:], süre: tam? = yok, enÇok = program.YÜZ_MB, ekran = yanlış) -> program.Çıktı`.
  `Çıktı`: `çıkan`, `hata` (`dizi<bayt>`: programın çıktısı ve hata çıktısı), `metni()`, `hataMetni()`.
- Argümanlar yazıldığı gibi gider; araya kabuk girmez, `;`, `$`, `*`, tırnak özel değildir. Kabuk istenirse açıkça: `çalıştır("sh", ["-c", komut])`; `komut`a dışarıdan gelen metin konmaz.
- 0'dan başka kod **hatadır**. `fırlatır program.ProgramHatası`: `Bulunamadı(ad)`, `Başlatılamadı(ad, açıklama)`, `Başarısız(ad, kod, çıktı)`, `SüreDoldu(ad, süre, çıktı)`, `ÇokÇıktı(ad, sınır)`.
  Eksi kod, Linux'ta programı durduran sinyaldir. Kodla yanıt veren programda (`grep`: 1, bulunamadı) `Başarısız` kolunda koda bakılır.
- `girdi` verilmezse boştur: program klavyeyi beklemez. `süre` (ms) dolunca program, başlattıklarıyla birlikte durdurulur. Bitince, geride bıraktığı alt programlar beklenmez.
- `ekran: doğru`: çıktı toplanmaz, program bu programın ekranını ve klavyesini kullanır (düzenleyici, ilerleme çubuğu). O zaman `süre`, Linux'ta yalnız programın kendisini durdurur, başlattıklarını değil.
- Yalın ad `PATH`in tam yollu klasörlerinde aranır, çalışılan klasörde **aranmaz**; oradaki program `./ad` yazılarak çalıştırılır. `klasör` programın çalışacağı yerdir, `ad`ın arandığı yer değildir.
- Windows'ta `.exe` ve `.com` yazılmayabilir. `.bat` ve `.cmd` çalıştırılmaz (`Başlatılamadı`): argümanları kabuk komutu sayılır, güvenle yazılamaz. `dir`, `copy` gibi komutlar ayrı program değil, `cmd`nindir;
  ileti nasıl yazılacağını söyler.
- `program.ortam(ad) -> metin?`: ortam değişkeni.

### `desen`
Metinde kalıpla arama. Desen Türkçe sözcüklerle yazılır, düz metin tek tırnaktadır, boşluk yalnız ayırır:
```entobi
kullan standart/desen

değişken tarih = dene desen.yeni("gün: (rakam 1..=2) '.' ay: (rakam 1..=2) '.' yıl: (rakam 4)")
değişken e = tarih.bul("bugün 25.12.2026")
eğer e != yok ise
    yaz(e.metin, e.baş, e.al("yıl") ?? "?")                  // 25.12.2026 6 2026
son
yaz(tarih.uyuyorMu("25.12.2026 Cuma"))                       // yanlış: metnin bütünü uymalı
yaz((dene desen.yeni("boşluk+")).değiştir("a   b", " "))     // a b
yaz((dene desen.yeni("[',;'] boşluk*")).böl("elma, armut;kiraz"))    // ["elma", "armut", "kiraz"]
değişken posta = dene desen.yeni("[harf rakam '._-']+ '@' [harf rakam '-']+ ('.' harf+)+")
her x posta.hepsi("ada@ornek.com, can@site.org") içinde
    yaz(x.metin)
son
```
| Yazım | Anlamı |
|---|---|
| `'metin'` | düz metin; tırnağın kendisi `''` |
| `harf`, `büyükHarf`, `küçükHarf`, `rakam` (`0`–`9`), `boşluk`, `herhangi` | tek harf; Türk alfabesi ve bütün Unicode harfleri |
| `['abc' 'a'..'z' rakam]`, `değil boşluk`, `değil ['"' rakam]` | içindekilerden biri; anılanlar dışında bir harf |
| `x?` `x*` `x+` `x 3` `x 2..=4` `x 2..` | 0–1, 0 ve çok, 1 ve çok, tam 3, 2'den 4'e, en az 2 kez; sona `kısa` eklenirse olabildiğince az alır |
| `a veya b`, `( … )`, `ad: ( … )` | soldaki yeğlenir; öbek; adıyla alınan öbek |
| `baş` `bitiş` `satırBaşı` `satırBitişi` `sözcükSınırı` | yer; harf almaz. Sözcük: harf, rakam ve `_` öbeği |

| Fonksiyon | Açıklama |
|---|---|
| `desen.yeni(kalıp, harfAyrımı = doğru) -> desen.Desen` | `fırlatır desen.DesenHatası` (`konum`: harf sırası, `açıklama`); `harfAyrımı: yanlış`: `I`/`ı`, `İ`/`i` eşit |
| `d.uyuyorMu(m) -> mantık`, `d.bütünü(m) -> desen.Eşleşme?` | metnin bütünü uyuyor mu; uyuyorsa öbekleriyle |
| `d.bul(m) -> desen.Eşleşme?`, `d.hepsi(m) -> dizi<desen.Eşleşme>` | uyan ilk yer; soldan sağa, çakışmadan hepsi |
| `d.değiştir(m, yeni)`, `d.dönüştür(m, f)` | uyan her yere `yeni` (olduğu gibi) ya da `f(eşleşme)` konur |
| `d.böl(m) -> dizi<metin>` | uyan yerlerin arasında kalanlar |

`desen.Eşleşme`: `metin`, `baş`, `bitiş` (hariç; harf sırası), `al("ad") -> metin?` (öbek kullanılmadıysa `yok`; desende olmayan ad panik).
En soldaki eşleşme alınır. Deseni bir kez kurup çok kez kullanın. Bir arama, desen ne olursa olsun en çok desen boyu × metin boyu kadar sürer;
bu yüzden geriye başvuru ve ileri/geri bakış yoktur. `'a'..'z'` Türkçe harfleri içermez: harf için `harf` yazılır.

### `dosya`
```entobi
kullan standart/dosya

dene dosya.klasörOluştur("rapor/2026")               // eksik üst klasörler de; zaten varsa iş yapmaz
dene dosyaYaz("rapor/2026/ocak.txt", "12 satış\n")   // bütün dosya: modülsüz yerleşikler (§14)
her g dene dosya.listele("rapor/2026") içinde        // ada göre sıralı
    yaz(g.ad, g.tür)                                 // ocak.txt Dosya
son
yaz(dene dosya.gez("rapor"))                         // ["2026/ocak.txt"]: alt klasörlerdeki her şey
değişken b = dene dosya.bilgi("rapor/2026/ocak.txt")
yaz(b.boy, b.tür == dosya.Tür.Dosya)                 // 11 doğru
dene dosya.taşı("rapor/2026/ocak.txt", "rapor/ocak.txt")
dene dosya.ağacıSil("rapor")                         // klasör ve içindeki her şey
```
Hepsi `fırlatır DosyaHatası` (§12):
| Fonksiyon | Açıklama |
|---|---|
| `dosya.bilgi(yol) -> dosya.Bilgi` | `tür`, `boy` (bayt), `değişme` (`şimdi()` ölçüsünde); bağlantıda gösterdiği |
| `dosya.listele(klasör) -> dizi<dosya.Girdi>` | doğrudan içindekiler: `ad`, `tür`; adların bayt sırasıyla |
| `dosya.gez(klasör) -> dizi<metin>` | alt klasörlerdeki, klasör olmayan her şeyin klasöre göre yolu; bağlantıya girilmez |
| `dosya.klasörOluştur(yol)` | eksik üst klasörlerle |
| `dosya.taşı(eski, yeni, üzerineYaz = yanlış)` | taşır, adını değiştirir; hedef varsa `ZatenVar`; başka diske taşımaz |
| `dosya.sil(yol)` | dosya ya da bağlantının kendisi; klasörde hata |
| `dosya.kopyala(eski, yeni, üzerineYaz = yanlış)` | tek dosya, izinleriyle; yarım kopya görünmez. Var olanı ezmek için `üzerineYaz: doğru` |
| `dosya.boşKlasörüSil(yol)`, `dosya.ağacıSil(yol)` | yalnız boş klasör; içindekilerle birlikte. Bağlantıların gösterdiği yere dokunulmaz |

`dosya.Tür`: `Dosya`, `Klasör`, `Bağlantı`, `Diğer`. Adı UTF-8 olmayan girdi atlanmaz: `listele` ve `gez` `Diğer` hatası verir.
Yol işlevleri diske bakmaz: `dosya.birleştir("a", "b.txt")` → `a/b.txt`, `dosya.ad("a/b.txt")` → `b.txt`, `dosya.üst("a/b.txt")` → `a`,
`dosya.uzantı("a/b.txt")` → `.txt` (`".ayar"` → boş). Yolu her sistemde `/` ile yazın. Windows'ta `\` ve sürücü de tanınır: `dosya.ad("C:\a\b.txt")` → `b.txt`,
`dosya.üst("C:\a")` → `C:\`, `dosya.birleştir("a", "C:\b")` → `C:\b`. Linux'ta `\` olağan bir harftir.

**Açık dosya** bütünü belleğe almadan, istenen yerden okur ve yazar:
```entobi
kullan standart/dosya

fonksiyon satırSay(yol: metin) -> tam fırlatır DosyaHatası
    değişken f = dene dosya.aç(yol)                  // blok bitince kendiliğinden kapanır
    değişken tampon: dizi<bayt> = [0; 65536]
    değişken n = 0
    değişken konum = 0
    döngü doğru iken
        değişken okunan = dene f.oku(konum, değiştir tampon)
        eğer okunan == 0 ise
            dur
        son
        her i 0..okunan içinde
            eğer tampon[i] == 10 ise
                n += 1
            son
        son
        konum += okunan
    son
    döndür n
son
dene dosyaYaz("a.txt", "bir\niki\n")
yaz(dene satırSay("a.txt"))                          // 2
```
- `dosya.aç(yol)` yalnız okur; `dosya.açYazılır(yol, yoksaOluştur = yanlış)` okur ve yazar, içeriği silmez.
- `f.boy()`, `f.oku(konum, değiştir tampon) -> tam` (okunan bayt; tampon dolmadıysa dosya bitti), `f.yaz(konum, veri)`, `f.boyDeğiştir(n)`,
  `f.kesinleştir()` (dönünce veri diskte; bir kez hata verirse o açık dosyada her işlem hata verir), `f.kilitle() -> mantık` (dosyayı bu açılışa ayırır; başka bir açılış kilitlediyse
  beklemez, `yanlış`; dosya kapanınca kalkar; yalnız yine `kilitle` çağıranı durdurur). Hepsi `fırlatır DosyaHatası`. Parça: `f.yaz(0, v[a..b])`.
- `dosya.Dosya` `kopyasız`dır (§8): fonksiyona `d: dosya.Dosya` parametresiyle verilir, `döndür f` ile döner, `kopyasız yapı`nın alanında `taşı f` ile saklanır.
- `dosya.klasörüKesinleştir(yol)`: klasörde oluşturulan, taşınan ya da silinen adlar da diske geçer; dosyanın kendisi kesinleşse bile yeni adı elektrik kesilince kaybolabilir.
- Yalnız okunur dosyaya yazmak ve eksi konum paniktir.

### `veritabanı`

Kalıcı tablolar, tek dosyada. Program her an kesilebilir: bir `kaydet` ya bütünüyle dosyadadır ya da hiç yoktur; `kaydet` döndüyse elektrik kesilse de kalır (öneri 021).

```entobi
kullan standart/veritabanı

sabit notlar = veritabanı.tablo<metin, tam>("notlar")   // anahtar ve değer tipi

değişken vt = dene veritabanı.aç("okul.vt")             // yoksa oluşturur
dene notlar.yaz(değiştir vt, "Ayşe", 90)                // tek kayıt; dönünce diskte
yaz(dene notlar.al(vt, "Ayşe"), dene notlar.al(vt, "Ali"))      // 90 yok

değişken d = veritabanı.değişiklik()                    // birden çok değişiklik: olağan bir değer
notlar.koy(değiştir d, "Çağla", 75)
notlar.koy(değiştir d, "Can", 60)
notlar.sil(değiştir d, "Ayşe")
dene vt.kaydet(d)                                       // hepsi birden ya da hiçbiri

her k dene notlar.aralık(vt) içinde                     // anahtar sırasıyla (Türk alfabesi)
    yaz(k.anahtar, k.değer)
son
```

- Tablo bir tanımdır, dosyaya dokunmaz: `veritabanı.tablo<A, D>(ad)`. Anahtar tam sayılar, `metin` ya da `mantık`; değer `Kaydedilebilir` olan her tip: `veritabanı.tablo<tam, Öğrenci>("öğrenciler")`
  (`yapı Öğrenci uygula Kaydedilebilir`). Tablo ilk kayıtla oluşur; başka türden değerle açılırsa `BaşkaTip` hatası (`metin → tam`; yapılar birbirinden ayırt edilmez).
- **Tipiniz değişince** eski kayıtlar okunmayı sürdürür: alanlar adıyla saklanır. Eklenen alan varsayılanını alır (`T?` ise `yok`); çıkarılan alan atlanır; sıra önemsizdir. Varsayılansız yeni alan ya da tipi uymayan alan `Uymuyor`
  hatası verir: `'öğrenciler' tablosunda 7 anahtarlı kayıt tipe uymuyor: not: metin bekleniyordu, 80 bulundu`.
- `t.al(vt, anahtar) -> D?`, `t.sayısı(vt)`, `vt.tablolar()`, `t.aralık(vt, baş, bitiş, sonra, enÇok, tersten) -> dizi<Kayıt<A, D>>` (hepsi isteğe bağlı; `baş` dahil, `bitiş` hariç).
  Uzun listeyi parça parça okumak: `enÇok: 100, sonra: sonAnahtar`; sondan başa gezerken `enÇok: 100, tersten: doğru, bitiş: sonAnahtar`.
- `t.koy(değiştir d, anahtar, değer)` ekler ya da yeniler, `t.sil(değiştir d, anahtar)` siler (yoksa sorun değildir), `t.hepsiniSil(değiştir d)` tabloyu kaldırır. `d` içindekiler `kaydet`ten önce okunmaz; `kaydet` çağrılmazsa hiçbir şey olmaz.
- Çok kayıt tek `kaydet`te yazılır: her `kaydet` diskin yazmasını bekler (birkaç milisaniye), içindeki kayıt sayısı neredeyse fark etmez.
- `Veritabanı` `kopyasız`dır (§8), kapsamdan çıkınca kapanır. Açıkken dosya kilitlidir: ikinci açan `Kullanımda` hatası alır.
  En dış düzeyde açılan `vt` fonksiyonların içinden görünmez: parametreyle verilir (`değiştir vt: veritabanı.Veritabanı`). Web işleyicisi parametre alamadığından her istekte kendisi açar (`dene veritabanı.aç(yol)`).
- `fırlatır veritabanı.VeritabanıHatası`: `Dosya(hata)`, `Bozuk(yol, açıklama)`, `Kullanımda(yol)`, `Belirsiz(yol)`, `BaşkaTip(tablo, dosyadaki, istenen)`, `Uymuyor(tablo, anahtar, hata)`. Dosyada bozulan bayt yanlış yanıt değil `Bozuk` verir.
  `Belirsiz`: önceki `kaydet` yazarken disk hata verdi; yeniden açınca kayıt ya bütünüyle vardır ya yoktur.
- Anahtar en çok 1000 bayt, değer 1 GB (aşan paniktir). Silinenin yeri yeniden kullanılır, dosya kısalmaz. Dosya şifreli değildir.

### `ekran`

Yalnız `entobi derle --çekirdek` ile (§16): `yaz`ın yazdığı metin ekranı. 25 satır, 80 sütun.

| Ad | Açıklama |
|---|---|
| `ekran.temizle()` | ekranı o andaki renkle siler, imleci başa alır |
| `ekran.git(satır, sütun)` | imleci taşır (0'dan başlar); ekranın dışı paniktir |
| `ekran.renk(yazı, zemin = Siyah)` | bundan sonra yazılanların rengi: `Renk.Sarı`, `Renk.Mavi`… |

### `zaman`
```entobi
kullan standart/zaman

değişken t = zaman.şimdikiTarih()                     // Türkiye saati (UTC+3)
yaz(t.biçimle())                                 // 30.10.2026 14:05
yaz(t.biçimle("gg AY yyyy, GÜN"))                // 30 Ekim 2026, Cuma
değişken teslim = t.günEkle(3)
yaz(teslim.iso())                                // 2026-11-02T14:05:00
değişken d = dene zaman.tarihÇözümle("29.02.2024")     // ya da "2024-02-29", "2024-02-29 14:05"
yaz(d.günAdı(), t.günFarkı(d))
```
`zaman.Tarih` yapısı: `yıl, ay, gün, saat, dakika, saniye`; yöntemler `biçimle(kalıp)`, `iso()`, `unixSaniye()`,
`haftanınGünü()` (1 = Pazartesi), `günAdı()`, `ayAdı()`, `günEkle(n)`, `saniyeEkle(n)`, `günFarkı(b)`, `öncesindeMi(b)`.
Kalıp parçaları: `yyyy` `aa` `gg` `ss` `dd` `sn` `AY` `GÜN`; yalnız baştan sona parçalardan oluşan sözcük (bitişik
harfler) değişir, diğer metin olduğu gibi kalır (`"Saat ss:dd, gg AY'da"` → `Saat 14:05, 02 Kasım'da`).
Fonksiyonlar: `zaman.tarihten(unix, saatFarkı = 3)`, `zaman.şimdikiTarih(saatFarkı = 3)`, `zaman.tarihÇözümle(m)`,
`zaman.artıkYılMı(y)`, `zaman.aydakiGünSayısı(y, a)`, `zaman.geçerliTarihMi(y, a, g)`.
`zaman.tarihÇözümle` `gg.aa.yyyy` ya da `yyyy-aa-gg` okur; ardından bir boşluk (ISO'da `T` de olur) ve `ss:dd` ya da
`ss:dd:sn` gelebilir. Yıl dört rakam, diğer parçalar bir ya da iki rakamdır (`5.1.2026` geçerli; `15.03.26`, `+1.03.2026` geçersiz).
`iso()` yılı dört rakamla yazar (`0026-03-15T00:00:00`), çıktısı geri okunur; kalıptaki `yyyy` ise sıfır eklemez (26 yılı `26`).
`zaman.Tarih` `Kaydedilebilir`dir: `json` ve `veritabanı`nda tek metin olarak `iso()` yazımıyla durur, okurken `tarihÇözümle`nin her yazımı geçer. Saat dilimi taşımaz (`…Z` okunmaz); geçersiz tarihi yazmak paniktir.
`fırlatır zaman.TarihHatası`: `TarihBiçimi`, `GeçersizTarih`, `SaatBiçimi`, `GeçersizSaat` (hepsi `girdi` taşır).

### `matematik`
Bölünebilme, asal sayılar, sayma, istatistik (öneri 029); üstel, logaritma, ters açılar (öneri 030).
```entobi
kullan standart/matematik

yaz(matematik.ebob(12, 18), matematik.ekok(4, 6))          // 6 12
yaz(matematik.asalMı(97), matematik.asalÇarpanlar(360))    // doğru [2, 2, 2, 3, 3, 5]
yaz(matematik.kombinasyon(49, 6), matematik.faktöriyel(5)) // 13983816 120
sabit notlar = [70, 80, 90]
yaz(notlar.ortalama(), matematik.ortanca(notlar), matematik.standartSapma(notlar))   // 80.0 80.0 8.16496580927726
yaz(sin(matematik.radyan(90.0)))                            // 1.0
yaz(matematik.derece(matematik.açı(1.0, 1.0)))              // 45.0: (1, 1) noktasının yönü
yaz(matematik.log10(1000.0), matematik.küpkök(27.0), matematik.üstel(1.0))           // 3.0 3.0 2.718281828459045
```
- Tam sayı fonksiyonları (`ebob`, `ekok`, `tamKarekök(n)`, `üsKalan(taban, üs, bölen)`, `faktöriyel`, `permütasyon(n, k)`, `kombinasyon(n, k)`, `asalMı`, `asalÇarpanlar`) kesindir; sonuç `tam`a sığmıyorsa panik.
- `ortanca`, `varyans`, `standartSapma` ve veri bir örnekse `örneklemVaryansı`, `örneklemSapması` (`n - 1`e böler) her sayı dizisini alır (`T: Sayı`); boş dizide panik. Ortalama, toplam, en büyük: dizinin yöntemleri.
- `üstel(x)` (e^x), `log2`, `log10`, `küpkök`, `arcsin`, `arccos`, `arctan` ondalık alır, gerçek değere en yakın ondalığı verir. Sıfır ve eksi sayının logaritması, -1 … 1 dışının `arcsin`i panik. Doğal logaritma modülsüz `log`dur.
- `açı(x, y)`: başlangıçtan (x, y) noktasına yön, `-PI` … `PI` radyan; başka dillerdeki `atan2(y, x)`, sırası noktanınki gibi.
- `hipotenüs(a, b)`; `radyan(derece)`, `derece(radyan)`.

### `matris`
Doğrusal denklem takımı, eğri uydurma, özdeğer (öneri 034).
```entobi
kullan standart/matris

sabit a = matris.kur([[2.0, 1.0], [1.0, 3.0]])
yaz(dene a.çöz([5.0, 10.0]))                     // [1.0, 3.0]: 2x + y = 5, x + 3y = 10
yaz(a.belirteç(), a.çarp(a).satırlar())          // 5.0 [[5.0, 5.0], [5.0, 10.0]]
sabit noktalar = matris.kur([[1, 1], [1, 2], [1, 3], [1, 4]])
yaz(dene noktalar.enKüçükKareler([6, 5, 7, 10])) // [3.5, 1.4]: y = 3.5 + 1.4x doğrusu
```
- Kurmak: `kur(satırlar)`, `sıfır(m, n)`, `birim(n)`. Tip adı `matris.Matris`. `al(i, j)`, `koy(i, j, x)`, `satır(i)`, `sütun(j)`, `satırlar()`, `satırSayısı()`, `sütunSayısı()`.
- `topla`, `çıkar`, `katı(k)`, `çarp(b)` (matris çarpımı), `vektörleÇarp(v)`, `devrik()`, `belirteç()`. Boylar uymuyorsa panik; hiçbir şey sessizce genişletilmez. İşleç yoktur.
- `çöz(b)`, `tersi()`, `enKüçükKareler(b)`, `özdeğerler()` `fırlatır MatrisHatası`: tekil matriste `Tekil`, sonsuz ya da `SayıDeğil` varsa `SonluDeğil`. `çöz`ün hatası, sonucun en büyük öğesinin son basamağı kadardır (ondan çok küçük öğelerde doğru basamak azalabilir); bunu sağlayamıyorsa `Tekil`. `enKüçükKareler` olağan veride 14, sütunları birbirine çok yakın veride en az 7 basamak doğrudur.
- Denklem çözmek için `tersi()` alınmaz: `a.çöz(b)` daha hızlı ve daha doğrudur.
- `belirteç()` tam sayılı matriste, sonuç ve ara değerler küçükse (satır boylarının çarpımı 2^75'i aşmıyorsa, sonuç 2^52'nin altındaysa) kesindir. `özdeğerler()` bakışımlı matris ister: `o.değerler` küçükten büyüğe, `o.vektörler`in sütunları karşılıkları.

### `sayısal`
Kök bulma, sayısal integral, diferansiyel denklem (öneri 035).
```entobi
kullan standart/sayısal

yaz((dene sayısal.kök((x) => cos(x) - x, 0.0, 1.0)).biçimle(6))              // 0.739085: cos x = x
yaz((dene sayısal.integral((x) => sin(x), 0.0, PI)).biçimle(6))              // 2.000000
yaz((dene sayısal.integral((x) => 1.0 / x / x, 1.0, sayısal.sonsuz())).biçimle(6)) // 1.000000
// Yay: y'' = -y. y[0] konum, y[1] hız; fonksiyon ikisinin değişim hızını verir.
sabit y = dene sayısal.difDenklem((t, y) => [y[1], -y[0]], [1.0, 0.0], [0.0, 1.0, 2.0])
yaz(y[2][0].biçimle(6))                                                      // -0.416147: cos 2
```
- `kök(f, a, b)`: `f(a)` ile `f(b)`nin işareti ayrı olmalı. Sonuçta ya `f(x) = 0`dır ya `f`, `x` ile bitişiğindeki ondalık arasında işaret değiştirir (sıçrayan fonksiyonda sıçrama yeri).
- `integral(f, a, b, hassasiyet: 1.0e-10)`: hata en çok `hassasiyet` çarpı `∫|f|`. Uçta sonsuza giden fonksiyon olur; `f`, aralığın içinde her yerde tanımlı olmalıdır. Aralığın 2000'de birinden (sonsuz aralıkta başlangıca uzaklığının 500'de birinden) dar tepe kaçabilir: yerini biliyorsanız aralığı orada bölün.
- `difDenklem(f, y0, zamanlar, hassasiyet: 1.0e-8)`: `f(t, y)` değişim hızlarını verir; sonuçta her an için bir satır vardır, ilki `y0`. Hassasiyet sonuç içindir, bileşenin yol boyunca en büyük değerine göre.
- Hepsi `fırlatır SayısalHata`: `İşaretAynı(fa, fb)`, `Kutup(x)` (kök değil sonsuza gidiş), `SonluDeğil(x)`, `Yakınsamadı(x)` (integral sonsuz ya da çözüm patlıyor), `Güvenilmez(t)` (kaotik sistem: `t`den sonrası yuvarlamaya bağlı).

### `türkçe`
Sayının yazıyla okunuşu ve ada doğru ek (öneri 023).
```entobi
kullan standart/türkçe

yaz(türkçe.yazıyla(1250))                                  // bin iki yüz elli
yaz(türkçe.yazıyla(650, bitişik: doğru))                   // altıyüzelli (çek, senet)
yaz(türkçe.tutarYazıyla(1249.90<TL>))                      // bin iki yüz kırk dokuz lira doksan kuruş
yaz(türkçe.tutarYazıyla(650.35<TL>, bitişik: doğru))       // altıyüzelliTL,otuzbeşkr.
her ad ["Ayşe", "Can", "Umut", "Kemal", "ABD", "1985"] içinde
    yaz(türkçe.yönelme(ad), türkçe.bulunma(ad))            // Ayşe'ye Ayşe'de, Can'a Can'da, Umut'a Umut'ta, Kemal'e Kemal'de…
son
yaz(türkçe.yönelme("Google", okunuş: "gugıl"))             // Google'a
yaz(türkçe.yönelme("Türk Dil Kurumu", kesme: yanlış))      // Türk Dil Kurumuna
```
- `türkçe.harfleriBirleştir(m)`: macOS dosya adlarında ve PDF'ten kopyalanan metinde `ç` ile `ğ` iki parçadır (`c` + çengel), aynı görünür ama `==` yanlış verir; birleştirip karşılaştırın.
- Ekler: `belirtme` (-i), `yönelme` (-e), `bulunma` (-de), `ayrılma` (-den), `tamlayan` (-in), `birliktelik` (ile: `Can'la`). Hepsi `(ad, okunuş = "", tamlama = yok, kesme = doğru) -> metin`; `birliktelik` `tamlama` almaz.
- Özel ad, sayı (`5'e`, `1.000'e`, `11.00'de`) ve kısaltma (`TDK'ye`, `NATO'ya`) içindir; cins ad (`kitap` → `kitabı`) için değildir. Kural metne göre tahmindir: yazıldığı gibi okunmayan ada ve iki türlü okunan kısaltmaya `okunuş` verin.
- `Van Gölü'ne`, `Boğaziçi Üniversitesi'nde` gibi bilinen tamlamalarda araya `n` girer; listede olmayan için `tamlama: doğru`. TDK kurum adlarında kesme kullanmaz: `kesme: yanlış`.

### `web`
Bu bilgisayarda çalışan küçük bir web sunucusu; tarayıcıdan kullanılan ekranlar için:
```entobi
kullan standart/web

değişken ziyaret = 0

fonksiyon karşıla(i: web.İstek) -> web.Yanıt fırlatır Hata
    eşle i.yol
        "/" =>
            ziyaret += 1
            değişken ad = web.htmlKaçış(i.değer("ad") ?? "dünya")
            döndür web.htmlYanıt("<h1>Merhaba {ad}</h1><p>{ziyaret}. ziyaret</p>")
        "/kaydet" =>
            eğer i.yöntem != "POST" ise
                döndür web.metinYanıt("yalnız form gönderimi", 405)
            son
            dene dosyaEkle("kayitlar.txt", "{i.form}\n")   // hata olursa tarayıcıya 500 döner
            döndür web.yönlendir("/")
        yoksa => döndür web.bulunamadı()
    son
son

dene web.sunucuBaşlat(8080, karşıla)    // http://localhost:8080/?ad=Ayşe — durdurmak için Ctrl+C
```
`web.İstek` alanları: `yöntem` (`"GET"`, `"POST"`…), `yol` (çözülmüş: `/sipariş/12`), `parçalar` (`["sipariş", "12"]`),
`sorgu` (adresteki `?a=1`), `form` (gönderilen form), `başlıklar` (adlar küçük harf), `gövde`; yöntemler
`değer(ad)` (önce form, sonra sorgu; yoksa `yok`) ve `başlık(ad)`.
`web.Yanıt` alanları: `durum` (200), `türü`, `gövde`, `başlıklar`. Hazır yanıtlar: `web.htmlYanıt(m, durum = 200)`,
`web.metinYanıt`, `web.jsonYanıt` (gövde hazır JSON metni), `web.yönlendir(adres)` (303; form gönderiminden sonra sayfa
yenilenince form yeniden gönderilmez), `web.bulunamadı(ileti)` (404). Yardımcılar: `web.htmlKaçış(m)`, `web.formÇöz(m)`.

Kurallar:
- **Kullanıcıdan gelen her metni sayfaya `web.htmlKaçış` ile yazın**; yoksa birinin girdiği `<script>` sayfada çalışır.
- Sunucu yalnız bu bilgisayardan erişilir (127.0.0.1). Başka adla gelen (`Host`) ve başka bir siteden
  gönderilen form istekleri 403 ile reddedilir; işleyiciye ulaşmaz.
- İstekler sırayla işlenir (Entobi kodu aynı anda tek istek görür; ortak değişkenlerde yarış olmaz).
- İşleyici `-> web.Yanıt fırlatır Hata` yazılır. İşleyicinin hatası (`fırlat`, `dene`) programı durdurmaz: tarayıcıya
  500 sayfası döner, hata konsola yazılır. Kurallara uymayan yanıt (başlıkta satır sonu gibi) de 500 olur.
- Programcı hataları (`panik(...)`, dizi sınırı, sıfıra bölme) sunucuyu durdurur: açık bağlantıya 500 yazılır,
  program hatayla biter (`panik` çıkış kodu 101). Yarım kalmış bir değişiklikle hizmeti sürdürmek kalıcı veriyi bozabilir; yeniden başlatmayı
  dışarıdaki bir gözetmen (systemd gibi) yapar. `web.sunucuBaşlat` port açılamazsa `web.AğHatası` verir.
- Sınırlar: başlıklar 16 KiB, gövde 1 MiB, yalnız UTF-8 metin gövde (dosya yükleme yok), istek başına 10 sn.
  Aynı form adı birden çok kez gelirse sonuncusu kalır. HTTPS yoktur (yerel kullanım için gerekmez).
- Örnek uygulama: `ornekler/siparis_web.ent` (sipariş formu, durum değiştirme, stok). Veriler her değişiklikte
  `json` ile `dosyaYazGüvenli` kullanılarak dosyaya yazılır, açılışta okunur; dosya bozuksa panel üzerine
  yazmaz, açılmayı reddeder. Siparişteki birim fiyat sipariş anında sabitlenir.

### Test yazma
Adı `sına` ile başlayan parametresiz fonksiyonlar testtir; `doğrula(koşul, mesaj)` ile denetim yapılır:
```entobi
fonksiyon sınaKdv()
    doğrula(100 * 1.2 == 120.0, "KDV'li fiyat 120 olmalı")
son
fonksiyon sınaSayı() fırlatır Hata
    doğrula(dene "42".tam() == 42, "42 okunmalı")    // hata dönerse test başarısız
son
```
`entobi sına dosya.ent` her testi ayrı çalıştırır, başarısız olanı satırıyla gösterir; biri bile başarısızsa
çıkış kodu 1'dir (sürekli tümleştirme için). Bir testteki panik yalnız o testi başarısız yapar. Hata döndürebilen
test `fırlatır Hata` ile bildirilir.

### Sözleşme: `ister` ve `sağlar`
Fonksiyonun ne istediği ve ne söz verdiği ilk satırlarına yazılır:
```entobi
fonksiyon böl(toplam: tam, kişi: tam) -> dizi<tam>
    ister kişi > 0
    sağlar sonuç.toplam() == toplam
    sağlar sonuç.uzunluk() == kişi
    değişken r: dizi<tam> = []
    her i 0..kişi içinde
        r.ekle(toplam / kişi + (eğer i < toplam % kişi ise 1 yoksa 0 son))
    son
    döndür r
son
yaz(böl(10, 3))      // [4, 3, 3]
```
- `ister` her çalışmada denetlenir: `böl(1, 0)` → `panik: 'böl' çağrılamaz: ister kişi > 0 (kişi = 0)`. `sağlar` yalnız `entobi sına`da.
- `sağlar` içinde `sonuç` dönen değer, `önce(x)` ise `x`in girişteki değeridir: `sağlar d.uzunluk() == önce(d.uzunluk()) + 1` (`değiştir d`).
- `entobi sına` sözleşmeli fonksiyonları test yazmadan dener: 1000 girdi üretir, tutmayan sözü en küçük örnekle gösterir:
  `✗ böl(1, 2): 'böl' sözünü tutmadı: sağlar sonuç.toplam() == toplam (sonuç = [0, 0])`. Küçük girdide panik, taşma ve bitmeyen çağrı da hatadır; `ister` ile sınırlayın.
- Olası girdisi 65.536'yı geçmeyen fonksiyonda (`bayt`, `mantık`…) hepsi denenir: `olası 256 girdinin hepsi denendi`. Genel fonksiyon iki tiple denenir (`f<tam>`).
- Dosya, ağ, ekran, saat ya da değişebilen küresel kullanan ve fonksiyon değeri alan fonksiyonlar denenmez; nedeni yazılır. 1000 girdi ispat değildir.
- Söz içinde çağrılan fonksiyonun sözleri o sırada denetlenmez. Kütüphanenin sözleri: `entobi sına standart/matematik`.
- Ondalık sonuçta `==` yerine `yakınMı`. Sözleşme isimsiz ve iç fonksiyonda yazılmaz (S038).

## 16. Komut satırı

| Komut | Açıklama |
|---|---|
| `entobi dosya.ent [argümanlar]` | çalıştırır |
| `entobi çalıştır dosya.ent` | çalıştırır |
| `entobi derle dosya.ent [-o çıktı]` | tek başına çalışan program üretir (Entobi ya da kütüphane gerektirmez): Linux'ta Linux, Windows'ta Windows programı. `-o` yoksa adı, kaynağın `.ent`siz adıdır (Windows'ta sonuna `.exe`) |
| `entobi derle --hedef arm64 dosya.ent [-o çıktı]` | başka işlemci için üretir: `x86-64` ya da `arm64` (Raspberry Pi, telefon; 64 bit Linux). Yazılmazsa bu bilgisayarınki. `--çekirdek` ile kullanılmaz |
| `entobi derle --hedef windows dosya.ent [-o çıktı]` | 64 bit Windows 10 ve 11 programı (`.exe`). Yerleşiklerin hepsi vardır. Çift tıklanınca pencere kapanmadan Enter bekler |
| `entobi derle --çekirdek dosya.ent [-o çıktı]` | altında işletim sistemi olmadan, bilgisayarı kendisi açan program üretir (aşağıda) |
| `entobi denetle dosya.ent` | yalnız hataları denetler |
| `entobi denetle --güvensiz dosya.ent` | `güvensiz` gerekçelerini yerleriyle listeler |
| `entobi sök dosya.ent` | üretilen bayt kodunu gösterir |
| `entobi sına dosya.ent` ya da `klasör/` | adı `sına` ile başlayan parametresiz fonksiyonları test olarak çalıştırır, sözleşmeli fonksiyonları dener |
| `entobi biçimle dosya.ent [--yaz]` | girintiyi ve satır içi boşlukları düzenler; metinlerin içine, yorumlara ve elle hizalanmış sütunlara dokunmaz (`--yaz` dosyaya yazar, `--denetle` biçimsizse hata kodu verir) |
| `entobi düzelt dosya.ent` | hataların ve uyarıların makine düzeltmelerini dosyaya (ve kullandığı proje dosyalarına) uygular |
| `entobi sunucu` | dil sunucusu: düzenleyiciler (VS Code ve LSP bilen ötekiler) bununla konuşur; elle çalıştırılmaz |
| `entobi` | etkileşimli kabuk (son ifadenin değerini yazar) |
| `entobi sürüm`, `entobi yardım` | |

**Çekirdek** (`--çekirdek`): çıktı Multiboot başlıklı bir dosyadır, QEMU ve GRUB açar: `qemu-system-x86_64 -cpu max -serial stdio -kernel çıktı`. Program aynı programdır; `yaz` metin
ekranına ve ilk seri kapıya yazar, panik iletisi de oraya gider, program bitince makine durur. İşletim sistemi isteyen yerleşikler (dosya, ağ, `oku`, saat, `rastgele`, `argümanlar`, `başlat`)
çağrıldıkları yerde Y002 hatasıdır. Bellek açılışta öğrenilen boş bellektir (en çok 3 GB). Kesmeler kapalıdır; klavye ve UEFI ekranı henüz yoktur. Örnek: `ornekler/cekirdek/merhaba.ent`.

Editör: `editor/vscode/` klasöründe VS Code eklentisi vardır: yazarken hata gösterme ve düzeltme, ad tamamlama, açıklama, tanıma gitme, ad değiştirme, biçimleme, renklendirme; kurulumu için oradaki BENIOKU.md. LSP bilen başka düzenleyicide sunucu komutu `entobi sunucu`dur.

Ortam değişkenleri: `NO_COLOR` renkleri kapatır; `ENTOBI_ISTATISTIK=1` çöp toplama, ayırma ve kopya istatistiğini yazar (`entobi dosya.ent` ile
çalıştırmada; derlenen programda çöp toplayıcı yoktur).

## 17. Görevler: aynı anda iş

`değişken g = başlat f(x)` bir fonksiyon çağrısını ayrı işlemci çekirdeğinde başlatır; program beklemeden sürer. `g.sonuç()` bitmesini
bekler ve değerini verir.

```entobi
fonksiyon topla(d: dizi<tam>) -> tam
    değişken t = 0
    her x d içinde
        t += x
    son
    döndür t
son
fonksiyon ikiyeBöl(d: dizi<tam>) -> tam
    değişken orta = d.uzunluk() / 2
    değişken a = başlat topla(d.dilim(0, orta))
    değişken b = başlat topla(d.dilim(orta, d.uzunluk()))
    döndür a.sonuç() + b.sonuç()
son
yaz(ikiyeBöl([1, 2, 3, 4, 5]))          // 15
```
- `başlat` yalnız `değişken ad = başlat çağrı(...)` biçiminde yazılır; çağrı adlandırılmış fonksiyon, modül fonksiyonu ya da yöntemdir.
  `g` ile yapılabilen tek şey `g.sonuç()`tur (yinelenebilir); atanamaz, argüman olamaz, isimsiz fonksiyondan okunamaz (T107).
  Bu yüzden sayısı çalışırken belli olan işler sabit sayıda parçaya bölünür.
- Görev bulunduğu bloktan uzun yaşamaz: bloktan çıkılırken (`döndür`, `dene`, `dur`, `devam` dahil) bitmesi **beklenir**. İptal yoktur.
- Görevin belleği ayrıdır: argüman ve sonuç kopyalanır. Sayı, metin, mantık ve bunlardan kurulan dizi, harita, yapı, çeşit, `T?` geçer;
  fonksiyon, arayüz ve genel `Hata` taşıyan değer geçemez (T109). Görevde çalışan kod değişebilen küresele dokunamaz (T108), `çık`
  çağıramaz (T110); `sabit` okuyabilir. Veriyi argümanla verin, sonucu `döndür` ile alın.
- `fırlatır H` fonksiyonun görevinde `g.sonuç()` de hata verebilir: `dene g.sonuç()` ya da `g.sonuç() yakala h => ...`. Bu sonuç, bloktan
  hatasız çıkan **her yolda** okunmalıdır (T084).
- Görevdeki panik başlatana geçer; blok sonunda beklenirken çıkarsa ileti `başlat` satırını gösterir. Görevin `yaz` çıktısı, görev beklenince bütün olarak görünür; sıra her koşuda aynıdır.
- Başlatmanın bedeli yaklaşık 25 mikrosaniye ve verinin kopyasıdır. Ağır hesapta kazandırır; çok veri taşıyıp az iş yapan görev yavaşlatır.

```entobi
çeşit BölmeHatası uygula HataTürü
    SıfıraBölme
    fonksiyon mesaj(öz) -> metin
        döndür "sıfıra bölünemez"
    son
son
fonksiyon böl(a: tam, b: tam) -> tam fırlatır BölmeHatası
    eğer b == 0 ise
        fırlat BölmeHatası.SıfıraBölme
    son
    döndür a / b
son
fonksiyon ikisi(a: tam, b: tam) -> tam fırlatır BölmeHatası
    değişken x = başlat böl(100, a)
    değişken y = başlat böl(100, b)
    döndür (dene x.sonuç()) + dene y.sonuç()
son
yaz(ikisi(4, 5) yakala _ => -1)         // 45
yaz(ikisi(4, 0) yakala _ => -1)         // -1
```
