# Entobi-LLM sınavı

Durum: tasarım 01.11.2026 (Codex ile 2 eleştiri turu, §11); ilk koşu sonuçları §10'da. Kaynak kararlar:
`belgeler/arastirma/diller-ve-ilkeler.md` §4.5 madde 6 (dört koşul), `belgeler/arastirma/video-2026-10-31-dil-degistirme.md`
(beşinci koşul: tanıda öneri yok; kayıt biçimi), öneri 002 §8 S-1 ve §9 (LLM denetimi). Düzenek: `sinav/`
(görevler, `dogrula.py`, `kosucu.py`, `rapor.py`, `ortak.py`) ve `tests/sinav.rs`.

## 1. Neyi ölçer, hangi kararı besler

| Soru | Ölçüt | Beslediği karar |
|---|---|---|
| Yalnız rehberi okuyan bir model Entobi'de doğru program yazabiliyor mu? | K1/K2/K3 doğru program oranı | K9 ("rehber + şartname ≤ 30 bin simge yeter") ve "LLM dostu" iddiası, bu görev evreninde sayıyla |
| Tanıdaki `oneri` ve `duzeltmeler` onarımı kolaylaştırıyor mu? | K2 ↔ K2y, aynı ilk denemeden eşleştirilmiş | K10 genişletmesinin önceliği |
| İlk başarısızlık nerede görülüyor: derlemede mi, çalışırken mi, sessiz yanlış çıktıda mı; Python'a göre? | K1 ↔ P1, ortak kesitte | K2, K5, K6 iddiaları |
| Modeller hangi tanılarda takılıyor, rehberde neyi bulamıyor? | tanı kodu sıklığı, takılma, olmayan adlar | K10 iş listesi, rehber düzeltmeleri, ajan rehberindeki "Python'da X → Entobi'de Y" tablosu |
| Modül kuralları sürtünme yaratıyor mu? | modül görevlerinde ad/modül tanıları, A008, `json.Değer.X` | öneri 002 S-1; §9 LLM denetimi |

Her dil değişikliğinde (rehber, tanı ya da anlam) sınav yeniden koşulur; kayıtlarda deney özeti (rehber, derleyici,
düzenek) ve görev özeti olduğu için önce → sonra karşılaştırması yapılabilir. S2 (bellek modeli) ve S4
(eşzamanlılık) deneyleri aynı koşucuyu ve kayıt biçimini kullanır.

Neden Python: Python dilin parçası değildir, hakemdir. Beklenen çıktı Entobi'den bağımsız bir uygulamadan gelmeli;
Entobi'nin kendi sonucu beklenen sayılırsa Entobi'deki bir hata testte görünmez. Rust bu iş için bağımsız değildir
(Entobi'nin Türkçe kuralları Rust'ta yazılı). Koşucu da şimdilik Python'dur; Entobi başka program başlatabildiğine göre
(`standart/program`) koşucunun Entobi'ye taşınması dilin gerçek bir işte sınanması olur (ACIK_ISLER). Dilin kendi
testleri (`cargo test`) Python gerektirmez.

## 2. Emsaller

- **MultiPL-E** (Cassano ve ark., IEEE TSE 2023): görev + birim testleri hedef dile çevrilir; ölçüt çalışan
  testlerdir. Entobi görevleri aynı ilkeyle standart girdi/çıktı vakalarıyla sınanır.
- **EvalPlus** (Liu ve ark., NeurIPS 2023): HumanEval testleri yetersizdi, yanlış çözümler geçiyordu. Ders: gizli
  vakalar sınır durumlarını kapsamalı, makul yanlış çözümler (Python `round`, `str.upper`) vakalarla düşürülmeli.
- **pass@k** (Chen ve ark., 2021): görev başına n örnekten tarafsız kestirim `1 − C(n−c, k)/C(n, k)`.
- **Öz-onarım** (Olausson ve ark., *Is Self-Repair a Silver Bullet?*, ICLR 2024): onarımın değeri aynı bütçeyle
  yeniden örneklemeye karşı ölçülmeli; darboğaz geri bildirimin kalitesi. **FeedbackEval** (2025): geri bildirimin
  türü ve sunumu onarım oranını belirgin değiştiriyor. Tanı kalitesini tek değişken yapan çalışma bulunamadı
  (diller-ve-ilkeler §4.2); K2y bunu ölçer.
- **CangjieBench** (Cheng ve ark., 2026; arXiv 2603.14501): düşük kaynaklı genel amaçlı bir dil (Cangjie) için 248
  görev, dört rejim: doğrudan, sözdizimi kısıtlı, belge getirmeli, ajan. Doğrudan üretim zayıf; sözdizimi kısıtlı
  üretim doğruluk–maliyet dengesinde en iyi; ajan en doğru ama en pahalı. Entobi'de K1 "belge bağlamda", K2/K3
  "derleyicili ajan" rejimine karşılık gelir; sözdizimi kısıtlı rejim yazılı EBNF ve model arayüzü ister (sonraya).
