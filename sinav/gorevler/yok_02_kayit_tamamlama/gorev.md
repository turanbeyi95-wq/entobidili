# Eksik müşteri kayıtlarını tamamlama

Bir mağazanın müşteri kayıtları farklı kaynaklardan parça parça gelmiştir: aynı müşteri birden çok satırda,
her satırda bazı alanları eksik olarak bulunabilir. Kayıtları birleştirin, eksik şehirleri telefonun alan
kodundan tamamlayın ve sonucu yazın.

**Girdi:** Standart girdinin her satırı iki türden biridir; girdi dosya sonunda biter (boş girdi olabilir).

- `alan KOD ŞEHİR`: telefon alan kodu tablosuna bir kayıt ekler (örnek: `alan 0232 İzmir`). Parçalar tek
  boşlukla ayrılır, şehir adı boşluk içermez. Aynı kod yeniden tanımlanırsa son tanım geçerlidir.
- Diğer bütün satırlar müşteri kaydıdır: `kod;ad;şehir;telefon` (her zaman tam dört alan, `;` ile ayrılmış).
  Her alanın başındaki ve sonundaki boşluklar atılır. Atıldıktan sonra boş kalan alan **eksiktir**. Müşteri
  kodu hiçbir zaman eksik değildir.

**Birleştirme:** Aynı kodlu satırlar tek müşteriyi anlatır. Satırlar sırayla işlenir: bir satırdaki eksik
olmayan alan, o müşterinin o alandaki önceki değerinin yerine geçer; eksik alan önceki değeri değiştirmez.

**Tamamlama:** Bütün girdi okunduktan sonra (tablo da tamamlanmış olarak) her müşteriye bakılır: şehri eksik
ve telefonu varsa, telefonun ilk dört harfi alan kodudur; bu kod tabloda varsa şehir, tablodaki şehrin sonuna
`*` eklenerek doldurulur (`İzmir*`). Telefon dört harften kısaysa alan kodu yoktur. Şehri girdide verilmiş
müşterinin şehri hiçbir zaman değiştirilmez.

**Çıktı:** Müşteriler, kodlarının girdide ilk göründüğü sırayla, her biri bir satırda
`kod: ad | şehir | telefon` biçiminde yazılır; eksik alanın yerine `?` yazılır. En son satıra
`eksik kayıt: n` yazılır; n, tamamlamadan sonra hâlâ en az bir alanı eksik olan müşteri sayısıdır.

Örnek girdi:
```
alan 0232 İzmir
alan 0312 Ankara
K1;Ayşe Yılmaz;;0232 555 11 22
K2;Mehmet Can;Bursa;
K1;;;0232 555 99 00
K3;;;
K2;;;0312 444 00 00
K4;Zeynep Ak;;0216 333 22 11
```

Örnek çıktı:
```
K1: Ayşe Yılmaz | İzmir* | 0232 555 99 00
K2: Mehmet Can | Bursa | 0312 444 00 00
K3: ? | ? | ?
K4: Zeynep Ak | ? | 0216 333 22 11
eksik kayıt: 2
```
