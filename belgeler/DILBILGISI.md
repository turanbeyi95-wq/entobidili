# Entobi dilbilgisi

Bir metnin söz dizimi bakımından Entobi programı olup olmadığını bu belge söyler. Derleyicinin çözümleyicisi ile bu belge
çelişirse biri yanlıştır; ikisini `sinav/deney/dilbilgisi.py` karşılaştırır: kurallar bu dosyadan okunur, depodaki bütün
programlar, kurallardan rastgele üretilen programlar ve bozulmuş programlar iki tarafta da denenir.

Tiplerin tutup tutmadığı, adların tanımlı olup olmadığı burada yazmaz; onlar için: `DIL_REHBERI.md`.

## Gösterim

| yazım | anlamı |
|---|---|
| `"eğer"` | ayrılmış sözcük ya da işaret |
| `'açık'` | bağlama duyarlı sözcük: yalnız yazıldığı yerde özeldir, başka yerde sıradan addır |
| `AD`, `SATIR` | aşağıdaki simge türlerinden biri |
| `a b` | önce `a`, ardından `b` |
| `a \| b` | önce `a` denenir, tutmazsa `b`; tutan ilk seçenek alınır |
| `[ a ]` | `a` ya da hiçbir şey |
| `{ a }` | sıfır ya da daha çok `a`; alınabildiği kadar alınır |
| `&a` | burada `a` gelmeli, ama okunmuş sayılmaz |
| `!a` | burada `a` gelmemeli |

Seçenekler sırayla denendiği için her metnin tek bir okunuşu vardır; belirsizlik olmaz.

## Simgeler

Kaynak UTF-8'dir; başında BOM olabilir. Boşluk, sekme ve yorum (`// …` satır sonuna dek; `/* … */`, iç içe olabilir) simge değildir, simgeleri ayırır.
Her zaman en uzun simge okunur (`<<=` tek simgedir). Ayrıcası: `>>` ve `>>=` simge değildir, bitişik yazılmış `>` işaretleridir
(`dizi<dizi<tam>>`).

