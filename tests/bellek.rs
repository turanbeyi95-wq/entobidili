//! Ham bellek (öneri 009, §7): `testler/bellek/*.ent` yalnız yerel derlemede çalışır; sanal makine onları reddeder.
//!
//! Her program boş bir klasörde, `veri.bin` ile (8192 bayt, i. bayt i % 251) bellek denetimi açık koşulur.
//!   `//> metin`                 beklenen çıktı satırı
//!   `//! panik: metin`          program bu iletiyle panikler
//!   `//! dosya: konum onaltılı` program bitince `veri.bin`de o konumda bu baytlar vardır
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::path::{Path, PathBuf};
use std::process::Command;

const ENTOBI: &str = env!("CARGO_BIN_EXE_entobi");

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("entobi-bellek-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn check(path: &Path, dir: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).unwrap();
    let all = |p: &str| text.lines().filter_map(|l| l.strip_prefix(p)).map(String::from).collect::<Vec<_>>();
    let (want, panics, files) = (all("//> "), all("//! panik: "), all("//! dosya: "));

    let vm = Command::new(ENTOBI).arg(path).current_dir(dir).output().unwrap();
    let err = String::from_utf8_lossy(&vm.stderr).into_owned();
    if vm.status.code() != Some(1) || !vm.stdout.is_empty() || !err.contains("yalnız derlenerek çalışır") {
        return Err(format!("sanal makine reddetmedi: {:?}\n{err}", vm.status));
    }

    let data = dir.join("veri.bin");
    std::fs::write(&data, (0..8192).map(|i| (i % 251) as u8).collect::<Vec<_>>()).unwrap();
    let prog = dir.join("program");
    let b = Command::new(ENTOBI).env("ENTOBI_YEREL_DENETIM", "1").arg("derle").arg(path).arg("-o").arg(&prog).output().unwrap();
    if !b.status.success() {
        return Err(format!("derlenmedi:\n{}", String::from_utf8_lossy(&b.stderr)));
    }
    let r = Command::new(&prog).current_dir(dir).output().unwrap();
    let (out, err) = (String::from_utf8_lossy(&r.stdout).into_owned(), String::from_utf8_lossy(&r.stderr).into_owned());
    if out.lines().collect::<Vec<_>>() != want {
        return Err(format!("çıktı farklı:\nbeklenen: {want:#?}\nbulunan:\n{out}\n{err}"));
    }
    let code = if panics.is_empty() { 0 } else { entobi::surucu::PANIC_EXIT };
    if r.status.code() != Some(code) || panics.iter().any(|p| !err.contains(&format!("panik: {p}"))) {
        return Err(format!("çıkış {:?}, beklenen {code} {panics:?}:\n{err}", r.status));
    }
    let bytes = std::fs::read(&data).unwrap();
    for f in files {
        let (at, hex) = f.split_once(' ').unwrap();
        let at: usize = at.parse().unwrap();
        let got: String = bytes[at..at + hex.len() / 2].iter().map(|b| format!("{b:02x}")).collect();
        if got != hex {
            return Err(format!("dosyanın {at}. baytı: beklenen {hex}, bulunan {got}"));
        }
    }
    Ok(())
}

#[test]
fn ham_bellek_programlari() {
    let dir = folder("program");
    let mut files: Vec<_> =
        std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("testler/bellek")).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    assert!(files.len() >= 9);
    let bad: Vec<_> = files.iter().filter_map(|f| check(f, &dir).err().map(|e| format!("=== {} ===\n{e}", f.display()))).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// `denetle --güvensiz`: kullanılan modüllerinki dahil bütün gerekçeler, yerleriyle.
#[test]
fn gerekceler_listelenir() {
    let dir = folder("liste");
    std::fs::write(dir.join("entobi.proje"), "").unwrap();
    std::fs::write(
        dir.join("m.ent"),
        "açık güvensiz fonksiyon ham(x: tam) -> tam\n    döndür x\nson\nfonksiyon hiç<T>(x: T) -> tam\n    döndür güvensiz \"çağrılmayan\" ham(1)\nson\n",
    )
    .unwrap();
    std::fs::write(dir.join("p.ent"), "kullan \"m\"\nyaz(\"{güvensiz \"metin içi\" m.ham(1)}\")\nyaz(\"güvensiz\", \"metin\")\n").unwrap();
    let r = Command::new(ENTOBI).args(["denetle", "--güvensiz", "p.ent"]).current_dir(&dir).output().unwrap();
    let out = String::from_utf8_lossy(&r.stdout).into_owned();
    let mut lines: Vec<_> = out.lines().map(|l| l.rsplit('/').next().unwrap()).collect();
    lines.sort();
    assert_eq!(lines, ["m.ent:5:12: çağrılmayan", "p.ent:2:7: metin içi"], "{}", String::from_utf8_lossy(&r.stderr));
    assert!(r.status.success());
    std::fs::remove_dir_all(&dir).unwrap();
}
