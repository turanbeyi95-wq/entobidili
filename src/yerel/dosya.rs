//! Dosya okuma ve yazma, komut satırı argümanları. Davranış sanal makineninkidir (`uygulama.rs`, `atomic_write`).
//!
//! Yardımcılar 0 ya da hata kodu döndürür: işletim sisteminin kodu, ya da aşağıdaki kendi kodlarımız. Metnin sonundaki sıfır sözcük
//! yolu doğrudan işletim sistemine verilebilir yapar; içinde sıfır bayt olan yol baştan geri çevrilir.

use super::ara::{Bin, Bit, Lower, Op, Piece, V};
use super::deger::{ARGS, Dest, Loc, Rt};
use super::sistem::{HERE, STAT_WORDS, Sys};
use super::x86::Cc;
use crate::hata::{io_hata, linux_hata, linux_kind};
use crate::kutuphane::imzalar::Native;
use crate::kutuphane::uygulama::ARGUMAN_UTF8;
use crate::tip::*;
use std::io::ErrorKind;

/// Dosya geçerli UTF-8 değil; yol ya da ad kullanılamaz.
const NOT_TEXT: i64 = 1000;
pub const BAD_PATH: i64 = 1001;
/// `dosyaEşle`: dosya `konum + boy`dan kısa.
const TOO_SHORT: i64 = 1002;
/// Linux'un bilinen en büyük hata kodu.
const MAX_ERRNO: i32 = 133;
pub const ROOM: i64 = 1 << 16;

/// Açma kipleri; hepsinde O_CLOEXEC.
const FOR_READ: i64 = 0x80000;
const FOR_UPDATE: i64 = 0x80000 | 0x2;
const FOR_WRITE: i64 = 0x80000 | 0x1 | 0x40 | 0x200;
const FOR_APPEND: i64 = 0x80000 | 0x1 | 0x40 | 0x400;

