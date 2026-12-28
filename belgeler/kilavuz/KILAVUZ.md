# Başlarken

## Entobi nedir

Entobi, komutları, hata mesajları ve kütüphanesi Türkçe olan bir programlama dilidir. Bir **program**, bilgisayara ne yapacağını adım adım söyleyen metindir. Entobi programları `.ent` uzantılı düz metin dosyalarına yazılır ve `entobi` adlı araçla çalıştırılır.

Entobi **statik tiplidir**. Her değerin bir **tipi** (türü) vardır: `42` bir tam sayıdır, `"merhaba"` bir metindir. Statik tipli olması, tiplerin program çalışmadan önce denetlenmesi demektir: bir metni sayıyla çarpmaya kalkan program hiç çalışmaz, Entobi hatayı satırıyla birlikte önceden gösterir. Çoğu yerde tipi yazmanız gerekmez, Entobi değerden kendisi çıkarır.

Entobi bir programı çalıştırmadan önce **derler**: metni okur, denetler ve kendi sanal makinesinin anladığı basit komutlara (**bayt kodu**) çevirir. Bu adımları siz görmezsiniz; `entobi program.ent` yazdığınızda hepsi birlikte olur. İsterseniz `entobi derle` ile programı doğrudan işlemcinin komutlarına çevirip Entobi kurulu olmayan bilgisayarda da çalışan tek bir dosya elde edersiniz. Entobi, Rust diliyle yazılmıştır ve dışarıdan hiçbir kütüphaneye ihtiyaç duymaz; tek bir program dosyasıdır.

Kılavuzda sık geçen birkaç sözcük:

