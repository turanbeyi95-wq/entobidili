# Entobi: yapay zekâ için tek dosyalık rehber

**İnsan için:** Bu dosyanın tamamını yapay zekâya verin (sohbete yapıştırın, projenize ekleyin), sonra ne istediğinizi Türkçe yazın. Çıkan programı `entobi dosya.ent` ile çalıştırın;
hata çıkarsa iletiyi olduğu gibi geri yapıştırın.

**Yapay zekâ için:** Entobi yeni bir dildir, eğitim verinde yoktur. Yalnız burada yazan sözcük ve işlevleri kullan; burada olmayanı uydurma, kendin yaz. Yanıtta bütün programı tek
```` ```entobi ```` bloğunda ver. Derleyici hata verirse iletideki `öneri` satırı çoğu zaman tam çözümdür.

Entobi Türkçe anahtar sözcüklü, statik tipli bir dildir. Program dosyanın en dışındaki koddan başlar; `main` yoktur. Aşağıdaki örneklerde `//>` satırları programın çıktısıdır.

## 1. Bir bakışta

```entobi
sabit GEÇME = 50                              // değişmez
değişken adlar = ["Çınar", "Işık", "Ada"]     // tip çıkarılır
değişken notlar: harita<metin, tam> = [:]     // boş kabın tipi yazılır
notlar["Ada"] = 80

fonksiyon durum(puan: tam) -> metin           // parametre tipi zorunlu
    eğer puan >= GEÇME ise
        döndür "geçti"
    yoksa eğer puan > 0 ise
        döndür "kaldı"
    yoksa
        döndür "girmedi"
    son
son

adlar.sırala()                                // yerinde sıralar, değer döndürmez
her i, ad adlar içinde
    değişken puan = notlar.al(ad) ?? 0        // anahtar yoksa 0
    yaz("{i + 1}. {ad}: {durum(puan)}")
son
//> 1. Ada: geçti
//> 2. Çınar: girmedi
//> 3. Işık: girmedi

değişken n = 3
döngü n > 0 iken
    n -= 1
    eğer n == 1 ise
        devam
    son
    yaz(n, n * n)                             // değerler boşlukla ayrılır
son
//> 2 4
//> 0 0
her k 1..=3 içinde                            // 1..=3: 3 dahil; 0..3: 3 hariç
    yazBitişik("{k} ")
son
yaz("")
//> 1 2 3
```

- Her blok `son` ile kapanır: `eğer`, `döngü`, `her`, `fonksiyon`, `yapı`, `çeşit`, `eşle`. `yoksa eğer` zincirinde tek `son` yeter.
- Her deyim ayrı satırdadır. Yorum `//` ve `/* */`.
- Ad olamayan sözcükler: `değişken sabit eğer ise yoksa son döngü iken her içinde dur devam fonksiyon döndür yapı çeşit arayüz uygula eşle dene yakala fırlat fırlatır doğru yanlış yok ve veya değil kullan öz sarar`.

## 2. Python'dan farklar

