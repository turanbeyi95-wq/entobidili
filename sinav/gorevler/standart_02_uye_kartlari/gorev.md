# Üye kartları

Standart girdinin tamamı tek bir JSON belgesidir; birden çok satıra yayılmış olabilir. Belgenin kökü, kulüp
üyelerini anlatan bir dizi olmalıdır. Dizinin her öğesi için sırayla bir satır, en sonda üç özet satırı yazın.

Öğenin dizideki sırası `i` olsun (1'den başlar):

- Öğe bir nesne değilse: `#i nesne değil`
- Nesneyse: `#i <ad> | yaş: <yaş> | diller: <diller> | <durum>`
  - `<ad>`: nesnenin `"ad"` alanı bir metinse o metin; alan yoksa ya da metin değilse `?`.
  - `<yaş>`: `"yaş"` alanı değeri tam olan bir sayıysa (`30` ile `30.0` aynıdır) noktasız tam sayı olarak; değilse
    `?`. `true`/`false` ve tırnaklı `"30"` sayı değildir. Girdideki sayıların mutlak değeri 10¹⁵'ten küçüktür.
  - `<diller>`: `"diller"` alanı bir diziyse içindeki metin öğeleri sırayla `, ` ile birleştirilir; metin olmayan
    öğeler (sayı, `null`, iç dizi...) atlanır. Alan dizi değilse ya da dizide hiç metin yoksa `-`.
  - `<durum>`: `"aktif"` alanı `true` ise `aktif`, `false` ise `pasif`, başka her durumda (alan yok, `null`, metin...)
    `bilinmiyor`.
  - Nesnenin diğer alanları yok sayılır. Aynı alan adı birden çok kez geçerse son değeri geçerlidir.

Özet satırları:
```
üye: <nesne olan öğe sayısı>
aktif: <a>, pasif: <p>, bilinmiyor: <b>
ortalama yaş: <ortalama>
```
Ortalama, yaşı sayı olarak bilinen (yukarıda `?` yazılmayan) üyelerin yaşlarının ortalamasıdır; virgülden sonra tam
bir basamakla, nokta ayracıyla yazılır (`30.0`, `13.7`). Tam yarım değerler sıfırdan uzağa yuvarlanır: `30.25` →
`30.3`. Yaşı bilinen üye yoksa `ortalama yaş: -` yazılır.

Girdi geçerli bir JSON belgesi değilse (standart JSON, RFC 8259; örneğin tek tırnaklı metin geçersizdir) yalnız
`geçersiz JSON` yazın. Geçerli ama kökü dizi değilse yalnız `dizi bekleniyordu` yazın.

Örnek girdi:
```
[
  {"ad": "Ayşe Yılmaz", "yaş": 30, "diller": ["Türkçe", "İngilizce"], "aktif": true},
  {"ad": "Can", "yaş": 31.0, "diller": "Go", "aktif": false},
  42,
  {"yaş": "29", "diller": ["Rust", null, 7, "C"]}
]
```

Örnek çıktı:
```
#1 Ayşe Yılmaz | yaş: 30 | diller: Türkçe, İngilizce | aktif
#2 Can | yaş: 31 | diller: - | pasif
#3 nesne değil
#4 ? | yaş: ? | diller: Rust, C | bilinmiyor
üye: 3
aktif: 1, pasif: 1, bilinmiyor: 1
ortalama yaş: 30.5
```
