# Öneri 001 — Hata modeli

Durum: **kabul edildi, uygulandı** (31.10: göç 1–3. adımlar; kalan: `entobi düzelt`, kardeş adları, arayüz yöntemi `fırlatır`) — 3 eleştiri turu işlendi (31.10.2026) · Dayanak: tüzük K3, K4, K10, K17, K18; tartışma
kararı S1 (`belgeler/arastirma/tartisma-2026-10-31.md`) · Bağımlı: öneri 002 (modüller) yalnız 2. aşamada.
Eleştiri: Codex, `belgeler/arastirma/tartisma-2026-10-31/codex_oneri001.md`; kabul/ret gerekçeleri bölüm 10.

## 1. Bugün ne var, sorun ne

```entobi
fonksiyon böl(a: tam, b: tam) -> tam
    eğer b == 0 ise
        fırlat "sıfıra bölünemez"
    son
    döndür a / b
son
dene
    yaz(böl(1, 0))
yakala hata
    yaz(hata.mesaj)
son
```
VM'de `fırlat` ve bütün çalışma hataları aynı yoldan (`Fault::Thrown`) geçer; `TryBegin` bir işleyici kurar,
hata çerçeveleri geri sararak ona atlar. Sorunlar (hepsi denendi):

1. **Görünmezlik.** İmza hata verip vermediğini söylemez; her çağrı gizlice akışı kesebilir. Ne insan ne ajan
   bir fonksiyonu okuyarak hangi hataları ele alması gerektiğini bilir.
2. **Programcı hatası ile beklenen hata karışık.** Taşma, dizi sınırı, olmayan harita anahtarı, `doğrula` ve
   `fırlat` aynı `yakala`ya düşer. Gerçek örnek, `standart/zaman.ent`:
   ```entobi
   dene
       değişken p = tarihKısmı.böl("-")
       y = p[0].tam()
       a = p[1].tam()          // eksik parça → dizi sınırı hatası
       g = p[2].tam()
   yakala
       fırlat "tarih çözümlenemedi: ..."
   son
   ```
   Dizi sınırı burada denetim akışı olarak kullanılıyor. Aynı bloğa sonradan girecek gerçek bir hata (yanlış
   indeks, taşma) da sessizce "tarih çözümlenemedi" olur; hata ayıklanamaz.
3. **Tipsiz.** Yalnız `Hata(mesaj)` var. Çağıran "dosya yok" ile "izin yok"u ayırt etmek için metin karşılaştırmak
   zorunda.
4. **İki mekanizma.** Rehber kullanıcıya kendi `çeşit Sonuç<T>`unu yazmayı da gösteriyor. Her kütüphane kendi
   `Sonuç`unu yazarsa kütüphaneler birbirine bağlanmaz.
5. **Taşınamaz.** Yığın geri sarma yerel kodda çözücü tablo ya da her çağrıdan sonra denetim, çekirdekte ise
   bulunmayan bir çözücü ister. Rust tarafı `panic=abort` derlenir (unwind %35–50 yavaştı, TASARIM §9).
6. **Çıkış kodu ayrışmıyor.** Yakalanmamış `fırlat` da dizi sınırı da 1 ile çıkar; betik/CI "beklenen hata" ile
   "program hatası"nı ayıramaz.

## 2. Ölçütler

| # | Ölçüt | Kaynak |
|---|---|---|
| Ö1 | Hata verebilen fonksiyon imzasından anlaşılır | K18 |
| Ö2 | Tek temsil: VM, yerel kod, çekirdek profili aynı anlam; yığın çözme yok | K17, S1 |
| Ö3 | Programcı hatası (panik) dil içinden tutulamaz; sınırı API sözleşmesi çizer | K3 |
| Ö4 | Hatayı yukarı iletmek tek kelime; Go'nun `if err != nil` tekrarı yok | S1 |
| Ö5 | Tipli hata kütüphanede kolay, uygulama kodunda tek genel tiple zahmetsiz | S1 |
| Ö6 | Başarılı yol bedava: hata yoksa bellek ayırma yok, yalnız bir dal | K1 (hız) |
| Ö7 | Aynı anlam için tek kanonik yol | K4 |
| Ö8 | Her hata Türkçe, okunur mesaj taşır; nereden geldiği izlenebilir | K10 |
| Ö9 | Göç makineyle yapılabilir | K14 |
| Ö10 | Bir hata tipine durum eklemek ilgisiz çağrıların anlamını değiştirmez | K14 (API evrimi) |

## 3. Başka dillerden ne öğrendik

| Dil | Ne yapıyor | Entobi'ye ders |
|---|---|---|
| Java (denetimli istisna) | İmzada `throws`; ama değer değil | Genel tiplerle, isimsiz fonksiyonla uyuşmadı; herkes `throws Exception`a kaçtı. **Hata bir değer olmalı** ki `dizi<Sonuç<…>>` doğal çalışsın. |
| C++ istisna | Görünmez akış, tablo tabanlı çözme | Çekirdek ve gömülüde kapatılıyor (`-fno-exceptions`); dil ikiye bölündü. Sutter P0709 [1] değer tabanlı `throws` önerdi. |
| Go | `error` değeri, elle `if err != nil` | Açık ama gürültülü; tipsiz `error` → çalışma anında `errors.Is/As`. |
| Rust | `Result<T,E>` + `?` + `From` | En iyi örneklerden; ama hata tipi tasarlamak zahmetli (topluluk iki ayrı kütüphane ile çözdü: tipli/genel), panik `catch_unwind` ile tutulabiliyor. |
| Swift | `throws` + çağrıda `try`; yığın çözmez | Çağrı yerinde işaret iyi. Önce tipsiz başladı, tipli `throws` Swift 6.0'da geldi (SE-0413 [2]): iki dünya. **İkisini baştan tasarla.** |
| Zig | Hata kümeleri, çıkarımlı `!T`, `try`, `catch`, hata dönüş izi [3] | Çıkarım ve dönüş izi çok değerli. Zayıf: hata bir koddur, yük taşımaz; Türkçe açıklayıcı mesaj için yük şart. |
| Midori [4] | Sözleşme ihlali = terk etme (yalıtılmış süreç biter); kurtarılabilir hata ayrı ve imzada | K3'ün kaynağı. Ayrım API sözleşmesinin işidir; panik dil içinden tutulmaz, yalıtım birimi biter. |