| Python | Entobi |
|---|---|
| `x = 0` (ilk kez) | `değişken x = 0` |
| `if c:` | `eğer c ise` … `son`; satır sonunda `ise` şart |
| `while c:`, `while True:` | `döngü c iken` … `son` (satır sonunda `iken` şart), `döngü` … `son` |
| `for x in d:`, `for i in range(n):` | `her x d içinde`, `her i 0..n içinde` (`içinde` hep satır sonunda) |
| `for i, x in enumerate(d):` / `for k, v in h.items():` | `her i, x d içinde` / `her k, v h içinde` |
| `f"{x}"`, düz `"{"` | `"{x}"` (her metin böyledir); süslü parantezin kendisi hep kaçışlı: `c == "\{"`, `"\}"` |
| `'a'` (metin), `ord('a')` | `"a"`; tek tırnak metin değil harfin sayısıdır: `c >= '0'` (c: `bayt` ya da `tam`) |
| `True`, `False`, `None` | `doğru`, `yanlış`, `yok` |
| `and`, `or`, `not` (`&&`, `!` yok) | `ve`, `veya`, `değil`: `değil x.boşMu()` |
| `x if c else y`, `c ? x : y` | `eğer c ise x yoksa y son` (`yoksa` ve `son` şart) |
| `a // b`, `a / b` | `a / b` (tam sayılarda aşağı yuvarlar; `//` yorumdur), `a.ondalık() / b` |
| `2 ** 10`, `abs(x)`, `max(a, b)` | `2.üs(10)`, `x.mutlak()`, `enBüyük(a, b)` |
| `len(d)`, `sum(d)`, `max(d)`, `x in d` | `d.uzunluk()`, `d.toplam()`, `d.enBüyük()`, `d.içerir(x)` |
| `int(s)` | `s.tam()` hata verebilir: `s.tam() yakala _ => 0` ya da `dene s.tam()` |
| `round(x, 2)`, `f"{x:.2f}"` | `x.biçimle(2)` metin verir; tama yuvarlama `x.yuvarla()` |
| `sorted(d)`, `d[::-1]` | `değişken s = d`, sonra `s.sırala()` / `s.ters()`; ikisi de yerinde çalışır, değer döndürmez |
| `d.sort(key=…)` | `d.sırala(fonksiyon(a: T, b: T) -> mantık` … `döndür a.puan > b.puan` … `son)`: `a` önce gelecekse `doğru` |
| `[f(x) for x in d if p(x)]` | `her` ile `ekle`, ya da `d.süz(p).dönüştür(f)` |
| `any(p(x) for x in d)`, `all(...)` | `d.varMı(p)`, `d.hepsiMi(p)`: `d.varMı(fonksiyon(x: tam) -> mantık döndür x > 5 son)` |
| `",".join(d)`, `s.split(",")` | `d.birleştir(",")` (öğeler metin olmasa da olur), `s.böl(",")` |
| `s[a:b]`, `d[a:b]`, `s[-1]` | `s.parça(a, b)`, `d.dilim(a, b)`, `s[-1]` |
| `d.pop()`, `d.pop(0)`, `del h[k]` | `d.çıkar()`, `d.sil(0)`, `h.sil(k)` |
| `input()` | `oku()`: bir satır; girdi bitince `yok` |
| `def f(d): d.append(1)` | `fonksiyon f(değiştir d: dizi<tam>)`, çağrı `f(değiştir d)` |
| büyük tam sayı | `tam` 64 bittir, taşma programı durdurur; çarpmadan önce böl |

## 3. En sık yapılan yanlışlar

1. **Kopya.** Dizi, harita ve yapı değerdir: `değişken k = d[0]` kopyadır, `k.adet = 1` diziyi değiştirmez. Yolu yaz (`d[0].adet = 1`, `h["a"].ekle(2)`) ya da `her değiştir k d içinde` ile dolaş.
2. **Açılmamış sonuç.** `m.tam()`, `m.ondalık()`, `dosyaOku(…)` ve `fırlatır` yazan fonksiyonlar değeri doğrudan vermez. Önce `dene` ya da `yakala` ile aç, sonra kullan:
   `değişken x = m.kırp().tam() yakala _ => 0`. `(dene f()).kırp()` yerine `dene f().kırp()` yeter.
3. **`yok` denetimi.** `T?` olan değer doğrudan kullanılmaz: `eğer x != yok ise` içinde `T` olur; `x = 0` yazınca da. Ya da `x ?? varsayılan`, `sabit y = x ?? döndür 0` (`fırlat h`, `dur`, `devam` da olur). `h.al(k)`, `d.al(i)` ve `oku()` `T?` verir; `h[k]` anahtar yoksa programı durdurur.
4. **`yakala` tek ifadedir.** `yakala h => ifade`; ifade yerine `döndür x`, `fırlat h`, `dur`, `devam` da olur. Birkaç satır gerekiyorsa `eşle f()` ile `Tamam(x) =>` ve `Hatalı(h) =>` kollarını yaz.
5. **Karışık sayı.** `tam` ile `ondalık` karışınca sonuç ondalıktır; ondalık kendiliğinden tama dönmez (`x.tam()` keser, `x.yuvarla()` yuvarlar). `7 / 2 * 1.0` → `3.0`, çünkü bölme önce yapılır.
6. **Tek yönlü değişken.** İsimsiz fonksiyon dıştaki yerel değişkeni yalnız okur; biriktirmek için `her` döngüsü kullan.

