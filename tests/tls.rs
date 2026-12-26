//! Güvenli bağlantı (`standart/ic/`), ağsız: kayda alınmış el sıkışmalar bayt bayt yinelenir, sanal makine ve yerel derleme aynı yanıtı vermeli.
//! Kayıt: `sinav/deney/tls_bulanik.py --kayit`. Rastgele sınamalar: `tls_bulanik.py`, `sertifika_bulanik.py`, `guvenli_bulanik.py`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const KOK: &str = env!("CARGO_MANIFEST_DIR");
const KAYIT: &str = include_str!("veri/tls_kayit.txt");

/// İç modüller programa kapalıdır: sınama onları kendi projesine kopyalar.
fn proje(ad: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("tls-{ad}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for f in std::fs::read_dir(Path::new(KOK).join("standart/ic")).unwrap() {
        let f = f.unwrap().path();
        let m: Vec<String> = std::fs::read_to_string(&f)
            .unwrap()
            .lines()
            .map(|l| match l.strip_prefix("kullan standart/iç/") {
                Some(k) => {
                    let (m, kalan) = k.split_once(' ').unwrap_or((k, ""));
                    format!("kullan \"{m}\" {kalan}")
                }
                None => l.to_string(),
            })
            .collect();
        std::fs::write(d.join(f.file_name().unwrap()), m.join("\n") + "\n").unwrap();
    }
    std::fs::copy(Path::new(KOK).join("tests/veri/tls_surucu.ent"), d.join("s.ent")).unwrap();
    d
}

fn kos(yerel: bool) {
    let d = proje(if yerel { "yerel" } else { "sanal" });
    let (kok, adimlar) = KAYIT.split_at(KAYIT.find("-----END CERTIFICATE-----\n").unwrap() + 26);
    std::fs::write(d.join("kok.pem"), kok).unwrap();
    let satirlar: Vec<&str> = adimlar.lines().collect();
    let girdi: String = satirlar.iter().step_by(2).map(|l| l.replace("KOK", "kok.pem") + "\n").collect();
    let mut c = Command::new(env!("CARGO_BIN_EXE_entobi"));
    c.current_dir(&d);
    if yerel {
        let o = c.args(["derle", "s.ent", "-o", "s"]).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        c = Command::new(d.join("s"));
        c.current_dir(&d).env("ENTOBI_YEREL_DENETIM", "1");
    } else {
        c.arg("s.ent");
    }
    let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut giris = p.stdin.take().unwrap();
    let yazan = std::thread::spawn(move || giris.write_all(girdi.as_bytes()));
    let o = p.wait_with_output().unwrap();
    let _ = yazan.join().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    let cikti = String::from_utf8(o.stdout).unwrap();
    assert_eq!(cikti.lines().count(), satirlar.len() / 2);
    for (i, (c, b)) in cikti.lines().zip(satirlar.iter().skip(1).step_by(2)).enumerate() {
        assert_eq!(c, *b, "{i}. adım: {}", &satirlar[i * 2][..satirlar[i * 2].len().min(200)]);
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn sanal_makine() {
    kos(false);
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn yerel() {
    kos(true);
}
