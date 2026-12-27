//! Yinelenen işin silinmesi (`src/yerel/tekrar.rs`): hangi yazımda kaç hesap, denetim ve okuma siliniyor? Doğruluğunu `testler/tekrar.ent`
//! ile `sinav/deney/dongu_bulanik.py` sınar; bunlar hiçbir şey silinmese de geçer. Burada sınanan hız ve silinmemesi gerekendir.
#![cfg(all(target_arch = "x86_64", target_os = "linux"))]

use std::process::Command;

fn silinen(sira: usize, govde: &str) -> usize {
    let kod = format!(
        "yapı K\n    n: tam\n    m: tam\n    d: dizi<tam>\nson\nfonksiyon boş(değiştir k: K)\n    her i 0..k.n içinde\n        k.d.ekle(i)\n    son\n    \
         yaz(k.n)\nson\nfonksiyon f(değiştir a: dizi<tam>, değiştir k: K, ks: dizi<K>, u: dizi<ondalık>, i: tam, j: tam) -> tam\n    değişken t = 0\n    \
         {govde}\n    döndür t\nson\nyaz(f(değiştir [1, 2], değiştir K(1, 1, [3]), [K(1, 1, [3])], [1.0], 0, 0))\n"
    )
    .replace("değiştir [1, 2], değiştir K(1, 1, [3])", "değiştir aa, değiştir kk")
    .replace("\nyaz(f(", "\ndeğişken aa = [1, 2]\ndeğişken kk = K(1, 1, [3])\nboş(değiştir kk)\nyaz(f(");
    let yol = std::env::temp_dir().join(format!("entobi-tekrar-{sira}-{}", std::process::id()));
    let kaynak = yol.with_extension("ent");
    std::fs::write(&kaynak, &kod).unwrap();
    let ikili = env!("CARGO_BIN_EXE_entobi");
    let out = Command::new(ikili).arg("derle").arg(&kaynak).arg("-o").arg(&yol).env("ENTOBI_ISTATISTIK", "1").output().unwrap();
    let hata = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(out.status.success(), "{kod}\n{hata}");
    let _ = (std::fs::remove_file(&kaynak), std::fs::remove_file(&yol));
    let s = hata.split("silinen yineleme: ").nth(1).unwrap_or_else(|| panic!("{hata}"));
    s.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap()
}

#[test]
fn yinelenen_is_silinir() {
    // Aynı işi yapmayan yazım: ölçülecek sayının tabanı (`boş` ve ana program).
    let taban = silinen(0, "t = a[i]");
    let ornekler = [
        // Başlığın iki okuması ve denetim; değerin kendisi yine okunur.
        ("a[i] = a[i] + 1", 3),
        ("t = a[i]\n    t += a[i]", 3),
        ("t = ks[i].n + ks[i].m", 5),
        // Koşulun iki yanı da ilkinden geçmiştir.
        ("t = a[i]\n    eğer j > 0 ise\n        t += a[i]\n    yoksa\n        t -= a[i]\n    son", 6),
        // Öğeye yazmak dizinin başlığını değiştirmez: ikinci erişim başlığı okumaz, sırayı denetler.
        ("a[i] = 1\n    a[j] = 2", 2),
        // Yazma, okunan alanı değiştirebilir: yeniden okunur.
        ("t = k.n\n    k.m = 5\n    t += k.n", 0),
        // Araya çağrı girer: dizi büyümüş olabilir.
        ("t = k.d[i]\n    boş(değiştir k)\n    t += k.d[i]", 0),
        // Yalnız bir yolda hesaplanan, sonrasında kullanılmaz.
        ("eğer j > 0 ise\n        t = a[i]\n    son\n    t += a[i]", 0),
        // Sıra değişti: başlık yeniden okunmaz, denetim yinelenir.
        ("değişken x = i\n    t = a[x]\n    x = j\n    t += a[x]", 2),
    ];
    for (n, (govde, beklenen)) in ornekler.iter().enumerate() {
        assert_eq!(silinen(n + 1, govde) as i64 - taban as i64, *beklenen, "{govde}");
    }
}
