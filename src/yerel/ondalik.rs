//! Ondalık (IEEE 754, 64 bit): işlem ve yerleşiklerin indirilmesi, en kısa doğru yazım.
//!
//! Yazım: Schubfach (R. Giulietti, "The Schubfach way to render doubles"): değerin yuvarlama aralığındaki en kısa ondalık,
//! eşit kısalıkta en yakın, tam ortada çift olan. Biçim sanal makinedeki `fmt_float` ile aynı (Python `repr` kuralı).

use super::ara::{Bin, Bit, FBin, FCc, Lower, Op, Piece, V};
use super::deger::{FIX, Rt};
use super::x86::Cc;
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

const SIGN: V = V::K(i64::MIN);
/// 10^k çizelgesinin ilk üssü ve boyu.
pub const MIN_POW: i32 = -342;
const POWS: usize = 667;

pub fn num(f: f64) -> V {
    V::K(f.to_bits() as i64)
}

/// Karşılaştırma ve işlenenler yer değiştirecek mi?
pub fn fcc(op: IrBin, t: &Ty) -> Option<(FCc, bool)> {
    use IrBin::*;
    Some(match op {
        EqFloat => (FCc::Eq, false),
        NeFloat => (FCc::Ne, false),
        LtFloat => (FCc::Lt, false),
        LeFloat => (FCc::Le, false),
        GtFloat => (FCc::Lt, true),
        GeFloat => (FCc::Le, true),
        Eq if t.is_float() => (FCc::Eq, false),
        Ne if t.is_float() => (FCc::Ne, false),
        _ => return None,
    })
}

pub fn fbin(op: IrBin) -> Option<FBin> {
    Some(match op {
        IrBin::AddFloat => FBin::Add,
        IrBin::SubFloat => FBin::Sub,
        IrBin::MulFloat => FBin::Mul,
        IrBin::DivFloat => FBin::Div,
        IrBin::ModFloat => FBin::Mod,
        _ => return None,
    })
}

