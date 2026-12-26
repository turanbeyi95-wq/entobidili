# En sık sözcükler

Bir metinde en sık geçen `k` sözcüğü bulun.

**Girdi:** İlk satırda `k` (1 ≤ k ≤ 1000) vardır. Sonraki satırlar metindir (boş olabilir). Sözcükler yalnız
harflerden oluşur ve bir ya da daha çok boşlukla ayrılır; satırın başında ve sonunda da boşluk bulunabilir.
Metinde en çok 50 000 sözcük vardır. Girdi dosya sonunda biter.

**Kurallar:**
- Büyük/küçük harf ayrımı yapılmaz ve dönüşüm **Türkçe kurallarla** yapılır: `I`'nın küçüğü `ı`, `İ`'nin küçüğü
  `i`'dir. `IŞIK`, `Işık` ve `ışık` aynı sözcüktür; `İncir` ile `incir` aynıdır.
- Sözcükler çıktıya küçük harfle (Türkçe kurallarla) yazılır.
- Sıralama: önce geçme sayısı büyükten küçüğe; geçme sayısı eşitse sözcükler **Türk alfabesi** sırasıyla
  (`a b c ç d e f g ğ h ı i j k l m n o ö p q r s ş t u ü v w x y z`) dizilir; sözcükler harf harf baştan karşılaştırılır,
  bir sözcük, kendisiyle başlayan daha uzun sözcükten önce gelir (`ev`, `evet`'ten önce).

**Çıktı:** İlk satıra `toplam: N sözcük, F farklı` yazın (N: bütün sözcüklerin sayısı, F: farklı sözcük sayısı).
Sonra sıralamadaki ilk `k` sözcüğü her biri ayrı satırda `sözcük: adet` olarak yazın; farklı sözcük sayısı
`k`'dan azsa hepsini yazın.

Örnek girdi:
```
4
Ceviz çilek dut  DUT
İncir ılık ceviz Çilek
  ışık IŞIK incir
```

Örnek çıktı:
```
toplam: 11 sözcük, 6 farklı
ceviz: 2
çilek: 2
dut: 2
ışık: 2
```
