# Sayı satırlarını denetleme

Bir ölçüm cihazı her satıra bir tam sayı yazıyor, ama bazı satırlar bozuk geliyor. Programınız standart girdiyi
dosya sonuna kadar satır satır okusun ve her satırı denetlesin.

Satırın başındaki ve sonundaki boşluk ve sekmeler yok sayılır; geriye kalan metne **satır metni** diyelim.
Geçerli bir tam sayı şöyle yazılır: isteğe bağlı bir `+` ya da `-` işareti, ardından en az bir rakam (`0`–`9`),
başka hiçbir şey yok. Ayrıca değer 64 bitlik işaretli tam sayı aralığında olmalıdır:
`-9223372036854775808` ile `9223372036854775807` arası (iki uç dahil).

**Çıktı:** Her girdi satırı için satır numarasıyla (1'den başlar) bir satır yazın:

- geçerli sayıysa `n: değer`. Değer sayının kendisidir: `+7` için `7`, `-0` için `0`, `007` için `7`.
- satır metni boşsa `n: boş satır`
- yazım kurala uymuyorsa `n: sayı değil "satır metni"`
- yazım kurala uyuyor ama değer aralığın dışındaysa `n: aralık dışında "satır metni"`

En sona `geçerli: k, toplam: t` satırını yazın: `k` geçerli satırların sayısı, `t` geçerli değerlerin toplamı.
Toplam ve satır satır biriken ara toplamlar her zaman aralığın içinde kalır. Girdi hiç satır içermiyorsa yalnız
`geçerli: 0, toplam: 0` yazılır. Program her girdide hatasız bitmelidir.

Örnek girdi:
```
42
  -17
abc

+8
12345678901234567890
```

Örnek çıktı:
```
1: 42
2: -17
3: sayı değil "abc"
4: boş satır
5: 8
6: aralık dışında "12345678901234567890"
geçerli: 3, toplam: 33
```
