# Öteki dillerin hatalarından dersler

<!-- sinav/deney/dil_dersleri.py üretir; elle değiştirilmez. -->

Yaygın dillerde yaşanmış 61 hata ve aynı kodun Entobi'de yaptığı. Her satırın programı koşularak denetlenir.

## Sayılar

| Hata | Nerede | Entobi'de |
|---|---|---|
| Taşan tam sayı sessizce eksiye döner | Java, Go, C#; C'de tanımsız davranış; Rust'ın yayın derlemesi. Ariane 5 (1996) sığmayan sayının çevrilmesiyle kaybedildi | durur, iki sayıyı ve sınırı yazar |
| Ortayı `(a + b) / 2` ile bulmak taşar | Java'nın ikili araması dokuz yıl bu hatayla yayımlandı (2006'da bulundu) | durur |
| En küçük sayının mutlak değeri eksi çıkar | Java, C, Go | durur |
| Ondalık, tama çevrilirken sessizce kesilir ya da çöp olur | C'de sığmayan çevirme tanımsızdır | kendiliğinden çevrilmez; sığmayan durur |
| Büyük kimlik numarası ondalığa dönünce son haneleri değişir | JavaScript (her sayı ondalıktır), JSON okuyucular | karşılaştırma kesindir; saklarken kayıp varsa durur |
| `0.1`i on kez toplamak 1 etmez; hata birikir | Bütün diller. Patriot füze savunması (1991) biriken saat hatası yüzünden hedefi kaçırdı | `toplam()` gerçek toplama en yakın sayıyı verir |
| Aynı işlem başka makinede son basamakta farklı çıkar | C kütüphanesine dayanan diller | `sin`, `log`, `üs` her makinede aynı ve gerçek değere en yakın |
| `7 / 2` kesirli beklenen yerde 3 olur | C, Java, Go, Python 2 | uyarı |
| Eksi sayının kalanı eksi çıkar, dizi sırası bozulur | C, Java, Go, JavaScript, Rust | kalan bölenin işaretini taşır |
| Küçük tipe sığmayan sayı kırpılır | C, Java, Go | derlenmez; değişkense durur |
| İşaretsiz sayı sıfırın altına inince dev sayı olur | C, Go | durur |
| İşaretli ile işaretsiz karşılaştırınca `-1 < 1` yanlış çıkar | C, C++ | gerçek değerler karşılaştırılır |
| Başındaki sıfır sayıyı sekizlik yapar (`010` = 8) | C, Java, eski JavaScript | 10'dur |
| `0.1 + 0.2 == 0.3` yanlış çıkar | Bütün diller | uyarı, `yakınMı` önerilir |
| Tersi olmayan matrisin tersi sorulunca hata yerine 10^15 büyüklüğünde sayılar gelir | NumPy ve LAPACK kullanan kütüphaneler (`1..9` matrisi) | `Tekil` hatası |
| Tam sayılı matrisin belirteci `-2.0000000000000004` çıkar | NumPy, MATLAB | tam sayılı matriste kesin |
| Boyu uymayan iki dizi çıkarılınca sessizce tabloya dönüşür | NumPy (`(n,)` ile `(n, 1)`) | durur, iki boy da yazılır |
| Dar tepeyi görmeyen integral 0 verir, hata tahmini de 0 çıkar | SciPy `quad`: ortası 100'de olan çan eğrisinin -∞ … ∞ integrali | bulur; ulaşamadığı hassasiyette hata verir |
| Kutup kök sanılır: `1/x` 0'da sıfırmış gibi bulunur | İşaret değişimine bakan kök bulucular | `Kutup` hatası |
| Metreyle ayak, saatle saniye karışır | Bütün yaygın diller. Mars Climate Orbiter (1999) iki ekip ayrı birim kullandığı için kaybedildi | birim tiptedir, karışan derlenmez |
| Açı derece verilir, `sin` radyan bekler | Bütün diller | derlenmez, çevirme önerilir |
| `2 ^ 10` kuvvet sanılır, 8 çıkar | C, Java, Python, Go, Rust | uyarı, `2.üs(10)` önerilir |
| `-5.mutlak()` eksi 5 verir | Rust, Kotlin, Ruby'de öncelik farkları | uyarı |
| Kuruş hesabı ondalıkla şaşar: 1,30 liranın %35'i | Ondalıkla para tutan her dil | kesin `para` tipi; yuvarlama yazılmadan derlenmez |
| 100 lira üçe bölününce bir kuruş yiter | Ondalıkla ya da yuvarlayarak bölen her program | `paylaştır`: toplam hep aynı kalır |
| Virgüllü yazılan ondalık iki sayı olur | Virgül kullanan ülkelerde her dil | uyarı ya da nokta öneren hata |

## Karşılaştırma ve koşul

