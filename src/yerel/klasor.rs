//! `standart/dosya`nın alt katmanı: klasör okuma, bilgi, oluşturma, silme, taşıma (öneri 010). Davranış sanal makineninkidir
//! (`kutuphane/klasor.rs`). Yardımcılar `dosya.rs`teki gibi 0 ya da hata kodu döndürür.

use super::ara::{Bin, Bit, Lower, Op, V};
use super::deger::{Loc, Rt};
use super::dosya::{BAD_PATH, ROOM};
use super::sistem::{HERE, STAT_WORDS, Sys};
use super::x86::Cc;

/// O_CLOEXEC | O_PATH: okuma izni istemeden tutar.
const FOR_PATH: i64 = 0x80000 | 0x200000;
const NO_FOLLOW: i64 = 0x100;
const REMOVE_DIR: i64 = 0x200;
const NO_REPLACE: i64 = 1;

const NOT_FOUND: i64 = 2;
const NOT_A_DIRECTORY: i64 = 20;
const IS_A_DIRECTORY: i64 = 21;
const LINK_LOOP: i64 = 40;
/// `linux_dirent64`: kaydın boyu 16., türü 18., adı 19. bayttadır.
const REC_LEN: i32 = 16;
const REC_KIND: i32 = 18;
const REC_NAME: i64 = 19;
const DIR: i64 = 4;

