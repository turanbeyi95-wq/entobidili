# Labirentte en kısa yol

Bir labirentte başlangıçtan en yakın çıkışa giden en kısa yolu bulan bir program yazın.

**Girdi:** Standart girdinin bütün satırları bir ızgaradır (1 ile 60 arası satır, her satırda aynı sayıda,
1 ile 60 arası harf). Harfler: `#` duvar, `.` boş hücre, `B` başlangıç (tam bir tane), `Ç` çıkış (hiç olmayabilir,
birden çok olabilir). Satır `r`, sütun `c` olmak üzere hücreler `(r, c)` ile anılır; en üst satır 0'dır.
Izgaranın dışı duvar sayılır.

**Hareket:** Bir adımda yukarı, sağa, aşağı ya da sola komşu hücreye geçilir; duvara girilmez. Hamleler
harfle yazılır: `k` (kuzey, yukarı), `d` (doğu, sağa), `g` (güney, aşağı), `b` (batı, sola). Bu dört yönün
öncelik sırası `k`, `d`, `g`, `b`'dir.

**Seçilecek yol:** Başlangıçtan herhangi bir çıkışa giden yollardan hamle sayısı en az olanlar arasından,
hamle dizisi öncelik sırasına göre en küçük olan seçilir: iki yolun ilk farklı hamlesinde öncelik sırasında
önce gelen yönü kullanan yol önce gelir.

**Çıktı:** Bir çıkışa ulaşılabiliyorsa üç bölüm yazılır:
1. `uzunluk: n` (seçilen yolun hamle sayısı),
2. `yol: ...` (hamle harfleri aralıksız),
3. ızgaranın kendisi; seçilen yolun geçtiği hücreler (başlangıç ve yolun bittiği çıkış hariç) `*` ile
   işaretlenir, öteki bütün harfler olduğu gibi kalır.

Hiçbir çıkışa ulaşılamıyorsa tek satır yazılır: `çıkış yok (ulaşılabilir hücre: n)`; n, başlangıçtan
ulaşılabilen hücrelerin sayısıdır (başlangıç dahil).

Örnek girdi:
```
##########
#B....#..#
#.##..#.Ç#
#....Ç#..#
###.###..#
#Ç..#....#
##########
```

Örnek çıktı:
```
uzunluk: 6
yol: ddddgg
##########
#B****#..#
#.##.*#.Ç#
#....Ç#..#
###.###..#
#Ç..#....#
##########
```
