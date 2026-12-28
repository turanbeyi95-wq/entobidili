# Sürümler

## 0.4.2

**Windows'ta istenmeyen silmeyi düzeltir.** Windows'ta `standart/dosya` kullanıyorsanız yükseltin: `dosya.ağacıSil("C:/")` ve `dosya.ağacıSil("deneme\..")` programın çalıştığı
klasörü boşaltıyordu. Ayrıca Windows'ta `entobi derle` artık `.exe` üretir, bir program başka bir programı çalıştırabilir ve hata iletileri yalnız yanlışın olduğu satırı gösterir.

**Windows programı (yeni, deneme):**

- Windows'ta `entobi derle merhaba.ent` artık `merhaba.exe` üretir; önceki sürümler orada da Linux programı üretiyordu. Linux programı isteyen `--hedef x86-64` yazar. Linux'ta aynı dosyayı
  `entobi derle --hedef windows` verir. Çıkan tek dosya Entobi kurmayı gerektirmez; dosya, görev, web sunucusu ve internet istekleri Linux'takiyle aynıdır.
- Sınırı: 64 bit Windows 10'da denendi. Windows 11'de, Defender ve SmartScreen ile denenmedi; dosya imzalı değildir, Windows açılışta uyarabilir.

Dil:

- **Daha kısa yazım:** başka modülün çeşidinde, tipin belli olduğu yerde durumun yalnız adı yeter: `json.Değer.Nesne(["kod": json.Değer.Metin(k)])` yerine
  `Nesne(["kod": Metin(k)])`, `eşle` kolunda `Sayı(x) =>`. Tip belli değilse eskisi gibi uzun yazılır. Var olan programlar aynen çalışır.

Kütüphane:

- **`standart/program`:** başka bir programı çalıştırır, girdisini verir, yazdıklarını alır: `dene program.çalıştır("git", ["log", "-5"])`. Araya kabuk girmez, argümanlar yazıldığı gibi gider.
  Başarısız biten program hatadır. Süre ve çıktı sınırı verilebilir; süresi dolan program, başlattıklarıyla durdurulur. `program.ortam("PATH")` ortam değişkenini verir. Linux'ta ve Windows'ta.

Hata iletileri:

- **Bir yanlış, bir ileti:** başlığı hatalı `eğer`, `döngü`, `her`, `eşle`, `fonksiyon` ya da `yapı`, kendi `son`unu "fazladan" gösteriyor, doğru satırlarda da hata çıkarıyordu.
  Tek satırı bozulan programların yarısından çoğunda (%54) böyle sahte hatalar vardı; artık hata yalnız yanlışın olduğu satırdadır.
- Unutulan `eğer` ve `döngü` söylenir ve düzenleyicide tek tıkla eklenir: `x > 3 ise`, `yoksa x > 3 ise`, `sayı < 10 iken`, `yaz(x > 3 ise "a" yoksa "b" son)`.
- `Yaz "Merhaba"`, `Print("a")`, `Değilse`: baş harfi büyük yazılan sözcükte de doğru karşılık önerilir.
- `d.boy()`, `d.adet()`: `uzunluk` önerilir.
- `oku("Adınız: ")`: ileti, sorunun ayrı yazılacağını yazanın kendi satırıyla gösterir (`yazBitişik("Adınız: ")`, altında `sabit cevap = oku()`); `entobi düzelt` ve düzenleyici uygular.
- Bulunamayan ad kullanılan iki modülde birden varsa ikisi de gösterilir; `entobi düzelt` ilk bulduğunu yazıyordu, artık seçimi size bırakır.
- `döngü doğru iken … son` sonsuz `döngü` sayılır: içinden değer döndüren fonksiyonda, hiç varılmayacak son satıra `döndür` istenmez.

Düzeltilenler:

- **Windows'ta istenmeyen silme (önemli):** `dosya.ağacıSil` klasör adı yazılmamış yolu ("..", "/") geri çevirir; Windows'ta `C:`, `C:/` ve `deneme\..` bu denetimden geçiyor,
  programın çalıştığı klasördeki her şey siliniyordu. Artık onlar da geri çevrilir, hiçbir şey silinmez. 0.3.0, 0.4.0 ve 0.4.1'in Windows sürümlerinde vardır; Linux etkilenmez.
- **Windows'ta yollar:** `dosya.ad`, `üst`, `uzantı` ve `birleştir` artık `\` ile sürücüyü de tanır (`C:\a\b.txt` → `b.txt`). 260 harften uzun yolda `dosya.taşı` çalışır. Klasöre giden bağlantıyı
  `dosya.sil` siler. "İzin yok" yerine asıl neden söylenir (klasörün üzerine dosya taşımak, sonu `/` ile biten yol).

