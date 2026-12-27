# Öneri 032 — Ölçü birimleri: `9.81<m/sn2>`

Durum: **uygulandı** (27.12.2026) · Dayanak: Mars Climate Orbiter (1999), iki ekip iki ayrı birim kullandığı için kaybedildi; sayı tipi ikisinde de aynıydı

```entobi
fonksiyon ortalamaHız(yol: ondalık<km>, süre: ondalık<saat>) -> ondalık<km/saat>
    döndür yol / süre
son
sabit v = ortalamaHız(150<km>, 2<saat>)
yaz(v)                       // 75.0 km/saat
yaz(v.çevir<m/sn>())         // 20.833333333333332 m/sn
yaz(v / 1<km/saat>)          // 75.0        (birimsiz sayı)
```

## Kural

1. **Nicelik = sayı × birim.** `5<m>` birimli sabittir, tipi `ondalık<m>`. Birimsiz `x`e birim vermek: `x * 1<m>`. Birimden ayırmak: `x / 1<m>`. Başka yol yoktur.
2. `*` ve `/` birimleri de çarpar, böler; hepsi giderse sonuç `ondalık`tır. `karekök` üsleri yarılar.
3. `+`, `-`, `%`, karşılaştırma, atama aynı birimi ister (T134).
4. Çevrim açıktır: `x.çevir<m>()`. Büyüklük aynı değilse derlenmez. Oranı birimsiz sayıya çevirmek: `(5<g> / 2<kg>).çevir<1>()` → 0.0025.
5. Yazdırınca birim de yazılır.

Çalışırken bedeli yoktur: birim yalnız tiptedir, değer olağan `ondalık`tır.

## Kararlar

**Sayı yazıldığı birimde kalır, sessizce SI'ye çevrilmez.** Çevrilseydi `1<km> + 1<m>` de derlenirdi. Ama ölçüldü: 9.856 değerin santimetrede 2.528'i, km/saatte 3.293'ü gidip gelince son basamağını yitirir (`5.3<cm>` → 5.300000000000001). K5 sessiz çevrimi yalnız kayıpsızken kabul eder.

**`s` yok, `sn` ve `saat` var.** Türkiye'de levhalarda ve konuşmada "km/s" çoğu zaman kilometre bölü saattir; SI'de saniyedir. Aradaki fark 3.600 kattır. İki anlamlı yazım yerine ikisi de açık yazılır; `s` yazana ikisi de gösterilir.

**Üs, birimin ardındaki rakamdır:** `m2`, `sn2`. Türkçede "120 m2" zaten böyle yazılır; birim kodlama ölçütü UCUM da öyledir. `^` kullanılmaz, dilde kuvvet değildir (U021). `/` yalnız ardındaki birimi böler: `J/kg/K`.

**Derece birimdir, radyan sayıdır.** `sin(90<derece>)` derlenmez, `sin(90<derece>.çevir<radyan>())` 1.0 verir. En sık fizik ödevi hatası derlemede yakalanır. Ters yön: `açı.çevir<derece>()`, düz sayıda da çalışır.

**Türetilmiş SI birimleri açılır:** `N` ile `kg*m/sn2` aynı tiptir. SI katsayısı 1 olmayanlar (`km`, `kN`, `dk`, `L`, `bar`, `derece`) ayrı birimdir, çevrim ister.

**Ayrı ad alanı.** Birimler yalnız `<…>` içinde aranır: `m`, `g`, `L` değişken adı olarak kalır, `kullan` gerekmez. Ankette (91 geliştirici) birim kitaplıklarının kullanılmama nedenleri arasında bilinmemesi, kullanımının zahmeti ve hız kaygısı sayıldı (McKeever ve ark., Software: Practice and Experience, 2021); üçü de dile gömülünce düşer.

**Söz dizimi çakışmaz.** Sayıya bitişik `<ad>` öteki yorumuyla zincir karşılaştırmadır (`5<a>b`), o zaten hatadır (S019).

## Bilinen sınırlar

- Tork ile enerji aynı birimdir (N·m = J); SI de ayırmaz.
- Sıcaklık yalnız kelvindir. °C'nin sıfırı kayıktır, çarpanla çevrilmez: `(20.0 + 273.15) * 1<K>`.
- Çevrim en çok iki yuvarlama yapar; bir çarpma ya da bölme yetiyorsa (km → m, cm → m) tek.
- `yuvarla`, `tam` birimlide yoktur: sonuç hangi birimin sayısı olduğunu yitirir. Önce ayırın: `(x / 1<m>).yuvarla()`.
- `Kaydedilebilir` değildir: dosyaya giden sayının birimini alıcı bilmez. Alan adına yazıp ayırın (`hızKmSaat`).
- Kullanıcının kendi birimi (`piksel`, `TL`), birim üzerinde genel fonksiyon ve `standart/matematik`in birimlisi: ayrı öneri.
