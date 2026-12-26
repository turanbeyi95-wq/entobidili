# Harf notu

Bir dersin harf notlarını hesaplayan, iki dosyadan oluşan bir program yazın:

- `moduller/harf-notu.ent`: not hesaplarını yapan kütüphane;
- `ana.ent`: girdiyi okuyup kütüphaneyi kullanarak sonuçları yazan program (`entobi ana.ent` ile çalıştırılır).

Dosya adları tam olarak bunlar olmalıdır.

**Kütüphanenin dışa açması gerekenler** (adlar ve imzalar tam olarak bunlar):

- `GEÇME_NOTU` sabiti: 60.
- `ortalama(vize: tam, final: tam) -> tam`: dönem ortalaması. Önce `3 × vize + 7 × final` toplamı bulunur;
  ortalama, bu toplamın 10'a bölümünün yarım yukarı yuvarlanmış halidir (64,5 → 65; 64,4 → 64; 64,6 → 65).
- `harfNotu(puan: tam) -> metin`: 90–100 `AA`, 85–89 `BA`, 80–84 `BB`, 75–79 `CB`, 70–74 `CC`, 65–69 `DC`,
  60–64 `DD`, 50–59 `FD`, 0–49 `FF`.

**Girdi:** Standart girdinin her satırında bir öğrenci vardır: `ad vize final` (tek boşlukla ayrılmış üç parça; ad
boşluk içermez). Satırın başındaki ve sonundaki boşluklar önemsizdir; boş satırlar atlanır. Girdi dosya sonunda biter.
Parça sayısı üç değilse ya da vize veya final 0 ile 100 arasında (ikisi dahil) bir tam sayı değilse satır geçersizdir.
Sayının başında bir `+` ya da `-` işareti bulunabilir: `+5` beş, `-0` sıfır sayılır (`-1` ise aralık dışıdır).

**Çıktı:** Satırlar girdideki sırayla işlenir:

- geçerli satır için `ad: ortalama harf durum` yazılır; ortalama geçme notundan küçük değilse `durum` `geçti`,
  küçükse `kaldı` olur;
- geçersiz satır için `geçersiz satır: ...` yazılır; `...` yerine satırın baş ve son boşlukları atılmış hali gelir.

Bütün satırlardan sonra, en az bir geçerli öğrenci varsa iki satır daha yazılır:

- `geçen: k / n (geçme notu 60)`: k geçen, n geçerli öğrenci sayısıdır; 60 yerine sabitin değeri yazılır;
- `en yüksek: ad (ortalama)`: en yüksek ortalamalı öğrenci; eşitlikte girdide önce gelen yazılır.

Hiç geçerli öğrenci yoksa bu iki satırın yerine yalnız `öğrenci yok` yazılır.

Örnek girdi:
```
Ayşe 70 85
Mehmet 45 62
İpek 100 95
Can 40 50
Ali 50
```

Örnek çıktı:
```
Ayşe: 81 BB geçti
Mehmet: 57 FD kaldı
İpek: 97 AA geçti
Can: 47 FF kaldı
geçersiz satır: Ali 50
geçen: 2 / 4 (geçme notu 60)
en yüksek: İpek (97)
```
