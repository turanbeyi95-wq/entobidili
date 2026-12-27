//! `entobi sına`nın sözleşme denemesi (öneri 008).

use std::process::Command;

fn sina(ad: &str, kod: &str) -> String {
    let yol = std::env::temp_dir().join(format!("entobi-sozlesme-{ad}-{}.ent", std::process::id()));
    std::fs::write(&yol, kod).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("sına").arg(&yol).output().unwrap();
    std::fs::remove_file(&yol).unwrap();
    String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr)
}

/// Bozuk fonksiyon elle test yazılmadan bulunur; örnek en küçüğüdür.
#[test]
fn bozuk_bulunur_ve_kucultulur() {
    let o = sina(
        "bozuk",
        r#"fonksiyon böl(toplam: tam, kişi: tam) -> dizi<tam>
    ister kişi > 0 ve toplam >= 0
    sağlar sonuç.toplam() == toplam
    değişken r: dizi<tam> = []
    her i 0..kişi içinde
        r.ekle(toplam / kişi)
    son
    döndür r
son
fonksiyon ekle2(değiştir d: dizi<tam>, x: tam)
    sağlar d.uzunluk() == önce(d).uzunluk() + 1
    d.ekle(x)
    eğer x == 7 ise
        d.ekle(x)
    son
son
fonksiyon dönmez(n: tam) -> tam
    ister n >= 0
    değişken i = n
    döngü i != 3 iken
        i -= 1
    son
    döndür i
son
fonksiyon ters(m: metin) -> metin
    sağlar sonuç.uzunluk() == m.uzunluk()
    döndür m.kırp()
son
fonksiyon çarp(a: tam8, b: tam8) -> tam
    döndür a
son
çeşit Şekil
    Nokta
    Daire(yarıçap: ondalık)
    fonksiyon alan(öz) -> ondalık
        sağlar sonuç > 0.0
        eşle öz
            Nokta => döndür 0.0
            Daire(r) => döndür 3.14 * r * r + 0.1
        son
    son
son
"#,
    );
    for w in [
        "0 test, 5 sözleşme",
        "✗ böl(1, 2): 'böl' sözünü tutmadı: sağlar sonuç.toplam() == toplam (sonuç = [0, 0]) (satır 3)",
        "✗ ekle2(değiştir [], 7): 'ekle2' sözünü tutmadı: sağlar d.uzunluk() == önce(d).uzunluk() + 1 (satır 11)",
        "✗ dönmez(0): çağrı bitmedi; sonsuz döngü olabilir",
        "✗ ters(\" \"): 'ters' sözünü tutmadı: sağlar sonuç.uzunluk() == m.uzunluk() (sonuç = \"\")",
        "✗ Şekil.Nokta.alan(): 'alan' sözünü tutmadı",
        "0 geçti, 5 başarısız",
    ] {
        assert!(o.contains(w), "{w}\n{o}");
    }
    assert!(!o.contains("koşul dar"), "{o}");
}

/// Birbirini kullanan iki söz sonsuza dek çağrışmaz; panikten sonraki çağrıda sözler yine denetlenir.
#[test]
fn karsilikli_sozler() {
    let o = sina(
        "karsilikli",
        r#"fonksiyon ikiKat(x: tam8) -> tam
    sağlar yarı(sonuç) == x.tam()
    döndür x.tam() * 2
son
fonksiyon yarı(x: tam) -> tam
    ister x % 2 == 0
    sağlar x < -128 veya x > 127 veya ikiKat(sonuç.tam8()) == x
    döndür x / 2
son
fonksiyon yanlış1(x: tam) -> tam
    sağlar sonuç == 0
    döndür 5 % x
son
fonksiyon yanlış2(x: tam) -> tam
    sağlar sonuç != 3
    döndür x
son
"#,
    );
    for w in [
        "✓ ikiKat: olası 256 girdinin hepsi denendi",
        "✓ yarı: 1000 girdide denendi",
        "✗ yanlış1(0): sıfıra bölme",
        "✗ yanlış2(3): 'yanlış2' sözünü tutmadı",
        "2 geçti, 2 başarısız",
    ] {
        assert!(o.contains(w), "{w}\n{o}");
    }
}

