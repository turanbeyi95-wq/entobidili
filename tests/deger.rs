//! Öneri 005: değer anlamının değişmez testleri. `testler/deger/*.ent` dosyaları derlenmiş `entobi`
//! ikilisiyle ayrı süreçte koşulur, hem olağan hem çöp toplayıcı stres kipinde (`ENTOBI_GC_STRES=1`).
//! Biçim `ornekler.rs` ile aynı: `//> satır`.
//! `//! hata: parça`: program derlenmez; değer kipindeki her hata bir satırla eşleşmeli (öneri 005, 4.10).
//! `//! panik: parça`: program beklenen çıktıdan sonra bu metni taşıyan bir panikle biter.
//! `ORTAK` listesindeki `testler/*.ent` dosyaları burada stres kipinde de koşar.

use std::path::Path;
use std::process::Command;

/// Stres kipinde de koşulan olağan testler.
const ORTAK: &[&str] = &["degistir.ent"];

/// `cekirdek_*.ent` dosyaları deneysel `çekirdek` profilinde koşar (öneri 005 D4).
fn command(path: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_entobi"));
    if path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("cekirdek_")) {
        cmd.env("ENTOBI_PROFIL", "çekirdek");
    }
    cmd
}

fn denetle_json(path: &Path) -> Result<String, String> {
    let out = command(path).args(["denetle", "--json"]).arg(path).output().map_err(|e| format!("denetlenemedi: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Her parça bir satırla eşleşmeli, eşleşmeyen satır kalmamalı.
fn match_lines(want: &[&str], mut left: Vec<&str>, what: &str, json: &str) -> Result<(), String> {
    for w in want {
        match left.iter().position(|l| l.contains(w)) {
            Some(i) => {
                left.remove(i);
            }
            None => return Err(format!("'{w}' {what} yok:\n{json}")),
        }
    }
    if !left.is_empty() {
        return Err(format!("beklenmeyen {what}:\n{}", left.join("\n")));
    }
    Ok(())
}

fn run(path: &Path, stress: bool) -> Result<(), String> {
    let text = std::fs::read_to_string(path).unwrap();
    let errs: Vec<&str> = text.lines().filter_map(|l| l.trim_start().strip_prefix("//! hata: ")).collect();
    if !errs.is_empty() {
        if stress {
            return Ok(());
        }
        let json = denetle_json(path)?;
        let left: Vec<&str> = json.lines().filter(|l| l.contains("\"duzey\":\"hata\"")).collect();
        return match_lines(&errs, left, "hatası", &json);
    }
    let expected: Vec<&str> =
        text.lines().filter_map(|l| l.trim_start().strip_prefix("//> ").or(if l.trim() == "//>" { Some("") } else { None })).collect();
    let mut cmd = command(path);
    cmd.arg(path).env("ENTOBI_ISTATISTIK", "1");
    if stress {
        cmd.env("ENTOBI_GC_STRES", "1");
    }
    let out = cmd.output().map_err(|e| format!("çalıştırılamadı: {e}"))?;
    let got = String::from_utf8_lossy(&out.stdout);
    // `//! panik: parça`: program (önceki çıktısından sonra) bu metni taşıyan bir panikle biter.
    if let Some(want) = text.lines().find_map(|l| l.trim_start().strip_prefix("//! panik: ")) {
        let err = String::from_utf8_lossy(&out.stderr);
        if out.status.success() || !err.contains("panik: ") || !err.contains(want.trim()) {
            return Err(format!("'{want}' paniği bekleniyordu (stres: {stress}), çıkış {:?}\n{got}{err}", out.status.code()));
        }
    } else if !out.status.success() {
        return Err(format!("çıkış kodu {:?}\n{}{}", out.status.code(), got, String::from_utf8_lossy(&out.stderr)));
    }
    let got: Vec<&str> = got.lines().collect();
    if got != expected {
        return Err(format!("çıktı farklı (stres: {stress}):\nbeklenen: {expected:#?}\nbulunan:  {got:#?}"));
    }
    // `//! kopya: N`: çalışma anında yapılan kopya sayısı (ENTOBI_ISTATISTIK satırı) tam olarak N olmalı.
    if let Some(want) = text.lines().find_map(|l| l.trim_start().strip_prefix("//! kopya: ")) {
        let err = String::from_utf8_lossy(&out.stderr);
        let n = err.split("kopya: ").nth(1).and_then(|r| r.split_whitespace().next()).unwrap_or("?");
        if n != want.trim() {
            return Err(format!("kopya sayısı {n}, beklenen {}\n{err}", want.trim()));
        }
    }
    // `//! uyarı: parça`: değer kipindeki U014 uyarıları bu satırlarla birebir eşleşmeli (öneri 005 D1).
    let want: Vec<&str> = text.lines().filter_map(|l| l.trim_start().strip_prefix("//! uyarı: ")).collect();
    if !want.is_empty() && !stress {
        let json = denetle_json(path)?;
        let left: Vec<&str> = json.lines().filter(|l| l.contains("\"U014\"")).collect();
        match_lines(&want, left, "U014 uyarısı", &json)?;
    }
    Ok(())
}

#[test]
fn deger_kipi_degismezleri() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("testler").join("deger");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ent"))
        .collect();
    files.sort();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("testler");
    files.extend(ORTAK.iter().map(|f| root.join(f)));
    assert!(!files.is_empty());
    let mut failures = Vec::new();
    for f in &files {
        for stress in [false, true] {
            if let Err(e) = run(f, stress) {
                failures.push(format!("=== {} ===\n{e}", f.display()));
            }
        }
    }
    if !failures.is_empty() {
        panic!("{} hata:\n\n{}", failures.len(), failures.join("\n"));
    }
}

/// Kabukta program büyüyünce havuzdaki görev makinesi eskimez (öneri 007 denetimi, bulgu 3).
#[test]
fn gorev_kabukta_yeni_tanim() {
    use std::io::Write;
    let mut c = Command::new(env!("CARGO_BIN_EXE_entobi"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let f = |ad: &str, ek: &str| {
        format!(
            "fonksiyon {ad}(x: tam) -> tam\n    döndür x + {ek}\nson\nfonksiyon s{ad}(x: tam) -> tam\n    değişken g = başlat {ad}(x)\n    döndür g.sonuç()\nson\ns{ad}(1)\n"
        )
    };
    c.stdin.take().unwrap().write_all((f("f1", "100") + &f("f2", "200")).as_bytes()).unwrap();
    let out = c.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("101") && text.contains("201"), "{text}");
}

/// Kabuğun en dış düzeyinde açık dosya tutulamaz; fonksiyonun içinde tutulur (öneri 010).
#[test]
fn acik_dosya_kabukta() {
    use std::io::Write;
    let mut c = Command::new(env!("CARGO_BIN_EXE_entobi"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let kod = "kullan standart/dosya\nfonksiyon f() -> tam\n    değişken d = dosya.aç(\"/dev/null\") yakala _ => döndür 0\n    döndür 41 + 1\nson\nf()\n\
        değişken e = dosya.aç(\"/dev/null\") yakala h => panik(h.mesaj())\n";
    c.stdin.take().unwrap().write_all(kod.as_bytes()).unwrap();
    let out = c.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    assert!(text.contains("42") && text.contains("etkileşimli kabuğun en dış düzeyinde kopyasız değer tutulamaz"), "{text}");
}

/// Panikle biten testin görevi sonraki teste sarkmaz (bulgu 4).
#[test]
fn gorev_test_sinirinda_biter() {
    let d = std::env::temp_dir().join(format!("entobi-yetim-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let kod = "fonksiyon uzun() -> tam\n    uyu(100)\n    dosyaYaz(\"y.txt\", \"eski\") yakala _ => yok\n    döndür 1\nson\n\
        fonksiyon sınaBir()\n    değişken g = başlat uzun()\n    panik(\"dur\")\nson\n\
        fonksiyon sınaİki()\n    dosyaYaz(\"y.txt\", \"yeni\") yakala _ => yok\n    uyu(200)\n    \
        doğrula((dosyaOku(\"y.txt\") yakala _ => \"\") == \"yeni\", \"yetim görev\")\nson\n";
    std::fs::write(d.join("t.ent"), kod).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).current_dir(&d).args(["sına", "t.ent"]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("1 geçti, 1 başarısız"), "{text}{}", String::from_utf8_lossy(&out.stderr));
    std::fs::remove_dir_all(&d).unwrap();
}

/// Panik `kapanırken` koşmaz (öneri 006); panikle biten testin açık dosyasını koşucu kapatır, sonraki testlere tanıtıcı kalır.
#[test]
#[cfg(unix)]
fn acik_dosya_test_sinirinda_kapanir() {
    let d = std::env::temp_dir().join(format!("entobi-acik-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut kod = String::from("kullan standart/dosya\n");
    for i in 0..60 {
        kod += &format!(
            "fonksiyon sına{i}() fırlatır Hata\n    değişken f = dene dosya.aç(\"t.ent\")\n    panik(\"açık {{(dene f.boy()) > 0}}\")\nson\n"
        );
    }
    std::fs::write(d.join("t.ent"), kod).unwrap();
    let e = env!("CARGO_BIN_EXE_entobi");
    let out = Command::new("sh").current_dir(&d).args(["-c", &format!("ulimit -n 40; '{e}' sına t.ent")]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(text.matches(": açık doğru").count(), 60, "{text}{}", String::from_utf8_lossy(&out.stderr));
    std::fs::remove_dir_all(&d).unwrap();
}

/// Kabukta panikle biten girdinin görevi sonraki girdiye sarkmaz (ikinci denetim, bulgu A).
#[test]
fn gorev_kabuk_girdisinde_biter() {
    use std::io::Write;
    let d = std::env::temp_dir().join(format!("entobi-kabuk-yetim-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_entobi"))
        .current_dir(&d)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let kod = "fonksiyon uzun() -> tam\n    uyu(100)\n    dosyaYaz(\"y.txt\", \"eski\") yakala _ => yok\n    döndür 1\nson\n\
        fonksiyon s()\n    değişken g = başlat uzun()\n    panik(\"dur\")\nson\ns()\n\
        dosyaYaz(\"y.txt\", \"yeni\") yakala _ => yok\nuyu(200)\ndosyaOku(\"y.txt\") yakala _ => \"yok\"\n";
    c.stdin.take().unwrap().write_all(kod.as_bytes()).unwrap();
    let out = c.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("yeni") && !text.contains("eski"), "{text}");
    std::fs::remove_dir_all(&d).unwrap();
}
