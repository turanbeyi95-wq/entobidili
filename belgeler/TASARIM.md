# Entobi Teknik Tasarım — v2 (Rust)

Tarih: 2026-10-30 · Önceki sürüm: `Entobi_Teknik_Tasarim_v1_1.docx` (Assembly + C planı)

Bu belge, Entobi'nin Rust ile sıfırdan yazılan uygulamasının mimarisini ve tasarım kararlarını
gerekçeleriyle anlatır. Kararların dayandığı araştırmalar `belgeler/arastirma/` içindedir:

- `turkce-dil-tasarimi.md` — Türkçe ve İngilizce dışı diller, Unicode/Türkçe tuzakları, anahtar kelime seçimi
- `sanal-makine-performansi.md` — yazmaç VM'leri, Rust'ta dağıtım, değer gösterimi, bellek yönetimi, ölçümler

---

## 0. Amaç ve çalışma ilkesi (31.10.2026, kullanıcı)

Entobi kalıcı bir eser olarak yapılıyor: insanlar bu dille her şeyi yapabilmeli (iş programından işletim sistemine).
Acele yok. Bunun sonuçları:
- **Doğruluk ve sağlamlık hızdan önce gelir.** Geri dönüşü zor kararlar (söz dizimi, bellek modeli, derleyici
  mimarisi) önce araştırılır, kaynağıyla `belgeler/arastirma/` altına yazılır, sonra uygulanır.
- **Temel önce, özellik sonra.** Kısa yoldan çalışan ama sonra sökülmesi gereken çözüm yerine uzun ömürlü olan seçilir.
- **"Her şey" dört ayaklıdır:** dil (iki kip, bölüm 11), standart kütüphane, araçlar (derleyici, biçimlendirici,
  dil sunucusu, paket yöneticisi, hata ayıklayıcı) ve Türkçe belgeler. Biri eksikse dil "her şeyi" yapamaz.
- **Kararlılık sözü (hedef):** 1.0'dan sonra yazılan Entobi programı sonraki sürümlerde de derlenir. Bunun için
  1.0'dan önce yazılı bir dil tanımı (spesifikasyon) hazırlanır; o zamana dek söz dizimi gerekirse değişebilir.
  Söz dizimi yazıldı: `DILBILGISI.md` (27.12); derleyiciyle aynı olduğu `sinav/deney/dilbilgisi.py` ile sınanır. Tip ve değer kurallarının tanımı duruyor.

### Tasarım tüzüğü (31.10.2026; kaynak: `belgeler/arastirma/diller-ve-ilkeler.md` bölüm 5)
Her dil kararı bu maddelere göre verilir; bir madde esnetilecekse gerekçesiyle buraya yazılır.
- **K1** Güvenli kodda tanımsız davranış yok.
- **K2** Gözcü değer yok (-1, boş metin "bulunamadı" anlamında kullanılmaz); "değer yok" yalnız `T?` ile.
- **K3** Programcı hatası (taşma, sınır, `yok` açma) panik olur, olağan `yakala` ile tutulamaz; kurtarılabilir hata
  imzada görünür ve çağrı yerinde işaretlenir. Hangisinin olduğuna API sözleşmesi karar verir (`d[i]` panik,
  `d.al(i)` `T?` döner). Ayrıntılı model: `belgeler/oneriler/001-hata-modeli.md` (panik dil içinden tutulmaz,
  yalıtım birimi biter).
- **K4** Aynı anlam için tek kanonik yol; seçenekler yalnız gerekçeli ve birbirine dönüştürülebilir.
- **K5** Örtük sayı dönüşümü yalnız kayıpsızsa.
- **K6** Taşma her profilde, her derlemede denetlenir; açıkça adlandırılmış sarmalı/doyumlu/taşıma bitli işlemler
  birinci sınıftır (güvensiz sayılmaz).
- **K7** Genel tiplerin kısıtları tanımda denetlenir (kullanım yerinde değil).
- **K8** Tek dil, tek anlam; "kip" yerine kabiliyet profilleri (`çekirdek`, `ayırmalı`, `uygulama`). Profil,
  izin verilen çalışma zamanı kabiliyetlerini sınırlar; çekirdek profilinde gizli bellek ayırma ve gizli çalışma
  zamanı yok.
- **K9** Çekirdek öğretici rehber 30 bin simgenin altında kalır (yapay zekâya tek seferde okutulabilir); şartname ise
  kısa değil eksiksiz olur.
- **K10** Her hata kod + konum + açıklama + makineyle uygulanabilir düzeltme taşır.
- **K11** Tek ve ayarsız biçimlendirici.
- **K12** Ad alanlı modüller; dışa açılan her şey açıkça işaretli. (Öneri 002 ile uygulandı: `modül.ad`, `açık`.)
- **K13** Bağımlılık edinmek ve derlemek kod çalıştırmaz; kilit dosyası ve özetle tekrarlanabilir.
- **K14** Edisyonlu evrim: derleyici desteklediği eski edisyonları derlemeyi sürdürür, otomatik göç aracı vardır;
  dosyanın sürümü ilk satırda yazılır (`entobi 1`), yazılmazsa 1'dir (öneri 037);
  kullanımdan kaldırma uyarı → hata → kaldırma sırası yalnız yeni edisyonda işler.
- **K15** Her dil değişikliği yazılı öneri ve testle gelir; deneysel özellik prototiplenebilir ama kararlı hale
  gelmeden şartname ve uygunluk testleri tamamlanır. 1.0'dan önce yazılı dil tanımı.
- **K16** Güvenli kodda veri yarışı yok.
- **K17** Aynı programın tanımlı davranışı VM, yerel derleme ve profiller arasında değişmez.
- **K18** Etkiler katmanlı görünür: hata ve `güvensiz` imzada/tipte; bellek ayırma, G/Ç ve askıya alma makinece
  sorgulanabilir sözleşmede; profil bunları denetler.

Bu tüzük 31.10.2026 tartışmasıyla güncellendi (Codex, Nemotron, Claude): `belgeler/arastirma/tartisma-2026-10-31.md`.
Kırıcı dil kararları numaralı yazılı önerilerle verilir: `belgeler/oneriler/NNN-ad.md` (sorun, ölçüt, emsal,
öneri, göç, reddedilenler, eleştiri turları, kabul ölçütü).

Sayı tipleri kararı (kullanıcı, 31.10): `ondalık` adı kalır (Türkçede 3,14'ün doğal adı; IEEE 754 ikili, hızlı,
yaklaşık). Kuruşu kuruşuna doğru hesap için ayrı, kesin bir **`para`** tipi vardır (27.12, öneri 036: `12.50<TL>`, içinde
kuruş sayısı). `para` ile `ondalık` arasında örtük dönüşüm olmaz (K5).

Kütüphane kararı (kullanıcı, 25.12.2026): Entobi'nin kütüphanesi kendisinindir ve Türkçedir. C kütüphanesi çağırma dile
eklenmez; gereken şey Entobi ile yazılır, işletim sistemiyle yalnız sistem çağrılarıyla konuşulur. Biçim ve protokol adları
(json, html, http) özgün adıyla kalır: başka programlarla aynı dosyayı ve bağlantıyı paylaşmanın koşuludur. Bedeli, her
parçayı bizim yazmamız ve doğruluğunu bizim kanıtlamamızdır; bu yüzden her modül olgun bir uygulamayla rastgele girdilerde
karşılaştırılır (karşılaştırılan araç yalnız sınamada kullanılır). Bugün `bağlantı`, `csv`, `desen`, `dosya`, `ekran`, `istek`, `json`, `özet`, `sayi`, `sıkıştırma`, `şifre`, `türkçe`, `veritabanı`, `web`, `zaman` var. Sıra:

| Sıra | Modül | İçerik | Hakem |
|---|---|---|---|
| 1 | dosya (öneri 010, uygulandı) | klasör gezme, yol, parça parça okuma ve yazma, konuma gitme | Python `os`, `pathlib` |
| 2 | desen (öneri 011, uygulandı) | metinde desenle arama ve değiştirme, Türk alfabesiyle | Python `re` |
| 3 | özet ve şifreleme (öneri 018, uygulandı) | SHA-256, HMAC, Argon2id, XChaCha20-Poly1305, güvenli rastgele | Python `hashlib`, RFC sınama değerleri |
| 4 | sıkıştırma (öneri 019, uygulandı) | DEFLATE, gzip, zip | Python `zlib` |
| 5 | bağlantı, istek (öneri 020, uygulandı) | ad çözme, HTTP isteği, güvenli bağlantı (TLS 1.3) | `openssl`, `curl` |
| 6 | veritabanı (öneri 021; yapıları saklar, öneri 022) | tek dosyada tablolar, yarıda kesilmeye dayanıklı yazma | bellekteki model, yazma anında kesme sınaması |

