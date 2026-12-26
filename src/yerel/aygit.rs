//! `aygıt<T>`: kayıt erişimleri (öneri 009, §7.3). `DevLoad` ve `DevStore` tam bir bellek komutudur; hiçbir geçiş onlara dokunmaz.

use super::ara::*;
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

fn width(t: &Ty) -> Num {
    match t {
        Ty::Num(n) | Ty::Bits(_, n) => *n,
        _ => Num::U64,
    }
}

fn lit(e: &E) -> i64 {
    let EK::Int(n) = e.kind else { unreachable!("iç hata: sabit değil") };
    n
}

impl Lower<'_> {
    pub fn device_native(&mut self, n: Native, args: &[E], e: &E) -> V {
        let line = self.line(e.span);
        match n {
            Native::AygitKur => {
                let (at, size, align) = (self.expr(&args[0]), lit(&args[1]), lit(&args[2]));
                let shown = self.nat_piece(at);
                let head = Piece::Lit(self.str("aygıt: adres "));
                if align > 1 {
                    let low = self.bit(Bit::And, at, V::K(align - 1));
                    let tail = Piece::Lit(self.str(&format!(", {align} baytın katı değil")));
                    self.put(Op::PanicIf(Cc::Ne, low, V::K(0), vec![head, shown, tail], line));
                }
                // Son bayt 64 bitlik adrese sığar: boy - 1 <= 2^64 - 1 - adres.
                let room = self.bit(Bit::Xor, at, V::K(-1));
                let tail = Piece::Lit(self.str(&format!("; {size} bayt 64 bitlik adrese sığmıyor")));
                self.put(Op::PanicIf(Cc::B, room, V::K(size - 1), vec![head, shown, tail], line));
                self.own(at)
            }
            Native::AygitYer => {
                let at = self.expr(&args[0]);
                match lit(&args[1]) {
                    0 => self.own(at),
                    off => self.calc(Bin::Add, at, V::K(off)),
                }
            }
            Native::AygitOge => {
                let (at, i) = (self.operand(&args[0], &[&args[1]]), self.expr(&args[1]));
                let i = self.bounded(i, lit(&args[2]), line);
                let off = self.calc(Bin::Mul, i, V::K(lit(&args[3])));
                self.calc(Bin::Add, at, off)
            }
            Native::KayitOku => {
                let (at, n) = (self.expr(&args[0]), width(&e.ty));
                let d = self.tmp();
                self.put(Op::DevLoad(d, at, n));
                if lit(&args[1]) == 0 {
                    return V::R(d);
                }
                // Baytlar ters çevrilince kayıt en üstte durur; aşağı kayarken işareti de yayılır.
                self.put(Op::Bswap(d, V::R(d)));
                let signed = matches!(n, Num::I8 | Num::I16 | Num::I32) || e.ty == Ty::Int;
                self.bit(if signed { Bit::Sar } else { Bit::Shr }, V::R(d), V::K(64 - n.bits() as i64))
            }
            Native::KayitYaz => {
                let n = width(&args[1].ty);
                let (at, mut v) = (self.operand(&args[0], &[&args[1]]), self.expr(&args[1]));
                if lit(&args[2]) != 0 {
                    let (d, up) = (self.tmp(), self.bit(Bit::Shl, v, V::K(64 - n.bits() as i64)));
                    self.put(Op::Bswap(d, up));
                    v = V::R(d);
                }
                self.put(Op::DevStore(at, v, n));
                V::K(0)
            }
            _ => unreachable!("iç hata: aygıt yerleşiği değil"),
        }
    }

    /// Adres değişkenin kendi yazmacı olabilir: ifadenin gerisi değişkeni değiştirirse sonuç da değişirdi (`a.k = f(değiştir a)`).
    fn own(&mut self, at: V) -> V {
        let d = self.tmp();
        self.put(Op::Mov(d, at));
        V::R(d)
    }

    /// Dizideki gibi: eksi sıra sondan sayar, dışarısı panik.
    fn bounded(&mut self, i: V, len: i64, line: u32) -> V {
        let lits = ["dizi sınırı aşıldı: indeks ", ", dizinin uzunluğu "].map(|t| Piece::Lit(self.str(t)));
        let text = vec![lits[0], Piece::Int(i), lits[1], Piece::Int(V::K(len))];
        let (t, ok) = (self.tmp(), self.label());
        self.put(Op::Mov(t, i));
        self.put(Op::Br(Cc::B, i, V::K(len), ok));
        self.put(Op::Wrap(Bin::Add, t, i, V::K(len)));
        self.put(Op::PanicIf(Cc::Ae, V::R(t), V::K(len), text, line));
        self.put(Op::Label(ok));
        V::R(t)
    }
}
