//! Windows programının ağ çağrıları (öneri 045, adım 5): soketler `ws2_32.dll`, kök sertifikalar `crypt32.dll`, ad sunucuları `iphlpapi.dll`.
//!
//! Sözleşme Linux çağrılarınınkidir: sonuç 0 ve üstü, eksiyse Linux hata kodu. Karşılığı olmayan kod olduğu gibi geçer (10000 ve üstü).
//! Linux'ta olmayan ya da başka olan şeyler:
//! - Soket dosya değildir: `closesocket` ile kapanır (`Lower::close_socket`).
//! - `MSG_DONTWAIT` yoktur: okumadan önce veri var mı diye bakılır; soketi okuyan tek akıştır, arada veri eksilmez.
//! - `recv`in süresi (`SO_RCVTIMEO`) dolunca soket belirsiz durumda kalır, kapatılması istenir (Winsock, "SOL_SOCKET socket options");
//!   bizde süresi dolan okuma yinelenebilir. O yüzden süre `WSAPoll`da beklenir, `recv` yalnız okunacak şey varken çağrılır.
//! - Bağlantının sonucunu `select` bildirir: `WSAPoll` Windows 10'un eski sürümlerinde başarısız bağlantıyı bildirmez.
//! - `SO_REUSEADDR` kullanılmaz: Windows'ta başka programın aynı kapıyı elinden almasına izin verir; Linux'taki gereği burada yoktur.
//! - Dinleyenin beklememe ayarı kabul edilen sokete geçer, geri alınır.

use super::ara::{Bin, Bit, Lower, Op, Piece, V};
use super::deger::{Loc, Rt};
use super::pe::Func;
use super::sistem::Sys;
use super::windows::Shim;
use super::x86::Cc;
use crate::kutuphane::soket::WINDOWS_CODES;
use crate::tip::Num;

/// `AF_INET6`, `SOL_SOCKET`, `SO_ERROR`, `SO_RCVTIMEO`, `SO_SNDTIMEO`.
pub const INET6: i64 = 23;
const SOL_SOCKET: i64 = 0xffff;
const SO_ERROR: i64 = 0x1007;
const SO_RCVTIMEO: i64 = 0x1006;
const SO_SNDTIMEO: i64 = 0x1005;
/// Beklemeyen soket ayarı.
const FIONBIO: i64 = 0x8004_667e;
/// `WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT`.
const FLAGS: i64 = 0x81;
/// Ağ kütüphanesinin açıldığını gösteren ortak sözcük (`win_shared`).
const NET_OPEN: u32 = 5;
/// `POLLRDNORM`.
const READABLE: i64 = 0x100;
const EAGAIN: i64 = 11;
/// Linux'un `SOCK_NONBLOCK`u.
const NONBLOCK: i64 = 0x800;