/// Tutan söz, denenmeyenler ve nedenleri.
#[test]
fn tutan_ve_denenmeyen() {
    let o = sina(
        "tutan",
        r#"değişken sayaç = 0
fonksiyon üsAl(a: tam, b: tam) -> tam
    ister b >= 0
    sağlar b > 0 veya sonuç == 1
    değişken r = 1
    her _ 0..b içinde
        r *= a
    son
    döndür r
son
fonksiyon yazan(x: tam) -> tam
    sağlar sonuç == x
    yaz(x)
    döndür x
son
fonksiyon sayan(x: tam) -> tam
    sağlar sonuç == x
    sayaç += 1
    döndür x
son
fonksiyon dolaylı(x: tam) -> tam
    sağlar sonuç == x
    döndür yazan(x)
son
fonksiyon işlev(f: fonksiyon(tam) -> tam) -> tam
    sağlar sonuç == f(1)
    döndür f(1)
son
fonksiyon olmaz(x: tam) -> tam
    ister x > 5 ve x < 5
    döndür x
son
fonksiyon hatalı(x: tam) -> tam fırlatır Hata
    sağlar sonuç > 0
    eğer x <= 0 ise
        fırlat Hata("eksi")
    son
    döndür x
son
fonksiyon sınaHatalı() fırlatır Hata
    doğrula((dene hatalı(3)) == 3, "")
son
"#,
    );
    for w in [
        "1 test, 7 sözleşme",
        "✗ üsAl(",
        "tam sayı taşması",
        "! yazan: denenmedi, 'yaz' çağırıyor",
        "! sayan: denenmedi, 'sayaç' küresel değişkenini kullanıyor",
        "! dolaylı: denenmedi, 'yaz' çağırıyor (dolaylı → yazan)",
        "! işlev: denenmedi, 'f' parametresinin",
        "! olmaz: denenmedi, üretilen girdilerin hiçbiri 'ister' koşulunu sağlamadı",
        "✓ hatalı: 1000 girdide denendi",
        "✓ sınaHatalı",
        "2 geçti, 1 başarısız",
    ] {
        assert!(o.contains(w), "{w}\n{o}");
    }
}

