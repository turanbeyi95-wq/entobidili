# Öneri 039 — `yok` bilgisi akışı izler; `?? döndür`

Durum: **kabul** (27.12.2026) · Dayanak: ACIK_ISLER T2 ve "küçük işler" 1; LLM sınavında takılınan yerlerden

**Sorun.** Denetçi `eğer x == yok ise döndür 0 son` satırından sonra `x`in `yok` olmadığını biliyor, ama şunları bilmiyor:

```entobi
eğer z == yok ise
    z = 0
son
döndür z + 1            // T057: 'tam?' ve 'tam'

eğer k.ad != yok ise
    yaz(k.ad.uzunluk()) // T031

döngü z == yok iken
    z = sor()
son
yaz(z + 1)              // T057
```

Yazan haklı, program doğru, dil reddediyor. Yazan da `?? 0` ekleyip susturuyor: gerçek bir `yok` gelirse artık sessizce 0 olur.

Ayrıca `sabit z: tam? = 3` tanımlanıp `eğer z != yok ise` içinde `z = 4` yazılınca sabit değişiyordu (T027 çıkmıyordu). Bu bir hataydı.

## 1. Kural

Denetçi programın her noktasında **`yok` olmadığı bilinen yerlerin** kümesini tutar. *Yer*: bir ad, ardından sıfır ya da daha çok alan adı (`z`, `k.ad`, `öz.adres.şehir`).
Bir basamak da yazılı değer ya da adla verilen sıra olabilir: `d[0]`, `h["a"]`, `d[i]`. Hesaplanan sıra (`d[i + 1]`) izlenmez. Tipi `T?` olan bilinen yer, okunduğunda `T`dir.

**Kazanılır:**
- Koşulla: `yer != yok` tutunca, `yer == yok` tutmayınca (`ve`, `veya`, `değil`, ayraç içinden de; `veya`dan sonra yalnız iki yanın da verdiği bilgi kalır).
- Yazmayla: yere tipi `T` olan (`T?` ya da `yok` olmayan) bir değer yazılınca. `değişken z: tam? = 3` da yazmadır.

**Kaybedilir:** yere ya da onu taşıyana yazılınca (`k = …`, `k.ad = yok`), `değiştir` ile verilince, değiştiren bir yöntemin alıcısı olunca.
- `değiştir z`, parametresi `T` ise `z`yi `yok` yapamaz: `z` bilinir kalır, içindekiler unutulur. Kabın içine yazmak da kabı `yok` yapmaz.
- `d[0]` ile `d[i]` aynı öğe olabilir (`d[-1]` ile `d[3]` de): birine `yok` olabilen değer yazılınca ikisi de unutulur; `T` yazılınca bilinir kalır, yalnız içleri unutulur.
- `i`ye yazılınca `d[i]` unutulur.
- `değiştir t = yer` bağlamak yazma değildir. `t` yerin kendisidir: `t`ye yazılan yere yazılmıştır.

**Aynı satırda.** Bilinen yer argüman olduktan sonra, aynı çağrının sonraki argümanı onu `yok` yapabiliyorsa derlenmez (T031): `f(g, sil())`.

**Yollar birleşince** yalnız her yoldan bilinen kalır:
- `eğer`, `eşle`: normal biten kolların kesişimi. Fonksiyondan ya da döngüden çıkan kol sayılmaz.
- Döngünün başı: önceden bilinenler ile gövdenin sonunda ve her `devam`da bilinenlerin kesişimi.
- Döngünün ardı: koşulun tutmadığı hâl ile her `dur`daki hâlin kesişimi. Koşulsuz `döngü`de yalnız `dur`lar.

**Neden doğru.** Entobi'de yapılar değerdir (öneri 005): `k.ad`ı, `k`nin adını yazmadan kimse değiştiremez. Nesnelerin paylaşıldığı dillerde bu bilgi ya güvensizdir (TypeScript, araya giren çağrıda
bilgiyi korur; çağrı alanı değiştirirse program çöker) ya da yalnız değişmez alanda verilir (Kotlin).

**En dış düzey değişken.** Fonksiyonların yalnız okuduğu, yerel gibidir. Fonksiyonların da yazdığı, kullanıcı kodu çalıştırabilen her çağrıda unutulur (tip kurmak ve fonksiyon almayan yerleşikler
böyle değildir). Kapanışı olan (`kapanırken`) kopyasız değer kullanan fonksiyonda hiç izlenmez: kapanış, yazıda görünmeden koşar. Hata iletisi bilginin unutulduğu satırı gösterir; çözüm `sabit y = g`.
Eskiden `eğer g != yok ise` bloğunun içi kontrol anındaki **kopyayla** çalışıyordu: araya giren çağrı `g`yi değiştirince program sessizce eski değeri okuyordu. Bu kalktı.