| Hata | Nerede | Entobi'de |
|---|---|---|
| `if (x = 5)` atama yapar | C, C++, JavaScript, PHP | derlenmez |
| `"1" == 1` doğru, `"1" + 1` = 11, `"5" - 2` = 3 | JavaScript, PHP | metinle sayı karşılaştırılmaz, çıkarılmaz; `+` metne ekler |
| Boş dizi, 0 ve boş metin 'yanlış' sayılır | Python, JavaScript, C; hangisinin sayıldığı dile göre değişir | koşul yalnız `mantık` alır |
| `1 < x < 3` her zaman doğru çıkar | C, JavaScript | derlenmez, `ve` önerilir |
| `x & 1 == 0` beklenmedik sırada hesaplanır | C, Java, JavaScript | bit işlemi karşılaştırmadan önce gelir |
| Metinler `==` ile karşılaştırılınca adresleri karşılaştırılır | Java | içerik karşılaştırılır |
| Aynı koşul iki kez yazılır, ikinci kol ölüdür | Kopyala yapıştır, her dil | uyarı |
| `switch`te unutulan `break` alttaki kola düşer | C, Java, JavaScript | kol kendiliğinden biter |
| Yeni durum eklenir, bir `switch` unutulur | C, Go, Java | derlenmez, eksik durum adıyla yazılır |

## Değişken, dizi, harita

| Hata | Nerede | Entobi'de |
|---|---|---|
| Boş değere erişim | C, Java, C#, Go. Bulan kişi (Hoare, 2009) 'milyar dolarlık hata' dedi | olmayabilen değer (`T?`) denetlenmeden kullanılamaz |
| Boş olmadığı sınanan değer, araya giren çağrıda boşalır | TypeScript denetimi geçirir, program çöker | çağrıdan sonra yeniden sınanması istenir; hata, bilginin yitirildiği satırı gösterir |
| İlk değeri verilmeyen değişken çöp taşır | C, C++ | ilk değer zorunlu |
| Dizi sınırının dışı okunur | C, C++. Heartbleed (2014) böyle sızdırdı | durur |
| Kopya sanılan dizi aynı dizidir | Python, JavaScript, Java, Go dilimleri | dizi, harita, yapı değerdir |
| Varsayılan argümandaki liste çağrılar arasında birikir | Python | her çağrıda yenidir |
| Dolaşırken silmek öğe atlatır ya da programı bozar | Python, C++, Java | döngü başladığı andaki diziyi dolaşır |
| Döngüde kurulan fonksiyonlar hep son değeri görür | Python, eski JavaScript, 1.22'den önce Go | her tur kendi değerini taşır |
| `const` dizinin içi değişebilir | JavaScript, Java `final` | `sabit`in içi de sabittir |
| Yanlış yazılan alan adı sessizce yeni alan açar | Python, JavaScript, PHP | derlenmez, yakın ad önerilir |
| İçteki aynı adlı değişken dıştakini gizler, değer boşa gider | Go `:=`, C, Java | okunmayan değişkene uyarı |
| Haritada yinelenen anahtarın ilk değeri kaybolur | Python, JavaScript, PHP | derlenmez |
| Harita her koşuda başka sırayla dolaşılır | Go, eski Python, C++ | ekleme sırası korunur |
| Sayılar metin gibi sıralanır: 1, 10, 9 | JavaScript | sayı sayı gibi sıralanır |

## Akış ve hatalar

| Hata | Nerede | Entobi'de |
|---|---|---|
| Hata dönüş değeri okunmaz, program bozuk sürer | C, Go | derlenmez; bilerek yok saymak da yazılır |
| Yeni değer veren yöntemin sonucu unutulur | Python, Java, JavaScript (`s.upper()`) | uyarı |
| Fazladan bir satır denetimi atlatır, altı hiç çalışmaz | C. Apple'ın 'goto fail' açığı (2014) | blok `son` ile kapanır; ölü satıra uyarı |
| `else` yanlış `if`e bağlanır | C, Java, JavaScript | her `eğer`in `son`u vardır |
| `return`den sonra satır sonu değeri düşürür | JavaScript | derlenmez |
| Bir yolda değer döndürmeyen fonksiyon | C, JavaScript, Python (`None`) | derlenmez |
| Sonsuz özyineleme çökme ya da bellek bozulması | C, C++ | açık iletiyle durur |

## Metin ve kaynak dosya

| Hata | Nerede | Entobi'de |
|---|---|---|
| `I` küçülünce `i` olur, Türkçe metin bozulur | Bütün diller; Java ve .NET'te ise bilgisayarın diline göre değişir | Türkçe kural, her bilgisayarda aynı |
| Ç, Ş, İ alfabenin sonuna gider | Bütün diller | Türk alfabesi sırası |
| `parseInt("12abc")` 12 verir | JavaScript, C | hata verir |
| Görünmez karakter kodu başka gösterir | Hemen her dil (CVE-2021-42574, 2021) | derlenmez |
| Aynı görünen yabancı harfle ikinci bir ad açılır | JavaScript, Python, Java | derlenmez, Latin harfi önerilir |

## Açık kalanlar

| Hata | Bugün | Yön |
|---|---|---|
| Bir emoji birden çok harf sayılır | `"👍🏽".uzunluk()` 2 | öneri 038: sonuç Unicode sürümüne bağlı olmasın diye böyle kalır |
