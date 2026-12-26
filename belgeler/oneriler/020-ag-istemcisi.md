# Öneri 020 — Ağ istemcisi: `standart/bağlantı`, `standart/istek`

Durum: **uygulandı** (26.12.2026) · Dayanak: kütüphane sırası 5 (TASARIM), K2, K15, öneri 006 (tek sahipli değer), 018 (şifreleme) · Hakem: Python `socket`, `http.server`, `openssl`, `curl`

## Sorun

Entobi programı başka bilgisayarla konuşamıyor: web sunucusu yalnız bu bilgisayara açıktır, dışarı istek yoktur. Hava durumu almak, bir servise veri göndermek, dosya indirmek yapılamaz.

## Karar

Üç kat vardır; her biri bir öncekini kullanır ve tek başına da işe yarar.

```
kullan standart/bağlantı            // 1. kat: iki bilgisayar arasında bayt akışı
değişken b = dene bağlantı.bağlan("ornek.com", 80)
dene b.yaz("merhaba\n".baytlar())
değişken satır = dene b.oku(değiştir tampon)      // kapsamdan çıkınca bağlantı kendiliğinden kapanır

kullan standart/istek               // 3. kat: HTTP
değişken y = dene istek.al("https://ornek.com/veri.json")
yaz(y.durum, dene y.metni())
```

### `standart/bağlantı`

| Ad | Verdiği |
|---|---|
| `bağlan(ad, kapı, süre = 10_000)` | `Bağlantı`: `kopyasız yapı`, kapsamdan çıkınca kapanır |
| `b.oku(değiştir tampon)` | okunan bayt; karşı taraf bitirdiyse 0 |
| `b.yaz(veri)` | hepsini yazar |
| `b.yazmayıBitir()` | karşı tarafa "gönderecek verim kalmadı" der; okuma sürer |
| `b.süreVer(ms)` | bir okumanın veri gelene dek, bir yazmanın (her 64 KB için) gidene dek en çok süresi |
| `adresler(ad)` | adın sayısal adresleri (`["93.184.216.34", "2606:…"]`) |

1. **Her bekleyişin sınırı vardır.** Yanıt vermeyen karşı taraf programı sonsuza dek durduramaz; süre dolunca `SüreDoldu`.
2. **Ad çözme Entobi'dedir:** `/etc/hosts`, sonra `/etc/resolv.conf`taki sunuculara UDP sorgusu (yanıt kesilmişse TCP). Sorgu numarası ve kapısı tahmin edilemez (`standart/şifre`), yanıtın numarası ve sorusu denetlenir.
   Adın bütün adresleri sırayla denenir.
3. Yerleşik kat yalnız dört iştir (bağlan, oku, yaz, kapat) ve programa kapalıdır; açık dosyalardaki düzenin aynısı.
4. Hata: `çeşit BağlantıHatası genişler`: `AdBulunamadı(ad)`, `Bağlanılamadı(adres, açıklama)`, `SüreDoldu(yer)`, `Koptu(açıklama)`.

### `standart/istek`

| Ad | Verdiği |
|---|---|
| `al(adres, başlıklar = [:])` | GET |
| `gönder(adres, gövde, türü, başlıklar = [:])` | POST |
| `yap(İstek(…))` | yöntem, başlık, gövde, süre, sınırlar elle |
| `Yanıt` | `durum`, `başlıklar` (küçük harf ad), `gövde: dizi<bayt>`, `metni()` |

1. **Durum kodu hata değildir:** 404 da bir yanıttır, `y.durum`a bakılır. Hata yalnız yanıt alınamayınca olur (`İstekHatası genişler`).
2. **Yönlendirme** en çok 5 kez izlenir. Başka siteye geçerken `Authorization` ve `Cookie` taşınmaz; `https`ten `http`ye inilmez.
3. **`enÇok`** gövdenin üst sınırıdır (varsayılan 100 MB); aşılırsa hata. gzip yanıt kendiliğinden açılır, sınır açılmış boya uygulanır.
4. Başlık adında ya da değerinde satır sonu paniktir: kullanıcıdan gelen metin isteğe başka başlık sokamaz.
5. Yanıtın boyu belirsiz ya da çelişkiliyse (`Content-Length` ile `Transfer-Encoding` birlikte, iki farklı boy) yanıt reddedilir (RFC 9112 §6.3).
6. Her istek ayrı bağlantıdır; bağlantıyı yeniden kullanma, çerez, vekil sunucu ve HTTP/2 yoktur.

### Güvenli bağlantı (TLS 1.3)

`bağlantı.güvenliBağlan(ad, 443)` aynı yöntemleri taşıyan değer verir. Yalnız TLS 1.3 (RFC 8446); X25519, ChaCha20-Poly1305 ve AES-128-GCM; sertifika zinciri işletim sisteminin kök listesine karşı, tarih ve adıyla
denetlenir. **Denetimi kapatan ayar yoktur.** Eski sunucuya (yalnız TLS 1.2) bağlanılamaz, hata bunu açıkça söyler.

## Adımlar

1. `standart/bağlantı` (düz) ve `http://` istekleri.
2. Yapı taşları: X25519, HKDF, AES-GCM, RSA ve P-256/P-384 imza doğrulama, sertifika okuma. Her biri RFC değerleri ve `cryptography` ile rastgele karşılaştırma.
3. TLS 1.3 ve `https://`. `openssl s_server` ile sınanır; bozulan her kayıtta bağlantı kesilmelidir.

## Kabul (adım 1)

