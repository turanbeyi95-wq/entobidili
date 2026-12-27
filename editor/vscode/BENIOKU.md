# Entobi — VS Code eklentisi

`.ent` dosyaları için Visual Studio Code (ve VSCodium, Code - OSS gibi türevleri) desteği. npm bağımlılığı yoktur;
derleyicinin dil sunucusuyla (`entobi sunucu`) konuşan küçük bir `extension.js` içerir.

## Ne yapar

- **Anlık Türkçe hata gösterimi**: yazarken hatalar ve uyarılar kodun altında çizilir, not ve öneriler fareyle üstüne
  gelince görünür. Kesin düzeltmesi olanın yanında ampul çıkar (Ctrl+.): tek tıkla düzeltilir.
- **Ad tamamlama**: yazarken ya da noktadan sonra o yerde gerçekten kullanılabilen adlar, alanlar, yöntemler, modüller
  önerilir; açıklamaları yanındadır. `yok` olabilen değerde nokta kendiliğinden `?.` olur.
- **Açıklama ve parametreler**: adın üstüne gelince tipi ve tanımının üstündeki yorum; `(` yazınca parametreler görünür.
- **Tanıma gitme** (F12), **kullanıldığı yerler** (Shift+F12), **dosyanın içindekiler** (Ctrl+Shift+O).
- **Ad değiştirme** (F2): adı projenin bütün dosyalarında değiştirir. Program değişince derlenmeyecekse ya da bir ad
  başka bir şeyi gösterir olacaksa hiçbir şeye dokunmaz, nedenini söyler.
