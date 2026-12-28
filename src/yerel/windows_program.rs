//! Windows programının başlattığı programlar (öneri 047). Linux karşılığı `program.rs`, sanal makineninki `crate::windows_program`: ikisi aynı
//! sırayla aynı Windows işlevlerini çağırır.
//!
//! Değişmezler:
//! 1. Çocuğa yalnız üç uç geçer (`PROC_THREAD_ATTRIBUTE_HANDLE_LIST`): aynı anda iki görevin başlattığı programlar birbirinin borusunu tutmaz.
//! 2. Süren okuma ve yazmanın tamponu bölgenindir; bölge bırakılmadan iptal edilir ve bitmesi beklenir (`shut`).
//! 3. Çocuk doğduğu anda iş nesnesindedir. Bu program ölürse işin son tutamacı kapanır, çocuk ve başlattıkları durur; kendisi biten çocuğun
//!    geride bıraktıkları yaşar (`KILL_ON_CLOSE` bırakmadan önce kaldırılır).

use super::ara::{Bin, Bit, Lower, Op, V};
use super::deger::{Loc, Rt};
use super::pe::Func;
use super::windows::Shim;
use super::x86::Cc;
use crate::tip::Num;

/// Bölge: süreç, iş nesnesi, durduruldu mu, bitti mi; sonra üç uç (çıktı, hata çıktısı, girdi).
const PROCESS: i32 = 0;
const JOB: i32 = 8;
const STOPPED: i32 = 16;
const ENDED: i32 = 24;
const PIPES: i32 = 32;
/// Uç: tutamaç (kapalıysa 0), `OVERLAPPED` (sonuncu sözcüğü olay), süren iş var mı, tampon, kalan (girdide boy), hazır (girdide verilen).
const OVER: i32 = 8;
const EVENT: i32 = 32;
const PENDING: i32 = 40;
const BUFFER: i32 = 48;
const LEFT: i32 = 56;
const READY: i32 = 64;
const PIPE: i32 = 72;
const SIZE: i64 = PIPES as i64 + 3 * PIPE as i64;
const INPUT: i32 = 2;
/// Uçların tamponu ve bir seferde yazılan en çok girdi. `standart/program`ın tamponu da bu boydadır.
pub const ROOM: i64 = 1 << 16;

pub const SCREEN: i64 = 2;
/// Hata, programın klasöründedir.
pub const FOLDER: i64 = super::program::FOLDER;
/// Klasörün yolu çok uzun (`ENAMETOOLONG`).
pub const LONG_FOLDER: i64 = 36;
/// Dosya toplu iştir (`.bat`, `.cmd`): Windows onu `cmd.exe`ye verir, argümanları kabuk komutu olur (CVE-2024-24576).
pub const BATCH: i64 = 1000;
pub const NOT_FOUND: i64 = 2;
pub const DENIED: i64 = 13;
pub const NOT_FOLDER: i64 = 20;
pub const TIMED_OUT: i64 = 110;
pub const KILL: i64 = 9;
const FROM_ERRORS: i64 = 1 << 32;
const NONE: i64 = 0xffff_ffff;

/// Durdurulan programın bitiş kodu.
pub const STOP: i64 = 0xe47a_0009;
/// `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, `JOB_OBJECT_LIMIT_BREAKAWAY_OK` (kopmayı kendisi isteyen program kopabilir, Linux'ta `setsid` gibi).
pub const LIMITS: i64 = 0x2000 | 0x800;
/// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`: sınıfı, sözcük sayısı, bayrakların sözcüğü.
pub const LIMIT_CLASS: i64 = 9;
const LIMIT_WORDS: u32 = 18;
const LIMIT_FLAGS: u32 = 2;

