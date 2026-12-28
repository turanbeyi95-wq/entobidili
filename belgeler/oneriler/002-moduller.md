# Öneri 002 — Modüller

Durum: **kabul edildi, uygulandı** (31.10.2026: göç 1–3. adım) — 4 eleştiri turu işlendi · Dayanak: tüzük K4, K9, K10, K12, K13, K14, K16, K17, K18;
tartışma S3, S5 (`belgeler/arastirma/tartisma-2026-10-31.md`); Codex 1. tur §2 (`tartisma-2026-10-31/codex_tur1.md`);
öneri 001 uygulama turu #5–#6 · Bağımlı: öneri 003 (paketler: bildirge, kilit dosyası), öneri 001 §6 (çıkarımlı hata
kümeleri "açık" kavramını bekliyordu) · Eleştiri: Codex, `tartisma-2026-10-31/codex_oneri002.md`; kararlar bölüm 10.

## 1. Bugün ne var, sorun ne

```entobi
// para.ent
sabit KDV_ORANI = 20
fonksiyon kdvli(t: ondalık) -> ondalık
    döndür t * (1 + KDV_ORANI / 100.0)
son
```
```entobi
// ana.ent
kullan "para"
yaz(kdvli(100))
```
`kullan` dosyayı bir kez derler ve **bütün** en dış düzey adlarını tek bir ortak tabloya koyar (`denetci.rs` `items`);
giriş modülü (`standart/giris.ent`) de aynı tablodadır. Sorunlar (hepsi 31.10'da denendi, `target/release/entobi`):

1. **Ad çakışması.** İki modülde `biçimle` varsa ikisi birlikte kullanılamaz: `hata[A002]: 'biçimle' zaten tanımlı`,
   üstelik ikinci modülün içinde gösterilir; kullanıcının bir yanlışı yok. Kütüphaneler birbirinden habersiz ad
   seçemez, ekosistem kilitlenir (tartışmada da doğrulandı).
2. **Adın kaynağı görünmez.** `yaz(kdvli(100))` okuyan (insan ya da ajan) `kdvli`nin hangi dosyadan geldiğini
   bilemez; "tanıma git" için bütün dosyalar taranır.
3. **Her şey dışa açık.** `json` modülünün iç yardımcısı `jsonKaçış` kullanıcı kodundan çağrılabiliyor. Kimin
   kullandığı bilinmediği için iç yardımcıyı değiştirmek kırıcıdır; kütüphane API'si evrilemez.
4. **Yerel dosya standart modülü sessizce ezer.** Klasörde `json.ent` varsa `kullan "json"` onu alır, standart `json`
   hiç yüklenmez, uyarı da çıkmaz. Python'un yıllardır yaşadığı tuzak; 3.13 yalnız hata mesajını iyileştirdi [6].
5. **Modül yüklenirken kod çalışır.** Modüldeki `yaz("modül yüklendi")` ana programdan önce çalışır; davranış
   `kullan` sırasına bağlanır. Modül değişkenleri (`değişken B = 2`, test `gerileme_b12`) bütün dosyaların
   paylaştığı küresel durumdur; görevler (S4) gelince veri yarışı kaynağıdır (K16).
6. **Döngü yanıltıcı hata verir.** `x.ent` ile `y.ent` birbirini kullanırsa: `hata[A001]: 'fx' tanımlı değil …
   öneri: 'fy' mi demek istediniz?`. Gerçek neden (döngü) söylenmiyor.
7. **Testler sızar.** `entobi sına ana.ent`, kullanılan modülün `sına…` fonksiyonlarını da koşar (denendi: modülün
   kendi başarısız testi ana dosyanın sonucunu bozdu; `surucu.rs` `run_tests` bütün imzaları tarıyor).
8. **Geçici çözümler birikti.** Yerleşik hata tipleri (`DosyaHatası`…) adla aranıyor; "programın kendi çeşidi giriş
   modülündekini ezer" kuralı çeşit sırasına dayanıyor (`Checker.prelude_enums`, `prog.prelude_enums`). Öneri 001
   uygulama turu #5–#6 bunları bu öneriye bıraktı.
9. **Yerel kod için ad kimliği yok.** Yerel derlemede her fonksiyon bir sembol adı alır; bugün iki modülün
   `biçimle`'si aynı sembol olurdu. TASARIM §11: modül kararı ELF prototipinden önce donmalı.

## 2. Ölçütler

| # | Ölçüt | Kaynak |
|---|---|---|
| Ö1 | Başka modülden gelen her ad, kullanıldığı yerde modül adıyla görünür | K12 |
| Ö2 | İki modül aynı adı sorunsuz kullanır | §1.1 |
| Ö3 | Varsayılan gizli; dışa açılan her şey tanımında işaretli | K12 |
| Ö4 | Bir modülü kullanmak kod çalıştırmaz; `kullan` sırası anlamı değiştirmez | Codex 1. tur §2 |
| Ö5 | Kütüphanede paylaşılan değişebilir durum yok | K16 |
| Ö6 | Her modülün tek, kanonik adı var (arama, araçlar, yerel kod sembol adı) | K17, TASARIM §11 |
| Ö7 | Hangi API değişikliğinin kullanıcıyı kırdığı tanımlı; ad eklemek kırmaz | K14 (API evrimi) |
| Ö8 | Aynı anlam için tek yazım | K4 |
| Ö9 | Göç makineyle; her yeni hata makineyle uygulanabilir düzeltme önerir | K10, K14 |
| Ö10 | Dosyanın rolü (program mı kütüphane mi) kaynağından belli; komut ya da gizli bir ayrıntı rolü değiştirmez | 1.–3. tur |
| Ö11 | Rehberde bir sayfayı geçmez | K9 |

**Yöntem ilkesi: şüphede kısıtla.** 1.0'dan önce bir kısıtı gevşetmek kimseyi kırmaz; serbest bırakılanı sonradan
yasaklamak kırar. Emin olunmayan her serbestlik (seçmeli içe alma, döngüler, kütüphane değişkenleri, bileşik sabitler,
yeniden dışa açma, modül adının gölgelenmesi) burada kapalı başlar; ihtiyaç ölçülürse ayrı öneriyle açılır.
Ölçülmeden kapalı kalan her karar bölüm 8'de 1.0 öncesi bir ölçüme bağlıdır.

## 3. Başka dillerden ne öğrendik

| Dil | Ne yapıyor | Entobi'ye ders |
|---|---|---|
| Go [1][4] | Paket = klasör; büyük harfle dışa açma; yol bir metin; içe alma döngüsü yasak; `init()` ve "yalnız yan etkisi için" içe alma (`import _ "…"`) | Nitelikli erişim ve döngü yasağı iyi. Büyük harf kuralı Türkçede kırılgan (`i/İ`) ve küçük harfle başlayan fonksiyon adlarıyla çelişir. `init()`: içe almak davranışı değiştirir → reddedildi |
| Rust [2][7] | Dosya = modül, `pub`, `pub(crate)`, `use`; standart kütüphane tek bir ad altında (`std::`); 2018 edisyonunda yol kuralları değişti | Edisyon rehberi eski kuralları "tutarsız, sezgiye aykırı ve gizemli" buldu; 1.0'dan sonra yolu değiştirmek edisyon istedi → yolları baştan tek anlamlı kur. Standart kütüphanenin ayrı kökü, bağımlılık adlarıyla çakışmayı önler. Sembol adında Türkçe harf: Punycode |
| Zig [3] | Her dosya örtük bir yapı; ad alanı düzeyi değişkenlerin ilk değeri derleme anında hesaplanır, sıradan bağımsız ve tembel çözümlenir | Kütüphanede çalışan kod yok, sıradan bağımsızlık |
| Swift [5][9] | Küreseller ilk erişimde tembel ve atomik kurulur (`main.swift` hariç); SE-0412 ile değişebilir küresel ya bir aktöre yalıtılır ya `nonisolated(unsafe)` yazılır; açık fonksiyonun varsayılan değeri iç (internal) bir ada başvuramaz | Tembel kurulum her erişimde gizli bir denetim; değişebilir küresel eşzamanlılıkta sorun → kütüphanede `değişken` yok. Varsayılan değer kuralı aynen alındı (4.6) |
| Kotlin [10] | `public`, `private`, `open`, `data` "değiştirici kelimeler": bildirim başında anahtar kelime, başka yerde sıradan ad | Bağlama duyarlı `açık` için emsal (4.4) |
| Gleam [8] | Dosya = modül, `pub`, nitelikli erişim varsayılan, `as` takma ad, `.{…}` seçmeli içe alma; sabitler yalnız hazır değer; modülde yalnız tanım | En yakın model. Kendi rehberi: "genelde nitelikli içe alma en iyisi" |
| Python [6] | İçe alma modülün kodunu çalıştırır; yerel `random.py` standart modülü ezer | Entobi bugün aynı tuzakta (§1.4) → standart ve proje modülü ayrı yazılır |

## 4. Öneri

### 4.1 Modül = dosya; kimlik

- Her `.ent` dosyası bir modül ve bir ad alanıdır. Klasör modül değildir (bölüm 7).
- **Proje kökü:** ana dosyanın klasöründen yukarı doğru `entobi.paket` dosyası bulunan ilk klasör; yoksa ana dosyanın
  klasörü. Bildirgenin içeriği öneri 003'ün işidir; burada yalnız varlığı kullanılır.
- **Modül kimliği** (paket, kökten yol): proje modülü `(ana, "moduller/para")`, standart modül `(standart, "json")`.
  Yol metni kimliktir, diskteki gerçek yol değil:
  - ayraç yalnız `/`; metin NFC'ye çevrilir (kaynak metin gibi, `turkce::normalize`);
  - uzantı yazılmaz; `..`, mutlak yol, kökten çıkan yol ve kök dışını gösteren sembolik bağ hatadır (D004);
  - yol diskteki adla harfi harfine (büyük/küçük ve Türkçe harf dahil) aynı olmalıdır (D006). Büyük/küçük harf
    duyarsız dosya sistemlerinde (macOS, Windows) `kullan "Para"` bulunup Linux'ta bulunmaması böyle önlenir.
  Böylece bir modüle iki ayrı yazımla ulaşılamaz (Ö6), her yerde aynı metinle aranır. Bugünkü kural (yol, `kullan`
  yazan dosyanın klasörüne göre) kalkar: dosya taşınınca anlamı değişen yol, Rust'ın 2018'de düzelttiği şeydir [2].
- **Paket adı:** bildirgesiz kod tek bir programın parçası olarak birlikte derlenir, paketi `ana`dır. Ayrı derlenen ya
  da yayımlanan her kütüphanenin bildirgesi ve tekil adı olur (öneri 003); iki ayrı `ana` paketi aynı programa giremez.
- **Yerel kod sembol kimliği:** (paket, modül yolu, ad[, genel örneğin tip argümanları]). Türkçe harflerin sembol
  adına kodlanması ELF prototipinin işidir; aday Rust v0'ın yolu: ASCII dışı ad Punycode ile (`gödel` →
  `u8gdel_5qa`) [7]. Gizli adlar modülün dış API'sinin parçası değildir; sembol düzeyinde bağlanması (genel
  gövdelerin ulaştığı gizli adlar dahil) ELF prototipinde belirlenir.

