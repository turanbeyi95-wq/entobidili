# Sipariş durumu

Bir mağazanın siparişlerini durum makinesiyle izleyen bir program yazın.

**Durumlar** (bazıları bir değer taşır): `Bekliyor`, `Hazırlanıyor`, `Kargoda` (takip numarası, metin),
`Teslim` (teslim süresi gün olarak, tam sayı), `İptal` (iptal nedeni, metin). Teslim ve İptal **kapalı**
durumlardır; diğerleri açıktır. Yeni sipariş `Bekliyor` durumunda başlar.

**Girdi:** Standart girdinin her satırı bir komuttur; öğeler tek boşlukla ayrılır, öğe sayısı her zaman doğrudur.
Boş satırlar atlanır. Girdi dosya sonunda biter. Sipariş numaraları ve takip numaraları boşluk içermez.

| Komut | Geçerli olduğu durum | Yeni durum |
|---|---|---|
| `hazırla no` | Bekliyor | Hazırlanıyor |
| `kargola no takip` | Hazırlanıyor | Kargoda(takip) |
| `teslim no gün` | Kargoda | Teslim(gün) |
| `iptal no neden...` | Bekliyor, Hazırlanıyor | İptal(neden) |

İptal nedeni satırın geri kalanıdır, boşluk içerebilir; hiç yazılmamışsa neden `belirtilmedi` olur.
Ayrıca: `yeni no` yeni sipariş açar; `durum no` siparişin açıklamasını `no: açıklama` biçiminde yazar:

| Durum | Açıklama |
|---|---|
| Bekliyor | `onay bekliyor` |
| Hazırlanıyor | `hazırlanıyor` |
| Kargoda(t) | `kargoda, takip no t` |
| Teslim(g) | `g günde teslim edildi` |
| İptal(n) | `iptal edildi: n` |

Başarılı `yeni` ve geçiş komutları hiçbir şey yazmaz. **Hatalar** (sipariş değişmez), bu sırayla denetlenir:
1. Komut yukarıdakilerden biri değil: `hata: bilinmeyen komut 'komut'`
2. `yeni` ile var olan numara: `hata: no zaten var`; diğer komutlarda olmayan numara: `hata: no bulunamadı`
3. Geçiş komutu kapalı siparişe: `hata: no kapalı sipariş`
4. Geçiş, siparişin şu anki durumunda geçerli değil: `hata: no D durumunda, 'komut' yapılamaz` (D durumun adı:
   `Bekliyor`, `Hazırlanıyor`, `Kargoda`)

Girdi bitince her sipariş, açılış sırasıyla, kayıt biçiminde yazılır:
`Sipariş(no: "S1", durum: Teslim(3), değişiklik: 3)`. `değişiklik` başarılı geçişlerin sayısıdır. Durum
adıyla yazılır; değer taşıyorsa değer parantez içinde; metinler çift tırnak içinde: `Bekliyor`,
`Kargoda("TR-100")`, `Teslim(3)`, `İptal("stok yok")`. En sonda `açık: a, kapalı: k` satırı yazılır.

Örnek girdi:
```
yeni S1
yeni S2
yeni S1
hazırla S1
kargola S1 TR-100
iptal S1 müşteri vazgeçti
teslim S1 3
iptal S2 stok yok
hazırla S2
yeni S3
hazırla S3
teslim S3 2
durum S1
durum S3
durum S4
onayla S3
```

Örnek çıktı:
```
hata: S1 zaten var
hata: S1 Kargoda durumunda, 'iptal' yapılamaz
hata: S2 kapalı sipariş
hata: S3 Hazırlanıyor durumunda, 'teslim' yapılamaz
S1: 3 günde teslim edildi
S3: hazırlanıyor
hata: S4 bulunamadı
hata: bilinmeyen komut 'onayla'
Sipariş(no: "S1", durum: Teslim(3), değişiklik: 3)
Sipariş(no: "S2", durum: İptal("stok yok"), değişiklik: 1)
Sipariş(no: "S3", durum: Hazırlanıyor, değişiklik: 1)
açık: 1, kapalı: 2
```