## 4. Fonksiyon, isimsiz fonksiyon, girdi

```entobi
fonksiyon ikiyeKatla(değiştir d: dizi<tam>, kat: tam = 2)     // varsayılan değer
    her değiştir x d içinde
        x *= kat
    son
son
değişken s = [3, 1, 2]
ikiyeKatla(değiştir s)
ikiyeKatla(değiştir s, kat: 10)
yaz(s, s.toplam())
//> [60, 20, 40] 120

// Argümanda tek ifadelik fonksiyon: (x) => ifade. Tip ve 'döndür' yazılmaz, ayraç şart; yalnız argümanda olur.
yaz(s.süz((x) => x > 20).dönüştür((x) => x * x))
//> [3600, 1600]
s.sırala((a, b) => a > b)
yaz(s, s.indirge(0.0, (toplam, x) => toplam + x * 0.5))
//> [60, 40, 20] 60.0

// Birden çok adım varsa uzun biçim, tipleriyle:
yaz(s.dönüştür(fonksiyon(x: tam) -> metin
    değişken yarı = x / 2
    döndür "{x}:{yarı}"
son))
//> ["60:30", "40:20", "20:10"]

// Girdinin bütün satırları
değişken satırlar: dizi<metin> = []
döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    satırlar.ekle(satır)          // buradan sonra satır: metin
son
yaz(satırlar.uzunluk())
//> 0
```

## 5. Yapı, çeşit, `eşle`, arayüz

```entobi
arayüz Yazılır
    fonksiyon özet(öz) -> metin
son

yapı Ürün uygula Yazılır
    ad: metin
    fiyat: ondalık
    adet: tam = 1                              // varsayılanlı alan sona

    fonksiyon tutar(öz) -> ondalık             // yöntemin ilk parametresi öz
        döndür öz.fiyat * öz.adet
    son
    fonksiyon artır(değiştir öz, n: tam)       // öz'ü değiştiren yöntem
        öz.adet += n
    son
    fonksiyon özet(öz) -> metin
        döndür "{öz.ad} x{öz.adet} = {öz.tutar().biçimle(2)}"
    son
son

değişken sepet = [Ürün("Kalem", 12.5), Ürün(ad: "Defter", fiyat: 40, adet: 2)]
sepet[0].artır(3)
her ü sepet içinde
    yaz(ü.özet())
son
//> Kalem x4 = 50.00
//> Defter x2 = 80.00

çeşit Şekil                                    // seçenekli tip
    Daire(r: ondalık)
    Kutu(en: ondalık, boy: ondalık)
    Nokta

    fonksiyon alan(öz) -> ondalık
        eşle öz                                // bütün durumlar yazılmalı ya da yoksa =>; DosyaHatası'nda yoksa => zorunlu
            Daire(r) => döndür PI * r * r
            Kutu(e, b) => döndür e * b
            Nokta => döndür 0.0
        son
    son
son
yaz(Kutu(2, 3).alan(), Nokta == Nokta)
//> 6.0 doğru

eşle 42
    0 => yaz("sıfır")
    1..=9 => yaz("tek basamak")
    10, 20, 30 => yaz("onluk")
    yoksa =>
        yaz("başka")
        yaz("bir sayı")
son
//> başka
//> bir sayı

değişken n = 42                                // değer beklenen yerde `eğer` ve `eşle` değer verir
değişken boy = eğer n < 10 ise "kısa" yoksa "uzun" son
değişken ad = eşle n
    0 => "sıfır"                               // kol tek değer (ya da döndür, fırlat, dur, devam)
    yoksa => boy
son
yaz(ad)
//> uzun
```

