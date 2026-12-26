# Tam sayı ifadesi hesaplayıcı

Her satırdaki tam sayı ifadesini hesaplayın.

**Söz dizimi.** İfadede sayılar (yalnız `0`–`9` rakamları; başta sıfır olabilir: `007` = 7), işleçler
`+ - * / % ^`, parantezler `(` `)` ve boşluklar bulunur. Boşluklar yalnız ayırıcıdır, simgelerin arasına
istenildiği kadar konabilir (`12+3` ile `12 + 3` aynıdır). Kurallar (`{ … }` sıfır ya da daha çok tekrar,
`[ … ]` isteğe bağlı parça demektir):

```
ifade = terim { ("+" | "-") terim }
terim = tekli { ("*" | "/" | "%") tekli }
tekli = "-" tekli | üslü
üslü  = öğe [ "^" tekli ]
öğe   = sayı | "(" ifade ")"
```

Buna göre `+ - * / %` soldan birleşir (`10 - 3 - 2` = 5); `^` sağdan birleşir (`2 ^ 3 ^ 2` = 512); tekli eksi
`^`'dan sonra uygulanır (`-2 ^ 2` = -4, `(-2) ^ 2` = 4); üs eksi işaretli olabilir (`2 ^ -1`); tekli artı
yoktur (`+1` geçersizdir). Bu kurallara uymayan her satır (bilinmeyen karakter, eksik ya da fazla parantez,
eksik işlenen, `1 2` gibi yan yana iki sayı) geçersizdir.

**Anlam.**

- `a / b` tam sayı bölmesidir; sonuç aşağı (eksi sonsuza doğru) yuvarlanır: `7 / 2` = 3, `-7 / 2` = -4.
- `a % b` kalandır: `a - (a / b) * b`; işareti bölenin işaretidir: `-7 % 3` = 2, `7 % -3` = -2.
- `a ^ b`, a'nın b. kuvvetidir; b ≥ 0 olmalıdır; `0 ^ 0` = 1.

**Girdi:** Her satırda bir ifade vardır. Boş ya da yalnız boşluktan oluşan satırlar atlanır. Girdi dosya sonunda
biter. Sayılar en çok 10¹⁸'dir; hatasız hesaplanan her ara sonucun ve sonucun mutlak değeri de en çok 10¹⁸'dir.
Parantezler en çok 200 kat iç içe olabilir; bir satır en çok 2000 karakterdir.

**Çıktı:** Her ifade için tek satır:

- Satır söz dizimine uymuyorsa `hata: geçersiz ifade`. Böyle bir satırda hiçbir hesap yapılmaz.
- Yoksa ifade hesaplanır: her işlemde önce sol, sonra sağ işlenen hesaplanır, en son işlemin kendisi yapılır.
  `/` ya da `%` işleminde b = 0 ise `hata: sıfıra bölme`, `^` işleminde b < 0 ise `hata: eksi üs` yazılır ve
  satırın hesabı orada biter (ilk hata yazılır).
- Hata yoksa ifadenin değeri yazılır.

Program her girdide normal biçimde bitmelidir. Her vaka 10 saniye sınırıyla çalıştırılır; üssü 10¹⁸'e kadar olan
ifadelerde de bu sürede bitmelidir.

Örnek girdi:
```
1 + 2 * 3
(1 + 2) * 3
-7 / 2
7 % -3
2 ^ 3 ^ 2
-2 ^ 2
5 / (3 - 3)
2 ^ -1
(1 + 2
```

Örnek çıktı:
```
7
9
-4
-2
512
-4
hata: sıfıra bölme
hata: eksi üs
hata: geçersiz ifade
```
