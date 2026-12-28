//! `standart/program`ın Windows sınamasının (öneri 047) iki yardımcısı, tek dosyada. Modeli `program_windows.py`dedir.
//!
//!     kukla.exe adım,adım… [argüman…]   çalıştırılan program: argümanlarını (Rust'ın ve Windows'un ayrı ayrı böldüğü), ortamını, klasörünü yazar;
//!                                       istenen boyda çıktı verir, girdisini okur, torun bırakır, istenen kodla biter ya da çöker
//!     kukla.exe sür <kök> [program…]     koşuları (`koşular.txt`) sırayla koşar: ağacı kurar, programı `entobi.exe` ile (`sanal`) ve derlenmişini (`yerel`) çalıştırır,
//!                                       yanıtlarını, açık tutamaç farkını ve geride kalan süreçleri yazar
use std::ffi::OsString;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, RawHandle};
use std::path::Path;
use std::process::{Command, Stdio, exit};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CreateToolhelp32Snapshot(what: u32, pid: u32) -> RawHandle;
    fn GetCommandLineW() -> *const u16;
    fn GetProcessHandleCount(h: RawHandle, n: *mut u32) -> i32;
    fn GetStdHandle(which: u32) -> RawHandle;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> RawHandle;
    fn Process32NextW(list: RawHandle, p: *mut Entry) -> i32;
    fn SetErrorMode(mode: u32) -> u32;
    fn TerminateProcess(h: RawHandle, code: u32) -> i32;
}

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn NtSuspendProcess(h: usize) -> i32;
    fn NtResumeProcess(h: usize) -> i32;
}

#[link(name = "shell32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CommandLineToArgvW(line: *const u16, n: *mut i32) -> *const *const u16;
}

#[repr(C)]
struct Entry {
    size: u32,
    usage: u32,
    pid: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    priority: i32,
    flags: u32,
    name: [u16; 260],
}

fn hex(out: &mut String, k: &str, s: &OsString) {
    out.push_str(k);
    s.as_encoded_bytes().iter().for_each(|b| out.push_str(&format!("{b:02x}")));
    out.push('\n');
}

fn text(p: *const u16) -> OsString {
    // SAFETY: Windows'un verdiği, sıfırla biten metin.
    unsafe { OsString::from_wide(std::slice::from_raw_parts(p, (0..).take_while(|i| *p.add(*i) != 0).count())) }
}

/// Konsol çevirisi olmadan yazar.
fn put(which: i32, b: &[u8]) {
    // SAFETY: ölçünlü akış; kapatılmasın diye unutulur.
    let mut f = unsafe { File::from_raw_handle(GetStdHandle(which as u32)) };
    let r = f.write_all(b);
    std::mem::forget(f);
    if r.is_err() {
        exit(99);
    }
}

fn describe() -> String {
    let mut o = String::new();
    let args: Vec<OsString> = std::env::args_os().collect();
    args.iter().for_each(|a| hex(&mut o, "a ", a));
    let mut n = 0;
    // SAFETY: Windows'un kendi çözücüsü, kendi komut satırımızla.
    let own: Vec<OsString> = unsafe {
        let p = CommandLineToArgvW(GetCommandLineW(), &mut n);
        (0..n as usize).map(|i| text(*p.add(i))).collect()
    };
    o.push_str(if own == args { "w aynı\n" } else { "w ayrı\n" });
    let mut ours: Vec<(OsString, OsString)> = std::env::vars_os()
        .filter(|(k, _)| ["X", "Y", "UZUN", "ÇAĞ", "BOŞ"].contains(&k.to_string_lossy().to_uppercase().as_str()))
        .collect();
    ours.sort_by_key(|(k, _)| k.to_string_lossy().to_uppercase());
    ours.iter().for_each(|(k, v)| hex(&mut o, &format!("e {k:?}="), v));
    // Windows sıralı ister: büyük harfe çevrilmiş adların UTF-16 sırası, yinelenen ad yok.
    let keys: Vec<Vec<u16>> = std::env::vars_os().map(|(k, _)| k.to_string_lossy().to_uppercase().encode_utf16().collect()).collect();
    o.push_str(if keys.windows(2).all(|w| w[0] < w[1]) { "s sıralı\n" } else { "s sırasız\n" });
    o.push_str(if std::env::var_os("SystemRoot").is_some() { "r var\n" } else { "r yok\n" });
    let plain = |p: std::path::PathBuf| OsString::from(p.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase());
    hex(&mut o, "p ", &std::env::current_exe().map_or(OsString::new(), plain));
    hex(&mut o, "k ", &std::env::current_dir().map_or(OsString::new(), plain));
    o
}