- Python sunucusuna karşı rastgele istek ve yanıtlar (parçalı gövde, bozuk başlık, yarıda kesilen, geç gelen, küçük parçalarla gelen): sanal makine = yerel = Python modeli.
- Ad çözme, bozuk ve sahte yanıt veren bir sınama sunucusuna karşı; çökme ve sonsuz bekleme yok.
- Bilinçli hataların en az %90'ı yakalanır.

## Dışarıda bırakılanlar

Dışarıya açık sunucu (dinleme): ayrı öneri; saldırı yüzeyi istemcininkinden büyüktür. UDP'nin programa açılması, HTTP/2, vekil sunucu.

Güvenli bağlantıda: TLS 1.2 ve öncesi, istemci sertifikası, oturumu sürdürme ve 0-RTT, ALPN, iptal listesi (OCSP, CRL), sertifika saydamlığı. İptal edilmiş ama süresi dolmamış sertifika bu yüzden anlaşılmaz; belgelerde yazılıdır.

## Uygulama (adım 2 ve 3)

- Yapı taşları `standart/ic/` altındadır (`aes`, `x25519`, `imza`, `kilit`, `sertifika`, `tls`). Program bunları kullanamaz (`kullan standart/iç/tls` "modülü yok" der): yanlış kullanılması kolay parçalar açık yüzeye çıkmaz, içleri serbestçe
  değişebilir. `özet`e `sha384` eklendi; o açıktır.
- `iç/tls` ağı bilmeyen bir durum makinesidir: baytlar girer, baytlar çıkar. Bu sayede kayda alınmış bağlantılar `cargo test`te ağsız yinelenir ve kural bozan sunucu bayt düzeyinde kurulabilir.
- `Bağlantı` tek tiptir; `bağlan` ve `güvenliBağlan` aynı yöntemleri taşıyan aynı yapıyı verir. Yeni hata durumu: `GüvenliDeğil(adres, açıklama)`.
- **Zamanlama:** AES tablosuz (bit dilimli), X25519 gizli değere göre dallanmaz. İmza doğrulama yalnız açık değerlerle çalıştığı için bu koşul orada aranmaz.
- **Kısaltma saldırısı:** bitiş bildirimi (`close_notify`) gelmeden kopan bağlantı veri sonu değil hatadır.
- **Sertifika:** ad yalnız SAN'dan okunur, yıldız yalnız en sol parçada ve en az üç parçalı adda; bilinmeyen zorunlu ek, sürüm 3 olmayan sertifika, sunucuya verilmemiş anahtar kullanımı reddedilir. Bir denetimde en çok 24 imza doğrulanır:
  düşman sunucu bin sertifikalı bir zincirle programı oyalayamaz.
- Ölçüm (yerel): el sıkışma dahil gerçek sitelerden yanıt 220–410 ms; X25519 1,1 ms, imza doğrulama 2–17 ms, AES-128-GCM ~9 MB/sn.

## Sınama

| Parça | Hakem | Sonuç |
|---|---|---|
| yapı taşları | Python `cryptography`, model | 2.800 vaka, 0 fark |
| sertifika | model ve `openssl verify`; bilgisayarın 113 kökü | 600 zincir, 0 fark |
| TLS | OpenSSL sunucusu; 62 türlü kural bozan sunucu | 2.800 vaka: geçerlilerin hepsi kuruldu, her kusur beklenen nedenle reddedildi |
| `istek` | Python modeli, üçte biri `https` | 1.800 istek, 0 fark |
| gerçek siteler | sekiz site, sanal makine ve yerel | hepsi 200 |

| oyalama | programa 1 saniye tanınan 11 saldırı, iki yolda | hepsi 1,8 saniyenin altında bitti |

**Sınamanın gücü (26.12.2026, `bilincli_hata.py`):** 300 bilinçli hatanın 262'si ilk koşuda yakalandı. Kaçanlardan 14'ü gerçek boşluktu; sınama güçlendirildi, hepsi artık yakalanıyor
(bozuk yazımı yeniden imzalanmış sertifika, r = s = 0 olan imza, yalnız kapısı değişen yönlendirmede giriş bilgisi, bozuk durum satırı). Kalanı tek tek okundu: davranışı değiştirmiyorlar (yazılıp ezilen baytlar, sınırın içindeki elde, fazladan boş tur).

**Güvenlik denetimi (26.12.2026, kodu yazmayan bir yapay zekâ denetçisi; bağımsız inceleme yerine geçmez):** sahte kimlik, imza sahteciliği, veri değiştirme ya da çökme yolu bulunmadı. Bulunan dört kusur düzeltildi:

1. Binlerce adlı sertifika ile binlerce ad kısıtlı veren, imzaya sıra gelmeden işlemciyi 20 saniye kilitliyordu → bir denetimde en çok 250.000 karşılaştırma, sertifikada en çok 100 ek.
2. Boş ya da damla damla gelen şifreli kayıt okumayı süresiz uzatıyordu → süre, programa veri çıkana dek geçenin tamamıdır. Aynı kural yazmada da geçerlidir.
3. Süresi dolan yazmadan sonra bağlantı sağlam görünüyordu → yarıda kalan yazmanın ardına yazılamaz.
4. Yönlendirme adresindeki 20.000 harflik ad 1,7 saniye iş yaptırıyordu → 63 harften uzun parça çevrilmeden reddedilir.


Kaynaklar: RFC 1035 ve 5452 (ad çözme), RFC 9110 ve 9112 (HTTP), RFC 8446 (TLS 1.3), RFC 5280 ve 9525 (sertifika), RFC 3986 (adres).
