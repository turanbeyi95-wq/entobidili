//! `standart/dosya`nın açık dosyaları, yerel yol (öneri 010, 5). Sanal makine karşılığı: `kutuphane/acik_dosya.rs`.
//! Numara işletim sisteminin dosya numarasıdır. Gövdeler (değer, hata kodu) döndürür; hata yoksa kod 0.

use super::ara::{Bin, Bit, Lower, Op, V};
use super::deger::{Loc, Rt};
use super::dosya::BAD_PATH;
use super::sistem::{HERE, STAT_WORDS, Sys};
use super::x86::Cc;

/// Tek sahipli, beklemeden.
const LOCK_NOW: i64 = 2 | 4;
const WOULD_BLOCK: i64 = 11;
const CLOEXEC: i64 = 0x80000;
const PATH_ONLY: i64 = CLOEXEC | 0x200000;
const INTERRUPTED: i64 = 4;
const IO: i64 = 5;
const IS_A_DIRECTORY: i64 = 21;
const DIR: i64 = 4;
/// Geçersiz dosya numarası; iletisi `io_hata`da.
const BROKEN: i64 = 9;

impl Lower<'_> {
    pub fn open_file_body(&mut self, s: V, mode: V) {
        let (code, none, bad, plain, go) = (self.tmp(), self.label(), self.label(), self.label(), self.label());
        let p = self.path(s, bad);
        // Okuma 0, okuma ve yazma 2, yoksa oluştur 0x40, varsa hata 0x80.
        let (flags, perm) = (self.tmp(), self.tmp());
        self.put(Op::Mov(perm, V::K(0o666)));
        self.put(Op::Mov(flags, V::K(CLOEXEC)));
        self.put(Op::Br(Cc::E, mode, V::K(0), go));
        self.put(Op::Br(Cc::E, mode, V::K(4), go));
        self.put(Op::Mov(flags, V::K(CLOEXEC | 2)));
        self.put(Op::Br(Cc::E, mode, V::K(1), go));
        self.put(Op::Mov(flags, V::K(CLOEXEC | 2 | 0x40)));
        self.put(Op::Br(Cc::E, mode, V::K(2), go));
        self.put(Op::Mov(flags, V::K(CLOEXEC | 2 | 0x40 | 0x80)));
        self.put(Op::Mov(perm, V::K(0o600)));
        self.put(Op::Label(go));
        let fd = self.open_ok(p, V::R(flags), V::R(perm), code, none);
        // Klasör okumak için açılabilir; dosya değildir.
        let st = self.scratch(STAT_WORDS);
        let st = self.addr(st);
        let close = self.label();
        self.sys_ok(Sys::Fstat, vec![fd, st], code, close);
        let kind = self.mode_kind(st);
        self.put(Op::Br(Cc::Ne, kind, V::K(DIR), plain));
        self.put(Op::Br(Cc::E, mode, V::K(4), plain));
        self.put(Op::Mov(code, V::K(IS_A_DIRECTORY)));
        self.put(Op::Label(close));
        self.sys(Sys::Close, vec![fd]);
        self.put(Op::Jmp(none));
        self.put(Op::Label(plain));
        self.put(Op::Ret(fd, V::K(0)));
        self.put(Op::Label(bad));
        self.put(Op::Mov(code, V::K(BAD_PATH)));
        self.put(Op::Label(none));
        self.put(Op::Ret(V::K(0), V::R(code)));
    }

    /// `write`: tampondan dosyaya. Okumada tampon dolana ya da dosya bitene dek sürer; dönen değer taşınan bayttır.
    pub fn file_chunk_body(&mut self, write: bool, buf: V, len: V, fd: V, at: V) {
        let (n, top, done, more, fail, code) = (self.tmp(), self.label(), self.label(), self.label(), self.label(), self.tmp());
        self.put(Op::Mov(n, V::K(0)));
        self.put(Op::Label(top));
        // Boş parçada da çağrılır: artık güvenilmeyen dosya (9) hatasını onda da verir.
        let (p, left, off) = (self.calc(Bin::Add, buf, V::R(n)), self.calc(Bin::Sub, len, V::R(n)), self.calc(Bin::Add, at, V::R(n)));
        let r = self.sys(if write { Sys::Pwrite } else { Sys::Pread }, vec![fd, p, left, off]);
        self.put(Op::Br(Cc::Gt, r, V::K(0), more));
        self.put(Op::Br(Cc::E, r, V::K(-INTERRUPTED), top));
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
        self.put(Op::Br(Cc::Ne, r, V::K(0), fail));
        if write {
            self.put(Op::Mov(code, V::K(IO)));
            self.put(Op::Br(Cc::Ne, len, V::K(0), fail));
        }
        self.put(Op::Jmp(done));
        self.put(Op::Label(more));
        self.step(n, r);
        self.put(Op::Br(Cc::Lt, V::R(n), len, top));
        self.put(Op::Label(done));
        self.put(Op::Ret(V::R(n), V::K(0)));
        self.put(Op::Label(fail));
        self.put(Op::Ret(V::K(0), V::R(code)));
    }

    /// `what`: 0 boy, 1 boyu `x` yap, 2 kesinleştir, 3 izinleri `x` numaralı dosyadan al, 4 kilitle (1: alındı, 0: başkasında).
    pub fn file_act_body(&mut self, fd: V, what: V, x: V) {
        let (code, fail, resize, sync, broken) = (self.tmp(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::E, what, V::K(1), resize));
        self.put(Op::Br(Cc::E, what, V::K(2), sync));
        let lock = self.label();
        self.put(Op::Br(Cc::E, what, V::K(4), lock));
        let st = self.scratch(STAT_WORDS);
        let st = self.addr(st);
        let modes = self.label();
        self.put(Op::Br(Cc::E, what, V::K(3), modes));
        self.sys_ok(Sys::Fstat, vec![fd, st], code, fail);
        // Klasör açılamaz: numarada klasör varsa onu aşağıdaki `broken` koymuştur.
        let (kind, whole) = (self.mode_kind(st), self.label());
        self.put(Op::Br(Cc::Ne, kind, V::K(DIR), whole));
        self.put(Op::Mov(code, V::K(BROKEN)));
        self.put(Op::Jmp(fail));
        self.put(Op::Label(whole));
        let len = self.load(Loc::Mem(st, 48));
        self.put(Op::Ret(len, V::K(0)));
        self.put(Op::Label(modes));
        self.sys_ok(Sys::Fstat, vec![x, st], code, fail);
        let mode = self.load(Loc::Mem(st, self.target.stat_mode()));
        // Sahibinin yetkisiyle çalıştırma gibi özel bitler kopyaya geçmez.
        let mode = self.bit(Bit::And, mode, V::K(0o777));
        self.sys_ok(Sys::Fchmod, vec![fd, mode], code, fail);
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(lock));
        let (r, held) = (self.sys(Sys::Flock, vec![fd, V::K(LOCK_NOW)]), self.label());
        self.put(Op::Br(Cc::E, r, V::K(-INTERRUPTED), lock));
        self.put(Op::Br(Cc::E, r, V::K(-WOULD_BLOCK), held));
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
        self.put(Op::Br(Cc::Ne, r, V::K(0), fail));
        self.put(Op::Ret(V::K(1), V::K(0)));
        self.put(Op::Label(held));
        self.put(Op::Ret(V::K(0), V::K(0)));
        for (l, n, args, bad) in [(resize, Sys::Ftruncate, vec![fd, x], fail), (sync, Sys::Fsync, vec![fd], broken)] {
            self.put(Op::Label(l));
            let again = self.label();
            self.put(Op::Label(again));
            let r = self.sys(n, args);
            self.put(Op::Br(Cc::E, r, V::K(-INTERRUPTED), again));
            self.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
            self.put(Op::Br(Cc::Ne, r, V::K(0), bad));
            self.put(Op::Ret(V::K(0), V::K(0)));
        }
        // Sonraki kesinleştirme, kaybolan veriye karşın başarılı dönebilir (PostgreSQL, "Fsync Errors"). Numaranın yerine yalnız yol
        // tutan bir dosya konur: ondan sonraki her işlem 9 (geçersiz numara) verir, numara da başkasına geçmez.
        self.put(Op::Label(broken));
        if self.windows {
            self.rt(Rt::Win(super::windows::Shim::Break), vec![fd]);
        } else {
            let root = self.str("/");
            let s = self.tmp();
            self.put(Op::Str(s, root));
            let p = self.calc(Bin::Add, V::R(s), V::K(8));
            let (skip, r) = (self.label(), self.tmp());
            let o = self.sys(Sys::Openat, vec![V::K(HERE), p, V::K(PATH_ONLY), V::K(0)]);
            self.put(Op::Mov(r, o));
            self.put(Op::Br(Cc::Lt, V::R(r), V::K(0), skip));
            self.sys(Sys::Dup3, vec![V::R(r), fd, V::K(CLOEXEC)]);
            self.sys(Sys::Close, vec![V::R(r)]);
            self.put(Op::Label(skip));
        }
        self.put(Op::Label(fail));
        self.put(Op::Ret(V::K(0), V::R(code)));
    }

    /// Dilimin ilk baytı ve boyu; argüman sırası: dizi, no, konum, yol, baş, boy.
    pub fn file_chunk(&mut self, write: bool, args: &[crate::tip::E]) -> (V, V, V) {
        let l = self.read(&args[0]);
        let xs: Vec<V> = args[1..].iter().map(|a| self.expr(a)).collect();
        let base = self.load(l);
        let p = self.calc(Bin::Add, base, xs[3]);
        let (n, code) = self.rt2(Rt::FileChunk(write), vec![p, xs[4], xs[0], xs[1]]);
        (xs[2], if write { V::K(0) } else { n }, code)
    }
}
