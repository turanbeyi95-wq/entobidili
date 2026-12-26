# Öneri 018 — Özet ve şifreleme: `standart/özet`, `standart/şifre`

Durum: **adım 1 ve 2 uygulandı** (26.12.2026); adım 3 ağ istemcisinin önerisinde · Dayanak: kütüphane sırası 3 (TASARIM), K2, K15 · Hakem: Python `hashlib`, `hmac`, `cryptography` (OpenSSL), RFC sınama değerleri

## Sorun

Dosya yarım mı indi, iki dosya aynı mı, parola nasıl saklanır, veri nasıl yalnız anahtarı bilene açılır: bunların hiçbiri bugün Entobi ile yapılamıyor. Sıradaki iki iş de bunu
bekliyor: sıkıştırma (CRC-32) ve ağ istemcisi (güvenli bağlantı).

Bu alanda yanlış kullanım, yanlış uygulamadan sık görülür: parolayı düz SHA-256 ile saklamak, aynı tek kullanımlık sayıyla iki kez şifrelemek, imzayı `==` ile karşılaştırmak. Bu yüzden
modülün ölçütü "her algoritma var" değil, **en kısa yazılan kullanım doğru kullanımdır**.

## Karar

### Adım 1 — `standart/özet`

```
kullan standart/özet

yaz(özet.onaltılı(özet.sha256("merhaba".baytlar())))

değişken s = özet.yeniSha256()              // parça parça: büyük dosya
s.ekle(parça)
yaz(özet.onaltılı(s.sonuç()))
```

| Ad | Verdiği |
|---|---|
| `sha256(veri)`, `sha384(veri)`, `sha512(veri)` | 32, 48 ve 64 bayt (`sha384` öneri 020 ile eklendi) |
| `yeniSha256()`, `yeniSha512()`: `ekle(veri)`, `sonuç()` | aynısı, parça parça; `sonuç` durumu değiştirmez, eklemeye devam edilebilir |
| `imza256(anahtar, veri)`, `imza512(anahtar, veri)` | HMAC: verinin anahtarı bilen birinden geldiğinin kanıtı |
| `crc32(veri, önceki = 0)` | bozulma denetimi (zip, png); güvenlik için değildir |
| `aynıMı(a, b)` | süresi içeriğe bağlı olmayan karşılaştırma |
| `onaltılı(veri)`, `onaltılıOku(m)` | `"ff00"` ↔ baytlar |
| `taban64(veri, adres = yanlış)`, `taban64Oku(m, adres = yanlış)` | base64 ↔ baytlar; `adres: doğru`: adreste geçebilen, dolgusuz yazım |

1. Girdi `dilim<bayt>`, sonuç `dizi<bayt>`tır. Metin için `.baytlar()` yazılır: hangi baytların özetlendiği görünür kalır.
2. MD5 ve SHA-1 **yoktur**: çakışmaları üretilebiliyor, yeni bir programda yerleri yok.
3. Okuma, yazmanın tam tersidir: `taban64Oku(m, adres)` ancak `taban64(b, adres) == m` olan bir `b` varsa onu verir; başka alfabe, eksik ya da fazla dolgu, satır sonu ve sıfır olmayan
   artık bitler hatadır (`YazımHatası`: `sıra`, `açıklama`). İki farklı metnin aynı baytlara açılması imza denetimini delebilir. Onaltılıda tek esneme büyük harftir (`"FF"`).
4. `Sha256` bir değerdir: `değişken b = a.kopya()` ortak başlangıçtan iki ayrı özet sürdürür.

### Adım 2 — `standart/şifre`

```
kullan standart/şifre

değişken kayıt = şifre.parolaKaydı("gizli")            // $argon2id$v=19$m=19456,t=2,p=1$…$…
eğer şifre.parolaDoğruMu("gizli", kayıt) ise …

değişken anahtar = şifre.yeniAnahtar()
değişken kutu = şifre.kilitle(anahtar, veri)
değişken açık = dene şifre.aç(anahtar, kutu)           // değiştirilmişse ŞifreHatası
```