1. sıra öndedir, çünkü 4 ile 6 ona dayanır; 3, 5'ten önce gelir, çünkü güvenli bağlantı onunla kurulur. Her modül önce
yazılı öneriyle tasarlanır (K15).

## 1. Değişmeyen ilkeler (v1.1'den)

- Tam Türkçe: anahtar kelimeler, hata mesajları, standart kütüphane, belgeler.
- Statik tipler + tip çıkarımı; derleme anında hata.
- Kaynak → sözcükler → AST → anlam denetimi → bayt kodu → yazmaç tabanlı sanal makine.
- 32 bitlik komutlar, yazmaç tabanlı VM (v1.1 bölüm 4).
- Hata mesajı: tür, satır+sütun, açıklama, çözüm önerisi (v1.1 bölüm 2.4.2).
- Anahtar kelimeler ayrılmıştır, tırnak içi düz metindir (v1.1 bölüm 2.4). İstisna (öneri 002, 4.4): bildirim
  ön eki `açık` ve `kullan` satırındaki `olarak` bağlama duyarlıdır, başka yerde sıradan addır (Kotlin'in
  değiştirici kelimeleri gibi; `değişken açık = 0` serbest).
- Dosya uzantısı `.ent`.

## 2. v1.1'den farklar ve gerekçeleri

| Konu | v1.1 | v2 | Gerekçe |
|---|---|---|---|
| Uygulama dili | Assembly + C | Rust, **dış bağımlılık yok** | Bellek güvenliği, aynı hız sınıfı; kullanıcı kararı. Her altyapı depoda (Unicode/Türkçe kuralları, özet tablosu, hata gösterimi). |
| Koşullu döngü | `iken koşul` | `döngü koşul iken … son` | Türkçede "iken" koşuldan sonra gelir (Swidan & Hermans 2023, Hedy yerelleştirme çerçevesi; TİLK, Karamel aynı). |
| Dolaşma | `her x içinde liste` | `her x liste içinde … son` | "içinde" önündeki adı yönetir: "liste içinde" doğru, "içinde liste" ters. |
| C tarzı döngü | `döngü i = 0; i < 10; i += 1` | `her i 0..10 içinde` | Kullanıcı C kalıplarını istemedi; aralık hem okunur hem hızlı (sayaçlı komut). |
| Değer yok | `boş` | `yok` | "boş" = empty; "boş dizi" ile karışır. `boşMu()` boşluk için kaldı. |
| eşle kolları | `durum x -> …`, `varsayılan` | `x => …`, `yoksa => …` | "durum" iş kodunda çok yaygın değişken adı (sipariş durumu); ayrılmış kelime olmamalı. |
| Enum | — | `çeşit` | "seçenek" de yaygın ad; "çeşit" anlamca doğru ve nadir. |
| İçe alma | `içeAktar` | `kullan standart/json`, `kullan "yol/dosya"` | Kısa, tek kelime, büyük harf içermiyor. Biçim ve kurallar: öneri 002. |
| Sınıf / kalıtım | `sınıf`, `genişlet` | `yapı` + `arayüz` + `uygula` | Kalıtım yerine bileşim (Go SSS); daha basit ve hızlı yöntem çağrısı. |
| Bellek | Sahiplik + nesilli GC | Tutamaç tablosu + işaretle-süpür toplayıcı | Sahiplik sistemi betik dilinin rahatlığını bozar; toplayıcı döngüsel yapıları da toplar. Ölçüm: Rc'li değer gösterimine göre 1,45–1,6× hız. |
| Sayı tipleri | tam8…tam64, doğal…, ond32/64 | `tam` (64), `ondalık` (64) | Sade başlangıç; boyutlu tipler yol haritasında. |
| Hata kutusu | ╔═╗ çerçeveli | Rust/Elm biçimi (`-->`, `|`, `^^^`) | Uzun satırda ve geniş karakterde bozulmaz; kod parçası ve işaret gösterir; aynı dört öğeyi taşır. |
| `yaz` | ayrılmış kelime | yerleşik fonksiyon (gölgelenebilir) | Daha az anahtar kelime; Python gibi. Tip adları (`tam`, `metin`…) ayrılmış kaldı. |

Değiştirilmeyen öneriler: araştırma `fonksiyon` → `işlev`, `öz` → `kendi`, `devam` → `atla` ve
hata modeli için `Sonuç` tipini önerdi; bunlar kesin bulgu değildi ve v1.1 tercihleri korundu.

## 3. Derleme hattı ve modüller

```
kaynak (.ent)
  │ turkce::normalize   ayrışık Türkçe harfleri birleştirir (NFC alt kümesi)
  ▼
sozcuk.rs        sözcük ayrıştırıcı → simgeler (metin içi ifade, satır sonu kuralları)
  ▼
cozumleyici.rs   özyinelemeli iniş + öncelik tırmanışı → AST (agac.rs); hatada toparlanır
  ▼
denetci.rs       ad çözümü, tip çıkarımı, yok güvenliği, daraltma, eşle kapsayıcılığı → tipli IR (tip.rs)
  ▼
uretici.rs       tek geçişli yazmaç ataması → bayt kodu (komut.rs)
  ▼
vm.rs            yorumlayıcı + bellek.rs (yığın, çöp toplayıcı) + kutuphane/ (yerleşikler)

surucu.rs        dosya yükleme, kullan, hata gösterimi, kabuk ve test desteği
main.rs          komut satırı (entobi çalıştır / denetle / sök / kabuk)
hata.rs          konum, hata biçimi, benzer ad önerisi (Damerau-Levenshtein)
turkce.rs        Türkçe büyük/küçük harf, alfabe sıralaması, harf sadeleştirme
```

Her oturum önce **giriş modülünü** (`standart/giris.ent`: `Sonuç<T, H>`, `HataTürü`, `DosyaHatası`,
`SayıHatası`) derler; bu adlar her programda tanımlıdır, en düşük öncelikle (dosyanın kendi adı gölgeler).
**Modüller** (öneri 002): her dosyanın kendi ad tablosu var (`denetci.rs` `ModuleInfo`); başka modülün adı
`modül.ad` ile, yalnız `açık` adlar görünür. Şu anki modül, şu anki kaynaktan bulunur; başka modülün kodu
(genel örnek, varsayılan değer, alan varsayılanı) denetlenirken kaynak da onunkine çevrilir (hijyen). Sürücü
`kullan` yolunu proje kökünden çözer, döngüyü yükleme yığınıyla yakalar. Yerleşiklerin hata tipleri VM'e
kimlikle (`native_errors`) geçer; ağ yerleşikleri yalnız `standart/web` içinde görünür. Hata modeli (öneri 001) denetçide indirgenir: `dene` ve `yakala`, `Sonuç` üzerinde
`eşle` + erken `döndür` olur ve IR'de `EK::Seq` (önce deyimler, sonra değer) ile ifadenin içine yerleşir;
yeni bayt kodu komutu gerekmez. `panik` ve en dış düzeye ulaşan hata VM'de ayrı hatalardır (`Fault::Panic`,
`Fault::Unhandled`); eski `yakala` blokları bunları tutmaz.

## 4. Tip sistemi

- İlkel: `tam`, `ondalık`, `mantık`, `metin`, `yok`; bileşik: `dizi<T>`, `harita<A,D>`, `T?`, fonksiyon tipleri;
  kullanıcı: yapı, çeşit, arayüz.
- Çıkarım yerel ve yönlüdür: değişken tipi ilk değerden; boş dizi/harita ve `yok` için beklenen tip
  bağlamdan gelir (`değişken d: dizi<tam> = []`).
- Örtük dönüşüm yalnız genişletmedir: `tam → ondalık`, `T → T?`, yapı → uyguladığı arayüz. `tam → ondalık` saklarken değeri değiştirmez (sığmazsa panik); `tam` ile
  `ondalık` karşılaştırması kesindir, hesap yuvarlar (öneri 025).
- **Yok güvenliği** (Kotlin modeli): `T?` kontrol edilmeden `T` olarak kullanılamaz. Daraltma `eğer x != yok`,
  `ve`/`veya` zincirleri ve erken çıkış (`eğer x == yok ise döndür son`) ile çalışır. Fonksiyonlarda da kullanılan
  küresel bir değişken kontrol edilirken değeri bir kopyaya alınır; böylece araya giren bir çağrı onu `yok` yapsa
  bile güvenlik bozulmaz. Daraltılmış değişkene `yok` olabilen değer atanırsa daraltma düşer; akış duyarlıdır:
  `eğer` dalları birbirinden bağımsız denetlenir ve sonrasında yalnız fonksiyondan çıkmayan dalların durumu
  birleşir (`dur`/`devam`/`fırlat` çıkış sayılmaz, durumu döngüye ya da `yakala`ya taşır). Döngü gövdesi bir
  daraltmayı bozuyorsa geri dönüş kenarı yüzünden döngü o değişken baştan `T?` sayılarak yeniden denetlenir
  (sabit nokta; küme her turda küçülür). Kotlin'in akış analizi de aynı ilkeyle çalışır.
