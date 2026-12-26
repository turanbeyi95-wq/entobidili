# Unicode kaçış kodları

Metinleri yalnız ASCII karakterlerle yazılabilen bir kaçış biçimine çevirin ve geri çözün.

**Kaçış biçimi:**
- Kodu 32 ile 126 arasında (ikisi dahil) olan karakterler olduğu gibi yazılır; yalnız ters bölü `\` iki ters bölü `\\` olarak yazılır.
- Öteki her karakter Unicode koduyla yazılır: kod en çok FFFF (onaltılık) ise `\u` ve ardından **4**, daha büyükse
  `\U` ve ardından **8** onaltılık basamak; basamaklar küçük harfle (`0-9a-f`), soldan sıfırla tamamlanır.
  Örnek: `ç` (kod E7) → `\u00e7`, `İ` → `\u0130`, sekme karakteri → `\u0009`, `😀` (kod 1F600) → `\U0001f600`.

**Girdi:** Standart girdinin her satırı bir komuttur; boş satırlar atlanır, girdi dosya sonunda biter. Satırın
ilk boşluğa kadarki kısmı komut adıdır; ilk boşluktan sonraki her şey (başka boşluklar dahil) komutun metnidir.
Satırda boşluk yoksa metin boştur.
- `kodla <metin>`: metni kaçış biçimine çevirir.
- `çöz <metin>`: kaçış biçimindeki metni çözer. `\\` → `\`; `\u` ve tam 4 onaltılık basamak ya da `\U` ve tam
  8 onaltılık basamak → o kodlu karakter (basamaklar büyük ya da küçük harf olabilir). Ters bölü olmayan karakterler
  olduğu gibi kalır. Kod geçerli bir Unicode karakteri değilse (D800 ile DFFF arası ya da 10FFFF'ten büyük) ya da ters
  bölüden sonra bu biçimlerden biri gelmiyorsa (başka karakter, eksik basamak, metnin sonu) kaçış geçersizdir.

**Çıktı:** Her komut için bir satır:
- `kodla`: kaçış biçimindeki metin;
- `çöz`: çözülmüş metin; metinde geçersiz bir kaçış varsa yalnız `hata: <k>. karakterde geçersiz kaçış`
  (k: ilk geçersiz kaçışın ters bölüsünün metindeki sırası; metnin ilk karakteri 1. karakterdir);
- başka komut adı için `bilinmeyen komut: <komut adı>` (komut adları büyük/küçük harf ayrımlıdır).

Örnek girdi:
```
kodla Çay 3,50 ₺
çöz \u00c7ay \\ \u0130stanbul
çöz yarım \u00e
```

Örnek çıktı:
```
\u00c7ay 3,50 \u20ba
Çay \ İstanbul
hata: 7. karakterde geçersiz kaçış
```
