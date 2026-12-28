//! `standart/program`ın başlattığı programlar, yerel yol (öneri 047). Sanal makine karşılığı: `kutuphane/program.rs`.
//! Numara, aşağıdaki bölgenin adresidir; sonuç eksiyse hata kodudur.
//!
//! Başlatma, glibc'nin `posix_spawn`ının yoludur: çocuk belleği kopyalamaz (`CLONE_VM`), başlatan `execve`ye dek bekler (`CLONE_VFORK`).
//! Değişmezler:
//! 1. Çocuk (`_program.çocuk`) kendi yığınında koşar, yalnız sistem çağrısı yapar; ortak bellekte yazdığı yer o yığındır.
//! 2. Çocuğun hatası borudan gelir: başlayan program boruyu kendiliğinden kapatır (`CLOEXEC`). Bellekten okunsaydı, çocuğa belleğin
//!    kopyasını veren ortamlarda (öykünücü) başlamayan program başlamış görünürdü.
//! 3. Dosya numaralarının hepsi `CLOEXEC`tir: aynı anda iki görevin başlattığı programlar birbirinin borusunu tutmaz.

use super::ara::{Bin, Bit, Lower, Op, V};
use super::deger::{ARGS, CHILD, Loc, Rt};
use super::sistem::Sys;
use super::windows::Shim;
use super::x86::Cc;
use crate::kutuphane::imzalar::Native;
use crate::tip::E;

/// Başlatana verilenler: paket, denenecek yol, argüman ve ortam sayıları, kip, girdi, boyu.
const WORDS_IN: u32 = 7;
/// Kip: kendi süreç grubunda; bu programın ekranını kullanır.
const OWN_GROUP: i64 = 1;
const SCREEN: i64 = 2;
/// Hata, klasöre geçerken oldu.
pub const FOLDER: i64 = 1_000_000;

/// Çalışan programın bölgesi: süreç numarası, tutamacı, çıktı ve hata boruları (kapalıysa -1), grubu var mı, bittiği anda borularda kalan
/// baytlar (çalışırken -1).
const PID: i32 = 0;
const HANDLE: i32 = 8;
const PIPES: i32 = 16;
const GROUP: i32 = 32;
const REST: i32 = 40;
const SIZE: i64 = 56;

/// Çocuğa verilenler: yollar, argümanlar, ortam (sıfırla biten listeler), klasör, kip, girdisi, çıktısı, hata çıktısı, hatasını yazacağı boru.
const PATHS: i32 = 0;
const ARGV: i32 = 8;
const ENVP: i32 = 16;
const DIR: i32 = 24;
const MODE: i32 = 32;
const STREAMS: i32 = 40;
const REPORT: i32 = 64;
const WORDS_CHILD: u32 = 9;
/// Çocuğun yığını: `_program.çocuk` başka yordam çağırmaz.
const STACK: i64 = 4096;

const CLOEXEC: i64 = 0x80000;
const DUP_ABOVE: i64 = 1030;
const KILL: i64 = 9;
const CHILD_ENDED: i64 = 17;
const FIONREAD: i64 = 0x541b;
const LOW: i64 = 0xffff_ffff;
const NOT_FOUND: i64 = 2;
const INTERRUPTED: i64 = 4;
const DENIED: i64 = 13;
const NOT_FOLDER: i64 = 20;
const NO_SYSTEM: i64 = 38;
const TIMED_OUT: i64 = 110;
/// `[1<<32]`: okunan hata çıktısından.
const FROM_ERRORS: i64 = 1 << 32;

