//! Standart girdiden satır okuma ve UTF-8 denetimi.
//!
//! Tampon `[adres, boy, okunan, dolu]` (`deger.rs`, `INPUT`): satır tampona sığmıyorsa önce başa kaydırılır, sonra büyür. Son sekiz bayt
//! doldurulmaz; sözcük sözcük okuma tamponun dışına çıkmaz.

use super::ara::{Bin, Bit, Lower, Op, Piece, V};
use super::deger::{INPUT, Loc, Rt};
use super::sistem::Sys;
use super::x86::Cc;
use crate::kutuphane::uygulama::OKU_UTF8;
use crate::tip::E;

const ROOM: i64 = 1 << 16;
const LOWS: i64 = 0x0101_0101_0101_0101;
const HIGHS: i64 = 0x8080_8080_8080_8080_u64 as i64;

impl Lower<'_> {
    pub fn input_line(&mut self, e: &E, dst: Loc) {
        let k = if self.has_tasks() { Rt::ReadLineShared } else { Rt::ReadLine };
        let (v, bad) = self.rt2(k, vec![]);
        let (k, line) = (self.str(OKU_UTF8), self.line(e.span));
        self.put(Op::PanicIf(Cc::Ne, bad, V::K(0), vec![Piece::Lit(k)], line));
        self.store(dst, v);
    }

    /// (metin ya da girdi bittiyse 0, UTF-8 bozuk mu)
    pub fn read_line_body(&mut self) {
        let st = self.tmp();
        self.put(if self.has_tasks() { Op::SharedAddr(st) } else { Op::HeapAddr(st) });
        let [buf, cap, pos, end] = [0, 1, 2, 3].map(|i| Loc::Mem(V::R(st), 8 * (INPUT as i32 + i)));
        // `scan`: bakılacak bayt; `from`: satırın başı; `high`: satırda ASCII dışı bayt olabilir mi.
        let (scan, from, high) = (self.tmp(), self.tmp(), self.tmp());
        let (more, top, fill, found, last, cut) = (self.label(), self.label(), self.label(), self.label(), self.label(), self.label());
        let v = self.load(pos);
        self.put(Op::Mov(scan, v));
        self.put(Op::Mov(high, V::K(0)));
        self.put(Op::Label(more));
        let (b, n) = (self.load(buf), self.load(end));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Ge, V::R(scan), n, fill));
        let (at, hit) = (self.off(b, V::R(scan)), self.label());
        let w = self.load(at);
        let h = self.bit(Bit::Or, V::R(high), w);
        self.put(Op::Mov(high, h));
        // Sıfır bayt arama: (x - 01…) & ~x & 80…
        let x = self.bit(Bit::Xor, w, V::K(LOWS * b'\n' as i64));
        let (less, not) = (self.calc(Bin::Sub, x, V::K(LOWS)), self.bit(Bit::Xor, x, V::K(-1)));
        let z = self.bit(Bit::And, less, not);
        let z = self.bit(Bit::And, z, V::K(HIGHS));
        self.put(Op::Br(Cc::Ne, z, V::K(0), hit));
        self.step(scan, V::K(8));
        self.put(Op::Jmp(top));
        // Satır sonu bu sözcükte (dolu kısmın ötesindeki eski baytlarda da olabilir).
        self.put(Op::Label(hit));
        self.put(Op::Br(Cc::Ge, V::R(scan), n, fill));
        let c = self.byte_at(b, V::R(scan));
        self.put(Op::Br(Cc::E, c, V::K(b'\n' as i64), found));
        self.step(scan, V::K(1));
        self.put(Op::Jmp(hit));

        self.put(Op::Label(fill));
        self.put(Op::Mov(scan, n)); // sözcük adımı dolu kısmı aşmış olabilir
        let (p0, size, full, ready) = (self.load(pos), self.load(cap), self.label(), self.label());
        let room = self.calc(Bin::Sub, size, V::K(if self.windows { 24 } else { 8 }));
        self.put(Op::Br(Cc::Lt, n, room, ready));
        self.put(Op::Br(Cc::E, p0, V::K(0), full));
        let left = self.calc(Bin::Sub, n, p0);
        self.move_down(b, p0, left);
        self.store(pos, V::K(0));
        self.store(end, left);
        self.put(Op::Mov(scan, left));
        if self.windows {
            // Klavyeden okuma en az dokuz bayt yer ister (`windows.rs`).
            self.put(Op::Br(Cc::Ge, left, room, full));
        }
        self.put(Op::Jmp(ready));
        self.put(Op::Label(full));
        let (first, mapped, q) = (self.label(), self.label(), self.tmp());
        self.put(Op::Br(Cc::E, size, V::K(0), first));
        let twice = self.calc(Bin::Add, size, size);
        self.put(Op::Mremap(q, b, size, twice));
        self.store(cap, twice);
        self.put(Op::Jmp(mapped));
        self.put(Op::Label(first));
        self.put(Op::Mmap(q, V::K(ROOM)));
        self.store(cap, V::K(ROOM));
        self.put(Op::Label(mapped));
        self.store(buf, V::R(q));
        self.put(Op::Label(ready));
        let (b, n, size, got) = (self.load(buf), self.load(end), self.load(cap), self.tmp());
        let (to, free) = (self.calc(Bin::Add, b, n), self.calc(Bin::Sub, size, n));
        let free = self.calc(Bin::Sub, free, V::K(8));
        self.put(Op::Flush); // yalnız beklenecekse
        self.put(Op::Syscall(got, Sys::Read, vec![V::K(0), to, free]));
        self.put(Op::Br(Cc::Le, V::R(got), V::K(0), last));
        let n = self.calc(Bin::Add, n, V::R(got));
        self.store(end, n);
        self.put(Op::Jmp(more));

        // Girdi bitti: satır sonu olmayan son satır ya da `yok`.
        self.put(Op::Label(last));
        let (some, p0) = (self.label(), self.load(pos));
        self.put(Op::Br(Cc::Ne, V::R(scan), p0, some));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(some));
        self.put(Op::Mov(from, p0));
        self.store(pos, V::R(scan));
        self.put(Op::Jmp(cut));
        self.put(Op::Label(found));
        let p0 = self.load(pos);
        self.put(Op::Mov(from, p0));
        let next = self.calc(Bin::Add, V::R(scan), V::K(1));
        self.store(pos, next);

        // [from, scan) satırdır; sondaki satır başı imleri atılır.
        self.put(Op::Label(cut));
        let b = self.load(buf);
        let (p, q) = (self.calc(Bin::Add, b, V::R(from)), self.tmp());
        self.put(Op::Wrap(Bin::Add, q, b, V::R(scan)));
        let (trim, clean, c) = (self.label(), self.label(), self.tmp());
        self.put(Op::Label(trim));
        self.put(Op::Br(Cc::Le, V::R(q), p, clean));
        self.put(Op::LoadB(c, V::R(q), -1));
        self.put(Op::Br(Cc::Ne, V::R(c), V::K(b'\r' as i64), clean));
        self.step(q, V::K(-1));
        self.put(Op::Jmp(trim));
        self.put(Op::Label(clean));
        let (good, h) = (self.label(), self.bit(Bit::And, V::R(high), V::K(HIGHS)));
        self.put(Op::Br(Cc::E, h, V::K(0), good));
        let ok = self.rt(Rt::Utf8, vec![p, V::R(q)]);
        self.put(Op::Br(Cc::Ne, ok, V::K(0), good));
        self.put(Op::Ret(V::K(0), V::K(1)));
        self.put(Op::Label(good));
        let len = self.calc(Bin::Sub, V::R(q), p);
        let t = self.rt(Rt::NewText, vec![len]);
        let to = self.calc(Bin::Add, t, V::K(8));
        self.copy_bytes(to, p, len);
        let end = self.off(to, len);
        self.store(end, V::K(0));
        self.put(Op::Ret(t, V::K(0)));
    }

    fn byte_at(&mut self, p: V, i: V) -> V {
        let (Loc::Mem(p, o), c) = (self.off(p, i), self.tmp()) else { unreachable!("iç hata: bellek yeri değil") };
        self.put(Op::LoadB(c, p, o));
        V::R(c)
    }

    /// b[from ..][.. len] → b[..len]: hedef önde olduğundan artan sırayla örtüşme zararsız.
    fn move_down(&mut self, b: V, from: V, len: V) {
        let (o, top, end) = (self.tmp(), self.label(), self.label());
        self.put(Op::Mov(o, V::K(0)));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Ge, V::R(o), len, end));
        let s = self.calc(Bin::Add, from, V::R(o));
        let c = self.byte_at(b, s);
        let d = self.calc(Bin::Add, b, V::R(o));
        self.put(Op::StoreB(d, 0, c));
        self.step(o, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
    }

    /// [p, end) geçerli UTF-8 mi (RFC 3629: kısa yazılabilecek uzun yazım, vekil ve 10FFFF üstü geçersiz)?
    pub fn utf8_body(&mut self, p: V, end: V) {
        let (i, c, top, slow, bad, ok) = (self.tmp(), self.tmp(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Mov(i, p));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Ae, V::R(i), end, ok));
        let left = self.calc(Bin::Sub, end, V::R(i));
        self.put(Op::Br(Cc::Lt, left, V::K(8), slow));
        let w = self.load(Loc::Mem(V::R(i), 0));
        let h = self.bit(Bit::And, w, V::K(HIGHS));
        self.put(Op::Br(Cc::Ne, h, V::K(0), slow));
        self.step(i, V::K(8));
        self.put(Op::Jmp(top));
        self.put(Op::Label(slow));
        self.put(Op::LoadB(c, V::R(i), 0));
        // İlk bayt bundan küçükse: bayt sayısı (0: geçersiz), ikinci baytın sınırları.
        for (below, n, lo, hi) in [
            (0x80, 1, 0, 0),
            (0xc2, 0, 0, 0),
            (0xe0, 2, 0x80, 0xbf),
            (0xe1, 3, 0xa0, 0xbf),
            (0xed, 3, 0x80, 0xbf),
            (0xee, 3, 0x80, 0x9f),
            (0xf0, 3, 0x80, 0xbf),
            (0xf1, 4, 0x90, 0xbf),
            (0xf4, 4, 0x80, 0xbf),
            (0xf5, 4, 0x80, 0x8f),
        ] {
            let next = self.label();
            self.put(Op::Br(Cc::Ge, V::R(c), V::K(below), next));
            if n == 0 {
                self.put(Op::Jmp(bad));
            } else {
                self.put(Op::Br(Cc::Lt, left, V::K(n), bad));
                for k in 1..n {
                    let b = self.tmp();
                    self.put(Op::LoadB(b, V::R(i), k as i32));
                    let (lo, hi) = if k == 1 { (lo, hi) } else { (0x80, 0xbf) };
                    self.put(Op::Br(Cc::Lt, V::R(b), V::K(lo), bad));
                    self.put(Op::Br(Cc::Gt, V::R(b), V::K(hi), bad));
                }
                self.step(i, V::K(n));
                self.put(Op::Jmp(top));
            }
            self.put(Op::Label(next));
        }
        self.put(Op::Label(bad));
        self.put(Op::Ret(V::K(0), V::R(i)));
        self.put(Op::Label(ok));
        self.put(Op::Ret(V::K(1), V::K(0)));
    }
}
