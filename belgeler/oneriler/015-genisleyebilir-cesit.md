# Öneri 015 — Genişleyebilir çeşit

Durum: **uygulandı** (25.12.2026) · Dayanak: öneri 002 S-8 · 1.0 öncesi kırıcı karar #3'ün kalanı

**Sorun.** `eşle` bütün durumları ister. Bu, kendi kodunuzda en değerli denetimlerden biridir: yeni durum ekleyince unutulan yerler derlenmez. Ama kütüphanenin açık çeşidinde aynı
kural kullanıcıyı bağlar: `DosyaHatası`na `DiskDolu` eklemek, onu eksiksiz eşleyen her programı kırar. Hata çeşitleri doğal olarak büyür.

**Karar.** Büyüyecek çeşit adından sonra `genişler` diye işaretlenir:

```entobi
açık çeşit AğHatası genişler uygula HataTürü
    PortKullanımda(port: tam)
    Açılamadı(port: tam, açıklama: metin)
    …
```

- Çeşidin **kendi modülünde** hiçbir şey değişmez: `eşle` eksiksiz olmalıdır, unutulan durum hatadır.
- **Dışarıda** `eşle` ve çok kollu `yakala`, bugünkü durumların hepsini yazsa da `yoksa =>` kolu ister (T040). Yeni durum eklenince o program derlenmeyi ve anlamlı davranmayı sürdürür.
- Kurmak (`AğHatası.PortKullanımda(80)`), `==`, `dene`, `sarar` değişmez.
- `genişler` işaretini sonradan **eklemek** kırıcıdır, **kaldırmak** değildir. Şüphede işaretle başlanır.
- `açık` olmayan çeşitte anlamı yoktur (dışarıdan görünmez): U015, düzeltmesi siler.

**Hangi standart çeşitler?**

| Çeşit | İşaretli mi | Neden |
|---|---|---|
| `DosyaHatası` | evet | işletim sisteminin yeni durumları ayrılabilir (disk dolu, dizin değil…) |
| `web.AğHatası`, `zaman.TarihHatası` | evet | modüller büyüyecek (istemci, saat dilimi) |
| `SayıHatası`, `MetinHatası` | hayır | bir metin sayı değilse boştur, geçersizdir ya da taşar; dördüncü durum yok |
| `json.Değer`, `dosya.Tür` | hayır | JSON'un türleri sabittir; `Tür`ün `Diğer` durumu vardır |

**Neden `yoksa`yı uyarıyla bırakmıyoruz (Swift `@unknown default`)?** Swift, yeni durum eklenince `@unknown default` kolunda uyarı verir. Yararlıdır ama ikinci bir `yoksa` türü demektir.
Uyarı sonradan, kimseyi kırmadan eklenebilir (açık soru S-1).

**Açık soru.** S-1: yeni durum eklenince, bugünkü durumların hepsini yazmış dış `eşle`ye uyarı verilsin mi?

**Kabul.** Modül sınırının iki yanı, giriş modülünün çeşidi, genel çeşit, `yakala` kolları ve gereksiz işaret için testler; depodaki örnekler, görevler ve belgeler taşındı.
