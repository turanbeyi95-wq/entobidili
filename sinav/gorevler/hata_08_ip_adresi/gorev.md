# IPv4 adresini sayıya çevirme

Standart girdinin her satırında bir IPv4 adresi adayı vardır. Programınız girdiyi dosya sonuna kadar okusun, geçerli
adresi 32 bitlik sayı değerine çevirsin, geçersiz adreste nedenini yazsın. Program her girdide hatasız bitmelidir.

Satırın baş ve sonundaki boşluk ve sekmeler atılır; boş kalan satır atlanır. Kalan metin `.` işaretine göre parçalara
bölünür.
Denetimler bu sırayla yapılır, ilk tutmayan denetim adresin hatasıdır:

1. Tam 4 parça olmalı; değilse `4 parça olmalı, K parça var`.
2. Parçalar soldan sağa (1'den 4'e) denetlenir. N. parça için:
   - boşsa `N. parça boş`
   - yalnız rakamlardan (`0`–`9`) oluşmuyorsa `N. parça sayı değil: "PARÇA"` (işaret, boşluk ve başka her karakter
     geçersizdir)
   - birden çok basamaklıysa ve `0` ile başlıyorsa `N. parça başında sıfır var: "PARÇA"`
   - değeri 255'ten büyükse `N. parça 255'ten büyük: "PARÇA"`

Geçerli adresin değeri `A × 256³ + B × 256² + C × 256 + D`'dir (A, B, C, D parçaların değerleri).

**Çıktı:** Atlanmayan her satır için `ADRES -> DEĞER` ya da `ADRES -> hata: açıklama` yazın (ADRES, baştaki ve
sondaki boşluk ve sekmeleri atılmış satırdır). En sona `geçerli: k, geçersiz: m` yazın.

Örnek girdi:
```
192.168.1.10
10.0.0.256
1.2.3

  8.8.8.8  
01.2.3.4
```

Örnek çıktı:
```
192.168.1.10 -> 3232235786
10.0.0.256 -> hata: 4. parça 255'ten büyük: "256"
1.2.3 -> hata: 4 parça olmalı, 3 parça var
8.8.8.8 -> 134744072
01.2.3.4 -> hata: 1. parça başında sıfır var: "01"
geçerli: 2, geçersiz: 3
```
