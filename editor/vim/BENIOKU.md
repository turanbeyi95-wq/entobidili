# Entobi — Vim / Neovim sözdizimi

`.ent` dosyaları için küçük bir klasik Vim sözdizimi eklentisi. Eklenti bağımlılığı, ağ erişimi ya da
derleyici gerektirmez: bir `.ent` dosyası açıldığında renklendirme kendiliğinden çalışır.

## Ne yapar

- **Otomatik tanıma** (`ftdetect/entobi.vim`): `*.ent` dosyalarına `filetype=entobi` atar; Vim'in yerleşik
  `*.ent → dtd` eşlemesini geçersiz kılar. Açılışta `syntax=entobi` etkinleşir.
- **Türkçe harfli adlar** (`ftplugin/entobi.vim` + `syntax/entobi.vim`): `iskeyword=@,48-57,_` ayarıyla
  `\k` ve sözcük sınırları UTF-8/Türkçe harfleri tanır. `sonuç` anahtar kelime `son` sayılmaz,
  `değişkenler` de `değişken` sayılmaz; `eğer`, `değişken`, `öğrenciSayısı`, `fırlatır` gibi adlar doğru
  ayrılır. Noktadan sonraki ad üye adıdır (`liste.son()` bir yöntem çağrısıdır).
- **Kurallar** `editor/vscode/syntaxes/entobi.tmLanguage.json` ile aynı grupları izler ve Vim'in standart
  renk gruplarına (`Comment`, `String`, `Statement`, `Type`, `Number`, `Function`, `Operator`, `Special`,
  `Error` …) bağlanır; temanız ne renk veriyorsa o renk kullanılır:
  - anahtar kelimeler: `eğer ise yoksa son döngü iken her içinde dur devam döndür eşle dene yakala fırlat
    fırlatır kullan değişken sabit fonksiyon yapı çeşit arayüz bitler doğru yanlış yok ve veya değil öz`
    ve `ister` / `sağlar` sözleşmeleri, `güvensiz`, `uygula`, `yerleşim`, `büyükUçlu`, `genişler`, `olarak`;
  - yerleşikler: `tam ondalık mantık metin bayt doğal* tam* dizi harita dilim bellek aygıt Hata`,
    `PI`, `E`, `yaz`, `yazBitişik`, `oku`, `dosyaOku`, `karekök`, `rastgele` …;
  - büyük harfle başlayan adlar tip/çeşit, tamamı büyük harfli adlar (`KDV_ORANI`) sabit,
    fonksiyon tanımı ve çağrıları ayrı renkle;
  - sayılar (`1_000_000`, `3.14`, `2.5e-3`, `0xff`, `0b1010`, `4 bit`), geçersiz sayılar hata rengiyle;
  - metinler: kaçışlar (`\n \t \r \0 \\ \" \{ \} \u{00E7}`), geçersiz kaçışlar hata rengiyle,
    `"… {ifade} …"` içindeki ifadeler normal kod gibi (iç içe metin ve süslü parantez dahil),
    çok satırlı metinler;
  - yorumlar: `// …` ve iç içe olabilen `/* … */` (dört düzeye kadar).

**Vim Ekran Görüntüsü**;
![vim](img/vim.png)
**Neovim Ekran Görüntüsü**;

*Hatanın altı çiziliyor;*

![neovim_1](img/neovim_1.png)
*Show Diagnostics* menü öğesi;

![neovim_2](img/neovim_2.png)
*Show Diagnostics* menü sonucu;

![neovim_3](img/neovim_3.png)
*Show All Diagnostics* menü sonucu;

![neovim_4](img/neovim_4.png)

**NeovimQT Ekran Görüntüleri**;

*Hatanın altı çiziliyor;*
![neovim_qt_1](img/neovim_qt_1.png)
*Show Diagnostics* menü sonucu;
![neovim_qt_2](img/neovim_qt_2.png)
*Show All Diagnostics* menü sonucu;
![neovim_qt_3](img/neovim_qt_3.png)

