# Öneri 010 — Dosya modülü: klasör, yol, açık dosya

Durum: **uygulandı** (25.12.2026; sonuçlar §4.6 ve §5.4) · Dayanak: kütüphane kararı (TASARIM, tüzüğün altı), K1, K2, K3, K4, K15 · Bağımlı: öneri 001 (hata), 005 (değer
anlamı), 007 (görev), 009 (`dilim`, `yerleşim`). Bunun üstüne kurulacaklar: sıkıştırma, veritabanı.

## 1. Bugün ne var, sorun ne

Dosya bütün hâlinde okunur, yazılır (`dosyaOku`, `dosyaYaz`, `dosyaEkle`, `dosyaYazGüvenli`, bayt kardeşleri) ve var mı diye sorulur. Yapılamayanlar:

- Klasördekileri görmek; klasör oluşturmak, silmek; dosyayı taşımak, kopyalamak, silmek; boyunu ve değişme zamanını öğrenmek.
- Yolu parçalarına ayırmak (`"a/b.txt"` → ad, uzantı, üst klasör): herkes `böl("/")` ile kendisi yazar ve sınır durumlarında yanılır.
- Belleğe sığmayan dosyayı işlemek; dosyanın ortasını değiştirmek. Veritabanı bunsuz yazılamaz.

## 2. Ölçütler

1. Veriyi sessizce yok eden bir işlem yoktur: üzerine yazma ve ağaç silme çağrıda açıkça görünür.
2. Aynı klasör her çalışmada aynı sırayla listelenir.
3. Hiçbir olağan hata kaybolmaz; "yok" ile "hata" karışmaz (K2, K3).
4. Sanal makine ile yerel derleme aynı sonucu ve aynı hatayı verir.
5. Açık dosya unutulamaz, kapandıktan sonra kullanılamaz, iki göreve bölünemez; bunların hepsi derlerken anlaşılır.

## 3. Başka dillerden alınan dersler

| Ders | Kaynak | Buradaki karşılığı |
|---|---|---|
| Ağaç silerken "bağlantı mı?" diye bakıp sonra silmek arasında klasör bağlantıyla değiştirilebilir; ayrıcalıklı program başka yeri siler. Önceden denetlemek çözmez | Rust, CVE-2022-21658 | `ağacıSil` klasörü açıp açılmış klasöre göre ilerler, bağlantı izlemez (4.4) |
| Dışarıdan gelen adla dosya açmak kökten kaçabilir; metin denetimi yetmez | Go 1.24 `os.Root` | Kök sınırlı erişim ayrı iş olarak yazıldı (7); yarım güvence veren metin denetimi **sunulmaz** |
| Kapanışın hatasına bakmamak veri kaybını gizleyebilir; temiz kapanış da verinin diskte olduğunu göstermez | Linux `close(2)`; PostgreSQL "Fsync Errors" | Kalıcılık yalnız `kesinleştir` ile söylenir, hatası `fırlatır` (5.3) |
| Yazılamayan sayfa, başarısız `fsync`ten sonra temiz sayılabilir; yinelemek yanlış "tamam" verebilir | PostgreSQL "Fsync Errors" | `kesinleştir` bir kez hata verirse o dosyada sonraki `kesinleştir` de hata verir |
| Linux'ta dosya adı bayt dizisidir, UTF-8 olmayabilir. Python kaçışlı metin üretir, Rust ayrı tip taşır, Hare yalnız UTF-8 kabul eder | LWN ve dillerin tartışmaları | 4.2 |

## 4. Birinci parça: klasör ve yol

`kullan standart/dosya`. Bütün dosyayı okuyup yazan yerleşikler oldukları gibi kalır; modül onları yinelemez (K4).

### 4.1 Bilgi

