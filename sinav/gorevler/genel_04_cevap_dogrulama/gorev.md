# Genel cevap tipiyle form doğrulama

Form alanlarını doğrulayan bir kütüphaneyi `moduller/form.ent` dosyasına yazın. Ana program (`ana.ent`) hazırdır
ve kütüphaneyi `kullan "moduller/form"` ile alır; onu siz yazmayacaksınız. Yalnız `moduller/form.ent` dosyasını
yazın. Kütüphanenin dışa açması gerekenler:

- `Cevap<T>` çeşidi; durumları `Oldu(değer: T)` ve `Olmadı(neden: metin)`. Yöntemleri:
  - `değerVeya(öz, varsayılan: T) -> T`: `Oldu` ise değer, `Olmadı` ise `varsayılan`.
  - `sorun(öz) -> metin?`: `Olmadı` ise neden, `Oldu` ise `yok`.
- `metinAl(m: metin?) -> Cevap<metin>`: `m` `yok` ise ya da baştaki ve sondaki boşluklar atılınca boş kalıyorsa
  `Olmadı("eksik")`; değilse boşlukları atılmış metinle `Oldu`.
- `tamAl(m: metin?, alt: tam, üst: tam) -> Cevap<tam>`, sırayla: `m` `yok` ise `Olmadı("eksik")`; tam sayı
  olarak okunamıyorsa (baştaki ve sondaki boşluklar yok sayılır) `Olmadı("sayı değil: 'm'")` (m olduğu gibi);
  sayı `alt`..`üst` aralığında (ikisi dahil) değilse `Olmadı("alt ile üst arasında değil: n")`, örneğin
  `18 ile 120 arasında değil: 17`; değilse `Oldu(n)`.
- `seçimAl(m: metin?, seçenekler: dizi<metin>) -> Cevap<metin>`: `m` `yok` ise `Olmadı("eksik")`; seçeneklerden
  biriyle harfi harfine aynı değilse `Olmadı("geçersiz seçim: 'm' (s1, s2, ...)")` (seçenekler verildiği
  sırayla); değilse `Oldu(m)`.
- `hepsi<T>(d: dizi<Cevap<T>>) -> Cevap<dizi<T>>`: hepsi `Oldu` ise değerleri aynı sırayla taşıyan `Oldu`;
  değilse ilk `Olmadı`nın nedeniyle `Olmadı`. Boş dizide `Oldu([])`.

Ana program:

```entobi
kullan "moduller/form"

fonksiyon alanlar(satır: metin) -> harita<metin, metin>
    değişken h: harita<metin, metin> = [:]
    her parça satır.böl(";") içinde
        değişken i = parça.bul("=")
        eğer i != yok ise
            h[parça.parça(0, i)] = parça.parça(i + 1, parça.uzunluk())
        son
    son
    döndür h
son

fonksiyon puanlar(m: metin?) -> form.Cevap<dizi<tam>>
    eğer m == yok ise
        döndür form.Cevap.Oldu([])
    son
    değişken d: dizi<form.Cevap<tam>> = []
    her p m.böl(",") içinde
        d.ekle(form.tamAl(p, 1, 5))
    son
    döndür form.hepsi(d)
son

değişken şehirler = ["Ankara", "İstanbul", "İzmir", "Bursa"]
değişken alanAdları = ["ad", "yaş", "şehir", "üyelik", "puanlar"]
değişken no = 0
değişken geçerli = 0
döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    no += 1
    değişken h = alanlar(satır)
    değişken ad = form.metinAl(h.al("ad"))
    değişken yaş = form.tamAl(h.al("yaş"), 18, 120)
    değişken şehir = form.seçimAl(h.al("şehir"), şehirler)
    değişken üyelik = form.seçimAl(h.al("üyelik") ?? "standart", ["standart", "altın"])
    değişken puan = puanlar(h.al("puanlar"))
    değişken sorunlar: dizi<metin> = []
    her i, neden [ad.sorun(), yaş.sorun(), şehir.sorun(), üyelik.sorun(), puan.sorun()] içinde
        eğer neden != yok ise
            sorunlar.ekle("{alanAdları[i]}: {neden}")
        son
    son
    eğer değil sorunlar.boşMu() ise
        yaz("{no}: hata: {sorunlar.birleştir("; ")}")
        devam
    son
    geçerli += 1
    değişken özet = "{ad.değerVeya("?")}, {yaş.değerVeya(0)} yaş, {şehir.değerVeya("?")}, {üyelik.değerVeya("?")}"
    eşle puan
        form.Cevap.Oldu(p) => yaz("{no}: {özet}, {p.uzunluk()} puan, toplam {p.toplam()}")
        form.Cevap.Olmadı(_) => yaz("{no}: {özet}")
    son
son
yaz("geçerli: {geçerli}/{no}")
```

Örnek girdi:
```
ad=Ayşe Kaya;yaş=34;şehir=İzmir;puanlar=5,4,5
ad=Can;yaş=otuz;şehir=Adana
ad= ;yaş=17;şehir=Bursa;üyelik=gümüş
yaş=40;ad=Ece;şehir=Ankara;üyelik=altın
ad=Mert;yaş=25;şehir=İstanbul;puanlar=3,x,9
```

Örnek çıktı:
```
1: Ayşe Kaya, 34 yaş, İzmir, standart, 3 puan, toplam 14
2: hata: yaş: sayı değil: 'otuz'; şehir: geçersiz seçim: 'Adana' (Ankara, İstanbul, İzmir, Bursa)
3: hata: ad: eksik; yaş: 18 ile 120 arasında değil: 17; üyelik: geçersiz seçim: 'gümüş' (standart, altın)
4: Ece, 40 yaş, Ankara, altın, 0 puan, toplam 0
5: hata: puanlar: sayı değil: 'x'
geçerli: 2/5
```
