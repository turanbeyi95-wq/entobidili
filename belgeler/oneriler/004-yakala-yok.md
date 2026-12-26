# Öneri 004 — `yakala _ => yok` değeri `T?` yapar

Durum: **kabul edildi, uygulandı** (08.11.2026; kullanıcı onayı: "o üç işe başla", L1) · Dayanak: LLM sınavı ilk koşu
sonuçları §2.3, §3.2 (C7), §4.4 L1 (`belgeler/arastirma/llm-sinavi-sonuclari-2026-11-01.md`); görev bulguları C7
(`belgeler/arastirma/llm-sinavi-gorev-bulgulari.md`) · Bağlı: öneri 001 (hata modeli, 4.4 b `yakala`).

## 1. Sorun

Hata verebilen bir işlemden "değer ya da yok" almanın en doğal yazımı reddediliyordu:

```entobi
fonksiyon sayıMı(m: metin) -> tam?
    döndür m.tam() yakala _ => yok      // eskiden T002: 'tam' bekleniyordu, 'yok' bulundu
son
```

`yakala` ifadesinin tipi başarı tipiydi (`tam`), kol da o tipte değer vermeliydi. Tanı "'yok' olabilmesi için tipi
'tam?' yazın" diyordu; tip zaten `tam?` iken. LLM sınavında (01.11, dört model) bu kalıp en pahalı tek sorundu: 109
yörünge, 50 T002 takılmasının 42'si; ardılı T056 (`yok` ile karşılaştırma) 6 takılma. Karşı-olguda yalnız bu satırlar
düzeltilince Haiku 5.5'in tipler K1'i %50'den %83'e çıktı.

## 2. Kural

`x yakala …` ifadesinde bir kol `yok` veriyorsa (tek kollu `yakala _ => yok`, çok kollu biçimde herhangi bir kol ya
da `yoksa`) ve

- beklenen tip `T?` ise ya da beklenen tip yoksa (tipsiz `değişken`, `yaz(...)`, işlenen, dizi öğesi),

ifadenin tipi `T?` olur (`T` başarı tipi). Başarı değeri `T?`ye sarılır, öbür kollar `T` ya da `yok` verir. Beklenen
tip `ondalık?` ve başarı tipi `tam` ise değer ondalığa çevrilip sarılır (`tam?` → `ondalık?` genişlemesi dilde yok).

Değişmeyenler:

- Yer `yok` alamıyorsa (`değişken n: tam = … yakala _ => yok`, `-> tam` dönüş) hata kalır. Tanı yerinde ve tektir:
  "'yakala' kolu 'yok' veriyor, burada 'tam' bekleniyor", öneri "bir 'tam' değeri verin: yakala _ => 0 — ya da bu
  yerin tipini 'tam?' yazın". Ardıl uyuşmazlık çıkmaz. Makine düzeltmesi yok: iki doğru yol var, niyet bilinmez.
- Başarı tipi zaten `T?` ise bir şey değişmez.
- Değeri kullanılmayan deyim `kaydet(x) yakala _ => yok` (bilerek yok sayma) aynıdır.
- Beklenen tip başka bir tipse (`metin` yerde `tam()`), ifade `tam?` olur ve olağan uyuşmazlık tanısı çıkar.

## 3. Neden bu yol

- **Başka dillerde aynı kavram var:** Swift `try?` hatayı `nil`e çevirip `T?` verir; Rust `.ok()` `Result<T, E>`'yi
  `Option<T>` yapar; Kotlin `runCatching { }.getOrNull()`. Python'da `try/except: return None` kalıbı.
- **Sessiz yanlış açmaz:** sonuç `T?` olduğu için `yok` denetlenmeden kullanılamaz (Entobi'nin `yok` güvenliği). Hata
  bilgisi yitirilir, ama bunu `_` ile açıkça yazan kullanıcıdır; `yakala _ => 0` ile aynı ölçüde bilinçli.
- **Yeni sözdizimi yok:** zaten yazılan kalıp çalışır hale gelir; rehbere tek cümle eklenir.

Düşünülen ve seçilmeyenler:

- Ayrı bir işleç (`dene?`, `f()?`): yeni sözdizimi, modeller yazmıyor; sorun yazılan kalıptaydı.
- Yalnız tanıyı düzeltmek (T1 tek başına): kullanıcıyı `eşle` ya da fonksiyonda `yakala _ => döndür yok` dolambacına
  gönderir; doğal kalıbı reddetmeyi sürdürür.
- Her bağlamda genişletmek (beklenen tip `tam` iken de): o zaman hata beklenen yerde değil, sonraki atamada genel bir
  uyuşmazlık olarak çıkardı; yerinde ve özel tanı daha açık.

## 4. Ölçüm (08.11.2026)

LLM sınavının 01.11 koşularındaki (Sonnet, Haiku 5.5, Haiku 4.5, Codex) derlenemeyen 1.052 farklı model programı
d5e6612 ikilisiyle ve bu ikiliyle görevin bütün vakalarında koşuldu:

| | program |
|---|---|
| artık derleniyor, bütün vakalar doğru | 138 |
| artık derleniyor, en az bir vaka yanlış | 50 |
| artık derleniyor, panik / zaman aşımı | 6 / 1 |
| yine derlenmiyor (başka nedenler) | 849 |

Modele göre artık derlenen: Haiku 4.5 102, Haiku 5.5 75, Codex 17, Sonnet 1. Yanlış ya da panik veren 56 programın
çıktısında, beklenen çıktıda olmayan bir `yok` sızıntısı arandı: tek aday, modelin kendi "böyle bir tarih yok"
iletisiydi (yanlışlık tatil satırının işlenmesinde). Yanlışlar modellerin mantık hatası; çoğunun aynı aşamadaki
sonraki turu da yanlış ya da derlenmiyor.

Bu ölçüm sınavın yeniden koşulması değildir: modeller yeni kuralı bilerek yazmadı, eski turların programları yeniden
değerlendirildi. Etki, sınav yeniden koşulunca (rehberdeki yeni cümleyle) ölçülür.

Yeniden koşu (08.11, `f85da24`, Sonnet ve Haiku 5.5): Haiku'da T002 69 → 5 yörünge (takılma 12 → 0), T056 14 → 0;
ilk deneme doğru %59 → %87. Artışın ≈ üçte biri aynı programların bugünkü ikiliyle derlenmesinden, kalanı
rehberle birlikte modelin farklı yazmasından (`belgeler/arastirma/llm-sinavi-sonuclari-2026-11-08.md` §2).

## 5. Uygulama

- `src/denetci.rs` `catch_expr`: beklenen tipi alır; `catch_nil_arm` `yok` veren kolu bulur; genişleme ve C7 tanısı.
- Testler: `testler/yakala_yok_genisleme.ent` (fonksiyon dönüşü, tipli ve tipsiz değişken, kendi `fırlatır`
  fonksiyonu, `Sonuç` değeri, çok kollu biçim, dizi, alan, `??`, `ondalık?`), `testler/hata_yakala_yok_tam.ent`.
- Rehber §12 bir madde; kılavuz "fırlatır, fırlat, dene, yakala" bölümüne koşulan bir örnek.
