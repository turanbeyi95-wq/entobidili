//! `testler/` klasöründeki her `.ent` dosyasını çalıştırır ve çıktıyı
//! dosyadaki beklentilerle karşılaştırır.
//!
//! Biçim:
//!   `//> metin`      beklenen çıktı satırı (sırayla)
//!   `//! hata: xyz`  derleme ya da çalışma hatası (panik) beklenir ve mesaj "xyz" içerir (n kez yazıldıysa en az n kez);
//!                    `//>` satırları varsa hatadan önceki çıktı onlarla aynı olmalı
//!   `//! hata sayısı: n` derleme hatalarının sayısı tam `n` olmalı (yersiz ikinci hata yakalansın)
//!   `//! uyarı: xyz` derleme uyarısı beklenir: her satır ayrı bir uyarıyla eşleşir (JSON satırı "xyz"
//!                    içerir) ve fazladan uyarı olmaz. Satır yoksa uyarılara bakılmaz.

use std::path::Path;

fn check_file(path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).unwrap();
    let mut expected = Vec::new();
    let mut expect_errors = Vec::new();
    let mut expect_warnings = Vec::new();
    let mut error_count = None;
    for line in text.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("//> ") {
            expected.push(rest.to_string());
        } else if t == "//>" {
            expected.push(String::new());
        } else if let Some(rest) = t.strip_prefix("//! hata sayısı: ") {
            error_count = rest.trim().parse::<usize>().ok();
        } else if let Some(rest) = t.strip_prefix("//! hata: ") {
            expect_errors.push(rest.to_string());
        } else if let Some(rest) = t.strip_prefix("//! uyarı: ") {
            expect_warnings.push(rest.to_string());
        }
    }
    if !expect_warnings.is_empty() {
        let warns = entobi::surucu::check_json(path, &text).map_err(|e| format!("uyarı beklenirken derleme hatası:\n{e}"))?;
        let mut left: Vec<&str> = warns.lines().collect();
        for x in &expect_warnings {
            match left.iter().position(|w| w.contains(x.as_str())) {
                Some(i) => {
                    left.remove(i);
                }
                None => return Err(format!("'{x}' uyarısı yok. Uyarılar:\n{warns}")),
            }
        }
        if !left.is_empty() {
            return Err(format!("beklenmeyen uyarı:\n{}", left.join("\n")));
        }
    }
    let name = path.file_name().unwrap().to_string_lossy().to_string();
    let _ = &name;
    match entobi::surucu::run_capture_file(path) {
        Ok(out) => {
            if !expect_errors.is_empty() {
                return Err(format!("hata bekleniyordu ({:?}) ama program başarıyla bitti. Çıktı:\n{out}", expect_errors));
            }
            let got: Vec<&str> = out.lines().collect();
            if got != expected {
                let mut msg = String::from("çıktı farklı:\n");
                let n = got.len().max(expected.len());
                for i in 0..n {
                    let g = got.get(i).copied().unwrap_or("<yok>");
                    let e = expected.get(i).map(|s| s.as_str()).unwrap_or("<yok>");
                    let mark = if g == e { "  " } else { "✗ " };
                    msg.push_str(&format!("{mark}{i:3}: beklenen: {e:?}\n     bulunan:  {g:?}\n"));
                }
                return Err(msg);
            }
            Ok(())
        }
        Err(e) => {
            if expect_errors.is_empty() {
                return Err(format!("beklenmeyen hata:\n{e}"));
            }
            for x in &expect_errors {
                let want = expect_errors.iter().filter(|y| *y == x).count();
                if e.matches(x.as_str()).count() < want {
                    return Err(format!("hata mesajında '{x}' {want} kez geçmiyor:\n{e}"));
                }
            }
            let given = e.lines().filter(|l| l.starts_with("hata[")).count();
            if error_count.is_some_and(|n| n != given) {
                return Err(format!("{given} hata verildi, {} bekleniyordu:\n{e}", error_count.unwrap()));
            }
            // Çalışma sırasında biten programda hatadan önceki çıktı da beklenenle aynı olmalı.
            let got: Vec<&str> = e.lines().take(expected.len()).collect();
            if !expected.is_empty() && got != expected {
                return Err(format!("hatadan önceki çıktı farklı:\nbeklenen: {expected:?}\nbulunan:  {got:?}"));
            }
            Ok(())
        }
    }
}

#[test]
fn ornek_programlar() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("testler");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ent"))
        .collect();
    files.sort();
    let mut failures = Vec::new();
    for f in &files {
        // Komut satırıyla aynı koşul: geniş yığınlı iş parçacığı (main.rs).
        let path = f.clone();
        let r = std::thread::Builder::new().stack_size(256 << 20).spawn(move || check_file(&path)).unwrap().join();
        let r = r.unwrap_or_else(|_| Err("panik".to_string()));
        if let Err(e) = r {
            failures.push(format!("=== {} ===\n{e}", f.display()));
        }
    }
    assert!(!files.is_empty());
    if !failures.is_empty() {
        panic!("{} / {} test başarısız:\n\n{}", failures.len(), files.len(), failures.join("\n"));
    }
    eprintln!("{} örnek program geçti", files.len());
}
