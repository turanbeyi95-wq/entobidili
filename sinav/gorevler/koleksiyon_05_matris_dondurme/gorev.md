# Matris döndürme ve aynalama

Bir tam sayı matrisine sırayla dört tür işlem uygulanıyor:

- `S`: saat yönünde 90° döndürme,
- `T`: saat yönünün tersine 90° döndürme,
- `Y`: yatay aynalama (her satırın öğeleri ters sıraya girer, sol ile sağ yer değiştirir),
- `D`: dikey aynalama (satırların sırası ters çevrilir, üst ile alt yer değiştirir).

Döndürmede `R` satır, `C` sütunlu matris `C` satır, `R` sütunlu olur. Aynı matrise her işlemin tek başına
uygulanmış hali:

```
özgün     S        T        Y          D
1 2 3     4 1      3 6      3 2 1      4 5 6
4 5 6     5 2      2 5      6 5 4      1 2 3
          6 3      1 4
```

**Girdi:** İlk satır işlem dizisidir: yalnız `S`, `T`, `Y`, `D` harflerinden oluşur, boşluk içermez, en çok 1000
harftir; boş olabilir (işlem yok). Sonraki satırlar matrisin satırlarıdır: tek boşlukla ayrılmış tam sayılar
(eksi olabilir). Matriste en az 1, en çok 50 satır vardır; her satırda aynı sayıda (en az 1, en çok 50) sayı bulunur.
Girdi dosya sonunda biter.

**Çıktı:** İşlemler soldan sağa uygulandıktan sonraki matrisi her satırı ayrı bir satırda, sayılar tek boşlukla
ayrılmış olarak yazın. Son satıra, sonuç matris özgün matrisle aynıysa (aynı boyutlarda ve her konumda aynı
sayı) `özgün: evet`, değilse `özgün: hayır` yazın.

Örnek girdi:
```
SY
1 2 3
4 5 6
```

Örnek çıktı:
```
1 4
2 5
3 6
özgün: hayır
```
