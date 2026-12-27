# Öneri 021 — Veritabanı: `standart/veritabanı`

Durum: **adım 1 ve 2 uygulandı** (26.12.2026) · Dayanak: kütüphane sırası 6 (TASARIM), K2, K4, K15, öneri 005 (değer anlamı), 006 (tek sahipli değer), 010 (açık dosya) · Hakem: bellekteki model; yazma anında kesilmiş dosya

## Sorun

Program verisini bugün iki yolla saklar: bütün dosyayı yeniden yazarak (`dosyaYazGüvenli`) ya da kendi biçimini kurarak. Birincisi veri büyüdükçe her küçük değişiklikte her şeyi yazar; ikincisinde elektrik kesildiğinde yarım dosya kalır.
Tek kaydı bulmak için de her şey okunur.

## Ölçütler

1. **Kesinlik:** `kaydet` döndüyse veri elektrik kesilse de durur; dönmediyse ya hiç yazılmamış ya da bütünüyle yazılmıştır. Ara hâl görülmez.
2. **Onarım yok:** kesilmiş programdan sonra dosya olduğu gibi açılır, ayrı bir kurtarma adımı ya da ikinci dosya yoktur.
3. **Bozuk dosya anlaşılır:** diskte değişen bayt yanlış yanıt değil hata verir; hiçbir dosya içeriği programı çökertmez, sonsuz döngüye sokmaz.
4. Açmak ve tek kaydı okumak dosyanın boyuna bağlı değildir (ağacın derinliğine bağlıdır).
5. Kullananın unutabileceği bir adım (başlat, bitir, geri al) yoktur.

## Karar

**SQL yoktur.** Metin içinde ikinci bir dil olurdu: İngilizce, derlerken denetlenmeyen ve dışarıdan gelen metinle bozulabilen. Tablolara Entobi'nin kendi çağrılarıyla ulaşılır.

```
kullan standart/veritabanı

sabit notlar = veritabanı.tablo<metin, tam>("notlar")   // Tablo<metin, tam>

değişken vt = dene veritabanı.aç("okul.vt")            // yoksa oluşturur; tek sahipli, kapsamdan çıkınca kapanır
dene notlar.yaz(değiştir vt, "Ayşe", 90)               // tek değişiklik, dönünce diskte
yaz(dene notlar.al(vt, "Ayşe"))                         // tam?

değişken d = veritabanı.değişiklik()                    // birden çok değişiklik: olağan bir değer
notlar.koy(değiştir d, "Ali", 75)
notlar.sil(değiştir d, "Ayşe")
dene vt.kaydet(d)                                       // hepsi birden ya da hiçbiri
```

1. **Değişiklik bir değerdir**, veritabanının açık kalan bir hâli değil. Arada hata çıkarsa `d` kaybolur, veritabanına dokunulmamıştır; "geri al" diye bir çağrı gerekmez. Başka dillerde en sık düşülen iki yanlış (bitirmeyi unutmak, hatadan sonra açık
   kalan işlem) yazılamaz. Bedeli: `d`nin içindekiler `kaydet`ten önce `al` ile görünmez.
2. **Sıra Türkçedir:** metin anahtarlar dilin `<` işlecinin sırasıyla durur (`çay` < `dal`, `ılık` < `ilk`); aralık okuma alfabetik liste verir. Tam sayı anahtarlar sayı sırasındadır. Tablonun tipleri ilk kayıtla dosyaya yazılır; başka tiple açmak hatadır.
   Tablo tanımı tipleri taşır, bu yüzden `al` baytları değil değeri verir ve yanlış tip derlenmez. Çağrılar veritabanının değil tablonun üstündendir: bir yöntem kendi tip parametresini alamıyor (T001).
3. **Tek program:** dosya açıkken kilitlidir; ikinci program `Kullanımda` hatası alır. Okuyan çok, yazan tek düzeni sonraya bırakılır.

### Dosya biçimi

