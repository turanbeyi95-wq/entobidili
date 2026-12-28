# Öneri 045 — Windows programı: `entobi derle` → `.exe`

Durum: **adım 1, 2 bitti; adım 3'ten Defender ve SmartScreen ölçümü kaldı** (28.12.2026; ölçümler §7) · Dayanak: `arastirma/yorumlar-2026-12-27.md` §1 (öğrenciler yaptığı programı Windows'ta tek dosya olarak istiyor),
`arastirma/bilim/12-windows-program.md`, B39

**Sorun.** Windows'taki Entobi programı çalıştırır (`entobi dosya.ent`) ama paylaşılacak dosya üretemez. Öğrenci yaptığını arkadaşına göndermek için ona da Entobi kurdurmak zorundadır.

## 1. Ne değişir

- Windows'ta `entobi derle selam.ent` → `selam.exe`. Entobi kurulu olmayan, 64 bit Windows 10 ya da 11'de çalışır; yanında başka dosya istemez.
- Linux'ta `entobi derle --hedef windows selam.ent` aynı baytları üretir.
- Dilin anlamı değişmez (K17): aynı kaynak aynı çıktıyı, aynı panik iletisini, aynı çağrı yığınını verir. Dile hiçbir şey eklenmez.
- Karşılığı olmayan parça derlenirken Türkçe iletiyle reddedilir (Y002), sessizce yanlış çalışan yol olmaz. (28.12.2026: böyle parça kalmadı.)

## 2. Tasarım

**Tek dar kapı.** Üretilen kod işletim sistemine yalnız `Op::Syscall` ile (ve başlangıç, çıktı, bellek, çıkış için dört küçük yordamla) dokunur. Windows'ta bu kapının arkasına, aynı sözleşmeyi
veren yordamlar konur: `Oku(dosya, yer, boy)` yine okunan bayt sayısını ya da eksi hata kodunu döndürür. Dizi, metin, harita, dosya kütüphanesi ve eniyilemeler olduğu gibi kalır.
Hata kodları Linux'unkilere çevrilir; iletiler (`dosya bulunamadı`…) iki sistemde aynı çıkar.

| Entobi'nin çağrısı | Windows'ta |
|---|---|
| çıktı | konsolsa `WriteConsoleW`, dosya ya da boruysa `WriteFile` |
| girdi | konsolsa `ReadConsoleW`, değilse `ReadFile` |
| bellek al, bırak | `VirtualAlloc`, `VirtualFree` |
| belleği büyüt (`mremap`) | yerinde: adres aralığı baştan 32 kat geniş ayrılır, yalnız istenen kadarı açılır; aralık yetmezse yeni yer ve kopya |
| saat, rastgele, bekleme | `QueryPerformanceCounter`, `GetSystemTimePreciseAsFileTime`, `ProcessPrng`, yüksek çözünürlüklü zamanlayıcı |
| komut satırı | `GetCommandLineW`; tek metindir, Microsoft C kütüphanesinin kurallarıyla program böler |
| dosya ve klasör | `CreateFileW` ailesi; yollar UTF-16'ya çevrilir |
| çıkış | `ExitProcess` |

**Yığın.** Windows ayırır (B39): derleyicinin bugün hesapladığı boy program başlığına yazılır. Çerçevesi 4096 bayt ve üstü olan fonksiyon girişte her sayfaya sırayla dokunur.
Derinliği yine bizim sayacımız sınırlar; sınırda verilen ileti Linux'takiyle aynıdır.

**Yazmaçlar.** Entobi'nin korunan yazmaçlarından yalnız `r9` ve `r10` Windows işlevinde bozulur; çağrının çevresinde saklanır. `xmm8–xmm13`, `rbx`, `r12–r15` iki kuralda da korunur.

