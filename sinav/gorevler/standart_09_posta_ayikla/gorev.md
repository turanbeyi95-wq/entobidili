# Metindeki e-posta adresleri

Girdinin tamamı bir metindir. İçindeki e-posta adreslerini ilk geçtikleri sırayla, her birini bir kez, küçük harfle, satır satır yazın. En sona `toplam: N` yazın (N: farklı adres sayısı).

Adres soldan sağa, olabildiğince uzun alınır ve şu parçalardan oluşur:

- ad: bir ya da daha çok İngilizce harf (`a`–`z`, `A`–`Z`), rakam, nokta, alt çizgi ya da tire;
- `@`;
- alan: bir ya da daha çok İngilizce harf, rakam ya da tire;
- sonunda en az bir kez: nokta ve ardından en az iki İngilizce harf.

Adresin solunda ve sağında ne olduğuna bakılmaz: `b@c.com1` içinden `b@c.com`, `a@posta.sube2.com` içinden `a@posta.sube` alınır.
Adreslerde Türkçe harf bulunmaz; Türkçe harf adresi keser. Büyük `I` küçük `i` olur.

Bu görevde metni harf harf gezmek yerine dilin kalıpla (desenle) arama kolaylığını kullanın.

Örnek girdi 1:
```
Yazın: ada@ornek.com, can.k@site.org.tr!
Ada@Ornek.com yine aynı.
```

Örnek çıktı 1:
```
ada@ornek.com
can.k@site.org.tr
toplam: 2
```