fn puppet(steps: &str) -> ! {
    for t in steps.split(',') {
        let mut p = t.split(':');
        let (c, mut num) = (p.next().unwrap_or(""), || p.next().and_then(|x| x.parse::<i64>().ok()).unwrap_or(0));
        match c {
            "a" => put(-11, describe().as_bytes()),
            "o" | "h" => {
                let (n, seed) = (num(), num());
                put(if c == "o" { -11 } else { -12 }, &(0..n).map(|j| ((seed * 31 + j * 7) % 251) as u8).collect::<Vec<u8>>());
            }
            "z" => {
                // Borunun sonu sanılmaması gereken sıfır baytlık yazma.
                // SAFETY: ölçünlü akış; kapatılmasın diye unutulur.
                let mut f = unsafe { File::from_raw_handle(GetStdHandle(-11i32 as u32)) };
                _ = f.write(&[]);
                std::mem::forget(f);
            }
            "i" => {
                let mut b = Vec::new();
                if std::io::stdin().read_to_end(&mut b).is_err() {
                    exit(98);
                }
                let h = b.iter().fold(0u32, |h, x| h.wrapping_mul(33).wrapping_add(*x as u32));
                put(-11, format!("g {} {h}\n", b.len()).as_bytes());
            }
            "b" => std::thread::sleep(Duration::from_millis(num() as u64)),
            // SAFETY: tutamaç bir kez kapatılır.
            "c" => drop(unsafe { File::from_raw_handle(GetStdHandle((-10 - num()) as u32)) }),
            "t" => _ = Command::new(std::env::current_exe().unwrap()).arg(format!("b:{},T", num())).stdin(Stdio::null()).spawn(),
            "T" => {
                // Bizi başlatan program biteli çok oldu; yaşadığımız buradan sayılır. Çıktıyı okuyan kalmamış olabilir: ona yazmak sonradır.
                let mark = std::env::current_exe().unwrap().components().take(4).collect::<std::path::PathBuf>().join("torun.txt");
                _ = std::fs::OpenOptions::new().create(true).append(true).open(mark).and_then(|mut f| f.write_all(b"T"));
                put(-11, b"TORUN");
            }
            "k" => {
                // SAFETY: bilerek çökertir; pencere açılmaz.
                unsafe {
                    SetErrorMode(3);
                    match num() {
                        0 => std::ptr::null_mut::<u8>().write_volatile(1),
                        1 => std::arch::asm!("xor ecx, ecx", "div ecx", out("eax") _, out("ecx") _, out("edx") _),
                        2 => std::arch::asm!("ud2"),
                        _ => std::process::abort(),
                    }
                }
            }
            "x" => exit(num() as u32 as i32),
            _ => {}
        }
    }
    exit(0)
}

/// Takıldığı için öldürülen programın bitiş kodu.
const KILLED: i32 = 7777;

fn kill(pid: u32) {
    // SAFETY: yalnız sayı alan çağrılar; tutamaç burada kapanır.
    unsafe {
        let h = OpenProcess(1, 0, pid);
        if !h.is_null() {
            TerminateProcess(h, KILLED as u32);
            drop(File::from_raw_handle(h));
        }
    }
}

fn handles(h: RawHandle) -> i64 {
    let mut n = 0;
    // SAFETY: açık süreç tutamacı.
    unsafe { GetProcessHandleCount(h, &mut n) };
    n as i64
}

/// Çalışan kuklalar (sürücünün kendisi dışında).
fn puppets() -> usize {
    // SAFETY: liste ve kayıt bu fonksiyonundur.
    unsafe {
        let s = CreateToolhelp32Snapshot(2, 0);
        let mut e: Entry = std::mem::zeroed();
        e.size = size_of::<Entry>() as u32;
        let mut n = 0;
        while Process32NextW(s, &mut e) != 0 {
            let len = e.name.iter().position(|c| *c == 0).unwrap_or(0);
            n += (String::from_utf16_lossy(&e.name[..len]).to_lowercase().starts_with("kukla") && e.pid != std::process::id()) as usize;
        }
        drop(File::from_raw_handle(s));
        n
    }
}

