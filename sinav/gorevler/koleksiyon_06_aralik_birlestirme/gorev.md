# Etiketli aralıkları birleştirme

Her biri bir etiket taşıyan tam sayı aralıkları veriliyor. `[a, b]` aralığı a'dan b'ye (ikisi dahil) bütün tam
sayıları kapsar. Ortak en az bir tam sayısı olan iki aralık aynı gruba girer; gruplama zincirleme işler
(A ile B, B ile C kesişiyorsa üçü bir gruptur). Ortak sayısı olmayan bitişik aralıklar (`[1, 3]` ile `[4, 6]`)
ayrı gruplardır; uçta değenler (`[1, 3]` ile `[3, 5]`) kesişir.

**Girdi:** Her satırda `etiket a b` vardır. Etiket boşluk içermez ve yalnız küçük harflerden (Türk alfabesi)
oluşur. `a` ve `b` tam sayıdır (eksi olabilir, mutlak değeri en çok 10¹²); `a > b` yazılmışsa aralık `[b, a]`'dır.
Aynı etiket birden çok satırda geçebilir. En çok 10 000 satır vardır; boş satırlar atlanır. Girdi dosya sonunda
biter, hiç aralık olmayabilir.

**Dizilme:** Aralıklar başlangıca göre, başlangıç eşitse bitişe göre (küçükten büyüğe), ikisi de eşitse etikete
göre **Türk alfabesi** sırasıyla (`a b c ç d e f g ğ h ı i j k l m n o ö p r s ş t u ü v y z`; bir etiket, kendisiyle
başlayan daha uzun etiketten önce gelir) dizilir.

**Çıktı:** Her grup için, gruplar başlangıçlarına göre küçükten büyüğe, ayrı bir satıra
`[baş, bitiş] uzunluk L: etiket1, etiket2, ...` yazın. `baş` ve `bitiş` grubun kapsadığı en küçük ve en büyük
sayıdır, `L = bitiş - baş + 1`. Etiketler, gruptaki her aralık için bir kez (aynı etiket birden çok kez geçebilir)
yukarıdaki dizilme sırasıyla, virgül ve bir boşlukla ayrılarak yazılır. Son satıra `toplam: G grup, N nokta`
yazın (G: grup sayısı, N: grupların L değerlerinin toplamı).

Örnek girdi:
```
kırmızı 1 5
mavi 4 8
yeşil 10 12
sarı 12 10
mor 20 20
ak 6 7
```

Örnek çıktı:
```
[1, 8] uzunluk 8: kırmızı, mavi, ak
[10, 12] uzunluk 3: sarı, yeşil
[20, 20] uzunluk 1: mor
toplam: 3 grup, 12 nokta
```