impl Lower<'_> {
    /// Tek sözcüklü değer için yeni geçici; ondalıklar ayrı numara alır ki ondalık yazmaca konabilsin.
    pub fn tmp_of(&mut self, t: &Ty) -> u32 {
        if !t.is_float() {
            return self.tmp();
        }
        let r = self.f.fixed;
        self.f.regions.push((r, 1));
        self.f.fixed += 1;
        self.f.floats.insert(FIX + r);
        FIX + r
    }

    pub fn float_piece(&mut self, v: V) -> Piece {
        Piece::Float(v, self.helper(Rt::FloatText))
    }

    pub fn lit(&mut self, s: &str) -> Piece {
        Piece::Lit(self.str(s))
    }

    /// Sayı yerleşikleri; tanınmayan yerleşikte `None`.
    pub fn number_native(&mut self, n: Native, args: &[E], e: &E) -> Option<V> {
        use Native::*;
        let line = self.line(e.span);
        Some(match n {
            EnBuyukTam | EnKucukTam => {
                let (x, y) = (self.operand(&args[0], &[&args[1]]), self.expr(&args[1]));
                let (d, end) = (self.tmp(), self.label());
                self.put(Op::Mov(d, x));
                self.put(Op::Br(if n == EnBuyukTam { Cc::Ge } else { Cc::Le }, x, y, end));
                self.put(Op::Mov(d, y));
                self.put(Op::Label(end));
                V::R(d)
            }
            EnBuyukOnd | EnKucukOnd => {
                let (x, y) = (self.operand(&args[0], &[&args[1]]), self.expr(&args[1]));
                let (d, tie, end, take) = (self.tmp_of(&Ty::Float), self.label(), self.label(), self.label());
                let max = n == EnBuyukOnd;
                self.put(Op::FBr(FCc::Eq, x, y, true, tie));
                self.put(Op::FBr(FCc::Ne, x, x, true, take));
                let (a, b) = if max { (x, y) } else { (y, x) };
                self.put(Op::FBr(FCc::Lt, a, b, true, take));
                self.put(Op::Mov(d, x));
                self.put(Op::Jmp(end));
                self.put(Op::Label(take));
                self.put(Op::Mov(d, y));
                self.put(Op::Jmp(end));
                self.put(Op::Label(tie));
                self.put(Op::Bit(if max { Bit::And } else { Bit::Or }, d, x, y));
                self.put(Op::Label(end));
                V::R(d)
            }
            TamOndalik => {
                let v = self.expr(&args[0]);
                self.int_to_float(v)
            }
            TamMutlak => {
                let x = self.expr(&args[0]);
                let (d, end) = (self.tmp(), self.label());
                let text = vec![self.lit("tam sayı taşması: "), Piece::Int(x), self.lit(" sayısının mutlak değeri 'tam' sınırını aşıyor")];
                self.put(Op::Mov(d, x));
                self.put(Op::Br(Cc::Ge, x, V::K(0), end));
                self.put(Op::PanicIf(Cc::E, x, SIGN, text, line));
                self.put(Op::Wrap(Bin::Sub, d, V::K(0), x));
                self.put(Op::Label(end));
                V::R(d)
            }
            TamUs => {
                let (b, k) = self.two(args);
                let text = vec![
                    self.lit("üs: tam sayı üssü negatif olamaz ("),
                    Piece::Int(k),
                    self.lit("); ondalık için üs("),
                    Piece::Int(b),
                    self.lit(".0, "),
                    Piece::Int(k),
                    self.lit(".0) kullanın"),
                ];
                self.put(Op::PanicIf(Cc::Lt, k, V::K(0), text, line));
                let (r, over) = self.rt2(Rt::IntPow, vec![b, k]);
                let text = vec![
                    self.lit("tam sayı taşması: "),
                    Piece::Int(b),
                    self.lit(" üssü "),
                    Piece::Int(k),
                    self.lit(" 'tam' sınırını aşıyor"),
                ];
                self.put(Op::PanicIf(Cc::Ne, over, V::K(0), text, line));
                r
            }
            OndMutlak => {
                let (x, d) = (self.expr(&args[0]), self.tmp_of(&Ty::Float));
                self.put(Op::FAbs(d, x));
                V::R(d)
            }
            OndBitleri => {
                let (x, d, end) = (self.expr(&args[0]), self.tmp(), self.label());
                self.put(Op::Mov(d, x));
                self.put(Op::FBr(FCc::Eq, x, x, true, end));
                self.put(Op::Mov(d, V::K(crate::kutuphane::uygulama::NAN_BITS as i64)));
                self.put(Op::Label(end));
                V::R(d)
            }
            OndBitlerden => {
                let (x, d) = (self.expr(&args[0]), self.tmp_of(&Ty::Float));
                self.put(Op::Mov(d, x));
                V::R(d)
            }
            Karekok => {
                let (x, d, ok) = (self.expr(&args[0]), self.tmp_of(&Ty::Float), self.label());
                let text = vec![self.lit("karekök: negatif sayının ("), self.float_piece(x), self.lit(") gerçel karekökü yoktur")];
                self.put(Op::FBr(FCc::Lt, x, num(0.0), false, ok));
                self.put(Op::Panic(text, line));
                self.put(Op::Label(ok));
                self.put(Op::FSqrt(d, x));
                V::R(d)
            }
            OndTam | OndYuvarla | OndTaban | OndTavan => {
                let x = self.expr(&args[0]);
                let d = self.tmp();
                let from = match n {
                    OndTaban | OndTavan | OndTam => x,
                    // Yarım sıfırdan uzağa: 0,5'ten küçük en büyük sayı eklenip kesilir (0,49999999999999994 → 0 kalır).
                    _ => {
                        let (s, h) = (self.bit(Bit::And, x, SIGN), self.tmp_of(&Ty::Float));
                        let half = self.bit(Bit::Or, s, num(0.499_999_999_999_999_94));
                        self.put(Op::FBin(FBin::Add, h, x, half));
                        V::R(h)
                    }
                };
                // Sıfıra doğru keser.
                self.put(Op::F2I(d, from));
                // İşlemci sığmayan değerde en küçük tamı verir: yalnız o zaman nedenine bakılır.
                let (ok, big) = (self.label(), self.label());
                self.put(Op::Br(Cc::Ne, V::R(d), SIGN, ok));
                self.put(Op::FBr(FCc::Eq, from, num(i64::MIN as f64), true, ok));
                let a = self.tmp_of(&Ty::Float);
                self.put(Op::FAbs(a, x));
                self.put(Op::FBr(FCc::Lt, V::R(a), num(f64::INFINITY), true, big));
                let text = vec![self.float_piece(x), self.lit(" tam sayıya çevrilemez (sayı değil ya da sonsuz)")];
                self.put(Op::Panic(text, line));
                self.put(Op::Label(big));
                let tip =
                    " tam sayıya çevrilemez: 'tam' 64 bittir (en çok 9223372036854775807); tam değerli mi diye bakmak için: x % 1.0 == 0.0";
                let text = vec![self.float_piece(x), self.lit(tip)];
                self.put(Op::Panic(text, line));
                self.put(Op::Label(ok));
                // Kesilen değer yanlış yanda kaldıysa bir düzeltilir. 2^52'den sonra kesir yoktur, küçüğünde geri çevirme kesindir.
                // (`roundsd` SSE4.1 ister; bu yol her x86-64'te çalışır.)
                if matches!(n, OndTam | OndYuvarla) {
                    return Some(V::R(d));
                }
                let (back, off, r) = (self.int_to_float(V::R(d)), self.tmp(), self.tmp());
                let (lo, hi, op) = if n == OndTaban { (x, back, Bin::Sub) } else { (back, x, Bin::Add) };
                self.put(Op::FSet(FCc::Lt, off, lo, hi));
                self.put(Op::Wrap(op, r, V::R(d), V::R(off)));
                V::R(r)
            }
            _ => return None,
        })
    }

    pub fn int_to_float(&mut self, v: V) -> V {
        if let V::K(k) = v {
            return num(k as f64);
        }
        let d = self.tmp_of(&Ty::Float);
        self.put(Op::I2F(d, v));
        V::R(d)
    }

    // ---- yazım yordamı ----

    pub fn bit(&mut self, b: Bit, x: V, y: V) -> V {
        let d = self.tmp();
        self.put(Op::Bit(b, d, x, y));
        V::R(d)
    }

    pub fn calc(&mut self, b: Bin, x: V, y: V) -> V {
        let d = self.tmp();
        self.put(if matches!(b, Bin::Div | Bin::Mod) { Op::Bin(b, d, x, y, 0) } else { Op::Wrap(b, d, x, y) });
        V::R(d)
    }

    pub fn set(&mut self, cc: Cc, x: V, y: V) -> V {
        let d = self.tmp();
        self.put(Op::Set(cc, d, x, y));
        V::R(d)
    }

    pub fn mul_hi(&mut self, x: V, y: V) -> V {
        let d = self.tmp();
        self.put(Op::MulHi(d, x, y));
        V::R(d)
    }

    pub fn step(&mut self, p: u32, by: V) {
        self.put(Op::Wrap(Bin::Add, p, V::R(p), by));
    }

    pub fn bytes(&mut self, p: u32, s: &str) {
        for (i, b) in s.bytes().enumerate() {
            self.put(Op::StoreB(V::R(p), i as i32, V::K(b as i64)));
        }
        self.step(p, V::K(s.len() as i64));
    }

    /// ⌊g · cp / 2^128⌋; kesilen kısım varsa son bit 1 (karşılaştırmalar kesin kalır).
    fn round_to_odd(&mut self, hi: V, lo: V, cp: V) -> V {
        let (x1, y0, y1) = (self.mul_hi(lo, cp), self.calc(Bin::Mul, hi, cp), self.mul_hi(hi, cp));
        let s = self.calc(Bin::Add, y0, x1);
        let (carry, sticky) = (self.set(Cc::B, s, x1), self.set(Cc::A, s, V::K(1)));
        let top = self.calc(Bin::Add, y1, carry);
        self.bit(Bit::Or, top, sticky)
    }

    /// d'nin n basamağını p'ye yazar; `dot`uncu basamaktan önce nokta boşluğu bırakır (nokta yoksa dot = n).
    pub fn digits(&mut self, p: u32, d: V, n: V, dot: V) {
        let (i, t, top) = (self.tmp(), self.tmp(), self.label());
        self.put(Op::Mov(i, n));
        self.put(Op::Mov(t, d));
        self.put(Op::Label(top));
        self.step(i, V::K(-1));
        let (r, after) = (self.calc(Bin::Mod, V::R(t), V::K(10)), self.set(Cc::Ge, V::R(i), dot));
        let at = self.calc(Bin::Add, V::R(p), V::R(i));
        let (at, ch) = (self.calc(Bin::Add, at, after), self.calc(Bin::Add, r, V::K(b'0' as i64)));
        self.put(Op::StoreB(at, 0, ch));
        self.put(Op::Bin(Bin::Div, t, V::R(t), V::K(10), 0));
        self.put(Op::Br(Cc::Gt, V::R(i), V::K(0), top));
    }

    fn zeros(&mut self, p: u32, n: V) {
        let (i, top, end) = (self.tmp(), self.label(), self.label());
        self.put(Op::Mov(i, n));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Le, V::R(i), V::K(0), end));
        self.bytes(p, "0");
        self.step(i, V::K(-1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
    }

    /// Bitleri verilen ondalığın metni: verilen tamponda boy + baytlar.
    pub fn float_text_body(&mut self, x: V, buf: V) {
        let (p, done) = (self.tmp(), self.label());
        self.put(Op::Wrap(Bin::Add, p, buf, V::K(8)));
        let (e, f) = (self.bit(Bit::Shr, x, V::K(52)), self.bit(Bit::And, x, V::K((1 << 52) - 1)));
        let e = self.bit(Bit::And, e, V::K(0x7ff));
        let (number, plus, finite, nonzero) = (self.label(), self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::Ne, e, V::K(0x7ff), number));
        self.put(Op::Br(Cc::E, f, V::K(0), number));
        self.bytes(p, "SayıDeğil");
        self.put(Op::Jmp(done));
        self.put(Op::Label(number));
        self.put(Op::Br(Cc::Ge, x, V::K(0), plus));
        self.bytes(p, "-");
        self.put(Op::Label(plus));
        self.put(Op::Br(Cc::Ne, e, V::K(0x7ff), finite));
        self.bytes(p, "sonsuz");
        self.put(Op::Jmp(done));
        self.put(Op::Label(finite));
        let any = self.bit(Bit::Or, e, f);
        self.put(Op::Br(Cc::Ne, any, V::K(0), nonzero));
        self.bytes(p, "0.0");
        self.put(Op::Jmp(done));
        self.put(Op::Label(nonzero));
        let (d, k) = self.shortest(e, f);

        // Sondaki sıfırlar üsse geçer; n basamak kalır, nokta ilk `pt` basamaktan sonradır.
        let (top, count, n, t) = (self.label(), self.label(), self.tmp(), self.tmp());
        self.put(Op::Label(top));
        let r = self.calc(Bin::Mod, V::R(d), V::K(10));
        self.put(Op::Br(Cc::Ne, r, V::K(0), count));
        self.put(Op::Bin(Bin::Div, d, V::R(d), V::K(10), 0));
        self.step(k, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(count));
        self.put(Op::Mov(n, V::K(0)));
        self.put(Op::Mov(t, V::R(d)));
        let top = self.label();
        self.put(Op::Label(top));
        self.step(n, V::K(1));
        self.put(Op::Bin(Bin::Div, t, V::R(t), V::K(10), 0));
        self.put(Op::Br(Cc::Ne, V::R(t), V::K(0), top));
        let (d, n, k) = (V::R(d), V::R(n), V::R(k));
        let pt = self.calc(Bin::Add, n, k);
        let (sci, whole, split) = (self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::Lt, pt, V::K(-3), sci));
        self.put(Op::Br(Cc::Gt, pt, V::K(16), sci));
        self.put(Op::Br(Cc::Ge, k, V::K(0), whole));
        self.put(Op::Br(Cc::Gt, pt, V::K(0), split));
        self.bytes(p, "0.");
        let lead = self.calc(Bin::Sub, V::K(0), pt);
        self.zeros(p, lead);
        self.digits(p, d, n, n);
        self.step(p, n);
        self.put(Op::Jmp(done));
        self.put(Op::Label(whole));
        self.digits(p, d, n, n);
        self.step(p, n);
        self.zeros(p, k);
        self.bytes(p, ".0");
        self.put(Op::Jmp(done));
        self.put(Op::Label(split));
        self.dotted(p, d, n, pt);
        self.put(Op::Jmp(done));

        self.put(Op::Label(sci));
        let (one, exp, minus, sign, small) = (self.label(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::E, n, V::K(1), one));
        self.dotted(p, d, n, V::K(1));
        self.put(Op::Jmp(exp));
        self.put(Op::Label(one));
        self.digits(p, d, n, n);
        self.step(p, V::K(1));
        self.put(Op::Label(exp));
        self.bytes(p, "e");
        let x = self.tmp();
        self.put(Op::Wrap(Bin::Sub, x, pt, V::K(1)));
        self.put(Op::Br(Cc::Lt, V::R(x), V::K(0), minus));
        self.bytes(p, "+");
        self.put(Op::Jmp(sign));
        self.put(Op::Label(minus));
        self.bytes(p, "-");
        self.put(Op::Wrap(Bin::Sub, x, V::K(0), V::R(x)));
        self.put(Op::Label(sign));
        let width = self.tmp();
        self.put(Op::Mov(width, V::K(2)));
        self.put(Op::Br(Cc::Lt, V::R(x), V::K(100), small));
        self.put(Op::Mov(width, V::K(3)));
        self.put(Op::Label(small));
        self.digits(p, V::R(x), V::R(width), V::R(width));
        self.step(p, V::R(width));

        self.put(Op::Label(done));
        let len = self.calc(Bin::Sub, V::R(p), buf);
        let len = self.calc(Bin::Sub, len, V::K(8));
        self.put(Op::Store(buf, 0, len));
        self.put(Op::Ret(buf, V::K(0)));
    }

    /// n basamak, `pt` basamaktan sonra nokta (0 < pt < n).
    fn dotted(&mut self, p: u32, d: V, n: V, pt: V) {
        self.digits(p, d, n, pt);
        let at = self.calc(Bin::Add, V::R(p), pt);
        self.put(Op::StoreB(at, 0, V::K(b'.' as i64)));
        self.step(p, n);
        self.step(p, V::K(1));
    }

    /// Sıfır olmayan sonlu sayı (üs ve kesir bitleri) = d · 10^k; (d, k) yazmaçları.
    fn shortest(&mut self, e: V, f: V) -> (u32, u32) {
        let (c, q, closer) = (self.tmp(), self.tmp(), self.tmp());
        let (d, k) = (self.tmp(), self.tmp());
        let (normal, ready, general, done) = (self.label(), self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::Ne, e, V::K(0), normal));
        self.put(Op::Mov(c, f));
        self.put(Op::Mov(q, V::K(-1074)));
        self.put(Op::Mov(closer, V::K(0)));
        self.put(Op::Jmp(ready));
        self.put(Op::Label(normal));
        self.put(Op::Bit(Bit::Or, c, f, V::K(1 << 52)));
        self.put(Op::Wrap(Bin::Sub, q, e, V::K(1075)));
        // 2'nin kuvvetinin altındaki komşusu iki kat yakındır (en küçük üs dışında).
        let (a, b) = (self.set(Cc::E, f, V::K(0)), self.set(Cc::Gt, e, V::K(1)));
        self.put(Op::Bit(Bit::And, closer, a, b));
        // 2^53'ten küçük tam değer: basamakları kendisidir.
        self.put(Op::Br(Cc::Gt, V::R(q), V::K(0), ready));
        self.put(Op::Br(Cc::Lt, V::R(q), V::K(-52), ready));
        let s = self.calc(Bin::Sub, V::K(0), V::R(q));
        let whole = self.bit(Bit::Shr, V::R(c), s);
        let back = self.bit(Bit::Shl, whole, s);
        self.put(Op::Br(Cc::Ne, back, V::R(c), ready));
        self.put(Op::Mov(d, whole));
        self.put(Op::Mov(k, V::K(0)));
        self.put(Op::Jmp(done));
        self.put(Op::Label(ready));

        let (c, q, closer) = (V::R(c), V::R(q), V::R(closer));
        // k = ⌊log10(2^q)⌋ (yakın sınırda ⌊log10(3/4 · 2^q)⌋), h = q + ⌊log2(10^-k)⌋ + 1
        let (a, b) = (self.calc(Bin::Mul, q, V::K(1_262_611)), self.calc(Bin::Mul, closer, V::K(524_031)));
        let a = self.calc(Bin::Sub, a, b);
        self.put(Op::Bin(Bin::Div, k, a, V::K(1 << 22), 0));
        let neg = self.calc(Bin::Sub, V::K(0), V::R(k));
        let a = self.calc(Bin::Mul, neg, V::K(1_741_647));
        let a = self.calc(Bin::Div, a, V::K(1 << 19));
        let h = self.calc(Bin::Add, a, q);
        let h = self.calc(Bin::Add, h, V::K(1));
        let g = self.tmp();
        self.put(Op::Powers(g));
        let i = self.calc(Bin::Mul, neg, V::K(16));
        self.step(g, i);
        let (hi, lo) = (self.tmp(), self.tmp());
        self.put(Op::Load(hi, V::R(g), -16 * MIN_POW));
        self.put(Op::Load(lo, V::R(g), -16 * MIN_POW + 8));
        let c4 = self.calc(Bin::Mul, c, V::K(4));
        let l = self.calc(Bin::Sub, c4, V::K(2));
        let (l, r) = (self.calc(Bin::Add, l, closer), self.calc(Bin::Add, c4, V::K(2)));
        let mut scaled = [l, c4, r].map(|v| {
            let cp = self.bit(Bit::Shl, v, h);
            self.round_to_odd(V::R(hi), V::R(lo), cp)
        });
        // Aralığın uçları yalnız c çiftse içeridedir.
        let odd = self.bit(Bit::And, c, V::K(1));
        scaled[0] = self.calc(Bin::Add, scaled[0], odd);
        scaled[2] = self.calc(Bin::Sub, scaled[2], odd);
        let [lower, vb, upper] = scaled;
        let s = self.calc(Bin::Div, vb, V::K(4));
        // Bir basamak kısası: 10'un katlarından yalnız biri aralıktaysa o.
        self.put(Op::Br(Cc::Lt, s, V::K(10), general));
        let sp = self.calc(Bin::Div, s, V::K(10));
        self.pick(d, sp, 40, lower, upper, general);
        self.step(k, V::K(1));
        self.put(Op::Jmp(done));
        self.put(Op::Label(general));
        let round = self.label();
        self.pick(d, s, 4, lower, upper, round);
        self.put(Op::Jmp(done));
        self.put(Op::Label(round));
        let mid = self.calc(Bin::Mul, s, V::K(4));
        let mid = self.calc(Bin::Add, mid, V::K(2));
        let odd = self.bit(Bit::And, s, V::K(1));
        let v = self.calc(Bin::Add, vb, odd);
        let up = self.set(Cc::Gt, v, mid);
        self.put(Op::Wrap(Bin::Add, d, s, up));
        self.put(Op::Label(done));
        (d, k)
    }

    /// s · unit ve (s + 1) · unit'ten yalnız biri [lower, upper] içindeyse d odur; değilse `other`a atlar.
    fn pick(&mut self, d: u32, s: V, unit: i64, lower: V, upper: V, other: u32) {
        let a = self.calc(Bin::Mul, s, V::K(unit));
        let b = self.calc(Bin::Add, a, V::K(unit));
        let (under, over) = (self.set(Cc::Le, lower, a), self.set(Cc::Le, b, upper));
        self.put(Op::Br(Cc::E, under, over, other));
        self.put(Op::Wrap(Bin::Add, d, s, over));
    }
}

