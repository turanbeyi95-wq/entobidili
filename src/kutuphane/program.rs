//! `standart/program`ın başlattığı programlar, sanal makine yolu (öneri 047). Yerel karşılığı: `yerel/program.rs`.
//! Sonuçlar tek sayıdır: eksi ise işletim sisteminin hata kodu (Linux numaralarıyla); çeviriyi `standart/program.ent` yapar.

#[cfg(windows)]
pub use crate::windows_program::{Programs, environment};
#[cfg(target_os = "linux")]
pub use linux::Programs;
#[cfg(not(any(target_os = "linux", windows)))]
pub use yok::Programs;

/// 0: ortam değişkenleri, her biri "AD=değer" ve ardında sıfır; 1: çalışılan klasör, yoksa boş.
#[cfg(unix)]
pub fn environment(what: i64) -> Vec<u8> {
    use std::os::unix::ffi::OsStringExt;
    if what == 1 {
        return std::env::current_dir().map_or(vec![], |d| d.into_os_string().into_vec());
    }
    std::env::vars_os().flat_map(|(k, v)| [k.into_vec(), vec![b'='], v.into_vec(), vec![0]].concat()).collect()
}

#[cfg(not(any(unix, windows)))]
pub fn environment(_what: i64) -> Vec<u8> {
    vec![]
}

#[cfg(not(any(target_os = "linux", windows)))]
mod yok {
    /// Bu sistemde program başlatılamıyor.
    const NO_SYSTEM: i64 = 38;

    #[derive(Default)]
    pub struct Programs;

