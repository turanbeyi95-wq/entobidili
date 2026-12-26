# Kitap kayıtları

Bir kitabevinin katalog satırlarını kayıtlara çevirip yazdırın; aynı kaydın tekrarını ayıklayın.

**Girdi:** Standart girdinin her satırı bir kitaptır: `ad;yazar;yıl;fiyat;etiketler` — `;` ile ayrılmış tam
beş alan. Her alanın başındaki ve sonundaki boşluklar atılır. Boş satırlar atlanır. Girdi dosya sonunda biter.
- `ad`, `yazar`: boş olmayan metin; boşluk, tırnak (`"`) ve ters bölü (`\`) içerebilir, `;` içermez.
- `yıl`: bir tam sayı (eksi olabilir) ya da boş; boşsa kitabın yılı **yoktur**.
- `fiyat`: noktalı ondalık sayı (`45.5`, `45.50`, `120`).
- `etiketler`: virgülle ayrılmış etiketler; her etiketin başındaki ve sonundaki boşluklar atılır, boş kalan
  parçalar atlanır. Alan boşsa kitabın etiketi yoktur. Etiketlerin sırası önemlidir.

**Kayıt biçimi:**
`Kitap(ad: "Suç ve Ceza", yazar: "Dostoyevski", yıl: 1866, fiyat: 45.5, etiketler: ["roman", "klasik"])`
- metinler çift tırnak içinde yazılır; metnin içindeki `"` işareti `\"`, `\` işareti `\\` olarak yazılır;
- yılı olmayan kitapta `yıl: yok`;
- fiyat ondalık sayının en kısa yazımıyla, tam değerse sonuna `.0` eklenerek yazılır (`45.5`, `120.0`);
- etiketler köşeli parantez içinde, `, ` ile ayrılmış, her biri tırnaklı; etiket yoksa `[]`.

**Tekrar:** İki kayıt, beş bilgisinin hepsi aynıysa aynıdır: metinler harfi harfine, yıl ve fiyat sayı
olarak (`45.50` ile `45.5` aynı fiyattır), etiketler aynı sırayla.

**Çıktı:** Satırlar sırayla işlenir. Kayıt, daha önce kataloğa alınmış bir kayıtla aynıysa `tekrar: ad`
yazılır (ad, baş ve son boşlukları atılmış haliyle, tırnaksız); değilse kayıt kataloğa alınır ve kayıt biçiminde yazılır.
Son satır: `kitap: n, tekrar: t` (kataloğa alınan kayıt ve tekrar sayısı).

Örnek girdi:
```
Suç ve Ceza;Dostoyevski;1866;45.5;roman, klasik
Nutuk;Mustafa Kemal Atatürk;1927;120;tarih
Suç ve Ceza;Dostoyevski;1866;45.50;roman,klasik
Masallar; Anonim ;;30;
Suç ve Ceza;Dostoyevski;1866;45.5;klasik, roman
```

Örnek çıktı:
```
Kitap(ad: "Suç ve Ceza", yazar: "Dostoyevski", yıl: 1866, fiyat: 45.5, etiketler: ["roman", "klasik"])
Kitap(ad: "Nutuk", yazar: "Mustafa Kemal Atatürk", yıl: 1927, fiyat: 120.0, etiketler: ["tarih"])
tekrar: Suç ve Ceza
Kitap(ad: "Masallar", yazar: "Anonim", yıl: yok, fiyat: 30.0, etiketler: [])
Kitap(ad: "Suç ve Ceza", yazar: "Dostoyevski", yıl: 1866, fiyat: 45.5, etiketler: ["klasik", "roman"])
kitap: 4, tekrar: 1
```
