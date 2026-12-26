# Öneri 017 — Değer veren `eğer` ve `eşle`

Durum: **uygulandı** (26.12.2026) · Dayanak: `arastirma/yorumlar-ve-diller-2026-12-25.md` 7. sıra, LLM sınavı S5/L6 · Kırıcı değil

```entobi
değişken durum = eğer puan >= 50 ise "geçti" yoksa "kaldı" son

değişken indirim = eğer adet > 100 ise
    20
yoksa eğer adet > 10 ise
    5
yoksa
    0
son

değişken ad = eşle gün
    Cumartesi, Pazar => "hafta sonu"
    yoksa => "hafta içi"
son
```

**Neden.** İki değerden birini seçmek için bugün beş satır ve değiştirilebilir bir değişken gerekir. Sınavda modeller bunu en çok yazılan olmayan özellik olarak denedi: tek satırlık 78 koşullu
ifadenin 70'i `son` ile bitiyordu, 8'i `son`suzdu. Biçim bu ölçümden seçildi: dilin blok kuralı (`eğer … son`) burada da geçerlidir, ikinci bir kural öğrenilmez (K4).

**1. Kural.** `eğer` ve `eşle`, bir değer beklenen yerde yazılırsa değer verir. Satır başındaki `eğer` ve `eşle` deyimdir, anlamı değişmez.

**2. Kol.** Kol, `yakala` kolu gibi, ya tek bir değerdir ya da akışı bitiren deyimdir (`döndür`, `fırlat`, `dur`, `devam`). Birden çok deyim gerekiyorsa deyim biçimi kullanılır: iki biçimin ayrımı
budur. `eğer`de değer alt satıra yazılabilir; `eşle` kolunda, `yakala`da olduğu gibi, `=>` ile aynı satırdadır.

**3. Her yolda değer.** `yoksa` zorunludur (`eğer`); `eşle` bütün durumları ele alır ya da `yoksa =>` yazar (T040). Eksik kol derleme hatasıdır, sessizce `yok` olmaz (K2).

**4. Tip.** Yerin tipi belliyse (`değişken n: ondalık = …`, parametre, dönüş) her kol ona uymalıdır. Belli değilse kolların ortak tipidir: `tam` ile `ondalık` → `ondalık`, `T` ile `yok` → `T?`; ortak tip
yoksa hatadır (T002, uymayan kolda). Dizi yazımının (`[1, 2.5]`) kuralıyla aynıdır.

**5. Değerlendirme.** Önce koşul (ya da eşlenen değer), sonra yalnız seçilen kol çalışır. Koşuldaki daraltma kolda geçerlidir: `eğer x != yok ise x yoksa 0 son`. İfadenin içindeki daraltma ifadenin
dışına çıkmaz: ifade `ve`, `??` ya da başka bir kolun içinde hiç çalışmamış olabilir.

**Seçilmeyenler.** `son`suz tek satır (`eğer k ise a yoksa b`): iç içe yazılınca `yoksa`nın kimin olduğu belirsizleşir; yazılırsa ileti `son`u ekletir (`düzelt`). `k ? a : b`: yeni işaret, `?` zaten `yok` için.
Kolda blok (Rust, Kotlin): "bloğun son satırı değerdir" kuralı gizli bir dönüştür, yeni başlayan için tuzaktır.

**Kabul.** (1) Rastgele üretilen, iç içe değer veren koşullar iki yolda da (sanal makine, yerel) aynı işin deyimle yazılmışıyla ve Python modeliyle aynı sonucu verir; kolların yan etkisi yalnız seçilen
kolda görünür. (2) Çöp toplayıcı stres kipinde ve sızıntı denetiminde temiz. (3) `son`suz ve `yoksa`sız yazım, `?:` ve `a if k else b` doğru biçimi gösteren tanı verir.

**Uygulama.** Yeni ağaç düğümü tektir: `ExprKind::Choice`, içinde olağan `Stmt::If`/`Stmt::Match`; kolun değeri `Stmt::Give`. Denetçi deyimi olduğu gibi denetler (daraltma, eksik durum, ödünç ve görev
kuralları ayrıca yazılmadı), kollar bir sonuç yereline yazar, IR'de `yakala` gibi `EK::Seq` olur. Sanal makine ve yerel üretici değişmedi.

**Sınamaların bulduğu, düzeltilen kusurlar.** `a[i] = eğer … ise …` satırı "koşulda '=' kullanılamaz" (S018) sanılıyordu. Sayı ve metin üzerinde `yoksa`sız `eşle` değer isteyince sessizce `yok` kalıyordu (T040
oldu). Tek satırda unutulan `son`, dışarıdaki fonksiyonun `son`unu yutuyordu. Kopya uyarısı (U014) `f() yakala _ => []` ve taze değer seçen koşulda haksız çıkıyordu; ilki eski bir kusurdu.

**Ölçüm.** Sınav kayıtlarındaki 4292 programdan, yalnız bu yazım yüzünden reddedilen 10'u artık derleniyor.
