# Öneri 005 — Değer anlamı: `yapı` ve koleksiyonlar değerdir

Durum: **uygulandı, varsayılan** (taslak 12.12.2026, kabul ve varsayılan 22.12.2026; açık kalan: `Paylaşılan<T>`, öneri 006) · Dayanak: tüzük K1, K4, K8, K9, K10, K16, K17, K18; tartışma S2, S3
(`belgeler/arastirma/tartisma-2026-10-31.md`: "ortak taban: `yapı` değer tipi, taşıma, kaçamayan ikinci sınıf erişim");
`belgeler/arastirma/diller-ve-ilkeler.md` §2.3, §2.9; 1.0 kırıcı kararlar #2 (değer tipi yok) ve #8 (parametreye atama
serbest) · Bağımlı: öneri 006 (paylaşılan yığın nesneleri: kuşaklı tutamaç / sahiplik / bölge deneyi, `çekirdek`
profili), eşzamanlılık önerisi (görevler arası aktarım) · Eleştiri: bölüm 10.

## 1. Bugün ne var, sorun ne

`yapı`, `dizi` ve `harita` başvuru tipidir (Python, Java modeli). 12.12.2026'da `target/release/entobi` ile denendi:

```entobi
değişken a = Nokta(1, 2)
değişken b = a
b.x = 10                   // a.x de 10 olur
değiştir(a)                // fonksiyon p.x = 99 yazar: a.x 99 olur
değişken s = [0, 0]
değişken m = [s, s]
m[0][0] = 9                // m = [[9, 0], [9, 0]]: iki satır aynı dizi
sabit c = Nokta(0, 0)
c.x = 1                    // hatasız: sabit yalnız bağlamayı dondurur
değişken f = fonksiyon() -> tam
    döndür a.x
son
a.x = 42
yaz(f())                   // 42: kapanış "kopya" aldı ama kopyalanan tutamaç
```

Sorunlar:

