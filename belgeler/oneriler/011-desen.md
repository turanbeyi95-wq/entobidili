# Öneri 011 — Metinde kalıpla arama: `standart/desen`

Durum: **uygulandı** (25.12.2026; açık: S-1, S-2) · Dayanak: kütüphane kararı (TASARIM, sıra 2; "her şey Türkçe"), K1, K2, K3, K4, K9, K17 · Bağımlı: öneri 001 (hata), 005 (değer anlamı)

## 1. Bugün ne var, sorun ne

Metinde yalnız düz arama var: `içerir`, `bul`, `böl`, `değiştir`. "Dört rakam, tire, iki rakam", "e-postaya benzeyen her şey", "birden çok boşluğu tek boşluk yap" gibi işler harf harf
gezen döngüyle yazılır; uzun olur ve sınır durumlarında yanılır.

## 2. Ölçütler

1. **Süre sınırı:** hiçbir desen ve metinde süre patlamaz; adım sayısı en çok desen boyu × metin boyu ile orantılıdır.
2. **Okunurluk:** deseni, onu ilk kez gören ve Türkçe bilen biri okuyabilir. Entobi metninde kaçış yazmadan yazılır.
3. Yanlış desen, neresinin yanlış olduğunu söyleyen bir hatadır; sessizce başka anlama gelmez.
4. "Bulunamadı" `yok`tur (K2). Harf sırası `metin`in öbür yöntemleriyle aynıdır: harf harf, bayt değil.
5. Harf sınıfları ve büyük/küçük harf Türk alfabesine göre doğrudur (`I` ↔ `ı`, `İ` ↔ `i`).

## 3. Başka dillerden alınan dersler

| Ders | Kaynak | Buradaki karşılığı |
|---|---|---|
| Geri izleyen motor bazı desenlerde üstel yavaşlar: `a?ⁿaⁿ` 29 harfte Perl'de 60 sn'yi aşar, durum kümesiyle 20 µs | Cox, "Regular Expression Matching Can Be Simple And Fast" | Geri izleme yok; durum kümesi ilerletilir (5) |
| Tek kuraldaki `.*.*=.*` bütün işlemcileri doldurdu, 27 dakika kesinti; çözüm olarak süre güvencesi veren motora geçiş planlandı | Cloudflare, 2 Temmuz 2019 | Ölçüt 1 |
| Süre güvencesi veren motorlar geriye başvuruyu (`\1`) ve ileri/geri bakışı desteklemez | RE2 sözdizimi, Go `regexp` | Bu ikisi yok (7) |
| Parçaların yakalanması durum kümesinde de olur: her durum kendi konumlarını taşır, öncelik sırası listenin sırasıyla korunur | Cox, "Regular Expression Matching: the Virtual Machine Approach" (Pike) | 5 |
| Boş eşleşme kuralı dillerde farklı: `x*` → `-`, `abxd`: Python `-a-b--d-`, Go `-a-b-d-` | Python `re`, Go `regexp` belgeleri | Go'nunki: önceki eşleşmeye bitişik boş eşleşme sayılmaz |
| Tırnaklı düz metin ve adlı sınıflar, simge yığınından okunurdur; Swift aynı amaçla sözcüklü bir kurucu ekledi | Pomsky, Swift SE-0351 | 4 |

## 4. Desenin yazımı

