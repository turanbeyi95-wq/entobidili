# Öneri 007 — Eşzamanlılık: yalıtılmış, yapılandırılmış görevler

Durum: **kabul edildi, uygulandı** (22.12.2026; aşama 1, 4 eleştiri turu) (22.12.2026) · Dayanak: tüzük K1, K3, K4, K8, K16, K17, K18; tartışma S4; araştırma
`belgeler/arastirma/eszamanlilik.md` · Bağımlı: öneri 001 (hata), 005 (değer anlamı). Numara 006 `Paylaşılan<T>` ve `çekirdek`
sahiplik modeline ayrılmıştır.

## 1. Bugün ne var, sorun ne

Entobi programı tek iş yapar. İki dosyayı aynı anda okumak, bir hesabı çekirdeklere bölmek yazılamaz (süre sınırı bu önerinin dışındadır, 3.5).
Yerel derleme (TASARIM §11 A) çağrı kuralını donduracağı için anlam ondan önce belirlenmelidir.

## 2. Ölçütler

1. Güvenli kodda veri yarışı yazılamaz (K16); kullanıcının öğreneceği tek ek tip kuralı aktarılabilirliktir ve yalnız `başlat`ta karşısına çıkar.
2. Görev kullanmayan program değişmez: yeni hata, işaret, bedel yok (Swift 6 dersi).
3. Görev başlatanından uzun yaşayamaz; hatası sessizce kaybolamaz.
4. Yan etkisi olmayan görevlerin sonucu zamanlamadan ve çekirdek sayısından bağımsızdır (K17).
5. Sonradan hafif görev ya da yerel derleme gelince programın anlamı değişmez.

## 3. Öneri

### 3.1 `başlat`: görev bulunduğu bloğa aittir

```
fonksiyon ikiyeBöl(d: dizi<tam>) -> tam
    değişken orta = d.uzunluk() / 2
    değişken a = başlat topla(d.dilim(0, orta))
    değişken b = başlat topla(d.dilim(orta, d.uzunluk()))
    döndür a.sonuç() + b.sonuç()
son
```

- `değişken g = başlat f(x)` adlandırılmış bir fonksiyonun (modül fonksiyonu ve yöntem dahil) çağrısını görev olarak başlatır. Başka yerde (`yaz(başlat f())`, atama) yazılamaz.
- `g.sonuç()` görevi bekler, değerini verir; yinelenebilir. `g` ile yapılabilen tek şey budur: atanamaz, argüman olamaz, kaba
  konamaz, kapanışa yakalanamaz. Bu yüzden yazılabilen bir `Görev` tipi yoktur.
- `g` yalnız tanımlandığı gövdede kullanılır: en dış düzeyde tanımlanmış olsa da başka fonksiyondan erişilemez. Etkileşimli kabukta blok,
  girilen tek deyimdir; bu yüzden kabuğun en dış düzeyinde `başlat` yazılamaz.
- Görev, tanımlandığı bloktan uzun yaşamaz. Bloktan her çıkışta (olağan son, `döndür`, `fırlat`, `dene`, `dur`, `devam`) süren görev **beklenir**;
  iptal edilmez (3.5). `döndür x`te önce x hesaplanır.
- `başlat` bağlama duyarlıdır (`açık` gibi); bu adda fonksiyonu olan programlar bozulmaz.

Sayısı çalışma anında belli olan işler (`dosyalar.birlikteDönüştür(boyuÖlç)`) bu önerinin **dışındadır**; `dönüştür` ile aynı değeri veren yerleşik ayrı
öneriyle, kendi denemesi ve ölçümüyle gelir. O güne dek iş, sabit sayıda parçaya bölünerek yazılır.

### 3.2 Yalıtım

Her görevin kendi belleği vardır. Argüman ve sonuç değer olarak taşınır.

- **Aktarılabilir tipler:** ilkel tipler, `metin` ve aktarılabilir tiplerden kurulan `dizi`, `harita`, yapı, çeşit, `T?`. Fonksiyon tipi, arayüz tipi ve
  `Paylaşılan<T>` aktarılamaz: içlerinde ne olduğu tipten görünmez. Kural argümana, sonuç tipine ve hata tipi `H`ye uygulanır. Yapı alanı üzerinden de aktarılamaz; tanı alan yolunu gösterir.
