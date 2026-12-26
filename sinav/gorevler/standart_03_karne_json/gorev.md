# Not çizelgesinden JSON karne

Standart girdide bir sınıfın not çizelgesi vardır (düz metin, JSON değil). Her satır bir öğrencidir:

```
<ad>: <not> <not> ...
```

- `<ad>`, satırdaki **ilk** `:` işaretinden önceki metindir; baştaki ve sondaki boşluklar atılır.
- Notlar `:` işaretinden sonra gelir ve bir ya da daha çok boşlukla ayrılır (satır başında ve sonunda da boşluk
  olabilir). Hiç not olmayabilir (`Deniz:`). Her not 0 ile 100 arasında (ikisi dahil) bir tam sayı olmalıdır.
- Yalnız boşluktan oluşan ya da boş satırlar atlanır. Girdide sekme karakteri yoktur.
- Satırda `:` yoksa, ad boşsa ya da notlardan biri geçerli değilse (`9a`, `85.5`, `101`, `-5`) satır **hatalıdır**:
  karneye girmez, yalnız sayılır.

Çizelgeden bir JSON karne üretip girintili yazın. Karne bir nesnedir, alanları bu sırayla:

- `"öğrenciler"`: geçerli satırların girdideki sırayla dizisi; her öğe şu alanları bu sırayla taşıyan bir nesne:
  - `"ad"`: metin;
  - `"notlar"`: notların girdideki sırayla sayı dizisi;
  - `"ortalama"`: notların ortalaması, ondalık noktadan sonra **iki basamağa** yuvarlanmış sayı; tam yarım sıfırdan
    uzağa yuvarlanır (`87.625` → `87.63`). Not yoksa `null`;
  - `"durum"`: not yoksa `"notsuz"`; ortalama 50 ya da daha büyükse `"geçti"`, değilse `"kaldı"`.
- `"sınıfOrtalaması"`: bütün geçerli öğrencilerin bütün notları birlikte alınarak hesaplanan ortalama (aynı yuvarlama);
  hiç not yoksa `null`.
- `"hatalıSatır"`: hatalı satır sayısı.

JSON yazım kuralları:

- Girintili yazım: dizinin her öğesi ve nesnenin her alanı ayrı satırda, her iç düzey iki boşluk daha girintili; alan
  adından sonra `: `, son öğe dışındaki her öğe ve alan `,` ile biter. Boş dizi `[]` olarak yazılır.
- Sayılar: değeri tam olan sayı ondalık noktası olmadan yazılır (`84`, `50`); diğerleri gereken en az basamakla
  (`47.5`, `87.63`).
- Metinler çift tırnak içinde yazılır; metindeki `"` işaretinin ve `\` işaretinin önüne `\` konur (`"Ali \"Deli\""`).
  Türkçe harfler olduğu gibi yazılır.

Örnek girdi:
```
Ayşe Yılmaz: 90 85 77
Can: 40 55
Deniz:
Ece 70 80
```

Örnek çıktı:
```
{
  "öğrenciler": [
    {
      "ad": "Ayşe Yılmaz",
      "notlar": [
        90,
        85,
        77
      ],
      "ortalama": 84,
      "durum": "geçti"
    },
    {
      "ad": "Can",
      "notlar": [
        40,
        55
      ],
      "ortalama": 47.5,
      "durum": "kaldı"
    },
    {
      "ad": "Deniz",
      "notlar": [],
      "ortalama": null,
      "durum": "notsuz"
    }
  ],
  "sınıfOrtalaması": 69.4,
  "hatalıSatır": 1
}
```
