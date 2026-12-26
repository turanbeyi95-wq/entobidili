//! Çıkış kodları (öneri 001): başarı 0, en dış düzeye ulaşan hata 1, panik (çalışma hataları dahil) 101.

use std::process::Command;

fn run(name: &str, src: &str) -> (i32, String) {
    let dir = std::env::temp_dir().join(format!("entobi-cikis-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.ent"));
    std::fs::write(&path, src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(&path).output().expect("entobi başlatılamadı");
    let _ = std::fs::remove_dir_all(&dir);
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stderr).to_string())
}

#[test]
fn cikis_kodlari() {
    let oku =
        "fonksiyon oku(a: metin) -> metin fırlatır Hata\n    eğer a == \"\" ise\n        fırlat \"boş\"\n    son\n    döndür a\nson\n";
    assert_eq!(run("basari", &format!("{oku}yaz(dene oku(\"x\"))\n")).0, 0);

    let (kod, err) = run("hata", &format!("{oku}yaz(dene oku(\"\"))\n"));
    assert_eq!(kod, 1, "{err}");
    assert!(err.starts_with("hata: boş"), "{err}");

    let (kod, err) = run("panik", "panik(\"olmamalıydı\")\n");
    assert_eq!(kod, 101, "{err}");
    assert!(err.starts_with("panik: olmamalıydı"), "{err}");

    // Çalışma hataları programcı hatasıdır: panik (öneri 001, 4.9).
    let (kod, err) = run("sinir", "değişken d = [1]\nyaz(d[3])\n");
    assert_eq!(kod, 101, "{err}");
    assert!(err.starts_with("panik: dizi sınırı aşıldı"), "{err}");

    // En dış düzeyde 'fırlat' programı hatayla bitirir.
    let (kod, err) = run("firlat", "fırlat \"olmadı\"\n");
    assert_eq!(kod, 1, "{err}");
    assert!(err.starts_with("hata: olmadı"), "{err}");
}