- Genel `Hata` sarılan asıl değeri tipinde göstermez. Bu yüzden görevden ulaşılan kodda `Hata`ya sarılan her tipin aktarılabilirliği **sarma
  yerinde** denetlenir. Denemede `fırlatır Hata` fonksiyon başlatılamaz.
- Genel (generic) fonksiyonda aktarılabilirlik somut tiple örneklenince denetlenir. 25.12.2026'dan beri kısıt yazılır:
  `<T: Aktarılabilir>` (öneri 014); aktarılamaz tipin hatası çağırandadır.
- Süreç içi numaralar (`ağDinle` sonucu gibi düz `tam` olan tutamaçlar) görevde geçersizdir ve kullanılınca hata verir; kalıcı çözüm bu tutamaçların
  kendi tipini almasıdır.
- `değiştir` argümanı yazılamaz (005 §4.3).
- Görevde çalışan kod (çağırdıklarıyla) değişebilen küresele dokunamaz, okumak da yasaktır; tanı çağrı yolunu gösterir. Aktarılabilir tipte
  `sabit` serbesttir, görev kendi kopyasını alır; aktarılamaz tipte `sabit`e dokunmak hatadır.

Ortak değişebilir bellek yoktur; bu yüzden kilit de, veri yarışı da yoktur.

### 3.3 Hata

- `fırlatır H` fonksiyonun görevinde `g.sonuç()` de `fırlatır H`dir; `dene`/`yakala` kuralı öneri 001'in aynısıdır. Hata izi görev sınırını **henüz aşmaz** (§9).
- Hata verebilen görevin sonucu, bloktan **hatasız** çıkan her yolda okunmalıdır; yoksa derleme hatası (T084). Hatasız çıkış: bloğun sonu, `döndür`, dıştaki
  döngünün `dur`/`devam`ı. Zaten hatayla biten yol (`fırlat`, `dene`, panik) ve programı bitiren `çık` muaftır: `çık(0)` yazan, süren işi bilerek bırakır. Sıfır kez dönebilen döngünün içindeki okuma sayılmaz.
- Okunan değer olağan bir `Sonuç`tur; değişkene konursa öneri 001'in kuralları (T084) aynen işler, göreve özgü ek kural yoktur.
- Bir görevin hatası kardeşlerini durdurmaz ve bekleyen kodu kesmez. Hangi hatanın görüleceği okuma sırasıyla, yani kaynakla belirlenir.
- Hatayla biten yolda sonucu okunmamış görev beklenir, hatası atılır: çağırana zaten başka bir hata gidiyor. Paniği atılmaz (3.4).

### 3.4 Panik

Görev paniği, sonucu okunduğunda ya da görevden çıkılırken **başlatana panik olarak** geçer; oradan gözetmen sınırına dek yükselir ve dilde yakalanamaz.
Yani görev kendi başına bir yalıtım birimi **değildir**: 001 §4.8'deki birim gözetmenin sınırıdır. Bugün gözetmenler program, test ve etkileşimli kabuğun girdisidir; "her web isteği
ayrı birim" ancak aşama 2'nin gözetmeniyle gelir, bugün panik sunucuyu bitirir. İleti görevin adını ve kendi çağrı yığınını, ardından başlatanın yığınını yazar.
Hatayla çıkışta beklenen görevin paniği de aynı yolla geçer; en dış düzeyde `dene` ile biten program da görevlerini bekler.

Başlatanın **kendi** paniğinde: süreç bitiyorsa görevler beklenmez, ileti hemen yazılır. Süreç sürüyorsa (panik bir görevin içinde, bir testte ya da kabukta)
gözetmen sınırında beklenir; hiçbir görev başlatanından uzun yaşamaz. Bu durumda okunmamış görevlerin sonucu, çıktısı ve kendi paniği atılır: bildirilen,
ilk paniktir. Ana koddaki `çık` da beklemez. Görevden ulaşılan kodda `çık(kod)` derleme hatasıdır (T110).

### 3.5 İptal yok

