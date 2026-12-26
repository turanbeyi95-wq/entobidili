# Öneri 024 — Kısa isimsiz fonksiyon

Durum: **uygulandı** (onay ve uygulama 26.12.2026) · Dayanak: büyük bir Entobi programı yazan birinin isteği, sınav kayıtları · Kırıcı değil

```entobi
yaz(sayılar.süz((x) => x > 5))
ürünler.sırala((a, b) => a.fiyat < b.fiyat)
eğer ordu.varMı((b) => b.can > 0) ise yaz("savaş sürüyor") son

// bugün
yaz(sayılar.süz(fonksiyon(x: tam) -> mantık döndür x > 5 son))
```

**Neden.** Geri çağrıların çoğu tek bir hesaptır, bugün ise o hesabın çevresine her seferinde imza yazılıyor. Ölçüm (26.12.2026):

| Kaynak | geri çağrı | tek ifadelik | ortalama uzunluk, bugün → öneri |
|---|---|---|---|
| Sınav kayıtları | 1025 | 724 (%70) | 58 → 22 harf |
| Depodaki programlar | 156 | 121 (%77) | 55 → 21 harf |
| Büyük bir program | 5 | 5 | 78 → 41 harf |

Büyük programda yalnız 5 geri çağrı olması da bir ölçümdür: yazarı `süz` yerine elle döngü yazmış, "tek satırlık adsız işlev"i en çok aradığı iki şeyden biri saymış.

**1. Kural.** `(a, b) => ifade`, yalnız bir çağrının argümanında yazılır ve o yerin beklediği fonksiyon olur. Parametre tipleri beklenen tipten gelir, dönüş tipi ifadenin tipidir. Parametresizi `() => ifade`dir.
Parantez tek parametrede de yazılır: `fonksiyon(…)` imzasının aynısı, tek biçim.

**2. Gövde tek ifadedir.** `döndür`, blok, atama yazılmaz; `eğer … ise … yoksa … son` ve `eşle … son` ifade olduğu için yazılabilir. Gövde değer vermiyorsa (`(x) => yaz(x)`) fonksiyon da vermez.
Birden çok deyim, `fırlatır` ya da `değiştir` biriktirici gerekiyorsa bugünkü uzun biçim kullanılır. İki biçimin ayrımı budur (K4): kısa olan bir hesap, uzun olan bir iş. Birbirine çevrilebilirler.

**3. `=>` yeni bir işaret değildir.** `eşle` kolunda ve `yakala h => 0`da da "solundaki ad, sağındaki değer" demektir; okuyan yeni bir şey öğrenmez.

**4. Tip bilinmiyorsa hata.** `değişken f = (x) => x + 1` derlenmez: tip ne yazılıdır ne de bir yerden gelir. İleti uzun biçimi gösterir. Tipi yazılmış kısa biçim (`(x: tam) => …`) de hatadır, düzeltmesi tipi siler:
aynı şeyin üçüncü yazımı olmasın.

**5. Genel fonksiyon.** `f<T, U>(d: dizi<T>, g: fonksiyon(T) -> U)` çağrısında önce öteki argümanlar denetlenir (`T`), sonra kısa fonksiyon (`U`, ifadesinden). `T` öteki argümanlardan çıkmıyorsa hatadır; `f<tam, metin>(…)` yazılır.
`indirge`de birikimin tipi başlangıç değerininkidir: `d.indirge(0, (t, x) => t + x)`. Öğeler ondalıksa ileti `0.0` önerir.

**6. Yakalama, ödünç ve görev kuralları** uzun biçimle aynıdır: çözümleyici aynı ağaç düğümünü üretir. Sanal makine ve yerel üretici değişmez.

**Neden yalnız argümanda.** Beklenen tip en çok orada bellidir ve parantezin içinde `=>` başka anlama gelemez. `eşle` kolunun gövdesinde, parantez dışında yazılabilseydi `ad => …` satırı yeni kol mu, fonksiyon mu belli olmazdı.

**Seçilmeyenler.** Parametresiz gizli ad (`süz { it > 5 }`, `$0`): ad nereden geliyor belli olmaz, iç içe yazılınca karışır. `|x| x > 5`: yeni işaret, `|` bit işlemidir. `x => …` (parantezsiz): iki parametrede yine parantez ister, iki
kural olur. `fonksiyon(x) => …`: sözcük bilgi eklemiyor, uzunluğun yarısı geri gelir. Uzun biçimde tipi seçimlik yapmak: `son`la biten biçim kısalmaz, hangi tipin yazılacağı yeni bir karar olur.

**Kabul.** (1) Rastgele programlarda her geri çağrı iki biçimle de yazılır: aynı sonuç, iki yolda (sanal makine, yerel). (2) Depodaki tek ifadelik 121 geri çağrı kısa biçime çevrilince çıktılar değişmez.
(3) Bilinmeyen tip, tipli parametre, blok gövde, yanlış parametre sayısı ve argüman dışı kullanım doğru biçimi gösteren tanı verir. (4) `eşle`/`yakala` içindeki `=>` tanıları değişmez. (5) `entobi biçimle` yeni biçimi tanır.
(6) Rehberler günlük kullanımda kısa biçimi öğretir.