- **Sessizce yanlış değer:** `yaz(a ?? k.d, k.ekle(3))` gibi, argümanı `??` ya da `h.al(k)`, `d.ilk()`, `d.sonuncu()` ile gelen bir dizi, harita ya da yapı olan ve sonraki
  argümanı aynı kabı değiştiren çağrıda, önceki argüman sonraki değişikliği de gösteriyordu. `entobi derle` ile üretilen programda bu yanlış yoktu.

- **Programda yazanın klasörü:** başka dosyayı `kullan`an programda o dosyanın tam yolu (`/home/ad/…`, `C:\Users\Ad\…`) hata iletilerinde görünüyor, `entobi derle` ile üretilen
  programın içine de giriyordu. Yol artık ana dosyanın yazıldığı yola göredir (`moduller/para.ent`); aynı kaynak her klasörde aynı dosyayı verir.

- **Fazladan satır:** hata verebilen fonksiyon değer olarak verilip (`web.sunucuBaşlat(kapı, karşıla)` gibi) içinde panik olunca, çağrı yığınında aynı fonksiyon bir kez daha,
  olmayan bir satırla (`karşıla (yanki.ent:0)`) görünüyordu.

- **Windows'ta süresi dolan okuma:** `bağlantı.oku` süresi dolduktan sonra güvenle yinelenebilir; Windows'un kendi süre ölçümü bağlantıyı belirsiz bir durumda bırakabiliyordu.

- **Windows'ta üretilen Linux programı:** `entobi derle` Windows'ta koşulunca program Linux'un hata kodlarını Windows'unkiler sanıyordu: "izin yok", "zaten var" gibi dosya
  hataları yanlış türle geliyordu (`DosyaHatası`). Dosya kullanan programı Windows'ta Linux için derlediyseniz yeniden derleyin.

Güvenlik:

- **Adresi değişen program:** `entobi derle` ile üretilen program her açılışta belleğin başka bir yerine yüklenir (ASLR; Linux, x86-64 ve arm64). Önceden adres hep aynıydı; bellek hatası
  arayan saldırganın işini kolaylaştırıyordu. Programın hızı değişmez. Yararlanmak için programı yeniden derlemek yeter.

Yerel derleme:

- Tam sayı dizilerinde `toplam()` hızlandı: `tam` 2,3, `bayt` 3, `tam32` 3,8 kat.
- `eşle` ve çeşitler hızlandı: çok kollu `eşle` kolları tek tek denemez, ikiye bölerek arar (metin kollarında da); `Artı` gibi alansız durumların kopyası ve bırakılması işlev çağırmaz.
  57 durumlu bir çeşitle çalışan program (Entobi ile yazılmış bir sözcükleyici) 2,1 kat hızlandı.

## 0.4.1

**İki önemli düzeltme: derlenen programda yanlış değer ve web sunucusunun günlüğü.** İkisinden birini kullanıyorsanız yükseltin. Ayrıca telefon ve Raspberry Pi işlemcisi için derleme, küme ve daha hızlı tablolar geldi.

Yerel derleme:

