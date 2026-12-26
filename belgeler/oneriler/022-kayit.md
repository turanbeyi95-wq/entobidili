# Öneri 022 — Yapıyı veriye çevirme: `Kaydedilebilir` ve `f<T>(…)`

Durum: **uygulandı** (26.12.2026) · Dayanak: öneri 021 adım 2, 014 (kısıt), 005 (değer), 001 (hata) · Hakem: Python `json`; bellekteki model (veritabanı)

## Sorun

Programın kendi tipi (`yapı Öğrenci`) dosyaya, JSON'a ya da veritabanına ancak elle yazılan iki fonksiyonla gider: biri alanları tek tek yazar, öteki tek tek okur ve her birinin tipini denetler. Uzundur, alan eklenince unutulan yer sessizce yanlış çalışır.
İlk kitlemizin (öğrenciler) ilk gerçek programı tam da budur: kayıtları sakla, geri oku.

## Karar

```
yapı Öğrenci uygula Kaydedilebilir
    ad: metin
    not: tam
    veli: metin? = yok
son

yaz(json.yaz(Öğrenci("Ayşe", 90)))                       // {"ad":"Ayşe","not":90,"veli":null}
sabit ö = dene json.oku<Öğrenci>(metni)
sabit öğrenciler = veritabanı.tablo<tam, Öğrenci>("öğrenciler")
```

1. **Çevirme kodunu derleyici yazar.** Kullanan yalnız `uygula Kaydedilebilir` der. Çalışma anında tip bilgisi taşınmaz; her tip için olağan fonksiyon üretilir.
2. **İzin açıkça verilir.** Alan adları bir kez diske yazılınca dış dünyayla sözleşme olur: adını değiştirmek eski kaydı okunmaz kılar. Gizli alanı olan yapıda da dışarıdan gelen veriyle değer kurulmasına tipin yazarı karar verir. (Swift, Rust ve Kotlin de ister; Go istemez.)
   Yazılmamışsa hata, yazılacak satırı söyler. İçindeki her alan da kaydedilebilir olmalıdır; değilse hata o alanın yerindedir.
3. **Olduğu gibi kaydedilenler:** tam sayılar, `ondalık`, `mantık`, `metin`; bunların `T?`, `dizi<T>`, `dizi<T, N>`, `harita<A, T>` biçimleri.
4. **Eksik alan:** varsayılanı varsa o, tipi `T?` ise `yok`, değilse hata. (Swift varsayılanı yok sayar; en çok şikâyet edilen davranışıdır.) Fazla alan atlanır: dış servisler alan ekler. Alan adı birebir aynı olmalıdır; büyük-küçük harfe bakmamak Go'da açık
   sayılıp sürüm 2'de kaldırıldı.
5. **Yanlış tip hatadır ve yerini söyler:** `öğrenciler[3].not: tam sayı bekleniyordu, metin bulundu`. Sessiz çevirme (`"90"` → 90) yoktur.
6. **Çeşit:** alansız durum adıyla (`"Kırmızı"`), alanlı durum `{"Daire": {"yarıçap": 2.0}}` biçiminde yazılır.

### `f<T>(…)`

Tip çağrıda yazılabilir: `json.oku<Öğrenci>(m)`, `Yığın<tam>()`. Bugün tip yalnız argümandan ya da beklenen tipten çıkar; okuma fonksiyonunda ikisi de yoktur. `a < b > (c)` zincirli karşılaştırmadır, bugün de hatadır (S019).
Tek belirsiz yazım argüman listesindedir: `f(x < A, B > (c))` iki karşılaştırma da olabilir. Adların hepsi tip adı gibiyse (yerleşik ya da büyük harfle) tip argümanı sayılır; değer çıkarsa hata ayraç önerir, sessiz yanlış yoktur.
Beklenen tip `dene` ve `yakala`nın içine de geçer: `sabit ö: Öğrenci = dene json.oku(m)`.

## Adımlar

1. `f<T>(…)`; beklenen tipin `dene`/`yakala`dan geçmesi. **Yapıldı.**
2. `Kaydedilebilir`; `json.yaz`, `json.oku`. **Yapıldı** (ölçümler aşağıda).
3. `veritabanı.tablo<A, D>(ad)`: `metinler()`, `tamlar()` ve `alan(…)` kalktı. **Yapıldı.**
4. Alana, duruma ve durum alanına dış ad: `ad: metin olarak "first_name" = ""`. **Yapıldı.** Yalnız dış ad geçerlidir (iki ad birden okunmaz: hangisinin yazılacağı ve ikisi birden gelince ne olacağı belirsiz kalırdı).
5. `csv.oku<T>(m)`, `csv.yaz(satırlar)`: ilk satır alan adları, her satır bir `T`. **Yapıldı.** Tek hücreye sığmayan alan (dizi, harita, iç yapı, alanlı durum) paniktir: veriyle değil tiple ilgilidir. Okurken `12,50` ve `12.50` (dilin sayı kuralı); yazarken `kesirAyracı`.
6. Kirli tablo ve tarih (26.12.2026, kullanıcı onayı; veri analistliği okuyan bir öğrencinin sorusundan). **Yapıldı.**
   - `csv.ayıkla<T>(m)`: çevrilemeyen satırda durmaz, onu satır numarası, ilk kusuru ve ham hücreleriyle ayırır. Hücrelerin hepsi okunduktan sonra çıkan kusur (eksik sütun) başlığındır, bütün tabloyu durdurur: yoksa her satır aynı nedenle bozuk sayılırdı.
   - `zaman.Tarih` alan alan değil **tek metin** olarak saklanır (`iso()`, okurken `tarihÇözümle`): dış servisler tarihi böyle verir, CSV'de tek hücreye sığması gerekir. JSON ve veritabanında yazım hep saatlidir; değere bakıp saati atmak,
     gece yarısına düşen tek kaydı başka biçimde yazardı. CSV'de karar sütunundur: hiçbir satırda saat yoksa yalnız gün (pandas `to_csv` de böyle yapar).
   - Kural derleyicide yalnız `standart/zaman`ın `Tarih`i için vardır. Kendi tipine metin yazımı verme (para, plaka…) ayrı öneridir.

