# Metni yayıma hazırlamak

Girdinin her satırına, sırayla, şu işlemleri uygulayıp satırı yazın:

1. `[not: …]` biçimindeki parçaları silin: `[not:` ile başlar, ilk `]` ile biter. Kapanmayan parça silinmez. Soldan sağa bir kez silinir; silme sonucu oluşan yeni parça kalır.
2. Telefon numaralarını `***` yapın. Telefon: isteğe bağlı `0`, ardından `5` ile başlayan üç rakam, üç rakam, iki rakam, iki rakam; bu dört öbeğin arasında (ve baştaki `0` ile ilk öbek arasında) en çok birer boşluk olabilir. Numaranın hemen solunda ya da sağında harf, rakam ya da alt çizgi varsa dokunmayın; `0` alınamıyorsa numara `5`ten başlar (`x0 532 123 45 67` → `x0 ***`).
3. Art arda gelen boşlukları tek boşluk yapın.
4. `,` `.` `!` `?` işaretlerinden hemen önceki boşluğu silin.
5. Satırın başındaki ve sonundaki boşluğu silin.

Boşluk yalnız boşluk karakteridir; girdide sekme yoktur.

Bu görevde metni harf harf gezmek yerine dilin kalıpla (desenle) arama kolaylığını kullanın.

Örnek girdi 1:
```
Merhaba   dünya , [not: düzelt]nasılsın ?
Arayın: 0532 123 45 67 ya da 5321234567 !
```

Örnek çıktı 1:
```
Merhaba dünya, nasılsın?
Arayın: *** ya da ***!
```
