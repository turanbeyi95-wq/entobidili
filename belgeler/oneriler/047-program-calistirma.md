# Öneri 047 — başka program çalıştırma (`standart/program`)

Durum: **yapıldı** (28.12.2026; adım 3 onu isteyen programı bekliyor) · Dayanak: Entobi ile yazılamayan gerçek programlar (§1), `bilim/11-guvenlik.md` §2.4 · Bağımlı: 001 (hata), 041 (arm64), 045 (Windows)

## 1. İsteyen

- `sinav/kosucu.py` (LLM sınavı) yalnız bu yüzden Python'dur: başka programı çalıştırır, girdisini verir, süresini sınırlar (`belgeler/LLM_SINAVI.md`).
- Depodaki her araç aynı şeyi ister: `olcum/`, `surum/` ve `sinav/` betiklerinde program çalıştıran 60'tan çok yer var; hepsi "çalıştır, bitmesini bekle, çıktısını al".
- Yedek alan, `git` ya da `ffmpeg` çağıran küçük program, bir betik dilinden beklenen ilk iştir. Bugün Entobi'de yazılamaz; kütüphaneyle de olmaz, işletim sistemi kapısı gerekir.

## 2. Biçim

```entobi
kullan standart/program

sabit ç = dene program.çalıştır("git", ["log", "--oneline", "-5"])
yaz(dene ç.metni())
```

```entobi
sabit ç = dene program.çalıştır("ffmpeg", ["-i", "-", "-f", "wav", "-"],
    girdi: ses,                  // baytlar; verilmezse girdi boştur
    klasör: "calisma",           // verilmezse bu programınki
    ortam: ["TZ": "UTC"],        // bu programınkine eklenir
    süre: 30_000,                // ms; verilmezse sınırsız
    enÇok: program.YÜZ_MB        // toplanan çıktının sınırı
)
```

- `Çıktı`: `çıkan: dizi<bayt>`, `hata: dizi<bayt>`, `metni()`, `hataMetni()`.
- `ekran: doğru`: çıktı toplanmaz; program bu programın ekranını ve klavyesini kullanır (düzenleyici, ilerleme çubuğu).
- `program.ortam("HOME") -> metin?`: ortam değişkeni.

| Hata (`ProgramHatası`, `genişler`) | Ne zaman |
|---|---|
| `Bulunamadı(ad)` | program yok |
| `Başlatılamadı(ad, açıklama)` | izin yok, klasör yok, argümanlar çok uzun, Windows'ta `.bat` |
| `Başarısız(ad, kod, çıktı)` | 0'dan başka kodla bitti (eksi kod: durduran sinyal); iletisi hata çıktısının son dolu satırını taşır |
| `SüreDoldu(ad, süre, çıktı)` | süre doldu, program durduruldu; o ana dek yazdıkları `çıktı`dadır |
| `ÇokÇıktı(ad, sınır)` | çıktı sınırı aştı, program durduruldu |

## 3. Kararlar

| Karar | Neden | Öteki diller |
|---|---|---|
| Argümanlar her zaman dizidir; kabuk satırı alan biçim **yoktur** | Kabuk enjeksiyonu (CWE-78) ancak kabukla olur. İsteyen `çalıştır("sh", ["-c", …])` yazar, görünür | Python `shell=True`, PHP `exec`: sınıfın kaynağı |
| 0'dan başka kod **hatadır** | Bakılmayan kod, "yedek alındı" sanılan alınmamış yedektir. Kodla iş gören (`grep` 1: bulunamadı) `yakala`da alır, çıktı da oradadır | Python `check=False` varsayılanı denetçilerin uyardığı bir yanlış; Go ve Node hata verir. `istek`te 404 hata değildir, çünkü yanıt gelmiştir |
| Girdi verilmezse boştur, klavye değil | Parola ya da onay bekleyen program sonsuza dek asılı kalmaz | Python ve Go klavyeyi devreder ya da boş verir, karışık |
| Yalın ad yalnız `PATH`in **tam yollu** klasörlerinde aranır; çalışılan klasörde aranmaz | İndirilenler klasöründeki `git.exe` çalışmasın | Go 1.19'da bu yüzden kırıcı değişiklik yaptı (`ErrDot`); Windows'un kendisi önce oraya bakar |
| Bölü geçen ad (`./araç`) yazılan klasöre göredir, `klasör:`e göre değil | `klasör:` verilince hangi dosyanın çalışacağı değişmesin | Python belgesi "işletim sistemine göre değişir" der |
| Windows'ta `.bat` ve `.cmd` reddedilir | `cmd.exe`nin kaçış kuralları güvenle yazılamıyor: 2024'te Rust, Node, PHP, Haskell aynı açığı verdi (CVE-2024-24576), Rust'ın ilk düzeltmesi de aşıldı (CVE-2024-43402) | Rust kaçışlamayı deniyor, yapamazsa hata |
| Program bitince okuma biter; torunun açık tuttuğu boru beklenmez | Arka planda süren torun yüzünden bekleme kilitlenir | Go sonradan `WaitDelay` ekledi; Python hâlâ bekler |
| `süre` dolunca torunlar da durur; bu program ölürse çalıştırdığı da durur | Geride işlemciyi yiyen kopya kalmasın | Python yalnız çocuğu durdurur |
| Çıktı ve hata birlikte okunur | Birini okurken öteki dolarsa iki program birbirini bekler | Python `communicate` bunun için var; elle okuyan kilitlenir |

