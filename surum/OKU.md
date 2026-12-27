# Entobi

Tamamen Türkçe, statik tipli programlama dili. Bu paket 64 bit Intel/AMD işlemcili Linux içindir; başka bir şey kurmanız gerekmez.

## Kurmak

Paketi açtığınız klasörde:

    ./kur.sh

Kurmadan denemek için:

    ./entobi ornekler/merhaba.ent

## İlk program

`selam.ent` adlı bir dosyaya şunu yazın:

    yaz("Merhaba dünya!")

Sonra `entobi selam.ent` ile çalıştırın. `entobi derle selam.ent` tek başına çalışan bir program üretir.

## Pakettekiler

- `entobi`: dilin kendisi (tek dosya)
- `Entobi-Kullanim-Kilavuzu.pdf`: baştan sona kılavuz
- `Entobi-Yapay-Zeka-Rehberi.md`: yapay zekâ yardımcınıza verirseniz Entobi yazabilir
- `ornekler/`: örnek programlar; `ornekler/cekirdek/` işletim sistemi olmadan açılır (QEMU ister)
- `entobi-vscode.vsix`: Visual Studio Code eklentisi. VS Code'da Uzantılar → … → "VSIX'ten Yükle…" ile kurulur; ayrıntısı `editor/vscode/BENIOKU.md` dosyasında

## Lisans

Entobi ücretsizdir ve Apache Lisansı 2.0 ile dağıtılır: Türkçe özeti `LISANS`, bağlayıcı metni `LICENSE` dosyasında. Entobi ile yazdığınız program sizindir, bu lisansı eklemeniz gerekmez. Programın içindeki başka parçalar: `BASKA-PARCALAR.md`.

Kaldırmak için: `rm ~/.local/bin/entobi`