1. **`rastgeleBaytlar(n)`** işletim sisteminden gelir (`getrandom`). `rastgele` oyun ve örnekleme içindir, tahmin edilebilir; belgede ayrılır. Tek yeni yerleşik budur, yalnız bu modülden çağrılır.
2. **Parola: Argon2id**, 19 MB bellek, 2 tur, 1 kol (OWASP'ın en düşük ayarı); tuz kendiliğinden rastgeledir. Kayıt ortak yazımdadır, ayarını içinde taşır: ayar büyütülünce eski kayıtlar
   açılmaya devam eder, başka dillerin kayıtları da doğrulanır. Kayıttaki ayara üst sınır konur (kötü kayıt belleği tüketmesin).
3. **Kilitleme: XChaCha20-Poly1305.** Tek kullanımlık sayı 24 bayttır, her çağrıda rastgele üretilip kutunun başına yazılır: kullanıcı onu ne görür ne yanlış kullanır. AES değil, çünkü
   donanım komutu olmadan yazılan AES'in süresi anahtarı sızdırabilir; ChaCha yalnız toplama, döndürme ve XOR'dur. XChaCha'nın belgesi RFC olmadı (taslak süresi doldu), ama
   yapı taşları RFC 8439'dur ve biçim yaygın kütüphanelerde aynıdır.
4. Bozuk kutu, yanlış anahtar ve kısa kutu **aynı** hatayı verir; açılan veri doğrulanmadan verilmez.

### Adım 3 — ağ istemcisiyle birlikte

X25519, HKDF, imza doğrulama ve sertifika: güvenli bağlantının parçası, onun önerisinde tasarlanır.

## Bilinen sınırlar

- Süre sızıntısı: `aynıMı`, ChaCha20 ve Poly1305 gizli değere göre dallanmaz, gizli değerle dizi gezmez. Derleyici bunu **güvence altına almaz**; Argon2id'nin ikinci yarısı tanımı gereği veriye bağlı gezer.
- Anahtar bellekten silinmez (değer kopyaları denetlenemez).
- Sanal makinede yavaştır; bu modülün hız ölçütü yerel derlemedir.
- Bağımsız güvenlik incelemesinden geçmedi. Kılavuz bunu açıkça söyler.

## Kabul

- Her uzunlukta (0–300 bayt ve blok sınırları) ve rastgele parçalanmış girdide Python ile aynı sonuç, sanal makine = yerel; RFC sınama değerleri testte.
- Rastgele bozulan base64, onaltılı, kayıt ve kutu çökertmez; bozulmuş hiçbir kutu açılmaz.
- Bilinçli hataların en az %90'ı yakalanır.
- Yerelde SHA-256 en az 80 MB/sn, parola denetimi 1 saniyenin altında.

**Sonuç (26.12.2026).** `özet`: 45 bin rastgele vakada, `şifre`: 7500 vakada (kutu ve parola kaydı, iki yönde) Python ile fark yok; sanal makine = yerel = tarayıcı. İmzanın yalnız 2⁻¹²⁸
olasılıkla uğranan son sınırı için girdiler hesaplanarak üretildi. Bilinçli hatalar: `özet` 70'te 62 (kalan 8'i davranışı değiştirmiyor), `şifre` 90'da 84 (5'i değiştirmiyor, 1'i için sınama
genişletildi). Yerelde SHA-256 81, SHA-512 131, CRC-32 245, kilitleme 52 MB/sn; parola denetimi 0,22 sn (sanal makinede 2,6 sn). Yazarken bulunanlar: dolgulu parola kaydı kabul ediliyordu;
yerel derleyicinin bit işlemleri yavaştı (SHA-256 20 → 81 MB/sn).

Kaynaklar: FIPS 180-4 (SHA-2), RFC 2104 (HMAC), RFC 4648 (base64), RFC 8439 (ChaCha20-Poly1305), RFC 9106 (Argon2), XChaCha taslağı (https://datatracker.ietf.org/doc/draft-irtf-cfrg-xchacha/),
OWASP parola saklama sayfası (https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html).
