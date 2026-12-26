# Kütüphane gecikme raporu

Standart girdinin tamamı tek bir JSON belgesidir (birden çok satıra yayılabilir). Girdi geçerli JSON değilse
(standart JSON; örneğin sondaki virgül geçersizdir) yalnız `geçersiz JSON` yazın.

Geçerli girdi her zaman şu alanları olan bir nesnedir: `"bugün"` (rapor tarihi, metin), `"günlükCeza"` (0 ya da daha
büyük bir sayı) ve `"ödünçler"` (dizi). Başka alanlar yok sayılır. `"bugün"` geçerli bir tarih metni değilse yalnız
`geçersiz girdi` yazın.

**Tarih metni:** `yyyy-aa-gg` (tireyle) ya da `gg.aa.yyyy` (noktayla); parçalarda baştaki sıfır yazılmayabilir.
Üç tam sayı parçaya bölünmüyorsa (tire varsa tireyle, yoksa noktayla bölünür) neden `tarih biçimi`; parçalar sayı
ama takvimde öyle bir gün yoksa (ay 1–12 dışında, gün 1'den küçük ya da ayın gün sayısından büyük) `olmayan tarih`.

**Ödünç kaydı** (dizideki sırası `i`, 1'den): `"üye"`, `"kitap"`, `"alış"` metin; `"süre"` değeri tam olan ve en az
1 olan bir sayı (gün; `14.0` olur, `"14"` ve `true` olmaz); `"iade"` bir tarih metni ya da `null` ya da hiç yok
(iade edilmemiş). Denetim sırası, ilk hata kaydın nedenidir:

1. Kayıt nesne değilse ya da alanlardan biri eksik veya tipi yanlışsa: `eksik ya da hatalı alan`
2. `"alış"`, sonra `"iade"` tarihi geçersizse: `tarih biçimi` ya da `olmayan tarih`
3. İade günü alış gününden önceyse: `iade alıştan önce`

Hatalı kayıt rapora `- i. kayıt: <neden>` olarak, girdideki sırayla yazılır.

**Gecikme:** son gün = alış günü + süre gün. Kitap iade edildiyse gecikme = iade günü − son gün, edilmediyse bugün −
son gün (takvim günü). Gecikme 1 ya da daha çoksa kayıt gecikmiştir; ceza = gecikme × günlük ceza.

**Çıktı:**
```
Rapor tarihi: <gg.aa.yyyy> <gün adı>
Geciken kayıt: <sayı>
- <üye> / <kitap>: <gecikme> gün (son gün <gg.aa.yyyy>), <iade bilgisi>, ceza <tutar> TL
Toplam ceza: <tutar> TL
Hatalı kayıt: <sayı>
- <i>. kayıt: <neden>
```
- İade bilgisi `iade <gg.aa.yyyy>` ya da `iade edilmedi`. Gün ve ay iki basamaklıdır. Gün adları: Pazartesi, Salı,
  Çarşamba, Perşembe, Cuma, Cumartesi, Pazar.
- Tutar Türkçe yazılır: binlik ayracı nokta, ondalık ayracı virgül, her zaman iki ondalık basamak (`17.467,50`,
  `0,00`).
- Gecikenler gecikmesi büyükten küçüğe; eşitse üye adına, o da eşitse kitap adına göre Türk alfabesi sırasıyla
  (a b c ç d e f g ğ h ı i j k l m n o ö p r s ş t u ü v y z) dizilir. Büyük ve küçük harf aynı harf sayılır; iki
  ad yalnız harflerin büyüklüğüyle ayrılıyorsa küçük harfli olan önce gelir. Boşluk harflerden önce gelir; bir ad
  ötekinin başıysa kısa olan önce gelir.

Örnek girdi:
```
{
  "bugün": "2026-11-01",
  "günlükCeza": 2.5,
  "ödünçler": [
    {"üye": "Ayşe", "kitap": "Saatleri Ayarlama Enstitüsü", "alış": "2026-10-01", "süre": 14, "iade": "2026-10-20"},
    {"üye": "Can", "kitap": "Tutunamayanlar", "alış": "05.10.2026", "süre": 21, "iade": null},
    {"üye": "Deniz", "kitap": "Kürk Mantolu Madonna", "alış": "2026-10-20", "süre": 14},
    {"üye": "Ece", "kitap": "İnce Memed", "alış": "2026-09-31", "süre": 7},
    {"üye": "Fikret", "kitap": "Puslu Kıtalar Atlası", "süre": 7}
  ]
}
```

Örnek çıktı:
```
Rapor tarihi: 01.11.2026 Pazar
Geciken kayıt: 2
- Can / Tutunamayanlar: 6 gün (son gün 26.10.2026), iade edilmedi, ceza 15,00 TL
- Ayşe / Saatleri Ayarlama Enstitüsü: 5 gün (son gün 15.10.2026), iade 20.10.2026, ceza 12,50 TL
Toplam ceza: 27,50 TL
Hatalı kayıt: 2
- 4. kayıt: olmayan tarih
- 5. kayıt: eksik ya da hatalı alan
```
