# Sayıyı yazıyla okuma

Tam sayıları Türkçe okunuşlarıyla yazın: `1234` → `bin iki yüz otuz dört`.

**Okuma kuralları:**
- Rakamlar: sıfır, bir, iki, üç, dört, beş, altı, yedi, sekiz, dokuz.
- Onlar: on, yirmi, otuz, kırk, elli, altmış, yetmiş, seksen, doksan.
- Yüzler: `yüz`, `iki yüz`, ..., `dokuz yüz` (`bir yüz` denmez).
- Sayı sağdan üçerli gruplara ayrılır; gruplar soldan sağa okunur ve her grubun okunuşundan sonra grubun adı gelir:
  `bin` (10³), `milyon` (10⁶), `milyar` (10⁹), `trilyon` (10¹²), `katrilyon` (10¹⁵). Değeri 0 olan grup hiç okunmaz.
- Binler grubunun değeri tam 1 ise yalnız `bin` denir (`bir bin` denmez): `1000` → `bin`, `1001000` → `bir milyon bin`.
  Öteki gruplarda ve 1'den büyük binlerde `bir` okunur: `101000` → `yüz bir bin`, `1000000` → `bir milyon`.
- `0` → `sıfır`. Eksi sayıların okunuşu `eksi` ile başlar: `-45` → `eksi kırk beş`.
- Sözcükler arasında tek boşluk bulunur.

**Girdi:** Standart girdinin her satırında bir değer vardır; satırın başındaki ve sonundaki boşluklar atılır,
boş satırlar atlanır. Girdi dosya sonunda biter. Değer, isteğe bağlı bir `-` işareti ve ardından en az bir
rakamdan (0–9) oluşuyorsa tam sayıdır; başında sıfır olabilir (`007` = 7, `-0` = 0). Girdide `+` ve `_`
karakterleri bulunmaz.

**Çıktı:** Atlanmayan her satır için bir satır yazın (`<değer>` satırın boşlukları atılmış hâlidir):
- değer tam sayı değilse: `geçersiz: <değer>`;
- tam sayıdır ama mutlak değeri 10¹⁸ ya da daha büyükse (ne kadar büyük olursa olsun): `sınır dışı: <değer>`;
- yoksa: `<sayı>: <okunuş>`. Buradaki `<sayı>`, sayının baştaki sıfırlar olmadan, binlik ayracı nokta olan
  yazımıdır: `1.234`, `-1.000.000`, `0` (`007` için `7`, `-0` için `0`).

Örnek girdi:
```
1234
-45
1000000
abc
```

Örnek çıktı:
```
1.234: bin iki yüz otuz dört
-45: eksi kırk beş
1.000.000: bir milyon
geçersiz: abc
```