- Kalıtım yok. Genel tip: `yapı Yığın<T>`, `fonksiyon ilki<T>(d: dizi<T>) -> T?`; kullanırken `Yığın<tam>()`.
- Açık dosya gibi kaynaklar `kopyasız yapı`dır: tek sahibi olur, sahibinin bloğu bitince kendiliğinden kapanır. `değişken b = a` yerine `taşı a`; sahipliği alan parametre
  `fonksiyon f(taşı d: dosya.Dosya)`, çağrısı `f(taşı d)`. `döndür d` `taşı` istemez. Taşınan ad bir daha kullanılamaz. Dizi, harita, `T?` içine konamaz.
- `T` ile yapılan işlem kısıt ister: `<T: Eşitlenebilir>` (`==`, `içerir`, `bul`), `<T: Sıralanabilir>` (`<`, `sırala`), `<T: Anahtar>` (harita anahtarı), `<T: Sayı>` (`x.ondalık()`, `d.ortalama()`), `<T: Arayüz>` (yöntemleri); çoğu `ve` ile: `<T: Anahtar ve Sıralanabilir>`. `T + T` yok: `x.ondalık()` ile hesapla ya da işlemi parametre al.
- Yapı kendini doğrudan içeremez: `sol: Düğüm?` ya da `çocuklar: dizi<Düğüm>` yaz.
- `==` yapıları alan alan karşılaştırır. `<` ve `>` yalnız sayı ve metindedir (metinde Türk alfabesi sırası). Harita anahtarı yalnız `tam`, `metin`, `mantık`.

## 6. Hatalar

```entobi
çeşit GirişHatası uygula HataTürü              // kendi hata tipin: mesaj() zorunlu
    BoşAd
    KötüYaş(yazılan: metin)

    fonksiyon mesaj(öz) -> metin
        eşle öz
            BoşAd => döndür "ad boş"
            KötüYaş(y) => döndür "'{y}' yaş değil"
        son
    son
son

fonksiyon yaşOku(ad: metin, m: metin) -> tam fırlatır GirişHatası
    eğer ad.boşMu() ise
        fırlat BoşAd
    son
    değişken yaş = m.kırp().tam() yakala _ => fırlat KötüYaş(m)
    döndür yaş
son

fonksiyon gelecekYıl(ad: metin, m: metin) -> metin fırlatır GirişHatası
    değişken yaş = dene yaşOku(ad, m)          // hata varsa çağırana iletir
    döndür "{ad} seneye {yaş + 1}"
son

yaz(gelecekYıl("Can", "11") yakala h => h.mesaj())
yaz(gelecekYıl("Can", "on") yakala h => h.mesaj())
//> Can seneye 12
//> 'on' yaş değil
eşle yaşOku("", "5")
    Tamam(y) => yaz(y)
    Hatalı(h) => yaz("olmadı:", h.mesaj())
son
//> olmadı: ad boş
```

- Basit durumda kendi tipine gerek yok: `fırlatır Hata` ve `fırlat "açıklama"`.
- `dene` yalnız `fırlatır` yazan fonksiyonda ve en dış düzeyde kullanılır. Bir şey döndürmeyen de hata verebilir: `fonksiyon kaydet(m: metin) fırlatır Hata`.
- Değersiz sonuç istersen: `değişken n = m.tam() yakala _ => yok` → `n` `tam?` olur.
- `panik("…")`, dizi sınırı, sıfıra bölme ve taşma programı durdurur; yakalanamaz.

## 7. İşlev listesi

**Genel:** `yaz(a, b, …)`, `yazBitişik(m)`, `oku()`, `rastgele(alt, üst)` (ikisi dahil), `enBüyük(a, b)`, `enKüçük(a, b)`, `karekök(x)`, `üs(x, y)`, `sin`, `cos`, `tan`, `log`, `PI`,
`şimdi()` (saniye), `uyu(ms)`, `argümanlar()`, `doğrula(koşul, "ileti")`, `panik("ileti")`, `çık(kod)`, `harfKodundan(65)`, `dosyaVarMı(yol)`; hata verebilen: `dosyaOku(yol)`,
`dosyaYaz(yol, m)`, `dosyaEkle(yol, m)`. Her değerde `x.metin()`.

