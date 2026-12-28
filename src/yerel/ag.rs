//! Web sunucusunun bağlantı katmanı ve adres kodlaması. Davranış sanal makineninkidir (`kutuphane/ag.rs`: olaylar, sınırlar,
//! metinler oradan alınır); HTTP kuralları iki yolda da `standart/web.ent`tedir.
//!
//! Sanal makine okumayı iş parçacıklarına verir; burada tek akış yeter: `ağBekle` açık bağlantıların hepsini `poll` ile birden
//! bekler, geleni okur ve biri tamamlanınca olayını döndürür. Program isteği işlerken gelenler çekirdeğin tamponunda bekler.
//!
//! Sunucu numarası sunucu parçasının adresidir: durum sözcükleri, `poll` çizelgesi, bağlantılar, başlık tamponları. Yer `HEAD_ROOM`
//! kadar büyük ayrılır, yalnız dokunulan sayfa bellek harcar.

use super::ara::{Bin, Bit, Lower, Op, V};
use super::deger::{Dest, Loc, NET, Rt};
use super::sistem::Sys;
use super::x86::Cc;
use crate::kutuphane::ag::*;
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

// Linux x86-64 sistem çağrıları.
const EAGAIN: i64 = 11;
const EACCES: i64 = 13;
const EPERM: i64 = 1;
const EADDRINUSE: i64 = 98;
/// SOCK_CLOEXEC, SOCK_NONBLOCK, MSG_DONTWAIT, MSG_NOSIGNAL, MSG_MORE.
const CLOEXEC: i64 = 0x80000;
const NONBLOCK: i64 = 0x800;
const DONTWAIT: i64 = 0x40;
const NOSIGNAL: i64 = 0x4000;
const MORE: i64 = 0x8000;

/// Okunan bağlantılar; sonuncusu yalnız "sunucu meşgul" yanıtı içindir.
const SLOTS: i64 = MAX_READERS as i64 + 1;
// Sunucunun sözcükleri: zincirde sonraki, dinleyen, port, yanıt bekleyen bağlantı (0: yok), taramanın başlayacağı yer.
const LINK: i32 = 0;
const FD: i32 = 8;
const PORT: i32 = 16;
const HELD: i32 = 24;
const TURN: i32 = 32;
/// `struct pollfd` dizisi: dinleyen, sonra bağlantılar.
const POLLS: i64 = 64;
const CONNS: i64 = POLLS + 8 * (SLOTS + 1);
const CONN: i64 = 96;
const HEADS: i64 = CONNS + CONN * SLOTS;
const HEAD_ROOM: i64 = (MAX_HEAD + CHUNK + 16) as i64;
const SIZE: i64 = HEADS + HEAD_ROOM * SLOTS;
// Bağlantının sözcükleri. `C_START..C_END` son olayın metni, `C_REST` gövdenin gelmiş kısmının başı, `C_BUF` gövdenin yeri.
const C_STATE: i32 = 0;
const C_FD: i32 = 8;
const C_COUNT: i32 = 16;
const C_HEAD: i32 = 24;
const C_START: i32 = 32;
const C_SCAN: i32 = 40;
const C_END: i32 = 48;
const C_REST: i32 = 56;
const C_BUF: i32 = 64;
const C_NEED: i32 = 72;
const C_DEADLINE: i32 = 80;
const C_HEAD_ONLY: i32 = 88;
// Bağlantının durumu.
const EMPTY: i64 = 0;
const READ_HEAD: i64 = 1;
const READ_BODY: i64 = 2;
/// Olayı programa verildi.
const WAITS: i64 = 3;
/// Yanıtlandı; istemcinin kapatması bekleniyor.
const LINGER: i64 = 4;

