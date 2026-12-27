# Öneri 040 — Dil sunucusu: `entobi sunucu`

Durum: **uygulandı** (27.12.2026) · Dayanak: TASARIM §12 ("araçlar eksikse dil her şeyi yapamaz"), ACIK_ISLER (ad tamamlama isteği)

**Sorun.** Düzenleyici bugün yalnız hataları gösteriyor. Büyüyen bir programda gerekenler yok: `müşteri.` yazınca neler gelebileceği, adın üstünde tipi, tanımına gitmek, bir adı her yerde
birden değiştirmek. Rust ve Go'yu yaygınlaştıran şeylerden biri budur; Entobi'yi ilk kez öğrenen için daha da önemli, çünkü yöntem adlarını ezbere bilmiyor.

## 1. Ne yapar

`entobi sunucu`, düzenleyicilerin ortak diliyle (LSP) standart girdi ve çıktıdan konuşur. VS Code, Neovim, Emacs, Zed, Helix aynı sunucuyu kullanır.

| İş | Ne verir |
|---|---|
| Tanı | hata ve uyarılar, kaydedilmemiş metinde; `entobi düzelt`in düzeltmeleri tek tıkla |
| Tamamlama | görünen adlar, anahtar sözcükler; `x.` ardından `x`in alanları ve yöntemleri; `modül.` ardından açık adları; `Çeşit.` ardından durumları |
| Bilgi | adın tipi, fonksiyonun imzası, tanımın üstündeki `//` açıklaması |
| İmza yardımı | `f(` içindeyken parametreler, sıradaki işaretli |
| Gezinme | tanıma git, bütün kullanımlar, dosyadaki tanımların listesi |
| Ad değiştirme | tanımı ve bütün kullanımları birlikte, projedeki öteki dosyalarda da |
| Biçimleme | `entobi biçimle` |

## 2. Kararlar

**Bilgi tek yerden gelir: denetçiden.** Adları çözen ikinci bir parça yazılmaz. Denetçi bir adı çözdüğünde, istenmişse, "bu yerdeki ad şu tanımdır, tipi budur" diye not alır. Ayrı bir ad çözücü zamanla
derleyiciden sapar ve ad değiştirme programı sessizce bozar. Not alma kapalıyken bedeli bir denetimdir.

**Her değişiklikte baştan denetlenir.** Boş program 1,3 msn, en büyük deneme programı (veritabanı modülünü kullanan, üstünde 2.000 satır) 63 msn. İnsanın fark ettiği sınır 100 msn'dir. Artımlı derleme
(rust-analyzer'ın yaptığı) çok karmaşıktır ve bugün gereksizdir; programlar on kat büyürse yeniden bakılır.

**Çözümleme ayrı süreçte koşar.** Sunucu sürekli yarım programla çalışır. Derleyicide bir iç hata ya da sonsuz döngü çıkarsa yalnız işçi süreç ölür; sunucu yenisini açar, düzenleyici fark etmez.
10 saniyede yanıt vermeyen işçi kapatılır.

**Yarım satır.** `müşteri.` tek başına söz dizimi hatasıdır. Sunucu imlece geçici bir ad koyup yeniden denetler; satır yine çözümlenmiyorsa açık ayraçları kapatmayı ve `ise`, `içinde` gibi eksik sözcükleri dener; söz dizimi hatası en az olan dört biçim denetlenir.

**Yanlış yapacağına yapmaz.** Ad değiştirme şu durumlarda reddedilir ve nedeni söylenir: ad standart kütüphanenin, yeni ad ad değil ya da anahtar sözcük, programda hata var (kullanımların hepsi bilinemez),
değişiklikten sonra program derlenmiyor (yeni ad başka bir adla çakışıyor) ya da derleniyor ama bir ad artık başka tanımı gösteriyor (gölgeleme: `b` adlı parametreye küresel `a`nın adını vermek).
Son ikisi denenerek bulunur: sunucu değişmiş metni denetler ve her adın önce ve sonra aynı tanımı gösterdiğini karşılaştırır.

**Bağımlılık yok.** Protokolün gerektirdiği JSON okuyucu ve yazıcı depoda yazılır.

## 3. Sınama

- **Ad değiştirme:** depodaki programlarda her ad sırayla değiştirilir; program derlenmeli ve (ad dışında) aynı bayt kodunu vermeli. Kaçan tek kullanım bunu bozar. Program çalıştırılmaz: bazıları diske yazar.
- **Tamamlama:** derlenen programlardaki her `x.ad` için `ad` silinip öneri istenir; `ad` listede olmalı.
- **Bilgi:** tipi yazılmamış her `değişken`e sunucunun söylediği tip yazılır; program derlenmeli ve aynı çıktıyı vermeli.
- **Dayanıklılık:** programlar rastgele yerinden kesilir, bozulur; işçi çökmemeli.
- **Oturum:** gerçek düzenleyici gibi konuşulur: çok dosyalı ad değiştirme, kaydedilmemiş metin, öldürülen ve durdurulan işçi.

Bunlar `sinav/deney/sunucu_sina.py`dedir; VS Code eklentisininki `eklenti_sina.js`, kısa olanı `tests/sunucu.rs`. İlk koşuda derleyicinin yayımlanmış sürümünde de olan üç çökme bulundu
(iki kez yazılan çeşit durumu, fonksiyonsuz `süz()`, miktarsız `bitDöndürSola()`).

## 4. Bu öneride olmayan

Hata ayıklayıcı, satır içi tip ipuçları, kullanılmayan `kullan` satırını kendiliğinden ekleme, uzaktan proje dizini. Gerekince ayrı ele alınır.