Yaygın yazım (`^\d{4}-\d{2}$`) burada iki nedenle uygun değildir. Entobi metninde `\` ve `{` kaçış ister: `"^\\d\{4\}-\\d\{2\}$"`. Harfleri de İngilizce sözcüklerin baş harfidir
(`d`igit, `w`ord, `s`pace). Desen Türkçe sözcüklerle yazılır, **düz metin tek tırnaktadır**, boşluk yalnız ayırır:

| Desen | Uyduğu |
|---|---|
| `rakam 4 '-' rakam 2` | `2026-12` |
| `'0'? rakam 3 boşluk? rakam 4` | `0532 1234`, `5321234` |
| `[harf rakam '._-']+ '@' [harf rakam '-']+ ('.' harf+)+` | `ada.k@ornek.com.tr` |
| `yıl: (rakam 4) '-' ay: (rakam 2)` | parçalar adıyla alınır |
| `'evet' veya 'hayır'` | ikisinden biri |

| Parça | Anlamı |
|---|---|
| `'metin'` | düz metin; tırnağın kendisi `''` |
| `harf`, `büyükHarf`, `küçükHarf`, `rakam` (yalnız `0`–`9`), `boşluk` (boşluk, sekme, satır sonu…), `herhangi` (satır sonu dahil her harf) | tek harf |
| `['abc' 'a'..'z' rakam]`, `değil ['"' rakam]`, `değil boşluk`, `değil 'a'` | içindekilerden biri; anılanlar dışında bir harf |
| `x?`, `x*`, `x+`, `x 3`, `x 2..=4`, `x 2..` | 0–1, 0+, 1+, tam 3, 2'den 4'e, en az 2 kez; olabildiğince çok alır |
| `x+ kısa` | olabildiğince az alır |
| `( … )` | öbekleme; `ad: ( … )` öbeği adıyla yakalar |
| `a veya b` | soldaki yeğlenir; en gevşek bağlanan |
| `baş`, `bitiş`, `satırBaşı`, `satırBitişi`, `sözcükSınırı` | yer; harf tüketmez |

- Adsız yakalama yoktur: `( … )` yalnız öbekler. Sıra numarasıyla alınan parça, desene öbek eklenince sessizce kayar.
- `'a'..'z'` Unicode sırasıyladır, Türkçe harfleri **içermez**; harf istenen yerde `harf` yazılır. Belgede ve `['a'..'z']` hatasının notunda söylenir.
- Bilinmeyen sözcük hatadır ve yakın adı önerir (`harfler` → `harf`).

## 5. İşlemler

```
kullan standart/desen

değişken tarih = dene desen.yeni("gün: (rakam 1..=2) '.' ay: (rakam 1..=2) '.' yıl: (rakam 4)")
tarih.uyuyorMu("25.12.2026")                       // mantık: metnin bütünü uyuyor mu
tarih.bul("bugün 25.12.2026")                    // Eşleşme? : ilk uyan yer
her e tarih.hepsi(metin) içinde                  // dizi<Eşleşme>
    yaz(e.metin, e.baş, e.son, e.al("yıl"))      // al: metin? (öbek kullanılmadıysa yok; desende olmayan ad panik)
son
boşluklar.değiştir(m, " ")                       // yeni metin olduğu gibi konur, içinde özel yazım yoktur
tarih.dönüştür(m, fonksiyon(e: desen.Eşleşme) -> metin … son)
ayraç.böl(m)                                     // dizi<metin>
```

- `desen.yeni(kalıp, harfAyrımı: doğru)`; `harfAyrımı: yanlış` büyük/küçük harfi Türkçe kuralla eşit sayar.
- `desen.yeni` `fırlatır DesenHatası` (`konum`: harf sırası, `açıklama`). Desen değerdir: bir kez kurulur, çok kez kullanılır, göreve verilebilir.
- **Çalışması:** desen küçük bir komut dizisine çevrilir; bir arama metni bir kez, soldan sağa okur ve olası bütün durumlar birlikte ilerletilir. Bir durum aynı harfte iki kez listeye girmez;
  süre sınırı buradan gelir. En soldaki eşleşme, eşitlikte öncelik sırası (Perl ve Python ile aynı) kazanır.
- Süre sınırı **tek arama** içindir. `hepsi`, `böl`, `değiştir` her eşleşmeden sonra yeniden arar; her eşleşme uzağa bakmayı gerektiriyorsa (`'x'* 'b' veya 'x'`) toplam süre
  metin boyunun karesine çıkabilir. Aynı sınırlama Rust `regex`te de vardır ve belgesinde yazılıdır (`find_iter`).
- Sayılı tekrar komutları çoğaltır (`(x 100) 100` → 10.000). Komut sayısı 10.000'i aşan desen `DesenHatası`dır; bellek sessizce büyümez.

## 6. Uygulama ve kabul

Bütünüyle Entobi ile yazılır (`standart/desen.ent`), derleyicide değişiklik istemez.

1. Rastgele desen ve metinlerde sanal makine = yerel = Python: aynı ağaç Python `re` yazımına çevrilir; eşleşme yeri, öbekler, `hepsi`, `değiştir`, `böl` karşılaştırılır. Boş eşleşme kuralı
   hakemde 3. bölümdeki gibi uygulanır.
2. Süre: `('a'?) n 'a' n` ve `(('a'*)*)* 'b'` için metin iki katına çıkınca süre en çok üç katına çıkar; adım sayısı ölçülür.
3. Rastgele bozuk desenler çökertmez; her hatanın konumu desenin içindedir.
4. Türkçe: `harf`, `büyükHarf`, `küçükHarf` ve `harfAyrımı: yanlış`, `metin`in kendi yöntemleriyle bütün Unicode harflerinde tutarlıdır.
5. Bilinçli hataların davranış değiştirenlerinin en az %90'ı yakalanır.
6. Kısa rehbere (`YAPAY_ZEKA_REHBERI.md`) sığan bir tabloyla model, desen isteyen görevleri yazabilir: 5 yeni sınav görevi, orta boy modelde ilk denemede en az %80.

**Sonuç (25.12.2026).** 1: 80.000'den çok rastgele desende fark yok. 2: süre metinle doğru orantılı arttı (`--adim`). 4: bütün Unicode'da aynı (`--harfler`); Rust Unicode 17, Python 16
olduğundan iki yeni küçük harf ayrı sayılır. 5: 70 bilinçli hatanın 68'i yakalandı, kalan ikisi davranışı değiştirmiyor. İlk turda 59'du: sınama alfabesine `@` ve U+0000 eklendi, `--harfler`
tura katıldı. 6: Sonnet 5.6 15/15, Haiku 5.5 10/15 (`LLM_SINAVI.md` §10); `değil boşluk` yazımı bu sınavdan sonra kabul edildi.

## 7. Dışarıda bırakılanlar

- **Geriye başvuru, ileri ve geri bakış:** süre sınırıyla bağdaşmaz.
- **Yaygın regex yazımı ikinci yol olarak:** K4. Başka yerden alınan regex'i çeviren bir araç, istenirse, dile değil araçlara eklenir.
- **Derlerken denetlenen desen:** yazılı sabit desenin hatasını derleyicinin göstermesi iyi olur; ayrı iş (S-1).

## 8. Açık sorular

- S-1: `desen.yeni("…")` yazılı metinle çağrılınca derleyici deseni kendisi denetleyip `dene`yi gereksiz kılabilir mi?
- S-2: Hız yetmezse durum kümelerini saklamak (tembel belirlenimci motor) gerekir mi? Ölçülmeden yapılmaz.

## Kaynaklar

- Russ Cox: https://swtch.com/~rsc/regexp/regexp1.html , https://swtch.com/~rsc/regexp/regexp2.html
- RE2 sözdizimi: https://github.com/google/re2/wiki/Syntax · Go: https://pkg.go.dev/regexp · Python: https://docs.python.org/3/library/re.html
- Cloudflare: https://blog.cloudflare.com/details-of-the-cloudflare-outage-on-july-2-2019/
- Rust `regex`: https://docs.rs/regex
- Pomsky: https://github.com/pomsky-lang/pomsky · Swift SE-0351: https://forums.swift.org/t/accepted-se-0351-regex-builder-dsl/58972
