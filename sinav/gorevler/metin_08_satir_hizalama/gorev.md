# Satır kaydırma ve hizalama

Bir metni belli genişlikte satırlara bölüp hizalayın ve çerçeve içinde yazın.

**Girdi:** İlk satır `W kip` biçimindedir: `W` satır genişliğidir (10 ≤ W ≤ 80), `kip` `sol`, `sağ`, `orta` ya da
`yasla` sözcüklerinden biridir. Sonraki satırların hepsi metindir; girdi dosya sonunda biter. Metinde sekme yoktur.

**Paragraflar ve sözcükler:** Boş ya da yalnız boşluklardan oluşan satırlar paragrafları ayırır (art arda birden
çok olabilir; metnin başında ve sonunda olabilir). Bir paragrafın satırları birleştirilir. Sözcük, boşluk
içermeyen en uzun karakter dizisidir; noktalama ve tire sözcüğe dahildir (`İstanbul'a`, `e-posta` tek sözcüktür).
Hiçbir sözcük `W`'den uzun değildir. Uzunluk her zaman harf (karakter) sayısıdır: `ğüşıöç` 6 harftir.

**Satırlara bölme:** Her paragraf ayrı bölünür. Sözcükler sırayla, aralarında tek boşlukla satıra eklenir; sıradaki
sözcük eklenince satır `W`'yi aşacaksa yeni satıra geçilir.

**Hizalama:** Her satır tam `W` harfe boşlukla tamamlanır. `d`, `W` ile satırın (tek boşluklu) uzunluğu farkı olsun.
- `sol`: `d` boşluk satırın sağına;
- `sağ`: `d` boşluk soluna;
- `orta`: `d / 2` (aşağı yuvarlanmış) boşluk soluna, kalanı sağına;
- `yasla`: sözcük aralıkları genişletilerek satır tam `W` harf yapılır: aralık sayısı `a`, aralıklardaki toplam boşluk
  `b = d + a` ise her aralığa `b / a` (aşağı yuvarlanmış) boşluk düşer, kalan `b mod a` boşluk soldan başlayarak
  ilk aralıklara birer birer eklenir. Paragrafın son satırı ve tek sözcüklü satırlar yaslanmaz, `sol` gibi yazılır.

**Çıktı:** İlk ve son satır kenardır: `+`, `W` tane `-`, `+`. Arada her metin satırı `|` + hizalanmış satır + `|`
olarak yazılır. İki paragraf arasına bir boş çerçeve satırı (`|`, `W` boşluk, `|`) konur. Hiç paragraf yoksa
yalnız iki kenar satırı yazılır.

Örnek girdi:
```
28 yasla
Entobi tamamen Türkçe, statik tipli bir programlama dilidir.
Hata iletileri de Türkçedir.

Kısa paragraf.
```

Örnek çıktı:
```
+----------------------------+
|Entobi    tamamen    Türkçe,|
|statik tipli bir programlama|
|dilidir.  Hata  iletileri de|
|Türkçedir.                  |
|                            |
|Kısa paragraf.              |
+----------------------------+
```
