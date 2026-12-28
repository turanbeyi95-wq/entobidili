//! `windows_sina.py --dosya`nın Windows'ta koşan yardımcısı: her tohumda iki eş klasör ağacı kurar, aynı rastgele dosya işlemlerini birinde
//! `entobi.exe d.ent`, ötekinde derlenmiş `d.exe` ile koşar; yanıtlar ve ağaçların son hâli aynı olmalı.
//!
//!     dosya.exe <kaç koşu> <tohum> [derlenmiş program]

use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt, symlink_dir, symlink_file};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetFileAttributesW(p: *const u16, a: u32) -> i32;
}

struct R(u64);

impl R {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

const NAMES: [&str; 16] =
    ["a", "b.txt", "çığ ş", "İ€𝄞", "K", "alt", ".gizli", "veri.json", "boş yer", "x", "nokta.", "sonda ", "aux2", "C", "ö.tar.gz", "yeni"];

/// Windows'un ad düzeltmeleri (sondaki nokta, boşluk) kurarken karışmasın.
fn raw(p: &Path) -> PathBuf {
    PathBuf::from(format!(r"\\?\{}", p.display()))
}

fn attrs(p: &Path, a: u32) {
    let w: Vec<u16> = raw(p).as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: sıfırla biten yaşayan metin.
    unsafe { SetFileAttributesW(w.as_ptr(), a) };
}

/// Ağacı kurar; içindekilerin köke göre yolları.
fn build(root: &Path, r: &mut R) -> Vec<String> {
    fs::create_dir_all(root).unwrap();
    let (mut dirs, mut all) = (vec![String::new()], Vec::new());
    for _ in 0..r.below(14) {
        let (dir, name) = (r.pick(&dirs).clone(), *r.pick(&NAMES));
        let rel = if dir.is_empty() { name.to_string() } else { format!(r"{dir}\{name}") };
        let p = root.join(&rel);
        if raw(&p).symlink_metadata().is_ok() {
            continue;
        }
        match r.below(20) {
            0..8 => {
                fs::create_dir(raw(&p)).unwrap();
                dirs.push(rel.clone());
            }
            8..17 => {
                fs::write(raw(&p), vec![b'k'; r.below(300)]).unwrap();
                match r.below(8) {
                    0 => attrs(&p, 1),
                    1 => attrs(&p, 2),
                    2 => attrs(&p, 3),
                    _ => {}
                }
            }
            17 => {
                let _ = symlink_dir(r.pick(&["a", "alt", "yok", r"..\K"]), raw(&p));
            }
            18 => {
                let _ = symlink_file(r.pick(&["b.txt", "yok.txt"]), raw(&p));
            }
            _ => {
                // Bağlantı noktası: yönetici izni istemez, en tehlikeli olan budur.
                let to = root.join(r.pick(&["a", "alt", "K"]));
                let _ = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&p).arg(to).stdout(Stdio::null()).stderr(Stdio::null()).status();
            }
        }
        all.push(rel);
    }
    if r.one_in(12) {
        let name = OsString::from_wide(&[0xd800, b'x' as u16]);
        fs::write(raw(&root.join("a")).join(&name), "v").or_else(|_| fs::write(raw(root).join(&name), "v")).unwrap();
    }
    if r.one_in(8) {
        let long = vec!["uzun".repeat(15); 2 + r.below(4)].join(r"\");
        fs::create_dir_all(raw(&root.join(&long))).unwrap();
        fs::write(raw(&root.join(&long)).join("dip.txt"), "dip").unwrap();
        all.push(long.clone());
        all.push(format!(r"{long}\dip.txt"));
    }
    all
}

/// Yolun yazılışı: ayırıcı, `./`, tam yol, sondaki ayırıcı, `..`, harf büyüklüğü.
fn style(rel: &str, r: &mut R) -> String {
    let mut s = rel.to_string();
    if r.one_in(12) {
        s = s.to_uppercase();
    }
    match r.below(12) {
        0 => s = format!(r".\{s}"),
        1 => s = format!(r"KÖK\{s}"),
        2 => return format!(r"\\?\KÖK\{s}"),
        3 => s = format!(r"{s}\"),
        4 => s = format!(r"alt\..\{s}"),
        5 => s = format!(r"{s}\."),
        6 => s = format!(r"KÖK\\{s}"),
        _ => {}
    }
    if r.one_in(4) { s } else { s.replace('\\', "/") }
}

fn script(all: &[String], r: &mut R) -> Vec<String> {
    let path = |r: &mut R| {
        let rel = match r.below(10) {
            0..6 if !all.is_empty() => r.pick(all).clone(),
            6 if !all.is_empty() => format!(r"{}\{}", r.pick(all), r.pick(&NAMES)),
            // Olduğu gibi: "" ya da "W:" sonuna ayırıcı eklenince diskin kökü olur, silme işlemi sınama klasöründen çıkar.
            7 => return ["", ".", r"alt\..", "NUL", "yok/yok", "a:akış", "a*b", "W:", "W:b.txt", "kilitli.txt", "a\u{1}b"][r.below(11)].to_string(),
            _ => r.pick(&NAMES).to_string(),
        };
        style(&rel, r)
    };
    let mut out = Vec::new();
    for _ in 0..25 {
        let p = path(r);
        out.push(match r.below(24) {
            0 | 1 => format!("bilgi\t{p}"),
            2 | 3 => format!("listele\t{p}"),
            4 => format!("gez\t{p}"),
            5 => format!("oluştur\t{p}"),
            6 | 7 => format!("taşı\t{p}\t{}", path(r)),
            8 | 9 => format!("ez\t{p}\t{}", path(r)),
            10 | 11 => format!("sil\t{p}"),
            12 => format!("boş\t{p}"),
            13 | 14 => format!("ağaç\t{p}"),
            15 => format!("kopya\t{p}\t{}", path(r)),
            16 => format!("kopyaEz\t{p}\t{}", path(r)),
            17 | 18 => {
                let steps: Vec<String> = (0..1 + r.below(6))
                    .map(|_| match r.below(6) {
                        0 | 1 => format!("o:{}:{}", r.below(400), r.below(40)),
                        2 => format!("y:{}:{}:{}", r.below(400), r.below(30), r.below(250)),
                        3 => "b".into(),
                        4 => format!("s:{}", r.below(500)),
                        _ => "k".into(),
                    })
                    .collect();
                format!("işle\t{p}\t{}\t{}", r.pick(&["r", "w", "c"]), steps.join(";"))
            }
            19 => format!("oku\t{p}"),
            20 => format!("yaz\t{p}\tyeni içerik {}", r.below(100)),
            21 => format!("ekle\t{p}\t+{}", r.below(100)),
            22 => format!("güvenli\t{p}\tgüvenli {}", r.below(100)),
            _ => format!("varMı\t{p}"),
        });
    }
    out
}

/// Ağacın son hâli: ad, tür, öznitelik, içerik.
fn state(dir: &Path, out: &mut Vec<String>, on: &str) {
    let mut items: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap()).collect();
    items.sort_by_key(|e| e.file_name());
    for e in items {
        let (m, name) = (e.path().symlink_metadata().unwrap(), format!("{on}{}", e.file_name().to_string_lossy()));
        let body = if m.is_file() { fs::read(e.path()).map_or("okunamadı".into(), |b| format!("{b:?}")) } else { String::new() };
        // Kuruluş günü bozulmuşsa 1601'e düşer.
        let born = if m.creation_time() < 130_000_000_000_000_000 { " kuruluş günü bozuk" } else { "" };
        out.push(format!("{name} {:?} {:x} {body}{born}", m.file_type(), m.file_attributes() & 0x7f7));
        if m.is_dir() {
            state(&e.path(), out, &format!("{name}/"));
        }
    }
}

fn run(args: &[&str], root: &Path, input: &str) -> String {
    let full = root.display().to_string();
    let input = input.replace("KÖK", &full);
    let mut p = Command::new(args[0]).args(&args[1..]).current_dir(root).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    // Bozuk derlenmiş program girdisini okumadan bitebilir ya da hiç bitmeyebilir.
    let _ = p.stdin.take().unwrap().write_all(input.as_bytes());
    let (id, (done, over)) = (p.id().to_string(), std::sync::mpsc::channel::<()>());
    let guard = std::thread::spawn(move || {
        if over.recv_timeout(std::time::Duration::from_secs(20)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
            let _ = Command::new("taskkill").args(["/F", "/PID", &id]).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    });
    let o = p.wait_with_output().unwrap();
    drop(done);
    guard.join().unwrap();
    let text = format!("{}{}çıkış {:?}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr), o.status.code());
    let lower = |s: &str| s.replace(r"W:\is\d.ent", "d.ent").replace(&full, "KÖK").replace(&full.replace('\\', "/"), "KÖK").replace(&full.to_uppercase(), "KÖK");
    lower(&text).replace(&full.to_uppercase().replace('\\', "/"), "KÖK")
}

/// Değişme zamanı iki koşuda aynı olamaz: yakınsa aynı sayılır.
fn same(a: &str, b: &str) -> bool {
    let time = |s: &str| s.rsplit_once(' ').and_then(|(h, t)| Some((h.to_string(), t.parse::<f64>().ok()?)));
    a == b || matches!((time(a), time(b)), (Some((x, t)), Some((y, u))) if x == y && t > 1e9 && (t - u).abs() < 120.0)
}

/// Ağaç silinirken içindeki klasör, dışarıyı gösteren bağlantıyla sürekli değiştirilir: dışarıdaki dosyalara dokunulmamalı (CVE-2022-21658).
/// Dönen: (kaç koşuda dışarıya dokunuldu, takas sayısı, silme bittiği anda bağlantının yerinde yakalandığı koşu).
fn race(name: &str, cmd: &[&str], rounds: usize) -> (usize, usize, usize) {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
    let root = PathBuf::from(format!(r"W:\y\{name}"));
    let (out, tree, spare, link) = (root.join("dış"), root.join("ağaç"), root.join("yedek"), root.join("takas"));
    let (mut hurt, swaps, mut caught) = (0, AtomicUsize::new(0), 0);
    for i in 0..rounds {
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&out).unwrap();
        // Üst klasör okunduktan sonra önce `a` silinir: takas, `alt`ın görülmesiyle açılması arasına düşer.
        for (dir, n) in [(out.clone(), 40), (tree.join("a"), 600), (tree.join("alt"), 40), (tree.join("z"), 40)] {
            fs::create_dir_all(&dir).unwrap();
            for k in 0..n {
                fs::write(dir.join(format!("{k}.txt")), "").unwrap();
            }
        }
        if i % 2 == 0 {
            symlink_dir(&out, &link).unwrap();
        } else {
            Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&out).stdout(Stdio::null()).status().unwrap();
        }
        let stop = AtomicBool::new(false);
        std::thread::scope(|s| {
            s.spawn(|| {
                let alt = tree.join("alt");
                while !stop.load(Relaxed) {
                    let all = [(&alt, &spare), (&link, &alt), (&alt, &link), (&spare, &alt)];
                    if all.iter().filter(|(a, b)| fs::rename(a, b).is_ok()).count() == 4 {
                        swaps.fetch_add(1, Relaxed);
                    }
                }
            });
            // Araya giren değişiklikte silme hata verebilir; ölçüt dışarının sağ kalmasıdır.
            for _ in 0..3 {
                run(cmd, &root, "ağaç\tağaç\n");
            }
            stop.store(true, Relaxed);
        });
        caught += link.symlink_metadata().is_err() as usize;
        hurt += (fs::read_dir(&out).unwrap().count() != 40) as usize;
    }
    (hurt, swaps.into_inner(), caught)
}

/// Topluca silinmesi istenmemiş olan yollar (0.4.1 bunlarda çalışılan klasörü siliyordu): hepsi hata vermeli, hiçbir şey silinmemeli.
const GUARDED: [&str; 16] = [
    "", ".", "..", "W:", "W:/", r"W:\", r"alt\..", r"alt\.", r"alt\..\", r"alt/..\/", r"\\?\W:", r"\\?\W:\", r"KÖK\.", r"\\?\KÖK\alt\..", r"alt\.. ", ". ",
];

fn guard(name: &str, cmd: &[&str]) -> usize {
    let root = PathBuf::from(format!(r"W:\k\{name}"));
    fs::create_dir_all(root.join("alt")).unwrap();
    fs::write(root.join("alt").join("a.txt"), "a").unwrap();
    fs::write(root.join("b.txt"), "b").unwrap();
    let count = || {
        let mut s = Vec::new();
        state(&root, &mut s, "");
        s
    };
    let (before, mut bad) = (count(), 0);
    for p in GUARDED {
        let r = run(cmd, &root, &format!("ağaç\t{p}\n"));
        if !r.starts_with("HATA") || count() != before {
            bad += 1;
            println!("  {name}: {p:?} silindi: {r:?}");
        }
    }
    bad
}

const PROGRAMS: [(&str, &[&str]); 2] = [("entobi.exe", &[r"W:\is\entobi.exe", r"W:\is\d.ent"]), ("derlenen", &[r"W:\is\d.exe"])];

fn main() {
    if std::env::args().nth(1).as_deref() == Some("koruma") {
        let bad: usize = PROGRAMS.iter().map(|(name, cmd)| guard(name, cmd)).sum();
        println!("koruma: {} yol, silinen: {bad}", GUARDED.len());
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("yarış") {
        let n = std::env::args().nth(2).unwrap().parse().unwrap();
        for (name, cmd) in PROGRAMS {
            let (hurt, swaps, caught) = race(name, cmd, n);
            println!("yarış, {name}: {n} koşu, {swaps} takas, bağlantı {caught} koşuda silindi; dışarıya dokunulan: {hurt}");
        }
        return;
    }
    let args: Vec<usize> = std::env::args().skip(1).take(2).map(|a| a.parse().unwrap()).collect();
    // Üçüncü argüman: sınanacak derlenmiş program; ilk farkta durulur (bilinçli hata ölçümü).
    let other = std::env::args().nth(3);
    let compiled = other.clone().unwrap_or(r"W:\is\d.exe".into());
    let (mut ops, mut errors, mut bad) = (0, 0, 0);
    for i in 0..args[0] {
        let seed = (args[1] as u64 * 1_000_003 + i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let (mut answers, mut states, mut lines) = (Vec::new(), Vec::new(), Vec::new());
        for (kind, cmd) in [("s", &[r"W:\is\entobi.exe", r"W:\is\d.ent"][..]), ("y", &[compiled.as_str()][..])] {
            let mut r = R(seed);
            let root = PathBuf::from(format!(r"W:\t\{kind}{i}"));
            let all = build(&root, &mut r);
            // Başkasının hiçbir paylaşıma izin vermeden tuttuğu dosya.
            let held = r.one_in(4).then(|| fs::OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(root.join("kilitli.txt")).unwrap());
            lines = script(&all, &mut r);
            answers.push(run(cmd, &root, &(lines.join("\n") + "\n")));
            drop(held);
            let mut s = Vec::new();
            state(&raw(&root), &mut s, "");
            states.push(s);
        }
        let (a, b): (Vec<&str>, Vec<&str>) = (answers[0].lines().collect(), answers[1].lines().collect());
        ops += lines.len();
        errors += a.iter().filter(|l| l.starts_with("HATA")).count();
        let first = (0..a.len().max(b.len())).find(|k| !matches!((a.get(*k), b.get(*k)), (Some(x), Some(y)) if same(x, y)));
        if first.is_some() || states[0] != states[1] {
            bad += 1;
            if other.is_some() {
                println!("yakalandı: koşu {i}, {:?}", first.and_then(|k| lines.get(k)));
                return;
            }
            if bad <= 6 {
                println!("=== koşu {i}");
                if let Some(k) = first {
                    println!("  işlem {:?}\n  entobi.exe: {:?}\n  derlenen:   {:?}", lines.get(k), a.get(k), b.get(k));
                } else {
                    let d = states[0].iter().zip(&states[1]).find(|(x, y)| x != y);
                    println!("  son hâl: {} ve {} girdi; {d:?}\n  {lines:?}", states[0].len(), states[1].len());
                }
            }
        }
    }
    println!("{} koşu, {ops} işlem ({errors} hata beklenen): {bad} fark", args[0]);
}