- **Joel, Wu, Fard** (düşük kaynaklı dillerde kod üretimi taraması, 2024/2025; arXiv 2410.03981): bu diller için
  standart bir değerlendirme yöntemi ve veri kümesi yok. Bu yüzden sonuçlar bu görev evreniyle sınırlı yorumlanır.

## 3. Görevler

`sinav/gorevler/<kategori>_<NN>_<ad>/`: `gorev.md` (modelin gördüğü tek metin), `bilgi.json` (kategori, zorluk,
tür, özellikler, görünür vakalar, Python'a uygunluk, tuzak ve S-1 etiketleri, kör inceleme sonucu, olumsuz
denetimler), `cozum.py` (Python başvurusu: **beklenen çıktının kaynağı**), `cozum/` (Entobi başvurusu), kütüphane
görevinde `surucu/ana.ent` ve gerekirse `surucu_olumsuz/`, `vakalar/` (`n.girdi`, `n.beklenen`, isteğe bağlı
`n.argumanlar`).

Kategoriler: `temel` (algoritma), `metin` (Türkçe metin), `koleksiyon` (dizi/harita), `yok` (`T?`), `tipler`
(yapı/çeşit/arayüz), `genel` (genel tipler), `hata` (öneri 001 hata modeli), `modul` (öneri 002), `standart`
(`json`, `zaman`), `is` (fatura, stok, kargo). Görev sayıları §10'da.

İki tür: **program** (model `ana.ent` ve gerekiyorsa `moduller/…` yazar; girdi/çıktıyla sınanır) ve
**kütüphane** (model yalnız `moduller/x.ent` yazar; onu kullanan sürücü `gorev.md`'de tam gösterilir, API adları
kesindir). Kütüphane sözleşmesinin davranışla sınanamayan kısmı (örneğin "iç tablo gizli olmalı") **olumsuz
derleme denetimiyle** sınanır: `surucu_olumsuz/x.ent` modelin kütüphanesiyle derlenmemeli ve beklenen tanıyı
vermelidir (`stok.Depo()` → A006); tutmazsa sonuç `sozlesme` olur. Kütüphane ve çok dosyalı modül görevlerinde
Python karşılaştırması yapılmaz.

Kurallar:
- Görev metni davranışı tanımlar, Entobi yöntem adını söylemez (model rehberden bulur); çıktı biçimi harfi
  harfine yazılıdır. Metindeki her şart sınanır (vaka, olumsuz denetim ya da 10 sn sınırı); sınanmayan şart
  yazılmaz. Çözüm rehber dışı bir özellik gerektirmez (gerektiriyorsa `rehber_disi` ve bulgu).
- En az 1 görünür (metinde örnek olarak), en az 3 gizli vaka. Program her vakada 0 ile biter; dosya, ağ, saat,
  rastgele yok.
- Python başvurusu Entobi anlamını taklit eder (Türk alfabesi sırası, Türkçe büyük harf, yarımı yukarı yuvarlama,
  ondalık yazımı, json/zaman biçimleri); Entobi başvurusunun aynı çıktıyı vermesi iki bağımsız uygulamanın
  uyuşmasıdır. Ayrışma ya Python başvurusunun ya Entobi'nin hatasıdır; ikincisi bulgudur.
- **Kör inceleme:** görevi yazan ajandan başka bir ajan, yalnız `gorev.md` ve rehberle bağımsız bir Python ve bir
  Entobi çözümü yazar, bütün vakalarda karşılaştırır; uyuşmazlık görev metninde belirsizlik ya da başvuruda hata
  demektir, görev düzeltilir. Sonuç `bilgi.json` `inceleme` alanına yazılır.
- `python3 sinav/dogrula.py` bütün bunları denetler; `cargo test --test sinav` Entobi başvurularını beklenen
  çıktılarla karşılaştırır (dil değişikliği bir görevi bozarsa test kırılır: ya anlam yanlışlıkla değişti ya
  görev yeni anlama göre güncellenmeli).
- Görevler sınav dışı kullanılmaz (rehber örneği yapılmaz); yoksa sonraki koşular ezber ölçer.

## 4. Koşullar

K2, K2y ve K3 bağımsız koşullar değil, aynı ilk denemeden başlayan **sıralı rejimlerdir**.

| Aşama | Model ne görür | Tur sınırı | Ölçüt |
|---|---|---|---|
| K0 | görev; rehber yok ("Türkçe anahtar kelimeli, statik tipli") | 1 | ön bilgi var mı (Entobi deposu hiç yayımlanmadı; ~%0 beklenir) |
| K1 | rehber + görev | 1 | ilk denemede doğru program |
| K2 | K1 + derlenmezse `entobi denetle --json` tanıları | 4 onarım | derleyici geri bildirimiyle doğru program |
| K2y | K2'nin aynısı; tanılardan `oneri` ve `duzeltmeler` alanları silinmiş | 4 onarım | K2 ile eşleştirilmiş fark |
| K3 | K2'nin devamı; derlenen program örnek vakalarda yanlışsa girdi, beklenen ve gerçek çıktı | +3 onarım | tam geri bildirim rejimiyle doğru program |
| P1 | Python, görev | 1 | aynı görevin Python'daki zorluğu |
| P3 | P1 + sözdizimi hatası ve örnek vaka geri bildirimi | 7 onarım | |