// ---- 10'un kuvvetleri ----

/// Küçük basamak önce, 32 bitlik parçalar.
type Big = Vec<u32>;

fn mul_small(a: &mut Big, m: u32) {
    let mut carry = 0u64;
    for x in a.iter_mut() {
        carry += *x as u64 * m as u64;
        *x = carry as u32;
        carry >>= 32;
    }
    if carry > 0 {
        a.push(carry as u32);
    }
}

fn bits(a: &Big) -> usize {
    a.len() * 32 - a.last().unwrap().leading_zeros() as usize
}

fn bit_at(a: &Big, i: usize) -> bool {
    a[i / 32] >> (i % 32) & 1 == 1
}

/// a ≥ b ise a -= b (boylar eşit).
fn sub_if(a: &mut Big, b: &Big) -> bool {
    if a.iter().rev().lt(b.iter().rev()) {
        return false;
    }
    let mut borrow = 0i64;
    for (x, y) in a.iter_mut().zip(b) {
        let t = *x as i64 - *y as i64 + borrow;
        *x = t as u32;
        borrow = t >> 32;
    }
    true
}

/// ⌈10^k · 2^(127 - ⌊log2 10^k⌋)⌉, k = -342..=324: (üst, alt) sözcükler art arda.
pub fn powers() -> Vec<u64> {
    let mut out = vec![0; 2 * POWS];
    let mut n: Big = vec![1];
    let max = POWS as i32 - 1 + MIN_POW;
    for k in 0..=max.max(-MIN_POW) {
        let len = bits(&n);
        let mut top = 0u128;
        for i in 0..128 {
            top = top << 1 | (i < len && bit_at(&n, len - 1 - i)) as u128;
        }
        top += (128..len).any(|i| bit_at(&n, len - 1 - i)) as u128;
        let mut put = |k: i32, v: u128| {
            let i = 2 * (k - MIN_POW) as usize;
            (out[i], out[i + 1]) = ((v >> 64) as u64, v as u64);
        };
        if k <= max {
            put(k, top);
        }
        if 0 < k && k <= -MIN_POW {
            // 2^(127 + len) / n: kalan 2^(len - 1)'den başlayıp 128 bit bölünür; hiç tam bölünmez.
            let (mut n, mut q) = (n.clone(), 0u128);
            n.push(0);
            let mut r: Big = vec![0; n.len()];
            r[(len - 1) / 32] = 1 << ((len - 1) % 32);
            for _ in 0..128 {
                mul_small(&mut r, 2);
                q = q << 1 | sub_if(&mut r, &n) as u128;
            }
            put(-k, q + 1);
        }
        mul_small(&mut n, 10);
    }
    out
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn onun_kuvvetleri() {
        let p = powers();
        let at = |k: i32| (p[2 * (k - MIN_POW) as usize], p[2 * (k - MIN_POW) as usize + 1]);
        assert_eq!(at(0), (1 << 63, 0));
        assert_eq!(at(1), (0xa << 60, 0));
        assert_eq!(at(-1), (0xcccc_cccc_cccc_cccc, 0xcccc_cccc_cccc_cccd));
        // Uçlar, Python: math.ceil(Fraction(10)**k * Fraction(2)**(127 - e))
        assert_eq!(at(-292), (0xff77b1fcbebcdc4f, 0x25e8e89c13bb0f7b));
        assert_eq!(at(324), (0x9e19db92b4e31ba9, 0x6c07a2c26a8346d2));
        assert_eq!(at(56), (0x82818f1281ed449f, 0xbff8f10e7a8921a5));
    }
}