**tam:** `ondalık()`, `mutlak()`, `üs(n)`, `yerelBiçim()` (`1.234.567`), `ikili()`, `onaltılı()`. **ondalık:** `tam()`, `yuvarla()`, `taban()`, `tavan()` (üçü `tam` verir), `mutlak()`,
`biçimle(n)` (`3.14`), `yerelBiçim(n)` (`1.234,50`).

**metin** (değişmez, sırası harf harf): `uzunluk()`, `büyükHarf()`, `küçükHarf()`, `kırp()`, `içerir(m)`, `ileBaşlar(m)`, `ileBiter(m)`, `bul(m)` (`tam?`), `böl(ayraç)`, `satırlar()`,
`harfler()`, `parça(baş, son)`, `değiştir(eski, yeni)`, `tekrarla(n)`, `ters()` (yeni metin), `boşMu()`, `harfKodu()`, `karşılaştır(m)`; hata verebilen: `tam()`, `ondalık()`, `tam(2)` (ikili yazım; 2–16, tersi `x.ikili(8)`, `x.onaltılı()`).
Büyük/küçük harf Türkçe kuralladır: `"I".küçükHarf()` → `ı`, `"i".büyükHarf()` → `İ`. İngilizce metinde (e-posta, kod) önce `değiştir("I", "i")` ya da `değiştir("i", "I")` yazılır.

**dizi:** `uzunluk()`, `ekle(x)`, `ekleHepsi(d)`, `araya(i, x)`, `çıkar()` (son), `sil(i)`, `al(i)` (`T?`), `ilk()`, `sonuncu()`, `içerir(x)`, `bul(x)` (`tam?`), `sırala()`, `sırala(f)`,
`ters()` (yerinde), `dilim(baş, son)`, `birleştir(ayraç)`, `dönüştür(f)`, `süz(f)`, `varMı(f)`, `hepsiMi(f)`, `toplam()`, `ortalama()` (hep `ondalık`), `enBüyük()`, `enKüçük()`, `boşMu()`, `temizle()`; `a + b` birleştirir, `[0; n]` n tane 0.

**harita** (ekleme sırasını korur): `h[k] = v`, `h[k]`, `al(k)` (`D?`), `içerir(k)`, `sil(k)`, `anahtarlar()`, `değerler()`, `uzunluk()`, `boşMu()`, `temizle()`.

**küme** (ekleme sırasını korur, `==` sıraya bakmaz): `küme([1, 2])`, boşu `küme<metin>()`, tipi `Küme<metin>`. `ekle(x)` (yeni girdiyse `doğru`), `sil(x)`, `içerir(x)`, `uzunluk()`, `birleşim(b)`, `kesişim(b)`, `fark(b)`, `altKümeMi(b)`, `öğeler()`; `her x k içinde`.

## 8. Dosyalara bölme ve hazır modüller

`açık` yazan tanımlar dışarıdan görünür; yapının alanları, yapının ve çeşidin yöntemleri de tek tek `açık` yazılır, yoksa gizli kalır. `açık` tanımı olan dosyada çalışan kod bulunmaz,
yalnız tanım olur. Yol proje kökünden, uzantısız yazılır; adlar modül adıyla kullanılır. Dosya adı bir ad olamıyorsa (`kdv-hesap`) ad verilir: `kullan "moduller/kdv-hesap" olarak kdv`.
Başka modülün çeşit durumu tipiyle yazılır (`json.Değer.Sayı(1)`); tip belliyse (argüman, `döndür`, tipi yazılmış değişken, `eşle` kolu) yalnız adı yeter: `Sayı(1)`.