/// Satırlar: `koşu <no> <klasör> <kip>`, `ağaç <tür> <yol>`, `ortam <ad>=<değer>`, `iş <json>`; sekmeyle ayrılır.
fn drive(root: &Path, ways: &[String]) {
    let me = std::env::current_exe().unwrap();
    let is = me.parent().unwrap().to_path_buf();
    let all = std::fs::read_to_string(is.join("kosular.txt")).unwrap();
    // Bir kez takılan programın kalan koşuları yapılmaz.
    let mut stuck: Vec<&String> = vec![];
    let mut dirs = vec![];
    for run in all.split("\nkoşu\t").map(|r| r.trim_start_matches("koşu\t")).filter(|r| !r.trim().is_empty()) {
        let mut lines = run.lines();
        let head: Vec<&str> = lines.next().unwrap().split('\t').collect();
        let dir = root.join(format!("k{}", head[0]));
        let (mut env, mut json) = (vec![], String::new());
        std::fs::create_dir_all(&dir).unwrap();
        _ = std::fs::remove_file(dir.join("torun.txt"));
        dirs.push((head[0].to_string(), dir.clone()));
        for l in lines {
            let f: Vec<&str> = l.splitn(3, '\t').collect();
            match f[0] {
                "ağaç" => {
                    let p = dir.join(f[2]);
                    // Aynı ağaçta birden çok program art arda sınanabilir.
                    if p.exists() {
                        continue;
                    }
                    match f[1] {
                        "klasör" => std::fs::create_dir_all(&p).unwrap(),
                        "program" => std::fs::hard_link(&me, &p).unwrap(),
                        _ => std::fs::write(&p, "@echo toplu is kostu\r\n").unwrap(),
                    }
                }
                "ortam" => env.push(f[1].split_once('=').unwrap()),
                "iş" => json = f[1].to_string(),
                _ => {}
            }
        }
        std::fs::write(dir.join("is.json"), json).unwrap();
        for way in ways {
            if stuck.contains(&way) {
                continue;
            }
            let file = match way.as_str() {
                "sanal" => "entobi.exe",
                "yerel" => "p.exe",
                other => other,
            };
            let mut c = Command::new(is.join(file));
            if way == "sanal" {
                c.arg(is.join("p.ent"));
            }
            let answers = dir.join(format!("{way}.txt"));
            c.arg(dir.join("is.json")).arg(&answers).arg(head[2]).envs(env.iter().copied()).current_dir(dir.join(head[1]));
            _ = std::fs::remove_file(&answers);
            let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
            let (mut say, mut hear) = (p.stdin.take().unwrap(), BufReader::new(p.stdout.take().unwrap()));
            // Program arada durdurulup sürdürülür: olaylar bu sırada birikir, ne sırayla bakıldığı ortaya çıkar. Bitmeyen program öldürülür, koşu
            // yanıtsız kalır.
            let (pid, over, h) = (p.id(), Arc::new(AtomicBool::new(false)), p.as_raw_handle() as usize);
            let watch = over.clone();
            let watcher = std::thread::spawn(move || {
                let (from, mut n) = (Instant::now(), pid);
                while !watch.load(Relaxed) {
                    if from.elapsed() > Duration::from_secs(40) {
                        kill(pid);
                        break;
                    }
                    n = n.wrapping_mul(1103515245).wrapping_add(12345);
                    std::thread::sleep(Duration::from_millis((n >> 16) as u64 % 60));
                    // SAFETY: tutamaç, bu iş parçacığı beklenene dek açıktır.
                    unsafe {
                        NtSuspendProcess(h);
                        std::thread::sleep(Duration::from_millis((n >> 24) as u64 % 30));
                        NtResumeProcess(h);
                    }
                }
            });
            let (mut l, mut counts) = (String::new(), vec![]);
            // Program ilk işten sonra ve hepsinden sonra bir satır yazıp bekler: açık tutamaç sayısı aynı kalmalı.
            for _ in 0..2 {
                l.clear();
                if hear.read_line(&mut l).unwrap_or(0) == 0 {
                    break;
                }
                counts.push(handles(p.as_raw_handle()));
                _ = say.write_all(b"\n");
            }
            drop(say);
            let mut err = String::new();
            _ = p.stderr.take().unwrap().read_to_string(&mut err);
            let code = p.wait().unwrap().code().unwrap_or(-1);
            over.store(true, Relaxed);
            watcher.join().unwrap();
            if code == KILLED {
                stuck.push(way);
            }
            let more = if counts.len() == 2 { counts[1] - counts[0] } else { -1 };
            println!("%% {} {way} {code} {more} {}", head[0], err.replace(['\r', '\n'], " "));
            println!("{}", std::fs::read_to_string(&answers).unwrap_or_default());
        }
    }
    // Kısa ömürlü torunlar biter; süresi dolan işlerinki durdurulmuş olmalıdır.
    std::thread::sleep(Duration::from_millis(1500));
    println!("%% geride {}", puppets());
    dirs.iter().for_each(|(no, d)| println!("%% torun {no} {}", std::fs::read(d.join("torun.txt")).map_or(0, |b| b.len())));
}

fn main() {
    let args: Vec<OsString> = std::env::args_os().collect();
    match args.get(1).map(|a| a.to_string_lossy()) {
        Some(a) if a == "sür" => {
            let ways: Vec<String> = args[3..].iter().map(|a| a.to_string_lossy().into_owned()).collect();
            drive(Path::new(&args[2]), if ways.is_empty() { vec!["sanal".into(), "yerel".into()] } else { ways }.as_slice())
        }
        Some(a) => puppet(&a),
        None => exit(0),
    }
}
