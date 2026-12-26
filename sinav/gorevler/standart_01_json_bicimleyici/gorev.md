# JSON biçimleyici

Standart girdinin tamamı tek bir JSON belgesidir; belge birden çok satıra yayılmış olabilir (satır sonları JSON'da
boşluk sayılır). Belgeyi çözümleyip sırayla şunları yazın:

1. Kök değerin türünü anlatan bir satır:
   - nesne: `nesne, N alan` (N: alan sayısı)
   - dizi: `dizi, N öğe`
   - metin: `metin, N harf` (N: harf sayısı, bayt değil)
   - sayı: `sayı`
   - `true` ya da `false`: `mantık`
   - `null`: `boş`
2. Belgenin **sıkışık** yazımı: tek satır, hiç boşluk yok (`,` ve `:` yanında da).
3. Belgenin **girintili** yazımı: dizinin her öğesi ve nesnenin her alanı ayrı satırda, her iç düzey iki boşluk daha
   girintili; alan adından sonra `: ` gelir, son öğe dışındaki her öğe ve alan `,` ile biter. Boş dizi `[]`, boş
   nesne `{}` olarak tek parça yazılır. Kök sayı, metin, mantık ya da `null` ise bu bölüm tek satırdır.

Yazım kuralları (iki yazımda da aynı):

- Nesne alanları girdideki sırayla yazılır. Aynı alan adı birden çok kez geçerse son değeri geçerlidir, alan ilk
  geçtiği yerde kalır.
- Sayılar 64 bit kayan noktalı sayı olarak okunur. Değeri tam ve mutlak değeri 10¹⁶'dan küçük olan sayı noktasız
  yazılır (`12.0` → `12`, `1e2` → `100`, `-0` → `0`). Diğerleri sayıya geri dönen en kısa ondalık gösterimle yazılır
  (`12.50` → `12.5`). Mutlak değeri 0.0001'den küçük (sıfır değil) ya da 10¹⁶ veya daha büyük olan sayılar bilimsel
  gösterimle yazılır; üs işaretli ve en az iki basamaklıdır (`1E-5` → `1e-05`, `1e20` → `1e+20`,
  `2.5e-3` → `0.0025`).
- Metinler çift tırnak içinde yazılır. Girdideki kaçışlar çözülür (`\u00e7` → `ç`, `\/` → `/`). Yazarken yalnız
  şunlar kaçışlanır: `"` → `\"`, `\` → `\\`, satır sonu → `\n`, satır başı → `\r`, sekme → `\t`, kodu 32'den küçük
  diğer denetim karakterleri → `\u00XX` (küçük harfli onaltılık, örneğin `\u0007`). Türkçe harfler ve diğer bütün
  harfler olduğu gibi yazılır.

Girdi geçerli bir JSON belgesi değilse yalnız `geçersiz JSON` yazın. Standart JSON (RFC 8259) dışı yazımlar
geçersizdir; örneğin `NaN` ya da öğeler arasında eksik virgül.

Örnek girdi 1:
```
{"ürün": "Defter", "fiyat": 12.50,
 "stok": 1e2, "etiketler": ["kırtasiye", "okul"],
 "ölçü": {}}
```

Örnek çıktı 1:
```
nesne, 5 alan
{"ürün":"Defter","fiyat":12.5,"stok":100,"etiketler":["kırtasiye","okul"],"ölçü":{}}
{
  "ürün": "Defter",
  "fiyat": 12.5,
  "stok": 100,
  "etiketler": [
    "kırtasiye",
    "okul"
  ],
  "ölçü": {}
}
```

Örnek girdi 2:
```
null
```

Örnek çıktı 2:
```
boş
null
null
```
