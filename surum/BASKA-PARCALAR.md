# `entobi` programının içindeki başka parçalar

Entobi'nin kaynak kodunda dış kütüphane yoktur. Bu paketteki `entobi` dosyası tek başına çalışsın diye derlenirken içine iki kütüphane girer:

| Parça | Lisansı |
|---|---|
| GNU C Kütüphanesi (glibc) | LGPL 2.1 ya da sonrası; metni `LGPL-2.1.txt` dosyasında. Telif hakkı Free Software Foundation, Inc. ve katkı verenler |
| Rust standart kütüphanesi | Apache 2.0 ya da MIT (burada Apache 2.0; metni `LICENSE` dosyasında). Telif hakkı The Rust Project Developers |

glibc'yi değiştirip `entobi`yi onunla yeniden derleyebilirsiniz: Entobi'nin kaynak kodu ve derleme betiği (`surum/derle.sh`) açıktır. glibc'nin kaynağı: https://www.gnu.org/software/libc/

`entobi derle` ile ürettiğiniz programlarda bu iki kütüphane yoktur.
