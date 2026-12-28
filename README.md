# Entobi

**Tamamen Türkçe, statik tipli, hızlı bir programlama dili.** Rust ile sıfırdan yazıldı; dış bağımlılığı yok.

```entobi
fonksiyon faktöriyel(n: tam) -> tam
    eğer n <= 1 ise
        döndür 1
    son
    döndür n * faktöriyel(n - 1)
son

değişken meyveler = ["elma", "armut", "çilek"]
her meyve meyveler içinde
    yaz("{meyve.büyükHarf()}: {meyve.uzunluk()} harf")
son
yaz("10! = {faktöriyel(10)}")
```

## Öne çıkanlar

- **Türkçe her yerde**: anahtar kelimeler, hata mesajları, kütüphane. `i → İ`, `ı → I` doğru; sıralama Türk alfabesine göre.
- **Anlaşılır hatalar**: hatanın yeri, açıklaması ve önerisi gösterilir. `eger` yazınca `eğer`, `print` yazınca `yaz(...)` önerilir.
- **Güvenli**: statik tipler, `yok` güvenliği (`T?`), eksik `eşle` durumu ve eksik `döndür` derleme hatası;
  taşma ve sıfıra bölme sessizce yanlış sonuç vermez.
- **Hızlı**: yazmaç tabanlı sanal makine, tipe özel komutlar, kendi çöp toplayıcısı. Ölçümlerde
  CPython 3.14'ten 1,3–17 kat, Lua 5.5'ten çoğunlukla daha hızlı (bkz. `belgeler/TASARIM.md`).
  `entobi derle` işlemci koduna çevirir: sanal makineden 1,5–12 kat hızlı, birkaç KB'lık, kütüphane istemeyen tek dosya.
- **Rahat**: tip çıkarımı, metin içi ifade (`"Merhaba {ad}"`), yapılar, çeşitler + `eşle`, arayüzler,
  genel tipler (`Yığın<T>`), kapanışlar, varsayılan parametreler, güvenli zincirleme (`m?.adres?.şehir`),
  `kullan` ile çok dosya, etkileşimli kabuk.
- **Kütüphanesi kendisinin**: JSON, CSV, tarih, dosya, desen (düzenli ifade), veritabanı, sıkıştırma, özet, şifreleme, HTTPS istemcisi,
  yerel web sunucusu ve Türkçe metin kuralları Entobi ile yazıldı.
- **Araçlar**: `entobi sına` (test), `entobi biçimle` (biçimlendirici), etkileşimli kabuk, VS Code eklentisi (`editor/vscode/`).

## Durumu

Sürüm 0.4, **deneme sürümü**: öğrenmek, küçük ve orta boy programlar yazmak için uygun. 1.0'a kadar söz dizimi değişebilir.

- 64 bit Intel/AMD işlemcili Linux'ta ve Windows 10/11'de çalışır; Mac sürümü yok. `entobi derle` Linux ve Windows (yeni, deneme) programı üretir.
- Şifreleme ve güvenli bağlantı kodu bağımsız bir uzmanca incelenmedi; sızması ağır sonuç doğuracak gizli verilerde kullanmayın.
- Pencereli arayüz, paket yöneticisi ve dışarıya açık web sunucusu yok.
- Geri kalan sınırlar kılavuzun sonunda, "Ek C"dedir.

Derleyici ve kütüphane yapay zekâ yardımıyla (Claude) yazıldı. Doğruluğu rastgele programlarla, bağımsız ölçütlere (Python, OpenSSL, MPFR, ICU gibi)
karşı sınanır; sınamalar `testler/`, `tests/` ve `sinav/deney/` altındadır.

## Kurulum

Hazır paketler bu deponun **Releases** sayfasındadır; ikisi de yönetici parolası istemez:

- **Linux:** `entobi-…-linux-x86_64.tar.gz` dosyasını açın, içindeki `./kur.sh` betiğini çalıştırın.
- **Windows 10/11:** `entobi-…-windows-x86_64.zip` dosyasına sağ tıklayıp **Tümünü ayıkla** deyin, çıkan klasördeki `kur.cmd` dosyasına çift tıklayın.

