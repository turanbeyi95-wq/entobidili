# Katmanlı hata zinciriyle ayar dosyası

Bir sunucunun ayar dosyasını çözen kütüphaneyi `moduller/ayar.ent` dosyasına yazın. Ana program (`ana.ent`) aşağıda;
onu siz yazmayacaksınız. Yalnız `moduller/ayar.ent` dosyasını yazın.

**Dışa açılacaklar** (adlar, alan sıraları ve mesajlar kesin; her hata tipi `HataTürü` uygular):

- `Ayar` yapısı, açık alanlar: `ad: metin`, `port: tam`, `işçi: tam` (varsayılan 4), `kip: metin` (varsayılan `geliştirme`).
- `DeğerHatası` yapısı, açık alanlar: `satır: tam`, `alan: metin`, `açıklama: metin`; mesajı
  `3. satır: 'port' tam sayı olmalı` (satır, alan, açıklama).
- `SatırHatası` çeşidi: `sarar Değer(hata: DeğerHatası)`, mesajı `geçersiz değer`; `Biçim(satır: tam)`, mesajı
  `4. satır: '=' yok`; `Bilinmeyen(satır: tam, alan: metin)`, mesajı `2. satır: bilinmeyen alan 'renk'`;
  `Tekrar(satır: tam, alan: metin)`, mesajı `5. satır: 'ad' daha önce yazılmış`.
- `AyarHatası` çeşidi: `sarar Satır(hata: SatırHatası)`, mesajı `ayar dosyası hatalı`; `Eksik(alan: metin)`, mesajı
  `zorunlu alan eksik: port`.
- `çözümle(satırlar: dizi<metin>) -> Ayar fırlatır AyarHatası`

**Çözümleme kuralları.** Satırlar 1'den numaralanır (boş ve yorum satırları da sayılır); ilk hatada durulur.

1. Satırın baş ve sonundaki boşluklar atılır. Boş kalan ya da `#` ile başlayan satır atlanır (satır içi yorum yoktur).
2. Satırda `=` yoksa ya da ilk `=`'in solu boşsa: `Biçim`. Alan adı ilk `=`'in solu, değer sağıdır; ikisinin de baş
   ve sondaki boşlukları atılır (değer `=` içerebilir).
3. Alan `ad`, `port`, `işçi`, `kip`ten biri değilse (harfi harfine): `Bilinmeyen`. Daha önce yazıldıysa: `Tekrar`.
4. Değer denetimi, hatası `DeğerHatası` (önce `SatırHatası.Değer`, o da `AyarHatası.Satır` içine sarılır):
   - `ad` boşsa açıklama `boş olamaz`.
   - `port` 1–65535, `işçi` 1–64 arası tam sayı olmalı. Yazımı tam sayı değilse (isteğe bağlı `+`/`-` ve rakamlar)
     `tam sayı olmalı`; aralık dışındaysa (64 bite sığmayanlar dahil) `1-65535 aralığında olmalı` (işçide `1-64`).
   - `kip`, Türkçe kurallarla büyük/küçük harf ayrımı yapılmadan `geliştirme` ya da `üretim` olmalı; küçük harfe
     çevrilip saklanır. Değilse `'geliştirme' ya da 'üretim' olmalı`.
5. Bütün satırlardan sonra önce `ad`, sonra `port` hiç yazılmadıysa: `Eksik`.

Ana program:

```entobi
kullan "moduller/ayar"

fonksiyon yükle(satırlar: dizi<metin>) -> ayar.Ayar fırlatır Hata
    döndür dene ayar.çözümle(satırlar)
son

fonksiyon ipucu(h: Hata) -> metin?
    eşle h
        ayar.AyarHatası.Eksik(alan) => döndür "'{alan} = ...' satırını ekleyin"
        ayar.AyarHatası.Satır(s) =>
            eşle s
                ayar.SatırHatası.Değer(d) => döndür "{d.satır}. satırdaki '{d.alan}' değerini düzeltin: {d.açıklama}"
                ayar.SatırHatası.Biçim(n) => döndür "{n}. satırı 'alan = değer' biçiminde yazın"
                ayar.SatırHatası.Bilinmeyen(n, a) => döndür "{n}. satırdaki '{a}' alanını silin"
                ayar.SatırHatası.Tekrar(n, a) => döndür "{n}. satırdaki ikinci '{a}' satırını silin"
            son
        yoksa => döndür yok
    son
son

değişken satırlar: dizi<metin> = []
döngü
    değişken s = oku()
    eğer s == yok ise
        dur
    son
    satırlar.ekle(s)
son

eşle yükle(satırlar)
    Tamam(a) => yaz("ad={a.ad} port={a.port} işçi={a.işçi} kip={a.kip}")
    Hatalı(h) =>
        yaz("hata: " + h.mesaj())
        değişken n = h.neden()
        döngü n != yok iken
            yaz("  neden: " + n.mesaj())
            n = n.neden()
        son
        yaz("ipucu: " + (ipucu(h) ?? "-"))
son
```

Örnek girdi 1:
```
# vitrin sunucusu
ad = vitrin
port = 8080

kip = ÜRETİM
```
Örnek çıktı 1:
```
ad=vitrin port=8080 işçi=4 kip=üretim
```
Örnek girdi 2:
```
ad = vitrin
işçi = 8
port = 80a
```
Örnek çıktı 2:
```
hata: ayar dosyası hatalı
  neden: geçersiz değer
  neden: 3. satır: 'port' tam sayı olmalı
ipucu: 3. satırdaki 'port' değerini düzeltin: tam sayı olmalı
```
