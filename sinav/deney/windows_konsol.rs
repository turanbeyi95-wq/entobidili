//! Windows sınamasının yardımcısı (`windows_sina.py --konsol`): programı gerçek konsolda koşar, tuşlara basar, ekranda yazanı döker.
//!
//!     konsol.exe <tuşlar> <program> [argüman…]      tuşlarda \n Enter, \z Ctrl+Z
//!     konsol.exe --derle <liste>                    Windows'ta derlenen program, Linux'ta derlenenle aynı mı
//!     konsol.exe --ölç <program>                    çıktısı; ardından en çok istediği bellek (MB), en çok açık tutamacı, süresi (ms)
//!     konsol.exe --adres <program>…                 her birinin yüklendiği adres (Windows'un seçtiği)
//!     konsol.exe --pencere <program>                çift tıklanmış gibi: kendi penceresinde; bekliyor mu, Enter kapatıyor mu
use std::fs::OpenOptions;
use std::io::Write;
use std::os::windows::io::{AsHandle, AsRawHandle};
use std::process::{Command, Stdio};

type H = *mut std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Key {
    kind: u16,
    pad: u16,
    down: i32,
    repeat: u16,
    vk: u16,
    scan: u16,
    ch: u16,
    ctrl: u32,
}

#[repr(C)]
#[derive(Default)]
struct Info {
    size: [i16; 2],
    cursor: [i16; 2],
    attr: u16,
    window: [i16; 4],
    max: [i16; 2],
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn FlushConsoleInputBuffer(h: H) -> i32;
    fn WriteConsoleInputW(h: H, k: *const Key, n: u32, done: *mut u32) -> i32;
    fn GetConsoleScreenBufferInfo(h: H, i: *mut Info) -> i32;
    fn FillConsoleOutputCharacterW(h: H, c: u16, n: u32, at: u32, done: *mut u32) -> i32;
    fn SetConsoleCursorPosition(h: H, at: u32) -> i32;
    fn ReadConsoleOutputCharacterW(h: H, buf: *mut u16, n: u32, at: u32, done: *mut u32) -> i32;
    fn CreateProcessW(name: H, line: *mut u16, a: H, b: H, inherit: i32, flags: u32, env: H, dir: H, si: *mut u64, pi: *mut Started) -> i32;
    fn WaitForSingleObject(h: H, ms: u32) -> u32;
    fn GetExitCodeProcess(h: H, code: *mut u32) -> i32;
    fn K32GetProcessMemoryInfo(h: H, m: *mut [usize; 9], n: u32) -> i32;
    fn GetProcessHandleCount(h: H, n: *mut u32) -> i32;
    fn FreeConsole() -> i32;
    fn AttachConsole(pid: u32) -> i32;
    fn ReadProcessMemory(h: H, at: usize, to: *mut usize, n: usize, done: *mut usize) -> i32;
    fn ResumeThread(h: H) -> u32;
}

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn NtQueryInformationProcess(h: H, class: i32, to: *mut [usize; 6], n: u32, done: *mut u32) -> i32;
}

#[repr(C)]
struct Started {
    process: H,
    thread: H,
    pid: u32,
    tid: u32,
}

fn open(n: &str) -> std::fs::File {
    OpenOptions::new().read(true).write(true).open(n).expect("konsol yok")
}

/// Ekranın imlece kadarı.
fn screen(o: H, out: &mut std::fs::File) {
    let (mut info, mut done) = (Info::default(), 0u32);
    // SAFETY: tutamaç açık; `row` satır boyu kadardır.
    unsafe {
        GetConsoleScreenBufferInfo(o, &mut info);
        for y in 0..=info.cursor[1] {
            let mut row = vec![0u16; info.size[0] as usize];
            ReadConsoleOutputCharacterW(o, row.as_mut_ptr(), row.len() as u32, (y as u32) << 16, &mut done);
            writeln!(out, "{}", String::from_utf16_lossy(&row[..done as usize]).trim_end()).unwrap();
        }
    }
}

fn keys(text: &str) -> Vec<Key> {
    let mut keys = Vec::new();
    for ch in text.encode_utf16() {
        let vk = match ch {
            13 => 13,
            0x1a => b'Z' as u16,
            _ => 0,
        };
        for down in [1, 0] {
            keys.push(Key { kind: 1, down, repeat: 1, vk, ch, ctrl: if ch == 0x1a { 8 } else { 0 }, ..Key::default() });
        }
    }
    keys
}