**Acemi ne görür:** `program.çalıştır("ls -l", [])` → `'ls -l' adında bir program yok; argümanlar ayrı yazılır: çalıştır("ls", ["-l"])`.

## 4. Yapı

Uç işlevler azdır, gerisi `standart/program.ent`te Entobi ile yazılır (arama, süre, sınır, Windows'un argüman yazımı, iletiler):

| Uç | İş |
|---|---|
| `uçOrtam(ne) -> dizi<bayt>` | 0: bütün ortam değişkenleri (`AD=değer` ve sıfır); 1: çalışılan klasör |
| `uçProgramAç(paket, aday, argüman, ortam sayısı, kip, girdi) -> tam` | adayları sırayla dener, ilk açılanı başlatır; numara ya da eksi hata kodu (klasörünki 1.000.000 fazlasıyla; Windows'un kendi kodları 10.000'den başlar). Kip 1: kendi grubunda, 2: ekranla |
| `uçProgramOku(değiştir tampon, no, ms) -> tam` | bir olay bekler: okunan bayt (hata çıktısınınki 2³² fazlasıyla), 0 bitti, eksi kod |
| `uçProgramİşi(no, ne) -> tam` | 0: durdur; 1: bitiş kodunu al ve bırak |

**Linux.** `clone(CLONE_VM | CLONE_VFORK | CLONE_PIDFD)`: bellek kopyalanmaz, bu programın boyu ne olursa olsun başlatma aynı sürer (glibc `posix_spawn`ın yolu).
Çocuğun kodu ayrı bir yordamdadır, bekleyen ana akışın yığınına yazmaz. `execve` hatası, başarıda kendiliğinden kapanan bir borudan gelir. Girdi bellekte bir dosyadır
(`memfd_create`): dolan boru ve kapanan borunun `SIGPIPE`ı yoktur. Bitiş `pidfd` ile, borularla aynı `ppoll`da beklenir (çekirdek 5.4 ve sonrası).
`süre` verilince çocuk kendi grubundadır, grup durdurulur; verilmeyince bu programın grubundadır, parola soran program klavyeyi kullanabilir.

**Windows.** `CreateProcessW`; ad tam yoldur, `lpApplicationName`de verilir: Windows'un kendi araması (önce programın, sonra çalışılan klasör) hiç işlemez. Yalnız üç uç devredilir
(`PROC_THREAD_ATTRIBUTE_HANDLE_LIST`): aynı anda iki görevin başlattığı programlar birbirinin borusunu tutmaz. Program, doğduğu anda bir iş nesnesindedir (`PROC_THREAD_ATTRIBUTE_JOB_LIST`,
`KILL_ON_JOB_CLOSE`): süre dolunca ya da bu program ölünce başlattıklarıyla durur; olağan bitişte sınır kaldırılır, geride bıraktığı yaşar. Borular rastgele adlı ve örtüşmelidir
(adsız boruda "ya veri gelsin ya program bitsin" beklenemez); dört olay tek `WaitForMultipleObjects`tedir. Argümanları tek metne `program.ent` yazar (`CommandLineToArgvW`nin böldüğü biçim).
Ad `.exe`, `.com`, `.bat` ya da `.cmd` ile bitmiyorsa önce `.exe`, sonra `.com` denenir; toplu iş, yol Windows'un düzelttiği biçime (`a.bat. ` → `a.bat`) getirildikten **sonra** son dört
harfinden tanınır, çünkü Rust'ın ilk düzeltmesi buradan aşılmıştı. Ortam satırları adlarının büyük harfli biçiminin kod sırasındadır (Türk alfabesinin değil); `Path` ile `PATH` aynıdır.

**Sanal makine.** Linux'ta Rust'ın `std::process`i, Windows'ta yerel yolla aynı çağrılar (`src/windows_program.rs`); olaylar aynı uçlardan geçer.

## 5. Sıra ve bitti ölçütü

1. Linux: sanal makine, x86-64, arm64.
2. Windows.
3. Konuşarak çalışma (`başlat`, yaz, oku, bekle): onu isteyen bir program yazılınca; olay uçları buna göre kuruldu.

Bitti: rastgele argüman, girdi, çıktı boyu, bitiş kodu, süre ve torun içeren çalıştırmalar sanal makine = yerel = Python modeli; Windows'ta argümanlar Windows'un kendi çözücüsüyle
(`CommandLineToArgvW`) geri okunur; bilinçli hata ölçümü; geride süreç, açık numara ve bellek kalmadığı sayılarak gösterilir; başlatma süresi Python ve Rust ile ölçülür.

## 6. Yapılmayan

Kabuk satırı, boru hattı (`a | b`; çıktı ötekine `girdi` verilir), kullanıcı değiştirme, sinyal seçme, sahte uçbirim (pty).

## 7. Ölçümler

**Linux (28.12.2026).** Rastgele çalıştırmalar (`sinav/deney/program_bulanik.py`: argüman, ortam, klasör, girdi, iki borudan büyük çıktı, bitiş kodu, sinyal, geride kalan torun, süre,
çıktı sınırı) sanal makine = yerel = model: 2000'er çalıştırma, tohum 2, 3, 4; arm64 öykünücüde tohum 6. Fark yok, geride süreç kalmadı.

| `/bin/true`, 2000 kez, tek çekirdek | µs |
|---|---|
| Rust | 210 |
| Entobi (yerel) | 285 |
| Python | 295 |

Süre bu programın belleğinden bağımsızdır (1000 MB doluyken de aynı). Rust'la aradaki farkın 41 µs'si `[0; 65_536]` tamponunun doldurulmasıdır: ayrı iş, `standart/giris.ent`.

**Windows (28.12.2026).** `windows_sina.py --program`: rastgele çalıştırmalar gerçek Windows'ta, derlenen program = `entobi.exe` = model: tohum 5 (1000), 6 (500), 13 (300), 703 (500), fark yok.
Argümanlar hem Rust'ın hem Windows'un kendi çözücüsüyle (`CommandLineToArgvW`) aynen geri okunur. Koşu sonunda artan tutamaç ve süresi dolan işten kalan süreç yok; olağan bitenin geride
bıraktığı torunların hepsi yaşadı. Program sınama boyunca rastgele durdurulup sürdürülür: çıktının son parçası ile bitiş aynı ana denk gelince de hiçbir bayt yitmedi.

**Sınamaların gücü** (bilerek bozulan kaynak):

| | Bozulan | Yakalanan | Kalanı |
|---|---|---|---|
| Linux (`bilincli_hata.py program 50 7`) | 50 | 30 | davranışı değiştirmiyor (kullanılmayan ikinci dönüş, 1 ms fark, oluşmayan durum) |
| Windows (`yerel/windows_program.rs`) | 40 | 31 | davranışı değiştirmiyor |

Ölçüm iki kez yanlış başladı, ikisini de sağlam programı aynı düzenekte koşturmak gösterdi: önce hiçbir bozuk program koşmamış, hepsi "yakalandı" sayılmıştı (40/40); sonra "sağlam" sanılan program
önceki turun son bozuk derlemesiydi (`rsync` eski tarihi geri koyar, `cargo` yeniden derlemez). Gerçek sayı ilk turda 24/40 idi; yaşayanlar iki sınama boşluğunu gösterdi (bitiş anındaki son parça, torunun yaşaması).