```
açık çeşit Tür
    Dosya
    Klasör
    Bağlantı
    Diğer
son
açık yapı Bilgi
    açık tür: Tür
    açık boy: tam            // bayt
    açık değişme: ondalık    // `şimdi()` ile aynı ölçü: 1970'ten bu yana saniye
son
dosya.bilgi(yol) -> Bilgi fırlatır DosyaHatası
```

`bilgi` bağlantının gösterdiğine bakar. Yolda bir şey yoksa `Bulunamadı` hatasıdır; `yakala` ile ayrılır.

### 4.2 Listeleme

```
açık yapı Girdi
    açık ad: metin           // yalnız ad, yol değil
    açık tür: Tür            // bağlantı izlenmez
son
dosya.listele(klasör) -> dizi<Girdi> fırlatır DosyaHatası     // doğrudan içindekiler
dosya.gez(klasör) -> dizi<metin> fırlatır DosyaHatası         // bütün alt klasörlerdeki klasör olmayan her şey, klasöre göre yol
```

- İşletim sisteminin sırası rastgeledir. Sonuç adların bayt sırasıyla dizilir: Türk alfabesi sırası insan içindir ve ileride değişebilir, bu sıra değişmez.
- `gez` bağlantıların içine girmez; döngü oluşamaz.
- **Adı UTF-8 olmayan girdi:** `listele` ve `gez` `Diğer(yol, …)` hatası verir, açıklamada ad `\xff` biçiminde yazılır. Girdiyi sessizce atlamak, yedek alan bir
  programın dosya kaybetmesi demektir. Bedeli: böyle tek dosya, klasörün listelenmesini engeller.

### 4.3 Oluşturma, taşıma, kopyalama

```
dosya.klasörOluştur(yol)                          // aradakiler de; zaten klasörse iş yapmaz
dosya.taşı(eski, yeni, üzerineYaz: mantık = yanlış)
dosya.kopyala(eski, yeni, üzerineYaz: mantık = yanlış)
```

- Hedef varsa `ZatenVar(yol)`. İşletim sisteminin yeniden adlandırması hedefi sormadan ezer (denendi). Denetim ayrı adımda yapılmaz, sistem çağrısının kendisine
  bırakılır (`RENAME_NOREPLACE`): araya giren başka program da ezilmez.
- Başka diske taşıma tek adımda olamaz; sessizce kopyala-sil yapılmaz, `Diğer` hatası `kopyala`yı önerir.
- `kopyala` ikinci parçadadır, çünkü açık dosya ister. Tek dosya içindir: içerik ve izinler, parça parça; geçici ada yazılıp yerine konur, yarım hedef görünmez.
- Üzerine yazmayı denetleyen sistem çağrısını her dosya sistemi desteklemez; desteklemeyende `taşı` hata verir, kendisi denetleyip ezme tehlikesine girmez.
- `eski` ile `yeni` aynı dosyanın iki adıysa (sabit bağlantı) `üzerineYaz: doğru` iş yapmaz, iki ad da kalır (`rename(2)`).
- `DosyaHatası`na `ZatenVar(yol)` durumu eklenir. Bütün durumları `yoksa`sız sayan programlar derleme hatası alır; depoda `İzinYok`u anan 3 test programı var.

### 4.4 Silme

```
dosya.sil(yol)               // dosya ya da bağlantının kendisi; klasörde hata
dosya.boşKlasörüSil(yol)     // doluysa hata
dosya.ağacıSil(yol)          // klasör ve içindeki her şey
```

- Üç ayrı ad: yanlış yolla çağrılan `sil` bir klasörü götüremez.
- `ağacıSil` bağlantının kendisini siler, gösterdiğine dokunmaz. Yolun kendisi bağlantıysa hata verir. `/`, `.`, `..` ile biten yol ve boş metin reddedilir.
- Yarıda hata olursa silinenler silinmiştir; hata silinmek istenen klasörü söyler, içindeki hangi girdide durduğunu söylemez.

### 4.5 Yol