impl Lower<'_> {
    pub fn net_native(&mut self, n: Native, args: &[E]) -> Option<V> {
        Some(match n {
            Native::AgPort => {
                let s = self.expr(&args[0]);
                self.load(Loc::Mem(s, PORT))
            }
            Native::AgBekle => {
                let s = self.expr(&args[0]);
                self.put(Op::Flush);
                self.rt(Rt::NetWait, vec![s])
            }
            Native::AgGovde => {
                let vs = self.in_order(args);
                self.rt(Rt::NetBody, vs)
            }
            Native::AgYanitla => {
                let vs = self.in_order(args);
                self.rt(Rt::NetReply, vs)
            }
            Native::AgBoy => {
                let s = self.expr(&args[0]);
                self.load(Loc::Mem(s, 0))
            }
            _ => return None,
        })
    }

    /// Metin veren yerleşikler.
    pub fn net_text(&mut self, n: Native, args: &[E]) -> Option<V> {
        let k = match n {
            Native::UrlKodla => Rt::UrlEncode,
            Native::UrlCoz => Rt::UrlDecode,
            Native::AgMetin => Rt::NetText,
            _ => return self.socket_text(n, args),
        };
        let vs = self.in_order(args);
        Some(self.rt(k, vs))
    }

    fn in_order(&mut self, args: &[E]) -> Vec<V> {
        (0..args.len())
            .map(|i| {
                let later: Vec<&E> = args[i + 1..].iter().collect();
                self.operand(&args[i], &later)
            })
            .collect()
    }

    /// `ağDinle`: sunucu `d`ye, `AğHatası` hata bölgesine ve `bad`e.
    pub fn listen_call(&mut self, args: &[E], e: &E, d: Dest, bad: u32) {
        let (Dest::Split(v, None, Some(err)), Ty::Enum(r)) = (d, &e.ty) else { unreachable!("iç hata: ağ sonucu") };
        self.helper(Rt::NetFail);
        let port = self.expr(&args[0]);
        let ((s, code), ok) = (self.rt2(Rt::NetListen, vec![port]), self.label());
        self.put(Op::Br(Cc::E, code, V::K(0), ok));
        let at = self.addr(err);
        self.rt(Rt::NetError, vec![at, port, code]);
        self.start_trace(&self.c.enums[*r as usize].variants[1].fields[0].1, err, e.span);
        self.put(Op::Jmp(bad));
        self.put(Op::Label(ok));
        self.put(Op::Mov(v, s));
    }

    /// `AğHatası` değerini boş bölgeye kurar.
    pub fn net_error_body(&mut self, at: V, port: V, code: V) {
        let (l, end) = (Loc::Mem(at, 0), self.label());
        self.store(l.at(1), port);
        for (codes, tag) in [(&[EADDRINUSE][..], 0), (&[EACCES, EPERM][..], 1)] {
            self.store(l, V::K(tag));
            codes.iter().for_each(|c| self.put(Op::Br(Cc::E, code, V::K(*c), end)));
        }
        self.store(l, V::K(2));
        // Linux karşılığı olmayan kod: `windows_dosya.rs`, `RAW`.
        let code = if self.windows {
            let (raw, known) = (self.tmp(), self.label());
            self.put(Op::Mov(raw, code));
            self.put(Op::Br(Cc::Lt, code, V::K(10_000), known));
            self.step(raw, V::K(super::windows_dosya::RAW));
            self.put(Op::Label(known));
            V::R(raw)
        } else {
            code
        };
        let t = self.rt(Rt::ErrorText, vec![code]);
        self.store(l.at(2), t);
        self.put(Op::Label(end));
    }

    /// 16 bitlik sayının baytlarını yer değiştirir (ağ sırası).
    fn swap16(&mut self, v: V) -> V {
        let (lo, hi) = (self.bit(Bit::And, v, V::K(255)), self.bit(Bit::Shr, v, V::K(8)));
        let lo = self.calc(Bin::Mul, lo, V::K(256));
        self.calc(Bin::Add, lo, hi)
    }

    fn option(&mut self, fd: V, name: i64, at: V, size: i64) {
        self.sys(Sys::Setsockopt, vec![fd, V::K(1), V::K(name), at, V::K(size)]);
    }

    /// (sunucu, hata kodu)
    pub fn net_listen_body(&mut self, port: V) {
        let (code, fail, close) = (self.tmp(), self.label(), self.label());
        let fd = self.sys_ok(Sys::Socket, vec![V::K(2), V::K(1 | CLOEXEC | NONBLOCK), V::K(0)], code, fail);
        let l = self.scratch(3);
        let at = self.addr(l);
        // SO_REUSEADDR: yeniden başlatılan sunucu, kapanmakta olan eski bağlantılar yüzünden "port kullanımda" demesin (`windows_ag.rs`).
        if !self.windows {
            self.store(l, V::K(1));
            self.option(fd, 2, at, 4);
        }
        let p = self.swap16(port);
        let p = self.calc(Bin::Mul, p, V::K(1 << 16));
        let name = self.calc(Bin::Add, p, V::K(i64::from_le_bytes([2, 0, 0, 0, 127, 0, 0, 1])));
        self.store(l, name);
        self.store(l.at(1), V::K(0));
        self.sys_ok(Sys::Bind, vec![fd, at, V::K(16)], code, close);
        self.sys_ok(Sys::Listen, vec![fd, V::K(4096)], code, close);
        self.store(l.at(2), V::K(16));
        let size = self.addr(l.at(2));
        self.sys_ok(Sys::Getsockname, vec![fd, at, size], code, close);
        let w = self.load(l);
        let w = self.bit(Bit::Shr, w, V::K(16));
        let w = self.bit(Bit::And, w, V::K(0xffff));
        let port = self.swap16(w);
        let s = self.tmp();
        self.put(Op::Mmap(s, V::K(SIZE)));
        let s = V::R(s);
        self.store(Loc::Mem(s, FD), fd);
        self.store(Loc::Mem(s, PORT), port);
        let all = self.servers();
        let next = self.load(all);
        self.store(Loc::Mem(s, LINK), next);
        self.store(all, s);
        self.put(Op::Ret(s, V::K(0)));
        self.put(Op::Label(close));
        self.close_socket(fd);
        self.put(Op::Label(fail));
        self.put(Op::Ret(V::K(0), V::R(code)));
    }

    /// Bu akışın sunucularının zinciri.
    fn servers(&mut self) -> Loc {
        let h = self.tmp();
        self.put(Op::HeapAddr(h));
        Loc::Mem(V::R(h), 0).at(NET)
    }

    /// Durmayan saat, milisaniye.
    pub fn now(&mut self) -> V {
        let t = self.scratch(2);
        let at = self.addr(t);
        self.sys(Sys::ClockGettime, vec![V::K(1), at]);
        let (s, n) = (self.load(t), self.load(t.at(1)));
        let (s, n) = (self.calc(Bin::Mul, s, V::K(1000)), self.calc(Bin::Div, n, V::K(1_000_000)));
        self.calc(Bin::Add, s, n)
    }

    /// Olay bekler: en çok `ms` milisaniye, eksiyse süresiz.
    pub fn poll(&mut self, list: V, n: V, ms: V) -> V {
        let (t, at, go) = (self.scratch(2), self.tmp(), self.label());
        self.put(Op::Mov(at, V::K(0)));
        self.put(Op::Br(Cc::Lt, ms, V::K(0), go));
        let (s, rest) = (self.calc(Bin::Div, ms, V::K(1000)), self.calc(Bin::Mod, ms, V::K(1000)));
        self.store(t, s);
        let ns = self.calc(Bin::Mul, rest, V::K(1_000_000));
        self.store(t.at(1), ns);
        let p = self.addr(t);
        self.put(Op::Mov(at, p));
        self.put(Op::Label(go));
        self.sys(Sys::Ppoll, vec![list, n, V::R(at), V::K(0), V::K(0)])
    }

    fn conn(&mut self, s: V, i: V) -> V {
        let o = self.calc(Bin::Mul, i, V::K(CONN));
        let c = self.calc(Bin::Add, s, o);
        self.calc(Bin::Add, c, V::K(CONNS))
    }

    /// Bağlantının süresi `ms` sonra dolar.
    fn until(&mut self, c: V, now: V, ms: u64) {
        let t = self.calc(Bin::Add, now, V::K(ms as i64));
        self.store(Loc::Mem(c, C_DEADLINE), t);
    }

    pub fn net_close_body(&mut self, c: V) {
        let fd = self.load(Loc::Mem(c, C_FD));
        self.close_socket(fd);
        self.free_buf(c);
        self.store(Loc::Mem(c, C_STATE), V::K(EMPTY));
    }

    fn free_buf(&mut self, c: V) {
        let (b, none) = (self.load(Loc::Mem(c, C_BUF)), self.label());
        self.put(Op::Br(Cc::E, b, V::K(0), none));
        let n = self.load(Loc::Mem(c, C_NEED));
        let n = self.calc(Bin::Add, n, V::K(8));
        self.put(Op::Munmap(b, n));
        self.store(Loc::Mem(c, C_BUF), V::K(0));
        self.put(Op::Label(none));
    }

    /// Bağlantıdan okur; veri geldiyse bayt sayısı. Şimdilik veri yoksa `later`e, bağlantı bittiyse `gone`a.
    fn receive(&mut self, c: V, to: V, room: V, later: u32, gone: u32) -> V {
        let fd = self.load(Loc::Mem(c, C_FD));
        let n = self.sys(Sys::Recvfrom, vec![fd, to, room, V::K(DONTWAIT), V::K(0), V::K(0)]);
        self.put(Op::Br(Cc::E, n, V::K(-EAGAIN), later));
        self.put(Op::Br(Cc::Le, n, V::K(0), gone));
        n
    }

    /// Yeni bağlantı: yer bulunur. Okunan bağlantı sınırı doluysa son yere konur ve o yerin sırası döner; öbür durumda -1.
    pub fn net_accept_body(&mut self, s: V, now: V) {
        let (none, i, top, look, take, old) = (self.label(), self.tmp(), self.label(), self.label(), self.label(), self.tmp());
        let l = self.load(Loc::Mem(s, FD));
        let fd = self.sys(Sys::Accept4, vec![l, V::K(0), V::K(0), V::K(CLOEXEC)]);
        self.put(Op::Br(Cc::Lt, fd, V::K(0), none));
        // SO_SNDTIMEO: okumayan istemci yazmayı en çok bu kadar bekletir.
        let t = self.scratch(2);
        self.store(t, V::K(TIMEOUT_MS as i64 / 1000));
        self.store(t.at(1), V::K(0));
        let at = self.addr(t);
        self.option(fd, 21, at, 16);
        // Boş yer; yoksa yanıtlanmış, kapanması beklenen bir bağlantının yeri.
        self.put(Op::Mov(old, V::K(-1)));
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Ge, V::R(i), V::K(SLOTS - 1), look));
        let c = self.conn(s, V::R(i));
        let (st, next) = (self.load(Loc::Mem(c, C_STATE)), self.label());
        self.put(Op::Br(Cc::E, st, V::K(EMPTY), take));
        self.put(Op::Br(Cc::Ne, st, V::K(LINGER), next));
        self.put(Op::Mov(old, V::R(i)));
        self.put(Op::Label(next));
        self.step(i, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(look));
        self.put(Op::Br(Cc::Lt, V::R(old), V::K(0), take));
        self.put(Op::Mov(i, V::R(old)));
        self.put(Op::Label(take));
        let (c, fresh) = (self.conn(s, V::R(i)), self.label());
        let st = self.load(Loc::Mem(c, C_STATE));
        self.put(Op::Br(Cc::E, st, V::K(EMPTY), fresh));
        self.rt(Rt::NetClose, vec![c]);
        self.put(Op::Label(fresh));
        let o = self.calc(Bin::Mul, V::R(i), V::K(HEAD_ROOM));
        let o = self.calc(Bin::Add, o, V::K(HEADS));
        let head = self.calc(Bin::Add, s, o);
        for (k, v) in [
            (C_STATE, V::K(READ_HEAD)),
            (C_FD, fd),
            (C_COUNT, V::K(0)),
            (C_HEAD, head),
            (C_START, head),
            (C_SCAN, head),
            (C_BUF, V::K(0)),
            (C_HEAD_ONLY, V::K(0)),
        ] {
            self.store(Loc::Mem(c, k), v);
        }
        self.until(c, now, TIMEOUT_MS);
        self.put(Op::Br(Cc::Lt, V::R(i), V::K(SLOTS - 1), none));
        self.put(Op::Ret(V::R(i), V::K(0)));
        self.put(Op::Label(none));
        self.put(Op::Ret(V::K(-1), V::K(0)));
    }

    /// Başlık bitti mi (boş satır)? Bittiyse metnin ve gövdenin yeri yazılır. Kaldığı yerden sürer: `C_SCAN`.
    pub fn net_scan_body(&mut self, c: V) {
        let field = |k| Loc::Mem(c, k);
        let (head, n, start) = (self.load(field(C_HEAD)), self.load(field(C_COUNT)), self.tmp());
        let (end, p) = (self.calc(Bin::Add, head, n), self.tmp());
        let v = self.load(field(C_SCAN));
        self.put(Op::Mov(p, v));
        let v = self.load(field(C_START));
        self.put(Op::Mov(start, v));
        let [top, line, next, more, found] = [(); 5].map(|_| self.label());
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Ae, V::R(p), end, more));
        let b = self.byte(V::R(p));
        // Baştaki boş satırlar başlık sonu sayılmaz.
        self.put(Op::Br(Cc::Ne, V::R(p), V::R(start), line));
        let lead = self.label();
        self.put(Op::Br(Cc::E, b, V::K(b'\r' as i64), lead));
        self.put(Op::Br(Cc::Ne, b, V::K(b'\n' as i64), next));
        self.put(Op::Label(lead));
        self.step(start, V::K(1));
        self.put(Op::Jmp(next));
        self.put(Op::Label(line));
        self.put(Op::Br(Cc::Ne, b, V::K(b'\n' as i64), next));
        let q = self.tmp();
        self.put(Op::Wrap(Bin::Add, q, V::R(p), V::K(1)));
        self.put(Op::Br(Cc::Ae, V::R(q), end, more));
        let b = self.byte(V::R(q));
        self.put(Op::Br(Cc::E, b, V::K(b'\n' as i64), found));
        self.put(Op::Br(Cc::Ne, b, V::K(b'\r' as i64), next));
        self.step(q, V::K(1));
        self.put(Op::Br(Cc::Ae, V::R(q), end, more));
        let b = self.byte(V::R(q));
        self.put(Op::Br(Cc::E, b, V::K(b'\n' as i64), found));
        self.put(Op::Label(next));
        self.step(p, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(more));
        self.store(field(C_SCAN), V::R(p));
        self.store(field(C_START), V::R(start));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(found));
        self.step(p, V::K(1));
        self.step(q, V::K(1));
        self.store(field(C_START), head);
        self.store(field(C_END), V::R(p));
        self.store(field(C_REST), V::R(q));
        let w = self.load(Loc::Mem(V::R(start), 0));
        let w = self.bit(Bit::And, w, V::K(0xff_ffff_ffff));
        let h = self.set(Cc::E, w, V::K(i64::from_le_bytes(*b"HEAD \0\0\0")));
        self.store(field(C_HEAD_ONLY), h);
        self.put(Op::Ret(V::K(1), V::K(0)));
    }

    /// Sıradaki olay: bağlantı * 8 + tür.
    pub fn net_wait_body(&mut self, s: V) {
        let [again, listed, sleep, built, scan, turn_done, event] = [(); 7].map(|_| self.label());
        let (i, k, wait, at, kind) = (self.tmp(), self.tmp(), self.tmp(), self.tmp(), self.tmp());
        let polls = self.calc(Bin::Add, s, V::K(POLLS));
        self.put(Op::Label(again));
        let now = self.now();
        // Kim bekleniyor, en yakın süre ne zaman doluyor?
        self.put(Op::Mov(wait, V::K(-1)));
        let l = self.load(Loc::Mem(s, FD));
        let l = self.calc(Bin::Add, l, V::K(1 << 32));
        self.store(Loc::Mem(polls, 0), l);
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Label(built));
        self.put(Op::Br(Cc::Ge, V::R(i), V::K(SLOTS), sleep));
        let c = self.conn(s, V::R(i));
        let o = self.calc(Bin::Mul, V::R(i), V::K(8));
        let entry = self.off(polls, o).at(1);
        self.store(entry, V::K(0xffff_ffff));
        let (st, live) = (self.load(Loc::Mem(c, C_STATE)), self.label());
        self.put(Op::Br(Cc::E, st, V::K(EMPTY), listed));
        self.put(Op::Br(Cc::E, st, V::K(WAITS), listed));
        self.put(Op::Br(Cc::Ne, st, V::K(READ_BODY), live));
        // Gövde başlıkla birlikte gelmiş olabilir.
        let (n, need) = (self.load(Loc::Mem(c, C_COUNT)), self.load(Loc::Mem(c, C_NEED)));
        self.put(Op::Br(Cc::Lt, n, need, live));
        self.put(Op::Mov(at, c));
        self.put(Op::Mov(kind, V::K(GOVDE)));
        self.put(Op::Jmp(event));
        self.put(Op::Label(live));
        let fd = self.load(Loc::Mem(c, C_FD));
        let fd = self.calc(Bin::Add, fd, V::K(1 << 32));
        self.store(entry, fd);
        let (end, left, some, less) = (self.load(Loc::Mem(c, C_DEADLINE)), self.tmp(), self.label(), self.label());
        self.put(Op::Wrap(Bin::Sub, left, end, now));
        self.put(Op::Br(Cc::Ge, V::R(left), V::K(0), some));
        self.put(Op::Mov(left, V::K(0)));
        self.put(Op::Label(some));
        self.put(Op::Br(Cc::Lt, V::R(wait), V::K(0), less));
        self.put(Op::Br(Cc::Ge, V::R(left), V::R(wait), listed));
        self.put(Op::Label(less));
        self.put(Op::Mov(wait, V::R(left)));
        self.put(Op::Label(listed));
        self.step(i, V::K(1));
        self.put(Op::Jmp(built));

        self.put(Op::Label(sleep));
        self.poll(polls, V::K(SLOTS + 1), V::R(wait));
        let now = self.now();
        let r = self.load(Loc::Mem(polls, 0));
        let r = self.bit(Bit::Shr, r, V::K(48));
        let quiet = self.label();
        self.put(Op::Br(Cc::E, r, V::K(0), quiet));
        let full = self.rt(Rt::NetAccept, vec![s, now]);
        self.put(Op::Br(Cc::Lt, full, V::K(0), quiet));
        self.put(Op::Mov(i, full));
        let c = self.conn(s, full);
        self.put(Op::Mov(at, c));
        self.put(Op::Mov(kind, V::K(MESGUL)));
        self.put(Op::Jmp(event));
        self.put(Op::Label(quiet));

        // Her turda başka bağlantıdan başlanır: sürekli yeni gelenler bekleyeni aç bırakmasın.
        self.put(Op::Mov(k, V::K(0)));
        self.put(Op::Label(scan));
        self.put(Op::Br(Cc::Ge, V::R(k), V::K(SLOTS), again));
        let t = self.load(Loc::Mem(s, TURN));
        let t = self.calc(Bin::Add, t, V::R(k));
        let t = self.calc(Bin::Mod, t, V::K(SLOTS));
        self.put(Op::Mov(i, t));
        self.step(k, V::K(1));
        let c = self.conn(s, V::R(i));
        self.put(Op::Mov(at, c));
        let st = self.load(Loc::Mem(c, C_STATE));
        self.put(Op::Br(Cc::E, st, V::K(EMPTY), scan));
        self.put(Op::Br(Cc::E, st, V::K(WAITS), scan));
        let o = self.calc(Bin::Mul, V::R(i), V::K(8));
        let entry = self.off(polls, o).at(1);
        let r = self.load(entry);
        let (r, ready, gone) = (self.bit(Bit::Shr, r, V::K(48)), self.label(), self.label());
        self.put(Op::Br(Cc::Ne, r, V::K(0), ready));
        let end = self.load(Loc::Mem(c, C_DEADLINE));
        self.put(Op::Br(Cc::Lt, now, end, scan));
        // Süre doldu. Hiç veri göndermemiş bağlantı (tarayıcı ön bağlantısı) sessizce kapatılır.
        self.put(Op::Mov(kind, V::K(GOVDE_GEC)));
        self.put(Op::Br(Cc::E, st, V::K(READ_BODY), event));
        self.put(Op::Br(Cc::E, st, V::K(LINGER), gone));
        let n = self.load(Loc::Mem(c, C_COUNT));
        self.put(Op::Br(Cc::E, n, V::K(0), gone));
        self.put(Op::Mov(kind, V::K(BASLIK_GEC)));
        self.put(Op::Jmp(event));

        self.put(Op::Label(ready));
        let (body, linger) = (self.label(), self.label());
        self.put(Op::Br(Cc::E, st, V::K(READ_BODY), body));
        self.put(Op::Br(Cc::E, st, V::K(LINGER), linger));
        let (head, n) = (self.load(Loc::Mem(c, C_HEAD)), self.load(Loc::Mem(c, C_COUNT)));
        let to = self.calc(Bin::Add, head, n);
        let got = self.receive(c, to, V::K(CHUNK as i64), scan, gone);
        let n = self.calc(Bin::Add, n, got);
        self.store(Loc::Mem(c, C_COUNT), n);
        self.until(c, now, TIMEOUT_MS);
        let done = self.rt(Rt::NetScan, vec![c]);
        let (whole, big) = (self.label(), self.label());
        self.put(Op::Br(Cc::Ne, done, V::K(0), whole));
        self.put(Op::Br(Cc::Lt, n, V::K(MAX_HEAD as i64), scan));
        self.put(Op::Jmp(big));
        self.put(Op::Label(whole));
        self.put(Op::Mov(kind, V::K(BASLIK)));
        let rest = self.load(Loc::Mem(c, C_REST));
        let size = self.calc(Bin::Sub, rest, head);
        self.put(Op::Br(Cc::Le, size, V::K(MAX_HEAD as i64), event));
        self.put(Op::Label(big));
        self.put(Op::Mov(kind, V::K(BASLIK_BUYUK)));
        self.put(Op::Jmp(event));

        self.put(Op::Label(body));
        let (b, n, need) = (self.load(Loc::Mem(c, C_BUF)), self.load(Loc::Mem(c, C_COUNT)), self.load(Loc::Mem(c, C_NEED)));
        let (to, room) = (self.calc(Bin::Add, b, n), self.calc(Bin::Sub, need, n));
        let got = self.receive(c, to, room, scan, gone);
        let n = self.calc(Bin::Add, n, got);
        self.store(Loc::Mem(c, C_COUNT), n);
        self.until(c, now, TIMEOUT_MS);
        self.put(Op::Br(Cc::Lt, n, need, scan));
        self.put(Op::Mov(kind, V::K(GOVDE)));
        self.put(Op::Jmp(event));

        self.put(Op::Label(linger));
        let head = self.load(Loc::Mem(c, C_HEAD));
        self.receive(c, head, V::K(CHUNK as i64), scan, gone);
        self.put(Op::Jmp(scan));
        self.put(Op::Label(gone));
        self.rt(Rt::NetClose, vec![V::R(at)]);
        self.put(Op::Jmp(scan));

        // Metin olayında baytlar geçerli UTF-8 olmalı; değilse olay türü değişir.
        self.put(Op::Label(event));
        self.put(Op::Br(Cc::Gt, V::R(kind), V::K(GOVDE), turn_done));
        let (a, b) = (self.load(Loc::Mem(V::R(at), C_START)), self.load(Loc::Mem(V::R(at), C_END)));
        let ok = self.rt(Rt::Utf8, vec![a, b]);
        self.put(Op::Br(Cc::Ne, ok, V::K(0), turn_done));
        self.step(kind, V::K(BASLIK_UTF8 - BASLIK));
        self.put(Op::Label(turn_done));
        self.store(Loc::Mem(V::R(at), C_STATE), V::K(WAITS));
        self.store(Loc::Mem(s, HELD), V::R(at));
        let next = self.calc(Bin::Add, V::R(i), V::K(1));
        self.store(Loc::Mem(s, TURN), next);
        let e = self.calc(Bin::Mul, V::R(i), V::K(8));
        let e = self.calc(Bin::Add, e, V::R(kind));
        self.put(Op::Ret(e, V::K(0)));
    }

    pub fn net_text_body(&mut self, s: V, i: V) {
        let c = self.conn(s, i);
        let (a, b) = (self.load(Loc::Mem(c, C_START)), self.load(Loc::Mem(c, C_END)));
        let n = self.calc(Bin::Sub, b, a);
        let t = self.rt(Rt::Sub, vec![a, n]);
        self.put(Op::Ret(t, V::K(0)));
    }

    pub fn net_body_body(&mut self, s: V, i: V, need: V, go: V) {
        let (c, quiet, less) = (self.conn(s, i), self.label(), self.label());
        let field = |k| Loc::Mem(c, k);
        let (head, n, rest) = (self.load(field(C_HEAD)), self.load(field(C_COUNT)), self.load(field(C_REST)));
        let (end, have) = (self.calc(Bin::Add, head, n), self.tmp());
        self.put(Op::Wrap(Bin::Sub, have, end, rest));
        self.put(Op::Br(Cc::Lt, V::R(have), need, less));
        self.put(Op::Mov(have, need));
        self.put(Op::Jmp(quiet));
        self.put(Op::Label(less));
        self.put(Op::Br(Cc::E, go, V::K(0), quiet));
        let fd = self.load(field(C_FD));
        let t = self.fixed(SURDUR);
        self.rt(Rt::NetSend, vec![fd, t, V::K(NOSIGNAL)]);
        self.put(Op::Label(quiet));
        let (b, room) = (self.tmp(), self.calc(Bin::Add, need, V::K(8)));
        self.put(Op::Mmap(b, room));
        self.copy_bytes(V::R(b), rest, V::R(have));
        let end = self.calc(Bin::Add, V::R(b), need);
        for (k, v) in
            [(C_BUF, V::R(b)), (C_NEED, need), (C_COUNT, V::R(have)), (C_START, V::R(b)), (C_END, end), (C_STATE, V::K(READ_BODY))]
        {
            self.store(field(k), v);
        }
        let now = self.now();
        self.until(c, now, TIMEOUT_MS);
        self.store(Loc::Mem(s, HELD), V::K(0));
    }

    fn fixed(&mut self, s: &str) -> V {
        let (d, k) = (self.tmp(), self.str(s));
        self.put(Op::Str(d, k));
        V::R(d)
    }

    /// Metnin baytlarını yollar; istemci gitmişse ya da okumuyorsa gerisi bırakılır.
    pub fn net_send_body(&mut self, fd: V, t: V, flags: V) {
        let ((p, end), top, done) = (self.span(t), self.label(), self.label());
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(p), end, done));
        let left = self.calc(Bin::Sub, end, V::R(p));
        let n = self.sys(Sys::Sendto, vec![fd, V::R(p), left, flags, V::K(0), V::K(0)]);
        self.put(Op::Br(Cc::Le, n, V::K(0), done));
        self.step(p, n);
        self.put(Op::Jmp(top));
        self.put(Op::Label(done));
    }

    /// Yanıtı yazar ve gönderim yönünü kapatır.
    fn answer(&mut self, c: V, head: V, body: V) {
        let (fd, n, flags, send) = (self.load(Loc::Mem(c, C_FD)), self.load(Loc::Mem(body, 0)), self.tmp(), self.label());
        // Gövde varsa başlık onunla aynı pakete girer.
        self.put(Op::Mov(flags, V::K(NOSIGNAL)));
        self.put(Op::Br(Cc::E, n, V::K(0), send));
        self.put(Op::Mov(flags, V::K(NOSIGNAL | MORE)));
        self.put(Op::Label(send));
        self.rt(Rt::NetSend, vec![fd, head, V::R(flags)]);
        self.rt(Rt::NetSend, vec![fd, body, V::K(NOSIGNAL)]);
        self.sys(Sys::Shutdown, vec![fd, V::K(1)]);
    }

    pub fn net_reply_body(&mut self, s: V, i: V, head: V, body: V) {
        let c = self.conn(s, i);
        self.answer(c, head, body);
        self.free_buf(c);
        self.store(Loc::Mem(c, C_STATE), V::K(LINGER));
        let now = self.now();
        self.until(c, now, LINGER_MS);
        self.store(Loc::Mem(s, HELD), V::K(0));
    }

    /// Panikte: yanıt bekleyen isteğe 500 yazılır, bu akışın sunucuları kapatılır.
    pub fn net_fail_body(&mut self) {
        let (all, top, end, quiet) = (self.servers(), self.label(), self.label(), self.label());
        self.put(Op::Label(top));
        let s = self.load(all);
        self.put(Op::Br(Cc::E, s, V::K(0), end));
        let c = self.load(Loc::Mem(s, HELD));
        self.put(Op::Br(Cc::E, c, V::K(0), quiet));
        let (head, body, full) = (self.fixed(PANIK_BASLIK), self.tmp(), self.label());
        let (some, none) = (self.fixed(PANIK_GOVDE), self.fixed(""));
        self.put(Op::Mov(body, some));
        let h = self.load(Loc::Mem(c, C_HEAD_ONLY));
        self.put(Op::Br(Cc::E, h, V::K(0), full));
        self.put(Op::Mov(body, none));
        self.put(Op::Label(full));
        self.answer(c, head, V::R(body));
        self.put(Op::Label(quiet));
        let (i, next, close, done) = (self.tmp(), self.label(), self.label(), self.label());
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Label(close));
        self.put(Op::Br(Cc::Ge, V::R(i), V::K(SLOTS), done));
        let c = self.conn(s, V::R(i));
        let st = self.load(Loc::Mem(c, C_STATE));
        self.put(Op::Br(Cc::E, st, V::K(EMPTY), next));
        self.rt(Rt::NetClose, vec![c]);
        self.put(Op::Label(next));
        self.step(i, V::K(1));
        self.put(Op::Jmp(close));
        self.put(Op::Label(done));
        let (fd, link) = (self.load(Loc::Mem(s, FD)), self.load(Loc::Mem(s, LINK)));
        self.close_socket(fd);
        self.store(all, link);
        self.put(Op::Munmap(s, V::K(SIZE)));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
    }

    // ---- adres kodlaması ----

    /// Harf ve rakamsa ya da `extra`daysa `yes`e.
    fn if_word(&mut self, b: V, extra: &[u8], yes: u32) {
        for (from, n) in [(b'a', 25), (b'A', 25), (b'0', 9)] {
            let d = self.calc(Bin::Sub, b, V::K(from as i64));
            self.put(Op::Br(Cc::Be, d, V::K(n), yes));
        }
        extra.iter().for_each(|c| self.put(Op::Br(Cc::E, b, V::K(*c as i64), yes)));
    }

    pub fn url_encode_body(&mut self, s: V) {
        // Önce boy: değişen her bayt iki bayt daha tutar.
        let (n, same) = (self.tmp(), self.label());
        let len = self.load(Loc::Mem(s, 0));
        self.put(Op::Mov(n, len));
        self.each_byte(s, |g, b| {
            let keep = g.label();
            g.if_word(b, b"-._~", keep);
            g.step(n, V::K(2));
            g.put(Op::Label(keep));
        });
        self.put(Op::Br(Cc::E, V::R(n), len, same));
        let (t, q) = (self.rt(Rt::NewText, vec![V::R(n)]), self.tmp());
        self.put(Op::Wrap(Bin::Add, q, t, V::K(8)));
        self.each_byte(s, |g, b| {
            let (keep, next) = (g.label(), g.label());
            g.if_word(b, b"-._~", keep);
            g.put(Op::StoreB(V::R(q), 0, V::K(b'%' as i64)));
            for (i, h) in [(1, g.bit(Bit::Shr, b, V::K(4))), (2, g.bit(Bit::And, b, V::K(15)))] {
                let (d, low) = (g.tmp(), g.label());
                g.put(Op::Wrap(Bin::Add, d, h, V::K(b'0' as i64)));
                g.put(Op::Br(Cc::Lt, h, V::K(10), low));
                g.step(d, V::K((b'A' - b'0' - 10) as i64));
                g.put(Op::Label(low));
                g.put(Op::StoreB(V::R(q), i, V::R(d)));
            }
            g.step(q, V::K(3));
            g.put(Op::Jmp(next));
            g.put(Op::Label(keep));
            g.put(Op::StoreB(V::R(q), 0, b));
            g.step(q, V::K(1));
            g.put(Op::Label(next));
        });
        self.store(Loc::Mem(V::R(q), 0), V::K(0));
        self.put(Op::Ret(t, V::K(0)));
        self.put(Op::Label(same));
        self.retain(s);
        self.put(Op::Ret(s, V::K(0)));
    }

    /// Onaltılık hanenin değeri; hane değilse `no`.
    fn hex(&mut self, b: V, no: u32) -> V {
        let (d, end) = (self.tmp(), self.label());
        self.put(Op::Wrap(Bin::Sub, d, b, V::K(b'0' as i64)));
        self.put(Op::Br(Cc::Be, V::R(d), V::K(9), end));
        let low = self.bit(Bit::Or, b, V::K(32));
        self.put(Op::Wrap(Bin::Sub, d, low, V::K(b'a' as i64)));
        self.put(Op::Br(Cc::A, V::R(d), V::K(5), no));
        self.step(d, V::K(10));
        self.put(Op::Label(end));
        V::R(d)
    }

    /// Çözülen baytlar geçerli UTF-8 olmayabilir: bozuk her parça U+FFFD olur. O da üç bayttır, yani geldiği `%XX`ten uzun
    /// değildir; sonuç girdinin boyunu aşmaz.
    pub fn url_decode_body(&mut self, s: V) {
        let ((p, end), q) = (self.span(s), self.tmp());
        let len = self.load(Loc::Mem(s, 0));
        let tmp = self.rt(Rt::NewText, vec![len]);
        let start = self.calc(Bin::Add, tmp, V::K(8));
        self.put(Op::Mov(q, start));
        let (top, done, plain, b) = (self.label(), self.label(), self.label(), self.tmp());
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(p), end, done));
        self.put(Op::LoadB(b, V::R(p), 0));
        let percent = self.label();
        self.put(Op::Br(Cc::E, V::R(b), V::K(b'%' as i64), percent));
        self.put(Op::Br(Cc::Ne, V::R(b), V::K(b'+' as i64), plain));
        self.put(Op::Mov(b, V::K(b' ' as i64)));
        self.put(Op::Jmp(plain));
        self.put(Op::Label(percent));
        // Metnin sonundaki sıfır bayt hane değildir: yarım `%` olduğu gibi kalır.
        let (x, y) = (self.tmp(), self.tmp());
        self.put(Op::LoadB(x, V::R(p), 1));
        let h = self.hex(V::R(x), plain);
        self.put(Op::LoadB(y, V::R(p), 2));
        let l = self.hex(V::R(y), plain);
        let h = self.calc(Bin::Mul, h, V::K(16));
        self.put(Op::Wrap(Bin::Add, b, h, l));
        self.step(p, V::K(2));
        self.put(Op::Label(plain));
        self.put(Op::StoreB(V::R(q), 0, V::R(b)));
        self.step(q, V::K(1));
        self.step(p, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(done));
        let (ok, fine) = (self.rt(Rt::Utf8, vec![start, V::R(q)]), self.label());
        self.put(Op::Br(Cc::Ne, ok, V::K(0), fine));
        let fixed = self.rt(Rt::NewText, vec![len]);
        let to = self.calc(Bin::Add, fixed, V::K(8));
        let n = self.rt(Rt::Lossy, vec![start, V::R(q), to]);
        let t = self.rt(Rt::Sub, vec![to, n]);
        self.rt(Rt::DropText, vec![fixed]);
        self.rt(Rt::DropText, vec![tmp]);
        self.put(Op::Ret(t, V::K(0)));
        self.put(Op::Label(fine));
        let n = self.calc(Bin::Sub, V::R(q), start);
        let t = self.rt(Rt::Sub, vec![start, n]);
        self.rt(Rt::DropText, vec![tmp]);
        self.put(Op::Ret(t, V::K(0)));
    }

    /// Baytları `to`ya yazar, bozuk parçaların yerine U+FFFD koyar; yazılan bayt sayısı. Bozuk parça, geçerli bir harfin en uzun
    /// ön ekidir (Unicode 3.9, "maximal subpart"; `String::from_utf8_lossy`).
    pub fn lossy_body(&mut self, from: V, end: V, to: V) {
        let (p, q, w, b) = (self.tmp(), self.tmp(), self.tmp(), self.tmp());
        let [top, done, copy, bad, tail] = [(); 5].map(|_| self.label());
        self.put(Op::Mov(p, from));
        self.put(Op::Mov(q, to));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Ae, V::R(p), end, done));
        self.put(Op::LoadB(b, V::R(p), 0));
        self.put(Op::Mov(w, V::K(1)));
        self.put(Op::Br(Cc::Lt, V::R(b), V::K(0x80), copy));
        // İlk bayt → harfin boyu ve ikinci baytın aralığı.
        let (n, lo, hi) = (self.tmp(), self.tmp(), self.tmp());
        let known = self.label();
        for (a, z, len, x, y) in [
            (0xc2, 0xdf, 2, 0x80, 0xbf),
            (0xe0, 0xe0, 3, 0xa0, 0xbf),
            (0xed, 0xed, 3, 0x80, 0x9f),
            (0xe1, 0xef, 3, 0x80, 0xbf),
            (0xf0, 0xf0, 4, 0x90, 0xbf),
            (0xf1, 0xf3, 4, 0x80, 0xbf),
            (0xf4, 0xf4, 4, 0x80, 0x8f),
        ] {
            let next = self.label();
            self.put(Op::Br(Cc::Lt, V::R(b), V::K(a), next));
            self.put(Op::Br(Cc::Gt, V::R(b), V::K(z), next));
            [(n, len), (lo, x), (hi, y)].into_iter().for_each(|(r, v)| self.put(Op::Mov(r, V::K(v))));
            self.put(Op::Jmp(known));
            self.put(Op::Label(next));
        }
        self.put(Op::Jmp(bad));
        self.put(Op::Label(known));
        self.put(Op::Label(tail));
        let at = self.calc(Bin::Add, V::R(p), V::R(w));
        self.put(Op::Br(Cc::Ae, at, end, bad));
        let c = self.byte(at);
        self.put(Op::Br(Cc::Lt, c, V::R(lo), bad));
        self.put(Op::Br(Cc::Gt, c, V::R(hi), bad));
        self.put(Op::Mov(lo, V::K(0x80)));
        self.put(Op::Mov(hi, V::K(0xbf)));
        self.step(w, V::K(1));
        self.put(Op::Br(Cc::Lt, V::R(w), V::R(n), tail));
        self.put(Op::Label(copy));
        let (i, more) = (self.tmp(), self.label());
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Label(more));
        let (a, z) = (self.calc(Bin::Add, V::R(p), V::R(i)), self.calc(Bin::Add, V::R(q), V::R(i)));
        let c = self.byte(a);
        self.put(Op::StoreB(z, 0, c));
        self.step(i, V::K(1));
        self.put(Op::Br(Cc::Lt, V::R(i), V::R(w), more));
        self.step(p, V::R(w));
        self.step(q, V::R(w));
        self.put(Op::Jmp(top));
        self.put(Op::Label(bad));
        for (i, c) in "\u{FFFD}".bytes().enumerate() {
            self.put(Op::StoreB(V::R(q), i as i32, V::K(c as i64)));
        }
        self.step(p, V::R(w));
        self.step(q, V::K(3));
        self.put(Op::Jmp(top));
        self.put(Op::Label(done));
        let n = self.calc(Bin::Sub, V::R(q), to);
        self.put(Op::Ret(n, V::K(0)));
    }
}
