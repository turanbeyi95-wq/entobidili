//! Sayaçlı döngünün hızlı kopyası (`src/yerel/dongu.rs`) çıkıyor mu, içinde ne kalıyor? Doğruluğunu `testler/dongu_hizli.ent` ve
//! `sinav/deney/dongu_bulanik.py` sınar; bunlar kopya hiç çıkmasa da geçer. Burada sınanan hızdır.
#![cfg(all(target_arch = "x86_64", target_os = "linux"))]

use std::process::Command;

/// Hızlı kopya sayısı ve o kopyalarda kalan denetim ile bellek okuması.
fn kalan(sira: usize, kod: &str) -> (usize, usize) {
    let yol = std::env::temp_dir().join(format!("entobi-dongu-{sira}-{}", std::process::id()));
    let kaynak = yol.with_extension("ent");
    std::fs::write(&kaynak, kod).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi"))
        .arg("derle")
        .arg(&kaynak)
        .arg("-o")
        .arg(&yol)
        .env("ENTOBI_ISTATISTIK", "1")
        .output()
        .unwrap();
    let hata = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(out.status.success(), "{kod}\n{hata}");
    let _ = (std::fs::remove_file(&kaynak), std::fs::remove_file(&yol));
    let sayi = |bas: &str| -> usize {
        let s = hata.split(bas).nth(1).unwrap_or_else(|| panic!("{hata}"));
        s.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap()
    };
    (sayi("hızlı döngü: "), sayi("(kalan "))
}

#[test]
fn dongude_denetim_kalmaz() {
    // Döngünün tek deyimi ve hızlı kopyada kalması gerekenler: öğe okumaları ve toplamın taşma denetimi.
    let ornekler = [
        ("t += a[i]", 2),
        ("u += b[i] * c[i]", 2),
        ("c[p * n + i] = b[i + 1]", 1),
        ("u += c[i] + c[i + 1] + c[i + 2]", 3),
        ("c[n - i] = u", 2),
        // İç içe dizide satırın başlığı bir kez okunur; değişmeyen öğe de.
        ("u += m[p][i]", 1),
        ("u += m[p][i] * c[p]", 1),
        ("t += ps[p].l[i]", 2),
        // Alan (k.n) ondalık yazmayla değişmez.
        ("k.d[p * k.n + i] *= k.d[i - 1]", 2),
        // Yazılan tam sayı ise değişebilir: alan her turda okunur, sıra denetlenir.
        ("a[p * k.n + i] = 3", 4),
        ("ps[i].x += 1.0", 1),
        ("ps[i].x += ps[p].x", 2),
        ("y[i] = y[i + p] ^ 0x3", 1),
        ("t += q[i]", 2),
        ("t += q[i + p] * a[i]", 4),
        ("t += a[1]", 1),
        // Sondan sayılan sıra hızlı kopyada da denetlenir.
        ("t += a[-1]", 3),
        ("t += a[i % 3]", 4),
        // Koşullu okuma: parametrenin başlığı yine bir kez okunur.
        ("eğer i > 2 ise t += a[i] son", 2),
        ("t += p * n", 1),
        ("t += a.uzunluk()", 1),
    ];
    let bas = "yapı K\n    n: tam\n    d: dizi<ondalık>\nson\nyapı P\n    x: ondalık\n    y: tam\n    l: dizi<tam>\nson\n";
    for (i, (deyim, beklenen)) in ornekler.iter().enumerate() {
        let kod = format!(
            "{bas}fonksiyon f(değiştir a: dizi<tam>, b: dizi<ondalık>, değiştir c: dizi<ondalık>, m: dizi<dizi<ondalık>>, değiştir k: K, \
             değiştir ps: dizi<P>, değiştir y: dizi<bayt>, q: dilim<tam>, p: tam, n: tam) -> tam\n    değişken t = 0\n    \
             değişken u = 0.0\n    her i 0..n içinde\n        {deyim}\n    son\n    yaz(u)\n    döndür t\nson\n\
             değişken a = [1]\ndeğişken c = [1.0]\ndeğişken k = K(1, [1.0])\ndeğişken ps = [P(1.0, 1, [1])]\n\
             değişken y: dizi<bayt> = [1]\n\
             yaz(f(değiştir a, [1.0], değiştir c, [[1.0]], değiştir k, değiştir ps, değiştir y, [1], 0, 1))\n"
        );
        assert_eq!(kalan(i, &kod), (1, *beklenen), "{deyim}");
    }
    // Ana programın kendi dizileri çerçevededir; iç içe döngüde yalnız içteki kopyalanır.
    let ana = "değişken a = [1, 2]\ndeğişken b = [1.0, 2.0]\nyaz(a, b)\ndeğişken t = 0\nher j 0..2 içinde\n    her i 0..2 içinde\n        \
               a[i] = i\n        b[i] = 2.0\n        t += a[i]\n    son\nson\nyaz(t, a, b)\n";
    assert_eq!(kalan(99, ana), (1, 2));
}