/// Küçültme her tipte en yalın örneğe iner; örnek Entobi yazımıdır. Kaynakta yazılı sabit de denenir.
#[test]
fn her_tipte_en_kucuk_ornek() {
    let o = sina(
        "tipler",
        r#"kullan standart/desen
yapı Kutu
    en: tam
    adı: metin?
son
çeşit Renk
    Kırmızı
    Yeşil
    Karışım(oran: ondalık, ad: metin?)
son
fonksiyon gizli(d: desen.Desen) -> tam
    ister doğru
    döndür 1
son
fonksiyon say(h: harita<metin, tam>) -> tam
    sağlar sonuç < 3
    değişken t = 0
    her _, v h içinde
        t += v
    son
    döndür t
son
fonksiyon boş(h: harita<metin, tam>) -> mantık
    sağlar değil sonuç
    döndür h.boşMu()
son
fonksiyon renk(x: Renk) -> tam
    sağlar sonuç == 0
    döndür eşle x
        Karışım(o, a) => eğer o > 2.0 ve a != yok ise 1 yoksa 0 son
        yoksa => 0
    son
son
fonksiyon yeşil(x: Renk) -> tam
    sağlar sonuç == 0
    döndür eşle x
        Yeşil => 1
        yoksa => 0
    son
son
fonksiyon topla(d: dizi<ondalık>) -> ondalık
    sağlar sonuç >= 0.0
    döndür d.toplam()
son
fonksiyon dar(x: tam8, y: doğal16?) -> tam
    sağlar sonuç != 100
    döndür eğer y != yok ve x == 100 ise 100 yoksa 0 son
son
fonksiyon kutu(k: Kutu, d: mantık) -> tam
    sağlar sonuç < 5
    döndür eğer d ise k.en yoksa 0 son
son
fonksiyon özel(x: tam) -> mantık
    sağlar sonuç
    döndür x != 987654321012
son
fonksiyon parola(m: metin) -> mantık
    sağlar sonuç
    döndür m != "açıl susam"
son
fonksiyon yakın(x: tam) -> tam
    sağlar sonuç != -7
    döndür x
son
fonksiyon hız(v: ondalık<m/sn>) -> ondalık<m/sn>
    sağlar sonuç < 10<m/sn>
    döndür v
son
fonksiyon sabitDizi(d: dizi<tam, 3>) -> tam
    sağlar sonuç <= 0
    döndür d[2]
son
"#,
    );
    for w in [
        "! gizli: denenmedi, 'd' parametresindeki 'Desen' tipinin gizli alanı var; değeri yalnız kendi modülü kurar",
        "✗ say([\"\": 3])",
        "✗ boş([:])",
        "✗ renk(Renk.Karışım(3.0, \"\"))",
        "✗ yeşil(Renk.Yeşil)",
        "✗ topla([-1.0])",
        "✗ dar(100, 0)",
        "✗ kutu(Kutu(en: 5, adı: yok), doğru)",
        "✗ özel(987654321012)",
        "✗ parola(\"açıl susam\")",
        "✗ yakın(-7)",
        "✗ hız(10.0<m/sn>)",
        "✗ sabitDizi([0, 0, 1])",
        "0 geçti, 12 başarısız",
    ] {
        assert!(o.contains(w), "{w}\n{o}");
    }
}

/// Büyük girdide uzun süren ya da sayı sınırını aşan çağrı hata değildir, not düşülür; derlenmeyen dosyada deneme olmaz.
#[test]
fn buyuk_girdi_not_duser() {
    let o = sina(
        "buyuk",
        r#"fonksiyon sayaç(n: tam) -> tam
    ister n >= 0
    sağlar sonuç == n
    değişken i = 0
    döngü i < n iken
        i += 1
    son
    döndür i
son
fonksiyon ikiKat(n: tam) -> tam
    sağlar sonuç / 2 == n
    döndür n * 2
son
fonksiyon darKoşul(d: dizi<tam>) -> tam
    ister d.uzunluk() == 6 ve d[5] == d[0] + 40
    döndür 0
son
fonksiyon tekDeğer(n: tam) -> tam
    ister n == 777777
    sağlar sonuç == n
    döndür n
son
fonksiyon hepBüyük(n: tam) -> tam
    ister n > 9000000000000000000
    döndür n * 2
son
"#,
    );
    for w in [
        "✓ sayaç:",
        "girdide çağrı bitmeden kesildi (uzun döngü ya da derin özyineleme); ör. sayaç(",
        "✓ ikiKat: 1000 girdide denendi",
        "girdide sayı sınırı aşıldı, program panikle durur; ör. ikiKat(",
        "! hepBüyük: denenmedi, hiçbir çağrı sona ulaşmadı",
        "✓ darKoşul: ",
        "koşul dar: üretilen girdilerin ",
        "✓ tekDeğer: 1 girdide denendi",
        "4 geçti, 0 başarısız",
    ] {
        assert!(o.contains(w), "{w}\n{o}");
    }
}

