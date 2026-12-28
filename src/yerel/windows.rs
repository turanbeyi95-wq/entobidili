//! Windows'ta çalışan program (öneri 045): işletim sistemi çağrılarının Windows'taki karşılıkları.
//!
//! Üretilen kodun geri kalanı Linux'unkidir ve sisteme yalnız `Op::Syscall`, `Op::Mmap`, `Op::Munmap`, `Op::Mremap` ile dokunur. Bunların yerine
//! buradaki yordamlar çağrılır; sözleşmeleri aynıdır: sonuç 0 ve üstü, hata eksi Linux kodudur, iletiler iki sistemde aynı çıkar.
//! Dosya numarası 0, 1, 2 ölçünlü akışlardır; ötekiler Windows'un tutamacının kendisidir (hep 4 ve üstü).

use super::ara::{Bin, Bit, Lower, Op, Prog, V};
use super::deger::{Loc, Rt};
use super::pe::{Func, Imports};
use super::sistem::Sys;
use super::x86::Cc;
use crate::tip::Num;

/// Windows yordamları.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shim {
    /// Yazar (dosya, adres, boy): yazılan bayt sayısı.
    Write,
    /// Akış konsol mu (dosya): 0/1.
    Console,
    Alloc,
    Free,
    /// Büyütür (adres, eski boy, yeni boy): yerinde, ayrılan adres aralığı yetmezse kopyalayarak (`win_alloc`).
    Move,
    /// `clock_gettime` (saat, yer): 0 gerçek zaman, 1 program boyunca geri gitmeyen saat.
    Clock,
    /// `getrandom` (yer, boy).
    Random,
    /// `nanosleep` (süre).
    Sleep,
    /// `read` (dosya, adres, boy).
    Read,
    /// UTF-16'dan UTF-8'e (kaynak, birim sayısı, hedef): yazılan bayt sayısı. Eşi olmayan vekil birim üç baytla yazılır, böyle metni
    /// UTF-8 denetimi geri çevirir.
    Utf8,
    /// Komut satırı, Linux'un başlangıç yığınının düzeninde: `[sayı][ad][argüman…][0]`.
    Args,
    /// Program bitiyor: pencere yalnız onunsa (çift tıklanmışsa) kapanmadan önce Enter bekler, yoksa yazdıkları okunamadan kaybolur.
    Pause,

    // Dosya ve klasör (`windows_dosya.rs`).
    /// Windows hata kodundan eksi Linux kodu.
    Code,
    /// UTF-8'den UTF-16'ya (kaynak, hedef): birim sayısı.
    Utf16,
    /// Yol: (UTF-16 tampon, boyu) ya da (0, eksi kod).
    Path,
    /// Açık klasördeki adı açar (klasör, ad, erişim, seçenekler).
    Nt,
    /// Açılmış şeyi siler.
    Erase,
    /// Tutamaca artık güvenilmez.
    Break,
    Open,
    /// `mmap` ile dosya eşleme (dosya, konum, boy): okunur, yazılır, ortak.
    View,
    Close,
    Fstat,
    Stat,
    Unlink,
    Rename,
    MakeDir,
    ModeAt,
    Mode,
    Resize,
    Sync,
    Lock,
    List,
    /// Konumdan okuma; doğru: konuma yazma.
    Chunk(bool),
    Thread,
    // Ağ (`windows_ag.rs`).
    NetCode,
    Socket,
    Connect,
    Bind,
    Listen,
    SockName,
    SockError,
    /// Okumanın bekleme sınırı; doğru: yazmanın.
    SockWait(bool),
    /// Beklemeyen soket (1) ya da bekleyen (0).
    SockQuick,
    SockClose,
    Shut,
    Send,
    /// Doğru: veri yoksa beklemeden döner.
    Recv(bool),
    Accept,
    Ready,
    Poll,
    Servers,
    Roots,
    AskRoot,
    // Başlatılan programlar (`windows_program.rs`).
    /// Boru; doğru: çocuk okur.
    Pipe(bool),
    /// Bu programın akışının çocuğa geçen eşi.
    Lend,
    ProcOpen,
    ProcRead,
    ProcAct,
    ProcFree,
    Environment,
}

impl Shim {
    pub fn name(self) -> (&'static str, u32) {
        match self {
            Shim::Write => ("_win.yaz", 3),
            Shim::Console => ("_win.konsolMu", 1),
            Shim::Alloc => ("_win.ayır", 1),
            Shim::Free => ("_win.bırak", 2),
            Shim::Move => ("_win.büyüt", 3),
            Shim::Clock => ("_win.saat", 2),
            Shim::Random => ("_win.rastgele", 2),
            Shim::Sleep => ("_win.uyu", 1),
            Shim::Read => ("_win.oku", 3),
            Shim::Utf8 => ("_win.utf8", 3),
            Shim::Args => ("_win.argümanlar", 0),
            Shim::Pause => ("_win.bekle", 0),
            Shim::Code => ("_win.kod", 1),
            Shim::Utf16 => ("_win.utf16", 2),
            Shim::Path => ("_win.yol", 1),
            Shim::Nt => ("_win.içindenAç", 4),
            Shim::Erase => ("_win.kaldır", 1),
            Shim::Break => ("_win.boz", 1),
            Shim::Open => ("_win.aç", 3),
            Shim::View => ("_win.eşle", 3),
            Shim::Close => ("_win.kapat", 1),
            Shim::Fstat => ("_win.bilgi", 2),
            Shim::Stat => ("_win.yolBilgisi", 3),
            Shim::Unlink => ("_win.sil", 3),
            Shim::Rename => ("_win.taşı", 3),
            Shim::MakeDir => ("_win.klasör", 1),
            Shim::ModeAt => ("_win.yolİzni", 2),
            Shim::Mode => ("_win.izin", 2),
            Shim::Resize => ("_win.boy", 2),
            Shim::Sync => ("_win.kesinleştir", 1),
            Shim::Lock => ("_win.kilit", 1),
            Shim::List => ("_win.listele", 3),
            Shim::Chunk(false) => ("_win.parçaOku", 4),
            Shim::Chunk(true) => ("_win.parçaYaz", 4),
            Shim::Thread => ("_win.görevNo", 0),
            Shim::NetCode => ("_win.ağKodu", 1),
            Shim::Socket => ("_win.soket", 2),
            Shim::Connect => ("_win.bağlan", 3),
            Shim::Bind => ("_win.kapıAl", 3),
            Shim::Listen => ("_win.dinle", 1),
            Shim::SockName => ("_win.soketAdı", 3),
            Shim::SockError => ("_win.soketHatası", 2),
            Shim::SockWait(false) => ("_win.okumaSüresi", 2),
            Shim::SockWait(true) => ("_win.yazmaSüresi", 2),
            Shim::SockQuick => ("_win.beklemesin", 2),
            Shim::SockClose => ("_win.soketKapat", 1),
            Shim::Shut => ("_win.yazmayıBitir", 1),
            Shim::Send => ("_win.gönder", 3),
            Shim::Recv(false) => ("_win.al", 3),
            Shim::Recv(true) => ("_win.gelmişiAl", 3),
            Shim::Accept => ("_win.kabulEt", 1),
            Shim::Ready => ("_win.bağlandıMı", 2),
            Shim::Poll => ("_win.olayBekle", 3),
            Shim::Servers => ("_win.adSunucuları", 0),
            Shim::Roots => ("_win.kökler", 0),
            Shim::AskRoot => ("_win.kökİste", 3),
            Shim::Pipe(false) => ("_win.çıktıBorusu", 0),
            Shim::Pipe(true) => ("_win.girdiBorusu", 0),
            Shim::Lend => ("_win.akışVer", 1),
            Shim::ProcOpen => ("_win.programAç", 1),
            Shim::ProcRead => ("_win.programOku", 4),
            Shim::ProcAct => ("_win.programİşi", 2),
            Shim::ProcFree => ("_win.programBırak", 1),
            Shim::Environment => ("_win.ortam", 1),
        }
    }
}