/// Başka konsola bağlanınca ölçünlü akışlar değişir: çıktı dosyası baştan alınır.
fn output_file() -> std::fs::File {
    std::io::stdout().as_handle().try_clone_to_owned().unwrap().into()
}

fn crc32(b: &[u8]) -> u32 {
    let step = |mut c: u32| {
        (0..8).for_each(|_| c = c >> 1 ^ 0xEDB8_8320 & 0u32.wrapping_sub(c & 1));
        c
    };
    let table: Vec<u32> = (0..256).map(step).collect();
    !b.iter().fold(!0, |c, x| c >> 8 ^ table[(c as u8 ^ x) as usize])
}

/// Windows'ta `entobi derle`: listedeki her kaynak; sonra çıktı adı verilmeden, sonra program çalışırken yeniden.
fn compile(list: &str) {
    let entobi = |args: &[&str]| {
        let r = Command::new("W:\\is\\entobi.exe").arg("derle").args(args).output().unwrap();
        (r.status.code().unwrap_or(-1), String::from_utf8_lossy(&r.stderr).trim_end().to_string())
    };
    let (mut same, mut other) = (0, 0);
    // Satır: hedef, kaynak, Linux'ta üretilenin boyu ve özeti.
    for line in std::fs::read_to_string(list).unwrap().lines() {
        let [target, f, size, sum] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("satır bozuk: {line}") };
        let (code, message) = entobi(&["--hedef", target, f, "-o", "w.exe"]);
        let a = std::fs::read("w.exe").unwrap_or_default();
        if code == 0 && a.len().to_string() == size && crc32(&a).to_string() == sum {
            same += 1;
        } else {
            other += 1;
            if other <= 20 {
                println!("FARK {target} {f}: çıkış {code}, {} ve {size} bayt; {}", a.len(), message.lines().next().unwrap_or(""));
            }
        }
        let _ = std::fs::remove_file("w.exe");
    }
    println!("{same} aynı, {other} farklı");
    std::fs::write("öğrenci işi.ent", "yaz(\"Adın ne?\")\nyaz(\"Merhaba \" + (oku() ?? \"\"))\n").unwrap();
    println!("{:?}", entobi(&["öğrenci işi.ent"]));
    let mut p = Command::new(".\\öğrenci işi.exe").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    println!("{:?}", entobi(&["öğrenci işi.ent"]));
    p.stdin.take().unwrap().write_all("Işıl\r\n".as_bytes()).unwrap();
    println!("{:?}", String::from_utf8_lossy(&p.wait_with_output().unwrap().stdout));
    println!("{:?}", entobi(&["öğrenci işi.ent"]));
    let left: Vec<_> = std::fs::read_dir(".").unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|f| f.ends_with(".tmp")).collect();
    println!("artık dosya: {left:?}");
}

fn window(program: &str) {
    let mut out = output_file();
    let mut line: Vec<u16> = program.encode_utf16().chain([0]).collect();
    // STARTUPINFOW: boyu 104, gerisi sıfır (akış tutamaçları verilmez, yeni konsolunkiler kullanılır).
    let (mut si, no) = ([0u64; 13], std::ptr::null_mut());
    si[0] = 104;
    let mut p = Started { process: no, thread: no, pid: 0, tid: 0 };
    let (mut code, mut done) = (0u32, 0u32);
    // SAFETY: alanlar yukarıda kuruldu; 0x10: yeni konsol.
    unsafe {
        assert!(CreateProcessW(no, line.as_mut_ptr(), no, no, 0, 0x10, no, no, si.as_mut_ptr(), &mut p) != 0, "program başlamadı");
        writeln!(out, "{}", if WaitForSingleObject(p.process, 2000) == 0 { "kendiliğinden kapandı" } else { "açık bekliyor" }).unwrap();
        FreeConsole();
        if AttachConsole(p.pid) != 0 {
            let o = open("CONOUT$");
            screen(o.as_raw_handle() as H, &mut out);
            let k = keys("\r");
            let i = open("CONIN$");
            WriteConsoleInputW(i.as_raw_handle() as H, k.as_ptr(), k.len() as u32, &mut done);
        }
        let closed = WaitForSingleObject(p.process, 3000) == 0;
        GetExitCodeProcess(p.process, &mut code);
        writeln!(out, "{} çıkış {code}", if closed { "Enter kapattı" } else { "KAPANMADI" }).unwrap();
    }
}

