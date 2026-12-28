//! Windows'taki ağ sınamalarının köprüsü: bu bilgisayardaki sınama ile sanal makinenin içindeki program konuşur. Bağlantının iki ucunda olan
//! (veri, tek yönlü bitiş, sıfırlama) öbür uca aynen geçer.
//!
//!     kopru.exe --sunucu <bilgi yeri> <kapı> <program> [argüman…]   program sunucudur: dışarıdan <kapı>ya gelen, programın dinlediği kapıya
//!                                                                  geçer; yazdığı satırlar ve çıkış kodu bilgi yerine gider
//!     kopru.exe --istemci <kapı,kapı…> <kök.der> <girdi> <program>  programın 127.0.0.1, 127.0.0.2 ve ::1'de bağlandığı kapılar dışarıya geçer;
//!                                                                  kök sertifika Windows'un listesine konur ("-": konmaz)
//!     kopru.exe --damla <kaç bayt> <program> [argüman…]             programa bir kapı verir; bağlanan her sokete o kadar baytı tek tek,
//!                                                                  arada 5–25 ms bekleyerek yollar: süresi dolan okuma veri yitirmemeli
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::windows::io::AsRawSocket;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::spawn;
use std::time::{Duration, Instant};

/// Sanal makineden bakınca bu bilgisayar.
const OUTSIDE: &str = "10.0.2.2";

#[repr(C)]
struct PollFd {
    fd: usize,
    want: i16,
    got: i16,
}

#[link(name = "ws2_32", kind = "raw-dylib")]
unsafe extern "system" {
    fn setsockopt(s: usize, level: i32, name: i32, value: *const [u16; 2], len: i32) -> i32;
    fn WSAPoll(list: *mut PollFd, n: u32, ms: i32) -> i32;
}

#[link(name = "crypt32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CertOpenStore(kind: usize, encoding: u32, provider: usize, flags: u32, what: *const u16) -> usize;
    fn CertAddEncodedCertificateToStore(store: usize, encoding: u32, der: *const u8, len: u32, how: u32, out: usize) -> i32;
    fn CertCloseStore(store: usize, flags: u32) -> i32;
}

/// Bağlantı kapatılınca bitiş değil sıfırlama gider.
fn reset(s: &TcpStream) {
    // SAFETY: soket açık; `struct linger` iki 16 bitlik sayıdır (SOL_SOCKET, SO_LINGER).
    unsafe { setsockopt(s.as_raw_socket() as usize, 0xffff, 0x80, &[1, 0], 4) };
}

/// Okunacak bir şey (veri, bitiş, hata) var mı, 20 ms beklenir. `set_read_timeout` kullanılmaz: Windows'ta süresi dolan `recv` soketi
/// belirsiz bırakır (Winsock belgesi, `SO_RCVTIMEO`); 24.000 bağlantının birinde yanıt yitiyordu.
fn ready(s: &TcpStream) -> bool {
    let mut p = PollFd { fd: s.as_raw_socket() as usize, want: 0x100, got: 0 };
    // SAFETY: soket açık, `p` çağrı boyunca yaşar (POLLRDNORM).
    unsafe { WSAPoll(&mut p, 1, 20) != 0 }
}

/// Bununla biten veri "bağlantıyı sıfırla" demektir: sanal makinenin ağı dışarıdaki sıfırlamayı olağan bitişe çevirir.
const RESET: &[u8] = b"\0KOPAR";

/// Bir yön. `broken`: öbür yön bağlantıyı sıfırlamaya karar verdi; soketler bitiş gönderilmeden bırakılır, son bırakan sıfırlar.
fn copy(mut from: TcpStream, mut to: TcpStream, broken: Arc<AtomicBool>) {
    let mut b = vec![0; 1 << 16];
    while !broken.load(Relaxed) {
        if !ready(&from) {
            continue;
        }
        match from.read(&mut b) {
            Ok(0) => {
                let _ = to.shutdown(Shutdown::Write);
                return;
            }
            Ok(n) if !b[..n].ends_with(RESET) && to.write_all(&b[..n]).is_ok() => {}
            _ => {
                broken.store(true, Relaxed);
                [&from, &to].into_iter().for_each(reset);
            }
        }
    }
}