## 4. Öneri

### 4.1 İki sınıf hata

| | **Panik** (programcı hatası) | **Hata** (beklenen durum) |
|---|---|---|
| Örnek | taşma, tam sayı sıfıra bölme, `d[i]` sınır, `h[k]` olmayan anahtar, `doğrula`, `panik(...)`, özyineleme sınırı | dosya yok, izin yok, geçersiz sayı/JSON/tarih metni, ağ hatası, kullanıcı girdisi |
| Kim çözer | programcı kodu düzeltir | çağıran ele alır |
| Tutulur mu | **hayır**; yalıtım birimi (bugün: süreç) biter, dış gözetmen raporlar (4.8) | `dene`, `yakala`, `eşle` |
| Temsil | durdurma | `Sonuç<T, H>` değeri |
| Çıkış kodu | 101 | 1 (en dış düzeye kadar ulaşırsa) |

Hangi sınıfa girdiğini **API sözleşmesi** belirler (K3 ince ayarı): `d[i]` panik, `d.al(i)` `T?` döner;
`h[k]` panik, `h.al(k)` `D?`. Girdiye bağlı olabilecek her işlemin panik etmeyen bir kardeşi olur (4.9).

### 4.2 Tip: yerleşik `Sonuç<T, H>`

```entobi
çeşit Sonuç<T, H>        // yerleşik; her zaman tanımlı (Hata gibi)
    Tamam(değer: T)
    Hatalı(hata: H)
son
```
`H`, `HataTürü` arayüzünü uygulamalıdır; böylece her hata Türkçe bir mesaj verebilir (Ö8):
```entobi
arayüz HataTürü           // yerleşik
    fonksiyon mesaj(öz) -> metin
son
```
Kullanıcının kendi `çeşit Sonuç` tanımı ad çakışması olur; göç aracı bunu yerleşiğe çevirir.

### 4.3 İmza: `fırlatır`

```entobi
fonksiyon dosyaOku(yol: metin) -> metin fırlatır DosyaHatası
fonksiyon kaydet(yol: metin, veri: metin) fırlatır DosyaHatası      // değer döndürmez: Sonuç<yok, DosyaHatası>
```
**Hata verebilmek imzanın özelliğidir, dönüş tipinin değil** (2. eleştiri turunda düzeltildi; bölüm 10):
- `-> T fırlatır H`: **hatalı fonksiyon**. İki kanallı döner (4.10). Gövdede `döndür` ve `fırlat`.
- `-> Sonuç<T, H>`: `Sonuç` **değeri** döndüren sıradan fonksiyon. Gövdede `döndür Tamam(x)`, `döndür s`.
- Çağrının **sonuç değeri** ikisinde de aynı tiptir: `f(…)` ifadesi `Sonuç<T, H>`; `dene` ve `yakala` ikisinde
  de çalışır. Tartışmadaki "aynı tip" kararı (S1) bu anlamda korunur: hata bir değerdir, ayrı bir dünya değildir.
- **Fonksiyon tipleri** farklıdır: `fonksiyon(metin) -> metin fırlatır H` ile `fonksiyon(metin) -> Sonuç<metin, H>`.
  Biri beklenen yere öteki verilirse derleyici küçük bir uyarlayıcı üretir (sonucu gerçekleştirir ya da açar);
  yazım gerekmez, maliyeti hata yolunda bir dal.
- **Genel tip yerine koyma çağrı düzenini değiştirmez.** `fonksiyon kimlik<T>(x: T) -> T`, `T = Sonuç<…>` iken de
  değer döndüren fonksiyondur; `kimlik(s)` gerçekleşmiş `Hatalı` değeri bozmadan geri verir.
- Kanonik yol (K4): hata verebilen API `fırlatır` yazar; `-> Sonuç<…>` imzası yalnız sonucu veri olarak üreten
  kod içindir (birleştiriciler, genel kod). İki yazım farklı anlam taşıdığı için `biçimle` birini ötekine çevirmez.
- İç içe: `-> Sonuç<tam, H> fırlatır H2` hatalı fonksiyondur, başarı değeri bir `Sonuç<tam, H>` verisidir.

Hatalı fonksiyonun gövde kuralı (tipten bağımsız):
- `döndür x` **her zaman başarıdır**; `x: T` olmalı. Saklanan bir `Sonuç`u iletmek: `döndür dene s`.
- `fırlat h` **her zaman hatadır**; `h: H` ya da `sarar` ile H'ye dönüşen bir tip (4.6). Yığın çözmez.
- Hatalı olmayan fonksiyonda (`-> Sonuç<…>` dahil) `fırlat` derleme hatasıdır; öneri ve makine düzeltmesi: "imzaya `fırlatır Hata`
  ekleyin" ya da "programcı hatasıysa `panik(...)` kullanın".

