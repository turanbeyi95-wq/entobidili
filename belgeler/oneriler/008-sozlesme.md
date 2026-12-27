# Öneri 008 — Sözleşme: `ister` / `sağlar`

Durum: **1. aşama uygulandı** (27.12.2026); 2–4 açık · Dayanak: K3, K9, K15, K18; `belgeler/arastirma/rattle-2026-12-21.md`

## 1. Sorun

Test elle seçilmiş örneklerdir: yazanın aklına gelmeyen girdi denenmez. Fonksiyonun ne istediği ve ne garanti ettiği imzada yazmaz,
gövdeden ya da yorumdan çıkarılır.

## 2. Kural

```
fonksiyon böl(toplam: tam, kişi: tam) -> dizi<tam>
    ister kişi > 0
    sağlar sonuç.toplam() == toplam
    ...
son
```

- `ister`: çağıranın sağlaması gereken. **Her çalışmada**, sanal makinede ve yerelde, gövdeden önce denetlenir. Tutmazsa panik; koşul ve
  içindeki parametrelerin değerleri yazılır. Çağıran, çağrı yığınında görünür.
- `sağlar`: dönüşteki söz. `sonuç` dönen değerdir. Yalnız `entobi sına`da denetlenir, öteki kiplerde yalnız tipi. Fırlatılan hata söze aykırı değildir.
- `önce(ifade)`: `sağlar` içinde, ifadenin fonksiyona girişteki değeri. `değiştir` parametresinin eski hâli böyle yazılır.
- Sözler yalnız parametreleri görür; gövdedeki aynı adlı değişken karışmaz.
- Yeri gövdenin ilk satırlarıdır; en dış düzeydeki fonksiyonda ve yöntemde yazılır (S038). İsimsiz ve iç fonksiyon almaz.
- `ister`, `sağlar`, `önce`, `sonuç` başka yerde sıradan addır. `ister(x)` çağrıdır, `ister (x) > 0` sözleşmedir; biçimleyici aradaki boşluğu korur.
- Sözleşme isteğe bağlıdır; yazılmayan programın hızı ve anlamı değişmez.

### Deneme (`entobi sına`)

Sözleşmesi olan her fonksiyon, test yazılmadan, üretilen girdilerle denenir: 1000 kabul edilen girdi ya da 1 saniye. Girdiler küçükten büyüğe gider;
sınır değerleri, sıralı diziler, önceki girdiden alınan sayılar ve kaynakta yazılı sabitler araya karışır (`eğer x == 987654` dalı da denensin diye).
Girdilerin üçte biri seyrektir (`yok`lar, boş metinler çoğunlukta): hatalar "her şey boş, bir şey dolu" birleşimlerinde yığılır. Her koşuda aynı girdiler denenir. Bulunan hata, aynı hatayı veren en küçük
girdiye indirilir: `✗ böl(1, 2): 'böl' sözünü tutmadı: sağlar sonuç.toplam() == toplam (sonuç = [0, 0])`.

| Sonuç | Sayılır mı |
|---|---|
| `sağlar` tutmadı, panik, çağrılan fonksiyonun `ister`i tutmadı | hata |
| Küçük girdide (sayılar en çok 20) sayı sınırı aşıldı ya da çağrı bitmedi | hata |
| Büyük girdide aynısı | not düşülür, örneği yazılır |
| `ister` girdiyi kabul etmedi | girdi atlanır; kabul edilen azsa "koşul dar" notu |

Taşma büyük girdide hata sayılmaz: Entobi'de taşma panik verir, yanlış sonuç vermez; her toplama `ister` yazdırmak sözleşmeyi kullanılmaz kılardı.