- `AD`: harf ya da `_` ile başlar; harf, rakam ve `_` ile sürer; ayrılmış sözcük değildir.
- `TAM`: `42`, `1_000`, `0xff`, `0b101`. `BÜYÜKTAM`: `tam` tipine sığmayıp `doğal64` tipine sığan sayı.
- `HARF`: `'a'`: tek tırnak arasında, satır sonu ve `'` dışında tek harf ya da tek kaçış (metindekiler ve `\'`). Değeri harfin kodudur (sayı).
- `ONDALIK`: `3.14`, `1e-9`. Noktanın iki yanında da rakam olur. Sayının hemen ardından harf gelemez.
- `METİN`: `"…"`; satır sonu içerebilir. Kaçışlar: `\n \t \r \0 \\ \" \{ \}` ve `\u{1F600}`.
- `METİNBAŞI`, `METİNORTASI`, `METİNSONU`: içinde ifade olan metnin parçaları: `"a = {a}, b = {b}."` → `"a = {`, `}, b = {`, `}."`.
  İfade `{`, `}` ya da `\` ile başlayamaz. Metinle başlıyorsa o metin aynı satırda bir işleçle, `.` ya da `[` ile sürer (`"{"a" + b}"`): `"{" + x + "}"` yazan
  düz ayraç istemiştir, `\{` yazar.
- `SATIR`: satır sonu; dosyanın sonunda da bir tane var sayılır. Şu durumlarda simge değildir: dosyanın başında, başka bir `SATIR` ya da `;` simgesinin ardında, metin içi ifadede; satır `>` ve `?` dışında
  bir işleçle (`ve`, `veya`, `değil` ile `..` da öyledir), atamayla, `,` `.` `->` `(` ya da `[` ile bitiyorsa; sonraki dolu satır `.` ile başlıyorsa (`..` değil).
- `SÖZCÜK`: herhangi bir ayrılmış sözcük. `DOSYASONU`: dosyanın sonu. `HERHANGİ`: bunun dışındaki herhangi bir simge.
- `TİPADI`: yerleşik tip adı ya da büyük harfle başlayan ad.
- Boy tutmayan işaretler: `BİTİŞİK`: önceki simgeyle sonraki arasında hiçbir şey yok. `ARALIK`: arada boşluk var. `ÇOKSATIR`: içinde bulunulan kural
  başladığından beri en az bir `SATIR` geçti.

Ayrılmış sözcükler:

```sözcükler
değişken sabit eğer ise yoksa son döngü iken her içinde dur devam fonksiyon döndür yapı çeşit arayüz uygula eşle
dene yakala fırlat fırlatır sarar doğru yanlış yok ve veya değil kullan öz
```

## Program ve deyimler

```dilbilgisi
program      = { boş } [ dilSürümü ] { boş } { deyim { boş } } DOSYASONU
dilSürümü    = 'entobi' TAM &( boş | DOSYASONU )
boş          = SATIR | ";"
S            = { SATIR }
blok         = { boş } { deyim { boş } }
deyimSonu    = boş | &"son" | &"yoksa" | &"yakala"

deyim        = ( tanım | bağlama | ödünç | koşul | döngü | gezinme | "dur" | "devam" | dönüş | sözleşme | içeAlma
               | eşleme | eskiDene | "fırlat" ifade | işlem ) deyimSonu

tanım        = [ 'açık' ] ( işlev | yapı | bitler | çeşit | arayüz ) | 'açık' &"sabit" bağlama
bağlama      = ( "değişken" | "sabit" ) AD [ ":" tip ] "=" [ 'başlat' &AD ] ifade
ödünç        = 'değiştir' AD "=" ifade
koşul        = "eğer" ifade "ise" blok { "yoksa" "eğer" ifade "ise" blok } [ "yoksa" blok ] "son"
döngü        = "döngü" ( &boş blok | ifade "iken" blok ) "son"
gezinme      = "her" ( AD "," [ 'değiştir' &AD ] AD | [ 'değiştir' &AD ] AD ) ifade "içinde" blok "son"
dönüş        = "döndür" ( &( boş | "son" | "yoksa" ) | ifade )
sözleşme     = ( 'ister' | 'sağlar' ) &sözBaşı ifade
sözBaşı      = AD | TAM | HARF | ONDALIK | METİN | "değil" | "doğru" | "yanlış" | "öz" | "eğer" | ARALIK "("
içeAlma      = "kullan" ( METİN | AD { "/" AD } ) [ 'olarak' AD ]
eskiDene     = "dene" &SATIR blok "yakala" [ AD ] blok "son"
işlem        = !( "eğer" | "eşle" ) ( hedef atama ifade | ifade )
hedef        = değerBaşı { sonek &sonek } ( "[" S ifade S "]" | "." ( AD | SÖZCÜK ) ) | AD
atama        = "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">" BİTİŞİK ">="
```

`ister (x) > 0` sözleşmedir, `ister(x)` çağrıdır: ayıran, aradaki boşluktur. `eskiDene` yeni kodda kullanılmaz. Atamanın solunda ad, alan (`a.b`) ya da sıra (`a[i]`) vardır.

## Tanımlar

```dilbilgisi
işlev        = [ 'güvensiz' ] "fonksiyon" AD [ tipParametreleri ] parametreler imza blok "son"
yöntem       = [ 'güvensiz' ] "fonksiyon" AD [ tipParametreleri ] yöntemParametreleri imza blok "son"
imza         = [ "->" tip ] [ "fırlatır" tip ]
tipParametreleri = "<" tipParametresi { "," tipParametresi } ">"
tipParametresi   = AD [ ":" tamAd { "ve" tamAd } ]
tamAd        = AD [ "." AD ]

parametreler = "(" S [ parametre { S "," S parametre } [ S "," ] ] S ")"
parametre    = [ ( 'değiştir' | 'taşı' ) &AD ] AD ":" tip [ "=" ifade ]
yöntemParametreleri = "(" S [ 'değiştir' | 'taşı' ] "öz" S ( "," S [ parametre { S "," S parametre } [ S "," ] ] S ")" | ")" )
               | parametreler

yapı         = [ 'kopyasız' ] "yapı" AD [ tipParametreleri ] [ 'yerleşim' TAM ] [ uygulama ] { boş } { yapıÜyesi deyimSonu { boş } } "son"
yapıÜyesi    = [ 'açık' ] yöntem | [ 'açık' &AD ] AD ":" tip [ veriAdı ] [ "=" ifade ]
uygulama     = "uygula" tamAd { "," tamAd }
veriAdı      = 'olarak' METİN

bitler       = 'bitler' AD ":" AD { boş } { bitlerÜyesi deyimSonu { boş } } "son"
bitlerÜyesi  = [ 'açık' ] yöntem | [ 'açık' &AD ] AD ":" ( TAM 'bit' | 'mantık' ) [ "=" ifade ]

çeşit        = "çeşit" AD [ tipParametreleri ] [ 'genişler' ] [ uygulama !'genişler' ] { boş } { çeşitÜyesi deyimSonu { boş } } "son"
çeşitÜyesi   = [ 'açık' ] yöntem | [ "sarar" ] AD [ durumAlanları ] [ veriAdı ]
durumAlanları = "(" S [ durumAlanı { S "," S durumAlanı } [ S "," ] ] S ")"
durumAlanı   = [ ( 'değiştir' | 'taşı' ) &AD ] AD ":" tip [ veriAdı ] [ "=" ifade ]

arayüz       = "arayüz" AD { boş } { arayüzÜyesi deyimSonu { boş } } "son"
arayüzÜyesi  = [ 'açık' ] "fonksiyon" AD arayüzParametreleri [ "->" tip ]
arayüzParametreleri = !( "(" S 'taşı' "öz" ) yöntemParametreleri
```

## Tipler

```dilbilgisi
tip          = 'büyükUçlu' &AD tip | tipKökü { "?" }
tipKökü      = "fonksiyon" "(" [ tip { "," tip } [ "," ] ] ")" imza
             | "yok"
             | 'ondalık' birim
             | AD [ "." AD ] [ "<" tipDeğeri { "," tipDeğeri } ">" ]
tipDeğeri    = TAM | tip
birim        = "<" [ '1' "/" ] AD { ( "*" | "/" ) AD } ">"
```

## Eşleme ve kalıplar

```dilbilgisi
eşleme       = "eşle" ifade { boş } { kol } "son"
kol          = kolBaşı "=>" { boş } { !( "yoksa" "=>" | okluSatır ) deyim { boş } }
kolBaşı      = "yoksa" | kalıp { "," kalıp }
kalıp        = &AD AD { "." AD } [ "(" [ AD { "," AD } [ "," ] ] ")" ]
             | !AD tekli [ ( ".." | "..=" ) tekli ]
okluSatır    = { dengeli } "=>"
dengeli      = ( "(" | "[" ) { dengeli | "=>" | "yakala" } ( ")" | "]" )
             | !( "(" | "[" | ")" | "]" | "=>" | "yakala" | SATIR ) HERHANGİ
```

Kolun gövdesi, `=>` taşıyan ilk satıra dek sürer; `yakala` sözcüğünden sonraki `=>` sayılmaz.

## İfadeler

Bağlama gücü yukarıdan aşağıya artar.

```dilbilgisi
ifade        = ( 'güvensiz' metin ifade | veya ) ( yakalama | !"yakala" )
yakalama     = "yakala" [ AD ] ( "=>" sadeKolDeğeri | &SATIR { boş } { yakalamaKolu &( SATIR | "son" ) { boş } } "son" )
yakalamaKolu = "yoksa" "=>" sadeKolDeğeri | &okluSatır kalıp { "," kalıp } "=>" sadeKolDeğeri
çıkış        = "döndür" ( &( boş | ")" | "son" | "yoksa" ) | ifade ) | "fırlat" ifade | "dur" | "devam"
sadeKolDeğeri = çıkış | veya
kolDeğeri    = çıkış | ifade

veya         = ve { "veya" ve }
ve           = değilli { "ve" değilli }
değilli      = { "değil" } karşılaştırma
karşılaştırma = varsayılan [ karşı varsayılan !karşı ]
karşı        = "==" | "!=" | "<=" | ">=" | "<" | !( ">" BİTİŞİK ">=" ) ">"
varsayılan   = aralık [ "??" ( çıkış | varsayılan ) ]
aralık       = bit [ ( ".." | "..=" ) bit ]
bit          = tekli ( "&" tekli { "&" tekli } | "|" tekli { "|" tekli } | "^" tekli { "^" tekli }
                     | "<<" tekli { "<<" tekli } | sağa tekli { sağa tekli } )
             | toplama
sağa         = ">" BİTİŞİK ">"
toplama      = çarpma { ( "+" | "-" ) çarpma }
çarpma       = tekli { ( "*" | "/" | "%" ) tekli }
tekli        = "dene" tekli | 'taşı' &( AD | "öz" ) sonekli | { "-" | "~" } sonekli

sonekli      = değerBaşı { sonek }
değerBaşı    = ( TAM | ONDALIK ) BİTİŞİK birim | birincil
sonek        = "(" değerler
             | "." 'çevir' ( birim | "<" '1' ">" )
             | "[" S ifade S "]"
             | "?" "." ( AD | SÖZCÜK ) [ "(" değerler ]
             | "." ( AD | SÖZCÜK ) [ tipDeğerleri ]
değerler     = S [ değer { S "," S değer } [ S "," ] ] S ")"
değer        = [ AD ":" ] [ 'değiştir' &( AD | "öz" ) ] ( kısaFonksiyon | ifade )
kısaFonksiyon = "(" [ AD { "," AD } [ "," ] ] ")" "=>" S !"döndür" ifade
tipDeğerleri = "<" tip ">" &"(" | &( tipGibi "(" ) "<" tip { "," tip } ">"
tipGibi      = "<" { tipGibi | 'ondalık' birim | AD &"." | TİPADI | TAM | "." | "?" | "->" | "," | "(" | ")" | "fonksiyon" | "yok" | "fırlatır" } ">"

birincil     = ( 'bellek' | 'aygıt' ) "<" tip ">" "(" değerler
             | TAM | BÜYÜKTAM | HARF | ONDALIK | metin | "doğru" | "yanlış" | "yok" | "öz"
             | !( 'başlat' AD ) AD [ tipDeğerleri ]
             | "(" S ifade S ")"
             | "[" S ( ":" S "]" | "]" | harita | doldurma | dizi )
             | "fonksiyon" parametreler imza blok "son"
             | değerKoşulu
             | değerEşlemesi
metin        = METİN | METİNBAŞI ifade { METİNORTASI ifade } METİNSONU
harita       = ifade S ":" S ifade { S "," S ifade S ":" S ifade } [ S "," ] S "]"
doldurma     = ifade S ";" S ifade S "]"
dizi         = ifade { S "," S ifade } [ S "," ] S "]"
değerKoşulu  = "eğer" ifade "ise" { boş } kolDeğeri { boş }
               { "yoksa" "eğer" ifade "ise" { boş } kolDeğeri { boş } }
               "yoksa" { boş } kolDeğeri ( "son" | ÇOKSATIR S "son" )
değerEşlemesi = "eşle" ifade { boş } { kolBaşı "=>" kolDeğeri &( SATIR | "son" ) { boş } } "son"
```

Bit işleçleri birbiriyle ve aritmetikle ayraçsız karışmaz: `a & b << 2` ve `a + b & c` yazılamaz. `-2 ..= 2` gibi aralıkta sınırlar bit ifadesidir.

## Dilbilgisinin dışında kalanlar

Bunlar da derlenmez, ama kuralı söz diziminden okunmaz:

| kod | kural |
|---|---|
| S006 | tam sayı 64 bite sığar; `9223372036854775808` yalnız `-` işaretinin ardında `tam` sayıdır |
| S023 | bir `eşle` içinde en çok bir `yoksa` kolu olur |
| S024 | ayrılmış sözcüğün büyük harfle ya da Türkçe harfsiz yazılmışı (`Son`, `eger`) onun yerine geçebilecek yerde ad sayılmaz |
| S025, S026 | iç içelik 1000 düzeyi, bir işleç zinciri 10 000 işleci aşmaz |
| S030 | `güvensiz` gerekçesi boş değildir |
| S033 | `olarak` yalnız `Kaydedilebilir` tipte yazılır, adlar yinelenmez |
| S036, S037 | kaynakta görünmez yön karakteri, adda Latin harfine benzeyen Kiril ya da Yunan harfi yoktur |
| S038 | `ister` ve `sağlar` fonksiyonun ilk satırlarındadır |
| S041 | varsayılan parametre değerinde, `ister` ve `sağlar`da `döndür` ve `fırlat` yoktur |
| S039 | dil sürümü derleyicinin bildiği bir sayıdır; bugün yalnız `1` |
