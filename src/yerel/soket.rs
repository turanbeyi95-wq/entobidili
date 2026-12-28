//! `standart/bağlantı`nın soketleri, yerel yol (öneri 020). Sanal makine karşılığı: `kutuphane/soket.rs`.
//! Numara işletim sisteminin dosya numarasıdır; sonuç eksiyse hata kodudur.

use super::ara::{Bin, Bit, Lower, Op, V};
use super::deger::{Loc, Rt};
use super::sistem::Sys;
use super::x86::Cc;
use crate::kutuphane::imzalar::Native;
use crate::tip::{E, Num};

const CLOEXEC: i64 = 0x80000;
const NONBLOCK: i64 = 0x800;
const NOSIGNAL: i64 = 0x4000;
const INTERRUPTED: i64 = 4;
const TIMED_OUT: i64 = 110;
const IN_PROGRESS: i64 = 115;
const SOL_SOCKET: i64 = 1;
const SO_ERROR: i64 = 4;
const SO_RCVTIMEO: i64 = 20;
const SO_SNDTIMEO: i64 = 21;

impl Lower<'_> {
    pub fn socket_native(&mut self, n: Native, args: &[E]) -> Option<V> {
        Some(match n {
            Native::UcBaglan => {
                let l = self.read(&args[0]);
                let (p, len) = (self.load(l), self.load(l.at(1)));
                let xs: Vec<V> = args[1..].iter().map(|a| self.expr(a)).collect();
                // Kapı ve tür tek sözcükte.
                let kind = self.calc(Bin::Mul, xs[1], V::K(1 << 16));
                let kind = self.calc(Bin::Add, xs[0], kind);
                self.put(Op::Flush);
                self.rt(Rt::SockOpen, vec![p, len, kind, xs[2]])
            }
            // Argümanlar: dizi, no, dilimin başı ve boyu.
            Native::UcOku | Native::UcYaz => {
                let l = self.read(&args[0]);
                let xs: Vec<V> = args[1..].iter().map(|a| self.expr(a)).collect();
                let base = self.load(l);
                let p = self.calc(Bin::Add, base, xs[1]);
                self.put(Op::Flush);
                self.rt(Rt::SockMove(n == Native::UcYaz), vec![p, xs[2], xs[0]])
            }
            Native::UcIsi => {
                let xs: Vec<V> = args.iter().map(|a| self.expr(a)).collect();
                self.rt(Rt::SockAct, xs)
            }
            _ => return None,
        })
    }

    /// Metin veren yerleşikler.
    pub fn socket_text(&mut self, n: Native, args: &[E]) -> Option<V> {
        Some(match n {
            Native::UcSistem => {
                let what = self.expr(&args[0]);
                let (d, end) = (self.tmp(), self.label());
                let hosts = if self.windows { crate::ortam::WINDOWS_HOSTS } else { "/etc/hosts" };
                let k = self.str(hosts);
                self.put(Op::Str(d, k));
                self.put(Op::Br(Cc::E, what, V::K(0), end));
                if self.windows {
                    use super::windows::Shim;
                    let roots = self.label();
                    self.put(Op::Br(Cc::Ne, what, V::K(1), roots));
                    let s = self.rt(Rt::Win(Shim::Servers), vec![]);
                    self.put(Op::Mov(d, s));
                    self.put(Op::Jmp(end));
                    self.put(Op::Label(roots));
                    let s = self.rt(Rt::Win(Shim::Roots), vec![]);
                    self.put(Op::Mov(d, s));
                } else {
                    let k = self.str("");
                    self.put(Op::Str(d, k));
                }
                self.put(Op::Label(end));
                V::R(d)
            }
            Native::UcKokIste => {
                let l = self.read(&args[0]);
                let (p, len) = (self.load(l), self.load(l.at(1)));
                let ms = self.expr(&args[1]);
                if self.windows {
                    self.put(Op::Flush);
                    return Some(self.rt(Rt::Win(super::windows::Shim::AskRoot), vec![p, len, ms]));
                }
                // Linux'ta kök listesi baştan tamdır; istenecek yer yoktur.
                let (d, k) = (self.tmp(), self.str(""));
                self.put(Op::Str(d, k));
                V::R(d)
            }
            _ => return None,
        })
    }

    fn single(&mut self, v: V) {
        self.put(Op::Ret(v, V::K(0)));
    }

    /// Soket numarası ya da eksi hata kodu. `kind`: kapı + 65536 · (UDP mi).
    pub fn sock_open_body(&mut self, ip: V, len: V, kind: V, ms: V) {
        let (code, fail, close, six, named, ready) = (self.tmp(), self.label(), self.label(), self.label(), self.label(), self.label());
        let name = self.scratch(4);
        let (family, size) = (self.tmp(), self.tmp());
        let (hi, lo) = (self.bit(Bit::And, kind, V::K(255)), self.bit(Bit::Shr, kind, V::K(8)));
        let (hi, lo) = (self.calc(Bin::Mul, hi, V::K(256)), self.bit(Bit::And, lo, V::K(255)));
        let port = self.calc(Bin::Add, hi, lo);
        let port = self.calc(Bin::Mul, port, V::K(1 << 16));
        self.store(name.at(3), V::K(0));
        self.put(Op::Br(Cc::Ne, len, V::K(4), six));
        let a = self.tmp();
        self.put(Op::LoadN(a, ip, 0, Num::U32));
        let a = self.bit(Bit::Shl, V::R(a), V::K(32));
        let w = self.calc(Bin::Add, port, V::K(2));
        let w = self.bit(Bit::Or, w, a);
        self.store(name, w);
        self.store(name.at(1), V::K(0));
        self.put(Op::Mov(family, V::K(2)));
        self.put(Op::Mov(size, V::K(16)));
        self.put(Op::Jmp(named));
        self.put(Op::Label(six));
        let inet6 = V::K(if self.windows { super::windows_ag::INET6 } else { 10 });
        let w = self.calc(Bin::Add, port, inet6);
        self.store(name, w);
        let (x, y) = (self.load(Loc::Mem(ip, 0)), self.load(Loc::Mem(ip, 8)));
        self.store(name.at(1), x);
        self.store(name.at(2), y);
        self.put(Op::Mov(family, inet6));
        self.put(Op::Mov(size, V::K(28)));
        self.put(Op::Label(named));

        let kind = self.bit(Bit::Shr, kind, V::K(16));
        let kind = self.calc(Bin::Add, kind, V::K(1 | CLOEXEC | NONBLOCK));
        let fd = self.sys_ok(Sys::Socket, vec![V::R(family), kind, V::K(0)], code, fail);
        let start = self.now();
        let end = self.calc(Bin::Add, start, ms);
        let at = self.addr(name);
        let r = self.sys(Sys::Connect, vec![fd, at, V::R(size)]);
        self.put(Op::Br(Cc::E, r, V::K(0), ready));
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
        // Windows aynı durumu EAGAIN ile bildirir.
        self.put(Op::Br(Cc::Ne, r, V::K(if self.windows { -11 } else { -IN_PROGRESS }), close));
        // Yazılabilir olması bağlantının sonuçlandığını gösterir; sonuç SO_ERROR'dadır.
        let (wait, woke) = (self.label(), self.label());
        let set = self.scratch(1);
        self.put(Op::Label(wait));
        let now = self.now();
        let left = self.calc(Bin::Sub, end, now);
        self.put(Op::Mov(code, V::K(TIMED_OUT)));
        self.put(Op::Br(Cc::Le, left, V::K(0), close));
        let w = self.calc(Bin::Add, fd, V::K(4 << 32));
        self.store(set, w);
        let p = self.addr(set);
        let r = if self.windows { self.rt(Rt::Win(super::windows::Shim::Ready), vec![fd, left]) } else { self.poll(p, V::K(1), left) };
        self.put(Op::Br(Cc::Gt, r, V::K(0), woke));
        self.put(Op::Br(Cc::E, r, V::K(0), wait));
        self.put(Op::Br(Cc::E, r, V::K(-INTERRUPTED), wait));
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
        self.put(Op::Jmp(close));
        self.put(Op::Label(woke));
        let got = self.scratch(2);
        self.store(got, V::K(0));
        self.store(got.at(1), V::K(4));
        let (p, n) = (self.addr(got), self.addr(got.at(1)));
        self.sys_ok(Sys::Getsockopt, vec![fd, V::K(SOL_SOCKET), V::K(SO_ERROR), p, n], code, close);
        let e = self.load(got);
        self.put(Op::Mov(code, e));
        self.put(Op::Br(Cc::Ne, e, V::K(0), close));
        self.put(Op::Label(ready));
        // F_SETFL 0: bundan sonra okuma ve yazma bekler (süresi soketin kendisinde).
        self.sys_ok(Sys::Fcntl, vec![fd, V::K(4), V::K(0)], code, close);
        let r = self.rt(Rt::SockAct, vec![fd, V::K(0), ms]);
        self.put(Op::Wrap(Bin::Sub, code, V::K(0), r));
        self.put(Op::Br(Cc::Ne, r, V::K(0), close));
        self.single(fd);
        self.put(Op::Label(close));
        self.close_socket(fd);
        self.put(Op::Label(fail));
        let r = self.calc(Bin::Sub, V::K(0), V::R(code));
        self.single(r);
    }

    /// Okuma: gelmiş olan kadarı. Yazma: sığan kadarı. Sonuç bayt sayısı.
    pub fn sock_move_body(&mut self, write: bool, buf: V, len: V, fd: V) {
        let top = self.label();
        self.put(Op::Label(top));
        let (call, flags) = if write { (Sys::Sendto, NOSIGNAL) } else { (Sys::Recvfrom, 0) };
        let r = self.sys(call, vec![fd, buf, len, V::K(flags), V::K(0), V::K(0)]);
        self.put(Op::Br(Cc::E, r, V::K(-INTERRUPTED), top));
        self.single(r);
    }

    /// `what`: 0 bekleme süresini `x` ms yap, 1 yazmayı bitir, 2 kapat.
    pub fn sock_act_body(&mut self, fd: V, what: V, x: V) {
        let (end, close) = (self.label(), self.label());
        self.put(Op::Br(Cc::E, what, V::K(1), end));
        self.put(Op::Br(Cc::E, what, V::K(2), close));
        let (code, fail, t) = (self.tmp(), self.label(), self.scratch(2));
        let (s, m) = (self.calc(Bin::Div, x, V::K(1000)), self.calc(Bin::Mod, x, V::K(1000)));
        let us = self.calc(Bin::Mul, m, V::K(1000));
        self.store(t, s);
        self.store(t.at(1), us);
        let p = self.addr(t);
        for name in [SO_RCVTIMEO, SO_SNDTIMEO] {
            self.sys_ok(Sys::Setsockopt, vec![fd, V::K(SOL_SOCKET), V::K(name), p, V::K(16)], code, fail);
        }
        self.single(V::K(0));
        self.put(Op::Label(fail));
        let r = self.calc(Bin::Sub, V::K(0), V::R(code));
        self.single(r);
        self.put(Op::Label(end));
        let r = self.sys(Sys::Shutdown, vec![fd, V::K(1)]);
        self.single(r);
        self.put(Op::Label(close));
        self.close_socket(fd);
        self.single(V::K(0));
    }
}
