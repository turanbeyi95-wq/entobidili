# Roma rakamları kütüphanesi

Sayıları Roma rakamlarına ve Roma rakamlarını sayılara çeviren kütüphaneyi `moduller/roma.ent` dosyasına yazın. Ana
program (`ana.ent`) hazırdır, kütüphaneyi `kullan "moduller/roma"` ile alır. Yalnız `moduller/roma.ent` dosyasını yazın.

Standart yazım: 1000 `M`, 900 `CM`, 500 `D`, 400 `CD`, 100 `C`, 90 `XC`, 50 `L`, 40 `XL`, 10 `X`, 9 `IX`, 5 `V`,
4 `IV`, 1 `I`; sayı, bu değerlerden sığabilen en büyüğü tekrar tekrar alınarak yazılır (1994 → `MCMXCIV`,
3888 → `MMMDCCCLXXXVIII`). Yazılabilen sayılar 1 ile 3999 arasıdır.

Kütüphanenin dışa açması gerekenler:

- `RomaHatası` çeşidi, `HataTürü` arayüzünü uygular. Durumları ve `mesaj()` metinleri:
  - `Aralık(sayı: tam)`: `1 ile 3999 arasında olmalı: 0`;
  - `Boş`: `boş metin`;
  - `GeçersizHarf(harf: metin, konum: tam)`: `geçersiz harf 'A' (1. harf)`;
  - `KuralDışı(yazılan: metin)`: `kurala uymayan yazım: IIII`.
- `romaya(n: tam) -> metin fırlatır RomaHatası`: n'nin standart yazımı (büyük harflerle); n 1–3999 dışındaysa `Aralık`.
- `sayıya(m: metin) -> tam fırlatır RomaHatası`: m'nin baş ve son boşlukları atılır; kalan metin boşsa `Boş`.
  Geçerli harfler `I V X L C D M` ve küçükleri `i v x l c d m`'dir (küçük harf büyüğüyle aynı rakamdır; `ı` ve `İ`
  dahil başka her harf geçersizdir). Geçersiz harf varsa ilki `GeçersizHarf` olarak bildirilir (`konum`, kırpılmış
  metinde 1'den başlayan sıra). Harfleri geçerli olup 1–3999 arasındaki bir sayının standart yazımı olmayan metin
  (`IIII`, `IC`, `VV`, `MMMM`...) `KuralDışı`dır (`yazılan`: kırpılmış metin). Büyük/küçük harf karışık yazılabilir:
  `MmXxVi` → 2026.

Ana program:

```entobi
kullan "moduller/roma"

fonksiyon sayıdan(n: tam) -> metin
    değişken r = roma.romaya(n) yakala h
        roma.RomaHatası.Aralık(s) => döndür "aralık dışı ({s}): " + h.mesaj()
        yoksa => döndür "hata: " + h.mesaj()
    son
    döndür r
son

fonksiyon romadan(m: metin) -> metin
    değişken n = roma.sayıya(m) yakala h
        roma.RomaHatası.GeçersizHarf(harf, konum) => döndür "{konum}. harf ({harf}): " + h.mesaj()
        roma.RomaHatası.KuralDışı(y) => döndür "standart değil ({y}): " + h.mesaj()
        roma.RomaHatası.Boş => döndür "boş: " + h.mesaj()
        yoksa => döndür "hata: " + h.mesaj()
    son
    döndür n.metin()
son

// 1–3999 arası her sayı yazıma çevrilip geri okunur.
fonksiyon gidişDönüş() -> metin
    değişken uymayan = 0
    her i 1..4000 içinde
        değişken r = roma.romaya(i) yakala _ => ""
        değişken geri = roma.sayıya(r) yakala _ => -1
        eğer geri != i ise
            uymayan += 1
        son
    son
    döndür "1-3999 gidiş-dönüş: {uymayan} yanlış"
son

döngü
    değişken satır = oku()
    eğer satır == yok ise
        dur
    son
    değişken g = satır.kırp()
    eğer g == "hepsi" ise
        yaz(gidişDönüş())
        devam
    son
    eşle g.tam()
        Tamam(n) => yaz("{g} → {sayıdan(n)}")
        Hatalı(_) => yaz("'{g}' → {romadan(satır)}")
    son
son
```

Örnek girdi:
```
1994
MCMXCIV
xiv
IIII
AB
0
```

Örnek çıktı:
```
1994 → MCMXCIV
'MCMXCIV' → 1994
'xiv' → 14
'IIII' → standart değil (IIII): kurala uymayan yazım: IIII
'AB' → 1. harf (A): geçersiz harf 'A' (1. harf)
0 → aralık dışı (0): 1 ile 3999 arasında olmalı: 0
```
