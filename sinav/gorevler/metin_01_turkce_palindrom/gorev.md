# Türkçe palindrom

Tersten okunuşu düzden okunuşuyla aynı olan söze palindrom denir: "Ey Edip, Adana'da pide ye!" bir palindromdur.

Her satırdaki sözü şöyle denetleyin:

1. Satırdaki **harfler** dışındaki her şey (boşluk, noktalama, kesme işareti, rakam ...) atılır. Harf, Türk
   alfabesinin 29 harfi ile `q`, `w`, `x`'tir; büyük ya da küçük olabilir. Girdide bunlardan başka harf (é, â gibi) yoktur.
2. Kalan harfler **Türkçe kurala göre** küçük harfe çevrilir: `I` → `ı`, `İ` → `i` (öteki harfler bilinen
   biçimde: `Ç` → `ç`, `Ş` → `ş` ...). `ı` ile `i` ayrı harflerdir.
3. Elde edilen harf dizisine **temiz biçim** denir. Temiz biçim tersten de aynıysa söz palindromdur.

**Girdi:** Standart girdinin her satırı bir sözdür (boş da olabilir). Girdi dosya sonunda biter.

**Çıktı:** Her girdi satırı için bir satır yazın:
- temiz biçim boşsa `harf yok`;
- palindromsa `evet: <temiz biçim>`;
- değilse `hayır: <temiz biçim>`.

Bütün satırlardan sonra son satıra `palindrom sayısı: k` yazın (k: `evet` yazılan satırların sayısı).

Örnek girdi:
```
Ey Edip, Adana'da pide ye!
Kazak
Merhaba dünya
123 + 321
```

Örnek çıktı:
```
evet: eyedipadanadapideye
evet: kazak
hayır: merhabadünya
harf yok
palindrom sayısı: 2
```