1. **Sistem hedefiyle çelişki (TASARIM §11).** Sayfa tablosu girdisi, donanım kaydı, ağ paketi başlığı bellekte
   yerleşimi belli, yerinde duran ve kopyalanan değerlerdir. Her yapının çöp toplayıcılı yığında bir nesne ve tutamaç
   olduğu model `çekirdek` profilinde (çöp toplayıcı yok) kullanılamaz. Değer tipini sonradan ayrı bir tür olarak
   eklemek, dili iki yapı türüyle bırakır (bölüm 7, C# dersi).
2. **Eşzamanlılık (K16).** Her yapı paylaşılabildiği için görevler arası aktarılan her değer bir veri yarışı adayıdır;
   güvenli kılmak için tip sisteminin her paylaşımı izlemesi gerekir. Değer anlamında paylaşım yalnız açıkça
   paylaşılan tipte olur.
3. **Yerel akıl yürütme.** `f(liste)` çağrısının `liste`yi değiştirip değiştirmediği imzadan anlaşılmaz; okuyan
   (insan ya da ajan) gövdeye bakmak zorundadır. `[s, s]` tuzağı Python'da yıllardır en bilinen başlangıç hatalarından
   biridir; Entobi'de bugün aynen vardır.
4. **`sabit` sığdır** ve parametreye atama serbesttir (1.0 #8); "değişmez" sözü yalnız bağlama içindir.
5. **Yapı harita anahtarı olamaz** (`T015`). Başvuru anlamında bu doğru bir kısıttır: anahtar haritaya girdikten sonra
   dışarıdan değiştirilebilir. Değer anlamında anahtar kopyadır, kısıtın gerekçesi kalkar.

**Bugünkü kullanım (12.12 ölçümü, metin taraması, yaklaşık).** Sınavda derlenen 2.021 model programı, 72 görev çözümü,
`testler/`, `standart/`, `ornekler/` tarandı (`fonksiyon` imzası + gövde; değiştiren yerleşikler `ekle`, `çıkar`,
`sil`, `araya`, `ters`, `sırala`, `temizle`; alan ve indis ataması):

| Kalıp | Model programları | Görev çözümleri | Standart kütüphane |
|---|---|---|---|
| Aldığı yapı/dizi/haritayı değiştiren fonksiyon | 415 fonksiyon, programların %11'i | 8, %8 | 1 |
| `öz`'ü değiştiren yöntem | 381 / 1.456 yöntem, programların %8'i | 20 / 99, %14 | 8 / 39 |
| `değişken b = a`, `b` değişiyor, `a` sonra okunuyor | 0 | 1 | 0 |

En sık parametre değiştirme biçimleri: çıktı toplayan `dizi` (148), parametreyle gezdirilen ayrıştırıcı durumu
(`Ayrıştırıcı` 118, `Okuyucu` 15), `harita` (46). Yani programlar başvuru anlamına çoğunlukla **açıkça değiştirmek için**
dayanıyor; takma ad üzerinden gizli paylaşım taramada görünmüyor (sessiz anlam değişikliğinin gerçek boyu bölüm 6, D1
deneyiyle ölçülür).

## 2. Ölçütler

1. **Tek anlam, her profil (K8, K17).** Aynı program VM'de, yerel derlemede ve `çekirdek` profilinde aynı anlamı taşır;
   profil yalnız neyin örtük yapılabileceğini kısıtlar.
2. **Paylaşım görünür.** Bir değerin başka bir yerden değiştirilebilmesi tipte (`Paylaşılan<T>`) ya da çağrıda
   (`değiştir`) yazılıdır. Gövdeye bakmadan imzadan anlaşılır.
3. **Rust'ın yaşam süresi cebiri kullanıcıya gelmez** (S2 oybirliği): başvuru saklanmaz, döndürülmez; yaşam süresi
   açıklaması yoktur.
4. **Gizli maliyet sınırlı.** Örtük kopya O(1)'dir (yazınca kopyala); bir kopyanın tam bedeli yalnız ilk yazmada ve
   en çok bir kez ödenir. `çekirdek` profilinde bellek ayıran örtük kopya yoktur (K18).
5. **Göç makineyle.** Derlenen programın anlamı sessizce değişmez ya da değiştiği yer uyarıyla gösterilir; gerekli
   imza değişikliklerini `entobi düzelt` yapar (K10).
6. **Rehber kısa kalır (K9).** Yeni kavram sayısı: bir parametre kipi (`değiştir`), bir tip (`Paylaşılan<T>`).
7. **Hız.** Ölçüm takımında (`olcum/calistir.py`) gerileme ≤ %5; dizi doldurma ve yöntem çağrısında gerileme yok.

## 3. Başka dillerden ne öğrendik

Kaynaklar sonda; 12.12.2026'da okundu. Alt ajan özeti, birincil kaynaklardan; doğrulanamayanlar ayrıca işaretli.

| Dil | Model | Ders |
|---|---|---|
| **Swift** | `struct`/`enum` değer, `class` başvuru; `Array`, `Dictionary`, `String` yazınca kopyala (COW); `inout` + çağrıda `&`; dışlayıcılık yasası (SE-0176): "write may not overlap with any other access", yerelde derlemede, sınıf özelliği/küresel/kapanışta çalışma anında denetlenir, Swift 5'ten beri sürüm derlemesinde de açık | Model çalışıyor ve yaygın eğitim verisi var. Bedeli görünmez performans: fazladan bir başvuru sonraki yazmada bütün diziyi kopyalatır (forum, hata kayıtları); `x[0][0] = 1` için "surprising O(N)" ekip belgesinde kabul edilmiş. Yer (lvalue) üzerinden yerinde yazma derleyicinin garantisi olmalı |
| **Hylo** (Val) | Saf değişebilir değer anlamı; parametre kipleri `let` (varsayılan, salt okunur), `inout` (tekil), `sink` (sahiplik devri), `set` (başlatma); başvuru ikinci sınıf: saklanamaz, döndürülemez | Değer anlamı için dört kip yeter; bağlı yapı ve graf için ayrı kimlikli biçim şart. Dil olgun değil (eski derleyici "outdated", yeni depo geliştirmede) |
| **Mojo** | Varsayılan salt okunur argüman, `mut`, sahiplik (`var`, eski `owned`), `out`; kopya ve taşıma açık (`^` aktarır); `Copyable` / `ImplicitlyCopyable` ayrımı | "Varsayılan salt okunur, değiştirme açık" düzeni yerleşti; kip adları 1.0'da bile değişiyor: adlar erken ve açık seçilmeli |
| **C#** | `struct`/`class` iki tür; Microsoft yönergesi: "value types that can be changed can be confusing… should be immutable"; `readonly` üyeden çağrıda gizli kopya | İki yapı türü ve gizli kopya kafa karıştırıyor; yönerge "değişmez yap"a çöküyor. Yerinde yazma dilde garanti olmalı, tek yapı türü olmalı |
| **Go** | Yapılar değer, işaretçi açık; dilim hem değer hem paylaşım gibi davranır (`append` kapasiteye göre paylaşır ya da ayırır); döngü değişkeni 1.22'de düzeltildi | Sahip olan koleksiyon (`dizi`) ile görünüm (`dilim`) ayrı tip olmalı; görünüm ikinci sınıf |
| **Rust** | Sahiplik + ödünç + yaşam süresi | Güvenli ve hızlı; öğrenme eğrisi ve yaşam süresi açıklamaları S2'de reddedildi. `&mut` dışlayıcılığı, Swift ve Hylo'daki `inout` ile aynı fikir |
| **Koka** | Perceus: kesin başvuru sayımı, tekil sahipte yerinde yeniden kullanım (FBIP); ağaç ekleme ölçütünde C++ `std::map`'in %10 içinde | Değer anlamının hızı tekilliği bilmekten gelir (COW ile aynı aile). Çalışma anı sayacı istemeyen `çekirdek` için `değiştir` (inout) yolu daha uygun |
| **Vale** | Kuşaklı başvurular; tek yazarın ölçümünde güvensize göre +%10,8, başvuru sayımı +%25,3 (eski sürüm, kısıtlı koşul); depo durumu çelişkili ("archived" README, son itme 23.09.2026) | Paylaşılan nesne için aday (öneri 006), ana model için kanıt yetersiz |

Ampirik: değişebilir paylaşım hatalarını LLM kodunda ayrıca sayan bir çalışma bulunamadı (alt ajan taraması). Entobi'nin
kendi sınavı bu konuda ölçüm yapabilir (bölüm 6, D3).

## 4. Öneri

### 4.1 Değerler

`yapı`, `çeşit`, `dizi`, `harita`, `metin` ve sayı tipleri **değerdir**. Atama, parametreye geçirme, döndürme,
koleksiyona koyma ve kapanışa yakalama mantıksal olarak bağımsız bir kopya verir:

```entobi
değişken a = Nokta(1, 2)
değişken b = a
b.x = 10                   // a.x hâlâ 1
değişken s = [0, 0]
değişken m = [s, s]
m[0][0] = 9                // m = [[9, 0], [0, 0]], s = [0, 0]
```

**Kopyanın tanımı** (tip tip): sayı, `mantık`, `metin` değerce; `yapı` ve `çeşit` her alanı kendi tipinin kuralıyla;
`dizi` ve `harita` her öğe (ve anahtar) kendi tipinin kuralıyla; `Paylaşılan<T>` **kimliğiyle** (kopya aynı nesneyi
gösterir, 4.6); fonksiyon değeri yakaladıklarıyla birlikte değerce (kapanış hücreleri gelirse hücre paylaşımı ayrı ve açık bir
kuraldır, 4.7; değer kopyası hücreyi çoğaltmaz). Yani bir değer kopyası, içindeki `Paylaşılan`
alanlara kadar bağımsızdır; paylaşım yalnız tipinde `Paylaşılan` yazan yerde olur. `==` aynı yapıyı izler: yapısal,
`Paylaşılan` alanlarda 4.6'daki kurala göre. Bütün alanları anahtar olabilen bir `yapı` ya da `çeşit` harita anahtarı
olabilir (`T015` bu tipler için kalkar).

### 4.2 Yerler ve yerinde değiştirme

Değişken, alan ve indis zincirleri birer **yer**dir (lvalue). Bir yere yazmak o değeri yerinde değiştirir; ara
değerler kopyalanmaz:

```entobi
değişken noktalar = [Nokta(1, 1)]
noktalar[0].x = 5          // noktalar[0] yerinde değişir
kutu.içerik.d[3] += 1      // zincir boyunca kopya yok
değişken p = noktalar[0]
p.x = 6                    // p bir kopya; noktalar[0].x hâlâ 5
```

Swift'in `x[0][0] = 1` maliyet tuzağı burada dil kuralıdır: yer zinciri üzerinden yazma, zincirdeki değerler
paylaşılmıyorsa kopya yapmaz (4.9).

### 4.3 Parametre kipleri: okunur (varsayılan) ve `değiştir`

- **Varsayılan: okunur.** Parametre gövdede değiştirilemez ve atanamaz (1.0 #8 kapanır). Anlam: parametre, çağrı
  anındaki değerin **anlık görüntüsüdür**; çağrı sürerken çağıranın yeri başka yoldan (geri çağrı, küresel değişken)
  değişse de parametre değişmez. Uygulama: argüman bir yerel değişkense kopyasız geçer (çağrı sürerken bir yerele
  başka yol yoktur; kapanışlar yereli kopyalar); küresel değişken, `Paylaşılan` içeriği ya da ileride kapanış hücresi
  ise paylaşım biti kurulur (4.9), yazan taraf kopyalar. Karar yerin **köküne** göre verilir: `f(d[0].ad)`,
  `f(p.konum)` gibi bir yerel kökten inen yer de kopyasız geçer, çünkü çağrı sürerken o yerele ulaşan başka yol yoktur;
  kök küresel ya da `Paylaşılan` ise bit kurulur. Yerel derlemede adres + aynı kural.
- **`değiştir`.** Çağıranın yerine özel, değiştirilebilir erişim. Tanımda ve çağrıda yazılır:

```entobi
fonksiyon ekleSıralı(değiştir d: dizi<tam>, x: tam)
    d.ekle(x)
    d.sırala()
son

değişken sayılar = [3, 1]
ekleSıralı(değiştir sayılar, 2)     // çağrıda da 'değiştir'; argüman bir yer olmalı
```

- **Yöntemlerde `öz`.** Varsayılan okunur; değiştiren yöntem `değiştir öz` ile tanımlanır. Alıcı tarafında çağrıda
  işaret yok (Swift `mutating`): `h.yatır(100)`. Okunur bir yerde (`sabit`, okunur parametre) değiştiren yöntem
  çağrılamaz.

```entobi
yapı Hesap
    sahip: metin
    bakiye: ondalık = 0
    fonksiyon yatır(değiştir öz, tutar: ondalık)
        öz.bakiye += tutar
    son
    fonksiyon özet(öz) -> metin
        döndür "{öz.sahip}: {öz.bakiye}"
    son
son
```

- **`değiştir` ikinci sınıftır:** saklanamaz, döndürülemez, kaçan kapanışa yakalanamaz, görev sınırını geçemez. Bu
  yüzden yaşam süresi sorunu doğmaz ve açıklaması gerekmez.
- Sahiplik devri (`sink`/`var`: argümanın son kullanımda taşınması) bu öneride kullanıcıya görünmez: derleyici son
  kullanımı taşır (bir eniyileme, anlam değişmez). Açık `taşı` ve kopyalanamaz tipler `çekirdek` profiliyle birlikte
  (öneri 006).

### 4.4 Dışlayıcılık

Bir yere `değiştir` erişimi sürerken aynı yerle örtüşen başka erişim olamaz (Swift SE-0176, Rust `&mut`):

```entobi
takas(değiştir d[0], değiştir d[1])   // hata: aynı dizinin iki öğesine aynı anda değiştir erişimi
```

- **Erişim birimi:** bir yerel değişkenin (ya da parametrenin) ayrı alanları ayrı yerlerdir (`değiştir p.x` ile
  `değiştir p.y` birlikte olabilir); **indisli erişim bütün koleksiyona erişimdir**, indisler sabit ve farklı olsa da.
  Swift de `swap(&a[0], &a[1])`'i dışlayıcılık ihlali sayar ve `swapAt` önerir. Doğrusu `d.takas(0, 1)` (bu öneriyle eklenecek yerleşik).
- Yerel değişken, parametre ve alan zincirlerinde **derlemede** denetlenir; değer anlamında yerellere başka yol
  olmadığı için bu denetim tamdır.
- Derleyicinin göremediği yollar yalnız üç yerdir ve **çalışma anında** denetlenir, ihlal paniktir (K3; Swift'in sürüm
  derlemesindeki davranışı): program dosyasının en dış düzey değişkenleri (kütüphanede değişken yok, öneri 002 4.5),
  `Paylaşılan<T>` içerikleri ve ileride kapanış hücreleri. Geri çağrı ve başka fonksiyon da yalnız bu üç yol üzerinden
  çağıranın verisine ulaşabilir; çalışma anı denetimi onları da kapsar.
- **Erişim süreleri:** `her x d içinde` döngü boyunca `d`'ye okuma erişimidir; `her değiştir` yazma erişimi.
  Geri çağrı alan yerleşik (`d.dönüştür(f)`, `d.süz(f)`, `d.herBiri(f)`) çağrı boyunca alıcıya okuma erişimidir;
  değiştiren yerleşik (`d.sırala(f)` karşılaştırıcılı) yazma erişimidir. `Paylaşılan` içeriğinde erişim birimi
  **bütün nesnedir**: `a.komşular.ekle(b)` çağrı boyunca `a`'nın gösterdiği nesneye yazma erişimi açar (içteki
  koleksiyona değil).
- `her x d içinde` döngüsünde `x` okunur bir erişimdir; döngü süresince `d` değiştirilemez (bugün haritada çalışma anı
  paniği; artık derleme hatası). Öğeleri yerinde değiştirmek için `her değiştir x d içinde … son` (bu sırada `d`
  özel erişimde).

**Uygulama (22.12.2026, küresel değişkenler).** Ödünç başkasına ancak bir çağrı sürerken görünür; bu yüzden işaret
yalnız çağrının etrafına konur (`erisim::loans`): çağrılan (çağırdıklarıyla) ödünç yerle örtüşen bir yere dokunabiliyorsa.
Denetim yalnız böyle yerlerin erişimlerine konur; bilinmeyen çağrıda (fonksiyon değeri, arayüz) değer olarak dolaşan
bütün fonksiyonlar sayılır, kabukta her erişim denetlenir. Alan yolları ayrıdır: `dünya.oyuncular` gezilirken
`dünya.hız` okunur. İhlal paniktir ve iki yeri adıyla söyler. Denetimden önce ihlal sessiz yanlıştı (`t = 100` yazması
geri yazmada kayboluyordu). Ölçüm: D3'te modellerin yazdığı 1207 ayrı programın hiçbirinde işaret üretilmedi; ölçüm
takımında fark ±%3. İşaretler iç yerleşiktir: ayrı VM komutu, onu kullanmayan `dongu`yu %6–18 yavaşlatmıştı.
Yazıldığından farkı: `her x d` ve geri çağrılı okuyan yerleşik (`süz`) okuma erişimi açmaz, anlık görüntüde gezer; o
sırada `d`'ye yazmak tanımlı ve zararsızdır. `Paylaşılan<T>` gelince aynı düzenek kullanılacak.
Testler: `testler/deger/dislayici_*.ent`.

### 4.5 `sabit` derindir

`sabit c = Nokta(0, 0)` sonrası `c.x = 1` ve `c.yatır(…)` derleme hatasıdır. Değer anlamında bu doğal sonuçtur: değer
kimseyle paylaşılmadığı için "derin değişmezlik" ek bir mekanizma istemez.

### 4.6 Kimlikli nesneler: `Paylaşılan<T>`

Gerçekten paylaşılması gereken durum (grafik düğümleri, geri bağlar, birden çok yerden güncellenen durum) açık bir
tiple yazılır:

```entobi
yapı Düğüm
    ad: metin
    komşular: dizi<Paylaşılan<Düğüm>> = []
son

değişken a = Paylaşılan(Düğüm("a"))
değişken b = Paylaşılan(Düğüm("b"))
a.komşular.ekle(b)        // a'nın gösterdiği nesne değişir; a'nın her kopyası bunu görür
b.ad = "B"                // a.komşular[0].ad de "B"
değişken içerik = a.değer // içeriğin değer kopyası (Düğüm)
```

- `Paylaşılan<T>` bir değerdir; değeri **kimliktir**. Kopyası aynı nesneyi gösterir.
- **`==` tanımlı değildir** (tanı: kimlik mi içerik mi açıkça yazılsın). Kimlik: `a.aynıNesneMi(b)`; içerik:
  `a.değer == b.değer`. Ziyaret kümesi gibi kimlik anahtarı gereken yerde `a.kimlik()` bir `NesneKimliği` değeri
  verir; eşitlenebilir, harita anahtarı olabilir. Böylece `==` her tipte "aynı değer" anlamında kalır.
- Alan erişimi ve yöntem çağrısı içeriğe geçer. **Erişim süresi:** okuma (`a.ad`, `a.değer`) ifade süresince;
  yazma (`a.ad = …`) atama süresince; yöntem çağrısı (`a.komşular.ekle(b)`, `a.yatır(5)`) çağrı süresince. Bir
  nesnenin içeriğine yazma erişimi sürerken aynı nesneye başka bir erişim (başka bir kopyası üzerinden de) paniktir
  (Rust `RefCell`, Swift sınıf özelliği kuralı). `a.değer` içeriğin değer kopyasını verir (okuma erişimi);
  `a.değer = yeni` içeriği bütünüyle değiştirir.
- Döngüsel yapılar `uygulama` profilinde çöp toplayıcıyla toplanır. `çekirdek` profilinde `Paylaşılan<T>` yoktur;
  yerine geçen model (kuşaklı tutamaç havuzu, sahiplik, bölge) öneri 006'nın deneyiyle seçilir (S2).
- Görevler arası aktarılamaz (K16); kilitli ya da atomik paylaşım eşzamanlılık önerisinin işidir.
- Bilinen bedel: `Paylaşılan<T>` kullanan kütüphane `çekirdek` profilinde kullanılamaz (çöp toplayıcı ister); profil
  denetimi bunu kütüphanenin kendi derlemesinde söyler. Kütüphane yazarı en alt profile yazmaya teşvik edilir
  (araştırma §2.3, D dili dersi).
- Yeni anahtar sözcük yok (`sınıf` kalıtım çağrıştırır, Entobi'de kalıtım yok; bölüm 7).

### 4.7 Kapanışlar

Kapanış değerleri kopyalayarak yakalar (bugünkü kural); değer anlamında bu artık gerçekten kopyadır (bölüm 1'deki
`yaz(f())` 1 yazar). `Paylaşılan<T>` yakalanırsa paylaşım sürer, tipte görünür. Yakalanan değişkene atama
(T026) "kapanış hücreleri" planıyla ayrıca çözülür; o plan değişkenin kendisini paylaşır, değeri değil, bu öneriyle
çelişmez. `değiştir` parametresi kaçan kapanışa yakalanamaz (4.3).

**Yakalanan değerin içine yazmak da T026'dır** (D0 bulgusu). Bugün T026'nın önerisi "değişen bir durum için bir dizi
ya da yapı kullanın" ve `testler/kapanis_ic.ent` bu kalıbı kullanıyor (`durum[0] += 1`). Değer anlamında kapanış
kendi kopyasına yazar ve kopya her çağrıda yakalandığı hâline döner: sessiz yanlış. Bu yüzden yakalanan değişkene
alan/indis yazması ve değiştiren yöntem çağrısı da T026 olur; önerisi `Paylaşılan<T>` (ya da hücreler gelince
`değişken`) olarak değişir.

### 4.8 Profiller ve açık kopya

Anlam her profilde aynıdır; profil yalnız örtük işlemi kısıtlar (K8, K18):

- `uygulama` ve `ayırmalı`: koleksiyon kopyası örtüktür (yazınca kopyala, O(1)).
- `çekirdek`: bellek ayırabilecek örtük kopya **hatadır**; `d.kopya()` açıkça yazılır (Mojo/Hylo'da açık kopya,
  Swift'te kopyalanamaz tipler). Sabit boyutlu yapılar (yalnız sayı, `mantık`, sabit boyutlu yapı alanları) her
  profilde örtük kopyalanır.
- `kopya()` her profilde geçerlidir ve anlamı değiştirmez (yalnız ayırmayı görünür kılar), K4 ile çelişmez.
- **Genel tipler:** profil kuralı çağrı yerinde değil **tanımda** denetlenir (K7). `çekirdek` profilinde derlenen
  genel kod `T`'yi örtük kopyalıyorsa `T`'nin örtük kopyalanabilir (ayırmasız) olduğunu bir kısıtla söylemelidir; yoksa
  `kopya()` yazar. Kısıtın adı ve yazımı genel tip kısıtları önerisinde (1.0 #4); bu öneri yalnız kuralı koyar.
  Böylece aynı genel kod her profilde aynı anlamı taşır, profil yalnız hangi programın kabul edildiğini belirler (K17).
  Kısıt sözdizimi gelene dek geçici kural tutucudur: `çekirdek` profilinde genel `T`'nin örtük kopyası hatadır
  (`kopya()` yazılır).

### 4.9 Uygulama

**VM (bugünkü yığın, çöp toplayıcılı).** Yapı, dizi ve harita yığında kalır; değer anlamı **paylaşım bitiyle yazınca
kopyala** olarak uygulanır. **Değişmez:** biti kurulu olmayan bir bileşik nesneye (yapı, dizi, harita) tam olarak bir
yer bakar. Bu değişmezi korumanın kuralı:
- Bir bileşik tutamacı bir yuvadan başka bir kalıcı yuvaya **her çoğaltıldığında** bit kurulur (O(1)). İstisna
  yalnız derleyicinin kaynağın öldüğünü kanıtladığı durumdur (geçici değer, son kullanım). Kanıt yoksa bit kurulur:
  eksik eniyileme yalnız fazla kopya getirir, yanlış anlam getirmez.
- **Okunur bağlamalar bit kurmaz.** Okunur parametre ve `her` bağlaması (4.3, 4.4) kaynağın erişim süresi içinde
  yaşar ve yazılamaz; kaynak o sürede değişemez. Bunlardan kalıcı ya da yazılabilir bir yuvaya geçen değer (atama,
  koleksiyona koyma, yakalama, **dönüş**) olağan kuralla bit kurar. Örnek: `d.dönüştür(fonksiyon(x) döndür x)` öğeyi
  döndürür; dönüş biti kurar, yeni dizi ile `d` öğeyi güvenle paylaşır.
- **Çoğaltma tablosu** (uygulamanın ilk adımı bu tabloyu kodla eşleyip her satıra bir "kopya sonra yazma kaynağı
  değiştirmez" testi yazmaktır; D0, bölüm 6):

| VM yolu (bugünkü ad) | Kaynak yerinde kalır mı | Kural |
|---|---|---|
| `Move`, yerel atama | kalır (son kullanım değilse) | bit; son kullanımsa taşıma, bit yok |
| `SetGlobal`, `GetGlobal` | kalır | bit (her iki yönde) |
| `GetIdx`, `GetMap`, `GetField`, `al(i)` ve öğe döndüren yerleşikler (`ilk`, `bul` vb.) | kalır | sonuç bit taşır; okunur bağlamaya giden argüman konumundaysa (4.3) bit yok |
| `SetIdx`, `SetField`, `ekle`, `araya`, harita yazımı | değer kaba girer | değer bir yerden geliyorsa bit; geçiciyse yok |
| `NewArr`/`NewMap` kurucu (`[s, s]`) | kalır | her öğeye bit |
| `IterArr`, `IterMap` (`her`) | kalır | okunur bağlama, bit yok; `her değiştir`'de yer. Gövde kabın köküne yazabiliyorsa (`erisim::body_writes`) kap ve öğe paylaşılır: döngü kabın giriş anındaki değerinde gezer |
| `anahtarlar()`, `değerler()`, harita anahtarı okuması | kalır | sonuç öğeleri bit taşır; anahtar kapta değiştirilemez, haritaya girerken bit |
| `Closure` (yakalama) | kalır | yakalanan her bileşik değere bit |
| Çağrı argümanı | kalır | okunur: kök kuralı (4.3); `değiştir`: yer geçer, bit yok |
| `Return` | parametre ya da yerden dönüyorsa kalır | sahipli yerel taşınır (bit yok); ödünç parametre ve döngü değişkeninden kopya (`Copy`); `değiştir` parametresi, yakalanan değer ve yerden dönüşte bit |
| Yerleşik geri çağrı (`dönüştür`, `süz`, `herBiri`, `indirge`, `sırala`) | kalır | öğe geri çağrıya okunur argüman; geri çağrının sonucu `Return` kuralıyla gelir; `indirge` biriktiricisi yerel değişken gibi |
| Alan varsayılanı, genel örnek | sabit ifade ya da kurucu | her değerlendirmede yeni nesne (bugün de böyle olduğu D0'da doğrulanır) |
| Web işleyicisi isteği, `oku`/`json` sonuçları | yeni nesne | bit yok |

- Yazma işlemi (alan/indis ataması, değiştiren yerleşik) hedefin bitine bakar; kuruluysa nesneyi sığ kopyalar,
  kopyanın bileşik alt değerlerinin bitini kurar, yeri yeni nesneye çevirir, sonra yazar.
- **Yer zinciri** (`a.b[i].c = x`): önce indis ve alan ifadeleri soldan sağa **bir kez** değerlendirilir; sonra
  kökten yaprağa inilir. Her basamakta çocuk paylaşılmışsa kopyalanır ve (artık tekil olan) ebeveyne geri yazılır,
  sonra bir basamak inilir; en sonda yapraktaki yazma yapılır. Ebeveyn her zaman önce tekilleştiği için geri yazma
  başka bir sahibi etkilemez. Bugün ayrık `SetIndex`/`SetField` komutları zinciri bu sırayla yürütecek biçimde
  üretilir (ya da tek bir yer yazma komutu eklenir; `validate` ve `disassemble` kapsamı, CLAUDE.md #5).
- **Çöp toplayıcı:** kopyalama ayırma yapar, ayırma toplayıcıyı tetikleyebilir; zincirdeki ebeveynler ve yeni kopya
  ayırmadan önce kök olmalı (`temp_roots`, TASARIM §6). Bit nesne başlığındadır; yuva yeniden kullanılırken sıfırlanır
  (yeni nesne her zaman tekil başlar). `ENTOBI_GC_STRES=1` her basamakta toplayarak bunu sınar.
- Bit yapışkandır (sayaç yok): eski sahip öldükten sonra kalan tek sahip de bir kez gereksiz kopya yapabilir. Bedel
  yazma başına bir dal ve paylaşım başına en çok bir fazla kopya; D2 ölçer. Başvuru sayımına geçmek (Swift, Koka)
  yerel derlemenin işidir.
- `değiştir` argümanı yerin kendisini geçirir (bugünkü tutamaç); okunur argüman bit kurmadan geçer, çünkü çağrı
  süresince çağıranın yeri değiştirilemez (4.4).
- **Ödünç yerden kopya hemen alınır** (D0 bulgusu). `değiştir` parametresi ve `değiştir öz` çağıranın yerini temsil
  eder. Ondan alınan kopya (`değişken önceki = öz`, `f(öz)`, `döndür öz`) nesneyi paylaşılmış işaretlerse ödünç
  yerin sonraki yazması kopyaya sapar ve değişiklik çağırana ulaşmaz. Bu yüzden kopya noktasında kaynak ödünç yerin
  kendisiyse bit kurulmaz, sığ kopya hemen alınır (`Copy`); ödünç yer yöntem boyunca tekil kalır ve ona yazmadan önce
  tekilleştirme gerekmez. Alt değerler (`öz.liste`) olağan kuralla paylaşılır.
- **Bileşik atama tabanı kopyalanmaz** (D0 bulgusu). Denetçi `a.b[i].c += x`'i `t = a.b[i]; t.c = t.c + x` diye
  indiriyordu; değer anlamında `t` bir kopyadır ve yazma kaybolur. Yer korunur, yalnız indis ifadeleri bir kez
  hesaplanıp yerellere alınır (`denetci.rs` `stable_place`).

**Yerel derleme (A, gelecekte).** Sabit boyutlu yapılar yerinde (yığıtta/alan içinde) durur, yerleşimi belli olur
(ABI: öneri 006 ve ELF prototipi). Koleksiyonlar `(adres, uzunluk, kapasite)` + `uygulama`'da başvuru sayımlı tampon,
`çekirdek`'te tekil sahip. Okunur ve `değiştir` parametreleri adresle geçer.

**Değişmeyen:** `metin` bugün de değişmez değerdir (paylaşılan, yalnız sona eklenebilen tampon, TASARIM §6); bu öneri
metne dokunmaz.

### 4.10 Tanılar

Kodlar deney kipinde uygulandı (13.12; `testler/deger/degistir_hatalar.ent` her birini sınar). Okunurluk
tanıları (T099–T101) yalnız değer kipinde; işaret ve yer tanıları (T096–T098, T102–T104) iki kipte de.

| Durum | Tanı | Makine düzeltmesi |
|---|---|---|
| Okunur parametre değiştiriliyor (`p.x = 1`, `d.ekle(…)`, `n = 2`) | T099: "'d' parametresi okunur; değiştirmek için imzada 'değiştir d' yazın" | imzaya `değiştir`; sonraki turda T096 çağrı yerlerine ekler (`entobi düzelt` tek çalıştırmada ikisini yapar). İsimsiz fonksiyonda düzeltme yok, yerel kopya önerilir |
| `değiştir` parametresine çağrıda `değiştir` yazılmamış | T096, çağrı yeri | `değiştir` ekler |
| `değiştir` olmayan parametreye `değiştir` yazılmış | T097 | işareti siler |
| `değiştir` argümanı bir yer değil (`f(değiştir g())`) ya da tipi parametreyle aynı değil; `değiştir öz` yöntemi geçici değer üzerinde | T098 | yok (öneri: önce değişkene al) |
| Örtüşen erişim: aynı çağrıda iki `değiştir` yer; ödünç (`her değiştir`, `değiştir m =`) sürerken ödünç verilen yere başka yoldan erişim | T102, iki erişim gösterilir | yok (öneri: `takas`, ara değişken, ödünç adı) |
| `öz`'ü değiştiren yöntemde `değiştir öz` yok | T100 | `değiştir öz` ekler |
| `sabit`, döngü değişkeni ya da `eşle` bağlamasının içi değiştiriliyor | T101 | döngü değişkenine `değiştir` ekler; sabit ve bağlamada öneri |
| `değiştir` yazılamayan yer: isimsiz fonksiyon ya da arayüz yöntemi parametresi, varsayılanlı parametre, `değiştir` parametreli fonksiyonun değer olarak kullanımı, en dış düzeyde bağlama | T103 | yok |
| Arayüzle uygulayan yöntem arasında `değiştir öz` uyuşmazlığı | T104 | yok |
| `çekirdek`'te ayıran örtük kopya | T105 (D4'te deney profiliyle uygulandı) | yer ifadesine `.kopya()` ekler; kapanış yakalamasında yok |
| **Değiştirilen kopya (U014, D1'de ölçüldü):** bir yerden alınan bileşik kopya (`m = h[k]`, `x = d.ilk()`, öğe döndüren fonksiyonun sonucu, döngü değişkeni) değiştiriliyor (doğrudan, değiştiren yöntemle ya da parametresini değiştiren fonksiyona verilerek) ama hiçbir yere gitmiyor: saklanmıyor, döndürülmüyor, geri yazılmıyor, saklayan bir fonksiyona verilmiyor | uyarı; kalıcı (göç uyarısı değil, yeni yazılan kodda da aynı yanlışı yakalar); program geneli parametre özeti (değiştirir/saklar, sabit nokta) + fonksiyon içi akış | yok; öneri "doğrudan yazın (`h[k].alan = …`) ya da geri yazın (`h[k] = x`)", döngüde "`her değiştir x d içinde`" |
| Aynı değer iki yere konmuş (`h[k] = r; d.ekle(r)`), biri üzerinden değiştirilip öteki okunuyor | henüz yok (D1'de 1 program); 1.0 öncesi ayrı uyarı adayı | yok; "paylaşım istiyorsanız Paylaşılan" |

## 5. Göç

1. **Derlenmeyen kod (çoğunluk, güvenli).** Parametre ve `öz` değiştirme artık hata; `entobi düzelt` imzaya ve çağrı
   yerlerine `değiştir` ekler (öneri 002'deki çok dosyalı düzeltme altyapısı). Taramaya göre model programlarının
   yaklaşık %11'i parametre, %8'i `öz` değiştiriyor; görev çözümlerinde %8 ve %14.
2. **Derlenen ama anlamı değişen kod (sessiz, tehlikeli).** Takma ad üzerinden değiştirme. Taramada neredeyse yok
   (model programlarında 0, çözümlerde 1), ama tarama yalnız `değişken b = a` biçimini görür; diziden alınan yapı
   (`p = d[0]; p.x = 6`), iki koleksiyonda tutulan aynı yapı gibi biçimler D1 deneyiyle sayılır. Bunlar için göç
   uyarısı (4.10) bir sürüm boyunca verilir. Uyarı fonksiyon içi analizdir: değerin başka fonksiyona kaçıp orada
   değiştirildiği biçimleri kaçırabilir; kaçırma oranı D1 ile ölçülür (D1 çıktı farkına bakar, kalıba değil).
3. **Gerçek paylaşım isteyen kod** `Paylaşılan<T>`'ye taşınır; düzeltme önerilir, otomatik yapılmaz (hangi değerin
   kimlik taşıdığı tasarım kararıdır).
4. 1.0 öncesi olduğu için edisyon yok (K14 1.0 sonrası); öneri 001 ve 002 gibi geçiş yolu + `düzelt` + eski yazımı
   hata yapan üç adım.

## 6. Deneyler (kabulden önce)

- **D0 — Değişmez testleri.** 4.9'daki çoğaltma tablosu `vm.rs` ve `kutuphane/uygulama.rs` ile eşlenir (eksik
  satır çıkarsa tabloya eklenir); her satır için "kopya alındıktan sonra kopyaya yazmak kaynağı değiştirmez" testi
  `testler/`e, `ENTOBI_GC_STRES=1` ile de geçerek. D1–D3 D0 geçmeden koşulmaz (yoksa ölçülen anlam uygulanmış anlam
  olmaz).
  **Sonuç (12.12.2026, tamam).** Deney kipi `ENTOBI_DEGER=1`: nesne başlığında paylaşım biti (`bellek.rs` `share`,
  `own`, `copy`), dört komut (`Share`, `Own`, `Copy`, `PushOwn`), üreticide kopya noktaları ve yer zinciri
  (`uretici.rs` `place_prepare`/`place_own`/`args_val`), yerleşiklerde öğe paylaşımı ve geri çağrı argümanları
  (`uygulama.rs` `call`, `vm.rs` `call_value`). 4.9 tablosunun her satırı `testler/deger/kopya_noktalari*.ent`
  içinde (3 dosya, 27 çıktı satırı; beklenenler her kopya noktasında `deepcopy` yapan Python eşleniğiyle doğrulandı) ve
  `tests/deger.rs` ile hem olağan hem `ENTOBI_GC_STRES=1` kipinde geçiyor. Olağan kip değişmedi: tam test takımı
  ve stres geçiyor, `olcum/` süreleri önce/sonra gürültü içinde (sunucu, 5 koşunun en iyisi). Deney kipinde
  `testler/` 143 programın 4'ü farklı çıktı veriyor, iç hata yok: `ornek_siparis` ve `gerileme_b22` parametre
  değiştiriyor (sınıf a), `gerileme_b14` takma adla döngüsel yapı kuruyor ve `kapanis_ic` kapanış durumunu yakalanan
  dizide tutuyor (sınıf c; 4.7). Deney kipinin hızı: `dizi` farksız (alıcısı yalın yerel olan `ekle` için
  `PushOwn`), `nesne` +%8. Kalan bedel deney kipine özgü: parametreler henüz okunur olmadığı için argümanlar
  paylaşılıyor ve salt okuyan yöntemde de alıcı tekilleştiriliyor; ikisi okunur parametre ve `değiştir öz` ile kalkar
  (D2 onlardan sonra ölçülür). D0'ın ortaya çıkardığı üç tasarım düzeltmesi 4.7 ve 4.9'a yazıldı (yakalanan değere
  yazma, ödünç yerden kopya, bileşik atama). Bilinen sınır: dışlayıcılık henüz denetlenmiyor (ödünç `öz` sürerken
  aynı nesneye küresel değişken üzerinden kopya alınırsa yazma kaybolur; 4.4'ün çalışma anı denetimi bunu panik
  yapacak).
- **D1 — Anlam farkı (göç uyarısının hakemi).** VM'e değer anlamını 4.9'daki gibi uygulayan geçici bir kip (`ENTOBI_DEGER=1`; denetçideki
  okunur parametre hatası kapalı) eklenir. `testler/`, görev çözümleri ve derlenen 2.021 model programı iki kipte
  koşulur (sınav kutusunda), çıktılar karşılaştırılır. Fark eden her program sınıflandırılır: (a) parametre ya da
  `öz` değiştirme (düzeltmeyle çözülür), (b) sessiz takma ad, (c) gerçek paylaşım ihtiyacı. Kabul eşiği: (b) sınıfının
  hepsini göç uyarısı yakalar. Sınır: D1 yalnız bütüncenin girdilerinde görünen farkı bulur; değişmez testleri (4.9
  çoğaltma tablosunun her satırı, D0) bunu tamamlar. D1 yalnız koşulan girdilerdeki farkı gösterir; rapor her fark
  eden programı göç uyarısının çıkıp çıkmadığıyla eşleştirir (fark var, uyarı yok = analiz deliği).
  **Sonuç (13.12.2026, tamam).** Betikler `sinav/deney/oneri005_d1.py` (üç kip: 0 olağan, 1 değer, 2 değer + bütün
  bileşik parametreler `değiştir` gibi, yani `düzelt` sonrası programın taklidi) ve `oneri005_d1_uyari.py`; koşu
  sunucuda, sınav kutusunda. Bütünce: 2.938 tekil model programı, derlenen 2.021.

  | Sınıf | Program | Anlamı | U014 alan |
  |---|---|---|---|
  | yok (0 = 1) | 1.598 | değişmiyor | 4 (%0,25) |
  | a (0 ≠ 1, 0 = 2) | 190 (%9,4) | parametre/`öz` değiştiriyor; `düzelt` çözer | 1 |
  | bc (0 ≠ 2) | 231 (%11,4) | sessiz anlam değişikliği | **230 (%99,6)** |
  | zaman aşımı | 2 | anlam farkı sayılmaz | 0 |

  Doğruluk: a sınıfında kip 2 çıktısı 173 programda beklenen çıktı, kip 1'de 0; bc sınıfında kip 0 216 programda
  doğru, kip 1/2'de 0. Yani anlam farkı olan programların hiçbiri değer kipinde doğru kalmıyor, sessiz sınıf da
  küçük değil: her dokuz programdan biri. bc'nin biçimi (metin taraması + uyarı konumları): kaptan kopya alıp
  değiştirme (`değişken m = h[k]; m.stok -= 1`, ~170 program) ve döngü değişkenini değiştirme (`her x d içinde
  x.alan = …`, ~35); kapanış ya da döngüsel yapı gibi gerçek paylaşım nadir. Yanlış alarmlar tek biçim: kopya
  yerel olarak sıralanıp yazdırılıyor (`kodlar = grup[ad]; kodlar.sırala()`); değer anlamında doğru bir uyarıdır
  ("kaynağı değiştirmez"), yalnız o programda zararsızdır. Kaçan tek program aynı nesneyi hem haritaya hem diziye
  koyup birinden değiştiriyor (4.10'un ikinci satırı; uyarının kapsamı dışında).
  Uyarının isabeti analizin dört parçasına dayanıyor (her biri ölçüyle eklendi, yakalama 169 → 230): öğe döndüren
  fonksiyonların sonucu da kopya sayılır (`bul(h, k)`), fonksiyonun hangi parametresini değiştirdiği ve hangisini
  sakladığı program genelinde sabit noktayla bulunur, yerelden yerele kopya kaçış sayılmaz (akış izlenir),
  bileşik argümanı olmayan yerleşiğin (`metin.böl`) ve `dene f()` ile alınan taze sonucun kopya olmadığı bilinir.
  **Tasarım sonucu.** (1) Kabul ölçütünün D1 yarısı 230/231 ile karşılanmadı sayılır: kalan program ayrı bir
  biçim, onu yakalayacak ikinci uyarı (4.10 ikinci satır) kabulden önce yazılır ya da bilinçli olarak dışarıda
  bırakılır (S-8). a sınıfının `düzelt` sonrası eski çıktıyı verdiği kip 2 ile doğrulandı (tanımı gereği). (2) U014 göç uyarısı değil kalıcı tanı olmalı:
  Python/Java/JS alışkanlığı yeni yazılan kodda da aynı yanlışı üretir (D3 bunu modellerle ölçer). (3) Sessiz
  sınıfın baskın biçimi tek bir kalıp (kaptan al, değiştir, geri yazma); tanı onarımını mekanik yapmak için yerel
  ödünç bağlama (`değiştir m = h[k]`, Hylo/Swift `inout` yerel karşılığı) 8. bölüme açık soru olarak eklendi.
- **Okunur parametre ve `değiştir` (13.12.2026, deney kipinde uygulandı).** Söz dizimi iki kipte de çalışır;
  `değiştir` bağlama duyarlı anahtar sözcüktür (ardından ad gelince niteleyici; `s.değiştir(…)` yöntemi ad kalır).
  - **Anlam: kopyala-içeri / kopyala-dışarı (Swift `inout`).** Çağrılan fonksiyonun parametreleri çağıranın argüman
    yazmaçlarında yaşar; yeni `CallOut` komutu dönüş değerini argümanlardan önceki yazmaca yazar, böylece
    parametrelerin son değerleri dönüşte yerinde kalır ve çağıran onları yerlerine geri yazar (ek kopya yok; tam
    sayı da, `d = []` yeniden ataması da doğru). Hata döndüren fonksiyonda geri yazma hata yolunda da yapılır
    (Swift gibi): `CallOut` iki durumda da sonraki komuttan sürer, hata `TestOut` + `Jmp` ile sınanır. Dışlayıcılık
    (4.4) bunu "yerin kendisini değiştirmek"le eşdeğer kılar. `değiştir öz` alıcısı tekilleştirilip ödünç verilir
    (`öz` atanamaz; geri yazma gerekmez).
  - **Okunur argüman** değer kipinde kopyasız ödünç verilir; kökü küresel değişkense ya da aynı çağrıdaki bir
    `değiştir` yeriyle aynı kökü paylaşıyorsa paylaşım biti kurulur (4.3'teki anlık görüntü kuralı:
    `ekleVeSay(değiştir d, d)` ikinci argümanda çağrı öncesi değeri görür). Parametreden alınan kopya hemen alınır.
  - **`her değiştir x d içinde`, `her k, değiştir v h içinde`, `değiştir m = yer` (S-8 kabul):** ad, denetçide her
    kullanımda yerin kendisine açılır (`d[i]`, `h[k]`); indisler bağlama anında bir kez gizli yerellere alınır
    (sonra değişen anahtar değişkeni ödünç verilen yeri kaydırmaz). Geri yazma gerekmez. `değiştir m` ödüncü, Rust'ın
    NLL'i gibi, `m`'nin son kullanıldığı deyimde biter; sonrasında kaba doğrudan erişilebilir.
  - Testler: `testler/degistir.ent` (iki kipte aynı çıktı), `testler/deger/degistir_anlam.ent` (değer kipine özgü),
    `testler/deger/degistir_hatalar.ent`; beklenenler Python eşleniğiyle doğrulandı. Olağan kip hızı değişmedi
    (sunucu yüklüyken 20 dönüşümlü koşunun en iyisi: `nesne` 0,461 → 0,457 sn, `fib` 0,215 → 0,188 sn).
  - **Bilinen sınırlar:** dışlayıcılığın çalışma anı denetimi (küresel değişken ve ileride `Paylaşılan` üzerinden,
    4.4) yok: `değiştir küresel` sürerken çağrılan fonksiyon aynı küresele yazarsa yazısı geri yazmayla ezilir.
    Arayüz yöntemi `değiştir` parametresi alamaz (yalnız `değiştir öz`). D1'in kip 2'si (bütün parametreler
    `değiştir` gibi) gerçek `değiştir` gelince kaldırıldı; D1 sonuçları `f445a08` ile yeniden üretilir.
  - Değer kipinde `testler/` 144 programın 67'si yeni kurallarla derlenmiyor (parametre, `öz` ya da döngü
    değişkeni değiştiriyorlar): `entobi düzelt` bunları tek çalıştırmada onarır (örnek: `değiştir öz`, imza ve çağrı
    yerine `değiştir`, `her değiştir`). D2 ölçüm programları da önce böyle onarılır.
- **D2 — Hız ve bellek.** `olcum/calistir.py` önce/sonra; ayrıca kopya sonrası yazma (en kötü durum) ve
  `ENTOBI_ISTATISTIK=1` ile ayırma sayısı. Ölçüt bölüm 2/7.
  **Sonuç (13.12.2026, ölçüt karşılandı; iki açık bedel).** Betik `olcum/deger_karsilastir.py` (olağan kip, değer
  kipi ve isteğe bağlı taban ikili dönüşümlü; en iyi süre ve `ENTOBI_ISTATISTIK` kopya sayısı; istatistik satırı
  artık ayırma ve kopya sayısını da verir). Değer anlamının sıcak yolları için `olcum/deger/` (öğe yöntemi, iç
  içe yer yazımı, `değiştir` çağrısı, `her değiştir` + geri çağrılı yerleşik, kopyala-sonra-yaz). Yerelde ölçüldü
  (sunucunun yük ortalaması 11–13 iken sonuçlar tutarsızdı), 9 koşunun en iyisi:

  | program | olağan | değer | fark | kopya |
  |---|---|---|---|---|
  | dizi / dongu / fib / harita / metin / nesne / sirala | — | — | +%1,3 / −%0,4 / ≈0 / +%2,3 / +%1,2 / +%2,3 / +%0,7 | 0 |
  | deger/oge_yontem (dizideki yapının iki yöntemi) | 0,281 | 0,292 | +%4,0 | 0 |
  | deger/degistir_cagri (`değiştir` + okunur büyük dizi) | 0,207 | 0,219 | +%6,0 | 0 |
  | deger/ic_ice (yalnız iç içe yer yazımı) | 0,179 | 0,207 | +%15,7 | 0 |
  | deger/her_degistir (`her değiştir` + `dönüştür`/`süz`) | 0,210 | 0,405 | +%93 | 2,99 milyon |
  | deger/kopya_yaz (1.000 öğelik diziyi kopyalayıp yazmak) | 0,004 | 0,234 | en kötü durum | 200 bin |

  Olağan kipte gerileme yok (tabana, 2eed048'e göre −%2,6 … +%2,9, gürültü). Ölçüm takımındaki her programda fark
  ≤ %5 (`fib`'in +%4,6'sı tekrarında %0 çıktı; kodu iki kipte aynı). D2 dört sorun buldu, üçü düzeltildi:
  1. **Küresel kökten okunur argüman kareseldi.** Paylaşım biti yapışkan olduğu için `f(küresel)` sonrası ilk
     yazma bütün diziyi kopyalıyordu (20 bin turda 0,001 → 0,864 sn, 1,5 GB kopya). Düzeltme: `erisim.rs`
     `global_writes` her fonksiyonun (çağırdıklarıyla, sabit noktaya kadar) yazabileceği küreselleri hesaplar;
     bilinmeyen çağrı (fonksiyon değeri, arayüz, değişkendeki geri çağrı) "hepsi" sayılır, `sabit` hiç. Bit
     yalnız çağrılan o küresele yazabiliyorsa kurulur (0,001 sn, kopya yok;
     `testler/deger/kuresel_okunur.ent` dolaylı, geri çağrılı ve fonksiyon değerli yazmada anlık görüntüyü sınar).
  2. **Yerleşik geri çağrısına giden öğe paylaşılıyordu** (D0'dan, isimsiz fonksiyon parametresi yazılabilirken
     gerekliydi; `her_degistir`'de turda öğe başına 2 kopya). Parametreler artık okunur, ondan kopya hemen
     alınıyor: `call_value` bit kurmaz. Geri çağrı yerleşiğin küresel alıcısına yazabiliyorsa alıcı paylaşılır
     (`testler/deger/geri_cagri.ent`). Kopya 5,98 → 2,99 milyon.
  3. **Yer zinciri her basamakta `Get` + `Own` + `Set` üretiyordu** (geri yazma koşulsuz; haritada her seferinde
     karma ekleme) ve bileşik atama yeri iki kez okuyordu. Düzeltme: birleşik `OwnIdx`/`OwnMap`/`OwnField`/
     `OwnGlobal` (kabı ve öğeyi tekilleştirir, yalnız tutamaç değişince geri yazar); sağ taraf yan etkisizse
     (`h[k].adet += 2`) yer önce tekilleştirilir ve sağ taraftaki aynı yer yapraktan okunur; `own`'un sık yolu
     yalnız bit okur. `ic_ice` +%93 → +%16, `oge_yontem` +%57 → +%4.
  4. **`indirge` ile kap biriktirmek kareseldi.** Geri çağrının parametresi okunur, biriktiriciyi büyütmek için
     kopya gerekir (`değişken b = a; b.ekle(x); döndür b`): 20 bin öğede 0,001 → 0,697 sn. Swift'te de aynıdır
     (`reduce`; çözümü `reduce(into:)`). Düzeltme S-9 (bölüm 8): `değiştir` biriktirici, 0,001 sn, kopya yok.

  İkinci tur (aynı gün) iki bedel daha buldu ve giderdi:
  5. **Yerel değişken döndürülünce paylaşılıyordu**: çağıranın ilk yazması bütün diziyi kopyalıyordu (`yap()`
     2.000 kez çağrılıp sonucu büyütülünce 2.000 kopya). Sahipli yerel artık taşınır; `değiştir` parametresi ve
     yakalanan değer (nesneye başka yer de bakar) ile ödünç değerler hariç. 2.000 → 0 kopya.
  6. **`her x d içinde` her öğeyi paylaşıyordu** (D0'dan, döngü değişkeni yazılabilirken). Okuyup sonra güncelleyen
     her döngü çifti (simülasyon kalıbı) bütün öğeleri kopyalatıyordu. Değişken artık okunur ve ödünç: gövde `d`'nin
     köküne yazmıyorsa bit yok. Yazıyorsa kap da paylaşılır ve döngü giriş anındaki değerde gezer (önceden gövdenin
     `d.ekle` yapması döngüyü sonsuza götürüyordu; olağan kipte hâlâ öyle, anlam farkı listesine girer).
     `testler/deger/odunc_dongu.ent`.

  Olağan kipte tabana göre fark, CPU süresiyle (25 koşunun en iyisi) ±%5 içinde ama komut sırasıyla oynuyor: yeni
  komutları `Op` sıralamasının ortasına koymak `dizi`/`nesne`'yi +%6, sona koymak `dongu`'yu +%5 kaydırdı;
  döngü dışı yardımcıya taşımak ikisini de kötüleştirdi. Olağan kipin çalıştırdığı kod değişmediği için bu
  yorumlayıcı döngüsünün kod yerleşimidir; ayırmak komut sayacı ister (sunucuda `perf_event_paranoid=4`). Komutlar
  sonda bırakıldı (mevcut komut numaraları değişmez).
  Kalan bilinen bedel: `süz` sonucu seçilen öğeleri kaynakla paylaşır; bit yapışkan olduğu için sonuç ölse de
  kaynağa sonraki yazma her paylaşılmış öğeyi bir kez kopyalar (`her_degistir`'deki 2,99 milyon kopyanın tamamı;
  ölçüt 4'ün "paylaşım başına en çok bir kopya"sı içinde). Başvuru sayımı (yerel derleme) ya da son kullanım
  çözümlemesi bunu kaldırır. En kötü durum: 1.000 öğelik dizinin kopyası ≈ 1,2 µs (öğe başına ≈ 1,2 ns).
- **D3 — LLM.** Rehber güncellenir (bölüm 8'in yerine ≈ 1 bin harf), sınav Sonnet ve Haiku ile koşulur; K1 ve K2'de
  değişim, `değiştir` tanılarının onarım turunda düzelme oranı. Ek olarak takma ad görevleri (Python alışkanlığının
  sessiz yanlışa döndüğü yerler) için 3–5 yeni görev.
  **Hazırlık (13.12.2026).** Rehber çeşidi asıl rehberden üretilir (`sinav/deney/rehber_deger.py`: her değişim
  tam bir kez eşleşmeli, çeşitteki örnekler değer kipinde uyarısız derlenmeli; +2,7 bin harf: §4 `her değiştir`,
  §5 okunur/`değiştir` parametre ve kapanış, §6 değer anlamı, §8 `değiştir öz`, §11 örnek, Python tablosuna beş
  satır, `indirge` biriktiricisi). Koşucu `--deger --rehber`; K3 geri bildirimi artık derleyici uyarılarını da
  gösterir (U014 program çalışınca basılıyordu, model görmüyordu). Başvuru çözümleri değer kipinde: 72 görevin
  46'sı doğru, 22'si derlenmiyor (T100 120, T099 13, T101 4; 15 görevdeki 15'er T100 standart `json` modülündendi,
  `düzelt` ile onarıldı), 4'ü sessiz yanlış ve dördü de U014 alıyor. Verilen sürücülerin hiçbiri bozulmuyor.
  Hazırlıkta bulunan açık: kapanışın yakaladığı değere yazmak (`r.ekle(1)`) sessizce kayboluyordu (4.7 tanımlıydı,
  uygulanmamıştı); artık T026 (`testler/deger/kapanis_yazma.ent`). Taban: 12.12 koşuları (rehber farkı yalnız
  istatistik satırı) Sonnet K1 %94, Haiku K1 %88 (k=5).

  **Sonuç (13.12.2026).** Koşular `sinav/sonuclar/2026-12-1[23]-*`; karşılaştırma `sinav/deney/oneri005_d3.py`
  (görev düzeyinde önyükleme, %95 aralık).
  - *Görev kusuru.* Hazırlıktaki "verilen sürücülerin hiçbiri bozulmuyor" yanlıştı: `modul_01`'in sürücüsü depoyu
    okunur parametreyle bir fonksiyona veriyordu; doğru çözüm (`değiştir öz`) sürücüde T099 veriyor, model sürücüyü
    değiştiremiyordu. Haiku 5/5 takıldı; Sonnet 5/5 stok tablosunu dosyada tutarak dolandı (yöntemler `öz`ü
    değiştirmiyor). Sürücü düzeltildi (61faa94, kör inceleme yenilendi; 11 sürücülü görevin başkasında yok).
    Düzeltilmiş görevde iki model × iki kip 5/5 ilk denemede doğru; değer kipinde ikisi de `değiştir öz`'ü
    kendiliğinden yazdı. Aşağıdaki karşılaştırmalar `modul_01` hariç 71 görev.
  - *Sonnet:* K1 %94 → %92 (−1,4; −4,2…+1,4), K2 −2,0 (−3,9…−0,3), K3 −1,4 (−3,1…−0,3).
  - *Haiku:* olağan kip iki koşu (12.12 ve aynı commit'le tekrarı) K1 %87 ve %85 (aralarında −2,0; −7,0…+3,1).
    Değer 12.12 K1 %79: iki tabana göre −7,5 (−13,5…−2,1). Düşüş yedi görevde toplanıyordu (üçü iki tabanda 5/5,
    değerde 0/5; hatalar sıradan: `son`'u ad yapmak, `||`, taşma). Ayırma (aynı yedi görev, üç kol aynı anda,
    `sinav/deney/oneri005_d3_ayirma.sh`): olağan 27/35, değer rehberi + olağan kip 30/35, değer rehberi + değer
    kipi 32/35; 12.12 değer koşusu aynı görevlerde 10/35. Düşüş ne kipten ne rehber metninden: koşu etkisi.
    Değer kipi tam tekrarı (`2026-12-13-haiku-deger-tekrar`, 61faa94; rehber çeşidinde ayrıca `kopya()` cümlesi):
    K1 %86, iki tabana göre −0,1 (−4,1…+3,7); K2 −1,8 (−4,8…+0,6); K3 −1,3 (−3,2…+0,3). İki değer koşusu birlikte
    K1 −3,8 (−7,9…−0,0), K2 −2,3 (−4,2…−0,6), K3 −0,8 (−2,0…+0,1): ilk koşunun düşüşü tekrarlanmadı, küçük bir
    düşüş ise dışlanamıyor. Tekrarda değer tanısı 3 (T099 2, T101 1), üçü de onarıldı; sessiz yanlış yine 0.
  - *Değer anlamı tanıları* ilk denemede: Sonnet 0, Haiku 2 (T099, T101); ikisi de sonraki turda onarıldı. Takma
    ad görevlerinde (80 iş) ve düzeltilmiş `modul_01`'de 0. Çağrı yeri işaretinde (T096–T098) hiç hata yok.
  - *Sessiz yanlış:* değer koşularında doğru bitmeyen her program olağan kipte de aynı vakalarda yanlış (karşı
    olgu, iki model): değer anlamından gelen sessiz yanlış 0. İlk denemede derlenip yanlış Sonnet 1 → 5, Haiku 5 →
    10; hiçbirinde U014 yok, hepsi iki kipte aynı (ebob/ekok taşması, takvim ve JSON mantığı).
  - *Takma ad görevleri:* K3'te 80/80. Modeller beklenen tuzaklara düşmedi: `tipler_10`'da çocukları adla
    bağladılar, `koleksiyon_09`'da olağan kipte 10/10 `.kopya()` yazdılar. Elle yazılmış saf `tipler_10` çözümü
    (aynı değeri iki yere koyup birinden büyütmek) değer kipinde tanısız yanlış; modeller üretmedi, 4.10 tablosundaki
    uyarı adayı açık kalır.
  - *Kabul ölçütü 3:* Sonnet K1 tuttu. Haiku: ilk koşuda tutmadı, tekrarda tuttu; birleşik aralığın üst ucu 0'da (sınırda). Onarım ≥ %90: iki koşuda 5/5 tuttu, ama örnek küçük: rehber çeşidiyle
    modeller `değiştir`'i baştan doğru yazıyor. S-1 (`f(değiştir x)`) bu sonuçla kapanır.
  - *Yöntem dersi:* aynı ayarla iki koşu görev düzeyinde 10/35 ↔ 32/35 ayrışabiliyor; tek koşu içindeki
    önyükleme aralığı bunu görmez. K1 farkı ancak koşu tekrarıyla kesinleşir (`belgeler/LLM_SINAVI.md` §9).
- **D4 — Sistem şekli.** `çekirdek` profiline benzer bir sınama: yalnız sabit boyutlu yapılardan oluşan bir dizi
  (sayfa tablosu girdileri) üzerinde yerinde güncelleme; örtük kopya tanısının doğru yerde çıkması (yerel derleme
  gelene dek yalnız denetçi düzeyinde).

  **Sonuç (13.12.2026, ölçüt karşılandı).** Deney profili `ENTOBI_PROFIL=çekirdek` (değer kipini de açar; profilin
  kalıcı yazımı öneri 006'nın işi). Tanı üreticide konur: üretici bir bileşik değeri ikinci bir sahibe geçirirken
  (paylaşım biti ya da `öz`den hemen kopya) ve gövdesi kaba yazan döngünün girişinde, tip sabit boyutlu değilse
  T105 verir. Böylece tanı VM'in gerçekten kopyalayacağı yerle aynıdır; denetçide ikinci bir kural kopyası yoktur.
  Sabit boyutlu: sayı, `mantık`, bunlardan oluşan yapı, çeşit ve `T?` (`uretici::fixed_size`). Makine düzeltmesi
  yer ifadesine `.kopya()` ekler (`entobi düzelt`; üretici tanılarının düzeltmeleri artık toplanıyor).
  - `testler/deger/cekirdek_sayfa_tablosu.ent`: 512 girdilik sayfa tablosu, eşleme, adres çevirme, erişim/kirli
    bitleri, saat algoritmasıyla kurban seçimi (`her i, değiştir g`). Profilde sıfır tanı; 20 bin çeviride
    **çalışma anında sıfır kopya** (`//! kopya:` satırı `ENTOBI_ISTATISTIK`'ten denetler). Tek kopya bilerek
    yazılan "yazmadan önceki hâl" (`değişken eski = öz.girdiler[s]`, ardından öğeye yazma): sabit boyutlu olduğu
    için profil serbest bırakır; VM'de yapı yığında durduğundan bir yığın kopyası, yerel derlemede yazmaç kopyası.
    Kalan 20.547 ayırma `Çeviri` çeşit değerleri (sabit boyutlu; yerel derlemede ayırmasız).
  - `testler/deger/cekirdek_hatalar.ent`: altı örtük kopya (ödünç parametreden yer dönüşü, yapı ve alan
    ataması, kaba koyma, gövdesi kaba yazan döngü, kapanış yakalaması) doğru satırda T105; sabit boyutlu kopya,
    açık `kopya()`, sahipli yerelin dönüşü, okunur argüman tanısız. `düzelt` beşini `.kopya()` ile onarır.
  - Bu deneyle gelen dil eki: `kopya()` harita ve yapıda da var (önce yalnız dizide). Profilin "açık kopya" kuralı
    ve U014'ün bilerek alınmış kopyayı susturması buna dayanır; yapının kendi `kopya` yöntemi önceliklidir. Olağan
    kipte sığ (Python `copy.copy`), değer kipinde bağımsız değer. Testler `testler/kopya_yapi_harita.ent`,
    `testler/deger/kopya_acik.ent`.
  - Kapsam dışı (öneri 006): genel `T`'nin tanımda denetimi (burada örnek başına, üretilen kodda), açıkça
    ayırma yapan yerleşiklerin (`süz`, `dönüştür`, `ekle` büyütmesi) profil sözleşmesi, `metin` ve çöp toplayıcısız
    çalışma anı.

**Karar (kullanıcı, 22.12.2026):** D0–D4 sonuçlarıyla değer anlamı varsayılan olacak; önce dışlayıcılığın çalışma
anı denetimi (4.4) uygulanır.

**Varsayılana geçiş (22.12.2026).** `ENTOBI_DEGER=0` geçici dönüş yoludur. Göçün ölçümü:
- Olağan 71 testin 12'si kırıldı. 76 sınav çözümünün 57'si hiç değişmeden, 9'u yalnız `düzelt` ile geçti, 10'u elle yazıldı
  (kaptan alıp değiştirmek, çalışanın bölümüne nesneyle bağlanmak, ağaçta aşağı yürüyen değişken). Beklenen çıktıların hiçbiri
  değişmedi.
- Uyarısız tek sessiz fark sipariş örneğindeydi: `ü = katalog.al(kod)`, `ü.stok -= adet`, sonra `Kalem(ü, adet)`. Kopya bir yere
  konduğu için U014 susuyor (bilerek: alıp değiştirip saklamak olağan bir kalıptır), stok düşümü kayboluyordu.
- **Bulunan hata:** değer kendi içine konunca (`k.d.ekle(k)`, `k.d[0] = k`, `k.d[0].d = k.d`, `k.d[0].d.ekleHepsi(k.d)`) nesne kendini
  içeriyordu: yer, sağ taraf paylaşılmadan önce tekilleştiriliyordu. Düzeltildi (`reads_above`, `val_before_own`). Elle yazılmış
  testler yakalamamıştı; rastgele program sınaması eklendi (`sinav/deney/deger_bulanik.py`): 3000 programın 120.000 adımında
  Python derin kopya modeliyle fark yok.
- **Atamada panik sırası** (`v[i][j] = e`): önce bütün indis hesapları soldan sağa; sonra `e` yalın bir okumaysa yerin üst basamakları (`v[i]`), `e`, en son yazılan öğe;
  `e` çağrı içeriyorsa önce `e`, sonra yer. Yan etki sırası değişmez. İki tarafı da sınır dışı olan bir atama her durumda aynı satırda durur, yalnız iletide adı geçen indis
  değişir (`testler/panik_atama_sira.ent`). `v[i][j] = …` yolunu yavaşlatmamak için böyle bırakıldı.

## 7. Reddedilenler

- **Başvuru kalsın, ayrıca değer yapısı eklensin** (C# `struct`/`class`). İki yapı türü; C#'ın kendi yönergesi
  değişebilir değer tipinden kaçınmayı öğütlüyor; varsayılan yanlış tarafta kalır (sistem kipi ve eşzamanlılık
  değeri ister). K4 ile çelişir.
- **Rust sahipliği ve yaşam süreleri.** S2'de oybirliğiyle reddedildi (öğrenme eğrisi, insan ve LLM için en zor kısım).
- **Kopyasız saf değişmez değerler** (Elm, Koka'nın kullanıcı yüzeyi). Yerinde değiştirme dilin tamamında yasaklanır;
  çekirdek kodu ve döngüsel algoritmalar için ergonomi kaybı. Koka'nın yerinde yeniden kullanımı bir uygulama fikri
  olarak 4.9'da var.
- **Hevesli derin kopya** (her atamada O(n)). Gizli doğrusal maliyet; ölçüt 4.
- **`sınıf` / `nesne` anahtar sözcüğüyle kimlikli tür tanımı.** Kalıtım çağrışımı; aynı yapı hem değer hem kimlik
  olarak kullanılamaz hâle gelir. `Paylaşılan<T>` herhangi bir değeri paylaşır, yeni sözcük getirmez.
- **Çağrıda işaretsiz `değiştir`** (Mojo `mut`). Çağrıyı okuyan argümanın değiştiğini göremez (ölçüt 2).
- **Çağrıda `&x`** (Swift, Hylo). Kısa ama C/C++/Rust'ta "adres" anlamı taşır; tanımdaki sözcükle aynı sözcük öğrenmeyi
  kolaylaştırır. Açık soru S-1'de yeniden tartışılabilir.

## 8. Açık sorular

- **S-1** Çağrı yeri işareti: `f(değiştir x)` (öneri; Codex 2. turda aynı görüşte) mı, `f(&x)` mi? D3 onarım turu
  başarısı düşük çıkmazsa kapanır. **Kapandı (13.12.2026, D3):** `f(değiştir x)`; iki modelde 360'ar yörüngede
  çağrı yeri işareti tanısı (T096–T098) hiç çıkmadı.
- **S-2** (1. turda daraltıldı) `Paylaşılan<T>` için `==` yok; `aynıNesneMi`, `kimlik()`, `.değer ==`. Açık kalan:
  `Paylaşılan` alanı olan bir yapının `==`'si (S-6) ve `NesneKimliği`nin yazdırılması.
- **S-3** (2. turda karar: var) `her değiştir x d içinde`. İndisli döngü de çalışır ama indis ve uzunluk tekrarı
  hata kaynağı; K4 için rehber öğeyi değiştirirken yalnız `her değiştir`'i öğretir.
- **S-4** (2. turda karar: kısayol yok) Okunur parametreyi değiştirmek için `değişken yerel = p`. Swift'in `var`
  parametresi SE-0003'te kaldırıldı.
- **S-5** (2. turda yön: evet) `çeşit` durum alanları `eşle değiştir v` kolunda yerinde değiştirilebilir; sözdizimi
  (`eşle değiştir v` mi, kol başına mı) uygulamada kesinleşir.
- **S-6** (2. turda karar: katı) `Paylaşılan<T>` alanı olan yapının, çeşidin, dizinin `==`'si yoktur (tanı alanı
  gösterir); kimlik sessizce yapısal eşitliğe karışmaz. Gerekirse kullanıcı karşılaştırma yöntemini yazar.
- **S-7** 1.0 öncesi kesinleşmesi gereken ama bu önerinin dışında kalanlar: sabit boyutlu yapıların yerleşimi ve
  ABI, açık taşıma ve kopyalanamaz tipler (öneri 006), `dilim<T>` görünümü (Go dersi: sahip olan `dizi` ile ikinci
  sınıf, saklanamayan görünüm ayrı tip). Bu öneri bunların hiçbirini kapatmaz; 1.0 listesine ayrı maddeler olarak
  girer (`ACIK_ISLER.md` 1.0 listesi #12–#14).
- **S-8** (D1'den; 13.12'de karar: var, uygulandı) Yerel ödünç bağlama: `değiştir m = h[k]` ile `m` kabın öğesinin kendisi olur, ona yazmak
  kaynağa yazar (Hylo'nun `inout` bağlaması, Swift'te `modify` erişimcisi; Rust'ta `let m = &mut h[k]`). D1'deki
  sessiz sınıfın baskın kalıbını (kaptan al, değiştir) tek sözcükle onarır, U014'ün makine düzeltmesi olur.
  Bedeli: ödünç sürerken kaba dokunmak dışlayıcılık hatası (4.4), bağlamanın ömrü blokla sınırlı. Ayrıca iki yere
  konmuş aynı değer için ikinci uyarı yazılsın mı (D1'de 1 program)?
- **S-9** (D2'den; 13.12'de karar: `değiştir` biriktirici, uygulandı) `indirge` ile kap biriktirmek kareseldir (geri çağrının parametresi okunur, biriktiriciyi
  büyütmek için tam kopya gerekir; 20 bin öğede 0,697 sn, olağan kipte 0,001). Swift aynı sorunu `reduce(into:)` ile
  çözdü: biriktirici `inout`. Öneri: `d.indirge([], fonksiyon(değiştir t: dizi<tam>, x: tam) t.ekle(x) son)`;
  fonksiyon tipine `değiştir` parametre girer (bugün T103), yalnız `indirge`'nin biriktiricisi için. Seçenek:
  ayrı bir yerleşik (`biriktir`).
  **Uygulama:** fonksiyon tipine `değiştir` girmedi. Denetçi yalnız `indirge`'nin ikinci argümanı olan isimsiz
  fonksiyonda ilk parametreye `değiştir` izni verir. Parametre yazılabilir yerel olur, değersiz `döndür` ve
  gövdenin sonu biriktiriciyi döndürür, dışa görünen tip `fonksiyon(T, E) -> T` kalır (yerleşik değişmedi).
  Üretici biriktiriciyi sahipli sayar (yazmadan önce tekilleştirir, başlangıç değeri bir değişkense ilk adımda
  bir kez kopyalanır) ve dönüşte taşır; yerleşik biriktiricinin eski değerini bir daha okumaz. Tanılar:
  okunur biriktiriciyi değiştirmek T099 ("yerinde büyütmek için 'değiştir t' yazın"), dönüş tipi ya da değerli
  `döndür` T103/T022, başka parametrede ya da başka yerleşikte `değiştir` T103. Testler
  `testler/deger/biriktirici.ent`, `biriktirici_hatalar.ent`, `testler/degistir.ent` (iki kipte).

## 9. Kabul ölçütleri

1. D0 testleri geçer. D1: koşulan bütüncede sessiz anlam değişikliği sınıfındaki her program göç uyarısını alır; parametre/`öz` sınıfındakilerin hepsi
   `düzelt` sonrası eski çıktıyı verir.
2. D2: ölçüm takımında gerileme ≤ %5 (her ölçüm ayrı); en kötü durum kopyası belgelenir.
3. D3: Sonnet ve Haiku'da K1 rehberli ilk deneme oranı %95 güven aralığı içinde düşmez; `değiştir` tanılarının onarım
   turunda düzelme oranı ≥ %90.
4. Test takımı `ENTOBI_GC_STRES=1` dahil geçer; `vm.rs` güvenlik değişmezleri (TASARIM §5) güncellenir ve yeni
   `unsafe` varsa değişmezi yazılır.
5. Rehber §8, kılavuz ve `llms` metni güncellenir; rehber örnekleri derlenir.

## 10. Eleştiri turları

**1. tur (12.12.2026, Codex `gpt-6-luna`; soru `tartisma-2026-10-31/oneri005_soru.md`, cevap `codex_oneri005.md`).**
Kabul edilip işlenenler: kopyanın tip tip tanımı (4.1); okunur parametrenin anlamı "anlık görüntü" ve geri çağrı /
küresel yolu (4.3); çalışma anı dışlayıcılık kapsamı (4.4); paylaşım biti değişmezi, çoğaltma envanteri, yer zinciri
algoritması ve toplayıcı kökleri (4.9); `Paylaşılan` erişim süreleri ve `==` yerine `aynıNesneMi`/`kimlik()` (4.6,
S-2); genel tiplerde profil kuralının tanımda denetlenmesi (4.8); göç uyarısının veri akışı tanımı ve kaçırma oranının
D1 ile ölçülmesi (4.10, 5, 6); 1.0 öncesi dış bağımlılıklar (S-7).
Reddedilenler (1. tur): "`değiştir d[0]` ile `değiştir d[1]` örtüşmez": Swift de indisli erişimi bütün koleksiyona erişim sayar
ve `swap(&a[0], &a[1])`'i reddeder (`swapAt`); kural korundu, gerekçesi 4.4'e yazıldı. "D1 yalnız kalıp arıyor": D1
çıktı karşılaştırmasıdır; kalıp taraması göç uyarısındaydı, orada düzeltildi. Codex S-1…S-6'yı metinde göremediğini
yazdı (bölüm 8'de vardı); verdiği tercihler başka sorulara eşlendiği için kayda alınmadı, 2. turda yeniden sorulur.

**2. tur (12.12.2026, Codex `gpt-6-luna`; soru `oneri005_tur2_soru.md`, cevap `codex_oneri005_tur2.md`).**
Kabul edilip işlenenler: kapanış hücresinin değer kopyasından ayrılması (4.1); okunur argümanda kök kuralı (4.3);
döngü, geri çağrılı yerleşik ve `Paylaşılan` için erişim süreleri ve birimi (4.4); genel tiplerde geçici tutucu kural
(4.8); çoğaltma tablosu, okunur bağlamaların bit kurmaması, geri çağrının öğeyi döndürmesi (4.9); D0 değişmez
testlerinin D1–D3'ten önce gelmesi ve D1 raporunun her farkı uyarıyla eşleştirmesi (6, 9); S-3, S-4, S-5, S-6 kararları;
S-7'deki konuların 1.0 listesine ayrı madde olarak girmesi.
Süren anlaşmazlık: indisli `değiştir` erişiminin bütün koleksiyona erişim sayılması. Codex "genel bir takas
işlevini gereksiz daraltıyor" dedi. Kural korundu: Swift (`swapAt`), Rust (`split_at_mut`, `swap`) ve Hylo aynı
yerde durur; `d[i]`, `d[j]` için örtüşmezlik ancak `i ≠ j` çalışma anında bilinebilir ve dışlayıcılık yerellerde
tamamen derleme anı kalmalı (4.4). İki öğeye birlikte erişen algoritma bütün diziyi `değiştir` alıp indislerle çalışır
ya da `d.takas(i, j)` kullanır. D3'te ajanlar bu kurala sık takılırsa yeniden açılır.
Codex'in "deneylere hazır değil" görüşü D0 olarak işlendi: öneri D0 ile başlayan deney aşamasına geçer.

## Kaynaklar

- Swift: https://docs.swift.org/swift-book/documentation/the-swift-programming-language/classesandstructures/ ·
  https://docs.swift.org/swift-book/documentation/the-swift-programming-language/memorysafety/ ·
  https://swift.org/blog/swift-5-exclusivity/ ·
  https://forums.swift.org/t/enabling-run-time-exclusivity-checking-in-release-mode/17626 ·
  https://forums.swift.org/t/why-is-array-copy-on-write-getting-triggered-in-this-code/43914 ·
  https://github.com/apple/swift/issues/56451 ·
  https://github.com/swiftlang/swift-evolution/blob/main/proposals/0390-noncopyable-structs-and-enums.md ·
  https://github.com/swiftlang/swift-evolution/blob/main/proposals/0377-parameter-ownership-modifiers.md ·
  Swift deposu `docs/proposals/InoutCOWOptimization.rst` (Debian kaynak paketi swiftlang 6.1.3 üzerinden okundu)
- Hylo: https://docs.hylo-lang.org/language-tour/functions-and-methods · Racordon ve ark., *Implementation strategies
  for mutable value semantics*, JOT 21(2), 2022, ön basım https://arxiv.org/abs/2106.12678 ·
  https://github.com/hylo-lang/hylo
- Mojo: https://mojolang.org/docs/manual/values/ownership · https://mojolang.org/releases/v1.0.0/
- C#: https://learn.microsoft.com/en-us/dotnet/standard/design-guidelines/choosing-between-class-and-struct ·
  https://learn.microsoft.com/en-us/dotnet/csharp/language-reference/builtin-types/struct
- Go: https://go.dev/blog/slices-intro · https://go.dev/blog/loopvar-preview
- Vale: https://verdagon.dev/blog/generational-references · https://github.com/ValeLang/Vale
- Koka: https://www.microsoft.com/en-us/research/publication/perceus-garbage-free-reference-counting-with-reuse-2/
- Doğrulanamayanlar (alt ajan): Swift dışlayıcılık denetiminin yüzde maliyeti, Hylo "remote parts" ayrıntısı ve JOT
  makalesinin sayısal bulguları, Mojo origins ayrıntısı, C# CS1612, Vale deposunun arşiv durumu, LLM'de takma ad
  hatası ölçen çalışma (bulunamadı).