impl Lower<'_> {
    /// Kod ile döner.
    fn give(&mut self, code: V) {
        self.put(Op::Ret(code, V::K(0)));
    }

    /// Sistem çağrısının sonucunu hata koduna çevirip döner.
    fn give_sys(&mut self, n: Sys, args: Vec<V>) {
        let (code, end) = (self.tmp(), self.label());
        self.sys_ok(n, args, code, end);
        self.put(Op::Mov(code, V::K(0)));
        self.put(Op::Label(end));
        self.give(V::R(code));
    }

    /// O_CLOEXEC | O_DIRECTORY
    fn for_list(&self) -> i64 {
        0x80000 | self.target.directory()
    }

    fn give_bad_path(&mut self, l: u32) {
        self.put(Op::Label(l));
        self.give(V::K(BAD_PATH));
    }

    pub fn make_dir_body(&mut self, s: V) {
        let bad = self.label();
        let p = self.path(s, bad);
        self.give_sys(Sys::Mkdirat, vec![V::K(HERE), p, V::K(0o777)]);
        self.give_bad_path(bad);
    }

    pub fn remove_body(&mut self, s: V, dir: V) {
        let (bad, file) = (self.label(), self.label());
        let p = self.path(s, bad);
        self.put(Op::Br(Cc::E, dir, V::K(0), file));
        self.give_sys(Sys::Unlinkat, vec![V::K(HERE), p, V::K(REMOVE_DIR)]);
        self.put(Op::Label(file));
        self.give_sys(Sys::Unlinkat, vec![V::K(HERE), p, V::K(0)]);
        self.give_bad_path(bad);
    }

    pub fn rename_body(&mut self, old: V, new: V, replace: V) {
        let bad = self.label();
        let (a, b) = (self.path(old, bad), self.path(new, bad));
        // `replace` 0 ya da 1: denetim, üzerine yazılmayacaksa istenir.
        let flags = self.bit(Bit::Xor, replace, V::K(NO_REPLACE));
        self.give_sys(Sys::Renameat2, vec![V::K(HERE), a, V::K(HERE), b, flags]);
        self.give_bad_path(bad);
    }

    /// (tampon, 0) ya da (1, hata kodu): tür, boy, saniye, nanosaniye.
    pub fn path_info_body(&mut self, s: V, follow: V) {
        let (code, none, bad, link, got) = (self.tmp(), self.label(), self.label(), self.label(), self.label());
        let p = self.path(s, bad);
        let st = self.scratch(STAT_WORDS);
        let st = self.addr(st);
        self.put(Op::Br(Cc::E, follow, V::K(0), link));
        self.sys_ok(Sys::Fstatat, vec![V::K(HERE), p, st, V::K(0)], code, none);
        self.put(Op::Jmp(got));
        self.put(Op::Label(link));
        self.sys_ok(Sys::Fstatat, vec![V::K(HERE), p, st, V::K(NO_FOLLOW)], code, none);
        self.put(Op::Label(got));
        let q = self.rt(Rt::Alloc, vec![V::K(32)]);
        let kind = self.mode_kind(st);
        self.put(Op::Store(q, 0, kind));
        for (i, from) in [48, 88, 96].into_iter().enumerate() {
            let x = self.load(Loc::Mem(st, from));
            self.put(Op::Store(q, 8 * (i as i32 + 1), x));
        }
        self.put(Op::Ret(q, V::K(0)));
        self.put(Op::Label(bad));
        self.put(Op::Mov(code, V::K(BAD_PATH)));
        self.put(Op::Label(none));
        self.put(Op::Ret(V::K(1), V::R(code)));
    }

    /// `struct stat`taki türün klasör kaydındaki numarası.
    pub fn mode_kind(&mut self, st: V) -> V {
        let mode = self.load(Loc::Mem(st, self.target.stat_mode()));
        let k = self.bit(Bit::Shr, mode, V::K(12));
        let k = self.bit(Bit::And, k, V::K(15));
        // Aygıt, boru ve yuva: tek numara (makinedeki gibi).
        let (d, end) = (self.tmp(), self.label());
        self.put(Op::Mov(d, k));
        for known in [DIR, 8, 10] {
            self.put(Op::Br(Cc::E, V::R(d), V::K(known), end));
        }
        self.put(Op::Mov(d, V::K(1)));
        self.put(Op::Label(end));
        V::R(d)
    }

    /// Klasördeki her kayıt için `each(kayıt, tür, sonraki)`; "." ve ".." atlanır. `sonraki` etiketine atlamak kaydı bitirir.
    fn each_dir_entry(
        &mut self,
        fd: V,
        buf: V,
        code: u32,
        bad: u32,
        before: impl FnOnce(&mut Self),
        each: impl FnOnce(&mut Self, V, V, u32),
    ) {
        let (more, top, next, done) = (self.label(), self.label(), self.label(), self.label());
        self.put(Op::Label(more));
        before(self);
        let got = self.sys_ok(Sys::Getdents, vec![fd, buf, V::K(ROOM)], code, bad);
        self.put(Op::Br(Cc::E, got, V::K(0), done));
        let (p, end) = (self.tmp(), self.calc(Bin::Add, buf, got));
        self.put(Op::Mov(p, buf));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(p), end, more));
        let (c, real) = (self.tmp(), self.label());
        let at = REC_NAME as i32;
        self.put(Op::LoadB(c, V::R(p), at));
        self.put(Op::Br(Cc::Ne, V::R(c), V::K(b'.' as i64), real));
        self.put(Op::LoadB(c, V::R(p), at + 1));
        self.put(Op::Br(Cc::E, V::R(c), V::K(0), next));
        self.put(Op::Br(Cc::Ne, V::R(c), V::K(b'.' as i64), real));
        self.put(Op::LoadB(c, V::R(p), at + 2));
        self.put(Op::Br(Cc::E, V::R(c), V::K(0), next));
        self.put(Op::Label(real));
        let kind = self.tmp();
        self.put(Op::LoadB(kind, V::R(p), REC_KIND));
        each(self, V::R(p), V::R(kind), next);
        self.put(Op::Label(next));
        let (lo, hi) = (self.tmp(), self.tmp());
        self.put(Op::LoadB(lo, V::R(p), REC_LEN));
        self.put(Op::LoadB(hi, V::R(p), REC_LEN + 1));
        let hi = self.bit(Bit::Shl, V::R(hi), V::K(8));
        self.step(p, V::R(lo));
        self.step(p, hi);
        self.put(Op::Jmp(top));
        self.put(Op::Label(done));
    }

    /// (tampon, bayt sayısı) ya da (1, hata kodu). Kayıt: tür baytı, ad, 0.
    pub fn read_dir_body(&mut self, s: V) {
        let (code, none, bad, close) = (self.tmp(), self.label(), self.label(), self.label());
        let p = self.path(s, bad);
        let fd = self.open_ok(p, V::K(self.for_list()), V::K(0), code, none);
        let (buf, out, cap, n) = (self.tmp(), self.tmp(), self.tmp(), self.tmp());
        self.put(Op::Mmap(buf, V::K(ROOM)));
        self.put(Op::Mmap(out, V::K(ROOM)));
        self.put(Op::Mov(cap, V::K(ROOM)));
        self.put(Op::Mov(n, V::K(0)));
        let st = self.scratch(STAT_WORDS);
        let st = self.addr(st);
        // Bizim kaydımız sistemdekinden kısadır: bir okumalık yer yeter.
        let grow = |g: &mut Self| {
            let (free, room) = (g.calc(Bin::Sub, V::R(cap), V::R(n)), g.label());
            g.put(Op::Br(Cc::Ge, free, V::K(ROOM), room));
            let twice = g.calc(Bin::Add, V::R(cap), V::R(cap));
            g.put(Op::Mremap(out, V::R(out), V::R(cap), twice));
            g.put(Op::Mov(cap, twice));
            g.put(Op::Label(room));
        };
        self.each_dir_entry(fd, V::R(buf), code, close, grow, |g, rec, kind, next| {
            let name = g.calc(Bin::Add, rec, V::K(REC_NAME));
            // Türü her dosya sistemi yazmaz; soketler ve aygıtlar tek numaradır.
            let (k, known, ask) = (g.tmp(), g.label(), g.label());
            g.put(Op::Mov(k, kind));
            for x in [DIR, 8, 10] {
                g.put(Op::Br(Cc::E, kind, V::K(x), known));
            }
            // Windows türü hep yazar; başka tür de yoktur.
            if !g.windows {
                g.put(Op::Br(Cc::E, kind, V::K(0), ask));
                g.put(Op::Mov(k, V::K(1)));
                g.put(Op::Jmp(known));
                g.put(Op::Label(ask));
                let (r, there) = (g.sys(Sys::Fstatat, vec![fd, name, st, V::K(NO_FOLLOW)]), g.label());
                g.put(Op::Br(Cc::E, r, V::K(0), there));
                // Arada silinmiş girdi artık yoktur; başka hata sessizce atlanmaz.
                g.put(Op::Br(Cc::E, r, V::K(-NOT_FOUND), next));
                g.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
                g.put(Op::Jmp(close));
                g.put(Op::Label(there));
                let asked = g.mode_kind(st);
                g.put(Op::Mov(k, asked));
            }
            g.put(Op::Label(known));
            let (q, from, c, copy) = (g.tmp(), g.tmp(), g.tmp(), g.label());
            g.put(Op::Wrap(Bin::Add, q, V::R(out), V::R(n)));
            g.put(Op::StoreB(V::R(q), 0, V::R(k)));
            g.put(Op::Mov(from, name));
            g.put(Op::Label(copy));
            g.step(q, V::K(1));
            g.put(Op::LoadB(c, V::R(from), 0));
            g.put(Op::StoreB(V::R(q), 0, V::R(c)));
            g.step(from, V::K(1));
            g.put(Op::Br(Cc::Ne, V::R(c), V::K(0), copy));
            let used = g.calc(Bin::Sub, V::R(q), V::R(out));
            g.put(Op::Wrap(Bin::Add, n, used, V::K(1)));
        });
        self.sys(Sys::Close, vec![fd]);
        let (r, empty) = (self.tmp(), self.label());
        self.put(Op::Mov(r, V::K(0)));
        self.put(Op::Br(Cc::E, V::R(n), V::K(0), empty));
        let q = self.rt(Rt::Alloc, vec![V::R(n)]);
        self.put(Op::Mov(r, q));
        self.put(Op::MoveBytes(q, V::R(out), V::R(n)));
        self.put(Op::Label(empty));
        self.put(Op::Munmap(V::R(buf), V::K(ROOM)));
        self.put(Op::Munmap(V::R(out), V::R(cap)));
        self.put(Op::Ret(V::R(r), V::R(n)));
        self.put(Op::Label(close));
        self.sys(Sys::Close, vec![fd]);
        self.put(Op::Munmap(V::R(buf), V::K(ROOM)));
        self.put(Op::Munmap(V::R(out), V::R(cap)));
        self.put(Op::Jmp(none));
        self.put(Op::Label(bad));
        self.put(Op::Mov(code, V::K(BAD_PATH)));
        self.put(Op::Label(none));
        self.put(Op::Ret(V::K(1), V::R(code)));
    }

    /// Üst klasör ve ad. Üst klasör açık tutulur: yol, silinen ağacın içindeki bir bağlantıdan geçse de son adım doğru klasörü siler.
    pub fn remove_tree_body(&mut self, dir: V, name: V) {
        let (bad, code, none, some) = (self.label(), self.tmp(), self.label(), self.label());
        let (d, p) = (self.path(dir, bad), self.path(name, bad));
        let fd = self.tmp();
        self.put(Op::Mov(fd, V::K(HERE)));
        let (len, at) = (self.load(Loc::Mem(dir, 0)), self.tmp());
        self.put(Op::Mov(at, d));
        // Üst klasör yazılmamışsa çalışılan klasördür. Windows'ta o da açılır: ad açık klasöre göre verilince sondaki nokta ve boşluk
        // atılmaz, listede görünen her ad silinir.
        if self.windows {
            let (given, dot, k) = (self.label(), self.tmp(), self.str("."));
            self.put(Op::Br(Cc::Ne, len, V::K(0), given));
            self.put(Op::Str(dot, k));
            self.put(Op::Wrap(Bin::Add, at, V::R(dot), V::K(8)));
            self.put(Op::Label(given));
        } else {
            self.put(Op::Br(Cc::E, len, V::K(0), some));
        }
        let got = self.open_ok(V::R(at), V::K(self.target.directory() | FOR_PATH), V::K(0), code, none);
        self.put(Op::Mov(fd, got));
        self.put(Op::Label(some));
        let r = self.rt(Rt::RemoveAt, vec![V::R(fd), p, V::K(1)]);
        self.put(Op::Mov(code, r));
        if !self.windows {
            self.put(Op::Br(Cc::E, len, V::K(0), none));
        }
        self.sys(Sys::Close, vec![V::R(fd)]);
        self.put(Op::Label(none));
        self.give(V::R(code));
        self.give_bad_path(bad);
    }

    /// Açık klasör `parent`taki `name`i içindekilerle siler. Her klasör bağlantı izlenmeden açılır ve içine açılmış hâlinden inilir: araya giren
    /// biri klasörü bağlantıyla değiştirirse yalnız bağlantı silinir (CVE-2022-21658). `top`: yolun kendisi klasör değilse hatadır.
    pub fn remove_at_body(&mut self, parent: V, name: V, top: V) {
        let (code, opened, gone, plain, close, fail) = (self.tmp(), self.label(), self.label(), self.label(), self.label(), self.label());
        let fd = self.sys(Sys::Openat, vec![parent, name, V::K(self.for_list() | self.target.no_follow()), V::K(0)]);
        self.put(Op::Br(Cc::Ge, fd, V::K(0), opened));
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), fd));
        self.put(Op::Br(Cc::Ne, top, V::K(0), fail));
        self.put(Op::Br(Cc::E, V::R(code), V::K(NOT_FOUND), gone));
        self.put(Op::Br(Cc::E, V::R(code), V::K(NOT_A_DIRECTORY), plain));
        self.put(Op::Br(Cc::Ne, V::R(code), V::K(LINK_LOOP), fail));
        self.put(Op::Label(plain));
        self.sys_ok(Sys::Unlinkat, vec![parent, name, V::K(0)], code, fail);
        self.put(Op::Label(gone));
        self.give(V::K(0));

        self.put(Op::Label(opened));
        let buf = self.tmp();
        self.put(Op::Mmap(buf, V::K(ROOM)));
        self.each_dir_entry(
            fd,
            V::R(buf),
            code,
            close,
            |_| {},
            |g, rec, kind, next| {
                let name = g.calc(Bin::Add, rec, V::K(REC_NAME));
                let inner = g.label();
                g.put(Op::Br(Cc::E, kind, V::K(DIR), inner));
                // Tür bilinmiyorsa da önce dosya gibi silinir; klasörse sistem söyler.
                let r = g.sys(Sys::Unlinkat, vec![fd, name, V::K(0)]);
                g.put(Op::Br(Cc::E, r, V::K(0), next));
                g.put(Op::Br(Cc::E, r, V::K(-NOT_FOUND), next));
                g.put(Op::Br(Cc::E, r, V::K(-IS_A_DIRECTORY), inner));
                g.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
                g.put(Op::Jmp(close));
                g.put(Op::Label(inner));
                let r = g.rt(Rt::RemoveAt, vec![fd, name, V::K(0)]);
                g.put(Op::Mov(code, r));
                g.put(Op::Br(Cc::Ne, V::R(code), V::K(0), close));
            },
        );
        self.put(Op::Mov(code, V::K(0)));
        self.put(Op::Label(close));
        self.sys(Sys::Close, vec![fd]);
        self.put(Op::Munmap(V::R(buf), V::K(ROOM)));
        self.put(Op::Br(Cc::Ne, V::R(code), V::K(0), fail));
        self.give_sys(Sys::Unlinkat, vec![parent, name, V::K(REMOVE_DIR)]);
        self.put(Op::Label(fail));
        self.give(V::R(code));
    }
}
