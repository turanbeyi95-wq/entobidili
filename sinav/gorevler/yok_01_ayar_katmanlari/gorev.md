# Katmanlı ayarlar

Bir uygulamanın ayarları üç katmanda tutulur: `oturum`, `kullanıcı` ve `varsayılan`. Bir ayar sorulduğunda, o
ayarı içeren en yüksek öncelikli katmanın değeri geçerlidir. Öncelik sırası: `oturum` (en yüksek), `kullanıcı`,
`varsayılan` (en düşük). Başlangıçta üç katman da boştur.

**Girdi:** Standart girdinin her satırı bir komuttur; girdi dosya sonunda biter (boş girdi olabilir). Komut adı ile
geri kalanı arasında tek boşluk vardır. Bütün satırlar geçerlidir; boş satır yoktur.

- `KATMAN anahtar=değer`: KATMAN `oturum`, `kullanıcı` ya da `varsayılan` olur. Ayarı o katmana yazar; anahtar o
  katmanda zaten varsa değeri değişir. Anahtar, ilk `=` işaretine kadar olan kısımdır (boşluk ve `=` içermez).
  Değer, ilk `=` işaretinden sonraki her şeydir; boşluk ve `=` içerebilir.
- `KATMAN anahtar=`: değer boşsa anahtar yalnız o katmandan silinir (o katmanda yoksa bir şey olmaz). Böylece
  alttaki katmanlardaki değer yeniden geçerli olur.
- `sor anahtar`: ayarın geçerli değerini yazar.

Anahtarlarda büyük/küçük harf ayrımı vardır (`Dil` ile `dil` farklı anahtarlardır).

**Çıktı:** Yalnız `sor` komutları çıktı verir, her biri bir satır. Ayar bir katmanda bulunursa
`anahtar = değer (katman)` yazılır; katman, değerin alındığı katmanın adıdır. Ayar hiçbir katmanda yoksa
`anahtar tanımsız` yazılır.

Örnek girdi:
```
varsayılan tema=açık
varsayılan dil=tr
kullanıcı tema=koyu
sor tema
oturum tema=yüksek karşıtlık
sor tema
oturum tema=
sor tema
sor dil
sor yazıtipi
kullanıcı tema=
sor tema
```

Örnek çıktı:
```
tema = koyu (kullanıcı)
tema = yüksek karşıtlık (oturum)
tema = koyu (kullanıcı)
dil = tr (varsayılan)
yazıtipi tanımsız
tema = açık (varsayılan)
```
