//! Küçük fonksiyonun çağrıldığı yere yazılması (`src/yerel/yerine.rs`): açılıyor mu, açılınca çıktı, panik iletisi, çağrı
//! yığını ve çıkış kodu sanal makinedekiyle aynı mı?
#![cfg(all(target_arch = "x86_64", target_os = "linux"))]

use std::process::Command;

/// Program iki yolda aynı davranır. Dönen: açılan çağrı, yuvaya çevrilen okuma/yazma, hızlı döngü.
fn dene(sira: usize, kod: &str) -> (usize, usize, usize) {
    let yol = std::env::temp_dir().join(format!("entobi-yerine-{sira}-{}", std::process::id()));
    let kaynak = yol.with_extension("ent");
    std::fs::write(&kaynak, kod).unwrap();
    let entobi = |ek: &[&std::ffi::OsStr]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_entobi"));
        c.args(ek).env("ENTOBI_ISTATISTIK", "1").env("ENTOBI_YEREL_DENETIM", "1").output().unwrap()
    };
    let derleme = entobi(&["derle".as_ref(), kaynak.as_os_str(), "-o".as_ref(), yol.as_os_str()]);
    let ileti = String::from_utf8_lossy(&derleme.stderr).to_string();
    assert!(derleme.status.success(), "{kod}\n{ileti}");
    let yerel = Command::new(&yol).output().unwrap();
    let sanal = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(&kaynak).output().unwrap();
    let _ = (std::fs::remove_file(&kaynak), std::fs::remove_file(&yol));
    let m = |b: &[u8]| String::from_utf8_lossy(b).to_string();
    // Derleme uyarıları yalnız sanal makine koşusunda görünür.
    let hata = |b: &[u8]| m(b).find("panik: ").map_or(String::new(), |i| m(b)[i..].to_string());
    assert_eq!(m(&sanal.stdout), m(&yerel.stdout), "{kod}");
    assert_eq!((sanal.status.code(), hata(&sanal.stderr)), (yerel.status.code(), hata(&yerel.stderr)), "{kod}");
    let sayi = |bas: &str| -> usize {
        let s = ileti.split(bas).nth(1).unwrap_or_else(|| panic!("{ileti}"));
        s.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap()
    };
    (sayi("yerine açılan çağrı: "), sayi("yuvaya çevrilen "), sayi("hızlı döngü: "))
}

const BAS: &str = "\
çeşit H uygula HataTürü
    Eksi(n: tam)
    Boş
    fonksiyon mesaj(öz) -> metin
        döndür \"bozuk\"
    son
son
yapı V
    x: ondalık
    y: ondalık
    fonksiyon topla(öz, b: V) -> V
        döndür V(öz.x + b.x, öz.y + b.y)
    son
    fonksiyon iç(öz, b: V) -> ondalık
        döndür öz.x * b.x + öz.y * b.y
    son
    fonksiyon it(değiştir öz, k: ondalık)
        öz.x += k
        öz.y -= k
    son
son
yapı G
    en: tam
    d: dizi<tam>
    fonksiyon al(öz, i: tam, j: tam) -> tam
        döndür öz.d[i * öz.en + j]
    son
    fonksiyon koy(değiştir öz, i: tam, v: tam)
        öz.d[i] = v
    son
son
fonksiyon kare(x: tam) -> tam
    döndür x * x
son
fonksiyon dört(x: tam) -> tam
    döndür kare(kare(x))
son
fonksiyon böl(a: tam, b: tam) -> tam
    döndür a / b
son
fonksiyon azalt(x: tam) -> tam
    değişken y = x
    eğer y > 2 ise
        y -= 1
        döndür y
    son
    döndür -y
son
fonksiyon den(n: tam) -> tam fırlatır H
    eğer n < 0 ise
        fırlat H.Eksi(n)
    son
    eğer n == 3 ise
        fırlat H.Boş
    son
    döndür n * 2
son
fonksiyon değişTokuş(değiştir a: tam, değiştir b: tam)
    sabit t = a
    a = b
    b = t
son
fonksiyon yazıYap(n: tam) -> metin
    döndür \"n={n}\"
son
fonksiyon ilk(d: dizi<metin>) -> metin
    döndür d[0]
son
fonksiyon in(n: tam) -> tam
    eğer n == 0 ise
        döndür 0
    son
    döndür kare(n) + in(n - 1)
son
";