```entobi
// dosya: moduller/kdv.ent
açık sabit ORAN = 20

açık yapı Fiş
    açık toplam: ondalık

    açık fonksiyon yazı(öz) -> metin
        döndür öz.toplam.yerelBiçim(2) + " TL"
    son
son

açık fonksiyon fiş(tutar: ondalık) -> Fiş
    döndür Fiş(tutar * (100 + ORAN) / 100)
son
```
```entobi
// dosya: ana.ent
kullan "moduller/kdv"
kullan standart/json
kullan standart/zaman

yaz(kdv.fiş(50).toplam, kdv.fiş(1000).yazı(), kdv.ORAN)
//> 60.0 1.200,00 TL 20
değişken j = dene json.çözümle("\{\"ad\": \"Ada\", \"notlar\": [90, 85]\}")
yaz(j.al("ad").metinDeğeri() ?? "?", j.al("notlar").öğe(0).tamDeğeri() ?? 0)
//> Ada 90
yaz(json.metni(Nesne(["ad": Metin("Ada"), "yaş": Sayı(9)])))
//> {"ad":"Ada","yaş":9}
değişken t = dene zaman.tarihÇözümle("28.02.2024")
yaz(t.günEkle(2).biçimle("gg AY yyyy, GÜN"))
//> 01 Mart 2024, Cuma
```

- Kendi tipin ↔ JSON: tipe `uygula Kaydedilebilir` yaz (`yapı Öğrenci uygula Kaydedilebilir`); `json.yaz(x)`, `json.yaz(x, girinti: 2)`, `dene json.oku<Öğrenci>(m)`,
  `dene json.oku<dizi<Öğrenci>>(m)`. İçteki tipler de `Kaydedilebilir` olmalı. Verideki ad başkaysa: `ad: metin olarak "first_name"`. Eksik alan: varsayılan ya da `T?` ise `yok`, yoksa `KayıtHatası` (`h.mesaj()`: `[3].not: tam sayı bekleniyordu, metin bulundu`).
- Biçimi bilinmeyen JSON: `json.Değer` durumları: `Yok`, `Mantık`, `Sayı`, `Metin`, `Dizi`, `Nesne`. Okuma: `al(anahtar)`, `öğe(i)`, `metinDeğeri()`, `sayıDeğeri()`, `tamDeğeri()`, `mantıkDeğeri()`, `diziDeğeri()`,
  `nesneDeğeri()` (tutmazsa `yok`). Girintili yazım: `json.güzel(j)`.
- `zaman.Tarih` alanları `yıl ay gün saat dakika saniye`; `biçimle(kalıp)`, `iso()`, `günEkle(n)`, `günAdı()`, `ayAdı()`, `haftanınGünü()` (1 = Pazartesi), `a.günFarkı(b)` (`a - b`, gün).
  `zaman.şimdikiTarih()`, `zaman.artıkYılMı(y)`, `zaman.aydakiGünSayısı(y, a)`, `zaman.geçerliTarihMi(y, a, g)`.
### Metinde kalıpla arama: `standart/desen`

Regex yoktur; kalıp Türkçe sözcüklerle yazılır, **düz metin tek tırnaktadır**, boşluk yalnız ayırır.

```entobi
kullan standart/desen

değişken tarih = dene desen.yeni("gün: (rakam 1..=2) '.' ay: (rakam 1..=2) '.' yıl: (rakam 4)")
her e tarih.hepsi("teslim 25.12.2026, iade 8.1.2027") içinde
    yaz(e.metin, e.baş, e.al("yıl") ?? "?")
son
//> 25.12.2026 7 2026
//> 8.1.2027 24 2027
değişken posta = dene desen.yeni("[harf rakam '._-']+ '@' [harf rakam '-']+ ('.' harf+)+")
yaz(posta.uyuyorMu("ada.k@ornek.com"), posta.uyuyorMu("ada@"))
//> doğru yanlış
yaz((dene desen.yeni("boşluk+")).değiştir("a   b", " "), (dene desen.yeni("'evet' veya 'hayır'")).bul("belki")?.metin ?? "yok")
//> a b yok
```

