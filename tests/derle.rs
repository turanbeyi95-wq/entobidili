//! `entobi derle` komutu: çıktı adı, var olan dosyanın korunması, çalışan programın yeniden derlenmesi, argüman hataları.
//! Üretilen programın doğruluğu `yerel.rs`te sınanır.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("entobi-derle-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn derle(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let o: Output = Command::new(env!("CARGO_BIN_EXE_entobi")).current_dir(dir).arg("derle").args(args).output().unwrap();
    assert!(o.stdout.is_empty(), "derle standart çıktıya yazmaz");
    (o.status.code(), String::from_utf8(o.stderr).unwrap())
}

fn run(dir: &Path, prog: &str) -> String {
    String::from_utf8(Command::new(dir.join(prog)).output().unwrap().stdout).unwrap()
}

#[test]
fn cikti_adi() {
    let d = folder("ad");
    std::fs::create_dir(d.join("alt")).unwrap();
    std::fs::write(d.join("alt/selam.ent"), "yaz(\"selam\", argümanlar())\n").unwrap();
    // Ad verilmezse çalışılan klasörde, kaynağın adıyla.
    let (code, err) = derle(&d, &["alt/selam.ent"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(err.starts_with("derlendi: ./selam ("), "{err}");
    assert_eq!(run(&d, "selam"), "selam []\n");
    assert_ne!(d.join("selam").metadata().unwrap().permissions().mode() & 0o100, 0);
    // -o önce ya da sonra
    for args in [["alt/selam.ent", "-o", "alt/s1"], ["-o", "alt/s1", "alt/selam.ent"]] {
        assert_eq!(derle(&d, &args), (Some(0), err.replace("./selam", "alt/s1")));
        assert_eq!(run(&d, "alt/s1"), "selam []\n");
    }
    // .ent uzantısı yoksa ad tahmin edilmez (kaynağın üstüne yazardı).
    std::fs::copy(d.join("alt/selam.ent"), d.join("betik")).unwrap();
    let (code, err) = derle(&d, &["betik"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("çıktı adını yazın"), "{err}");
    assert_eq!(derle(&d, &["betik", "-o", "s2"]).0, Some(0));
    let left: Vec<_> =
        std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).filter(|n| n.to_string_lossy().starts_with('.')).collect();
    assert!(left.is_empty(), "geçici dosya kaldı: {left:?}");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn var_olan_dosya_korunur() {
    let d = folder("koru");
    let src = "yaz(1)\n";
    std::fs::write(d.join("a.ent"), src).unwrap();
    std::fs::write(d.join("a"), "notlarım").unwrap();
    std::fs::create_dir(d.join("k")).unwrap();
    for (args, want) in [
        (&["a.ent"][..], "'a' var ve bir program değil"),
        (&["a.ent", "-o", "a.ent"], "'a.ent' var ve bir program değil"),
        (&["a.ent", "-o", "k"], "'k' bir klasör"),
        (&["a.ent", "-o", "yok/b"], "'yok/b' yazılamadı"),
        (&["yok.ent"], "'yok.ent' okunamadı"),
    ] {
        let (code, err) = derle(&d, args);
        assert_eq!(code, Some(1), "{args:?}");
        assert!(err.contains(want), "{args:?}: {err}");
    }
    assert_eq!(std::fs::read_to_string(d.join("a")).unwrap(), "notlarım");
    assert_eq!(std::fs::read_to_string(d.join("a.ent")).unwrap(), src);
    // Boş dosyanın (mktemp gibi) üstüne yazılır; özel dosya yerinde kalır.
    std::fs::write(d.join("a"), "").unwrap();
    assert_eq!(derle(&d, &["a.ent"]).0, Some(0));
    assert_eq!(run(&d, "a"), "1\n");
    assert_eq!(derle(&d, &["a.ent", "-o", "/dev/null"]).0, Some(0));
    assert!(!Path::new("/dev/null").metadata().unwrap().is_file());
    // Hatalı program eski çıktıyı bozmaz.
    std::fs::write(d.join("a.ent"), "yaz(x)\n").unwrap();
    assert_eq!(derle(&d, &["a.ent"]).0, Some(1));
    assert_eq!(run(&d, "a"), "1\n");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn calisirken_yeniden_derlenir() {
    let d = folder("calisan");
    std::fs::write(d.join("a.ent"), "yaz(oku() ?? \"\")\nyaz(\"eski\")\n").unwrap();
    assert_eq!(derle(&d, &["a.ent"]).0, Some(0));
    use std::process::Stdio;
    let mut p = Command::new(d.join("a")).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    std::fs::write(d.join("a.ent"), "yaz(\"yeni\")\n").unwrap();
    let (code, err) = derle(&d, &["a.ent"]);
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(run(&d, "a"), "yeni\n");
    drop(p.stdin.take());
    assert_eq!(String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap(), "\neski\n");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn hatali_kullanim() {
    let d = folder("kullanim");
    for (args, want) in [
        (&[][..], "derlenecek dosyayı yazın"),
        (&["a.ent", "-o"], "'-o' ardından çıktı adını yazın"),
        (&["a.ent", "-o", ""], "'-o' ardından çıktı adını yazın"),
        (&["a.ent", "-o", "x", "-o", "y"], "'-o' iki kez yazıldı"),
        (&["a.ent", "--hızlı"], "bilinmeyen bayrak '--hızlı'"),
        (&["a.ent", "b"], "fazladan argüman 'b'"),
    ] {
        let (code, err) = derle(&d, args);
        assert_eq!(code, Some(2), "{args:?}");
        assert!(err.contains(want), "{args:?}: {err}");
    }
    std::fs::remove_dir_all(&d).unwrap();
}
