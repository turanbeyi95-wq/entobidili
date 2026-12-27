# Öneri 034 — `standart/matris`

Durum: **uygulandı** (27.12.2026) · Dayanak: mühendislik ve fizikte en sık iş doğrusal denklem takımıdır (devre, kiriş, denge, eğri uydurma); hazır yanıtı "NumPy'ye geç" olmamalı

```entobi
kullan standart/matris

sabit a = matris.kur([[2.0, 1.0], [1.0, 3.0]])
sabit x = dene a.çöz([5.0, 10.0])
yaz(x) //> [1.0, 3.0]
```

| İş | Yazılışı |
|---|---|
| Kurmak | `matris.kur(satırlar)`, `matris.sıfır(m, n)`, `matris.birim(n)` |
| Okumak, yazmak | `a.al(i, j)`, `a.koy(i, j, x)`, `a.satır(i)`, `a.sütun(j)`, `a.satırlar()`, `a.satırSayısı()`, `a.sütunSayısı()` |
| Hesap | `a.topla(b)`, `a.çıkar(b)`, `a.katı(k)`, `a.çarp(b)`, `a.vektörleÇarp(v)`, `a.devrik()`, `a.belirteç()`, `a.tersi()` |
| Denklem takımı | `a.çöz(b)`: `a · x = b` |
| Eğri uydurma | `a.enKüçükKareler(b)`: `a · x - b` farkının kareleri toplamını en küçük yapan `x` |
| Özdeğer | `a.özdeğerler()` (bakışımlı matris) |

## Başka dillerin hataları ve buradaki karşılığı

| Yanlış | Orada | Burada |
|---|---|---|
| Tersi olmayan matris hata vermez | `numpy.linalg.inv([[1,2,3],[4,5,6],[7,8,9]])` 10^15 büyüklüğünde sayılar verir; LAPACK yalnız tam sıfır bölene rastlarsa durur, ötekini ayrı bir uyarı koduyla söyler, kütüphane onu iletmeyebilir | `Tekil` hatası; imzada görünür, `dene` ya da `yakala` ister |
| Sonucun kaç basamağı doğru, belli değil | Koşul sayısını kullanıcının ayrıca sorması beklenir | Hata en büyük bileşenin son basamağı düzeyindedir; sağlanamıyorsa `Tekil` |
| Boyu uymayan iki dizi sessizce genişletilir | `(n,)` ile `(n, 1)` çıkarılınca `n × n` tablo çıkar | Boy uymuyorsa panik, iki boy da yazılır |
| `*` öğe öğe çarpar, `@` matris çarpımıdır | Karışınca hata çıkmaz | İşleç yok: `a.çarp(b)` |
| `det([[1,2],[3,4]])` → `-2.0000000000000004` | Öğeler tam sayı olduğu hâlde | Tam sayılı matriste kesin: `-2.0` |

## Sözler

1. **`çöz`:** en büyük bileşenine göre hatası son basamak düzeyindedir (2^-52); matris tersi yokmuş gibi davranıyorsa `Tekil`. Yöntem: satır ve sütunlar ikinin kuvvetleriyle ölçeklenir (yuvarlama yok), LU ayrıştırması tek
   ondalıkla yapılır, sonuç kalanı iki ondalıkla (106 bit) hesaplanarak düzeltilir (Wilkinson'ın yinelemeli düzeltmesi; Demmel, Hida, Kahan, Li, Mukherjee, Riedy 2006; kalan için Ogita, Rump, Oishi 2005).
2. **`Tekil` kararı** tahmine değil ölçüme dayanır. `B`, LU'nun çözdüğü takım olsun. Matris tekilse `a · v = 0` olan bir `v` vardır ve düzeltme adımı `w → w - B⁻¹(a · w)` onu hiç küçültmez; değilse her vektör her adımda küçülür. Adım
   sabit bir vektöre üç kez uygulanır; küçülmüyorsa matris tekildir ya da ondalık sayıyla ondan ayırt edilemez. Yalnız sağ tarafa bakmak yetmez: `1..9` matrisinde `b = [6, 15, 24]`in sonsuz çözümü vardır ve düzeltme birine yakınsar.
3. **`belirteç`:** iki ondalıkla. Öğeleri tam sayıysa ve satır boylarının çarpımı (Hadamard sınırı) hatayı çeyreğin altında tutacak kadar küçükse en yakın tam sayıya yuvarlanır, kesindir.
4. **`enKüçükKareler`:** normal denklemler iki ondalıkla kurulup çözülür. Çözümü bilinen bir sınama takımı aynı ayrıştırmayla birlikte çözülür; ondan 1e-9'dan çok sapılıyorsa `Tekil`. (İlk sürüm köşe öğesinin küçüklüğüne bakıyordu; bulanık sınama, 7 basamağı yanlış yanıtların geçtiğini gösterdi.)
5. **`özdeğerler`:** Jacobi dönmeleri; küçükten büyüğe, vektörler birbirine dik.

## Denetim

`sinav/deney/matris_bulanik.py`: hakem kesin kesirlerdir. 25 bin rastgele vakada 0 fark; tekil matrise yanıt verildiği olmadı. Bu bir ispat değil ölçümdür:
`çöz`de sınır en büyük bileşenin 2^-51'i, bileşenlerin yaklaşık %99'u kendi son basamağına kadar da doğru. En küçük karelerde sınır 1e-14, koşul sayısı bir milyonu geçince 1e-7. Reddedilen tersinir matrislerin koşul sayısı
hep 1e13'ün üstünde. Longley (1967) verisinde katsayılar NIST'in onaylı değerleriyle ortak basamakların hepsinde aynı.

Testlerin gücü (`bilincli_hata.py matris`, 60 bilinçli hata): ilk ölçümde 37'si yakalandı. Kaçanlar okundu; `sıfır`ın içeriği, `al`/`koy`/`sütun` sınırı, sıfır sağ taraf ve çok küçük sayılar için test eklendi, bunlar da
yakalanıyor. Kalanlar sonucu değiştirmeyen değişiklikler: üzerine yazılan ilk değerler, eşiklerin küçük oynaması, toplama sırası.

## Yapılmadı

- İşleç (`a * b`): çarpmanın iki anlamı var (öğe öğe, matris); adı yazmak okuyana hangisi olduğunu söyler.
- `m[i, j]`: dilde çok boyutlu sıra yok; `al` ve `koy` yeter. Kendi döngüsünü yazan `dizi<ondalık>` ile yazar.
- Birimli matris (`Matris<N/m>`): sütunları ayrı birimli olabilir, ayrı tasarım ister.
- Seyrek matris, karmaşık sayı, genel özdeğer.