**Görevler (adım 5).** Linux'ta görevin durumuna (çıktı tamponu, ayırıcı, küreseller) `fs` tabanıyla ulaşılır; Windows bu tabanı saklamaz, yuva numarasını çalışırken veren TLS ise her
erişime iki okuma ekler. Görevli programda durumun adresi `r14`tedir: Windows işlevleri onu korur, erişim yine tek komuttur; görevsiz programın kodu değişmez. İş parçacığını `CreateThread`
açar, yığınını Windows ayırır (boyu dosyanın başlığından), bitmesi `WaitForSingleObject` ile beklenir. Ortak girdinin kilidi `WaitOnAddress`. Görevin ayırıcısı 64 KB ile başlar, istedikçe
ikiye katlar: Linux yalnız dokunulan sayfayı sayar, Windows açılan her baytı bellek sınırından düşer (4 MB'lık ilk parçayla 300 görev "bellek yetmedi" ile durdu).

**Ağ (adım 5).** `src/yerel/windows_ag.rs`, Winsock. Soketin sözleşmesi Linux'unkidir: eksi sonuç Linux hata kodudur. Ayrılan yerler: bağlanmanın sonucu `select` ile beklenir (`WSAPoll`
Windows 10'un eski sürümlerinde başarısız bağlantıyı bildirmez); `SO_REUSEADDR` kullanılmaz (Windows'ta başka programın aynı kapıyı elinden almasına izin verir); süresi dolan `recv`
soketi belirsiz bırakır ve kapatılması istenir (Winsock, "SOL_SOCKET socket options"), o yüzden süre okumadan önce `WSAPoll`da beklenir. Ad sunucuları `GetNetworkParams`tan, kök
sertifikalar Windows'un listesinden gelir; listede olmayan kök Windows'tan istenir (`CertGetCertificateChain`) ve kökün kendisi geri verilir. İki yolda da `standart/bağlantı`
aynı kaynaktır: işletim sistemine bağlı bilgi tek yerleşikten (`uçSistem`) okunur, sanal makinenin Windows'ta `/etc/resolv.conf` varmış gibi davranması kalktı.

**Dosya biçimi.** PE32+, dört bölüm (kod ve sabitler, içe aktarma tablosu, sıfır dolu veri, boş yer düzeltme tablosu). İşlevler içe aktarma tablosuyla bağlanır, çalışırken aranmaz; yalnız
gerçekten kullanılanlar yazılır.