1. aşamada `fırlatır` tipsiz yazılamaz: ya kendi tipiniz ya açıkça `fırlatır Hata` (genel). Paket içi
çıkarımlı hata kümeleri 2. aşamadadır (bölüm 6).

### 4.4 Çağrı: değer, `dene`, `yakala`, `eşle`

Hata döndürebilen bir çağrı **değerdir**: `dosyaOku(yol)` ifadesinin tipi `Sonuç<metin, DosyaHatası>`dır.
Bu değerle dört şey yapılabilir; başka yolu yoktur:

**a) `dene` — yukarı ilet.** `dene` tek bir işleneni ve onun **sonek zincirini** kapsar: zincirin `Sonuç`
tipli her halkası açılır, `Hatalı` ise fonksiyon o hatayla hemen döner. Argümanlara, dizi/harita öğelerine ve
isimsiz fonksiyon gövdelerine **sızmaz**; her hatalı çağrı kendi `dene`sini taşır (her hata noktası görünür).
```entobi
fonksiyon ayarYükle(yol: metin) -> Ayar fırlatır Hata
    değişken j = dene jsonÇözümle(dene dosyaOku(yol))      // iki hata noktası, iki işaret
    değişken satırlar = dene dosyaOku(yol).satırlar()       // zincir: dosyaOku açılır, sonra .satırlar()
    döndür Ayar(ad: j.al("ad").metinDeğeri() ?? "adsız")
son
```
Kurallar:
- Zincirde hiçbir halka `Sonuç` değilse `dene` derleme hatasıdır ("gereksiz `dene`").
- Zincir içinde `Sonuç`un kendi yöntemine ulaşılamaz; halka önce açılır. Sonucun kendisi gerekiyorsa `dene`
  yazılmaz (`değişken s = f()`).
- Argüman `Sonuç` olarak kalır: `dene kimlik(dosyaOku("a"))`da `kimlik<Sonuç<…>>` çalışır, `dene` yalnız
  `kimlik`in sonucunu açar. Böylece `dizi<Sonuç<…>>` ve genel kodda gizli açma olmaz.
- Öncelik: `dene` tekli işleçtir, sonek zinciri ondan sıkı bağlar (`-x.f()` gibi); `dene a() + dene b()`.

Rust'ın sonek `?`'i reddedildi: Entobi'de `x?.y` zaten `yok` güvenli zinciri; aynı simge dizisi iki anlam taşırdı.
Swift'in "sağdaki her şeyi kapsar" kuralı reddedildi (ilk taslaktaydı): Swift'te hatalı çağrı değer üretmez,
Entobi'de üretir; kapsam argümanlara sızınca `dizi<Sonuç>`, genel kod ve yöntem çözümü bağlama göre anlam değiştirir.

**b) `yakala` — yerinde ele al.** Tek kol:
```entobi
değişken sayı = girdi.tam() yakala _ => 0
değişken içerik = dosyaOku(yol) yakala h => fırlat AyarHatası.Okunamadı(yol, h.mesaj())
```
Çok kol (kollar doğrudan hata değeri üzerinde `eşle`dir; iç içe kalıp gerekmez):
```entobi
değişken içerik = dosyaOku(yol) yakala h
    Bulunamadı(_) => ""
    yoksa => fırlat h
son
```
Kolun değeri `T` olmalı ya da kol akışı bitirmelidir (`döndür`, `fırlat`, `panik`, `dur`, `devam`).
`yakala`, `??` gibi en düşük öncelikli sonektir; yalnız hemen solundaki `Sonuç` değeri ele alır.

**c) `eşle` — değer olarak sakla, sonra çöz.** Genel tiplerle doğal çalışır (Java'nın yaşamadığı yer).
İsimsiz fonksiyon da aynı kurala uyar: `döndür` başarıdır, iletim `dene` iledir.
```entobi
değişken sonuçlar = yollar.dönüştür(fonksiyon(y: metin) -> metin fırlatır DosyaHatası
    döndür dene dosyaOku(y)
son)                                     // dizi<Sonuç<metin, DosyaHatası>>
her s sonuçlar içinde
    eşle s
        Tamam(m) => yaz(m.uzunluk())
        Hatalı(h) => yaz("okunamadı: " + h.mesaj())
    son
son
```

**d) Yok sayma yasak.** Deyim olarak kullanılan `kaydet(yol, veri)` derleme hatasıdır: "hata yok sayılamaz";
düzeltme `dene` ekler. Bilinçli yok sayma görünür yazılır: `kaydet(yol, veri) yakala _ => yok`.
**Ek (22.12.2026):** `Sonuç` tutan ve hiç okunmayan değişken de T084'tür (`değişken s = f()` hatayı sessizce yutuyordu). Atama okuma sayılmaz;
kabuktaki küreseller ve modülün `açık` küreselleri kapsam dışıdır. 6187 model programında tanı 0 (yanlış alarm yok).
`Sonuç` değeri `yaz(...)`a ya da metin içine (`"{s}"`) verilirse uyarı: "`dene` unutulmuş olabilir".

### 4.5 Genel `Hata`

Uygulama kodu her hatayı tek tipe toplayabilmelidir (Rust'ta topluluk kütüphanesiyle çözülen ihtiyaç; burada
dilde). Bugünkü `Hata` yapısı genişler:
- `HataTürü` uygulayan her tip, `fırlatır Hata` fonksiyonda `dene`/`fırlat` ile kendiliğinden `Hata`ya sarılır.
  Sarma **tip kimliğini korur**: `Hata` = (asıl tip + asıl değer + `neden` zinciri + iz).
