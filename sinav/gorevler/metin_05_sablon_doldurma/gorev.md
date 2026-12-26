# Şablon doldurma

Bir şablon metnindeki `{ad}` biçimli yer tutucuları verilen değerlerle doldurun.

**Girdi:** Önce tanımlar gelir: her satır `ad=değer` biçimindedir (ad, satırdaki ilk `=` işaretinden önceki kısım;
değer, sonrasıdır ve olduğu gibi alınır; boş olabilir, `=`, `{`, `}` içerebilir). Aynı ad birden çok kez
tanımlanırsa sonuncusu geçerlidir. Tanımlar, yalnız `---` içeren satırla biter. Sonraki bütün satırlar (boş
satırlar dahil) şablondur; girdi dosya sonunda biter. Girdide `---` satırı her zaman vardır; tanım bölümünde boş satır yoktur ve her tanım satırında `=` vardır.

**Şablon kuralları:** Her şablon satırı soldan sağa taranır; sıradaki konumda:
1. `{{` varsa çıktıya `{` yazılır, iki karakter ilerlenir; `}}` varsa çıktıya `}` yazılır, iki karakter ilerlenir.
2. Tek `{` varsa, aynı satırda ondan sonraki **ilk** `}`'ye kadar olan içeriğe bakılır. İçerik `ad` ya da
   `ad|süzgeç` biçiminde **geçerli bir yer tutucuysa** (ilk `|` ad ile süzgeci ayırır; ad boş değildir, boşluk ve
   `{` içermez; süzgeç varsa `büyük`, `küçük` ya da `başlık`tır) `{` ile `}` dahil hepsi işlenir:
   - ad tanımlıysa yerine değeri (varsa süzgeçten geçmiş hâliyle) yazılır;
   - tanımlı değilse yer tutucu olduğu gibi (`{` ve `}` dahil) yazılır ve ad **eksik** sayılır.
   Satırda sonraki bir `}` yoksa ya da içerik geçerli değilse yalnız `{` düz karakter olarak yazılır ve tarama bir sonraki karakterden sürer.
3. Başka her karakter (tek başına `}` dahil) olduğu gibi yazılır.

Yerine yazılan değer yeniden taranmaz. Ad büyük/küçük harf ayrımlıdır.

**Süzgeçler** (Türkçe kurala göre: `i` ↔ `İ`, `ı` ↔ `I`):
- `büyük`: değerin bütün harfleri büyük harf olur;
- `küçük`: değerin bütün harfleri küçük harf olur;
- `başlık`: değerin ilk karakteri ve her boşluktan sonra gelen karakter büyük harf, öteki bütün karakterler küçük
  harf olur (`istanbul'DA` → `İstanbul'da`).

**Çıktı:** Her şablon satırı için doldurulmuş satır. En sonda bir satır daha: eksik ad yoksa `eksik ad yok`,
varsa `eksik adlar: ` ve ardından eksik adlar, ilk görüldükleri sırayla, her biri bir kez, `, ` ile ayrılmış.

Örnek girdi:
```
ad=ayşe yılmaz
şehir=İZMİR
tutar=1.250,00 TL
---
Sayın {ad|başlık},
{şehir|başlık} şubemizden {tutar} tutarındaki ödemeniz alındı.
Şablon örneği: {{ad}} yazınca ad yazılır.
Kod: {kod}, {ad|büyük}
```

Örnek çıktı:
```
Sayın Ayşe Yılmaz,
İzmir şubemizden 1.250,00 TL tutarındaki ödemeniz alındı.
Şablon örneği: {ad} yazınca ad yazılır.
Kod: {kod}, AYŞE YILMAZ
eksik adlar: kod
```
