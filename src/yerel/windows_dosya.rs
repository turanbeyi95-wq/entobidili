//! Windows programının dosya ve klasör çağrıları (öneri 045, adım 4).
//!
//! `dosya.rs`, `klasor.rs`, `acik_dosya.rs` olduğu gibi kalır; oradaki her Linux çağrısının yerine buradaki yordam geçer. Sözleşme aynıdır: 0 ve
//! üstü sonuç, eksi değer hata kodudur. Davranış ölçütü `entobi.exe`nin kendisidir (Rust'ın ölçünlü kütüphanesi): hangi Windows işlevi, hangi
//! paylaşım izniyle çağrılıyorsa burada da o çağrılır.
//!
//! Karşılığı olan hata Linux kodudur; olmayan, iletide görünsün diye `RAW + kod` olarak taşınır (`error_text_body`).

use super::ara::{Bin, Bit, Lower, Op, V};
use super::deger::{Loc, Rt};
use super::pe::Func;
use super::sistem::{HERE, STAT_WORDS, Target};
use super::windows::Shim;
use super::x86::Cc;
use crate::tip::Num;

/// Windows hata kodunun taşındığı aralığın başı.
pub const RAW: i64 = 10_000;

const NOT_FOUND: i64 = 2;
const BROKEN: i64 = 9;
const WOULD_BLOCK: i64 = 11;
const NOT_A_DIRECTORY: i64 = 20;
const IS_A_DIRECTORY: i64 = 21;
/// (Linux kodu, Windows kodları). Aynı ayrımı Rust'ın ölçünlü kütüphanesi de yapar; `hata.rs` yalnız bu türleri adlandırır.
const CODES: [(i64, &[i64]); 10] = [
    (NOT_FOUND, &[2, 3, 15, 53, 67]),
    (13, &[DENIED]),
    (17, &[80, 183]),
    (18, &[17]),
    (NOT_A_DIRECTORY, &[267]),
    (IS_A_DIRECTORY, &[336]),
    (28, &[39, 112]),
    (30, &[19]),
    (32, &[109, 232]),
    (39, &[145]),
];
const DENIED: i64 = 5;
const SHARING: i64 = 32;

const GENERIC_READ: i64 = 0x8000_0000;
const GENERIC_WRITE: i64 = 0x4000_0000;
/// FILE_GENERIC_WRITE'tan FILE_WRITE_DATA çıkınca her yazım dosyanın sonuna gider.
const APPEND: i64 = 0x12_0114;
const DELETE: i64 = 0x1_0000;
const SYNCHRONIZE: i64 = 0x10_0000;
const READ_ATTRIBUTES: i64 = 0x80;
const TRAVERSE: i64 = 0x20;
const LIST: i64 = 1;
/// Okuma, yazma, silme: açık dosyayı başkası da açabilir, adını değiştirebilir, silebilir (Linux'taki gibi).
const SHARE_ALL: i64 = 7;
const OPEN_EXISTING: i64 = 3;
/// Klasörü açar.
const BACKUP: i64 = 0x0200_0000;
/// Bağlantıyı izlemez, kendisini açar.
const REPARSE: i64 = 0x0020_0000;

const ATTR_DIR: i64 = 0x10;
const ATTR_NORMAL: i64 = 0x80;
const ATTR_LINKED: i64 = 0x400;
/// Salt okunur, gizli, sistem, arşiv, geçici: `struct stat`ın izin bitlerinin yerinde taşınır, kopyaya ve yenilenen dosyaya geçer.
const ATTR_KEPT: i64 = 0x127;
/// Başka yeri gösteren özel nokta (sembolik bağlantı, bağlantı noktası); ötekiler (sıkıştırma, bulut) olağan dosyadır.
const SURROGATE: i64 = 0x2000_0000;
/// `FILE_INFO_BY_HANDLE_CLASS`.
const INFO_BASIC: i64 = 0;
const INFO_DISPOSITION: i64 = 4;
const INFO_END_OF_FILE: i64 = 6;
const INFO_TAG: i64 = 9;
const INFO_DIRECTORY: i64 = 14;
const INFO_DISPOSITION_EX: i64 = 21;
const INFO_RENAME_EX: i64 = 22;
/// 1601 ile 1970 arası, 100 nanosaniye.
const EPOCH: i64 = 116_444_736_000_000_000;
/// Yolun sonundaki sıfırla birlikte bu boydan uzunu `\\?\` ister (klasör oluşturmanın sınırı; dosyanınki 260).
const LONG: i64 = 248;

/// `klasor.rs`in bayrakları.
const NO_FOLLOW: i64 = 0x100;

/// Windows hata kodunun Linux'taki karşılığı ya da `RAW` fazlası (`win_code_body`nin derleyicideki eşi).
#[cfg(windows)]
pub fn linux_code(code: i64) -> i64 {
    CODES.iter().find(|(_, all)| all.contains(&code)).map_or(RAW + code, |(linux, _)| *linux)
}