- **Kapsayıcılık**: çeşit üzerindeki `eşle` tüm durumları ele almalı; eksikler adıyla raporlanır.
- **Genel tipler** (tek biçimlileştirme, Rust/C++ yöntemi): `fonksiyon f<T>`, `yapı Yığın<T>`, `çeşit Sonuç<T>`.
  Tip argümanları çağrıdaki argümanlardan ve beklenen tipten çıkarılır; her farklı tip listesi için ayrı, tam tipli
  bir örnek üretilir. Böylece tipe özel hızlı komutlar genel kodda da kullanılır. Sonsuz örneklemeye karşı şablon
  başına 64 örnek sınırı vardır.
- **Dönüş denetimi**: değer döndüren fonksiyonun her yolu `döndür`/`fırlat` ile bitmeli.
- En dış düzeydeki bir değişken hiçbir fonksiyon gövdesinde geçmiyorsa ana programın yazmacında tutulur
  (küresel tabloya gitmez; daha hızlı ve daraltılabilir). Kütüphane modülünde değişken yoktur, en dış düzeyde
  yalnız skaler hazır değerli `sabit` bulunur (öneri 002, 4.5); bunlar küreseldir.

## 5. Bayt kodu ve sanal makine

### Komutlar
4 baytlık bir Rust `enum`'ıdır (`komut.rs`, boyutu birim testle sabitlenir). Elle bit çözme yoktur; derleyici atlama
tablosu üretir. Yazmaçlar çerçeve başına 0–255'tir.

Tip denetçisi tipe özel işlemi seçer, böylece VM çalışma anında tip sınamaz:
`AddI` / `AddF` / `Concat`, `LtI` / `LtF` / `LtS` (metinlerde Türk alfabesi sırası) gibi.

Hız için kullanılan birleşik komutlar (araştırma: Lua 5.4, wasmi; ölçümde en büyük tekil kazanç):
- **Karşılaştır-ve-atla**: `JLtI a b k` + `Jmp` aynı adımda uygulanır; küçük sabitle karşılaştırma tek komut
  (`JLtIK a 10`).
- **Anlık toplama**: `AddImm` (`i += 1`).
- **Sayaçlı döngü**: `ForPrep` / `ForLoop` (`her i a..b içinde` dizi oluşturmaz).
- **Dolaşma**: `IterArr`, `IterMap`, `IterStr`.
- **Biçimleme**: `Fmt` — metin içi ifadenin tüm parçaları ara nesne oluşturmadan tek tampona yazılır.
- `while` döngüleri testi sona alınmış biçimde derlenir; döngüde değişmeyen büyük sabitler döngü öncesi
  yazmaca alınır.

### Çağrılar
Tek bitişik yazmaç yığını vardır. Argümanlar ardışık yazmaçlara yazılır ve çağrılan çerçeve doğrudan oradan başlar
(kopyalama yok, Lua `OP_CALL` modeli). Çerçeve kayıtları önceden ayrılmış bir `Vec`'tedir; betik çağrısı Rust
özyinelemesine dönüşmez. Hedef fonksiyon derleme anında bilinir (`Call f`).

### Güvenlik değişmezleri (vm.rs'deki unsafe blokların dayanağı)
1. Yazmaç yığını VM ömrü boyunca yer değiştirmez; yalnız ham işaretçi üzerinden erişilir.
2. Her çerçeve için `taban + 256 ≤ yığın boyu`: u8 yazmaç sırası her zaman sınır içindedir.
3. Yüklenen her parçada atlama hedefleri, `Arg`/`Jmp` eşleşmeleri ve sabit sıraları `validate` ile denetlenir;
   böylece pc kod dışına çıkamaz.
Bellek nesnelerine erişim her zaman tutamaç doğrulamasıyla yapılır; tip denetçisinde bir hata olsa bile sonuç
tanımsız davranış değil, "iç hata" iletisiyle durmadır.

## 6. Bellek

