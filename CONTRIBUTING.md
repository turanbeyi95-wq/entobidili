# Nasıl katkı verilir

Katkı yalnız kod değildir: hata bildirmek, anlaşılmayan bir hata iletisini göstermek, belge düzeltmek, örnek yazmak da katkıdır. Türkçe yazın; programcı olmanız gerekmez.

## Hata bildirmek, fikir vermek

Bu deponun **Issues** bölümünde yeni bir kayıt açın. GitHub hesabınız yoksa [topluluk sayfasına](https://entobi.com/topluluk/) yazın.

Hata bildiriminde şunlar işimizi kolaylaştırır:

- hatayı gösteren en kısa program
- ne beklediğiniz ve ne olduğu (ekrandaki iletiyi olduğu gibi yapıştırın)
- `entobi sürüm` çıktısı ve kullandığınız Linux dağıtımı

Programınızda parola, kişisel bilgi ya da başkasına ait kod varsa paylaşmadan önce çıkarın.

## Kod ya da belge göndermek

1. Büyük bir değişiklikten (yeni söz dizimi, yeni modül) önce **Issues** bölümünde konuşalım; emeğiniz boşa gitmesin.
2. Depoyu kendi hesabınıza kopyalayın (**Fork**), değişikliği orada yapın.
3. Davranışı değiştiren her düzeltmeye `testler/` altında bir `.ent` testi ekleyin: beklenen çıktı `//> ` satırlarında durur.
4. `cargo fmt` ve `cargo test` çalıştırın.
5. **Pull request** açın: neyi, neden değiştirdiğinizi birkaç cümleyle anlatın.

Her öneri okunur ve sınanır, hepsi kabul edilmeyebilir. Kabul edilen değişiklik bir sonraki sürümle yayımlanır.

## Kurallar

- Kullanıcının gördüğü her metin Türkçedir: hata iletileri, kütüphane adları, belgeler.
- Dış kütüphane eklenmez; gereken parça bu depoda yazılır.
- Yalnız kendi yazdığınız ya da paylaşma hakkınız olan kodu gönderin. Başka projeden aldığınız parçayı ve lisansını belirtin.
- Yapay zekâ kullanabilirsiniz; gönderdiğiniz kodu anlamış ve denemiş olmanız gerekir.

## Lisans ve adınız

Aksini açıkça yazmadıkça katkınız Entobi'nin lisansıyla ([Apache 2.0](LICENSE)) verilmiş sayılır. Yazdığınızın telif hakkı sizde kalır. Katkısı kabul edilen herkesin adı, istemediğini söylemedikçe [KATKI-VERENLER.md](KATKI-VERENLER.md) dosyasına yazılır.
