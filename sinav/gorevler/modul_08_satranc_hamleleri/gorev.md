# Satranç hamleleri

Satranç hamlelerinin boş bir tahtada kurala uyup uymadığını denetleyen, iki dosyadan oluşan bir program yazın:

- `moduller/satranc.ent`: renkleri, taşları, kareleri tanımlayan ve satırları hamleye çeviren kütüphane;
- `ana.ent`: hamleleri standart girdiden okuyup denetleyen program (`entobi ana.ent` ile çalıştırılır).

Dosya adları tam olarak bunlar olmalıdır.

**Kütüphanenin dışa açması gerekenler:**

- `Renk` çeşidi: `Beyaz`, `Siyah` durumları.
- `Taş` çeşidi: `Şah`, `Vezir`, `Kale`, `Fil`, `At`, `Piyon` durumları.
- `Hamle` yapısı: hamlenin rengi (`Renk`), taşı (`Taş`), çıktığı ve vardığı kare (kareleri nasıl tutacağınızı siz
  seçin).
- `çözümle(satır: metin) -> Hamle?`: satırın baş ve son boşlukları atılır, Türkçe kuralla küçük harfe çevrilir
  (`İ` → `i`, `I` → `ı`) ve tek boşlukla bölünür. Tam dört parça olmalıdır: renk adı (`beyaz`, `siyah`), taş adı
  (`şah`, `vezir`, `kale`, `fil`, `at`, `piyon`) ve iki kare (`a`–`h` arası bir harf ve `1`–`8` arası bir rakam:
  sütun ve sıra; `a` = 1. sütun). Uymayan satır için `yok`.

**Kurallar:** tahtada başka taş yoktur, taş alma yoktur.
Hamle aynı karede kalıyorsa geçersizdir. Sütun farkı dx, sıra farkı dy (mutlak değerler):

- şah: dx ve dy en çok 1; vezir: aynı sütun, aynı sıra ya da dx = dy; kale: aynı sütun ya da aynı sıra; fil: dx = dy;
  at: (dx, dy) = (1, 2) ya da (2, 1);
- piyon: aynı sütunda ileri gider; beyazın ilerisi sıranın arttığı, siyahınki azaldığı yöndür. Bir kare ileri her
  zaman, iki kare ileri yalnız başlangıç sırasından (beyaz 2, siyah 7) geçerlidir; başka her piyon hamlesi geçersizdir.

**Girdi:** her satırda bir hamle; boşluktan başka bir şey içermeyen satırlar atlanır. Girdi dosya sonunda biter.

**Çıktı:** çözümlenemeyen satır için `anlaşılmadı: satır` (baş ve son boşlukları atılmış haliyle), öteki her satır için
`renk taş nereden-nereye: geçerli` ya da `...: geçersiz` (adlar ve kareler küçük harfle, `e2-e4` gibi). Girdi bitince iki satır:
`geçerli: k / n` (n çözümlenen hamle sayısı) ve taş türlerine göre geçerli hamle sayıları, şu sırayla:
`şah a, vezir b, kale c, fil d, at e, piyon f`.

Örnek girdi:
```
beyaz at b1 c3
beyaz piyon e2 e4
siyah piyon e7 e5
siyah piyon e5 e3
beyaz kale a1 b2
siyah şah e8 e7
beyaz vezir d1 d1
mor at a1 b3
```

Örnek çıktı:
```
beyaz at b1-c3: geçerli
beyaz piyon e2-e4: geçerli
siyah piyon e7-e5: geçerli
siyah piyon e5-e3: geçersiz
beyaz kale a1-b2: geçersiz
siyah şah e8-e7: geçerli
beyaz vezir d1-d1: geçersiz
anlaşılmadı: mor at a1 b3
geçerli: 4 / 7
şah 1, vezir 0, kale 0, fil 0, at 1, piyon 2
```
