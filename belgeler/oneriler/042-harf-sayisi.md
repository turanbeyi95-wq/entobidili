# Öneri 042 — harfin sayısı: `'a'`

Durum: **kabul** (27.12.2026) · Dayanak: gerçek bir program yazılırken takılınan yer; depoda harf kodu elle yazılmış 197 satır

**Sorun.** Bayt ya da harf kodu okuyan kod sayıyla karşılaştırır: `c >= 48 ve c <= 57`. Okuyan `48`in `0` olduğunu bilmek zorunda;
yazan `58` yazarsa hiçbir araç fark etmez. `"0".harfKodu()` uzundur, `bayt` ile karışmaz ve her seferinde hesaplanır.

## Kural

`'a'` bir **sayıdır**: harfin Unicode kodu, 97. Yazılı sayı gibi konduğu yerin tipini alır (`bayt`, `tam`, `doğal32`…).

```entobi
döndür c >= '0' ve c <= '9'          // c: bayt
sayı = sayı * 10 + (c - '0')
eşle c
    'a'..='z' => …
    '\n', '\t' => …
```

- Tırnakların arasında tek harf ya da tek kaçış durur: `'\n' '\t' '\r' '\0' '\\' '\'' '"' '\u{1F600}'`.
- **Sayı beklenmeyen yerde hatadır (T137).** `değişken ad = 'A'`, `yaz('A')`, `m == 'a'` (m metin) derlenmez; öneri `"A"`dır. Python ve
  JavaScript'ten gelen `'A'`yı metin sanır: C'deki gibi sessizce 65 yazdırmak en sinsi yanlış olurdu. Sayı isteyen tipini yazar: `değişken k: tam = 'A'`.
- İki yanı da harf olan işlem (`'z' - 'a'`) ancak sayı beklenen yerde geçerlidir.
- **`bayt` ile yalnız ASCII.** `b == 'ç'` hatadır: `ç` UTF-8'de iki bayttır (`0xc3 0xa7`), kodu 231'e eşit bayt onun parçası bile değildir.
- Birden çok harf (`'merhaba'`) hatadır; `entobi düzelt` çift tırnağa çevirir.

## Öteki diller

| Dil | `'a'` | Ders |
|---|---|---|
| C | `int`; `'ab'` de geçerli, değeri derleyiciye bağlı | tek harf dışında hepsi hata |
| Rust | `char`, bayt için ayrı `b'a'` | iki yazım, `as u8` ile sessiz kırpma; bizde yer belirler |
| Go | yazılı sayı gibi uyar (rune) | aynı yol; ama `fmt.Println('a')` 97 yazar |
| Python, JS | metin | sayı beklenmeyen yerde hata ve öneri |

Ayrı bir `harf` tipi eklenmedi: metnin öğesi zaten metindir (`harfler()`), kod isteyen sayı ister.
