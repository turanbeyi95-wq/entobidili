# Sürümler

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