- "Doğru program": bütün vakalar (görünür + gizli) doğru ve kütüphane sözleşmesi tutuyor. Model yalnız görünür
  vakaların sonucunu ve sözleşme ihlalini görür; K3 bunlar geçince durur.
- K2 ve K2y aynı K1 denemesinden dallanır; tek fark tanıdaki iki alandır. Hangi dalın önce koşulacağı görev ×
  örnekten belirlenimli olarak dengelenir (yarısı önce tam) ve kayda geçer. `mesaj` ve `notlar` iki kipte de
  vardır; bazı mesajlar düzeltmeyi zaten söyler ("'eger' yerine 'eğer' yazılmalı"). Ölçülen şey iki alanın **ek**
  değeridir; rapor ilk denemelerdeki tanıların kaçının `oneri`, kaçının `duzeltmeler` taşıdığını ayrıca verir.
- Onarım istemi bütün geçmişi içerir (görev, her deneme, her sonuç); model bütün dosyaları yeniden yazar,
  yazmadığı dosya önceki haliyle kalır.
- Yanıt biçimi: her dosya ayrı ```entobi bloğunda, ilk satırı `// dosya: <yol>`.

## 5. Modeller ve yalıtım

- **Claude:** `claude -p --safe-mode --tools "" --system-prompt-file … --no-session-persistence`, boş geçici
  klasörde. Araç yok, CLAUDE.md ve hafıza yüklenmez; model yalnız sistem istemini (rehber) ve görev istemini görür.
  Rehber sistem isteminde olduğu için çağrılar arasında önbellekten okunur. Yanıtlayan model kimliği
  (`claude-haiku-5-5` gibi) her turda kaydedilir. Ölçüldü (01.11): Claude Code bağlama yalnız tarih, çalışma klasörü
  yolu ve hesap e-postası ekliyor; CLAUDE.md, hafıza ve araç tanımları yok (bağlamdaki kelimeler soruldu). Çalışma
  klasörünün adı nötrdür (`/tmp/llm-sinav-…/bos`).
- **Codex:** `codex exec --ephemeral --ignore-user-config --ignore-rules -s read-only`, kabuk ve kod kipi kapalı, boş
  klasörde. Kullanıcı ayarı yüklenmez (orada Node REPL gibi MCP sunucuları var); araç kullanan iş `yalitim_ihlali`
  sayılır ve oranlara katılmaz. Codex'in kendi sistem istemi kalır; bizim sistem istemimiz görev isteminin başına
  eklenir (komut satırının sınırı; iki model ailesinde istem rolü bu yüzden aynı değildir).
- **Yerel model (ollama):** destekli; bu makinede ekran kartı sürücüsü çalışmadığı için sunucuda koşulmalı.
- Örnekleme: komut satırları sıcaklık ve tohum ayarı vermiyor; görev başına 3 örnek (eşit bütçe karşılaştırması
  için bir modelde 5), K0 için 1. Efor `medium`.
- **Sınanan programlar kutuda çalışır** (`bwrap`): ağ yok, ev klasörü ve depo görünmez, sistem klasörleri salt
  okunur, yalnız geçici proje klasörü yazılabilir ve ev klasörü odur; 10 sn zaman, işlemci süresi, 4 GiB bellek ve
  64 MiB dosya sınırı; çıktı akarken okunur, 1 MiB'ı aşan program hemen durdurulur (`cikti_asimi`). Kutu her koşunun
  başında sınanır (ev klasörü görünmüyor mu, ağ kapalı mı); kurulamazsa koşu başlamaz.

## 6. Kayıt ve ölçütler

`<cikti>/kayitlar.jsonl`: iş (aile × görev × örnek) başına bir satır; her turda istem türü, modelin ham yanıtı,
ayıklanan dosyalar, tanılar (JSON), vaka sonuçları (çıktı, çıkış kodu, süre), sözleşme ihlalleri, jeton ve süre.
Ayrıca **deney özeti** (model, efor, tur sınırları, rehber, veriyi üreten düzenek kodu, derleyici ikilisi, yalıtım),
görev özeti, commit ve kirli dosyalar. Kör incelemesi kayıtlı olmayan görevle koşu başlamaz. Yarıda kalan koşu aynı komutla sürer; yalnız aynı deney ve görev özetindeki işler
"yapılmış" sayılır. Derleyici, rehber ya da sınav dosyalarında commit edilmemiş değişiklik varken koşucu çalışmaz
(`--kirli-izin` yalnız deneme için).

`rapor.py` — **birincil birim görevdir**: bir görevin örnekleri önce kendi içinde ortalanır, aralıklar görevleri
yeniden örnekleyen önyüklemeyle (%95, sabit tohum) hesaplanır.
- aşama başına doğru program oranı;
- eşit çağrı bütçesi: c çağrıda bağımsız yeniden örnekleme (pass@c) ↔ onarım rejimi (keşif amaçlı; jeton bütçesi
  eşit değildir, onarım istemleri uzundur);