impl Lower<'_> {
    pub fn program_native(&mut self, n: Native, args: &[E]) -> Option<V> {
        Some(match n {
            Native::UcProgramAc => {
                let l = self.read(&args[0]);
                let mut xs = vec![self.load(l)];
                xs.extend(args[1..5].iter().map(|a| self.expr(a)).collect::<Vec<_>>());
                let l = self.read(&args[5]);
                xs.extend([self.load(l), self.load(l.at(1))]);
                let at = self.scratch(WORDS_IN);
                xs.into_iter().enumerate().for_each(|(i, v)| self.store(at.at(i as u32), v));
                let at = self.addr(at);
                self.put(Op::Flush);
                self.rt(self.of_system(Rt::ProcOpen, Shim::ProcOpen), vec![at])
            }
            // Argümanlar: dizi, no, süre, dilimin başı ve boyu.
            Native::UcProgramOku => {
                let l = self.read(&args[0]);
                let xs: Vec<V> = args[1..].iter().map(|a| self.expr(a)).collect();
                let base = self.load(l);
                let p = self.calc(Bin::Add, base, xs[2]);
                self.rt(self.of_system(Rt::ProcRead, Shim::ProcRead), vec![p, xs[3], xs[0], xs[1]])
            }
            Native::UcProgramIsi => {
                let xs = args.iter().map(|a| self.expr(a)).collect();
                self.rt(self.of_system(Rt::ProcAct, Shim::ProcAct), xs)
            }
            _ => return None,
        })
    }

    pub fn program_array(&mut self, n: Native, args: &[E]) -> Option<(V, V)> {
        (n == Native::UcOrtam).then(|| {
            let what = self.expr(&args[0]);
            self.rt2(self.of_system(Rt::Environment, Shim::Environment), vec![what])
        })
    }

    fn of_system(&self, linux: Rt, windows: Shim) -> Rt {
        if self.windows { Rt::Win(windows) } else { linux }
    }

    /// Sıfırla biten metnin sıfırının adresi.
    pub fn text_end(&mut self, p: V) -> V {
        let (q, top, end) = (self.tmp(), self.label(), self.label());
        self.put(Op::Mov(q, p));
        self.put(Op::Label(top));
        let c = self.byte(V::R(q));
        self.put(Op::Br(Cc::E, c, V::K(0), end));
        self.step(q, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
        V::R(q)
    }

    /// 0: ortam değişkenleri, her birinin ardında sıfır; 1: çalışılan klasör. (öğeler, sayısı)
    pub fn environment_body(&mut self, what: V) {
        let (none, folder) = (self.label(), self.label());
        self.put(Op::Br(Cc::E, what, V::K(1), folder));
        // Başlangıç yığını: [sayı][argüman…][0][ortam…][0].
        let h = self.tmp();
        self.put(Op::HeapAddr(h));
        let sp = self.load(Loc::Mem(V::R(h), 0).at(ARGS));
        let argc = self.load(Loc::Mem(sp, 0));
        let skip = self.calc(Bin::Add, argc, V::K(2));
        let first = self.off_words(sp, skip);
        let (total, out, at) = (self.tmp(), self.tmp(), self.tmp());
        self.put(Op::Mov(total, V::K(0)));
        let mut buf = V::K(0);
        for copy in [false, true] {
            let (top, end) = (self.label(), self.label());
            self.put(Op::Mov(at, first));
            self.put(Op::Label(top));
            let p = self.load(Loc::Mem(V::R(at), 0));
            self.put(Op::Br(Cc::E, p, V::K(0), end));
            let q = self.text_end(p);
            let n = self.calc(Bin::Sub, q, p);
            let n = self.calc(Bin::Add, n, V::K(1));
            if copy {
                self.put(Op::MoveBytes(V::R(out), p, n));
            }
            self.step(if copy { out } else { total }, n);
            self.step(at, V::K(8));
            self.put(Op::Jmp(top));
            self.put(Op::Label(end));
            if !copy {
                self.put(Op::Br(Cc::E, V::R(total), V::K(0), none));
                buf = self.rt(Rt::Alloc, vec![V::R(total)]);
                self.put(Op::Mov(out, buf));
            }
        }
        self.put(Op::Ret(buf, V::R(total)));
        self.put(Op::Label(folder));
        const PATH: i64 = 4096;
        let tmp = self.rt(Rt::Alloc, vec![V::K(PATH)]);
        // Sonuç, sondaki sıfırla birlikte boydur.
        let (r, fail) = (self.sys(Sys::Getcwd, vec![tmp, V::K(PATH)]), self.label());
        self.put(Op::Br(Cc::Lt, r, V::K(2), fail));
        let n = self.calc(Bin::Sub, r, V::K(1));
        let p = self.rt(Rt::Alloc, vec![n]);
        self.put(Op::MoveBytes(p, tmp, n));
        self.rt(Rt::Free, vec![tmp, V::K(PATH)]);
        self.put(Op::Ret(p, n));
        self.put(Op::Label(fail));
        self.rt(Rt::Free, vec![tmp, V::K(PATH)]);
        self.put(Op::Label(none));
        self.put(Op::Ret(V::K(0), V::K(0)));
    }

    /// `base + 8 · i`
    fn off_words(&mut self, base: V, i: V) -> V {
        let o = self.calc(Bin::Mul, i, V::K(8));
        self.calc(Bin::Add, base, o)
    }

    /// Yerdeki dosya numarası açıksa kapatılır, yerine -1 konur.
    fn shut(&mut self, l: Loc) {
        let (fd, skip) = (self.load(l), self.label());
        self.put(Op::Br(Cc::Lt, fd, V::K(0), skip));
        self.sys(Sys::Close, vec![fd]);
        self.store(l, V::K(-1));
        self.put(Op::Label(skip));
    }

    pub fn proc_open_body(&mut self, at: V) {
        let xs: Vec<V> = (0..WORDS_IN).map(|i| self.load(Loc::Mem(at, 0).at(i))).collect();
        let [packet, paths, args, env, mode, input, len] = xs[..] else { unreachable!() };
        let (code, fail) = (self.tmp(), self.label());
        // Çocuğun bitişi yok sayılıyorsa çekirdek bitiş kodunu saklamaz (`signal`, 7); öntanımlıya döner.
        let act = self.scratch(4);
        (0..4).for_each(|i| self.store(act.at(i), V::K(0)));
        let p = self.addr(act);
        self.sys(Sys::RtSigaction, vec![V::K(CHILD_ENDED), p, V::K(0), V::K(8)]);

        // Girdi; çıktının, hatanın ve başlatma hatasının borularının okunan ve yazılan uçları.
        let ends = self.scratch(7);
        (0..7).for_each(|i| self.store(ends.at(i), V::K(-1)));
        let texts = self.calc(Bin::Add, paths, args);
        let texts = self.calc(Bin::Add, texts, env);
        let size = self.calc(Bin::Mul, texts, V::K(8));
        let size = self.calc(Bin::Add, size, V::K(STACK + 3 * 8));
        let room = self.rt(Rt::Alloc, vec![size]);

        let (screen, has, ready) = (self.bit(Bit::And, mode, V::K(SCREEN)), self.label(), self.label());
        self.put(Op::Br(Cc::Ne, len, V::K(0), has));
        self.put(Op::Br(Cc::Ne, screen, V::K(0), ready));
        let name = |s: &mut Self, t: &str| {
            let (d, k) = (s.tmp(), s.str(t));
            s.put(Op::Str(d, k));
            s.calc(Bin::Add, V::R(d), V::K(8))
        };
        let p = name(self, "/dev/null");
        let fd = self.open_ok(p, V::K(CLOEXEC), V::K(0), code, fail);
        self.store(ends, fd);
        self.put(Op::Jmp(ready));
        // Bellekteki dosya: boru gibi dolmaz, okunmadan kapatılması bu programı durdurmaz.
        self.put(Op::Label(has));
        let p = name(self, "girdi");
        let fd = self.sys_ok(Sys::MemfdCreate, vec![p, V::K(1)], code, fail);
        self.store(ends, fd);
        let (n, top) = (self.tmp(), self.label());
        self.put(Op::Mov(n, V::K(0)));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Ge, V::R(n), len, ready));
        let (p, left) = (self.calc(Bin::Add, input, V::R(n)), self.calc(Bin::Sub, len, V::R(n)));
        let r = self.sys(Sys::Pwrite, vec![fd, p, left, V::R(n)]);
        self.put(Op::Br(Cc::E, r, V::K(-INTERRUPTED), top));
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
        self.put(Op::Br(Cc::Lt, r, V::K(0), fail));
        self.step(n, r);
        self.put(Op::Jmp(top));
        self.put(Op::Label(ready));

        let piped = self.label();
        for i in [5, 1, 3] {
            let two = self.scratch(1);
            let p = self.addr(two);
            self.sys_ok(Sys::Pipe2, vec![p, V::K(CLOEXEC)], code, fail);
            let w = self.load(two);
            let (r, w) = (self.bit(Bit::And, w, V::K(LOW)), self.bit(Bit::Shr, w, V::K(32)));
            self.store(ends.at(i), r);
            self.store(ends.at(i + 1), w);
            if i == 5 {
                self.put(Op::Br(Cc::Ne, screen, V::K(0), piped));
            }
        }
        self.put(Op::Label(piped));

        // Paketteki metinlerin adresleri: üç liste, her biri sıfırla biter; ardından klasör.
        let lists = self.calc(Bin::Add, room, V::K(STACK));
        let (q, slot, left) = (self.tmp(), self.tmp(), self.tmp());
        self.put(Op::Mov(q, packet));
        self.put(Op::Mov(slot, lists));
        let mut starts = Vec::new();
        for count in [paths, args, env] {
            let (top, end, at) = (self.label(), self.label(), self.tmp());
            self.put(Op::Mov(at, V::R(slot)));
            starts.push(V::R(at));
            self.put(Op::Mov(left, count));
            self.put(Op::Label(top));
            self.put(Op::Br(Cc::E, V::R(left), V::K(0), end));
            self.store(Loc::Mem(V::R(slot), 0), V::R(q));
            let z = self.text_end(V::R(q));
            self.put(Op::Wrap(Bin::Add, q, z, V::K(1)));
            self.step(slot, V::K(8));
            self.step(left, V::K(-1));
            self.put(Op::Jmp(top));
            self.put(Op::Label(end));
            self.store(Loc::Mem(V::R(slot), 0), V::K(0));
            self.step(slot, V::K(8));
        }
        let kid = self.scratch(WORDS_CHILD);
        let kid = self.addr(kid);
        let streams = [0, 2, 4, 6].map(|i| self.load(ends.at(i)));
        let given = [(PATHS, starts[0]), (ARGV, starts[1]), (ENVP, starts[2]), (DIR, V::R(q)), (MODE, mode)];
        given.into_iter().for_each(|(k, v)| self.store(Loc::Mem(kid, k), v));
        streams.into_iter().enumerate().for_each(|(i, v)| self.store(Loc::Mem(kid, STREAMS + 8 * i as i32), v));
        let h = self.tmp();
        self.put(Op::HeapAddr(h));
        self.store(Loc::Mem(V::R(h), 0).at(CHILD), kid);

        let handle = self.scratch(1);
        self.store(handle, V::K(-1));
        let at = self.addr(handle);
        let top = self.bit(Bit::And, lists, V::K(-16));
        let (run, pid) = (self.helper(Rt::ProcChild), self.tmp());
        self.put(Op::Child(pid, run, top, at));
        let pid = V::R(pid);
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), pid));
        self.put(Op::Br(Cc::Lt, pid, V::K(0), fail));
        [0, 2, 4, 6].into_iter().for_each(|i| self.shut(ends.at(i)));
        let (got, again, started, lost) = (self.scratch(1), self.label(), self.label(), self.label());
        self.store(got, V::K(0));
        self.put(Op::Label(again));
        let (fd, p) = (self.load(ends.at(5)), self.addr(got));
        let r = self.sys(Sys::Read, vec![fd, p, V::K(8)]);
        self.put(Op::Br(Cc::E, r, V::K(-INTERRUPTED), again));
        let w = self.load(handle);
        let ended = self.bit(Bit::And, w, V::K(LOW));
        let c = self.load(got);
        self.put(Op::Mov(code, c));
        self.put(Op::Br(Cc::Ne, r, V::K(0), lost));
        // 5.2'den eski çekirdek `CLONE_PIDFD`yi tanımaz, yeri doldurmaz.
        self.put(Op::Br(Cc::Ne, ended, V::K(LOW), started));
        self.put(Op::Mov(code, V::K(NO_SYSTEM)));
        self.sys(Sys::Kill, vec![pid, V::K(KILL)]);
        self.put(Op::Label(lost));
        self.wait(pid, V::K(0));
        let skip = self.label();
        self.put(Op::Br(Cc::E, ended, V::K(LOW), skip));
        self.sys(Sys::Close, vec![ended]);
        self.put(Op::Label(skip));
        self.put(Op::Jmp(fail));

        self.put(Op::Label(started));
        self.shut(ends.at(5));
        self.rt(Rt::Free, vec![room, size]);
        let b = self.rt(Rt::Alloc, vec![V::K(SIZE)]);
        let group = self.bit(Bit::And, mode, V::K(OWN_GROUP));
        let (out, err) = (self.load(ends.at(1)), self.load(ends.at(3)));
        for (k, v) in [(PID, pid), (HANDLE, ended), (PIPES, out), (PIPES + 8, err), (GROUP, group), (REST, V::K(-1))] {
            self.store(Loc::Mem(b, k), v);
        }
        self.put(Op::Ret(b, V::K(0)));
        self.put(Op::Label(fail));
        (0..7).for_each(|i| self.shut(ends.at(i)));
        self.rt(Rt::Free, vec![room, size]);
        let r = self.calc(Bin::Sub, V::K(0), V::R(code));
        self.put(Op::Ret(r, V::K(0)));
    }

    /// Bitmesini bekler; `status`: bitiş durumunun yazılacağı yer ya da 0.
    fn wait(&mut self, pid: V, status: V) -> V {
        let again = self.label();
        self.put(Op::Label(again));
        let r = self.sys(Sys::Wait4, vec![pid, status, V::K(0), V::K(0)]);
        self.put(Op::Br(Cc::E, r, V::K(-INTERRUPTED), again));
        r
    }

    /// Çocuk süreçte koşar (değişmez 1); dönerse program başlamamıştır, süreç biter.
    pub fn proc_child_body(&mut self) {
        let h = self.tmp();
        self.put(Op::HeapAddr(h));
        let at = self.load(Loc::Mem(V::R(h), 0).at(CHILD));
        let given = |k| Loc::Mem(at, k);
        let (code, report, to) = (self.tmp(), self.label(), self.tmp());
        let fail = |s: &mut Self, r: V, limit: i64| {
            s.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
            s.put(Op::Br(Cc::Lt, r, V::K(limit), report));
        };
        // Numarası 3'ten küçük olan uçlar (bu programın girdisi ya da çıktısı kapalı başlamışsa) aşağıdaki kopyalamada ezilmesin.
        let old = self.load(given(REPORT));
        self.put(Op::Mov(to, old));
        let up = self.sys(Sys::Fcntl, vec![old, V::K(DUP_ABOVE), V::K(3)]);
        fail(self, up, 0);
        self.put(Op::Mov(to, up));
        let streams: Vec<u32> = (0..3)
            .map(|i| {
                let (fd, high, skip) = (self.load(given(STREAMS + 8 * i)), self.tmp(), self.label());
                self.put(Op::Mov(high, V::K(-1)));
                self.put(Op::Br(Cc::Lt, fd, V::K(0), skip));
                let r = self.sys(Sys::Fcntl, vec![fd, V::K(DUP_ABOVE), V::K(3)]);
                fail(self, r, 0);
                self.put(Op::Mov(high, r));
                self.put(Op::Label(skip));
                high
            })
            .collect();
        for (i, fd) in streams.into_iter().enumerate() {
            let skip = self.label();
            self.put(Op::Br(Cc::Lt, V::R(fd), V::K(0), skip));
            let r = self.sys(Sys::Dup3, vec![V::R(fd), V::K(i as i64), V::K(0)]);
            fail(self, r, 0);
            self.put(Op::Label(skip));
        }
        let (mode, same) = (self.load(given(MODE)), self.label());
        let group = self.bit(Bit::And, mode, V::K(OWN_GROUP));
        self.put(Op::Br(Cc::E, group, V::K(0), same));
        self.sys(Sys::Setpgid, vec![V::K(0), V::K(0)]);
        self.put(Op::Label(same));
        // Bu program ölürse çalıştırdığı da durur (PR_SET_PDEATHSIG).
        self.sys(Sys::Prctl, vec![V::K(1), V::K(KILL)]);
        let (dir, here) = (self.load(given(DIR)), self.label());
        let c = self.byte(dir);
        self.put(Op::Br(Cc::E, c, V::K(0), here));
        let r = self.sys(Sys::Chdir, vec![dir]);
        self.put(Op::Wrap(Bin::Sub, code, V::K(FOLDER), r));
        self.put(Op::Br(Cc::Lt, r, V::K(0), report));
        self.put(Op::Label(here));

        let (paths, argv, envp) = (self.load(given(PATHS)), self.load(given(ARGV)), self.load(given(ENVP)));
        let (next, top, seen, last) = (self.tmp(), self.label(), self.tmp(), self.label());
        self.put(Op::Mov(next, paths));
        self.put(Op::Mov(seen, V::K(NOT_FOUND)));
        self.put(Op::Label(top));
        let p = self.load(Loc::Mem(V::R(next), 0));
        self.put(Op::Br(Cc::E, p, V::K(0), last));
        self.step(next, V::K(8));
        let r = self.sys(Sys::Execve, vec![p, argv, envp]);
        self.put(Op::Br(Cc::E, r, V::K(-NOT_FOUND), top));
        self.put(Op::Br(Cc::E, r, V::K(-NOT_FOLDER), top));
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
        self.put(Op::Br(Cc::Ne, r, V::K(-DENIED), report));
        self.put(Op::Mov(seen, V::K(DENIED)));
        self.put(Op::Jmp(top));
        self.put(Op::Label(last));
        self.put(Op::Mov(code, V::R(seen)));
        self.put(Op::Label(report));
        let w = self.scratch(1);
        self.store(w, V::R(code));
        let p = self.addr(w);
        self.sys(Sys::Write, vec![V::R(to), p, V::K(8)]);
        self.put(Op::Ret(V::K(0), V::K(0)));
    }

    /// Okunan bayt (hata çıktısındansa + 2^32); 0: bitti, hepsi okundu; eksi: hata kodu.
    pub fn proc_read_body(&mut self, buf: V, len: V, h: V, ms: V) {
        let (top, live) = (self.label(), self.label());
        let pipe = |i: i32| Loc::Mem(h, PIPES + 8 * i);
        let rest = |i: i32| Loc::Mem(h, REST + 8 * i);
        let give = |s: &mut Self, n: V, i: i32| {
            let r = s.calc(Bin::Add, n, V::K(FROM_ERRORS * i as i64));
            s.put(Op::Ret(r, V::K(0)));
        };
        self.put(Op::Label(top));
        let r = self.load(rest(0));
        self.put(Op::Br(Cc::Lt, r, V::K(0), live));
        for i in 0..2 {
            let (again, next, whole, n, empty) = (self.label(), self.label(), self.label(), self.tmp(), self.label());
            self.put(Op::Label(again));
            let left = self.load(rest(i));
            self.put(Op::Br(Cc::Le, left, V::K(0), next));
            self.put(Op::Mov(n, left));
            self.put(Op::Br(Cc::Le, left, len, whole));
            self.put(Op::Mov(n, len));
            self.put(Op::Label(whole));
            let fd = self.load(pipe(i));
            let r = self.sys(Sys::Read, vec![fd, buf, V::R(n)]);
            self.put(Op::Br(Cc::E, r, V::K(-INTERRUPTED), again));
            self.put(Op::Br(Cc::Le, r, V::K(0), empty));
            let left = self.calc(Bin::Sub, left, r);
            self.store(rest(i), left);
            give(self, r, i);
            self.put(Op::Label(empty));
            self.store(rest(i), V::K(0));
            self.put(Op::Label(next));
        }
        self.put(Op::Ret(V::K(0), V::K(0)));

        self.put(Op::Label(live));
        let list = self.scratch(3);
        for (i, l) in [pipe(0), pipe(1), Loc::Mem(h, HANDLE)].into_iter().enumerate() {
            let fd = self.load(l);
            let fd = self.bit(Bit::And, fd, V::K(LOW));
            // POLLIN
            let w = self.calc(Bin::Add, fd, V::K(1 << 32));
            self.store(list.at(i as u32), w);
        }
        let p = self.addr(list);
        let (r, some, late) = (self.poll(p, V::K(3), ms), self.label(), self.label());
        self.put(Op::Br(Cc::Gt, r, V::K(0), some));
        self.put(Op::Br(Cc::E, r, V::K(0), late));
        self.put(Op::Ret(r, V::K(0)));
        self.put(Op::Label(late));
        self.put(Op::Ret(V::K(-TIMED_OUT), V::K(0)));
        self.put(Op::Label(some));
        // Önce bitişe bakılır: geride kalan torun durmadan yazıyorsa borular hiç boşalmaz.
        let (w, running) = (self.load(list.at(2)), self.label());
        let got = self.bit(Bit::Shr, w, V::K(48));
        self.put(Op::Br(Cc::E, got, V::K(0), running));
        // Bittiği an borularda duran kadarı okunur; torunların sonradan yazacağı beklenmez.
        for i in 0..2 {
            let (n, skip, fd) = (self.scratch(1), self.label(), self.load(pipe(i)));
            self.store(n, V::K(0));
            self.put(Op::Br(Cc::Lt, fd, V::K(0), skip));
            let p = self.addr(n);
            self.sys(Sys::Ioctl, vec![fd, V::K(FIONREAD), p]);
            self.put(Op::Label(skip));
            let n = self.load(n);
            self.store(rest(i), n);
        }
        self.put(Op::Jmp(top));
        self.put(Op::Label(running));
        for i in 0..2 {
            let (next, shut) = (self.label(), self.label());
            let w = self.load(list.at(i as u32));
            let got = self.bit(Bit::Shr, w, V::K(48));
            self.put(Op::Br(Cc::E, got, V::K(0), next));
            let fd = self.load(pipe(i));
            let r = self.sys(Sys::Read, vec![fd, buf, len]);
            self.put(Op::Br(Cc::E, r, V::K(-INTERRUPTED), top));
            self.put(Op::Br(Cc::Le, r, V::K(0), shut));
            give(self, r, i);
            self.put(Op::Label(shut));
            self.shut(pipe(i));
            self.put(Op::Jmp(top));
            self.put(Op::Label(next));
        }
        self.put(Op::Jmp(top));
    }

    /// `what`: 0 durdur, 1 bitmesini bekle ve bırak: bitiş kodu; sinyalle durduysa eksi sinyal.
    pub fn proc_act_body(&mut self, h: V, what: V) {
        let (finish, pid) = (self.label(), self.load(Loc::Mem(h, PID)));
        self.put(Op::Br(Cc::Ne, what, V::K(0), finish));
        let (to, alone, group) = (self.tmp(), self.label(), self.load(Loc::Mem(h, GROUP)));
        self.put(Op::Mov(to, pid));
        self.put(Op::Br(Cc::E, group, V::K(0), alone));
        self.put(Op::Wrap(Bin::Sub, to, V::K(0), pid));
        self.put(Op::Label(alone));
        // Numara başkasına geçmiş olamaz: çocuk daha beklenmedi.
        self.sys(Sys::Kill, vec![V::R(to), V::K(KILL)]);
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(finish));
        let st = self.scratch(1);
        self.store(st, V::K(0));
        let p = self.addr(st);
        let (r, value, known, killed) = (self.wait(pid, p), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(value, r));
        self.put(Op::Br(Cc::Lt, r, V::K(0), known));
        let w = self.load(st);
        let signal = self.bit(Bit::And, w, V::K(127));
        self.put(Op::Br(Cc::Ne, signal, V::K(0), killed));
        let c = self.bit(Bit::Shr, w, V::K(8));
        let c = self.bit(Bit::And, c, V::K(255));
        self.put(Op::Mov(value, c));
        self.put(Op::Jmp(known));
        self.put(Op::Label(killed));
        self.put(Op::Wrap(Bin::Sub, value, V::K(0), signal));
        self.put(Op::Label(known));
        [PIPES, PIPES + 8, HANDLE].into_iter().for_each(|k| self.shut(Loc::Mem(h, k)));
        self.rt(Rt::Free, vec![h, V::K(SIZE)]);
        self.put(Op::Ret(V::R(value), V::K(0)));
    }
}