/// Elle seçilmiş sınırlar yerel derlemede de sanal makinedeki gibi. (Bütün `testler/` için: `tests/yerel.rs`.)
/// Üç döngü biçimi: `a..=b`, sayacı sonda artan `döngü … iken`, sınırı her sınamada okunan. Sayı: çıkan kopya, içinde kalan.
#[test]
fn dongunun_her_bicimi() {
    let ornekler = [
        ("her i 1..=n içinde\n t += a[i]\n son", (1, 2)),
        ("değişken i = 0\n döngü i < n iken\n t += a[i]\n i += 1\n son", (1, 2)),
        ("değişken i = 0\n döngü n >= i iken\n t += a[i]\n i += 1\n son", (1, 2)),
        ("değişken i = 0\n döngü i <= n iken\n a[i] = 0\n i += p\n son", (1, 0)),
        ("değişken i = 0\n döngü i < a.uzunluk() iken\n t += a[i]\n i += 1\n son", (1, 2)),
        // Yazılan `dizi<tam>` öğesi başlığı değiştirmez.
        ("değişken i = 0\n döngü i < a.uzunluk() iken\n a[i] = 1\n i += 1\n son", (1, 0)),
        // Sayaç ortada artıyor, eksiliyor ya da artış döngüde değişiyor: kopya yok.
        ("değişken i = 0\n döngü i < n iken\n i += 1\n t += a[i]\n son", (0, 0)),
        ("değişken i = n\n döngü i > 0 iken\n t += a[i]\n i -= 1\n son", (0, 0)),
        ("değişken i = 1\n değişken k = 1\n döngü i < n iken\n t += a[i]\n k += 1\n i += k\n son", (0, 0)),
    ];
    for (i, (dongu, beklenen)) in ornekler.iter().enumerate() {
        let kod = format!(
            "fonksiyon f(değiştir a: dizi<tam>, p: tam, n: tam) -> tam\n değişken t = 0\n {dongu}\n döndür t\nson\n\
             değişken a = [1, 2, 3]\nyaz(f(değiştir a, 1, 2))\n"
        );
        assert_eq!(kalan(100 + i, &kod), *beklenen, "{dongu}");
    }
}

#[test]
fn sinirlar_yerelde_ayni() {
    let kok = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let kaynak = kok.join("testler/dongu_hizli.ent");
    let yol = std::env::temp_dir().join(format!("entobi-dongu-sinir-{}", std::process::id()));
    let entobi = |ek: &[&std::ffi::OsStr]| Command::new(env!("CARGO_BIN_EXE_entobi")).args(ek).output().unwrap();
    let sanal = entobi(&[kaynak.as_os_str()]);
    assert!(entobi(&["derle".as_ref(), kaynak.as_os_str(), "-o".as_ref(), yol.as_os_str()]).status.success());
    let yerel = Command::new(&yol).output().unwrap();
    std::fs::remove_file(&yol).unwrap();
    assert!(sanal.stdout.len() > 100);
    assert_eq!(String::from_utf8_lossy(&sanal.stdout), String::from_utf8_lossy(&yerel.stdout));
    assert_eq!((sanal.status.code(), &sanal.stderr), (yerel.status.code(), &yerel.stderr));
}