- ilk gözlenen başarısızlık aşaması (derleme / çalışma anı durması / sözleşme / sessiz yanlış) ve vaka düzeyi
  dağılım; Python karşılaştırması yalnız iki dilde de koşulan görev × örnek kesitinde ("ekolojik" koşul: dil,
  standart kütüphane ve modelin dile aşinalığı birlikte ölçülür);
- K2 ↔ K2y: görev düzeyinde eşleştirilmiş fark (derlendi, doğru program, derlenene kadar tur), önyükleme aralığı,
  görev düzeyinde işaret çevirme testi ve sıra etkisi denetimi (önce tam / önce yalın koşulan bölümler ayrı);
- farklı deney özetli kayıtlar ayrı bölümlerde raporlanır, birlikte hesaplanmaz;
- tanı kodu sıklığı ve **takılma** (aynı kod aynı dalda art arda iki turda); modelin denediği ama olmayan adlar
  (`'dizi<tam>' tipinin 'push' yöntemi yok`); modül/S-1 tanıları ve A008; kategori ve görev tabloları; çağrı ve jeton.

## 7. Karar kuralları (sonuçlardan önce yazıldı)

Genel: hükümler bu görev evreni ve bu modeller içindir. Küçük farklar karar dayanağı yapılmaz.

1. **`oneri`/`duzeltmeler` (birincil uç nokta):** "derlendi" oranında tam − yalın farkı, görev düzeyinde.
   Asgari pratik etki **+5 yüzde puan**. Aralığın alt ucu 0'ın üstünde ve nokta kestirimi ≥ +5 ise her tanıya
   makine düzeltmesi eklemek (K10) önceliklenir. Aralığın üst ucu +5'in altındaysa "pratik etki yok" denir. Aralık
   0'ı içerip üst ucu +5'i aşıyorsa karar verilmez, bölüm sayısı artırılır. Doğru program ve tur farkı ikincildir,
   yalnız yönü destekler ya da sorgular. Etki çıkarsa sonraki koşuda alanlar ayrı ayrı (mesaj / +öneri / +düzeltme /
   ikisi) ve düz metin sunumuyla sınanır.
2. **Rehber:** iki ya da daha çok görevde denenen olmayan bir ad ya da kör incelemede rehberde bulunamayan bilgi
   rehbere ya da tanı önerisine girer (hangisi olduğu K9 bütçesine göre).
3. **K10 iş listesi:** en az iki yörüngede takılınan her tanı kodu; mesajı, önerisi ya da makine düzeltmesi
   iyileştirilir. Bir modelin K3'te bile çözemediği her görev tek tek incelenir: rehber mi, tanı mı, dil mi, görev mi.
4. **S-1:** (a) A008 (modül adını gölgeleyen yerel ad) en az iki modelde takılma olarak görülürse gölgeleme yasağı
   yeniden tartışılır; (b) başka modülün durum adının nitelikli yazımı (`json.Değer.Sayı`, A001/A007) K3 sonunda bile
   kalıyorsa seçmeli içe alma ya da `.Durum` yazımı için öneri yazılır; (c) ikisi de yoksa S-1 "ölçüldü, gevşetme
   gerekmedi" diye kapanır (gevşetmek sonradan kırmaz).
5. **Öneri 002 §9:** orta düzey bir model (Sonnet) modül kategorisinde K3'te görevlerin en az %80'ini çözer; her
   çözülemeyen modül görevi tasarım sorunu olarak incelenir.
6. **Python karşılaştırması:** ortak kesitte Entobi K1'in sessiz yanlış payı Python P1'inkinden yüksekse K2/K5/K6
   iddiası o görevlerde tek tek sorgulanır.

## 8. Komutlar