- **Değer anlamı** (öneri 005; 22.12.2026'dan beri varsayılan): `dizi`, `harita`, `yapı` ve çeşit değerdir. Kopya noktası
  nesneye yapışkan "paylaşıldı" biti koyar, yazmadan önce paylaşılan nesne sığ kopyalanır; alt değerler de paylaşılmış
  sayılır. Yazılan değer yazılan yeri içeren bir kaptan geliyorsa (`k.d[0] = k`) değer yerden önce paylaşılır, yoksa kap
  kendini içerirdi. Rastgele sınama: `sinav/deney/deger_bulanik.py`. `ENTOBI_DEGER=0` eski başvuru anlamıdır, yalnız
  karşılaştırma içindir ve 1.0'dan önce kalkar.
- **Tutamaç**: üst 32 bit kuşak (≥1), alt 32 bit tablo sırası. Kuşak sayacı, serbest bırakılmış yuvaya işaret eden
  eski bir tutamacın yeni nesneye erişmesini engeller. `0` = `yok`.
- **İşaretle-süpür, tutucu tarama** (Boehm yöntemi): geçerli tutamaca benzeyen her 64 bit değer canlı sayılır. Tip
  haritası gerekmez, döngüsel yapılar toplanır. Yanlış pozitif yalnız bir nesnenin bir tur fazla yaşamasıdır.
- Toplama yalnız **güvenli noktalarda** tetiklenir: geri atlamalar, çağrılar, geri çağrı girişleri. Geri çağrı
  yapan yerleşikler ara sonuçlarını `temp_roots` ile korur.
- **Metinler** tek ayırmalıdır. Ekleme olunca paylaşılan, yalnız sona eklenebilen tampona geçer (Go dilim
  yöntemi): `s2 = s1 + x` tamponun sonu s1'in sonuysa yerinde ekler, s1 kendi uzunluğunu görmeye devam eder.
  Döngüde `s += x` doğrusal zamanda çalışır.
- **Haritalar** ekleme sırasını korur (Python gibi). Tam sayı anahtarları 0,1,2… sırasıyla gelirse
  **sıkışık mod**da tutulur: özet tablosu yoktur, anahtar doğrudan sıradır (PHP packed array, Lua dizi bölümü);
  sıra bozulunca kendiliğinden özet tablosuna geçer. Özet, her çalışmada değişen iki gizli sözcükle
  karılan çarpmadır: çakışan anahtarlar dışarıdan seçilemez (eski FxHash'te 40 bin kasıtlı anahtar 1,0 sn sürüyordu, şimdi 0,03).
  Silme boşluk bırakır; boşluklar yarıyı geçince **yeni anahtar eklenirken** yerinde sıkıştırılır (silmede değil:
  dolaşım sürerken silmek güvenli kalsın). `her` döngü başındaki değerde gezer: gövde haritaya yazarsa harita
  kopyalanır, dolaşma etkilenmez. Yalnız silinen ve bir daha eklenmeyen
  büyük haritada boşluklar kalır; CPython'da da öyledir.
- Sınama: `ENTOBI_GC_STRES=1` toplayıcıyı her güvenli noktada çalıştırır; test takımının tamamı bu kipte de geçer.

## 7. Hata mesajları

- Kodlu (`S` sözdizimi, `A` ad, `T` tip, `U` uyarı, `Ç`/çalışma), konumlu, kod parçalı, işaretli.
- Öneri kaynakları: benzer ad (harf takası dahil), Türkçe harfsiz yazım (`eger` → `eğer`), başka dillerden
  alışkanlık (`print` → `yaz(...)`, `null` → `yok`, `int` → `tam`), tip dönüşümü (`"5"` → `.tam()`).
- Çözümleyici kesin düzeltilebilen hatalarda (`eger`, koşulda `=`, `her i içinde liste`) doğru biçimle devam eder;
  zincirleme hata üretmez ve tip hataları da aynı seferde gösterilir.
- Çalışma hataları satırı ve çağrı yığınını gösterir.
- Mesajlarda Türkçe ünlü uyumu gerektiren eklerden kaçınılır ("'x' adlı değişken", "'x'e" değil).

## 8. Türkçe metin kuralları (`turkce.rs`)

- Büyük/küçük harf: `i ↔ İ`, `ı ↔ I` (Rust std bunu yapmaz: `'i'.to_uppercase()` = `I`).
- Sıralama: Türk alfabesi (CLDR tr kuralı: c<ç, g<ğ, ı<i, o<ö, s<ş, u<ü); önce harf, eşitlikte küçük harf önce.
- Kaynak metin ayrışık yazılmış Türkçe harflerden arındırılır (`c` + U+0327 → `ç`).

## 9. Ölçümler

Makine: i5-11400H, rustc 1.99.1, `cargo build --release` (lto=fat, codegen-units=1, panic=abort).
Komut: `python3 olcum/calistir.py 5` (en iyi süre, saniye; tüm çıktılar CPython ile birebir aynı).

| Ölçüm | Entobi | CPython 3.14 | Lua 5.5 | Python'a göre |
|---|---:|---:|---:|---:|
| fib(32) özyineleme | 0,072 | 0,192 | 0,110 | 2,7× |
| 30M `döngü … iken` | 0,130 | 1,288 | 0,217 | 9,9× |
| 10 × 1M dizi doldur + topla | 0,146 | 0,586 | 0,282 | 4,0× |
| 1M `s += "x"` + 200k metin içi ifade | 0,038 | 0,070 | 0,087 | 1,8× |
| 1M harita yaz/oku + 200k metin anahtarı | 0,039 | 0,171 | 0,037 | 4,4× |
| 3M yöntem çağrısı (ondalık alanlar) | 0,133 | 0,357 | 0,229 | 2,7× |
| 1M tam sayı sırala | 0,030 | 0,426 | 0,239 | 14× |

Başlangıç süresi ~1 ms. Ölçümler makine yüküne göre ±%10 oynar.

`panic=abort` bilinçli: `panic=unwind` ölçümde fib +%47, nesne +%50, döngü +%35 yavaştı (31.10). Bedeli: iç hata
olursa süreç hemen biter, tampon boşaltılamaz. Bu yüzden çıktı terminaldeyse her yazım hemen boşaltılır (C stdio'nun
satır tamponu gibi); dosyaya/boruya giden çıktı tamponlu kalır.

## 9a. Web sunucusu (`kutuphane/ag.rs` + `standart/web.ent`)

Amaç: Entobi programlarına tarayıcıdan kullanılan bir ekran vermek (yerel yönetim paneli, form, rapor).
İki katman (24.12.2026): altta yalnız bağlantı okuyup yazan küçük bir katman, üstünde HTTP/1.1 kurallarının, güvenliğin ve
kolaylıkların tamamını taşıyan, Entobi ile yazılmış `web` modülü. Önceden HTTP çözümlemesi Rust'taydı; yerel derleme aynı
kuralları ikinci kez (makine kodu üreten kodla) yazmayı gerektirecekti. Kurallar Entobi'ye taşınınca tek kaynak iki yolda da koşar.
Bedeli sanal makinede istek başına 88 → 121 µs; yerelde 54 µs (24.12, aynı makine).

Alt katmanın yerleşikleri yalnız `web` modülünün içinde görünür: `ağDinle(port)`, `ağPort(s)`, `ağBekle(s)` (sıradaki olay:
bağlantı × 8 + tür), `ağMetin(s, b)` (olayın metni), `ağGövde(s, b, boy, sürdür)`, `ağYanıtla(s, b, başlık, gövde)`, `ağBoy(m)`.
Olay türleri: başlık tamam, gövde tamam, başlık büyük, başlık gecikti, gövde gecikti, başlık UTF-8 değil, gövde UTF-8 değil, sunucu meşgul.

Kararlar:
- **Eşzamanlılık:** sanal makinede her bağlantı ayrı bir iş parçacığında okunur, tamamlanan başlık ya da gövde kanalla gelir;
  yerelde tek akış bütün bağlantıları `poll` ile bekler (`yerel/ag.rs`). Entobi kodu tek iş parçacığında, istekleri sırayla işler. Gerekçe: tarayıcılar veri
  göndermeyen ön bağlantılar açar; bağlantıyı okuyan tek iş parçacıklı sunucu bunlarda takılır (CPython
  `http.server` bu yüzden 3.7'de `ThreadingHTTPServer`'a geçti). Sanal makineyi çok iş parçacıklı yapmak
  (GC, yığın) gereksiz karmaşıklık olurdu; yerel panel için sıralı işleme yeterli ve yarışsız.
- **Yalnız 127.0.0.1.** Ağa açmak kimlik doğrulama ve HTTPS ister; ayrı karar.
- **DNS yeniden bağlama:** `Host` yerel ad değilse 403 (Vite, Jupyter aynı denetimi yapar).
- **CSRF:** güvenli olmayan yöntemlerde (POST…) `Origin` varsa `http://<Host>` ile aynı olmalı,
  `Sec-Fetch-Site: cross-site` reddedilir (OWASP CSRF Prevention Cheat Sheet, "Verifying Origin With Standard
  Headers" ve "Fetch Metadata"). Başlıksız istemciler (curl) kabul edilir: tarayıcı dışı istemci CSRF taşımaz.
- **Ayrıştırma (RFC 9112):** boşluklu başlık adı, katlanmış başlık, çift/çelişen `Content-Length`, birden çok
  `Host` 400; `Transfer-Encoding` 501 (gövde uzunluğu yalnız `Content-Length` ile; istek kaçakçılığı
  belirsizliği doğmaz). Satır sonu olarak tek LF kabul edilir (RFC 9112 §2.2 izin verir).
- **Yanıt:** her yanıt `Connection: close` (bağlantı yeniden kullanımı yok; yerelde gecikme farkı ihmal
  edilebilir, durum makinesi basit kalır). Varsayılan `X-Content-Type-Options: nosniff` ve `X-Frame-Options: DENY`.
  Yanıt başlığında satır sonu reddedilir, 500 gönderilir (başlık enjeksiyonu); `Content-Length`/`Connection` başlıklarını
  sunucu yazar.
- **Kapatma:** yanıttan sonra gönderim yönü kapatılır, istemcinin kapatması en çok 2 sn beklenir (RFC 9112 §9.6): okunmamış veri
  varken kapatılan bağlantıda işletim sistemi sıfırlama gönderir, büyük gövdeli isteğin 413 yanıtı istemciye ulaşmayabilirdi.
- **Panik:** işlenen isteğe 500 yazılır ve sunucu kapanır; panikleyen bir görevse de (süreç sürerken port açık kalmaz).
- **Sınırlar:** başlık bölümü 16 KiB (431; verinin kaç parçada geldiğinden bağımsız), gövde 1 MiB (413), 10 sn okuma/yazma, aynı anda en çok 64 okuyucu (503).
- `urlKodla` RFC 3986 ayrılmamış karakterleri korur, gerisini `%XX` yapar (Python `quote(s, safe='')`);
  `urlÇöz` form kodlamasını çözer (`+` boşluk; Python `unquote_plus`). İkisi 300 rastgele girdide Python ile aynı.

Doğrulama: `ag.rs` birim testleri (parça parça okuma, sınır), `tests/web.rs` (gerçek sunucu süreci, iki yolda; bozuk istek
tablosu, form, başlık enjeksiyonu, güvenlik redleri, ön bağlantı, görevde sunucu) ve `sinav/deney/web_bulanik.py`: rastgele, çoğu
bozuk istekler sunuculara yan yana gönderilir, yanıtlar bayt bayt aynı olmalı. Geçişte Rust'taki eski çözümleyiciyle
36 000 istekte fark 0 (bilinçli değişiklik: başlık sınırı kesinleşti). Bilinçli hata denemesi: 24 hatanın 20'si yakalandı, 2'si
gözlenebilir davranışı değiştirmiyor; yakalanmayan 2'si: gövdeden fazla gelen baytların kırpılması ve bağlantılar arasında sıra adaleti.

## 9b. Tarayıcı sürümü (`src/ortam.rs`, `src/tarayici.rs`, `tarayici/`)

Amaç: Entobi'yi kurmadan denetmek. `python3 tarayici/uret.py` tek bir HTML dosyası üretir (0,9 MB); dosya çift tıkla açılır, internete çıkmaz, program hiçbir yere gönderilmez.

- **Aynı derleyici ve sanal makine** `wasm32-unknown-unknown` için derlenir; ayrı bir uygulama yoktur. İşletim sisteminden istenen her şey (saat, uyuma, girdi, iş parçacığı,
  tanı yazma) `ortam.rs`den geçer: olağan hedefte standart kütüphane, tarayıcıda sayfanın verdiği işlevler. Yeni bir istek de oraya yazılır.
- **Görevler** tarayıcıda başlatıldıkları anda sonuna dek koşar. Görev kopya değerle çalıştığı için (öneri 007) sonuç aynıdır; yalnız görevle başlatanın çıktı sırası değişebilir.
- **Dosya ve ağ yoktur**: işlem, yakalanabilen "bu ortamda yok" hatasını verir. `oku()` sayfadaki girdi kutusunu satır satır okur.
- **Sınırlar daha dar**: görev yığını 8 MB (olağan 32), iç içe geri çağrı 200 (olağan 2000), çok derin iç içe ifade. Sınırı aşan program çökmez, panik iletisiyle biter.
- **Program ayrı bir işçide** koşar; sonsuz döngü `Durdur` ile işçi kapatılarak kesilir. Çıktı 40 ms'de bir birleştirilip gönderilir ve 400.000 harfte kesilir: durmadan yazan
  program sayfayı dondurmasın. Yazarken denetim ikinci işçidedir.
- **Doğruluk**: `tarayici/sina.mjs` depodaki programları iki sürümde koşup çıkış kodunu, çıktıyı ve tanıları karşılaştırır.
- **Hız**: ölçüm programlarında olağan sürümün 1,1–2 katı süre (`olcum/`daki 7 program); hepsinde CPython'dan hızlı.

## 10. Bilinen sınırlar ve yol haritası

Şimdilik yok / sınırlı:
- `harf` tipi.
- Eşzamansız programlama (`eşzamansız`/`bekle`). Eşzamanlı iş görevle yapılır (`başlat`, öneri 007).
- Ağdaki başka makinelere açık sunucu; başka veritabanı sunucularına bağlanma.
- Bayt kodunu dosyaya yazma (`.entb`) ve hazır derlenmiş paket (`.entk`).

Sıradaki adımlar: bölüm 11'deki yol haritası (A → E). Yanında küçük işler: ~~dil sunucusu~~ (öneri 040, 27.12), paket yöneticisi.

## 11. Hedef: genel amaçlı sistem dili (31.10.2026, kullanıcı kararı)

Entobi yalnız e-ticaret/iş betiği dili değil; Rust, C ve Python sınıfında genel amaçlı, hızlı ve sağlam bir dil
olacak. Ölçüt: **Entobi ile bir işletim sistemi çekirdeği yazılabilmeli.**

### Bugünkü yapı neden yetmez
1. **Sanal makinede çalışır.** Çekirdeğin altında sanal makine yoktur; kod doğrudan işlemci komutu olmalı.
2. **Çöp toplayıcı ve çalışma zamanı ister.** Çekirdekte bellek ayırıcıyı çekirdeğin kendisi yazar; arka planda
   duran bir toplayıcı olamaz (kesme anında duraklama kabul edilmez).
3. **Tipler yüksek düzeyli.** Bayt, 8/16/32 bit sayılar, işaretçi, bellekteki yerleşimi belli yapı yok; donanım
   kayıtları ve sayfa tabloları bunlarla yazılır.
4. **Donanıma erişim yok.** Belirli bellek adresine yazma, G/Ç portu, kesme işleyicisi, satır içi makine kodu.

### Mimari karar: tek dil, kabiliyet profilleri, kendi derleyici arka ucu
(31.10 tartışmasıyla güncellendi: aşağıdaki "uygulama kipi / sistem kipi" ifadeleri `uygulama` ve `çekirdek`/`ayırmalı`
profilleri olarak okunur, K8.)
- **Uygulama kipi** (bugünkü dil): çöp toplayıcı, güvenli varsayılanlar, hızlı yazım. Betik/kabuk için sanal makine
  kalır; ayrıca yerel koda derlenir.
- **Sistem kipi**: çöp toplayıcı ve çalışma zamanı yok; boyutlu tipler, işaretçi, `güvensiz` blok, açık bellek
  ayırıcı, işletim sistemi olmadan çalışan (freestanding) çıktı. Uygulama kipi kodu sistem kipindeki kodu
  çağırabilir, tersi çöp toplayıcılı nesneye dokunamaz.
- **Ortak ön uç**: sözcük ayırıcı, ayrıştırıcı ve tip denetçisi tek; Türkçe hata mesajları her iki kipte aynı.
- **Kendi x86-64 kod üreteci ve ELF yazıcısı** (LLVM, gcc, harici bağlayıcı yok). Go derleyicisi de kendi arka ucu
  ve bağlayıcısıyla gelir; "dış bağımlılık yok" ilkesiyle uyumlu tek yol bu.
  Değerlendirilip seçilmeyen: C'ye çevirip gcc ile derlemek (daha hızlı sonuç verirdi, ama Entobi'nin güvenlik
  garantileri C'nin tanımsız davranış kurallarına bağlanır, her makinede C derleyicisi gerekir); LLVM (dış
  bağımlılık, yüz MB'larca).
- **Bellek güvenliği, iki aşama**: önce Zig modeli (sınır ve taşma denetimi, açık ayırıcı, ham işaretçi yalnız
  `güvensiz` içinde, `ertele` ile temizlik); sonra araştırmaya bağlı olarak sahiplik/ödünç denetimi (Rust modeli).
  Doğrudan Rust modeliyle başlamak dili ve derleyiciyi aynı anda çok zorlaştırır.

### Yol haritası (her aşama kendi başına kullanılabilir sonuç verir)
**Sıra (31.10 tartışması, `arastirma/tartisma-2026-10-31.md`):** A'dan önce, yerel kod üretimini etkileyen anlam
kararları donar: hata modeli (öneri 001, uygulandı), modüller (öneri 002, uygulandı; sembol adı kodlaması ELF
prototipinde), değer tipi `yapı`
(yerleşim, ABI), eşzamanlılık deneyi. Ardından bu kararları sınayan küçük bir x86-64/ELF dikey prototipi, sonra A.
Gerekçe: bugünkü geçici anlamı yerel koda taşımak, sonra iki kez değiştirmek demektir (Codex ve Nemotron, 1. tur).
**Yerel derleme (`src/yerel/`; dikey örnek 22.12.2026, herkese açık komut 24.12.2026):** `entobi derle program.ent [-o çıktı]` libc'siz, küçük tek dosya üretir (x86-64 Linux; yalnız SSE2, yani her x86-64 işlemci; `--hedef arm64` ile ARMv8.0 ve sonrası, `oneriler/041-arm64.md`). `entobi program.ent` sanal makinede kalır: geliştirme döngüsü, kabuk ve `sına` onu kullanır, iki yol birbirinin doğruluk ölçütüdür. Çıktı adı seçimi ve koruma `surucu.rs` `build_file`: program (ELF) olmayan dosyanın üzerine yazılmaz (`go build` gibi), geçici dosyadan taşınır (çalışan program yeniden derlenebilir). Kapsam: `tam`, `ondalık`, `mantık`,
`metin`, `T?`, `çeşit` ve `eşle`, `yapı`, `dizi`, `değiştir`, fonksiyon ve yöntem, arayüz değeri, iki kanallı hata, `Hata` ve hata izi, `yaz`, `oku`, dosyalar ve `argümanlar`, saat ve rastgele sayı, web sunucusu, panik ve çağrı yığını. Bilinen Y001 reddi yok (24.12, aşağıda **Kapsam**); denetim yerinde durur, bilinmeyen bir yapı yanlış kod yerine Y001 verir.
Kanıtladığı kararlar:
- **Hata kanalı** ayrı yazmaçta (rdx), nesnesiz. Yığın taşması işlemci hatasına düşmeden sayaçla yakalanır. Sembol adı `dosya.fonksiyon`, UTF-8.
- **Yerleşim:** `yapı` yerinde durur; alanlar bildirim sırasıyla 8 baytlık sözcüklerdir. `dizi` üç sözcüktür: (adres, uzunluk, kapasite). Dizide dar sayılar ve `mantık` sıkışık durur (`mantık` bir bayt). Dar tipler (B) gelince
  alan hizası burada yeniden belirlenir.
- **Çağrı kuralı:** tek sözcüklü değer değeriyle, bileşik ve `değiştir` argümanı adresiyle geçer; bileşik sonuç çağıranın verdiği boş bölgeye kurulur (gizli son
  argüman). Okunur argüman çağrı sürerken değişebiliyorsa çağıran kopyasını verir (`erisim.rs` çözümlemesi).
- **Çöp toplayıcısız bellek:** dizi tamponunun tek sahibi vardır; kopya derin, bırakma yeri derleme anında bellidir. Dizi taşıyan bölge girişte sıfırlanır, üstüne
  yazılırken ve tek çıkışta bırakılır; dizide başvuru sayacı ve bırakma bayrağı yok (metin: aşağıda). Ayırıcı: 2'nin kuvveti sınıfları + boş listeler; 1 MB ve üstü doğrudan işletim sistemi.
  Bilinen bedel: blok yerine fonksiyon sonunda bırakılır.
- **Yalnız okunan yerel (27.12.2026, `erisim::Lends`):** `sabit y = tablo[k].alan` kopyalanmaz, `y` kaynağın yeridir; `tablo.al(k)`da yalnız dış sözcükler alınır (sahipsiz görünüm, bırakılmaz). Koşul: `y` yalnız kurulduğu blokta ve yalnız okunur;
  son okunduğu deyime kadar (o deyim dahil) kaynağın yolu ile örtüşen yazma, `değiştir` ve küresel kaynakta ona yazabilen ya da bilinmeyen çağrı yoktur. Ödünçten ödünç alınınca yol
  asıl köke açılır. Koşul tutmazsa eskisi gibi kopyalanır; sonuç hiçbir programda değişmez (`okuma_bulanik.py`). Dayandığı varsayım: küresele çağrı görünmeden yazan kod yoktur (görev
  değişebilen küresele dokunamaz). Kesme işleyicisi (öneri 016'nın devamı) gelince bu ve `erisim.rs`in öteki kuralları yeniden bakılır.
- **Sabit tablo (27.12.2026, `erisim::table_items`):** bütün öğeleri yazılı sayı ya da mantık olan ve yazılmayan adlı yerel (`sabit t = [1, 2, …]`) kurulmaz: öğeler programın
  içindedir (`Op::Items`), yerel sığası 0 olan görünümdür, bırakılmaz. Sanal makinede yüklemede bir kez kurulan, paylaşılmış işaretli dizidir (`Chunk::tables`). Boyu bilindiği için
  üst sınırı kanıtlanan sıra (`most`: maske, kaydırma, dar tip, toplam) denetlenmez. Adsız diziye uygulanmaz: `[3, 1].sil(0)` onu yerinde değiştirir (ilk yazımda
  `tip_bulanik.py` bunu çöküş olarak buldu). 256 öğeli tabloyla küçük girdide sanal makinede 9 kat, 2048 öğelide yerelde 30 KB daha küçük program.

- **Yazmaç ataması (A2, `yazmac.rs`):** canlılık çözümlemesi + doğrusal tarama (yer kalmayınca ağırlık / ömür oranı en küçük olan belleğe gider); adresi alınmayan yapı alanları da yazmaca girer.
  Yanlış atama programın sessizce yanlış sonuç vermesidir; bu yüzden sınamalarda her atamayı bağımsız bir denetçi (`atama_denetimi.rs`) doğrular: önceki ve sonraki kodu yan yana yürütür, her değerin durduğu yeri
  kendisi izler. Rastgele kurulan 6000 fonksiyonla da koşulur (`rastgele_atamalar`).
  Bloktan çıkmayan her değer önce kendi numarasına ayrılır, bloğun içindeki gereksiz kopyalar silinir. Dış ABI
  olmadığından paylaşım bize ait: 6 yazmacı çağrılan, 4'ünü çağıran korur. Sabite bölme çarpmayla yapılır (`idiv` yok). Bilinen bedel: birden çok blokta yaşayan değerin ömrü tek aralıktır
  (bölünmez), argümanlar yığından geçer, `değiştir` ile verilen yerel bellekte kalır. 1 MB'ı aşan dizi büyürken
  içerik kopyalanmaz, sayfaları taşınır (`mremap`).
- **Küçük fonksiyonun yerine yazılması (`yerine.rs`):** döngü içinde çağrılan, kendi döngüsü olmayan, en çok 40 komutluk fonksiyonun ara kodu çağrının yerine konur (döngü dışında sınır 12). Ardından
  çerçevedeki yeri belli adresten okuma ve yazma yuvanın kendisine çevrilir; böylece `öz.x` çağıranın yazmacında durabilir ve çağrısı kalmayan döngünün hızlı kopyası çıkabilir. Panik satırı ve çağrı yığını
  değişmez: açılan komutun satır numarasının yerinde hangi çağrılardan gelindiğini söyleyen kayıt vardır. Özyinelemeden ulaşılan fonksiyonun içinde hiçbir şey açılmaz, içinden özyinelemeye girilen fonksiyon da açılmaz: derinlik sınırı aynı yerde dolar.
  Ölçüm (saniye, önce → sonra): vektör yöntemleriyle yörünge hesabı 0,551 → 0,338 (C, `gcc -O2`: 0,35); `ızgara.al(i, j)` 0,044 → 0,020 (elle yazılmışı 0,020); `olcum/nesne.ent` 0,011 → 0,004.
  Kod boyu 216 programda toplam %1,2 büyüdü. Sınaması `tests/yerine.rs` ve `yerel_bulanik.py`.
- **Döngünün hızlı kopyası (`dongu.rs`):** en içteki sayaçlı döngüde (`her i a..b`, `her i a..=b`, artışı sonda olan `döngü i < b iken`) her tur yinelenen işler (dizi başlığını okumak, `i * n + j`de taşma, sınır denetimi) döngüden önce bir kez yapılır; bütün turlar için
  tutuyorsa denetimsiz kopya, tutmuyorsa özgün döngü koşar. Panik, iletisi ve sırası değişmez, çünkü panik verecek her durumda özgün döngüdeyiz. Dayanaklar dosyanın başındadır. Gövdesinde açılmamış çağrı, `ekle` ya da `yaz`
  olan döngü kopyalanmaz. Ölçüm (saniye, önce → sonra; C: `gcc -O2`, vektörsüz): 500×500 matris ayrıştırma 0,083 → 0,021 (C 0,020); 300×300 matris çarpımı 0,060 → 0,014; 400×400 ısı denklemi 0,095 → 0,026
  (C 0,015). Sınaması `dongu_bulanik.py`; hızın bozulmadığını `tests/dongu.rs` sınar (kopyada kalan denetim sayısı).
- **Yinelenen işin silinmesi (`tekrar.rs`):** aynı değerlerle yapılmış hesap, sınır denetimi ve dizi başlığı okuması ikinci kez yapılmaz (`d[i] = d[i] + 1` tek denetim).
  Bilgi, işleneni yazılınca, belleğe yeri belirsiz bir yazmada, çağrıda ve geriden atlanan etikette unutulur; dayanaklar dosyanın başında. Döngünün hızlı kopyasından sonra, bütün
  fonksiyonlarda koşar. Ölçüm (`olcum/rust`, Rust'a oran): beş cisim 1,59 → 1,26; permütasyon 1,77 → 1,63 (küçük kopyanın `rep movs` yerine döngüyle yapılmasıyla birlikte).
- **Metinden sayı (`sayi.rs`):** sonuç en yakın ondalıktır (Python ile aynı). İlk 19 basamak ve 10'un kuvveti çizelgesiyle tek çarpma dar bir aralık verir; iki ucu
  aynı sayıya yuvarlanmıyorsa (yaklaşık %1) bütün basamaklar orta noktayla büyük tam sayı olarak karşılaştırılır. Denetim: `sinav/deney/sayi_oku.py`.
- **Dizi yöntemleri (`dizi.rs`):** `sırala` sayıda bayt bayt dağıtır (yalnız öğeler arasında değişen baytlar; süre girdinin sırasından bağımsız, kötü girdi
  yok), 48 öğeye kadar ekler; metinde kararlı birleştirme. `a + b` ve `ekleHepsi` sağ tarafın öğelerini kopyalamadan taşır. `d.al(i) ?? x` ara `T?` kurmaz.
- **Fonksiyon değeri (`fonksiyon.rs`):** tek sözcüklük, sayaçlı tutamaç: `[sayaç][kod adresi][tanım][yakalananlar]`. Yakalanan değer değişmediği için
  blok kopyalanmaz, paylaşılır; yakalamayan fonksiyon programın içinde sabit bloktur, yer ayırmaz. Çağrı kuralı olağan fonksiyonunkidir, bloğun
  adresi gizli son argümandır: adlandırılmış fonksiyon da ara kod gerekmeden değer olur. Yerinde yazılan geri çağrı doğrudan çağrılır.
  Geri çağrı gezilen diziye yazabiliyorsa gezinti giriş anındaki kopyayladır. Ölçütlü `sırala` karşılaştırmaları tercümanla aynı sırada yapar.
  Tercümandan bilinen tek ayrılık: geri çağrı içinden özyineleme sınırı 2 000 değil, olağan çağrı sınırıdır (200 000).
- **Harita (`harita.rs`):** tek sözcük (0 = boş, bellek ayrılmamış); gövdede girişler ekleme sırasında durur, metin anahtarlı ya da sırası bozulmuş haritada
  yanında özet tablosu vardır (göz = özetin üst yarısı + giriş sırası; doğrusal yoklama, doluluk en çok yarı). Silme giriş yerini boşaltır, gövde dolunca yarısı
  boşsa sıkıştırılır, değilse büyür. `h.al(k) ?? x` ara `T?` kurmaz. Özetin gizli tohumu her çalışmada `getrandom`dan gelir.
- **`T?` ve alanlı çeşit (`cesit.rs`):** yerinde durur: `T?` = [var mı][T], çeşit = [durum][en büyük durumun alanları]; `metin?` işaret sözcüğü istemez.
  Yalnız kendini içeren tip kutudadır (tek sözcük, `[sayaç][değer]` bloğunun adresi; `yok` ve alansız durum blok istemez). Döngü `T?`de değil çeşitte
  kesilir. Kutu paylaşılır, yazma önce tekilleştirir. `eşle` ve `?.` kaynağı değişmiyorsa kopyalamaz. Uzun bağlı listede bırakma ve eşitlik yığını
  derinleştirmez. Bilinen sınır: kendine son alan dışından bağlanan ya da birkaç tip üzerinden dönen çok derin yapıda (on binlerce kat) eşitlik, gösterim
  ve bırakma özyinelemelidir; sanal makinede eşitliğin böyle bir sınırı yoktur. Ölçüm: ağaç 0,31 → 0,06 sn, 20 milyon `T?`/çeşit işlemi 0,57 → 0,06 sn.
- **Ondalık (`ondalik.rs`):** yalnız SSE2; aşağı ve yukarı yuvarlama kesip geri çevirir, yanlış yanda kaldıysa bir düzeltir (`roundsd` SSE4.1 isterdi, üstelik yavaştı: `olcum/kiyas.py` 2 kat); ayrı yazmaç sınıfı (xmm), 6'sını çağrılan korur. Kalan x87 `fprem` ile
  kesindir. Yazım Schubfach (en kısa doğru gösterim), 10 KB çizelge yalnız ondalık yazan programa girer; 100 bin zor sayıda Python `repr` ile aynı.
- **Sayı biçimleri (`bicim.rs`):** `biçimle` ve `yerelBiçim` kesin tam sayı aritmetiğiyle yazar (iki sözcük, çok büyük değerde 10^9 tabanlı parçalar);
  yarım sıfırdan uzağa. Rastgele değerlerde Python `decimal` ile aynı.

- **Girdi (`girdi.rs`):** `oku` 64 KB'lık tampondan sözcük sözcük satır sonu arar; satır sığmazsa tampon başa kaydırılır, sonra iki kat büyür. Bekleyen
  çıktı yalnız `read` çağrısından hemen önce yazılır. ASCII dışı baytı olan satırda UTF-8 denetlenir. Geçersiz satır iki yolda da paniktir: eskiden `yok`
  dönüyor, döngü girdi bitti sanıp kalan satırları sessizce atlıyordu.
- **Dosyalar (`dosya.rs`):** doğrudan sistem çağrısı. Metnin sonundaki sıfır sözcük sayesinde yol kopyalanmadan verilir; içinde sıfır bayt olan yol baştan
  reddedilir. İşletim sistemi hata kodlarının Türkçe metni derleme anında sanal makinenin işlevinden (`io_hata`) alınır, iki yolda ayrı liste yoktur.
  `dosyaYazGüvenli`: geçici dosya, `fsync`, yeniden adlandırma, klasör `fsync`. Geçersiz UTF-8 komut satırı argümanı iki yolda da `argümanlar()` anında paniktir.
- **Saat ve rastgele sayı (`saat.rs`):** üreteç sanal makineninkidir (xorshift64*), tohum program başında `getrandom`dan. `rastgele(alt, üst)` iki yolda da yansızdır:
  aralığa yetecek kadar üst bit alınır, sığmayan yeniden çekilir (eskiden kalan işlemiyle: çok geniş aralıkta üst üçte birin payı 1/3 yerine 1/4 oluyordu).
- **Metin (`metin.rs`):** tek sözcüklük tutamaç, `[sayaç ve harf sayısı][boy][baytlar]`. Dizinin tersine paylaşılır: metin değişmez olduğundan paylaşım görünmez, kopya baytları
  değil sayacı ilgilendirir; sayaç 0 programın içindeki sabit metindir. `s += x` (yerel, küresel, alan) tek tutanı olan metni yerinde uzatır; kapasite saklanmaz, boydan
  bulunur, büyüme doğrusaldır. İşlenenler ödünçtür: argüman sayaca dokunmadan geçer. Yapı ve dizinin metne çevrilmesi tip başına üretilen yordamla yapılır.
- **Metin yöntemleri (`yontem.rs`):** harf sayısı sayaç sözcüğünün alt yarısında saklanır, ilk `uzunluk()` sayar. `s[i]` ve `parça` yalnız ASCII metinde doğrudan
  adreslenir, ötekinde son okunan harfin yerini tutan tek imleçten sürer (ileri gidiş doğrusal, geri gidiş baştan). Harf çizelgeleri `turkce.rs`ten derleme anında
  üretilir ve yalnız kullanan programa girer; sanal makineyle bütün Unicode harflerinde aynıdır. Bilinen bedel: arama sözcük sözcüktür (sanal makinedeki SIMD
  aramadan ~7 kat yavaş) ve yinelemeli desende en kötü durumu çarpımsaldır.
  Metinde bilinen bedel: geçici metin deyim sonunda değil fonksiyon sonunda bırakılır; `d[i] += x` yerinde uzamaz. Sayaç atomik değildir; görev sınırında paylaşım kesilir (Görevler).
- **Görevler (`gorev.rs`):** her görev bir işletim sistemi iş parçacığıdır (`clone`, bekleme `futex`; libc yok). Programın bütün durumu (tampon,
  ayırıcı, izler, küreseller) iş parçacığı başınadır ve `fs` tabanıyla erişilir; görev kullanmayan programın makine kodu değişmez. Sayaçlar atomik
  değildir: bir metin ya da kutu aynı anda tek iş parçacığından ulaşılır. Başlatan, argümanları **yalıtır**: tek sahipli dizi, harita, metin ve kutu
  kopyalanmadan geçer, yalnız paylaşılan parçanın kopyası çıkar (paylaşılan dal bir kez; uzun liste özyinelemesiz). Sonuç kopyalanmaz, görev bitince
  başlatanındır. Boş parçalar görev sınırlarında ortak depoya verilir: "görev kurar, başlatan bırakır" döngüsünde bellek sabit kalır. Görevin çıktısı ve
  panik iletisi bellekte birikir, bekleyene geçer. Ölçüm (24.12): boş görev 12 µs (sanal makine 27 µs), dört çekirdekte `fib` 3,9 kat, 40 000 görevde
  bellek 12 MB. Görev testlerinin gücü bilinçli hatayla ölçüldü: 12/12 yakalandı. Bilinen bedel: görev başına sanal adres alanı ana yığın kadardır
  (dokunulmayan sayfa bellek tutmaz); biten görevin bölgesi program sonuna dek yeniden kullanım için durur.
- **Kapsam (`sinav/deney/tip_bulanik.py`, 24.12):** ret yerlerini tek tek okumak yerine her tipten ifadeyi her konuma koyan kısa programlar üretilir;
  denetçinin kabul ettiği her program yerelde derlenmeli ve aynı sonucu vermelidir. İlk koşularda 6000 programın 646'sı Y001 aldı, 12'si derleyiciyi çökertti;
  düzeltmelerden sonra sekiz ayrı tohumla 64 000 programda ret ve fark 0 (beşte biri denetçinin reddi, atlanır). Bulguların çoğu yerelde değil, ortak kısımdaydı ve sanal makinede sessizce yanlış
  sonuç veriyordu: (1) `öz`ü bütünüyle değiştiren yöntemin (`koy(değiştir öz, …)`, `değiştir k = öz`) değişikliği kayboluyordu; artık böyle yöntemler
  çözümlemeyle bulunur (`erisim::replaces_self`) ve alıcı `değiştir` argümanı gibi geri yazılır, ötekilerde ödünç tutamaç sürer; (2) daraltılmış
  `tam?` yerini `değiştir` ile verince yazılan değer kayboluyordu; (3) `[[], [1]]` öğe tipini ilk öğeden alıyordu, şimdi öğelerin ortak tipi alınır
  (`join_types`) ve tipi hiç belli olmayan değer hatadır (T003, T070); (4) genel fonksiyon çağrısında `değiştir` kuralları (T096–T102, T026)
  denetlenmiyordu; (5) kendini doğrudan içeren yapı artık T111. Durum alanı erişimi (`VariantField`) durum numarasını taşır.
- **Toplam ve ortalama (`src/matematik/toplam.rs`, öneri 026, 027):** gerçek değere en yakın ondalık, öğelerin sırasından bağımsız. Hızlı aşama toplamın kesin
  kalanlarını da toplar ve hata payını bilir; pay sonucu değiştirebiliyorsa 2.176 bitlik tam sayıda kesin toplanır. Bedel (27.12, öğe başına, yerel): düz toplama 1,0 → 1,5 ns;
  birbirini götüren öğelerde 5,6 ns. Sınama: `sinav/deney/toplam_bulanik.py`.
- **Matematik (`src/matematik/`, `yerel/matematik.rs`):** `sin`, `cos`, `tan`, `log` ve ondalık `üs` doğru yuvarlanır: sonuç gerçek değere en yakın
  ondalık, tam ortada çift olandır. Kural hesap yolundan bağımsız olduğu için her makinede, her gerçekleştirmede aynı biti verir (işletim sistemi
  kütüphaneleri bunu güvence etmez). Tek kaynak, soyut işlemlerle (`Mat`): sanal makine doğrudan koşar, yerel derleme ondan ara kod üretir. İki aşama:
  çift ondalıkla (h + l) hızlı hesap; hata payı yuvarlamayı değiştirebiliyorsa (~1/1000) 288 kesir bitli hesap, sonucun iki komşunun ortasının hangi
  yanında olduğunu söyler. Bedel (24.12, çağrı başına, işletim sistemi kütüphanesi → biz; sanal makine): `sin` 17 → 45 ns, `log` 13 → 37 ns, `tan`
  19 → 65 ns, `üs` 21 → 90 ns. Sınama: `sinav/deney/matematik_bulanik.py` (hakem MPFR) ve hızlı hesabın gerçek hatasını payıyla karşılaştıran
  birim testi (en çok %48).
- **Web sunucusu ve adres kodlaması (`ag.rs`):** §9a'daki alt katmanın sistem çağrılarıyla karşılığı; sınırlar, olay türleri ve sabit metinler
  `kutuphane/ag.rs`ten alınır. Sunucu numarası, sunucunun bellek bölgesinin adresidir (65 bağlantı yeri, başlık tamponları); sunucular ayırıcıdan
  bağımsızdır ve başlatan akışa aittir. 10 000 istekten sonra bellek 368 KB (sanal makine 50 MB).
- **Çalışma anı dışlayıcılığı (`odunc.rs`):** hangi çağrının işaretleneceğini, hangi erişimin denetleneceğini sanal makineyle ortak çözümleme
  (`erisim::loans`) söyler. Ödünç verilebilen her küresel yerin sabit bir sözcüğü vardır; çağrıdan önce açılır, dönüşte (hata yolunda da) eski hâline
  gelir, erişim o sözcüğe bakar. Ödünç vermeyen programda ne bölge ne denetim vardır. Sınama: `sinav/deney/odunc_bulanik.py` kuralı Python'da
  bağımsız modeller, çözümlemenin atladığı çağrıyı da yakalar (24.12: bilinçli hata 9/9).
- **Arayüz değeri ve `Hata` (`arayuz.rs`):** `[sayaç][tip kodu][değer]` kutusu; paylaşılır, yazılmadan önce ayrılır. Programın bütün tipleri derlemede bilindiğinden
  yöntem çağrısı tablo değil, uygulayan tiplerin kodlarıyla karşılaştırma ve doğrudan çağrıdır. Uzun kutu zinciri özyinelemesiz bırakılır.
- **Hata izi:** hata olabilen tipin son sözcüğü iz numarasıdır (0: iz yok). İzler sabit alandadır: en çok 16 iz, iz başına 64 satır; yer kalmayınca en uzun süredir
  dokunulmayan atılır. İz değere değil oluşuma bağlıdır: aynı hata değerinin ikinci fırlatılışı ilkinin izini, elle kurulan hatanın iletilmesi saklanan değeri değiştirmez.
- **Yarıda kalan kurma:** içinde `dene` ya da `yakala` olan ifade önce geçici yere kurulur; yoksa erken dönüş çağıranın yerinde yarım değer bırakırdı.

Ölçüm (işlemci süresi, sanal makineye göre): fib(32) 5,9×, 100M döngü 6,4×, dizi 5,7×, 1 milyon öğe hızlı sıralama 3,8×, yapı yöntemi 5,7×, ondalık (mandelbrot) 8,1×, 5 cisim 9,3×, 4 milyon metin ekleme ve 1 milyon metin içi ifade 2,4×. gcc -O2'nin C'sine göre süre:
fib 2,6 kat, döngü 2,8 kat, sıralama 1,5 kat, mandelbrot 1,0 kat, 5 cisim 3,0 kat, metin 1,3 kat (hedef: 2–3 kat; Entobi'de taşma ve sınır denetimi açık). Rastgele programlarda (yarısı yapı ve dizi) çıktı, ileti, çağrı yığını ve
çıkış kodu sanal makineyle aynı, sızıntı 0 (K17).
- **A. Yerel derleme (tamam, 24.12.2026)**: `entobi derle program.ent` → tek çalıştırılabilir dosya (bugünkü dilin tamamı, çöp toplayıcısız).
  Hedef: Python'dan 10–50×, C'nin 2–3 katı içinde.
- **B. Düşük düzey tipler**: `tam8…tam64`, `doğal8…doğal64`, `bayt`, işaretçi, yerleşimi belli yapı, dilim;
  `güvensiz` blok. Tasarım: `belgeler/oneriler/009-dusuk-duzey-tipler.md` (dört adım).
  Adım 1 (dar sayılar, bit işlemleri, `dizi<bayt>`, ikili dosya), adım 2 (`bitler`, `dizi<T, N>`, `yerleşim`: baytlardaki yeri belli yapı)
  ve adım 3 (`dilim<T>`: dizinin kopyalanmadan verilen parçası) uygulandı, 25.12.2026. Adım 4'ün ilk parçası da
  (`güvensiz "gerekçe"`, `bellek<T>`: adresteki belleği dilim olarak vermek) ve `aygıt<T>` (donanım kayıtları) aynı gün uygulandı: B aşaması tamamlandı.
- **C. Sistem kipi**: ayırıcı arayüzü, işletim sistemsiz çıktı, ayrıcalıklı komutlar, kesme işleyicisi (çöp toplayıcısız derleme A'da tamamlandı).
  C kütüphanelerine bağlanma yoktur (kütüphane kararı, tasarım tüzüğünün altında).
  İşletim sistemsiz çıktı (`entobi derle --çekirdek`, `src/yerel/cekirdek.rs`) ve giriş/çıkış kapıları 26.12.2026'da uygulandı: `belgeler/oneriler/016-cekirdek.md`.
  Kalan: programın verdiği ayırıcı, kesme işleyicisi, bellek ayırmanın hata olduğu `çekirdek` profili.
- **D. Örnek çekirdek**: önyükleyiciyle (Multiboot2/Limine) açılan, ekrana yazan, kesme ve sayfa tablosu kuran,
  QEMU'da otomatik test edilen küçük çekirdek. Dilin ölçütü budur.
  İlk adım (26.12.2026): açılır, ekrana Türkçe yazar (`standart/ekran.ent`), panikte ve işlemci hatasında iletiyle durur; örnek `ornekler/cekirdek/merhaba.ent`. Kalan: kesmeler, klavye, sayfa tablosu.
- **E. Kendi kendini derleme**: Entobi derleyicisinin Entobi ile yazılması (olgunluk kanıtı).
  İlk adım (28.12.2026): sözcükleyici, `ornekler/derleyici/sozcuk.ent`. Çıktısı Rust'takiyle bayt bayt aynı (`sinav/deney/sozcuk_bulanik.py`). Taşıma ölçütü: derlenmiş hâli Rust'tan
  en çok 5 kat yavaş; aşarsa taşıma durur, önce dilin eksiği giderilir. İlk ölçüm 6,7 kattı, gösterdiği üç israf (`eşle`nin sırayla denenen kolları, alansız duruma yapılan bırakma çağrısı,
  kolların ayrı ayrı geçici yeri) giderilince 3,2.

Gerçekçi ölçek: A haftalar–aylar, tamamı aylar–yıllar (Rust 1.0 ~9, Zig ~10 yıl sürdü; burada hedef "küçük ama
gerçek çekirdek"). Dil çekirdek yazmayı **mümkün** kılar; sürücüleri, dosya sistemi ve ağıyla kullanılır bir
işletim sistemi ise dilden bağımsız, ayrı ve çok büyük bir projedir.

İş dünyası işleri (ağ istemcisi, HTTPS) bu yolun dışında kalmaz: TLS sistem kipiyle Entobi'de yazılabilir hale gelir.
