# Izgara satırları

Bir karakter ızgarası komutlarla düzenleniyor. Programınız komutları sırayla işler ve istendiğinde ızgarayı yazar.

**Girdi:** İlk satır `G Y`: ızgaranın genişliği (sütun sayısı) ve yüksekliği (satır sayısı); ikisi de 1 ile 20
arasındadır. Izgaranın bütün hücreleri başta `.` karakteridir. Sonraki her satır bir komuttur (boş satırlar atlanır,
girdi dosya sonunda biter). Satır numaraları 0 ile Y-1, sütun numaraları 0 ile G-1 arasındadır; `h` tek bir
karakterdir (`.` ya da boşluk değildir).

- `YAZ r s h`: r. satırın s. hücresine h yazılır.
- `SATIR r h`: r. satırın bütün hücrelerine h yazılır.
- `KOPYALA a b`: a. satırın o anki içeriği b. satıra kopyalanır. Sonradan iki satırdan birini değiştirmek ötekini
  etkilemez.
- `TAKAS a b`: a. ve b. satırlar yer değiştirir.
- `SÜTUN s h`: her satırın s. hücresine h yazılır.
- `GÖSTER`: ızgaranın satırları yukarıdan aşağı, her satır hücreleri bitişik yazılarak; sonra `--` satırı.

Örnek girdi:
```
4 3
YAZ 0 1 #
KOPYALA 0 2
YAZ 0 3 *
SATIR 1 o
GÖSTER
TAKAS 1 2
SÜTUN 0 +
YAZ 1 2 x
GÖSTER
```

Örnek çıktı:
```
.#.*
oooo
.#..
--
+#.*
+#x.
+ooo
--
```