impl Lower<'_> {
    fn win_ok(&mut self, r: V, code: u32, fail: u32) {
        let ok = self.label();
        self.put(Op::Br(Cc::Ne, r, V::K(0), ok));
        let c = self.last_error();
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), c));
        self.put(Op::Jmp(fail));
        self.put(Op::Label(ok));
    }

    /// Çocuğa geçebilen tutamaç açtıran `SECURITY_ATTRIBUTES`.
    fn passed_on(&mut self) -> V {
        let l = self.scratch(3);
        [24, 0, 1].into_iter().enumerate().for_each(|(i, v)| self.store(l.at(i as u32), V::K(v)));
        self.addr(l)
    }

    /// Bitiminde kapanan işin sınırlarını koyar ya da kaldırır.
    fn limit(&mut self, job: V, flags: i64) {
        let l = self.scratch(LIMIT_WORDS);
        (0..LIMIT_WORDS).for_each(|i| self.store(l.at(i), V::K(if i == LIMIT_FLAGS { flags } else { 0 })));
        let p = self.addr(l);
        self.win(Func::SetInformationJobObject, vec![job, V::K(LIMIT_CLASS), p, V::K(8 * LIMIT_WORDS as i64)]);
    }

    /// Boru: (bizim uç, çocuğun ucu) ya da (0, eksi kod). `input`: çocuk okur. Bizim uç beklemesiz, çocuğunki olağandır. Adsız boru beklemesiz
    /// açılamaz; ad 64 rastgele bittir, yarışan biri araya girerse çocuğun ucu açılamaz ve başlatma hata verir.
    pub fn win_pipe_body(&mut self, input: bool) {
        let (seed, name, m) = (self.scratch(1), self.scratch(9), self.tmp());
        let at = self.addr(seed);
        self.win(Func::ProcessPrng, vec![at, V::K(8)]);
        let name = self.addr(name);
        self.put(Op::Mov(m, V::K(0)));
        for u in br"\\.\pipe\entobi-" {
            self.put_unit(name, m, V::K(*u as i64));
        }
        let (r, top) = (self.tmp(), self.label());
        let w = self.load(seed);
        self.put(Op::Mov(r, w));
        self.put(Op::Label(top));
        let u = self.bit(Bit::And, V::R(r), V::K(15));
        let u = self.calc(Bin::Add, u, V::K(b'a' as i64));
        self.put_unit(name, m, u);
        self.put(Op::Bit(Bit::Shr, r, V::R(r), V::K(4)));
        self.put(Op::Br(Cc::Lt, V::R(m), V::K(32), top));
        self.put_unit(name, m, V::K(0));

        let bad = self.label();
        // FILE_FLAG_OVERLAPPED, FILE_FLAG_FIRST_PIPE_INSTANCE; PIPE_REJECT_REMOTE_CLIENTS.
        let how = V::K(0x4008_0000 | if input { 2 } else { 1 });
        let ours = self.win(Func::CreateNamedPipeW, vec![name, how, V::K(8), V::K(1), V::K(ROOM), V::K(ROOM), V::K(0), V::K(0)]);
        self.put(Op::Br(Cc::E, ours, V::K(-1), bad));
        // GENERIC_READ ya da GENERIC_WRITE; ötekiler CreatePipe'ın verdiği izinler (msys programları borunun özelliklerini sorar).
        let access = V::K(if input { 0x8000_0100 } else { 0x4000_0080 });
        let share = self.passed_on();
        let (theirs, ok) = (self.win(Func::CreateFileW, vec![name, access, V::K(0), share, V::K(3), V::K(0), V::K(0)]), self.label());
        self.put(Op::Br(Cc::Ne, theirs, V::K(-1), ok));
        let code = self.last_error();
        self.win(Func::CloseHandle, vec![ours]);
        self.put(Op::Ret(V::K(0), code));
        self.put(Op::Label(ok));
        self.put(Op::Ret(ours, theirs));
        self.put(Op::Label(bad));
        let code = self.last_error();
        self.put(Op::Ret(V::K(0), code));
    }

    /// Bu programın ölçünlü akışının (`which`; 0: hiçbiri) çocuğa geçebilen eşi; akış yoksa `NUL`. Sonuç: tutamaç ya da eksi kod.
    pub fn win_lend_body(&mut self, which: V) {
        let (null, out) = (self.label(), self.scratch(1));
        self.put(Op::Br(Cc::E, which, V::K(0), null));
        let h = self.win(Func::GetStdHandle, vec![which]);
        let at = self.addr(out);
        // DUPLICATE_SAME_ACCESS; -1 bu süreçtir. Tutamaç 0 ya da -1 ise kopyası da açılmaz ya da işe yaramaz.
        self.put(Op::Br(Cc::E, h, V::K(0), null));
        self.put(Op::Br(Cc::E, h, V::K(-1), null));
        let ok = self.win32(Func::DuplicateHandle, vec![V::K(-1), h, V::K(-1), at, V::K(0), V::K(1), V::K(2)]);
        self.put(Op::Br(Cc::E, ok, V::K(0), null));
        let h = self.load(out);
        self.put(Op::Ret(h, V::K(0)));
        self.put(Op::Label(null));
        let name = self.scratch(1);
        self.store(name, V::K(i64::from_le_bytes(*b"N\0U\0L\0\0\0")));
        let (name, share, ok) = (self.addr(name), self.passed_on(), self.label());
        let h = self.win(Func::CreateFileW, vec![name, V::K(0xc000_0000), V::K(3), share, V::K(3), V::K(0), V::K(0)]);
        self.put(Op::Br(Cc::Ne, h, V::K(-1), ok));
        let code = self.last_error();
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(ok));
        self.put(Op::Ret(h, V::K(0)));
    }

    /// Yolun gösterdiği dosyayı Windows `cmd.exe`ye mi verirdi? Windows da yolun son dört harfine bakar; yol burada düzelmiştir, sondaki nokta
    /// ve boşluk hilesi (CVE-2024-43402) geçmez.
    fn is_batch(&mut self, w: V) -> V {
        let (n, top, end, no, yes) = (self.tmp(), self.label(), self.label(), self.label(), self.label());
        let r = self.tmp();
        self.put(Op::Mov(r, V::K(0)));
        self.put(Op::Mov(n, V::K(0)));
        self.put(Op::Label(top));
        let u = self.unit(w, V::R(n), 0);
        self.put(Op::Br(Cc::E, u, V::K(0), end));
        self.step(n, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
        self.put(Op::Br(Cc::Lt, V::R(n), V::K(4), no));
        let o = self.calc(Bin::Add, V::R(n), V::R(n));
        let at = self.calc(Bin::Add, w, o);
        let tail = self.load(Loc::Mem(at, -8));
        let tail = self.bit(Bit::Or, tail, V::K(0x20_0020_0020_0000));
        self.put(Op::Br(Cc::E, tail, V::K(i64::from_le_bytes(*b".\0b\0a\0t\0")), yes));
        self.put(Op::Br(Cc::Ne, tail, V::K(i64::from_le_bytes(*b".\0c\0m\0d\0")), no));
        self.put(Op::Label(yes));
        self.put(Op::Mov(r, V::K(1)));
        self.put(Op::Label(no));
        V::R(r)
    }

    pub fn win_proc_open_body(&mut self, at: V) {
        let xs: Vec<V> = (0..7).map(|i| self.load(Loc::Mem(at, 0).at(i))).collect();
        let [packet, paths, args, env, mode, input, len] = xs[..] else { unreachable!() };
        let (code, fail) = (self.tmp(), self.label());
        let b = self.rt(Rt::Alloc, vec![V::K(SIZE)]);
        let ends = self.scratch(3);
        (0..3).for_each(|i| self.store(ends.at(i), V::K(0)));
        (0..SIZE / 8).for_each(|i| self.store(Loc::Mem(b, 0).at(i as u32), V::K(0)));

        // Paketteki metinler: yollar, komut satırı, ortam, klasör. Son üçünün UTF-16 hâli bir tamponda durur.
        let (q, left, units, w) = (self.tmp(), self.tmp(), self.tmp(), self.tmp());
        self.put(Op::Mov(q, packet));
        let texts = self.calc(Bin::Add, args, env);
        let skip = |s: &mut Self, n: V| {
            let (top, end) = (s.label(), s.label());
            s.put(Op::Mov(left, n));
            s.put(Op::Label(top));
            s.put(Op::Br(Cc::E, V::R(left), V::K(0), end));
            let z = s.text_end(V::R(q));
            s.put(Op::Wrap(Bin::Add, q, z, V::K(1)));
            s.step(left, V::K(-1));
            s.put(Op::Jmp(top));
            s.put(Op::Label(end));
        };
        skip(self, paths);
        let first = self.tmp();
        self.put(Op::Mov(first, V::R(q)));
        skip(self, texts);
        let folder = self.tmp();
        self.put(Op::Mov(folder, V::R(q)));
        // Bir bayttan en çok bir birim çıkar; ortam iki sıfırla biter.
        let n = self.calc(Bin::Sub, V::R(folder), V::R(first));
        let n = self.calc(Bin::Add, n, n);
        let room = self.calc(Bin::Add, n, V::K(8));
        let line = self.rt(Rt::Alloc, vec![room]);
        self.put(Op::Mov(q, V::R(first)));
        self.put(Op::Mov(w, line));
        self.put(Op::Mov(units, line));
        let (top, end, inside) = (self.label(), self.label(), self.label());
        self.put(Op::Mov(left, texts));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(left), V::K(0), end));
        let m = self.rt(Rt::Win(Shim::Utf16), vec![V::R(q), V::R(w)]);
        let m = self.calc(Bin::Add, m, m);
        let m = self.calc(Bin::Add, m, V::K(2));
        self.step(w, m);
        let z = self.text_end(V::R(q));
        self.put(Op::Wrap(Bin::Add, q, z, V::K(1)));
        // Komut satırı bitti: ortam buradan başlar.
        self.put(Op::Br(Cc::Ne, V::R(left), texts, inside));
        self.put(Op::Mov(units, V::R(w)));
        self.put(Op::Label(inside));
        self.step(left, V::K(-1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
        self.put(Op::StoreN(V::R(w), 0, V::K(0), Num::U32));

        // Klasör. Yanlışı program denenmeden anlaşılır, iletisi programınkiyle karışmaz.
        let (dir, dir_room, here) = (self.tmp(), self.tmp(), self.label());
        self.put(Op::Mov(dir, V::K(0)));
        self.put(Op::Mov(dir_room, V::K(0)));
        let c = self.byte(V::R(folder));
        self.put(Op::Br(Cc::E, c, V::K(0), here));
        let ((p, n), good, bad) = (self.rt2(Rt::Win(Shim::Path), vec![V::R(folder)]), self.label(), self.label());
        self.put(Op::Mov(code, n));
        self.put(Op::Br(Cc::E, p, V::K(0), bad));
        self.put(Op::Mov(dir, p));
        self.put(Op::Mov(dir_room, n));
        let attrs = self.win32(Func::GetFileAttributesW, vec![p]);
        self.put(Op::Br(Cc::Ne, attrs, V::K(NONE), good));
        let c = self.last_error();
        self.put(Op::Mov(code, c));
        self.put(Op::Jmp(bad));
        self.put(Op::Label(good));
        let is = self.bit(Bit::And, attrs, V::K(0x10));
        self.put(Op::Mov(code, V::K(-NOT_FOLDER)));
        self.put(Op::Br(Cc::Ne, is, V::K(0), here));
        self.put(Op::Label(bad));
        self.put(Op::Wrap(Bin::Sub, code, V::K(FOLDER), V::R(code)));
        self.put(Op::Jmp(fail));
        self.put(Op::Label(here));

        let job = self.win(Func::CreateJobObjectW, vec![V::K(0), V::K(0)]);
        self.store(Loc::Mem(b, JOB), job);
        self.win_ok(job, code, fail);
        self.limit(job, LIMITS);
        let screen = self.bit(Bit::And, mode, V::K(SCREEN));
        for i in [0, 1, INPUT] {
            let at = Loc::Mem(b, PIPES + PIPE * i);
            let Loc::Mem(_, o) = at else { unreachable!() };
            let e = self.win(Func::CreateEventW, vec![V::K(0), V::K(1), V::K(0), V::K(0)]);
            self.store(Loc::Mem(b, o + EVENT), e);
            self.win_ok(e, code, fail);
            let (piped, lent, done) = (self.label(), self.label(), self.label());
            let which = self.tmp();
            if i == INPUT {
                self.put(Op::Br(Cc::Ne, len, V::K(0), piped));
                self.put(Op::Mov(which, V::K(0)));
                self.put(Op::Br(Cc::E, screen, V::K(0), lent));
            } else {
                self.put(Op::Br(Cc::E, screen, V::K(0), piped));
            }
            // STD_INPUT_HANDLE -10, çıktı -11, hata -12.
            self.put(Op::Mov(which, V::K(if i == INPUT { -10 } else { -11 - i as i64 })));
            self.put(Op::Label(lent));
            let (h, ok) = (self.rt(Rt::Win(Shim::Lend), vec![V::R(which)]), self.label());
            self.put(Op::Br(Cc::Ge, h, V::K(0), ok));
            self.put(Op::Wrap(Bin::Sub, code, V::K(0), h));
            self.put(Op::Jmp(fail));
            self.put(Op::Label(ok));
            self.store(ends.at(i as u32), h);
            self.put(Op::Jmp(done));
            self.put(Op::Label(piped));
            let ((ours, theirs), ok) = (self.rt2(Rt::Win(Shim::Pipe(i == INPUT)), vec![]), self.label());
            self.put(Op::Br(Cc::Ne, ours, V::K(0), ok));
            self.put(Op::Wrap(Bin::Sub, code, V::K(0), theirs));
            self.put(Op::Jmp(fail));
            self.put(Op::Label(ok));
            self.store(at, ours);
            self.store(ends.at(i as u32), theirs);
            let size = if i == INPUT { len } else { V::K(ROOM) };
            let own = self.rt(Rt::Alloc, vec![size]);
            self.store(Loc::Mem(b, o + BUFFER), own);
            if i == INPUT {
                self.put(Op::MoveBytes(own, input, len));
                self.store(Loc::Mem(b, o + LEFT), len);
            }
            self.put(Op::Label(done));
        }

        // Çocuğa verilenler: üç uç ve iş nesnesi.
        let (list, size) = (self.scratch(16), self.scratch(1));
        self.store(size, V::K(128));
        let (list, size) = (self.addr(list), self.addr(size));
        let ok = self.win32(Func::InitializeProcThreadAttributeList, vec![list, V::K(2), V::K(0), size]);
        self.win_ok(ok, code, fail);
        let (three, one) = (self.addr(ends), self.calc(Bin::Add, b, V::K(JOB as i64)));
        // PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_JOB_LIST.
        for (what, from, bytes) in [(0x2_0002, three, 24), (0x2_000d, one, 8)] {
            let args = vec![list, V::K(0), V::K(what), from, V::K(bytes), V::K(0), V::K(0)];
            let ok = self.win32(Func::UpdateProcThreadAttribute, args);
            self.win_ok(ok, code, fail);
        }
        // `STARTUPINFOEXW`: boy; STARTF_USESTDHANDLES; uçlar; liste.
        let start = self.scratch(14);
        (0..14).for_each(|i| self.store(start.at(i), V::K(0)));
        self.store(start, V::K(112));
        self.store(start.at(7), V::K(0x100 << 32));
        for (to, from) in [(10, INPUT), (11, 0), (12, 1)] {
            let h = self.load(ends.at(from as u32));
            self.store(start.at(to), h);
        }
        self.store(start.at(13), list);
        let (start, info) = (self.addr(start), self.scratch(3));
        let into = self.addr(info);

        let (next, seen, started, last) = (self.label(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(q, packet));
        self.put(Op::Mov(left, paths));
        self.put(Op::Mov(seen, V::K(NOT_FOUND)));
        self.put(Op::Label(next));
        self.put(Op::Br(Cc::E, V::R(left), V::K(0), last));
        self.step(left, V::K(-1));
        let (p, n) = self.rt2(Rt::Win(Shim::Path), vec![V::R(q)]);
        let z = self.text_end(V::R(q));
        self.put(Op::Wrap(Bin::Add, q, z, V::K(1)));
        let (good, plain, tried) = (self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::Ne, p, V::K(0), good));
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), n));
        self.put(Op::Jmp(fail));
        self.put(Op::Label(good));
        let batch = self.is_batch(p);
        self.put(Op::Br(Cc::E, batch, V::K(0), plain));
        let attrs = self.win32(Func::GetFileAttributesW, vec![p]);
        self.put(Op::Mov(code, V::K(-NOT_FOUND)));
        self.put(Op::Br(Cc::E, attrs, V::K(NONE), tried));
        self.put(Op::Mov(code, V::K(-BATCH)));
        self.put(Op::Jmp(tried));
        self.put(Op::Label(plain));
        // EXTENDED_STARTUPINFO_PRESENT, CREATE_UNICODE_ENVIRONMENT.
        let args = vec![p, line, V::K(0), V::K(0), V::K(1), V::K(0x8_0400), V::R(units), V::R(dir), start, into];
        let ok = self.win32(Func::CreateProcessW, args);
        self.put(Op::Mov(code, V::K(0)));
        self.put(Op::Br(Cc::Ne, ok, V::K(0), tried));
        let c = self.last_error();
        self.put(Op::Mov(code, c));
        self.put(Op::Label(tried));
        self.rt(Rt::Free, vec![p, n]);
        self.put(Op::Br(Cc::E, V::R(code), V::K(0), started));
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), V::R(code)));
        self.put(Op::Br(Cc::E, V::R(code), V::K(NOT_FOUND), next));
        let refused = self.label();
        self.put(Op::Br(Cc::Ne, V::R(code), V::K(DENIED), refused));
        self.put(Op::Mov(seen, V::K(DENIED)));
        self.put(Op::Jmp(next));
        self.put(Op::Label(refused));
        // ERROR_DIRECTORY: klasör var ama oraya geçilemedi (yolu çok uzun).
        self.put(Op::Br(Cc::Ne, V::R(code), V::K(NOT_FOLDER), fail));
        self.put(Op::Mov(code, V::K(FOLDER + LONG_FOLDER)));
        self.put(Op::Jmp(fail));
        self.put(Op::Label(last));
        self.put(Op::Mov(code, V::R(seen)));
        self.put(Op::Jmp(fail));

        let (tidy, out) = (self.label(), self.tmp());
        self.put(Op::Label(started));
        let (process, thread) = (self.load(info), self.load(info.at(1)));
        self.store(Loc::Mem(b, PROCESS), process);
        self.win(Func::CloseHandle, vec![thread]);
        self.put(Op::Mov(out, b));
        self.put(Op::Jmp(tidy));
        self.put(Op::Label(fail));
        self.rt(Rt::Win(Shim::ProcFree), vec![b]);
        self.put(Op::Wrap(Bin::Sub, out, V::K(0), V::R(code)));
        self.put(Op::Label(tidy));
        for i in 0..3 {
            let (h, skip) = (self.load(ends.at(i)), self.label());
            self.put(Op::Br(Cc::E, h, V::K(0), skip));
            self.win(Func::CloseHandle, vec![h]);
            self.put(Op::Label(skip));
        }
        self.rt(Rt::Free, vec![line, room]);
        let skip = self.label();
        self.put(Op::Br(Cc::E, V::R(dir), V::K(0), skip));
        self.rt(Rt::Free, vec![V::R(dir), V::R(dir_room)]);
        self.put(Op::Label(skip));
        self.put(Op::Ret(V::R(out), V::K(0)));
    }

    /// Süren işi iptal eder, sonucunu bekler: aktarılan bayt; iptal edildiyse 0.
    fn settle(&mut self, b: V, o: i32) -> V {
        let (got, r) = (self.scratch(1), self.tmp());
        self.store(got, V::K(0));
        let (h, over, to) = (self.load(Loc::Mem(b, o)), self.calc(Bin::Add, b, V::K((o + OVER) as i64)), self.addr(got));
        self.win(Func::CancelIoEx, vec![h, over]);
        let ok = self.win32(Func::GetOverlappedResult, vec![h, over, to, V::K(1)]);
        self.store(Loc::Mem(b, o + PENDING), V::K(0));
        let end = self.label();
        self.put(Op::Mov(r, V::K(0)));
        self.put(Op::Br(Cc::E, ok, V::K(0), end));
        let n = self.load(got);
        self.put(Op::Mov(r, n));
        self.put(Op::Label(end));
        V::R(r)
    }

    /// Ucu kapatır; olayı söner, beklemede bir daha görünmez.
    fn shut_pipe(&mut self, b: V, o: i32) {
        let h = self.load(Loc::Mem(b, o));
        self.win(Func::CloseHandle, vec![h]);
        self.store(Loc::Mem(b, o), V::K(0));
        let e = self.load(Loc::Mem(b, o + EVENT));
        self.win(Func::ResetEvent, vec![e]);
    }

    /// Bölgeyi, tuttuğu her şeyle bırakır.
    pub fn win_proc_free_body(&mut self, b: V) {
        for i in 0..3 {
            let o = PIPES + PIPE * i;
            let (h, closed, idle, bare) = (self.load(Loc::Mem(b, o)), self.label(), self.label(), self.label());
            self.put(Op::Br(Cc::E, h, V::K(0), closed));
            let p = self.load(Loc::Mem(b, o + PENDING));
            self.put(Op::Br(Cc::E, p, V::K(0), idle));
            self.settle(b, o);
            self.put(Op::Label(idle));
            self.shut_pipe(b, o);
            self.put(Op::Label(closed));
            let own = self.load(Loc::Mem(b, o + BUFFER));
            self.put(Op::Br(Cc::E, own, V::K(0), bare));
            let size = if i == INPUT { self.load(Loc::Mem(b, o + LEFT)) } else { V::K(ROOM) };
            self.rt(Rt::Free, vec![own, size]);
            self.put(Op::Label(bare));
        }
        for at in [PIPES + EVENT, PIPES + PIPE + EVENT, PIPES + 2 * PIPE + EVENT, JOB, PROCESS] {
            let (h, skip) = (self.load(Loc::Mem(b, at)), self.label());
            self.put(Op::Br(Cc::E, h, V::K(0), skip));
            self.win(Func::CloseHandle, vec![h]);
            self.put(Op::Label(skip));
        }
        self.rt(Rt::Free, vec![b, V::K(SIZE)]);
    }

    /// Sözleşmesi `proc_read_body`ninkidir.
    pub fn win_proc_read_body(&mut self, buf: V, len: V, b: V, ms: V) {
        let (top, live) = (self.label(), self.label());
        let field = |i: i32, k: i32| Loc::Mem(b, PIPES + PIPE * i + k);
        let give = |s: &mut Self, n: V, i: i32| {
            let r = s.calc(Bin::Add, n, V::K(FROM_ERRORS * i as i64));
            s.put(Op::Ret(r, V::K(0)));
        };
        let over = |s: &mut Self, i: i32| s.calc(Bin::Add, b, V::K((PIPES + PIPE * i + OVER) as i64));
        let got = self.scratch(1);
        self.put(Op::Label(top));
        let e = self.load(Loc::Mem(b, ENDED));
        self.put(Op::Br(Cc::E, e, V::K(0), live));
        for i in 0..2 {
            let (rest, again, next, whole, empty, n) = (self.label(), self.label(), self.label(), self.label(), self.label(), self.tmp());
            let ready = self.load(field(i, READY));
            self.put(Op::Br(Cc::E, ready, V::K(0), rest));
            self.store(field(i, READY), V::K(0));
            let own = self.load(field(i, BUFFER));
            self.put(Op::MoveBytes(buf, own, ready));
            give(self, ready, i);
            self.put(Op::Label(rest));
            self.put(Op::Label(again));
            let left = self.load(field(i, LEFT));
            self.put(Op::Br(Cc::Le, left, V::K(0), next));
            self.put(Op::Mov(n, left));
            self.put(Op::Br(Cc::Le, left, len, whole));
            self.put(Op::Mov(n, len));
            self.put(Op::Label(whole));
            self.store(got, V::K(0));
            let (h, o, to) = (self.load(field(i, 0)), over(self, i), self.addr(got));
            self.win(Func::ReadFile, vec![h, buf, V::R(n), V::K(0), o]);
            let ok = self.win32(Func::GetOverlappedResult, vec![h, o, to, V::K(1)]);
            self.put(Op::Br(Cc::E, ok, V::K(0), empty));
            let r = self.load(got);
            // Torun sıfır bayt yazmış.
            self.put(Op::Br(Cc::E, r, V::K(0), again));
            let left = self.calc(Bin::Sub, left, r);
            self.store(field(i, LEFT), left);
            give(self, r, i);
            self.put(Op::Label(empty));
            self.store(field(i, LEFT), V::K(0));
            self.put(Op::Label(next));
        }
        self.put(Op::Ret(V::K(0), V::K(0)));

        self.put(Op::Label(live));
        for i in 0..3 {
            let next = self.label();
            let h = self.load(field(i, 0));
            self.put(Op::Br(Cc::E, h, V::K(0), next));
            let p = self.load(field(i, PENDING));
            self.put(Op::Br(Cc::Ne, p, V::K(0), next));
            let (own, o, begun, close) = (self.load(field(i, BUFFER)), over(self, i), self.label(), self.label());
            let ok = if i == INPUT {
                let (done, all) = (self.load(field(i, READY)), self.load(field(i, LEFT)));
                self.put(Op::Br(Cc::Ge, done, all, close));
                let (n, some, from) = (self.tmp(), self.label(), self.calc(Bin::Add, own, done));
                let left = self.calc(Bin::Sub, all, done);
                self.put(Op::Mov(n, left));
                self.put(Op::Br(Cc::Le, left, V::K(ROOM), some));
                self.put(Op::Mov(n, V::K(ROOM)));
                self.put(Op::Label(some));
                self.win32(Func::WriteFile, vec![h, from, V::R(n), V::K(0), o])
            } else {
                self.win32(Func::ReadFile, vec![h, own, V::K(ROOM), V::K(0), o])
            };
            self.put(Op::Br(Cc::Ne, ok, V::K(0), begun));
            let e = self.win32(Func::GetLastError, vec![]);
            // ERROR_IO_PENDING
            self.put(Op::Br(Cc::E, e, V::K(997), begun));
            self.put(Op::Label(close));
            self.shut_pipe(b, PIPES + PIPE * i);
            self.put(Op::Jmp(next));
            self.put(Op::Label(begun));
            self.store(field(i, PENDING), V::K(1));
            self.put(Op::Label(next));
        }
        // Bitiş öndedir: geride kalan torun durmadan yazıyorsa borular hiç boşalmaz.
        let list = self.scratch(4);
        for (i, at) in [Loc::Mem(b, PROCESS), field(0, EVENT), field(1, EVENT), field(2, EVENT)].into_iter().enumerate() {
            let h = self.load(at);
            self.store(list.at(i as u32), h);
        }
        let p = self.addr(list);
        let r = self.win32(Func::WaitForMultipleObjects, vec![V::K(4), p, V::K(0), ms]);
        let (some, late) = (self.label(), self.label());
        self.put(Op::Br(Cc::Lt, r, V::K(4), some));
        self.put(Op::Br(Cc::E, r, V::K(258), late));
        let c = self.last_error();
        self.put(Op::Ret(c, V::K(0)));
        self.put(Op::Label(late));
        self.put(Op::Ret(V::K(-TIMED_OUT), V::K(0)));
        self.put(Op::Label(some));
        let running = self.label();
        self.put(Op::Br(Cc::Ne, r, V::K(0), running));
        // Bittiği an borularda duran kadarı okunur; torunların sonradan yazacağı beklenmez.
        for i in 0..2 {
            let (closed, idle) = (self.label(), self.label());
            let h = self.load(field(i, 0));
            self.put(Op::Br(Cc::E, h, V::K(0), closed));
            let p = self.load(field(i, PENDING));
            self.put(Op::Br(Cc::E, p, V::K(0), idle));
            let n = self.settle(b, PIPES + PIPE * i);
            self.store(field(i, READY), n);
            self.put(Op::Label(idle));
            self.store(got, V::K(0));
            let at = self.addr(got);
            self.win(Func::PeekNamedPipe, vec![h, V::K(0), V::K(0), V::K(0), at, V::K(0)]);
            let n = self.load(got);
            self.store(field(i, LEFT), n);
            self.put(Op::Label(closed));
        }
        self.store(Loc::Mem(b, ENDED), V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(running));
        for i in 0..3 {
            let (next, broken) = (self.label(), self.label());
            self.put(Op::Br(Cc::Ne, r, V::K(i as i64 + 1), next));
            self.store(field(i, PENDING), V::K(0));
            self.store(got, V::K(0));
            let (h, o, to) = (self.load(field(i, 0)), over(self, i), self.addr(got));
            let ok = self.win32(Func::GetOverlappedResult, vec![h, o, to, V::K(0)]);
            self.put(Op::Br(Cc::E, ok, V::K(0), broken));
            let n = self.load(got);
            if i == INPUT {
                let done = self.load(field(i, READY));
                let done = self.calc(Bin::Add, done, n);
                self.store(field(i, READY), done);
                self.put(Op::Jmp(top));
            } else {
                // Sıfır bayt yazmak borunun sonu değildir.
                self.put(Op::Br(Cc::E, n, V::K(0), top));
                let own = self.load(field(i, BUFFER));
                self.put(Op::MoveBytes(buf, own, n));
                give(self, n, i);
            }
            self.put(Op::Label(broken));
            self.shut_pipe(b, PIPES + PIPE * i);
            self.put(Op::Jmp(top));
            self.put(Op::Label(next));
        }
        self.put(Op::Jmp(top));
    }

    /// Sözleşmesi `proc_act_body`ninkidir.
    pub fn win_proc_act_body(&mut self, b: V, what: V) {
        let (finish, job) = (self.label(), self.load(Loc::Mem(b, JOB)));
        self.put(Op::Br(Cc::Ne, what, V::K(0), finish));
        self.store(Loc::Mem(b, STOPPED), V::K(1));
        self.win(Func::TerminateJobObject, vec![job, V::K(STOP)]);
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(finish));
        let (h, st, value) = (self.load(Loc::Mem(b, PROCESS)), self.scratch(1), self.tmp());
        self.win(Func::WaitForSingleObject, vec![h, V::K(NONE)]);
        self.store(st, V::K(0));
        let at = self.addr(st);
        self.win(Func::GetExitCodeProcess, vec![h, at]);
        let (w, keep, free) = (self.load(st), self.label(), self.label());
        self.put(Op::Mov(value, w));
        let stopped = self.load(Loc::Mem(b, STOPPED));
        self.put(Op::Br(Cc::E, stopped, V::K(0), keep));
        self.put(Op::Br(Cc::Ne, w, V::K(STOP), free));
        self.put(Op::Mov(value, V::K(-KILL)));
        self.put(Op::Jmp(free));
        self.put(Op::Label(keep));
        self.limit(job, 0);
        self.put(Op::Label(free));
        self.rt(Rt::Win(Shim::ProcFree), vec![b]);
        self.put(Op::Ret(V::R(value), V::K(0)));
    }

    /// Sözleşmesi `environment_body`ninkidir.
    pub fn win_environment_body(&mut self, what: V) {
        let (none, folder, ready) = (self.label(), self.label(), self.label());
        let (from, size, n) = (self.tmp(), self.tmp(), self.tmp());
        self.put(Op::Mov(n, V::K(0)));
        self.put(Op::Br(Cc::E, what, V::K(1), folder));
        // "AD=değer", sıfır, …, sıfır.
        let all = self.win(Func::GetEnvironmentStringsW, vec![]);
        self.put(Op::Mov(from, all));
        self.put(Op::Mov(size, V::K(0)));
        self.put(Op::Br(Cc::E, all, V::K(0), none));
        let (text, inside) = (self.label(), self.label());
        self.put(Op::Label(text));
        let u = self.unit(all, V::R(n), 0);
        self.put(Op::Br(Cc::E, u, V::K(0), ready));
        self.put(Op::Label(inside));
        let u = self.unit(all, V::R(n), 0);
        self.step(n, V::K(1));
        self.put(Op::Br(Cc::Ne, u, V::K(0), inside));
        self.put(Op::Jmp(text));

        self.put(Op::Label(folder));
        let dot = self.scratch(1);
        self.store(dot, V::K(b'.' as i64));
        let dot = self.addr(dot);
        let (p, bytes) = self.rt2(Rt::Win(Shim::Path), vec![dot]);
        self.put(Op::Br(Cc::E, p, V::K(0), none));
        self.put(Op::Mov(from, p));
        self.put(Op::Mov(size, bytes));
        let top = self.label();
        self.put(Op::Label(top));
        let u = self.unit(p, V::R(n), 0);
        self.put(Op::Br(Cc::E, u, V::K(0), ready));
        self.step(n, V::K(1));
        self.put(Op::Jmp(top));

        self.put(Op::Label(ready));
        let (room, m, out, own, freed) = (self.calc(Bin::Mul, V::R(n), V::K(3)), self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(m, V::K(0)));
        self.put(Op::Mov(out, V::K(0)));
        let empty = self.label();
        self.put(Op::Br(Cc::E, V::R(n), V::K(0), empty));
        let t = self.rt(Rt::Alloc, vec![room]);
        let k = self.rt(Rt::Win(Shim::Utf8), vec![V::R(from), V::R(n), t]);
        self.put(Op::Mov(m, k));
        let r = self.rt(Rt::Alloc, vec![k]);
        self.put(Op::MoveBytes(r, t, k));
        self.put(Op::Mov(out, r));
        self.rt(Rt::Free, vec![t, room]);
        self.put(Op::Label(empty));
        self.put(Op::Br(Cc::Ne, V::R(size), V::K(0), own));
        self.win(Func::FreeEnvironmentStringsW, vec![V::R(from)]);
        self.put(Op::Jmp(freed));
        self.put(Op::Label(own));
        self.rt(Rt::Free, vec![V::R(from), V::R(size)]);
        self.put(Op::Label(freed));
        self.put(Op::Ret(V::R(out), V::R(m)));
        self.put(Op::Label(none));
        self.put(Op::Ret(V::K(0), V::K(0)));
    }
}
