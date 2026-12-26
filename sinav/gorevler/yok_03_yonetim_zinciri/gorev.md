# Şirket rehberi

Bir şirketin bölümlerini ve çalışanlarını tutan, sorulara yanıt veren bir program yazın. Bir çalışanın bölümü
ve yöneticisi olmayabilir; bir bölümün şehri ve müdürü olmayabilir.

**Girdi:** Standart girdinin her satırı bir komuttur; girdi dosya sonunda biter. Parçalar tek boşlukla ayrılır,
adlar boşluk içermez. Bütün satırlar geçerlidir. Komutlar sırayla işlenir: bir komut yalnız o ana kadar
tanımlanmış bölüm ve çalışanları görür; sonradan yapılan bir tanım önceki komutların sonucunu değiştirmez.
Aynı ad iki kez bölüm ya da iki kez çalışan olarak tanımlanmaz.

- `bölüm AD ŞEHİR` ya da `bölüm AD`: bir bölüm tanımlar; şehir verilmezse bölümün şehri yoktur. Yeni bölümün
  müdürü yoktur.
- `çalışan AD BÖLÜM YÖNETİCİ`: bir çalışan tanımlar. BÖLÜM o ana kadar tanımlanmış bir bölümün adı değilse
  (örneğin `-`) çalışanın bölümü yoktur; YÖNETİCİ o ana kadar tanımlanmış bir çalışanın adı değilse çalışanın
  yöneticisi yoktur.
- `ata BÖLÜM AD`: bölümün müdürünü AD adlı çalışan yapar (önceki müdürün yerine). AD tanımlı bir çalışan
  değilse bölümün müdürü kaldırılır. BÖLÜM tanımlı değilse komut hiçbir şey yapmaz.
- `şehir AD`: çalışanın bölümünün şehrini yazar.
- `üst AD`: çalışanın yöneticisinin yöneticisinin adını yazar.
- `müdür AD`: çalışanın bölümünün müdürünün adını yazar.
- `zincir AD`: çalışandan başlayıp her adımda yöneticiye geçerek, yöneticisi olmayan çalışana kadar bütün
  adları yazar.

**Çıktı:** Yalnız son dört komut çıktı verir, her biri bir satır: `KOMUT AD: sonuç`. Sorulan bilgiye
ulaşılamıyorsa (çalışan tanımlı değilse ya da yoldaki bölüm, şehir, yönetici ya da müdür yoksa) `şehir` için
`bilinmiyor`, `üst` ve `müdür` için `yok` yazılır. `zincir` adları ` > ` ile ayırır; çalışan tanımlı değilse
sonuç `kayıt yok` olur.

Örnek girdi:
```
bölüm Yönetim İstanbul
bölüm Ar-Ge
çalışan Elif Yönetim -
çalışan Burak Ar-Ge Elif
çalışan Cem Ar-Ge Burak
çalışan Deniz Pazarlama Elif
ata Ar-Ge Burak
şehir Cem
şehir Elif
şehir Deniz
üst Cem
üst Burak
müdür Cem
müdür Elif
zincir Cem
zincir Elif
zincir Fatma
```

Örnek çıktı:
```
şehir Cem: bilinmiyor
şehir Elif: İstanbul
şehir Deniz: bilinmiyor
üst Cem: Elif
üst Burak: yok
müdür Cem: Burak
müdür Elif: yok
zincir Cem: Cem > Burak > Elif
zincir Elif: Elif
zincir Fatma: kayıt yok
```