impl Lower<'_> {
    /// Hata verebilen dosya yerleşiği: sonuç `d`ye, `DosyaHatası` hata bölgesine ve `bad`e.
    pub fn file_call(&mut self, n: Native, args: &[E], e: &E, d: Dest, bad: u32) {
        let (Dest::Split(v, room, Some(err)), Ty::Enum(r)) = (d, &e.ty) else { unreachable!("iç hata: dosya sonucu") };
        let (path, value, code) = if n == Native::DosyaOku {
            let path = self.expr(&args[0]);
            let (text, code) = self.rt2(Rt::ReadFile, vec![path]);
            (path, text, code)
        } else if matches!(n, Native::DosyaBaytOku | Native::KlasorOku | Native::DosyaBilgisi) {
            let (path, p, n) = if n == Native::DosyaBilgisi {
                let (path, follow) = self.two(args);
                let (p, code) = self.rt2(Rt::PathInfo, vec![path, follow]);
                // Başarıda uzunluk: dört sayı.
                let (len, bad) = (self.tmp(), self.label());
                self.put(Op::Mov(len, code));
                self.put(Op::Br(Cc::E, p, V::K(1), bad));
                self.put(Op::Mov(len, V::K(4)));
                self.put(Op::Label(bad));
                (path, p, V::R(len))
            } else {
                let path = self.expr(&args[0]);
                let (p, n) = self.rt2(if n == Native::KlasorOku { Rt::ReadDir } else { Rt::ReadBytes }, vec![path]);
                (path, p, n)
            };
            // Hatada ilk değer 1, ikincisi hata kodudur.
            let (code, ok) = (self.tmp(), self.label());
            self.put(Op::Mov(code, n));
            self.put(Op::Br(Cc::E, p, V::K(1), ok));
            self.put(Op::Mov(code, V::K(0)));
            let l = room.expect("iç hata: dizi sonucunun yeri yok");
            [p, n, n].into_iter().enumerate().for_each(|(i, x)| self.store(l.at(i as u32), x));
            self.put(Op::Label(ok));
            (path, V::K(0), V::R(code))
        } else if n == Native::DosyaEsle {
            let path = self.operand(&args[0], &[&args[1], &args[2]]);
            let (at, len, line) = (self.operand(&args[1], &[&args[2]]), self.expr(&args[2]), self.line(e.span));
            let texts = ["dosyaEşle: konum eksi olamaz: ", "dosyaEşle: boy sıfırdan büyük olmalı: "].map(|t| Piece::Lit(self.str(t)));
            self.put(Op::PanicIf(Cc::Lt, at, V::K(0), vec![texts[0], Piece::Int(at)], line));
            self.put(Op::PanicIf(Cc::Le, len, V::K(0), vec![texts[1], Piece::Int(len)], line));
            let (p, code) = self.rt2(Rt::MapFile, vec![path, at, len]);
            (path, p, code)
        } else if n == Native::DosyaAc {
            let (path, mode) = self.two(args);
            let (fd, code) = self.rt2(Rt::OpenFile, vec![path, mode]);
            (path, fd, code)
        } else if matches!(n, Native::DosyaParcaOku | Native::DosyaParcaYaz) {
            self.file_chunk(n == Native::DosyaParcaYaz, args)
        } else if n == Native::DosyaIsi {
            let xs: Vec<V> = args.iter().map(|a| self.expr(a)).collect();
            let (r, code) = self.rt2(Rt::FileAct, xs[1..].to_vec());
            (xs[0], r, code)
        } else if n == Native::KlasorAc {
            let path = self.expr(&args[0]);
            (path, V::K(0), self.rt(Rt::MakeDir, vec![path]))
        } else if n == Native::AgacSil {
            let path = self.operand(&args[0], &[&args[1], &args[2]]);
            let (dir, name) = (self.operand(&args[1], &[&args[2]]), self.expr(&args[2]));
            (path, V::K(0), self.rt(Rt::RemoveTree, vec![dir, name]))
        } else if n == Native::YolSil {
            let (path, dir) = self.two(args);
            (path, V::K(0), self.rt(Rt::RemovePath, vec![path, dir]))
        } else if n == Native::YolTasi {
            let old = self.operand(&args[0], &[&args[1], &args[2]]);
            let (new, replace) = (self.operand(&args[1], &[&args[2]]), self.expr(&args[2]));
            (old, V::K(0), self.rt(Rt::RenamePath, vec![old, new, replace]))
        } else if n == Native::DosyaBaytYaz {
            let path = self.operand(&args[0], &[&args[1]]);
            let l = self.read(&args[1]);
            let (p, n) = (self.load(l), self.load(l.at(1)));
            (path, V::K(0), self.rt(Rt::WriteBytes, vec![path, p, n]))
        } else {
            let (path, data) = self.two(args);
            let k = if n == Native::DosyaYazGuvenli { Rt::ReplaceFile } else { Rt::WriteFile(n == Native::DosyaEkle) };
            (path, V::K(0), self.rt(k, vec![path, data]))
        };
        let ok = self.label();
        self.put(Op::Br(Cc::E, code, V::K(0), ok));
        let at = self.addr(err);
        self.rt(Rt::FileError, vec![at, path, code]);
        self.start_trace(&self.c.enums[*r as usize].variants[1].fields[0].1, err, e.span);
        self.put(Op::Jmp(bad));
        self.put(Op::Label(ok));
        self.put(Op::Mov(v, value));
    }

    /// `DosyaHatası` değerini boş bölgeye kurar.
    pub fn file_error_body(&mut self, at: V, path: V, code: V) {
        let (l, end) = (Loc::Mem(at, 0), self.label());
        let p = self.tmp();
        self.put(Op::Mov(p, path));
        self.copy(&Ty::Str, l.at(1), Loc::Frame(p));
        for (kind, tag) in [(ErrorKind::NotFound, 0), (ErrorKind::PermissionDenied, 1), (ErrorKind::AlreadyExists, 3)] {
            self.store(l, V::K(tag));
            for n in (1..=MAX_ERRNO).filter(|n| linux_kind(*n) == kind) {
                self.put(Op::Br(Cc::E, code, V::K(n as i64), end));
            }
        }
        self.store(l, V::K(2));
        let t = self.rt(Rt::ErrorText, vec![code]);
        self.store(l.at(2), t);
        self.put(Op::Label(end));
    }

    /// Hata kodunun metni (`io_hata`).
    pub fn error_text_body(&mut self, code: V) {
        let known = (1..=MAX_ERRNO).map(|n| (n as i64, linux_hata(n))).filter(|(n, s)| !s.contains(&n.to_string()));
        let own = [(NOT_TEXT, ErrorKind::InvalidData), (BAD_PATH, ErrorKind::InvalidInput)].map(|(n, k)| (n, io_hata(&k.into())));
        let short = [(TOO_SHORT, "dosya istenen aralıktan kısa".to_string())];
        for (n, s) in known.chain(own).chain(short) {
            let (next, d, k) = (self.label(), self.tmp(), self.str(&s));
            self.put(Op::Br(Cc::Ne, code, V::K(n), next));
            self.put(Op::Str(d, k));
            self.put(Op::Ret(V::R(d), V::K(0)));
            self.put(Op::Label(next));
        }
        // Metni olmayan kodlar: ileti kodun kendisini taşır.
        let sample = linux_hata(MAX_ERRNO);
        let (head, tail) = sample.split_once(&MAX_ERRNO.to_string()).expect("iç hata: kodlu ileti değil");
        let (head, tail) = (self.str(head), self.str(tail));
        let code = if self.windows { self.calc(Bin::Sub, code, V::K(super::windows_dosya::RAW)) } else { code };
        let s = self.append(V::K(0), &[Piece::Lit(head), Piece::Int(code), Piece::Lit(tail)]);
        self.put(Op::Ret(s, V::K(0)));
    }

    /// Yolda klasörleri ayıran baytlar.
    fn separators(&self) -> &'static [i64] {
        if self.windows { &[b'/' as i64, b'\\' as i64] } else { &[b'/' as i64] }
    }

    /// Yolun ilk baytı; içinde sıfır bayt varsa `bad`.
    pub fn path(&mut self, s: V, bad: u32) -> V {
        let ((p, end), top, ok) = (self.span(s), self.label(), self.label());
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(p), end, ok));
        let c = self.byte(V::R(p));
        self.put(Op::Br(Cc::E, c, V::K(0), bad));
        self.step(p, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(ok));
        self.calc(Bin::Add, s, V::K(8))
    }

    pub fn sys(&mut self, n: Sys, args: Vec<V>) -> V {
        let d = self.tmp();
        self.put(Op::Syscall(d, n, args));
        V::R(d)
    }

    /// Dosyayı açar; başarısızsa hata kodu `code`a ve `bad`e.
    pub fn open_ok(&mut self, path: V, flags: V, perm: V, code: u32, bad: u32) -> V {
        self.sys_ok(Sys::Openat, vec![V::K(HERE), path, flags, perm], code, bad)
    }

    /// Sistem çağrısı; başarısızsa hata kodu `code`a ve `bad`e.
    pub fn sys_ok(&mut self, n: Sys, args: Vec<V>, code: u32, bad: u32) -> V {
        let (r, ok) = (self.sys(n, args), self.label());
        self.put(Op::Br(Cc::Ge, r, V::K(0), ok));
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
        self.put(Op::Jmp(bad));
        self.put(Op::Label(ok));
        r
    }

    /// `b.metneÇevir()`: geçersiz UTF-8'de `MetinHatası.GeçersizBayt(sıra)`.
    pub fn decode_call(&mut self, args: &[E], e: &E, d: Dest, bad: u32) {
        let (Dest::Split(v, None, Some(err)), Ty::Enum(r)) = (d, &e.ty) else { unreachable!("iç hata: metin sonucu") };
        let l = self.read(&args[0]);
        let (p, n, fine) = (self.load(l), self.load(l.at(1)), self.label());
        let end = self.calc(Bin::Add, p, n);
        let (ok, at) = self.rt2(Rt::Utf8, vec![p, end]);
        self.put(Op::Br(Cc::Ne, ok, V::K(0), fine));
        let at = self.calc(Bin::Sub, at, p);
        self.store(err, V::K(0));
        self.store(err.at(1), at);
        self.start_trace(&self.c.enums[*r as usize].variants[1].fields[0].1, err, e.span);
        self.put(Op::Jmp(bad));
        self.put(Op::Label(fine));
        let t = self.rt(Rt::Sub, vec![p, n]);
        self.put(Op::Mov(v, t));
    }

    /// `m.baytlar()`: tampon ve uzunluk.
    pub fn text_bytes_body(&mut self, s: V) {
        let (n, some) = (self.load(Loc::Mem(s, 0)), self.label());
        self.put(Op::Br(Cc::Ne, n, V::K(0), some));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(some));
        let p = self.rt(Rt::Alloc, vec![n]);
        let from = self.calc(Bin::Add, s, V::K(8));
        self.put(Op::MoveBytes(p, from, n));
        self.put(Op::Ret(p, n));
    }

    /// Metin: (metin, hata kodu). Bayt (`raw`): (tampon, uzunluk) ya da (1, hata kodu).
    pub fn read_file_body(&mut self, raw: bool, s: V) {
        let (code, none, bad_path) = (self.tmp(), self.label(), self.label());
        let p = self.path(s, bad_path);
        let fd = self.open_ok(p, V::K(FOR_READ), V::K(0), code, none);
        // Son sekiz bayt doldurulmaz: sözcük sözcük okuma tamponun dışına çıkmaz.
        let (buf, cap, n) = (self.tmp(), self.tmp(), self.tmp());
        self.put(Op::Mmap(buf, V::K(ROOM)));
        self.put(Op::Mov(cap, V::K(ROOM)));
        self.put(Op::Mov(n, V::K(0)));
        let (top, room, done, close) = (self.label(), self.label(), self.label(), self.label());
        self.put(Op::Label(top));
        let free = self.calc(Bin::Sub, V::R(cap), V::R(n));
        self.put(Op::Br(Cc::Gt, free, V::K(8), room));
        let twice = self.calc(Bin::Add, V::R(cap), V::R(cap));
        self.put(Op::Mremap(buf, V::R(buf), V::R(cap), twice));
        self.put(Op::Mov(cap, twice));
        self.put(Op::Label(room));
        let (to, free) = (self.calc(Bin::Add, V::R(buf), V::R(n)), self.calc(Bin::Sub, V::R(cap), V::R(n)));
        let free = self.calc(Bin::Sub, free, V::K(8));
        let got = self.sys_ok(Sys::Read, vec![fd, to, free], code, close);
        self.put(Op::Br(Cc::E, got, V::K(0), done));
        self.step(n, got);
        self.put(Op::Jmp(top));
        self.put(Op::Label(done));
        self.put(Op::Mov(code, V::K(NOT_TEXT)));
        let t = if raw {
            let (p, empty) = (self.tmp(), self.label());
            self.put(Op::Mov(p, V::K(0)));
            self.put(Op::Br(Cc::E, V::R(n), V::K(0), empty));
            let q = self.rt(Rt::Alloc, vec![V::R(n)]);
            self.put(Op::Mov(p, q));
            self.put(Op::MoveBytes(q, V::R(buf), V::R(n)));
            self.put(Op::Label(empty));
            V::R(p)
        } else {
            let end = self.calc(Bin::Add, V::R(buf), V::R(n));
            let ok = self.rt(Rt::Utf8, vec![V::R(buf), end]);
            self.put(Op::Br(Cc::E, ok, V::K(0), close));
            self.rt(Rt::Sub, vec![V::R(buf), V::R(n)])
        };
        self.sys(Sys::Close, vec![fd]);
        self.put(Op::Munmap(V::R(buf), V::R(cap)));
        self.put(Op::Ret(t, if raw { V::R(n) } else { V::K(0) }));
        self.put(Op::Label(close));
        self.sys(Sys::Close, vec![fd]);
        self.put(Op::Munmap(V::R(buf), V::R(cap)));
        self.put(Op::Jmp(none));
        self.put(Op::Label(bad_path));
        self.put(Op::Mov(code, V::K(BAD_PATH)));
        self.put(Op::Label(none));
        self.put(Op::Ret(V::K(raw as i64), V::R(code)));
    }

    /// `dosyaEşle`: (adres, 0) ya da (0, hata kodu). Eşleme program bitene kadar durur (öneri 009, §7.5).
    pub fn map_file_body(&mut self, s: V, at: V, len: V) {
        let (code, none, bad_path, close, fits) = (self.tmp(), self.label(), self.label(), self.label(), self.label());
        let p = self.path(s, bad_path);
        let fd = self.open_ok(p, V::K(FOR_UPDATE), V::K(0), code, none);
        let st = self.scratch(STAT_WORDS);
        let st = self.addr(st);
        self.sys_ok(Sys::Fstat, vec![fd, st], code, close);
        // Boy yalnız olağan dosyada anlamlıdır; aygıt dosyasında aralığı sürücü denetler.
        let mode = self.load(Loc::Mem(st, self.target.stat_mode()));
        let kind = self.bit(Bit::And, mode, V::K(0o170000));
        self.put(Op::Br(Cc::Ne, kind, V::K(0o100000), fits));
        let size = self.load(Loc::Mem(st, 48));
        self.put(Op::Mov(code, V::K(TOO_SHORT)));
        let room = self.calc(Bin::Sub, size, at);
        self.put(Op::Br(Cc::Gt, len, room, close));
        self.put(Op::Label(fits));
        // İşletim sistemi sayfa başından eşler (Windows 64 KB'ın katından: "allocation granularity").
        let rest = self.bit(Bit::And, at, V::K(if self.windows { 0xffff } else { 4095 }));
        let (from, whole) = (self.calc(Bin::Sub, at, rest), self.calc(Bin::Add, len, rest));
        let (rw, shared) = (V::K(3), V::K(1));
        let m = self.sys_ok(Sys::Mmap, vec![V::K(0), whole, rw, shared, fd, from], code, close);
        self.sys(Sys::Close, vec![fd]);
        let m = self.calc(Bin::Add, m, rest);
        self.put(Op::Ret(m, V::K(0)));
        self.put(Op::Label(close));
        self.sys(Sys::Close, vec![fd]);
        self.put(Op::Jmp(none));
        self.put(Op::Label(bad_path));
        self.put(Op::Mov(code, V::K(BAD_PATH)));
        self.put(Op::Label(none));
        self.put(Op::Ret(V::K(0), V::R(code)));
    }

    /// [p, end) baytlarının hepsini yazar.
    fn write_all(&mut self, fd: V, p: u32, end: V, code: u32, bad: u32) {
        let (top, done) = (self.label(), self.label());
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(p), end, done));
        let left = self.calc(Bin::Sub, end, V::R(p));
        let got = self.sys_ok(Sys::Write, vec![fd, V::R(p), left], code, bad);
        self.step(p, got);
        self.put(Op::Jmp(top));
        self.put(Op::Label(done));
    }

    pub fn write_file_body(&mut self, append: bool, s: V, data: V) {
        let (p, end) = self.span(data);
        self.write_span(append, s, p, end);
    }

    pub fn write_bytes_body(&mut self, s: V, from: V, n: V) {
        let (p, end) = (self.tmp(), self.calc(Bin::Add, from, n));
        self.put(Op::Mov(p, from));
        self.write_span(false, s, p, end);
    }

    fn write_span(&mut self, append: bool, s: V, from: u32, to: V) {
        let (code, end, close, bad_path) = (self.tmp(), self.label(), self.label(), self.label());
        let p = self.path(s, bad_path);
        let flags = if append { FOR_APPEND } else { FOR_WRITE };
        let fd = self.open_ok(p, V::K(flags), V::K(0o666), code, end);
        self.put(Op::Mov(code, V::K(0)));
        self.write_all(fd, from, to, code, close);
        self.put(Op::Label(close));
        self.sys(Sys::Close, vec![fd]);
        self.put(Op::Jmp(end));
        self.put(Op::Label(bad_path));
        self.put(Op::Mov(code, V::K(BAD_PATH)));
        self.put(Op::Label(end));
        self.put(Op::Ret(V::R(code), V::K(0)));
    }

    /// Yarım dosya bırakmadan yazma: aynı klasörde geçici dosya, diske kesinleştirme, yeniden adlandırma.
    pub fn replace_file_body(&mut self, s: V, data: V) {
        let (code, bad_path) = (self.tmp(), self.label());
        let first = self.path(s, bad_path);
        // Ad: sondaki "/" ve "/." atılınca son "/"den sonrası; "", "." ve ".." ad değildir.
        let len = self.load(Loc::Mem(s, 0));
        let (end, name) = (self.tmp(), self.tmp());
        self.put(Op::Wrap(Bin::Add, end, first, len));
        let (trim, cut, named, back, found) = (self.label(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Label(trim));
        self.put(Op::Br(Cc::E, V::R(end), first, bad_path));
        let (c, b) = (self.tmp(), self.tmp());
        self.put(Op::LoadB(c, V::R(end), -1));
        for sep in self.separators() {
            self.put(Op::Br(Cc::E, V::R(c), V::K(*sep), cut));
        }
        self.put(Op::Br(Cc::Ne, V::R(c), V::K(b'.' as i64), named));
        let one = self.calc(Bin::Sub, V::R(end), V::K(1));
        self.put(Op::Br(Cc::E, one, first, bad_path));
        self.put(Op::LoadB(b, V::R(end), -2));
        if self.windows {
            self.put(Op::Br(Cc::E, V::R(b), V::K(b'\\' as i64), cut));
        }
        self.put(Op::Br(Cc::Ne, V::R(b), V::K(b'/' as i64), named));
        self.put(Op::Label(cut));
        self.step(end, V::K(-1));
        self.put(Op::Jmp(trim));
        self.put(Op::Label(named));
        self.put(Op::Mov(name, V::R(end)));
        self.put(Op::Label(back));
        self.put(Op::Br(Cc::E, V::R(name), first, found));
        self.put(Op::LoadB(c, V::R(name), -1));
        for sep in self.separators() {
            self.put(Op::Br(Cc::E, V::R(c), V::K(*sep), found));
        }
        if self.windows {
            // `C:ad`: sürücünün çalışılan klasöründeki dosya.
            let (at, no) = (self.calc(Bin::Sub, V::R(name), first), self.label());
            self.put(Op::Br(Cc::Ne, at, V::K(2), no));
            self.put(Op::Br(Cc::E, V::R(c), V::K(b':' as i64), found));
            self.put(Op::Label(no));
        }
        self.step(name, V::K(-1));
        self.put(Op::Jmp(back));
        self.put(Op::Label(found));
        let (n, usable) = (self.calc(Bin::Sub, V::R(end), V::R(name)), self.label());
        if self.windows {
            self.put(Op::Br(Cc::E, n, V::K(0), bad_path)); // "C:"
        }
        self.put(Op::Br(Cc::Ne, n, V::K(2), usable));
        for i in 0..2 {
            self.put(Op::LoadB(c, V::R(name), i));
            self.put(Op::Br(Cc::Ne, V::R(c), V::K(b'.' as i64), usable));
        }
        self.put(Op::Jmp(bad_path));
        self.put(Op::Label(usable));

        let before = self.calc(Bin::Sub, V::R(name), first);
        let (dir, base) = (self.rt(Rt::Sub, vec![first, before]), self.rt(Rt::Sub, vec![V::R(name), n]));
        // Ana akışta süreç numarasının aynısı; aynı dosyaya aynı anda yazan görevlerin geçici dosyaları ayrıdır.
        let (dot, ext, pid) = (self.str("."), self.str(".gecici"), self.sys(Sys::Gettid, vec![]));
        let tmp =
            self.append(V::K(0), &[Piece::Str(dir), Piece::Lit(dot), Piece::Str(base), Piece::Lit(dot), Piece::Int(pid), Piece::Lit(ext)]);
        let at = self.calc(Bin::Add, tmp, V::K(8));
        let (undo, close, clean, plain) = (self.label(), self.label(), self.label(), self.label());
        let fd = self.open_ok(at, V::K(FOR_WRITE), V::K(0o666), code, undo);
        self.put(Op::Mov(code, V::K(0)));
        let (from, to) = self.span(data);
        self.write_all(fd, from, to, code, close);
        self.sys_ok(Sys::Fsync, vec![fd], code, close);
        self.put(Op::Label(close));
        self.sys(Sys::Close, vec![fd]);
        self.put(Op::Br(Cc::Ne, V::R(code), V::K(0), undo));
        // Eski dosyanın erişim izinleri korunur.
        let st = self.scratch(STAT_WORDS);
        let st_at = self.addr(st);
        let r = self.sys(Sys::Fstatat, vec![V::K(HERE), first, st_at, V::K(0)]);
        self.put(Op::Br(Cc::Ne, r, V::K(0), plain));
        let mode = self.load(Loc::Mem(st_at, self.target.stat_mode()));
        let mode = self.bit(Bit::And, mode, V::K(0o7777));
        self.sys_ok(Sys::Fchmodat, vec![V::K(HERE), at, mode], code, undo);
        self.put(Op::Label(plain));
        self.sys_ok(Sys::Renameat2, vec![V::K(HERE), at, V::K(HERE), first, V::K(0)], code, undo);
        // Yeniden adlandırmanın kendisi de kalıcı olsun (klasör girdisi).
        let (d, here) = (self.tmp(), self.label());
        self.put(Op::Mov(d, dir));
        self.put(Op::Br(Cc::Ne, before, V::K(0), here));
        self.put(Op::Str(d, dot));
        self.put(Op::Label(here));
        let d = self.calc(Bin::Add, V::R(d), V::K(8));
        let fd = self.sys(Sys::Openat, vec![V::K(HERE), d, V::K(FOR_READ), V::K(0)]);
        self.put(Op::Br(Cc::Lt, fd, V::K(0), clean));
        self.sys(Sys::Fsync, vec![fd]);
        self.sys(Sys::Close, vec![fd]);
        self.put(Op::Jmp(clean));
        self.put(Op::Label(undo));
        self.sys(Sys::Unlinkat, vec![V::K(HERE), at, V::K(0)]);
        self.put(Op::Label(clean));
        for t in [dir, base, tmp] {
            self.rt(Rt::DropText, vec![t]);
        }
        self.put(Op::Ret(V::R(code), V::K(0)));
        self.put(Op::Label(bad_path));
        self.put(Op::Ret(V::K(BAD_PATH), V::K(0)));
    }

    pub fn file_exists_body(&mut self, s: V) {
        let no = self.label();
        let p = self.path(s, no);
        let st = self.scratch(STAT_WORDS);
        let st = self.addr(st);
        let r = self.sys(Sys::Fstatat, vec![V::K(HERE), p, st, V::K(0)]);
        self.put(Op::Br(Cc::Ne, r, V::K(0), no));
        self.put(Op::Ret(V::K(1), V::K(0)));
        self.put(Op::Label(no));
    }

    /// `argümanlar()`: programın adı dışındaki argümanlar.
    pub fn args_into(&mut self, e: &E, dst: Loc) {
        let (p, n) = self.rt2(Rt::Args, vec![]);
        let (k, line) = (self.str(ARGUMAN_UTF8), self.line(e.span));
        self.put(Op::PanicIf(Cc::Lt, n, V::K(0), vec![Piece::Lit(k)], line));
        [p, n, n].into_iter().enumerate().for_each(|(i, v)| self.store(dst.at(i as u32), v));
    }

    /// (öğeler, sayısı); geçersiz UTF-8 varsa sayı -1. Başlangıç yığını: `[sayı][ad][argüman…]`.
    pub fn args_body(&mut self) {
        let h = self.tmp();
        self.put(Op::HeapAddr(h));
        let sp = if self.windows { self.rt(Rt::Win(super::windows::Shim::Args), vec![]) } else { self.load(Loc::Mem(V::R(h), 0).at(ARGS)) };
        let (argc, some) = (self.load(Loc::Mem(sp, 0)), self.label());
        self.put(Op::Br(Cc::Gt, argc, V::K(1), some));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(some));
        let n = self.calc(Bin::Sub, argc, V::K(1));
        let (a, at) = self.text_items(n);
        let (from, q, bad, top, len, got) = (self.tmp(), self.tmp(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Wrap(Bin::Add, from, sp, V::K(16)));
        self.put(Op::Label(top));
        let p = self.load(Loc::Mem(V::R(from), 0));
        self.put(Op::Mov(q, p));
        self.put(Op::Label(len));
        let c = self.byte(V::R(q));
        self.put(Op::Br(Cc::E, c, V::K(0), got));
        self.step(q, V::K(1));
        self.put(Op::Jmp(len));
        self.put(Op::Label(got));
        let ok = self.rt(Rt::Utf8, vec![p, V::R(q)]);
        self.put(Op::Br(Cc::E, ok, V::K(0), bad));
        let size = self.calc(Bin::Sub, V::R(q), p);
        self.push_item(at, p, size);
        self.step(from, V::K(8));
        let rest = self.load(Loc::Mem(V::R(from), 0));
        self.put(Op::Br(Cc::Ne, rest, V::K(0), top));
        self.put(Op::Ret(a, n));
        self.put(Op::Label(bad));
        self.put(Op::Ret(V::K(0), V::K(-1)));
    }
}
