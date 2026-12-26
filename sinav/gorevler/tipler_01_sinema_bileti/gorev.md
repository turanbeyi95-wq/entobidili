# Sinema bileti

Bir sinemanın gişe kayıtlarından bilet fiyatlarını hesaplayın.

**Girdi:** Standart girdinin her satırında bir izleyici vardır: `ad yaş gün`, tek boşlukla ayrılmış. Ad boşluk
içermez; yaş bir tam sayıdır (eksi ya da çok büyük olabilir); gün, haftanın bir günüdür. Boş satırlar atlanır.
Girdi dosya sonunda biter.

**Yaş grubu ve tam fiyat** (sınırlar dahil):

| Yaş | Grup | Tam fiyat |
|---|---|---|
| 0–6 | `bebek` | 0 TL |
| 7–17 | `çocuk` | 60 TL |
| 18–64 | `tam` | 100 TL |
| 65–120 | `emekli` | 50 TL |

Bu aralıkların dışındaki yaş geçersizdir.

**Güne göre fiyat:**
- pazartesi, çarşamba, perşembe, cuma: tam fiyat;
- salı (halk günü): tam fiyatın yarısı;
- cumartesi, pazar (hafta sonu): tam fiyat + 20 TL; ancak bebek her gün ücretsizdir (0 TL).

Gün adı büyük/küçük harf ayrımı yapılmadan, **Türkçe kurallarla** tanınır: `SALI`, `Salı` ve `salı` aynı
gündür (`I`'nın küçüğü `ı`, `İ`'nin küçüğü `i`'dir). Bu yedi günden birinin Türkçe yazımı olmayan her şey
(örneğin `sali`, `Persembe`) geçersiz gündür.

**Çıktı:** Her izleyici için, girdideki sırayla bir satır: `ad: grup, gün, fiyat TL`; buradaki gün küçük harfle
yazılır. Yaş geçersizse `ad: geçersiz yaş`, yaş geçerli ama gün geçersizse `ad: geçersiz gün`. Bunlardan sonra
iki özet satırı:
- `toplam: T TL, N bilet` (N: geçerli bilet sayısı, ücretsiz biletler dahil);
- `bebek: a, çocuk: b, tam: c, emekli: d` (her gruptaki geçerli bilet sayısı).

Örnek girdi:
```
Ayşe 34 Salı
Can 5 Pazar
Elif 15 CUMARTESİ
Mert 70 çarşamba
Deniz 200 Cuma
Selin 40 sali
```

Örnek çıktı:
```
Ayşe: tam, salı, 50 TL
Can: bebek, pazar, 0 TL
Elif: çocuk, cumartesi, 80 TL
Mert: emekli, çarşamba, 50 TL
Deniz: geçersiz yaş
Selin: geçersiz gün
toplam: 180 TL, 4 bilet
bebek: 1, çocuk: 1, tam: 1, emekli: 1
```