impl Lower<'_> {
    pub fn close_socket(&mut self, fd: V) {
        if self.windows {
            self.rt(Rt::Win(Shim::SockClose), vec![fd]);
        } else {
            self.sys(Sys::Close, vec![fd]);
        }
    }

    /// 32 bitlik işaretli sonuç eksiyse eksi Linux koduyla döner.
    fn net_ok(&mut self, r: V) {
        let bad = self.bit(Bit::And, r, V::K(0x8000_0000));
        let fine = self.label();
        self.put(Op::Br(Cc::E, bad, V::K(0), fine));
        self.net_fail();
        self.put(Op::Label(fine));
    }

    fn net_fail(&mut self) {
        let c = self.win32(Func::WSAGetLastError, vec![]);
        let c = self.rt(Rt::Win(Shim::NetCode), vec![c]);
        self.put(Op::Ret(c, V::K(0)));
    }

    /// Boy 32 bittir.
    fn small(&mut self, n: V) -> V {
        let (m, ok) = (self.tmp(), self.label());
        self.put(Op::Mov(m, n));
        self.put(Op::Br(Cc::Le, n, V::K(1 << 30), ok));
        self.put(Op::Mov(m, V::K(1 << 30)));
        self.put(Op::Label(ok));
        V::R(m)
    }

    fn done(&mut self) {
        self.put(Op::Ret(V::K(0), V::K(0)));
    }

    pub fn net_shim_body(&mut self, k: Shim, a: V, b: V, c: V) {
        match k {
            Shim::NetCode => {
                for (win, linux) in WINDOWS_CODES {
                    let next = self.label();
                    self.put(Op::Br(Cc::Ne, a, V::K(win as i64), next));
                    self.put(Op::Ret(V::K(-linux), V::K(0)));
                    self.put(Op::Label(next));
                }
                let r = self.calc(Bin::Sub, V::K(0), a);
                self.put(Op::Ret(r, V::K(0)));
            }
            Shim::Socket => self.win_socket_body(a, b),
            Shim::Connect => {
                let r = self.win32(Func::connect, vec![a, b, c]);
                self.net_ok(r);
                self.done();
            }
            Shim::Bind => {
                let r = self.win32(Func::bind, vec![a, b, c]);
                self.net_ok(r);
                self.done();
            }
            Shim::Listen => {
                // SOMAXCONN: kuyruğun boyunu Windows seçer.
                let r = self.win32(Func::listen, vec![a, V::K(0x7fff_ffff)]);
                self.net_ok(r);
                self.done();
            }
            Shim::SockName => {
                let r = self.win32(Func::getsockname, vec![a, b, c]);
                self.net_ok(r);
                self.done();
            }
            Shim::SockError => {
                self.store(Loc::Mem(b, 0), V::K(0));
                let n = self.scratch(1);
                self.store(n, V::K(4));
                let n = self.addr(n);
                let r = self.win32(Func::getsockopt, vec![a, V::K(SOL_SOCKET), V::K(SO_ERROR), b, n]);
                self.net_ok(r);
                let (e, none) = (self.load(Loc::Mem(b, 0)), self.label());
                self.put(Op::Br(Cc::E, e, V::K(0), none));
                let e = self.rt(Rt::Win(Shim::NetCode), vec![e]);
                let e = self.calc(Bin::Sub, V::K(0), e);
                self.store(Loc::Mem(b, 0), e);
                self.put(Op::Label(none));
                self.done();
            }
            Shim::SockWait(send) => {
                // `struct timeval` milisaniyeye.
                let (s, us, t) = (self.load(Loc::Mem(b, 0)), self.load(Loc::Mem(b, 8)), self.scratch(1));
                let (s, ms) = (self.calc(Bin::Mul, s, V::K(1000)), self.calc(Bin::Div, us, V::K(1000)));
                let ms = self.calc(Bin::Add, s, ms);
                self.store(t, ms);
                let t = self.addr(t);
                let name = V::K(if send { SO_SNDTIMEO } else { SO_RCVTIMEO });
                let r = self.win32(Func::setsockopt, vec![a, V::K(SOL_SOCKET), name, t, V::K(4)]);
                self.net_ok(r);
                self.done();
            }
            Shim::SockQuick => {
                let t = self.scratch(1);
                self.store(t, b);
                let t = self.addr(t);
                let r = self.win32(Func::ioctlsocket, vec![a, V::K(FIONBIO), t]);
                self.net_ok(r);
                self.done();
            }
            Shim::Shut => {
                // SD_SEND = 1, Linux'taki SHUT_WR gibi.
                let r = self.win32(Func::shutdown, vec![a, V::K(1)]);
                self.net_ok(r);
                self.done();
            }
            Shim::SockClose => {
                self.win(Func::closesocket, vec![a]);
                self.done();
            }
            Shim::Send => {
                let n = self.small(c);
                let r = self.win32(Func::send, vec![a, b, n, V::K(0)]);
                self.net_ok(r);
                self.put(Op::Ret(r, V::K(0)));
            }
            Shim::Recv(now) => {
                let (l, some, ms) = (self.scratch(2), self.label(), self.tmp());
                self.put(Op::Mov(ms, V::K(0)));
                if !now {
                    // Soketin okuma süresi; 0 sınırsızdır.
                    let limited = self.label();
                    self.store(l, V::K(0));
                    self.store(l.at(1), V::K(4));
                    let (t, n) = (self.addr(l), self.addr(l.at(1)));
                    let r = self.win32(Func::getsockopt, vec![a, V::K(SOL_SOCKET), V::K(SO_RCVTIMEO), t, n]);
                    self.net_ok(r);
                    let t = self.load(l);
                    self.put(Op::Mov(ms, t));
                    self.put(Op::Br(Cc::Ne, t, V::K(0), limited));
                    self.put(Op::Mov(ms, V::K(-1)));
                    self.put(Op::Label(limited));
                }
                self.store(l, a);
                self.store(l.at(1), V::K(READABLE));
                let p = self.addr(l);
                let r = self.win32(Func::WSAPoll, vec![p, V::K(1), V::R(ms)]);
                self.put(Op::Br(Cc::Ne, r, V::K(0), some));
                self.put(Op::Ret(V::K(-EAGAIN), V::K(0)));
                self.put(Op::Label(some));
                let n = self.small(c);
                let r = self.win32(Func::recv, vec![a, b, n, V::K(0)]);
                self.net_ok(r);
                self.put(Op::Ret(r, V::K(0)));
            }
            Shim::Accept => {
                let (s, ok) = (self.win(Func::accept, vec![a, V::K(0), V::K(0)]), self.label());
                self.put(Op::Br(Cc::Ne, s, V::K(-1), ok));
                self.net_fail();
                self.put(Op::Label(ok));
                self.rt(Rt::Win(Shim::SockQuick), vec![s, V::K(0)]);
                // HANDLE_FLAG_INHERIT: başlatılan programa geçmesin.
                self.win(Func::SetHandleInformation, vec![s, V::K(1), V::K(0)]);
                self.put(Op::Ret(s, V::K(0)));
            }
            Shim::Ready => self.win_ready_body(a, b),
            Shim::Poll => self.win_poll_body(a, b, c),
            Shim::Servers => self.win_servers_body(),
            Shim::Roots => self.win_roots_body(),
            Shim::AskRoot => self.win_ask_root_body(a, b, c),
            _ => unreachable!("iç hata: ağ yordamı değil"),
        }
    }

    /// Ağ kütüphanesi ilk sokette açılır. Açılırken başka görevden istenen soketi Windows bazen geri çevirir (`WSASYSCALLFAILURE`), bu yüzden önce
    /// soketi deneyip sonra açmak olmaz: açılışın bittiğini görmeyen her görev `WSAStartup`ı kendisi çağırır; yinelenebilir ve açılış bitene dek döner.
    fn win_socket_body(&mut self, family: V, kind: V) {
        let (s, ok, open) = (self.tmp(), self.label(), self.label());
        let opened = self.win_shared(NET_OPEN);
        let o = self.load(opened);
        self.put(Op::Br(Cc::Ne, o, V::K(0), open));
        // `WSADATA` 408 bayttır; içindekilere bakılmaz. Sonuç hata kodunun kendisidir.
        let info = self.scratch(52);
        let info = self.addr(info);
        let (c, done) = (self.win32(Func::WSAStartup, vec![V::K(0x202), info]), self.label());
        self.put(Op::Br(Cc::E, c, V::K(0), done));
        let c = self.rt(Rt::Win(Shim::NetCode), vec![c]);
        self.put(Op::Ret(c, V::K(0)));
        self.put(Op::Label(done));
        self.store(opened, V::K(1));
        self.put(Op::Label(open));
        let one = self.bit(Bit::And, kind, V::K(15));
        let r = self.win(Func::WSASocketW, vec![family, one, V::K(0), V::K(0), V::K(0), V::K(FLAGS)]);
        self.put(Op::Mov(s, r));
        self.put(Op::Br(Cc::Ne, r, V::K(-1), ok));
        self.net_fail();
        self.put(Op::Label(ok));
        let (quick, waits) = (self.bit(Bit::And, kind, V::K(NONBLOCK)), self.label());
        self.put(Op::Br(Cc::E, quick, V::K(0), waits));
        self.rt(Rt::Win(Shim::SockQuick), vec![V::R(s), V::K(1)]);
        self.put(Op::Label(waits));
        self.put(Op::Ret(V::R(s), V::K(0)));
    }

    /// Başlayan bağlantı `ms` içinde sonuçlandı mı: 1, 0; sonucun kendisi `SockError`dadır.
    fn win_ready_body(&mut self, s: V, ms: V) {
        // İki `fd_set` (sayı, soketler): yazılabilir olan ve hata veren; sonra `timeval` (iki 32 bit).
        let l = self.scratch(5);
        for i in [0, 2] {
            self.store(l.at(i), V::K(1));
            self.store(l.at(i + 1), s);
        }
        let (sec, rest) = (self.calc(Bin::Div, ms, V::K(1000)), self.calc(Bin::Mod, ms, V::K(1000)));
        let us = self.calc(Bin::Mul, rest, V::K(1000 << 32));
        let t = self.bit(Bit::Or, sec, us);
        self.store(l.at(4), t);
        let [w, e, t] = [0, 2, 4].map(|i| self.addr(l.at(i)));
        let r = self.win32(Func::select, vec![V::K(0), V::K(0), w, e, t]);
        self.net_ok(r);
        self.put(Op::Ret(r, V::K(0)));
    }

    /// `ppoll`un sunucuda kullanılan kadarı: yalnız okunabilirlik beklenir, hazır olanın sonuç alanı 1 olur. Linux'un girdisi 8 bayttır
    /// (numara, istenen, gelen), Windows'unki 16; numarası eksi olan girdi Windows'a verilmez.
    fn win_poll_body(&mut self, list: V, n: V, time: V) {
        let bytes = self.calc(Bin::Mul, n, V::K(16));
        let (all, ms, i, m) = (self.rt(Rt::Alloc, vec![bytes]), self.tmp(), self.tmp(), self.tmp());
        let go = self.label();
        self.put(Op::Mov(ms, V::K(-1)));
        self.put(Op::Br(Cc::E, time, V::K(0), go));
        let (s, ns) = (self.load(Loc::Mem(time, 0)), self.load(Loc::Mem(time, 8)));
        let (s, ns) = (self.calc(Bin::Mul, s, V::K(1000)), self.calc(Bin::Div, ns, V::K(1_000_000)));
        let s = self.calc(Bin::Add, s, ns);
        let s = self.small(s);
        self.put(Op::Mov(ms, s));
        self.put(Op::Label(go));
        let got = self.tmp();
        for back in [false, true] {
            let (top, end, next) = (self.label(), self.label(), self.label());
            self.put(Op::Mov(i, V::K(0)));
            self.put(Op::Mov(m, V::K(0)));
            self.put(Op::Label(top));
            self.put(Op::Br(Cc::Ge, V::R(i), n, end));
            let o = self.calc(Bin::Mul, V::R(i), V::K(8));
            let from = self.off(list, o);
            self.step(i, V::K(1));
            let e = self.load(from);
            let fd = self.bit(Bit::And, e, V::K(0xffff_ffff));
            self.put(Op::Br(Cc::E, fd, V::K(0xffff_ffff), top));
            let o = self.calc(Bin::Mul, V::R(m), V::K(16));
            let to = self.off(all, o);
            self.step(m, V::K(1));
            if back {
                let r = self.load(to.at(1));
                let r = self.bit(Bit::Shr, r, V::K(16));
                let r = self.bit(Bit::And, r, V::K(0xffff));
                self.put(Op::Br(Cc::E, r, V::K(0), next));
                let e = self.bit(Bit::Or, e, V::K(1 << 48));
                self.store(from, e);
                self.put(Op::Label(next));
            } else {
                let e = self.bit(Bit::And, e, V::K(0xffff_ffff_ffff));
                self.store(from, e);
                self.store(to, fd);
                self.store(to.at(1), V::K(READABLE));
            }
            self.put(Op::Jmp(top));
            self.put(Op::Label(end));
            if !back {
                let r = self.win32(Func::WSAPoll, vec![all, V::R(m), V::R(ms)]);
                self.put(Op::Mov(got, r));
            }
        }
        self.rt(Rt::Free, vec![all, bytes]);
        self.net_ok(V::R(got));
        self.put(Op::Ret(V::R(got), V::K(0)));
    }

    // ---- ayarlar ----

    fn literal(&mut self, s: &str) -> V {
        let (d, k) = (self.tmp(), self.str(s));
        self.put(Op::Str(d, k));
        V::R(d)
    }

    /// Kurulan metin; hiç kurulmadıysa boş metin.
    fn give_text(&mut self, out: u32) {
        let some = self.label();
        self.put(Op::Br(Cc::Ne, V::R(out), V::K(0), some));
        let none = self.literal("");
        self.put(Op::Mov(out, none));
        self.put(Op::Label(some));
        self.put(Op::Ret(V::R(out), V::K(0)));
    }

    /// Yeni metin parçası ve ilk baytı; baytlarını çağıran yazar.
    fn part(&mut self, n: V) -> (V, V) {
        let part = self.rt(Rt::NewText, vec![n]);
        let to = self.calc(Bin::Add, part, V::K(8));
        (part, to)
    }

    /// Ad sunucuları, `resolv.conf` yazımıyla.
    fn win_servers_body(&mut self) {
        // `FIXED_INFO`: ad ve etki alanı adı 264 bayt, işaretçi, sonra ilk `IP_ADDR_STRING` (sonraki, sıfırla biten adres).
        const FIRST: i64 = 272;
        let (out, at, n, size) = (self.tmp(), self.tmp(), self.tmp(), self.scratch(1));
        let [end, top, count, counted, next] = [(); 5].map(|_| self.label());
        self.put(Op::Mov(out, V::K(0)));
        self.store(size, V::K(0));
        let p = self.addr(size);
        self.win(Func::GetNetworkParams, vec![V::K(0), p]);
        let bytes = self.load(size);
        let bytes = self.calc(Bin::Add, bytes, V::K(4096));
        self.store(size, bytes);
        let info = self.rt(Rt::Alloc, vec![bytes]);
        let r = self.win32(Func::GetNetworkParams, vec![info, p]);
        self.put(Op::Br(Cc::Ne, r, V::K(0), end));
        let first = self.calc(Bin::Add, info, V::K(FIRST));
        self.put(Op::Mov(at, first));
        self.put(Op::Label(top));
        let text = self.calc(Bin::Add, V::R(at), V::K(8));
        self.put(Op::Mov(n, V::K(0)));
        self.put(Op::Label(count));
        let q = self.calc(Bin::Add, text, V::R(n));
        let b = self.byte(q);
        self.put(Op::Br(Cc::E, b, V::K(0), counted));
        self.step(n, V::K(1));
        self.put(Op::Jmp(count));
        self.put(Op::Label(counted));
        self.put(Op::Br(Cc::E, V::R(n), V::K(0), next));
        let (part, to) = self.part(V::R(n));
        self.copy_bytes(to, text, V::R(n));
        let last = self.off(to, V::R(n));
        self.store(last, V::K(0));
        let [head, tail] = ["nameserver ", "\n"].map(|s| self.str(s));
        let s = self.append(V::R(out), &[Piece::Lit(head), Piece::Str(part), Piece::Lit(tail)]);
        self.put(Op::Mov(out, s));
        self.rt(Rt::DropText, vec![part]);
        self.put(Op::Label(next));
        let v = self.load(Loc::Mem(V::R(at), 0));
        self.put(Op::Mov(at, v));
        self.put(Op::Br(Cc::Ne, v, V::K(0), top));
        self.put(Op::Label(end));
        self.rt(Rt::Free, vec![info, bytes]);
        self.give_text(out);
    }

    /// `CERT_CONTEXT`i PEM olarak metnin sonuna ekler.
    fn pem(&mut self, out: u32, cert: V) {
        let (der, n, size, skip) = (self.load(Loc::Mem(cert, 8)), self.tmp(), self.scratch(1), self.label());
        self.put(Op::LoadN(n, cert, 16, Num::U32));
        self.store(size, V::K(0));
        let at = self.addr(size);
        // Biçim 0: başlıklı taban64. İlk çağrı boyu verir, sondaki sıfırla birlikte.
        let ok = self.win32(Func::CryptBinaryToStringA, vec![der, V::R(n), V::K(0), V::K(0), at]);
        self.put(Op::Br(Cc::E, ok, V::K(0), skip));
        let len = self.load(size);
        let len = self.calc(Bin::Sub, len, V::K(1));
        let (part, to) = self.part(len);
        self.win(Func::CryptBinaryToStringA, vec![der, V::R(n), V::K(0), to, at]);
        let last = self.off(to, len);
        self.store(last, V::K(0));
        let s = self.append(V::R(out), &[Piece::Str(part)]);
        self.put(Op::Mov(out, s));
        self.rt(Rt::DropText, vec![part]);
        self.put(Op::Label(skip));
    }

    /// Windows'un güvendiği kök sertifikalar.
    fn win_roots_body(&mut self) {
        let (out, cert, name) = (self.tmp(), self.tmp(), self.scratch(2));
        let (top, end, close) = (self.label(), self.label(), self.label());
        self.put(Op::Mov(out, V::K(0)));
        self.store(name, V::K(b"ROOT".iter().rev().fold(0, |x, c| x << 16 | *c as i64)));
        self.store(name.at(1), V::K(0));
        let p = self.addr(name);
        let store = self.win(Func::CertOpenSystemStoreW, vec![V::K(0), p]);
        self.put(Op::Br(Cc::E, store, V::K(0), end));
        self.put(Op::Mov(cert, V::K(0)));
        self.put(Op::Label(top));
        // Öncekini kendisi bırakır.
        let c = self.win(Func::CertEnumCertificatesInStore, vec![store, V::R(cert)]);
        self.put(Op::Mov(cert, c));
        self.put(Op::Br(Cc::E, c, V::K(0), close));
        self.pem(out, V::R(cert));
        self.put(Op::Jmp(top));
        self.put(Op::Label(close));
        self.win(Func::CertCloseStore, vec![store, V::K(0)]);
        self.put(Op::Label(end));
        self.give_text(out);
    }

    /// Zincirin (her sertifika: 3 bayt boy, DER) kökü, Windows onu yeni indirse de. Açıklaması: `crate::windows::ask_root`.
    fn win_ask_root_body(&mut self, chain: V, n: V, ms: V) {
        const X509: i64 = 1;
        const MEMORY: i64 = 2;
        const ALWAYS: i64 = 4;
        const NO_AIA: i64 = 0x2000;
        let (out, at, leaf) = (self.tmp(), self.tmp(), self.scratch(1));
        let [top, added, rest, close, end, bad] = [(); 6].map(|_| self.label());
        self.put(Op::Mov(out, V::K(0)));
        self.put(Op::Br(Cc::E, ms, V::K(0), end));
        let store = self.win(Func::CertOpenStore, vec![V::K(MEMORY), V::K(0), V::K(0), V::K(0), V::K(0)]);
        self.put(Op::Br(Cc::E, store, V::K(0), end));
        self.store(leaf, V::K(0));
        let slot = self.addr(leaf);
        let stop = self.calc(Bin::Add, chain, n);
        self.put(Op::Mov(at, chain));
        self.put(Op::Label(top));
        let left = self.calc(Bin::Sub, stop, V::R(at));
        self.put(Op::Br(Cc::Lt, left, V::K(3), added));
        let mut len = V::K(0);
        for i in 0..3 {
            let q = self.calc(Bin::Add, V::R(at), V::K(i));
            let b = self.byte(q);
            let x = self.calc(Bin::Mul, len, V::K(256));
            len = self.calc(Bin::Add, x, b);
        }
        self.step(at, V::K(3));
        let left = self.calc(Bin::Sub, stop, V::R(at));
        self.put(Op::Br(Cc::Gt, len, left, bad));
        // İlk sertifika sunucununkidir.
        let (first, given, other) = (self.calc(Bin::Sub, V::R(at), chain), self.tmp(), self.label());
        self.put(Op::Mov(given, slot));
        self.put(Op::Br(Cc::E, first, V::K(3), other));
        self.put(Op::Mov(given, V::K(0)));
        self.put(Op::Label(other));
        self.win(Func::CertAddEncodedCertificateToStore, vec![store, V::K(X509), V::R(at), len, V::K(ALWAYS), V::R(given)]);
        self.step(at, len);
        self.put(Op::Jmp(top));
        self.put(Op::Label(added));
        let l = self.load(leaf);
        self.put(Op::Br(Cc::E, l, V::K(0), close));

        // "1.3.6.1.5.5.7.3.1": sunucu sertifikası olarak kullanım.
        let usage = self.scratch(4);
        let text = b"1.3.6.1.5.5.7.3.1\0\0\0\0\0\0\0";
        for (i, w) in text.chunks(8).enumerate() {
            self.store(usage.at(i as u32), V::K(i64::from_le_bytes(w.try_into().unwrap())));
        }
        let p = self.addr(usage);
        self.store(usage.at(3), p);
        let usage = self.addr(usage.at(3));
        // `CERT_CHAIN_PARA`: boy, istenen kullanım (hepsi, sayı, adlar), kural (3 sözcük), bekleme sınırı; gerisi sıfır.
        let query = self.scratch(12);
        for (i, v) in [V::K(96), V::K(0), V::K(1), usage, V::K(0), V::K(0), V::K(0), ms].into_iter().chain([V::K(0); 4]).enumerate() {
            self.store(query.at(i as u32), v);
        }
        let (query, found) = (self.addr(query), self.scratch(1));
        self.store(found, V::K(0));
        let to = self.addr(found);
        let ok = self.win32(Func::CertGetCertificateChain, vec![V::K(0), l, V::K(0), store, query, V::K(NO_AIA), V::K(0), to]);
        self.put(Op::Br(Cc::E, ok, V::K(0), rest));
        // Zincir ve öğeleri: (boy, hata) (bilgi, sayı) (adresler). Hatasız ilk yolun son sertifikası köktür.
        let all = self.load(found);
        let free = self.label();
        let e = self.load(Loc::Mem(all, 0));
        let e = self.bit(Bit::Shr, e, V::K(32));
        self.put(Op::Br(Cc::Ne, e, V::K(0), free));
        let mut from = all;
        for _ in 0..2 {
            let count = self.load(Loc::Mem(from, 8));
            let count = self.bit(Bit::Shr, count, V::K(32));
            self.put(Op::Br(Cc::E, count, V::K(0), free));
            let (list, o) = (self.load(Loc::Mem(from, 16)), self.calc(Bin::Mul, count, V::K(8)));
            let q = self.calc(Bin::Add, list, o);
            from = self.load(Loc::Mem(q, -8));
        }
        let cert = self.load(Loc::Mem(from, 8));
        self.pem(out, cert);
        self.put(Op::Label(free));
        self.win(Func::CertFreeCertificateChain, vec![all]);
        self.put(Op::Label(rest));
        self.put(Op::Label(bad));
        let (l, none) = (self.load(leaf), self.label());
        self.put(Op::Br(Cc::E, l, V::K(0), none));
        self.win(Func::CertFreeCertificateContext, vec![l]);
        self.put(Op::Label(none));
        self.put(Op::Label(close));
        self.win(Func::CertCloseStore, vec![store, V::K(0)]);
        self.put(Op::Label(end));
        self.give_text(out);
    }
}
