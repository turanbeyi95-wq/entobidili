# Öneri 014 — Tip parametresine kısıt

Durum: **uygulandı** (25.12.2026) · Dayanak: K7 (kısıt tanımda denetlenir) · 1.0 öncesi kırıcı karar #4 · Araştırma: `arastirma/diller-ve-ilkeler.md` §2.4

## 1. Sorun

Genel gövde bugün yalnız kullanıldığı tiplerle denetlenir. `enBüyüğü<T>` içindeki `x > en`, biri `enBüyüğü([Nokta(1, 2)])` yazana dek sorunsuz görünür; hata da kullananın
yanlışını değil, kütüphanenin içini gösterir. İmza ne istediğini söylemez. Hiç kullanılmayan genel fonksiyonun gövdesi hiç denetlenmez.

## 2. Karar

```entobi
fonksiyon enBüyüğü<T: Sıralanabilir>(d: dizi<T>) -> T
yapı SıralıListe<T: Sıralanabilir>
fonksiyon say<T: Anahtar ve Konuşan>(d: dizi<T>) -> harita<T, tam>
```

1. Kısıt `T: Ad` diye yazılır; birden çoğu `ve` ile bağlanır. Ad yerleşik bir kısıt ya da görünen bir arayüzdür.
2. Genel gövde **tanımda, bir kez**, `T` bilinmeyen bir tipmiş gibi denetlenir. Yalnız kısıtın verdiği işlemler yazılabilir. Kullanılmayan şablon da denetlenir.
3. Kullanım yerinde yalnız tipin kısıta uyduğuna bakılır; uymuyorsa hata çağrıyı gösterir (T124).

| Kısıt | Verdiği | Uyan tipler |
|---|---|---|
| (yok) | saklamak, kopyalamak, geçirmek, döndürmek, yazdırmak (`yaz(x)`, `"{x}"`) | hepsi |
| `Eşitlenebilir` | `==`, `!=`, `dizi<T>` üstünde `içerir`, `bul` | fonksiyon tipi ve onu taşıyanlar dışında hepsi |
| `Anahtar` | `Eşitlenebilir`in verdikleri + `harita<T, …>` anahtarı | bugün anahtar olabilen tipler |
| `Sıralanabilir` | `Eşitlenebilir`in verdikleri + `<`, `<=`, `>`, `>=`, `sırala` | tam sayılar, `ondalık`, `metin` |
| `Yerleşimli` | `Eşitlenebilir`in verdikleri + boyu yazılı dizinin öğesi olmak (`dizi<T, 4>`) | tam sayılar, `bitler`, yerleşimli yapılar ve bunların boyu yazılı dizileri |
| `Aktarılabilir` | `başlat` ile göreve geçmek (öneri 007) | bugün göreve geçebilen tipler |
| arayüz adı | arayüzün yöntemleri; `T` o arayüzü bekleyen yere verilebilir | `uygula` ile bildiren yapı ve çeşitler |

## 3. Kurallar

- **Yapının kısıtı** yapıyı adıyla anan her genel imzada da yazılır: `fonksiyon yeniListe<T: Sıralanabilir>() -> SıralıListe<T>`. Yazılmazsa T124.
- **Genel gövdeden genel çağrı:** `T`, çağrılanın istediği kısıtları taşımalıdır. Kısıtlar arasındaki tek örtük ilişki tablodadır (`Sıralanabilir`, `Anahtar` ve `Yerleşimli`, `Eşitlenebilir`i içerir).
- **Yeterli kısıt yoksa** hata işlemi gösterir ve eksik kısıtı söyler (T125): `'>' için 'T: Sıralanabilir' yazın`. Makine düzeltmesi kısıtı tanıma ekler; `entobi düzelt` eski
  kütüphaneleri böyle taşır.
- **`T` yerine zaten `yok` olabilen tip** (`tam?`) gelirse `T?` de `tam?`dır. Bu yüzden `a ?? b`de iki yan da `T?` ise sonuç `T?`dir; genel kural oldu
  (`f(x) ?? g(x) ?? 0`).
- **`T`nin alanı** kullanılamaz: arayüz alan bildirmez, yöntem yazılır.
- **Aritmetik yok.** `T + T` için kısıt bu öneride yoktur: sıfırı ve taşması olmayan bir `Toplanabilir` yarımdır; işlem fonksiyon olarak verilir (`indirge`). Sonradan eklemek kimseyi kırmaz.
- **Kullanıcı `Sıralanabilir`i yapısına uygulayamaz** (şimdilik): `<`in yapıda ne demek olduğu ayrı karardır. Yapılar için karşılaştırma fonksiyonu verilir.

## 4. Neden böyle

- *Yapısal kısıt (Go'nun tip kümeleri) değil, adlı kısıt:* imzayı okuyan sözleşmeyi tek sözcükte görür; hata iletisi o sözcüğü söyler.
- *`uygula` değil `:`:* `uygula` tanım yapar, `:` her yerde "tipi/niteliği" demektir (`x: tam`).
- *Kısıtı gövdeden çıkarmak değil:* gövdedeki bir değişiklik imzayı habersiz değiştirirdi.
- *Örnek başına üretim sürer:* çalışma anında bedel yoktur; tanımda denetim yalnız derlemeye bir geçiş ekler.

## 5. Uygulama

Şablon, `T` yerine kısıtlarını taşıyan **opak bir tiple** bir kez denetlenir ve çıkan kod atılır. Örnekler yine kod üretmek için denetlenir. Tanımda geçen gövdenin örnekte hata
vermemesi değişmezdir ve sınanır. Denetim denetçinin bir kopyasında yapılır, yalnız tanıları alınır. Eksik kısıtlar birbirini doğurabildiği için (`f` içinden `g`) yeni eksik
çıkmayana dek yinelenir; `düzelt` hepsini bir kerede yazar. Bedel: genel tip tanımlayan dosyada yaklaşık 0,5 ms.

## 6. Kabul

- Rastgele genel programlar (`sinav/deney/kisit_bulanik.py`): tanımda kabul edilen gövde, kısıta uyan **her** tiple derlenir ve sanal makine = yerel; reddedilen gövdenin kısıtı
  eklenince kabul edilir (iki yönlü: ne eksik ne gereksiz ret).
- Tanı testleri: her kısıt için eksik kısıt, uymayan tip, yapının taşınmayan kısıtı, kullanılmayan şablon.
- `entobi düzelt` depodaki genel kodu taşır; sınav çözümleri, hız ve tarayıcı sürümü değişmez.
