# Tarihleri ISO yazımına çevirmek

Girdinin her satırını okuyun. Satırdaki her tarihi `yyyy-aa-gg` biçimine çevirip satırı yazın; satırın geri kalanı değişmez.

- Tarih: bir ya da iki rakamlı gün, nokta, bir ya da iki rakamlı ay, nokta, dört rakamlı yıl. Gün ve ay çıktıda iki rakamlıdır.
- Tarihin hemen solunda ve hemen sağında harf, rakam ya da alt çizgi bulunmaz; bulunuyorsa tarih sayılmaz, olduğu gibi kalır (`112.3.2026`, `1.2.20267`).
- Takvimde olmayan günler denetlenmez: `99.99.2026` → `2026-99-99`.
- Boş satır boş satır olarak yazılır.

Bu görevde metni harf harf gezmek yerine dilin kalıpla (desenle) arama kolaylığını kullanın.

Örnek girdi 1:
```
Teslim 25.12.2026, iade 8.1.2027 gününe dek.
Tarih yok burada
```

Örnek çıktı 1:
```
Teslim 2026-12-25, iade 2027-01-08 gününe dek.
Tarih yok burada
```