Sürümlerde değişenler: [SURUMLER.md](SURUMLER.md).

Kaynaktan derlemek için Rust yeter:

```sh
cargo build --release
./target/release/entobi ornekler/merhaba.ent
```

## Kullanım

```sh
entobi program.ent                  # çalıştır
entobi derle program.ent            # tek başına çalışan program üret (Linux'ta Linux, Windows'ta .exe)
entobi derle --hedef arm64 program.ent  # aynısı, Raspberry Pi ve telefon işlemcisi için
entobi derle --çekirdek ornekler/cekirdek/merhaba.ent -o cekirdek  # işletim sistemi olmadan açılan program (QEMU)
entobi denetle program.ent          # yalnız hata denetimi
entobi sına testlerim/              # 'sına…' fonksiyonlarını test olarak çalıştır
entobi biçimle program.ent --yaz    # girintiyi ve boşlukları düzenle
entobi                              # etkileşimli kabuk
```

## Belgeler

- [Kullanım Kılavuzu (PDF)](belgeler/kilavuz/Entobi-Kullanim-Kilavuzu.pdf): baştan sona, örneklerle; hiç program yazmamış biri de izleyebilir
- [Dil Rehberi](belgeler/DIL_REHBERI.md): bütün söz dizimi ve yerleşik fonksiyonlar
- [Yapay Zekâ Rehberi](belgeler/YAPAY_ZEKA_REHBERI.md): yapay zekâ yardımcınıza verin, Entobi yazsın ([sınav özeti](belgeler/SINAV_OZETI.md))
- [Tasarım](belgeler/TASARIM.md) ve [öneriler](belgeler/oneriler/): kararlar ve gerekçeleri
- [Örnek programlar](ornekler/)

Bazı belgelerde ve yorumlarda adı geçen `belgeler/arastirma/`, `belgeler/ACIK_ISLER.md` ve `sinav/sonuclar/` iç çalışma notlarıdır, herkese açık depoda bulunmaz.

## Geliştirme

```sh
cargo test                                  # birim testleri + testler/*.ent örnek programları
ENTOBI_GC_STRES=1 cargo test --test ornekler   # çöp toplayıcı stres kipinde
python3 olcum/calistir.py 5                 # CPython ve Lua ile hız karşılaştırması
```

`testler/` içindeki her `.ent` dosyası beklenen çıktısını `//> ` satırlarıyla, beklenen hatasını
`//! hata: ...` satırıyla taşır.

## Proje yapısı

```
src/
  sozcuk.rs       sözcük ayrıştırıcı         cozumleyici.rs  çözümleyici → AST (agac.rs)
  denetci.rs      tip denetçisi → IR (tip.rs) uretici.rs      bayt kodu üretici (komut.rs)
  vm.rs           sanal makine               bellek.rs       yığın ve çöp toplayıcı
  kutuphane/      yerleşik fonksiyonlar      hata.rs         hata gösterimi ve öneriler
  turkce.rs       Türkçe metin kuralları     surucu.rs       derleme hattı, kabuk
  bicimleyici.rs  biçimlendirici
standart/  Entobi ile yazılmış standart modüller (programın içine gömülür)
editor/vscode/  VS Code eklentisi
belgeler/  ornekler/  testler/  olcum/
```

## Katkı

Hata bildirimi, fikir, belge ve kod: [Nasıl katkı verilir](CONTRIBUTING.md) · [Katkı verenler](KATKI-VERENLER.md) · [Topluluk](https://entobi.com/topluluk/)

## Lisans

Telif hakkı 2026 Ferat Turan. Entobi, [Apache Lisansı 2.0](LICENSE) ile dağıtılır; Türkçe özeti [LISANS](LISANS) dosyasındadır.
Entobi ile yazdığınız program sizindir: Entobi'nin lisansını ona eklemeniz gerekmez.