/// Başlangıç kodunun çağırdığı yordamların sıraları.
#[derive(Clone, Copy)]
pub struct Win {
    pub write: usize,
    pub console: usize,
    pub pause: usize,
    pub clock: Option<usize>,
    pub random: Option<usize>,
}

/// Çıktıda bölünen harf (beklenen bayt sayısı, o ana dek toplanan harf kodu); sonra ortak olanlar (`win_shared`): girdide bölünen
/// harfin ilk yarısı; güvenilmeyen tutamaç var mı (`Break`). Beşincisi iş parçacığınındır: ayırıcının son istediği boy (`win_chunk`).
/// Altıncısı ortaktır: ağ kütüphanesi açıldı mı (`windows_ag.rs`).
const STATE_WORDS: u32 = 6;
/// Konsola bir seferde yazılan, konsoldan bir seferde okunan en çok UTF-16 birimi: Windows satırın okunandan artanını atabilir, kendi satır
/// düzenleyicisi de 4096'dan uzununu almaz.
const UNITS: i64 = 4096;
/// `MEM_COMMIT`, `MEM_RESERVE`, `MEM_RELEASE`, `PAGE_READWRITE`.
const COMMIT: i64 = 0x1000;
const RESERVE: i64 = 0x2000;
const RELEASE: i64 = 0x8000;
const READ_WRITE: i64 = 4;
/// Ayrılan adres aralığı istenenin kaç katı (2'nin kuvveti) ve sonundaki hiç açılmayan parça.
const ROOM: i64 = 5;
const GUARD: i64 = 1 << 16;

/// Buradaki yordamlardan biri mi? (`uret.rs`, yığın boyu)
pub fn is_shim(f: &super::ara::Func) -> bool {
    f.rt && f.name.starts_with("_win.")
}

/// Programın Windows'tan istediği işlevler.
pub fn imports(p: &Prog) -> Imports {
    let used = p.funcs.iter().flat_map(|f| &f.code).filter_map(|o| if let Op::Win(_, f, _) = o { Some(*f) } else { None });
    let threads = [Func::CreateThread, Func::ExitThread, Func::GetLastError].into_iter().filter(|_| p.tasks.is_some());
    Imports::new(used.chain([Func::ExitProcess]).chain(threads).collect())
}