**Adresi değişen program (ASLR, adım 6; Linux'ta da).** Saldırgan bir bellek hatası bulsa bile atlayacağı kodun yerini bilemesin diye programın adresini işletim sistemi seçer. Yükleyiciye düzeltilecek
yer listesi vermek yerine dosyada mutlak adres hiç bırakılmadı: kod komuta göre uzaklık kullanır, yığın izi çizelgeleri kodun başına göre uzaklık tutar, değer olarak verilen fonksiyonların sabit
blokları başlangıçta kurulur. Linux programı `ET_DYN`dir, görevli programda `fs` tabanı ana akışta da durumun başını gösterir. Windows'ta `DYNAMIC_BASE`, `HIGH_ENTROPY_VA` ve tek boş blokluk
`.reloc` vardır. Çekirdek (`--çekirdek`) sabit adreste kalır. Üreticiye giren "verinin yeri" bilgisi kalktı: kod tek geçişte yazılır, uzaklıklar en sonda konur.

**Pencere.** Çift tıklanan konsol programı bitince pencere kapanır, öğrenci "çalışmadı" sanır. Konsol yalnız bizimse (`GetConsoleProcessList` = 1) ve girdi de çıktı da konsolsa, program biterken
"Kapatmak için Enter'a basın." yazıp bekler. Komut satırından ya da başka programdan başlatılınca beklemez.

## 3. Sessizce yanlış çalışacak yerler

| Konu | Bakılmazsa |
|---|---|
| Konsola yazılan 64 KB'lık tampon bir harfin ortasında bölünür | Türkçe harf `?` olur; yarım baytlar sonraki yazıma taşınır |
| `ReadConsoleW` satırı `\r\n` ile bitirir, Ctrl-Z girdi sonudur | `oku()` sonunda görünmeyen karakter, sayıya çevrilemeyen girdi |
| Dosya konumu: `Pread`/`Pwrite` Windows'ta dosyanın imlecini de oynatır | açık dosyada sıradaki okuma yanlış yerden |
| Silinen ama açık duran dosya, açık dosyanın üstüne ad değiştirme | Linux'ta olur, Windows'ta hata; `dosya.yaz`ın bölünmez kaydı buna dayanır |
| Büyük küçük harf ayırmayan adlar, `CON`, `NUL`, sondaki nokta ve boşluk | başka dosyaya yazma |
| `\` ile `/` | yol parçalayan kod |
| Bağlantı noktaları (junction) | ağaç silen kod **başka klasörü siler** |
| `MEM_COMMIT` dokunulmasa da toplam bellekten düşer | az bellekli makinede "bellek yetmedi" |

## 4. Adımlar

1. **Hesap, `yaz`, panik, çıkış**: PE, içe aktarma tablosu, yığın, konsola yazma. Ölçülür: yığın boyları, sınır derinlikte panik, `.pdata`sız çalışma (araştırma §9: 1, 2, 3, 5).
2. **Bellek, girdi, argüman, saat, rastgele.** Öğrencinin tahmin oyunu ve not hesabı bu adımda çalışır. Ölçülür: büyüyen dizide kopyanın bedeli (§9: 4, 6, 7).
3. **Windows'un kendisinde `entobi derle`** ve çift tıklama; indirilen dosyada uyarılar (§9: 8, 9, 10; kurulu Windows ister).
4. ✔ **Dosya ve klasör** (28.12.2026; `src/yerel/windows_dosya.rs`), ham `dosyaEşle` dahil.
5. ✔ **Görev, soket, web, `standart/istek`** (28.12.2026; `src/yerel/windows_ag.rs`).
6. ✔ **ASLR** (Linux'ta da; 28.12.2026).

Yayım ayrı karardır; adım 3 bitmeden duyurulmaz.

## 5. Sınama

- `testler/`deki her program `--hedef windows` ile derlenir, gerçek Windows'ta koşulur (`windows_sina.py`nin düzeni); çıktı ve çıkış kodu Linux'taki yerel programınkiyle aynı olmalıdır.
  Reddedilenler sayılır ve nedeniyle yazılır.
- Rastgele sınamaların programları (`yerel_bulanik.py`, `deger_bulanik.py`, `esle_bulanik.py`…) yüzer yüzer paketlenip tek açılışta koşulur.
- Bellek denetim kipi (`ENTOBI_YEREL_DENETIM=1`) burada da çalışır.
- Bilinçli hata ölçümü ara katmanın kendisine yapılır.

## 6. Bu öneride olmayan

Pencereli program (düğme, resim), simge ve sürüm bilgisi, imza (para; kullanıcı kararı), arm64 Windows, 32 bit Windows, başka program başlatma (sıradaki iş).

## 7. Ölçümler (28.12.2026, Windows 10 22H2 kurulum ortamı, QEMU)

- **Doğruluk.** Depodaki yerelde derlenen 410 programdan 350'si Windows'ta da derlenir; 348'inin çıktısı ve çıkış kodu Linux'takiyle aynı, kalan 2'si bilerek geçersiz adrese dokunan
  çekirdek sınamaları (iki sistem de programı kapatır). Reddedilen 60'ı görev, dosya ve soket ister (Y002). Rastgele programlar: `yerel_bulanik.py` 500, `esle_bulanik.py` 150,
  `dongu_bulanik.py` 200 (tohum 201), fark 0.
- **Konsol, girdi, komut satırı** (`windows_sina.py --konsol`; ölçüt aynı kaynağı koşan `entobi.exe`): 161 komut satırı, dosyadan ve borudan 780 bin harf, klavyeden Türkçe harf, emoji,
  1500 harflik satır, Ctrl+Z; hepsi aynı. Çift tıklanmış gibi açılan program pencerede bekler, Enter ile kapanır, çıkış kodu değişmez.
- **Başlıktaki sürüm.** İşletim sistemi ve altsistem sürümü 10.0 yazılınca Windows 10'un yükleyicisi dosyayı `0xC000007B` ile geri çevirdi; 6.0 yazılınca çalıştı. Yığın boyu (434 MB'a
  dek), içe aktarma tablosunun yeri, `RELOCS_STRIPPED` sonucu değiştirmedi. `.pdata` olmadan sorun görülmedi.
- **Bellek.** 20 milyon öğeye büyüyen dizi: kopyayla 290 ve 142 ms, yerinde büyüyünce 90 ve 82 ms (Linux 34 ve 56). Metin dizisi, harita, küçük diziler ve `fib(38)` Linux'la aynı düzeyde.
- **Klavye.** Windows tek okumada istenenden uzun satırın artanını attı (1000 birim istenince 1500 harflik satırın sonu kayboldu); 4096 birim istenir, `entobi.exe` de öyle.
- **Windows'un kendisinde `entobi derle`** (`windows_sina.py --burada`): depodaki programlardan üç hedefte (Windows, x86-64 ve arm64 Linux) üretilen 1174 dosyanın hepsi Linux'ta üretilenle bayt bayt aynı. Çalışan programın üzerine
  yazılamaz (Windows'un kuralı); ileti pencereyi kapatmayı söyler, yarım dosya kalmaz. İlk koşuda 6 dosya farklıydı: modülün tam yolu programa giriyordu, yazanın kullanıcı adıyla
  birlikte. Dosya kullanan Linux programlarının 10'u da farklıydı: Linux hata kodlarının anlamı derlemenin yapıldığı bilgisayara soruluyordu. İkisi de düzeltildi.
- **Dosya ve klasör** (`windows_sina.py --dosya`; gerçek NTFS, ölçüt aynı programı koşan `entobi.exe`): 620 rastgele koşu, 15.500 işlem (tohum 5, 6, 8, 9) fark 0; hata iletileri ve klasörlerin
  son hâli (öznitelikler, içerik) dahil. Yol işlevleri 20.000 rastgele yolda Python'un `ntpath`iyle aynı. Depodaki 410 programdan artık 364'ü derlenir, 362'si Linux'takiyle aynı.
- **Silerken saldırı.** Silinen ağacın içindeki klasör, dışarıyı gösteren bağlantıyla sürekli değiştirilir (40 koşu, 5.345 takas): dışarıdaki dosyalara dokunulmadı. Aynı sınama, bağlantı
  koruması bilerek kaldırılınca 15 koşunun 2'sinde dışarının silindiğini gösterdi.
- **Yayımlanmış sürümde bulunan yanlış.** `ağacıSil("C:/")`, `("C:")`, `("a\\..")` 0.4.1'in Windows sürümünde çalışılan klasörün içini siliyordu: yol işlevleri `\` ve sürücüyü tanımıyor, "adı yazılmamış
  yol silinmez" denetimi atlanıyordu. Düzeltildi; 16 böyle yol her koşuda ayrıca sınanır. Ders: iki yolun aynı olması doğru olduğunu göstermez, güvenlik sözü ayrıca yazılıp sınanır.
- **Dosya sınamasının gücü.** Dosya katmanına 40 bilinçli hata kondu (tohum 1, hata başına 80 koşu): 38'i yakalandı. Kalan ikisinden biri davranışı değiştirmiyor (Windows'un her zaman
  yazdığı sözcüğün ilk değeri); öteki dosyanın kuruluş gününü bozuyordu, sınama artık ona da bakıyor ve yakalıyor.
- **Görev.** Depoda adında ya da yolunda `gorev` geçen, derlenen 24 programın 23'ü (öteki Linux'un `/proc` klasörünü okur) ve 2100 rastgele görevli program (`gorev_bulanik.py`, tohum 301, 302) Linux'takiyle aynı. Altı görev aynı girdiyi
  dosyadan ve borudan birlikte okudu, satır kaybı yok. 10.000 görev art arda: en çok 1 MB bellek, 43 tutamaç. Açıp kapamak 58 µs (Linux 12 µs); iki çekirdekte iki görev, tek görev kadar sürdü.
- **Ağ.** Depoda Windows için derlenen 404 programın 402'si Linux'takiyle aynı, kalan 2'si yukarıdaki geçersiz adres sınamaları; reddedilen 8'i `dosyaEşle` ister. Sınama bu bilgisayarda, program
  gerçek Windows'ta koşar, arada küçük bir köprü vardır (`sinav/deney/windows_kopru.rs`). `web_bulanik.py --windows`: 32.000 istek (tohum 405, 406, 413) ve 16 senaryo (susan istemci, 64 bağlantı
  sınırı, sıfırlama, panikte 500), derlenen program = `entobi.exe` = Linux, bayt bayt. `istek_bulanik.py --windows`: 6.000 istek (tohum 402, 412; üçte biri `https`, çoğu bozuk
  yanıt), model ile fark 0. Aynı makinede küçük yanıt ortalama 0,24–0,45 ms (Linux 0,11), 1 MB 7 ms (Linux 2,8).
- **Ağ sınamasının gücü.** `windows_ag.rs`e 30 bilinçli hata kondu: ilk ölçümde 18'i yakalandı. Yaşayan 12'nin 4'ü kök sertifika isteme yolundaydı: `entobi.exe` önce koştuğu için kök Windows'a zaten
  inmişti, derlenen programın kendi isteme kodu hiç koşmuyordu. Sıra çevrildi, kök arada silinir, tanınmayan kökün iki programda da geri çevrildiğine bakılır; o yola konan 11 hatanın 9'u yakalanır.
  Kalanlar davranışı değiştirmez: Windows'un okumadığı argüman, tek öğeli listede "hepsi" yerine "biri", kullanılmayan sonuç.
- **Yanıltan köprü.** Köprünün kendisi Windows'ta iki kez yanlış sonuç gösterdi: süreli `recv` 24.000 bağlantının birinde yanıtı yitirdi, 16.000 geçici kapı 12.000 istekte tükendi. İkincisi
  program yazanı da ilgilendirir: saniyede yüzlerce kısa bağlantı açan istemcide Windows "adres kullanımda" der. Süreli okumanın Entobi programında veri yitirdiği görülmedi (240.000 bayt,
  72.000 dolan süre); belge kapatılmasını istediği için yine de değiştirildi.
- **Ham bellek.** `dosyaEşle` `CreateFileMappingW` ve `MapViewOfFile` ile eşler; başı 64 KB'ın katı olmalıdır (Linux'ta 4 KB). `testler/bellek`teki 19 program ve 700 rastgele program
  (`bellek_bulanik.py`, tohum 652) Linux'takiyle aynı; programın dosyaya yazdığı baytlar da karşılaştırılır.
- **ASLR.** Linux'ta 4.000 açılışta 4.000 ayrı adres, 28 bit. İlk yazılışta veri koddan 256 MB uzaktaydı: Linux böyle büyük bir programı 2 MB'a hizaladı, rastgelelik 19 bite indi (1.000 açılışta
  bir çakışma); veri kodun ardındaki sayfaya alınınca düzeldi. Windows'ta altı kopyanın altısı ayrı adreste (`0x7ff6…`); Windows adresi her açılışta değil, dosya belleğe ilk alındığında seçer.
  Hız: `olcum/rust` programlarının dokuzunda komut sayısı aynı, yavaşlayan yok. Doğruluk: 404 program gerçek Windows'ta, 396 program arm64'te ve en eski x86-64'te aynı.
- İlk bağlantısını aynı anda kuran görevler (28.12, sürüm öncesi `--ağ` yinelemesinde bulundu): ağ kütüphanesi açılırken başka görevin istediği soketi Windows bazen 10107 ile geri çeviriyordu;
  16 görevli programın 100 koşusundan 17'sinde bir bağlantı boş yere düşüyordu. Artık her görev açılışın bitmesini bekler: 200 koşuda 0. `--ağ` bunu 25 koşuyla dener.
- Ölçülmedi: Windows 11, gerçek (sanal olmayan) bilgisayar, Defender ve SmartScreen (adım 3).