/// Süreç durdurulmuş başlatılır (0x4); adres, süreç bilgi öbeğinin (PEB) 0x10'undaki `ImageBaseAddress`tir.
fn address(program: &str) {
    let mut line: Vec<u16> = program.encode_utf16().chain([0]).collect();
    let (mut si, no) = ([0u64; 13], std::ptr::null_mut());
    si[0] = 104;
    let mut p = Started { process: no, thread: no, pid: 0, tid: 0 };
    let (mut info, mut base, mut code) = ([0usize; 6], 0usize, 0u32);
    // SAFETY: alanlar yukarıda kuruldu; PROCESS_BASIC_INFORMATION 48 bayttır, ikinci sözcüğü PEB'in adresidir.
    unsafe {
        assert!(CreateProcessW(no, line.as_mut_ptr(), no, no, 0, 4, no, no, si.as_mut_ptr(), &mut p) != 0, "program başlamadı");
        assert!(NtQueryInformationProcess(p.process, 0, &mut info, 48, std::ptr::null_mut()) == 0, "süreç bilgisi okunamadı");
        assert!(ReadProcessMemory(p.process, info[1] + 0x10, &mut base, 8, std::ptr::null_mut()) != 0, "adres okunamadı");
        ResumeThread(p.thread);
        WaitForSingleObject(p.process, 10000);
        GetExitCodeProcess(p.process, &mut code);
    }
    println!("adres {base:#x} çıkış {code}");
}

/// Program bitene dek arada bir bakılır; bellek sayacının en büyüğünü Windows tutar.
fn measure(program: &str) {
    let start = std::time::Instant::now();
    let mut child = Command::new(program).spawn().expect("program başlamadı");
    let (h, mut handles) = (child.as_raw_handle() as H, 0);
    let code = loop {
        if let Some(c) = child.try_wait().unwrap() {
            break c.code().unwrap_or(-1);
        }
        let mut n = 0;
        // SAFETY: `h` süreç tutamacıdır, `n` yaşıyor.
        unsafe { GetProcessHandleCount(h, &mut n) };
        handles = handles.max(n);
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    // PROCESS_MEMORY_COUNTERS: ilk sözcük boyu, sonuncusu en çok istenen bellek.
    let mut m = [0usize; 9];
    m[0] = 72;
    // SAFETY: `m` 72 bayttır.
    assert!(unsafe { K32GetProcessMemoryInfo(h, &mut m, 72) } != 0, "bellek sayacı okunamadı");
    println!("çıkış {code}\nölçü {} {handles} {}", m[8] >> 20, start.elapsed().as_millis());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args[0] == "--derle" {
        return compile(&args[1]);
    }
    if args[0] == "--ölç" {
        return measure(&args[1]);
    }
    if args[0] == "--adres" {
        return args[1..].iter().for_each(|p| address(p));
    }
    if args[0] == "--pencere" {
        return window(&args[1]);
    }
    let (input, output) = (open("CONIN$"), open("CONOUT$"));
    let (i, o) = (input.as_raw_handle() as H, output.as_raw_handle() as H);
    let (mut info, mut done) = (Info::default(), 0u32);
    // SAFETY: tutamaçlar açık, adresler yerel değişkenlerin.
    unsafe {
        GetConsoleScreenBufferInfo(o, &mut info);
        FillConsoleOutputCharacterW(o, b' ' as u16, info.size[0] as u32 * info.size[1] as u32, 0, &mut done);
        SetConsoleCursorPosition(o, 0);
        FlushConsoleInputBuffer(i);
    }
    let text = args[0].replace("\\n", "\r").replace("\\z", "\x1a");
    let mut child = Command::new(&args[1]).args(&args[2..]).stdin(Stdio::from(input.try_clone().unwrap())).stdout(Stdio::from(output.try_clone().unwrap())).stderr(Stdio::from(output.try_clone().unwrap())).spawn().expect("program başlamadı");
    // Konsol kuyruğu sınırlıdır: parça parça.
    for k in keys(&text).chunks(64) {
        // SAFETY: `k` yaşıyor.
        unsafe { WriteConsoleInputW(i, k.as_ptr(), k.len() as u32, &mut done) };
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let code = child.wait().unwrap().code().unwrap_or(-1);
    let mut out = output_file();
    screen(o, &mut out);
    writeln!(out, "çıkış {code}").unwrap();
}
