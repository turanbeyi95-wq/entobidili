# Yapay zekâ Entobi yazabiliyor mu? Sınav özeti

Entobi yeni bir dildir; hiçbir yapay zekâ onu önceden bilmez. Bu yüzden ölçtük: modele yalnız [tek dosyalık rehber](YAPAY_ZEKA_REHBERI.md) verildi, ardından 76 programlama görevi istendi.
Yazdığı her program derlendi ve modelin görmediği girdilerle çalıştırıldı (25 Aralık 2026).

| Model | İlk denemede doğru | Derleyicinin iletilerini görünce | Bir örnek sonucu da görünce |
|---|---|---|---|
| Orta boy (Claude Sonnet 5.6) | 76 görevin 75'i | 76 | 76 |
| Küçük (Claude Haiku 5.5) | 76 görevin 60'ı | 72 | 76 |

- **Görevler:** metin, dizi, harita, hata yönetimi, birden çok dosya, JSON, tarih, oyun ve iş hesapları. Hepsi `sinav/gorevler/` altındadır.
- **En sık takılınan yer:** döngü koşulunun sonuna `iken` yazmayı unutmak. Derleyici eksiği söyleyince model düzeltiyor.
- **Ne kanıtlamaz:** görevler kısa programlardır; büyük bir projeyi ölçmez. Görev başına bir deneme yapıldı, sayılar birkaç görev oynayabilir. Sınanan iki model de aynı firmanındır.

Kendiniz denemek için: rehberi yapay zekâya verin, istediğiniz programı söyleyin, çıkan kodu `entobi` ile çalıştırın; hata çıkarsa iletiyi olduğu gibi geri verin.
Yöntem ve bütün sayılar: [LLM_SINAVI.md](LLM_SINAVI.md).