### 4.2 `kullan`

```entobi
kullan standart/json                         // standart kütüphane modülü
kullan standart/zaman
kullan "moduller/para"                       // bu projenin dosyası: kökten yol, tırnak içinde
kullan "moduller/kdv-hesap" olarak kdv       // takma ad
```
- **Yalın yol paket adıyla başlar**, tırnaklı yol bu projenin dosyasıdır. `standart` ayrılmış paket adıdır; öneri 003
  ile bildirgedeki bağımlılıklar da yalın yazılır (`kullan faturalar/hesap`), bağımlılığın adını bildirge belirler.
  Standart kütüphane ayrı köktedir: adı `json` olan bir bağımlılık standart `json` ile hiçbir zaman karışmaz (Rust'ın
  `std::` kökü gibi). Biri bulunamazsa ötekine düşülmez: `kullan "json"` klasörde `json.ent` yoksa D001 verir ve
  makine düzeltmesi önerir: "standart modül için `kullan standart/json`" (§1.4 kapanır).
- **Erişim adı** yolun son parçasıdır (`json`, `para`). Geçerli bir ad değilse (`kdv-hesap`) `olarak` zorunludur
  (D005). Dosya adında Türkçe harf serbesttir: `yardimci.ent` için erişim adı `yardimci`dır; `yardımcı` isteyen
  dosyayı öyle adlandırır ya da `olarak yardımcı` yazar. Modülün kendi adını bildirdiği bir satır yoktur (Go'nun
  `package` satırı aynı şey için ikinci bir ad olurdu, K4).
- `kullan` yalnız dosyanın başındadır (yorumlardan sonra, ilk tanımdan önce; tarayan araçlar için tek yer).
- Bir dosyada aynı modül bir kez kullanılır; iki modül aynı erişim adını alamaz; erişim adı dosyanın kendi üst düzey
  adıyla çakışamaz (A002, öneri: `olarak` ile başka ad).