Yalnız metin işlemidir, diske bakmaz: `dosya.birleştir(a, b)`, `dosya.ad(yol)`, `dosya.uzantı(yol)`, `dosya.üst(yol)`. Kurallar Python `posixpath` ile aynıdır.
`a/../b`yi kısaltan işlev **yoktur**: `a` bağlantıysa kısaltılmış yol başka yeri gösterir.

### 4.6 Sonuç: birinci parça (25.12.2026)

Entobi yarısı `standart/dosya.ent`; sistemle konuşan altı küçük yerleşik `kutuphane/klasor.rs` ve `yerel/klasor.rs`.

| Ölçüt (§6) | Sonuç |
|---|---|
| 1. İki yol = Python | 18.000 rastgele koşu, 439.410 işlem: dönen değer, hata durumu, klasörün son hâli aynı (`dosya_bulanik.py`) |
| 2. Yol işlevleri | aynı sınamada `posixpath` ile aynı |
| 3. Ağaç silme dışarı çıkmaz | 800 turda klasör silinirken 558.844 kez dışarıyı gösteren bağlantıyla değiştirildi: dışarısı hiç değişmedi. Bağlantıyı bilerek izleyen derleyicide dışarısı ikinci turda silindi |
| 4. Araya girilen taşıma ezmez | 367 turda iki süreç de hedef oluşturdu: ezilen 0 |
| 6. Eski programlar | derlenmiş hâlleri aynı; değişen yalnız her programa yüklenen giriş modülündeki `ZatenVar` ve modül listesini yazan ileti. |
| 6. Bilinçli hatalar | ilk turda 70'in 54'ü yakalandı; eksik sınamalar eklenince davranış değiştiren 63'ün 63'ü. Kalan 7'si davranışı değiştirmiyor (tek tek bakıldı) |

- Sınanan kod dosya sildiği için sınamalar bilgisayarın geri kalanının salt okunur olduğu kapalı bir kutuda (bwrap) koşar; kutu yoksa koşmaz.
- Sınama sırasında bulunan eksik: türü öğrenilemeyen girdi listeden sessizce düşüyordu; artık yalnız o anda silinmişse düşer, yoksa hatadır. Girdinin türünü söylemeyen
  dosya sistemi elde olmadığı için taklit edilir: program `ptrace` ile izlenir, okuduğu klasör kayıtlarından türler silinir (`--tursuz`).
- Rastgele sınamanın bulduğu kusur: yol, silinen ağacın içindeki bir bağlantıdan geçiyorsa son adımda yol artık çözülmüyordu; sanal makine boş klasörü bırakıp başarı
  bildiriyordu. Üst klasör artık baştan tutulur ve son klasör ona göre silinir.

## 5. İkinci parça: açık dosya

### 5.1 Neden tutamaç

Her parçada yolu yeniden açmak dile yeni bir şey eklemezdi. Ölçüldü (4 KB okuma, dosya bellekte): açık dosyada 0,41 µs, her seferinde aç-kapa 1,17 µs. Asıl engel
hız değil: iki okuma arasında o yola başka dosya konabilir; veritabanı da kilidi açık dosyada tutar.

### 5.2 `Dosya` bloğa aittir

> 26.12.2026: bu bölümün yasakları öneri 006 ile gevşedi. `Dosya` artık `kopyasız yapı`dır: `taşı` ile devredilir, döndürülür, başka bir kopyasız yapının alanında durur.
> `src/tutamac.rs`in yerini `src/sahiplik.rs` aldı.

```
fonksiyon satırSay(yol: metin) -> tam fırlatır DosyaHatası
    değişken f = dene dosya.aç(yol)                  // blok bitince kapanır
    değişken n = 0
    değişken konum = 0
    değişken tampon: dizi<bayt> = [0; 65536]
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
```