- `Hata("mesaj")` ve `fırlat "mesaj"` (yalnız `fırlatır Hata` fonksiyonda) kalır; betik yazımı rahat kalır.
- `h.mesaj()`, `h.neden() -> Hata?`, `h.iz()` (4.7).
- **Tipe göre ele alma** kalıpla yapılır; genel `Hata` üzerindeki `yakala`/`eşle` kolu nitelikli bir durum ya da
  yapı adı yazabilir, kol asıl tip uyarsa seçilir. `yoksa` zorunludur (küme açıktır):
  ```entobi
  değişken ayar = ayarYükle(yol) yakala h
      DosyaHatası.Bulunamadı(_) => varsayılanAyar()
      ZamanAşımı(z) => dene yenidenDene(z.süre)
      yoksa => fırlat h
  son
  ```
  Uygulamada (31.10): `Tip(h)` o tipteki hatayı `h` olarak bağlar (yapı da çeşit de olur), `Tip.Durum(a, b)`
  durumun alanlarını bağlar. Niteliksiz durum adı genel Hata üzerinde belirsiz olduğu için derleme hatasıdır.
  `Hata` = mesaj + gizli asıl değer + gizli neden; çevirme, tip başına üretilen bir fonksiyonla yalnız hata
  yolunda yapılır.

### 4.6 Hata tipleri arası dönüşüm: `sarar`

Kaynak `H1`, hedef (fonksiyonun hata tipi) `H2`; `dene` ve `fırlat` sırasında:
1. `H1 == H2` → olduğu gibi.
2. `H2 == Hata` → sarılır (4.5).
3. `H2` bir çeşitse ve `sarar` ile işaretli, tek alanı `H1` olan bir durumu varsa → o duruma sarılır:
   ```entobi
   çeşit AyarHatası uygula HataTürü
       sarar Dosya(hata: DosyaHatası)
       sarar Biçim(hata: JsonHatası)
       Eksik(alan: metin)
       fonksiyon mesaj(öz) -> metin
           eşle öz
               Dosya(h) => döndür "ayar dosyası: " + h.mesaj()
               Biçim(h) => döndür "ayar biçimi: " + h.mesaj()
               Eksik(a) => döndür "ayarda '{a}' alanı yok"
           son
       son
   son
   fonksiyon ayar(yol: metin) -> Ayar fırlatır AyarHatası
       değişken j = dene jsonÇözümle(dene dosyaOku(yol))    // DosyaHatası → Dosya, JsonHatası → Biçim
       ...
   ```
   Aynı `H1` için iki `sarar` durum **tanım yerinde** hatadır. İşaretsiz durum eklemek dönüşümleri etkilemez (Ö10).
4. Başka her durum derleme hatasıdır; öneri `yakala h => fırlat …` ile elle çevirmeyi gösterir.

Kullanıcı tanımlı dönüşüm fonksiyonu (Rust'ın `From`'u) yok: `sarar` tek, yerel okunur ve çakışamaz.

### 4.7 Hata dönüş izi

Zig'den [3]: hata `fırlat` ile doğduğunda iz başlar, iletildiği her `dene` satırı (fonksiyon + satır) ize eklenir.
Hata en dış düzeye ulaşırsa ya da `h.iz()` sorulursa gösterilir:
```
hata: tarih çözümlenemedi: "2026-13-01" (ay 1-12 olmalı)
  fırlatıldığı yer: zaman.ent:171  tarihÇöz
  iletildi:         rapor.ent:12   raporTarihi
  iletildi:         rapor.ent:40   (en dış düzey)
```
Maliyet yalnız hata yolunda (bir kayıt ekleme); başarılı yolda sıfır. Yerel kodda hata ayıklama derlemesinde
açık, sürümde seçimli. İz, iş parçacığına bağlı bir arabellekte tutulur (Zig yöntemi). Uygulamada (31.10) arabellek
en son 16 hatanın izini hata değerine bağlı tutar; `dene` hatayı çevirdiğinde iz yeni değere geçer, araya giren
başka hatalar eski izi silmez.

### 4.8 Panik ve yalıtım birimi

- Yeni yerleşik `panik(mesaj)` (dönüş tipi "dönmez"). `doğrula(koşul, mesaj)` başarısızsa panik eder.
- Panik dil içinden **tutulamaz**: `yakala`/`eşle` yalnız `Sonuç` görür ve paniği `Sonuç`a çeviren bir yerleşik
  yoktur (ilk taslaktaki `gözetimde` kaldırıldı; bölüm 10).
- Panik **yalıtım birimini** bitirir ve dışındaki gözetmen raporlar (Midori [4], Erlang). Bugün yalıtım birimi
  süreç ve testtir. (22.12.2026, öneri 007 §3.4: görev kendi başına birim **değildir**; paniği başlatana geçer.)
- Panik raporu: mesaj, konum, çağrı yığını; çıkış kodu 101.
- Gözetmenler dilin dışındadır:
  1. `entobi sına`: sürücü her testi ayrı VM durumunda koşar; panik → o test başarısız, diğerleri sürer.
  2. `web` sunucusu: işleyicinin **hatası** (`fırlatır Hata` işleyiciden `Hatalı`) → 500 sayfası, sunucu sürer.
     İşleyicinin **paniği** → çalışma zamanı açık bağlantılara 500 yanıtını yazmayı dener (en iyi çaba), süreç 101 ile biter; yeniden
     başlatma dış gözetmenin (systemd vb.) işidir. Bu bilinçli bir seçimdir: panik anında küresel durum yarım
     kalmış olabilir; yarım durumla hizmeti sürdürmek, kalıcı veriye bozuk yazma riskidir. Kalıcı veri zaten
     atomik yazıldığı için (`dosyaYazGüvenli`) yeniden başlayan süreç tutarlı veriyle açılır.
     İstek başına yalıtım, isteğin gözetmeniyle gelir (öneri 007, aşama 2); yalnız görev olmak yetmez.