Bu öneride görev iptal edilemez. Taslak 3, erken çıkışta iptal öngörüyordu; deneme bunun hiçbir değeri değiştirmediğini, yalnız beklemeyi kısalttığını, buna
karşılık paniği ve yan etkiyi zamana bağladığını gösterdi. Bedeli: `dene` ile erken çıkan fonksiyon, süren kardeş görevlerin bitmesini bekler; sonsuz süren
görev çıkışı da sonsuza dek bekletir. Süre sınırı ve iptal, bekleyen ağ işleri gelince (aşama 2) ayrı öneridir ve zamana bağlılığı imzada taşımalıdır.

**Yerel derleme:** iptal olmadığı için görev bekleyen fonksiyonun dönüşünde ek denetim gerekmez; yığın çözücü de gerekmez (001 §4.8).

### 3.6 Zamana bağlılık

Yan etkisi olmayan görevlerin değerleri ve hangi hatanın görüldüğü zamanlamadan bağımsızdır. Görevin `yaz` çıktısı, görev
beklenince (ilk `sonuç()` ya da blok çıkışı) başlatanın çıktısına bütün olarak eklenir: ekran çıktısının sırası da zamandan bağımsızdır. Bedeli, uzun görevin
çıktısının bitene dek görünmemesidir. Dosya ve ağ gibi dış etkilerin görevler arası sırası tanımlı değildir. Rastgele sayı üretecinin tohumu
başlatma sırasından türetilir, iş parçacığından değil.

### 3.7 Renk yok, etki görünür

Bekleyen fonksiyon imzada işaretlenmez. Etkiyi derleyici çıkarır, `entobi denetle --json` ve düzenleyici gösterir (K18). `çekirdek` profilinde `başlat` yoktur
(K8). Kesme ve çok çekirdekte paylaşım ayrı öneridir.

## 4. Uygulama

1. **Aşama 1:** `başlat`, `sonuç`. `başlat` her zaman kendi iş parçacığını alır: sınır ve sıra yoktur, bekleyen görev başkasının başlamasını
   engelleyemez. İş parçacığı alınamazsa bugün panik; görevler ağaç olduğu için başlatanın iş parçacığında koşturmak kilitlenmeden mümkündür (iyileştirme).
2. **Aşama 2 (ayrı öneri):** kanal, süre sınırı, durum tutan görev; web sunucusunun eşzamanlı işleyicisi bunlara bağlıdır.
3. **Aşama 3:** hafif görev. Anlam değişmez.

Gereken iç değişiklikler: metin sabitlerinin VM'e özgü tutamaçları `Chunk.consts` dışına (VM başına tablo), bayt kodu `Rc` → `Arc`; yeni "dokunur"
çözümlemesi (okuma + yazma + çağrı yolu; `GlobalWrites` yalnız yazmayı tutar). Göreve fonksiyon ve arayüz değeri giremediği için bilinmeyen çağrıda yalnız ulaşılan
kodun kurduğu fonksiyon değerleri, arayüz çağrısında o arayüzü uygulayan tiplerin o yöntemi sayılır (görevde hiç kurulmayan uygulama da sayılır: temkinli). Dokunulan `sabit`ler görev başlarken kopyalanır; henüz tanımlanmamışsa `başlat` satırında panik.

Ölçülen bedel: boş VM'li iş parçacığı ≈ 11 µs, taşınan nesne ≈ 0,1 µs. Program yükleme ve `sabit` kopyası **dahil değildir**; aşama 1'de ölçülür.

## 5. Reddedilenler

- **`eşzamansız`/`bekle` rengi:** her çağıranı işaretletir; yalıtımla çözülen soruna (yarım durum) karşı koruması gereksizleşir. Karşı görüş
  (Codex, S4: askıya alma gerçek bir etkidir) 3.7'deki görünür etkiyle karşılanır.
- **Serbest görev** (Go `go`, Kotlin `GlobalScope`): sızıntı ve kayıp hata.
- **Ortak bellek + kilit:** veri yarışını önlemek için `Send/Sync` benzeri tip kuralları ister.

- **`birlikte … son` bloğu** (1. taslak): değer vermeyen yeni bir blok, okunmamış hata için ikinci bir iletim kuralı ve `dizi<Görev<T>>` istiyordu.
- **Elle iptal, kardeş iptali** (1. taslak): sonucu zamana bağlıyordu.
- **Görev sayısı sınırı** (1. taslak): sınır kadar görev çocuklarını bekleyince program çekirdek sayısına göre kilitleniyordu.