- Kullanılmayan `kullan`: uyarı + silme düzeltmesi (U007). Go bunu hata yapar; geliştirirken can sıkıcıdır, uyarı yeter.
- `olarak` yalnız `kullan` satırında anahtar kelimedir; başka yerde sıradan addır (4.4'teki tüzük değişikliği).

### 4.3 Nitelikli erişim

```entobi
kullan standart/zaman
kullan standart/json

fonksiyon teslimTarihi(sipariş: zaman.Tarih) -> zaman.Tarih
    döndür sipariş.günEkle(3)                     // yöntem tipin üyesidir: modül adı gerekmez
son

fonksiyon fiyatOku(m: metin) -> ondalık fırlatır Hata
    değişken j = dene json.çözümle(m)
    eşle j.al("fiyat")
        json.Değer.Sayı(x) => döndür x             // başka modülün durumu: nitelikli
        yoksa => fırlat "fiyat sayı değil"
    son
son

değişken ürün = json.Değer.Nesne(["kod": json.Değer.Metin("K-01")])   // ifade: hep nitelikli
değişken f = fiyatOku(girdi) yakala h
    json.ÇözümlemeHatası(_) => 0.0                 // genel Hata üzerinde tip kalıbı: nitelikli
    yoksa => fırlat h
son
```
- Başka modülün **adı** (fonksiyon, tip, sabit) yalnız `modül.ad` ile yazılır: ifadede, tipte (`dizi<zaman.Tarih>`),
  kalıpta (`json.ÇözümlemeHatası(j)`, `zaman.TarihHatası.GeçersizTarih(g)`). Niteliksiz içe alma yoktur (Ö1).
- **Üyeler tipten çözülür.** Alan ve yöntem tipin parçasıdır; `t.günEkle(3)` modül adı istemez.
- **Çeşit durumları.** Yalın durum adı (`Sayı(x)`) yalnız **kendi modülünün** ve **giriş modülünün** çeşitleri için
  yazılır; kalıpta da ifadede de. Aynı yalın ad birden çok adayı gösteriyorsa beklenen tip seçer (bugünkü kural,
  `gerileme_b21_*`); beklenen tip yoksa kendi modülünün durumu giriş modülününkini gölgeler (kapsam kuralı, çeşit
  sırası değil). *(28.12.2026: öneri 046 bu kuralı gevşetti; tip belliyken yalın yazılır.)* **Başka modülün durumu her yerde nitelikli** yazılır: `json.Değer.Sayı(1)`, kalıpta
  `json.Değer.Sayı(x) =>`. Gerekçe:
  - ifadede beklenen tipe göre yalın çözüm bağlama bağlıdır (1. tur #3): genel çağrılarda argümanlar beklenen tipsiz
    denetleniyor (`denetci.rs` `slot_args`), `pick_variant` yalnız doğrudan çeşit ya da `çeşit?` beklentisini
    görüyor; aynı yazım `kimlik(Sayı(1))`de çözülmez, `değişken b: json.Değer = kimlik(Sayı(1))`de çözülürdü;
  - kalıpta derleyici için belirsizlik yok, ama `kullan "a/sonuc" olarak a` ve `"b/sonuc" olarak b` olan dosyada
    `Başarılı(v) =>` kolu adın hangi modülden geldiğini göstermez (Ö1; 2. tur #2). Kısıtla başlanır; gevşetmek
    kırmaz. Uzunluğun maliyeti (`json.Değer.X`) S-1'de ölçülür; adaylar tip takma adı, seçmeli içe alma, Swift'in
    `.Durum` yazımı.
- **Modül adı gölgelenemez.** `kullan standart/zaman` olan dosyada `zaman` adlı yerel değişken, parametre ya da üst
  düzey ad hatadır (A008; öneri: yerel adı değiştirin ya da `olarak zm`). Böylece o dosyada `zaman.x` her zaman
  modüldür; okuyan kapsam aramaz. Go gölgelemeye izin verir. Burada kısıtla başlanır: "zaman", "dosya" sık değişken
  adları olduğu için LLM sınavı sürtünmeyi ölçecek; çoksa ayrı öneriyle gevşetilir (S-1).

### 4.4 Görünürlük: `açık`

```entobi
// moduller/para.ent
açık sabit KDV_ORANI = 20

açık fonksiyon kdvli(tutar: ondalık) -> ondalık
    döndür kuruşaYuvarla(tutar * (1 + KDV_ORANI / 100.0))
son

fonksiyon kuruşaYuvarla(x: ondalık) -> ondalık     // gizli: yalnız bu dosyada
    döndür (x * 100).yuvarla() / 100.0
son

açık yapı Fatura
    açık no: metin
    açık tutar: ondalık
    notlar: dizi<metin> = []                       // gizli alan
    açık fonksiyon toplam(öz) -> ondalık
        döndür kdvli(öz.tutar)
    son
son

açık fonksiyon yeniFatura(no: metin, tutar: ondalık) -> Fatura
    döndür Fatura(no: no, tutar: tutar)
son
```
- Varsayılan **gizli**: ad yalnız tanımlandığı dosyada görünür. `açık` ön eki dışa açar: `fonksiyon`, `yapı`,
  `çeşit`, `arayüz`, `sabit`; yapı ve çeşit içinde alan ve yöntem.
- **Üye düzeyi.** Açık yapının alanları ve yöntemleri ayrı ayrı `açık` ister (Rust, Swift ve Go'da da üye düzeyidir).
  Gizli alanı olan yapı başka modülde kurucuyla oluşturulamaz (alan varsayılanı olsa bile); modül bir açık fonksiyon
  sunar ve değişmezi (ör. geçerli tarih) kendisi korur. Dil bugün yapı kalıbı, güncelleme sözdizimi ya da yansıtma
  sunmadığı için başka kapı yoktur; bunlar eklenirse aynı kurala bağlanır.
- **Gizlilik bir ad kuralıdır, güvenlik sınırı değildir.** Otomatik metin gösterimi (`yaz(f)`, `"{f}"`) ve yapısal
  eşitlik (`==`) gizli alanları da kapsar: değeri değiştirmezler, değişmezi bozmazlar.
- **Çeşit:** açık çeşidin durumları ve durum alanları onunla birlikte açıktır (durumu tek tek gizlemek dışarıdaki
  `eşle`nin eksiksizliğini denetlenemez kılardı). Yöntemleri `açık` ister. Durum eklemenin kırıcılığı: 4.12.
- **Arayüz yöntemleri:** açık arayüzün yöntem bildirimleri onunla açıktır. Bir tipin arayüzü karşılayan yöntemi:

  | Arayüz | Tip | Arayüz üzerinden çağrı | Somut tip üzerinden çağrı (başka modülde) |
  |---|---|---|---|
  | açık | açık | evet | evet (`açık` yazılmaz; yazılırsa U008 gereksiz) |
  | gizli | açık | arayüz dışarıda adlandırılamaz | yalnız yöntem `açık` yazılmışsa |
  | — | gizli | değer arayüz tipinde dışarı çıkabilir, çağrı arayüzden | — (tip adlandırılamaz) |

  Bir tipte bir adla tek yöntem olur (bugünkü kural); iki arayüz aynı adı istiyorsa imzaları aynı olmalıdır, değilse
  tanım yerinde hata. Böylece ad çatışması görünürlükten bağımsız çözülür.
- **Erişilebilir tip kuralı** (T091). Bir tip ifadesi M modülünün dışından erişilebilirse: adı açıktır (ya da giriş
  modülünden, yerleşik ya da başka bir modülün açık tipidir) **ve** bütün parçaları erişilebilirdir: genel tip
  argümanları (`Kutu<Gizli>` değil), `T?` içi, `dizi`/`harita` öğe tipleri, fonksiyon tipinin parametre, dönüş ve
  `fırlatır` tipleri. Şu yerlerdeki her tip erişilebilir olmalıdır: açık fonksiyon ve açık yöntemin parametre, dönüş
  ve `fırlatır` tipleri; açık alan; açık çeşidin durum alanları (`sarar` durumları dahil); açık arayüzün yöntem
  imzaları; açık sabit. Gizli bir tipin değeri yalnız açık bir arayüz tipi olarak dışarı çıkabilir.
- **`açık` bağlama duyarlıdır: tüzük değişikliği.** TASARIM §1'deki "anahtar kelimeler ayrılmıştır" kuralına bu
  öneriyle açık bir istisna eklenir: **bildirim ön ekleri** (bugün yalnız `açık`) ve `kullan` satırındaki `olarak`
  bağlama duyarlıdır, başka yerde sıradan addır (Kotlin'in değiştirici kelimeleri [10]). `açık`, bildirim başında ve
  ardından `fonksiyon`, `yapı`, `çeşit`, `arayüz`, `sabit` ya da (yapı içinde) `ad :` gelirken ön ektir; bir simge
  ileriye bakmak yeter (`açık: mantık` alan adıdır, `açık ad: metin` açık alandır). Gerekçe ölçüldü: kullanıcının
  sipariş panelinde `değişken açık = 0` (açık sipariş sayısı) var; "açık" Türkçede sık bir kelime. Emsal TASARIM §1'de
  zaten var: `durum` aynı nedenle ayrılmış kelime yapılmadı.
- Paket içi görünürlük (çok dosyalı kütüphanede dosyalar arası paylaşılan ama paketi kullanana kapalı ad) paketlerle
  gelir (S-3).

### 4.5 Dosyanın rolü ve kütüphanede çalışan kod

**Rolü yazar işaretler: `açık`** (Ö10). En dış düzeyde en az bir `açık` bildirimi (`açık fonksiyon`, `açık yapı`,
`açık çeşit`, `açık arayüz`, `açık sabit`) olan dosya **kütüphane modülüdür**; hiç olmayan dosya **programdır**. Üye
düzeyindeki `açık` (alan, yöntem) rolü belirlemez (4. tur); gizli bir tipin `açık` üyesi etkisizdir ve uyarıdır (U011). Dışa bir şey açmak, kütüphane olmak demektir; ayrı bir işaret satırı gerekmez.
**Çalışan kod:** `kullan`, `fonksiyon`, `yapı`, `çeşit`, `arayüz` ve `sabit` dışındaki her en dış düzey deyim
(`yaz(...)`, `değişken`, `eğer`, atama…) ile değeri tek bir skaler hazır değer olmayan her `sabit` (değeri çalışma
anında kurulur). Skaler hazır değer: `tam`, `ondalık`, `metin` (metin içi ifadesiz), `mantık` hazır değeri; sayının
önünde `-` olabilir. İşlem, başka sabite başvuru, dizi, harita, kurucu yoktur.
- **Kütüphanede çalışan kod hatadır, kütüphanenin kendi derlemesinde** (D003; hangi komutla açılırsa açılsın). Tanı
  çakışmayı iki yerden birlikte gösterir ve iki çıkış önerir:
  ```
  hata[D003]: bu dosyada hem açık ad hem çalışan kod var
   --> araç.ent:1:1
    |
  1 | yaz("araç başladı")
    | ^^^^^^^^^^^^^^^^^^^ çalışan kod
  4 | açık fonksiyon hesapla() -> tam
    | ---- bu 'açık' dosyayı kütüphane yapıyor
    |
    = not: kütüphane kullanıldığında hiçbir kod kendiliğinden çalışmaz
    = öneri: program kalacaksa 'açık'ı kaldırın; kütüphane olacaksa kodu ayrı bir program dosyasına taşıyın
  ```
- Rol üç turda üç kez değişti; neden bu: rolü **komut** belirlerse aynı dosya `sına`da geçip `kullan`da kırılır
  (1. tur #1); **çalışan kod** belirlerse gizli bir sabiti diziye çevirmek dosyayı sessizce programa çevirir ve onu
  kullanan herkes kırılır (3. tur); **ayrı bir `modül` satırı** `açık`la aynı şeyi söyleyen ikinci bir işaret olur ve
  ikisi çelişebilir. `açık`la rol, yazarın bilinçli bir işaretidir: gizli bir değişiklik rolü değiştiremez, kurala
  aykırı gizli değişiklik kütüphanenin kendi derlemesinde hata verir, kullananlara ulaşmaz. Kalan bedel: bir betikte
  bir adı `açık` yapmak, betiğin kodunu D003'e çevirir (2. tur #1); tanı bunu o satırda söyler.
- Program `kullan` edilemez (D007: "'x.ent' hiçbir adı dışa açmıyor; kullanılacak adları `açık` yapın").
- Çalışan kodu olmayan dosya `entobi çalıştır` ile verilirse uyarı (U010: "çalışacak kod yok; testler için
  `entobi sına`"); bugünkü gibi hiçbir şey yapmadan biter.

Program bugünkü gibi betik olabilir ve `sabit`i serbesttir. Kütüphane modülünün en dış düzeyinde yalnız tanımlar ve
skaler sabitler bulunur.

Sonuçları:
- **Yükleme kod çalıştırmaz** (Ö4): `kullan` sırası gözlenemez; "önce hangi modül" sorusu yoktur. Go'nun `init()`ü ve
  "yalnız yan etkisi için içe alma"sı [1] burada yoktur: bir modülü kullanmak programın davranışını değiştirmez.
- **Sabitte değerlendirici yok.** İlk taslak işlemli ve bileşik sabit ifadeleri öneriyordu; 1. tur #4 delikleri
  gösterdi: alan varsayılanı çağrı içeren bir yapının kurucusu (`sabit X = A()`, `x: tam = hesapla()`) kod
  çalıştırırdı; yinelenen harita anahtarı, NaN, eksi sıfır, nesne kimliği tanımsızdı (K17 riski). Skaler hazır değer
  değerlendirme gerektirmez; VM ve yerel kod aynı değeri görür. İşlemli ve bileşik sabitler derin değişmezlikle
  birlikte ayrı öneridir (S-7). Bugün bunlara ihtiyaç duyan kod (`zaman`'ın `AY_ADLARI` dizisi) değeri bir gizli
  fonksiyonla verir.
- **Kütüphanede `değişken` yok** (Ö5). Değişebilir durum ya programdadır ya bir değer olarak taşınır. Swift 6'nın
  yönüyle aynı [5]; görevler geldiğinde kütüphane küreseli üzerinden yarış doğamaz.
- **Kurulum açık bir çağrıdır.** Otomatik `init()`/`başlat` yoktur; durum isteyen kütüphane, kurulmuş değeri
  döndüren sıradan bir açık fonksiyon sunar ve durum o değerde yaşar:
  ```entobi
  kullan "kutuphane/arama"
  değişken dizin = dene arama.dizinKur(ayar)      // açık, sıralı, hata verebilir
  yaz(dizin.ara("kalem"))
  ```
  Bu kalıbın özel bir adı yoktur (K4: sıradan fonksiyon); rehber bu kalıbı önbellek, sayaç ve hazır tablo için gösterir.
  Süreç boyu bir kez kurulan, görevler arası güvenli paylaşılan değer (`birkez` benzeri) S-7'dedir.

### 4.6 Ad çözümü ve hijyen

Niteliksiz ad sırasıyla aranır: (1) yerel kapsamlar, (2) dosyanın kendi üst düzey adları ve erişim adları,
(3) giriş modülünün adları ve yerleşikler. Nitelikli `m.ad` yalnız `m` modülünün açık adlarına bakar.
- **Giriş adları gölgelenebilir.** Bugün yalnız yerleşik fonksiyonlar gölgelenebiliyor (rehber §14: kendi `sayaç`ınız);
  giriş modülünün tipleri (`Sonuç`, `DosyaHatası`…) aynı tek tabloda olduğu için yeniden tanımlanınca A002 veriyor.
  Artık dosya kendi `Sonuç`unu ya da `yaz`ını tanımlarsa kendi içinde o geçerlidir; öneri 001 §4.2'deki "kendi
  `çeşit Sonuç` tanımı ad çakışmasıdır" kuralı bununla kalkar (hata modeli `Sonuç`a adla değil kimlikle bağlıdır).
  Ayrılmış tip adları (`tam`, `metin`, `Hata`…, A004) gölgelenemez. Gerekçe Ö7: giriş modülüne ad eklemek, o adı
  zaten kullanan kodu kırmamalı. Çeşit sırasına dayanan `prelude_enums` sınırı ve "kendi çeşidin girişi ezer" istisnası bu kapsam
  kuralına dönüşür; kullanıcı modüllerinin adları birbirine hiç karışmadığı için başka belirsizlik kalmaz.
- **Giriş modülünün çeşit durumları** her dosyanın kendi durumları gibidir, yalnız en düşük öncelikle (4.3): bugünkü
  `yakala h` + `Bulunamadı(_) =>` yazımı değişmez (depoda 38 kullanım). Kullanıcının kendi `Boş` durumu girişteki
  `SayıHatası.Boş`'u gölgeler; giriş adını gölgelemek uyarı vermez (Ö7).
- **Hijyen: ad, tanımın modülünde çözülür.** Her tanım (fonksiyon, yapı, çeşit, arayüz, genel şablon, alan ve
  parametre varsayılanı) sahibi modülü taşır; ad çözümü "şu anki modül" adlı değişen bir durumdan değil, tanımın
  sahibinden yapılır (1. tur #7: bugün genel örnekleme yalnız `type_env` ve `source`'u değiştiriyor,
  `instantiate_*`; `uygula` listesindeki arayüz o anki tablodan aranıyor, `denetci.rs` yapı/çeşit üye denetimi;
  varsayılan açılımı yalnız temiz bir fonksiyon kapsamı kuruyor, `expand_default`). Kapsananlar: `resolve_type`,
  arayüz uyumu, genel gövde, yöntem gövdesi, alan ve parametre varsayılanı, tanı metni.
- **Genel gövdede tip parametresinin üyesi:** genel tipler bugün kısıtsız (K7 açık); gövde `x.m()` yazarsa, örnekte `m`
  tip argümanının sahibi modülde görünürlüğüne göre çözülür: başka modülün tipi için yalnız açık üyeler. Arayüz
  kısıtları (K7) gelince yalnız kısıttaki yöntemler.
- **Açık fonksiyonun varsayılan değeri yalnız açık adlara başvurur** (T095; Swift'in kuralı [9]). Varsayılan bugün
  çağrı yerinde açılıyor (`expand_default`); çağrı yeri başka modülde ve ileride ayrı derlenmiş olduğunda gizli bir
  ada ulaşamaz. Aynı kural açık alanın varsayılanına da uygulanır. Örnek: `zaman.tarihten(unix, saatFarkı =
  TÜRKİYE_SAAT_FARKI)` için `TÜRKİYE_SAAT_FARKI` açık sabit olur. Gizli bir değer gerekiyorsa parametre
  `x: T? = yok` olur ve gövde `x ?? gizliDeğer` yazar.
- Tanılar başka modülün tiplerini nitelikli yazar (`beklenen zaman.Tarih, bulunan Tarih`).

### 4.7 Döngü yok

Modül çizgesi döngüsüzdür (Go [1]). `x → y → x` D002 hatasıdır; zinciri dosya ve satırlarıyla gösterir, "ortak
parçayı üçüncü bir modüle taşıyın" der. Sürücü yüklemeyi derinlik öncelikli yapar; "yükleniyor" kümesindeki bir
modüle yeniden gelinirse döngüdür. Bugünkü sıralı denetçiye uyar; döngüye izin vermek sonradan kırmadan eklenebilir.

### 4.8 Giriş modülü ve yerleşikler

- Giriş modülü `standart/giriş` ayrı bir modüldür (uygulama turu #6). İçeriği: `HataTürü`, `Sonuç` (`Tamam`,
  `Hatalı`), `Hata`, `DosyaHatası`, `SayıHatası` ve genel yerleşik fonksiyonlar (`yaz`, `dosyaOku`…).
- **Yerleşik hata tipleri kimlikle bağlanır** (#5): yerleşiğin hata tipi (modül, ad) çiftiyle bildirilir, modül
  derlenirken tip kimliğine çevrilir; VM çalışma anında adla aramaz (`prog.prelude_enums` kalkar).
- **Yerleşik fonksiyon bir modüle ait olabilir** (`imzalar.rs`'de modül alanı): o modülde gizli bir ad gibi görünür.
  İlk kullanım: `ağDinle`, `ağBekle`, `ağYanıtla`, `ağPort` bugün herkese açık, ama rehber "doğrudan değil `web`
  modülüyle kullanın" diyor. Bunlar `web`'in gizli yerleşikleri olur; `AğHatası` girişten `web`'e taşınır
  (`web.AğHatası`). Giriş modülü küçülür.

### 4.9 Testler

`entobi sına dosya.ent` yalnız **o dosyanın** `sına…` fonksiyonlarını koşar (§1.7 kapanır). Kütüphanenin testi kendi
dosyasında yazılabilir: `entobi sına moduller/para.ent` testleri o dosyanın gizli adlarına erişir (birim testi);
dosyanın rolü yine `açık`tan belirlenir (4.5), `sına` hiçbir kuralı gevşetmez. Başka dosyadaki test yalnız açık
API'yi görür (kara kutu testi).

### 4.10 Tanılar

| Kod | Durum | Öneri (✎ = makine düzeltmesi) |
|---|---|---|
| D001 (genişler) | `kullan "json"`: proje dosyası yok | standart modülse ✎ `kullan standart/json` |
| D002 | modül döngüsü `a → b → a` | ortak parçayı üçüncü modüle taşıyın |
| D003 | dosyada hem açık ad hem çalışan kod (ya da skaler olmayan sabit) var | `açık`ı kaldırın ya da kodu programa taşıyın; sabiti gizli fonksiyon yapın |
| D004 | yol mutlak ya da kökten çıkıyor | kökten yol yazın |
| D005 | erişim adı geçerli bir ad değil | ✎ `olarak ad` |
| D006 | yol diskteki adla harfi harfine aynı değil | ✎ diskteki yazım |
| D007 | kullanılan dosya hiçbir adı dışa açmıyor (program) | kullanılacak adları `açık` yapın |
| A006 | `m.x`: `x`, `m` modülünde gizli | aynı projedeyse ✎ `m` içinde `açık` |
| A007 | `x` tanımlı değil, ama `m` modülünde açık bir `x` var | ✎ `m.x` |
| A008 | yerel ad modül erişim adını gölgeliyor | yeniden adlandırın ya da `olarak` |
| T091 | açık yerde erişilemeyen tip | ✎ tipe `açık` |
| T095 | açık fonksiyonun/alanın varsayılanı gizli ada başvuruyor | adı `açık` yapın ya da `x: T? = yok` + `??` |
| U007 | kullanılmayan `kullan` | ✎ satırı sil |
| U008 | arayüz yönteminde gereksiz `açık` | ✎ sil |
| U010 | çalıştırılan dosyada çalışacak kod yok | testler için `entobi sına` |
| U011 | gizli tipin (ya da programdaki tipin) `açık` üyesi etkisiz | ✎ `açık`ı silin ya da tipi `açık` yapın |

```
hata[A006]: 'kuruşaYuvarla' para modülünde gizli
 --> ana.ent:3:10
  |
3 | yaz(para.kuruşaYuvarla(1.234))
  |          ^^^^^^^^^^^^^ gizli ad
  |
  = not: gizli adlar yalnız tanımlandıkları dosyada (moduller/para.ent) kullanılabilir
  = öneri: dışa açmak için moduller/para.ent:7 'açık fonksiyon kuruşaYuvarla' yazın
```

### 4.11 Uygulama

**Denetçi.** Tek `items` tablosu yerine modül başına tablo: her modülün adları (öğe + açık mı) ve erişim adları
(`kullan`). `StructInfo`, `EnumInfo`, `IfaceInfo`, `FnSig`, `Generic`, varsayılan ifadeleri sahibi modülü (`ModuleId`)
ve üye görünürlüğünü taşır; ad çözüm fonksiyonları çözüm bağlamını (modül) parametre olarak alır (4.6). `a.b`'de `a`
bir erişim adıysa modül üyesidir; ifade sözdizimi değişmez (bugünkü alan ve çağrı ağacı). `TypeExpr::Named` ve
`Pattern::Variant.qual` ad yolu alır (`json.Değer`, `zaman.TarihHatası.X`). `prelude_enums`, `prelude_variant` ve
U005'in giriş istisnası kalkar. T091 için özyinelemeli erişilebilirlik denetimi `Ty` üzerinde yürür.

**Sürücü.** Yalın/tırnaklı yol çözümü, kök bulma, kimlik kuralları (4.1), D002 için "yükleniyor" yığını, rol (4.5),
`sına` toplaması yalnız verilen dosyadan.

**Üretici ve VM.** Bayt kodu değişmez. Kütüphanede `değişken` olmadığından TASARIM §4'teki "modül adları hep
küreseldir" kuralı kalkar; kütüphane sabitleri skaler olduğundan kullanıldığı yere yazılır. Yerleşik hata tipleri
`prog` içinde (yerleşik → tip kimliği) tablosuyla bağlanır.

**Araçlar.** Biçimleyici: `açık`, `olarak`, nitelikli tip ve kalıp. Kabuk: `kullan` kabukta da çalışır. `entobi
düzelt dosya.ent`: tanılardaki makine düzeltmelerini uygular (K10; öneri 001'den kalan iş, göç için burada yapılır).
`entobi api dosya.ent`: modülün açık API'sini (adlar, tam imzalar, alanlar, durumlar, varsayılanlar) kararlı bir
metin olarak yazar; K18'in "makinece sorgulanabilir sözleşme"sinin ilk parçası, ajanın bağlamı ve 4.12'deki
uyumluluk denetiminin girdisi.

**Ölçüm.** Çalışma hızına etki beklenmez (değişen denetçidir); `olcum/calistir.py` önce → sonra gerileme yok.
Derleme süresi: `ornekler/siparis_web.ent` (üç standart modülle) önce → sonra.

### 4.12 Uyumluluk: hangi değişiklik kullanıcıyı kırar

Açık API'nin kaynak düzeyinde uyumluluk tablosu (paket sürümleri öneri 003'te buna bağlanır; ikili uyumluluk ve API
parmak izi ELF prototipi ve 003 ile):

| Değişiklik | Kırar mı |
|---|---|
| Yeni açık ad, yeni modül, giriş modülüne yeni ad | hayır (gölgeleme, 4.6) |
| Gizli bir şeyi değiştirmek / silmek | hayır (4.5'e aykırı gizli değişiklik, ör. kütüphaneye çalışan kod ya da dizi sabiti, kütüphanenin kendi derlemesinde D003'tür; kullanana ulaşmaz) |
| Son `açık` adı kaldırmak | evet (dosya program olur, D007) |
| Açık adı silmek, yeniden adlandırmak, gizlemek | evet |
| Açık fonksiyona varsayılanlı yeni parametre (sona) | doğrudan çağrıda hayır; fonksiyonu değer olarak kullanan kodda evet (`değişken f: fonksiyon(tam) -> tam = m.hesapla`; tip değişir) |
| Parametre/dönüş/`fırlatır` tipini değiştirmek | evet |
| Varsayılan değeri değiştirmek | kaynak hayır, davranış evet (sürüm notu) |
| Açık yapıya varsayılanlı açık alan eklemek | hayır |
| Açık yapıya varsayılansız açık alan eklemek | evet (dışarıdaki kurucular); gizli alanı olan yapıda hayır |
| Bütün alanları açık yapıya gizli alan eklemek | evet (dışarıdaki kurucular kapanır) |
| Açık çeşide durum eklemek | **evet**: dışarıdaki eksiksiz `eşle`/`yakala` kırılır; `genişler` işaretliyse hayır (öneri 015) |
| `sarar` olmayan hata durumu eklemek | çeşide durum eklemekle aynı (S-8); `dene` dönüşümlerini etkilemez (öneri 001 Ö10) |
| Açık yapıya açık yöntem eklemek | hayır (yöntemler tipe bağlı, gölgeleme yok) |

### 4.13 Standart kütüphane: tekrar eden adlar

Nitelikli erişimle `json.jsonÇözümle` gibi tekrarlar ortaya çıkar. Yalnız modül adını tekrar eden açık adlar değişir:

| Bugün | Yeni |
|---|---|
| `Json` (çeşit) | `json.Değer` |
| `JsonHatası` | `json.ÇözümlemeHatası` |
| `jsonÇözümle(m)` | `json.çözümle(m)` |
| `jsonMetni(j)`, `jsonGüzel(j)` | `json.metni(j)`, `json.güzel(j)` |
| `AğHatası` (giriş) | `web.AğHatası` |
| `zaman`, `web` öteki adları | ad aynı, önüne modül adı: `zaman.tarihÇözümle`, `web.htmlYanıt` |

Rehberde belgelenen adlar ve `TÜRKİYE_SAAT_FARKI` (varsayılanlarda geçiyor, 4.6) açık olur; ötekiler gizli:
`JsonÇözücü`, `jsonKaçış`, `jsonSayı`, `jsonYaz`, `jsonSayıBiçimi`, `günSayısı`, `ikiHane`, `sayıParçaları`,
`istekOluştur`, `gönder`, `yanıtSorunu`, `basitSayfa` (depoda modül dışından kullanılmıyor; ölçüldü). `AY_ADLARI` ve
`GÜN_ADLARI` dizi olduğu için sabit kalamaz (4.5): değerleri gizli fonksiyonlar verir.

## 5. Göç

Bilinen tek Entobi kodu bu depodadır: `kullan` 8 dosyada (json×3, zaman×3, web×2) ve `testler/moduller`'i kullanan
iki testte; nitelenecek ~150 kullanım (çoğu sipariş panelinde `Json`). Bugünkü bütün `kullan`lar ana dosyanın
klasöründen çözülüyor, yani kökten yol kuralı hiçbir yolun anlamını değiştirmiyor. Aşamalar:

1. **Ekleme (kırmaz).** Modül tabloları, nitelikli erişim, `açık`, `olarak`, `kullan standart/…`, `entobi düzelt`,
   `entobi api`. Geçiş kuralı: niteliksiz ad yalnız başka bir modülde bulunuyorsa eski yoldan çözülür, uyarı ve
   makine düzeltmesi (`zaman.` ön eki) verir; `kullan "json"` standarda düşer ama uyarır. Kullanılan dosya için
   geçiş kuralı (2. tur: bu adımın tek engeli rolün tanımsızlığıydı):
   | Kullanılan dosya | 1–2. adım | 3. adım |
   |---|---|---|
   | hiç `açık` yok (eski kod), çalışan kod var | eskisi gibi: kod yüklemede çalışır, bütün adlar görünür; D007 **uyarı** | D007 hata |
   | hiç `açık` yok, çalışan kod yok | bütün adlar görünür; D007 **uyarı** | D007 hata |
   | en az bir `açık` var (yeni kod) | yeni kural: gizlilik, D003 hata (yalnız yeni yazılan kod böyledir, kırmaz) | aynı |
   D002, T091, T095, A008 bu adımda uyarıdır.
2. **Standart kütüphane ve örnekler.** `json`, `zaman`, `web`'e `açık` ve 4.13 adları; `ağ*` → `web`; `ornekler/`,
   `testler/`, `tests/veri/web_sunucu.ent`, rehber §13 ve §15 `entobi düzelt` ile. `json` ve `zaman` için Python
   karşılaştırmalı testler aynı sonucu vermeli. `testler/moduller/para.ent` ve `sabitler.ent` `açık` alır;
   `gerileme_b12` (modül değişkeni dışa açılır) anlamı değişir: yeni testte modül `değişken` ve dizi sabiti taşıyamaz
   (D003), açık skaler `sabit` okunur.
3. **Kaldırma.** Geçiş yolu kalkar: niteliksiz başka modül adı A007; `kullan "json"` (standart için) D001 + düzeltme;
   gizlilik, rol ve yeni tanılar hata.

Kullanıcının sipariş verisine (`siparisler.json`) dokunulmaz; çalışan panel eski ikiliyle sürer, yeniden derleyince
yeni sürüme geçer.

**Uygulamada (31.10):** 1. adımda D002 doğrudan hatadır (döngü eski düzende de çözülmüyordu, yalnız yanıltıcı hata
veriyordu). A008 parametre, `değişken` ve `her` değişkeninde denetlenir. Hijyen ayrı bir çözüm bağlamı yerine "şu
anki modül = şu anki kaynağın modülü" kuralıyla kuruldu: başka modülün kodunu denetleyen her giriş noktası
(genel örnek imzası ve gövdesi, parametre ve alan varsayılanı) kaynağı tanımınkine çevirir. 2. adımda
`entobi düzelt` 8 dosyada 128 düzeltme uyguladı; `json` adları ardından metin değiştirmeyle yenilendi. Kullanımdaki
port sınaması (`hata_sonuc_yerlesik`), ağ yerleşikleri `web`e ait olduğu için `tests/web.rs`ye taşındı. 3. adımda
geçiş yolları kalktı; eski yazımlar hata verir ama makine düzeltmesini taşımayı sürdürür (niteliksiz ad için A001
`m.ad` önerir, `kullan "json"` için D001 `standart/json`, uzantı ve dosyaya göreli yol için D004), böylece
`entobi düzelt` eski kodu yine çevirir; yalnız `açık` adı olmayan modül (D007) insan kararı ister. Hata varken
kullanılmayan `kullan` uyarısı (U007) verilmez: çözülemeyen ad modülü kullanılmamış gösterir, satırı silmek asıl
düzeltmeyi bozardı. Ölçüm: ölçüm programlarının bayt kodu aynı; `Program` yapısına düz eklenen tablo `fib`i
%10 yavaşlattı (çalıştırıcının alan yerleşimi), kutuya alınınca fark ilgisiz bir değişikliğin yarattığı yerleşim
gürültüsüne (%3–4) indi.

## 6. Sonraki adımlar

- **Öneri 003, paketler:** bildirge `entobi.paket` (ad, sürüm, edisyon, profil S3, bağımlılıklar ve adları), kilit
  dosyası ve özetler, en küçük sürüm seçimi, satıcı klasörü, kendi sunucusunda barınabilen kayıt, edinme ve derlemede
  kod çalıştırmama (K13). Paket içi görünürlük, yeniden dışa açma, API parmak izi ve sürüm uyumluluk denetimi (4.12,
  `entobi api` çıktısının karşılaştırılması) burada karara bağlanır.
- **Öneri 001 §6, çıkarımlı hata kümeleri:** "açık" artık tanımlı; gizli fonksiyonda tipsiz `fırlatır` ayrı öneriyle.
- **Sembol adı kodlaması ve gizli adların bağlanması:** ELF prototipinde (4.1).

## 7. Reddedilenler

| Seçenek | Neden |
|---|---|
| Bugünkü düz ad alanı | §1.1–1.3: çakışma, görünmez kaynak, evrilemeyen API |
| Go'nun büyük harfle dışa açması | Türkçede `i/İ` kırılgan; fonksiyon adları küçük harfle başlıyor |
| `açık` ayrılmış kelime | gerçek kullanıcı kodunu kırıyor (`değişken açık`); bağlama duyarlı yeter (Kotlin) |
| Paket = klasör (Go) | bugünkü dosya modeline göre ikinci bir kavram; Gleam/Zig/Rust dosya = modül |
| Niteliksiz/seçmeli içe alma (`kullan zaman.{Tarih}`, Go `import .`) | Ö1, K4; ölçülmeden 1.0 kararı değil, sonradan kırmadan eklenebilir (S-1) |
| Başka modülün durumunu ifadede beklenen tipten yalın çözmek (ilk taslak) | genel çağrıda çözülmez, atamada çözülür: yazımın anlamı bağlama bağlı (1. tur #3) |
| Yalın `kullan json` = standart (ilk taslak) | 003'teki `json` adlı bağımlılıkla çakışır; öncelik sonradan değiştirilemez (1. tur #6) |
| Rolü komutun belirlemesi (ilk taslak) | aynı dosya `sına`da geçer, `kullan`da kırılır (1. tur #1) |
| Rolü çalışan kodun belirlemesi (2. tur kararı) | gizli bir sabiti diziye çevirmek dosyayı sessizce programa çevirir, kullananları kırar (3. tur) |
| Kaynakta `program`/`modül` satırı (2. tur önerisi) | `açık`la aynı şeyi söyleyen ikinci işaret; ikisi çelişebilir (satır var, `açık` yok ya da tersi) ve her biri ayrı tanı ister (K4) |
| Kalıpta başka modülün durumunu yalın yazmak (1. tur kararı) | Ö1'i deler (`a.Sonuç` ile `b.Sonuç` olan dosyada `Başarılı(v)`); gevşetmek sonradan kırmaz (2. tur #2) |
| Modülün kendi adını bildirmesi (Go `package`) | aynı şey için ikinci bir ad (K4) |
| Dosyaya göreli yol (bugün) | aynı modüle birden çok yazım (Ö6); dosya taşınınca anlam değişir [2] |
| Yerel dosya yoksa standarda düşme (bugün) | §1.4: sessiz ezilme |
| Modülde çalışan kod / `init()` / otomatik `başlat` | Ö4: içe almak davranışı değiştirir, sıra anlam kazanır |
| Tembel küresel kurulum (Swift) | her erişimde gizli denetim; ihtiyaç S-7'de ayrıca ölçülür |
| Kütüphanede `değişken` | Ö5, K16; Swift de aynı yöne döndü [5] |
| İşlemli/bileşik sabit ifadeleri (ilk taslak) | kurucu ve alan varsayılanı üzerinden kod çalışır; harita, NaN, nesne kimliği tanımsız (1. tur #4) |
| Döngülü modüller | sonradan kırmadan açılabilir; bugün yalnız yanıltıcı hata üretiyor |
| Yalnız tip düzeyinde görünürlük (alanlar tiple açık) | değişmez korunamaz; üye düzeyi (Rust, Swift, Go) |
| Modül adının gölgelenmesi (Go) | `zaman.x` okurken kapsam aramak gerekir; sürtünme ölçülünce yeniden bakılır |

## 8. Açık sorular (1.0 öncesi kapanır)

- **S-1** (çözüldü: öneri 046) Ergonomi ölçümü: seçmeli içe alma (Gleam `.{…}`), başka modülün durumunun nitelikli yazımı
  (`json.Değer.Sayı(x) =>`) ve modül adı gölgeleme yasağı. LLM sınavı ve göçteki gerçek kod (sipariş paneli) sürtünmeyi
  ölçer: tip adı tekrarı (`zaman.Tarih`), `json.Değer.X` uzunluğu, yeniden adlandırılan yerel değişkenler. Adaylar: tip
  takma adı, seçmeli içe alma, Swift'in `.Durum` yazımı. Sonuç ayrı öneriyle kapatılır (gevşetmek kırmaz).
- **S-2** Yeniden dışa açma (`açık kullan`): çok dosyalı kütüphanenin tek cephesi için; öneri 003 ile.
- **S-3** Paket içi görünürlük: aday Go'nun `internal` klasör kuralı [4] ya da ayrı bir ön ek; öneri 003 ile.
- **S-4** `dosya*`, matematik yerleşiklerinin modüllere taşınması (`dosya.oku`): küçük giriş modülü için ayrı öneri.
- **S-5** Yabancı tipe sonradan arayüz uygulama: bugün `uygula` yalnız tip tanımında, tutarlılık sorunu yok. 1.0'da yok.
- **S-6** Ana dosyanın küreselleri ve görevler (S4): ana göreve mi bağlanır (Swift'in `main.swift` küreselleri gibi)?
- **S-7** Hesaplanan ve bileşik sabitler, süreç boyu durum: derin değişmez değerler (değer tipleri önerisiyle) ve bir
  kez kurulan, görevler arası güvenli değer (`birkez`; Swift küreselleri, Go `sync.Once`, Rust `OnceLock` benzeri).
  Ölçüt: gerçek kütüphane ihtiyacı (önbellek, tablo, düzenli ifade derleme), K17 ve K16.
- **S-8** (çözüldü: öneri 015) Genişleyebilir çeşit: durum eklemenin kırıcı olmadığı, dışarıda `yoksa` kolunu zorunlu kılan bir işaret
  (Rust `#[non_exhaustive]`, Swift `@unknown default` benzeri). Standart hata çeşitleri (`DosyaHatası`,
  `SayıHatası`, `json.ÇözümlemeHatası`, `zaman.TarihHatası`, `web.AğHatası`) 1.0'dan önce buna göre işaretlenmeli;
  yoksa her yeni hata durumu kırıcı sürüm ister.


## 9. Kabul ölçütleri

- `testler/modul_*.ent` (+ `testler/moduller/` altındaki yardımcı modüller): nitelikli erişim (ifade, tip, kalıp),
  takma ad, iki modülde aynı ad, gizli ad hatası, erişilemeyen tip (genel argüman ve fonksiyon tipi içinde dahil),
  arayüz yöntemi görünürlük matrisi, döngü hatası metni, rol kuralları (program `kullan` edilemez; açık ad + çalışan
  kod ya da dizi sabiti D003, kütüphanenin kendi derlemesinde ve `sına`da da), göç tablosunun üç satırı, modül adı gölgeleme hatası, giriş adı
  gölgeleme serbest, hijyen (genel gövde, yöntem, varsayılan değer tanım modülünde çözülür; açık varsayılanda gizli ad
  hatası), başka modülün durumu ifadede ve kalıpta niteliksizse hata (✎), giriş ve kendi durumları yalın çalışır,
  kendi durumu giriş durumunu gölgeler, fonksiyon değeri tipinin varsayılanlı parametreyle değişmesi, `kullan "json"` ile yerel `json.ent`
  ayrımı, yol harf uyuşmazlığı, `sına` toplaması yalnız verilen dosyadan. Her yeni tanı için olumsuz test.
- `entobi api` çıktısı standart modüller için sabit bir beklenen metinle karşılaştırılır.
- `json`, `zaman` davranışı Python ile karşılaştırılır (göçten önce ve sonra aynı).
- `ENTOBI_GC_STRES=1 cargo test --test ornekler`; `tests/web.rs` yeni adlarla geçer.
- Ölçüm: 4.11.
- Rehber §13 yeniden yazılır (≤ 1 sayfa, K9), §15 yeni adlarla; örnekleri derlenir. TASARIM §1 anahtar kelime kuralı
  ve §4 küresel kuralı güncellenir.
- LLM denetimi: rehberi okuyan bir model 10 görevde (iki modüllü program, gizli yardımcı, standart modül, hata tipiyle
  `yakala`, kurulum fonksiyonuyla durum) derlenen ve doğru kod yazar; yazamadığı yer tasarım sorunudur.

## 10. Eleştiri turları

**1. tur** (Codex, `codex_oneri002.md`; soru `oneri002_soru.md`). Kod iddiaları kaynağında doğrulandı.

| # | Eleştiri | Doğrulama | Karar |
|---|---|---|---|
| 1 | Dosyanın rolü komuta göre değişiyor; `sına x.ent` geçer, `kullan "x"` D003 verir | Doğru (`surucu.rs` `compile_unit`'in `module` bayrağı) | Kabul, yeni sözdizimi olmadan: `açık` adı olan dosya kütüphanedir (4.5); `sına` kuralı gevşetmez |
| 2 | Seçmeli içe alma ölçülmeden kapatılamaz; `başlat` reddi otomatik `init` ile açık kurulumu karıştırıyor | Doğru | Kabul: S-1 1.0 öncesi ölçümle kapanır; açık kurulum fonksiyonu kalıbı 4.5'te tanımlandı (özel ad yok) |
| 3 | Yabancı durumun beklenen tipten çözümü bağlama bağlı (`kimlik(Sayı(1))`) | Doğru (`slot_args` beklenen tipsiz; `pick_variant`) | Kısmen kabul: ifadede hep nitelikli; kalıpta yalın kalır (eşlenen tip çıkarıma bağlı değil) |
| 4 | Sabit ifade hem yetersiz hem delikli (`sabit X = A()`, alan varsayılanında çağrı; harita, NaN) | Doğru (alan varsayılanları kurucuda açılıyor) | Kabul: yalnız skaler hazır değer; bileşik/işlemli sabit ve `birkez` S-7 |
| 5 | Görünürlük denetimi yüzeysel (`Kutu<Gizli>`), arayüz yöntemi kuralı eksik, bağlama duyarlı `açık` tüzük değişikliği | Doğru (TASARIM §1 "anahtar kelimeler ayrılmıştır") | Kabul: özyinelemeli erişilebilir tip kuralı, arayüz matrisi, gizlilik = ad kuralı; tüzük istisnası açıkça yazıldı (Kotlin emsali) |
| 6 | Yalın `kullan json` 003'teki bağımlılıkla çakışır; bildirgesiz `ana` paketleri çakışır; yol kanonikliği eksik | Doğru | Kabul: `kullan standart/json`, bağımlılık adını bildirge belirler; ayrı derlenen kütüphane bildirge ister; NFC, `/`, harfi harfine eşleşme, sembolik bağ kuralı |
| 7 | "Modülü değiştir, geri al" yetmez; genel örnekleme, arayüz uyumu, varsayılan açılımı o anki tablodan çözüyor | Doğru (`instantiate_*`, `uygula` arayüz araması, `expand_default`) | Kabul: her tanım sahibini taşır, çözüm bağlamı parametre (4.6, 4.11) |
| 8 | Dış ABI ve API parmak izi tanımsız | Doğru | Kısmen: kaynak uyumluluk tablosu (4.12) ve `entobi api` şimdi; ikili ABI ve parmak izi ELF prototipi ve 003 |

**2. tur** (`codex_oneri002_tur2.md`; soru `oneri002_tur2_soru.md`). #4'ün (skaler sabit) çözümüne Codex katılıyor.

| # | Eleştiri | Doğrulama | Karar |
|---|---|---|---|
| 1 | Rolü `açık` belirleyince görünürlük düzenlemesi rolü değiştiriyor: betikte bir fonksiyonu `açık` yapmak üstteki `yaz`ı D003'e çevirir; "yeni açık ad kırmaz" ile çelişir. Kaynakta `program`/`modül` olmalı | Doğru | Kısmen kabul: rol içerikten, ama `açık`tan değil **çalışan koddan** (4.5); programda `açık` U009 uyarısı. Ayrı satır reddedildi (bölüm 7); 3. turda sorulur |
| 2 | Kalıpta yalın yabancı durum Ö1'i deler (`a.Sonuç`/`b.Sonuç` ile `Başarılı(v)`) | Doğru | Kabul: başka modülün durumu her yerde nitelikli; kendi ve giriş durumları yalın; maliyet S-1'de |
| 3 | Göç 1. adımında "açık'sız dosyada her şey açık" ile kalıcı rol kuralı çelişiyor | Doğru | Kabul: üç satırlık geçiş tablosu (bölüm 5) |
| 4 | Sona varsayılanlı parametre eklemek fonksiyon değerini kırar | Doğru (fonksiyon tipleri rehber §2) | Kabul: 4.12 düzeltildi |
| 5 | T095 önerisinde `T?` yetmez, `= yok` gerekir | Doğru | Kabul |
| — | 1. adıma başlanabilir mi | Tek engel geçişteki rol tanımıydı | Bölüm 5 tablosuyla giderildi; 3. turda doğrulatılır |

**3. tur** (`codex_oneri002_tur3.md`; soru `oneri002_tur3_soru.md`). Codex: rolün çalışan koddan belirlenmesi 1. ve
2. tur itirazlarını kapatıyor.

| # | Eleştiri | Doğrulama | Karar |
|---|---|---|---|
| 6 | Rol çalışan koddan belirlenince gizli bir değişiklik (`sabit ÖNBELLEK = 1` → `[1]`) dosyayı programa çevirir, kullananlara D003 verir; "gizli değişiklik kırmaz" ile çelişir | Doğru (dizi sabiti bugünkü sözdizimi, `testler/moduller/sabitler.ent:4`) | Kabul. Hakem kararı: rolü `açık` belirler; açık ad + çalışan kod tek bir iki yerli tanı (D003), kütüphanenin kendi derlemesinde. 2. tur #1'in bedeli (betikte `açık` kodu hataya çevirir) bilerek kabul edildi: tanı yerel ve iki çıkış önerir; ayrı işaret satırı ikinci, çelişebilen bir işaret olurdu |

**4. tur** (kontrol, `codex_oneri002_tur4.md`; soru `oneri002_tur4_soru.md`). Codex: "en az bir `açık`" üye
bildirimlerini de kapsıyor görünüyor; gizli `yapı Ayar` içindeki `açık değer: tam` dosyayı kütüphane sayıp `yaz`ı
D003 yapardı. Doğru → kabul: rolü yalnız en dış düzey `açık` belirler, gizli tipteki `açık` üye U011. Codex: bu
düzeltmeyle 1. adıma başlanabilir. Hakem kararı: öneri kabul edildi, uygulamaya geçilir.

Üç tur sorunun üç yollu olduğunu gösterdi (rolü komut, çalışan kod ya da `açık` belirler); her yolun bedeli 4.5'te
yazılı. Seçilen yol, kullanan tarafı hiçbir gizli değişiklikten etkilemeyen tek yoldur.

Hakemin kendi turu (Codex'ten bağımsız, aynı gün): açık fonksiyonun varsayılanı gizli ada başvurunca ayrı derlemede
bağlanamaz → T095 (Swift kuralı); açık çeşide durum eklemek kırıcı → 4.12 ve S-8; büyük/küçük harf duyarsız dosya
sistemi → D006; hesaplanan sabit ihtiyacı → S-7.

## Kaynaklar
1. *The Go Programming Language Specification*: Import declarations ("It is illegal for a package to import itself,
   directly or indirectly"), Package initialization, Exported identifiers — https://go.dev/ref/spec
2. Rust Edition Guide, *Path and module system changes* (2018) —
   https://doc.rust-lang.org/edition-guide/rust-2018/path-changes.html
3. Zig belgesi: "Every Zig source file is implicitly a struct"; ad alanı düzeyi değişkenler "order-independent and
   lazily analyzed", ilk değer "implicitly comptime" — https://ziglang.org/documentation/master/
4. Go 1.4 sürüm notları, *Internal packages* — https://go.dev/doc/go1.4
5. Swift Evolution SE-0412, *Strict concurrency for global variables* (Swift 5.10; Swift 6 kipinde etkin) —
   https://github.com/swiftlang/swift-evolution/blob/main/proposals/0412-strict-concurrency-for-global-variables.md ;
   küresellerin tembel ve atomik kurulumu: https://www.jessesquires.com/blog/2020/07/16/swift-globals-and-static-members-are-atomic-and-lazily-computed/
6. Python 3.13, *What's New*, Improved error messages (standart modülle aynı adlı betik) —
   https://docs.python.org/3/whatsnew/3.13.html
7. Rust RFC 2603, *Symbol name mangling v0* (ASCII dışı adlar Punycode ile) —
   https://rust-lang.github.io/rfcs/2603-rust-symbol-name-mangling-v0.html
8. Gleam dil turu: modüller, `as`, nitelikli/niteliksiz içe alma, sabitler — https://tour.gleam.run/everything/
9. Swift derleyici testi: "… is internal and cannot be referenced from a default argument value" —
   https://github.com/swiftlang/swift/pull/10348/files (resmî kitapta bu tanı için sayfa bulunamadı; kural derleyici
   testinden ve SE-0193 tartışmasından)
10. Kotlin, *Keywords and operators*: soft keywords, modifier keywords ("can be used as identifiers in other
    contexts") — https://kotlinlang.org/docs/keyword-reference.html