4096 baytlık sayfalar; **yerinde değişiklik yapılmaz** (LMDB ve redb'nin yolu). Değişen kayıt yeni sayfaya yazılır, onu gösteren üst sayfalar da yenilenir; en sonda dosyanın başındaki iki başlıktan eskisi yeni kökü gösterecek biçimde yazılır.

```
sayfa 0, 1   başlık: sürüm, işlem no, kök, boş sayfa listesi, sayfa sayısı, denetim toplamı
sayfa 2…     dal | yaprak | uzun değer | boş sayfa listesi
```

- Sıra: yeni sayfalar → `kesinleştir` → başlık → `kesinleştir`. Kesinti nerede olursa olsun iki başlıktan en az biri sağlamdır; geçerli olanların işlem numarası büyük olanı kullanılır.
- Her gösterge, gösterdiği sayfanın denetim toplamını taşır: yanlış yere yazılmış ya da eski kalmış sayfa da yakalanır.
- Bir işlemde boşalan sayfa ancak sonraki işlemde kullanılır: son sağlam hâlin sayfasının üstüne hiç yazılmaz.
- `kesinleştir` hata verirse veritabanı o açılışta bir daha yazmaz (öneri 010): yeniden denemek yanlış "tamam" verebilir. Başlık yazılırken gelen hatadan sonrası `Belirsiz`dir.
- Açılışta geçerli başlık yeniden yazılır ve kesinleştirilir: önceki program onu yazıp kesinleştiremeden ölmüş, ya da kesinleştirmesi hata vermiş olabilir. Yoksa görülen veri sonradan kaybolur, o başlığın boşalttığı sayfalara yazılınca da iki hâl birden
  bozulur.

## Adımlar

1. Depo: ağaç, işlem, kilit; `aç`, `al`, `koy`, `sil`, `kaydet`, `aralık`, `tablolar`.
2. Yapıyı kayda çevirme (`yapı Öğrenci` doğrudan saklanır). Dil işidir, `json` da ondan yararlanır: öneri 022. **Yapıldı.**
3. Alanla arama (ikinci dizin).

## Kabul (adım 1)

- Rastgele işlemler: sanal makine = yerel = bellekteki model; her adımda ağacın iç kuralları (sıra, doluluk, her sayfa ya kullanılıyor ya boş listesinde, tam bir kez) ayrı bir okuyucuyla denetlenir.
- **Kesinti:** gerçek yazma çağrıları kaydedilir; her kesinti anı için, kesinleşmemiş yazmaların rastgele bir kısmı, rastgele sırayla ve 512 baytlık parçalarla uygulanmış dosya kurulur. Açılan veritabanı son dönen `kaydet`i içermeli, ya önceki ya
  sonraki hâle tam eşit olmalıdır.
- Rastgele bozulmuş dosya: doğru yanıt ya da hata; panik yok, süre ve bellek sınırlı.
- Bilinçli hataların en az %90'ı yakalanır.

## Sınama (adım 1, `sinav/deney/veritabani_bulanik.py`)

- Kesinti, gerçek yazma çağrıları `ptrace` ile kaydedilerek kurulur; ikinci program birincinin ortada bıraktığı dosyadan sürer, kesinti orada olur. Disk hatası da konur: yazma ya da kesinleştirme hata döndürür, kesinleşmeyen yazma sonradan diske hiç geçmez.
- Sınama, tasarımın iki eksiğini buldu: açılışta başlık kesinleştirilmiyordu (görülen veri elektrik kesilince kayboluyordu) ve başlık yazarken gelen hatadan sonra kaydetmek sürüyordu.
- Güvenliği taşıyan sekiz kuralın her biri tek tek kaldırıldı (veri kesinleşmeden başlık, başlığın ya da klasörün kesinleşmemesi, boşalan sayfanın hemen kullanılması, açılışta yeniden yazmama…): sekizi de yakalanıyor.
- `bilincli_hata.py`: 60 hatanın 49'u yakalandı. Kaçanların 9'u davranışı değiştirmiyor; ikisi gerçek boşluk (sayfa sonuna düşen öğe yeri, alan adı boyunun sınırı); adım 2'de sınamaya eklendi, alan adı kalktı.
- Hız (yerel, 100 bin kayıt, aynı bilgisayarda SQLite `synchronous=full` ile): hepsini tek `kaydet`te yazmak 0,33 sn (SQLite 0,33); tek kayıtlık `kaydet` 2,1 ms (1,6); tek kaydı okumak 0,12 ms (0,01). Okumanın bedeli her sayfanın denetim toplamıdır (27.12.2026: `crc32` sekiz baytı bir adımda işler, 2,4 kat hızlı). Çok kaydı tek tek `al` ile aramak yerine bir kez `aralık` okumak 20 bin kayıtlı gerçek işte 3 kat hızlıydı.

## Dışarıda bırakılanlar

Birden çok programın aynı anda açması, ağ üstünden erişim, dosyayı küçültme (boşalan yer yeniden kullanılır, dosya kısalmaz), şifreleme.

Kaynaklar: [redb tasarım belgesi](https://docs.rs/crate/redb/3.1.3/source/docs/design.md) (iki başlık, yazarken kopyalama), [Can Applications Recover from fsync Failures?](https://www.usenix.org/conference/atc20/presentation/rebello) (ATC 2020),
[Fsync Errors](https://wiki.postgresql.org/wiki/Fsync_Errors) (PostgreSQL), [How To Corrupt An SQLite Database File](https://sources.debian.org/src/sqlite3/3.46.1-9/www/howtocorrupt.html) (kilit ve kesinleştirme tuzakları).
