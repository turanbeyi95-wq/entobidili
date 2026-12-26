# Günlük dosyası özeti

Her satır bir günlük kaydıdır: `[ss:dd:sn] DÜZEY kaynak: ileti`

- saat, dakika ve saniye ikişer rakamdır (aralıkları denetlenmez), köşeli ayraç içindedir;
- ardından en az bir boşluk ve düzey gelir: `BİLGİ`, `UYARI` ya da `HATA`;
- en az bir boşluktan sonra kaynak: harf, rakam, `-` ya da `_` karakterlerinden en az biri (Türkçe harf olabilir), hemen ardından `:`;
- `:` işaretinden sonraki boşluklar atılır, kalan ileti boş olamaz; ileti içinde `:` geçebilir.

Kurala uymayan satırlar bozuk sayılır. Önce her `HATA` kaydını, sırasıyla, `ss:dd kaynak | ileti` biçiminde yazın. Sonra şu dört satırı yazın: `BİLGİ: N`, `UYARI: N`, `HATA: N`, `bozuk: N`. Boş satır da bozuktur. Bu görevde boşluk yalnız boşluk karakteridir; girdide sekme yoktur, satırların sonunda boşluk yoktur.

Bu görevde metni harf harf gezmek yerine dilin kalıpla (desenle) arama kolaylığını kullanın.

Örnek girdi 1:
```
[10:22:33] BİLGİ sunucu: açıldı
[10:23:00] HATA veri-tabanı: bağlantı koptu: zaman aşımı
bozuk satır
[10:24:10] UYARI disk: yüzde 90 dolu
```

Örnek çıktı 1:
```
10:23 veri-tabanı | bağlantı koptu: zaman aşımı
BİLGİ: 1
UYARI: 1
HATA: 1
bozuk: 1
```