## 6. Açık sorular

- S-1 Hatasız ve sonucu hiç okunmayan görev uyarı alsın mı?
- S-2 Küresel yasağının bedeli: model programlarının yaklaşık %20'sinde en az bir fonksiyon küresele dokunuyor (kaba tarama). LLM deneyi ölçer.
- S-3 Arayüz değerinin aktarılması gerekirse tipi nasıl yazılır?
- S-5 Görev yığınının boyutu (ana iş parçacığı 256 MB alıyor).

## 7. Kabul ölçütleri

1. Görev kullanmayan bütün testler, örnekler ve sınav çözümleri aynı bayt kodunu üretir (iç numaralar dışında).
2. Rastgele sınama: görevli program ile aynı işi sırayla yapan program aynı sonucu verir.
3. Dört çekirdekte bölünebilir hesap en az 3 kat hızlanır; görevsiz ölçüm takımında gerileme ≤ %5.
4. LLM deneyi: en az 6 yeni görevde Sonnet'in geri bildirimli başarısı ≥ %90; sessiz yanlış ayrıca raporlanır.
5. Çöp toplayıcı stres kipi ve iş parçacığı denetleyicisi (ThreadSanitizer) temiz.
6. İlerleme: iç içe 1000 görev, 1 çekirdeğe bağlanmış süreçte biter.

## 8. Eleştiri turları