    impl Programs {
        pub fn open(&mut self, _packet: &[u8], _counts: [usize; 3], _mode: i64, _input: &[u8]) -> i64 {
            -NO_SYSTEM
        }
        pub fn read(&mut self, _no: i64, _ms: i64, _to: &mut [u8]) -> i64 {
            0
        }
        pub fn act(&mut self, _no: i64, _what: i64) -> i64 {
            -NO_SYSTEM
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::ffi::{CStr, c_char, c_int, c_long, c_ulong, c_void};
    use std::fs::File;
    use std::io::{Error, Read, Write};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::{Child, Command, Stdio};

    /// Kip: kendi süreç grubunda; bu programın ekranını kullanır.
    const OWN_GROUP: i64 = 1;
    const SCREEN: i64 = 2;
    /// Hata, klasöre geçerken oldu.
    const FOLDER: i32 = 1_000_000;
    const IO: i64 = 5;
    const BAD_NUMBER: i64 = 9;
    const TIMED_OUT: i64 = 110;
    const NOT_FOUND: i32 = 2;
    const DENIED: i32 = 13;
    const NOT_FOLDER: i32 = 20;
    const KILL: c_int = 9;
    const CHILD_ENDED: c_int = 17;
    const PIDFD_OPEN: c_long = 434;
    const FIONREAD: c_ulong = 0x541b;
    const READABLE: i16 = 1;

    #[repr(C)]
    struct PollFd {
        fd: i32,
        want: i16,
        got: i16,
    }

    unsafe extern "C" {
        fn memfd_create(name: *const c_char, flags: u32) -> c_int;
        fn syscall(n: c_long, ...) -> c_long;
        fn poll(list: *mut PollFd, n: c_ulong, ms: c_int) -> c_int;
        fn ioctl(fd: c_int, what: c_ulong, ...) -> c_int;
        fn kill(pid: c_int, signal: c_int) -> c_int;
        fn signal(n: c_int, handler: usize) -> usize;
        fn prctl(what: c_int, ...) -> c_int;
        fn chdir(path: *const c_char) -> c_int;
        fn execve(path: *const c_char, args: *const *const c_char, env: *const *const c_char) -> c_int;
    }

    struct Running {
        child: Child,
        ended: OwnedFd,
        group: bool,
        /// Çıktı ve hata boruları; kapanınca `None`.
        out: [Option<File>; 2],
        /// Program bittiği anda borularda duran, okunmayı bekleyen baytlar.
        rest: Option<[usize; 2]>,
    }

    /// Numara → program; `None`: bırakılmış.
    #[derive(Default)]
    pub struct Programs(Vec<Option<Running>>);

    fn code(e: Error) -> i64 {
        -(e.raw_os_error().map_or(IO, |c| c as i64))
    }

    /// Boru gibi dolmayan, yazarken karşı tarafı beklemeyen girdi: bellekteki dosya.
    fn input_file(data: &[u8]) -> std::io::Result<File> {
        // SAFETY: ad sıfırla biten sabit metindir; dönen numara yalnız burada sahiplenilir.
        let mut f = unsafe {
            let fd = memfd_create(c"girdi".as_ptr(), 1);
            if fd < 0 {
                return Err(Error::last_os_error());
            }
            File::from_raw_fd(fd)
        };
        f.write_all(data)?;
        std::io::Seek::rewind(&mut f)?;
        Ok(f)
    }

    impl Programs {
        pub fn open(&mut self, packet: &[u8], counts: [usize; 3], mode: i64, input: &[u8]) -> i64 {
            self.start(packet, counts, mode, input).unwrap_or_else(code)
        }

        fn start(&mut self, packet: &[u8], counts: [usize; 3], mode: i64, input: &[u8]) -> std::io::Result<i64> {
            // İşaretçiler tamsayı olarak taşınır: kapanış yalnız çatalda, `packet` yaşarken koşar.
            let mut texts = packet
                .split_inclusive(|b| *b == 0)
                .map(|t| CStr::from_bytes_with_nul(t).expect("iç hata: sıfırla bitmeyen paket").as_ptr() as usize);
            let [paths, args, env] = counts.map(|n| texts.by_ref().take(n).chain([0]).collect::<Vec<usize>>());
            let folder = texts.next().expect("iç hata: klasörsüz paket");
            let mut c = Command::new("/");
            let (screen, group) = (mode & SCREEN != 0, mode & OWN_GROUP != 0);
            match input.is_empty() {
                false => _ = c.stdin(Stdio::from(input_file(input)?)),
                true if !screen => _ = c.stdin(Stdio::null()),
                true => {}
            }
            if !screen {
                c.stdout(Stdio::piped()).stderr(Stdio::piped());
            }
            if group {
                c.process_group(0);
            }
            // Programa geçen `execve`dir: `Command`ın kendisi yalın adı arar, tanımadığı dosyayı kabuğa verir.
            let run = move || {
                // SAFETY: çatal ile `execve` arasında yalnız sistem çağrısı yapılır, bellek ayrılmaz. İşaretçiler, `spawn` dönene dek
                // yaşayan paketteki sıfırla biten metinleri gösterir; listeler sıfırla biter.
                unsafe {
                    prctl(1, KILL as c_ulong);
                    if *(folder as *const u8) != 0 && chdir(folder as *const c_char) != 0 {
                        return Err(Error::from_raw_os_error(FOLDER + Error::last_os_error().raw_os_error().unwrap_or(0)));
                    }
                    let mut seen = NOT_FOUND;
                    for p in &paths[..paths.len() - 1] {
                        execve(*p as *const c_char, args.as_ptr().cast(), env.as_ptr().cast());
                        match Error::last_os_error().raw_os_error() {
                            Some(NOT_FOUND | NOT_FOLDER) => {}
                            Some(DENIED) => seen = DENIED,
                            Some(e) => return Err(Error::from_raw_os_error(e)),
                            None => {}
                        }
                    }
                    Err(Error::from_raw_os_error(seen))
                }
            };
            // SAFETY: `run`daki açıklama. `signal`: çocuğun bitişi yok sayılıyorsa çekirdek bitiş kodunu saklamaz; öntanımlıya döner.
            let mut child = unsafe {
                signal(CHILD_ENDED, 0);
                c.pre_exec(run).spawn()?
            };
            // SAFETY: yeni numara yalnız burada sahiplenilir.
            let ended = unsafe {
                let fd = syscall(PIDFD_OPEN, child.id() as c_long, 0 as c_long);
                if fd < 0 {
                    let e = Error::last_os_error();
                    _ = child.kill();
                    _ = child.wait();
                    return Err(e);
                }
                OwnedFd::from_raw_fd(fd as i32)
            };
            let out = [child.stdout.take().map(OwnedFd::from), child.stderr.take().map(OwnedFd::from)].map(|f| f.map(File::from));
            self.0.push(Some(Running { child, ended, group, out, rest: None }));
            Ok(self.0.len() as i64 - 1)
        }

        /// Okunan bayt (hata çıktısındansa + 2^32); 0: bitti, hepsi okundu.
        pub fn read(&mut self, no: i64, ms: i64, to: &mut [u8]) -> i64 {
            match self.0.get_mut(no as usize) {
                Some(Some(r)) => r.read(ms, to).unwrap_or_else(code),
                _ => -BAD_NUMBER,
            }
        }

        pub fn act(&mut self, no: i64, what: i64) -> i64 {
            let Some(slot @ Some(_)) = self.0.get_mut(no as usize) else { return -BAD_NUMBER };
            if what == 0 {
                let r = slot.as_ref().unwrap();
                let pid = r.child.id() as c_int;
                // SAFETY: yalnız sayı alan çağrı. Numara başkasına geçmiş olamaz: çocuk daha beklenmedi.
                unsafe { kill(if r.group { -pid } else { pid }, KILL) };
                return 0;
            }
            match slot.take().unwrap().child.wait() {
                Ok(s) => s.code().unwrap_or_else(|| -s.signal().unwrap_or(0)) as i64,
                Err(e) => code(e),
            }
        }
    }

    impl Running {
        fn read(&mut self, ms: i64, to: &mut [u8]) -> std::io::Result<i64> {
            loop {
                if let Some(rest) = &mut self.rest {
                    for (i, left) in rest.iter_mut().enumerate() {
                        while *left > 0 {
                            let n = (*left).min(to.len());
                            let n = self.out[i].as_mut().map_or(Ok(0), |f| f.read(&mut to[..n]))?;
                            *left = if n == 0 { 0 } else { *left - n };
                            if n > 0 {
                                return Ok((i as i64) << 32 | n as i64);
                            }
                        }
                    }
                    return Ok(0);
                }
                let fd = |f: &Option<File>| f.as_ref().map_or(-1, |f| f.as_raw_fd());
                let mut list = [fd(&self.out[0]), fd(&self.out[1]), self.ended.as_raw_fd()].map(|fd| PollFd { fd, want: READABLE, got: 0 });
                // SAFETY: liste çağrı boyunca yaşar, boyu doğrudur.
                match unsafe { poll(list.as_mut_ptr(), 3, ms.clamp(-1, i32::MAX as i64) as c_int) } {
                    0 => return Ok(-TIMED_OUT),
                    n if n < 0 => return Err(Error::last_os_error()),
                    _ => {}
                }
                // Önce bitişe bakılır: geride kalan torun durmadan yazıyorsa borular hiç boşalmaz.
                if list[2].got != 0 {
                    // Torunların sonradan yazacağı beklenmez.
                    self.rest = Some([0, 1].map(|i| {
                        let mut n: c_int = 0;
                        // SAFETY: `FIONREAD` verilen adrese tek bir `int` yazar.
                        if let Some(f) = &self.out[i] {
                            unsafe { ioctl(f.as_raw_fd(), FIONREAD, &mut n as *mut c_int as *mut c_void) };
                        }
                        n.max(0) as usize
                    }));
                } else if let Some(i) = (0..2).find(|i| list[*i].got != 0) {
                    match self.out[i].as_mut().unwrap().read(to)? {
                        0 => self.out[i] = None,
                        n => return Ok((i as i64) << 32 | n as i64),
                    }
                }
            }
        }
    }
}