- `değişken f = dene dosya.aç(…)` görevdeki (öneri 007, 3.1) kurala benzer: `f` atanamaz, kopyalanamaz, döndürülemez, kaba ve alana konamaz, isimsiz fonksiyona
  yakalanamaz. Bloktan her çıkışta kapanır. Böylece unutulmuş ya da kapandıktan sonra kullanılan dosya yazılamaz.
- Fonksiyona `f: dosya.Dosya` parametresiyle verilir; `dilim` gibi bu tip yalnız parametrede yazılır. Göreve verilemez (T109).
- Bedeli: dosyayı alanında tutan yapı yazılamaz (`Veritabanı` dosyayı parametre alır). Bu sınır, sahiplik modeli (öneri 006) gelince kalkar; o güne dek yazılan
  programlar geçerli kalır.

### 5.3 İşlemler

```
dosya.aç(yol)                                        // yalnız okuma; dosya olmalı
dosya.açYazılır(yol, yoksaOluştur: mantık = yanlış)   // okuma ve yazma; içerik silinmez
f.boy() -> tam
f.oku(konum, değiştir tampon: dilim<bayt>) -> tam     // okunan bayt; tampon dolmadıysa dosya bitti
f.yaz(konum, veri: dilim<bayt>)                       // hepsini yazar
f.boyDeğiştir(n)
f.kesinleştir()                                       // dönünce veri diskte
```

- Konum her çağrıda yazılır; gizli "okuma yeri" yoktur. Aynı dosyayı okuyan iki fonksiyon birbirinin yerini kaydıramaz.
- `yaz` arada bellekte bekletmez: bloğun sonunda söylenmemiş bir yazma hatası kalmaz. Küçük parçaları biriktirmek programın işidir.
- Verinin elektrik kesintisinden sağ çıkması yalnız `kesinleştir` ile söylenir. Bir kez hata verirse o açık dosyada hep hata verir.
- Yalnız okunur dosyaya `yaz` çağrısı çalışma anında `İzinYok` değil, programcı hatasıdır: panik (K3).
- Klasör açılamaz ("bu bir klasör, dosya değil").

### 5.4 Sonuç: ikinci parça (25.12.2026)

- Kural tek yerde kapalıdır (`src/tutamac.rs`): denetçi, tipi açık dosya taşıyan her ifadeyi geri çevirir; izin yalnız değişkenin ilk değerinde, `dosya.Dosya`
  parametresinde ve yöntemin alıcısında verilir (T122). Sonradan eklenen dil özelliği de bu yüzden kendiliğinden yasaktır.
- Bloktan çıkışları görevle aynı kod bulur (S-1: evet, ortak düzenek). Ağ bağlantısı gelince yalnız tipi ve kapatma yerleşiği eklenir.
- Başarısız `kesinleştir`den sonra dosya numarasının yerine hiçbir işe yaramayan bir numara konur (yerel) ya da dosya bırakılır (sanal makine): sonraki her işlem
  hata verir.
- `kopyala` geçici dosyayı yalnız sahibine açık oluşturur, izinleri içerik tamamlanınca verir; sahibinin yetkisiyle çalıştırma gibi özel bitler kopyaya geçmez.

| Ölçüt (§6) | Sonuç |
|---|---|
| 1. İki yol = Python | açık dosya ve kopyalama rastgele sınamaya eklendi: 8000 koşu, 211.979 işlem, 0 fark. Başka süreç klasörleri değiştirirken 280 tur: dışarısı bozulmadı, hiçbir dosya ezilmedi |
| 5. Yasaklar ve çıkışlar | 27 derleme hatası tek testte sayılır; `döndür`, `fırlat`, `dene`, `dur`, `devam`, bloğun sonu ve `yakala … döndür` sonrasında açık dosya sayısı değişmiyor |
| 6. Bilinçli hatalar | 89 hatanın 74'ü yakalandı. Kalan 15'in 12'si davranışı değiştirmiyor; 3 eksik sınama eklendi: tek baytlık kısa okuma, kabuğun en dış düzeyinde açık dosya, döngüden erken çıkışta görevin beklenmesi |
| Eksik okuma ve yazma | `ptrace` ile parçalar kısaltılıp araya "yarıda kesildi" konur, her kesinleştirme başarısız kılınır: 4000 koşu, 105.831 işlem, 0 fark |

