# Lig tablosu

Maç sonuçlarından puan tablosu çıkaran, dört dosyalı bir program yazın. Dosya adları tam olarak şunlardır:

- `moduller/mac.ent`: ortak tip. `Maç` yapısı, alanları dışa açık: `ev: metin`, `deplasman: metin`, `evGol: tam`,
  `depGol: tam`.
- `moduller/okuma.ent`: bir girdi satırını maça çevirir. Dışa açar: `OkumaHatası` çeşidi (üç hata türünün her biri
  için bir durum; `HataTürü` arayüzünü uygular) ve `satırÇöz(satır: metin) -> mac.Maç fırlatır OkumaHatası`.
- `moduller/tablo.ent`: puan tablosu. Dışa açar: `hesapla(maçlar: dizi<mac.Maç>) -> dizi<Satır>` (her takımın satırı,
  aşağıdaki sırayla; `Satır` yapısını siz tasarlayın).
- `ana.ent`: programın kendisi (`entobi ana.ent` ile çalıştırılır).

`okuma` ve `tablo` ikisi de `Maç` tipini `mac` modülünden alır (iki modül birbirini kullanamaz; ortak tip bu yüzden
üçüncü bir modüldedir).

**Satır kuralları:** satır `;` ile bölünür; tam üç alan yoksa hata (alan sayısı). Alanlar baş ve son boşlukları
atılarak okunur: ev takımı, deplasman takımı, skor. Skor `evGol-depGol` biçimindedir: `-` ile bölününce tam iki
parça çıkmalı ve ikisi de eksi olmayan tam sayı olmalıdır; değilse hata (skor). Sonra iki takım adı aynıysa hata
(aynı takım). Takım adları büyük/küçük harf duyarlıdır, boş gelmez. Hata mesajları türlerine göre:
`3 alan bekleniyordu, 2 bulundu` (bulunan alan sayısıyla), `geçersiz skor: 'x-1'` (kırpılmış skor alanıyla),
`takım kendisiyle oynayamaz: Altay`.

**Tablo:** galibiyet 3, beraberlik 1, mağlubiyet 0 puandır. Sıra: puan (büyük önce), eşitse averaj (atılan − yenilen;
büyük önce), eşitse atılan gol (çok önce), eşitse takım adı Türk alfabesi sırasıyla.

**Girdi:** her satırda bir maç; girdi dosya sonunda biter. Boşluktan başka bir şey içermeyen satırlar atlanır.

**Çıktı:**

1. Hatalı her satır için, girdideki sırayla, `satır N: mesaj` (N girdideki satır numarasıdır, 1'den başlar; atlanan
   boş satırlar da sayılır). Hatalı satır tabloya girmez.
2. Tablo: her takım için `sıra. takım: P puan, O maç (G-B-M), gol A:Y, averaj X` (O oynanan, G galibiyet,
   B beraberlik, M mağlubiyet, A atılan, Y yenilen); X sıfırdan büyükse önünde `+` vardır (`+3`, `0`, `-2`). Hiç
   geçerli maç yoksa tablonun yerine `maç yok` yazılır.
3. Son satır: `atlanan: k (alan sayısı a, skor s, aynı takım t)`; k hatalı satır sayısı, a, s, t hata türlerine
   göre sayılar.

Örnek girdi:
```
Göztepe;Altay;2-1
Altay;Bursaspor;0-0
Bursaspor;Göztepe;1-3
Altay;Göztepe;1-1
Göztepe;Altay
Bursaspor;Altay;x-1
```

Örnek çıktı:
```
satır 5: 3 alan bekleniyordu, 2 bulundu
satır 6: geçersiz skor: 'x-1'
1. Göztepe: 7 puan, 3 maç (2-1-0), gol 6:3, averaj +3
2. Altay: 2 puan, 3 maç (0-2-1), gol 2:3, averaj -1
3. Bursaspor: 1 puan, 2 maç (0-1-1), gol 1:3, averaj -2
atlanan: 2 (alan sayısı 1, skor 1, aynı takım 0)
```