Denenmeyenler nedeniyle yazılır: dosya, ağ, saat, ekran, `çık` ya da değişebilen küresele dokunan (dolaylı olarak da), fonksiyon, arayüz, kopyasız, `bitler`,
`yerleşim`, dilim ya da başka modülün gizli alanlı yapısını alan ve `güvensiz` fonksiyonlar. Genel fonksiyon, kısıtını karşılayan ilk iki tiple
(`tam`, `metin`, `ondalık` sırasıyla) ve programın kullandığı tiplerle denenir. Ondalık girdiler sonludur, boyu 10⁻²⁰ ile 10²⁰ arasındadır.

Söz verilen şudur: "1000 girdide denendi". İspat değildir; denenmeyen girdide hata kalabilir. Olası girdisi 65.536'yı geçmeyen fonksiyonda
(`tam8`, `bayt`, `mantık`, alansız çeşitler…) hepsi denenir ve öyle yazılır: `olası 256 girdinin hepsi denendi`. Bu ispattır.

Söz denetlenirken çağrılan fonksiyonların sözleri denetlenmez (Eiffel'in kuralı): birbirini kullanan iki söz (`derece` ↔ `radyan`) sonsuza dek çağrışmaz.
`ister` her zaman denetlenir.

### Ölçüm

- On bilinen algoritma (ikili arama, sıralama, birleştirme, ebob, taban çevirme…) kendiliğinden 125 yerde bozuldu. Deneme 118'ini yakaladı; kaçan 7'si
  davranışı değiştirmeyen değişikliktir (ör. aralığı ikiye değil üçe bölen ikili arama). Elle girdi yazılmadı. `sinav/deney/sozlesme_bulanik.py --boz`
- Standart kütüphane: `standart/matematik` (29 deneme) ve `standart/zaman` (7) sözleriyle yazıldı, `entobi sına standart/zaman` ile denenir. Yalnız sözlerle,
  elle test olmadan, takvim hesabına konan 50 hatanın 49'u yakalandı. Matematikte 90'ın 60'ı; kaçanlar sözün kendisini gevşeten,
  yalnız hızı etkileyen ya da 10^±200 büyüklüğündeki sayıları ilgilendiren değişikliklerdir (ondalık girdi o boya çıkmaz).
- Rastgele 5.000 sözleşmeli program, ayrı yazılmış modelle: `ister` iki yolda aynı yerde durdu; bulunan her örnek modelde de bozuktu.
- `ister`in bedeli: iki karşılaştırmalı koşul `fib(38)`de (126 milyon çağrı) 0,30 → 0,34 sn. Sözleşmesiz programların hızı değişmedi.

## 3. Aşamalar (kullanıcı 23.12.2026: ispat da istenir, bölünerek, acelesiz)

1. ~~**Denetle ve dene**~~ (yukarıda).
2. **Kendiliğinden kolay ispat:** tam sayı aralıkları ve doğrusal eşitsizlikler (sıfıra bölme, dizi sınırı, taşma, basit `ister`).
   Kanıtlanan denetim koddan silinir; kazanç hızla da ölçülür.
3. **Döngü ve toplam:** döngü değişmezi (`korur` gibi bir satır; adı açık) ve çağrıda sözleşmeyle akıl yürütme. Kendi küçük çözücümüz gerekir
   (dış bağımlılık yok).
4. **Elle yardımlı tam ispat:** gerekip gerekmediğine 3. aşamanın ölçümüyle karar verilir.

Her sözün sonucu açık yazılır: "kanıtlandı" ya da "N girdide denendi". Kanıtlanamayan söz derlemeyi durdurmaz. İspatlayıcının kendisi de
sınanır: kanıtladığı her söz 1. aşamanın denemesinden de geçmelidir; geçmeyen bir örnek ispatlayıcı hatasıdır.

## 4. Açık

- Yapının değişmezi (`Kesir`de `payda != 0`): bugün her yöntemde `ister` yazılır.
- Arayüz yönteminin sözleşmesi, uygulayan her tipte denetlenmek üzere.
- `entobi sına --boz`: gövdeyi bilerek bozup zayıf sözleşmeyi göstermek (ölçüm düzeneğindeki gibi).
- Koşulda yan etki yasağı: bugün denetlenmez.