## Kurulum

Dosyaları Vim'in `runtimepath` klasörlerinden birine kopyalayın; başka bir adım gerekmez.

**Vim:**

```sh
mkdir -p ~/.vim/{ftdetect,ftplugin,syntax}
cp editor/vim/ftdetect/entobi.vim ~/.vim/ftdetect/
cp editor/vim/ftplugin/entobi.vim ~/.vim/ftplugin/
cp editor/vim/syntax/entobi.vim   ~/.vim/syntax/
```

**Neovim:**

```sh
mkdir -p ~/.config/nvim/{ftdetect,ftplugin,syntax}
cp editor/vim/ftdetect/entobi.vim ~/.config/nvim/ftdetect/
cp editor/vim/ftplugin/entobi.vim ~/.config/nvim/ftplugin/
cp editor/vim/syntax/entobi.vim   ~/.config/nvim/syntax/
```

`XDG_CONFIG_HOME` ayarlıysa `~/.config/nvim` yerine `$XDG_CONFIG_HOME/nvim` kullanın.

Paket yöneticisi ya da `pack/` kullanıyorsanız `editor/vim` klasörünü eklenti kökü olarak eklemeniz yeterlidir;
`runtimepath`'e elle eklemek isterseniz:

```vim
set runtimepath+=/entobi/yolu/editor/vim
```

Kurulumdan sonra bir `.ent` dosyası açıp şunu kontrol edebilirsiniz:

```vim
:echo &filetype . ' / ' . &syntax
" entobi / entobi
```

## İsteğe bağlı: dil sunucusu (LSP)

Yalnızca renklendirme için derleyici gerekmez. Hata gösterimi, tamamlama, tanıma gitme ve biçimlendirme
istiyorsanız derleyicinin `entobi sunucu` komutunu (0.4.0 ve sonrası) bağlayabilirsiniz.
Neovim 0.11 ve sonrası için `init.lua` içine (Neovim'in ana yapılandırma dosyası: ~/.config/nvim/init.lua) (eğer XDG_CONFIG_HOME ayarlıysa $XDG_CONFIG_HOME/nvim/init.lua). Dosya yoksa oluşturun; zaten varsa en altına ekleyin:

```lua
vim.lsp.config.entobi = {
  cmd = { "entobi", "sunucu" },
  filetypes = { "entobi" },
  root_markers = { "entobi.paket" },
}
vim.lsp.enable("entobi")
```

Derleyici PATH'te değilse `cmd` içinde tam yolu yazın (örn. `"/yol/entobi/target/release/entobi"`).

## Denemek

- `editor/vscode/ornek.ent` dilin bütün yapılarını içerir; açıp renklendirmeye bakabilirsiniz
  (`entobi denetle ornek.ent` hatasız geçer).
- Otomatik renklendirme sınaması (Vim ve/veya Neovim bulunanlarda çalışır):

  ```sh
  python3 editor/vim/test/sozdizimi-sina.py vim nvim
  ```

  Yaklaşık 110 durumda hangi renk grubunun uygulandığını, Türkçe harfli adların anahtar kelime
  sanılmadığını ve dosya türünün doğru atandığını denetler.

## Bilinen sınırlar

- Renklendirme sözcük düzeyindedir, anlam çözümlemesi yapmaz: kendi değişkeninize `metin` ya da `tam`
  adını verirseniz tip gibi, `yaz` adlı kendi fonksiyonunuz yerleşik gibi renklenir.
- Büyük harfle başlayan her ad tip sayılır (Entobi'de tip ve çeşit durumları büyük harfle yazılır).
- İç içe blok yorumlar dört düzeye kadar desteklenir.
- Girinti ve kod parçacığı kuralları bu eklentide yoktur; derleyicinin dil sunucusu biçimlendirme
  sağlar. VS Code eklentisi için bkz. `../vscode/BENIOKU.md`.