```sh
python3 sinav/dogrula.py [desen]                    # görevleri denetle (--uret: beklenenleri cozum.py'den üret)
cargo test --test sinav                             # Entobi başvuruları beklenen çıktıyı veriyor mu
python3 sinav/kosucu.py --model cozum --cikti /tmp/oz --kirli-izin   # düzeneğin kendi sınaması: her aşama %100
python3 sinav/kosucu.py --model claude:sonnet --cikti sinav/sonuclar/<tarih>-sonnet [--gorev 'modul_*'] [--aile K]
python3 sinav/rapor.py sinav/sonuclar/<tarih>-sonnet [--yaz rapor.md]
```
`--rehber` sistem istemindeki rehberi değiştirir ve deney özetine girer (`rehber_yolu`, `rehber_sha`). Değer anlamı
22.12.2026'dan beri varsayılandır; D3'ün `--deger` bayrağı ve rehber çeşidi (`sinav/deney/rehber_deger.py`) c4afd66'dadır. K3
geri bildirimi derlenen programın uyarılarını da gösterir (13.12'den beri; program çalışınca kullanıcı da görür).
Modeller: `claude:haiku|sonnet|opus|fable`, `codex:<model>`, `agy:<model>` (Antigravity, Google hesabıyla Gemini;
`agy models`), `ollama:<model>`; sahte modeller `cozum` (başvuru çözümünü verir) ve `bozuk` (ilk denemede bozar, sonra
düzeltir). `agy` başsız kipte de kabuk ve dosya araçlarını izinsiz çalıştırır (12.12 denendi); bu yüzden kendisi de
bwrap kutusunda koşar (yalnız boş klasör, `~/.gemini`, `~/.config/antigravity` ve ağ), araç kullanan tur yalıtım
ihlali sayılır. **Şimdilik koşulamıyor (12.12):** giriş bilgisi masaüstünde de sunucuda da sistem anahtarlığında (D-Bus
oturum veri yolu); kutuya veri yolu verilmez (`systemd-run --user` ile kutudan çıkılır). Ayrıca kutuda DNS için
`/run/systemd/resolve` bağlanmalı. Çözüm adayı: agy'yi yalnız sınav için açılan ayrı bir kullanıcıyla koşmak.

## 9. Geçerlilik sınırları

- Görevleri ve kör incelemeyi Claude ajanları yazdı; Claude modelleri lehine yanlılık olabilir. Codex koşusu bunu
  kısmen dengeler; insan yazımı görevlerle karşılaştırma ileride.
- Görev metinleri Türkçe; Türkçe anlama gücü de ölçülür. Python koşulu aynı metni okuduğu için fark dile düşer,
  ama Python'da modelin aşinalığı ve standart kütüphane de farkın içindedir.
- Sıcaklık ve tohum denetlenemiyor; model takma adları zamanla değişebilir (yanıtlayan kimlik kaydedilir).
- K2/K2y'de dal başına tek onarım örneği var; dal içi örnekleme gürültüsü görev düzeyinde ortalamayla azalır, yok olmaz.
- K3, derleme onarımı ile örnek vaka geri bildiriminin bileşik etkisidir; örnek vaka geri bildiriminin tek başına
  etkisi ölçülmüyor (K2y → K3y kolu yok).
- Geri bildirim yalnız JSON biçiminde; insan için yazılan metin biçiminin etkisi ölçülmedi. K2y yalnız iki alanı
  siler; mesajın kendi kalitesi ayrı bir koşul ister (yalnız kod + konum).
- Sözdizimi kısıtlı üretim (CangjieBench'teki dördüncü rejim) yok: yazılı EBNF ve modelin çözümleme arayüzü gerekir.
- Koşu etkisi: aynı model ve ayarla iki koşu görev düzeyinde ayrışabiliyor (Haiku 5.5, öneri 005 D3: yedi görevde
  bir koşu 10/35, aynı ayarla tekrarı 32/35). Görevleri yeniden örnekleyen aralık tek koşunun içindedir, bu oynamayı
  kapsamaz. İki koşul arasındaki K1 farkı tek koşuyla karara bağlanmaz: en az bir tekrar koşulur.

## 10. Sonuçlar

### Görev kümesi (01.11.2026)

72 görev: temel 8, metin 8, koleksiyon 8, yok 5, tipler 8, genel 4, hata 8, modul 10, standart 7, is 6. 61 program,
11 kütüphane görevi; 57'si Python'la da koşulur. 492 vaka (74 görünür, 418 gizli). Zorluk: 1 → 11, 2 → 32, 3 → 29.
59 görev en az bir Python alışkanlığı tuzağı, 19 görev S-1 ölçümü taşır; 7 kütüphane görevinde olumsuz derleme
denetimi var.

**Ek (13.12.2026, öneri 005 D3):** dört takma ad görevi (`is_07`, `tipler_09`, `koleksiyon_09`, `tipler_10`; 25 vaka,
hepsi program ve Python'la da koşulur). Python alışkanlığının değer anlamında yanlışa döndüğü kalıpları sınar:
kaptan alıp değiştirmek (U014), öğe döndüren fonksiyonun sonucunu değiştirmek, döngü değişkenine yazmak (T101),
aynı değeri iki yere koyup birinden büyütmek (`tipler_10`: tanısız sessiz yanlış). `koleksiyon_09` ters yönlüdür:
olağan kipte `.kopya()` ister, değer kipinde kendiliğinden doğrudur. Kör inceleme Sonnet ile; bir belirsizlik
giderildi. 01.11 koşularıyla karşılaştırmada bu dört görev ayrı tutulur.

**Değer kipi koşuları (12–13.12.2026, öneri 005 D3):** sonuç ve yorum öneri 005 §6 D3'te. Kısaca: değer
anlamından gelen sessiz yanlış iki modelde de 0; değer anlamı tanısı ilk denemede Sonnet'te 0, Haiku'da 2 (ikisi
onarıldı). Bir görev kusuru (`modul_01` sürücüsü değer kipinde çözülemezdi) koşudan sonra düzeltildi; Haiku'nun ilk
koşudaki K1 düşüşü ayırma deneyinde kipten ya da rehberden değil koşudan çıktı (§9 koşu etkisi).

**Başvuru çözümlerinin göçü (22.12.2026):** değer anlamı varsayılan olunca 19 görevin Entobi çözümü (`cozum/`) güncellendi;
görev metni, vakalar, sürücüler ve Python başvurusu değişmedi. Kör inceleme bunlara dayandığı için yenilenmedi; `bilgi.json`
`cozum_gocu` alanı değişikliği ve inceleme anındaki özeti saklar.

Yazım ve inceleme: 9 yazar ajanı, 9 kör inceleme ajanı (iş akışı, 01.11; 70 görev) ve sonradan eklenen 2 görev için
ayrı bir inceleme ajanı. Kör incelemede 72 görevin hepsinde bağımsız Python çözümü beklenenle uyuştu; bağımsız Entobi
çözümü 67 görevde ilk, 5 görevde ikinci denemede görünür vakayı geçti ve bütün vakalarda doğru çıktı verdi (inceleyen
depoya erişebilen güçlü bir ajandı; bu bir sınav sonucu değil, görevlerin rehberle çözülebildiğinin kanıtıdır).
İnceleme 44 görevde değişiklik yaptı: belirsiz cümlenin kesinleştirilmesi, makul yanlış çözümü yakalamayan vakaya
yenisinin eklenmesi, iki başvuru çözümündeki hatanın düzeltilmesi. Dört görevde rehberde yazmayan bir bilgi gerekti
(`rehber_disi`): `sırala(f)` karşılaştırıcısının anlamı, `Tarih.günFarkı` yönü, `tamDeğeri()`nin kesirli sayıda `yok`
dönmesi, metin karşılaştırmasının büyük harf kuralı. Yazım sırasında bulunan derleyici, tanı ve rehber sorunları:
`belgeler/arastirma/llm-sinavi-gorev-bulgulari.md`.

### Model koşuları (01.11.2026)

Dört koşu. Ayrıntı, kök nedenler ve önerilen işler `belgeler/arastirma/llm-sinavi-sonuclari-2026-11-01.md` içinde.
Ham kayıt ve rapor `sinav/sonuclar/2026-11-01-*/` altında (`kayitlar.jsonl.gz`, `rapor.md`). Deney: Entobi 0.2.0
(`346abbc4f2a6`), rehber `7b76bf5071e9`, efor `medium`, tur sınırı derleme 4 / sınama 3. Geçersiz iş yok.

Oranlar önce görev başına ortalanır, sonra görevler üzerinden ortalanır. Entobi aşamaları (K) 72 görev, Python
aşamaları (P) 57 görev üzerindendir.

| Aşama | Haiku 5.5 (k=5) | Sonnet 5.5 (k=3) | Codex `gpt-5.6-sol` (yarım: 268/459 iş) | Haiku 4.5 (k=3) |
|---|---|---|---|---|
| K0 rehbersiz | %0 | %0 | %0 | koşulmadı |
| K1 rehberli ilk deneme | %59 | %91 | %70 | %22 |
| K2 + derleyici | %93 | %99 | %99 | %59 |
| K2y + derleyici, öneri/düzeltme yok | %94 | %99 | %99 | %59 |
| K3 K2 + örnek vaka | %96 | %99 | %99 | %63 |
| P1 Python ilk deneme | %98 | %99 | %98 | %70 |
| P3 Python + geri bildirim | %99 | %100 | %98 | %73 |

Kararlar (§7):

1. **Öneri ve düzeltme alanları.** Haiku 5.5, Sonnet ve Codex'te "derlendi" farkı +0,0, yani "pratik etki yok".
   - Ölçüt tavanda: K1'i derlenmeyen bölümlerin hepsi iki dalda da derlendi.
   - Makine düzeltmesi dört koşuda 3.270 hata tanısının yalnız 21'inde vardı, bu yüzden düzeltmenin değeri ölçülemedi.
   - Haiku 4.5'te fark +0,5 (−3,9 … +5,2): karar verilmez.
   - Sonraki koşudan önce birincil ölçüt yeniden yazılmalı.
2. **Rehber.** Rehbere ve tanı önerilerine girecekler:
   - `true`/`false`;
   - `tam` üzerinde `.tam()`;
   - `kullan` edilmeden yazılan `zaman`/`json`;
   - kör incelemenin dört bilgisi.
3. **K10 listesi.** Sırasıyla:
   - C7 (T002, ardılı T056);
   - alan yolu ve atamayla daraltma (T031, T057, T002);
   - `dene … yakala` (T082, T083);
   - S010 alt türleri;
   - ardıl tanıların bastırılması;
   - S020;
   - S001;
   - T067 (`tam` üzerinde `.tam()`) ve T041 (kalıba uymayan kolda geçerli durum adları önerilsin).
4. **S-1: açık kaldı** (28.12.2026'da öneri 046 ile kapandı: tip belliyken yalın yazım).
   - (a) A008 hiç görülmedi.
   - (b) kural metnine göre tetiklendi: Haiku 4.5 modul_07 #2 K3'ü 3 A007 ile bitirdi. Bu yüzden seçmeli içe alma
     ya da `.Durum` yazımı için yazılı öneri gerekiyor.
   - Tek vaka tur sınırından doğdu: tanı son turda ilk kez çıktı. Model A007'yi gördüğü her seferinde bir sonraki
     turda düzeltti. Öneri bu ayrımı tartışmalı.
   - Sonraki koşudan önce (b) "tanıyı en az bir kez görmüş yörüngede" diye yeniden yazılabilir.
5. **Öneri 002 §9.** Sonnet modül görevlerinde K3 30/30; ölçüt tuttu.
6. **Python karşılaştırması.** Entobi'nin sessiz yanlış payı yalnız Haiku 5.5'te Python'dan yüksek (6 ↔ 2 / 171).
   - Altısının hiçbiri gözcü değerden, örtük sayı dönüşümünden ya da sessiz taşmadan gelmiyor.
   - Biri dil kaynaklı: Hata değeri metne örtük çevriliyor.
   - Haiku 4.5'te tersi: Entobi 7, Python 34; kural tetiklenmedi.

Öbür bulgular:
- En pahalı tek sorun C7: beklenen tip `T?` iken `yakala _ => yok` reddediliyor. Önerilen dil kararı: kol beklenen
  `T?`'ye genişlesin.
- Güçlü modellerin K3'te bile kaybettiği yörüngelerin hepsi gizli vakada; yarısına yakını 64 bit sınırından.
- Önerilen işlerin sırası `belgeler/ACIK_ISLER.md`'de ("LLM sınavından çıkan işler").

### Kısa rehber (25.12.2026)

Soru: yapay zekâya bütün rehber (60 bin harf) yerine tek sayfalık `YAPAY_ZEKA_REHBERI.md` (13 bin harf) verilse ne kaybedilir? 76 görev, görev başına bir örnek.

| Model | Rehber | Giriş jetonu (ort.) | K1 ilk deneme | K2 derleyici yardımıyla | K3 + örnek vaka |
|---|---|---|---|---|---|
| Haiku 5.5 | tam | 37.133 | 67 | 73 | 73 |
| Haiku 5.5 | kısa, ilk sürüm | ≈10.200 | 54 | 75 | 76 |
| Haiku 5.5 | kısa, düzeltilmiş | 10.629 | 60 | 72 | 76 |
| Sonnet 5.6 | kısa, düzeltilmiş | 10.607 | 75 | 76 | 76 |

- Orta boy modelde kısa rehber yetiyor. Küçük modelde ilk deneme düşüyor, derleyicinin iletileriyle fark kapanıyor.
- İlk sürümün 22 başarısızlığının 14'ü `döngü … iken`deki `iken`in unutulmasıydı; vurgulanınca 4'e indi. Eklenen öbür yerler: `açık` yöntem, `olarak`, `"\{"`.
- Sınır: her koşu bir örneklidir; K1'de ±10 yüzde puanlık oynama beklenir (raporların %95 aralıkları). 54 → 60 farkı tek başına kanıt sayılmaz, `iken` sayısındaki düşüş nedeni gösterir.
- Düzeltme sınavda takılınan yerlere bakılarak yapıldı; genel kural yazıldı, görev çözümü yazılmadı. Yine de ikinci koşu bağımsız bir sınama değildir.
- Kayıtlar: `sinav/sonuclar/2026-12-25-{haiku-tam,haiku-kisa,haiku-kisa2,sonnet-kisa2}`.

### `standart/desen` görevleri (25.12.2026)

Beş yeni görev (standart_08–12), kısa rehberle, görev başına üç örnek. Öneri 011'in 6. ölçütü: orta boy modelde K1 en az %80.

| Model | K1 | K2 | K3 |
|---|---|---|---|
| Sonnet 5.6 | 15/15 | 15 | 15 |
| Haiku 5.5 | 10/15 | 12 | 15 |

- Ölçüt tuttu. Bütün programlar `standart/desen` kullandı; görev metni kalıpla aramayı istiyordu.
- Haiku'nun beş başarısızlığı: iki kez `kullan` satırı unutuldu, iki kez `değil boşluk` yazıldı (o sırada köşeli ayraç isteniyordu), bir kez düz metin tırnaksız yazıldı.
- Karar: `değil` tek harflik her parçayla yazılabilir (`değil boşluk`, `değil 'a'`). Bu koşular değişiklikten öncedir, yeniden koşulmadı.
- Sınır: rehbere Türkçe büyük/küçük harf ve sözcük sınırı açıklaması bu görevlerin kör incelemesinden sonra eklendi; sonuç bir miktar iyimser olabilir.

## 11. Eleştiri turları

**1. tur** (Codex, `belgeler/arastirma/tartisma-2026-11-01/codex_llm_sinavi.md`; soru `llm_sinavi_soru.md`). İddialar
kodda ve kaynakta doğrulandı.

| # | Eleştiri | Doğrulama | Karar |
|---|---|---|---|
| 1 | Codex yalıtımı zayıf: `-s read-only` okumayı engellemez, kullanıcı ayarı yükleniyor | Doğru: ayarda Node REPL ve belge MCP sunucuları var | Kabul: `--ignore-user-config --ignore-rules`, kod kipi kapalı, araç kullanan iş geçersiz |
| 2 | Üretilen programlar yalıtılmıyor (ağ, ev klasörü, işlemci) | Doğru | Kabul: `bwrap` kutusu, işlemci süresi sınırı (§5) |
| 3 | Eşit bütçeli yeniden örnekleme karşılaştırması yok (Olausson 2024) | Doğru | Kabul: raporda eşit çağrı bütçesi tablosu; bir modelde 5 örnek. Jeton eşitliği sağlanmıyor, yazılı |
| 4 | Dal sırası sabit (önce K2y), örnekleme gürültüsü | Doğru | Kısmen: sıra görev × örnekten dengeli ve kayıtlı; dal başına çoklu örnek maliyet nedeniyle yok (§9) |
| 5 | K3 bileşik etki, bağımsız koşul değil | Doğru | Kabul: "sıralı rejim" adlandırması, sınır olarak yazıldı; K3y sonraki koşuya |
| 6 | Görev içi örnekler bağımsız sayılıyor (McNemar, Wilson) | Doğru | Kabul: birincil birim görev; kümeli önyükleme ve görev düzeyinde işaret çevirme testi |
| 7 | Python karşılaştırmasının görev evreni ve istem rolü farklı | Doğru | Kabul: yalnız ortak kesit; "ekolojik koşul" adı; istem rolü farkı §5'te |
| 8 | Vakalar tek etikete indiriliyor | Doğru | Kabul: "ilk gözlenen başarısızlık aşaması" + vaka düzeyi dağılım |
| 9 | İki alan birlikte siliniyor, tek sunum biçimi | Doğru | Kısmen: iki kollu tasarım korunur (önceki karar), alan sayıları ayrı raporlanır; etki çıkarsa dört kol (§7.1) |
| 10 | pass@k varsayımları sağlanmıyor | Doğru | Kabul: keşif amaçlı işaretli; birincil ölçüt görev ortalaması; model kimliği kaydı |
| 11 | Devam etme farklı deneyleri karıştırabilir | Doğru | Kabul: deney ve görev özeti; rapor farklı özetleri uyarır |
| 12 | Kirlilik denetimi sınav dosyalarını kapsamıyor | Doğru | Kabul: `sinav/` ve `tests/sinav.rs` de denetlenir; kirli ağaçta koşu reddedilir |
| 13 | Sözleşme ve süre şartı sınanmıyor | Doğru | Kabul: olumsuz derleme denetimi (`sozlesme`); sınanmayan şart metne yazılmaz, süre şartı 10 sn sınırına bağlandı |
| 14 | Rust testinde zaman sınırı yok; kör inceleme kayıtsız | Doğru | Kabul: 60 sn sınır; inceleme sonucu `bilgi.json` `inceleme` alanında |
| 15 | Karar kuralları p-değeri ve keyfi eşiklere dayanıyor | Doğru | Kabul: birincil uç nokta, asgari pratik etki +5 yüzde puan, aralıkla karar; hüküm görev evreniyle sınırlı (Joel ve ark.); CangjieBench rejimleri §2 |

**2. tur** (kontrol, `codex_llm_sinavi_tur2.md`; soru `llm_sinavi_tur2_soru.md`). Codex: "şart maddeleri giderilmeden
koşuya başlanmamalı".

| # | Eleştiri | Doğrulama | Karar |
|---|---|---|---|
| 1 | Kutu başarısızlığa kapalı değil: bwrap yoksa sessizce kutusuz çalışıyor (şart) | Doğru | Kabul: koşu başında işlevsel deneme; kutu kurulamazsa koşu başlamaz, kapatmak yalnız `ENTOBI_SINAV_YALITIM=yok` ile |
| 2 | Çıktı sınırı gerçekte uygulanmıyor, bütün çıktı belleğe alınıyor (şart) | Doğru | Kabul: çıktı akarken okunur, 1 MiB'ta program durdurulur (`cikti_asimi`) |
| 3 | Kör inceleme kaydı zorunlu değil; bilgi.json'u olmayan klasör atlanıyor (şart) | Doğru | Kabul: koşucu ve `dogrula.py --incelenmis` `inceleme` kaydını ister; yarım klasör hatadır |
| 4 | Yalıtım ihlali yeniden koşulmuyor | Doğru, bilerek | Red: yeniden koşmak aracı kullanmayan örnekleri seçerdi (yanlılık); iş geçersiz sayılır ve raporda sayısı gösterilir. Araçlar kapalı olduğu için beklenen sayı 0 |
| 5 | Dal sırası dengeli değil (SHA paritesi; 94/119) | Doğru | Kabul: görev içinde örnekler sırayla değişir; rapor sıra etkisini ayrıca verir |
| 6 | Deney özeti rapor, doğrulayıcı ve testi kapsamıyor | Doğru, bilerek | Red: özet veriyi üreten kodu kapsar (koşucu + ortak); rapor ve doğrulayıcı veriyi değiştirmez, görev içeriği görev özetindedir |
| 7 | Farklı deneyler uyarıya rağmen birlikte hesaplanıyor | Doğru | Kabul: rapor deney özetine göre ayrı bölümler verir |