- Tek harf: `harf`, `büyükHarf`, `küçükHarf`, `rakam`, `boşluk`, `herhangi`, `[harf rakam '-_']`, `['a'..'f']`, `değil boşluk`, `değil ['"' rakam]`. Yer: `baş`, `bitiş`, `satırBaşı`, `satırBitişi`, `sözcükSınırı`.
  `harf` Türkçe harfleri de kapsar, `['a'..'z']` kapsamaz; `rakam` yalnız `0`–`9`. `sözcükSınırı` harf, rakam ve `_` öbeğinin ucudur. Geriye başvuru ve ileri/geri bakış yoktur.
- Tekrar parçadan sonra: `x?` `x*` `x+` `x 3` `x 2..=4` `x 2..`; sonuna `kısa` yazılırsa az alır. Öbek `( … )`, adlı öbek `ad: ( … )`, seçenek `veya`.
- `d.uyuyorMu(m)` (bütünü), `d.bütünü(m)` ve `d.bul(m)` (`desen.Eşleşme?`), `d.hepsi(m)`, `d.değiştir(m, yeni)`, `d.dönüştür(m, f)`, `d.böl(m)`. Eşleşme: `metin`, `baş`, `bitiş`, `al("ad")` (`metin?`).
  `desen.yeni(k, harfAyrımı: yanlış)` büyük/küçük harfi bir sayar; `desen.yeni` hata verebilir.

- Hesap tablosu metni: `kullan standart/csv`; `dene csv.kayıtlar(m, ayraç: ";")` (`dizi<harita<metin, metin>>`, ilk satır başlık), `dene csv.çözümle(m)` (`dizi<dizi<metin>>`), `csv.metni(tablo)`.
  Kendi tipin (`Kaydedilebilir`): `dene csv.oku<Ürün>(m, ayraç: ";")` (`dizi<Ürün>`), `csv.yaz(ürünler, ayraç: ";", kesirAyracı: ",")`.
  Bozuk satırlar olabilecekse `sabit a = dene csv.ayıkla<Ürün>(m)`: `a.satırlar`, `a.bozuklar` (`satır`, `açıklama`, `hücreler`). Tarih alanının tipi `zaman.Tarih` olabilir (json ve veritabanında da).