/// Seçmeli değerin kutusu, başka modülün açık alanlı yapısı, üretilemeyen iç tip, küçük metinle taşma, söz içinde sözlü çağrı.
#[test]
fn girdi_kurulusu() {
    let o = sina(
        "kurulus",
        r#"kullan standart/zaman
kullan standart/desen
fonksiyon tarih(t: zaman.Tarih) -> tam
    sağlar sonuç <= 0
    döndür t.gün
son
fonksiyon yanıt(y: desen.Eşleşme) -> tam
    ister doğru
    döndür 1
son
fonksiyon işlevli(h: harita<metin, fonksiyon() -> tam>) -> tam
    ister h.boşMu()
    döndür 0
son
fonksiyon seçmeli(a: metin?, b: mantık?, c: dizi<tam>?, d: ondalık?) -> mantık
    sağlar değil sonuç
    döndür a == "taş" ve b == doğru ve c == [7] ve d == 2.5
son
fonksiyon metinli(m: metin, h: harita<metin, tam>) -> tam
    ister m == "taş"
    döndür 9223372036854775807 + m.uzunluk()
son
fonksiyon iki(x: tam) -> tam
    ister x < 1000
    sağlar sonuç >= x
    sağlar yarı(sonuç) * 2 == sonuç
    eğer x == 3 ise
        döndür 3
    son
    döndür x + (x % 2)
son
fonksiyon yarı(x: tam) -> tam
    sağlar sonuç * 2 == x veya x % 2 == 1
    döndür x / 2
son
"#,
    );
    for w in [
        "✗ tarih(Tarih(yıl: 0, ay: 0, gün: 1, saat: 0, dakika: 0, saniye: 0))",
        "! yanıt: denenmedi, 'y' parametresindeki 'Eşleşme' tipinin gizli alanı var",
        "! işlevli: denenmedi, 'h' parametresinin 'harita<metin, fonksiyon() -> tam>' tipine girdi üretilemiyor",
        "✗ metinli(\"taş\", [:]): tam sayı taşması",
        "✗ iki(3): 'iki' sözünü tutmadı: sağlar yarı(sonuç) * 2 == sonuç (sonuç = 3)",
        "✓ yarı: 1000 girdide denendi",
    ] {
        assert!(o.contains(w), "{w}\n{o}");
    }
    // Seçmeli değerler ayrı ayrı da gövdeye doğru ulaşır.
    for (tip, deger) in [("metin", "\"taş\""), ("mantık", "doğru"), ("dizi<tam>", "[7]"), ("ondalık", "2.5"), ("tam", "7")] {
        let o = sina("secmeli", &format!("fonksiyon f(a: {tip}?) -> mantık\n    sağlar değil sonuç\n    döndür a == {deger}\nson\n"));
        assert!(o.contains(&format!("✗ f({deger}): 'f' sözünü tutmadı")), "{tip}\n{o}");
    }
}

/// Bütün alanların birden boş olduğu girdi de denenir (alanlar bağımsız doldurulunca bu birleşim 1000 girdide çıkmıyordu).
#[test]
fn her_sey_bosken_bozulan() {
    let o = sina(
        "bos",
        r#"yapı Başvuru
    barkod: metin
    bekleyen: metin?
    onayda: metin?
    ret: metin?
    sıra: tam?
son

fonksiyon gitsinMi(b: Başvuru, imza: metin, satışta: mantık) -> mantık
    sağlar değil sonuç veya imza != ""
    döndür b.bekleyen == yok ve b.onayda == yok ve b.ret == yok ve b.sıra == yok ve b.barkod == "" ve değil satışta
son
"#,
    );
    assert!(o.contains("✗ gitsinMi(Başvuru(barkod: \"\", bekleyen: yok, onayda: yok, ret: yok, sıra: yok), \"\", yanlış)"), "{o}");
}