impl Lower<'_> {
    pub fn win_start(&mut self) -> Win {
        let mut f = |k| self.helper(Rt::Win(k));
        Win { write: f(Shim::Write), console: f(Shim::Console), pause: f(Shim::Pause), clock: None, random: None }
    }

    /// Kuyruk bitti: başlangıcın istediği yordamlar da eklenir.
    pub fn win_late(&mut self, w: &mut Win) {
        if self.wants_clock() {
            w.clock = Some(self.helper(Rt::Win(Shim::Clock)));
        }
        if self.wants_seed() {
            w.random = Some(self.helper(Rt::Win(Shim::Random)));
        }
    }

    /// Linux çağrısı yerine yordam; başka komut olduğu gibi kalır.
    pub fn to_windows(&mut self, op: Op) -> Op {
        // Yolu hep çalışılan klasörden başlayan çağrı: klasör argümanı verilmez.
        let here = |args: &[V], take: &[usize]| {
            assert!(matches!(args[0], V::K(super::sistem::HERE)), "iç hata: klasöre göre çağrının Windows karşılığı yok");
            take.iter().map(|i| args[*i]).collect::<Vec<V>>()
        };
        let (k, d, args) = match op {
            Op::Mmap(d, n) => (Shim::Alloc, d, vec![n]),
            Op::Mremap(d, p, old, new) => (Shim::Move, d, vec![p, old, new]),
            Op::Munmap(p, n) => (Shim::Free, self.tmp(), vec![p, n]),
            Op::Syscall(d, s, args) => match s {
                Sys::Read => (Shim::Read, d, args),
                Sys::Write => (Shim::Write, d, args),
                Sys::ClockGettime => (Shim::Clock, d, args),
                Sys::Getrandom => (Shim::Random, d, args[..2].to_vec()),
                Sys::Nanosleep => (Shim::Sleep, d, args[..1].to_vec()),
                Sys::Openat => (Shim::Open, d, args[..3].to_vec()),
                Sys::Mmap => (Shim::View, d, vec![args[4], args[5], args[1]]),
                Sys::Close => (Shim::Close, d, args),
                Sys::Fstat => (Shim::Fstat, d, args),
                Sys::Fstatat => (Shim::Stat, d, here(&args, &[1, 2, 3])),
                Sys::Unlinkat => (Shim::Unlink, d, args),
                Sys::Renameat2 => (Shim::Rename, d, here(&args, &[1, 3, 4])),
                Sys::Mkdirat => (Shim::MakeDir, d, here(&args, &[1])),
                Sys::Fchmodat => (Shim::ModeAt, d, here(&args, &[1, 2])),
                Sys::Fchmod => (Shim::Mode, d, args),
                Sys::Ftruncate => (Shim::Resize, d, args),
                Sys::Fsync => (Shim::Sync, d, args),
                Sys::Flock => (Shim::Lock, d, args[..1].to_vec()),
                Sys::Getdents => (Shim::List, d, args),
                Sys::Pread => (Shim::Chunk(false), d, args),
                Sys::Pwrite => (Shim::Chunk(true), d, args),
                Sys::Gettid => (Shim::Thread, d, args),
                Sys::Socket => (Shim::Socket, d, args[..2].to_vec()),
                Sys::Connect => (Shim::Connect, d, args),
                Sys::Bind => (Shim::Bind, d, args),
                Sys::Listen => (Shim::Listen, d, args[..1].to_vec()),
                Sys::Getsockname => (Shim::SockName, d, args),
                Sys::Getsockopt => (Shim::SockError, d, vec![args[0], args[3]]),
                // SO_SNDTIMEO 21, SO_RCVTIMEO 20.
                Sys::Setsockopt => {
                    let V::K(name @ (20 | 21)) = args[2] else { unreachable!("iç hata: soket ayarının Windows karşılığı yok") };
                    (Shim::SockWait(name == 21), d, vec![args[0], args[3]])
                }
                // F_SETFL 0.
                Sys::Fcntl => (Shim::SockQuick, d, vec![args[0], V::K(0)]),
                Sys::Shutdown => (Shim::Shut, d, args[..1].to_vec()),
                Sys::Sendto => (Shim::Send, d, args[..3].to_vec()),
                // MSG_DONTWAIT.
                Sys::Recvfrom => (Shim::Recv(matches!(args[3], V::K(0x40))), d, args[..3].to_vec()),
                Sys::Accept4 => (Shim::Accept, d, args[..1].to_vec()),
                Sys::Ppoll => (Shim::Poll, d, args[..3].to_vec()),
                s => unreachable!("iç hata: {s:?} çağrısının Windows karşılığı yok"),
            },
            _ => return op,
        };
        Op::Rt { f: self.helper(Rt::Win(k)), args, d, d2: None }
    }

    /// Program boyunca duran sözcükler (`Prog::globals`in sonuncusu).
    pub fn win_state(&mut self) -> Loc {
        let (g, p) = (self.c.globals.len() + !self.loan_places.is_empty() as usize, self.tmp());
        self.put(Op::GlobalAddr(p, g as u32, None));
        Loc::Mem(V::R(p), 0)
    }

    /// Bütün iş parçacıklarının ortak sözcüğü. Görevlerin durumu ana akışınkiyle aynı düzendedir.
    pub fn win_shared(&mut self, i: u32) -> Loc {
        let Loc::Mem(p, _) = self.win_state() else { unreachable!() };
        if !self.has_tasks() {
            return Loc::Mem(p, 0).at(i);
        }
        let (own, all) = (self.tmp(), self.tmp());
        self.put(Op::HeapAddr(own));
        self.put(Op::SharedAddr(all));
        let o = self.calc(Bin::Sub, p, V::R(own));
        let p = self.calc(Bin::Add, V::R(all), o);
        Loc::Mem(p, 0).at(i)
    }

    /// Ayırıcının işletim sisteminden isteyeceği boy: küçükten başlar, ikiye katlanır. Linux yalnız dokunulan sayfayı sayar; Windows açılan
    /// her baytı bellek sınırından düşer, `most` ile başlayan yüzlerce görev belleği bitirir.
    pub fn win_chunk(&mut self, size: V, most: i64) -> V {
        let (at, n, big, enough) = (self.win_state().at(4), self.tmp(), self.label(), self.label());
        let last = self.load(at);
        self.put(Op::Wrap(Bin::Add, n, last, last));
        self.put(Op::Br(Cc::Ge, V::R(n), size, enough));
        self.put(Op::Mov(n, size));
        self.put(Op::Label(enough));
        let enough = self.label();
        self.put(Op::Br(Cc::Ge, V::R(n), V::K(1 << 16), enough));
        self.put(Op::Mov(n, V::K(1 << 16)));
        self.put(Op::Label(enough));
        self.put(Op::Br(Cc::Le, V::R(n), V::K(most), big));
        self.put(Op::Mov(n, V::K(most)));
        self.put(Op::Label(big));
        self.store(at, V::R(n));
        V::R(n)
    }

    /// Windows işlevi; sonuç rax'in tamamı.
    pub fn win(&mut self, f: Func, args: Vec<V>) -> V {
        let d = self.tmp();
        self.put(Op::Win(d, f, args));
        V::R(d)
    }

    /// 32 bit sonuç veren işlev: üst yarısı belirsizdir.
    pub fn win32(&mut self, f: Func, args: Vec<V>) -> V {
        let v = self.win(f, args);
        self.bit(Bit::And, v, V::K(0xffff_ffff))
    }

    /// Dosya numarasının tutamacı.
    fn handle(&mut self, fd: V) -> V {
        let (h, own) = (self.tmp(), self.label());
        self.put(Op::Mov(h, fd));
        self.put(Op::Br(Cc::Gt, fd, V::K(2), own));
        // STD_INPUT_HANDLE -10, çıktı -11, hata -12.
        let which = self.calc(Bin::Sub, V::K(-10), fd);
        let s = self.win(Func::GetStdHandle, vec![which]);
        self.put(Op::Mov(h, s));
        self.put(Op::Label(own));
        V::R(h)
    }

    fn is_console(&mut self, h: V) -> V {
        let t = self.scratch(1);
        let at = self.addr(t);
        self.win32(Func::GetConsoleMode, vec![h, at])
    }

    pub fn shim_body(&mut self, k: Shim, a: V, b: V, c: V, d: V) {
        match k {
            Shim::Console => {
                let h = self.handle(a);
                let ok = self.is_console(h);
                self.put(Op::Ret(ok, V::K(0)));
            }
            Shim::Alloc => {
                let p = self.win_alloc(a);
                self.put(Op::Ret(p, V::K(0)));
            }
            Shim::Free => {
                // Ayrılan yerin tamamı bırakılır: baş adres ve sıfır boy.
                self.win(Func::VirtualFree, vec![a, V::K(0), V::K(RELEASE)]);
            }
            Shim::Move => {
                // Açılacak aralık hep kendi aralığımızda başlar (`GUARD`); sonunu aşıyorsa Windows reddeder.
                let (from, more, move_) = (self.calc(Bin::Add, a, b), self.calc(Bin::Sub, c, b), self.label());
                let ok = self.win(Func::VirtualAlloc, vec![from, more, V::K(COMMIT), V::K(READ_WRITE)]);
                self.put(Op::Br(Cc::E, ok, V::K(0), move_));
                self.put(Op::Ret(a, V::K(0)));
                self.put(Op::Label(move_));
                let p = self.win_alloc(c);
                let words = self.bit(Bit::Shr, b, V::K(3));
                self.put(Op::MoveMem(p, a, words));
                self.win(Func::VirtualFree, vec![a, V::K(0), V::K(RELEASE)]);
                self.put(Op::Ret(p, V::K(0)));
            }
            Shim::Write => self.write_body(a, b, c),
            Shim::Clock => self.win_clock_body(a, b),
            Shim::Random => {
                // Hep başarılıdır (Windows'un belgesi: her zaman TRUE döner).
                self.win(Func::ProcessPrng, vec![a, b]);
                self.put(Op::Ret(b, V::K(0)));
            }
            Shim::Sleep => self.win_sleep_body(a),
            Shim::Read => self.win_read_body(a, b, c),
            Shim::Utf8 => self.win_utf8_body(a, b, c),
            Shim::Args => self.win_args_body(),
            Shim::Pause => self.win_pause_body(),
            Shim::Code => self.win_code_body(a),
            Shim::Utf16 => self.win_utf16_body(a, b),
            Shim::Path => self.win_path_body(a),
            Shim::Nt => self.win_nt_body(a, b, c, d),
            Shim::Erase => self.win_erase_body(a),
            Shim::Break => self.win_break_body(a),
            Shim::Open => self.win_open_body(a, b, c),
            Shim::View => self.win_view_body(a, b, c),
            Shim::Close => self.win_close_body(a),
            Shim::Fstat => self.win_fstat_body(a, b),
            Shim::Stat => self.win_stat_body(a, b, c),
            Shim::Unlink => self.win_unlink_body(a, b, c),
            Shim::Rename => self.win_rename_body(a, b, c),
            Shim::MakeDir => self.win_mkdir_body(a),
            Shim::ModeAt => self.win_chmod_path_body(a, b),
            Shim::Mode => self.win_chmod_body(a, b),
            Shim::Resize => self.win_resize_body(a, b),
            Shim::Sync => self.win_sync_body(a),
            Shim::Lock => self.win_lock_body(a),
            Shim::List => self.win_list_body(a, b, c),
            Shim::Chunk(write) => self.win_chunk_body(write, a, b, c, d),
            Shim::Thread => {
                let n = self.win32(Func::GetCurrentThreadId, vec![]);
                self.put(Op::Ret(n, V::K(0)));
            }
            Shim::Pipe(input) => self.win_pipe_body(input),
            Shim::Lend => self.win_lend_body(a),
            Shim::ProcOpen => self.win_proc_open_body(a),
            Shim::ProcRead => self.win_proc_read_body(a, b, c, d),
            Shim::ProcAct => self.win_proc_act_body(a, b),
            Shim::ProcFree => self.win_proc_free_body(a),
            Shim::Environment => self.win_environment_body(a),
            k => self.net_shim_body(k, a, b, c),
        }
    }

    fn win_read_body(&mut self, fd: V, to: V, n: V) {
        let (h, screen, done) = (self.handle(fd), self.label(), self.scratch(1));
        let console = self.is_console(h);
        let got = self.addr(done);
        self.store(done, V::K(0));
        self.put(Op::Br(Cc::Ne, console, V::K(0), screen));
        let (len, small, failed) = (self.tmp(), self.label(), self.label());
        self.put(Op::Mov(len, n));
        self.put(Op::Br(Cc::Le, n, V::K(1 << 30), small));
        self.put(Op::Mov(len, V::K(1 << 30)));
        self.put(Op::Label(small));
        let ok = self.win32(Func::ReadFile, vec![h, to, V::R(len), got, V::K(0)]);
        self.put(Op::Br(Cc::E, ok, V::K(0), failed));
        let read = self.load(done);
        self.put(Op::Ret(read, V::K(0)));
        // Boru kapandı: girdi bitti.
        self.put(Op::Label(failed));
        let (code, other) = (self.win32(Func::GetLastError, vec![]), self.label());
        self.put(Op::Br(Cc::Ne, code, V::K(109), other));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(other));
        // ERROR_INVALID_FUNCTION: okumak için açılan şey klasörmüş.
        let real = self.label();
        self.put(Op::Br(Cc::Ne, code, V::K(1), real));
        self.put(Op::Ret(V::K(-21), V::K(0)));
        self.put(Op::Label(real));
        let r = self.rt(Rt::Win(Shim::Code), vec![code]);
        self.put(Op::Ret(r, V::K(0)));

        // Klavye: UTF-16. `n` en az dokuzdur (`girdi.rs`): bir birim en çok üç bayt olur.
        self.put(Op::Label(screen));
        let high = self.win_shared(2);
        let (buf, ctl) = (self.scratch(UNITS as u32 / 4), self.scratch(2));
        // CONSOLE_READCONSOLE_CONTROL: boy, hazır harf sayısı; Ctrl+Z okumayı bitirir.
        self.store(ctl, V::K(16));
        self.store(ctl.at(1), V::K(1 << 0x1a));
        let (buf, ctl, max, less) = (self.addr(buf), self.addr(ctl), self.tmp(), self.label());
        self.put(Op::DivU(true, max, n, V::K(3)));
        self.put(Op::Br(Cc::Le, V::R(max), V::K(UNITS), less));
        self.put(Op::Mov(max, V::K(UNITS)));
        self.put(Op::Label(less));
        let (again, m, end) = (self.label(), self.tmp(), self.label());
        self.put(Op::Label(again));
        let (kept, none) = (self.load(high), self.label());
        self.put(Op::Mov(m, V::K(0)));
        self.put(Op::Br(Cc::E, kept, V::K(0), none));
        self.put_unit(buf, m, kept);
        self.store(high, V::K(0));
        self.put(Op::Label(none));
        let o = self.calc(Bin::Add, V::R(m), V::R(m));
        let (at, room) = (self.calc(Bin::Add, buf, o), self.calc(Bin::Sub, V::R(max), V::R(m)));
        self.store(done, V::K(0));
        self.win(Func::ReadConsoleW, vec![h, at, room, got, ctl]);
        let units = self.load(done);
        self.put(Op::Br(Cc::E, units, V::K(0), end));
        self.step(m, units);
        let last = self.unit(buf, V::R(m), -2);
        let (kept, convert) = (self.label(), self.label());
        self.put(Op::Br(Cc::Ne, last, V::K(0x1a), kept));
        self.step(m, V::K(-1));
        self.put(Op::Jmp(convert));
        self.put(Op::Label(kept));
        let top = self.bit(Bit::Shr, last, V::K(10));
        self.put(Op::Br(Cc::Ne, top, V::K(0xd800 >> 10), convert));
        self.store(high, last);
        self.step(m, V::K(-1));
        self.put(Op::Br(Cc::E, V::R(m), V::K(0), again));
        self.put(Op::Label(convert));
        let bytes = self.rt(Rt::Win(Shim::Utf8), vec![buf, V::R(m), to]);
        self.put(Op::Ret(bytes, V::K(0)));
        self.put(Op::Label(end));
    }

    /// `p[i]`, `extra` bayt ötesi.
    pub fn unit(&mut self, p: V, i: V, extra: i32) -> V {
        let (o, u) = (self.calc(Bin::Add, i, i), self.tmp());
        let at = self.calc(Bin::Add, p, o);
        self.put(Op::LoadN(u, at, extra, Num::U16));
        V::R(u)
    }

    fn win_utf8_body(&mut self, p: V, n: V, to: V) {
        let (i, w, cp) = (self.tmp(), self.tmp(), self.tmp());
        let (top, end, single) = (self.label(), self.label(), self.label());
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Mov(w, to));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Ge, V::R(i), n, end));
        let u = self.unit(p, V::R(i), 0);
        self.put(Op::Mov(cp, u));
        self.step(i, V::K(1));
        let hi = self.bit(Bit::Shr, u, V::K(10));
        self.put(Op::Br(Cc::Ne, hi, V::K(0xd800 >> 10), single));
        self.put(Op::Br(Cc::Ge, V::R(i), n, single));
        let v = self.unit(p, V::R(i), 0);
        let lo = self.bit(Bit::Shr, v, V::K(10));
        self.put(Op::Br(Cc::Ne, lo, V::K(0xdc00 >> 10), single));
        self.step(i, V::K(1));
        // 0x10000 + (u - 0xd800) · 1024 + (v - 0xdc00)
        let hi = self.bit(Bit::Shl, u, V::K(10));
        let sum = self.calc(Bin::Add, hi, v);
        self.put(Op::Wrap(Bin::Sub, cp, sum, V::K((0xd800 << 10) + 0xdc00 - 0x1_0000)));
        self.put(Op::Label(single));
        // (sınır, ilk baytın imi, ardından gelen bayt sayısı)
        for (below, mark, rest) in [(0x80, 0, 0), (0x800, 0xc0, 1), (0x1_0000, 0xe0, 2), (0x11_0000, 0xf0, 3)] {
            let other = self.label();
            self.put(Op::Br(Cc::Ge, V::R(cp), V::K(below), other));
            let first = self.bit(Bit::Shr, V::R(cp), V::K(6 * rest));
            let first = self.bit(Bit::Or, first, V::K(mark));
            self.put(Op::StoreB(V::R(w), 0, first));
            for k in 1..=rest {
                let b = self.bit(Bit::Shr, V::R(cp), V::K(6 * (rest - k)));
                let b = self.bit(Bit::And, b, V::K(0x3f));
                let b = self.bit(Bit::Or, b, V::K(0x80));
                self.put(Op::StoreB(V::R(w), k as i32, b));
            }
            self.step(w, V::K(rest + 1));
            self.put(Op::Jmp(top));
            self.put(Op::Label(other));
        }
        self.put(Op::Label(end));
        let n = self.calc(Bin::Sub, V::R(w), to);
        self.put(Op::Ret(n, V::K(0)));
    }

    fn win_pause_body(&mut self) {
        let end = self.label();
        for fd in [0, 1] {
            let h = self.handle(V::K(fd));
            let console = self.is_console(h);
            self.put(Op::Br(Cc::E, console, V::K(0), end));
        }
        // Konsolu paylaşan süreçler: komut satırından başlatılanda en az iki.
        let ids = self.scratch(1);
        let at = self.addr(ids);
        let n = self.win32(Func::GetConsoleProcessList, vec![at, V::K(2)]);
        self.put(Op::Br(Cc::Ne, n, V::K(1), end));
        let (text, k) = (self.tmp(), self.str("\nKapatmak için Enter'a basın."));
        self.put(Op::Str(text, k));
        let (len, from) = (self.load(Loc::Mem(V::R(text), 0)), self.calc(Bin::Add, V::R(text), V::K(8)));
        self.rt(Rt::Win(Shim::Write), vec![V::K(1), from, len]);
        let h = self.handle(V::K(0));
        // Önceden basılmış tuşlar pencereyi kapatmasın.
        self.win(Func::FlushConsoleInputBuffer, vec![h]);
        let (buf, got) = (self.scratch(1), self.scratch(1));
        let (buf, got) = (self.addr(buf), self.addr(got));
        self.win(Func::ReadConsoleW, vec![h, buf, V::K(1), got, V::K(0)]);
        self.put(Op::Label(end));
    }

    /// Komut satırı Windows'ta tek metindir; onu program böler. Kurallar Microsoft C kütüphanesinin (2008 sonrası), Entobi'nin kendisi de
    /// (Rust'un ölçünlü kütüphanesi) aynı kuralla böler.
    fn win_args_body(&mut self) {
        let [quote, slash, space, tab] = [b'"', b'\\', b' ', b'\t'].map(|c| V::K(c as i64));
        let line = self.win(Func::GetCommandLineW, vec![]);
        // Boyu.
        let (n, top, got) = (self.tmp(), self.label(), self.label());
        self.put(Op::Mov(n, V::K(0)));
        self.put(Op::Label(top));
        let c = self.unit(line, V::R(n), 0);
        self.put(Op::Br(Cc::E, c, V::K(0), got));
        self.step(n, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(got));
        // Argüman en az bir harf ile aradan oluşur: en çok n/2 + 1 argüman, n birim, 3n + n/2 + 1 bayt. Yer: sayı, adresler, sıfır; birimler;
        // metinler.
        let room = self.calc(Bin::Mul, V::R(n), V::K(12));
        let room = self.calc(Bin::Add, room, V::K(64));
        let block = self.win_alloc(room);
        let slots = self.calc(Bin::Mul, V::R(n), V::K(4));
        let slots = self.bit(Bit::And, slots, V::K(!7));
        let units = self.calc(Bin::Add, block, slots);
        let units = self.calc(Bin::Add, units, V::K(40));
        let bytes = self.calc(Bin::Add, V::R(n), V::R(n));
        let bytes = self.calc(Bin::Add, units, bytes);
        let (i, m, inside, slot, text) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp());
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Mov(m, V::K(0)));
        self.put(Op::Mov(inside, V::K(0)));
        self.put(Op::Wrap(Bin::Add, slot, block, V::K(8)));
        self.put(Op::Wrap(Bin::Add, text, bytes, V::K(2)));
        let (name, named, next, skip, done) = (self.label(), self.label(), self.label(), self.label(), self.label());
        // Programın adında ters bölü olağan harftir.
        self.put(Op::Label(name));
        let (c, plain) = (self.unit(line, V::R(i), 0), self.label());
        self.put(Op::Br(Cc::E, c, V::K(0), named));
        self.step(i, V::K(1));
        self.put(Op::Br(Cc::Ne, c, quote, plain));
        self.put(Op::Bit(Bit::Xor, inside, V::R(inside), V::K(1)));
        self.put(Op::Jmp(name));
        self.put(Op::Label(plain));
        self.put(Op::Br(Cc::Ne, V::R(inside), V::K(0), next));
        self.put(Op::Br(Cc::Le, c, space, named));
        self.put(Op::Label(next));
        self.put_unit(units, m, c);
        self.put(Op::Jmp(name));

        self.put(Op::Label(named));
        self.push_arg(units, m, slot, text);
        // Aradaki boşluklar.
        self.put(Op::Label(skip));
        let (c, begin, gap) = (self.unit(line, V::R(i), 0), self.label(), self.label());
        self.put(Op::Br(Cc::E, c, V::K(0), done));
        self.put(Op::Br(Cc::E, c, space, gap));
        self.put(Op::Br(Cc::Ne, c, tab, begin));
        self.put(Op::Label(gap));
        self.step(i, V::K(1));
        self.put(Op::Jmp(skip));

        self.put(Op::Label(begin));
        self.put(Op::Mov(inside, V::K(0)));
        let (arg, end, char, back) = (self.label(), self.label(), self.label(), self.label());
        self.put(Op::Label(arg));
        let c = self.unit(line, V::R(i), 0);
        self.put(Op::Br(Cc::E, c, V::K(0), end));
        self.put(Op::Br(Cc::E, c, slash, back));
        self.step(i, V::K(1));
        let (gap, other) = (self.label(), self.label());
        self.put(Op::Br(Cc::E, c, space, gap));
        self.put(Op::Br(Cc::Ne, c, tab, other));
        self.put(Op::Label(gap));
        self.put(Op::Br(Cc::E, V::R(inside), V::K(0), end));
        self.put(Op::Jmp(char));
        self.put(Op::Label(other));
        self.put(Op::Br(Cc::Ne, c, quote, char));
        // Tırnak: içerideyken iki tırnak bir tırnaktır, tek tırnak kapatır; dışarıdayken açar.
        let (open, close) = (self.label(), self.label());
        self.put(Op::Br(Cc::E, V::R(inside), V::K(0), open));
        let d = self.unit(line, V::R(i), 0);
        self.put(Op::Br(Cc::Ne, d, quote, close));
        self.step(i, V::K(1));
        self.put(Op::Jmp(char));
        self.put(Op::Label(close));
        self.put(Op::Mov(inside, V::K(0)));
        self.put(Op::Jmp(arg));
        self.put(Op::Label(open));
        self.put(Op::Mov(inside, V::K(1)));
        self.put(Op::Jmp(arg));
        self.put(Op::Label(char));
        self.put_unit(units, m, c);
        self.put(Op::Jmp(arg));
        // Ters bölüler: tırnağın önünde ikisi bir ters bölüdür, artan tek tanesi tırnağı metne katar; başka yerde kendileridir.
        self.put(Op::Label(back));
        let (k, count, counted, plain, write) = (self.tmp(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Mov(k, V::K(0)));
        self.put(Op::Label(count));
        let c = self.unit(line, V::R(i), 0);
        self.put(Op::Br(Cc::Ne, c, slash, counted));
        self.step(i, V::K(1));
        self.step(k, V::K(1));
        self.put(Op::Jmp(count));
        self.put(Op::Label(counted));
        let odd = self.tmp();
        self.put(Op::Mov(odd, V::K(0)));
        self.put(Op::Br(Cc::Ne, c, quote, write));
        self.put(Op::Bit(Bit::And, odd, V::R(k), V::K(1)));
        self.put(Op::Bit(Bit::Shr, k, V::R(k), V::K(1)));
        self.put(Op::Label(write));
        self.put(Op::Br(Cc::Le, V::R(k), V::K(0), plain));
        self.put_unit(units, m, slash);
        self.step(k, V::K(-1));
        self.put(Op::Jmp(write));
        self.put(Op::Label(plain));
        self.put(Op::Br(Cc::E, V::R(odd), V::K(0), arg));
        self.put_unit(units, m, quote);
        self.step(i, V::K(1));
        self.put(Op::Jmp(arg));

        self.put(Op::Label(end));
        self.push_arg(units, m, slot, text);
        self.put(Op::Jmp(skip));
        self.put(Op::Label(done));
        let first = self.calc(Bin::Add, block, V::K(8));
        let size = self.calc(Bin::Sub, V::R(slot), first);
        let count = self.bit(Bit::Shr, size, V::K(3));
        self.store(Loc::Mem(block, 0), count);
        self.put(Op::Ret(block, V::K(0)));
    }

    /// Biten argümanı UTF-8 yazar; adresi sıradaki yere konur (ardı zaten sıfırdır).
    fn push_arg(&mut self, units: V, m: u32, slot: u32, text: u32) {
        self.store(Loc::Mem(V::R(slot), 0), V::R(text));
        self.step(slot, V::K(8));
        let n = self.rt(Rt::Win(Shim::Utf8), vec![units, V::R(m), V::R(text)]);
        self.step(text, n);
        self.step(text, V::K(1));
        self.put(Op::Mov(m, V::K(0)));
    }

    /// `at`: saniye, nanosaniye.
    fn win_clock_body(&mut self, which: V, at: V) {
        let (t, real) = (self.scratch(2), self.label());
        let (p, q) = (self.addr(t), self.addr(t.at(1)));
        let to = Loc::Mem(at, 0);
        self.put(Op::Br(Cc::E, which, V::K(0), real));
        self.win(Func::QueryPerformanceCounter, vec![p]);
        self.win(Func::QueryPerformanceFrequency, vec![q]);
        let (n, f) = (self.load(t), self.load(t.at(1)));
        let (s, rest) = (self.calc(Bin::Div, n, f), self.calc(Bin::Mod, n, f));
        let rest = self.calc(Bin::Mul, rest, V::K(1_000_000_000));
        let ns = self.calc(Bin::Div, rest, f);
        self.store(to, s);
        self.store(to.at(1), ns);
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(real));
        // 1601'den beri geçen 100 nanosaniyeler.
        self.win(Func::GetSystemTimePreciseAsFileTime, vec![p]);
        let n = self.load(t);
        let (s, rest) = (self.calc(Bin::Div, n, V::K(10_000_000)), self.calc(Bin::Mod, n, V::K(10_000_000)));
        let s = self.calc(Bin::Sub, s, V::K(11_644_473_600));
        let ns = self.calc(Bin::Mul, rest, V::K(100));
        self.store(to, s);
        self.store(to.at(1), ns);
    }

    /// Yüksek çözünürlüklü zamanlayıcıyla: `Sleep` istenenden 1 saat vuruşu (~15 ms) kısa da uzun da sürebilir.
    fn win_sleep_body(&mut self, at: V) {
        let (s, ns) = (self.load(Loc::Mem(at, 0)), self.load(Loc::Mem(at, 8)));
        let (s, rest) = (self.calc(Bin::Mul, s, V::K(10_000_000)), self.calc(Bin::Add, ns, V::K(99)));
        let rest = self.calc(Bin::Div, rest, V::K(100));
        let n = self.calc(Bin::Add, s, rest);
        // Eksi: şimdiden başlayarak.
        let (due, n) = (self.scratch(1), self.calc(Bin::Sub, V::K(0), n));
        self.store(due, n);
        // CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.
        let h = self.win(Func::CreateWaitableTimerExW, vec![V::K(0), V::K(0), V::K(2), V::K(0x1f_0003)]);
        let (none, at) = (self.label(), self.addr(due));
        self.put(Op::Br(Cc::E, h, V::K(0), none));
        self.win(Func::SetWaitableTimer, vec![h, at, V::K(0), V::K(0), V::K(0), V::K(0)]);
        self.win(Func::WaitForSingleObject, vec![h, V::K(0xffff_ffff)]);
        self.win(Func::CloseHandle, vec![h]);
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(none));
        let ms = self.calc(Bin::Sub, V::K(0), n);
        let ms = self.calc(Bin::Div, ms, V::K(10_000));
        let ms = self.calc(Bin::Add, ms, V::K(16));
        self.win(Func::Sleep, vec![ms]);
    }

    /// Sıfır dolu sayfalar. Adres aralığı geniş ayrılır, yalnız istenen kadarı açılır: Windows sayfaları başka adrese taşıyamaz, büyüyen
    /// dizi böylece kopyalanmaz (`Move`). Ayrılmış ama açılmamış aralık bellek harcamaz.
    fn win_alloc(&mut self, bytes: V) -> V {
        let (p, tight, some, none, ok) = (self.tmp(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::Gt, bytes, V::K(1 << 40), tight));
        let wide = self.bit(Bit::Shl, bytes, V::K(ROOM));
        let wide = self.calc(Bin::Add, wide, V::K(GUARD));
        let got = self.win(Func::VirtualAlloc, vec![V::K(0), wide, V::K(RESERVE), V::K(READ_WRITE)]);
        self.put(Op::Mov(p, got));
        self.put(Op::Br(Cc::Ne, got, V::K(0), some));
        self.put(Op::Label(tight));
        let size = self.calc(Bin::Add, bytes, V::K(GUARD));
        let got = self.win(Func::VirtualAlloc, vec![V::K(0), size, V::K(RESERVE), V::K(READ_WRITE)]);
        self.put(Op::Mov(p, got));
        self.put(Op::Br(Cc::E, got, V::K(0), none));
        self.put(Op::Label(some));
        let got = self.win(Func::VirtualAlloc, vec![V::R(p), bytes, V::K(COMMIT), V::K(READ_WRITE)]);
        self.put(Op::Br(Cc::Ne, got, V::K(0), ok));
        self.put(Op::Label(none));
        self.put(Op::NoMem);
        self.put(Op::Label(ok));
        V::R(p)
    }

    fn write_body(&mut self, fd: V, p: V, n: V) {
        let (h, screen) = (self.handle(fd), self.label());
        let console = self.is_console(h);
        self.put(Op::Br(Cc::Ne, console, V::K(0), screen));
        // Boy 32 bittir; büyük yazım bölünür, kalanını çağıran yine ister.
        let (len, small) = (self.tmp(), self.label());
        self.put(Op::Mov(len, n));
        self.put(Op::Br(Cc::Le, n, V::K(1 << 30), small));
        self.put(Op::Mov(len, V::K(1 << 30)));
        self.put(Op::Label(small));
        let done = self.scratch(1);
        self.store(done, V::K(0));
        let (at, failed) = (self.addr(done), self.label());
        let ok = self.win32(Func::WriteFile, vec![h, p, V::R(len), at, V::K(0)]);
        self.put(Op::Br(Cc::E, ok, V::K(0), failed));
        let wrote = self.load(done);
        self.put(Op::Ret(wrote, V::K(0)));
        self.put(Op::Label(failed));
        let code = self.last_error();
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(screen));
        self.screen(h, p, n);
        self.put(Op::Ret(n, V::K(0)));
    }

    /// Konsola UTF-16 yazar: ekran, konsolun harf kümesi ne olursa olsun doğrudur. 64 KB'lık tampon bir harfin ortasında bölünebilir;
    /// yarım harf `win_state`te bekler.
    fn screen(&mut self, h: V, p: V, n: V) {
        let st = self.win_state();
        let buf = self.scratch(UNITS as u32 / 4 + 1);
        let (buf, i, m, c) = (self.addr(buf), self.tmp(), self.tmp(), self.tmp());
        let (need, code) = (self.load(st), self.load(st.at(1)));
        let (more, cp) = (self.tmp(), self.tmp());
        self.put(Op::Mov(more, need));
        self.put(Op::Mov(cp, code));
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Mov(m, V::K(0)));
        let (top, end, lead, next, emit, full) = (self.label(), self.label(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Ge, V::R(i), n, end));
        let at = self.calc(Bin::Add, p, V::R(i));
        self.put(Op::LoadB(c, at, 0));
        self.step(i, V::K(1));
        self.put(Op::Br(Cc::E, V::R(more), V::K(0), lead));
        // Devam baytı.
        let (hi, lo) = (self.bit(Bit::Shl, V::R(cp), V::K(6)), self.bit(Bit::And, V::R(c), V::K(0x3f)));
        self.put(Op::Bit(Bit::Or, cp, hi, lo));
        self.step(more, V::K(-1));
        self.put(Op::Br(Cc::Ne, V::R(more), V::K(0), top));
        self.put(Op::Jmp(emit));
        self.put(Op::Label(lead));
        for (below, rest, mask) in [(0x80, 0, 0x7f), (0xe0, 1, 0x1f), (0xf0, 2, 0x0f), (0x100, 3, 0x07)] {
            let other = self.label();
            self.put(Op::Br(Cc::Ge, V::R(c), V::K(below), other));
            self.put(Op::Bit(Bit::And, cp, V::R(c), V::K(mask)));
            self.put(Op::Mov(more, V::K(rest)));
            self.put(Op::Jmp(if rest == 0 { emit } else { top }));
            self.put(Op::Label(other));
        }
        self.put(Op::Label(emit));
        self.put_char(buf, m, cp);
        self.put(Op::Label(next));
        self.put(Op::Br(Cc::Lt, V::R(m), V::K(UNITS), top));
        self.put(Op::Label(full));
        self.show_units(h, buf, V::R(m));
        self.put(Op::Mov(m, V::K(0)));
        self.put(Op::Br(Cc::Lt, V::R(i), n, top));
        self.put(Op::Label(end));
        self.show_units(h, buf, V::R(m));
        self.store(st, V::R(more));
        self.store(st.at(1), V::R(cp));
    }

    /// Harfin UTF-16 birimleri: 0x10000 ve üstü vekil çifttir. `cp` bozulur.
    pub fn put_char(&mut self, buf: V, m: u32, cp: u32) {
        let (one, w) = (self.label(), self.tmp());
        self.put(Op::Br(Cc::Lt, V::R(cp), V::K(0x1_0000), one));
        self.put(Op::Wrap(Bin::Sub, w, V::R(cp), V::K(0x1_0000)));
        let hi = self.bit(Bit::Shr, V::R(w), V::K(10));
        let hi = self.calc(Bin::Add, hi, V::K(0xd800));
        self.put_unit(buf, m, hi);
        let lo = self.bit(Bit::And, V::R(w), V::K(0x3ff));
        self.put(Op::Wrap(Bin::Add, cp, lo, V::K(0xdc00)));
        self.put(Op::Label(one));
        self.put_unit(buf, m, V::R(cp));
    }

    /// `buf[m] = birim; m += 1`
    pub fn put_unit(&mut self, buf: V, m: u32, unit: V) {
        let o = self.calc(Bin::Add, V::R(m), V::R(m));
        let at = self.calc(Bin::Add, buf, o);
        self.put(Op::StoreN(at, 0, unit, Num::U16));
        self.step(m, V::K(1));
    }

    fn show_units(&mut self, h: V, buf: V, n: V) {
        let (o, left, done) = (self.tmp(), self.tmp(), self.scratch(1));
        let (top, out, at) = (self.label(), self.label(), self.addr(done));
        self.put(Op::Mov(o, buf));
        self.put(Op::Mov(left, n));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Le, V::R(left), V::K(0), out));
        self.store(done, V::K(0));
        let ok = self.win32(Func::WriteConsoleW, vec![h, V::R(o), V::R(left), at, V::K(0)]);
        self.put(Op::Br(Cc::E, ok, V::K(0), out));
        let wrote = self.load(done);
        self.put(Op::Br(Cc::E, wrote, V::K(0), out));
        self.put(Op::Wrap(Bin::Sub, left, V::R(left), wrote));
        let bytes = self.calc(Bin::Add, wrote, wrote);
        self.put(Op::Wrap(Bin::Add, o, V::R(o), bytes));
        self.put(Op::Jmp(top));
        self.put(Op::Label(out));
    }

    pub fn win_globals(&self) -> Option<(String, u32)> {
        self.windows.then(|| (String::new(), STATE_WORDS))
    }
}
