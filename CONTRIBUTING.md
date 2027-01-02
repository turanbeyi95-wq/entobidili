# Nasıl katkı verilir

Katkı yalnız kod değildir: hata bildirmek, anlaşılmayan bir hata iletisini göstermek, belge düzeltmek, örnek yazmak da katkıdır. Türkçe yazın; programcı olmanız gerekmez.

## Nereden başlamalı

- **Sorunuz varsa:** [topluluğa](https://entobi.com/topluluk/#takildim) yazın, üyelik istemez.
- **Küçük bir iş arıyorsanız:** [ilk katkı](https://github.com/turanbeyi95-wq/entobidili/issues?q=is%3Aissue+is%3Aopen+label%3A%22ilk+katk%C4%B1%22) etiketli kayıtlara bakın. Çoğu derleyici bilgisi istemez. Seçtiğinizin altına "bunu ben yapıyorum" yazın ki aynı işi iki kişi yapmasın.
- **Hata ya da fikriniz varsa:** aşağıdaki bölüm.

## Hata bildirmek, fikir vermek

Bu deponun **Issues** bölümünde yeni bir kayıt açın, form ne yazacağınızı sorar. GitHub hesabınız yoksa [topluluk sayfasına](https://entobi.com/topluluk/) yazın.

Hata bildiriminde şunlar işimizi kolaylaştırır:

- hatayı gösteren en kısa program
- ne beklediğiniz ve ne olduğu (ekrandaki iletiyi olduğu gibi yapıştırın)
- `entobi sürüm` çıktısı ve kullandığınız sistem (Windows 11, Ubuntu 24.04 gibi)

Programınızda parola, kişisel bilgi ya da başkasına ait kod varsa paylaşmadan önce çıkarın.

## Kod ya da belge göndermek

1. Büyük bir değişiklikten (yeni söz dizimi, yeni modül) önce **Issues** bölümünde konuşalım; emeğiniz boşa gitmesin.
2. Depoyu kendi hesabınıza kopyalayın (**Fork**), değişikliği orada yapın.
3. Davranışı değiştiren her düzeltmeye `testler/` altında bir `.ent` testi ekleyin: beklenen çıktı `//> ` satırlarında durur.
4. `cargo fmt` ve `cargo test` çalıştırın.
5. **Pull request** açın: neyi, neden değiştirdiğinizi birkaç cümleyle anlatın.

Her öneri okunur ve sınanır, hepsi kabul edilmeyebilir. Kabul edilen değişiklik bir sonraki sürümle yayımlanır.

Bu depo her sürümde geliştirme kopyamızdan yenilenir. Bu yüzden kabul edilen pull request burada "birleştirildi" yerine "kapatıldı" görünebilir: değişiklik önce bizim kopyamıza alınır, sonraki sürümle adınızla birlikte buraya gelir. Hangi sürümle geldiğini pull request'in altına yazarız.

## Kurallar

- Kullanıcının gördüğü her metin Türkçedir: hata iletileri, kütüphane adları, belgeler.
- Dış kütüphane eklenmez; gereken parça bu depoda yazılır.
- Yalnız kendi yazdığınız ya da paylaşma hakkınız olan kodu gönderin. Başka projeden aldığınız parçayı ve lisansını belirtin.
- Yapay zekâ kullanabilirsiniz; gönderdiğiniz kodu anlamış ve denemiş olmanız gerekir.

## Lisans ve adınız

Aksini açıkça yazmadıkça katkınız Entobi'nin lisansıyla ([Apache 2.0](LICENSE)) verilmiş sayılır. Yazdığınızın telif hakkı sizde kalır. Katkısı kabul edilen herkesin adı, istemediğini söylemedikçe [KATKI-VERENLER.md](KATKI-VERENLER.md) dosyasına yazılır.