## Kabul

- Rastgele tip ve değerler: `json.yaz` çıktısı Python `json` ile okununca aynı değer; `oku(yaz(x)) == x`; sanal makine = yerel.
- Rastgele bozulmuş JSON (eksik, fazla, yanlış tip): sonuç ya da hata = Python modeli, hatanın yeri dahil; panik yok.
- Eski kayıt, yeni tip: alan eklenmiş (varsayılanlı), çıkarılmış, sırası değişmiş.
- Bilinçli hataların en az %90'ı yakalanır.

## Uygulama

- Çevirme kodunu derleyici her tip için **Entobi metni** olarak yazar (`src/kayit.rs`), metin olağan yoldan denetlenir ve derlenir: sanal makinede ve yerelde ayrı bir şey gerekmez. `ENTOBI_KAYIT=1` metni gösterir.
  Biçimi yazıcı ve okuyucu yapılarının yöntemleri belirler; JSON (`standart/json`), ikili kayıt (`standart/iç/ikili`) ve tablo anahtarı (bayt sırası = değer sırası) aynı üretilen koddan çıkar.
- **İkili biçim** türünü ve alan adlarını taşır (yapısı CBOR'a benzer): eski kayıt yeni tiple okunabilsin diye. Bedeli kayıt başına alan adlarının baytları. İlk bayt biçimin numarasıdır. Tam sayıyken `ondalık` olan alan okunur; başka çevirme yoktur.
- Tablo, değerin yalnız türünü saklar (`metin → yapı`): adı değişen yapı aynı tabloyu okur.
- Bu iş sırasında dile eklenenler: `x.bitleri()` ve `b.bitlerdenOndalık()`. Kalkan iki yersiz sınır: fonksiyonda 200 yerel (T014) ve genel tip başına 64 örnek (T071 artık iç içeliğe bakar).

### Ölçüm

- `kayit_bulanik.py`: 3.000 program ve 450 bin metin (JSON), 1.500 program ve 225 bin kayıt (ikili): fark yok. Yolda üç kusur buldu: durum alanlarındaki hatanın yeri eksikti, 20 basamaklı sayı sınırı kaçıyordu, çok tipli program T071'e takılıyordu.
- JSON (100 bin öğrenci, 8,6 MB, yerel derleme): yazma 98 ms, okuma 202 ms. Python `json`: 115 ve 131 ms (tipe çevirmeden).
- Veritabanı (100 bin öğrenci): hepsini tek `kaydet`te 114 ms (bellek diski), hepsini okumak 126 ms.
- Bilinçli hatalar: `json` 77/80 (kalan üçü davranışı değiştirmiyor), `kayit` 41/52, `ikili` ilk ölçümde 47/60, eksikler kapatılınca 140/144. Kaçanlar bozuk tablo anahtarını, tam sayıyken ondalık olan eksi değeri ve derinlik sınırını gösterdi; üçü de sınamaya eklendi. Anahtarda
  0 ve 1 dışındaki mantık baytı sessizce `yanlış` okunuyordu, artık hatadır.
- `csv` 84/90 (kalanlar davranışı değiştirmiyor); `csv_bulanik.py --tipli`: 600 program, 120 bin metin, fark yok. 200 bin satır (5,5 MB, yerel derleme): yazma 109 ms, okuma 172 ms.
- Veritabanı 30/40; gerçek boşluk biçimle birlikte kayan sınır boylarıydı (uzun değerin sayfasını tam dolduran kayıt), düzeltildi.
- Adım 6: `csv_bulanik.py --tipli` 460 program, 92 bin metin, 30 bin ayıklanan satır; `kayit_bulanik.py` 800 + 800 program: fark yok. Bilinçli hatalar (`csv`) 38/40, kalan ikisi davranışı değiştirmiyor.
  Tarih sütunlu 200 bin satır (yerel derleme): yazma 220 ms, okuma 344 ms, ayıklama 338 ms.

Kaynaklar: [Swift: eksik alanda varsayılanın kullanılmaması](https://forums.swift.org/t/revisit-synthesized-init-from-decoder-for-structs-with-default-property-values/12296), [Go JSON v2](https://go.dev/blog/jsonv2-exp) (harf ayrımı, yinelenen adlar),
[Kotlin JSON ayarları](https://kotlinlang.org/docs/serialization-json-configuration.html) (bilinmeyen alan, varsayılan değer).