- Matematik: `kullan standart/matematik`; `matematik.ebob(a, b)`, `ekok`, `asalMı(n)`, `asalÇarpanlar(n)`, `faktöriyel(n)`, `kombinasyon(n, k)`, `tamKarekök(n)`, `ortanca(d)`, `standartSapma(d)` (`n`e böler), `örneklemSapması(d)` (`n - 1`e), `radyan(derece)`, `derece(radyan)`, `üstel(x)` (e^x), `log2`, `log10`, `küpkök`, `arcsin`, `arccos`, `arctan`, `açı(x, y)` (`atan2(y, x)`; önce x).
- Matris: `kullan standart/matris`; `matris.kur([[2.0, 1.0], [1.0, 3.0]])`, `dene a.çöz(b)` (denklem takımı), `a.çarp(b)`, `a.vektörleÇarp(v)`, `a.belirteç()`, `dene a.enKüçükKareler(b)`, `a.al(i, j)`, `a.koy(i, j, x)`; işleç yok.
- Sayısal: `kullan standart/sayısal`; `dene sayısal.kök((x) => cos(x) - x, 0.0, 1.0)`, `dene sayısal.integral((x) => sin(x), 0.0, PI)` (uç `sayısal.sonsuz()` olabilir), `dene sayısal.difDenklem((t, y) => [y[1], -y[0]], y0, zamanlar)` (her an bir satır).
- Ölçü birimleri (modülsüz): `9.81<m/sn2>`, tip `ondalık<km/saat>`, `x.çevir<m/sn>()`; birim vermek `x * 1<m>`, ayırmak `x / 1<m>`. Saniye `sn`, saat `saat`; üs `m2`. Farklı birim toplanmaz.
- Para (modülsüz, kuruşu kesin): `12.50<TL>`, tip `para`; `x * 3`, `x + y`, `x > 0<TL>`. Oranla `x.çarp(0.2)`, `x.böl(1.2)` (en yakın kuruş; `x * 0.2` derlenmez), kuruş yitirmeden `x.paylaştır(3)`. Sayıdan `n * 1<TL>`, metinden `m.para()` (hata verebilir), `x.kuruş()`, `x.yerelBiçim()` (`1.249,90 TL`). Fiyatı `ondalık` tutma.
- Türkçe yazım: `kullan standart/türkçe`; `türkçe.yazıyla(1250)` ("bin iki yüz elli"), `türkçe.tutarYazıyla(12.50<TL>)` ("on iki lira elli kuruş"), özel ada, sayıya ek: `türkçe.yönelme("Ayşe")` ("Ayşe'ye"), `belirtme`, `bulunma`, `ayrılma`, `tamlayan`, `birliktelik`.
- Özet, imza, base64: `kullan standart/özet`; `özet.onaltılı(özet.sha256(m.baytlar()))`, `özet.taban64(b)`, `dene özet.taban64Oku(m)`.
- Parola: `kullan standart/şifre`; `şifre.parolaKaydı(p)` saklanır, `dene şifre.parolaDoğruMu(p, kayıt)` denetler (özetle saklanmaz). Kilit: `şifre.kilitle(anahtar, baytlar)`, `dene şifre.aç(anahtar, kutu)`.
- Zip, gzip: `kullan standart/sıkıştırma`; `sıkıştırma.zip(["a/b.txt": baytlar])`, `dene sıkıştırma.zipAç(veri, enÇok)` (`harita<metin, dizi<bayt>>`), `gzip` / `gzipAç`.
- İnternetten veri: `kullan standart/istek`; `sabit y = dene istek.al("https://…")`, `y.durum`, `dene y.metni()`, `y.gövde` (`dizi<bayt>`); `dene istek.gönder(adres, m.baytlar(), "application/json")`. 404 hata değildir, `y.başarılıMı()`ya bakılır.
- Başka program: `kullan standart/program`; `sabit ç = dene program.çalıştır("git", ["log", "-5"], süre: 30_000)`, `dene ç.metni()`. Argümanlar ayrı ayrı, kabuk yok. 0'dan başka kodla bitmek hatadır: `Hatalı(h) =>` ya da `yakala`. Ortam değişkeni: `program.ortam("PATH")` (`metin?`).
- Kalıcı veri (veritabanı): `kullan standart/veritabanı`; `sabit t = veritabanı.tablo<metin, tam>("notlar")` (değer `Kaydedilebilir` olan her tip), `değişken vt = dene veritabanı.aç("a.vt")`, `dene t.yaz(değiştir vt, "Ali", 90)`, `dene t.al(vt, "Ali")` (`tam?`),
  `her k dene t.aralık(vt) içinde` (`k.anahtar`, `k.değer`). Birlikte: `değişken d = veritabanı.değişiklik()`, `t.koy(değiştir d, …)`, `t.sil(değiştir d, …)`, `dene vt.kaydet(d)`. SQL yoktur.

Klasör işleri `standart/dosya`, web sayfası `standart/web` modülündedir. Bunlar, görevler (`başlat`), dar sayılar, bit işlemleri ve ham bellek için tam rehber gerekir: `belgeler/DIL_REHBERI.md`.

Sözleşme: hesap yapan fonksiyonun ilk satırlarına koşullarını yaz; `entobi sına dosya.ent` test yazmadan 1000 girdiyle dener, bozuk örneği gösterir:
```entobi
fonksiyon tamKök(n: tam) -> tam
    ister n >= 0 ve n < 1000000
    sağlar sonuç * sonuç <= n ve (sonuç + 1) * (sonuç + 1) > n
    döndür karekök(n).tam()
son
yaz(tamKök(17))
//> 4
```

## 9. Vermeden önce denetle

Her bloğun `son`'u, her `döngü` koşulunun `iken`'i, her `eğer` koşulunun `ise`'si var mı? İlk atamada `değişken` yazdın mı? `tam()` ve `fırlatır` sonuçlarını `dene`/`yakala` ile açtın mı? `T?` değeri `yok` için denetledin mi? Kopyayı değil asıl yeri mi
değiştiriyorsun? Listede olmayan bir işlev kullandın mı?
