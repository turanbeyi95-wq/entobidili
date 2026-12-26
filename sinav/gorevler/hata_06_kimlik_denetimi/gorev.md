# T.C. kimlik numarası denetimi

T.C. kimlik numaralarını denetleyen kütüphaneyi `moduller/kimlik.ent` dosyasına yazın. Ana program (`ana.ent`)
aşağıdadır; onu siz yazmayacaksınız. Yalnız `moduller/kimlik.ent` dosyasını yazın.

**Kurallar.** Bir numara, aşağıdakilerden tutmayan ilk kuralın numarasıyla reddedilir:

1. Tam 11 harf (karakter) uzunluğunda olmalı.
2. Yalnız `0`–`9` rakamlarından oluşmalı.
3. İlk hane 0 olamaz.
4. Haneler soldan h1 … h11 olsun. `7 × (h1 + h3 + h5 + h7 + h9) − (h2 + h4 + h6 + h8)` sayısının 10'a bölümünden
   kalan h10 olmalı. Kalan her zaman 0–9 arasıdır (−29 için 1).
5. `h1 + h2 + … + h10` toplamının 10'a bölümünden kalan h11 olmalı.

**Dışa açılacaklar:**

- `KimlikHatası` yapısı (`HataTürü` uygular), açık alanlar `no: metin` (denetlenen metin) ve `kural: tam` (1–5).
  Mesajı `'NO': AÇIKLAMA` biçimindedir; açıklamalar kural sırasıyla `11 hane olmalı`, `yalnız rakam içermeli`,
  `ilk hane 0 olamaz`, `10. hane tutmuyor`, `11. hane tutmuyor`.
- `denetle(no: metin) -> metin fırlatır KimlikHatası`: numara geçerliyse kendisini döndürür.
- `listeDenetle(liste: metin) -> dizi<metin> fırlatır Hata`: virgülle ayrılmış numaraları denetler; hepsi geçerliyse
  sırasıyla döndürür. Liste metni (baş ve sondaki boşluklar atılınca) boşsa hata mesajı `liste boş` olur. Değilse
  metin virgüllere bölünür, her öğenin baş ve sonundaki boşluklar atılır ve öğeler sırayla denetlenir:
  - boş öğede hata mesajı `boş öğe: N. sıra` (N, öğenin 1'den başlayan sırası);
  - geçersiz numarada `denetle`nin verdiği KimlikHatası tipini kaybetmeden iletilir: çağıran onu KimlikHatası
    olarak ayırt edebilmeli;
  - daha önce geçen numarada hata mesajı `tekrarlanan numara: NO`.
- `ayıkla(liste: metin) -> dizi<metin>`: aynı bölmeyle, geçerli numaraları sırasıyla döndürür; boş ve geçersiz
  öğeleri atlar, tekrarları korur.

Ana program:

```entobi
kullan "moduller/kimlik"

fonksiyon açıkla(h: Hata) -> metin
    eşle h
        kimlik.KimlikHatası(k) => döndür "kural {k.kural} ihlali: {k.no}"
        yoksa => döndür "genel hata: " + h.mesaj()
    son
son

döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    değişken p = satır.kırp()
    değişken komut = p
    değişken veri = ""
    değişken i = p.bul(" ")
    eğer i != yok ise
        komut = p.parça(0, i)
        veri = p.parça(i + 1, p.uzunluk())
    son
    eşle komut
        "tek" =>
            eşle kimlik.denetle(veri)
                Tamam(no) => yaz("geçerli: {no}")
                Hatalı(h) => yaz("geçersiz (kural {h.kural}): {h.mesaj()}")
            son
        "liste" =>
            eşle kimlik.listeDenetle(veri)
                Tamam(d) => yaz("liste geçerli: " + d.birleştir(" "))
                Hatalı(h) => yaz("liste reddedildi: " + açıkla(h))
            son
        "ayıkla" => yaz("ayıklandı: [" + kimlik.ayıkla(veri).birleştir(" ") + "]")
        yoksa => yaz("bilinmeyen komut: {komut}")
    son
son
```

Örnek girdi:
```
tek 10000000146
tek 10000000147
tek 1234
liste 10000000146, 19090909018
liste 10000000146,,19090909018
liste 10000000146,10000000156
ayıkla 1, 10000000146 ,x,19090909018
```

Örnek çıktı:
```
geçerli: 10000000146
geçersiz (kural 5): '10000000147': 11. hane tutmuyor
geçersiz (kural 1): '1234': 11 hane olmalı
liste geçerli: 10000000146 19090909018
liste reddedildi: genel hata: boş öğe: 2. sıra
liste reddedildi: kural 4 ihlali: 10000000156
ayıklandı: [10000000146 19090909018]
```
