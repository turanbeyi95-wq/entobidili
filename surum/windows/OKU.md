# Entobi (Windows)

Tamamen Türkçe, statik tipli programlama dili. Bu paket 64 bit Windows 10 ve Windows 11 içindir; başka bir şey kurmanız gerekmez.

## Kurmak

1. Zip dosyasına sağ tıklayıp **Tümünü ayıkla** deyin. Zip'in içinden çalıştırmayın.
2. Çıkan klasördeki `kur.cmd` dosyasına çift tıklayın. Yönetici parolası istemez.
3. Yeni bir **Komut İstemi** penceresi açın ve `entobi` yazın.

`kur.cmd` dosyasını açınca Windows "Yayımcı doğrulanamadı" ya da "Windows kişisel bilgisayarınızı korudu" diye sorabilir: program imzalı değildir, çünkü imza belgesi ücretlidir. Paketi Entobi'nin kendi sayfasından indirdiyseniz ilkinde **Çalıştır**, ikincisinde **Ek bilgi**, sonra **Yine de çalıştır** deyin.

## İlk program

Not Defteri'nde `selam.ent` adlı bir dosyaya şunu yazın (kaydederken **Kayıt türü: Tüm dosyalar**, **Kodlama: UTF-8** seçin):

    yaz("Merhaba dünya!")

Dosyanın olduğu klasörde Komut İstemi'ni açıp `entobi selam.ent` ile çalıştırın.

## Bilinmesi gerekenler

- `entobi derle program.ent` tek dosyalık `program.exe` üretir; Entobi kurulu olmayan Windows'ta çalışır. Bu özellik yenidir: Windows 10'da denendi, Windows 11'de henüz denenmedi. Program imzalı olmadığı için Windows ilk açılışta uyarabilir.
- Programda yolları `/` ile yazın: `"C:/Belgeler/liste.txt"`. Böyle yazılan program Linux'ta da çalışır.

## Pakettekiler

- `entobi.exe`: dilin kendisi (tek dosya)
- `Entobi-Kullanim-Kilavuzu.pdf`: baştan sona kılavuz
- `Entobi-Yapay-Zeka-Rehberi.md`: yapay zekâ yardımcınıza verirseniz Entobi yazabilir
- `ornekler/`: örnek programlar
- `entobi-vscode.vsix`: Visual Studio Code eklentisi. VS Code'da Uzantılar → … → "VSIX'ten Yükle…" ile kurulur; ayrıntısı `editor/vscode/BENIOKU.md` dosyasında

## Lisans

Entobi ücretsizdir ve Apache Lisansı 2.0 ile dağıtılır: Türkçe özeti `LISANS.txt`, bağlayıcı metni `LICENSE.txt` dosyasında. Entobi ile yazdığınız program sizindir, bu lisansı eklemeniz gerekmez. `entobi.exe` içinde Rust standart kütüphanesi de vardır (Apache 2.0 ya da MIT; telif hakkı The Rust Project Developers).

Kaldırmak için: `kaldir.cmd`
