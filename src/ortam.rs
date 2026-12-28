//! İşletim sisteminden istenenler: saat, girdi, uyku, görev iş parçacığı. Tarayıcıda (wasm32) bunların yerini sayfa tutar
//! (`tarayici.rs`); öbür hedeflerde standart kütüphanenin kendisidir.

use std::path::{Path, PathBuf};

/// Yolun bağlantıları çözülmüş, tam hâli.
pub fn real_path(p: &Path) -> std::io::Result<PathBuf> {
    let r = p.canonicalize()?;
    #[cfg(windows)]
    let r = crate::windows::plain_path(r);
    Ok(r)
}

/// Zincirin (her sertifika: 3 bayt boy, DER) kökünü işletim sisteminden iste: PEM, yoksa boş.
pub fn ask_root(chain: &[u8], ms: i64) -> String {
    #[cfg(windows)]
    return crate::windows::ask_root(chain, ms as u32);
    #[cfg(not(windows))]
    {
        let _ = (chain, ms);
        String::new()
    }
}

/// Windows'ta `hosts` dosyası; `SystemRoot` çekirdeğin kendi adıdır, Windows hangi sürücüde olursa olsun doğru yeri gösterir.
pub const WINDOWS_HOSTS: &str = r"\\?\GLOBALROOT\SystemRoot\System32\drivers\etc\hosts";

/// Ağ ayarları (`uçSistem`): 0 `hosts` dosyasının yolu, 1 ad sunucuları, 2 kök sertifikalar; son ikisini dosyada tutan sistemde boş.
pub fn network(what: i64) -> String {
    #[cfg(windows)]
    return crate::windows::network(what);
    #[cfg(not(windows))]
    if what == 0 { "/etc/hosts".into() } else { String::new() }
}

/// Bütün dosya.
pub fn read_file(p: &str) -> std::io::Result<Vec<u8>> {
    std::fs::read(p)
}

#[cfg(not(target_arch = "wasm32"))]
mod burada {
    pub use std::thread::sleep;
    pub use std::time::{Instant, SystemTime};

    use std::io::BufRead;

    /// Girdiden bir satır (satır sonuyla); boşsa girdi bitmiştir.
    pub fn read_line(line: &mut Vec<u8>) {
        if std::io::stdin().lock().read_until(b'\n', line).is_err() {
            line.clear();
        }
    }

    /// Derlemeyi durdurmayan tanı.
    pub fn diagnose(s: &str) {
        eprint!("{s}");
    }

    pub fn pid() -> u32 {
        std::process::id()
    }

    #[cfg(windows)]
    pub use crate::windows::random;

    /// İşletim sisteminin rastgele 64 biti; kaynak yoksa `None`.
    #[cfg(not(windows))]
    pub fn random() -> Option<u64> {
        use std::io::Read;
        thread_local!(static KAYNAK: Option<std::fs::File> = std::fs::File::open("/dev/urandom").ok());
        KAYNAK.with(|f| {
            let mut b = [0; 8];
            f.as_ref()?.read_exact(&mut b).ok()?;
            Some(u64::from_le_bytes(b))
        })
    }

    pub struct Thread<T>(std::thread::JoinHandle<T>);

    impl<T: Send + 'static> Thread<T> {
        pub fn spawn(f: impl FnOnce() -> T + Send + 'static) -> std::io::Result<Thread<T>> {
            Ok(Thread(std::thread::Builder::new().stack_size(64 << 20).spawn(f)?))
        }

        /// `None`: iş parçacığı çöktü.
        pub fn join(self) -> Option<T> {
            self.0.join().ok()
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod burada {
    use std::time::Duration;

    #[link(wasm_import_module = "ortam")]
    unsafe extern "C" {
        /// 1970'ten beri milisaniye.
        safe fn saat() -> f64;
        safe fn uyu(ms: f64);
        /// Tarayıcının güvenli rastgele 32 biti.
        safe fn rastgele() -> i32;
        /// Sıradaki girdi satırının baytını verir; satır 10 ile biter, girdi bitince -1.
        safe fn oku() -> i32;
        /// `kanal`: 0 programın çıktısı, 1 tanı ve panik.
        fn yaz(kanal: i32, p: *const u8, n: usize);
    }

    fn now() -> Duration {
        Duration::from_secs_f64(saat().max(0.0) / 1000.0)
    }

    #[derive(Clone, Copy)]
    pub struct Instant(Duration);

    impl Instant {
        pub fn now() -> Instant {
            Instant(now())
        }
        pub fn elapsed(&self) -> Duration {
            now().saturating_sub(self.0)
        }
    }

    pub struct SystemTime(Duration);

    impl SystemTime {
        pub fn now() -> SystemTime {
            SystemTime(now())
        }
        pub fn duration_since(&self, _epoch: std::time::SystemTime) -> Result<Duration, ()> {
            Ok(self.0)
        }
    }

    pub fn random() -> Option<u64> {
        Some((rastgele() as u32 as u64) << 32 | rastgele() as u32 as u64)
    }

    pub fn sleep(d: Duration) {
        uyu(d.as_secs_f64() * 1000.0)
    }

    pub fn read_line(line: &mut Vec<u8>) {
        while let Ok(b) = u8::try_from(oku()) {
            line.push(b);
            if b == b'\n' {
                break;
            }
        }
    }

    /// Programın çıktısı.
    pub fn output(b: &[u8]) {
        // SAFETY: sayfa baytları çağrı sürerken kopyalar, saklamaz.
        unsafe { yaz(0, b.as_ptr(), b.len()) }
    }

    pub fn diagnose(s: &str) {
        // SAFETY: `output`taki gibi.
        unsafe { yaz(1, s.as_ptr(), s.len()) }
    }

    pub fn pid() -> u32 {
        1
    }

    /// İş parçacığı yok: görev başlatıldığı anda sonuna dek koşar. Görev yalıtılmıştır ve çıktısı beklendiğinde yazılır (öneri 007);
    /// programın gördüğü sonuç aynıdır.
    pub struct Thread<T>(T);

    impl<T> Thread<T> {
        pub fn spawn(f: impl FnOnce() -> T) -> std::io::Result<Thread<T>> {
            Ok(Thread(f()))
        }
        pub fn join(self) -> Option<T> {
            Some(self.0)
        }
    }
}

pub use burada::*;