#[test]
fn acilan_cagri_ayni_davranir() {
    // Döngünün gövdesi; açılan çağrı, yuvaya çevrilen okuma/yazma ve hızlı döngü sayısı (hızın bozulmadığını bunlar sınar).
    let govdeler = [
        ("t += kare(i)", (1, 0, 0)),
        // İç içe: açılanın içinde de açılmıştır.
        ("t += dört(i)", (3, 0, 0)),
        ("t = kare(t % 7) + kare(i)", (2, 0, 0)),
        // Sonuç, argümanın durduğu değişkene yazılır.
        ("t = azalt(t + i)", (1, 0, 0)),
        ("t = azalt(azalt(i))", (2, 0, 1)),
        ("t += g.al(i % 2, i % 3)", (1, 3, 0)),
        ("g.koy(i, t)\n        t += g.d[i]", (1, 2, 0)),
        ("v = v.topla(V(1.0, i.ondalık()))\n        u += v.iç(v)", (2, 10, 0)),
        // Kaynağı ve hedefi aynı yapı.
        ("v = v.topla(v)", (1, 6, 0)),
        ("v.it(0.5)\n        u += v.x", (1, 4, 0)),
        ("değişTokuş(değiştir t, değiştir k)\n        k += i", (1, 4, 0)),
        ("t += den(i - 2) yakala _ => 100", (1, 6, 0)),
        ("t += yazıYap(i).uzunluk()", (1, 0, 0)),
        ("t += ilk([\"a\", \"bcd\"]).uzunluk()", (1, 2, 0)),
        // Özyinelemeden ulaşılan yerde açılmaz, dışında açılır.
        ("t += in(i) + kare(i)", (1, 0, 0)),
        // Panikler: ileti, satır ve bütün çağıranlar.
        ("t += böl(i, 4 - i)", (1, 0, 0)),
        ("t += kare(i * 1000000000)", (1, 0, 0)),
        ("t += dört(i * 30000)", (3, 0, 0)),
        ("t += g.al(i, 1)", (1, 3, 0)),
        ("g.koy(i + 3, 1)", (1, 2, 1)),
    ];
    for (i, (govde, beklenen)) in govdeler.iter().enumerate() {
        // Aynı döngü fonksiyonda, ana programda ve görevde.
        let dongu = format!(
            "değişken t = 1\n    değişken k = 5\n    değişken u = 0.0\n    değişken v = V(1.0, 2.0)\n    \
             değişken g = G(3, [1, 2, 3, 4, 5, 6])\n    her i 0..6 içinde\n        {govde}\n    son\n    yaz(t, k, u, v, g)\n"
        );
        let n = dene(3 * i, &format!("{BAS}fonksiyon f()\n    {dongu}son\nf()\n"));
        assert_eq!(n, *beklenen, "{govde}");
        dene(3 * i + 1, &format!("{BAS}{}", dongu.replace("\n    ", "\n")));
        dene(3 * i + 2, &format!("{BAS}fonksiyon f() -> tam\n    {dongu}    döndür t\nson\nsabit g1 = başlat f()\nyaz(g1.sonuç())\n"));
    }
}

#[test]
fn hata_kanali_ve_izi() {
    let kod = format!(
        "{BAS}fonksiyon hepsi(n: tam) -> tam fırlatır H\n    değişken t = 0\n    her i 0..n içinde\n        t += dene den(i)\n    son\n    \
         döndür t\nson\nher n [2, 3, 5] içinde\n    eşle hepsi(n)\n        Tamam(v) => yaz(v)\n        Hatalı(h) => yaz(h)\n    son\nson\n"
    );
    dene(1000, &kod);
}

/// Döngü dışında yalnız çok küçük fonksiyon açılır.
#[test]
fn dongu_disinda() {
    let kod = |govde: &str| format!("{BAS}fonksiyon f(x: tam)\n    {govde}\nson\nf(3)\n");
    // `f` de küçüktür: ana programda açılır.
    assert_eq!(dene(2000, &kod("yaz(kare(x))")).0, 2);
    // On dört işlem: döngüde açılır, dışında açılmaz.
    let uzun = "fonksiyon uzun(x: tam) -> tam\n    döndür x * 3 + x * 5 - x * 7 + x * 11 - x * 13 + x * 17 - x * 19 + x\nson\n";
    assert_eq!(dene(2001, &format!("{uzun}{}", kod("yaz(uzun(x))"))).0, 1);
    assert_eq!(dene(2002, &format!("{uzun}{}", kod("her i 0..x içinde\n        yaz(uzun(i))\n    son\n    yaz(uzun(x))"))).0, 1);
}

/// Özyineleme sınırı açmadan etkilenmez.
#[test]
fn derinlik() {
    let kod = format!("{BAS}her i 0..3 içinde\n    yaz(in(100000 + i), kare(i))\nson\n");
    dene(1001, &kod);
    // Sınırın tam yeri de aynıdır: açılan çağrı bir kat eksik saydırmaz.
    let sinir = "\nher i 0..20 içinde\n    yaz(f(199985 + i))\nson\n";
    dene(1003, &format!("{BAS}fonksiyon f(n: tam) -> tam\n    döndür in(n)\nson{sinir}"));
    dene(1004, &format!("{BAS}{}", sinir.replace("f(", "in(")));
    dene(1002, "fonksiyon f(n: tam) -> tam\n    döndür f(n + 1) + 1\nson\nyaz(f(0))\n");
}