- **Biçimlendirme**: "Belgeyi Biçimlendir" (Shift+Alt+F) girintiyi ve satır içi boşlukları düzeltir. Her kaydedişte kendiliğinden olması için VS Code ayarlarında `editor.formatOnSave` açılır.
- **Komut**: "Entobi: Dosyayı çalıştır" dosyayı kaydedip terminalde çalıştırır.
- **Ayarlar**: `entobi.yol` (derleyici PATH'te değilse tam yolu, örn. `…/entobi/target/release/entobi`),
  `entobi.anlıkDenetim` (kapalıysa hatalar yalnız kaydederken yenilenir). `entobi sunucu` komutu olan bir derleyici gerekir (0.4.0 ve sonrası).

- **Sözdizimi renklendirme** (`syntaxes/entobi.tmLanguage.json`, kapsam adı `source.entobi`):
  - Anahtar kelimeler görevine göre ayrı renklenir: koşul/döngü/akış (`eğer ise yoksa son döngü iken her içinde
    dur devam döndür eşle dene yakala fırlat`), tanım (`değişken sabit fonksiyon yapı çeşit arayüz uygula`),
    `kullan`, değerler (`doğru yanlış yok`), mantık işleçleri (`ve veya değil`) ve `öz`.
  - Türkçe harfli adlar doğru ayrılır: `sonuç` anahtar kelime `son` sayılmaz, `değişkenler` de `değişken` sayılmaz.
    Noktadan sonraki ad üye adıdır (`liste.son()` bir yöntem çağrısıdır).
  - Yerleşik tipler (`tam ondalık mantık metin dizi harita Hata`), yerleşik fonksiyonlar (`yaz`, `yazBitişik`, `oku`,
    `rastgele` …), `PI` ve `E` sabitleri.
  - Büyük harfle başlayan adlar (`Ürün`, `Şekil`, `İptal`) tip/çeşit durumu; tamamı büyük harfli adlar (`KDV_ORANI`)
    sabit olarak renklenir. Fonksiyon tanımı, fonksiyon ve yöntem çağrıları ayrıca işaretlenir.
  - Metinler: kaçışlar (`\n \t \r \0 \\ \" \{ \} \u{00E7}`), geçersiz kaçışlar kırmızı, `"… {ifade} …"` içindeki
    ifadeler normal kod gibi renklenir (iç içe metin ve süslü parantez dahil). Çok satırlı metinler desteklenir.
  - Sayılar: `1_000_000`, `3.14`, `2.5e-3`, `0xff`, `0b1010`.
  - Yorumlar: `// …` ve iç içe olabilen `/* … */`.
- **Düzenleyici kuralları** (`language-configuration.json`): yorum kısayolu (Ctrl+/), parantez eşleme, otomatik
  kapanan `() [] {} ""`, Türkçe harfleri kapsayan sözcük seçimi (çift tıklama), blok açan satırdan sonra girinti
  (`eğer … ise`, `yoksa`, `döngü`, `her … içinde`, `fonksiyon`, `yapı`, `çeşit`, `arayüz`, `eşle`
  ve `=>` ile biten `eşle` kolları), `son` / `yoksa` yazınca girintiyi geri alma. Varsayılan girinti
  4 boşluktur.
- **Kod parçacıkları** (`snippets/entobi.json`): `eğer`, `eğer-yoksa`, `eğer-yoksa-eğer`, `her`, `her-aralık`,
  `her-sıra`, `döngü`, `döngü-iken`, `fonksiyon`, `fonksiyon-isimsiz`, `yapı`, `çeşit`, `eşle`, `yakala`, `dene`,
  `arayüz`, `uygula`, `değişken`, `yaz`. Önekin ilk harflerini yazıp listeden seçin, Tab ile alanlar arasında gezin.

## Kurulum (internet gerekmez; Windows, Linux, macOS)

İndirdiğiniz Entobi paketinde `entobi-vscode.vsix` dosyası vardır.

1. VS Code'da soldaki **Uzantılar** (Extensions) bölümünü açın (Ctrl+Shift+X).
2. Üstteki **…** düğmesinden **VSIX'ten Yükle…** (Install from VSIX…) seçeneğini seçip dosyayı gösterin.
3. Bir `.ent` dosyası açın.

Komut satırından aynısı: `code --install-extension entobi-vscode.vsix`

"Entobi derleyicisi çalıştırılamadı" uyarısı çıkarsa VS Code derleyiciyi bulamıyordur: Ayarlar'da (Ctrl+,) `entobi.yol` yazıp
derleyicinin tam yolunu verin; Windows'ta örneğin `C:\Entobi\entobi.exe`.

Pakette `.vsix` yoksa (0.3.0): Ctrl+Shift+P ile **Developer: Install Extension from Location…** komutunu çalıştırıp paketin içindeki
`editor/vscode` klasörünü gösterin. Eklenti o klasörden çalışır: klasörü silmeyin, taşımayın. Klasörü VS Code'un eklenti klasörüne elle kopyalamak çoğu bilgisayarda işe yaramaz; VS Code onu görmez.

Eklentiyi geliştirenler: `python3 surum/vsix.py --dene` kurulum dosyasını `target/surum/` altına üretir ve dener.

## Denemek

- `ornek.ent` dilin bütün yapılarını içerir; açıp renklendirmeye bakın (`entobi denetle ornek.ent` hatasız geçer).
- Bir simgenin hangi kapsamı aldığını görmek için: komut paleti → `Developer: Inspect Editor Tokens and Scopes`.
- Otomatik dilbilgisi testi: `node test/dilbilgisi-testi.js`. VS Code'un kendi renklendirme motorunu
  (`vscode-textmate` + `vscode-oniguruma`) kurulu bir VS Code türevinin içinden bulur, ağa çıkmaz; bulamazsa
  klasörü `ENTOBI_TM_MODULLER=/yol/node_modules` ile verin. Her düzenli ifadenin derlendiğini, yaklaşık 110 tek
  satırlık durumu ve `ornek.ent`'in geçersiz simge içermediğini denetler.

## Bilinen sınırlar

- Renklendirme sözcük düzeyindedir, anlam çözümlemesi yapmaz: kendi değişkeninize `metin` ya da `tam` adını
  verirseniz tip gibi, `yaz` adlı kendi fonksiyonunuz yerleşik gibi renklenir.
- Büyük harfle başlayan her ad tip sayılır (Entobi'de tip ve çeşit durumları büyük harfle yazılır).
- Girinti kuralları satır kalıbına bakar: `arayüz` içindeki gövdesiz `fonksiyon ses(öz) -> metin` satırından sonra
  da girinti artar; birden çok satırlık `eşle` kolundan sonraki kolun girintisini elle geri almanız gerekir.
- Hata gösterme, tamamlama ve ötekiler yalnız diske kaydedilmiş dosyada çalışır (adsız yeni belgede değil).

## Başka düzenleyiciler

LSP (Language Server Protocol) bilen her düzenleyici bağlanabilir: komut `entobi`, argüman `sunucu`, dosya türü `*.ent`,
iletişim standart girdi/çıktı üzerinden. Örnek (Neovim 0.11):

```lua
vim.filetype.add({ extension = { ent = "entobi" } })
vim.lsp.config.entobi = { cmd = { "entobi", "sunucu" }, filetypes = { "entobi" }, root_markers = { "entobi.paket" } }
vim.lsp.enable("entobi")
```
