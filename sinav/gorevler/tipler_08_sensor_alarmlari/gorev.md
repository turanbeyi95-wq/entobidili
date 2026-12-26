# Sensör alarmları

Bir sıcaklık sensörünün ölçümlerini, sonradan eklenebilen alarm kurallarıyla izleyen bir program yazın.

**Girdi:** Standart girdinin her satırı ya bir kural ya da bir ölçümdür; öğeler tek boşlukla ayrılır. Boş
satırlar atlanır. Girdi dosya sonunda biter.

İlk öğesi `kural` olan satır bir **kural** tanımlar:

| Satır | Kuralın adı | Alarm koşulu |
|---|---|---|
| `kural üst S` | `üst S` | ölçüm > S |
| `kural alt S` | `alt S` | ölçüm < S |
| `kural sıçrama E` | `sıçrama E` | ölçüm ile bu kuralın bir önceki gördüğü ölçüm arasındaki farkın mutlak değeri > E |
| `kural ortalama N S` | `ortalama N/S` | kural en az N ölçüm görmüşse: son N ölçümün (şimdiki dahil) ortalaması > S |

S ve E noktalı ondalık sayılardır, N 1 ya da daha büyük bir tam sayıdır. Kural adında S ve E ondalık
sayının en kısa yazımıyla, tam değerse `.0` eklenerek yazılır (`kural üst 30` → `üst 30.0`; `kural ortalama 3 25`
→ `ortalama 3/25.0`). Tür bu dördünden biri değilse, değer sayısı yanlışsa ya da bir değer uygun sayı değilse
kural geçersizdir: `hata: geçersiz kural: satır` yazılır (satır, baş ve son boşlukları atılmış haliyle).

Diğer her satır bir **ölçümdür**: noktalı ondalık bir sayı (eksi olabilir). Sayı değilse
`hata: geçersiz ölçüm 'satır'` yazılır; bu satır ölçüm sayılmaz.

**İşleyiş:** Geçerli ölçümler 1'den başlayarak numaralanır. Her ölçüm, o ana kadar tanımlanmış **bütün**
kurallara tanımlanma sırasıyla verilir (biri alarm verse de ötekiler de ölçümü görür). Bir kural yalnız
kendisinden sonra gelen ölçümleri görür: sıçrama kuralının gördüğü ilk ölçümde alarm olmaz; ortalama kuralı
N ölçüm görene kadar alarm vermez.

**Çıktı:** Her geçerli ölçüm için `#n V: adlar` — V ölçüm (en kısa ondalık yazımıyla: `24.0`, `-1.0`), adlar
alarm veren kuralların adları, tanımlanma sırasıyla, `, ` ile ayrılmış; hiçbir kural alarm vermezse `normal`.
Girdi bitince her kural için tanımlanma sırasıyla `ad: k alarm` (hiç kural yoksa tek satır `kural yok`), en
sonda `ölçüm: n, alarmlı: a` (a: en az bir alarmın çaldığı ölçüm sayısı).

Örnek girdi:
```
kural üst 30
kural sıçrama 5
22.5
24
31.5
kural ortalama 3 25
30.5
kural alt 0
kural hız 3
-1
abc
20
29
26.5
```

Örnek çıktı:
```
#1 22.5: normal
#2 24.0: normal
#3 31.5: üst 30.0, sıçrama 5.0
#4 30.5: üst 30.0
hata: geçersiz kural: kural hız 3
#5 -1.0: sıçrama 5.0, alt 0.0
hata: geçersiz ölçüm 'abc'
#6 20.0: sıçrama 5.0
#7 29.0: sıçrama 5.0
#8 26.5: ortalama 3/25.0
üst 30.0: 2 alarm
sıçrama 5.0: 4 alarm
ortalama 3/25.0: 1 alarm
alt 0.0: 1 alarm
ölçüm: 8, alarmlı: 6
```