- **Temizlik.** Panikte dil içi temizlik kodu çalışmaz; işletim sistemi dosya/soketleri kapatır, kalıcı veri
  atomik yazımla korunur. İleride gelecek kapsam temizliği (`ertele` benzeri, değer tipleri önerisiyle) her
  `döndür`/`dene`/`fırlat` çıkışında çalışır; `dene` sıradan bir dönüş olduğu için bu hata modeline ve çağrı
  düzenine ek kural getirmez. Yerel kodda yığın çözme hiçbir zaman gerekmez.

### 4.9 Yerleşiklerin sınıflandırması (envanter: `kutuphane/uygulama.rs` 30 hata noktası + `vm.rs`)

| Bugün hata veren | Yeni | Panik etmeyen kardeş |
|---|---|---|
| `"x".tam()`, `"x".ondalık()` | `fırlatır SayıHatası` (boş / geçersiz karakter / taşma) | — (kendisi) |
| `dosyaOku/Yaz/Ekle/YazGüvenli` | `fırlatır DosyaHatası` (`Bulunamadı(yol)`, `İzinYok(yol)`, `Diğer(yol, mesaj)`) | — |
| `ağDinle`, `ağBekle` (işletim sistemi hatası) | `fırlatır AğHatası` (uygulamada yalnız `ağDinle`: `PortKullanımda`, `PortİzniYok`, `Açılamadı`; `ağBekle`'nin tek hatası geçersiz numara → panik) | — |
| `ağYanıtla`: bağlantı koptu | `fırlatır AğHatası` (uygulamada: yazma hatası zaten yutuluyor, hata yok) | — |
| `ağYanıtla`: başlıkta satır sonu; `ağPort`/`ağYanıtla`: geçersiz numara | panik (sözleşme ihlali) | — |
| `jsonÇözümle` | `fırlatır JsonHatası` (konum + mesaj) | — |
| `zaman` tarih/saat çözme | `fırlatır TarihHatası` | — |
| `d[i]`, `m[i]` sınır dışı | panik | `d.al(i) -> T?`, `m.harf(i) -> metin?` |
| `h[k]` olmayan anahtar | panik | `h.al(k) -> D?` (var) |
| `parça(a, b)`, `dilim(a, b)` geçersiz aralık | panik | `parçaAl(a, b) -> metin?`, `dilimAl(a, b) -> dizi<T>?` |
| `çıkar()`, `ilk()`, `sonuncu()` boş dizide | panik | `çıkarAl()`, `ilkAl()`, `sonuncuAl()` → `T?` (ad önerisi; 1.0 öncesi kesinleşir) |
| `sil(i)`, `araya(i, x)` sınır dışı | panik | — (önce `uzunluk()` denetlenir) |
| `harfKodundan(k)` geçersiz kod | panik | `harfKodundanAl(k) -> metin?` |
| `ondalık.tam()` sınır dışı / NaN | panik | `tamAl() -> tam?` |
| taşma (`+ - * /`, `üs`, `mutlak`, `toplam`), tam sayı sıfıra bölme | panik | K6 sarmalı/doyumlu işlemler (ayrı öneri) |
| `karekök`/`log` tanım dışı, `üs` negatif tam üs | panik | — |
| `rastgele(a, b)` a > b, `tekrarla` negatif/çok büyük, `değiştir("")`, `yerelBiçim` | panik | — |
| özyineleme sınırı, `doğrula` | panik | — |
| `çık(kod)` | değişmez (hata değil) | — |
| "iç hata: …" | Entobi'nin kendi hatası; değişmez | — |

"…Al" adları geçicidir; tek kural olarak 1.0 öncesi listesinde (#7 `bul` → `T?` ile birlikte) kesinleşir.

### 4.10 Uygulama (VM ve yerel kod)

**Çağrı düzeni.** Yalnız **hatalı fonksiyonlar** (imzasında `fırlatır` olan; adlı fonksiyon, yöntem, isimsiz
fonksiyon/kapanış, arayüz yöntemi, yerleşik) iki kanallı döner: değer yazmacı + hata bayrağı (Swift'in ayrı
hata dönüşü ve P0709 ile aynı fikir). Bu, fonksiyon tipinin parçasıdır; dolaylı çağrı da düzeni statik bilir.
Genel tip yerine koyma düzeni değiştirmez (4.3).
- `döndür x` → değer yazmacına `x`, bayrak kapalı. `fırlat h` → değer yazmacına `h` (4.6 dönüşümüyle), bayrak açık.
- `-> Sonuç<…>` döndüren fonksiyon tek kanallıdır; değer yazmacında gerçekleşmiş (yığında) nesne vardır.
- **Tüketiciler** `dene`, `yakala` ve `eşle`dir. Üçü de hatalı çağrıda doğrudan bayrağı, gerçekleşmiş `Sonuç`
  verisinde etiketi sınar; `eşle` iki kanal üzerinde doğrudan dallanır (gerçekleştirmez). Bayrağı okuyan tüketici
  onu kapatır. Bayrak hiçbir zaman tüketilmeden kalmaz: hatalı çağrının sonucu ya bir tüketiciye ya da bir
  gerçekleşme noktasına gider (deyim olarak kullanım zaten derleme hatası, 4.4 d). **Hatalı çağrıda bellek
  ayırma yok.**
- Gerçekleşme noktaları — hatalı çağrının sonucu `Tamam(x)`/`Hatalı(h)` nesnesine yalnız burada dönüşür: bir
  değişkene, alana, dizi/harita öğesine, argümana (genel tip dahil) konması, `-> Sonuç<…>` fonksiyonda
  `döndür f()` ve fonksiyon tipi uyarlayıcısı (4.3). `döndür dene s` gerçekleşmiş değeri yeniden açar.

**VM (gerçekleşen, 31.10).** Bayrak da gerekmedi. Hatalı fonksiyonun her doğrudan çağrısından hemen sonra
hata yoluna giden bir `Jmp` durur. `RetOk` çağırana o `Jmp`'den sonraki komuttan, `RetErr` `Jmp`'nin kendisinden
devam ettirir. Başarı yolunda ek komut çalışmaz; `dene` iletiminin hata yolu (`cold`) fonksiyonun sonuna konur.
`vm::validate` değişmezi yüklemede denetler (hatalı çağrıdan sonra `Jmp`; `RetOk/RetErr` yalnız iki kanallı
parçada). Yalnız doğrudan çağrılar iki kanallıdır (adlı fonksiyon, yöntem, genel örnek); isimsiz fonksiyonlar ve
değer olarak kullanılan hatalı fonksiyonun uyarlayıcısı `Sonuç` nesnesi döndürür, böylece yerleşik geri
çağrıları ve `CallValue` değişmeden kalır. Arayüz yöntemi `fırlatır` olamaz (T088; sonra). Eski
`Throw/TryBegin/TryEnd` geçiş dönemi boyunca kalır. Ölçüm: `dene`li fib düz fib'in %5 gerisinde (önce 4,8×).

**Yerel kod (aşama A).** Değer `rax`, bayrak `rdx` (ya da taşıma biti). Çekirdek profilinde aynı. VM ve yerel kod
diferansiyel testleri iç içe `Sonuç`, `dizi<Sonuç>`, kapanış ve arayüz üzerinden hatalı çağrı içerir (K17).

**Ölçüm (önce → sonra, `olcum/calistir.py`):**
- Mevcut ölçütlerde gerileme yok.
- Yeni ölçüt: hata döndürebilen `fib` (`dene` ile), düz `fib`in en fazla %10 gerisinde.
- Yeni ölçüt: %1 hatalı girdiyle 1 milyon `"x".tam() yakala _ => 0`.

### 4.11 Örnek: `zaman` tarih çözme yeni modelle

```entobi
yapı TarihHatası uygula HataTürü
    girdi: metin
    neden: metin
    fonksiyon mesaj(öz) -> metin
        döndür "tarih çözümlenemedi: \"{öz.girdi}\" ({öz.neden})"
    son
son

fonksiyon parçaSayı(m: metin, p: dizi<metin>, i: tam, ad: metin) -> tam fırlatır TarihHatası
    değişken ham = p.al(i) ?? ""
    döndür ham.tam() yakala _ => fırlat TarihHatası(m, "{ad} sayı olmalı")
son

fonksiyon tarihÇöz(m: metin) -> Tarih fırlatır TarihHatası
    değişken p = m.böl("-")
    eğer p.uzunluk() != 3 ise
        fırlat TarihHatası(m, "beklenen: yyyy-aa-gg ya da gg.aa.yyyy")
    son
    değişken y = dene parçaSayı(m, p, 0, "yıl")
    değişken a = dene parçaSayı(m, p, 1, "ay")
    değişken g = dene parçaSayı(m, p, 2, "gün")
    eğer değil geçerliTarihMi(y, a, g) ise
        fırlat TarihHatası(m, "böyle bir gün yok")
    son
    döndür Tarih(y, a, g)
son
```
Fark: dizi sınırı artık akış aracı değil; her hata nedenini söylüyor; imza çağırana ne olabileceğini anlatıyor;
bu fonksiyonda yazılacak bir indeks hatası panik olarak ortaya çıkar, gizlenmez.

## 5. Göç

1.0 öncesiyiz ve bilinen tek Entobi kodu bu depodadır (16 dosyada ~55 `yakala`, ~34 `fırlat`; çoğu `testler/`).
Edisyon mekanizması (1.0 listesi #11) henüz yok; bu değişiklik edisyonsuz yapılır, aşamalı:

1. **Ekleme (kırmaz).** `Sonuç`, `HataTürü`, `fırlatır`, `sarar`, `dene ifade`, sonek `yakala`, `panik`,
   panik etmeyen kardeşler (4.9), iki kanallı çağrı, `çeşit … uygula Arayüz` (bugün yalnız `yapı`
   uygulayabiliyor). Ayrıştırıcı ayrımı: `dene` + satır sonu = eski blok, `dene` + ifade = yeni. Eski blok
   çalışmayı sürdürür.
2. **Standart kütüphane ve örnekler.** `json`, `zaman`, `web`, yerleşikler (4.9), `ornekler/`, rehber §12.
   `zaman`/`json` Python karşılaştırmalı testleri aynı sonucu vermeli. `web` sunucu döngüsü işleyici hatasını
   `eşle` ile 500'e çevirir; paniği artık tutmaz (4.8).
3. **Kaldırma.** Eski `dene … yakala … son` bloğu S0xx hatası (önerili); panik tutulamaz; imzasız `fırlat`
   T0xx hatası + makine düzeltmesi. `entobi düzelt` imzaya `fırlatır Hata` ekler ve eksik `dene`leri koyar.
   Eski bloklar otomatik çevrilmez (bazıları bilerek panik tutuyor: `gerileme_b07`, `b11`, `ozyineleme_siniri`);
   araç bunları listeler, elle çevrilir. Panik davranışını sınayan testler `sına` sürücüsünün "panik bekleniyor"
   biçimine (`//! panik: …`) taşınır.

## 6. Sonraki aşama (öneri 002'ye bağlı)

**Çıkarımlı hata kümeleri.** Açık olmayan (paket içi) fonksiyonda `fırlatır` tipsiz yazılabilir; derleyici
gövdeden çıkan hata tiplerinin birleşimini çıkarır (Zig'in `!T`'si gibi), araçlar gösterir (K18), `eşle`
eksiksizliği bu birleşime göre denetlenir. Açık API'de tip yazmak zorunludur (S1). Bu, isimsiz bir birleşim
tipi ister; "açık" kavramı öneri 002 ile geldiği için orada ele alınır. 1. aşamadaki yasak bunu kırmadan açar.

## 7. Reddedilenler

| Seçenek | Neden |
|---|---|
| İstisnayı korumak (yığın çözme) | Ö2: yerel kod ve çekirdekte taşınamaz; Ö1: görünmez |
| Yalnız `Sonuç` + elle `eşle` (Go, `?` öncesi Rust) | Ö4: gürültü |
| Yalnız tipsiz `Hata` (Go, ilk Swift) | Ö5: kütüphane hatasına göre davranılamaz; Swift sonradan tipli ekledi |
| Java tarzı denetimli istisna | değer değil; genel tiplerle ve isimsiz fonksiyonla uyuşmaz |
| Sonek `?` (Rust) | `?.` ile çakışır (4.4) |
| `dene` sağdaki her şeyi kapsar (Swift; ilk taslak) | değer üreten hatalı çağrıda argümana sızma anlamı bağlama bağlar (4.4) |
| `döndür` tipe göre başarı ya da iletim (ilk taslak) | tek yol ilkesi (K4); iletim `döndür dene s` ile zaten yazılır |
| Yapısal otomatik sarma "tek alanı H1 olan tek durum" (ilk taslak) | durum eklemek ilgisiz `dene`leri bozar (Ö10) → `sarar` |
| Dil içi panik sınırı `gözetimde` (ilk taslak) | K3'ü deler: her kullanıcı paniği `Sonuç`a çevirebilir; yarım durumla sürmeyi meşrulaştırır |
| Yakalanabilir panik | K3; `zaman.ent` örneği gösterdi |
| Yüksüz hata (Zig) | Ö8: Türkçe açıklayıcı mesaj yük ister |
| Kullanıcı tanımlı dönüşüm (`From`) | yerel okunmaz; `sarar` yeter |

## 8. Açık sorular

- **S-1** İsimsiz fonksiyonun `fırlatır`ı gövdeden çıkarılsın mı (`yollar.dönüştür(dosyaOku)` gibi yazımlar)?
  Fonksiyon değeri olarak adlı fonksiyon geçirme ile birlikte.
- **S-2** Görev paniğinin kapsama yayılması: eşzamanlılık deneyiyle (S4) birlikte.
- **S-3** Kapsam temizliği (`ertele`) sözdizimi ve "yalnız hata yolunda" biçimi (Zig `errdefer`): değer tipleri
  önerisiyle; 4.8'deki kural (her çıkışta çalışır, panikte çalışmaz) bu öneride bağlayıcıdır.

## 9. Kabul ölçütleri

- `testler/`: `hata_sonuc_*.ent` (dene zinciri, argümana sızmama, gereksiz `dene` hatası, yakala tek/çok kol,
  eşle, `sarar` ve çakışma hatası, genel `Hata` tip kalıbı, yok sayma hatası, dönüş izi metni, iç içe `Sonuç`,
  `dizi<Sonuç>`, kapanış ve arayüz üzerinden hatalı çağrı, çıkış kodları 1/101), her derleme hatası için olumsuz
  test; panik testleri `//! panik:` biçimiyle.
- `tests/web.rs`: işleyici hatası → 500 ve sunucu sürer; işleyici paniği → 500 yanıtı yazılır, süreç 101.
- Yerleşik ve standart modül davranışı Python ile karşılaştırılır (sayı çözme nedenleri, JSON, tarih).
- `ENTOBI_GC_STRES=1 cargo test --test ornekler` (gerçekleşen `Sonuç` nesneleri yığına girer).
- Ölçüm: 4.10.
- Rehber §12 yeniden yazılır; örnekleri derlenir. Hata modeli rehberde ≤ 2 sayfa (K9).
- LLM denetimi: rehber bölümünü okuyan bir model 10 görevde (dosya okuma, ayrıştırma, hata çevirme) derlenen ve
  doğru kod yazar; yazamadığı yer tasarım sorunudur, rehber değil.

## 10. Eleştiri turu (Codex, 31.10) ve hakem kararı

| # | Eleştiri | Doğrulama | Karar |
|---|---|---|---|
| 1 | `döndür x` iç içe `Sonuç`ta belirsiz | Doğru (hakemin ilk "çakışmaz" gerekçesi yanlıştı: `T = Sonuç<tam,H>` örneklemesinde çakışır; 2. turda Codex gösterdi) | Basitleştirme kabul: `döndür` hep başarı, `fırlat` hep hata |
| 2 | `dene` kapsamı argümana sızıyor | Doğru: `dizi<Sonuç>` ve genel argümanda anlam bağlama bağlanıyor | Kabul: zincirle sınırlı, argümana sızmaz |
| 3 | Yapısal dönüşüm API evrimini bozar; `Hata` tipi siliyor | Doğru | Kabul: `sarar`; `Hata` tip kimliğini korur, kalıpla tipe göre ele alma 1. aşamada |
| 4 | İki kanallı düzen eksik (kapanış, arayüz, yerleşik, GC) | Doğru: `vm.rs` çağrı yolları tek dönüş konumu taşıyor | Kabul: 4.10 ayrıntılandı ("yalnız en dış katman" kuralı 2. turda #8 ile değişti) |
| 5 | `gözetimde` K3'ü deliyor | Doğru | Kabul: kaldırıldı; yalıtım birimi + dış gözetmen |
| 6 | 4.9 eksik (`ağPort`, `ağYanıtla`, `parça` kardeşi) | Doğru: `uygulama.rs:190, 231, 442` | Kabul: 30 noktanın envanteri çıkarıldı |
| 7 | Kaynak temizliği ertelenemez | Kısmen: `gözetimde` kalkınca panikte temizlik sorusu kalmıyor; `dene` sıradan dönüş | Kural bu öneride bağlandı (4.8); sözdizimi değer tipleri önerisinde. 2. turda Codex itirazını geri çekti |

**2. tur** (`codex_oneri001_tur2.md`):

| # | Eleştiri | Doğrulama | Karar |
|---|---|---|---|
| 8 | `kimlik<T>(x: T) -> T`, `T = Sonuç<…>` iken "yalnız en dış katman iki kanallı" kuralı ya gerçekleşmiş `Hatalı`yı hata kanalına açar (kimlik bozulur) ya da `dene` kuralı çalışmaz | Doğru; kök neden: "`fırlatır H` ≡ `Sonuç<T,H>` aynı tip ve ABI" varsayımı genel tiplerle tutarsız | Kabul: hata verebilmek imzanın özelliği (4.3); sonuç değeri aynı tip, fonksiyon tipleri ayrı ve uyarlayıcıyla birbirine geçer; yerine koyma düzeni değiştirmez. S1 kararının "aynı ABI" kısmı bu nedenle düzeltildi |
| 9 | Panikte 500 yanıtı garanti değil, en iyi çaba | Doğru (istemci gitmiş olabilir) | Kabul: 4.8 |
| — | İşleyici paniğinde süreci bitirme | Codex katılıyor | Karar korunur |

**3. tur** (`codex_oneri001_tur3.md`): #8 çözümü deliği kapatıyor (Codex onayı). Yeni: `yakala`nın hatalı çağrının
bayrağını nasıl tükettiği tanımsızdı → kabul, 4.10 "tüketiciler" maddesi; `-> Sonuç<…>` fonksiyonda `döndür f()`
gerçekleşme noktası listesine eklendi. Bu düzeltmeyle 1. aşamaya başlanabilir (hakem kararı).

**Uygulama turu** (`codex_oneri001_uygulama.md`, uygulamadan sonra; soru `oneri001_uygulama_soru.md`):

| # | Codex | Doğrulama | Karar |
|---|---|---|---|
| 1 | Yerleşiklerin hatasında iz başlamıyor; `dene` ilk kaydı yanlış yerde "fırlatıldı" yazıyor | Doğru (`h.iz()` örneği derlenmiyordu: iz yalnız `Hata`daydı) | Düzeltildi: iz yerleşik hata noktasında başlar; `iz()` her hata tipinde; aynı satır tek yazılır |
| 2 | Alansız çeşit durumu tekil nesne; iki fırlatılış aynı izi paylaşıyor | Doğru (`vm.rs` NewVariant tekil önbelleği) | Düzeltildi: her `fırlat` alansız durumu kopyalar (eşitlik yapısal, görünmez) |
| 3 | Kuşak sayacı sararsa eski iz anahtarı eşleşebilir | Kuramsal: 16 hatalık pencerede aynı yuvanın 2³² kez kullanılması gerekir | Kabul edilmedi, not düşüldü |
| 4 | `native_failed` VM genelinde paylaşılan bayrak; geri çağrılı hata veren yerleşik ve görevlerde karışır | Doğru (bugün tetiklenmiyor) | Düzeltildi: başarısızlık dönüş değerinde (`Fault::Fail`), bayrak kaldırıldı |
| 5 | Yerleşik hata tipi adla, ilk eşleşen çeşit olarak aranıyor | Doğru | Düzeltildi: yalnız giriş modülünün çeşitleri içinde aranır; modüllerle tip kimliğine bağlanacak |
| 6 | "Programın durumu girişinkini ezer" kuralı çeşit sırası sınırına dayanıyor; iki kullanıcı modülünde aynı ad belirsiz | Doğru | Öneri 002'ye (modüller): giriş modülü ayrı ad alanı olacak |
| 7 | Özyineleme sınırı gibi kaynak tükenmeleri çekirdek profilinde tek isteğin bütün sistemi düşürmesi demek | Doğru, ileriye dönük | Profiller önerisine: yalıtım birimi tanımlanmadan çekirdek profiline taşınmaz |

## Kaynaklar
1. H. Sutter, *Zero-overhead deterministic exceptions: Throwing values*, P0709R4 (2019) —
   https://www.open-std.org/jtc1/sc22/wg21/docs/papers/2019/p0709r4.pdf
2. Swift Evolution SE-0413, *Typed throws* (Swift 6.0'da uygulandı) —
   https://github.com/swiftlang/swift-evolution/blob/main/proposals/0413-typed-throws.md
3. Zig belgesi, *Errors*, *Inferred Error Sets*, *Error Return Traces* — https://ziglang.org/documentation/master/
4. J. Duffy, *The Error Model* (Midori, 2016) — https://joeduffyblog.com/2016/02/07/the-error-model/