| Sözcük | Anlamı |
|---|---|
| kaynak dosya | Entobi kodunun yazıldığı `.ent` dosyası |
| değer | `42`, `"merhaba"`, `doğru` gibi bir veri parçası |
| değişken | bir değere verilen ad; değeri sonradan değişebilir |
| fonksiyon | adı olan, istendiğinde çalıştırılan kod parçası |
| yerleşik | Entobi'nin içinde hazır gelen, tanımlamadan kullanılan fonksiyon (`yaz` gibi) |
| tanı | Entobi'nin verdiği hata ya da uyarı mesajı |
| terminal | komut yazılan pencere (Linux'ta "Uçbirim") |
| çıkış kodu | bir program bitince işletim sistemine bıraktığı sayı; 0 "sorunsuz bitti" demektir |

## Bu kılavuz nasıl okunur

Kılavuzdaki örnekler renkli kutular içindedir:

- **Program** kutusu Entobi kodunu gösterir. Anahtar sözcükler mavi, metinler yeşil, yorumlar gri yazılır.
- **Çıktı** kutusu programın ekrana yazdıklarını gösterir.
- **Derleyicinin yanıtı** kutusu, programda bilerek bırakılmış bir hatanın Entobi'deki karşılığını gösterir.
- **Terminal** kutusunda `$` ile başlayan satır sizin yazdığınız komuttur (`$` işaretini yazmazsınız); altındaki satırlar ekrana gelen yanıttır.
- **Yazım kalıbı** kutusu bir kuralın genel biçimini gösterir; olduğu gibi çalıştırılmaz.
- Kırmızı kutular hata ve panik çıktısını, sarı kutular uyarıları gösterir.

Kutulardaki çıktıların hiçbiri elle yazılmadı: kılavuz üretilirken her örnek Entobi {{surum}} ile gerçekten çalıştırıldı ve çıktısı olduğu gibi alındı. Rastgele sayı, saat ya da süre yazan örneklerin çıktısı sizde farklı olur. Çıktılarda geçen `~/proje`, örneklerin çalıştırıldığı klasördür; sizde kendi klasörünüzün yolu görünür.

## Lisans

Entobi ücretsizdir ve **Apache Lisansı 2.0** ile dağıtılır: her amaçla kullanabilir, değiştirebilir, dağıtabilirsiniz. Entobi ile yazdığınız program sizindir; Entobi'nin lisansını ona eklemeniz gerekmez. Türkçe özeti `LISANS`, bağlayıcı metni `LICENSE` dosyasındadır.

## Entobi'yi kurmak

**Linux.** Hazır paket (`entobi-…-linux-x86_64.tar.gz`) 64 bit Intel/AMD işlemcili bilgisayar içindir ve başka bir şey kurmanızı istemez. Paketi açıp içindeki kurma betiğini çalıştırın; yönetici parolası gerekmez:

```kalıp
tar xzf entobi-…-linux-x86_64.tar.gz
cd entobi-…-linux-x86_64
./kur.sh
```

`entobi` komutu `~/.local/bin` klasörüne kopyalanır. Kurmadan denemek için paketin klasöründe `./entobi ornekler/merhaba.ent` yazmak yeter.

**Windows.** Hazır paket (`entobi-…-windows-x86_64.zip`) 64 bit Windows 10 ve 11 içindir. Zip dosyasına sağ tıklayıp **Tümünü ayıkla** deyin, çıkan klasördeki `kur.cmd` dosyasına çift tıklayın; yönetici parolası gerekmez. Sonra yeni bir Komut İstemi penceresi açıp `entobi` yazın. Program imzalı olmadığı için Windows bir uyarı gösterebilir; paketteki `OKU.txt` bunu anlatır.

Windows'ta bilinmesi gerekenler:

- `entobi derle program.ent`, `program.exe` üretir ("derle --hedef" bölümü). Bu özellik yenidir: Windows 10'da denendi, Windows 11'de denenmedi.
- Programda yolları `/` ile yazın: `"C:/Belgeler/liste.txt"`. `\` metinde kaçış işaretidir, iki kez yazılır: `"C:\\Belgeler\\liste.txt"`.
- Güvenli bağlantıda Windows'un güvendiği kurumlar kullanılır; Windows listesini ilk gerektiğinde internetten tamamlar.

## Kaynak koddan derlemek

Bilgisayarda Rust araç takımının (`cargo` komutu) kurulu olması gerekir. Entobi'nin klasöründe şu komut çalıştırılır:

```kalıp
cargo build --release
```

Komut bitince çalıştırılabilir dosya `target/release/entobi` yolunda olur. Bu dosyayı komut aranan klasörlerden birine kopyalarsanız (örneğin `~/.local/bin/`) her klasörden yalnız `entobi` yazarak çalıştırabilirsiniz:

```kalıp
cp target/release/entobi ~/.local/bin/
```

Kopyalamazsanız komutu tam yoluyla yazarsınız: `./target/release/entobi merhaba.ent`. Bu kılavuzdaki örnekler kısa olsun diye yalnız `entobi` yazar.

## İlk program

Bir metin düzenleyicide `merhaba.ent` adlı bir dosya açıp şu tek satırı yazın:

```entobi-dosya merhaba.ent
yaz("Merhaba Dünya!")
```

Terminalde dosyanın bulunduğu klasöre gidip çalıştırın:

```kabuk
$ entobi merhaba.ent
```

`yaz`, Entobi'nin yerleşik fonksiyonudur: parantez içine verilen değeri ekrana yazar ve satırı bitirir. Çift tırnak içindeki yazı bir **metindir**.

Biraz daha uzun bir program; ayrıntıları 3. bölümde tek tek göreceksiniz:

```entobi
// İki eğik çizgiden sonrası yorumdur, Entobi okumaz.
değişken ad = "Ayşe"
değişken yaş = 17

eğer yaş >= 18 ise
    yaz("{ad} reşittir")
yoksa
    yaz("{ad} {18 - yaş} yıl sonra reşit olacak")
son

değişken toplam = 0
her sayı 1..=100 içinde
    toplam += sayı
son
yaz("1'den 100'e kadar toplam: {toplam}")
```

## Programın genel düzeni

- Her **deyim** (tek bir komut) ayrı satıra yazılır. Aynı satıra iki deyim yazmak isterseniz araya `;` koyarsınız.
- `eğer`, `her`, `fonksiyon` gibi sözcüklerle açılan her **blok** `son` ile kapanır.
- Bloğun içini 4 boşluk içeri yazmak gelenektir. Girinti zorunlu değildir ama okumayı kolaylaştırır; `entobi biçimle` girintiyi ve boşlukları kendisi düzeltir (2. bölüm).
- Bir satır işleçle (`+`, `ve`, `=` gibi), virgülle ya da açık parantezle bitiyorsa komut sonraki satırda sürer. `.` ile başlayan satır da bir önceki satırın devamıdır.
- `//` satırın kalanını, `/* … */` aradaki her şeyi yorum yapar. `/* */` yorumları iç içe olabilir.
- Dosyanın ilk satırına dil sürümü yazılabilir: `entobi 1`. Yazmazsanız 1 sayılır; dil ileride değişse de bugünkü programınız aynı anlama gelir.
- Büyük ve küçük harf farklıdır: `Ad` ile `ad` iki ayrı addır. Adlarda Türkçe harfler kullanılabilir.

```entobi
değişken a = 1; değişken b = 2      // aynı satırda iki deyim
değişken uzun = a + b +
    10 + 20                         // satır '+' ile bittiği için burada sürer
değişken yazı = "  boşluklu  "
    .kırp()                         // '.' ile başlayan satır öncekinin devamı
/* Çok satırlı yorum
   /* iç içe yorum */
   burada biter */
yaz(uzun, yazı)
```

# Terminal komutları

Bu bölüm `entobi` aracının bütün komutlarını ve bayraklarını anlatır. **Bayrak**, bir komutun davranışını değiştiren, `--` ya da `-` ile başlayan ektir (`--yaz` gibi).

## Genel bakış

| Komut | Ne yapar |
|---|---|
| `entobi dosya.ent [argümanlar]` | programı derler ve çalıştırır |
| `entobi çalıştır dosya.ent [argümanlar]` | aynısı; komut adı açıkça yazılır |
| `entobi derle dosya.ent [-o çıktı]` | programı tek başına çalışan bir dosyaya çevirir |
| `entobi derle --hedef arm64 dosya.ent [-o çıktı]` | programı 64 bit ARM işlemci (Raspberry Pi, telefon) için derler |
| `entobi derle --çekirdek dosya.ent [-o çıktı]` | programı, bilgisayarı işletim sistemi olmadan açan bir dosyaya çevirir |
| `entobi denetle dosya.ent` | yalnız hataları denetler, programı çalıştırmaz |
| `entobi denetle --güvensiz dosya.ent` | `güvensiz` gerekçelerini yerleriyle listeler |
| `entobi denetle --json [--stdin] dosya.ent` | tanıları editörlerin okuyacağı JSON satırları olarak verir |
| `entobi biçimle dosya.ent` | girintisi ve boşlukları düzenlenmiş metni ekrana yazar |
| `entobi biçimle dosya.ent --yaz` | düzenlenmiş metni dosyaya yazar |
| `entobi biçimle dosya.ent --denetle` | dosya düzenli değilse 1 ile biter, dosyaya dokunmaz |
| `entobi biçimle --stdin` | standart girdiyi düzenleyip ekrana yazar |
| `entobi düzelt dosya.ent` | tanıların otomatik düzeltmelerini dosyaya uygular |
| `entobi sına dosya.ent` ya da `klasör/` | adı `sına` ile başlayan fonksiyonları test olarak çalıştırır |
| `entobi sök dosya.ent` | üretilen bayt kodunu gösterir |
| `entobi sunucu` | düzenleyicilerin konuştuğu dil sunucusunu açar; elle çalıştırılmaz |
| `entobi sürüm` | sürümü yazar |
| `entobi yardım` | kısa kullanım metnini yazar |
| `entobi` | etkileşimli kabuğu açar |

## Program çalıştırmak

Bir programı çalıştırmanın iki yazımı vardır; ikisi de aynı işi yapar:

```kabuk
$ entobi merhaba.ent
$ entobi çalıştır merhaba.ent
```

Dosya adı `.ent` ile bitmiyorsa ya da bir komut adına benziyorsa `çalıştır` yazımını kullanın. Program çalışmadan önce derlenir; hata varsa hiç çalışmaz ve tanı gösterilir.

### Argümanlar

Dosya adından sonra yazılan sözcükler programa **argüman** olarak gider ve program içinde `argümanlar()` ile metin dizisi olarak okunur:

```entobi-dosya selam.ent
değişken adlar = argümanlar()
eğer adlar.boşMu() ise
    yaz("Kime selam vereyim? Örnek: entobi selam.ent Ayşe")
    çık(2)
son
her ad adlar içinde
    yaz("Merhaba {ad}!")
son
```

```kabuk
$ entobi selam.ent Ayşe Mehmet
$ entobi çalıştır selam.ent Zeynep
$ entobi selam.ent  #! çıkış=2
```

Son komutta program `çık(2)` ile bittiği için çıkış kodu 2'dir. Terminal kutularında sıfırdan farklı çıkış kodu ayrıca gösterilir.

### Standart girdi

Program, klavyeden ya da başka bir komuttan gelen satırları `oku()` ile okur. Girdi bitince `oku()` `yok` verir. `printf` ile birkaç satır gönderelim:

```entobi-dosya topla.ent
// Her satırda bir sayı okur, toplamlarını yazar.
değişken toplam = 0
değişken satırSayısı = 0
döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    toplam += satır.kırp().tam() yakala _ => 0
    satırSayısı += 1
son
yaz("{satırSayısı} satır, toplam {toplam}")
```

```kabuk
$ printf '10\n20\n12\n' | entobi topla.ent
```

### Çıkış kodları

Program bitince işletim sistemine bir **çıkış kodu** bırakır. Betikler ve otomatik denetimler bu sayıya bakar.

| Kod | Anlamı |
|---|---|
| 0 | program sorunsuz bitti |
| 1 | derleme hatası var ya da bir hata en dış düzeye kadar iletildi (`hata: …` iletisi) |
| 2 | komut yanlış kullanıldı (bilinmeyen komut, eksik dosya adı) |
| 101 | **panik**: programcı hatası (dizi sınırı aşıldı, sıfıra bölündü, `panik(...)` çağrıldı) |
| n | program `çık(n)` ile bitti |

## derle: tek başına çalışan program üretmek

`entobi derle` programı bilgisayarın işlemcisinin doğrudan anladığı komutlara çevirir ve çalıştırılabilir bir dosyaya yazar. Bu dosyanın çalışması için ne Entobi ne de başka bir kütüphane gerekir; kopyaladığınız bilgisayarda olduğu gibi çalışır.

```kabuk
$ entobi derle merhaba.ent
$ ./merhaba
```

Çıktı, bulunduğunuz klasöre kaynak dosyanın `.ent` uzantısız adıyla yazılır. Başka bir ad ya da klasör için `-o` bayrağı kullanılır:

```kabuk
$ entobi derle merhaba.ent -o selam
$ ./selam
```

- Program `entobi merhaba.ent` ile çalıştırıldığındakiyle aynı çıktıyı, aynı hata ve panik iletilerini, aynı çıkış kodunu verir. Hesap yoğun programlar genellikle birkaç kat hızlı çalışır.
- Argümanlar derlerken değil, çalıştırırken verilir: `./merhaba Ayşe 3`.
- `kullan` ile alınan dosyalar programın içine girer; yanında taşımanız gerekmez. Programın çalışırken okuduğu dosyalar (veri, ayar) içine girmez.
- Üretilen dosya, derlediğiniz bilgisayarın türü içindir: Linux'ta derlenen Linux'ta, Windows'ta derlenen Windows'ta çalışır. Başkası için üretmek sonraki bölümdedir. macOS desteklenmez.
- Bir hata iletisinde görünen dosya yolu, derlerken yazdığınız gibidir. Programı başkasına verecekseniz `entobi derle merhaba.ent` gibi kısa yolla derleyin; tam yol yazarsanız klasörlerinizin adı programın içinde kalır.
- Uyarılar derlerken gösterilir. Hata varsa dosya yazılmaz, önceki çıktı olduğu gibi kalır.
- Kaynağı değiştirince yeniden derlemeniz gerekir. Program yazarken `entobi dosya.ent`, bitmiş programı kullanırken ya da başkasına verirken `derle` uygundur.

Çıktının adı, program olmayan bir dosyaya denk gelirse o dosyanın üzerine yazılmaz:

```kabuk
$ entobi derle merhaba.ent -o merhaba.ent  #! çıkış=1
```

## derle --hedef: Windows, Raspberry Pi ve telefon için program üretmek

Masaüstü bilgisayarların çoğunda **x86-64** (Intel, AMD), telefonlarda ve Raspberry Pi gibi küçük bilgisayarlarda **arm64** işlemci vardır. Biri için üretilen program ötekinde çalışmaz. `--hedef` bayrağı hangisi için üretileceğini söyler; derlemeyi kendi bilgisayarınızda yaparsınız, başka araç kurmanız gerekmez:

```kabuk
$ entobi derle --hedef arm64 merhaba.ent -o merhaba-arm
```

Çıkan dosyayı 64 bit Linux kurulu Raspberry Pi'ye kopyalayıp orada `./merhaba-arm` ile çalıştırırsınız.

- Hedefler `x86-64`, `arm64` (ikisi de Linux için) ve `windows`tur. Bayrak yazılmazsa bu bilgisayarınki seçilir.
- Program iki işlemcide aynı çıktıyı, aynı hata ve panik iletilerini verir.
- arm64 programı Android telefonun komut satırında da çalışır. Ekranı ve düğmesi olan bir telefon uygulaması üretmez.
- 32 bit ARM (eski Raspberry Pi'ler ve 32 bit sistemler) desteklenmez.
- `--çekirdek` ile birlikte kullanılamaz: işletim sistemi olmadan açılan program yalnız x86-64 içindir.

**Windows programı.** Windows'ta `entobi derle` zaten `.exe` üretir; Linux'ta aynı dosyayı `--hedef windows` verir:

```kabuk
$ entobi derle --hedef windows merhaba.ent
```

Çıkan `merhaba.exe` tek dosyadır: 64 bit Windows 10 ya da 11 olan arkadaşınıza gönderirsiniz, onun Entobi kurması gerekmez.

- Çift tıklayınca açılan pencere, program bitince kapanmadan "Kapatmak için Enter'a basın." yazıp bekler. Komut İstemi'nden çalıştırınca beklemez.
- Dosya, görev, web sunucusu ve internet istekleri Linux'takiyle aynı çalışır.
- Program açıkken yeniden derlenemez, çünkü Windows açık programın dosyasını değiştirtmez: önce penceresini kapatın.
- Dosya imzalı değildir. İnternetten indirilen bir `.exe` ilk açılışta uyarı verebilir; Windows'un virüs denetimiyle nasıl karşılandığı henüz ölçülmedi.

## derle --çekirdek: işletim sistemi olmadan açılan program

Bir bilgisayar açılınca ilk çalışan büyük program işletim sisteminin **çekirdeğidir**: altında başka program yoktur, ekrana bile kendisi yazar. `--çekirdek` bayrağı Entobi programından böyle bir dosya üretir:

```entobi-dosya acilis.ent
kullan standart/ekran

ekran.renk(Sarı, Mavi)
ekran.temizle()
ekran.git(2, 10)
yaz("Merhaba dünya! Bu bilgisayarı Entobi açtı.")
```

```kabuk
$ entobi derle --çekirdek acilis.ent -o acilis
```

Dosyayı denemek için gerçek bir bilgisayarı yeniden başlatmanız gerekmez; **QEMU** adlı program bilgisayar içinde bilgisayar açar. Son satırdaki komut bir pencere açar, yazıyı orada gösterir.

- Program aynı programdır: diziler, yapılar, hatalar ve bütün denetimler olduğu gibi çalışır. `yaz` ekrana ve seri kapıya yazar; panik iletisi de orada görünür. Program bitince makine durur.
- Dosya, ağ, saat, klavye girişi (`oku`), `rastgele`, `argümanlar` ve görevler işletim sistemi ister; çekirdekte kullanılırsa program derlenmez (Y002).
- Bellek, makinenin boş belleğidir (en çok 3 GB). Biterse program `bellek yetmedi` panikiyle durur.
- Klavye, kesmeler ve UEFI ekranı bu sürümde yoktur: dosya QEMU'da ve eski usul (BIOS) açılan bilgisayarlarda çalışır.

```entobi-dosya sor.ent
değişken ad = oku()
yaz("Merhaba", ad ?? "dünya")
```

```kabuk
$ entobi derle --çekirdek sor.ent -o sor  #! çıkış=1
```

## denetle: çalıştırmadan denetlemek

`entobi denetle` programı derler ama çalıştırmaz. Uzun süren ya da dosyaya yazan bir programı çalıştırmadan önce hatasız olduğunu görmek için kullanılır.

```entobi-dosya kare.ent
fonksiyon kare(x: tam) -> tam
    döndür x * x
son
yaz(kare(7))
```

```entobi-dosya hatali.ent
değişken fiyat: tam = "on iki"
yaz(fiyat)
```

```kabuk
$ entobi denetle kare.ent
$ entobi denetle hatali.ent  #! çıkış=1
```

<!-- çıktıda: kare.ent: hata yok -->

Hata yoksa `dosya: hata yok` yazar ve 0 ile biter; hata varsa tanıları gösterir ve 1 ile biter. Uyarılar gösterilir ama çıkış kodunu değiştirmez.

### --json: editörler için

`--json` bayrağı her tanıyı tek satırlık bir **JSON** kaydı olarak yazar. JSON, programların birbirine veri aktarmak için kullandığı yaygın bir metin biçimidir; bu bayrak editör eklentileri içindir. Tanı yoksa hiçbir şey yazmaz.

```kabuk
$ entobi denetle --json kare.ent
$ entobi denetle --json hatali.ent  #! çıkış=1
```

Kayıttaki alanlar: `dosya`, `satir`, `sutun`, `bitis_satir`, `bitis_sutun` (konum), `duzey` (`hata` ya da `uyari`), `kod`, `mesaj`, `etiket`, `notlar`, `oneri` ve `duzeltmeler` (otomatik uygulanabilecek düzeltmeler).

`--stdin` eklenirse metin dosyadan değil standart girdiden okunur. Editör, kaydedilmemiş metni böyle denetletir; dosya adı yalnız iletilerde ve `kullan` yollarını çözmekte kullanılır:

```kabuk
$ cat hatali.ent | entobi denetle --json --stdin hatali.ent  #! çıkış=1
```

## biçimle: girintiyi ve boşlukları düzenlemek

`entobi biçimle` kodun yalnız boşluklarını değiştirir; programın yaptığı iş aynı kalır:

- Satır başı girintisi bloklara göre düzenlenir, satır sonundaki boşluklar silinir, art arda gelen boş satırlar teke iner.
- İşleçlerin iki yanına birer boşluk konur (`x=a*2` yerine `x = a * 2`), virgülün ve iki noktanın ardına bir boşluk, parantezlerin içine boşluk konmaz.
- Tırnak içindeki metinlere, yorumlara ve satırların nereden bölündüğüne dokunulmaz.
- Alt alta satırlarda elle hizaladığınız sütunlar korunur.

```entobi-dosya daginik.ent
fonksiyon not_hesapla( puan:tam )->metin
eğer puan>=50 ise
            döndür "geçti"
  son
      döndür "kaldı"
son


yaz (not_hesapla( 70 ))
```

Bayraksız kullanımda düzenlenmiş metin ekrana yazılır, dosya değişmez:

```kabuk
$ entobi biçimle daginik.ent
```

`--denetle`, dosyanın düzenli olup olmadığına bakar; düzenli değilse 1 ile biter, dosyaya dokunmaz. Otomatik denetimlerde kullanılır. `--yaz` düzenlenmiş metni dosyanın üzerine yazar:

```kabuk
$ entobi biçimle daginik.ent --denetle  #! çıkış=1
$ entobi biçimle daginik.ent --yaz
$ entobi biçimle daginik.ent --denetle
$ cat daginik.ent
```

`--stdin`, metni standart girdiden okuyup düzenlenmiş halini ekrana yazar; editörler bunu kullanır:

```kabuk
$ printf 'eğer doğru ise\nyaz("evet")\nson\n' | entobi biçimle --stdin
```

Dosyada söz dizimi hatası varsa biçimleme yapılmaz, hata gösterilir ve komut 1 ile biter.

## düzelt: otomatik düzeltme

Bazı tanılar, Entobi'nin kendisinin uygulayabileceği kesin bir düzeltme taşır. `entobi düzelt` bu düzeltmeleri dosyaya uygular, ardından kalan tanıları `denetle` gibi gösterir. Düzeltmeler yeni düzeltmeler doğurabildiği için iş birkaç turda yapılır. Program `kullan` ile projenin başka dosyalarını alıyorsa onlar da düzeltilir; standart kütüphaneye dokunulmaz.

```entobi-dosya ortalama.ent
kullan standart/zaman
değişken toplam = 7
değişken adet = 2
değişken ortalama: ondalık = toplam / adet
yaz("ortalama: {ortalama}")
```

Bu programda iki sorun var: `zaman` modülü hiç kullanılmıyor ve `toplam / adet` iki tam sayının bölümü olduğu için kesir atılıyor (3.5 yerine 3.0). Program çalışır ama Entobi uyarır:

```kabuk
$ entobi ortalama.ent
$ entobi düzelt ortalama.ent
$ cat ortalama.ent
$ entobi ortalama.ent
```

<!-- çıktıda: ortalama: 3.0 -->
<!-- çıktıda: ortalama: 3.5 -->
<!-- çıktıda: ortalama.ent: 2 düzeltme -->

`düzelt` iki düzeltme yaptı: kullanılmayan `kullan` satırını sildi ve bölmenin bir tarafını `.ondalık()` ile çevirdi. Program artık 3.5 yazıyor.

Düzeltme yoksa `uygulanacak düzeltme yok` yazılır. `düzelt` yalnız makineyle uygulanabilir düzeltme taşıyan tanıları değiştirir; örneğin `eger` yerine `eğer` (S024), `if` yerine `eğer` (S031) yazar; satırın biçimi değişecekse (`for`, `try`) yalnız doğru biçimi gösterir.

## sına: testleri çalıştırmak

Adı `sına` ile başlayan, parametre almayan fonksiyonlar **test** sayılır. Test, programın bir parçasının doğru çalıştığını denetleyen küçük fonksiyondur; içinde `doğrula(koşul, mesaj)` kullanılır. Ayrıntılar 5. bölümdedir.

```entobi-dosya fiyat.ent
fonksiyon kdvli(tutar: ondalık) -> ondalık
    döndür tutar * 1.2
son

fonksiyon sınaKdv()
    doğrula(kdvli(100.0) == 120.0, "100 TL'nin KDV'lisi 120 olmalı")
son

fonksiyon sınaYuvarlama()
    doğrula(kdvli(3.3) == 3.96, "3.30 TL'nin KDV'lisi 3.96 olmalı")
son

fonksiyon sınaSayıOkuma() fırlatır Hata
    doğrula(dene "42".tam() == 42, "\"42\" sayıya çevrilmeli")
son

fonksiyon sınaParametreli(x: tam)
    doğrula(x > 0, "test sayılmaz")
son
```

```kabuk
$ entobi sına fiyat.ent  #! çıkış=1
```

<!-- çıktıda: ✗ sınaYuvarlama -->
<!-- çıktıda: sınaParametreli: parametre aldığı için test sayılmadı -->

Her test ayrı çalıştırılır; başarısız olan, satırıyla gösterilir. Biri bile başarısızsa komut 1 ile biter. `sınaYuvarlama` başarısız oldu, çünkü ondalık sayılar bilgisayarda yaklaşık tutulur: 3.3 × 1.2 tam olarak 3.96 çıkmaz (3. bölüm, "Sayılar"). Para gibi değerler karşılaştırılırken önce yuvarlanır, örneğin `kdvli(3.3).biçimle(2) == "3.96"`. Parametre alan fonksiyon test sayılmaz ve bunun için bir not düşülür.

Bir klasör verilirse içindeki bütün `.ent` dosyaları sırayla denenir:

```kabuk
$ mkdir -p testler && cp fiyat.ent kare.ent testler/
$ entobi sına testler/  #! çıkış=1
```

<!-- çıktıda: 49 -->

`sına`, testlerden önce dosyanın en dış düzeyindeki kodu da çalıştırır (küresel değişkenler böyle hazırlanır). Yukarıda `kare.ent` içindeki `yaz(kare(7))` bu yüzden 49 yazdı.

## sök: bayt kodunu görmek

`entobi sök`, Entobi'nin programı çevirdiği bayt kodunu fonksiyon fonksiyon gösterir. Günlük kullanımda gerekmez; bir programın neden yavaş olduğunu merak edenler ve Entobi'yi geliştirenler içindir. Çıktı, her programa kendiliğinden yüklenen giriş modülünün fonksiyonlarıyla başlar; aşağıda yalnız son satırlar gösteriliyor:

```kabuk
$ entobi sök kare.ent  #! son=13
```

<!-- çıktıda: MulI -->
<!-- çıktıda: Call -->
<!-- çıktıda: Native -->
<!-- çıktıda: <ana> -->

Her satır bir komuttur: `satır 2` kaynak dosyadaki satırı, `MulI` tam sayı çarpmasını, `Call` bir fonksiyon çağrısını, `Native` yerleşik bir fonksiyon çağrısını gösterir. `<ana>`, dosyanın en dış düzeyindeki koddur.

## sürüm ve yardım

```kabuk
$ entobi sürüm
$ entobi --version
$ entobi yardım
```

Başka programlardaki alışkanlıklar için takma adlar da çalışır: `--sürüm`, `--version` ve `-v` sürümü; `--yardım`, `--help` ve `-h` yardımı yazar (aşağıda yardım metninin yalnız ilk satırı gösteriliyor):

```kabuk
$ entobi --sürüm
$ entobi -v
$ entobi --yardım  #! baş=1
$ entobi --help  #! baş=1
$ entobi -h  #! baş=1
```

## Etkileşimli kabuk

`entobi` hiçbir şey eklenmeden çalıştırılırsa **etkileşimli kabuk** açılır: yazdığınız her satır hemen çalıştırılır. Bir şeyi denemek için dosya açmaya gerek kalmaz. Bir ifadenin değeri kendiliğinden yazılır; tanımlanan değişkenler ve fonksiyonlar oturum boyunca kalır. Blok açan bir satırdan sonra istem `...>` olur ve blok `son` ile kapanınca çalışır. Hatalı bir satır oturumu bitirmez.

```etkileşimli
2 + 3 * 4
değişken ad = "Ayşe"
"Merhaba " + ad
ad.büyükHarf()
fonksiyon kare(x: tam) -> tam
    döndür x * x
son
kare(12)
kare("on iki")
yaz("bitti")
```

Kabuktan `çık(0)` yazarak ya da boş satırda Ctrl+D'ye basarak çıkılır. Tuşlar:

| Tuş | İşi |
|---|---|
| ← / → | imleci satırda kaydırır |
| ↑ / ↓ | önceki girdiler arasında gezinir (geçmiş) |
| Home, End, Ctrl+A, Ctrl+E | satır başına / sonuna gider |
| Backspace, Delete | harf siler |
| Ctrl+U | satırı siler |
| Ctrl+C | yazılmakta olan girdiyi iptal eder |
| Ctrl+D | boş satırda kabuktan çıkar |

Geçmiş, ev klasörünüzdeki `.entobi_gecmisi` dosyasında saklanır (en çok 1000 girdi), kabuk yeniden açıldığında ↑ ile ulaşılır.

## Türkçe harfsiz yazımlar

Türkçe klavyesi olmayan bir makinede komutlar Türkçe harfsiz de yazılabilir: `calistir`, `sok`, `sina`, `duzelt`, `bicimle`, `surum`, `yardim`.

```kabuk
$ entobi calistir merhaba.ent
$ entobi bicimle kare.ent --denetle
$ entobi duzelt kare.ent
$ entobi sina kare.ent
$ entobi sok kare.ent  #! son=3
$ entobi surum
$ entobi yardim  #! baş=1
```

Bu kolaylık yalnız terminal komutları içindir. Program içindeki anahtar sözcükler Türkçe harfleriyle yazılmalıdır (`eğer`, `döngü`); `eger` yazılırsa Entobi doğrusunu söyler (6. bölüm).

## Hatalı kullanım

Bilinmeyen bir komut ya da eksik dosya adı yazılırsa Entobi bir hata satırı ve kullanım metnini yazar, 2 ile biter:

```kabuk
$ entobi paketle merhaba.ent  #! çıkış=2 baş=3
$ entobi denetle  #! çıkış=2 baş=1
```

Var olmayan bir dosya çalıştırılmak istenirse komut 1 ile biter:

```kabuk
$ entobi olmayan.ent  #! çıkış=1
```

# Dilin komutları

Bu bölüm Entobi dilinin bütün anahtar sözcüklerini ve yapılarını örneklerle anlatır. **Anahtar sözcük**, dilin kendine ayırdığı sözcüktür; değişken ya da fonksiyon adı olarak kullanılamaz.

## Anahtar sözcükler

<!-- kapsam: anahtar -->

| Sözcük | Görevi | Anlatıldığı yer |
|---|---|---|
| `değişken` | değişken tanımlar | Değişkenler ve sabitler |
| `sabit` | değiştirilemeyen bir değer tanımlar | Değişkenler ve sabitler |
| `eğer` … `ise` | koşul: koşul doğruysa bloğu çalıştırır; değer beklenen yerde iki değerden birini seçer | Koşullar |
| `yoksa`, `yoksa eğer` | koşul tutmazsa çalışacak kısım; `eşle` içinde "diğer her durum" kolu | Koşullar, Çeşitler |
| `son` | açılan her bloğu kapatır | Programın genel düzeni |
| `döngü`, `döngü` … `iken` | sonsuz döngü ya da koşul doğru olduğu sürece dönen döngü | Döngüler |
| `her` … `içinde` | bir aralığın, dizinin, haritanın ya da metnin öğelerini sırayla dolaşır | Döngüler |
| `dur` | döngüden çıkar | Döngüler |
| `devam` | döngünün sonraki turuna geçer | Döngüler |
| `fonksiyon` | fonksiyon tanımlar (adlı ya da isimsiz) | Fonksiyonlar |
| `döndür` | fonksiyondan değer döndürür | Fonksiyonlar |
| `yapı` | alanları ve yöntemleri olan bir tip tanımlar | Yapılar |
| `öz` | yöntemin içinde nesnenin kendisi | Yapılar |
| `çeşit` | birkaç durumdan biri olan bir tip tanımlar | Çeşitler ve eşle |
| `eşle` | bir değeri kalıplarla karşılaştırıp uyan kolu çalıştırır; değer beklenen yerde o kolun değerini verir | Çeşitler ve eşle |
| `arayüz` | birkaç tipin ortak yöntemlerini tanımlar | Arayüzler |
| `uygula` | bir tipin bir arayüzü uyguladığını bildirir | Arayüzler |
| `fırlatır` | fonksiyon imzasında: "bu fonksiyon hata döndürebilir" | Hatalar |
| `fırlat` | hata döndürür | Hatalar |
| `dene` | hata döndürebilen çağrının değerini alır, hatayı çağırana iletir | Hatalar |
| `yakala` | hatayı yerinde ele alır | Hatalar |
| `sarar` | hata çeşidinde, başka bir hata tipini kendiliğinden saran durum | Hatalar |
| `doğru`, `yanlış` | mantık değerleri | Tipler ve değerler |
| `yok` | "değer yok" anlamındaki değer | yok ve güvenli değerler |
| `ve`, `veya`, `değil` | mantık işleçleri | İşleçler |
| `kullan` | başka bir dosyayı ya da standart modülü alır | Modüller |
| `açık` | tanımın başında: "başka dosyalar da kullanabilir" | Modüller |
| `olarak` | `kullan` satırında modüle kendi verdiğiniz ad; kaydedilen tipin alanında verideki ad (`ad: metin olarak "name"`) | Modüller, json |
| `kopyasız` | `yapı` satırında: değerin tek sahibi vardır, sahibi gidince kapanır | Tek sahipli değerler |
| `taşı` | kopyasız bir değeri yeni sahibine verir (`f(taşı d)`); parametrede "sahipliği alır" | Tek sahipli değerler |
| `bitler` | bir sayının içindeki alanlara ad veren bir tip tanımlar | Bir sayının içindeki alanlar |
| `bit` | `bitler` içinde alanın genişliği (`4 bit`) | Bir sayının içindeki alanlar |
| `ister` | fonksiyonun ilk satırlarında: çağıranın sağlaması gereken koşul (`ister n > 0`) | Test yazma |
| `sağlar` | fonksiyonun ilk satırlarında: fonksiyonun sözü (`sağlar sonuç >= 0`) | Test yazma |
| `yerleşim` | `yapı` satırında: alanların baytlardaki yeri sabittir, sayı toplam bayttır | Baytlardaki yeri belli yapı |
| `büyükUçlu` | yerleşimli yapının alanında: yüksek bayt önde durur | Baytlardaki yeri belli yapı |
| `genişler` | `çeşit` satırında: ileride durum eklenebilir, başka modülde `eşle` `yoksa =>` kolu ister | Çeşitler ve eşle |
| `başlat` | değişken tanımında: çağrıyı aynı anda yürüyen bir görev olarak başlatır | Görevler |
| `güvensiz` | `güvensiz "gerekçe" ifade`: derleyicinin denetleyemediğini siz üstlenirsiniz; `güvensiz fonksiyon`: çağıran gerekçe yazar | Ham bellek |
| `bellek` | `bellek<T>(adres, n)`: adresteki öğeleri dilim olarak verir | Ham bellek |
| `aygıt` | `aygıt<T>(adres)`: o adresteki donanım kayıtları; tip olarak `aygıt<T>` | Aygıtla konuşmak |

<!-- kapsam-son -->

`açık`, `olarak`, `kopyasız`, `taşı`, `bitler`, `bit`, `yerleşim`, `büyükUçlu`, `genişler`, `başlat`, `güvensiz`, `bellek` ve `aygıt` yalnız yukarıdaki yerlerde özel anlam taşır; başka yerde sıradan addır. Diğer sözcükler ad olamaz: `son` yasaktır ama `sonuç` serbesttir. Noktadan sonra ise anahtar sözcük de yöntem adı olabilir (`liste.son()` gibi). Anahtar sözcükler Türkçe harfleriyle yazılır; `eger`, `dongu` gibi yazımlar hata verir ve Entobi doğrusunu önerir.

## Değişkenler ve sabitler

**Değişken**, bir değere verilen addır; `değişken ad = değer` ile tanımlanır ve sonradan yeni bir değer alabilir. **Sabit** ise `sabit AD = değer` ile tanımlanır ve bir daha değiştirilemez. Tip çoğunlukla değerden çıkarılır; isterseniz addan sonra `:` ile açıkça yazarsınız.

```entobi
değişken şehir = "İzmir"             // tipi metin olarak çıkarılır
değişken nüfus: tam = 4_400_000      // tip açıkça yazıldı; '_' okumayı kolaylaştırır
sabit KDV_ORANI = 20                 // değiştirilemez
nüfus += 50_000                      // nüfus = nüfus + 50_000 ile aynı
şehir = "Ankara"
yaz(şehir, nüfus, KDV_ORANI)
```

Değişkenin tipi tanımlandığı anda belirlenir ve değişmez: `tam` olarak başlayan bir değişkene sonradan metin verilemez. Sabite yeni değer vermek de derleme hatasıdır:

```entobi-hata
sabit KDV_ORANI = 20
KDV_ORANI = 18
```

Atama işleçleri:

| İşleç | Örnek | Anlamı |
|---|---|---|
| `=` | `x = 5` | yeni değer verir |
| `+=` | `x += 2` | `x = x + 2` |
| `-=` | `x -= 2` | `x = x - 2` |
| `*=` | `x *= 2` | `x = x * 2` |
| `/=` | `x /= 2` | `x = x / 2` |
| `%=` | `x %= 2` | `x = x % 2` (kalan) |
| `&=` `\|=` `^=` `<<=` `>>=` | `x \|= 4` | `x = x \| 4` (bit işlemleri) |

Ad kuralları: ad bir harf ya da `_` ile başlar, harf, rakam ve `_` içerebilir; Türkçe harfler serbesttir (`öğrenciSayısı`). Anahtar sözcükler ve tip adları (`metin`, `tam` gibi) ad olarak kullanılamaz.

## Tipler ve değerler

| Tip | Ne tutar | Örnek değer |
|---|---|---|
| `tam` | tam sayı (64 bit: yaklaşık ±9,2 × 10¹⁸) | `42`, `-7`, `1_000_000`, `0xff`, `0b1010` |
| `bayt`, `tam8`, `tam16`, `tam32`, `doğal16`, `doğal32`, `doğal64` | dar ve işaretsiz tam sayılar | `değişken b: bayt = 0xff` |
| `ondalık` | ondalık sayı (64 bit kayan noktalı) | `3.14`, `2.5e-3`, `100.0` |
| `para` | kesin tutar, Türk lirası | `12.50<TL>` |
| `mantık` | doğru ya da yanlış | `doğru`, `yanlış` |
| `metin` | yazı (UTF-8) | `"merhaba"` |
| `dizi<T>` | sıralı öğe listesi; bütün öğeler T tipinde | `[1, 2, 3]` |
| `dizi<T, N>` | öğe sayısı tipte yazılı dizi | `değişken d: dizi<bayt, 4> = [0; 4]` |
| `dilim<T>` | dizinin kopyalanmadan verilen parçası; yalnız parametrede | `fonksiyon topla(d: dilim<tam>)` |
| `harita<A, D>` | anahtar → değer eşlemesi | `["elma": 3, "armut": 5]` |
| `Küme<T>` | her öğesi bir kez bulunan topluluk | `küme(["elma", "armut"])` |
| `T?` | T tipinde bir değer ya da `yok` | `değişken x: tam? = yok` |
| `fonksiyon(T1, T2) -> D` | fonksiyon değeri | `fonksiyon(x: tam) -> tam` |
| yapı, çeşit, arayüz adları | sizin tanımladığınız tipler | `Nokta`, `Şekil` |

### Sayılar

İki tam sayı arasındaki işlemin sonucu tam sayıdır. İşlemlerden birinde ondalık sayı varsa sonuç ondalıktır. Ondalıktan tama geçiş hiçbir zaman kendiliğinden olmaz; `.tam()`, `.yuvarla()`, `.taban()` ya da `.tavan()` yazmanız gerekir.

Tam sayı ondalık bir yere kendiliğinden geçer, ama değeri değişmeyecekse: ondalık sayılar 9007199254740992'den büyük tam sayıların hepsini tutamaz. Değer değişecekse program durur; en yakını yeterliyse `n.ondalık()` yazın. Karşılaştırma ise her zaman kesindir: `9007199254740993 == 9007199254740992.0` yanlıştır.

```entobi
yaz(7 + 2, 7 - 2, 7 * 2, 7 / 2, 7 % 2)      // tam sayılar: bölme tam bölmedir
yaz(-7 / 2, -7 % 3)                          // bölüm tabana yuvarlanır; kalan, bölenin işaretini alır
yaz(7.0 / 2, 7.ondalık() / 2, 2 + 0.5)      // bir taraf ondalıksa sonuç ondalık
yaz(1_000_000, 0xff, 0b1010, 2.5e-3)        // yazım biçimleri
yaz(0.1 + 0.2, 3.3 * 1.2, (3.3 * 1.2).biçimle(2))   // ondalıklar yaklaşık tutulur
yaz(3.7.tam(), 3.5.yuvarla(), 3.2.tavan())  // ondalıktan tama
yaz(100.0, 1e20, 0.00001)
```

Dikkat edilecekler:

- `7 / 2` tam bölmedir ve `3` verir. Kesirli sonuç için bir tarafı ondalık yapın: `7.ondalık() / 2`.
- Ondalık sayılar ikilik tabanda yaklaşık tutulur; `0.1 + 0.2` tam olarak `0.3` değildir. Para gibi değerleri yazarken `biçimle(2)` ile yuvarlayın.
- Tam sayı sınırı aşılırsa (**taşma**) ya da sıfıra bölünürse program yanlış sonuçla sürmez, panikle durur:

```entobi-panik
değişken büyük = 9_223_372_036_854_775_807
yaz(büyük + 1)
```

Ara sonuç da sınırın içinde kalmalıdır: sonuç sığsa bile `a * b / c` çarpımda taşabilir; önce bölün (`a / c * b`). Ondalıktan tama çeviren `tam()`, `yuvarla()`, `taban()`, `tavan()` da bu sınırın dışında panik verir. Bir ondalığın tam değerli olup olmadığına `x % 1.0 == 0.0` ile bakın; `x == x.taban()` çok büyük sayılarda çöker.

```entobi
değişken x = 1e20
yaz(x % 1.0 == 0.0, 2.5 % 1.0 == 0.0)
```

### Dar tam sayılar

`tam` her iş için yeterlidir. Dosya biçimi, ağ paketi, resim, ses ve özet hesabı gibi işlerde ise her sayının kaç bit tuttuğu önemlidir; bunlar için yedi tip daha vardır.

| Tip | Bit | En küçük | En büyük |
|---|---|---|---|
| `bayt` | 8 | 0 | 255 |
| `tam8` | 8 | -128 | 127 |
| `doğal16` | 16 | 0 | 65 535 |
| `tam16` | 16 | -32 768 | 32 767 |
| `doğal32` | 32 | 0 | 4 294 967 295 |
| `tam32` | 32 | -2 147 483 648 | 2 147 483 647 |
| `doğal64` | 64 | 0 | 18 446 744 073 709 551 615 |

Kural kısadır: **dar sayı saklanır, hesap geniş yapılır.** İki `bayt`ın toplamı `tam`dır ve taşmaz. Sonucu yeniden dar bir yere koyarken değer sığmalıdır.

```entobi
değişken a: bayt = 200
değişken b: bayt = 100
yaz(a + b, b - a, (a + b) / 2)
değişken ortalama: bayt = (a + b) / 2     // hepsi bayt, sonuç sığıyor
değişken geniş: tam = a                   // genişleme kendiliğinden olur
değişken yeni: bayt = (geniş + 1).bayt()  // daraltma yazılır
yaz(ortalama, geniş, yeni)
```

Sığmayan değer sessizce kesilmez, program panikle durur:

```entobi-panik
değişken a: bayt = 200
a += 100
```

Bilerek kesmek ya da sınırda kalmak isterseniz bunu yazarsınız:

```entobi
değişken a: bayt = 200
yaz(a.sarmalıTopla(100), a.doyumluTopla(100), (300).sarmalıBayt())
```

`doğal64` ile işaretli sayılar aynı hesaba girmez; birini çevirin (`x.doğal64()` ya da `x.tam()`). Karşılaştırma ise bütün tam sayı tipleri arasında serbesttir. `entobi derle` ile derlenen programda `dizi<bayt>` öğe başına 1, `dizi<doğal16>` 2, `dizi<doğal32>` 4 bayt yer tutar; `dizi<tam>` 8 bayttır.

### Mantık değerleri

`doğru` ve `yanlış` mantık (`mantık` tipi) değerleridir. Karşılaştırmalar mantık değeri verir; `eğer` ve `döngü … iken` koşulları mantık ister.

```entobi
değişken yaş = 20
değişken reşit = yaş >= 18
değişken üye = doğru
değişken engelli = yanlış
yaz(reşit, değil reşit, 3 == 3, "a" != "b")
yaz(reşit ve üye ve değil engelli)
```

### Tip dönüşümleri

| Dönüşüm | Yazım | Sonuç |
|---|---|---|
| tam → ondalık | `x.ondalık()` | `7.ondalık()` → `7.0` |
| ondalık → tam | `x.tam()`, `x.yuvarla()`, `x.taban()`, `x.tavan()` | kesir atılır / yuvarlanır / aşağı / yukarı |
| her şey → metin | `x.metin()` ya da `"{x}"` | `42.metin()` → `"42"` |
| metin → tam | `m.tam()` | hata döndürebilir (`SayıHatası`) |
| başka tabanda metin → tam | `m.tam(taban)` | `"101".tam(2)` → `5`, `"ff".tam(16)` → `255`; hata döndürebilir |
| tam → ikilik, onaltılık metin | `x.ikili()`, `x.onaltılı()` | `5.ikili(8)` → `"00000101"`, `255.onaltılı()` → `"ff"` |
| metin → ondalık | `m.ondalık()` | `"3,5"` de olur; hata döndürebilir |

Metinden sayıya dönüşüm başarısız olabilir (`"abc".tam()`), bu yüzden sonucu `dene` ya da `yakala` ile alınır (Hatalar bölümü):

```entobi
değişken girdi = "1250"
değişken adet = girdi.tam() yakala _ => 0
yaz(adet + 1)
yaz("12,5".ondalık() yakala _ => 0.0)
yaz("on iki".tam() yakala _ => -1)
yaz(42.metin() + "!", "{3.5} kg")
```

Bilgisayar metni de sayı olarak saklar. Metni ikili (0 ve 1'lerden oluşan) yazıma çevirmek ve geri okumak:

```entobi
fonksiyon ikiliyeÇevir(m: metin) -> metin
    değişken parçalar: dizi<metin> = []
    her b m.baytlar() içinde
        parçalar.ekle(b.ikili(8))              // her bayt 8 basamak
    son
    döndür parçalar.birleştir(" ")
son

fonksiyon ikilidenÇevir(m: metin) -> metin fırlatır Hata
    değişken baytlar: dizi<bayt> = []
    her p m.böl(" ") içinde
        baytlar.ekle((dene p.tam(2)).bayt())
    son
    döndür dene baytlar.metneÇevir()
son

sabit yazım = ikiliyeÇevir("Çay")              // Ç iki bayttır
yaz(yazım)
yaz(dene ikilidenÇevir(yazım))
```

## İşleçler

| İşleç | Anlamı | Örnek |
|---|---|---|
| `+` `-` `*` `/` `%` | toplama, çıkarma, çarpma, bölme, kalan | `7 % 3` → `1` |
| `+` | metin ve dizi birleştirme | `"a" + "b"`, `[1] + [2]` |
| `==` `!=` | eşit, eşit değil | `x == 3` |
| `<` `<=` `>` `>=` | küçük, küçük-eşit, büyük, büyük-eşit (metinlerde Türk alfabesi sırası) | `"cam" < "çay"` |
| `ve`, `veya`, `değil` | mantık işleçleri | `x > 0 ve x < 10` |
| `??` | soldaki değer `yok` ise sağdakini verir | `ad ?? "isimsiz"` |
| `?.` | değer `yok` değilse alanına ya da yöntemine erişir | `müşteri?.adres` |
| `..` `..=` | aralık: sonu hariç / sonu dahil | `0..10`, `1..=10` |
| `-` (tek başına) | eksi işareti | `-x` |

Bit işleçleri bütün tam sayı tiplerinde çalışır:

| İşleç | Anlamı | Örnek |
|---|---|---|
| `&` | ikisinde de 1 olan bitler | `12 & 10` → `8` |
| `\|` | en az birinde 1 olan bitler | `12 \| 10` → `14` |
| `^` | yalnız birinde 1 olan bitler | `12 ^ 10` → `6` |
| `~` | bütün bitleri çevirir; sayının tipi belli olmalı | `~b` |
| `<<` | sola kaydırır (2ⁿ ile çarpar); bit düşecekse panik | `1 << 4` → `16` |
| `>>` | sağa kaydırır (2ⁿ'ye böler, tabana yuvarlar) | `40 >> 3` → `5` |

Bit işleçleri birbirleriyle ve `+ - * / %` ile ayraçsız yan yana yazılamaz; hangisinin önce yapılacağını ayraçla belirtirsiniz. Karşılaştırmadan önce yapılırlar.

```entobi
değişken üst: bayt = 0x12
değişken alt: bayt = 0x34
değişken ikisi = (üst.doğal16() << 8) | alt
yaz(ikisi.onaltılı(4), (ikisi >> 8).onaltılı(), ikisi & 0xff == alt, ~alt)
```

İşlem önceliği, en sıkı bağlanandan başlayarak: çağrı, sıra ve alan erişimi (`f(x)`, `d[0]`, `a.b`, `a?.b`); tek başına eksi ve `dene`; `*` `/` `%`; `+` `-`; aralık `..` `..=`; `??`; karşılaştırmalar; `değil`; `ve`; `veya`; en son `yakala`. Emin olmadığınızda parantez kullanın. Karşılaştırmalar zincirlenmez: `0 < x < 10` yerine `0 < x ve x < 10` yazılır.

```entobi
değişken x = 7
yaz(2 + 3 * 4, (2 + 3) * 4)
yaz(x > 0 ve x < 10, x < 0 veya x > 5, değil (x == 7))
değişken takma: metin? = yok
yaz(takma ?? "takma ad yok")
yaz("cam" < "çay", "Zeynep" > "Ayşe")
```

## Metinler

Metinler çift tırnak içinde yazılır. Metnin içinde `{ifade}` yazılan her şey hesaplanıp metne çevrilir (**metin içi ifade**). Süslü parantezin kendisi için `\{` ve `\}` yazılır. Metinler `+` ile birleştirilir; bir kez oluşturulan metin değişmez, yöntemler yeni bir metin verir.

```entobi
değişken ad = "Can"
değişken yaş = 30
yaz("Merhaba {ad}, {yaş + 1}. yaşına az kaldı. Adın {ad.uzunluk()} harf.")
yaz("Süslü parantez: \{ad\}")
yaz("satır\nsonu\tsekme \"tırnak\" ters bölü: \\")
yaz("istanbul ılık".büyükHarf(), "İZMİR".küçükHarf())
yaz(ad[0], ad[-1], "Merhaba" + " " + ad)
değişken çokSatırlı = "birinci satır
ikinci satır"
yaz(çokSatırlı)
```

Metinlerde kullanılabilen kaçış dizileri:

| Yazım | Anlamı |
|---|---|
| `\n` | satır sonu |
| `\t` | sekme |
| `\r` | satır başına dönüş |
| `\0` | sıfır karakteri |
| `\\` | ters bölü `\` |
| `\"` | çift tırnak |
| `\{`, `\}` | süslü parantez (metin içi ifade başlatmaz) |
| `\u{00E7}` | Unicode kodu verilen harf (burada `ç`) |

**Tek tırnak metin değildir.** `'a'` harfin sayısıdır (Unicode kodu, burada 97). Dosya baytlarını ya da harf kodlarını okuyan programda `48` yerine `'0'` yazmaya yarar; konduğu yerin sayı tipini alır:

```entobi
fonksiyon sayıOku(baytlar: dizi<bayt>) -> tam
    değişken n = 0
    her b baytlar içinde
        eğer b >= '0' ve b <= '9' ise
            n = n * 10 + (b - '0')
        son
    son
    döndür n
son
yaz(sayıOku("oda 412".baytlar()))        // → 412
```

Sayı beklenmeyen yerde (`yaz('a')`, `değişken ad = 'A'`) derleyici hata verir ve çift tırnağı önerir; `entobi düzelt` kendisi çevirir.

Büyük/küçük harf çevirisi Türkçe kurallarla yapılır (`i → İ`, `ı → I`); metinler Türk alfabesi sırasıyla karşılaştırılır (`c < ç < d`). `m[i]` metnin i. harfini verir; eksi sayı sondan sayar. Metin yöntemlerinin tamamı 4. bölümdedir.

## Koşullar

`eğer koşul ise` ile başlayan blok, koşul doğruysa çalışır. `yoksa eğer` başka bir koşul ekler, `yoksa` hiçbiri tutmadığında çalışır; hepsi tek bir `son` ile kapanır.

```kalıp
eğer koşul ise
    …
yoksa eğer başka_koşul ise
    …
yoksa
    …
son
```

```entobi
fonksiyon değerlendir(puan: tam) -> metin
    eğer puan >= 85 ise
        döndür "pekiyi"
    yoksa eğer puan >= 50 ise
        döndür "geçti"
    yoksa
        döndür "kaldı"
    son
son

her p [92, 64, 31] içinde
    yaz(p, değerlendir(p))
son
```

Koşul mutlaka mantık değeri olmalıdır; `eğer sayı ise` geçersizdir, `eğer sayı != 0 ise` yazılır. Koşulda karşılaştırma yerine yanlışlıkla `=` yazılırsa Entobi `==` önerir:

```entobi-hata
değişken stok = 0
eğer stok = 0 ise
    yaz("stok bitti")
son
```

### Koşula göre değer seçmek

`eğer`, bir değer beklenen yerde de yazılabilir; o zaman tutan kolun değerini verir. İki sözcükten birini seçmek için beş satır yazmak gerekmez:

```kalıp
değişken ad = eğer koşul ise değer yoksa başka_değer son
```

```entobi
değişken puan = 70
değişken durum = eğer puan >= 50 ise "geçti" yoksa "kaldı" son
yaz(durum)

değişken adet = 40
değişken indirim = eğer adet > 100 ise
    20
yoksa eğer adet > 10 ise
    5
yoksa
    0
son
yaz("indirim: %{indirim}")
```

Burada `yoksa` zorunludur: koşul tutmazsa da bir değer olmalıdır. `son` da her zaman yazılır. Unutulursa Entobi söyler:

```entobi-hata
değişken puan = 70
değişken durum = eğer puan >= 50 ise "geçti" yoksa "kaldı"
```

```entobi-hata
değişken puan = 70
değişken durum = eğer puan >= 50 ise "geçti" son
```

Kolda tek bir değer durur. Değer yerine `döndür`, `fırlat`, `dur` ya da `devam` da yazılabilir; o kol değer vermez, oradan çıkar. Kolda birden çok iş yapılacaksa satır başında olağan `eğer` kullanılır.

```entobi
fonksiyon yarısı(x: tam?) -> tam
    değişken n = eğer x != yok ise x yoksa döndür -1 son
    döndür n / 2
son
yaz(yarısı(8), yarısı(yok))
```

Kolların değerleri aynı tipte olmalıdır. Biri tam, biri ondalıksa sonuç ondalıktır; biri `yok` ise sonuç "olmayabilir" bir değerdir (`tam?` gibi).

## Döngüler

`her … içinde` bir topluluğun öğelerini sırayla dolaşır. `döngü koşul iken` koşul doğru olduğu sürece döner. Yalnız `döngü` yazılırsa sonsuz döngüdür; `dur` ile çıkılır. `devam`, döngünün o turunu bırakıp sonrakine geçer.

```kalıp
her öğe topluluk içinde
    …
son

döngü koşul iken
    …
son
```

```entobi
// Aralık: 0'dan 4'e (5 hariç) ve 1'den 3'e (3 dahil)
her i 0..5 içinde
    yazBitişik("{i} ")
son
yaz()
her i 1..=3 içinde
    yazBitişik("{i} ")
son
yaz()

// Dizi; istenirse sıra numarasıyla birlikte
değişken meyveler = ["elma", "armut", "çilek"]
her meyve meyveler içinde
    yaz(meyve)
son
her sıra, meyve meyveler içinde
    yaz("{sıra}: {meyve}")
son

// Harita: anahtar ve değer
her ürün, adet ["kalem": 3, "silgi": 5] içinde
    yaz("{ürün} → {adet}")
son

// Metnin harfleri
her harf "çiçek" içinde
    yazBitişik(harf + "-")
son
yaz()
```

```entobi
// Koşullu döngü
değişken n = 1
döngü n < 100 iken
    n *= 3
son
yaz("n = {n}")

// Sonsuz döngü ve 'dur'
değişken sayaç = 0
döngü
    sayaç += 1
    eğer sayaç == 4 ise
        dur
    son
son
yaz("sayaç = {sayaç}")

// 'devam': tek sayıları atla
her i 1..=10 içinde
    eğer i % 2 == 1 ise
        devam
    son
    yazBitişik("{i} ")
son
yaz()
```

`her` ile tanımlanan döngü değişkenleri döngü içinde değiştirilemez. Döngü değişkeni öğenin kopyasıdır; öğeleri yerinde değiştirmek için `değiştir` yazılır:

```entobi
değişken fiyatlar = [10, 20, 30]
her değiştir f fiyatlar içinde
    f += 5
son
yaz(fiyatlar)
değişken stok = ["elma": 3, "armut": 0]
her ad, değiştir adet stok içinde
    adet += 1
son
yaz(stok)
```

Dolaşma, döngü başındaki topluluk üzerindendir: döngü içinde eklenen ya da silinen öğe o dolaşmayı etkilemez.

## Fonksiyonlar

**Fonksiyon**, adı olan ve çağrıldığında çalışan bir kod parçasıdır. `fonksiyon ad(parametreler) -> dönüş_tipi` ile tanımlanır. **Parametre**, fonksiyona verilen değerin fonksiyon içindeki adıdır ve tipi mutlaka yazılır. Fonksiyon bir değer döndürecekse dönüş tipi `->` ile yazılır ve değer `döndür` ile verilir.

```kalıp
fonksiyon ad(parametre: tip, …) -> dönüş_tipi
    …
    döndür değer
son
```

```entobi
fonksiyon topla(a: tam, b: tam) -> tam
    döndür a + b
son

fonksiyon selamla(ad: metin)              // dönüş tipi yok: değer döndürmez
    yaz("Merhaba {ad}")
son

fonksiyon fiyat(tutar: ondalık, kdv: tam = 20) -> ondalık   // varsayılan değer
    döndür tutar * (1 + kdv / 100.0)
son

fonksiyon faktöriyel(n: tam) -> tam       // kendini çağıran (özyinelemeli) fonksiyon
    eğer n <= 1 ise
        döndür 1
    son
    döndür n * faktöriyel(n - 1)
son

yaz(topla(2, 3))
yaz(topla(b: 10, a: 1))                   // adlandırılmış argümanlar
selamla("Ayşe")
yaz(fiyat(100.0), fiyat(100.0, 8), fiyat(100.0, kdv: 1))
yaz(faktöriyel(10))
```

Kurallar:

- Fonksiyonlar dosyanın herhangi bir yerinde tanımlanabilir; tanımdan önce de çağrılabilir.
- Değer döndüren fonksiyonun her yolu `döndür` ile bitmelidir; Entobi bunu denetler.
- Dönüş tipi olmayan fonksiyonun sonucu bir değer değildir; bir değişkene atanamaz.
- Varsayılan değer her çağrıda yeniden hesaplanır.
- Parametre **okunurdur**: fonksiyon verilen değeri değiştiremez. Değiştirecekse hem tanımda hem çağrıda `değiştir` yazılır.

```entobi
fonksiyon zamYap(değiştir fiyatlar: dizi<ondalık>, oran: ondalık)
    her değiştir f fiyatlar içinde
        f *= 1 + oran / 100
    son
son
değişken liste = [100.0, 250.0]
zamYap(değiştir liste, 10.0)
yaz(liste.dönüştür((f) => f.biçimle(2)))
```

Çağrıdaki `değiştir`, o satırı okuyan herkese değişkenin değişeceğini söyler. Argüman bir yer olmalıdır: değişken, alan (`k.öğeler`) ya da öğe (`h["a"]`).

```entobi-hata
fonksiyon işaret(x: tam) -> metin
    eğer x > 0 ise
        döndür "artı"
    yoksa eğer x < 0 ise
        döndür "eksi"
    son
son
yaz(işaret(5))
```

### İsimsiz fonksiyonlar ve kapanışlar

Fonksiyonlar da değerdir: bir değişkene konabilir, başka bir fonksiyona verilebilir, fonksiyondan döndürülebilir. Adı olmayan fonksiyon `fonksiyon(parametreler) -> tip … son` diye yazılır. Fonksiyon değerinin tipi `fonksiyon(tam) -> tam` biçiminde yazılır.

```entobi
değişken ikiKatı = fonksiyon(x: tam) -> tam
    döndür x * 2
son
yaz(ikiKatı(21))

fonksiyon uygulaİkiKez(f: fonksiyon(tam) -> tam, x: tam) -> tam
    döndür f(f(x))
son
yaz(uygulaİkiKez(ikiKatı, 5))

// Kapanış: içteki fonksiyon dıştaki 'n' değişkenini yakalar
fonksiyon toplayıcı(n: tam) -> fonksiyon(tam) -> tam
    döndür fonksiyon(x: tam) -> tam
        döndür x + n
    son
son
değişken onEkle = toplayıcı(10)
yaz(onEkle(5), toplayıcı(100)(1))
```

İsimsiz fonksiyon, dıştaki yerel değişkenlerin o anki değerinin **kopyasını** yakalar (**kapanış**); yakalanan değişkene içeriden atama yapılamaz, içi de değiştirilemez. Değişen bir durum gerekiyorsa dosyanın en dış düzeyinde bir değişken ya da `değiştir öz` yöntemli bir yapı kullanın. Dosyanın en dış düzeyindeki değişkenler her yerden doğrudan okunur ve değiştirilebilir.

### İsimsiz fonksiyonun kısa yazımı

Bir fonksiyona ya da yönteme verilen isimsiz fonksiyon çoğu zaman tek bir hesaptır. O zaman kısa yazılır: ayraç içinde parametreler, `=>`, sonra hesap. `(x) => x > 5`, "x'i al, 5'ten büyük mü söyle" demektir.

```entobi
değişken sayılar = [3, 8, 5, 12]
yaz(sayılar.süz((x) => x > 5))
yaz(sayılar.dönüştür((x) => "{x}. sıra"))
sayılar.sırala((a, b) => a > b)
yaz(sayılar)

fonksiyon ikiKez(iş: fonksiyon())
    iş()
    iş()
son
ikiKez(() => yaz("merhaba"))

// Aynı işin uzun biçimi
yaz(sayılar.süz(fonksiyon(x: tam) -> mantık
    döndür x > 5
son))
```

- Tip yazılmaz: `sayılar` tam sayı dizisi olduğu için `x` de tam sayıdır. `döndür` de yazılmaz, hesabın sonucu kendiliğinden döner.
- Parametre tek de olsa ayraç yazılır; parametre yoksa `() => …`.
- Kısa yazım yalnız bir çağrının argümanında olur. Fonksiyonu değişkene koyarken, döndürürken ya da birkaç adım gerekirken uzun biçim yazılır.

```entobi-hata
değişken kare = (x) => x * x
yaz(kare(3))
```

## Diziler

**Dizi**, aynı tipten değerlerin sıralı listesidir: `[5, 3, 8]`. Öğelere sıra numarasıyla (0'dan başlar) erişilir; eksi sayı sondan sayar. Boş bir dizinin tipi yazılmalıdır, çünkü öğesinden çıkarılamaz.

```entobi
değişken d = [5, 3, 8]
d.ekle(1)
yaz(d, d.uzunluk(), d[0], d[-1])
d[1] = 30
d.sırala()
yaz(d, d.içerir(8), d.bul(30))
değişken boşDizi: dizi<metin> = []
boşDizi.ekle("ilk")
yaz(boşDizi)
yaz(0..5, [1, 2] + [3])              // aralık da bir dizi olarak kullanılabilir
```

Diziler, haritalar ve yapılar **değerdir**, sayılar gibi: `değişken b = a` yazınca `b` ayrı bir dizidir, birini değiştirmek ötekini etkilemez. Fonksiyona vermek, bir kaba koymak ve kaptan almak da böyledir.

```entobi
fonksiyon sıfırla(değiştir d: dizi<tam>)
    d[0] = 0
son
değişken a = [7, 8, 9]
değişken b = a.kopya()
sıfırla(değiştir a)
yaz(a, b)

değişken gruplar = ["ekip": ["Ali"]]
gruplar["ekip"].ekle("Ayşe")         // kaptaki öğeyi yerinde değiştirmek: yolu yazın
eğer gruplar.içerir("ekip") ise
    değiştir e = gruplar["ekip"]     // ya da blok sonuna kadar öğenin kendisiyle çalışın
    e.ekle("Can")
    e.sırala()
son
yaz(gruplar)
```

Kopya ancak iki taraftan biri değişince gerçekten yapılır; büyük bir diziyi fonksiyona vermek ucuzdur. Kaptan alınan bir kopyayı değiştirip geri koymazsanız Entobi uyarır (U014), çünkü bu çoğu zaman kaynağı değiştirmek sanılarak yazılır. Bilerek ayrı kopya istiyorsanız `kopya()` yazın.

Dizi sınırının dışına erişmek paniktir. Sıra numarası kullanıcıdan geliyorsa panik etmeyen `al(i)` kullanılır; sınır dışında `yok` verir:

```entobi-panik
değişken d = [1, 2, 3]
yaz(d.al(10) ?? -1)
yaz(d[10])
```

### Dolu dizi ve boyu yazılı dizi

`[değer; n]`, aynı değerden `n` tane koyar; `n` çalışırken hesaplanabilir. Değer bir diziyse her satır ayrı bir kopyadır:

```entobi
değişken n = 3
yaz([0; n], ["-"; 5].birleştir(""))
değişken ızgara = [[0; 3]; 2]
ızgara[0][1] = 7
yaz(ızgara)
```

Öğe sayısı hiç değişmeyen verilerde (donanım tablosu, dosya bölümü, tampon) sayı tipin içine yazılır: `dizi<T, N>`. Derleyici sayıyı bildiği için yanlış boy ve yanlış sıra program çalışmadan yakalanır:

```entobi
sabit BOY = 4
fonksiyon topla(t: dizi<bayt, BOY>) -> tam
    değişken s = 0
    her x t içinde
        s += x
    son
    döndür s
son
değişken t: dizi<bayt, BOY> = [0; BOY]
t[0] = 7
t[-1] = 3
yaz(t, topla(t), t.uzunluk())
yaz(t.dizi() + [1])                  // olağan diziye kopyalayıp uzatmak
```

```entobi-hata
değişken t: dizi<bayt, 4> = [1, 2, 3]
değişken u: dizi<bayt, 4> = [0; 4]
u[4] = 1
```

- `N` yazılı bir sayı ya da yazılı sayılardan hesaplanan bir `sabit`tir. `T` tam sayı tiplerinden biri, `bitler`, yerleşimli yapı ya da boyu yazılı başka bir dizidir.
- Dizi sırası her tam sayı tipi olabilir; `tam` tipine sığmayan `doğal64` sıra paniktir.
- Boyu değiştiren yöntemler (`ekle`, `sil`, `temizle`…) ve `+` yoktur. Farklı boylu diziler ve `dizi<T>` ayrı tiplerdir; geçiş `t.dizi()` ile açıkça yazılır.

### Dizinin parçasını vermek: dilim

Büyük bir dizinin yalnız bir bölümüyle çalışan fonksiyona parçayı kopyalamak gerekmez. Parametrenin tipi `dilim<T>` yazılır, çağrıda da parça `v[a..b]` diye verilir (`a` dahil, `b` hariç):

```entobi
fonksiyon topla(d: dilim<tam>) -> tam
    değişken s = 0
    her x d içinde
        s += x
    son
    döndür s
son
değişken satış = [5, 8, 3, 9, 1]
yaz(topla(satış), topla(satış[1..4]), topla(satış[-2..5]))
```

`değiştir` ile verilen dilimin öğelerine yazmak asıl diziye yazmaktır. Aşağıdaki sıralama her adımda dizinin bir parçasını kendine verir, hiç kopya almaz:

```entobi
fonksiyon sırala(değiştir d: dilim<tam>)
    eğer d.uzunluk() < 2 ise
        döndür
    son
    değişken orta = d[d.uzunluk() / 2]
    değişken i = 0
    değişken j = d.uzunluk() - 1
    döngü i <= j iken
        döngü d[i] < orta iken
            i += 1
        son
        döngü d[j] > orta iken
            j -= 1
        son
        eğer i <= j ise
            değişken t = d[i]
            d[i] = d[j]
            d[j] = t
            i += 1
            j -= 1
        son
    son
    sırala(değiştir d[0..j + 1])
    sırala(değiştir d[i..d.uzunluk()])
son
değişken v = [5, 8, 3, 9, 1, 7]
sırala(değiştir v[1..5])           // yalnız ortadaki dört öğe
yaz(v)
sırala(değiştir v)
yaz(v)
```

Dilim yalnız çağrı sürerken vardır; saklanamaz. Saklanacak parça kopyadır ve `v.dilim(a, b)` ya da `d.dizi()` ile açıkça alınır:

```entobi-hata
fonksiyon ilkÜç(v: dizi<tam>) -> dilim<tam>
    döndür v[0..3]
son
```

- Dilimin sırası kendi başından sayılır: `d[0]` parçanın ilk öğesidir. Parçanın dışına çıkmak, dizinin içinde kalınsa da paniktir.
- Dilimde `d[i]`, `d[a..b]`, `uzunluk()`, `boşMu()`, `dizi()` ve `her` döngüsü vardır. Boyu değiştiren yöntemler yoktur.
- Argüman `dizi<T>`, `dizi<T, N>`, `dilim<T>` ya da bunların parçası olabilir; öğe tipi aynı olmalıdır.

### Ham bellek: güvensiz, bellek ve dosyaEşle

Bir işletim sistemi ya da sürücü yazarken belleğin belli bir adresine dokunmak gerekir: ekran belleği, dosyanın belleğe eşlenmiş hali, başka bir programın bıraktığı tablo. `bellek<T>(adres, n)` o adresteki `n` öğeyi, kopyalamadan, bir dilim olarak fonksiyona verir. Adresin geçerli olduğunu Entobi bilemez; bunu siz `güvensiz "gerekçe"` yazarak üstlenirsiniz.

Aşağıdaki program bir dosyayı belleğe eşler ve içine renk yazar. `boya` fonksiyonu olağan bir dilim alır, belleğin ham olduğunu bilmez; diziyle de çağrılabilir:

```entobi-dosya ekran.ent
fonksiyon boya(değiştir d: dilim<doğal32>, renk: doğal32)
    her değiştir n d içinde
        n = renk
    son
son
fonksiyon ana() fırlatır Hata
    dene dosyaBaytYaz("ekran.bin", [0; 16])
    değişken a = dene dosyaEşle("ekran.bin", 0, 16)
    boya(değiştir güvensiz "az önce 16 bayt eşlendi" bellek<doğal32>(a, 2), 0x00ff20)
    yaz(dene dosyaBaytOku("ekran.bin"))
son
dene ana()
```

```kabuk
$ entobi derle ekran.ent -o ekran
$ ./ekran
$ entobi denetle --güvensiz ekran.ent
```

Son komut programdaki bütün gerekçeleri yerleriyle listeler: neyin denetlenemediği tek bakışta görülür. Ham bellek yalnız derlenmiş programda vardır; `entobi ekran.ent` programı çalıştırmaz:

```kabuk
$ entobi ekran.ent  #! çıkış=1
```

Gerekçe yazılmazsa program derlenmez:

```entobi-hata
fonksiyon boy(d: dilim<bayt>) -> tam
    döndür d.uzunluk()
son
yaz(boy(bellek<bayt>(4096, 1)))
```

Doğruluğu çağırana bağlı olan fonksiyon `güvensiz fonksiyon` diye bildirilir; çağıran da gerekçe yazar:

```entobi
// Dizi boş değilse doğru çalışır; bunu çağıran bilir.
güvensiz fonksiyon ilk(d: dizi<tam>) -> tam
    döndür d[0]
son
yaz(güvensiz "dizi üç öğeli yazıldı" ilk([7, 8, 9]))
```

- `güvensiz` ifadenin başına yazılır ve sağındakinin tamamını kapsar; isimsiz fonksiyonun gövdesi kendi gerekçesini ister. Gerekmeyen yerde yazmak da hatadır.
- `güvensiz` hiçbir denetimi kapatmaz: dilimin sınırı, taşma ve ödünç kuralları aynen geçerlidir.
- `bellek<T>` yalnız `dilim<T>` bekleyen argümanda yazılır; `T` tam sayı, `ondalık` ya da `bitler` olur. Eksi öğe sayısı ve öğenin boyuna hizalı olmayan adres paniktir.
- `güvensiz fonksiyon` değişkene konamaz ve arayüz yöntemi olamaz.

### Aygıtla konuşmak: aygıt

Bir donanım parçası (seri kapı, zamanlayıcı, klavye) belleğin belli adreslerindeki **kayıtlardan** yönetilir. Kayıt sıradan bellek gibi davranmaz: her okumada değeri değişebilir, okumanın kendisi bile donanımı etkileyebilir. `aygıt<T>` bunun içindir: programda görünen her okuma ve yazma donanımda tam bir erişimdir; Entobi onu atlamaz, birleştirmez ve sırasını değiştirmez.

Kayıtların yeri yerleşimli bir yapıyla anlatılır. Gerçek donanım yerine bir dosyayla deneyelim; kod aynıdır, yalnız adres değişir:

```entobi-dosya kapi.ent
bitler Durum: doğal32
    boş: mantık
    hız: 4 bit
    _: 27 bit
son
yapı SeriKapı yerleşim 8
    veri: doğal32
    durum: Durum
son
fonksiyon gönder(kapı: aygıt<SeriKapı>, b: bayt)
    döngü değil kapı.durum.boş iken     // her turda yeniden okunur
    son
    kapı.veri = b                       // tek yazma, 32 bit
son
fonksiyon ana() fırlatır Hata
    dene dosyaBaytYaz("kapi.bin", [0, 0, 0, 0, 7, 0, 0, 0])
    değişken a = dene dosyaEşle("kapi.bin", 0, 8)
    değişken kapı = güvensiz "az önce 8 bayt eşlendi" aygıt<SeriKapı>(a)
    yaz(kapı.durum)
    gönder(kapı, 65)
    yaz(dene dosyaBaytOku("kapi.bin"))
son
dene ana()
```

```kabuk
$ entobi derle kapi.ent -o kapi
$ ./kapi
```

Bir kaydın tek bitini değiştirmek, önce okumayı sonra yazmayı gerektirir. Okununca değişen kayıtlarda bu gizli okuma sessiz bir hata olurdu; bu yüzden Entobi onu açık yazdırır ve nasıl yazılacağını söyler:

```entobi-hata
bitler Durum: doğal32
    boş: mantık
    _: 31 bit
son
yapı SeriKapı yerleşim 4
    durum: Durum
son
fonksiyon kapat(kapı: aygıt<SeriKapı>)
    kapı.durum.boş = yanlış
son
```

- `aygıt<T>`de `T` yerleşimli bir yapı ya da boyu yazılı bir dizidir. Kurmak `güvensiz` gerekçesi ister; kurulduktan sonra kullanmak istemez.
- Aygıtın kopyası aynı donanımı gösterir; yapının alanı, fonksiyonun parametresi ya da dönüşü olabilir. Bir göreve verilemez: iki görev aynı kayıtlara yazabilirdi.
- `kart.kanal[2]` gibi yolun ortasında kalan parça da bir aygıttır; onu alan fonksiyon yalnız o parçayla çalışır.
- `k.adres()` adresi verir. `yaz(k)` ve `==` da adrese bakar, donanımı okumaz.
- Her kayıt kendi genişliğine hizalı olmalıdır; değilse program derlenmez.

Bazı eski donanım parçaları (saat yongası, ilk seri kapı) bellekte değil, işlemcinin ayrı **giriş/çıkış kapılarında** durur. Onlara `kapıOku8` ve `kapıYaz8` ile ulaşılır; yalnız `--çekirdek` ile derlenen programda çalışır:

```entobi-dosya saat.ent
// Saat yongası: önce hangi kaydın istendiği yazılır, sonra değeri okunur.
fonksiyon saatKaydı(sıra: bayt) -> bayt
    güvensiz "0x70 yalnız kayıt seçer" kapıYaz8(0x70, sıra)
    döndür güvensiz "0x71 seçilen kaydı verir" kapıOku8(0x71)
son

yaz("dakika (onaltılık yazımı):", saatKaydı(2).tam().onaltılı())
```

```kabuk
$ entobi derle --çekirdek saat.ent -o saat
```

## Haritalar

**Harita**, anahtarlarla değerleri eşleyen bir topluluktur: `["elma": 10, "armut": 5]`. Anahtarlar `tam`, `metin` ya da `mantık` olabilir. Haritalar ekleme sırasını korur ve diziler gibi değerdir. Boş harita `[:]` diye yazılır ve tipi belirtilir.

```entobi
değişken stok = ["elma": 10, "armut": 5]
stok["kiraz"] = 20                  // ekle
stok["elma"] -= 3                   // değiştir
yaz(stok["elma"], stok.uzunluk())
yaz(stok.al("muz") ?? 0)            // olmayan anahtar için güvenli okuma
yaz(stok.içerir("armut"), stok.anahtarlar())
değişken boşHarita: harita<metin, tam> = [:]
yaz(boşHarita.boşMu())
```

Olmayan bir anahtarı `stok["muz"]` diye okumak paniktir; anahtarın olup olmadığından emin değilseniz `al` ya da `içerir` kullanın.

## Kümeler

**Küme**, her öğenin en çok bir kez bulunduğu topluluktur: "bunu daha önce gördüm mü?" ve "iki listede ortak ne var?" soruları için. `küme([…])` öğeleriyle, `küme<metin>()` boş bir küme kurar.

```entobi
değişken görülen = küme<metin>()
her ad ["Ali", "Ece", "Ali", "Can"] içinde
    eğer değil görülen.ekle(ad) ise      // yeni girdiyse doğru, zaten varsa yanlış
        yaz("{ad} yinelendi")
    son
son
yaz(görülen, görülen.uzunluk())

sabit matematik = küme(["Ali", "Ece", "Can"])
sabit müzik = küme(["Ece", "Can", "Nil"])
yaz("ikisine de giden:", matematik.kesişim(müzik))
yaz("yalnız matematik:", matematik.fark(müzik))
yaz("bütün öğrenciler:", matematik.birleşim(müzik))
```

Küme ekleme sırasını korur, ama iki kümeyi karşılaştırırken sıraya bakılmaz: `küme([1, 2]) == küme([2, 1])` doğrudur. Öğeleri harita anahtarı olabilen tiplerdir: tam sayılar, `metin`, `mantık`. Bütün yöntemleri 4. bölümdedir.

## yok ve güvenli değerler

`yok`, "burada değer yok" anlamına gelir. Bir değer ancak tipi `T?` (soru işaretli) ise `yok` olabilir: `metin?` "metin ya da yok" demektir. Entobi, `yok` olabilen bir değerin denetlenmeden kullanılmasına izin vermez; böylece "değer yokmuş" hataları program çalışmadan yakalanır.

```entobi
fonksiyon bul(adlar: dizi<metin>, aranan: metin) -> tam?
    her i, ad adlar içinde
        eğer ad == aranan ise
            döndür i
        son
    son
    döndür yok
son

değişken sıra = bul(["Ali", "Ayşe"], "Ayşe")
eğer sıra != yok ise
    yaz("bulundu, sıra: {sıra + 1}")   // burada sıra artık 'tam'
son
yaz(bul(["Ali"], "Can") ?? -1)         // yok ise varsayılan değer

fonksiyon uzunluğu(m: metin?) -> tam
    eğer m == yok ise
        döndür 0                        // erken çıkış
    son
    döndür m.uzunluk()                  // buradan sonra m: metin
son
yaz(uzunluğu("merhaba"), uzunluğu(yok))
```

`!= yok` ya da `== yok` denetiminden sonra Entobi değerin o kolda `yok` olmadığını bilir ve tipini **daraltır**. Denetim `ve` ile birleşen koşullarda, döngü koşullarında, alanlarda (`k.ad`) ve öğelerde (`d[i]`) de çalışır. `yok` olmayan bir değer yazmak da yeter:

```entobi
fonksiyon toplam(a: tam?, b: tam) -> tam
    değişken x = a
    eğer x == yok ise
        x = 0
    son
    döndür x + b                        // buradan sonra x: tam
son
yaz(toplam(yok, 5), toplam(2, 5))       // → 5 7
```

Değer değişince bu bilgi unutulur. Fonksiyonların değiştirdiği küresel değişkende araya giren her çağrı da unutturur; önce bir ada alın: `sabit y = oturum`. Hata iletisi bilginin nerede yitirildiğini gösterir.

Denetlemeden kullanmak derleme hatasıdır:

```entobi-hata
değişken takma: metin? = yok
yaz(takma.uzunluk())
```

`yok` gelince fonksiyondan ya da döngüden çıkmak için `??`nin sağına `döndür`, `fırlat`, `dur` ya da `devam` yazılır:

```entobi
fonksiyon anahtar(satır: metin) -> metin?
    sabit i = satır.bul("=") ?? döndür yok
    döndür satır.parça(0, i)
son
yaz(anahtar("renk=mavi"), anahtar("boş"))   // → renk yok
```

**Güvenli zincir** `?.`: değer `yok` ise sonuç `yok` olur, değilse alana ya da yönteme erişilir. `??` ile birlikte sık kullanılır:

```entobi
yapı Adres
    şehir: metin
son
yapı Müşteri
    ad: metin
    adres: Adres?
son
değişken a = Müşteri("Ayşe", Adres("İzmir"))
değişken b = Müşteri("Can", yok)
yaz(a.adres?.şehir ?? "bilinmiyor")
yaz(b.adres?.şehir ?? "bilinmiyor")
```

## Yapılar

**Yapı**, birkaç değeri (**alan**) tek bir tipte toplar; ona ait fonksiyonlara **yöntem** denir. Yöntemin ilk parametresi her zaman `öz`dür ve nesnenin kendisini gösterir. Bir yapının değerine **nesne** denir; yapı adı fonksiyon gibi çağrılarak oluşturulur.

```entobi
yapı Hesap
    sahip: metin
    bakiye: ondalık = 0.0              // varsayılan değer

    fonksiyon yatır(değiştir öz, tutar: ondalık)
        öz.bakiye += tutar
    son

    fonksiyon özet(öz) -> metin
        döndür "{öz.sahip}: {öz.bakiye.biçimle(2)} TL"
    son
son

değişken h = Hesap("Ayşe")                     // alanlar sırayla
değişken k = Hesap(sahip: "Can", bakiye: 50.0) // ya da adlarıyla
h.yatır(100.0)
h.yatır(25.5)
yaz(h.özet())
yaz(k)                                         // yapı olduğu gibi yazdırılabilir
yaz(h == Hesap("Ayşe", 125.5))                 // alanlar karşılaştırılır
```

- Varsayılan değeri olan alanlar oluştururken atlanabilir.
- Yöntem `öz`'ü değiştiriyorsa `değiştir öz` yazılır; çağrısı işaretsizdir (`h.yatır(100.0)`). Yalnız `öz` yazan yöntem nesneyi değiştiremez.
- Yapılar değerdir: `değişken k = h` ayrı bir nesnedir. Değiştirilecek kopyayı `h.kopya()` ile açıkça alın. Yapı kendi
  `kopya` yöntemini tanımlarsa o çağrılır.
- Birden çok yerden görülen kayıt (çalışanın bölümü, ağaçta üst düğüm) bir dizide ya da haritada bir kez tutulur; ötekiler
  onun adını ya da sırasını saklar.
- `==` alanları tek tek karşılaştırır.
- Yapı kendi tipini doğrudan alan yapamaz (T111); `Düğüm?` ya da `dizi<Düğüm>` yazın.
- Entobi'de kalıtım yoktur; farklı tiplerin ortak davranışı arayüzlerle kurulur.

### Tek sahipli değerler

Olağan değerler kopyalanır: `değişken b = a` yazınca iki ayrı değer olur. Açık bir dosyada bu olmaz: iki kopya aynı dosyayı iki kez kapatırdı. Böyle şeyler `kopyasız yapı` ile yazılır. **Kopyasız** değerin her an tek bir **sahibi** vardır; sahibi olan değişkenin bloğu bitince değer kendiliğinden kapanır.

```entobi
kopyasız yapı Kapı
    ad: metin

    fonksiyon kapanırken(değiştir öz)      // kapanırken kendiliğinden çalışır
        yaz("{öz.ad} kapandı")
    son
son

fonksiyon bak(k: Kapı)                     // yalnız kullanır, sahibi değişmez
    yaz("{k.ad} açık")
son

fonksiyon teslimAl(taşı k: Kapı)           // yeni sahibi olur
    yaz("{k.ad} teslim alındı")
son                                        // k burada kapanır

fonksiyon gün()
    değişken ön = Kapı("ön kapı")
    değişken arka = Kapı("arka kapı")
    bak(ön)
    teslimAl(taşı ön)                      // ön artık bu fonksiyonun değil
    yaz("gün bitti")
son                                        // arka burada kapanır
gün()
```

Başkasına verilen değer kullanılamaz; derleyici nerede verildiğini de söyler:

```entobi-hata
kopyasız yapı Kapı
    ad: metin
son

fonksiyon teslimAl(taşı k: Kapı)
    yaz(k.ad)
son

değişken k = Kapı("ön kapı")
teslimAl(taşı k)
yaz(k.ad)
```

- `değişken b = a` yazılamaz; `değişken b = taşı a` sahipliği `b`ye verir. `entobi düzelt` eksik `taşı`yı ekler.
- `döndür d`, `taşı` istemez: değer çağırana geçer. `taşı öz` yazan yöntem de alıcısını bitirir: `d.bitir()`.
- Alanında kopyasız değer bulunan yapı da `kopyasız` yazılır. Böylece açık dosyayı tutan kendi tipinizi yazabilirsiniz.
- Aynı bloktaki değerler açılışın tersi sırayla kapanır. Bloktan `döndür`, `dene`, `fırlat`, `dur` ya da `devam` ile çıkılınca da kapanır; `panik` ve `çık` programı bitirdiği için kapanış çalıştırmaz.
- Değişkene yeni değer verilirse eskisi kapanır; verilmiş değişken yeni değerle yeniden kullanılır.
- `eğer`in bir kolunda verilen değer, `eğer`den sonra yoktur; öteki kolun sonunda kapanır. Döngüden önce açılan değer döngünün içinde verilemez, çünkü sonraki turda kalmazdı. Kol `döndür` ya da `fırlat` ile bitiyorsa, ya da aynı turda değişkene yeni değer veriliyorsa olur.
- `kapanırken` elle çağrılamaz ve hata veremez. Hatayı bildirecek iş için ayrı bir yöntem yazın: `fonksiyon bitir(taşı öz) fırlatır DosyaHatası`.
- Şimdilik diziye, haritaya, çeşide, `T?` tipine konamaz; isimsiz fonksiyona ve göreve geçmez.

### Bir sayının içindeki alanlar

Donanım tabloları ve dosya biçimleri birkaç bilgiyi tek sayıya sıkıştırır. İşlemcinin kesme tablosundaki bir bayt şöyledir:

```metin
 bit:   7     6 5     4    3 2 1 0
      ┌─────┬───────┬───┬─────────┐
      │ var │ düzey │ _ │   tür   │
      │  1  │  0 0  │ 0 │ 1 1 1 0 │  = 8e
      └─────┴───────┴───┴─────────┘
```

`bitler` bu alanlara ad verir. Alanlar en düşük bitten başlayarak yazılır; kaydırmayı ve maskeyi derleyici yapar:

```entobi
bitler KesmeBayrakları: bayt
    tür: 4 bit
    _: 1 bit
    düzey: 2 bit
    var: mantık
son

değişken b = KesmeBayrakları(tür: 14, düzey: 0, var: doğru)
yaz(b.sayı().onaltılı())
b.düzey = 3
b.tür -= 1
yaz(b)
değişken gelen = KesmeBayrakları.sayıdan(0x8e)
yaz(gelen.tür, gelen.var, gelen == b)
yaz(KesmeBayrakları.yeni(), KesmeBayrakları.boy)
```

- İki noktadan sonra yazılan taban, bitlerin durduğu sayıdır: `bayt`, `doğal16`, `doğal32` ya da `doğal64`. Genişliklerin toplamı tabana eşit olmalıdır.
- `n bit` alan bir sayıdır, `mantık` tek bittir. `_` kullanılmayan bitlerdir: okunmaz, yazılmaz, değeri korunur.
- `b.sayı()` bütün sayıyı, `Tip.sayıdan(n)` bir sayının karşılığını, `Tip.yeni()` varsayılanlarla (yoksa 0) dolu değeri verir. `Tip.boy` bayt sayısıdır.
- Alan `değiştir` ile bir fonksiyona verilemez; değeri bir değişkene alıp sonra geri yazın.

Alan unutulursa ya da değer sığmazsa program derlenmez:

```entobi-hata
bitler Bayraklar: bayt
    tür: 4 bit
    var: mantık
son
```

Değer çalışırken belli oluyorsa sığmayan sayı paniktir; bitler sessizce atılmaz:

```entobi-panik
bitler Bayraklar: bayt
    tür: 4 bit
    diğer: 4 bit
son
değişken b = Bayraklar.yeni()
değişken gelen: bayt = 20
b.tür = gelen
```

### Baytlardaki yeri belli yapı

Dosya başlığı, ağ paketi ve donanım tablosunda her bilgi belli bir baytta durur. `yerleşim` bu yeri tanıma yazdırır; hangi alanın nereden başladığını derleyici hesaplar:

```metin
 bayt:    0       1      2     3     4     5     6     7
      ┌───────┬───────┬───────────┬───────────────────────┐
      │ sürüm │   _   │    boy    │         adres         │
      │   4   │   0   │   1   44  │  127    0     0     1 │
      └───────┴───────┴───────────┴───────────────────────┘
```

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
yaz(p)
yaz(p.baytlar())

değişken veri: dizi<bayt> = [9, 9, 6, 0, 0, 20, 10, 0, 0, 7]
değişken gelen = Paket.baytlardan(veri, 2)
eğer gelen != yok ise
    yaz(gelen.sürüm, gelen.boy, gelen.adres)
son
yaz(Paket.baytlardan(veri, 5), Paket.boy)        // 5. bayttan sonra 8 bayt yok
```

- `x.baytlar()` değeri baytlara döker. `Tip.baytlardan(veri, sıra)` baytlardan okur; veri yetmiyorsa `yok` verir, `sıra` yazılmazsa 0'dır. `Tip.yeni()` ve `Tip.boy` `bitler`dekiyle aynıdır; bu dördü `bitler`de de vardır.
- Alan tipi tam sayı, `bitler`, başka bir yerleşimli yapı ya da bunların `dizi<T, N>` tipidir.
- Birden çok bayt tutan sayı düşük bayttan başlar. Ağ paketlerinde ve bazı dosyalarda sıra terstir; alana `büyükUçlu` yazılır. Alanı kullanan kod bunu görmez.
- `_` kullanılmayan baytlardır: okunmaz, yazılmaz, değeri korunur.
- Bunların dışında olağan bir yapıdır: yöntemi, varsayılanı ve arayüzü olabilir.

Alanlar bitişiktir. Toplam tutmazsa program derlenmez; ileti her alanın nereden başladığını gösterir:

```entobi-hata
yapı Kayıt yerleşim 8
    tür: bayt
    değer: doğal32
son
```

Tam örnekler: `ornekler/elf.ent` bir program dosyasının, `ornekler/bmp.ent` bir resmin başlığını okur.

## Çeşitler ve eşle

**Çeşit**, birkaç **durumdan** yalnız biri olabilen bir tiptir; her durum kendi alanlarını taşıyabilir. Bir sipariş "hazırlanıyor", "kargoda" ya da "teslim edildi" olabilir; bir şekil daire ya da dikdörtgen olabilir. **`eşle`**, bir değeri sırayla kalıplarla karşılaştırır ve ilk uyan **kolu** (`kalıp => yapılacak iş`) çalıştırır.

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

değişken şekiller = [Daire(1.0), Dikdörtgen(2.0, 3.5), Nokta]
her ş şekiller içinde
    yaz(ş, ş.alan().biçimle(2))
son
yaz(Şekil.Daire(2.0).alan())          // durum, çeşit adıyla da yazılabilir
```

Bir çeşit üzerindeki `eşle` bütün durumları ele almak zorundadır; unutulan durum derleme hatasıdır. Bunu bilerek istemiyorsanız `yoksa =>` koluyla "diğer her şey" yazarsınız. Kalıpta `_` bir alanı yok sayar.

Başkalarının kullanacağı bir modülde, ileride yeni durum ekleyeceğiniz çeşidi `genişler` diye işaretleyin: `açık çeşit Olay genişler`. O modülün içinde hiçbir şey değişmez. Dışarıda ise `eşle` ve çok kollu `yakala`, bugünkü durumların hepsini yazsa da `yoksa =>` kolu ister. Sonradan eklediğiniz durum o kola düşer, kimsenin programı bozulmaz. Entobi'nin kendi `DosyaHatası`, `web.AğHatası` ve `zaman.TarihHatası` çeşitleri böyledir.

```entobi-dosya moduller/kargo.ent
açık çeşit Durum genişler
    Yolda
    Teslim(gün: tam)
son
```

```entobi
kullan "moduller/kargo"

her d [kargo.Durum.Yolda, kargo.Durum.Teslim(3)] içinde
    eşle d
        kargo.Durum.Teslim(gün) => yaz("{gün} günde geldi")
        yoksa => yaz("henüz gelmedi")
    son
son
```

```entobi-hata
çeşit Durum
    Hazırlanıyor
    Kargoda(takipNo: metin)
    Teslim
son
değişken d: Durum = Kargoda("TR123")
eşle d
    Hazırlanıyor => yaz("hazırlanıyor")
    Kargoda(no) => yaz("yolda: {no}")
son
```

`eşle` tam sayı, ondalık, metin ve mantık değerlerinde de çalışır. Kalıp bir sabit değer, virgülle ayrılmış birkaç değer ya da bir aralık olabilir. Kolun işi uzunsa alt satırlara yazılır:

```entobi
fonksiyon not_(puan: tam) -> metin
    eşle puan
        90..=100 => döndür "pekiyi"
        70..90 => döndür "iyi"
        50, 51, 52 => döndür "sınırda"
        yoksa => döndür "diğer"
    son
son
yaz(not_(95), not_(75), not_(51), not_(10))

değişken komut = "başla"
eşle komut
    "başla" =>
        yaz("başlatılıyor")
        yaz("tamam")
    "dur" => yaz("durduruluyor")
    yoksa => yaz("bilinmeyen komut")
son
```

`eğer` gibi `eşle` de değer beklenen yerde yazılabilir ve uyan kolun değerini verir. Kolun değeri `=>` ile aynı satırda durur; hiçbir kalıbın tutmaması olasıysa `yoksa =>` kolu zorunludur:

```entobi
çeşit Gün
    Cuma
    Cumartesi
    Pazar
son

değişken bugün = Gün.Pazar
değişken tür = eşle bugün
    Cumartesi, Pazar => "hafta sonu"
    yoksa => "hafta içi"
son
yaz(tür)
```

İç içe kalıp yoktur: bir kalıbın alanına durum yazılmaz. Önce bir ada bağlayıp kolun içinde ikinci bir `eşle` yazarsınız.

## Arayüzler

**Arayüz**, bir tipin sahip olması gereken yöntemleri listeler. Bir yapı ya da çeşit `uygula Arayüz` diyerek bu yöntemlerin hepsini aynı imzayla tanımlamayı üstlenir. Böylece farklı tipler aynı yerde kullanılabilir: aşağıdaki `konuştur` fonksiyonu `Konuşan` arayüzünü uygulayan her tipi kabul eder.

```entobi
arayüz Konuşan
    fonksiyon ses(öz) -> metin
son

yapı Kedi uygula Konuşan
    ad: metin
    fonksiyon ses(öz) -> metin
        döndür "{öz.ad}: Miyav!"
    son
son

yapı Köpek uygula Konuşan
    fonksiyon ses(öz) -> metin
        döndür "Hav!"
    son
son

fonksiyon konuştur(k: Konuşan)
    yaz(k.ses())
son

konuştur(Kedi("Tekir"))
değişken hayvanlar: dizi<Konuşan> = [Kedi("Pamuk"), Köpek()]
her h hayvanlar içinde
    konuştur(h)
son
```

`uygula` ile bildirilen arayüzün bir yöntemi eksik bırakılırsa derleme hatası verilir. Çeşitler de arayüz uygulayabilir: `çeşit Şekil uygula Konuşan`.

## Genel tipler

Bir fonksiyon, yapı ya da çeşit **tip parametresi** alabilir: `<T>` yazılır ve T yerine her kullanımda başka bir tip gelebilir. Böylece aynı kod hem tam sayılarla hem metinlerle çalışır. Tip parametresi kullanıldığı yerden çıkarılır; Entobi her tip için ayrı, tam tipli bir kopya üretir.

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
yaz(enBüyüğü([3, 9, 2]), enBüyüğü(["armut", "elma", "çilek"]))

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
değişken y: Yığın<metin> = Yığın()
y.it("a")
y.it("b")
yaz(y.çek(), y.çek(), y.çek())
```

Tip çıkarılamıyorsa (örneğin `Yığın()` tek başına yazıldığında) tipi çağrıda yazarsınız: `değişken y = Yığın<metin>()`.

### Kısıt: T ne yapabilmeli?

`T` her tip olabilir. Bu yüzden kısıtsız bir `T` yalnız saklanır, geçirilir ve yazdırılır. `x > en` yazabilmek için sıralanabilen bir tip gerektiğini söylersiniz: `<T: Sıralanabilir>`. Birden çok kısıt `ve` ile bağlanır.

| Kısıt | Verdiği | Uyan tipler |
|---|---|---|
| (yok) | saklamak, geçirmek, döndürmek, yazdırmak (`"{x}"`) | hepsi |
| `Eşitlenebilir` | `==`, `!=`, dizide `içerir` ve `bul` | fonksiyon taşımayan her tip |
| `Anahtar` | harita anahtarı; eşitlik de | tam sayılar, `metin`, `mantık` |
| `Sıralanabilir` | `<`, `<=`, `>`, `>=`, dizide `sırala()`; eşitlik de | tam sayılar, `ondalık`, `para`, `metin` |
| `Sayı` | `x.ondalık()`, dizide `ortalama()`, `enBüyük()`, `enKüçük()`; `Sıralanabilir`in verdikleri de | tam sayılar, `ondalık` |
| `Yerleşimli` | boyu yazılı dizinin öğesi (`dizi<T, 4>`); eşitlik de | tam sayılar, `bitler`, yerleşimli yapılar ve bunların boyu yazılı dizileri |
| `Aktarılabilir` | `başlat` ile göreve geçmek | göreve geçebilen tipler |
| `Kaydedilebilir` | veriye çevrilmek ve veriden kurulmak (`json.yaz`, `json.oku<T>`) | sayılar, `mantık`, `metin`; `uygula Kaydedilebilir` yazan yapı ve çeşitler; bunların `T?`, dizi ve haritaları |
| arayüz adı | arayüzün yöntemleri; `T` o arayüzün beklendiği yere verilebilir | arayüzü `uygula`yan yapı ve çeşitler |

```entobi
arayüz Tanıtan
    fonksiyon tanıt(öz) -> metin
son
yapı Kitap uygula Tanıtan
    ad: metin
    fonksiyon tanıt(öz) -> metin
        döndür "Kitap: {öz.ad}"
    son
son

fonksiyon hepsiniTanıt<T: Tanıtan>(d: dizi<T>)
    her x d içinde
        yaz(x.tanıt())
    son
son

fonksiyon say<T: Anahtar>(d: dizi<T>) -> harita<T, tam>
    değişken kaç: harita<T, tam> = [:]
    her x d içinde
        kaç[x] = (kaç.al(x) ?? 0) + 1
    son
    döndür kaç
son

hepsiniTanıt([Kitap("Çalıkuşu"), Kitap("Sinekli Bakkal")])
yaz(say(["elma", "armut", "elma"]))
```

- Kısıtı unutursanız derleyici tanımı gösterir ve hangi kısıtın eksik olduğunu söyler (T125); `entobi düzelt` ekler.
- Uymayan bir tip verirseniz hata sizin çağrınızı gösterir (T124): `say([1.5])` olmaz, ondalık sayı harita anahtarı olamaz.
- Genel bir yapının kısıtı, o yapıyı kullanan genel fonksiyonda da yazılır.
- `T` ile hesap yapılmaz (`x + y`). İşlemi parametre olarak alın: `işlem: fonksiyon(T, T) -> T`.

## Hatalar

Entobi iki tür sorunu ayırır:

- **Hata**: beklenen, ele alınabilir bir durum. Dosya bulunamadı, kullanıcı sayı yerine harf yazdı gibi. Hata döndürebilen fonksiyon bunu imzasında `fırlatır` ile söyler; çağıran onu ele almak zorundadır.
- **Panik**: programcı hatası. Dizi sınırı aşıldı, sıfıra bölündü, `panik(...)` çağrıldı gibi. Program yeri ve nedeni gösterilerek hemen durur (çıkış kodu 101); hiçbir şey paniği tutamaz.

### fırlatır, fırlat, dene, yakala

```kalıp
fonksiyon ad(…) -> BaşarıTipi fırlatır HataTipi
    …
    fırlat HataDeğeri         // hatayla çık
    …
    döndür değer              // başarıyla çık
son

değişken x = dene ad(…)                 // hatayı çağırana ilet
değişken y = ad(…) yakala h => yedek    // hatayı yerinde ele al
```

- `-> T fırlatır H`: fonksiyon başarıda `T`, hatada `H` tipinde bir değer verir. `döndür` her zaman başarı, `fırlat` her zaman hatadır.
- Hata tipi, `mesaj()` yöntemiyle Türkçe bir açıklama veren `HataTürü` arayüzünü uygular. Ayrı bir tip tanımlamak istemezseniz genel `Hata` tipini kullanırsınız: `fırlatır Hata` yazan fonksiyonda `fırlat "açıklama"` yeterlidir.
- `dene f()`: başarıysa değeri verir, hataysa hatayı hemen çağırana iletir. Bu yüzden yalnız hata döndürebilen bir fonksiyonun içinde ya da dosyanın en dış düzeyinde yazılır.
- `f() yakala h => yedek`: hata olursa hatayı `h` adıyla alır ve yerine `yedek` değerini koyar. Kol `döndür`, `fırlat`, `dur` ya da `devam` da olabilir. `yakala _ =>` hatanın kendisine bakmaz.
- Hatayı görmezden gelmek derleme hatasıdır. Bilerek yok saymak açıkça yazılır: `kaydet(x) yakala _ => yok`.

```entobi
yapı GirdiHatası uygula HataTürü
    girdi: metin
    fonksiyon mesaj(öz) -> metin
        döndür "geçersiz yaş: \"{öz.girdi}\""
    son
son

fonksiyon yaşÇöz(m: metin) -> tam fırlatır GirdiHatası
    değişken yaş = m.tam() yakala _ => fırlat GirdiHatası(m)
    eğer yaş < 0 veya yaş > 150 ise
        fırlat GirdiHatası(m)
    son
    döndür yaş
son

fonksiyon yaşRaporu(m: metin) -> metin fırlatır GirdiHatası
    değişken yaş = dene yaşÇöz(m)         // hata olursa çağırana iletilir
    döndür "yaş: {yaş}"
son

yaz(yaşÇöz("42") yakala _ => 0)
yaz(yaşÇöz("kırk") yakala _ => 0)          // hata: yerine 0
değişken r = yaşRaporu("-5") yakala h => "hata: " + h.mesaj()
yaz(r)
```

Hata olduğunda verecek bir değer yoksa kol `yok` yazılır. O zaman ifadenin tipi `T?` olur ("değer ya da yok"); değişkenin tipi yazılmamışsa ya da `T?` yazılmışsa böyledir. Değer, kullanılmadan önce `yok` olup olmadığına bakılarak açılır (Yok bölümü):

```entobi
fonksiyon sayıMı(m: metin) -> tam?
    döndür m.tam() yakala _ => yok
son

değişken n = "17".tam() yakala _ => yok     // n'nin tipi: tam?
eğer n != yok ise
    yaz(n + 1)                               // → 18
son
yaz(sayıMı("on yedi"))                       // → yok
yaz(sayıMı("5") ?? 0)                        // → 5
```

Tipi `tam` olarak yazılmış bir yer `yok` alamaz: `değişken n: tam = m.tam() yakala _ => yok` derleme hatasıdır; orada bir varsayılan verilir (`yakala _ => 0`).

### Sonuç, Tamam, Hatalı

Hata döndürebilen bir çağrının sonucu aslında bir `Sonuç` değeridir: başarıda `Tamam(değer)`, hatada `Hatalı(hata)`. `dene` ve `yakala` bu değeri açmanın kısa yollarıdır; `eşle` ile iki durumu ayrı ayrı da ele alabilirsiniz:

```entobi
fonksiyon böl(a: tam, b: tam) -> tam fırlatır Hata
    eğer b == 0 ise
        fırlat "sıfıra bölünemez"
    son
    döndür a / b
son

her b [5, 0] içinde
    eşle böl(20, b)
        Tamam(sonuç) => yaz("20 / {b} = {sonuç}")
        Hatalı(h) => yaz("bölünemedi: {h.mesaj()}")
    son
son
```

En dış düzeyde `dene` ile iletilen hata programı `hata: …` iletisiyle bitirir (çıkış kodu 1). İleti, hatanın fırlatıldığı satırı ve iletildiği her `dene` satırını gösterir; buna **hata izi** denir:

```entobi-hata
fonksiyon ayarOku(yol: metin) -> metin fırlatır Hata
    değişken içerik = dene dosyaOku(yol)
    döndür içerik.kırp()
son

değişken ayar = dene ayarOku("ayarlar.txt")
yaz(ayar)
```

### Çok kollu yakala ve sarar

Hata tipi bir çeşit de olabilir. Çok kollu `yakala`, hatanın durumuna göre farklı iş yapar; kollar alt satırlara yazılır ve `son` ile kapanır. Bir hata çeşidinin `sarar` ile işaretli durumu, başka bir hata tipini kendiliğinden sarar: aşağıda `dosyaOku`'nun `DosyaHatası`, `dene` sırasında `AyarHatası.Dosya` durumuna çevrilir.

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
    değişken m = dene dosyaOku(yol)          // DosyaHatası → AyarHatası.Dosya
    eğer değil m.içerir("ad=") ise
        fırlat Eksik("ad")
    son
    döndür m.değiştir("ad=", "").kırp()
son

dene dosyaYaz("ayar1.txt", "ad=Deneme Mağazası\n")
dene dosyaYaz("ayar2.txt", "renk=mavi\n")
her yol ["ayar1.txt", "ayar2.txt", "yok.txt"] içinde
    değişken ad = ayarAdı(yol) yakala h
        Dosya(_) => "varsayılan"
        Eksik(alan) => "eksik alan: {alan}"
    son
    yaz("{yol}: {ad}")
son
```

### Genel Hata: neden ve iz

`fırlatır Hata` yazan bir fonksiyonda `dene` ya da `fırlat` ile geçen tipli hatalar kendiliğinden genel `Hata`ya çevrilir; asıl tip unutulmaz. Genel `Hata` her tipten hata taşıyabildiği için onu ayıran `yakala` kollarında `yoksa` zorunludur; kol tip adıyla (`ZamanAşımı(z)`) ya da tip ve durum adıyla (`BağlantıHatası.Zaman(z)`) yazılır. `h.neden()` sarılmış alt hatayı (`Hata?` olarak), `h.iz()` hata izini metin olarak verir.

```entobi
yapı ZamanAşımı uygula HataTürü
    süre: tam
    fonksiyon mesaj(öz) -> metin
        döndür "{öz.süre} sn içinde yanıt yok"
    son
son

çeşit BağlantıHatası uygula HataTürü
    sarar Zaman(h: ZamanAşımı)
    Reddedildi
    fonksiyon mesaj(öz) -> metin
        eşle öz
            Zaman(_) => döndür "bağlantı zaman aşımına uğradı"
            Reddedildi => döndür "bağlantı reddedildi"
        son
    son
son

fonksiyon bekle() -> metin fırlatır ZamanAşımı
    fırlat ZamanAşımı(30)
son

fonksiyon bağlan() -> metin fırlatır BağlantıHatası
    döndür dene bekle()                      // ZamanAşımı → BağlantıHatası.Zaman
son

fonksiyon başlat(n: tam) -> metin fırlatır Hata
    eğer n == 0 ise
        fırlat "başlatma sayısı sıfır olamaz"
    son
    döndür dene bağlan()                     // BağlantıHatası → Hata
son

her n 0..2 içinde
    değişken s = başlat(n) yakala h
        BağlantıHatası.Zaman(z) => "{z.süre} sn beklendi"
        yoksa => "genel hata: " + h.mesaj()
    son
    yaz(s)
son
değişken asıl = başlat(1) yakala h => h.neden()?.mesaj() ?? "-"
yaz("asıl neden: {asıl}")
değişken iz = başlat(1) yakala h => h.iz()
yaz(iz)
```

Panik ise tutulamaz. Girdiye bağlı durumlar için panik etmeyen kardeşleri kullanın: `d[i]` yerine `d.al(i)`, `h[a]` yerine `h.al(a)`.

## Görevler: aynı anda iş yapmak

Bir program olağan durumda işlerini sırayla yapar. **Görev**, bir fonksiyonu programın geri kalanıyla aynı anda, başka bir işlemci çekirdeğinde yürütür. `değişken g = başlat f(x)` görevi başlatır, `g.sonuç()` bitmesini bekleyip değerini verir:

```entobi
fonksiyon asalSay(alt: tam, üst: tam) -> tam
    değişken adet = 0
    her n alt..üst içinde
        değişken asal = n > 1
        değişken b = 2
        döngü asal ve b * b <= n iken
            eğer n % b == 0 ise
                asal = yanlış
            son
            b += 1
        son
        eğer asal ise
            adet += 1
        son
    son
    döndür adet
son

değişken a = başlat asalSay(0, 10000)
değişken b = başlat asalSay(10000, 20000)
yaz("20000'den küçük asal sayı:", a.sonuç() + b.sonuç())
```

Bilinmesi gerekenler:

- **Görev kendi verisiyle çalışır.** Verdiğiniz değerler ona kopyalanır, sonucu da size kopyalanır. Görevin içinden dışarıdaki değişken değiştirilemez; bu yüzden iki görev birbirinin verisini bozamaz.
- **Görev, başlatıldığı bloktan uzun yaşamaz.** Bloktan çıkılırken sürüyorsa bitmesi beklenir.
- **Görevin yazdıkları**, görev beklendiği anda topluca görünür. Çıktının sırası her çalıştırmada aynıdır.
- **Görev adıyla yapılabilen tek şey `sonuç()` çağırmaktır.** Görev bir diziye konamaz, başka fonksiyona verilemez.

Hata döndürebilen fonksiyonun görevinde `sonuç()` da hata döndürebilir; `dene` ya da `yakala` ile ele alınır:

```entobi
değişken ilk = başlat dosyaBoyu("yok.txt")
değişken ikinci = başlat dosyaBoyu("bu-da-yok.txt")
yaz(ilk.sonuç() yakala _ => -1, ikinci.sonuç() yakala _ => -1)

fonksiyon dosyaBoyu(yol: metin) -> tam fırlatır DosyaHatası
    döndür (dene dosyaOku(yol)).uzunluk()
son
```

Böyle bir görevin sonucu, fonksiyondan hatasız çıkılan her yolda okunmalıdır; yoksa hata sessizce kaybolurdu ve Entobi derlemeyi durdurur (T084). Şu program derlenmez, çünkü `ayrıntılı` yanlışken görevin hatasını kimse görmez:

```entobi-hata
fonksiyon oku(yol: metin) -> metin fırlatır DosyaHatası
    döndür dene dosyaOku(yol)
son
fonksiyon rapor(ayrıntılı: mantık)
    değişken g = başlat oku("rapor.txt")
    eğer ayrıntılı ise
        yaz(g.sonuç() yakala h => h.mesaj())
    son
son
rapor(yanlış)
```

> **Ne zaman işe yarar?** Uzun süren hesapta: dört ağır hesap dört görevle yaklaşık dört kat hızlanır. Çok veri taşıyıp az iş yapan görev ise kopyalama yüzünden programı yavaşlatır; milyonlarca sayıyı yalnızca toplamak için görev kullanmayın.

## Modüller

Her `.ent` dosyası bir **modüldür**. Bir dosya, başka bir dosyanın tanımlarını `kullan` ile alır ve onlara **modül adıyla** erişir: `para.kdvli(100.0)`. Başka dosyalara açılacak tanımlar `açık` ile işaretlenir; işaretsiz tanımlar o dosyaya özeldir (gizli).

```entobi-dosya moduller/para.ent
// Kütüphane: başka dosyaların kullanması için.
açık sabit KDV_ORANI = 20

açık fonksiyon kdvli(tutar: ondalık) -> ondalık
    döndür kuruşaYuvarla(tutar * (1 + KDV_ORANI / 100.0))
son

açık yapı Ürün
    açık ad: metin
    açık fiyat: ondalık
son

fonksiyon kuruşaYuvarla(x: ondalık) -> ondalık      // gizli: yalnız bu dosyada
    döndür (x * 100).yuvarla() / 100.0
son
```

```entobi dosya=ana.ent
kullan "moduller/para"                 // projenin dosyası: tırnak içinde, uzantısız
kullan standart/zaman olarak takvim    // standart modül; erişim adını biz verdik

değişken ü = para.Ürün("Kalem", 12.5)
yaz(ü.ad, para.kdvli(ü.fiyat), para.KDV_ORANI)
yaz(para.kdvli(99.99))
yaz(takvim.artıkYılMı(2028))
```

Gizli bir tanıma başka dosyadan erişilemez:

```entobi-hata dosya=ana.ent
kullan "moduller/para"
yaz(para.kuruşaYuvarla(1.234))
```

Kurallar:

- **Yol**: projenin kök klasöründen yazılır (ana dosyanın klasörü; üst klasörlerden birinde `entobi.paket` adlı dosya varsa orası), uzantısız ve diskteki adla harfi harfine aynı. Standart modüller `kullan standart/ad` ile alınır.
- **Erişim adı**: yolun son parçasıdır (`para`). `olarak` ile başka bir ad verilebilir; dosya adı geçerli bir ad değilse (`kdv-hesap` gibi) gereklidir. Aynı adda yerel değişken tanımlanamaz.
- **Başka modülün çeşidi**: durumu tipiyle yazılır: `json.Değer.Sayı(1)`. Tipin belli olduğu yerde yalnız adı yeter: `eşle` kollarında (`Sayı(x) =>`), argümanda, tipi yazılmış değişkende (`değişken d: json.Değer = Sayı(1)`), `d == Yok` karşılaştırmasında.
- **Görünürlük**: `açık` dışa açar; fonksiyon, yapı, çeşit, arayüz ve sabitlerde kullanılır. Yapının alanları ve yöntemleri tek tek açılır (`açık ad: metin`). Açık bir çeşidin durumları onunla birlikte açıktır.
- **Kütüphane ve program**: en dış düzeyinde en az bir `açık` tanım olan dosya kütüphanedir; kütüphanede kendiliğinden çalışan kod olmaz (en dış düzeyde yalnız tanımlar ve sayı, metin ya da mantık değerli sabitler bulunur). `açık` tanımı olmayan dosya programdır, `kullan` edilemez.
- İki modül birbirini kullanamaz; ortak parçayı üçüncü bir modüle taşıyın.
- Kullanılmayan `kullan` satırı uyarı verir; `entobi düzelt` siler.

# Yerleşik fonksiyonlar ve yöntemler

**Yerleşik fonksiyon**, Entobi'nin içinde hazır gelen, tanımlamadan kullanılan fonksiyondur: `yaz(...)` gibi. **Yöntem** ise bir değerin arkasına nokta konarak çağrılan fonksiyondur: `"merhaba".uzunluk()`. Hangi yöntemlerin kullanılabileceği değerin tipine bağlıdır.

Tablolardaki **imza**, fonksiyonun ne aldığını ve ne verdiğini gösterir: `m.böl(ayraç: metin) -> dizi<metin>`, "bir metin alır, metin dizisi verir" demektir. `->` yoksa fonksiyon değer döndürmez. `fırlatır` yazanlar hata döndürebilir ve `dene` ya da `yakala` ile çağrılır. İmzadaki parametre adları yalnız açıklama içindir: yerleşiklere argümanlar sırayla verilir, `ad: değer` biçimi kullanılmaz.

Yerleşik adlar sizin tanımlarınızla gölgelenebilir: kendi `oku` fonksiyonunuzu yazarsanız o dosyada sizinki geçerli olur.

<!-- kapsam: yerleşik-genel -->

## Genel fonksiyonlar

### Ekrana yazma ve girdi okuma

| Fonksiyon | İmza | Açıklama |
|---|---|---|
| `yaz` | `yaz(değer, …)` | değerleri aralarına boşluk koyarak yazar ve satırı bitirir; `yaz()` boş satır yazar. Her tipten değer verilebilir |
| `yazBitişik` | `yazBitişik(değer, …)` | `yaz` gibi, ama satırı bitirmez |
| `oku` | `oku() -> metin?` | standart girdiden bir satır okur (satır sonu karakteri olmadan); girdi bitince `yok` verir; satır geçerli UTF-8 değilse program panikle durur |

```entobi
yaz("Toplam:", 42, 3.5, doğru, [1, 2], ["a": 1], yok)
yazBitişik("Yükleniyor")
yazBitişik(".", ".", ".")
yaz()
yaz("bitti")
```

### Matematik

| Fonksiyon | İmza | Açıklama |
|---|---|---|
| `karekök` | `karekök(x: ondalık) -> ondalık` | karekök; tam sayı da verilebilir |
| `üs` | `üs(taban: ondalık, kuvvet: ondalık) -> ondalık` | üs alma (tam sayılar için `x.üs(n)` yöntemi de var) |
| `sin`, `cos`, `tan` | `sin(x: ondalık) -> ondalık` | trigonometri; açı radyan cinsinden; sonuç gerçek değere en yakın ondalıktır, her makinede aynıdır |
| `log` | `log(x: ondalık) -> ondalık` | doğal logaritma (e tabanında) |
| `enBüyük`, `enKüçük` | `enBüyük(a, b)` | iki sayıdan büyüğünü / küçüğünü verir; ikisi de tamsa sonuç tam, değilse ondalıktır; `SayıDeğil` yok sayılır |
| `PI`, `E` | sabit | π = 3.14159… ve e = 2.71828… |

```entobi
yaz(karekök(2.0), karekök(16), üs(2.0, 0.5), üs(2, 10))
yaz(sin(PI / 2), cos(0.0), tan(0.0), log(E))
yaz(enBüyük(3, 9), enKüçük(3, 9), enBüyük(1, 2.5))
yaz((PI * 100).yuvarla() / 100.0)
```

### Rastgele sayı, zaman ve bekleme

| Fonksiyon | İmza | Açıklama |
|---|---|---|
| `rastgele` | `rastgele(alt: tam, üst: tam) -> tam` | iki sınır dahil rastgele tam sayı |
| `rastgeleOndalık` | `rastgeleOndalık() -> ondalık` | 0 ile 1 arasında (0 dahil, 1 hariç) rastgele ondalık |
| `şimdi` | `şimdi() -> ondalık` | Unix zamanı: 1 Ocak 1970'ten bu yana geçen saniye. Tarih için `zaman` modülü (5. bölüm) |
| `geçenSüre` | `geçenSüre() -> ondalık` | programın başından beri geçen saniye; süre ölçmek için |
| `uyu` | `uyu(milisaniye: tam)` | verilen süre kadar bekler |

```entobi
değişken zar = rastgele(1, 6)
yaz("zar: {zar}", zar >= 1 ve zar <= 6)
değişken başla = geçenSüre()
uyu(50)
değişken süre = geçenSüre() - başla
yaz("bekleme yaklaşık {(süre * 1000).yuvarla()} ms sürdü")
yaz(rastgeleOndalık() < 1.0, şimdi() > 1_700_000_000.0)
```

### Programın akışı

| Fonksiyon | İmza | Açıklama |
|---|---|---|
| `argümanlar` | `argümanlar() -> dizi<metin>` | komut satırında dosya adından sonra yazılan sözcükler |
| `çık` | `çık(kod: tam)` | programı hemen bitirir; `kod` çıkış kodu olur |
| `doğrula` | `doğrula(koşul: mantık, mesaj: metin)` | koşul yanlışsa "doğrulama başarısız" paniği verir; testlerin temelidir |
| `panik` | `panik(mesaj: metin)` | programcı hatası: programı yeriyle birlikte durdurur (çıkış kodu 101); hiçbir `yakala` tutamaz |

```entobi-panik
fonksiyon yüzde(pay: tam, payda: tam) -> tam
    doğrula(payda > 0, "payda sıfırdan büyük olmalı")
    döndür pay * 100 / payda
son
yaz(yüzde(1, 4))
yaz(yüzde(1, 0))
```

### Dosyalar

| Fonksiyon | İmza | Açıklama |
|---|---|---|
| `dosyaOku` | `dosyaOku(yol: metin) -> metin fırlatır DosyaHatası` | dosyanın bütün içeriğini metin olarak okur |
| `dosyaYaz` | `dosyaYaz(yol: metin, içerik: metin) fırlatır DosyaHatası` | dosyayı oluşturur ya da içeriğini baştan yazar |
| `dosyaEkle` | `dosyaEkle(yol: metin, içerik: metin) fırlatır DosyaHatası` | içeriği dosyanın sonuna ekler; dosya yoksa oluşturur |
| `dosyaYazGüvenli` | `dosyaYazGüvenli(yol: metin, içerik: metin) fırlatır DosyaHatası` | önce geçici bir dosyaya yazıp diske kesinleştirir, sonra tek adımda eskisinin yerine koyar; elektrik kesilse bile dosya ya eski ya yeni haliyle kalır. Kayıt dosyaları için bunu kullanın |
| `dosyaBaytOku` | `dosyaBaytOku(yol: metin) -> dizi<bayt> fırlatır DosyaHatası` | metin olmayan (ikili) dosyayı bayt bayt okur |
| `dosyaBaytYaz` | `dosyaBaytYaz(yol: metin, veri: dizi<bayt>) fırlatır DosyaHatası` | baytları dosyaya yazar; dosyanın eski içeriği silinir |
| `dosyaEşle` | `dosyaEşle(yol: metin, konum: tam, boy: tam) -> doğal64 fırlatır DosyaHatası` | dosyanın o aralığını belleğe eşler ve adresini verir; yalnız derlenmiş programda çalışır |
| `dosyaVarMı` | `dosyaVarMı(yol: metin) -> mantık` | dosya var mı |

Göreli yollar, `entobi` komutunu çalıştırdığınız klasöre göredir (program dosyasının bulunduğu klasöre göre değil). Hata türleri (`DosyaHatası`: `Bulunamadı`, `İzinYok`, `ZatenVar`, `Diğer`) 5. bölümde. Klasörler, taşıma ve silme için: `dosya` modülü (5. bölüm).

```entobi
dene dosyaYaz("notlar.txt", "birinci satır\n")
dene dosyaEkle("notlar.txt", "ikinci satır\n")
değişken içerik = dene dosyaOku("notlar.txt")
yaz(içerik.satırlar())
yaz(dosyaVarMı("notlar.txt"), dosyaVarMı("olmayan.txt"))
dene dosyaYazGüvenli("kayit.json", "\{\"sayaç\": 1\}")
yaz(dene dosyaOku("kayit.json"))
değişken yedek = dosyaOku("olmayan.txt") yakala h => "okunamadı: " + h.mesaj()
yaz(yedek)
dosyaYaz("olmayan_klasör/a.txt", "x") yakala h => yaz("yazılamadı: " + h.mesaj())
dene dosyaBaytYaz("veri.bin", [0, 255, 0x41])
yaz(dene dosyaBaytOku("veri.bin"))
```

### Giriş/çıkış kapıları

Yalnız `entobi derle --çekirdek` ile derlenen programda çalışır ve `güvensiz` gerekçesi ister ("Aygıtla konuşmak" bölümü).

| Fonksiyon | İmza | Açıklama |
|---|---|---|
| `kapıOku8` | `kapıOku8(kapı: doğal16) -> doğal8` | kapıdan 8 bit okur |
| `kapıOku16` | `kapıOku16(kapı: doğal16) -> doğal16` | kapıdan 16 bit okur |
| `kapıOku32` | `kapıOku32(kapı: doğal16) -> doğal32` | kapıdan 32 bit okur |
| `kapıYaz8` | `kapıYaz8(kapı: doğal16, değer: doğal8)` | kapıya 8 bit yazar |
| `kapıYaz16` | `kapıYaz16(kapı: doğal16, değer: doğal16)` | kapıya 16 bit yazar |
| `kapıYaz32` | `kapıYaz32(kapı: doğal16, değer: doğal32)` | kapıya 32 bit yazar |

### Harf kodları ve web adresleri

| Fonksiyon | İmza | Açıklama |
|---|---|---|
| `harfKodundan` | `harfKodundan(kod: tam) -> metin` | Unicode kodu verilen harfi verir (`harfKodundan(231)` → `ç`); geçersiz kodda panik. Tersi: `m.harfKodu()` |
| `urlKodla` | `urlKodla(m: metin) -> metin` | metni web adresinde kullanılabilir hale getirir: harf, rakam ve `-._~` dışındaki her bayt `%XX` olur |
| `urlÇöz` | `urlÇöz(m: metin) -> metin` | `urlKodla`nın tersi; `+` boşluk olarak okunur |

```entobi
yaz(harfKodundan(231), harfKodundan(0x130), "ş".harfKodu())
değişken kodlu = urlKodla("çay & şeker = 2")
yaz(kodlu)
yaz(urlÇöz(kodlu), urlÇöz("ad=Ay%C5%9Fe+Y%C4%B1lmaz"))
```

### Web modülünün iç katmanı

Aşağıdakiler `standart/web` modülünün üzerine kurulduğu alt katmandır. Yalnız o modülün içinde görünür; programlar web sunucusunu `web.sunucuBaşlat` ile kurar (5. bölüm).

| Fonksiyon | İmza | Açıklama |
|---|---|---|
| `ağDinle` | `ağDinle(port: tam) -> tam fırlatır AğHatası` | 127.0.0.1 üzerinde portu dinlemeye başlar, sunucu numarası verir |
| `ağPort` | `ağPort(sunucu: tam) -> tam` | dinlenen portu verir (port 0 istenmişse seçilen port) |
| `ağBekle` | `ağBekle(sunucu: tam) -> tam` | sıradaki olayı bekler: bağlantı numarası × 8 + olay türü (0 başlık, 1 gövde geldi; ötekiler hata) |
| `ağMetin` | `ağMetin(sunucu: tam, bağlantı: tam) -> metin` | son olayın metni: isteğin başlığı ya da gövdesi |
| `ağGövde` | `ağGövde(sunucu: tam, bağlantı: tam, boy: tam, sürdür: mantık)` | `boy` baytlık gövdeyi okutmaya başlar |
| `ağYanıtla` | `ağYanıtla(sunucu: tam, bağlantı: tam, başlık: metin, gövde: metin)` | yanıtı gönderir, bağlantıyı kapatır |
| `ağBoy` | `ağBoy(m: metin) -> tam` | metnin bayt sayısı |

### Dosya ve klasör alt katmanı

Bunlar da yalnız `standart/dosya` modülünün içinde görünür; programlar 5. bölümdeki `dosya` modülünü kullanır.

| Ad | İmza | Açıklama |
|---|---|---|
| `dosyaBilgisi` | `dosyaBilgisi(yol: metin, izle: mantık) -> dizi<tam>` | tür numarası, boy, değişme zamanı (saniye, nanosaniye) |
| `klasörOku` | `klasörOku(yol: metin) -> dizi<bayt>` | girdilerin sıralanmamış listesi |
| `klasörAç` | `klasörAç(yol: metin)` | tek klasör oluşturur |
| `yolSil` | `yolSil(yol: metin, klasör: mantık)` | dosyayı ya da boş klasörü siler |
| `ağaçSil` | `ağaçSil(yol: metin, üst: metin, ad: metin)` | `üst` klasöründeki `ad` klasörünü içindekilerle siler; `yol` ileti içindir |
| `yolTaşı` | `yolTaşı(eski: metin, yeni: metin, üzerineYaz: mantık)` | yeniden adlandırır |
| `dosyaAç` | `dosyaAç(yol: metin, kip: tam) -> tam` | dosyayı açar, numarasını verir |
| `dosyaParçaOku` | `dosyaParçaOku(değiştir tampon: dilim<bayt>, no: tam, konum: tam, yol: metin) -> tam` | tamponu doldurur, okunan baytı verir |
| `dosyaParçaYaz` | `dosyaParçaYaz(tampon: dilim<bayt>, no: tam, konum: tam, yol: metin)` | hepsini yazar |
| `dosyaİşi` | `dosyaİşi(yol: metin, no: tam, ne: tam, değer: tam) -> tam` | boy, boy değiştirme, kesinleştirme, izin |
| `dosyaKapat` | `dosyaKapat(no: tam)` | açık dosyayı kapatır |

`standart/şifre` modülünün altında da tek bir çağrı vardır: `gerçekRastgele() -> doğal64`, işletim sisteminin verdiği rastgele 64 bit. Programlar `şifre.rastgeleBaytlar` kullanır.

### Bağlantı alt katmanı

Yalnız `standart/bağlantı` modülünün içinde görünür. Sonuç eksiyse işletim sisteminin hata kodudur.

| Ad | İmza | Açıklama |
|---|---|---|
| `uçBağlan` | `uçBağlan(adres: dizi<bayt>, kapı: tam, tür: tam, süre: tam) -> tam` | 4 ya da 16 baytlık adrese bağlanır, numara verir; `tür` 0 TCP, 1 UDP |
| `uçOku` | `uçOku(değiştir tampon: dilim<bayt>, no: tam) -> tam` | gelmiş olanı okur |
| `uçYaz` | `uçYaz(veri: dilim<bayt>, no: tam) -> tam` | hepsini yazar |
| `uçİşi` | `uçİşi(no: tam, ne: tam, değer: tam) -> tam` | bekleme süresi, yazmayı bitirme, kapatma |
| `uçSistem` | `uçSistem(ne: tam) -> metin` | 0: `hosts` dosyasının yolu; 1: ad sunucuları; 2: güvenilen kök sertifikalar (Linux'ta 1 ve 2 boştur, dosyadan okunur) |
| `uçKökİste` | `uçKökİste(zincir: dizi<bayt>, süre: tam) -> metin` | Windows'ta eksik kök sertifikayı işletim sisteminden ister ve verir; Linux'ta boş |

### Program çalıştırma alt katmanı

Yalnız `standart/program` modülünün içinde görünür. Sonuç eksiyse işletim sisteminin hata kodudur.

| Ad | İmza | Açıklama |
|---|---|---|
| `uçOrtam` | `uçOrtam(ne: tam) -> dizi<bayt>` | 0: ortam değişkenleri (`AD=değer`, her birinin ardında sıfır); 1: çalışılan klasör |
| `uçProgramAç` | `uçProgramAç(paket: dizi<bayt>, aday: tam, argüman: tam, ortam: tam, kip: tam, girdi: dizi<bayt>) -> tam` | adaylardan ilk açılanı başlatır, numara verir |
| `uçProgramOku` | `uçProgramOku(değiştir tampon: dilim<bayt>, no: tam, süre: tam) -> tam` | yazdığını bekler ve okur; 0: program bitti |
| `uçProgramİşi` | `uçProgramİşi(no: tam, ne: tam) -> tam` | 0: durdurur; 1: bitiş kodunu verir, numarayı bırakır |

<!-- kapsam-son -->

<!-- kapsam: yerleşik-her-tip -->

## Her tipte: metin()

Her değerin `metin()` yöntemi vardır: `x.metin() -> metin`, değeri `yaz`ın yazdığı biçimde metne çevirir. Metin içi ifade (`"{x}"`) de aynı işi yapar.

```entobi
yaz(5.metin() + " adet", 2.5.metin(), doğru.metin(), [1, 2].metin().uzunluk())
```

<!-- kapsam-son -->

<!-- kapsam: yerleşik-tam -->

## tam yöntemleri

| Yöntem | İmza | Açıklama |
|---|---|---|
| `ondalık` | `x.ondalık() -> ondalık` | ondalığa çevirir |
| `mutlak` | `x.mutlak() -> tam` | mutlak değer (işaretsiz büyüklük) |
| `üs` | `x.üs(n: tam) -> tam` | x üzeri n; n eksi olamaz, sonuç sınırı aşarsa panik |
| `yerelBiçim` | `x.yerelBiçim() -> metin` | binlik ayraçlı Türkçe yazım: `1.234.567` |
| `metin` | `x.metin() -> metin` | metne çevirir |

```entobi
değişken x = -1234567
yaz(x.mutlak(), x.yerelBiçim(), x.ondalık() / 2, 3.üs(4), 2.üs(62))
```

Aşağıdaki yöntemler dar tiplerde de vardır; genişlik, yöntemi çağırdığınız sayının tipidir (`mutlak`, `üs` ve `yerelBiçim` yalnız `doğal64`te yoktur). `T` o tiptir.

| Yöntem | İmza | Açıklama |
|---|---|---|
| `bayt`, `tam8`, `tam16`, `tam32`, `tam`, `doğal16`, `doğal32`, `doğal64` | `x.bayt() -> bayt` | adındaki tipe çevirir; sığmazsa panik |
| `sarmalıBayt`, `sarmalıTam8`, `sarmalıTam16`, `sarmalıTam32`, `sarmalıTam`, `sarmalıDoğal16`, `sarmalıDoğal32`, `sarmalıDoğal64` | `x.sarmalıBayt() -> bayt` | adındaki tipe çevirir; sığmayan üst bitleri atar |
| `sarmalıTopla`, `sarmalıÇıkar`, `sarmalıÇarp` | `x.sarmalıTopla(y: T) -> T` | işlemi yapar, taşan bitleri atar |
| `sarmalıKaydır` | `x.sarmalıKaydır(n: tam) -> T` | sola kaydırır, taşan bitleri atar |
| `doyumluTopla`, `doyumluÇıkar` | `x.doyumluTopla(y: T) -> T` | taşınca tipin en büyük ya da en küçük değerinde kalır |
| `bitDöndürSola`, `bitDöndürSağa` | `x.bitDöndürSola(n: tam) -> T` | bitleri döndürür: bir uçtan çıkan bit öbür uçtan girer |
| `birSayısı` | `x.birSayısı() -> tam` | 1 olan bitlerin sayısı |
| `baştakiSıfır`, `sondakiSıfır` | `x.baştakiSıfır() -> tam` | en üstteki / en alttaki 1'den önceki sıfırların sayısı |
| `baytlarıÇevir` | `x.baytlarıÇevir() -> T` | bayt sırasını ters çevirir (ağ sırası) |
| `bitlerdenOndalık` | `x.bitlerdenOndalık() -> ondalık` | `bitleri()`nin tersi; yalnız `doğal64`te |
| `onaltılı`, `ikili` | `x.onaltılı(basamak: tam = 1) -> metin` | 16'lık ya da 2'lik yazım, en az verilen basamak kadar |

```entobi
değişken b: bayt = 0b1001_0110
yaz(b.birSayısı(), b.baştakiSıfır(), b.sondakiSıfır(), b.ikili(8), b.onaltılı(2))
yaz(b.bitDöndürSola(1).ikili(8), b.sarmalıKaydır(1).ikili(8), b.doyumluÇıkar(200))
değişken adres: doğal32 = 0xc0a8_0001
yaz(adres.baytlarıÇevir().onaltılı(8), adres.sarmalıBayt(), adres.sarmalıTam32())
```

<!-- kapsam-son -->

<!-- kapsam: yerleşik-ondalık -->

## ondalık yöntemleri

| Yöntem | İmza | Açıklama |
|---|---|---|
| `tam` | `x.tam() -> tam` | kesri atar (sıfıra doğru): `-3.7` → `-3` |
| `yuvarla` | `x.yuvarla() -> tam` | en yakın tama yuvarlar; yarım sıfırdan uzağa gider (`2.5` → `3`, `-2.5` → `-3`) |
| `taban` | `x.taban() -> tam` | aşağı yuvarlar: `-3.2` → `-4` |
| `tavan` | `x.tavan() -> tam` | yukarı yuvarlar: `3.2` → `4` |
| `mutlak` | `x.mutlak() -> ondalık` | mutlak değer |
| `yakınMı` | `x.yakınMı(y: ondalık, pay: ondalık) -> mantık` | iki sayı neredeyse eşit mi; fark, büyük olanın `pay` katını geçmez (yazılmazsa milyarda bir) |
| `biçimle` | `x.biçimle(basamak: tam) -> metin` | noktadan sonra tam `basamak` hane yazar; yarımı sıfırdan uzağa yuvarlar |
| `yerelBiçim` | `x.yerelBiçim(basamak: tam) -> metin` | Türkçe yazım: binlik ayracı nokta, ondalık ayracı virgül |
| `bitleri` | `x.bitleri() -> doğal64` | sayının bellekteki 64 biti (IEEE 754); ikili dosya ve ağ biçimleri için. Tersi: `b.bitlerdenOndalık()` |
| `metin` | `x.metin() -> metin` | metne çevirir |

```entobi
değişken fiyat = 1234.5
yaz(fiyat.tam(), fiyat.yuvarla(), fiyat.taban(), fiyat.tavan())
yaz((-3.7).tam(), (-3.2).taban(), 2.5.yuvarla(), (-2.5).yuvarla())
yaz(fiyat.biçimle(2), fiyat.yerelBiçim(2), 0.125.biçimle(2), (-4.25).mutlak())
yaz("Tutar: {fiyat.yerelBiçim(2)} TL")
sabit onda = 0.1
yaz((onda + 0.2).yakınMı(0.3), 98.0.yakınMı(100.0, pay: 0.05))
```

Ondalık hesap son basamakta yuvarlanır, bu yüzden `0.1 + 0.2 == 0.3` yanlıştır. Hesapladığınız ondalığı `==` ile değil `yakınMı` ile karşılaştırın (derleyici uyarır, U023). 0'a yakınlık için `x.mutlak() < 0.001` yazın: hiçbir sayı 0'a oranla yakın sayılmaz.

<!-- kapsam-son -->

<!-- kapsam: yerleşik-metin -->

## Ölçü birimleri

Metreyle saniyeyi toplamak ya da kilometreyi metre sanmak derlemede yakalanır: sayının birimini yazın, gerisini derleyici izler.

| Yazım | Anlamı |
|---|---|
| `5<m>`, `9.81<m/sn2>` | birimli sayı; `<` sayıya bitişiktir |
| `ondalık<km/saat>` | birimli sayının tipi |
| `x.çevir<m/sn>()` | aynı büyüklüğün başka birimine çevirir |
| `x * 1<kg>` | birimsiz sayıya birim verir |
| `x / 1<kg>` | birimden ayırır, düz `ondalık` kalır |

```entobi
fonksiyon düşüşHızı(yükseklik: ondalık<m>) -> ondalık<m/sn>
    döndür karekök(2 * 9.81<m/sn2> * yükseklik)
son
sabit v = düşüşHızı(20<m>)
yaz(v)
yaz(v.çevir<km/saat>().biçimle(1))
yaz(70<kg> * 9.81<m/sn2>)
yaz(sin(30<derece>.çevir<radyan>()).biçimle(2))
yaz([180<cm>, 165<cm>].ortalama().çevir<m>())
```

<!-- çıktıda: 71.3 km/saat -->

Birimler tutmuyorsa program derlenmez:

```entobi-hata
sabit yol = 2<km> + 500<m>
```

Doğrusu: `2<km>.çevir<m>() + 500<m>`.

- Temel birimler `m`, `kg`, `sn`, `A`, `K`, `mol`, `cd`. Türetilmişler `N`, `Pa`, `J`, `W`, `V`, `C`, `ohm`, `F`, `H`, `T`, `Wb`, `Hz`. Günlük olanlar `g`, `ton`, `L`, `dk`, `saat`, `gün`, `inç`, `bar`, `atm`, `eV`, `derece`, `radyan`.
- Ön ek alabilirler: `p`, `n`, `µ`, `m` küçültür; `k`, `M`, `G`, `T` büyütür. `km`, `mm`, `cm`, `msn`, `mg`, `mL`, `kN`, `MW`, `GHz`.
- Üs ardına yazılan rakamdır: `m2`, `cm3`, `sn2`.
- Saniye `sn` yazılır, `s` yoktur: "km/s" yazısı günlük dilde kilometre bölü saat diye de okunur, arada 3600 kat fark vardır.
- Sıcaklık kelvindir. Santigrat için `(c + 273.15) * 1<K>`.
- Birimli sayı `json` ve `veritabanı` ile saklanmaz; sayıyı ayırıp birimi alanın adına yazın (`hızKmSaat`).

## Para

Fiyat, tutar ve bakiye için `para` tipi vardır. Kuruşu kuruşuna doğrudur; `ondalık` ise son basamakta yuvarlanır ve kimi tutarda bir kuruş şaşar.

| Yazım | Anlamı |
|---|---|
| `12.50<TL>` | para; `<` sayıya bitişiktir |
| `x + y`, `x - y`, `x * 3` | kesin hesap |
| `x.çarp(oran)`, `x.böl(sayı)` | en yakın kuruşa yuvarlar, yarım kuruş yukarı |
| `x.paylaştır(3)`, `x.paylaştır([70, 30])` | parçalara böler; toplamları her zaman `x` |
| `x / y` | iki tutarın oranı, `ondalık` |
| `n * 1<TL>`, `x.kuruş()`, `m.para()` | sayıdan paraya, paradan kuruş sayısına, metinden paraya |
| `x.yerelBiçim()` | `1.249,90 TL` |

```entobi
sabit ara = 1249.90<TL> * 3
sabit indirim = ara.çarp(0.15)
sabit ödenecek = ara - indirim
sabit matrah = ödenecek.böl(1.2)
yaz("ara toplam {ara.yerelBiçim()}")
yaz("indirim    {indirim.yerelBiçim()}")
yaz("ödenecek   {ödenecek.yerelBiçim()}, KDV'si {(ödenecek - matrah).yerelBiçim()}")
yaz(100<TL>.paylaştır(3))
```

<!-- çıktıda: ödenecek   3.187,24 TL, KDV'si 531,21 TL -->

Yuvarlanan hesap işleçle yazılmaz, bu yüzden yuvarlama nerede olduysa kodda görünür:

```entobi-hata
sabit kdv = 100<TL> * 0.2
```

Doğrusu: `100<TL>.çarp(0.2)`.

- Metinden okurken en çok iki kesir basamağı kabul edilir; `"1.250"` hatadır, çünkü bin iki yüz elli demek olabilir.
- `para` `json`, `csv` ve `veritabanı` ile saklanır.
- Yalnız Türk lirası vardır; dolar gibi başka para birimleri `ondalık` tutulur.

## metin yöntemleri

Metin yöntemleri metni değiştirmez, yeni bir metin verir. "Harf sırası" 0'dan başlar ve bayt değil harf sayar.

| Yöntem | İmza | Açıklama |
|---|---|---|
| `uzunluk` | `m.uzunluk() -> tam` | harf sayısı; birleşik emoji birden çok sayılır |
| `boşMu` | `m.boşMu() -> mantık` | metin boş mu (`""`) |
| `büyükHarf` | `m.büyükHarf() -> metin` | büyük harfe çevirir (Türkçe: `i → İ`) |
| `küçükHarf` | `m.küçükHarf() -> metin` | küçük harfe çevirir (Türkçe: `I → ı`) |
| `kırp` | `m.kırp() -> metin` | baştaki ve sondaki boşlukları (satır sonu, sekme dahil) atar |
| `içerir` | `m.içerir(parça: metin) -> mantık` | parça metinde geçiyor mu |
| `ileBaşlar` | `m.ileBaşlar(parça: metin) -> mantık` | metin bu parçayla mı başlıyor |
| `ileBiter` | `m.ileBiter(parça: metin) -> mantık` | metin bu parçayla mı bitiyor |
| `bul` | `m.bul(parça: metin) -> tam?` | parçanın ilk geçtiği harf sırası; yoksa `yok` |
| `böl` | `m.böl(ayraç: metin) -> dizi<metin>` | metni ayraçtan parçalara böler; boş ayraç harflere ayırır |
| `değiştir` | `m.değiştir(eski: metin, yeni: metin) -> metin` | eski parçanın bütün geçişlerini değiştirir |
| `harfler` | `m.harfler() -> dizi<metin>` | harflerin dizisi |
| `baytlar` | `m.baytlar() -> dizi<bayt>` | metnin UTF-8 baytları; Türkçe harfler 2 bayt tutar |
| `satırlar` | `m.satırlar() -> dizi<metin>` | satırlara böler (`\r\n` de tanınır) |
| `tekrarla` | `m.tekrarla(n: tam) -> metin` | metni n kez art arda yazar |
| `ters` | `m.ters() -> metin` | harfleri ters sırada verir |
| `parça` | `m.parça(baş: tam, son: tam) -> metin` | `baş` dahil, `son` hariç harfleri verir; sınır dışında panik |
| `karşılaştır` | `m.karşılaştır(öbürü: metin) -> tam` | Türk alfabesi sırasına göre önceyse `-1`, eşitse `0`, sonraysa `1` |
| `harfKodu` | `m.harfKodu() -> tam` | ilk harfin Unicode kodu; boş metinde panik |
| `tam` | `m.tam() -> tam fırlatır SayıHatası` | metni tam sayıya çevirir (baştaki ve sondaki boşluk yok sayılır; `"1_000"` olur) |
| `tam` (tabanlı) | `m.tam(taban: tam) -> tam fırlatır SayıHatası` | 2 ile 16 arasında bir tabanda yazılmış sayıyı okur: `"ff".tam(16)` → `255` |
| `ondalık` | `m.ondalık() -> ondalık fırlatır SayıHatası` | metni en yakın ondalığa çevirir; virgül de olur: `"3,5"`; sınırı aşan sayı `Taşma` hatasıdır |
| `para` | `m.para() -> para fırlatır SayıHatası` | tutarı okur: `"12,50"`, `"12.50 TL"`; en çok iki kesir basamağı |
| `metin` | `m.metin() -> metin` | metnin kendisi |
| `m[i]` | `m[i] -> metin` | i. harf; eksi sayı sondan sayar |

```entobi
değişken m = "  Merhaba Dünya  ".kırp()
yaz(m.uzunluk(), m.büyükHarf(), m.küçükHarf(), m.boşMu())
yaz(m.içerir("Dün"), m.ileBaşlar("Mer"), m.ileBiter("ya"), m.bul("a"), m.bul("x"))
yaz("elma,armut,,kiraz".böl(","), "çay".böl(""))
yaz(m.değiştir("a", "@"), m.ters(), m.parça(0, 7), m[0], m[-1])
yaz("ab".tekrarla(3), "çiçek".harfler(), "bir\nikiz".satırlar())
yaz("cam".karşılaştır("çay"), "b".karşılaştır("a"), "a".karşılaştır("a"), "A".harfKodu())
yaz(dene " 42 ".tam(), dene "3,75".ondalık())
yaz("çay".baytlar(), "çay".uzunluk())
"12a".tam() yakala h => yaz(h.mesaj())     // deyim olarak: kol bir eylem olabilir
```

<!-- kapsam-son -->

<!-- kapsam: yerleşik-dizi -->

## dizi yöntemleri

`d` bir `dizi<T>` olsun; `T` öğelerin tipidir. Diziyi değiştiren yöntemler (ekle, sil, sırala, ters…) diziyi yerinde değiştirir ve değer döndürmez; diğerleri yeni bir değer verir.

| Yöntem | İmza | Açıklama |
|---|---|---|
| `uzunluk` | `d.uzunluk() -> tam` | öğe sayısı |
| `boşMu` | `d.boşMu() -> mantık` | dizi boş mu |
| `ekle` | `d.ekle(x: T)` | sona ekler |
| `ekleHepsi` | `d.ekleHepsi(öbürü: dizi<T>)` | öbür dizinin bütün öğelerini sona ekler |
| `araya` | `d.araya(i: tam, x: T)` | i. sıraya ekler; eksi i sondan sayar |
| `çıkar` | `d.çıkar() -> T` | son öğeyi çıkarıp verir; boş dizide panik |
| `sil` | `d.sil(i: tam) -> T` | i. öğeyi çıkarıp verir; sınır dışında panik |
| `temizle` | `d.temizle()` | bütün öğeleri siler |
| `al` | `d.al(i: tam) -> T?` | i. öğe; sınır dışında `yok` (panik etmez) |
| `ilk` | `d.ilk() -> T` | ilk öğe; boş dizide panik |
| `sonuncu` | `d.sonuncu() -> T` | son öğe; boş dizide panik |
| `içerir` | `d.içerir(x: T) -> mantık` | x dizide var mı |
| `bul` | `d.bul(x: T) -> tam?` | x'in ilk sırası; yoksa `yok` |
| `sırala` | `d.sırala()` | küçükten büyüğe sıralar; yalnız tam, ondalık ve metin dizilerinde (metinler Türk alfabesiyle, `SayıDeğil` en sonda) |
| `sırala` | `d.sırala(önceMi: fonksiyon(T, T) -> mantık)` | verilen fonksiyona göre sıralar: fonksiyon, a b'den önce gelecekse `doğru` döndürmeli |
| `ters` | `d.ters()` | sırayı tersine çevirir |
| `dilim` | `d.dilim(baş: tam, son: tam) -> dizi<T>` | `baş` dahil, `son` hariç öğelerden yeni dizi; sınır dışında panik |
| `kopya` | `d.kopya() -> dizi<T>` | dizinin ayrı bir kopyası |
| `birleştir` | `d.birleştir(ayraç: metin) -> metin` | öğeleri aralarına ayraç koyarak metinde birleştirir |
| `metneÇevir` | `d.metneÇevir() -> metin fırlatır MetinHatası` | yalnız `dizi<bayt>`ta: UTF-8 baytlarını metne çevirir; geçersiz bayt hatadır |
| `toplam` | `d.toplam() -> T` | öğelerin toplamı; yalnız sayı dizilerinde. Ondalıkta gerçek toplama en yakın sayıdır (on tane `0.1` → `1.0`) |
| `ortalama` | `d.ortalama() -> ondalık` | öğelerin ortalaması, tam sayılarda da ondalık (`[1, 2]` → `1.5`); yalnız sayı dizilerinde, boş dizide panik |
| `enBüyük` | `d.enBüyük() -> T` | en büyük öğe; yalnız sayı dizilerinde, boş dizide panik |
| `enKüçük` | `d.enKüçük() -> T` | en küçük öğe; yalnız sayı dizilerinde, boş dizide panik |
| `dönüştür` | `d.dönüştür(f: fonksiyon(T) -> U) -> dizi<U>` | her öğeye f'yi uygular, sonuçlardan yeni dizi yapar |
| `süz` | `d.süz(f: fonksiyon(T) -> mantık) -> dizi<T>` | f'nin `doğru` dediği öğelerden yeni dizi |
| `varMı` | `d.varMı(f: fonksiyon(T) -> mantık) -> mantık` | f en az bir öğeye `doğru` diyor mu; ilk uyanda durur, boş dizide `yanlış` |
| `hepsiMi` | `d.hepsiMi(f: fonksiyon(T) -> mantık) -> mantık` | f her öğeye `doğru` diyor mu; ilk uymayanda durur, boş dizide `doğru` |
| `indirge` | `d.indirge(başlangıç: U, f: fonksiyon(U, T) -> U) -> U` | öğeleri tek değere indirir: her adımda f(birikmiş, öğe) |
| `herBiri` | `d.herBiri(f: fonksiyon(T))` | her öğe için f'yi çalıştırır |
| `+` | `d1 + d2 -> dizi<T>` | iki diziyi birleştirip yeni dizi verir |
| `metin` | `d.metin() -> metin` | `[1, 2, 3]` biçiminde metin |

```entobi
değişken d = [5, 3, 8]
d.ekle(1)
d.ekleHepsi([9, 2])
d.araya(0, 7)
yaz(d, d.uzunluk(), d.ilk(), d.sonuncu(), d.al(1), d.al(99))
yaz(d.çıkar(), d.sil(0), d)
yaz(d.içerir(8), d.bul(8), d.bul(100), d.toplam(), d.boşMu())
d.sırala()
yaz(d, d.dilim(1, 3), d.birleştir(" < "))
d.ters()
yaz(d, [1, 2] + [3], [1.5, 2.25].toplam())
yaz([80, 95].ortalama(), [80, 95].enBüyük(), [80, 95].enKüçük())
değişken k = d.kopya()
k.temizle()
yaz(k, d)
```

Fonksiyon alan yöntemlere isimsiz fonksiyon verilir:

```entobi
değişken fiyatlar = [120, 45, 300, 80]
yaz(fiyatlar.dönüştür((x) => x * 1.2))
yaz(fiyatlar.süz((x) => x >= 100))
yaz(fiyatlar.varMı((x) => x > 250))
yaz(fiyatlar.hepsiMi((x) => x > 50))
yaz(fiyatlar.indirge(0, (toplam, x) => toplam + x))
fiyatlar.sırala((a, b) => a > b)     // büyükten küçüğe
yaz(fiyatlar)
fiyatlar.herBiri((x) => yazBitişik("[{x}]"))
yaz()
```

<!-- kapsam-son -->

<!-- kapsam: yerleşik-harita -->

## harita yöntemleri

`h` bir `harita<A, D>` olsun: `A` anahtarların, `D` değerlerin tipidir. `h[a]` anahtarın değerini verir (anahtar yoksa panik), `h[a] = x` ekler ya da değiştirir.

| Yöntem | İmza | Açıklama |
|---|---|---|
| `uzunluk` | `h.uzunluk() -> tam` | anahtar sayısı |
| `boşMu` | `h.boşMu() -> mantık` | harita boş mu |
| `içerir` | `h.içerir(a: A) -> mantık` | anahtar var mı |
| `al` | `h.al(a: A) -> D?` | anahtarın değeri; yoksa `yok` |
| `sil` | `h.sil(a: A) -> mantık` | anahtarı siler; silindiyse `doğru`, zaten yoksa `yanlış` |
| `anahtarlar` | `h.anahtarlar() -> dizi<A>` | anahtarlar, ekleme sırasıyla |
| `değerler` | `h.değerler() -> dizi<D>` | değerler, ekleme sırasıyla |
| `temizle` | `h.temizle()` | bütün anahtarları siler |
| `kopya` | `h.kopya() -> harita<A, D>` | haritanın ayrı bir kopyası |
| `metin` | `h.metin() -> metin` | `["a": 1]` biçiminde metin |

```entobi
değişken stok = ["elma": 10, "armut": 5, "kiraz": 0]
yaz(stok.uzunluk(), stok.içerir("elma"), stok.al("muz"), stok.al("armut"))
yaz(stok.sil("kiraz"), stok.sil("muz"), stok)
yaz(stok.anahtarlar(), stok.değerler(), stok.boşMu())
stok.temizle()
yaz(stok, stok.boşMu())
```

<!-- kapsam: modül-kume -->

## Küme yöntemleri

`k` ve `b` birer `Küme<T>` olsun.

| Yöntem | İmza | Açıklama |
|---|---|---|
| `ekle` | `k.ekle(x: T) -> mantık` | ekler; yeni girdiyse `doğru`, zaten varsa `yanlış` |
| `ekleHepsi` | `k.ekleHepsi(d: dizi<T>)` | dizinin öğelerini ekler |
| `sil` | `k.sil(x: T) -> mantık` | siler; vardıysa `doğru` |
| `içerir` | `k.içerir(x: T) -> mantık` | öğe kümede mi |
| `uzunluk` | `k.uzunluk() -> tam` | öğe sayısı |
| `boşMu` | `k.boşMu() -> mantık` | küme boş mu |
| `temizle` | `k.temizle()` | bütün öğeleri siler |
| `birleşim` | `k.birleşim(b: Küme<T>) -> Küme<T>` | ikisinden birinde olanlar |
| `kesişim` | `k.kesişim(b: Küme<T>) -> Küme<T>` | ikisinde de olanlar |
| `fark` | `k.fark(b: Küme<T>) -> Küme<T>` | `k`de olup `b`de olmayanlar |
| `altKümeMi` | `k.altKümeMi(b: Küme<T>) -> mantık` | `k`nin her öğesi `b`de de var mı |
| `öğeler` | `k.öğeler() -> dizi<T>` | öğeler, ekleme sırasıyla dizi olarak |
| `kopya` | `k.kopya() -> Küme<T>` | ayrı bir kopya |

```entobi
değişken k = küme([3, 1, 2, 3])
yaz(k, k.sil(1), k.sil(9), k.öğeler())
yaz(k == küme([2, 3]), k.altKümeMi(küme([1, 2, 3])))
her sıra, x k içinde
    yaz(sıra, x)
son
```

<!-- kapsam: yerleşik-hata -->

## Hata değerlerinin yöntemleri

Bir `yakala h => …` kolunda `h` bir hata değeridir. Her hata tipinde şunlar kullanılır:

| Yöntem | İmza | Açıklama |
|---|---|---|
| `mesaj` | `h.mesaj() -> metin` | hatanın Türkçe açıklaması (`HataTürü` arayüzünün yöntemi) |
| `iz` | `h.iz() -> metin` | hata izi: hatanın fırlatıldığı ve iletildiği satırlar; her hata tipinde vardır (tip kendi `iz` yöntemini tanımlamadıysa) |
| `neden` | `h.neden() -> Hata?` | yalnız genel `Hata`da: sarılmış alt hata, yoksa `yok` |

Örnekleri 3. bölümün "Hatalar" kısmındadır.

<!-- kapsam-son -->

# Standart modüller ve test yazma

Entobi'nin standart kütüphanesi Entobi ile yazılmış modüllerden oluşur ve `entobi` programının içine gömülüdür; ayrıca bir şey kurmak gerekmez. Bir modül `kullan standart/ad` ile alınır, adları modül adıyla yazılır: `json.çözümle`, `zaman.Tarih`, `web.htmlYanıt`. Projenizde aynı adlı bir dosya olsa da standart modülü gizlemez; o dosya `kullan "ad"` ile ayrıca alınır.

| Modül | Ne işe yarar |
|---|---|
| giriş modülü | her programa kendiliğinden yüklenir: `Sonuç`, `Hata`, `HataTürü`, dosya ve sayı hataları |
| `standart/bağlantı` | başka bir bilgisayarla doğrudan konuşma: ad çözme, bağlanma, bayt gönderip alma |
| `standart/csv` | hesap tablosu metnini (CSV) okuma ve yazma |
| `standart/desen` | metinde kalıpla arama: tarih, e-posta, fazla boşluk gibi şeyleri bulma ve değiştirme |
| `standart/dosya` | klasörler: listeleme, oluşturma, taşıma, kopyalama, silme; yol parçaları; büyük dosyayı parça parça okuma ve yazma |
| `standart/ekran` | işletim sistemsiz programda ekran: renk, imleç, silme |
| `standart/istek` | başka bilgisayardaki sayfa ve servislerden veri alma, veri gönderme (HTTP) |
| `standart/json` | JSON metnini okuma ve yazma |
| `standart/matematik` | ebob, asal sayılar, kombinasyon, ortanca, standart sapma, logaritma, ters açılar |
| `standart/matris` | denklem takımı çözme, matris çarpımı, verilere doğru ve eğri uydurma |
| `standart/özet` | verinin parmak izi (SHA-256), imza, base64 ve onaltılı yazım |
| `standart/program` | başka bir programı çalıştırma, yazdıklarını alma |
| `standart/sayısal` | denklemin kökü, eğri altındaki alan (integral), zamanla değişen sistemler (diferansiyel denklem) |
| `standart/şifre` | parola saklama, veriyi anahtarla kilitleme, güvenli rastgele |
| `standart/sıkıştırma` | `.gz` ve `.zip` dosyalarını açma, yapma |
| `standart/türkçe` | sayının yazıyla okunuşu, özel ada doğru ek |
| `standart/veritabanı` | verinin tek dosyada kalıcı saklanması: tablolar, arama, birlikte kaydetme |
| `standart/zaman` | tarih ve saat (Türkçe ay ve gün adları, Türkiye saati) |
| `standart/web` | bu bilgisayarda çalışan küçük bir web sunucusu |

<!-- kapsam: modül-giriş -->

## Giriş modülü

Giriş modülündeki adlar her dosyada modül adı yazmadan kullanılır. Kendi dosyanızda aynı adı tanımlarsanız sizinki geçerli olur.

| Ad | Ne | Açıklama |
|---|---|---|
| `HataTürü` | arayüz | hata tipi olabilmenin koşulu: `fonksiyon mesaj(öz) -> metin` yöntemi |
| `Sonuç<T, H>` | çeşit | hata döndürebilen bir çağrının sonucu: `Tamam(değer: T)` ya da `Hatalı(hata: H)` |
| `Hata` | yapı | genel hata: `mesaj()`, `neden() -> Hata?`, `iz() -> metin`; `fırlat "açıklama"` bunu oluşturur |
| `DosyaHatası` | çeşit | dosya işlemlerinin hatası: `Bulunamadı(yol)`, `İzinYok(yol)`, `ZatenVar(yol)`, `Diğer(yol, açıklama)` |
| `MetinHatası` | çeşit | baytları metne çevirme hatası: `GeçersizBayt(sıra)` |
| `SayıHatası` | çeşit | metni sayıya çevirme hatası: `Boş`, `Geçersiz(girdi, tip)`, `Taşma(girdi)` |
| `KayıtHatası` | yapı | verinin tipe uymaması (`json.oku<T>`): `yol` (uymayan yer, `[3].not`), `açıklama`; `yolda(adım)` yolun başına adım ekler |

Hata çeşitlerinin durumları `eşle` ve çok kollu `yakala` ile ayırt edilir; her birinin `mesaj()` yöntemi Türkçe açıklama verir:

```entobi
her girdi ["", "12x", "99999999999999999999", "250"] içinde
    değişken açıklama = "tamam"
    eşle girdi.tam()
        Tamam(n) => açıklama = "sayı: {n}"
        Hatalı(h) => eşle h
            Boş => açıklama = "boş bırakılmış"
            Geçersiz(g, t) => açıklama = "\"{g}\" {t} değil"
            Taşma(g) => açıklama = "çok büyük: {g}"
        son
    son
    yaz("\"{girdi}\" → {açıklama}")
son

değişken s = dosyaOku("yok/burada.txt") yakala h
    Bulunamadı(yol) => "bulunamadı: {yol}"
    İzinYok(yol) => "izin yok: {yol}"
    yoksa => h.mesaj()
son
yaz(s)
değişken baytlar: dizi<bayt> = [72, 105, 0xff]
yaz(baytlar.dilim(0, 2).metneÇevir() yakala h => h.mesaj())
yaz(baytlar.metneÇevir() yakala h => h.mesaj())
yaz(SayıHatası.Boş.mesaj(), DosyaHatası.İzinYok("/etc/shadow").mesaj())
```

<!-- kapsam-son -->

<!-- kapsam: modül-json -->

## json

**JSON**, programlar arasında veri taşımak için kullanılan yaygın bir metin biçimidir: `{"ad": "Ayşe", "puanlar": [90, 85]}`. `standart/json` modülü JSON metnini Entobi değerine çevirir (çözümler) ve tersini yapar.

| Ad | İmza | Açıklama |
|---|---|---|
| `json.Değer` | çeşit | bir JSON değeri: `Yok`, `Mantık(değer)`, `Sayı(değer)`, `Metin(değer)`, `Dizi(öğeler)`, `Nesne(alanlar)` |
| `json.yaz` | `json.yaz(x: T, girinti: tam = 0) -> metin` | kendi tipinizdeki değeri JSON yapar (`T: Kaydedilebilir`) |
| `json.oku` | `json.oku<T>(m: metin) -> T fırlatır KayıtHatası` | JSON metninden kendi tipinizde değer kurar |
| `json.çözümle` | `json.çözümle(m: metin) -> json.Değer fırlatır json.ÇözümlemeHatası` | JSON metnini okur |
| `json.metni` | `json.metni(j: json.Değer) -> metin` | sıkışık JSON metni yazar |
| `json.güzel` | `json.güzel(j: json.Değer) -> metin` | iki boşluk girintili, okunur JSON metni yazar |
| `json.ÇözümlemeHatası` | yapı | geçersiz JSON: `konum` (kaçıncı harf, 1'den başlar), `açıklama`; `mesaj()` "JSON hatası (7. harf): …" verir |

### Kendi tipinizi kaydetmek

Tipin başlığına `uygula Kaydedilebilir` yazmak yeter; alanları tek tek yazan ve okuyan kodu derleyici kurar:

```entobi
kullan standart/json

yapı Öğrenci uygula Kaydedilebilir
    ad: metin
    not: tam
    veli: metin? = yok
son

sabit sınıf = [Öğrenci("Ayşe", 90), Öğrenci("Can", 75, "Deniz")]
sabit m = json.yaz(sınıf)
yaz(m)

sabit okunan = dene json.oku<dizi<Öğrenci>>(m)
yaz(okunan[1].ad, okunan[1].veli ?? "-")
yaz(okunan == sınıf)
yaz(json.yaz(sınıf[0], girinti: 2))
```

Dışarıdan gelen metin tipe uymuyorsa `KayıtHatası` nerede ve neden uymadığını söyler (`yol`, `açıklama`, `mesaj()`):

```entobi
kullan standart/json

yapı Öğrenci uygula Kaydedilebilir
    ad: metin
    not: tam
    veli: metin? = yok
son

fonksiyon okuVeYaz(m: metin)
    eşle json.oku<dizi<Öğrenci>>(m)
        Tamam(d) => yaz(d)
        Hatalı(h) => yaz(h.mesaj())
    son
son

okuVeYaz("[\{\"ad\": \"Ayşe\", \"not\": 90, \"okul\": \"Atatürk\"\}]")
okuVeYaz("[\{\"ad\": \"Ayşe\", \"not\": \"iyi\"\}]")
okuVeYaz("[\{\"ad\": \"Ayşe\"\}]")
okuVeYaz("[\{\"ad\": ]")
```

- Verilmeyen alan varsayılan değerini alır; varsayılanı yoksa ve tipi `T?` ise `yok` olur, o da değilse hatadır. Tipte olmayan alan atlanır. Alanların sırası önemsizdir, adları birebir aynı olmalıdır.
- Tip kendiliğinden çevrilmez: `"90"` sayı, `90.0` tam sayı yerine geçmez.
- Kaydedilebilenler: sayılar, `mantık`, `metin`, `zaman.Tarih` (tek metin: `"2026-02-01T14:05:00"`), `uygula Kaydedilebilir` yazan yapı ve çeşitler, bunların `T?`, dizi ve haritaları. Alansız durum adıyla (`"Kırmızı"`), alanlı durum `{"Daire": {"yarıçap": 2.0}}` biçiminde yazılır.
- Alan adı kaydın parçasıdır: adını değiştirirseniz eski kayıtlarda o alan bulunamaz. Eski adı `olarak` ile yazarsanız okunmayı sürdürür (aşağıda).

Verideki ad sizinkinden farklıysa (yabancı bir servis `first_name` diyorsa) alanın tipinden sonra `olarak "…"` yazın. Programda kendi adınızı kullanırsınız; yazarken ve okurken verideki ad geçerlidir:

```entobi
kullan standart/json

çeşit Durum uygula Kaydedilebilir
    Etkin olarak "active"
    Kapalı(neden: metin olarak "reason") olarak "closed"
son

yapı Üye uygula Kaydedilebilir
    ad: metin olarak "first_name"
    yaş: tam? olarak "age" = yok             // varsayılan değer en sona yazılır
    durum: Durum olarak "status"
son

sabit ü = dene json.oku<Üye>("\{\"first_name\": \"Ayşe\", \"age\": 20, \"status\": \"active\"\}")
yaz(ü.ad, ü.yaş ?? 0, ü.durum)
yaz(json.yaz(Üye("Can", durum: Durum.Kapalı("taşındı"))))
```

### Biçimi önceden belli olmayan JSON

`json.Değer` yöntemleri; aranan şey yoksa ya da tip uymazsa `json.Değer.Yok` ya da `yok` verirler, panik etmezler:

| Yöntem | İmza | Açıklama |
|---|---|---|
| `al` | `j.al(anahtar: metin) -> json.Değer` | nesnenin alanı; yoksa `json.Değer.Yok` |
| `öğe` | `j.öğe(i: tam) -> json.Değer` | dizinin i. öğesi; yoksa `json.Değer.Yok` |
| `metinDeğeri` | `j.metinDeğeri() -> metin?` | değer metinse metni |
| `sayıDeğeri` | `j.sayıDeğeri() -> ondalık?` | değer sayıysa sayıyı |
| `tamDeğeri` | `j.tamDeğeri() -> tam?` | değer kesirsiz bir sayıysa tam sayı olarak |
| `mantıkDeğeri` | `j.mantıkDeğeri() -> mantık?` | `true` / `false` ise |
| `diziDeğeri` | `j.diziDeğeri() -> dizi<json.Değer>?` | değer diziyse öğeleri |
| `nesneDeğeri` | `j.nesneDeğeri() -> harita<metin, json.Değer>?` | değer nesneyse alanları |
| `yokMu` | `j.yokMu() -> mantık` | değer `null` ya da bulunamamışsa `doğru` |
| `uzunluk` | `j.uzunluk() -> tam` | dizi ve nesnede öğe sayısı, metinde harf sayısı, diğerlerinde 0 |

JSON metni yazarken süslü parantezlerin `\{` ve `\}` diye yazıldığına dikkat edin; düz `{` metin içi ifade başlatır.

```entobi
kullan standart/json

değişken metin_ = "\{\"ad\": \"Ayşe\", \"yaş\": 30, \"üye\": true, " +
    "\"puanlar\": [90, 85.5], \"adres\": null\}"
değişken j = dene json.çözümle(metin_)
yaz(j.al("ad").metinDeğeri() ?? "?")
yaz(j.al("yaş").tamDeğeri() ?? 0, j.al("yaş").sayıDeğeri() ?? 0.0)
yaz(j.al("üye").mantıkDeğeri() ?? yanlış, j.al("puanlar").uzunluk())
yaz(j.al("puanlar").öğe(1).sayıDeğeri() ?? 0.0, j.al("puanlar").öğe(9).yokMu())
yaz(j.al("adres").yokMu(), j.al("olmayan").yokMu(), j.nesneDeğeri()?.uzunluk() ?? 0)
her p j.al("puanlar").diziDeğeri() ?? [] içinde
    yaz("puan:", p.sayıDeğeri() ?? 0.0)
son
```

Değer kurup JSON metni yazmak ve `eşle` ile türüne göre ayırmak:

```entobi
kullan standart/json

değişken ürün: json.Değer = Nesne([
    "kod": Metin("K-01"),
    "fiyat": Sayı(12.5),
    "stokta": Mantık(doğru),
    "etiketler": Dizi([Metin("kırtasiye"), Metin("kalem")]),
    "not": Yok
])
yaz(json.metni(ürün))
yaz(json.güzel(ürün))

fonksiyon tür(d: json.Değer) -> metin
    eşle d
        Yok => döndür "boş"
        Mantık(_) => döndür "mantık"
        Sayı(x) => döndür "sayı {x}"
        Metin(m) => döndür "metin '{m}'"
        Dizi(öğeler) => döndür "{öğeler.uzunluk()} öğeli dizi"
        Nesne(alanlar) => döndür "{alanlar.uzunluk()} alanlı nesne"
    son
son
her alan, değer ürün.nesneDeğeri() ?? [:] içinde
    yaz(alan, "→", tür(değer))
son
```

Geçersiz JSON konumlu bir hata verir:

```entobi
kullan standart/json

json.çözümle("\{\"ad\": \"Ayşe\",\}") yakala h => yaz(h.mesaj())
json.çözümle("[1, 2") yakala h => yaz("konum {h.konum}: {h.açıklama}")
```

Ayrıntılar: çözümleme JSON standardına (RFC 8259) uyar; `01`, `+1`, metin içinde kaçışsız satır sonu geçersizdir. İç içe dizi ve nesne en çok 1000 düzey olabilir. Sayılar ondalık tutulur; 10¹⁶'dan küçük kesirsiz değerler `12` gibi, diğerleri `1e+20` gibi yazılır.

<!-- kapsam-son -->

<!-- kapsam: modül-csv -->

## csv

Hesap tablosu programları tabloyu **CSV** adlı düz metin olarak verebilir: her satır bir kayıttır, alanlar virgülle (Türkçe programlarda çoğu kez noktalı virgülle) ayrılır. Alanın içinde virgül varsa alan tırnağa alınır; bu yüzden satırı `böl(",")` ile ayırmak yanlış sonuç verir, `standart/csv` doğru okur.

| Ad | İmza | Açıklama |
|---|---|---|
| `csv.çözümle` | `csv.çözümle(m: metin, ayraç: metin = ",") -> dizi<dizi<metin>>` | bütün satırlar; boş satırlar atlanır |
| `csv.kayıtlar` | `csv.kayıtlar(m: metin, ayraç: metin = ",") -> dizi<harita<metin, metin>>` | ilk satır başlıktır; öbür satırlar başlık adıyla okunur |
| `csv.metni` | `csv.metni(tablo: dizi<dizi<metin>>, ayraç: metin = ",") -> metin` | tablonun CSV yazımı; gereken alanlar tırnaklanır |
| `csv.oku` | `csv.oku<T>(m: metin, ayraç: metin = ",") -> dizi<T>` | her satır kendi tipinizde bir değer (`T: Kaydedilebilir`); ilk satır alan adlarıdır |
| `csv.yaz` | `csv.yaz(satırlar: dizi<T>, ayraç: metin = ",", kesirAyracı: metin = ".") -> metin` | tersi: başlık satırı ve değerler |
| `csv.ayıkla` | `csv.ayıkla<T>(m: metin, ayraç: metin = ",") -> csv.Ayıklanan<T>` | `oku` gibi, ama bozuk satırda durmaz; onları ayırır |
| `csv.Ayıklanan` | yapı | `başlık`, `satırlar: dizi<T>`, `bozuklar: dizi<csv.BozukSatır>` |
| `csv.BozukSatır` | yapı | `satır` (metindeki satır numarası), `açıklama`, `hücreler` (okunduğu gibi) |
| `csv.CsvHatası` | yapı | `satır` (metindeki satır numarası), `açıklama` |

`çözümle` ve `kayıtlar` `fırlatır CsvHatası`. Bütün alanlar metindir; hesap yapmak için `tam()` ya da `ondalık()` ile çevirin.

```entobi
kullan standart/csv

dene dosyaYaz("satış.csv", "ürün;adet;fiyat\n\"Defter; kareli\";3;12,50\nKalem;10;4,00\n")

değişken toplam = 0.0
her k dene csv.kayıtlar(dene dosyaOku("satış.csv"), ayraç: ";") içinde
    değişken adet = dene k["adet"].tam()
    değişken fiyat = dene k["fiyat"].değiştir(",", ".").ondalık()
    toplam += adet * fiyat
    yaz(k["ürün"], adet, fiyat.yerelBiçim(2))
son
yaz("toplam:", toplam.yerelBiçim(2))

yaz(csv.metni([["ad", "açıklama"], ["Ada", "\"hızlı\", dikkatli"]]))

// Eksik alan sessizce kaymaz, satırı söylenir
eşle csv.kayıtlar("ad,yaş\nAda,30\nCan\n")
    Tamam(k) => yaz(k.uzunluk())
    Hatalı(h) => yaz(h.mesaj())
son
```

Satırları kendi tipinizde almak daha kısadır: sayılar çevrilmiş, yanlış hücreler yakalanmış gelir. Tip, `json` bölümündeki gibi `uygula Kaydedilebilir` yazar:

```entobi
kullan standart/csv

yapı Ürün uygula Kaydedilebilir
    ad: metin olarak "ürün"                  // sütunun adı başkaysa
    adet: tam
    fiyat: ondalık
    raf: metin? = yok                        // sütun ya da hücre boş olabilir
son

sabit ürünler = dene csv.oku<Ürün>("ürün;adet;fiyat\n\"Defter; kareli\";3;12,50\nKalem;10;4,00\n", ayraç: ";")
değişken toplam = 0.0
her ü ürünler içinde
    toplam += ü.adet * ü.fiyat
son
yaz("toplam:", toplam.yerelBiçim(2))
yaz(csv.yaz(ürünler, ayraç: ";", kesirAyracı: ","))

csv.oku<Ürün>("ürün,adet,fiyat\nSilgi,iki,3\n") yakala h => yaz(h.mesaj())
```

- Sütunların sırası önemsizdir, tipte olmayan sütun atlanır. Olmayan sütunun alanı varsayılanını alır (`T?` ise `yok`), o da yoksa hatadır.
- Boş hücre `T?` alanda `yok`, `metin` alanda boş metindir; sayıda hatadır.
- Sayı `12,50` de `12.50` de olabilir. Mantık `doğru` ya da `yanlış` yazılır; dosyada başka sözcük varsa alansız durumlu bir çeşit kullanın: `Evet olarak "E"`.
- Tarih sütununun tipi `zaman.Tarih` olabilir: `1.2.2026` da `2026-02-01` de okunur. Yazarken `2026-02-01` biçimi kullanılır; sütunda bir tek saat bile varsa hepsi saatli yazılır.
- Her alan tek hücreye sığmalıdır: dizi, harita, iç yapı ya da alanlı durum olan tip paniktir.

Elden gelen tablolarda birkaç bozuk satır hep olur. `oku` ilkinde durur; `ayıkla` sağlamları verir, bozukları nedeniyle birlikte ayırır. Aşağıdaki program tabloyu temizler, düzeltilecek satırları da ayrı bir tabloya yazar:

```entobi
kullan standart/csv
kullan standart/zaman

yapı Satış uygula Kaydedilebilir
    şehir: metin
    tutar: ondalık
    tarih: zaman.Tarih
son

sabit m = "şehir;tutar;tarih\nVan;12,50;1.2.2026\nMuş;üç;2026-02-01\nVan;12.5;2026-02-01\nAğrı;8;31.02.2026\n"
sabit a = dene csv.ayıkla<Satış>(m, ayraç: ";")

değişken temiz: dizi<Satış> = []
her s a.satırlar içinde
    eğer değil temiz.içerir(s) ise           // yinelenen satır bir kez
        temiz.ekle(s)
    son
son
yazBitişik(csv.yaz(temiz, ayraç: ";", kesirAyracı: ","))

değişken düzeltilecek = [a.başlık]
her b a.bozuklar içinde
    yaz(b.satır, "·", b.açıklama)
    düzeltilecek.ekle(b.hücreler)
son
yazBitişik(csv.metni(düzeltilecek, ayraç: ";"))
```

Kapanmayan tırnak, iki kez geçen başlık ya da gereken bir sütunun hiç olmaması tek satırın kusuru değildir; `ayıkla` da bunlarda `CsvHatası` verir.

<!-- kapsam: modül-ozet -->

## özet

Bir verinin **özeti**, onun parmak izidir: veri ne kadar büyük olursa olsun 32 baytlık bir değer çıkar, tek harf değişse bambaşka olur. İndirilen dosyanın bozulmadığını, iki dosyanın aynı olduğunu böyle anlarsınız. Özetten veriye geri dönülemez.

| Ad | İmza | Açıklama |
|---|---|---|
| `özet.sha256` | `özet.sha256(veri: dilim<bayt>) -> dizi<bayt>` | 32 baytlık özet (SHA-256) |
| `özet.sha384` | `özet.sha384(veri: dilim<bayt>) -> dizi<bayt>` | 48 baytlık özet (SHA-384) |
| `özet.sha512` | `özet.sha512(veri: dilim<bayt>) -> dizi<bayt>` | 64 baytlık özet (SHA-512) |
| `özet.yeniSha256` | `özet.yeniSha256() -> özet.Sha256` | parça parça özet: `ekle(veri)`, `sonuç()` |
| `özet.yeniSha512` | `özet.yeniSha512() -> özet.Sha512` | aynısı, 64 baytlık |
| `özet.Sha256` · `özet.Sha512` | yapı | parça parça özetin durumu; `kopya()` ortak başlangıçtan ayrı sürer |
| `özet.imza256` | `özet.imza256(anahtar: dilim<bayt>, veri: dilim<bayt>) -> dizi<bayt>` | anahtarı bilmeyenin üretemeyeceği imza (HMAC) |
| `özet.imza512` | `özet.imza512(anahtar: dilim<bayt>, veri: dilim<bayt>) -> dizi<bayt>` | aynısı, 64 baytlık |
| `özet.aynıMı` | `özet.aynıMı(a: dilim<bayt>, b: dilim<bayt>) -> mantık` | imzayı karşılaştırmak için; süresi içeriği ele vermez |
| `özet.crc32` | `özet.crc32(veri: dilim<bayt>, önceki: doğal32 = 0) -> doğal32` | kazayla bozulmayı yakalayan kısa sayı (zip, png) |
| `özet.onaltılı` | `özet.onaltılı(veri: dilim<bayt>) -> metin` | baytların onaltılı yazımı: `"00ff"` |
| `özet.onaltılıOku` | `özet.onaltılıOku(m: metin) -> dizi<bayt>` | tersi; `fırlatır YazımHatası` |
| `özet.taban64` | `özet.taban64(veri: dilim<bayt>, adres: mantık = yanlış) -> metin` | baytların base64 yazımı; `adres: doğru` web adresinde geçebilen yazım |
| `özet.taban64Oku` | `özet.taban64Oku(m: metin, adres: mantık = yanlış) -> dizi<bayt>` | tersi; `fırlatır YazımHatası` |
| `özet.YazımHatası` | yapı | `sıra` (kaçıncı harf, 0'dan başlar), `açıklama` |

```entobi
kullan standart/özet

yaz(özet.onaltılı(özet.sha256("merhaba".baytlar())))
yaz(özet.onaltılı(özet.sha256("Merhaba".baytlar())))

// Büyük dosya belleğe bütün alınmaz: parça parça eklenir
değişken s = özet.yeniSha256()
her parça ["mer", "ha", "ba"] içinde
    s.ekle(parça.baytlar())
son
yaz(s.sonuç() == özet.sha256("merhaba".baytlar()))

// İmza: iletinin yolda değişmediğini anahtarı bilen denetler
değişken anahtar = "yalnız ikimizin bildiği söz".baytlar()
değişken ileti = "Ada'ya 50 lira".baytlar()
değişken imza = özet.imza256(anahtar, ileti)
yaz(özet.aynıMı(imza, özet.imza256(anahtar, ileti)))
yaz(özet.aynıMı(imza, özet.imza256(anahtar, "Ada'ya 500 lira".baytlar())))

yaz(özet.taban64("Günaydın".baytlar()))
eşle özet.taban64Oku("R8O8 bmF5")
    Tamam(b) => yaz(b.uzunluk())
    Hatalı(h) => yaz(h.mesaj())
son
```

**Parolayı özetle saklamayın.** Özet hızlıdır; çalınan listedeki parolalar saniyede milyarlarca denemeyle bulunur. MD5 ve SHA-1 güvenli olmadıkları için bu modülde yoktur.

<!-- kapsam: modül-sifre -->

## şifre

Üç işi yapar: parolayı güvenle saklar, veriyi yalnız anahtarı bilenin açabileceği bir kutuya koyar, tahmin edilemeyen baytlar üretir.

| Ad | İmza | Açıklama |
|---|---|---|
| `şifre.parolaKaydı` | `şifre.parolaKaydı(parola: metin) -> metin` | veritabanına yazılacak metin; paroladan geri dönülemez |
| `şifre.parolaDoğruMu` | `şifre.parolaDoğruMu(parola: metin, kayıt: metin) -> mantık` | girişte denetler; kayıt okunamıyorsa `ŞifreHatası` |
| `şifre.yeniAnahtar` | `şifre.yeniAnahtar() -> dizi<bayt>` | 32 baytlık rastgele anahtar |
| `şifre.paroladanAnahtar` | `şifre.paroladanAnahtar(parola: metin, tuz: dilim<bayt>) -> dizi<bayt>` | paroladan anahtar; tuz en az 16 rastgele bayttır, kutuyla birlikte saklanır |
| `şifre.kilitle` | `şifre.kilitle(anahtar: dilim<bayt>, veri: dilim<bayt>, ek: dizi<bayt> = []) -> dizi<bayt>` | veriyi gizler ve değiştirilmesini önler; sonuç 40 bayt uzundur |
| `şifre.aç` | `şifre.aç(anahtar: dilim<bayt>, kutu: dilim<bayt>, ek: dizi<bayt> = []) -> dizi<bayt>` | kutuyu açar; anahtar yanlışsa ya da kutu değişmişse `ŞifreHatası` |
| `şifre.rastgeleBaytlar` | `şifre.rastgeleBaytlar(n: tam) -> dizi<bayt>` | işletim sisteminden rastgele baytlar |
| `şifre.ŞifreHatası` | çeşit | `Açılamadı`, `BozukKayıt(açıklama)` |

```entobi
kullan standart/şifre

// Kayıt olurken: parolanın kendisi hiçbir yere yazılmaz
değişken kayıt = şifre.parolaKaydı("gizli söz")
yaz(kayıt.böl("$")[1], kayıt.uzunluk())

// Giriş yaparken
yaz(dene şifre.parolaDoğruMu("gizli söz", kayıt))
yaz(dene şifre.parolaDoğruMu("gizli sös", kayıt))

// Parolayla kilitli not: dosyaya tuz ve kutu birlikte yazılır
değişken tuz = şifre.rastgeleBaytlar(16)
değişken kutu = şifre.kilitle(şifre.paroladanAnahtar("anahtar söz", tuz), "Sürpriz cuma günü".baytlar())
dene dosyaBaytYaz("not.kilitli", tuz + kutu)

değişken dosya = dene dosyaBaytOku("not.kilitli")
her deneme ["yanlış söz", "anahtar söz"] içinde
    eşle şifre.aç(şifre.paroladanAnahtar(deneme, dosya.dilim(0, 16)), dosya.dilim(16, dosya.uzunluk()))
        Tamam(veri) => yaz(dene veri.metneÇevir())
        Hatalı(h) => yaz(h.mesaj())
    son
son
```

- Parola işlemleri **bilerek yavaştır** (yerel derlenen programda yaklaşık 0,2 saniye, `entobi dosya.ent` ile birkaç saniye): çalınan bir listede parola denemek de o kadar yavaşlar.
- `ek`, gizlenmeyen ama kutuya bağlanan bilgidir. Örneğin kutuyu "Ada'nın kaydı" ekiyle kilitlerseniz, biri onu Can'ın kaydına kopyaladığında kutu açılmaz.
- Anahtarı ya da parolayı unutursanız veri geri gelmez; bunun arka kapısı yoktur.
- `rastgele(1, 6)` oyun içindir, sırası tahmin edilebilir. Anahtar, oturum kimliği ve tek kullanımlık kod için `rastgeleBaytlar` kullanın.
- Kullanılan yöntemler (Argon2id, XChaCha20-Poly1305) yaygın ve sınanmıştır, sonuçları başka programlarla karşılaştırılarak doğrulanır. Ancak bu modülün kendisi henüz bağımsız bir güvenlik incelemesinden geçmedi.

<!-- kapsam: modül-sikistirma -->

## sıkıştırma

Veriyi küçültür ve geri açar; `.gz` ve `.zip` dosyalarını okur, yapar. Metin çoğu kez üçte birine iner; fotoğraf ve video zaten sıkışıktır, küçülmez.

| Ad | İmza | Açıklama |
|---|---|---|
| `sıkıştırma.gzip` | `sıkıştırma.gzip(veri: dilim<bayt>) -> dizi<bayt>` | tek dosyayı küçültür (`.gz`) |
| `sıkıştırma.gzipAç` | `sıkıştırma.gzipAç(veri: dilim<bayt>, enÇok: tam = BİR_GB) -> dizi<bayt>` | `.gz` verisini açar |
| `sıkıştırma.zip` | `sıkıştırma.zip(dosyalar: harita<metin, dizi<bayt>>) -> dizi<bayt>` | ad → içerik haritasından `.zip` yapar |
| `sıkıştırma.zipAç` | `sıkıştırma.zipAç(veri: dilim<bayt>, enÇok: tam = BİR_GB) -> harita<metin, dizi<bayt>>` | `.zip`in içindekileri verir; `enÇok` hepsinin toplam boyudur |
| `sıkıştırma.zlib` · `sıkıştırma.zlibAç` | `gzip` ve `gzipAç` gibi | png'nin ve bazı ağ protokollerinin sarması |
| `sıkıştırma.ham` · `sıkıştırma.hamAç` | `gzip` ve `gzipAç` gibi | başlıksız, denetim toplamsız |
| `sıkıştırma.BİR_GB` | sabit | açılan verinin varsayılan sınırı |
| `sıkıştırma.SıkıştırmaHatası` | çeşit | `BozukVeri(açıklama)`, `ÇokBüyük(enÇok)`, `Desteklenmiyor(açıklama)` |

```entobi
kullan standart/sıkıştırma

// İki dosyayı tek pakette toplayalım
değişken not_ = "Bir varmış bir yokmuş, evvel zaman içinde. ".tekrarla(50)
değişken paket = sıkıştırma.zip(["notlar/masal.txt": not_.baytlar(), "liste.csv": "ad,sayı\nelma,3".baytlar()])
dene dosyaBaytYaz("yedek.zip", paket)
yaz("içerik:", not_.baytlar().uzunluk(), "bayt")

// Açalım
değişken dosyalar = dene sıkıştırma.zipAç(dene dosyaBaytOku("yedek.zip"))
her ad, veri dosyalar içinde
    yaz(ad, veri.uzunluk(), "bayt")
son

// Bozulmuş dosya sessizce yanlış açılmaz
paket[60] = paket[60] ^ 1
eşle sıkıştırma.zipAç(paket)
    Tamam(_) => yaz("açıldı")
    Hatalı(h) => yaz(h.mesaj())
son
```

- **Dışarıdan gelen dosyada `enÇok` verin.** Birkaç kilobaytlık bir dosya, açılınca belleği dolduracak kadar büyük olabilir. `sıkıştırma.zipAç(veri, 20_000_000)`, 20 MB'ı aşan dosyayı hatayla durdurur.
- Zip'teki adlar güvenlidir: `../` ile başlayan ya da `/` ile kökten yazılan ad hatadır. Böyle bir adla dosya, seçtiğiniz klasörün dışına yazılabilirdi.
- Klasör ayrıca eklenmez, dosya adının içindedir: `"notlar/masal.txt"`.
- Parolalı zip açılmaz, yapılmaz: eski zip parolası kolay kırılır. Gizlemek için sıkıştırdığınız veriyi `şifre.kilitle` ile kilitleyin (önce sıkıştırın; kilitli veri küçülmez).

<!-- kapsam: modül-istek -->

## istek

Başka bilgisayardaki sayfa ve servislerden veri alır, onlara veri gönderir. Tarayıcının adres çubuğuna yazılan adresle çalışır.

| Ad | İmza | Açıklama |
|---|---|---|
| `istek.al` | `istek.al(adres: metin, başlıklar: harita<metin, metin> = [:]) -> istek.Yanıt` | adresin içeriğini ister (GET) |
| `istek.gönder` | `istek.gönder(adres: metin, gövde: dizi<bayt>, türü: metin, başlıklar: harita<metin, metin> = [:]) -> istek.Yanıt` | veri gönderir (POST) |
| `istek.yap` | `istek.yap(i: istek.İstek) -> istek.Yanıt` | her ayarı elle verilen istek |
| `istek.İstek` | yapı | `adres`, `yöntem` (`"GET"`), `başlıklar`, `gövde`, `süre` (60.000 ms), `enÇok` (100 MB), `yönlendirme` (5) |
| `istek.Yanıt` | yapı | `durum`, `başlıklar` (adlar küçük harfli), `gövde` (`dizi<bayt>`), `adres` (yanıtın geldiği son adres) |
| `metni` | `y.metni() -> metin fırlatır MetinHatası` | gövde metin olarak; eski Türkçe kodlamalar (windows-1254) da tanınır |
| `başarılıMı` | `y.başarılıMı() -> mantık` | durum 200–299 arasında mı |
| `başlık` | `y.başlık(ad: metin) -> metin?` | yanıtın başlığı, büyük/küçük harf ayırmadan |
| `istek.YÜZ_MB` | sabit | gövdenin varsayılan boy sınırı |
| `istek.İstekHatası` | çeşit | `AdresYanlış`, `Ulaşılamadı`, `SüreDoldu`, `YanıtBozuk`, `ÇokBüyük`, `ÇokYönlendirme` |

```kalıp
kullan standart/istek
kullan standart/json

sabit y = dene istek.al("https://ornek.com/hava.json")
eğer y.başarılıMı() ise
    yaz(dene json.çözümle(dene y.metni()))
yoksa
    yaz("servis {y.durum} dedi")
son
```

Yanıt alınamazsa hata gelir; programın ne yapacağına siz karar verirsiniz:

```entobi
kullan standart/istek

fonksiyon oku_(adres: metin) -> metin
    sabit y = istek.al(adres) yakala h => döndür "alınamadı: {h.mesaj()}"
    döndür y.metni() yakala _ => "metin değil"
son

yaz(oku_("http://localhost:1/"))
yaz(oku_("ornek.com"))
```

- **404 bir hata değildir:** sunucu yanıt vermiştir, "böyle bir sayfa yok" demiştir. `y.durum`a ya da `y.başarılıMı()`ya bakın.
- `süre` isteğin tamamınındır, yönlendirmeler içinde. Yanıt vermeyen ya da damla damla veren sunucu programı bekletemez.
- Yönlendirme kendiliğinden izlenir. Verdiğiniz `Authorization` ve `Cookie` başlıkları başka siteye gönderilmez.
- Sıkıştırılmış yanıt (gzip) kendiliğinden açılır.
- `https://` adresinde bağlantı şifrelidir ve karşıdakinin gerçekten o site olduğu denetlenir: sertifikası o ad için verilmiş, süresi geçmemiş ve bilgisayarınızın tanıdığı bir kurumdan olmalıdır. Değilse yanıt yerine nedeni yazan bir hata gelir. Bu denetim kapatılamaz.
- Şifreleme kütüphanesi de Entobi ile yazılmıştır ve OpenSSL ile karşılaştırılarak sınanır; ancak henüz bağımsız bir güvenlik incelemesinden geçmedi. Süresi dolmadan iptal edilmiş sertifikalar anlaşılmaz.
- Yalnız TLS 1.3 konuşulur; daha eski sürümde kalmış az sayıdaki siteye bağlanılamaz, hata bunu söyler.
- Dosyanın tamamı belleğe alınır; `enÇok`u beklediğiniz boya göre verin.

<!-- kapsam: modül-baglanti -->

## bağlantı

İki bilgisayar arasında bayt gönderip alır; `istek` bunun üstünde çalışır. Web dışı bir protokolle konuşacaksanız bunu kullanın.

| Ad | İmza | Açıklama |
|---|---|---|
| `bağlantı.bağlan` | `bağlantı.bağlan(ad: metin, kapı: tam, süre: tam = 10_000) -> bağlantı.Bağlantı` | site adına ya da sayısal adrese bağlanır; adın bütün adresleri sırayla denenir |
| `bağlantı.güvenliBağlan` | `bağlantı.güvenliBağlan(ad: metin, kapı: tam, süre: tam = 10_000) -> bağlantı.Bağlantı` | aynısı, şifreli (TLS 1.3); karşıdakinin `ad` olduğu denetlenir |
| `bağlantı.adresler` | `bağlantı.adresler(ad: metin, süre: tam = 10_000) -> dizi<metin>` | adın sayısal adresleri |
| `bağlantı.Bağlantı` | kopyasız yapı | açık bağlantı; değişkenin ömrü bitince kendiliğinden kapanır |
| `oku` | `b.oku(değiştir tampon: dilim<bayt>) -> tam` | gelmiş olanı tampona koyar, sayısını verir; 0: karşı taraf bitirdi |
| `yaz` | `b.yaz(veri: dilim<bayt>)` | hepsini gönderir |
| `yazmayıBitir` | `b.yazmayıBitir()` | "gönderecek verim kalmadı" der; okuma sürer |
| `süreVer` | `b.süreVer(ms: tam)` | bir okumanın veri gelene dek, bir yazmanın (her 64 KB'ı için) gidene dek en çok süresi |
| `adres` | `b.adres() -> metin` | bağlanılan sayısal adres |
| `bağlantı.ağAdı` | `bağlantı.ağAdı(ad: metin) -> metin?` | adın ağdaki yazımı: `çay.com` → `xn--ay-3ia.com`; yazımı yanlışsa `yok` |
| `bağlantı.adresOku` | `bağlantı.adresOku(m: metin) -> dizi<bayt>?` | sayısal adresin 4 ya da 16 baytı; değilse `yok` |
| `bağlantı.BağlantıHatası` | çeşit | `AdBulunamadı(ad)`, `Bağlanılamadı(adres, açıklama)`, `SüreDoldu(adres)`, `Koptu(adres, açıklama)`, `GüvenliDeğil(adres, açıklama)` |

```entobi
kullan standart/bağlantı

yaz(dene bağlantı.adresler("::1"), bağlantı.adresOku("192.0.2.7"), bağlantı.ağAdı("çay.com"))

fonksiyon selam(ad: metin, kapı: tam) -> metin fırlatır Hata
    değişken b = dene bağlantı.bağlan(ad, kapı, 500)
    dene b.yaz("merhaba\n".baytlar())
    değişken tampon: dizi<bayt> = [0; 100]
    sabit n = dene b.oku(değiştir tampon)
    döndür dene tampon.dilim(0, n).metneÇevir()
son                                            // b burada kapanır
yaz(selam("127.0.0.1", 1) yakala h => h.mesaj())
```

- `b.oku` bir iletinin tamamını beklemez: karşı taraf 100 bayt yazsa da önce 30, sonra 70 gelebilir. İletinin nerede bittiğini protokol söyler (satır sonu, önceden yazılan boy gibi).
- Süresi dolan yazma yarıda kalmış olabilir: o bağlantıya bir daha yazılamaz, gelmiş veri okunabilir.
- `bağlan` veriyi şifrelemez; aradaki herkes okuyabilir ve değiştirebilir. İnternet üzerinden `güvenliBağlan` kullanın; yöntemleri aynıdır.

<!-- kapsam: modül-matematik -->

## matematik

Okulda ve mühendislikte sık geçen hesaplar. Ortalama, toplam, en büyük ve en küçük dizinin kendi yöntemleridir (`d.ortalama()`); `sin`, `karekök` gibi fonksiyonlar modülsüz kullanılır.

| Ad | İmza | Açıklama |
|---|---|---|
| `matematik.ebob` | `matematik.ebob(a: tam, b: tam) -> tam` | en büyük ortak bölen |
| `matematik.ekok` | `matematik.ekok(a: tam, b: tam) -> tam` | en küçük ortak kat |
| `matematik.tamKarekök` | `matematik.tamKarekök(n: tam) -> tam` | karesi `n`yi aşmayan en büyük tam sayı |
| `matematik.üsKalan` | `matematik.üsKalan(taban: tam, üs: tam, bölen: tam) -> tam` | kuvvetin bölümden kalanı; kuvvet ne kadar büyük olursa olsun |
| `matematik.asalMı` | `matematik.asalMı(n: tam) -> mantık` | sayı asal mı; her büyüklükte kesindir |
| `matematik.asalÇarpanlar` | `matematik.asalÇarpanlar(n: tam) -> dizi<tam>` | asal çarpanlar, küçükten büyüğe: `12` → `[2, 2, 3]` |
| `matematik.faktöriyel` | `matematik.faktöriyel(n: tam) -> tam` | `1 * 2 * … * n`; en çok 20 |
| `matematik.permütasyon` | `matematik.permütasyon(n: tam, k: tam) -> tam` | `n` öğeden `k` tanesi kaç türlü sıralanır |
| `matematik.kombinasyon` | `matematik.kombinasyon(n: tam, k: tam) -> tam` | `n` öğeden `k` tanesi kaç türlü seçilir |
| `matematik.ortanca` | `matematik.ortanca(d: dizi<T>) -> ondalık` | sıralanınca ortada kalan değer |
| `matematik.varyans` | `matematik.varyans(d: dizi<T>) -> ondalık` | ortalamadan uzaklıkların karelerinin ortalaması |
| `matematik.standartSapma` | `matematik.standartSapma(d: dizi<T>) -> ondalık` | varyansın karekökü |
| `matematik.örneklemVaryansı` | `matematik.örneklemVaryansı(d: dizi<T>) -> ondalık` | varyans, `n - 1`e bölerek |
| `matematik.örneklemSapması` | `matematik.örneklemSapması(d: dizi<T>) -> ondalık` | standart sapma, `n - 1`e bölerek |
| `matematik.üstel` | `matematik.üstel(x: ondalık) -> ondalık` | e'nin x'inci kuvveti |
| `matematik.log2` | `matematik.log2(x: ondalık) -> ondalık` | 2 tabanında logaritma |
| `matematik.log10` | `matematik.log10(x: ondalık) -> ondalık` | 10 tabanında logaritma |
| `matematik.küpkök` | `matematik.küpkök(x: ondalık) -> ondalık` | küpü `x` olan sayı; eksi sayıda da vardır |
| `matematik.açı` | `matematik.açı(x: ondalık, y: ondalık) -> ondalık` | (x, y) noktasına giden doğrunun yatay eksenle açısı, radyan |
| `matematik.arcsin` | `matematik.arcsin(x: ondalık) -> ondalık` | sinüsü `x` olan açı |
| `matematik.arccos` | `matematik.arccos(x: ondalık) -> ondalık` | kosinüsü `x` olan açı |
| `matematik.arctan` | `matematik.arctan(x: ondalık) -> ondalık` | tanjantı `x` olan açı |
| `matematik.hipotenüs` | `matematik.hipotenüs(a: ondalık, b: ondalık) -> ondalık` | dik üçgenin en uzun kenarı |
| `matematik.radyan` | `matematik.radyan(derece: ondalık) -> ondalık` | dereceden radyana |
| `matematik.derece` | `matematik.derece(radyan: ondalık) -> ondalık` | radyandan dereceye |

```entobi
kullan standart/matematik

yaz(matematik.ebob(12, 18), matematik.ekok(4, 6), matematik.asalÇarpanlar(360))
yaz("Sayısal Loto'da", matematik.kombinasyon(49, 6), "ayrı kupon vardır.")

sabit notlar = [70, 85, 90, 45]
yaz("ortalama", notlar.ortalama(), "ortanca", matematik.ortanca(notlar))
yaz("sapma", matematik.standartSapma(notlar).biçimle(2))

yaz(matematik.hipotenüs(3.0, 4.0), sin(matematik.radyan(30.0)).biçimle(3))

// 4 metre yatayda, 3 metre yukarıda duran lambaya bakış açısı
yaz(matematik.derece(matematik.açı(4.0, 3.0)).biçimle(1), "derece")
yaz(matematik.log10(1000.0), matematik.küpkök(27.0), matematik.üstel(1.0))
```

- Tam sayılarla yapılan hesaplar kesindir. Sonuç `tam`a sığmıyorsa program panikle durur, yanlış sayı vermez.
- **Hangi sapma?** Elinizde incelediğiniz topluluğun tamamı varsa (sınıfın bütün notları) `standartSapma`. Elinizdeki veri daha büyük bir topluluktan alınmış bir örnekse (bin kişilik anket) `örneklemSapması`.
- Sıfırın ve eksi sayının logaritması, sinüsü 1'den büyük açı yoktur: panik. Doğal logaritma için modülsüz `log`u kullanın.
- `açı` önce `x`i, sonra `y`yi alır; başka dillerdeki `atan2(y, x)` ters sıradadır.
- `T` her sayı tipi olabilir: `dizi<tam>` da `dizi<ondalık>` da verilir. Boş dizide panik.

<!-- kapsam: modül-matris -->

## matris

Matris, satır ve sütunlara dizilmiş sayı tablosudur. En sık işi birden çok bilinmeyenli denklemleri birlikte çözmektir: elektrik devresi, dengedeki köprü, karışım hesabı, ölçümlere en yakın doğru.

| Ad | İmza | Açıklama |
|---|---|---|
| `matris.kur` | `matris.kur(satırlar: dizi<dizi<ondalık>>) -> Matris` | satırlardan matris |
| `matris.sıfır` | `matris.sıfır(m: tam, n: tam) -> Matris` | `m` satır, `n` sütun, hepsi 0 |
| `matris.birim` | `matris.birim(n: tam) -> Matris` | köşegeni 1, ötekiler 0; çarpınca değiştirmez |
| `al` | `a.al(i: tam, j: tam) -> ondalık` | `i`. satırın `j`. sayısı (0'dan sayılır) |
| `koy` | `a.koy(i: tam, j: tam, x: ondalık)` | o sayıyı değiştirir |
| `satır`, `sütun` | `a.satır(i: tam) -> dizi<ondalık>` | bir satır, bir sütun |
| `satırlar` | `a.satırlar() -> dizi<dizi<ondalık>>` | bütün satırlar |
| `satırSayısı`, `sütunSayısı` | `a.satırSayısı() -> tam` | boyu |
| `topla`, `çıkar` | `a.topla(b: Matris) -> Matris` | aynı boydaki iki matris |
| `katı` | `a.katı(k: ondalık) -> Matris` | bütün sayıların `k` katı |
| `çarp` | `a.çarp(b: Matris) -> Matris` | matris çarpımı |
| `vektörleÇarp` | `a.vektörleÇarp(v: dizi<ondalık>) -> dizi<ondalık>` | matris ile sütun çarpımı |
| `devrik` | `a.devrik() -> Matris` | satırlarla sütunlar yer değiştirir |
| `belirteç` | `a.belirteç() -> ondalık` | belirteç (determinant); 0 ise tek bir çözüm yoktur |
| `çöz` | `a.çöz(b: dizi<ondalık>) -> dizi<ondalık> fırlatır MatrisHatası` | denklem takımının çözümü |
| `tersi` | `a.tersi() -> Matris fırlatır MatrisHatası` | ters matris |
| `enKüçükKareler` | `a.enKüçükKareler(b: dizi<ondalık>) -> dizi<ondalık> fırlatır MatrisHatası` | denklem bilinmeyenden çoksa hepsine en yakın çözüm |
| `özdeğerler` | `a.özdeğerler() -> Özdeğerler fırlatır MatrisHatası` | bakışımlı matrisin özdeğerleri (`değerler`) ve özvektörleri (`vektörler`in sütunları) |

```entobi
kullan standart/matris

// 2 çay + 1 simit = 50 lira, 1 çay + 3 simit = 75 lira
sabit a = matris.kur([[2.0, 1.0], [1.0, 3.0]])
sabit fiyat = dene a.çöz([50.0, 75.0])
yaz("çay", fiyat[0], "simit", fiyat[1])

// Dört ölçüme en yakın doğru: y = p + q * x
sabit ölçüm = matris.kur([[1.0, 1.0], [1.0, 2.0], [1.0, 3.0], [1.0, 4.0]])
sabit doğru_ = dene ölçüm.enKüçükKareler([6.0, 5.0, 7.0, 10.0])
yaz("y =", doğru_[0], "+", doğru_[1], "* x")

// İkinci denklem birincinin iki katı: tek bir çözüm yok
sabit t = matris.kur([[1.0, 2.0], [2.0, 4.0]])
sabit x = t.çöz([3.0, 6.0]) yakala h => []
yaz(t.belirteç(), x.uzunluk())
```

- Her satır bir denklemdir, her sütun bir bilinmeyen. `çöz`e eşitliğin sağındaki sayılar verilir.
- `çöz` ya doğru sonuç verir ya hata: yanılma, sonuçtaki en büyük sayının son basamağı kadardır. Sonuçta ondan çok daha küçük bir sayı varsa onun son birkaç basamağı doğru olmayabilir. Denklemlerden biri ötekilerden çıkarılabiliyorsa (tekil matris) tek bir çözüm yoktur; birçok hesap aracı burada uyarmadan çok büyük ve anlamsız sayılar verir.
- Boyları uymayan matrisler toplanmaz, çarpılmaz: panik, iletide iki boy da yazar.
- `matris.MatrisHatası` iki durumludur: `Tekil` (tek bir çözüm yok) ve `SonluDeğil` (verilen sayılar arasında sonsuz ya da `SayıDeğil` var). `h.mesaj()` Türkçe açıklamasını verir.
- Denklem çözmek için `tersi` alınmaz: `çöz` daha hızlı ve daha doğrudur.

<!-- kapsam: modül-sayisal -->

## sayısal

Formülle çözülemeyen üç hesap: bir fonksiyonun nerede sıfır olduğu, eğrinin altındaki alan, zamanla değişen bir sistemin ilerideki hâli.

| Ad | İmza | Açıklama |
|---|---|---|
| `sayısal.kök` | `sayısal.kök(f: fonksiyon(ondalık) -> ondalık, a: ondalık, b: ondalık) -> ondalık fırlatır SayısalHata` | `f`nin `a` ile `b` arasında sıfır olduğu yer; iki uçta işareti ayrı olmalı |
| `sayısal.integral` | `sayısal.integral(f, a: ondalık, b: ondalık, hassasiyet: ondalık = 1.0e-10) -> ondalık fırlatır SayısalHata` | `a`dan `b`ye eğrinin altındaki alan |
| `sayısal.sonsuz` | `sayısal.sonsuz() -> ondalık` | integralin ucu olarak sonsuz; eksi sonsuz `-sayısal.sonsuz()` |
| `sayısal.difDenklem` | `sayısal.difDenklem(f, y0: dizi<ondalık>, zamanlar: dizi<ondalık>, hassasiyet: ondalık = 1.0e-8) -> dizi<dizi<ondalık>> fırlatır SayısalHata` | değişim hızı bilinen sistemin istenen anlardaki değerleri |

```entobi
kullan standart/sayısal

// Hangi sayının kosinüsü kendisidir?
yaz((dene sayısal.kök((x) => cos(x) - x, 0.0, 1.0)).biçimle(6))

// Hızı 3t² olan araç ilk 2 saniyede kaç metre gider?
yaz((dene sayısal.integral((t) => 3.0 * t * t, 0.0, 2.0)).biçimle(3), "metre")

// 20 metreden bırakılan top, hava direnciyle: y[0] yükseklik, y[1] hız.
// Fonksiyon ikisinin değişim hızını verir: yüksekliğinki hızdır, hızınki ivmedir.
fonksiyon düşüş(t: ondalık, y: dizi<ondalık>) -> dizi<ondalık>
    döndür [y[1], -9.81 + 0.05 * y[1] * y[1]]
son
sabit zamanlar = [0.0, 0.5, 1.0, 1.5]
sabit yol = dene sayısal.difDenklem(düşüş, [20.0, 0.0], zamanlar)
her i 0..4 içinde
    yaz(zamanlar[i], "sn:", yol[i][0].biçimle(2), "m")
son
```

- **Kök:** aralığın bir ucunda fonksiyon artı, öteki ucunda eksi olmalı. `1/x` gibi sıfırdan geçmeyip sonsuza sıçrayan yerler kök sayılmaz, hata verilir.
- **İntegral:** hesabın hatası `hassasiyet`i aşacaksa sayı değil hata alırsınız; sonsuz büyüyen alan da böyledir. Aralığa göre çok dar bir tepe (2000'de birinden dar) görülmeyebilir: yerini biliyorsanız aralığı orada ikiye bölün.
- **Diferansiyel denklem:** ilk satır başlangıçtır. Program sistemi iki ayrı incelikte çözüp karşılaştırır. Hava durumu gibi, en küçük farkın büyüdüğü sistemlerde bir süre sonrası hesaplanamaz; o zaman `Güvenilmez` hatası gelir ve hangi andan sonrasının güvenilmez olduğunu söyler.
- `sayısal.SayısalHata` durumları: `İşaretAynı`, `Kutup`, `SonluDeğil`, `Yakınsamadı`, `Güvenilmez`. `h.mesaj()` Türkçe açıklamasını verir.

<!-- kapsam: modül-turkce -->

## türkçe

Türkçe yazan programın iki sık işi: sayıyı okunduğu gibi yazmak ve ada doğru eki getirmek. "Sayın Ayşe'e" ya da "5'de" yazan programlar ikincisini atlamıştır.

| Ad | İmza | Açıklama |
|---|---|---|
| `türkçe.yazıyla` | `türkçe.yazıyla(n: tam, bitişik: mantık = yanlış) -> metin` | sayının okunuşu; çek, senet ve para işlemlerinde `bitişik: doğru` |
| `türkçe.tutarYazıyla` | `türkçe.tutarYazıyla(x: para, bitişik: mantık = yanlış) -> metin` | tutarın okunuşu: `on iki lira elli kuruş`; `bitişik: doğru` ile `onikiTL,ellikr.` |
| `türkçe.harfleriBirleştir` | `türkçe.harfleriBirleştir(m: metin) -> metin` | iki parça yazılmış Türkçe harfi (`c` + çengel) tek harf yapar; macOS dosya adları ve PDF'ten kopyalanan metin için |
| `türkçe.belirtme` | `türkçe.belirtme(ad: metin, okunuş: metin = "", tamlama: mantık? = yok, kesme: mantık = doğru) -> metin` | -i: `Ayşe'yi`, `Can'ı`, `5'i` |
| `türkçe.yönelme` | `türkçe.yönelme(ad: metin, okunuş: metin = "", tamlama: mantık? = yok, kesme: mantık = doğru) -> metin` | -e: `Ayşe'ye`, `Can'a`, `5'e` |
| `türkçe.bulunma` | `türkçe.bulunma(ad: metin, okunuş: metin = "", tamlama: mantık? = yok, kesme: mantık = doğru) -> metin` | -de: `Ayşe'de`, `Umut'ta`, `5'te` |
| `türkçe.ayrılma` | `türkçe.ayrılma(ad: metin, okunuş: metin = "", tamlama: mantık? = yok, kesme: mantık = doğru) -> metin` | -den: `Ayşe'den`, `Umut'tan`, `5'ten` |
| `türkçe.tamlayan` | `türkçe.tamlayan(ad: metin, okunuş: metin = "", tamlama: mantık? = yok, kesme: mantık = doğru) -> metin` | -in: `Ayşe'nin`, `Can'ın`, `5'in` |
| `türkçe.birliktelik` | `türkçe.birliktelik(ad: metin, okunuş: metin = "", kesme: mantık = doğru) -> metin` | ile: `Ayşe'yle`, `Can'la`, `5'le` |

```entobi
kullan standart/türkçe

yaz(türkçe.yazıyla(1250))
yaz(türkçe.tutarYazıyla(650.35<TL>))
yaz(türkçe.tutarYazıyla(650.35<TL>, bitişik: doğru))      // çek ve senette

her ad ["Ayşe", "Can", "Umut", "Kemal"] içinde
    yaz("{türkçe.yönelme(ad)} mektup var, {türkçe.ayrılma(ad)} yanıt bekleniyor.")
son

yaz(türkçe.bulunma("1985"), türkçe.yönelme("11.00"), türkçe.yönelme("ABD"), türkçe.yönelme("NATO"))
yaz(türkçe.yönelme("Google", okunuş: "gugıl"))            // yazıldığı gibi okunmayan ad
yaz(türkçe.bulunma("Van Gölü"), türkçe.bulunma("Ali Dağlı"))
yaz(türkçe.yönelme("Türk Dil Kurumu", kesme: yanlış))     // kurum adlarında kesme kullanılmaz
```

- Ekler özel ad, sayı ve kısaltma içindir. Cins adın kendi yazımı değişebilir (`kitap`, `kitabı`); bu fonksiyonlar onu değiştirmez.
- `Kemal'e`, `saat'e` gibi son ünlüsü kalın ama eki ince sözcüklerin sık olanlarını bilir. Bilmediği ya da yanlış bildiği ad için `okunuş` verin; ek ona göre seçilir, ad yazıldığı gibi kalır.
- Büyük harfli kısaltma sözcük gibi bitmiyorsa harf harf okunur (`ABD'ye`). `MEB` gibi iki türlü okunabilenlerde `okunuş: "mebe"` yazın.
- `Van Gölü`, `Boğaziçi Üniversitesi` gibi tamlamalarda araya `n` girer (`Van Gölü'nde`). Son sözcüğü tanımadığı tamlamada `tamlama: doğru`, yanlışlıkla tamlama sandığı adda `tamlama: yanlış` yazın.

<!-- kapsam: modül-desen -->

## desen

"Dört rakam, tire, iki rakam" ya da "e-postaya benzeyen her şey" gibi bir **kalıbı** metinde arar. Kalıp Türkçe sözcüklerle yazılır. Düz metin tek tırnağa alınır; boşluklar yalnız parçaları ayırır, kendileri aranmaz.

| Yazım | Neye uyar |
|---|---|
| `'kg'` | olduğu gibi bu metne; tırnağın kendisi iki kez yazılır |
| `harf` · `büyükHarf` · `küçükHarf` | bir harfe; Türkçe harfler ve öbür alfabelerin harfleri dahil |
| `rakam` · `boşluk` · `herhangi` | `0`–`9` arası bir rakama · boşluk, sekme ya da satır sonuna · herhangi bir karaktere |
| `[harf rakam '-']` | köşeli ayraçtakilerden birine |
| `['a'..'f']` | `a` ile `f` arasındaki bir karaktere (Türkçe harfler bu sırada yoktur; harf için `harf` yazın) |
| `değil boşluk` · `değil ['"' rakam]` | anılanlar dışında bir karaktere |
| `x?` · `x*` · `x+` | parça olmayabilir · hiç ya da çok kez · en az bir kez |
| `x 4` · `x 2..=4` · `x 2..` | tam 4 kez · 2 ile 4 kez arası · en az 2 kez |
| `x+ kısa` | tekrar olabildiğince az alır (yazılmazsa olabildiğince çok) |
| `a veya b` | ikisinden birine; önce soldaki denenir |
| `( … )` · `ad: ( … )` | parçaları birlikte tutar · ayrıca bulunan yeri adıyla saklar |
| `baş` · `bitiş` · `satırBaşı` · `satırBitişi` · `sözcükSınırı` | yere uyar, karakter almaz |

| Ad | İmza | Açıklama |
|---|---|---|
| `desen.yeni` | `desen.yeni(kalıp: metin, harfAyrımı: mantık = doğru) -> desen.Desen` | kalıbı hazırlar; kalıp yanlışsa `DesenHatası`. `harfAyrımı: yanlış`: büyük ve küçük harf bir sayılır (`I`–`ı`, `İ`–`i`) |
| `desen.Desen` | yapı | hazır kalıp; yöntemleri: |
| `uyuyorMu` | `d.uyuyorMu(m: metin) -> mantık` | metnin **bütünü** kalıba uyuyor mu |
| `bütünü` | `d.bütünü(m: metin) -> desen.Eşleşme?` | bütünü uyuyorsa parçalarıyla, uymuyorsa `yok` |
| `bul` | `d.bul(m: metin) -> desen.Eşleşme?` | uyan ilk yer |
| `hepsi` | `d.hepsi(m: metin) -> dizi<desen.Eşleşme>` | uyan bütün yerler, soldan sağa |
| `değiştir` | `d.değiştir(m: metin, yeni: metin) -> metin` | uyan her yere `yeni` konur |
| `dönüştür` | `d.dönüştür(m: metin, f) -> metin` | uyan her yere `f(eşleşme)` sonucu konur |
| `böl` | `d.böl(m: metin) -> dizi<metin>` | uyan yerlerden böler |
| `desen.Eşleşme` | yapı | `metin`, `baş`, `bitiş`; `al("ad")` adı verilen parçayı verir, kullanılmadıysa `yok` |
| `desen.DesenHatası` | yapı | `konum` (kaçıncı harf), `açıklama` |

```entobi
kullan standart/desen

değişken tarih = dene desen.yeni("gün: (rakam 1..=2) '.' ay: (rakam 1..=2) '.' yıl: (rakam 4)")
değişken not_ = "Teslim 25.12.2026, iade 8.1.2027 gününe dek."

her e tarih.hepsi(not_) içinde
    yaz(e.metin, "yılı:", e.al("yıl") ?? "?")
son
yaz(tarih.dönüştür(not_, (e) => "{e.al("yıl") ?? ""}/{e.al("ay") ?? ""}/{e.al("gün") ?? ""}"))

// Bir girdinin bütünü doğru yazılmış mı?
değişken plaka = dene desen.yeni("rakam 2 boşluk? büyükHarf 1..=3 boşluk? rakam 2..=4")
yaz(plaka.uyuyorMu("34 ABC 123"), plaka.uyuyorMu("34 abc 123"))

// Fazla boşlukları temizlemek, birden çok ayraçtan bölmek
yaz((dene desen.yeni("boşluk+")).değiştir("çok   boşluklu    metin", " "))
yaz((dene desen.yeni("[',;'] boşluk*")).böl("elma, armut;kiraz"))

// Yanlış kalıp: yeri ve doğrusu söylenir
desen.yeni("rakam 2..4") yakala h => yaz(h.mesaj())
```

Başka dillerin "regex" yazımını biliyorsanız: `\d` yerine `rakam`, `.` yerine `herhangi`, `|` yerine `veya`, `^` ve `$` yerine `baş` ve `bitiş` yazılır; eski yazımı kullanırsanız hata iletisi karşılığını söyler. Kalıbı bir kez hazırlayıp çok kez kullanın.

<!-- kapsam: modül-dosya -->

## dosya

`standart/dosya` klasörlerle ve yollarla çalışır. Bir dosyanın bütün içeriğini okuyup yazmak için modül gerekmez (`dosyaOku`, `dosyaYaz`: 4. bölüm).

| Ad | İmza | Açıklama |
|---|---|---|
| `dosya.listele` | `dosya.listele(klasör: metin) -> dizi<dosya.Girdi>` | klasörün doğrudan içindekiler; sıra her çalışmada aynıdır |
| `dosya.gez` | `dosya.gez(klasör: metin) -> dizi<metin>` | bütün alt klasörlerdeki dosyaların klasöre göre yolu |
| `dosya.bilgi` | `dosya.bilgi(yol: metin) -> dosya.Bilgi` | türü, boyu, son değişme zamanı |
| `dosya.klasörOluştur` | `dosya.klasörOluştur(yol: metin)` | klasörü ve eksik üst klasörleri oluşturur; varsa iş yapmaz |
| `dosya.taşı` | `dosya.taşı(eski: metin, yeni: metin, üzerineYaz: mantık = yanlış)` | taşır ya da adını değiştirir; hedef varsa `ZatenVar` hatası |
| `dosya.kopyala` | `dosya.kopyala(eski: metin, yeni: metin, üzerineYaz: mantık = yanlış)` | dosyayı izinleriyle kopyalar; hedef varsa `ZatenVar` hatası |
| `dosya.sil` | `dosya.sil(yol: metin)` | dosyayı siler; klasörde hata verir |
| `dosya.boşKlasörüSil` | `dosya.boşKlasörüSil(yol: metin)` | klasörü yalnız boşsa siler |
| `dosya.ağacıSil` | `dosya.ağacıSil(yol: metin)` | klasörü **içindeki her şeyle** siler; geri alınamaz |
| `dosya.ad` | `dosya.ad(yol: metin) -> metin` | yolun son parçası: `a/b.txt` → `b.txt`; Windows'ta `C:\a\b.txt` → `b.txt` |
| `dosya.üst` | `dosya.üst(yol: metin) -> metin` | üst klasör: `a/b.txt` → `a` |
| `dosya.uzantı` | `dosya.uzantı(yol: metin) -> metin` | noktasıyla uzantı: `a/b.txt` → `.txt` |
| `dosya.birleştir` | `dosya.birleştir(a: metin, b: metin) -> metin` | araya `/` koyar: `a`, `b.txt` → `a/b.txt`; Windows `/`yi de anlar |
| `dosya.aç` | `dosya.aç(yol: metin) -> dosya.Dosya` | dosyayı okumak için açar |
| `dosya.açYazılır` | `dosya.açYazılır(yol: metin, yoksaOluştur: mantık = yanlış) -> dosya.Dosya` | okumak ve yazmak için açar; içerik silinmez |
| `dosya.klasörüKesinleştir` | `dosya.klasörüKesinleştir(yol: metin)` | klasördeki yeni, taşınan ve silinen adlar diske geçer |
| `dosya.Dosya` | yapı | açık dosya; yöntemleri aşağıda |
| `dosya.Girdi` | yapı | `ad`, `tür` |
| `dosya.Bilgi` | yapı | `tür`, `boy` (bayt), `değişme` (`şimdi()` ile aynı ölçü) |
| `dosya.Tür` | çeşit | `Dosya`, `Klasör`, `Bağlantı`, `Diğer` |

`ad`, `üst`, `uzantı` ve `birleştir` yalnız metinle çalışır, hata vermez. Diğer fonksiyonların hepsi `fırlatır DosyaHatası`.

```entobi
kullan standart/dosya

dene dosya.klasörOluştur("arşiv/2026")
dene dosyaYaz("arşiv/2026/ocak.txt", "12 satış\n")
dene dosyaYaz("arşiv/2026/şubat.txt", "9 satış\n")
dene dosyaYaz("arşiv/özet.txt", "21 satış\n")

her g dene dosya.listele("arşiv") içinde
    yaz(g.ad, g.tür)
son
yaz(dene dosya.gez("arşiv"))
yaz((dene dosya.bilgi("arşiv/özet.txt")).boy, "bayt")

// Hedefteki dosya sessizce ezilmez
dosya.taşı("arşiv/2026/ocak.txt", "arşiv/özet.txt") yakala h => yaz(h.mesaj())
dene dosya.taşı("arşiv/2026/ocak.txt", "arşiv/özet.txt", üzerineYaz: doğru)
yaz(dene dosyaOku("arşiv/özet.txt"))

// Dolu klasör yanlışlıkla silinmez
dosya.sil("arşiv") yakala h => yaz(h.mesaj())
dosya.boşKlasörüSil("arşiv") yakala h => yaz(h.mesaj())
dene dosya.sil("arşiv/özet.txt")
```

Bir klasördeki `.txt` dosyalarının toplam boyu:

```entobi
kullan standart/dosya

fonksiyon metinBoyu(klasör: metin) -> tam fırlatır DosyaHatası
    değişken toplam = 0
    her y dene dosya.gez(klasör) içinde
        eğer dosya.uzantı(y) == ".txt" ise
            toplam += (dene dosya.bilgi(dosya.birleştir(klasör, y))).boy
        son
    son
    döndür toplam
son
dene dosya.klasörOluştur("notlar/eski")
dene dosyaYaz("notlar/a.txt", "abc")
dene dosyaYaz("notlar/eski/b.txt", "12345")
dene dosyaYaz("notlar/resim.png", "?")
yaz(dene metinBoyu("notlar"))
```

- **Bağlantı** (kısayol) kendi başına bir şeydir: `gez` içine girmez; `ağacıSil` bağlantının kendisini siler, gösterdiği yere dokunmaz.
- Adı geçerli UTF-8 olmayan bir dosya varsa `listele` ve `gez` onu atlamaz, hata verir; yedek alan program dosya kaybetmesin diye.
- `taşı` başka diske taşımaz; hata, önce kopyalamayı söyler.

### Açık dosya

`dosyaOku` bütün dosyayı belleğe alır. Çok büyük dosyada ya da dosyanın ortasındaki birkaç baytı değiştirmek için dosya **açılır**:

| Yöntem | İmza | Açıklama |
|---|---|---|
| `boy` | `f.boy() -> tam` | dosyanın boyu (bayt) |
| `oku` | `f.oku(konum: tam, değiştir tampon: dilim<bayt>) -> tam` | tamponu doldurur, okunan bayt sayısını verir; tampon dolmadıysa dosya bitmiştir |
| `yaz` | `f.yaz(konum: tam, veri: dilim<bayt>)` | verinin hepsini o yere yazar; gerekirse dosya büyür |
| `boyDeğiştir` | `f.boyDeğiştir(boy: tam)` | kısaltır ya da sıfırlarla uzatır |
| `kesinleştir` | `f.kesinleştir()` | dönünce yazılanlar diskte: elektrik kesilse de kalır |
| `kilitle` | `f.kilitle() -> mantık` | dosyayı bu açılışa ayırır; başkası kilitlediyse beklemez, `yanlış` verir. Dosya kapanınca kalkar |

```entobi
kullan standart/dosya

// 10 baytlık kayıtlardan oluşan dosyada n. kaydı değiştirir.
fonksiyon kayıtYaz(d: dosya.Dosya, n: tam, ad: metin) fırlatır DosyaHatası
    değişken kayıt: dizi<bayt> = [32; 10]
    değişken b = ad.baytlar()
    her i 0..enKüçük(b.uzunluk(), 10) içinde
        kayıt[i] = b[i]
    son
    dene d.yaz(n * 10, kayıt)
son

fonksiyon kayıtOku(d: dosya.Dosya, n: tam) -> metin fırlatır DosyaHatası
    değişken kayıt: dizi<bayt> = [0; 10]
    dene d.oku(n * 10, değiştir kayıt)
    döndür (kayıt.metneÇevir() yakala _ => "?").kırp()
son

fonksiyon okuVeYaz() fırlatır DosyaHatası
    değişken f = dene dosya.açYazılır("kisiler.dat", yoksaOluştur: doğru)
    dene kayıtYaz(f, 0, "Ali")
    dene kayıtYaz(f, 1, "Zeynep")
    dene kayıtYaz(f, 0, "Veli")
    dene f.kesinleştir()
    yaz(dene kayıtOku(f, 0), dene kayıtOku(f, 1), dene f.boy())
son                                       // f burada kapanır
dene okuVeYaz()
```

- **Kapatmak yazılmaz.** Dosya, değişkenin bulunduğu bloktan nasıl çıkılırsa çıkılsın kapanır: sona varınca, `döndür`, `dene`, `dur` ya da `devam` ile.
- Dosyanın tek sahibi vardır (bkz. "Tek sahipli değerler"). Bir fonksiyona `d: dosya.Dosya` parametresiyle verilir, `döndür f` ile çağırana geçer, kendi `kopyasız yapı`nızın alanında `taşı f` ile saklanır.
- Dosya, adı `yakala` ile de açılır; kol bloktan çıkmalıdır: `değişken f = dosya.aç(yol) yakala h => döndür 0`.
- Gizli bir "okuma yeri" yoktur, konum her çağrıda yazılır.
- `kesinleştir` hata verirse yazılanların bir kısmı kaybolmuş olabilir. O açık dosyada sonraki bütün işlemler de hata verir; dosyayı yeniden açın.
- `kilitle` yalnız yine `kilitle` çağıran programları durdurur; dosyayı düz okuyan ya da yazan engellenmez. Kayıt tutmak için kilitle uğraşmak yerine `standart/veritabanı` kullanın.

<!-- kapsam-son -->

<!-- kapsam: modül-program -->

## program

`standart/program` bilgisayardaki başka bir programı çalıştırır, bitmesini bekler ve yazdıklarını verir: yedek almak, video çevirmek, bir aracın çıktısını okumak gibi işler için.

| Ad | İmza | Açıklama |
|---|---|---|
| `program.çalıştır` | `program.çalıştır(ad: metin, argümanlar: dizi<metin> = [], girdi: dizi<bayt> = [], klasör: metin = "", ortam: harita<metin, metin> = [:], süre: tam? = yok, enÇok: tam = program.YÜZ_MB, ekran: mantık = yanlış) -> program.Çıktı` | programı çalıştırır, bitince yazdıklarını verir |
| `program.ortam` | `program.ortam(ad: metin) -> metin?` | ortam değişkeni (`"PATH"` gibi); tanımlı değilse `yok` |
| `program.Çıktı` | yapı | `çıkan` ve `hata` (`dizi<bayt>`): programın çıktısı ve hata çıktısı |
| `metni` | `ç.metni() -> metin fırlatır MetinHatası` | çıktısı metin olarak |
| `hataMetni` | `ç.hataMetni() -> metin fırlatır MetinHatası` | hata çıktısı metin olarak |
| `program.YÜZ_MB` | sabit | toplanan çıktının varsayılan boy sınırı |
| `program.ProgramHatası` | çeşit | `Bulunamadı`, `Başlatılamadı`, `Başarısız`, `SüreDoldu`, `ÇokÇıktı` |

`sort` programı hem Linux'ta hem Windows'ta vardır; okuduğu satırları sıralar:

```entobi
kullan standart/program

sabit ç = dene program.çalıştır("sort", girdi: "kiraz\narmut\nelma\n".baytlar())
yaz((dene ç.metni()).kırp())
```

Programın adı ve her argümanı ayrı yazılır. Argümanlar programa yazdığınız gibi gider: içindeki boşluğun, tırnağın, `;` ya da `*` işaretinin özel bir anlamı yoktur. Böylece bir dosyanın adı, istemediğiniz bir komuta dönüşemez.

```entobi
kullan standart/program

sabit adlar = ["ls -l", "böyle bir program"]
her ad adlar içinde
    eşle program.çalıştır(ad)
        Tamam(_ç) => yaz("çalıştı")
        Hatalı(h) => yaz(h.mesaj())
    son
son
```

Bütün ayarlarıyla:

```kalıp
sabit ç = dene program.çalıştır("ffmpeg", ["-i", "-", "-f", "wav", "-"],
    girdi: ses,                  // programın okuyacağı baytlar
    klasör: "çalışma",           // programın çalışacağı klasör
    ortam: ["TZ": "UTC"],        // eklenecek ortam değişkenleri
    süre: 30_000,                // en çok 30 saniye
    enÇok: 50_000_000            // en çok bu kadar bayt çıktı
)
```

- **Başarısız olan program hatadır.** Programlar bitince bir sayı bırakır; 0 "iyi gitti" demektir. Başka bir sayıyla biterse `Başarısız(ad, kod, çıktı)` hatası gelir ve ileti, programın hata çıktısının son satırını da söyler. Alınmamış bir yedek, alınmış sanılmaz.
- `girdi` verilmezse program boş girdi görür, klavyeyi beklemez.
- `süre` dolunca program, kendi başlattıklarıyla birlikte durdurulur; `SüreDoldu` hatasında o ana dek yazdıkları vardır. Süre verilmezse sınırsız beklenir.
- `ekran: doğru` yazılırsa çıktı toplanmaz: program sizin ekranınıza yazar, sizin klavyenizi okur.
- Program adı bilgisayarın program klasörlerinde (`PATH`) aranır, çalıştığınız klasörde aranmaz; oradakini çalıştırmak için `./ad` yazın. İndirilenler klasörüne bırakılmış aynı adlı bir dosya bu yüzden çalışmaz.
- Windows'ta `.exe` yazmayabilirsiniz. `.bat` ve `.cmd` dosyaları doğrudan çalıştırılmaz; `dir` ve `copy` gibi komutlar da ayrı program değildir. İkisinde de ileti ne yazılacağını söyler.

<!-- kapsam-son -->

<!-- kapsam: modül-veritabani -->

## veritabanı

`standart/veritabanı` programın verisini tek bir dosyada, tablolar hâlinde saklar. Program ya da bilgisayar yazarken kapansa bile dosya bozulmaz: bir `kaydet` ya bütünüyle yapılmıştır ya da hiç yapılmamıştır. Ayrı bir program kurmak ya da başka bir dil öğrenmek gerekmez.

```entobi
kullan standart/veritabanı

// Tablo: adı, anahtarının ve değerinin tipi
sabit notlar = veritabanı.tablo<metin, tam>("notlar")

değişken vt = dene veritabanı.aç("okul.vt")      // dosya yoksa oluşturulur
dene notlar.yaz(değiştir vt, "Ayşe", 90)
dene notlar.yaz(değiştir vt, "Çağla", 75)
dene notlar.yaz(değiştir vt, "Can", 60)

sabit n = dene notlar.al(vt, "Ayşe")
eğer n != yok ise
    yaz("Ayşe'nin notu: {n}")
son
yaz(dene notlar.al(vt, "Veli"))                  // kayıt yok

her k dene notlar.aralık(vt) içinde              // Türk alfabesi sırasıyla
    yaz(k.anahtar, k.değer)
son
```

Programı yeniden çalıştırdığınızda kayıtlar yerindedir.

| Ad | İmza | Açıklama |
|---|---|---|
| `veritabanı.aç` | `veritabanı.aç(yol: metin) -> veritabanı.Veritabanı` | dosyayı açar, yoksa oluşturur |
| `veritabanı.tablo` | `veritabanı.tablo<A, D>(ad: metin) -> veritabanı.Tablo<A, D>` | tablonun tanımı; dosyaya dokunmaz. `A` anahtarın tipi (tam sayılar, `metin`, `mantık`), `D` değerin tipi (`Kaydedilebilir` olan her tip) |
| `veritabanı.değişiklik` | `veritabanı.değişiklik() -> veritabanı.Değişiklik` | birlikte kaydedilecek değişiklikler, başta boş |
| `veritabanı.Veritabanı` · `veritabanı.Tablo` · `veritabanı.Değişiklik` | yapı | yöntemleri aşağıda |
| `veritabanı.Kayıt` | yapı | `anahtar`, `değer` |
| `veritabanı.VeritabanıHatası` | çeşit | `Dosya(hata)`, `Bozuk(yol, açıklama)`, `Kullanımda(yol)`, `Belirsiz(yol)`, `BaşkaTip(tablo, dosyadaki, istenen)`, `Uymuyor(tablo, anahtar, hata)`; Türkçe açıklaması `h.mesaj()` |

Yöntemler (`t` tablo, `vt` veritabanı, `d` değişiklik):

| Yöntem | İmza | Açıklama |
|---|---|---|
| `al` | `t.al(vt, anahtar: A) -> D?` | kayıt, yoksa `yok` |
| `yaz` | `t.yaz(değiştir vt, anahtar: A, değer: D)` | tek kaydı yazar; dönünce diskte |
| `aralık` | `t.aralık(vt, baş: A? = yok, bitiş: A? = yok, sonra: A? = yok, enÇok: tam, tersten: mantık = yanlış) -> dizi<Kayıt<A, D>>` | anahtar sırasıyla kayıtlar; `baş` dahil, `bitiş` hariç; `sonra`: bu anahtardan sonrakiler |
| `sayısı` | `t.sayısı(vt) -> tam` | tablodaki kayıt sayısı |
| `koy` | `t.koy(değiştir d, anahtar: A, değer: D)` | ekler ya da yeniler (`kaydet`e dek yalnız `d`nin içinde) |
| `sil` | `t.sil(değiştir d, anahtar: A)` | siler; yoksa sorun değildir |
| `hepsiniSil` | `t.hepsiniSil(değiştir d)` | tabloyu bütün kayıtlarıyla kaldırır |
| `kaydet` | `vt.kaydet(d)` | hepsini birden yazar; dönünce diskte |
| `tablolar` | `vt.tablolar() -> dizi<metin>` | tabloların adları |

### Birlikte olması gereken değişiklikler

Bir hesaptan düşüp ötekine eklemek iki ayrı iştir ama arada kalmamalıdır. İkisi aynı `değişiklik`e konur:

```entobi
kullan standart/veritabanı

sabit hesaplar = veritabanı.tablo<metin, tam>("hesaplar")

fonksiyon aktar(değiştir vt: veritabanı.Veritabanı, kimden: metin, kime: metin, kuruş: tam) -> mantık fırlatır veritabanı.VeritabanıHatası
    sabit a = (dene hesaplar.al(vt, kimden)) ?? 0
    sabit b = (dene hesaplar.al(vt, kime)) ?? 0
    eğer a < kuruş ise
        döndür yanlış                            // hiçbir şey değişmedi
    son
    değişken d = veritabanı.değişiklik()
    hesaplar.koy(değiştir d, kimden, a - kuruş)
    hesaplar.koy(değiştir d, kime, b + kuruş)
    dene vt.kaydet(d)                            // ikisi birden ya da hiçbiri
    döndür doğru
son

değişken vt = dene veritabanı.aç("banka.vt")
dene hesaplar.yaz(değiştir vt, "Ali", 10_000)
yaz(dene aktar(değiştir vt, "Ali", "Veli", 2_500))
yaz(dene aktar(değiştir vt, "Ali", "Veli", 900_000))
yaz(dene hesaplar.al(vt, "Ali"), dene hesaplar.al(vt, "Veli"))
```

### Kendi tipini saklamak

Yapıya `uygula Kaydedilebilir` yazmak yeter:

```entobi
kullan standart/veritabanı

yapı Kitap uygula Kaydedilebilir
    ad: metin
    sayfa: tam
    okundu: mantık = yanlış
son

sabit kitaplar = veritabanı.tablo<tam, Kitap>("kitaplar")

değişken vt = dene veritabanı.aç("kitaplik.vt")
dene kitaplar.yaz(değiştir vt, 1, Kitap("Kürk Mantolu Madonna", 160, okundu: doğru))
dene kitaplar.yaz(değiştir vt, 2, Kitap("İnce Memed", 436))
her k dene kitaplar.aralık(vt) içinde
    yaz(k.anahtar, k.değer.ad, eğer k.değer.okundu ise "(okundu)" yoksa "" son)
son
```

Programınız büyüdükçe yapıya alan eklersiniz. Alanlar adıyla saklandığı için eski kayıtlar okunmayı sürdürür: yeni alan varsayılan değerini alır (tipi `T?` ise `yok`), çıkardığınız alan atlanır, alanların sırası önemsizdir. Yeni alana bir varsayılan vermeyi unutursanız ya da bir alanın tipini değiştirirseniz eski kaydı okumak `Uymuyor` hatası verir ve hangi kaydın hangi alanı olduğunu söyler.

- **Çok kaydı tek `kaydet`te yazın.** Her `kaydet` diskin yazmasını bekler (birkaç milisaniye); içinde bir kayıt da olsa on bin kayıt da olsa bekleme neredeyse aynıdır. Döngüde `t.yaz` yerine döngüde `t.koy`, sonunda bir `kaydet`.
- **Uzun listeyi parça parça okuyun:** `t.aralık(vt, enÇok: 100)`, sonraki parça `t.aralık(vt, enÇok: 100, sonra: sonAnahtar)`. Sondan başa: `enÇok: 100, tersten: doğru`, sonraki parça `bitiş: sonAnahtar` ile.
- `d`nin içindekiler kaydedilene dek `al` ile görünmez. `kaydet` hiç çağrılmazsa veritabanına dokunulmamış olur; "geri al" diye bir işlem yoktur, gerek de yoktur.
- Dosya kapsamdan çıkınca kapanır. Açıkken başka bir program açamaz, `Kullanımda` hatası alır.
- Tablo ilk kayıtla oluşur ve tipini dosyada saklar; sonra başka türden bir değerle kullanmak `BaşkaTip` hatasıdır.
- Diskte bozulan veri yanlış yanıt vermez, `Bozuk` hatası verir. Yedek almak için program kapalıyken dosyayı kopyalamak yeter.
- `Belirsiz`: kaydederken disk hata verdi. Veritabanını yeniden açın; son kayıt ya bütünüyle vardır ya da hiç yoktur.
- Sınırlar: anahtar 1000 bayt, değer 1 GB. Silinenin yeri yeniden kullanılır ama dosya kısalmaz. Dosya şifreli değildir.

<!-- kapsam-son -->

<!-- kapsam: modül-ekran -->

## ekran

`standart/ekran`, `entobi derle --çekirdek` ile derlenen programın metin ekranıdır: 25 satır, 80 sütun, 16 renk. Yazmak için yine `yaz` kullanılır; modül yazının yerini ve rengini belirler. Bütün Türkçe harfler vardır.

| Ad | İmza | Açıklama |
|---|---|---|
| `ekran.temizle` | `ekran.temizle()` | ekranı o andaki renkle siler, imleci başa alır |
| `ekran.git` | `ekran.git(satır: tam, sütun: tam)` | imleci taşır; ikisi de 0'dan başlar, ekranın dışı paniktir |
| `ekran.renk` | `ekran.renk(yazı: ekran.Renk, zemin: ekran.Renk = Siyah)` | bundan sonra yazılanların rengi |
| `ekran.bas` | `ekran.bas(d: dilim<bayt>)` | baytları olduğu gibi yazar; `yaz` bunu kendisi çağırır |
| `ekran.hazırla` | `ekran.hazırla()` | ekranı kurar; program başlamadan kendiliğinden çağrılır |
| `ekran.Renk` | çeşit | `Siyah`, `Mavi`, `Yeşil`, `Turkuaz`, `Kırmızı`, `Mor`, `Kahverengi`, `AçıkGri`, `KoyuGri`, `AçıkMavi`, `AçıkYeşil`, `AçıkTurkuaz`, `AçıkKırmızı`, `Pembe`, `Sarı`, `Beyaz` |

```entobi-dosya bayrak.ent
kullan standart/ekran

ekran.renk(Beyaz, Kırmızı)
ekran.temizle()
her i 1..=5 içinde
    ekran.git(i * 2, i * 8)
    yaz("{i}. satır, çöğüşı")
son
```

```kabuk
$ entobi derle --çekirdek bayrak.ent -o bayrak
```

Ekranda karşılığı olmayan harfler (emoji, Kiril) `?` olarak görünür; seri kapıya doğru gider.

<!-- kapsam-son -->

<!-- kapsam: modül-zaman -->

## zaman

`standart/zaman` tarih ve saatle çalışır. Takvim Gregoryen'dir; saat farkı varsayılanı Türkiye saatidir (UTC+3; Türkiye 2016'dan beri yaz saati uygulamıyor).

| Ad | İmza | Açıklama |
|---|---|---|
| `zaman.Tarih` | yapı | `yıl`, `ay`, `gün`, `saat`, `dakika`, `saniye` alanları (son üçü varsayılan 0) |
| `zaman.şimdikiTarih` | `zaman.şimdikiTarih(saatFarkı: tam = 3) -> zaman.Tarih` | şu anki tarih ve saat |
| `zaman.tarihten` | `zaman.tarihten(unix: tam, saatFarkı: tam = 3) -> zaman.Tarih` | Unix zamanından (saniye) tarih |
| `zaman.tarihÇözümle` | `zaman.tarihÇözümle(m: metin) -> zaman.Tarih fırlatır zaman.TarihHatası` | `gg.aa.yyyy` ya da `yyyy-aa-gg` okur; ardından boşluk (ISO'da `T`) ve `ss:dd` ya da `ss:dd:sn` gelebilir |
| `zaman.artıkYılMı` | `zaman.artıkYılMı(yıl: tam) -> mantık` | şubat 29 çeker mi |
| `zaman.aydakiGünSayısı` | `zaman.aydakiGünSayısı(yıl: tam, ay: tam) -> tam` | o ayın gün sayısı |
| `zaman.geçerliTarihMi` | `zaman.geçerliTarihMi(yıl: tam, ay: tam, gün: tam) -> mantık` | takvimde böyle bir gün var mı |
| `zaman.TÜRKİYE_SAAT_FARKI` | sabit | 3 |
| `zaman.TarihHatası` | çeşit | `TarihBiçimi(girdi)`, `GeçersizTarih(girdi)`, `SaatBiçimi(girdi)`, `GeçersizSaat(girdi)` |

`zaman.Tarih` yöntemleri:

| Yöntem | İmza | Açıklama |
|---|---|---|
| `biçimle` | `t.biçimle(kalıp: metin = "gg.aa.yyyy ss:dd") -> metin` | kalıba göre yazar (aşağıda) |
| `iso` | `t.iso() -> metin` | ISO 8601 biçimi: `2026-10-29T14:05:00`; `tarihÇözümle` geri okur |
| `unixSaniye` | `t.unixSaniye(saatFarkı: tam = 3) -> tam` | Unix zamanı |
| `haftanınGünü` | `t.haftanınGünü() -> tam` | 1 = Pazartesi … 7 = Pazar |
| `günAdı` | `t.günAdı() -> metin` | "Perşembe" gibi |
| `ayAdı` | `t.ayAdı() -> metin` | "Ekim" gibi |
| `günEkle` | `t.günEkle(n: tam) -> zaman.Tarih` | n gün sonrası (eksi n: öncesi) |
| `saniyeEkle` | `t.saniyeEkle(n: tam) -> zaman.Tarih` | n saniye sonrası |
| `günFarkı` | `t.günFarkı(b: zaman.Tarih) -> tam` | b'den t'ye kaç gün (saat dikkate alınmaz) |
| `öncesindeMi` | `t.öncesindeMi(b: zaman.Tarih) -> mantık` | t, b'den önce mi |

`biçimle` kalıbının parçaları: `yyyy` yıl, `aa` ay, `gg` gün, `ss` saat, `dd` dakika, `sn` saniye (hepsi iki haneli, yıl olduğu gibi), `AY` ay adı, `GÜN` gün adı. Kalıp sözcük sözcük okunur; yalnız baştan sona bu parçalardan oluşan sözcük değişir, diğer yazılar olduğu gibi kalır.

```entobi
kullan standart/zaman

değişken t = zaman.Tarih(2026, 10, 29, 14, 5)
yaz(t)
yaz(t.biçimle())
yaz(t.biçimle("gg AY yyyy, GÜN"))
yaz(t.biçimle("Saat ss:dd, gg AY"))
yaz(t.iso(), t.unixSaniye(), t.haftanınGünü(), t.günAdı(), t.ayAdı())
değişken teslim = t.günEkle(3)
yaz(teslim.biçimle("gg.aa.yyyy GÜN"), teslim.günFarkı(t), t.öncesindeMi(teslim))
yaz(t.saniyeEkle(90 * 60).biçimle("ss:dd"))
yaz(zaman.tarihten(0).iso(), zaman.tarihten(0, 0).iso())
yaz(zaman.artıkYılMı(2028), zaman.aydakiGünSayısı(2026, 2), zaman.geçerliTarihMi(2026, 2, 29))
yaz(zaman.TÜRKİYE_SAAT_FARKI)
```

```entobi
kullan standart/zaman

// Şu anki tarih (çıktı, kılavuzun üretildiği ana aittir)
değişken bugün = zaman.şimdikiTarih()
yaz(bugün.biçimle("gg AY yyyy GÜN, ss:dd"))
yaz(zaman.şimdikiTarih(0).biçimle("ss:dd") + " (UTC)")
```

Metinden tarih okumak:

```entobi
kullan standart/zaman

fonksiyon isoBiçimi(girdi: metin) -> metin fırlatır zaman.TarihHatası
    döndür dene zaman.tarihÇözümle(girdi).iso()
son

değişken girdiler = ["29.02.2024", "5.1.2026", "2024-02-29 14:05", "2026-11-01T09:30:15",
    "31.04.2026", "2026/11/01", "12.05.2026 25:00"]
her girdi girdiler içinde
    değişken s = isoBiçimi(girdi) yakala h
        GeçersizTarih(g) => "takvimde yok: {g}"
        yoksa => "okunamadı: " + h.mesaj()
    son
    yaz(girdi, "→", s)
son
```

Yıl dört rakamla yazılmalıdır; diğer parçalar bir ya da iki rakam olabilir (`5.1.2026` geçerli, `15.03.26` geçersiz).

<!-- kapsam-son -->

<!-- kapsam: modül-web -->

## web

`standart/web`, bu bilgisayarda çalışan küçük bir **web sunucusudur**. Web sunucusu, tarayıcıdan gelen isteklere sayfa gönderen programdır. Bununla tarayıcıdan kullanılan ekranlar (sipariş paneli, rapor, form) yazılır. Sunucu yalnız bu bilgisayardan erişilir (127.0.0.1); ağdaki başka makineler bağlanamaz.

Program, her isteği alıp bir yanıt döndüren bir **işleyici** fonksiyon yazar ve onu `web.sunucuBaşlat`a verir:

| Ad | İmza | Açıklama |
|---|---|---|
| `web.sunucuBaşlat` | `web.sunucuBaşlat(port: tam, işleyici: fonksiyon(web.İstek) -> web.Yanıt fırlatır Hata) fırlatır web.AğHatası` | sunucuyu başlatır; program Ctrl+C ile durdurulana dek istekleri işler. Port 0 ise boş bir port seçilir |
| `web.İstek` | yapı | gelen istek (alanları aşağıda) |
| `web.Yanıt` | yapı | gönderilecek yanıt: `durum` (varsayılan 200), `türü` (varsayılan HTML), `gövde`, `başlıklar` |
| `web.htmlYanıt` | `web.htmlYanıt(gövde: metin, durum: tam = 200) -> web.Yanıt` | HTML sayfası |
| `web.metinYanıt` | `web.metinYanıt(gövde: metin, durum: tam = 200) -> web.Yanıt` | düz metin |
| `web.jsonYanıt` | `web.jsonYanıt(gövde: metin, durum: tam = 200) -> web.Yanıt` | JSON (gövde hazır JSON metnidir, örneğin `json.metni(...)`) |
| `web.yönlendir` | `web.yönlendir(adres: metin) -> web.Yanıt` | tarayıcıyı başka adrese gönderir (303); form gönderiminden sonra kullanılır, sayfa yenilenince form yeniden gönderilmez |
| `web.bulunamadı` | `web.bulunamadı(ileti: metin = "Aradığınız sayfa bulunamadı.") -> web.Yanıt` | 404 sayfası |
| `web.htmlKaçış` | `web.htmlKaçış(m: metin) -> metin` | `<`, `>`, `&`, tırnak gibi karakterleri zararsız hale getirir |
| `web.formÇöz` | `web.formÇöz(m: metin) -> harita<metin, metin>` | `a=1&b=%C3%A7` biçimindeki metni çözer |
| `web.AğHatası` | çeşit | sunucu açılamadı: `PortKullanımda(port)`, `PortİzniYok(port)`, `Açılamadı(port, açıklama)` |

`web.İstek` alanları ve yöntemleri:

| Ad | Tip | Açıklama |
|---|---|---|
| `yöntem` | `metin` | `"GET"` (sayfa isteği), `"POST"` (form gönderimi) … |
| `yol` | `metin` | yüzde kodları çözülmüş yol: `/sipariş/12` |
| `parçalar` | `dizi<metin>` | yolun `/` ile ayrılmış parçaları: `["sipariş", "12"]` |
| `sorgu` | `harita<metin, metin>` | adresteki `?a=1&b=2` değerleri |
| `form` | `harita<metin, metin>` | gönderilen formun değerleri |
| `başlıklar` | `harita<metin, metin>` | istek başlıkları; adlar küçük harfle (`"content-type"`) |
| `gövde` | `metin` | isteğin ham gövdesi |
| `değer` | `i.değer(ad: metin) -> metin?` | önce formda, sonra adreste arar; yoksa `yok` |
| `başlık` | `i.başlık(ad: metin) -> metin?` | başlığı büyük/küçük harf ayırmadan arar |

Aşağıdaki program küçük bir ziyaretçi defteridir. Kılavuz üretilirken sunucu gerçekten başlatıldı ve ona sırayla altı istek gönderildi; tarayıcının aldığı yanıtlar altta.

```entobi-web istek="GET /" istek="POST /ekle ad=Ay%C5%9Fe&mesaj=Merhaba+%3Cd%C3%BCnya%3E" istek="GET /" istek="GET /json" istek="GET /bilgi/12?sıra=yeni" istek="GET /olmayan" durumlar=200,303,200,200,200,404
kullan standart/web
kullan standart/json

değişken mesajlar: dizi<metin> = []

fonksiyon anaSayfa() -> metin
    değişken liste = ""
    her m mesajlar içinde
        liste += "<li>{web.htmlKaçış(m)}</li>"
    son
    döndür "<h1>Defter</h1><ul>{liste}</ul><form method=\"post\" action=\"/ekle\">" +
        "<input name=\"ad\"> <input name=\"mesaj\"> <button>Ekle</button></form>"
son

fonksiyon karşıla(i: web.İstek) -> web.Yanıt fırlatır Hata
    eşle i.yol
        "/" => döndür web.htmlYanıt(anaSayfa())
        "/ekle" =>
            eğer i.yöntem != "POST" ise
                döndür web.metinYanıt("yalnız form gönderimi", 405)
            son
            değişken ad = i.değer("ad") ?? "isimsiz"
            mesajlar.ekle("{ad}: {i.form.al("mesaj") ?? ""}")
            döndür web.yönlendir("/")
        "/json" =>
            değişken d: dizi<json.Değer> = []
            her m mesajlar içinde
                d.ekle(Metin(m))
            son
            döndür web.jsonYanıt(json.metni(Dizi(d)))
        yoksa =>
            eğer i.parçalar.uzunluk() == 2 ve i.parçalar[0] == "bilgi" ise
                değişken bilgi = "yöntem: {i.yöntem}\nyol: {i.yol}\nparçalar: {i.parçalar}\n"
                bilgi += "sorgu: {i.sorgu}\nhost: {i.başlık("Host") ?? "-"}\n"
                bilgi += "gövde: {i.gövde.uzunluk()} harf, başlık sayısı: {i.başlıklar.uzunluk()}"
                döndür web.metinYanıt(bilgi)
            son
            döndür web.bulunamadı()
    son
son

dene web.sunucuBaşlat(8080, karşıla)
```

<!-- çıktıda: Ayşe: Merhaba &lt;dünya&gt; -->

Programı kendiniz çalıştırınca terminalde ilk satırı görürsünüz; tarayıcıda `http://localhost:8080` adresini açarak defteri kullanabilirsiniz. Her istek terminale bir satır yazar. Sunucu Ctrl+C ile durdurulur.

Yanıt değerleri sıradan yapılardır; sunucu olmadan da incelenebilir:

```entobi
kullan standart/web

değişken y = web.htmlYanıt("<p>Merhaba</p>")
yaz(y.durum, y.türü, y.gövde)
değişken git = web.yönlendir("/liste")
yaz(git.durum, git.başlıklar)
değişken özel = web.Yanıt(durum: 201, türü: "text/plain; charset=utf-8", gövde: "oluşturuldu")
yaz(özel.durum, özel.gövde, web.metinYanıt("x", 400).türü)
yaz(web.htmlKaçış("<script>alert('x')</script> & \"tırnak\""))
yaz(web.formÇöz("ad=Ay%C5%9Fe&adet=2&not=hızlı+teslim"))
```

Kurallar ve sınırlar:

- **Kullanıcıdan gelen her metni sayfaya `web.htmlKaçış` ile yazın.** Yoksa birinin forma yazdığı `<script>` kodu sayfada çalışır. Yukarıdaki örnekte `<dünya>` bu yüzden zararsız `&lt;dünya&gt;` olarak yazıldı.
- İşleyici `-> web.Yanıt fırlatır Hata` imzasıyla yazılır. İşleyicinin hatası (`fırlat`, `dene`) programı durdurmaz: tarayıcıya 500 hata sayfası döner, hata terminale yazılır.
- Panik (programcı hatası) sunucuyu durdurur: açık bağlantıya 500 yazılır ve program 101 ile biter. Yarım kalmış bir değişiklikle hizmeti sürdürmek kalıcı veriyi bozabileceği için bu bilerek böyledir; sürekli çalışması gereken sunucuyu yeniden başlatmayı dışarıdaki bir gözetmen (systemd gibi) yapar.
- İstekler sırayla, tek tek işlenir; ortak değişkenlerde yarış olmaz.
- Başka bir adla gelen (`Host` başlığı localhost değil) ya da başka bir siteden gönderilen form istekleri 403 ile reddedilir, işleyiciye ulaşmaz.
- Sınırlar: başlıklar 16 KiB, gövde 1 MiB, istek başına 10 saniye; yalnız UTF-8 metin gövde (dosya yükleme yok); HTTPS yok. Aynı form adı birden çok kez gelirse sonuncusu kalır.
- `web.sunucuBaşlat` port açılamazsa `web.AğHatası` verir: port başka bir programdaysa `PortKullanımda`, 1024'ten küçük porta izin yoksa `PortİzniYok`.

Daha büyük bir örnek: depodaki `ornekler/siparis_web.ent` (sipariş formu, durum değiştirme, stok; veriler JSON dosyasında `dosyaYazGüvenli` ile saklanır).

<!-- kapsam-son -->

## Test yazma

**Test**, programın bir parçasının beklendiği gibi çalıştığını denetleyen küçük fonksiyondur. Entobi'de adı `sına` ile başlayan, parametre almayan her fonksiyon testtir. Test içinde `doğrula(koşul, mesaj)` kullanılır: koşul yanlışsa test başarısız olur ve mesaj gösterilir. Hata döndürebilen bir işlemi deneyen test `fırlatır Hata` ile bildirilir; içindeki `dene` hata verirse test başarısız sayılır.

Testler, denedikleri kodla aynı dosyaya yazılabilir. Bir kütüphanenin testleri kendi dosyasındaysa gizli (açık olmayan) fonksiyonlara da erişir:

```entobi-dosya sepet.ent
açık fonksiyon sepetToplamı(fiyatlar: dizi<ondalık>, indirim: tam = 0) -> ondalık
    değişken t = fiyatlar.toplam()
    döndür kuruşaYuvarla(t - t * indirim / 100.0)
son

fonksiyon kuruşaYuvarla(x: ondalık) -> ondalık      // gizli yardımcı
    döndür (x * 100).yuvarla() / 100.0
son

fonksiyon sınaBoşSepet()
    değişken boş: dizi<ondalık> = []
    doğrula(sepetToplamı(boş) == 0.0, "boş sepetin toplamı 0 olmalı")
son

fonksiyon sınaİndirim()
    doğrula(sepetToplamı([100.0, 50.0], 10) == 135.0, "%10 indirimle 135 olmalı")
son

fonksiyon sınaKuruş()
    doğrula(kuruşaYuvarla(3.3 * 1.2) == 3.96, "kuruşa yuvarlanınca 3.96")
son

fonksiyon sınaFiyatOkuma() fırlatır Hata
    değişken f = dene "149,90".ondalık()
    doğrula(sepetToplamı([f]) == 149.9, "virgüllü fiyat okunmalı")
son
```

```kabuk
$ entobi sına sepet.ent
```

`entobi sına`:

- yalnız verilen dosyanın `sına…` fonksiyonlarını koşar (kullandığı modüllerinkini değil); bir klasör verilirse içindeki her `.ent` dosyasını sırayla dener;
- her testi ayrı çalıştırır: bir testteki panik yalnız o testi başarısız yapar;
- testlerden önce dosyanın en dış düzeyindeki kodu çalıştırır;
- biri bile başarısızsa ya da dosya derlenemezse 1 ile biter; otomatik denetimlerde (sürekli tümleştirme) bu kullanılır;
- parametre alan ya da `fırlatır Hata` dışında bir hata tipi bildiren `sına…` fonksiyonunu test saymaz ve bunu bir notla söyler.

## Sözleşme: ister ve sağlar

Testte denenen örnekleri siz seçersiniz; aklınıza gelmeyen durum denenmez. **Sözleşme** ise fonksiyonun kuralını yazar, örnekleri Entobi üretir:

- `ister`: çağıranın uyması gereken koşul,
- `sağlar`: fonksiyonun verdiği söz. İçinde `sonuç`, dönen değerdir.

```entobi-dosya hesap.ent
fonksiyon paylaştır(toplam: tam, kişi: tam) -> dizi<tam>
    ister toplam >= 0 ve kişi > 0
    sağlar sonuç.uzunluk() == kişi
    sağlar sonuç.toplam() == toplam
    değişken paylar: dizi<tam> = []
    her _ 0..kişi içinde
        paylar.ekle(toplam / kişi)
    son
    döndür paylar
son
```

Bu fonksiyon `paylaştır(10, 2)` için doğru çalışır, ama kalanı kaybeder. Test yazmadan bulunur:

```kabuk
$ entobi sına hesap.ent  #! çıkış=1
```

<!-- çıktıda: ✗ paylaştır(1, 2) -->

Entobi 1000 girdi dener, sözü tutmayan bulunca onu en küçüğüne indirir: 1 lirayı 2 kişiye bölmek. Düzeltilmişi:

```entobi-dosya hesap.ent
fonksiyon paylaştır(toplam: tam, kişi: tam) -> dizi<tam>
    ister toplam >= 0 ve kişi > 0
    sağlar sonuç.uzunluk() == kişi
    sağlar sonuç.toplam() == toplam
    değişken paylar: dizi<tam> = []
    her i 0..kişi içinde
        // Artan, baştakilere birer birer dağıtılır.
        paylar.ekle(toplam / kişi + (eğer i < toplam % kişi ise 1 yoksa 0 son))
    son
    döndür paylar
son
```

```kabuk
$ entobi sına hesap.ent
```

<!-- çıktıda: ✓ paylaştır: 1000 girdide denendi -->

`ister`, program çalışırken de her çağrıda denetlenir. Yanlış çağrı, yanlış sonuç üretmeden durur:

```entobi-panik
fonksiyon karşılıklıHız(yol: ondalık<km>, süre: ondalık<saat>) -> ondalık<km/saat>
    ister süre > 0<saat>
    döndür yol / süre
son
yaz(karşılıklıHız(100<km>, 0<saat>))
```

`değiştir` parametresinin eski hâli `önce(…)` ile yazılır:

```entobi
fonksiyon sonaEkle(değiştir liste: dizi<metin>, ad: metin)
    sağlar liste.uzunluk() == önce(liste.uzunluk()) + 1
    sağlar liste.sonuncu() == ad
    liste.ekle(ad)
son
değişken adlar = ["Ayşe"]
sonaEkle(değiştir adlar, "Can")
yaz(adlar)
```

- Koşullar fonksiyonun ilk satırlarında, gövdeden önce durur. İsimsiz fonksiyonda yazılmaz.
- `sağlar` yalnız `entobi sına` ile denetlenir; programı yavaşlatmaz.
- Küçük bir girdide panik, sayı taşması ya da bitmeyen çağrı da hata sayılır. Fonksiyon o girdiyi kabul etmiyorsa `ister` ile söyleyin: `ister n >= 0 ve n <= 20`.
- Dosya, ağ, ekran ya da saat kullanan, küresel değişken değiştiren ve fonksiyon alan fonksiyonlar denenmez; komut nedenini yazar. Genel fonksiyon iki tiple denenir: `enÇok<tam>`, `enÇok<metin>`.
- 1000 girdi ispat değildir: söz, denenmeyen bir girdide tutmayabilir. Olası girdisi az olan fonksiyonda (`bayt`, `mantık` parametreler) hepsi denenir; "olası 256 girdinin hepsi denendi" yazıyorsa söz kesindir.
- Entobi'nin matematik ve tarih kütüphaneleri de sözleriyle yazılmıştır: `entobi sına standart/matematik`.

# Hata ve uyarı mesajları

Entobi'nin hata ve uyarı mesajlarına **tanı** denir. Tanı, sorunun ne olduğunu, nerede olduğunu ve çoğu zaman nasıl düzeltileceğini söyler.

## Bir tanıyı okumak

```entobi-hata dosya=fiyat_hesabi.ent
değişken adet = 3
değişken birimFiyat = "12,50"
değişken toplam: ondalık = adet * birimFiyat
yaz(toplam)
```

<!-- çıktıda: hata[T057]: '*' işlemi 'tam' ve 'metin' için tanımlı değil -->
<!-- çıktıda: --> fiyat_hesabi.ent:3:28 -->

Tanının parçaları:

| Parça | Bu örnekte | Anlamı |
|---|---|---|
| tür ve kod | `hata[T057]` | `hata` programın çalışmasını engeller, `uyarı` engellemez; kod tanının kimliğidir |
| açıklama | `'*' işlemi 'tam' ve 'metin' için tanımlı değil` | sorunun kısa tanımı |
| konum | `--> fiyat_hesabi.ent:3:28` | dosya, satır ve sütun (sütun harf sayar) |
| kod satırı ve işaret | `^^^^` | sorunlu kısım; çoğu tanıda yanında kısa bir etiket de olur |
| `= not:` | `metinlerde yalnız '+' …` | ek bilgi: kuralın nedeni, ilgili tanım |
| `= öneri:` | `metni tekrarlamak için …` | ne yapılabileceği; çoğu zaman doğrudan yazılacak kod |

Öneri bir ipucudur, buyruk değildir. Burada amaç metni tekrarlamak değil, fiyatı sayıya çevirmekti: doğrusu `birimFiyat` değerini baştan sayı olarak yazmak ya da `dene birimFiyat.ondalık()` ile çevirmektir.

Entobi bulabildiği sorunları birlikte gösterir; önce hatalar, sonra uyarılar gelir. Bir hata başka hatalara yol açabilir: listenin başındakini düzeltip yeniden denemek çoğu zaman en kısa yoldur.

Tanı kodunun harfi sorunun türünü söyler:

| Harf | Tür | Örnek |
|---|---|---|
| S | söz dizimi: kodun yazılışı | kapanmamış blok, eksik parantez, `eger` |
| T | tip: değerlerin uyumu | metin beklenen yere sayı, `yok` denetimi eksik, eksik `döndür` |
| A | ad: tanımlar | tanımsız ad, gizli ad, aynı adın iki kez tanımlanması |
| D | dosya ve modül | bulunamayan `kullan` yolu, birbirini kullanan modüller |
| U | uyarı | kullanılmayan değer, gereksiz `??`, tam sayı bölmesi |

## Çalışırken çıkan sorunlar: hata ve panik

Derleme başarılı olsa da program çalışırken iki tür sorunla durabilir:

- **`hata: …`**: en dış düzeye kadar `dene` ile iletilmiş bir hata (dosya bulunamadı gibi). Çıkış kodu 1'dir. Altında **hata izi** vardır: hatanın fırlatıldığı satır ve iletildiği her `dene` satırı.
- **`panik: …`**: programcı hatası (dizi sınırı, sıfıra bölme, taşma, `doğrula`, `panik`). Çıkış kodu 101'dir. Paniğin olduğu satır ve fonksiyon içindeyse **çağrı yığını** (hangi fonksiyonun hangisini çağırdığı) gösterilir.

```entobi-panik
fonksiyon ortalama(d: dizi<tam>) -> tam
    döndür d.toplam() / d.uzunluk()
son
fonksiyon rapor(adlar: dizi<metin>, puanlar: dizi<tam>)
    yaz("{adlar.uzunluk()} kişi, ortalama {ortalama(puanlar)}")
son
rapor(["Ali", "Ayşe"], [70, 90])
rapor([], [])
```

## Uyarılar

Uyarı, programın çalışmasını engellemez ama büyük olasılıkla istemediğiniz bir şeyi gösterir. Uyarılar program her çalıştırıldığında yeniden gösterilir.

| Kod | Ne zaman |
|---|---|
| U001 | bir ifadenin değeri hiçbir yerde kullanılmıyor (`x + 1` tek başına bir satırda) |
| U002 | `eşle`de bir kol hiç çalışamaz, çünkü aynı durum ya da değer daha önce ele alındı |
| U003 | `??` gereksiz: sol taraf hiçbir zaman `yok` olamaz |
| U004 | `?.` gereksiz: değer hiçbir zaman `yok` olamaz |
| U005 | bir değişken ya da fonksiyon adı bir çeşit durumunu gölgeliyor |
| U006 | hata döndürebilen bir işlemin sonucu (`Sonuç`) metne çevriliyor; `dene` unutulmuş olabilir |
| U007 | `kullan` ile alınan modül hiç kullanılmıyor (`düzelt` satırı siler) |
| U008 | arayüz yönteminin başındaki `açık` gereksiz |
| U011 | açık olmayan bir tipin üyesindeki `açık` etkisiz |
| U012 | iki tam sayının bölümü ondalık bir yere ya da ondalıklı bir işleme giriyor; kesir önce atılır (`düzelt` `.ondalık()` ekler) |
| U013 | `//` yorum başlatıyor ama Python'daki tam bölme işleci gibi kullanılmış görünüyor |
| U014 | bir kabın ya da yapının içinden alınan kopya değiştiriliyor ama geri yazılmıyor; kaynak değişmez |
| U015 | `genişler` yazılı çeşit `açık` değil; işaret gereksiz |
| U016 | yalnız değer veren bir yerleşiğin sonucu kullanılmıyor (`s.büyükHarf()` tek başına); doğrusu `s = s.büyükHarf()` |
| U017 | bir yerel değişken hiç okunmuyor; bilerek duruyorsa adı `_` ile başlatılır |
| U018 | satır hiç çalışmaz: üstünde `döndür`, `fırlat`, `dur` ya da `devam` var |
| U019 | aynı koşul ikinci kez yazılmış, ya da bir değer kendisiyle karşılaştırılıyor veya kendisine veriliyor |
| U020 | `-5.mutlak()`: eksi, yöntemin sonucuna uygulanır (-5); doğrusu `(-5).mutlak()` |
| U021 | `2 ^ 10`: `^` üs almaz, bit işlemidir; kuvvet `2.üs(10)` ile alınır |
| U022 | `yaz(3,14)`: virgül iki ayrı değer yazar; ondalık sayı `3.14` yazılır |
| U023 | `a + b == 0.3`: ondalık hesap yuvarlanır; `(a + b).yakınMı(0.3)` yazılır |
| U024 | `x == yok` ya da `x != yok` yeniden sınanıyor; sonuç önceki sınamadan belli |

U013'ün yakaladığı tuzak sessiz bir yanlıştır: Python'da `a // 2` bölme işlemidir, Entobi'de `//` yorum başlatır ve satırın kalanı yok sayılır:

```entobi-uyarı
değişken a = 17
değişken yarı = a // 2
yaz(yarı)
```

<!-- çıktıda: 17 -->

Program 8 değil 17 yazdı: `// 2` yorum sayıldı ve `yarı`, `a`nın kendisi oldu. Doğrusu `a / 2`dir.

U006, `dene` unutulduğunda sonucun kendisinin yazıldığını gösterir:

```entobi-uyarı
yaz(dosyaOku("olmayan.txt"))
```

## Otomatik düzeltme: düzelt

Önerisi kesin olan bazı tanılar makineyle uygulanabilir bir düzeltme taşır; örneğin eski `kullan` yazımları, kullanılmayan ya da iki kez yazılmış `kullan` satırı, U012, metindeki düz süslü parantez (S028), Türkçe harfsiz ve yabancı sözcükler (S024, S031). `entobi düzelt dosya.ent` bunları dosyaya ve kullandığı proje dosyalarına uygular, sonra kalan tanıları gösterir. Örneği 2. bölümdedir. `entobi denetle --json` çıktısındaki `duzeltmeler` alanı da aynı düzeltmeleri editörlere bildirir.

## Sık karşılaşılan tanılar

### Türkçe harfsiz ya da büyük harfli anahtar sözcük (S024)

Telefon klavyesi satır başını kendiliğinden büyütür; `Eğer` ve `Son` da aynı iletiyi alır.

```entobi-hata
değişken n = 3
eger n > 2 ise
    yaz("büyük")
son
```

### Başka dilin sözcüğü (S031)

Başka bir dilden geliyorsanız eliniz `if`, `let` ya da `return` yazabilir. Derleyici her birinin Entobi karşılığını söyler:

```entobi-hata
let n = 3
if n > 2
    print(n)
else
    n++
end
```

| Alışkanlık | Entobi |
|---|---|
| `let`, `var`, `int x = 5`, `x := 5` | `değişken x = 5` |
| `const` | `sabit` |
| `if`, `else if` / `elif`, `else` | `eğer … ise`, `yoksa eğer … ise`, `yoksa` |
| `k ? a : b`, `a if k else b` | `eğer k ise a yoksa b son` |
| `while`, `for` | `döngü … iken`, `her x liste içinde` |
| `break`, `continue`, `return` | `dur`, `devam`, `döndür` |
| `def`, `function`, `fn` | `fonksiyon` |
| `class`, `struct`, `enum`, `interface` | `yapı`, `çeşit`, `arayüz` |
| `switch`, `match` | `eşle` |
| `try` … `catch` | işlemin yanına `yakala`, ya da ileten `dene` |
| `}` ya da `end` | `son` |
| `and`, `or`, `not` | `ve`, `veya`, `değil` |
| `x++` | `x += 1` |
| `true`, `false`, `null` | `doğru`, `yanlış`, `yok` |

Bu sözcükler yasak değildir: `değişken end = 5` geçerlidir. Derleyici onlara yalnız program okunamadığında ya da ad tanımsız olduğunda bakar.

### Metinde düz süslü parantez (S028)

Metindeki `{` her zaman metin içi ifade başlatır. Süslü parantezin kendisi `\{` diye yazılır; `düzelt` bunu sizin yerinize yapar.

```entobi-hata
değişken ad = "Ayşe"
yaz("{" + ad + "}")
```

Doğrusu `yaz("\{" + ad + "\}")` ya da kısaca `yaz("\{{ad}\}")`; ikisi de `{Ayşe}` yazar.

### Kapanmamış blok (S013)

```entobi-hata
her i 0..3 içinde
    yaz(i)
```

### Tanımsız ad (A001)

Entobi yazım yanlışlarında en yakın adı, başka dillerden gelen alışkanlıklarda Entobi'deki karşılığını önerir:

```entobi-hata
değişken toplam = 5
yaz(topalm)
print(toplam)
```

### Tip uyuşmazlığı (T002)

```entobi-hata
fonksiyon kdvli(tutar: ondalık) -> ondalık
    döndür tutar * 1.2
son
yaz(kdvli("100"))
```

### Hatayı görmezden gelmek (T084)

Hata döndürebilen bir işlemin hatası sessizce yutulamaz; iletilir (`dene`) ya da ele alınır (`yakala`):

```entobi-hata
dosyaYaz("kayit.txt", "veri")
```

Sonucu bir değişkene koyup hiç okumamak da aynı hatadır:

```entobi-hata
değişken sonuç = dosyaYaz("kayit.txt", "veri")
```

### Açılmamış Sonuç (T067)

`yakala` bir zinciri açmaz. `f().g() yakala …` yazılırsa `g()` yöntemi `Sonuç` üzerinde aranır:

```entobi-hata
değişken uzunluk = dosyaOku("notlar.txt").uzunluk() yakala _ => 0
```

Doğrusu `(dosyaOku("notlar.txt") yakala _ => "").uzunluk()` ya da hata döndürebilen bir fonksiyonun içinde `dene dosyaOku("notlar.txt").uzunluk()`.

### Kapanışta değişkene atama (T026)

```entobi-hata
fonksiyon sayaçYap() -> fonksiyon() -> tam
    değişken n = 0
    döndür fonksiyon() -> tam
        n += 1
        döndür n
    son
son
```

Değişen bir durum için `değiştir öz` yöntemli bir yapı kullanılır:

```entobi
yapı Sayaç
    n: tam = 0
    fonksiyon artır(değiştir öz) -> tam
        öz.n += 1
        döndür öz.n
    son
son
değişken s = Sayaç()
s.artır()
s.artır()
yaz(s.artır())
```

# Ek A. Hızlı başvuru

| Konu | Yazım |
|---|---|
| çalıştır / denetle | `entobi dosya.ent` · `entobi denetle dosya.ent` |
| test / biçim / düzeltme | `entobi sına dosya.ent` · `entobi biçimle dosya.ent --yaz` · `entobi düzelt dosya.ent` |
| değişken, sabit | `değişken ad = "Ayşe"` · `değişken n: tam = 0` · `sabit KDV = 20` |
| tipler | `tam` `ondalık` `mantık` `metin` `dizi<T>` `dizi<T, N>` `dilim<T>` `aygıt<T>` `harita<A, D>` `T?` |
| yazdır, oku | `yaz(a, b)` · `yazBitişik(m)` · `oku() -> metin?` |
| metin içi ifade | `"Merhaba {ad}, {n + 1}"` · süslü parantez: `"\{"` |
| koşul | `eğer k ise … yoksa eğer k2 ise … yoksa … son` |
| döngüler | `her x d içinde … son` · `her i, x d içinde` · `her i 0..10 içinde` (`1..=10` dahil) · `döngü k iken … son` · `döngü … son` |
| döngü denetimi | `dur` · `devam` |
| fonksiyon | `fonksiyon f(a: tam, b: tam = 1) -> tam … döndür a + b son` |
| dizinin parçası | `v.dilim(a, b)` (kopya) · `fonksiyon f(d: dilim<tam>)` ile `f(v[a..b])` (kopyasız) |
| ham bellek | `f(güvensiz "gerekçe" bellek<doğal32>(adres, n))` · `güvensiz fonksiyon g(…)` |
| donanım kaydı | `değişken k = güvensiz "gerekçe" aygıt<SeriKapı>(adres)` · `k.durum.boş` · `k.veri = 65` |
| giriş/çıkış kapısı | `güvensiz "gerekçe" kapıOku8(0x71)` · `kapıYaz8(kapı, değer)` · yalnız `derle --çekirdek` |
| yerinde değiştirme | `fonksiyon f(değiştir d: dizi<tam>)` · `f(değiştir a)` · `fonksiyon y(değiştir öz)` · `her değiştir x d içinde` · `değiştir m = h["a"]` |
| isimsiz fonksiyon | argümanda `d.süz((x) => x > 5)` · uzunu `fonksiyon(x: tam) -> tam döndür x * 2 son` · tipi `fonksiyon(tam) -> tam` |
| dizi | `[1, 2]` · `d[0]` · `d[-1]` · `d.ekle(x)` · `d.uzunluk()` · boş: `değişken d: dizi<metin> = []` |
| harita | `["a": 1]` · `h["b"] = 2` · `h.al("c") ?? 0` · boş: `[:]` |
| yok | `x: metin? = yok` · `eğer x != yok ise` · `x ?? "yedek"` · `m?.alan` |
| mantık | `doğru` `yanlış` · `ve` `veya` `değil` |
| yapı | `yapı Ad … alan: tip … fonksiyon y(öz) … son` · `Ad(1, 2)` · `Ad(alan: 1)` |
| çeşit, eşle | `çeşit Ç … Durum(alan: tip) … son` · `eşle x … Durum(a) => … yoksa => … son` |
| arayüz | `arayüz A … fonksiyon y(öz) -> metin son` · `yapı Y uygula A` |
| genel tip | `fonksiyon f<T>(d: dizi<T>) -> T` · `yapı Yığın<T>` · kısıtlı: `<T: Sıralanabilir ve Anahtar>` |
| hata döndürme | `-> T fırlatır H` · `fırlat H(...)` · `fırlatır Hata` + `fırlat "metin"` |
| hata alma | `dene f()` · `f() yakala h => yedek` · çok kollu `yakala h … Durum(_) => … yoksa => … son` · `eşle f() … Tamam(v) => … Hatalı(h) => … son` |
| hata sarma | `çeşit H uygula HataTürü … sarar Alt(h: AltHata) …` |
| panik | `panik("neden")` · `doğrula(koşul, "mesaj")` |
| modül | `kullan "klasör/dosya"` · `kullan standart/json` · `kullan "x" olarak y` · `açık fonksiyon …` |
| yorum | `// satır` · `/* çok satırlı */` |
| test | `fonksiyon sınaBirŞey() … doğrula(…) son` · `entobi sına dosya.ent` |
| çıkış kodları | 0 başarılı · 1 derleme hatası ya da iletilen hata · 2 yanlış komut · 101 panik · `çık(n)` |

# Ek B. Ortam değişkenleri ve dosyalar

<!-- kapsam: ortam -->

**Ortam değişkeni**, bir programa komut satırının dışından verilen ayardır. Terminalde komutun önüne `AD=değer` yazılarak o komut için verilir: `NO_COLOR=1 entobi program.ent`.

| Değişken | Etkisi |
|---|---|
| `NO_COLOR` | herhangi bir değer verilirse tanılar renksiz yazılır. Renk zaten yalnız tanılar terminale yazılırken kullanılır; dosyaya ya da başka bir programa yönlendirilen çıktı renksizdir |
| `ENTOBI_KAYIT` | herhangi bir değer verilirse derleyicinin `Kaydedilebilir` tipler için yazdığı çevirme kodu hata akışına (stderr) yazılır |
| `ENTOBI_ISTATISTIK` | herhangi bir değer verilirse program bitince süre, çöp toplama, ayırma ve kopya istatistiği hata akışına (stderr) yazılır |
| `ENTOBI_GC_STRES` | geliştiriciler için: çöp toplayıcıyı neredeyse her bellek ayırmada çalıştırır; program çok yavaşlar. Entobi'nin bellek kodunda hata aramak için kullanılır |
| `HOME` | ev klasörü; etkileşimli kabuğun geçmişi `$HOME/.entobi_gecmisi` dosyasında tutulur |

**Çöp toplama**, programın artık kullanmadığı değerlerin belleğini kendiliğinden geri alma işidir; Entobi bunu sizin yerinize yapar. İstatistik satırı programın ne kadar sürdüğünü ve bu işin kaç kez yapıldığını gösterir:

```entobi-dosya yogun.ent
değişken parçalar: dizi<metin> = []
her i 0..20000 içinde
    parçalar.ekle("öğe {i}")
son
yaz(parçalar.uzunluk())
```

```kabuk
$ ENTOBI_ISTATISTIK=1 entobi yogun.ent > /dev/null
$ ENTOBI_ISTATISTIK=1 ENTOBI_GC_STRES=1 entobi yogun.ent > /dev/null
```

Süreler makineye göre değişir. Komutlardaki `> /dev/null` programın kendi çıktısını gizler; böylece yalnız istatistik satırı görünür.

Entobi'nin kullandığı dosyalar:

| Dosya | Ne |
|---|---|
| `*.ent` | Entobi kaynak dosyaları (UTF-8 metin) |
| `entobi.paket` | bulunduğu klasörü proje kökü yapar; `kullan "yol"` buna göre çözülür. İçeriği bugün kullanılmaz |
| `~/.entobi_gecmisi` | etkileşimli kabuğun girdi geçmişi |

Editör desteği: depodaki `editor/vscode/` klasöründe VS Code eklentisi vardır; kurulumu o klasörün BENIOKU dosyasındadır. Yazarken hataları gösterir ve düzeltir, adları tamamlar, fonksiyonun açıklamasını ve parametrelerini gösterir, tanıma gider, bir adı kullanıldığı her yerde değiştirir. Bunları derleyicinin içindeki dil sunucusundan (`entobi sunucu`) alır; LSP bilen başka düzenleyiciler de aynı komutla bağlanır.

<!-- kapsam-son -->

# Ek C. Bilinen sınırlar (0.4.2)

Entobi gelişmekte olan bir dil. Bu sürümde bilinen ve dikkat edilmesi gereken noktalar:

- **Metinden sayıya çevirme gevşek**: `"1_000".tam()` 1000, `"+5".tam()` 5 verir. Girdiyi sıkı denetlemeniz gerekiyorsa çevirmeden önce kendiniz denetleyin.
- **Kapanışlar dıştaki değişkene atama yapamaz** (T026); değişen durum için yapı ya da dizi kullanın.
- **`zaman` kalıbında bitişik yazım**: `biçimle` kalıbı sözcük sözcük okunduğu için `"yyyy-aa-ggTss:dd:sn"` gibi bitişik bir kalıp beklendiği gibi çalışmaz; ISO biçimi için `iso()` kullanın.
- **Biçimleyici ve yorumlar**: `entobi biçimle`, `eşle` kollarının altındaki yorum satırlarını bir düzey sola alabilir.
- **Görevler**: başlatılan görev iptal edilemez ve süre sınırı konamaz; görev genel `Hata` döndürüyorsa başlatılamaz (tipli hata kullanın); web sunucusu istekleri hâlâ sırayla işler.
- **Web sunucusu**: yalnız bu bilgisayardan erişilir; HTTPS ve dosya yükleme yok. Dışarıdaki adreslere istek göndermek için `standart/istek` kullanılır (HTTPS dahil).
- **Şifreleme**: `standart/şifre` ve güvenli bağlantı bağımsız bir uzmanca incelenmedi; sızması ağır sonuç doğuracak gizli verilerde kullanmayın.
- **Web modülünün iç katmanı**: `ağ…` fonksiyonlarına `web` dışından erişilmeye çalışılırsa çıkan tanı (T053) yanıltıcıdır.

# Ek D. Bu kılavuz hakkında

Bu kılavuz Entobi deposundaki `belgeler/kilavuz/KILAVUZ.md` dosyasından `belgeler/kilavuz/uret.py` betiğiyle üretildi. Betik her örneği Entobi {{surum}} ile çalıştırır ve çıktısını olduğu gibi kılavuza koyar; bir örnek beklenmeyen sonuç verirse (hata göstermesi gereken örnek derlenirse, çalışması gereken örnek hata verirse, çıkış kodu beklenenden farklıysa) üretim durur. Bu baskıda {{entobi_ornek}} program ve {{kabuk_ornek}} terminal komutu koşuldu.

Kapsam denetimi: betik Entobi'nin kaynak kodundan yerleşik fonksiyonların, anahtar sözcüklerin, terminal komutlarının, ortam değişkenlerinin ve standart modüllerin dışa açık adlarının listesini çıkarır ve her birinin kılavuzda geçtiğini denetler. Bu baskının sonucu: {{kapsam}}.

Bilerek dışarıda bırakılanlar: {{birakilan}}.

Kılavuz yeniden üretilirken depo kökünde şu komut çalıştırılır:

```kalıp
python3 belgeler/kilavuz/uret.py
```
