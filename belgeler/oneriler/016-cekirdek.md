# Öneri 016 — İşletim sistemsiz program (`entobi derle --çekirdek`)

Durum: **uygulandı** (26.12.2026) · Dayanak: TASARIM §11 yol haritası C ve D · İlk adım: açılmak, yazmak, bellek, panik

**Amaç.** Entobi ile yazılmış bir programın bilgisayarı kendisinin açması. En kısası tek satırdır:

```entobi
yaz("Merhaba dünya! ğüşiöç ĞÜŞİÖÇ ı")
```

`entobi derle --çekirdek merhaba.ent` bunu, altında işletim sistemi olmayan bir makinede açılan bir dosyaya çevirir.

**1. Anlam değişmez (K17).** Aynı kaynak sanal makinede, Linux'ta ve çekirdekte aynı çıktıyı verir: taşma, sınır, yığın derinliği denetlenir, panik iletisi ve çağrı yığını aynıdır.
Ayrı bir dil kipi yoktur (K8). İşletim sistemi isteyen yerleşikler (dosya, ağ, `oku`, saat, görev, rastgele, `argümanlar`) derleme hatasıdır: **Y002**, kullanıldığı yerde.
Yalnız gerçekten çağrılan kod denetlenir; `standart/zaman`ın saat istemeyen işlevleri çekirdekte çalışır.

**2. Açılış.** Çıktı bir ELF dosyasıdır, başında Multiboot 1 başlığı vardır: `qemu-system-x86_64 -kernel` ve GRUB açar. Açılış kodu 64 bit kipe geçer, ilk 4 GB'ı bire bir eşler.
İlk sayfa eşlenmez: 0 adresine erişim sessizce geçmez, panik olur. Kesmeler kapalıdır; işlemci hatası (sayfa hatası, tanınmayan komut…) adıyla panik olur, makine sessizce baştan başlamaz.

**3. Ekran Entobi ile yazılır.** Kaydırma ekran kartının başlangıç yazmacıyla yapılır (her satırda bütün ekranı kopyalamak 20 bin satırda 60 sn'yi aşıyordu, şimdi 9 sn). `yaz`ın gittiği yer `standart/ekran.ent`tir: metin ekranı ve ilk seri kapı. Türkçe harfler ekran kartının harf tablosuna açılışta eklenir. Sürücünün
durumu donanımın kendisindedir (imleç ekran kartının imlecidir); gizli küresel yoktur. Program onu `kullan standart/ekran` ile de kullanır: `temizle`, `git`, `renk`.

**4. Kapılar.** x86'nın giriş/çıkış kapıları bellekte değildir, `aygıt<T>` ulaşamaz. Altı yerleşik: `kapıOku8/16/32(kapı)`, `kapıYaz8/16/32(kapı, değer)`. `güvensiz` ister, yalnız `--çekirdek` ile derlenir.

**5. Bellek.** Ayırıcı aynıdır; sayfaları işletim sistemi yerine açılışta öğrenilen boş bellekten alır (ilk 3 GB). Bellek biterse `panik: bellek yetmedi`. Bu, TASARIM'daki `ayırmalı` profildir;
bellek ayırmanın hata olduğu `çekirdek` profili ayrı iştir.

**Bu adımda olmayanlar.** Kesmeler ve klavye, sayfa tablosunu programın kurması, birden çok işlemci, UEFI ekranı (metin ekranı yalnız BIOS açılışında vardır).

**Kabul.** (1) `testler/`deki işletim sistemi istemeyen programların hepsi çekirdek olarak açılınca seri kapıdan aynı çıktıyı verir. (2) Ekrandaki Türkçe harfler, ekran görüntüsünde harf harf
denetlenir. (3) Panik, sıfır adresi, bellek bitmesi ve sonsuz özyineleme iletiyle durur.

**Sonuç.** 371 programdan 222'si çekirdek olarak da açılır ve aynı çıktıyı verir (36'sı işletim sistemi ister, 113'ü bilerek hatalı program); fark 0. Tek bilinen ayrım: yığın gerçek
bellek olduğu için sonsuz özyinelemenin sınırı daha erken gelir. Denetim: `tests/cekirdek.rs`, `sinav/deney/cekirdek_sina.py`. QEMU'da `pc` ve `q35`, 16 MB–2,5 GB, öykünme ve KVM denendi;
64 bit olmayan işlemcide nedenini yazıp durur. `taban`, `yuvarla` gibi işlevler SSE4.1 ister (2008 sonrası); QEMU'nun varsayılan işlemcisinde yoktur, `-cpu max` verilir.