/// Olası girdisi az olan fonksiyonda hepsi denenir: seyrek hata kaçmaz, tutan söz kesindir.
#[test]
fn az_girdinin_hepsi_denenir() {
    let o = sina(
        "hepsi",
        r#"çeşit Taş
    Boş
    Dolu(renk: mantık, tür: Tür)
son
çeşit Tür
    Piyon
    At
    Kale
son
yapı Kare
    taş: Taş
    işaret: mantık?
son
fonksiyon ortala(a: bayt, b: bayt) -> tam
    sağlar sonuç * 2 == a.tam() + b.tam() veya sonuç * 2 + 1 == a.tam() + b.tam()
    döndür (a.tam() + b.tam()) / 2
son
fonksiyon seyrek(a: tam8, b: bayt) -> tam
    sağlar sonuç == 0
    döndür eğer a == -77 ve b == 201 ise 1 yoksa 0 son
son
fonksiyon kareli(k: Kare, d: dizi<tam8, 1>, e: mantık) -> tam
    sağlar sonuç >= 0
    döndür 1
son
fonksiyon yarısı(a: tam8) -> tam
    ister a >= 0
    sağlar sonuç >= 0
    döndür a.tam()
son
fonksiyon genişleyen(a: tam16, b: mantık) -> tam
    sağlar sonuç >= 0
    döndür 1
son
"#,
    );
    for w in [
        "✓ ortala: olası 65536 girdinin hepsi denendi",
        "✗ seyrek(-77, 201): 'seyrek' sözünü tutmadı",
        // (1 + 2·3) taş · 3 işaret · 256 · 2
        "✓ kareli: olası 10752 girdinin hepsi denendi",
        "✓ yarısı: olası 128 girdinin hepsi denendi",
        "✓ genişleyen: 1000 girdide denendi",
        "4 geçti, 1 başarısız",
    ] {
        assert!(o.contains(w), "{w}\n{o}");
    }
}

/// Standart modülün sözleri: derleyicinin içindeki kaynak denenir.
#[test]
fn standart_moduller_sozunu_tutar() {
    for (ad, n) in [("matematik", 29), ("zaman", 7)] {
        let ad = format!("standart/{ad}");
        let out = Command::new(env!("CARGO_BIN_EXE_entobi")).args(["sına", &ad]).current_dir(std::env::temp_dir()).output().unwrap();
        let o = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && o.contains(&format!("{ad}: 0 test, {n} sözleşme")) && !o.contains('✗'), "{o}");
    }
}

/// Genel fonksiyon, kısıtını karşılayan ilk iki tiple denenir; programın kullandığı tipler de denenir.
#[test]
fn genel_fonksiyon_denenir() {
    let o = sina(
        "genel",
        r#"yapı Nokta
    x: tam
son
fonksiyon enÇok<T: Sıralanabilir>(d: dizi<T>) -> T
    ister değil d.boşMu()
    sağlar d.hepsiMi((x) => x <= sonuç)
    değişken r = d[0]
    her x d içinde
        eğer x > r ise
            r = x
        son
    son
    döndür r
son
fonksiyon ortala<T: Sayı>(d: dizi<T>) -> ondalık
    ister d.uzunluk() > 0
    sağlar sonuç <= d.enBüyük().ondalık()
    döndür d.ortalama() + 1.0
son
fonksiyon çevir<K, V>(a: K, b: V) -> dizi<K>
    sağlar sonuç.uzunluk() == 1
    döndür [a, a]
son
fonksiyon aynı<T: Eşitlenebilir>(a: T) -> T
    sağlar sonuç == a
    döndür a
son
yaz(aynı(Nokta(x: 3)))
fonksiyon sözsüz<T>(a: T) -> T
    döndür a
son
"#,
    );
    for w in [
        "0 test, 9 sözleşme\n",
        "✓ enÇok<tam>: 1000 girdide denendi",
        "✓ enÇok<metin>: 1000 girdide denendi",
        "✗ ortala<tam>([0]): 'ortala' sözünü tutmadı",
        "✗ ortala<ondalık>([0.0]): 'ortala' sözünü tutmadı",
        "✗ çevir<tam, tam>(0, 0)",
        "✗ çevir<metin, metin>(\"\", \"\")",
        "✓ aynı<Nokta>: 1000 girdide denendi",
        "✓ aynı<tam>",
        "✓ aynı<metin>",
        "5 geçti, 4 başarısız",
    ] {
        assert!(o.contains(w), "{w}\n{o}");
    }
}