Sınamanın bulduğu hata: yerel yolda başarısız `kesinleştir`den sonra `boy` yanlış değer (4096) veriyor, boş okuma başarılı sayılıyordu; düzeltildi.

## 6. Uygulama ve kabul

Sistem çağrısı isteyen en küçük parçalar yalnız `standart/dosya` içinden çağrılabilen yerleşiklerdir (ağdaki gibi); sıralama, gezme, yol, kopyalama Entobi ile yazılır.
Sıra: önce 4, sonra 5. Her parça kendi başına biter ve kaydedilir.

1. Rastgele işlem dizileri (oluştur, yaz, taşı, kopyala, sil, listele, gez; var olan ve olmayan yollar, bağlantılar, izinsiz klasör) geçici klasörde: sanal makine =
   yerel = Python modeli; dönen değer, hata durumu ve klasörün son hâli karşılaştırılır.
2. Yol işlevleri rastgele metinlerde `posixpath` ile aynıdır.
3. Dışarıyı gösteren bağlantı içeren ağaçta `ağacıSil` dışarıdaki hiçbir şeyi değiştirmez; klasörü sürekli bağlantıyla değiştiren ikinci bir süreç çalışırken de.
4. `taşı` ve `kopyala` araya giren süreç hedefi oluştursa da `üzerineYaz` olmadan ezmez.
5. Açık dosya: 5.2'deki her yasağın derleme testi; blok çıkışlarının hepsinde (`döndür`, `fırlat`, `dene`, `dur`, `devam`) açık dosya sayısı `/proc/self/fd` ile ölçülür.
6. Bilinçli hataların davranış değiştirenlerinin en az %90'ı yakalanır. Eski programların bayt kodu değişmez (4.3'teki yeni durum dışında).

## 7. Dışarıda bırakılanlar

Kök sınırlı erişim (Go `os.Root` karşılığı; sunucuya dosya yükleme gelmeden önce yapılmalı), izin ve sahip değiştirme, bağlantı oluşturma, kilit, değişiklik izleme,
geçici klasör, UTF-8 olmayan adla çalışma, Windows.

## 8. Açık sorular

- ~~S-1: 5.2'deki blok kuralı görevle ortak tek bir düzenek mi olmalı?~~ Evet (§5.4).
- S-4: okumak için açılan boru (FIFO), yazan gelene dek bekletir; `dosyaOku` da öyle. Dosya olmayanı açmak hata mı olmalı?
- S-2: `gez` çok büyük ağaçta bütün listeyi bellekte tutar. Ölçüm gösterirse parça parça gezme eklenir.
- S-3: `boyDeğiştir` ve `yaz` dosya sonunun ötesine yazınca ara sıfırlarla dolar; ayrıca söylenmeli mi?

## Kaynaklar

- Rust güvenlik duyurusu, CVE-2022-21658: https://blog.rust-lang.org/2022/01/20/cve-2022-21658/
- Go, "Traversal-resistant file APIs": https://go.dev/blog/osroot
- Linux `close(2)`: https://www.man7.org/linux/man-pages/man2/close.2.html
- PostgreSQL, "Fsync Errors": https://wiki.postgresql.org/wiki/Fsync_Errors
- Linux `rename(2)`, `getdents(2)`, `unlink(2)`: https://www.man7.org/linux/man-pages/
- Dosya adlarının kodlaması: https://lwn.net/Articles/865211/ ve https://discuss.python.org/t/why-does-pathlib-refuse-byte-strings/29136

Tam metinleri 25.12.2026'da okundu; dosya adlarının kodlaması konusundaki ikisi yalnız arama özetinden.
