# Öneri 008 — Sözleşme: `ister` / `sağlar`

Durum: **taslak** (23.12.2026), uygulanmadı · Dayanak: K3, K9, K15, K18; `belgeler/arastirma/rattle-2026-12-21.md`

## 1. Sorun

Test bugün elle seçilmiş örneklerdir (`sına…` + `doğrula`): yazanın aklına gelmeyen girdi denenmez. Fonksiyonun ne istediği ve ne
garanti ettiği imzada yazmaz, gövdeden ya da yorumdan çıkarılır.

## 2. Öneri

```
fonksiyon böl(toplam: tam, kişi: tam) -> dizi<tam>
    ister kişi > 0
    sağlar sonuç.toplam() == toplam
    ...
son
```

- `ister`: çağıranın sağlaması gereken koşul. Tutmazsa panik; yer olarak çağrı satırı gösterilir.
- `sağlar`: dönüşteki garanti. `sonuç` dönen değerdir. Yalnız `entobi sına` altında denetlenir.
- `entobi sına`, sözleşmeli her fonksiyonu test yazılmadan sınar: küçük değerlerin hepsi, sınır değerleri, tohumlu rastgele girdi.
  `ister`i tutmayan girdi atlanır. Hatada bulunan en küçük girdi yazılır.
- `entobi sına --boz`: gövdeyi bilerek bozup sözleşmenin yakalayıp yakalamadığını sayar (zayıf sözleşmeyi ortaya çıkarır).
- Sözleşme isteğe bağlıdır; yazılmayan program değişmez.

### Aşamalar (kullanıcı 23.12.2026: ispat da istenir, bölünerek, acelesiz)

1. **Denetle ve dene:** yukarıdakiler. İspat yok, denenmeyen girdide hata kalabilir.
2. **Kendiliğinden kolay ispat:** tam sayı aralıkları ve doğrusal eşitsizlikler (sıfıra bölme, dizi sınırı, taşma, basit `ister`).
   Kanıtlanan denetim koddan silinir; kazanç hızla da ölçülür.
3. **Döngü ve toplam:** döngü değişmezi (`korur` gibi bir satır; adı açık) ve çağrıda sözleşmeyle akıl yürütme. Kendi küçük çözücümüz gerekir
   (dış bağımlılık yok).
4. **Elle yardımlı tam ispat:** gerekip gerekmediğine 3. aşamanın ölçümüyle karar verilir.

Her sözün sonucu açık yazılır: "kanıtlandı" ya da "N girdide denendi". Kanıtlanamayan söz derlemeyi durdurmaz. İspatlayıcının kendisi de
sınanır: kanıtladığı her söz 1. aşamanın denemesinden de geçmelidir; geçmeyen bir örnek ispatlayıcı hatasıdır.

## 3. Açık sorular

1. `ister` her çalışmada mı denetlensin, bedeli ne? Derleyici hangilerini kanıtlayıp silebilir?
2. Dosya, ağ, ekran kullanan fonksiyon otomatik sınanmamalı; bunu ayırmak K18 etki modeline bağlı.
3. Koşul içinde yan etki ve hata verebilen çağrı yasak mı? Değişen (`değiştir`) parametrenin eski değeri nasıl yazılır?
4. Adlar: `ister`, `sağlar`, `sonuç` bağlama duyarlı olmalı (`g.sonuç()` ve var olan programlar bozulmamalı).

## 4. Kabul ölçütü

Ön deneydeki 19 hatanın hepsi elle girdi yazmadan yakalanır. Hataları sözleşmeyi yazandan başkası seçerek deney yinelenir. Sözleşmesiz
programların hızı ve anlamı değişmez.
