//! LLM sınavı görevleri (`sinav/gorevler/*`): her görevin Entobi başvuru çözümü bütün vakalarda beklenen
//! çıktıyı verir. Beklenen çıktılar Python başvurusundan üretildi (`python3 sinav/dogrula.py --uret`).
//! Bu test kırılırsa ya dilin anlamı yanlışlıkla değişti ya da görev yeni anlama göre güncellenmeli
//! (`belgeler/LLM_SINAVI.md` §3). Kütüphane sözleşmesinin olumsuz denetimleri `sinav/dogrula.py`'dedir.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Vaka başına süre sınırı (hata ayıklama derlemesi yavaştır; koşucu sürüm derlemesinde 10 sn kullanır).
const LIMIT: Duration = Duration::from_secs(60);

fn copy_tree(src: &Path, dst: &Path) {
    if !src.is_dir() {
        return;
    }
    for entry in std::fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        let target = dst.join(path.file_name().unwrap());
        if path.is_dir() {
            std::fs::create_dir_all(&target).unwrap();
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

/// Satır sonu boşlukları ve sondaki boş satırlar atılır (`sinav/ortak.py` `normalize` ile aynı).
fn normalize(s: &str) -> String {
    let mut lines: Vec<&str> = s.split('\n').map(|l| l.trim_end()).collect();
    while lines.last() == Some(&"") {
        lines.pop();
    }
    lines.join("\n")
}

fn natural_key(name: &str) -> (u64, String) {
    let digits: String = name.chars().take_while(|c| c.is_ascii_digit()).collect();
    (digits.parse().unwrap_or(u64::MAX), name.to_string())
}

fn check_task(dir: &Path, exe: &str) -> Vec<String> {
    let name = dir.file_name().unwrap().to_string_lossy().to_string();
    let work = std::env::temp_dir().join(format!("entobi-sinav-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    copy_tree(&dir.join("cozum"), &work);
    copy_tree(&dir.join("surucu"), &work);
    let mut cases: Vec<PathBuf> = std::fs::read_dir(dir.join("vakalar"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "girdi"))
        .collect();
    cases.sort_by_key(|p| natural_key(&p.file_stem().unwrap().to_string_lossy()));
    let mut failures = Vec::new();
    for case in cases {
        let stem = case.file_stem().unwrap().to_string_lossy().to_string();
        let input = std::fs::read_to_string(&case).unwrap();
        let expected = std::fs::read_to_string(case.with_extension("beklenen")).unwrap_or_default();
        let args: Vec<String> =
            std::fs::read_to_string(case.with_extension("argumanlar")).map(|s| s.lines().map(String::from).collect()).unwrap_or_default();
        let mut child = Command::new(exe)
            .arg("ana.ent")
            .args(&args)
            .current_dir(&work)
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("entobi başlatılamadı");
        let mut stdin = child.stdin.take().unwrap();
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
        let mut out_pipe = child.stdout.take().unwrap();
        let mut err_pipe = child.stderr.take().unwrap();
        let out_reader = std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = out_pipe.read_to_end(&mut b);
            b
        });
        let err_reader = std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = err_pipe.read_to_end(&mut b);
            b
        });
        let start = Instant::now();
        let status = loop {
            if let Some(st) = child.try_wait().unwrap() {
                break Some(st);
            }
            if start.elapsed() > LIMIT {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let _ = writer.join();
        let stdout = out_reader.join().unwrap();
        let stderr = err_reader.join().unwrap();
        let got = String::from_utf8_lossy(&stdout).replace("\r\n", "\n");
        let Some(status) = status else {
            failures.push(format!("{name} vaka {stem}: {} sn içinde bitmedi", LIMIT.as_secs()));
            continue;
        };
        if !status.success() {
            failures.push(format!("{name} vaka {stem}: çıkış {:?}\n{}", status.code(), String::from_utf8_lossy(&stderr)));
        } else if normalize(&got) != normalize(&expected) {
            failures.push(format!("{name} vaka {stem}: çıktı farklı\nbeklenen:\n{expected}\nbulunan:\n{got}"));
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    failures
}

#[test]
fn sinav_cozumleri() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("sinav/gorevler");
    let exe = env!("CARGO_BIN_EXE_entobi");
    let mut tasks: Vec<PathBuf> =
        std::fs::read_dir(&root).unwrap().map(|e| e.unwrap().path()).filter(|p| p.join("bilgi.json").exists()).collect();
    tasks.sort();
    assert!(!tasks.is_empty(), "sinav/gorevler boş");
    let failures: Vec<String> = tasks.iter().flat_map(|t| check_task(t, exe)).collect();
    assert!(failures.is_empty(), "{} vaka başarısız:\n{}", failures.len(), failures.join("\n\n"));
}