impl Lower<'_> {
    fn win_rt(&mut self, k: Shim, args: Vec<V>) -> V {
        self.rt(Rt::Win(k), args)
    }

    fn give_code(&mut self, code: i64) {
        self.put(Op::Ret(V::K(-code), V::K(0)));
    }

    /// Eksi Linux kodu.
    pub fn last_error(&mut self) -> V {
        let c = self.win32(Func::GetLastError, vec![]);
        self.win_rt(Shim::Code, vec![c])
    }

    pub fn win_code_body(&mut self, code: V) {
        for (linux, codes) in CODES {
            let (yes, next) = (self.label(), self.label());
            for c in codes {
                self.put(Op::Br(Cc::E, code, V::K(*c), yes));
            }
            self.put(Op::Jmp(next));
            self.put(Op::Label(yes));
            self.give_code(linux);
            self.put(Op::Label(next));
        }
        let r = self.calc(Bin::Sub, V::K(-RAW), code);
        self.put(Op::Ret(r, V::K(0)));
    }

    /// Sıfırla biten UTF-8'den UTF-16'ya (kaynak, hedef): birim sayısı; sonuna sıfır konur. Kaynak doğru biçimlidir; eşsiz vekil birim üç
    /// baytla yazılmıştır (`win_utf8_body`) ve kendisi olarak geri gelir.
    pub fn win_utf16_body(&mut self, from: V, to: V) {
        let (p, m, c, cp, w) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp());
        let (top, end, emit) = (self.label(), self.label(), self.label());
        self.put(Op::Mov(p, from));
        self.put(Op::Mov(m, V::K(0)));
        self.put(Op::Label(top));
        self.put(Op::LoadB(c, V::R(p), 0));
        self.put(Op::Br(Cc::E, V::R(c), V::K(0), end));
        for (below, rest, mask) in [(0x80, 0, 0x7f), (0xe0, 1, 0x1f), (0xf0, 2, 0x0f), (0x100, 3, 0x07)] {
            let other = self.label();
            self.put(Op::Br(Cc::Ge, V::R(c), V::K(below), other));
            self.put(Op::Bit(Bit::And, cp, V::R(c), V::K(mask)));
            for k in 1..=rest {
                self.put(Op::LoadB(w, V::R(p), k));
                let (hi, lo) = (self.bit(Bit::Shl, V::R(cp), V::K(6)), self.bit(Bit::And, V::R(w), V::K(0x3f)));
                self.put(Op::Bit(Bit::Or, cp, hi, lo));
            }
            self.step(p, V::K(rest as i64 + 1));
            self.put(Op::Jmp(emit));
            self.put(Op::Label(other));
        }
        self.put(Op::Label(emit));
        self.put_char(to, m, cp);
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
        self.put_unit(to, m, V::K(0));
        let n = self.calc(Bin::Sub, V::R(m), V::K(1));
        self.put(Op::Ret(n, V::K(0)));
    }

    /// Yolun UTF-16 hâli: (tampon, boyu) ya da (0, eksi kod). Tam yola çevrilir; uzunsa başına Windows'un 260 harflik sınırını kaldıran `\\?\`
    /// konur. `CON`, `NUL` gibi adların anlamı Windows'unkidir (`entobi.exe`de de öyle).
    pub fn win_path_body(&mut self, s: V) {
        let (q, size, m) = self.units_of(s);
        let (ready, short, plain) = (self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::E, m, V::K(0), ready));
        // `\\?\` ve `\??\`: yol olduğu gibi verilmiş.
        self.put(Op::Br(Cc::Lt, m, V::K(4), short));
        for (i, want) in [(0, b'\\'), (2, b'?'), (3, b'\\')] {
            let u = self.unit(q, V::K(i), 0);
            self.put(Op::Br(Cc::Ne, u, V::K(want as i64), short));
        }
        let u = self.unit(q, V::K(1), 0);
        self.put(Op::Br(Cc::E, u, V::K(b'\\' as i64), ready));
        self.put(Op::Br(Cc::E, u, V::K(b'?' as i64), ready));
        self.put(Op::Label(short));

        let (cap, r, bytes, got) = (self.tmp(), self.tmp(), self.tmp(), self.tmp());
        self.put(Op::Wrap(Bin::Add, cap, m, V::K(300)));
        let (again, fits, failed) = (self.label(), self.label(), self.label());
        self.put(Op::Label(again));
        self.put(Op::Wrap(Bin::Add, bytes, V::R(cap), V::R(cap)));
        let b = self.rt(Rt::Alloc, vec![V::R(bytes)]);
        self.put(Op::Mov(r, b));
        let n = self.win32(Func::GetFullPathNameW, vec![q, V::R(cap), V::R(r), V::K(0)]);
        self.put(Op::Mov(got, n));
        self.put(Op::Br(Cc::E, n, V::K(0), failed));
        self.put(Op::Br(Cc::Lt, n, V::R(cap), fits));
        self.rt(Rt::Free, vec![V::R(r), V::R(bytes)]);
        self.put(Op::Wrap(Bin::Add, cap, V::R(got), V::K(1)));
        self.put(Op::Jmp(again));
        self.put(Op::Label(failed));
        let code = self.last_error();
        self.rt(Rt::Free, vec![V::R(r), V::R(bytes)]);
        self.rt(Rt::Free, vec![q, size]);
        self.put(Op::Ret(V::K(0), code));
        self.put(Op::Label(fits));
        self.rt(Rt::Free, vec![q, size]);
        self.put(Op::Br(Cc::Ge, V::R(got), V::K(LONG - 1), plain));
        self.put(Op::Ret(V::R(r), V::R(bytes)));

        // Uzun yol. `C:\` → `\\?\C:\`, `\\.\` → `\\?\`, `\\` → `\\?\UNC\`.
        self.put(Op::Label(plain));
        let (skip, unc, device, build, as_is) = (self.tmp(), self.tmp(), self.label(), self.label(), self.label());
        let [u0, u1, u2, u3] = [0, 1, 2, 3].map(|i| self.unit(V::R(r), V::K(i), 0));
        let slash = V::K(b'\\' as i64);
        let share = self.label();
        self.put(Op::Mov(skip, V::K(0)));
        self.put(Op::Mov(unc, V::K(0)));
        self.put(Op::Br(Cc::E, u0, slash, share));
        self.put(Op::Br(Cc::Ne, u1, V::K(b':' as i64), as_is));
        self.put(Op::Br(Cc::E, u2, slash, build));
        self.put(Op::Jmp(as_is));
        self.put(Op::Label(share));
        self.put(Op::Br(Cc::Ne, u1, slash, as_is));
        self.put(Op::Mov(skip, V::K(2)));
        self.put(Op::Mov(unc, V::K(1)));
        self.put(Op::Br(Cc::Ne, u3, slash, build));
        self.put(Op::Br(Cc::E, u2, V::K(b'?' as i64), as_is));
        self.put(Op::Br(Cc::E, u2, V::K(b'.' as i64), device));
        self.put(Op::Jmp(build));
        self.put(Op::Label(device));
        self.put(Op::Mov(skip, V::K(4)));
        self.put(Op::Mov(unc, V::K(0)));
        self.put(Op::Label(build));
        let left = self.calc(Bin::Sub, V::R(got), V::R(skip));
        let units = self.calc(Bin::Add, left, V::K(9));
        let long = self.calc(Bin::Add, units, units);
        let (t, k) = (self.rt(Rt::Alloc, vec![long]), self.tmp());
        self.put(Op::Mov(k, V::K(0)));
        for u in br"\\?\" {
            self.put_unit(t, k, V::K(*u as i64));
        }
        let body = self.label();
        self.put(Op::Br(Cc::E, V::R(unc), V::K(0), body));
        for u in br"UNC\" {
            self.put_unit(t, k, V::K(*u as i64));
        }
        self.put(Op::Label(body));
        let (two, off) = (self.calc(Bin::Add, V::R(k), V::R(k)), self.calc(Bin::Add, V::R(skip), V::R(skip)));
        let (to, from) = (self.calc(Bin::Add, t, two), self.calc(Bin::Add, V::R(r), off));
        // Sondaki sıfırla.
        let n = self.calc(Bin::Add, left, V::K(1));
        let n = self.calc(Bin::Add, n, n);
        self.put(Op::MoveBytes(to, from, n));
        self.rt(Rt::Free, vec![V::R(r), V::R(bytes)]);
        self.put(Op::Ret(t, long));
        self.put(Op::Label(as_is));
        self.put(Op::Ret(V::R(r), V::R(bytes)));
        self.put(Op::Label(ready));
        self.put(Op::Ret(q, size));
    }

    /// (tampon, bayt boyu, birim sayısı); tampon `Rt::Free` ile bırakılır.
    fn units_of(&mut self, s: V) -> (V, V, V) {
        let (e, top, end) = (self.tmp(), self.label(), self.label());
        self.put(Op::Mov(e, s));
        self.put(Op::Label(top));
        let c = self.byte(V::R(e));
        self.step(e, V::K(1));
        self.put(Op::Br(Cc::Ne, c, V::K(0), top));
        self.put(Op::Label(end));
        // Bir bayttan en çok bir birim çıkar.
        let n = self.calc(Bin::Sub, V::R(e), s);
        let size = self.calc(Bin::Add, n, n);
        let q = self.rt(Rt::Alloc, vec![size]);
        let m = self.win_rt(Shim::Utf16, vec![s, q]);
        (q, size, m)
    }

    /// Yolun UTF-16 hâli (tampon, boyu); çevrilemezse hata koduyla döner.
    fn win_path(&mut self, s: V) -> (V, V) {
        let ((w, n), ok) = (self.rt2(Rt::Win(Shim::Path), vec![s]), self.label());
        self.put(Op::Br(Cc::Ne, w, V::K(0), ok));
        self.put(Op::Ret(n, V::K(0)));
        self.put(Op::Label(ok));
        (w, n)
    }

    /// Yolu alıp mantık döndüren işlev: 0 ya da eksi kod.
    fn path_call(&mut self, f: Func, s: V, rest: Vec<V>) {
        let ((w, n), r, ok) = (self.win_path(s), self.tmp(), self.label());
        self.put(Op::Mov(r, V::K(0)));
        let done = self.win32(f, [vec![w], rest].concat());
        self.put(Op::Br(Cc::Ne, done, V::K(0), ok));
        let code = self.last_error();
        self.put(Op::Mov(r, code));
        self.put(Op::Label(ok));
        self.rt(Rt::Free, vec![w, n]);
        self.put(Op::Ret(V::R(r), V::K(0)));
    }

    /// Kesinleştirmesi başarısız olmuş dosyada 9 (geçersiz numara) ile döner.
    fn check_handle(&mut self, h: V) {
        let any = self.win_shared(3);
        let (any, fine, f) = (self.load(any), self.label(), self.scratch(1));
        self.put(Op::Br(Cc::E, any, V::K(0), fine));
        self.store(f, V::K(0));
        let at = self.addr(f);
        self.win(Func::GetHandleInformation, vec![h, at]);
        let f = self.load(f);
        let f = self.bit(Bit::And, f, V::K(2));
        self.put(Op::Br(Cc::E, f, V::K(0), fine));
        self.give_code(BROKEN);
        self.put(Op::Label(fine));
    }

    /// Tutamaca güvenilmez: Windows'un "kapatılamaz" imi konur; tutamaç kapanana dek numarası başka dosyaya da geçmez.
    pub fn win_break_body(&mut self, h: V) {
        let any = self.win_shared(3);
        self.store(any, V::K(1));
        self.win(Func::SetHandleInformation, vec![h, V::K(2), V::K(2)]);
    }

    pub fn win_close_body(&mut self, h: V) {
        let any = self.win_shared(3);
        let (any, fine) = (self.load(any), self.label());
        self.put(Op::Br(Cc::E, any, V::K(0), fine));
        self.win(Func::SetHandleInformation, vec![h, V::K(2), V::K(0)]);
        self.put(Op::Label(fine));
        self.win(Func::CloseHandle, vec![h]);
    }

    /// Öznitelikler ve özel nokta türünden dosya türü (`klasor.rs`in numaraları).
    fn attr_kind(&mut self, attrs: V, tag: V) -> V {
        let (k, dir, end) = (self.tmp(), self.label(), self.label());
        let (linked, away) = (self.bit(Bit::And, attrs, V::K(ATTR_LINKED)), self.bit(Bit::And, tag, V::K(SURROGATE)));
        self.put(Op::Mov(k, V::K(10)));
        self.put(Op::Br(Cc::E, linked, V::K(0), dir));
        self.put(Op::Br(Cc::Ne, away, V::K(0), end));
        self.put(Op::Label(dir));
        self.put(Op::Mov(k, V::K(4)));
        let d = self.bit(Bit::And, attrs, V::K(ATTR_DIR));
        self.put(Op::Br(Cc::Ne, d, V::K(0), end));
        self.put(Op::Mov(k, V::K(8)));
        self.put(Op::Label(end));
        V::R(k)
    }

    fn word32(&mut self, p: V, at: i32) -> V {
        let d = self.tmp();
        self.put(Op::LoadN(d, p, at, Num::U32));
        V::R(d)
    }

    /// Bağlantı değilse sıfır. Yalnız özel noktada sorulur: her dosya sistemi yanıtlamaz.
    fn tag_of(&mut self, h: V, attrs: V) -> V {
        let (t, no, at) = (self.tmp(), self.label(), self.scratch(1));
        self.put(Op::Mov(t, V::K(0)));
        let linked = self.bit(Bit::And, attrs, V::K(ATTR_LINKED));
        self.put(Op::Br(Cc::E, linked, V::K(0), no));
        self.store(at, V::K(0));
        let p = self.addr(at);
        self.win(Func::GetFileInformationByHandleEx, vec![h, V::K(INFO_TAG), p, V::K(8)]);
        let x = self.load(at);
        self.put(Op::Bit(Bit::Shr, t, x, V::K(32)));
        self.put(Op::Label(no));
        V::R(t)
    }

    /// `struct stat`ın `Target::Windows` için kullanılan alanları.
    fn put_stat(&mut self, st: V, attrs: V, tag: V, time: V, size: V) {
        let kind = self.attr_kind(attrs, tag);
        let (kind, kept) = (self.bit(Bit::Shl, kind, V::K(12)), self.bit(Bit::And, attrs, V::K(ATTR_KEPT)));
        let mode = self.bit(Bit::Or, kind, kept);
        self.store(Loc::Mem(st, Target::Windows.stat_mode()), mode);
        self.store(Loc::Mem(st, 48), size);
        let t = self.calc(Bin::Sub, time, V::K(EPOCH));
        let (s, rest) = (self.calc(Bin::Div, t, V::K(10_000_000)), self.calc(Bin::Mod, t, V::K(10_000_000)));
        let ns = self.calc(Bin::Mul, rest, V::K(100));
        self.store(Loc::Mem(st, 88), s);
        self.store(Loc::Mem(st, 96), ns);
    }

    /// `hi:lo`
    fn pair(&mut self, p: V, hi: i32, lo: i32) -> V {
        let (h, l) = (self.word32(p, hi), self.word32(p, lo));
        let h = self.bit(Bit::Shl, h, V::K(32));
        self.bit(Bit::Or, h, l)
    }

    /// Açık dosyanın bilgisi (`fstat`).
    pub fn win_fstat_body(&mut self, h: V, st: V) {
        self.check_handle(h);
        // BY_HANDLE_FILE_INFORMATION: öznitelik, oluşma, erişim, değişme (20), disk, boy (32, 36), bağ sayısı, dosya numarası.
        let (info, ok) = (self.scratch(7), self.label());
        let p = self.addr(info);
        let r = self.win32(Func::GetFileInformationByHandle, vec![h, p]);
        self.put(Op::Br(Cc::Ne, r, V::K(0), ok));
        let code = self.last_error();
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(ok));
        let attrs = self.word32(p, 0);
        let (tag, time, size) = (self.tag_of(h, attrs), self.pair(p, 24, 20), self.pair(p, 32, 36));
        self.put_stat(st, attrs, tag, time, size);
    }

    /// Yoldaki şeyin bilgisi. Başkasının izin vermeden tuttuğu dosyanın bilgisi klasör kaydından okunur.
    pub fn win_stat_body(&mut self, s: V, st: V, flags: V) {
        let (w, n) = self.win_path(s);
        let (attr, r, end, open, link) = (self.tmp(), self.tmp(), self.label(), self.label(), self.label());
        let own = self.bit(Bit::And, flags, V::K(NO_FOLLOW));
        self.put(Op::Mov(attr, V::K(BACKUP)));
        self.put(Op::Br(Cc::E, own, V::K(0), link));
        self.put(Op::Mov(attr, V::K(BACKUP | REPARSE)));
        self.put(Op::Label(link));
        let h = self.win(Func::CreateFileW, vec![w, V::K(0), V::K(SHARE_ALL), V::K(0), V::K(OPEN_EXISTING), V::R(attr), V::K(0)]);
        self.put(Op::Br(Cc::Ne, h, V::K(-1), open));
        let (raw, held, alias) = (self.win32(Func::GetLastError, vec![]), self.label(), self.label());
        let code = self.win_rt(Shim::Code, vec![raw]);
        self.put(Op::Mov(r, code));
        self.put(Op::Br(Cc::E, raw, V::K(SHARING), held));
        self.put(Op::Br(Cc::E, raw, V::K(DENIED), held));
        // ERROR_CANT_ACCESS_FILE: izlenemeyen özel nokta; başka yeri göstermiyorsa (mağaza programı) kendisinin bilgisi verilir.
        self.put(Op::Br(Cc::Ne, raw, V::K(1920), end));
        self.put(Op::Br(Cc::E, own, V::K(0), alias));
        self.put(Op::Jmp(end));
        self.put(Op::Label(alias));
        let r2 = self.win_rt(Shim::Stat, vec![s, st, V::K(NO_FOLLOW)]);
        self.put(Op::Br(Cc::Ne, r2, V::K(0), end));
        let kind = self.mode_kind(st);
        self.put(Op::Br(Cc::E, kind, V::K(10), end));
        self.put(Op::Mov(r, V::K(0)));
        self.put(Op::Jmp(end));
        self.put(Op::Label(held));
        // WIN32_FIND_DATAW: öznitelik, üç zaman (değişme 20), boy (28, 32), özel nokta türü (36), ad.
        let data = self.scratch(74);
        let p = self.addr(data);
        let f = self.win(Func::FindFirstFileW, vec![w, p]);
        self.put(Op::Br(Cc::E, f, V::K(-1), end));
        self.win(Func::FindClose, vec![f]);
        let (attrs, mine) = (self.word32(p, 0), self.label());
        let linked = self.bit(Bit::And, attrs, V::K(ATTR_LINKED));
        self.put(Op::Br(Cc::E, linked, V::K(0), mine));
        self.put(Op::Br(Cc::E, own, V::K(0), end));
        self.put(Op::Label(mine));
        let (tag, time, size) = (self.word32(p, 36), self.pair(p, 24, 20), self.pair(p, 28, 32));
        self.put_stat(st, attrs, tag, time, size);
        self.put(Op::Mov(r, V::K(0)));
        self.put(Op::Jmp(end));
        self.put(Op::Label(open));
        let got = self.win_rt(Shim::Fstat, vec![h, st]);
        self.put(Op::Mov(r, got));
        self.win(Func::CloseHandle, vec![h]);
        self.put(Op::Label(end));
        self.rt(Rt::Free, vec![w, n]);
        self.put(Op::Ret(V::R(r), V::K(0)));
    }

    /// Açık klasördeki adı açar (klasör, ad, erişim, seçenekler): tutamaç ya da eksi kod. Bağlantı izlenmez; araya giren biri klasörü
    /// bağlantıyla değiştirse de açılan, klasörün içindekidir (CVE-2022-21658).
    pub fn win_nt_body(&mut self, dir: V, name: V, access: V, options: V) {
        let (q, size, m) = self.units_of(name);
        let (oa, us, io, h) = (self.scratch(6), self.scratch(2), self.scratch(2), self.scratch(1));
        // UNICODE_STRING: bayt boyu, tampon boyu (ikişer bayt), yer. Bir ad en çok 255 birimdir; sığmayanı Windows geri çevirir.
        let (bytes, fits, ok) = (self.tmp(), self.label(), self.label());
        self.put(Op::Wrap(Bin::Add, bytes, m, m));
        self.put(Op::Br(Cc::Lt, V::R(bytes), V::K(0xfffe), fits));
        self.put(Op::Mov(bytes, V::K(0xfffc)));
        self.put(Op::Label(fits));
        let hi = self.bit(Bit::Shl, V::R(bytes), V::K(16));
        let both = self.bit(Bit::Or, hi, V::R(bytes));
        self.store(us, both);
        self.store(us.at(1), q);
        let (oa_at, us_at, io_at, h_at) = (self.addr(oa), self.addr(us), self.addr(io), self.addr(h));
        for (i, v) in [V::K(48), dir, us_at, V::K(0), V::K(0), V::K(0)].into_iter().enumerate() {
            self.store(oa.at(i as u32), v);
        }
        self.store(h, V::K(0));
        let zero = V::K(0);
        let args = vec![h_at, access, oa_at, io_at, zero, zero, V::K(SHARE_ALL), V::K(1), options, zero, zero];
        let status = self.win32(Func::NtCreateFile, args);
        self.rt(Rt::Free, vec![q, size]);
        self.put(Op::Br(Cc::E, status, V::K(0), ok));
        // STATUS_DELETE_PENDING: silinmiş, son tutamacı kapanmamış.
        let live = self.label();
        self.put(Op::Br(Cc::Ne, status, V::K(0xc000_0056), live));
        self.give_code(NOT_FOUND);
        self.put(Op::Label(live));
        let code = self.win32(Func::RtlNtStatusToDosError, vec![status]);
        let code = self.win_rt(Shim::Code, vec![code]);
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(ok));
        let h = self.load(h);
        self.put(Op::Ret(h, V::K(0)));
    }

    /// `h`nin türü `bad`se kapatıp `code` ile döner.
    fn refuse(&mut self, h: V, bad: i64, code: i64) {
        let (st, fine, known) = (self.scratch(STAT_WORDS), self.label(), self.label());
        let st = self.addr(st);
        let r = self.win_rt(Shim::Fstat, vec![h, st]);
        self.put(Op::Br(Cc::E, r, V::K(0), known));
        self.win(Func::CloseHandle, vec![h]);
        self.put(Op::Ret(r, V::K(0)));
        self.put(Op::Label(known));
        let kind = self.mode_kind(st);
        self.put(Op::Br(Cc::Ne, kind, V::K(bad), fine));
        self.win(Func::CloseHandle, vec![h]);
        self.give_code(code);
        self.put(Op::Label(fine));
    }

    /// `openat` (klasör, yol, bayraklar): bayraklar Linux'un `Target::Windows` için seçilen sayılarıdır (`sistem.rs`).
    pub fn win_open_body(&mut self, dir: V, s: V, flags: V) {
        let (path, folder) = (self.label(), V::K(Target::Windows.directory()));
        self.put(Op::Br(Cc::E, dir, V::K(HERE), path));
        // Klasöre göre yalnız klasör açılır (ağaç silme). FILE_DIRECTORY_FILE, eşzamanlı, yedekleme niyeti, bağlantıyı izleme.
        let h = self.win_rt(Shim::Nt, vec![dir, s, V::K(LIST | TRAVERSE | READ_ATTRIBUTES | SYNCHRONIZE), V::K(0x20_4021)]);
        let opened = self.label();
        self.put(Op::Br(Cc::Ge, h, V::K(0), opened));
        self.put(Op::Ret(h, V::K(0)));
        self.put(Op::Label(opened));
        self.refuse(h, 10, NOT_A_DIRECTORY);
        self.put(Op::Ret(h, V::K(0)));

        self.put(Op::Label(path));
        let (w, n) = self.win_path(s);
        let (access, how, attr) = (self.tmp(), self.tmp(), self.tmp());
        let has = |g: &mut Self, bit: i64| g.bit(Bit::And, flags, V::K(bit));
        let (kind, append, create, only_new, cut) = (has(self, 3), has(self, 0x400), has(self, 0x40), has(self, 0x80), has(self, 0x200));
        let (path_only, own, list) = (has(self, 0x20_0000), has(self, Target::Windows.no_follow()), self.bit(Bit::And, flags, folder));
        let (l1, l2, l3, l4) = (self.label(), self.label(), self.label(), self.label());
        // Erişim. Yalnız okumak için klasör de açılır (Linux'taki gibi); okunurken ya da türü sorulurken ayrılır.
        self.put(Op::Mov(attr, V::K(BACKUP)));
        self.put(Op::Mov(access, V::K(READ_ATTRIBUTES | TRAVERSE)));
        self.put(Op::Br(Cc::Ne, path_only, V::K(0), l1));
        self.put(Op::Mov(access, V::K(GENERIC_READ)));
        self.put(Op::Br(Cc::E, kind, V::K(0), l1));
        self.put(Op::Mov(attr, V::K(0)));
        self.put(Op::Mov(access, V::K(GENERIC_READ | GENERIC_WRITE)));
        self.put(Op::Br(Cc::E, kind, V::K(2), l1));
        self.put(Op::Mov(access, V::K(APPEND)));
        self.put(Op::Br(Cc::Ne, append, V::K(0), l1));
        self.put(Op::Mov(access, V::K(GENERIC_WRITE)));
        self.put(Op::Label(l1));
        // Var olanı aç, yoksa oluştur, yalnız yeni oluştur.
        self.put(Op::Mov(how, V::K(OPEN_EXISTING)));
        self.put(Op::Br(Cc::E, create, V::K(0), l2));
        self.put(Op::Mov(how, V::K(4)));
        self.put(Op::Br(Cc::E, only_new, V::K(0), l2));
        self.put(Op::Mov(how, V::K(1)));
        self.put(Op::Mov(attr, V::K(REPARSE)));
        self.put(Op::Label(l2));
        self.put(Op::Br(Cc::E, own, V::K(0), l3));
        self.put(Op::Bit(Bit::Or, attr, V::R(attr), V::K(REPARSE)));
        self.put(Op::Label(l3));
        let h = self.win(Func::CreateFileW, vec![w, V::R(access), V::K(SHARE_ALL), V::K(0), V::R(how), V::R(attr), V::K(0)]);
        let (raw, opened) = (self.win32(Func::GetLastError, vec![]), self.label());
        self.put(Op::Br(Cc::Ne, h, V::K(-1), opened));
        // Başkasının tuttuğu dosya klasör gibi açılıyorsa neden tutulması değildir.
        let other = self.label();
        self.put(Op::Br(Cc::E, list, V::K(0), other));
        self.put(Op::Br(Cc::Ne, raw, V::K(SHARING), other));
        let a = self.win32(Func::GetFileAttributesW, vec![w]);
        let dir = self.bit(Bit::And, a, V::K(ATTR_DIR));
        self.put(Op::Br(Cc::Ne, dir, V::K(0), other));
        self.rt(Rt::Free, vec![w, n]);
        self.give_code(NOT_A_DIRECTORY);
        self.put(Op::Label(other));
        let code = self.denied(raw, w);
        self.rt(Rt::Free, vec![w, n]);
        self.put(Op::Ret(code, V::K(0)));

        self.put(Op::Label(opened));
        self.rt(Rt::Free, vec![w, n]);
        // Var olan dosya açılınca boşaltılır: baştan "boşaltarak aç" demek gizli dosyada izin hatası verir.
        self.put(Op::Br(Cc::E, cut, V::K(0), l4));
        self.put(Op::Br(Cc::Ne, raw, V::K(183), l4));
        let zero = self.scratch(1);
        self.store(zero, V::K(0));
        let at = self.addr(zero);
        let r = self.win32(Func::SetFileInformationByHandle, vec![h, V::K(INFO_END_OF_FILE), at, V::K(8)]);
        self.put(Op::Br(Cc::Ne, r, V::K(0), l4));
        let code = self.last_error();
        self.win(Func::CloseHandle, vec![h]);
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(l4));
        let done = self.label();
        self.put(Op::Br(Cc::E, list, V::K(0), done));
        self.refuse(h, 8, NOT_A_DIRECTORY);
        self.refuse(h, 10, NOT_A_DIRECTORY);
        self.put(Op::Label(done));
        self.put(Op::Ret(h, V::K(0)));
    }

    /// Dosya beklenen yerde klasör varsa Windows "izin yok", yol "/" ile bitiyorsa "bulunamadı" der; asıl neden söylenir.
    fn denied(&mut self, raw: V, w: V) -> V {
        let (r, end) = (self.tmp(), self.label());
        let code = self.win_rt(Shim::Code, vec![raw]);
        self.put(Op::Mov(r, code));
        let ask = self.label();
        for c in [DENIED, 2, 3] {
            self.put(Op::Br(Cc::E, raw, V::K(c), ask));
        }
        self.put(Op::Jmp(end));
        self.put(Op::Label(ask));
        let a = self.win32(Func::GetFileAttributesW, vec![w]);
        self.put(Op::Br(Cc::E, a, V::K(0xffff_ffff), end));
        let dir = self.bit(Bit::And, a, V::K(ATTR_DIR));
        self.put(Op::Br(Cc::E, dir, V::K(0), end));
        // Klasöre giden bağlantının hedefi yoksa neden odur.
        let args = vec![w, V::K(0), V::K(SHARE_ALL), V::K(0), V::K(OPEN_EXISTING), V::K(BACKUP), V::K(0)];
        let (h, there) = (self.win(Func::CreateFileW, args), self.label());
        self.put(Op::Br(Cc::Ne, h, V::K(-1), there));
        let code = self.last_error();
        self.put(Op::Mov(r, code));
        self.put(Op::Jmp(end));
        self.put(Op::Label(there));
        self.win(Func::CloseHandle, vec![h]);
        self.put(Op::Mov(r, V::K(-IS_A_DIRECTORY)));
        self.put(Op::Label(end));
        V::R(r)
    }

    /// Açılmış şeyi siler: ad hemen kalkar, başkasındaki açık tutamaç okumayı sürdürür, salt okunur im engel olmaz. Bunu bilmeyen dosya
    /// sisteminde (taşınabilir bellek) eski yol.
    pub fn win_erase_body(&mut self, h: V) {
        let (info, ok, old) = (self.scratch(1), self.label(), self.label());
        let at = self.addr(info);
        // FILE_DISPOSITION: sil, POSIX anlamı, salt okunur olsa da.
        self.store(info, V::K(1 | 2 | 0x10));
        let r = self.win32(Func::SetFileInformationByHandle, vec![h, V::K(INFO_DISPOSITION_EX), at, V::K(4)]);
        self.put(Op::Br(Cc::Ne, r, V::K(0), ok));
        let raw = self.win32(Func::GetLastError, vec![]);
        for c in [1, 50, 87, 124] {
            self.put(Op::Br(Cc::E, raw, V::K(c), old));
        }
        let code = self.win_rt(Shim::Code, vec![raw]);
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(old));
        self.store(info, V::K(1));
        let r = self.win32(Func::SetFileInformationByHandle, vec![h, V::K(INFO_DISPOSITION), at, V::K(1)]);
        self.put(Op::Br(Cc::Ne, r, V::K(0), ok));
        let code = self.last_error();
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(ok));
    }

    /// `unlinkat` (klasör, ad, klasör mü).
    pub fn win_unlink_body(&mut self, dir: V, s: V, folder: V) {
        let (path, file, opened, erase) = (self.label(), self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::E, dir, V::K(HERE), path));
        let h = self.win_rt(Shim::Nt, vec![dir, s, V::K(DELETE | READ_ATTRIBUTES | SYNCHRONIZE), V::K(0x20_4020)]);
        self.put(Op::Br(Cc::Ge, h, V::K(0), opened));
        self.put(Op::Ret(h, V::K(0)));
        self.put(Op::Label(opened));
        self.put(Op::Br(Cc::E, folder, V::K(0), file));
        self.refuse(h, 8, NOT_A_DIRECTORY);
        self.refuse(h, 10, NOT_A_DIRECTORY);
        self.put(Op::Jmp(erase));
        self.put(Op::Label(file));
        self.refuse(h, 4, IS_A_DIRECTORY);
        self.put(Op::Label(erase));
        let r = self.win_rt(Shim::Erase, vec![h]);
        self.win(Func::CloseHandle, vec![h]);
        self.put(Op::Ret(r, V::K(0)));

        self.put(Op::Label(path));
        let plain = self.label();
        self.put(Op::Br(Cc::E, folder, V::K(0), plain));
        self.path_call(Func::RemoveDirectoryW, s, vec![]);
        self.put(Op::Label(plain));
        let ((w, n), r, end) = (self.win_path(s), self.tmp(), self.label());
        self.put(Op::Mov(r, V::K(0)));
        let ok = self.win32(Func::DeleteFileW, vec![w]);
        self.put(Op::Br(Cc::Ne, ok, V::K(0), end));
        let (raw, kept) = (self.win32(Func::GetLastError, vec![]), self.label());
        self.put(Op::Br(Cc::Ne, raw, V::K(DENIED), kept));
        // Salt okunur dosya da silinir.
        let args = vec![w, V::K(DELETE), V::K(SHARE_ALL), V::K(0), V::K(OPEN_EXISTING), V::K(REPARSE), V::K(0)];
        let h = self.win(Func::CreateFileW, args);
        self.put(Op::Br(Cc::E, h, V::K(-1), kept));
        let gone = self.win_rt(Shim::Erase, vec![h]);
        self.win(Func::CloseHandle, vec![h]);
        self.put(Op::Br(Cc::E, gone, V::K(0), end));
        // Klasöre giden bağlantı: yalnız bağlantı kalkar, hedefine dokunulmaz.
        self.put(Op::Label(kept));
        let (st, other) = (self.scratch(STAT_WORDS), self.label());
        let st = self.addr(st);
        self.put(Op::Br(Cc::Ne, raw, V::K(DENIED), other));
        let known = self.win_rt(Shim::Stat, vec![s, st, V::K(NO_FOLLOW)]);
        self.put(Op::Br(Cc::Ne, known, V::K(0), other));
        let kind = self.mode_kind(st);
        self.put(Op::Br(Cc::Ne, kind, V::K(10), other));
        let ok = self.win32(Func::RemoveDirectoryW, vec![w]);
        self.put(Op::Br(Cc::Ne, ok, V::K(0), end));
        let code = self.last_error();
        self.put(Op::Mov(r, code));
        self.put(Op::Jmp(end));
        self.put(Op::Label(other));
        let code = self.denied(raw, w);
        self.put(Op::Mov(r, code));
        self.put(Op::Label(end));
        self.rt(Rt::Free, vec![w, n]);
        self.put(Op::Ret(V::R(r), V::K(0)));
    }

    /// `renameat2` (eski, yeni, varsa hata mı).
    pub fn win_rename_body(&mut self, old: V, new: V, keep: V) {
        let ((a, an), (b, bn)) = (self.win_path(old), self.win_path(new));
        let (r, end, failed) = (self.tmp(), self.label(), self.label());
        self.put(Op::Mov(r, V::K(0)));
        // MOVEFILE_REPLACE_EXISTING = 1
        let how = self.bit(Bit::Xor, keep, V::K(1));
        let ok = self.win32(Func::MoveFileExW, vec![a, b, how]);
        self.put(Op::Br(Cc::Ne, ok, V::K(0), end));
        let (raw, first) = (self.tmp(), self.win32(Func::GetLastError, vec![]));
        self.put(Op::Mov(raw, first));
        let code = self.win_rt(Shim::Code, vec![first]);
        self.put(Op::Mov(r, code));
        self.put(Op::Br(Cc::Ne, first, V::K(DENIED), end));
        self.put(Op::Br(Cc::Ne, keep, V::K(0), end));
        // Üzerine yazılacak dosya açık: POSIX anlamıyla ad yine de değişir, açık tutamaç eski içeriği görür.
        let args = vec![a, V::K(DELETE), V::K(SHARE_ALL), V::K(0), V::K(OPEN_EXISTING), V::K(BACKUP | REPARSE), V::K(0)];
        let h = self.win(Func::CreateFileW, args);
        self.put(Op::Br(Cc::E, h, V::K(-1), failed));
        // FILE_RENAME_INFO: bayraklar (üzerine yaz, POSIX), klasör, ad boyu (16), ad (20).
        let (len, top, got) = (self.tmp(), self.label(), self.label());
        self.put(Op::Mov(len, V::K(0)));
        self.put(Op::Label(top));
        let u = self.unit(b, V::R(len), 0);
        self.put(Op::Br(Cc::E, u, V::K(0), got));
        self.step(len, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(got));
        let bytes = self.calc(Bin::Add, V::R(len), V::R(len));
        let size = self.calc(Bin::Add, bytes, V::K(24));
        let info = self.rt(Rt::Alloc, vec![size]);
        self.put(Op::Store(info, 0, V::K(3)));
        self.put(Op::Store(info, 8, V::K(0)));
        self.put(Op::Store(info, 16, bytes));
        let (at, n) = (self.calc(Bin::Add, info, V::K(20)), self.calc(Bin::Add, bytes, V::K(2)));
        self.put(Op::MoveBytes(at, b, n));
        let ok = self.win32(Func::SetFileInformationByHandle, vec![h, V::K(INFO_RENAME_EX), info, size]);
        let second = self.win32(Func::GetLastError, vec![]);
        self.put(Op::Mov(raw, second));
        self.win(Func::CloseHandle, vec![h]);
        self.rt(Rt::Free, vec![info, size]);
        self.put(Op::Br(Cc::E, ok, V::K(0), failed));
        self.put(Op::Mov(r, V::K(0)));
        self.put(Op::Jmp(end));
        // Klasörün üzerine dosya: asıl neden söylenir.
        self.put(Op::Label(failed));
        let code = self.win_rt(Shim::Code, vec![V::R(raw)]);
        self.put(Op::Mov(r, code));
        let mine = self.win32(Func::GetFileAttributesW, vec![a]);
        let mine = self.bit(Bit::And, mine, V::K(ATTR_DIR));
        self.put(Op::Br(Cc::Ne, mine, V::K(0), end));
        let code = self.denied(V::R(raw), b);
        self.put(Op::Mov(r, code));
        self.put(Op::Label(end));
        self.rt(Rt::Free, vec![a, an]);
        self.rt(Rt::Free, vec![b, bn]);
        self.put(Op::Ret(V::R(r), V::K(0)));
    }

    pub fn win_mkdir_body(&mut self, s: V) {
        self.path_call(Func::CreateDirectoryW, s, vec![V::K(0)]);
    }

    /// Yazılacak öznitelikler; hiçbiri yoksa "olağan" (sıfır, "değiştirme" demektir).
    fn kept_attrs(&mut self, mode: V) -> V {
        let (a, some) = (self.tmp(), self.label());
        self.put(Op::Bit(Bit::And, a, mode, V::K(ATTR_KEPT)));
        self.put(Op::Br(Cc::Ne, V::R(a), V::K(0), some));
        self.put(Op::Mov(a, V::K(ATTR_NORMAL)));
        self.put(Op::Label(some));
        V::R(a)
    }

    pub fn win_chmod_path_body(&mut self, s: V, mode: V) {
        let a = self.kept_attrs(mode);
        self.path_call(Func::SetFileAttributesW, s, vec![a]);
    }

    pub fn win_chmod_body(&mut self, h: V, mode: V) {
        self.check_handle(h);
        let a = self.kept_attrs(mode);
        // FILE_BASIC_INFO: sıfır zaman "değiştirme" demektir.
        let info = self.scratch(5);
        for i in 0..4 {
            self.store(info.at(i), V::K(0));
        }
        self.store(info.at(4), a);
        self.set_info(h, INFO_BASIC, info, 40);
    }

    /// 0 ya da eksi kod ile döner.
    fn set_info(&mut self, h: V, class: i64, info: Loc, size: i64) {
        let (at, ok) = (self.addr(info), self.label());
        let r = self.win32(Func::SetFileInformationByHandle, vec![h, V::K(class), at, V::K(size)]);
        self.put(Op::Br(Cc::Ne, r, V::K(0), ok));
        let code = self.last_error();
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(ok));
        self.put(Op::Ret(V::K(0), V::K(0)));
    }

    pub fn win_resize_body(&mut self, h: V, size: V) {
        self.check_handle(h);
        let info = self.scratch(1);
        self.store(info, size);
        self.set_info(h, INFO_END_OF_FILE, info, 8);
    }

    /// Dosyanın `at` konumundan okur ya da oraya yazar (dosya, yer, boy, konum).
    pub fn win_chunk_body(&mut self, write: bool, h: V, p: V, n: V, at: V) {
        self.check_handle(h);
        let (len, small, ov, done) = (self.tmp(), self.label(), self.scratch(4), self.scratch(1));
        self.put(Op::Mov(len, n));
        self.put(Op::Br(Cc::Le, n, V::K(1 << 30), small));
        self.put(Op::Mov(len, V::K(1 << 30)));
        self.put(Op::Label(small));
        for (i, v) in [V::K(0), V::K(0), at, V::K(0)].into_iter().enumerate() {
            self.store(ov.at(i as u32), v);
        }
        self.store(done, V::K(0));
        let (ov, got, failed) = (self.addr(ov), self.addr(done), self.label());
        let ok = self.win32(if write { Func::WriteFile } else { Func::ReadFile }, vec![h, p, V::R(len), got, ov]);
        self.put(Op::Br(Cc::E, ok, V::K(0), failed));
        let moved = self.load(done);
        self.put(Op::Ret(moved, V::K(0)));
        self.put(Op::Label(failed));
        // ERROR_HANDLE_EOF: konum dosyanın sonunda ya da ötesinde.
        let (raw, other) = (self.win32(Func::GetLastError, vec![]), self.label());
        self.put(Op::Br(Cc::Ne, raw, V::K(38), other));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(other));
        let code = self.win_rt(Shim::Code, vec![raw]);
        self.put(Op::Ret(code, V::K(0)));
    }

    /// Eşleme, tutamaçları kapansa da program bitene dek durur. Boy dosyanınkidir; aralığın sığdığı önceden denetlendi (`map_file_body`).
    pub fn win_view_body(&mut self, h: V, at: V, len: V) {
        const PAGE_READWRITE: i64 = 4;
        const FILE_MAP_WRITE: i64 = 2;
        let (failed, close) = (self.label(), self.label());
        let m = self.win(Func::CreateFileMappingW, vec![h, V::K(0), V::K(PAGE_READWRITE), V::K(0), V::K(0), V::K(0)]);
        self.put(Op::Br(Cc::E, m, V::K(0), failed));
        let (high, low) = (self.bit(Bit::Shr, at, V::K(32)), self.bit(Bit::And, at, V::K(0xffff_ffff)));
        let p = self.win(Func::MapViewOfFile, vec![m, V::K(FILE_MAP_WRITE), high, low, len]);
        self.put(Op::Br(Cc::E, p, V::K(0), close));
        self.win(Func::CloseHandle, vec![m]);
        self.put(Op::Ret(p, V::K(0)));
        self.put(Op::Label(close));
        let code = self.last_error();
        self.win(Func::CloseHandle, vec![m]);
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(failed));
        let code = self.last_error();
        self.put(Op::Ret(code, V::K(0)));
    }

    /// Kesinleştirme. Yalnız okunur açılmış dosyayı Windows kesinleştirmez: yazılır tutamaçla bir kez daha açılır. Klasörü kesinleştirme
    /// çağrısı yoktur; adları NTFS kendi günlüğünde tutar.
    pub fn win_sync_body(&mut self, h: V) {
        self.check_handle(h);
        let (ok, r) = (self.label(), self.tmp());
        let done = self.win32(Func::FlushFileBuffers, vec![h]);
        self.put(Op::Br(Cc::Ne, done, V::K(0), ok));
        let (raw, other) = (self.win32(Func::GetLastError, vec![]), self.label());
        self.put(Op::Br(Cc::Ne, raw, V::K(DENIED), other));
        let st = self.scratch(STAT_WORDS);
        let st = self.addr(st);
        self.win_rt(Shim::Fstat, vec![h, st]);
        let kind = self.mode_kind(st);
        self.put(Op::Br(Cc::E, kind, V::K(4), ok));
        let again = self.win(Func::ReOpenFile, vec![h, V::K(GENERIC_WRITE), V::K(SHARE_ALL), V::K(0)]);
        let shut = self.label();
        self.put(Op::Br(Cc::Ne, again, V::K(-1), shut));
        let code = self.last_error();
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(shut));
        self.put(Op::Mov(r, V::K(0)));
        let (done, close) = (self.win32(Func::FlushFileBuffers, vec![again]), self.label());
        self.put(Op::Br(Cc::Ne, done, V::K(0), close));
        let code = self.last_error();
        self.put(Op::Mov(r, code));
        self.put(Op::Label(close));
        self.win(Func::CloseHandle, vec![again]);
        self.put(Op::Ret(V::R(r), V::K(0)));
        self.put(Op::Label(other));
        let code = self.win_rt(Shim::Code, vec![raw]);
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(ok));
    }

    /// Beklemeden tek sahipli kilit. Kilitlenen bayt dosyanın ulaşamayacağı yerdedir (SQLite'ın yöntemi; `entobi.exe` de aynı baytı
    /// kilitler). Kilidi zaten tutana Linux yine verir, Windows vermez: sahibi, ardındaki ikinci baytı da kilitler; o bayt açılabiliyorsa
    /// kilit bu tutamacındır. İkinci bayta yalnız birincinin sahibi dokunur.
    pub fn win_lock_body(&mut self, h: V) {
        const FAR: i64 = 0x4000_0000_0000_0000;
        self.check_handle(h);
        let (one, two) = (self.scratch(4), self.scratch(4));
        for (l, at) in [(one, FAR), (two, FAR + 1)] {
            for (i, v) in [0, 0, at, 0].into_iter().enumerate() {
                self.store(l.at(i as u32), V::K(v));
            }
        }
        let (one, two) = (self.addr(one), self.addr(two));
        let (own, mine, other) = (self.label(), self.label(), self.label());
        // LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY
        let lock = |at| vec![h, V::K(3), V::K(0), V::K(1), V::K(0), at];
        let ok = self.win32(Func::LockFileEx, lock(one));
        self.put(Op::Br(Cc::Ne, ok, V::K(0), mine));
        let raw = self.win32(Func::GetLastError, vec![]);
        self.put(Op::Br(Cc::Ne, raw, V::K(33), other));
        let ok = self.win32(Func::UnlockFileEx, vec![h, V::K(0), V::K(1), V::K(0), two]);
        self.put(Op::Br(Cc::Ne, ok, V::K(0), own));
        self.give_code(WOULD_BLOCK);
        self.put(Op::Label(other));
        let code = self.win_rt(Shim::Code, vec![raw]);
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(own));
        self.put(Op::Label(mine));
        self.win(Func::LockFileEx, lock(two));
        self.put(Op::Ret(V::K(0), V::K(0)));
    }

    /// Klasörün sıradaki kayıtları, Linux'un `linux_dirent64` düzeninde (klasör, tampon, boy): yazılan bayt; 0: bitti.
    ///
    /// Windows tamponun ikinci yarısına yazar, kayıtlar baştan başlayarak çevrilir. n harfli ad Windows'ta 68 + 2n, bizde en çok 20 + 3n bayttır;
    /// n ≤ 255 için oran 1,36'yı aşmaz, yarım tamponluk arayla yazan yer okunan yere yetişemez.
    pub fn win_list_body(&mut self, h: V, buf: V, size: V) {
        let half = self.bit(Bit::Shr, size, V::K(1));
        let from = self.calc(Bin::Add, buf, half);
        let (ok, more) = (self.label(), self.label());
        let r = self.win32(Func::GetFileInformationByHandleEx, vec![h, V::K(INFO_DIRECTORY), from, half]);
        self.put(Op::Br(Cc::Ne, r, V::K(0), ok));
        let raw = self.win32(Func::GetLastError, vec![]);
        // ERROR_NO_MORE_FILES
        self.put(Op::Br(Cc::Ne, raw, V::K(18), more));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(more));
        let code = self.win_rt(Shim::Code, vec![raw]);
        self.put(Op::Ret(code, V::K(0)));
        self.put(Op::Label(ok));
        let (p, q, top, done) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(p, from));
        self.put(Op::Mov(q, buf));
        self.put(Op::Label(top));
        // FILE_FULL_DIR_INFO: sonrakine uzaklık, …, öznitelik (56), ad boyu (60), özel nokta türü (64), ad (68).
        let [next, attrs, bytes, tag] = [0, 56, 60, 64].map(|at| self.word32(V::R(p), at));
        let (name, units, kind) = (self.calc(Bin::Add, V::R(p), V::K(68)), self.bit(Bit::Shr, bytes, V::K(1)), self.attr_kind(attrs, tag));
        let to = self.calc(Bin::Add, V::R(q), V::K(19));
        let n = self.win_rt(Shim::Utf8, vec![name, units, to]);
        let end = self.calc(Bin::Add, to, n);
        self.put(Op::StoreB(end, 0, V::K(0)));
        self.put(Op::StoreB(V::R(q), 18, kind));
        let rec = self.calc(Bin::Add, n, V::K(20));
        let hi = self.bit(Bit::Shr, rec, V::K(8));
        self.put(Op::StoreB(V::R(q), 16, rec));
        self.put(Op::StoreB(V::R(q), 17, hi));
        self.step(q, rec);
        self.put(Op::Br(Cc::E, next, V::K(0), done));
        self.step(p, next);
        self.put(Op::Jmp(top));
        self.put(Op::Label(done));
        let n = self.calc(Bin::Sub, V::R(q), buf);
        self.put(Op::Ret(n, V::K(0)));
    }
}
