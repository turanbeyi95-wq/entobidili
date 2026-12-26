# Robot komutları

Bir robot sonsuz bir ızgarada `(0, 0)` noktasında, kuzeye bakarak başlar. Kuzeye bir adım y'yi, doğuya bir adım
x'i 1 artırır; güneye ve batıya adım ise sırasıyla y'yi ve x'i 1 azaltır. Robotun komutlarını işleyen bir
program yazın. Bazı komutların argümanı isteğe bağlıdır.

**Girdi:** Standart girdinin her satırı bir komuttur; girdi dosya sonunda biter (boş girdi olabilir). Parçalar tek
boşlukla ayrılır; satırlar 1'den başlayarak numaralanır. Boş satır yoktur ve hiçbir satırda aşağıda
gösterilenden fazla parça yoktur.

- `ileri` ya da `ileri N`: robot baktığı yönde N adım ilerler; N verilmezse 1 adım. N negatif olmayan bir tam
  sayı olmalıdır; tam sayı olarak okunamıyorsa ya da negatifse komut geçersizdir.
- `dön` ya da `dön YÖN`: YÖN `sağ` ise robot saat yönünde, `sol` ise ters yönde 90 derece döner; YÖN verilmezse
  `sağ` sayılır. Başka bir YÖN geçersizdir (büyük/küçük harf ayrımı vardır).
- `konum`: robotun konumunu ve yönünü yazar.

Yönler saat yönünde: `kuzey`, `doğu`, `güney`, `batı`.

**Çıktı:** `konum` komutu `(x, y) yön` yazar (örnek: `(2, -6) güney`). Geçersiz bir komut robotu değiştirmez ve
şunlardan birini yazar (k satır numarası):
- `satır k: geçersiz sayı 'N'`
- `satır k: geçersiz yön 'YÖN'`
- `satır k: bilinmeyen komut 'KOMUT'` (komut adı tanınmıyorsa)

Bütün girdiden sonra son satıra `son: (x, y) yön, toplam yol T` yazılır; T, geçerli `ileri` komutlarıyla
atılan adımların toplamıdır.

Örnek girdi:
```
ileri
ileri 3
dön
ileri 2
dön sol
dön sol
konum
ileri iki
dön geri
zıpla 3
ileri 0
ileri -1
dön sol
ileri 10
konum
```

Örnek çıktı:
```
(2, 4) batı
satır 8: geçersiz sayı 'iki'
satır 9: geçersiz yön 'geri'
satır 10: bilinmeyen komut 'zıpla'
satır 12: geçersiz sayı '-1'
(2, -6) güney
son: (2, -6) güney, toplam yol 16
```
