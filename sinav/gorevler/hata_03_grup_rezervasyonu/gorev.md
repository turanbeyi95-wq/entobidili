# Ya hep ya hiç: grup rezervasyonu

Bir sinema salonunun rezervasyon kaydını işleyen bir program yazın. Salonda `A`'dan `F`'ye 6 sıra ve her sırada
1'den 10'a numaralı koltuklar vardır. Bir koltuk **kodu** sıra harfi ve hemen ardından numarasıdır: `A1`, `C10`.
Sıra harfi büyük `A`–`F` olmalı, numara yalnız rakamlarla yazılmış 1–10 arası bir sayı olmalıdır (girdide
başında sıfır olan numara yoktur). Kurala uymayan kodlar geçersizdir: `G5`, `a5`, `A0`, `A11`, `A`, `5A`.

Standart girdinin her satırı bir komuttur; girdi dosya sonuna kadar okunur. Satırın başındaki ve sonundaki
boşluklar atılır, boş kalan satır atlanır. Diğer satırlar tek boşluğa göre parçalanır (girdide art arda boşluk
yoktur). Müşteri adları boşluk içermez ve büyük harfle başlar.

- `ayır AD KOD KOD ...` (en az bir kod): koltukları AD adına ayırır.
- `iptal AD KOD KOD ...` (en az bir kod): AD'nin koltuklarını boşaltır.
- `liste`: dolu koltukları müşteri müşteri yazar.

`ayır` ve `iptal` **ya hep ya hiç** çalışır: kodlar soldan sağa denetlenir ve ilk sorunlu kodda komut reddedilir;
reddedilen komut hiçbir koltuğu değiştirmez. Her kodun denetimi bu sırayla yapılır:

1. kod geçersizse `geçersiz koltuk: "KOD"`
2. aynı komutta daha önce geçtiyse `tekrarlanan koltuk: KOD`
3. `ayır`da koltuk doluysa (kimin adına olursa olsun) `dolu: KOD (SAHİBİ)`;
   `iptal`de koltuk AD adına ayrılmış değilse `AD adına değil: KOD`

Reddedilen komutun hatası `i. koltuk: açıklama` olur (i, sorunlu kodun komuttaki 1'den başlayan sırası).
Başka bir komut sözcüğünün hatası `bilinmeyen komut: "SÖZCÜK"`; `ayır`/`iptal` 3'ten az parçalıysa ya da
`liste` tek parça değilse hata `biçim hatası`.

**Çıktı:** Başarılı `ayır` ve `iptal` bir şey yazmaz. Reddedilen komut `n. satır: hata` yazar (n, boş satırlar
dahil 1'den başlayan satır numarası). `liste`, en az bir koltuğu olan her müşteri için bir satır `AD: KOD KOD ...`
yazar; müşteriler adlarına göre Türk alfabesi sırasıyla (a b c ç d e f g ğ h ı i j k l m n o ö p r s ş t u ü v y z),
her müşterinin koltukları sıra harfine, sonra numaraya göre küçükten büyüğe (`A2`, `A10`, `B1`) dizilir. Hiç dolu
koltuk yoksa `liste boş` yazar. En sona `dolu: d, reddedilen: r` yazılır (d dolu koltuk sayısı, r reddedilen
komut sayısı). Program her girdide hatasız bitmelidir.

Örnek girdi:
```
ayır Ayşe A1 A2 A3
ayır Can A3 A4
ayır Can B10 B2
iptal Ayşe A1 B2
ayır Çiğdem C1 C1

iptal Ayşe A3 A1
liste
```

Örnek çıktı:
```
2. satır: 1. koltuk: dolu: A3 (Ayşe)
4. satır: 2. koltuk: Ayşe adına değil: B2
5. satır: 2. koltuk: tekrarlanan koltuk: C1
Ayşe: A2
Can: B2 B10
dolu: 3, reddedilen: 3
```
