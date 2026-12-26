# Öneri 006 — Kopyasız tipler: tek sahipli kaynak

Durum: **uygulandı** (26.12.2026; 3.6'daki sonraki adımlar açık) · Dayanak: tartışma S2, öneri 005 S-7, öneri 010 §5.2, tüzük K1, K4, K7, K15, K17 · Bağımlı: 005 (değer anlamı), 007 (görev), 010 (açık dosya) · Kırıcı değil

## 1. Sorun

Açık dosya bugün bir bloğa bağlıdır: alana, dizine, dönüş değerine konamaz. Kural güvenli ama dar: `Veritabanı` dosyasını, sunucu bağlantısını, sürücü kilidini içinde tutan bir yapı yazılamaz. Sıradaki
modüller (ağ istemcisi, veritabanı) ve çekirdek (kilit, kesmeyi geri açma, sayfa) bunu ister. Kural derleyicide tek bir ada (`standart/dosya` · `Dosya`) gömülüdür; kullanıcı kendi kaynağını yazamaz.

İstenen: bir değerin **tek sahibi** olsun, sahibi gidince kaynağı kendiliğinden ve tam bir kez kapansın, kapandıktan sonra kullanılması derlenmesin. Çalışma anı bedeli sıfır; yaşam süresi yazımı yok.

## 2. Başka diller

| Dil | Yaptığı | Ders |
|---|---|---|
| Rust | Her tip taşınır, `Copy` istisna; koşullu taşımada çalışma anı bayrağı; `Drop` hata veremez | Entobi'de tersi doğal: her tip kopyalanır, kopyasız istisnadır |
| Swift 5.9–6 | `~Copyable`, `deinit`, `consume`, `borrowing`/`inout`/`consuming`; parçalı tüketim yalnız `deinit`siz tipte (SE-0429); genel tipler ve `Optional` sonradan (SE-0427), `Array` ertelendi | Üç parametre kipi yetiyor; asıl zorluk genel tipler ve koleksiyon: ayrı adımda, baştan sınırı yazılarak |
| Mojo | `^` ile açık devir; son kullanımda yok etme; açıkça yok edilen tipler sonradan eklendi | Son kullanımda kapatma kilidi erken bırakır: blok sonu seçildi |
| Austral | Doğrusal tip: açıkça ve tam bir kez tüketilmeli; denetleyicisi 600 satır | Unutmak hata olursa her erken çıkışta elle kapatma gerekir; kendiliğinden kapanma öğrenci için doğru varsayılan |

## 3. Öneri

```entobi
kopyasız yapı Günlük
    dosya: dosya.Dosya
    konum: tam

    fonksiyon ekle(değiştir öz, m: metin) fırlatır dosya.Hata
        değişken b = m.baytlar()
        dene öz.dosya.yaz(öz.konum, b)
        öz.konum += b.uzunluk()
    son
son

fonksiyon günlükAç(yol: metin) -> Günlük fırlatır dosya.Hata
    değişken d = dene dosya.açYazılır(yol, yoksaOluştur: doğru)
    değişken n = dene d.boy()
    döndür Günlük(taşı d, n)          // d'nin sahibi artık Günlük
son

değişken g = dene günlükAç("a.txt")
dene g.ekle("merhaba\n")
// blok biter: g kapanır, içindeki dosya da
```

### 3.1 Tanım
- `kopyasız yapı` tek sahiplidir. Alanında kopyasız tip taşıyan yapı da `kopyasız` yazılmalıdır (yoksa hata, `düzelt` ekler): özellik tanımda görünür (K7).
- `dosya.Dosya` böyle bir yapıdır; derleyicide ada bağlı kural kalkar.

### 3.2 Sahip
Sahip olan yer dört tanedir: yerel değişken, `taşı` parametresi, `taşı öz` ve kopyasız yapının alanı. En dış düzeydeki değişken ana gövdenin yerelidir; fonksiyonlar onu göremez (bugün dosyada böyle),
parametreyle alır. Okunur parametre, `değiştir` parametresi, `öz` ve `değiştir m = yer` bağı sahip **değildir**.

Kopyasız sonuç veren çağrı (`dene f()`, `f() yakala …`, kurucu) yalnız sahip olacak bir yere yazılır: değişkenin ilk değeri, atamanın sağı, `taşı` parametresi, kurucunun alanı, `döndür`. Başka yerde (`dene f()` tek
başına, `(dene f()).boy()`, koşul) hatadır. Böylece adsız ve sahipsiz kaynak yoktur.

### 3.3 `taşı`
- Sahibin değeri `taşı d` ile devredilir; yalnız yukarıdaki beş yere yazılır ve yalnız **yerel sahipten** olur (alandan, sahibi olunmayan yerden olmaz). Taşındıktan sonra adı kullanmak hatadır; ileti taşındığı satırı
  gösterir. Yeniden atamak serbesttir ve değişkeni yeniden var eder: `g = dönüştür(taşı g)`.
- `döndür d`, `taşı` istemez: yerel sahip orada biter.
- Parametre: yazısız = okunur, `değiştir`, `taşı` (çağrılan kapatır). Çağrıda da yazılır. Alıcıda yazılmaz, `değiştir öz`de olduğu gibi: `g.bitir()` çağrısı, tanımı `bitir(taşı öz)` ise `g`yi bitirir.
- **Çağrı süresince ödünç:** okunur ve `değiştir` argümanları (alıcı dahil) çağrı bitene dek ödünçtür. Aynı çağrının başka bir argümanı o değişkeni taşıyamaz, ona atayamaz, onu `değiştir` ile veremez:
  `f(d, kapat(taşı d))` hatadır. `değiştir m = d` bağının kaynağı taşınınca bağ da kullanılamaz.
- Yarım kalan çağrı: `Günlük(taşı d, dene f())` içinde `f` hata verirse `d` hâlâ çağıranındır ve kapanır. Sahiplik çağrı başlarken geçer.
- `taşı`, bağlama göre sözcüktür: yalnız ardından aynı satırda ad ya da `öz` gelirse. `dosya.taşı(…)`, `taşı(x)` olağan addır.

### 3.4 Dallar ve döngüler
- Değer yolların birinde taşınıp öbüründe taşınmıyorsa birleşme noktasından sonra **yoktur**; taşınmayan yolun sonunda kapanır. "Belki var" durumu ve çalışma anı bayrağı yoktur. Değer veren `eğer`/`eşle` kolları da böyledir.
- Koşullu çalışan alt ifadede (`ve`, `veya`, `??` sağı) ve döngü koşulunda `taşı` yazılamaz.
- Döngünün dışında tanımlanan değer döngüde yalnız `döndür` ya da `fırlat` ile biten kolda, ya da tur bitmeden yeniden değer verilirse taşınabilir. `dur` yetmez: dış döngünün sonraki
  turunda değer yok olurdu. `f(taşı d, … dur …)` içinde `dur` çalışırsa çağrı başlamamıştır, `d` yerindedir.

### 3.5 Kapanış
- Sahibi olan blok hangi yoldan biterse bitsin (son, `döndür`, `fırlat`, `dur`, `devam`, `dene`) değer kapanır. Önce bloğun görevleri başlatılma sırasıyla beklenir (bugünkü sıra), sonra kaynaklar **son açılan ilk**
  sırayla kapanır. Yapının alanları tanım sırasının tersine kapanır. Taşınmış değer kapanmaz.
- `fonksiyon kapanırken(değiştir öz)` yazılırsa alanlardan önce **her zaman** çalışır. Elle çağrılamaz, hata veremez, değer döndürmez. Kapanıştaki hatayı duyurmak isteyen tip `bitir(taşı öz) fırlatır H` yazar; işin
  yapıldığını bir alanda tutar, `kapanırken` ona bakar.
- `g = yeni`: önce yeni değer hesaplanır, sonra `g` hâlâ varsa eskisi kapanır. Alana atama da böyledir.
- Panik ve `çık` `kapanırken` çalıştırmaz. Panikten sonra süren gözetmen (`entobi sına`, kabuk) yerleşik kaynakları kendisi kapatır.
- Etkileşimli kabuğun en dış düzeyinde kopyasız değer tutulamaz (bugün dosyada böyle).

### 3.6 Yapılamayanlar (1. adım)
Kopyasız tip yalnız değişkende, parametrede, dönüş tipinde ve kopyasız yapının alanında yazılır. `T?`, `dizi`, `harita`, çeşit durumu, tip parametresi, arayüz değeri, hata tipi olamaz; isimsiz fonksiyona yakalanamaz,
göreve verilemez, `==` ve metne çevirme yoktur, varsayılan parametre değeri olamaz. Hata verebilen çağrının `Sonuç`u değişkene konamaz: yerinde `dene` ya da `yakala` ile açılır. `kopyasız` ile tip parametresi, `bitler` ve
`yerleşim` birlikte yazılamaz. Okunur kopyasız parametre alan fonksiyon değer olabilir; `taşı` alan, `değiştir` alan gibi, olamaz (T103).

Sonraki adımlar: `T?`, `dizi` ve çeşit içinde kopyasız değer (bağlantı havuzu için), göreve `taşı` ile verme.

### 3.7 `Paylaşılan<T>` bu öneride yok
Tartışma S2 paylaşılan nesne modelini deneye bırakmıştı. O soru (grafik, geri bağ) kaynağın kapanmasından bağımsızdır ve ağ ile veritabanını bekletmez; ayrı öneriye ayrıldı.

## 4. Neden böyle
- **`kopyasız`, `tek` değil.** `tek yapı` "programda bir tane" (singleton) diye okunur.
- **Açık `taşı`.** Rust'ın sessiz taşıması `b = a` satırını tipe göre iki anlamlı yapar; Entobi'de `b = a` hep kopyadır (K4). Bedeli bir sözcük, `değiştir` ile aynı düzende.
- **Blok sonu, son kullanım değil.** Kilit ve geçici dosya görünmez bir yerde bırakılmaz.
- **Bayraksız koşullu taşıma.** Rust'ın bayrağı doğru ama "burada kapanıyor mu" sorusunu çalışma anına bırakır.

## 5. Uygulama
Denetçi yalnız `taşı`nın yerini işaretler; bütün kural, denetlenmiş ağacın üstünde tek bir geçiştir (`src/sahiplik.rs`): taşınma durumu yerel başına tutulur, dal birleşiminde birleştirilir, kapanışlar
ağaca olağan çağrı olarak yazılır. Kopyasız değerin geçebileceği yerler tek tek yazılıdır, gerisi hatadır; dile sonradan eklenen ifade kendiliğinden yasaktır. Değer çalışma anında sıradan yapıdır; tek
sahip olduğu için başvuru sayımı ve kopya hiç devreye girmez. Sanal makine ve yerel üretici değişmez. `tutamac.rs` kalktı.

## 6. Kabul
1. Model: rastgele programlar (iç içe blok, döngü, erken çıkış, koşullu taşıma, alan, atama, `taşı` parametre); her kaynağın açılıp kapanışı izlenir. Python modeli hangi programın reddedileceğini ve kapanış
   sırasını bağımsız hesaplar. Her kaynak tam bir kez kapanır; sanal makine = yerel = model.
2. Bilinçli hata denetiminde yeni kodun yakalanma oranı ≥ %90 (sonucu değiştirmeyenler hariç).
3. Kırıcı değil: bugün geçerli her dosya ve görev programı aynı çıktıyı verir (`dosya_bulanik.py`, `gorev_bulanik.py` değişmeden geçer). `testler/modul_dosya_acik_hata.ent`in beklediği 27 hatadan artık geçerli
   olanlar (dosyayı döndürmek, yeniden atamak, tipli değişkene almak) tek tek yazılarak çıkarılır; kalanların iletisi kötüleşmez.
4. `Günlük` ve küçük bir anahtar-değer deposu örneği yazılır; yapay zekâ rehberine en çok beş satır eklenir.

## 7. Denetim (26.12.2026)
İlk taslak uygulanmadan bağımsız denetimden geçti: 12 bulgu, 7'si aynı kaynağın iki kez kapanması, hiç kapanmaması ya da kapandıktan sonra kullanılması. Yaşananın çoğu kuralı daraltarak kapandı: küresel değişken ana
gövdenin yereli kaldı, `Sonuç` ve `T?` saklanamaz oldu, adsız sonuç yasaklandı, döngüde taşıma `döndür`/`fırlat` koluna indi. Eklenen kurallar: çağrı süresince ödünç, yarım kalan çağrı, görevlerin sırası, `kapanırken`in
her zaman çalışması. Her bulgunun programı `testler/`e girer.

## 8. Ölçüm (26.12.2026)

| Kabul | Sonuç |
|---|---|
| 1. Model | `sahiplik_bulanik.py`: 150 bin rastgele fonksiyon (üçte ikisi reddedilir), 850 bin çalıştırma; sanal makine = yerel = model, her kaynak bir kez kapanır. Çöp toplayıcı stres kipinde de aynı |
| 2. Bilinçli hatalar | İlk ölçüm 54 hatada 38 (%70): rastgele programlarda `eşle`, fonksiyon değeriyle çağrı ve aynı çağrıda iki ayrı alan yoktu. Eklenince yeni 91 hatada 79 (%87). Kalan 12'nin 8'i davranışı değiştirmiyor (iç numara, iletinin yeri, gereksiz yere temkinli yol); 4'ü için test eklendi |
| 3. Kırıcı değil | `dosya_bulanik.py` 4000 + türsüz 800 + yarış, `gorev_bulanik.py` 1600: 0 fark. Eski yasaklardan geçerli olanlar: dosyayı döndürmek, yeniden atamak, `taşı` ile devretmek |
| 4. Örnek | `ornekler/depo.ent`: dosyayı alanında tutan anahtar-değer deposu, yarım kalan kaydı atar (`tests/dosya.rs`); yapay zekâ rehberine 2 satır |

Modelin bulduğu kusur: `İ(taşı a, …)` ile kurulan yapının alanı gereksiz yere paylaşıldı sayılıyor, `kapanırken`in alanda yaptığı değişiklik kopyaya gidip kayboluyordu. Kopyasız değer artık hiç paylaşılmaz.

## Kaynaklar
SE-0390 https://forums.swift.org/t/accepted-se-0390-noncopyable-structs-and-enums/65157 · SE-0427 https://forums.swift.org/t/accepted-se-0427-noncopyable-generics/73560 ·
SE-0429 https://github.com/apple/swift-evolution/blob/main/proposals/0429-partial-consumption.md · Mojo https://mojolang.org/docs/manual/lifecycle/death/ ·
Austral https://austral.github.io/tutorial/linear-types , https://borretti.me/article/how-australs-linear-type-checker-works , https://borretti.me/article/linear-types-exceptions