## 2. Bilinen yer `T?` gibi de kullanılır

Yazmayla kazanılan bilgi eski programı bozmamalı. Bu yüzden `z = 5`ten sonra da:
- `değiştir z`, parametresi `tam?` ise geçerlidir.
- `z == yok`, `z ?? 0` ve `z?.f()` geçerlidir. Bilgi koşuldan geldiyse uyarı çıkar (U003; karşılaştırmada U024: sonuç bellidir). Yazmadan geldiyse çıkmaz:
  `değişken z: tam? = yok` satırını `= 3` yapıp denemek uyarı istemez.
- **Çıkarılan tip:** sınanmış yerden `değişken w = z` `tam`dır (eskiden de böyleydi). Yalnız yazmayla bilinen yerden `tam?`dır, `w`nin o an dolu olduğu da bilinir: `değişken a: tam? = 3` yazan, sonra
  `yok` da koyacaktır. `[a]`, `Kutu(a)`, `seç(k, a, b)` için de böyledir. Aynı tip parametresine `T` ve `T?` gelirse ortak tip `T?`dir.

## 3. `değer ?? çıkış`

`??`nin sağına değer yerine `döndür`, `fırlat`, `dur` ya da `devam` yazılabilir; `yakala`nın kolunda zaten yazılıyordu.

```entobi
sabit n = metin.bul(",") ?? döndür yok
her x ölçümler içinde
    toplam += x ?? devam
son
```

`değer`i `yok` değilse sonuç odur, tipi `T`dir. `yok` ise sağdaki deyim çalışır. Rust'taki `let … else`in, Kotlin'deki `?: return`in karşılığıdır. Çıkış yalnız `??`nin sağında yazılır; başka yerde ifade değildir.
`z ?? döndür 0` satırı `z`yi bilinir yapmaz: sonucu bir ada alın.

**S041.** Varsayılan parametre değerinde ve sözleşmede (`ister`, `sağlar`) `döndür` ve `fırlat` yazılamaz: o ifade çağıranın içinde hesaplanır, çıkış çağıranı bitirirdi.

## 4. Sınama

- `sinav/deney/yok_bulanik.py`: rastgele programlar (yerel, parametre, `öz`, iç içe alan, öğe, takma ad, en dış düzey; koşul, döngü, `dur`, `devam`, `eşle`, `değiştir`). Bu belgeden ayrıca yazılmış Python modeli her programın kabul mü ret mi
  olacağını söyler, iki yönlü: ne eksik ne fazla. Kabul edilen program sanal makinede ve yerelde koşar, sonucu modelinkiyle aynıdır; bilindiği söylenen yerde `yok` bulunması hatadır.
- Bilinçli hata ölçümü (`bilincli_hata.py yok`); depodaki ve sınavdaki programlarda önce/sonra karşılaştırması (derlenen hiçbir program derlenmez olmamalı).

## 5. Sonuç (27.12.2026)

- Modelle karşılaştırma: ayrı tohumlarla 70 binden çok program, son hâlde sıfır fark.
- Depodaki ve sınavdaki 6.948 program: 54'ü artık derleniyor. Biri artık derlenmiyor (`kuresel_daraltma.ent`): en dış düzey değişkenin kopyasına dayanıyordu, bilerek.
- Çalışırken bedeli yoktur: kural yalnız denetimdedir.

**Yazarken bulunan, 0.3.0'da da olan hatalar** (hepsi düzeltildi):
1. `sabit z: tam? = 3` ardından `eğer z != yok ise z = 4 son` sabiti değiştiriyordu.
2. `döngü`den bir ifadenin içindeki `dur` ile çıkılınca (`x + eğer k ise dur yoksa 1 son`) döngü sonsuz sanılıyor, sonrasındaki eksik `döndür` söylenmiyordu.
3. Varsayılan parametre değerindeki ve sözleşmedeki `döndür`, çağıran fonksiyonu bitiriyordu (S041).
4. `g?.art(sil())`: argüman, alıcıyı `yok` yapınca geçersiz belleğe erişiliyordu (T031).
5. Sınanmış en dış düzey değişken, araya giren çağrıdan sonra eski değeriyle okunuyordu (§1).

**İlk tasarımda gözden kaçan:** takma ad (`değiştir t = z`) üzerinden yazılan `yok`. Modelde takma ad yoktu; tip sınaması (`tip_bulanik.py`) yakaladı, model genişletildi. Ders: model, dilin yere
yazabilen **her** yolunu içermeli.