**Tur 1 (22.12.2026, bağımsız denetçi, taslak 1): kaldı.** Kabul edilen bulgular: iptal sonucu zamana bağlıyordu ve hata yutuyordu (→ 3.3, 3.5); panik
kuralı 001 ile çelişiyordu (→ 3.4); görev sınırı kilitleniyordu (→ §4); `Görev<T>` hata tipini taşımıyordu, blok biçimi 001'e uymuyordu (→ 3.1); kapanış,
arayüz ve `Paylaşılan` yalıtımı deliyordu (→ 3.2); `erisim.rs` iddiası fazlaydı (→ §4); web örneği dışarıda kalıyordu (→ §1'den çıktı, aşama 2); uygulama
iddiaları eksikti (→ §4); iptalin yerel derlemedeki yolu yazılmamıştı (→ 3.5). Tasarımın sağlam bulunan kısmı: kapsamlı görev, ayrı yığın, renksizlik.

**Tur 2 (22.12.2026, aynı denetçi, taslak 2): kabul için kaldı, dar kapsamlı deneme için geçti.** Yeni bulgular: `Hata`nın gizli asıl değeri yalıtımı deliyordu
(→ 3.2); işçi havuzu karışık iç içelikte kilitleniyordu (→ §4); `değişken s = g.sonuç()` hatayı yutuyordu (→ 3.3); `birlikteDönüştür` `dönüştür`den farklı
davranıyordu (→ 3.1); başlatanın paniği ve vazgeçilen görevin paniği eksikti (→ 3.4); sınırsız iş parçacığı sonucu ortama bağlıyordu (→ §4); genel tip
ve en dış düzey yazılmamıştı (→ 3.1, 3.2); dolaylı çağrıda bekleme etkisi açık kaldı (iptal kalkınca konusuz).

**Tur 3 (22.12.2026, yeni denetçi, taslak 4 ve kod): kaldı; 7 bulgu.** "Her yolda okunmalı" denetimi `döndür`le biten fonksiyonda çalışmıyordu (→ 3.3); en dış
düzeyde `dene` görevi beklemiyordu, kabukta havuz eski programı taşıyordu, panikle biten testin görevi sonraki teste sarkıyordu, ilgisiz arayüz uygulaması
görevi reddettiriyordu (→ kod, testler `gorev_ana_dene`, `gorev_arayuz`, `gorev_yol`, `tests/deger.rs`); `çık` derleme hatası değildi (→ T110); metin
kodla ve 001 §4.8 ile çelişiyordu, `birlikteDönüştür` denenmemişti (→ 3.1, 3.2, 3.4). Hepsi işlendi. Kırılamayanlar: küresele erişim yolları, değer aktarımı,
tek programda havuz sızıntısı, derin özyineleme.

**Tur 4 (22.12.2026, aynı denetçi, taslak 5): dar yeniden denetim.** Eski bulgular kapandı; kalan üçü işlendi: kabukta panikle biten girdinin görevi sonraki
girdiye sarkıyordu (→ kod, `tests/deger.rs`), `çık` istisnası yazılı değildi (→ 3.3), 001 §4.8 ile çelişki ve bayat satırlar vardı (→ 001, 3.3, 3.4).

**Aşama 1'in kapsamı:** `başlat` + `sonuç()`, yalnız tipli `H`.

## 9. Deneme (22.12.2026)

Deneme `ENTOBI_GOREV=1` anahtarıyla yapıldı; kabulle anahtar kalktı. Kapsam: `başlat` + `sonuç()`, tipli hata, `sabit` kopyası, blok sonunda ve
`döndür`de bekleme, panik aktarımı. Kod: `src/gorev_denetimi.rs`, `src/kutuphane/gorev.rs`; testler `testler/deger/gorev_*.ent`.

| Ölçüt | Sonuç |
|---|---|
| 3 · bölünebilir hesap, 4 görev | `fib(33)` × 4: **3,7–3,9 kat** (ölçüt ≥ 3) |
| 3 · görevsiz gerileme | 7 ölçümde −%7,8 … +%0,9 (ölçüt ≤ %5) |
| 2 · görevli = düz program | 5050 rastgele program (450'si çöp toplayıcı stres kipinde): fark 0 (`sinav/deney/gorev_bulanik.py`) |
| 6 · 1000 iç içe görev, 1 çekirdek | biter, 0,09 sn |
| 5 · ThreadSanitizer | 4 görev testi × 5 koşu: uyarı 0. Bilinçli yarışı yakaladığı ayrıca denendi. Standart kitaplık işaretlenmeden derlendi (kısmi denetim) |
| 4 · LLM başarısı | Sonnet, 8 görev × 3 örnek: ilk denemede **24/24**, sessiz yanlış 0, hepsi görevleri gerçekten aynı anda başlattı (ölçüt ≥ %90) |

- Görev başına bedel ilk sürümde 37–46 µs idi (program üstverisi ve metin sabitleri her görevde kopyalanıyordu); bitmiş görevlerin makineleri havuzdan
  yeniden kullanılınca **25 µs**.
- Veri taşıyıp az iş yapan görev **yavaşlatır**: 2 milyon `tam`ın toplamı 4 görevde 0,6–0,9 kat. Kopya, işin kendisinden pahalıdır.
- Görevin çıktısı, görev beklenince başlatanın çıktısına eklenir; böylece `yaz` sırası da zamandan bağımsız olur (taslak 3'ün "sırası tanımsız" kuralından
  daha güçlü). Bedeli: uzun süren görevin çıktısı bitene dek görünmez.

- **LLM deneyi iki uygulama kusuru buldu.** İlk koşuda sonuç 24 yörüngede ilk denemede 20, geri bildirimle 22 idi; `hata_iletimi` görevi hep takıldı. Nedeni model
  değil derleyiciydi: `dene g.sonuç()` reddediliyordu ve hatalı fonksiyonda görev kapatma dönüş değerini bozuyordu. İkisi düzeltilip deney **baştan** koşuldu;
  tablodaki sayı o koşunundur. Sınırı: tek model, kısa görevler, görev istemi "aynı anda" yapılmasını açıkça istiyor. Düzenek `sinav/deney/gorev_llm.py`,
  kayıt `sinav/sonuclar/2026-12-22-sonnet-gorev/`.
- **Erken çıkışta iptal gerekmedi:** `döndür`, `fırlat`, `dene`, `dur`, `devam` görevi bekler, iptal etmez. Böylece vazgeçilen görevin paniği de kaybolmaz ve hangi
  koşuda görüneceği zamana bağlı olmaz.

**Bilinen eksikler:** hata izi görev sınırını aşmaz; iş
parçacığı alınamazsa panik; çok derin iç içe veri (uzun bağlı liste) aktarımda yığını taşırabilir (300.000 düğüm geçti).
