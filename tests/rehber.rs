//! Yapay zekâ rehberindeki (`belgeler/YAPAY_ZEKA_REHBERI.md`) her örnek çalışır ve `//>` satırlarındaki çıktıyı uyarısız verir.
//! `// dosya: <yol>` ile başlayan art arda bloklar tek projedir; `ana.ent` koşulur.

use std::process::{Command, Stdio};

#[test]
fn yapay_zeka_rehberi() {
    let kok = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let metin = std::fs::read_to_string(kok.join("belgeler/YAPAY_ZEKA_REHBERI.md")).unwrap();
    let d = std::env::temp_dir().join(format!("entobi-rehber-{}", std::process::id()));
    let mut kosulan = 0;
    for blok in metin.split("\n```entobi\n").skip(1) {
        let kod = blok.split("\n```").next().unwrap();
        let ad = kod.lines().next().and_then(|s| s.strip_prefix("// dosya: ")).unwrap_or("ana.ent");
        let yol = d.join(ad);
        std::fs::create_dir_all(yol.parent().unwrap()).unwrap();
        std::fs::write(&yol, kod).unwrap();
        if ad != "ana.ent" {
            continue;
        }
        let o = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("ana.ent").current_dir(&d).stdin(Stdio::null()).output().unwrap();
        let beklenen: Vec<&str> = kod.lines().filter_map(|s| s.trim().strip_prefix("//> ")).collect();
        let cikti = String::from_utf8(o.stdout).unwrap();
        let hata = String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success() && hata.is_empty(), "{kod}\n{hata}");
        assert_eq!(cikti.lines().map(str::trim_end).collect::<Vec<_>>(), beklenen, "{kod}");
        kosulan += 1;
    }
    let _ = std::fs::remove_dir_all(&d);
    assert_eq!(kosulan, 6, "örnek sayısı değiştiyse buradaki sayıyı da değiştirin");
}