fn relay(l: TcpListener, to: String) {
    spawn(move || {
        for a in l.incoming().flatten() {
            let to = to.clone();
            spawn(move || {
                let Ok(b) = TcpStream::connect(&to) else { return reset(&a) };
                let _ = (a.set_nodelay(true), b.set_nodelay(true));
                let (a2, b2) = (a.try_clone().unwrap(), b.try_clone().unwrap());
                let broken = Arc::new(AtomicBool::new(false));
                let broken2 = broken.clone();
                let back = spawn(move || copy(b2, a2, broken2));
                copy(a, b, broken);
                let _ = back.join();
            });
        }
    });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args[0] == "--sunucu" {
        let mut out = TcpStream::connect(&args[1]).expect("bilgi yerine bağlanılamadı");
        let mut child =
            Command::new(&args[3]).args(&args[4..]).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().expect("program başlamadı");
        let (stdout, child) = (child.stdout.take().unwrap(), Arc::new(Mutex::new(child)));
        // Sınama bitene dek beklenir: köprülerin sonuncusu kapanınca makine de kapanır.
        let (mut end, running) = (out.try_clone().unwrap(), child.clone());
        let over = spawn(move || {
            let _ = end.read(&mut [0]);
            let _ = running.lock().unwrap().kill();
        });
        let mut listener = Some(TcpListener::bind(format!("0.0.0.0:{}", args[2])).expect("kapı açılmadı"));
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let (Some((_, rest)), true) = (line.split_once("localhost:"), listener.is_some()) {
                let port: String = rest.chars().take_while(char::is_ascii_digit).collect();
                relay(listener.take().unwrap(), format!("127.0.0.1:{port}"));
            }
            let _ = writeln!(out, "{line}");
        }
        let code = child.lock().unwrap().wait().unwrap().code().unwrap_or(-1);
        let _ = writeln!(out, "çıkış {code}");
        let _ = over.join();
        return;
    }
    if args[0] == "--damla" {
        let (n, l) = (args[1].parse::<u32>().unwrap(), TcpListener::bind("127.0.0.1:0").unwrap());
        let port = l.local_addr().unwrap().port().to_string();
        spawn(move || {
            for (no, mut s) in l.incoming().flatten().enumerate() {
                spawn(move || {
                    let _ = s.set_nodelay(true);
                    let mut x = no as u64 * 7919 + 1;
                    for i in 0..n {
                        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                        let until = Instant::now() + Duration::from_micros(5000 + (x >> 33) % 20000);
                        while Instant::now() < until {
                            std::thread::sleep(Duration::from_micros(200));
                        }
                        if s.write_all(&[i as u8]).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        let code = Command::new(&args[2]).args(&args[3..]).arg(port).status().expect("program başlamadı").code().unwrap_or(-1);
        std::process::exit(code);
    }
    if args[2] != "-" {
        trust(&std::fs::read(&args[2]).expect("kök okunamadı"));
    }
    for port in args[1].split(',') {
        for at in ["127.0.0.1", "127.0.0.2", "[::1]"] {
            relay(TcpListener::bind(format!("{at}:{port}")).expect("kapı açılmadı"), format!("{OUTSIDE}:{port}"));
        }
    }
    let input = std::fs::File::open(&args[3]).expect("girdi okunamadı");
    let code = Command::new(&args[4]).args(&args[5..]).stdin(input).status().expect("program başlamadı").code().unwrap_or(-1);
    std::process::exit(code);
}

/// Sertifikayı bilgisayarın güvenilen köklerine koyar.
fn trust(der: &[u8]) {
    let name: Vec<u16> = "ROOT\0".encode_utf16().collect();
    // SAFETY: bilgisayarın kök deposu (CERT_STORE_PROV_SYSTEM_W, CERT_SYSTEM_STORE_LOCAL_MACHINE); `der` çağrı boyunca yaşar.
    unsafe {
        let s = CertOpenStore(10, 0, 0, 0x2_0000, name.as_ptr());
        assert!(s != 0 && CertAddEncodedCertificateToStore(s, 1, der.as_ptr(), der.len() as u32, 4, 0) != 0, "kök eklenemedi");
        CertCloseStore(s, 0);
    }
}