- **Raspberry Pi ve telefon işlemcisi:** `entobi derle --hedef arm64 program.ent`, 64 bit ARM işlemcili Linux için program üretir. Kendi bilgisayarınızda derlenir, başka araç gerekmez. Android telefonun komut satırında denendi; telefon uygulaması üretmez.
- **Sabit tablolar:** fonksiyonun içindeki `sabit t = [1, 2, …]` (sayı ya da mantık) artık her çağrıda yeniden kurulmaz, programın içinde bir kez durur; `t[x & 0xff]` gibi sığdığı kanıtlı sıralarda sınır denetimi kalkar. `entobi dosya.ent` ile çalıştırırken de geçerlidir.
- **Her 64 bit bilgisayar:** ondalık yuvarlayan (`taban`, `tavan`, `tam`, `yuvarla`) derlenmiş program, SSE4.1 komutları olmayan eski işlemcilerde (ilk Core 2 Duo'lar gibi) iletisiz kapanıyordu; artık x86-64 olan her işlemcide çalışır. `taban` ve `tavan` yeni işlemcilerde de 2 kat hızlı.
- **Veritabanı ve sıkıştırma:** denetim toplamı (`özet.crc32`) 2,4 kat hızlı.

Dil:

- **Harfin sayısı `'a'`:** bayt ve harf kodu okuyan programda `c >= 48` yerine `c >= '0'` yazılır. Konduğu yerin sayı tipini alır. Metin değildir: sayı beklenmeyen yerde (`yaz('a')`) hata verir ve `"a"` önerir.
- **Küme:** `küme([1, 2, 3])`, `Küme<metin>`. Her öğe bir kez bulunur; `ekle` öğenin yeni olup olmadığını söyler. `birleşim`, `kesişim`, `fark`, `altKümeMi`. Ekleme sırasını korur.
- `sabit a: dizi<bayt> = çevir([1, 2])`: genel fonksiyona yazılı sayılarla verilen dizi, beklenen dar sayı tipini alır.

Düzeltilenler:

- **Yerel derlemede yanlış değer:** `sabit k = bul(n) ?? panik("yok")` gibi, `??` işlecinin sağında `panik(…)` olan ifade `entobi derle` ile üretilen programda yanlış değer veriyor ya da programı çökertiyordu (metin, dizi, yapı ve ondalık değerlerde). `entobi dosya.ent` ile çalıştırmak etkilenmiyordu. 0.4.0 ve öncesinde derlediğiniz programda bu kalıp varsa yeniden derleyin.
- **Web sunucusunun günlüğü (güvenlik):** adresteki satır sonu ve uçbirim komutları ekrana olduğu gibi yazılıyordu; istek gönderen, günlüğe sahte satır ekleyebiliyordu. Artık `\x0a` gibi görünür yazılır, her istek tek satırdır.
- `ondalık` dizide `sırala()`: `SayıDeğil` (örneğin `0.0 / 0.0`) artık hep en sondadır; eskiden nasıl üretildiğine göre başa da düşebiliyordu.
- "Bu değişken bir kopyadır" uyarısı (U014), kopya onu başka yere yazan bir fonksiyona verildiğinde (`tablo.koy(değiştir vt, k, ürün)`) artık çıkmaz.
- `entobi sına`: çok alanlı yapılarda "hepsi boş" gibi girdiler de denenir; bazı bozuk sözler eskiden "1000 girdide denendi" diye geçiyordu.
- `entobi biçimle --denetle dosya.ent`: seçenek dosya adından önce de yazılabilir.
- Yol gösteren iletiler: en dış düzeydeki kopyasız değeri fonksiyonda kullanmak, `yakala` kollarında `yoksa h =>` ve `h =>`, `x.yuvarla(1)`, `harf(…)`, `chr(…)`, `ord(…)`, `set`. Ayrıca `kullan standart/küme`, `?? (döndür)`, `a == değil b`, tek satırlık `yoksa eğer` zincirinde fazladan `son`, `yakala` kolunda hatanın türünü adlandırmak ve yakıştırılan Türkçe yöntem adları (`sonSil`, `herhangiMi`, `filtrele`, `ayır`…).

## 0.4.0

**Para, ölçü birimleri, matematik ve sözleşme dile girdi; düzenleyici artık adları tamamlıyor.** Bazı yanlışlar eskiden sessizce geçerdi, artık hata verir: "Artık hata olanlar" bölümüne bakın.

Dil:

- `tam` ile `ondalık` karşılaştırması artık kesindir: `9007199254740993 == 9007199254740992.0` → `yanlış` (eskiden `doğru`).
- Bir `tam`, `ondalık` yere yazılırken değeri değişecekse (2^53'ten büyük bazı sayılar) program panikle durur; eskiden son basamaklar sessizce değişirdi. En yakını yeterliyse: `n.ondalık()`.
- `toplam()` artık gerçek toplama en yakın sayıyı verir: on tane `0.1` → `1.0` (eskiden `0.9999999999999999`). Öğelerin sırası sonucu değiştirmez; `tam` dizide ara toplam taşsa da sonuç sığıyorsa verilir.
- Sayı dizilerinde `ortalama()`, `enBüyük()`, `enKüçük()`: `[80, 95].ortalama()` → `87.5`.
- `Sayı` kısıtı: `fonksiyon f<T: Sayı>(d: dizi<T>)` hem tam hem ondalık diziyle çalışır; içinde `x.ondalık()`, `d.ortalama()` yazılabilir.
- **Sözleşme:** fonksiyonun ilk satırlarında `ister kişi > 0` ve `sağlar sonuç.toplam() == toplam`. `ister` her çağrıda denetlenir; `entobi sına` sözleşmeli fonksiyonu test yazmadan 1000 girdiyle dener, tutmayan sözü en küçük örneğiyle gösterir. Olası girdisi az olan fonksiyonda (`bayt`, `mantık`) hepsini dener. `standart/matematik` ve `standart/zaman` sözleriyle yazıldı: `entobi sına standart/matematik`.
- **Kesin para:** `12.50<TL>`, tip `para`. Toplama ve adetle çarpma kuruşu kuruşuna doğrudur; yuvarlama yalnız yazdığınız yerdedir (`tutar.çarp(0.2)`), `100<TL>.paylaştır(3)` kuruş yitirmez. JSON, CSV ve veritabanında saklanır. `türkçe.tutarYazıyla(12.50<TL>)` → `on iki lira elli kuruş`.
- Dosyanın ilk satırına dil sürümü yazılabilir: `entobi 1`. Yazılmazsa 1 sayılır; dil ileride değişse de bugünkü programlar aynı anlama gelir. Yeni sürümle yazılmış dosyayı eski derleyici tek, anlaşılır iletiyle geri çevirir (S039).
- `türkçe.harfleriBirleştir(m)`: macOS dosya adlarında ve PDF'ten kopyalanan metinde iki parça gelen `ç`, `ğ`, `ş` tek harf olur; `==` doğru çalışır.
- **Ölçü birimleri:** `9.81<m/sn2>`, `ondalık<km/saat>`, `x.çevir<m/sn>()`. Metreyle saniye toplanmaz, kilometre metre yerine geçmez: derlenmez. Çalışırken bedeli yoktur.
- `x.yakınMı(y)`: ondalık hesabı karşılaştırmanın doğru yolu. `a + b == 0.3` yazımı uyarılır (U023).
- Yeni modül `standart/matematik`: `ebob`, `ekok`, `asalMı`, `asalÇarpanlar`, `faktöriyel`, `permütasyon`, `kombinasyon`, `tamKarekök`, `üsKalan`, `ortanca`, `varyans`, `standartSapma`, `örneklemSapması`, `hipotenüs`, `radyan`, `derece`; `üstel`, `log2`, `log10`, `küpkök`, `arcsin`, `arccos`, `arctan` ve bir noktanın yönünü veren `açı(x, y)`. Sonuçlar gerçek değere en yakın ondalıktır.
- Yeni modül `standart/sayısal`: kök bulma, integral, diferansiyel denklem. İstenen hassasiyete ulaşılamıyorsa sayı değil hata verir.
- Yeni modül `standart/matris`: denklem takımı çözme, matris çarpımı, belirteç, ters, eğri uydurma, özdeğer. Denklem çözümünde yanılma en büyük öğenin son basamağı kadardır; tersi olmayan matris anlamsız sayı değil hata verir.
- **`yok` denetimi akışı izler:** `eğer x == yok ise x = 0 son` satırından sonra `x` `tam`dır; `eğer k.ad != yok ise` içinde `k.ad`, `d[i]` için de. Gereksiz `?? 0` yazmak gerekmez.
- `sabit i = m.bul("=") ?? döndür yok`: `??`nin sağına `döndür`, `fırlat`, `dur`, `devam` yazılabilir.
- Aynı tip parametresine `T` ve `T?` verilebilir: `seç(k, "a", belkiMetin)`.

Şüpheli koda uyarı (program yine çalışır):

- Sonucu unutulan çağrı (`s.büyükHarf()`), hiç okunmayan değişken, hiç çalışmayan satır, iki kez yazılmış koşul ya da kalıp, `x = x`, `x == x`.
- Sık yanılmalar: `2 ^ 10` (kuvvet değil), `-5.mutlak()` (-5 verir), `yaz(3,14)` (iki sayı yazar).

Hata iletileri:

- Ayrılmış sözcük ad olarak yazılınca (`fonksiyon uygula()`) yalnız o hata söylenir; ardından gelen ilgisiz hatalar kalktı.

Artık hata olanlar:

- Harita yazımında aynı anahtar iki kez: `["a": 1, "a": 2]`.
- Fonksiyonların da değiştirdiği küresel, sınandıktan sonra araya çağrı girerse yeniden sınanır. Eskiden sınama anındaki kopya okunuyordu: çağrının yaptığı değişiklik görülmüyordu.
- Varsayılan parametre değerinde ve sözleşmede `döndür`, `fırlat` (S041); eskiden çağıran fonksiyonu bitiriyordu.
- Kaynakta görünmez yön karakteri; adda Latin harfle aynı görünen Kiril ya da Yunan harfi.

Düzenleyici:

- **Dil sunucusu:** `entobi sunucu`. VS Code'da ad tamamlama, açıklama, parametreler, tanıma gitme, kullanıldığı yerler, projenin bütün dosyalarında ad değiştirme. LSP bilen başka düzenleyiciler de bağlanabilir. Ad değiştirme, sonuç derlenmeyecekse ya da bir ad başka bir şeyi gösterir olacaksa yapılmaz, nedeni söylenir.
- VS Code eklentisi tek dosyayla kurulur: paketteki `entobi-vscode.vsix`. Eski belgedeki klasör kopyalama yolu, daha önce kullanılmış VS Code'da işe yaramıyordu.

Belgeler:

- `belgeler/DILBILGISI.md`: Entobi'nin yazılı dilbilgisi. Derleyiciyle birebir aynı olduğu yüz binlerce programla sınanır.

Hız:

- `entobi derle`: yalnız okunan yerel (`sabit y = tablo[k].alan`, `sabit y = tablo.al(k)`) artık kopyalanmaz, kaynağından okunur. Sonuç değişmez; büyük değer okuyan döngüler hızlanır.
- `entobi derle`: dizi üzerinde sayaçla dönen döngüler (matris, ızgara, sayı işleme) 3–4 kat hızlandı. Sınır ve taşma denetimleri sürüyor; döngüden önce bir kez yapılıyor. `her i 1..=n` ve `döngü i < n iken` de buna girer.
- `entobi derle`: aynı öğeye art arda erişim (`d[i] = d[i] + 1`, `c[i].x`, `c[i].y`) sınırı bir kez denetler; böyle kod %5–25 hızlandı.
- `entobi derle`: `dizi<mantık>` öğe başına 8 yerine 1 bayt tutar; asal sayı eleği gibi programlar 2,5 kat hızlandı.
- `entobi derle`: döngü içinde çağrılan küçük fonksiyon ve yöntemlerin (`v.topla(w)`, `ızgara.al(i, j)`) çağrı bedeli kalktı; böyle döngüler 1,5–2,5 kat hızlandı. Hata satırı ve çağrı yığını aynı.

Düzeltilenler:

- Derleyici şu yanlış programlarda hata iletisi vermek yerine çöküyordu: çeşitte iki kez yazılan durum adı, `d.süz()` ve `d.herBiri()` gibi fonksiyonsuz çağrı, `x.bitDöndürSola()`.
- `sabit z: tam? = 3`, `eğer z != yok ise` içinde değiştirilebiliyordu.
- `döngü`den bir ifadenin içindeki `dur` ile çıkan fonksiyonda eksik `döndür` söylenmiyor, geçersiz değer dönebiliyordu.
- `a?.f(b())`: `b`, `a`yı `yok` yaparsa program çöküyordu.
- Çok bileşik birim çevrimleri (`1/MeV2/saat/keV2` → `1/J2/mJ2/msn`) sessizce yanlış sonuç verebiliyordu.
- `entobi derle`: aynı fonksiyonda `dilim` öğesine `+=` ile yazıldıktan sonra okunan eksi sıra (`b[-1]`) yanlışlıkla panik verebiliyordu.
- İç içe metin içi ifade satıra bölününce (`"a{f("b{(` … `)}")}"`) geçerli program reddediliyordu.
- `yapı A yerleşim: tam`: `yerleşim` adlı alan, yapı adıyla aynı satırdaysa özel sözcük sanılıyordu.

## 0.3.0

**Windows 10 ve 11 için ilk sürüm.** Programlar Linux'takiyle aynı çalışır; `entobi derle` şimdilik yalnız Linux programı üretir.

Dil:

- Kısa isimsiz fonksiyon: `sayılar.süz((x) => x > 5)`, `ürünler.sırala((a, b) => a.fiyat < b.fiyat)`. Uzun biçim aynen geçerlidir.
- Dizilerde `varMı(f)` (biri bile uyuyor mu) ve `hepsiMi(f)` (hepsi uyuyor mu).
- Çağrıda fonksiyon tipi yazılabilir: `f<fonksiyon(dizi<tam>) -> tam>(…)`.

Yeni başlayana doğru öneri:

- `yaz "Kaldı"` → "değer ayraç içinde yazılır: `yaz("Kaldı")`". `entobi düzelt` kendisi düzeltir.
- `baskı("Merhaba")`, `Söyle(…)` → `yaz(…)`; `giriş(…)` → `oku()`.
- Başka dillerden kalan yöntem adları: `push` → `ekle`, `filter` → `süz`, `map` → `dönüştür`, `any` → `varMı`…

Araçlar:

- `entobi biçimle` satır içindeki boşlukları da düzeltir: `x=1+2` → `x = 1 + 2`.
- VS Code eklentisindeki eski kalıplar düzeltildi.

Bilinmesi gereken: `entobi biçimle --denetle` 0.2.0'da geçen bir dosyada artık boşluk farkı bulabilir; `entobi biçimle dosya.ent --yaz` düzeltir.

## 0.2.0

İlk açık sürüm (Linux).
