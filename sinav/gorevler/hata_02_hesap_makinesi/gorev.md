# Hatalarını söyleyen hesap makinesi

Standart girdinin her satırında `A İŞLEÇ B` biçiminde bir işlem vardır. Programınız girdiyi dosya sonuna kadar
okusun, her işlemi hesaplasın; hesaplanamayan satırda nedenini yazsın. Program hiçbir girdide yarıda kesilmemeli,
her zaman sonuna kadar çalışıp normal biçimde bitmelidir.

**Satırın çözümlenmesi.** Satırın başındaki ve sonundaki boşluklar atılır. Kalan metin boşsa satır atlanır (çıktı
yok). Değilse metin **tek boşluk karakterine** göre parçalanır (art arda iki boşluk, arada boş bir parça verir).

**Kurallar.** Denetimler bu sırayla yapılır, ilk tutmayan kural satırın hatasıdır:

1. Tam olarak 3 parça olmalıdır; değilse hata `biçim hatası`.
2. `A` bir tam sayı olmalıdır: isteğe bağlı `+` ya da `-` işareti ve ardından yalnız rakamlar (`0`–`9`, en az bir
   tane). Değilse hata `sayı değil: "A"`. Yazımı doğru ama mutlak değeri 1000000000'dan büyükse (64 bite
   sığmayanlar dahil) hata `sayı çok büyük: "A"`.
3. İşleç `+`, `-`, `*`, `/` ya da `%` olmalıdır; değilse hata `bilinmeyen işleç: "İŞLEÇ"`.
4. `B` için 2. kural (hatada `B`'nin metni yazılır).
5. İşleç `/` ya da `%` iken `B` sıfırsa hata `sıfıra bölme`.

Tırnak içine parçanın metni olduğu gibi yazılır. `/` tam sayı bölmesidir ve sonucu aşağıya (eksi sonsuza doğru)
yuvarlar: `-7 / 2` = `-4`. `%` kalandır ve işareti bölenin işaretidir: `-7 % 3` = `2`, `7 % -3` = `-2`
(her zaman `A = (A / B) * B + A % B`).

**Çıktı.** Satırlar 1'den başlayarak numaralanır; atlanan boş satırlar da sayılır. Atlanmayan her satır için
`n: sonuç` ya da `n: hata: açıklama` yazın. En sona `başarılı: k, hatalı: m` yazın.

Örnek girdi:
```
12 + 30
7 / 0
-7 / 2

5 ^ 2
3 * x
4000000000 - 1
```

Örnek çıktı:
```
1: 42
2: hata: sıfıra bölme
3: -4
5: hata: bilinmeyen işleç: "^"
6: hata: sayı değil: "x"
7: hata: sayı çok büyük: "4000000000"
başarılı: 2, hatalı: 4
```
