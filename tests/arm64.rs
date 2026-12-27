//! `entobi derle --hedef arm64` (öneri 041). Öykünücü (qemu-user) kuruluysa programlar koşulur: çıktı, hata iletisi ve çıkış kodu sanal
//! makineninki; kurulu değilse yalnız dosyanın biçimine bakılır. Geniş sınama: `sinav/deney/arm64_sina.py`.
#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};

const ENTOBI: &str = env!("CARGO_BIN_EXE_entobi");

#[test]
fn arm64_ile_makine_ayni() {
    let dir = std::env::temp_dir().join(format!("entobi-arm64-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let emulator = Command::new("qemu-aarch64").arg("--version").output().is_ok_and(|o| o.status.success());
    let mut files: Vec<_> = std::fs::read_dir("testler/yerel").unwrap().map(|e| e.unwrap().path()).collect();
    files.extend(["olcum/dizi.ent".into(), "olcum/nesne.ent".into(), "testler/deger/gorev_panik.ent".into()]);
    // Öykünücünün kendi görev belleğini de sayar.
    files.retain(|f| !f.ends_with("gorev_bellek.ent"));
    files.sort();
    let one = |f: &Path| {
        let out = dir.join(f.file_stem().unwrap());
        let b = Command::new(ENTOBI)
            .env("ENTOBI_YEREL_DENETIM", "1")
            .args(["derle", "--hedef", "arm64"])
            .arg(f)
            .arg("-o")
            .arg(&out)
            .output()
            .unwrap();
        assert!(b.status.success(), "{}: {}", f.display(), String::from_utf8_lossy(&b.stderr));
        let head = std::fs::read(&out).unwrap();
        // ELF, 64 bit, küçük uç; makine numarası 183 (AArch64).
        assert!(head.starts_with(b"\x7fELF\x02\x01") && head[18..20] == [183, 0], "{}", f.display());
        if !emulator {
            return;
        }
        let show = |o: Output| {
            // Derleme uyarıları yalnız sanal makine koşusunda görünür.
            let err = String::from_utf8_lossy(&o.stderr).into_owned();
            let at = |k: &str| if err.starts_with(k) { Some(0) } else { err.find(&format!("\n{k}")).map(|i| i + 1) };
            let err = at("panik: ").or(at("hata: ")).map_or(String::new(), |i| err[i..].to_string());
            (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), err)
        };
        let (n, v) = (Command::new("qemu-aarch64").arg(&out).output().unwrap(), Command::new(ENTOBI).arg(f).output().unwrap());
        assert_eq!(show(n), show(v), "{}", f.display());
    };
    std::thread::scope(|s| {
        for part in files.chunks(files.len().div_ceil(4)) {
            s.spawn(|| part.iter().for_each(|f| one(f)));
        }
    });
    std::fs::remove_dir_all(&dir).unwrap();
}
