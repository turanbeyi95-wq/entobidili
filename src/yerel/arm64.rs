//! arm64 (AArch64) kodlayıcı: üreticinin kullandığı komutlar. Her komut dört bayttır. Beklenen sözcükler `llvm-mc` ile üretildi
//! (`beklenen`); `llvm_ile_ayni` rastgele işlenenlerle karşılaştırır (`cargo test --release llvm_ile_ayni -- --ignored`).

use super::ara::Bit;
use super::elf::CODE_OFF;
use super::kod::{Code, Label, has_code};
use super::x86::Cc;

/// Yazmaç: 0–30 genel, 31 `sp` ya da sıfır (komuta göre), 32–63 ondalık (d0–d31).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct A(pub u8);

/// Çağrı dönüş adresi, çerçeve, yığın ve sıfır.
pub const LR: A = A(30);
pub const FP: A = A(29);
pub const SP: A = A(31);
pub const ZR: A = A(31);

impl A {
    pub const fn d(n: u8) -> A {
        A(32 + n)
    }

    pub fn is_d(self) -> bool {
        self.0 >= 32
    }

    fn n(self) -> u32 {
        self.0 as u32 & 31
    }
}

/// Üç yazmaçlı komutlar (`op d, a, b`), kod kalıbıyla.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Op3 {
    Add = 0x8b00_0000,
    Adds = 0xab00_0000,
    Sub = 0xcb00_0000,
    Subs = 0xeb00_0000,
    And = 0x8a00_0000,
    Orr = 0xaa00_0000,
    Eor = 0xca00_0000,
    Mul = 0x9b00_7c00,
    Smulh = 0x9b40_7c00,
    Umulh = 0x9bc0_7c00,
    Sdiv = 0x9ac0_0c00,
    Udiv = 0x9ac0_0800,
    Lsl = 0x9ac0_2000,
    Lsr = 0x9ac0_2400,
    Asr = 0x9ac0_2800,
    Ror = 0x9ac0_2c00,
    /// 32 bitlik; üst yarı sıfırlanır.
    RorW = 0x1ac0_2c00,
    FAdd = 0x1e60_2800,
    FSub = 0x1e60_3800,
    FMul = 0x1e60_0800,
    FDiv = 0x1e60_1800,
}

/// İki yazmaçlı komutlar (`op d, a`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Op2 {
    Clz = 0xdac0_1000,
    Rev = 0xdac0_0c00,
    FMov = 0x1e60_4000,
    FAbs = 0x1e60_c000,
    FNeg = 0x1e61_4000,
    FSqrt = 0x1e61_c000,
    /// `fmov x, d` ve `fmov d, x`
    ToInt = 0x9e66_0000,
    ToFloat = 0x9e67_0000,
    Scvtf = 0x9e62_0000,
    Fcvtzs = 0x9e78_0000,
    /// `ldar x, [x]`, `ldaxr x, [x]`
    Ldar = 0xc8df_fc00,
    Ldaxr = 0xc85f_fc00,
    /// `ldarb`, `ldarh`, `ldar w`
    LdarB = 0x08df_fc00,
    LdarH = 0x48df_fc00,
    LdarW = 0x88df_fc00,
}

/// Bellek erişiminin boyu ve genişletmesi; `S…` işaretle 64 bite genişletir.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum W {
    B,
    H,
    W,
    X,
    SB,
    SH,
    SW,
    D,
}

impl W {
    /// (boyun kuvveti, sabit uzaklıklı yükleme kalıbı, saklama kalıbı)
    fn codes(self) -> (u32, u32, u32) {
        match self {
            W::B => (0, 0x3940_0000, 0x3900_0000),
            W::H => (1, 0x7940_0000, 0x7900_0000),
            W::W => (2, 0xb940_0000, 0xb900_0000),
            W::X => (3, 0xf940_0000, 0xf900_0000),
            W::SB => (0, 0x3980_0000, 0x3900_0000),
            W::SH => (1, 0x7980_0000, 0x7900_0000),
            W::SW => (2, 0xb980_0000, 0xb900_0000),
            W::D => (3, 0xfd40_0000, 0xfd00_0000),
        }
    }
}

#[derive(Clone, Copy)]
enum Fix {
    /// `b`, `bl`: ±128 MB
    B26,
    /// `b.cc`, `cbz`: ±1 MB
    B19,
    /// `adrp` + `add`: ±4 GB
    Page,
    /// `adrp` + `ldr`: sekiz bayt, sekize hizalı
    PageLoad,
}

#[derive(Default)]
pub struct Asm {
    pub code: Code,
    fixups: Vec<(usize, Label, Fix)>,
}

pub fn cond(c: Cc) -> u32 {
    match c {
        Cc::E => 0,
        Cc::Ne => 1,
        Cc::Ae => 2,
        Cc::B => 3,
        Cc::S => 4,
        Cc::Ns => 5,
        Cc::O => 6,
        Cc::A => 8,
        Cc::Be => 9,
        Cc::Ge => 10,
        Cc::Lt => 11,
        Cc::Gt => 12,
        Cc::Le => 13,
    }
}

/// Mantık komutlarının sabiti: 2, 4, … 64 bitlik parçanın yinelenmesi, parça da döndürülmüş ardışık birlerdir. (N, immr, imms) alanı.
pub fn bitmask(v: u64) -> Option<u32> {
    if v == 0 || v == u64::MAX {
        return None;
    }
    let size = [2u32, 4, 8, 16, 32].into_iter().find(|s| v == v.rotate_right(*s)).unwrap_or(64);
    let mask = u64::MAX >> (64 - size);
    let part = v & mask;
    let ones = part.count_ones();
    let run = u64::MAX >> (64 - ones);
    let turn = |r: u32| if r == 0 { part } else { (part << r | part >> (size - r)) & mask };
    // `part`, `run`ın sağa `r` döndürülmüşü: geri çevirince ardışık birler çıkar.
    let r = (0..size).find(|r| turn(*r) == run)?;
    let n = (size == 64) as u32;
    let imms = (!(2 * size - 1) & 0x3f) | (ones - 1);
    Some(n << 22 | r << 16 | imms << 10)
}

has_code!(Asm);

impl Asm {
    pub fn w(&mut self, word: u32) {
        self.b(&word.to_le_bytes());
    }

    /// Etiketlerin yerlerini yazar; koşullu atlama hedefine yetişmiyorsa yanlış (uzak kip gerekir).
    pub fn finish(&mut self) -> bool {
        let mut near = true;
        let base = self.at.base + CODE_OFF;
        for (at, l, fix) in std::mem::take(&mut self.fixups) {
            let to = self.addr(l);
            let mut or = |at: usize, bits: u32| {
                let w = u32::from_le_bytes(self.buf[at..at + 4].try_into().unwrap()) | bits;
                self.buf[at..at + 4].copy_from_slice(&w.to_le_bytes());
            };
            let d = (to as i64 - at as i64) >> 2;
            match fix {
                Fix::B26 => {
                    assert!((-(1 << 25)..1 << 25).contains(&d), "iç hata: 128 MB'den uzak atlama");
                    or(at, d as u32 & 0x3ff_ffff);
                }
                Fix::B19 if (-(1 << 18)..1 << 18).contains(&d) => or(at, (d as u32 & 0x7_ffff) << 5),
                Fix::B19 => near = false,
                Fix::Page => {
                    let (hi, lo) = page(base + at as u64, base + to as u64);
                    or(at, hi);
                    or(at + 4, lo << 10);
                }
                Fix::PageLoad => {
                    let (hi, lo) = page(base + at as u64, base + to as u64);
                    debug_assert!(lo % 8 == 0);
                    or(at, hi);
                    or(at + 4, lo / 8 << 10);
                }
            }
        }
        near
    }

    // ---- hesap ----

    pub fn op3(&mut self, op: Op3, d: A, a: A, b: A) {
        self.w(op as u32 | b.n() << 16 | a.n() << 5 | d.n());
    }

    /// `op d, a, b, lsl/lsr/asr #n`: toplama, çıkarma ve mantık komutlarında.
    pub fn op3_shift(&mut self, op: Op3, d: A, a: A, b: A, by: Bit, n: u32) {
        let kind = match by {
            Bit::Shl => 0,
            Bit::Shr => 1,
            _ => 2,
        };
        self.w(op as u32 | kind << 22 | b.n() << 16 | n << 10 | a.n() << 5 | d.n());
    }

    pub fn op2(&mut self, op: Op2, d: A, a: A) {
        self.w(op as u32 | a.n() << 5 | d.n());
    }

    /// `madd d, a, b, c` (c + a·b) ya da `msub` (c − a·b)
    pub fn madd(&mut self, sub: bool, d: A, a: A, b: A, c: A) {
        self.w(0x9b00_0000 | b.n() << 16 | (sub as u32) << 15 | c.n() << 10 | a.n() << 5 | d.n());
    }

    /// Toplama ve çıkarmanın sabitli biçimi: 12 bit ya da 12 bit kaydırılmış; sığmazsa yazılmaz. 31 numara `sp`dir (bayraklıda hedef sıfır).
    pub fn add_i(&mut self, op: Op3, d: A, a: A, v: u32) -> bool {
        let base = match op {
            Op3::Add => 0x9100_0000,
            Op3::Adds => 0xb100_0000,
            Op3::Sub => 0xd100_0000,
            _ => 0xf100_0000,
        };
        let (shift, imm) = if v < 1 << 12 { (0, v) } else { (1, v >> 12) };
        if imm >= 1 << 12 || shift == 1 && v & 0xfff != 0 {
            return false;
        }
        self.w(base | shift << 22 | imm << 10 | a.n() << 5 | d.n());
        true
    }

    /// `and`, `orr`, `eor` sabitle; sabit kodlanamıyorsa yazılmaz.
    pub fn bit_i(&mut self, op: Op3, d: A, a: A, v: u64) -> bool {
        let Some(bits) = bitmask(v) else { return false };
        let base = match op {
            Op3::And => 0x9200_0000,
            Op3::Orr => 0xb200_0000,
            _ => 0xd200_0000,
        };
        self.w(base | bits | a.n() << 5 | d.n());
        true
    }

    /// `lsl/lsr/asr/ror d, a, #n`; `Ror32`: 32 bitlik, üst yarı sıfırlanır.
    pub fn shift_i(&mut self, op: Bit, d: A, a: A, n: u32) {
        let (r, s) = (n << 16, |s: u32| s << 10);
        let w = match op {
            Bit::Shl => 0xd340_0000 | ((64 - n) & 63) << 16 | s(63 - n),
            Bit::Shr => 0xd340_0000 | r | s(63),
            Bit::Sar => 0x9340_0000 | r | s(63),
            Bit::Ror => 0x93c0_0000 | a.n() << 16 | s(n),
            _ => 0x1380_0000 | a.n() << 16 | s(n),
        };
        self.w(w | a.n() << 5 | d.n());
    }

    /// `ubfx`/`sbfx d, a, #0, #bits`: alt bitler, sıfırla ya da işaretle genişler.
    pub fn extend(&mut self, d: A, a: A, bits: u32, signed: bool) {
        self.w(if signed { 0x9340_0000 } else { 0xd340_0000 } | (bits - 1) << 10 | a.n() << 5 | d.n());
    }

    /// `cset d, c`
    pub fn cset(&mut self, d: A, c: Cc) {
        self.csinc(d, ZR, ZR, c.not());
    }

    /// `d = c ? a : b + 1`
    pub fn csinc(&mut self, d: A, a: A, b: A, c: Cc) {
        self.w(0x9a80_0400 | b.n() << 16 | cond(c) << 12 | a.n() << 5 | d.n());
    }

    /// `d = c ? a : b`
    pub fn csel(&mut self, d: A, a: A, b: A, c: Cc) {
        self.w(0x9a80_0000 | b.n() << 16 | cond(c) << 12 | a.n() << 5 | d.n());
    }

    /// Yazmaçtan yazmaca, türleri ne olursa olsun.
    pub fn mov(&mut self, d: A, a: A) {
        match (d.is_d(), a.is_d()) {
            _ if d == a => {}
            (false, false) => self.op3(Op3::Orr, d, ZR, a),
            (true, true) => self.op2(Op2::FMov, d, a),
            (false, true) => self.op2(Op2::ToInt, d, a),
            (true, false) => self.op2(Op2::ToFloat, d, a),
        }
    }

    /// Yığın yazmacına ya da ondan.
    pub fn mov_sp(&mut self, d: A, a: A) {
        self.add_i(Op3::Add, d, a, 0);
    }

    /// Sabit: en az sayıda `movz`/`movn` + `movk`, ya da tek `orr`.
    pub fn imm(&mut self, d: A, v: i64) {
        let v = v as u64;
        let part = |i: u32| (v >> (16 * i)) as u32 & 0xffff;
        let count = |skip: u32| (0..4).filter(|i| part(*i) != skip).count();
        let (zeros, ones) = (count(0), count(0xffff));
        if zeros > 1 && ones > 1 && self.bit_i(Op3::Orr, d, ZR, v) {
            return;
        }
        let neg = ones < zeros;
        let skip = if neg { 0xffff } else { 0 };
        let mut first = true;
        for i in 0..4 {
            let p = part(i);
            // Hepsi atlanacaksa son parça yine de yazılır.
            if p == skip && !(first && i == 3) {
                continue;
            }
            let (base, bits) = match (first, neg) {
                (true, true) => (0x9280_0000, !p & 0xffff),
                (true, false) => (0xd280_0000, p),
                _ => (0xf280_0000, p),
            };
            self.w(base | i << 21 | bits << 5 | d.n());
            first = false;
        }
    }

    // ---- ondalık ----

    /// `fcmp a, b`: küçükse N, eşitse Z ve C, büyükse C, sıralanamazsa C ve V.
    pub fn fcmp(&mut self, a: A, b: A) {
        self.w(0x1e60_2000 | b.n() << 16 | a.n() << 5);
    }

    /// `fmov d, #sabit`: ±(16…31)/16 · 2^(−3…4); başkası yazılmaz.
    pub fn fmov_i(&mut self, d: A, bits: u64) -> bool {
        let exp = bits >> 54 & 0x1ff;
        if bits << 16 != 0 || exp != 0x100 && exp != 0xff {
            return false;
        }
        let imm = (bits >> 63 << 7 | (exp & 1) << 6 | bits >> 48 & 0x3f) as u32;
        self.w(0x1e60_1000 | imm << 13 | d.n());
        true
    }

    /// `movi d, #0`
    pub fn fzero(&mut self, d: A) {
        self.w(0x2f00_e400 | d.n());
    }

    // ---- bellek ----

    /// `ldr`/`str [taban + uzaklık]`; uzaklık sığmazsa `t` kullanılır.
    pub fn mem(&mut self, w: W, store: bool, r: A, base: A, off: i32, t: A) {
        let (log, load, save) = w.codes();
        let code = if store { save } else { load };
        let regs = base.n() << 5 | r.n();
        if off >= 0 && off & ((1 << log) - 1) == 0 && off >> log < 1 << 12 {
            return self.w(code | (off as u32 >> log) << 10 | regs);
        }
        // `ldur`/`stur`: 9 bit işaretli
        if (-256..256).contains(&off) {
            return self.w(code & !(1 << 24) | (off as u32 & 0x1ff) << 12 | regs);
        }
        self.imm(t, off as i64);
        // Yazmaç uzaklıklı biçimde de taban `sp` olabilir.
        self.w(code & !(1 << 24) | 1 << 21 | t.n() << 16 | 0x6800 | regs);
    }

    /// `ldr`/`str [taban + i, lsl #boy]`
    pub fn mem_x(&mut self, w: W, store: bool, r: A, base: A, i: A, scaled: bool) {
        let (_, load, save) = w.codes();
        let code = if store { save } else { load };
        self.w(code & !(1 << 24) | 1 << 21 | i.n() << 16 | 0x6800 | (scaled as u32) << 12 | base.n() << 5 | r.n());
    }

    /// `ldr r, [taban], #adım` ve `str`: adresi sonra ilerletir (adım −256…255).
    pub fn mem_post(&mut self, w: W, store: bool, r: A, base: A, step: i32) {
        let (_, load, save) = w.codes();
        let code = if store { save } else { load };
        self.w(code & !(1 << 24) | (step as u32 & 0x1ff) << 12 | 0x400 | base.n() << 5 | r.n());
    }

    pub fn load(&mut self, r: A, base: A, off: i32, t: A) {
        self.mem(if r.is_d() { W::D } else { W::X }, false, r, base, off, t);
    }

    pub fn store(&mut self, base: A, off: i32, r: A, t: A) {
        self.mem(if r.is_d() { W::D } else { W::X }, true, r, base, off, t);
    }

    /// `stp a, b, [sp, #-16]!`
    pub fn push2(&mut self, a: A, b: A) {
        self.w(0xa9bf_0000 | b.n() << 10 | SP.n() << 5 | a.n());
    }

    /// `ldp a, b, [sp], #16`
    pub fn pop2(&mut self, a: A, b: A) {
        self.w(0xa8c1_0000 | b.n() << 10 | SP.n() << 5 | a.n());
    }

    /// `ldp`/`stp a, b, [taban + uzaklık]`: uzaklık 8'in katı, −512…504.
    pub fn pair(&mut self, store: bool, a: A, b: A, base: A, off: i32) {
        debug_assert!(off % 8 == 0 && (-512..512).contains(&off) && a.is_d() == b.is_d());
        let code = if a.is_d() { 0x6d00_0000 } else { 0xa900_0000 };
        self.w(code | (!store as u32) << 22 | ((off / 8) as u32 & 0x7f) << 15 | b.n() << 10 | base.n() << 5 | a.n());
    }

    /// `stlxr w_s, r, [base]`: `s` 0 ise yazıldı.
    pub fn stlxr(&mut self, s: A, r: A, base: A) {
        self.w(0xc800_fc00 | s.n() << 16 | base.n() << 5 | r.n());
    }

    /// `stlr`, `stlrb`, `stlrh`: öncekiler görünmeden yazılmaz.
    pub fn stlr(&mut self, w: W, r: A, base: A) {
        let (log, ..) = w.codes();
        self.w(0x089f_fc00 | log << 30 | base.n() << 5 | r.n());
    }

    // ---- adres ----

    /// Etiketin adresi (iki komut).
    pub fn lea(&mut self, d: A, l: Label) {
        self.fixups.push((self.buf.len(), l, Fix::Page));
        self.w(0x9000_0000 | d.n());
        self.w(0x9100_0000 | d.n() << 5 | d.n());
    }

    /// Etiketteki sekiz bayt; `t` adres için kullanılır.
    pub fn load_l(&mut self, r: A, l: Label, t: A) {
        self.fixups.push((self.buf.len(), l, Fix::PageLoad));
        self.w(0x9000_0000 | t.n());
        self.load(r, t, 0, t);
    }

    /// Sıfır dolu verideki `off`un adresi.
    pub fn lea_bss(&mut self, d: A, off: u32) {
        let (hi, lo) = page(self.at.base + CODE_OFF + self.buf.len() as u64, self.at.bss + off as u64);
        self.w(0x9000_0000 | hi | d.n());
        if lo != 0 {
            self.add_i(Op3::Add, d, d, lo);
        }
    }

    // ---- akış ----

    fn jump(&mut self, code: u32, l: Label, fix: Fix) {
        self.fixups.push((self.buf.len(), l, fix));
        self.w(code);
    }

    pub fn jmp(&mut self, l: Label) {
        self.jump(0x1400_0000, l, Fix::B26);
    }

    pub fn call(&mut self, l: Label) {
        self.jump(0x9400_0000, l, Fix::B26);
    }

    pub fn jcc(&mut self, c: Cc, l: Label) {
        self.short_jump(0x5400_0000 | cond(c), 1, l);
    }

    /// `cbz`/`cbnz r`
    pub fn cbz(&mut self, r: A, nonzero: bool, l: Label) {
        self.short_jump(0xb400_0000 | (nonzero as u32) << 24 | r.n(), 1 << 24, l);
    }

    /// `flip`: koşulu tersine çeviren bit.
    fn short_jump(&mut self, code: u32, flip: u32, l: Label) {
        if self.at.far {
            // Ters koşul sonraki komutu atlar.
            self.w(code ^ flip | 2 << 5);
            return self.jmp(l);
        }
        self.jump(code, l, Fix::B19);
    }

    pub fn call_r(&mut self, r: A) {
        self.w(0xd63f_0000 | r.n() << 5);
    }

    pub fn ret(&mut self) {
        self.w(0xd65f_03c0);
    }

    pub fn svc(&mut self) {
        self.w(0xd400_0001);
    }
}

/// `adrp` alanı ve sayfanın içindeki uzaklık.
fn page(pc: u64, to: u64) -> (u32, u32) {
    let d = (to >> 12) as i64 - (pc >> 12) as i64;
    assert!((-(1 << 20)..1 << 20).contains(&d), "iç hata: 4 GB'den uzak adres");
    ((d as u32 & 3) << 29 | (d as u32 >> 2 & 0x7_ffff) << 5, to as u32 & 0xfff)
}

#[cfg(test)]
mod sinama {
    use super::*;

    struct Rng(u64);

    impl Rng {
        fn n(&mut self, max: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 8) % max
        }

        /// Genel yazmaç; 31 sıfır yazmacıdır.
        fn x(&mut self) -> A {
            A(self.n(32) as u8)
        }

        fn f(&mut self) -> A {
            A::d(self.n(32) as u8)
        }
    }

    const CCS: [Cc; 13] = [Cc::O, Cc::B, Cc::Ae, Cc::E, Cc::Ne, Cc::S, Cc::Ns, Cc::Be, Cc::A, Cc::Lt, Cc::Ge, Cc::Le, Cc::Gt];

    fn cc(c: Cc) -> &'static str {
        ["eq", "ne", "hs", "lo", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le"][cond(c) as usize]
    }

    /// 31: `z` sıfır, `sp` yığın.
    fn t(r: A, top: &str) -> String {
        match r.0 {
            31 => top.into(),
            32.. => format!("d{}", r.0 - 32),
            n => format!("x{n}"),
        }
    }

    fn z(r: A) -> String {
        t(r, "xzr")
    }

    fn sp(r: A) -> String {
        t(r, "sp")
    }

    fn wz(r: A) -> String {
        if r.0 == 31 { "wzr".into() } else { format!("w{}", r.0) }
    }

    /// Her komuttan bir örnek: çevirici metni ve kodu.
    fn samples(g: &mut Rng) -> Vec<(String, Vec<u8>)> {
        let mut out: Vec<(String, Vec<u8>)> = Vec::new();
        let mut put = |text: String, f: &mut dyn FnMut(&mut Asm)| {
            let mut a = Asm::default();
            f(&mut a);
            out.push((text, a.code.buf));
        };
        use Op3::*;
        let int = [
            (Add, "add"),
            (Adds, "adds"),
            (Sub, "sub"),
            (Subs, "subs"),
            (And, "and"),
            (Orr, "orr"),
            (Eor, "eor"),
            (Mul, "mul"),
            (Smulh, "smulh"),
            (Umulh, "umulh"),
            (Sdiv, "sdiv"),
            (Udiv, "udiv"),
            (Lsl, "lsl"),
            (Lsr, "lsr"),
            (Asr, "asr"),
            (Ror, "ror"),
        ];
        for (i, (op, name)) in int.into_iter().enumerate() {
            let (d, a, b, n) = (g.x(), g.x(), g.x(), g.n(64) as u32);
            put(format!("{name} {}, {}, {}", z(d), z(a), z(b)), &mut |s| s.op3(op, d, a, b));
            if i < 7 {
                for (by, k) in [(Bit::Shl, "lsl"), (Bit::Shr, "lsr"), (Bit::Sar, "asr")] {
                    put(format!("{name} {}, {}, {}, {k} #{n}", z(d), z(a), z(b)), &mut |s| s.op3_shift(op, d, a, b, by, n));
                }
            }
            if i < 4 {
                let v = if g.n(2) == 0 { g.n(4096) as u32 } else { (1 + g.n(4095) as u32) << 12 };
                let to = if i % 2 == 0 { sp(d) } else { z(d) };
                put(format!("{name} {to}, {}, #{v}", sp(a)), &mut |s| assert!(s.add_i(op, d, a, v)));
            }
            if (4..7).contains(&i) {
                let size = 2u32 << g.n(6);
                let run = u64::MAX >> (64 - (1 + g.n(size as u64 - 1)));
                let mut v = run;
                let mut have = size;
                while have < 64 {
                    v |= v << have;
                    have *= 2;
                }
                let v = v.rotate_right(g.n(64) as u32);
                put(format!("{name} {}, {}, #{v:#x}", sp(d), z(a)), &mut |s| assert!(s.bit_i(op, d, a, v)));
            }
        }
        let (d, a, b, c, n) = (g.x(), g.x(), g.x(), g.x(), g.n(64) as u32);
        put(format!("ror {}, {}, {}", wz(d), wz(a), wz(b)), &mut |s| s.op3(RorW, d, a, b));
        put(format!("madd {}, {}, {}, {}", z(d), z(a), z(b), z(c)), &mut |s| s.madd(false, d, a, b, c));
        put(format!("msub {}, {}, {}, {}", z(d), z(a), z(b), z(c)), &mut |s| s.madd(true, d, a, b, c));
        for (op, k) in [(Bit::Shl, "lsl"), (Bit::Shr, "lsr"), (Bit::Sar, "asr"), (Bit::Ror, "ror")] {
            put(format!("{k} {}, {}, #{n}", z(d), z(a)), &mut |s| s.shift_i(op, d, a, n));
        }
        put(format!("ror {}, {}, #{}", wz(d), wz(a), n % 32), &mut |s| s.shift_i(Bit::Ror32, d, a, n % 32));
        for bits in [8, 16, 32] {
            put(format!("ubfx {}, {}, #0, #{bits}", z(d), z(a)), &mut |s| s.extend(d, a, bits, false));
            put(format!("sbfx {}, {}, #0, #{bits}", z(d), z(a)), &mut |s| s.extend(d, a, bits, true));
        }
        for c in CCS {
            put(format!("csel {}, {}, {}, {}", z(d), z(a), z(b), cc(c)), &mut |s| s.csel(d, a, b, c));
            put(format!("csinc {}, {}, {}, {}", z(d), z(a), z(b), cc(c)), &mut |s| s.csinc(d, a, b, c));
            if c != Cc::O {
                put(format!("cset {}, {}", z(d), cc(c)), &mut |s| s.cset(d, c));
            }
        }
        for (op, name) in [(Op2::Clz, "clz"), (Op2::Rev, "rev")] {
            put(format!("{name} {}, {}", z(d), z(a)), &mut |s| s.op2(op, d, a));
        }
        let base = g.x();
        for (op, name) in [(Op2::Ldar, "ldar"), (Op2::Ldaxr, "ldaxr")] {
            put(format!("{name} {}, [{}]", z(d), sp(base)), &mut |s| s.op2(op, d, base));
        }
        for (op, name) in [(Op2::LdarB, "ldarb"), (Op2::LdarH, "ldarh"), (Op2::LdarW, "ldar")] {
            put(format!("{name} {}, [{}]", wz(d), sp(base)), &mut |s| s.op2(op, d, base));
        }
        put(format!("stlr {}, [{}]", z(d), sp(base)), &mut |s| s.stlr(W::X, d, base));
        put(format!("stlr {}, [{}]", wz(d), sp(base)), &mut |s| s.stlr(W::W, d, base));
        put(format!("stlrh {}, [{}]", wz(d), sp(base)), &mut |s| s.stlr(W::H, d, base));
        put(format!("stlrb {}, [{}]", wz(d), sp(base)), &mut |s| s.stlr(W::B, d, base));
        // Durum yazmacı ötekilerden ayrı olmalı.
        let (st, r, at) = (A(g.n(10) as u8), A(10 + g.n(10) as u8), A(20 + g.n(12) as u8));
        put(format!("stlxr {}, {}, [{}]", wz(st), z(r), sp(at)), &mut |s| s.stlxr(st, r, at));
        // Ondalıklar
        let (fd, fa, fb) = (g.f(), g.f(), g.f());
        for (op, name) in [(FAdd, "fadd"), (FSub, "fsub"), (FMul, "fmul"), (FDiv, "fdiv")] {
            put(format!("{name} {}, {}, {}", z(fd), z(fa), z(fb)), &mut |s| s.op3(op, fd, fa, fb));
        }
        let one = [(Op2::FMov, "fmov"), (Op2::FAbs, "fabs"), (Op2::FNeg, "fneg"), (Op2::FSqrt, "fsqrt")];
        for (op, name) in one {
            put(format!("{name} {}, {}", z(fd), z(fa)), &mut |s| s.op2(op, fd, fa));
        }
        put(format!("fmov {}, {}", z(d), z(fa)), &mut |s| s.op2(Op2::ToInt, d, fa));
        put(format!("fmov {}, {}", z(fd), z(a)), &mut |s| s.op2(Op2::ToFloat, fd, a));
        put(format!("scvtf {}, {}", z(fd), z(a)), &mut |s| s.op2(Op2::Scvtf, fd, a));
        put(format!("fcvtzs {}, {}", z(d), z(fa)), &mut |s| s.op2(Op2::Fcvtzs, d, fa));
        put(format!("fcmp {}, {}", z(fa), z(fb)), &mut |s| s.fcmp(fa, fb));
        put(format!("movi {}, #0", z(fd)), &mut |s| s.fzero(fd));
        let v = (16 + g.n(16)) as f64 / 16.0 * 2f64.powi(g.n(8) as i32 - 3) * if g.n(2) == 0 { 1.0 } else { -1.0 };
        put(format!("fmov {}, #{v:?}", z(fd)), &mut |s| assert!(s.fmov_i(fd, v.to_bits())));
        // Bellek
        let sizes = [
            (W::B, "ldrb", "strb", 'w'),
            (W::H, "ldrh", "strh", 'w'),
            (W::W, "ldr", "str", 'w'),
            (W::X, "ldr", "str", 'x'),
            (W::SB, "ldrsb", "", 'x'),
            (W::SH, "ldrsh", "", 'x'),
            (W::SW, "ldrsw", "", 'x'),
            (W::D, "ldr", "str", 'd'),
        ];
        for (w, load, save, kind) in sizes {
            for store in [false, true] {
                let name = if store { save } else { load };
                if name.is_empty() {
                    continue;
                }
                let r = if kind == 'd' { fd } else { d };
                let rt = if kind == 'w' { wz(r) } else { z(r) };
                let (log, ..) = w.codes();
                let far = (g.n(4096) as i32) << log;
                let near = g.n(512) as i32 - 256;
                put(format!("{name} {rt}, [{}, #{far}]", sp(base)), &mut |s| s.mem(w, store, r, base, far, A(9)));
                let unscaled = if near >= 0 && near & ((1 << log) - 1) == 0 {
                    name.into()
                } else {
                    name.replacen("dr", "dur", 1).replacen("str", "stur", 1)
                };
                put(format!("{unscaled} {rt}, [{}, #{near}]", sp(base)), &mut |s| s.mem(w, store, r, base, near, A(9)));
                put(format!("{name} {rt}, [{}, {}]", sp(base), z(b)), &mut |s| s.mem_x(w, store, r, base, b, false));
                if log > 0 {
                    put(format!("{name} {rt}, [{}, {}, lsl #{log}]", sp(base), z(b)), &mut |s| s.mem_x(w, store, r, base, b, true));
                }
                // Taban ile yazmaç ayrı olmalı.
                let (r, at) = (if kind == 'd' { fd } else { A(g.n(10) as u8) }, A(10 + g.n(22) as u8));
                let rt = if kind == 'w' { wz(r) } else { z(r) };
                put(format!("{name} {rt}, [{}], #{near}", sp(at)), &mut |s| s.mem_post(w, store, r, at, near));
            }
        }
        let (p, q, off) = (A(g.n(15) as u8), A(15 + g.n(15) as u8), 8 * (g.n(128) as i32 - 64));
        put(format!("stp {}, {}, [{}, #{off}]", z(p), z(q), sp(base)), &mut |s| s.pair(true, p, q, base, off));
        put(format!("ldp {}, {}, [{}, #{off}]", z(p), z(q), sp(base)), &mut |s| s.pair(false, p, q, base, off));
        let (fp, fq) = (A(p.0 + 32), A(q.0 + 32));
        put(format!("stp {}, {}, [{}, #{off}]", z(fp), z(fq), sp(base)), &mut |s| s.pair(true, fp, fq, base, off));
        put(format!("ldp {}, {}, [{}, #{off}]", z(fp), z(fq), sp(base)), &mut |s| s.pair(false, fp, fq, base, off));
        put(format!("stp {}, {}, [sp, #-16]!", z(p), z(q)), &mut |s| s.push2(p, q));
        put(format!("ldp {}, {}, [sp], #16", z(p), z(q)), &mut |s| s.pop2(p, q));
        // Akış: etiket hep bir sonraki komuttur ya da kendisi.
        let mut flow = |text: String, back: bool, f: &mut dyn FnMut(&mut Asm, Label)| {
            put(format!("{text} #{}", if back { -4 } else { 4 }), &mut |s| {
                let l = s.label();
                if back {
                    s.bind(l);
                    s.w(0);
                    f(s, l);
                } else {
                    f(s, l);
                    s.bind(l);
                }
                assert!(s.finish());
                if back {
                    s.buf.drain(..4);
                }
            });
        };
        for back in [false, true] {
            flow("b".into(), back, &mut |s, l| s.jmp(l));
            flow("bl".into(), back, &mut |s, l| s.call(l));
            for c in CCS {
                flow(format!("b.{}", cc(c)), back, &mut |s, l| s.jcc(c, l));
            }
            flow(format!("cbz {},", z(d)), back, &mut |s, l| s.cbz(d, false, l));
            flow(format!("cbnz {},", z(d)), back, &mut |s, l| s.cbz(d, true, l));
        }
        put(format!("blr {}", z(a)), &mut |s| s.call_r(a));
        put("ret".into(), &mut |s| s.ret());
        put("svc #0".into(), &mut |s| s.svc());
        out
    }

    /// Çeviricinin verdiği baytlar.
    fn llvm(lines: &[String]) -> Vec<u8> {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut p = Command::new("llvm-mc")
            .args(["-triple=aarch64", "-mattr=+v8a", "-show-encoding"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("llvm-mc yok");
        let (mut input, text) = (p.stdin.take().unwrap(), lines.join("\n") + "\n");
        let feed = std::thread::spawn(move || input.write_all(text.as_bytes()).unwrap());
        let out = p.wait_with_output().unwrap();
        feed.join().unwrap();
        assert!(out.status.success(), "llvm-mc bir satırı tanımadı");
        let text = String::from_utf8(out.stdout).unwrap();
        let bytes = |l: &str| {
            let at = l.split("encoding: [").nth(1)?.trim_end_matches(']').to_string();
            Some(at.split(',').map(|b| u8::from_str_radix(b.trim_start_matches("0x"), 16).unwrap()).collect::<Vec<u8>>())
        };
        text.lines().filter_map(bytes).flatten().collect()
    }

    #[test]
    #[ignore = "llvm-mc ister"]
    fn llvm_ile_ayni() {
        let mut g = Rng(0x9e37_79b9_7f4a_7c15);
        let all: Vec<(String, Vec<u8>)> = (0..400).flat_map(|_| samples(&mut g)).collect();
        let want = llvm(&all.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>());
        assert_eq!(want.len(), 4 * all.len());
        for ((text, got), want) in all.iter().zip(want.chunks(4)) {
            assert_eq!(got, want, "{text}");
        }
        println!("{} komut aynı", all.len());
    }

    /// `llvm-mc` olmayan yerde de kodlayıcının değişmediği görülsün: bir turun özeti (yukarıdaki sınama doğrularken yazıldı).
    #[test]
    fn kodlar_degismedi() {
        let mut g = Rng(1);
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for (_, b) in (0..20).flat_map(|_| samples(&mut g)) {
            b.iter().for_each(|x| h = (h ^ *x as u64).wrapping_mul(0x100_0000_01b3));
        }
        assert_eq!(h, 17476306724802759388);
    }

    /// Kodlanabilen 5334 sabitin hepsi, başkası değil: tanımından üretilenle aynı küme.
    #[test]
    fn mantik_sabitleri() {
        let mut all = std::collections::HashSet::new();
        for size in [2u32, 4, 8, 16, 32, 64] {
            for ones in 1..size {
                for turn in 0..size {
                    let mut v = u64::MAX >> (64 - ones);
                    let mut have = size;
                    while have < 64 {
                        v |= v << have;
                        have *= 2;
                    }
                    let v = v.rotate_right(turn);
                    all.insert(v);
                    let bits = bitmask(v).expect("kodlanabilir");
                    // Alanlardan geri okuma (Arm belgesi, DecodeBitMasks).
                    let (n, r, s) = (bits >> 22, bits >> 16 & 63, bits >> 10 & 63);
                    let len = 31 - (n << 6 | (!s & 63)).leading_zeros();
                    let esize = 1 << len;
                    let (s, r) = (s & (esize - 1), r & (esize - 1));
                    let mut w = u64::MAX >> (63 - s);
                    let mut have = esize;
                    while have < 64 {
                        w |= w << have;
                        have *= 2;
                    }
                    assert_eq!(w.rotate_right(r), v);
                }
            }
        }
        assert_eq!(all.len(), 5334);
        let mut g = Rng(7);
        for _ in 0..200_000 {
            let v = g.n(u64::MAX) & g.n(u64::MAX) | (u64::MAX << g.n(64));
            assert_eq!(bitmask(v).is_some(), all.contains(&v), "{v:#x}");
        }
        assert!(bitmask(0).is_none() && bitmask(u64::MAX).is_none());
    }

    /// Sabit kurma: komutlar yorumlanınca aynı değer, gereksiz komut yok.
    #[test]
    fn sabitler() {
        let mut g = Rng(3);
        let mut hard = vec![0i64, 1, -1, i64::MIN, i64::MAX, 0xffff, 0x1_0000, -0x1_0000, 0xffff_ffff, u32::MAX as i64 + 1];
        for _ in 0..200_000 {
            let v = (0..4).fold(0u64, |v, _| v << 16 | [0, 0xffff, g.n(65536)][g.n(3) as usize]);
            hard.push(v as i64);
        }
        for v in hard {
            let mut a = Asm::default();
            a.imm(A(5), v);
            let mut x = 0u64;
            for w in a.buf.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())) {
                let (at, p) = (16 * (w >> 21 & 3), (w >> 5 & 0xffff) as u64);
                x = match w >> 23 & 0x1ff {
                    0x1a5 => p << at,
                    0x125 => !(p << at),
                    0x1e5 => x & !(0xffff << at) | p << at,
                    0x164 => v as u64, // orr: `mantik_sabitleri`
                    _ => panic!("{w:#x}"),
                };
            }
            assert_eq!(x, v as u64);
            let parts = |skip: u64| (0..4).filter(|i| (v as u64) >> (16 * i) & 0xffff != skip).count();
            assert!(a.buf.len() / 4 <= parts(0).min(parts(0xffff)).max(1));
        }
    }

    /// Uzak kipte koşullu atlama: ters koşul bir komut atlar, `b` hedefe gider.
    #[test]
    fn uzak_atlama() {
        for far in [false, true] {
            let mut a = Asm::default();
            a.at.far = far;
            let l = a.label();
            a.jcc(Cc::Lt, l);
            a.b(&vec![0; 1 << 20]);
            a.bind(l);
            assert_eq!(a.finish(), far);
            if far {
                let w = |i: usize| u32::from_le_bytes(a.buf[4 * i..4 * i + 4].try_into().unwrap());
                assert_eq!(w(0), 0x5400_0000 | 2 << 5 | cond(Cc::Ge));
                assert_eq!(w(1), 0x1400_0000 | ((1 << 20) / 4 + 1));
            }
        }
    }

    /// `fmov` sabitleri: kodlanabilen 256 değerin dışında hiçbiri.
    #[test]
    fn ondalik_sabitleri() {
        let ok = |v: f64| Asm::default().fmov_i(A::d(0), v.to_bits());
        for v in [0.0, -0.0, 0.1, 32.0, 0.0625, 33.0, 1.03125, 2f64.powi(63), f64::INFINITY, f64::NAN, f64::MIN_POSITIVE] {
            assert!(!ok(v), "{v}");
        }
        for e in -3..5 {
            (16..32).for_each(|m| assert!(ok(m as f64 / 16.0 * 2f64.powi(e)) && ok(m as f64 / -16.0 * 2f64.powi(e))));
        }
        let mut g = Rng(5);
        assert!((0..100_000).filter(|_| ok(f64::from_bits(g.n(u64::MAX) << 40))).count() < 300);
    }

    /// `adrp` + `add`: sayfa sınırlarının kıyısında, ileri ve geri.
    #[test]
    fn sayfa_adresi() {
        let mut g = Rng(11);
        for _ in 0..100_000 {
            let (pc, to) = (0x40_0000 + 4 * g.n(1 << 20), 0x40_0000 + g.n(1 << 29));
            for (pc, to) in [(pc, to), (to & !3, pc)] {
                let (hi, lo) = page(pc, to);
                let d = ((hi >> 5 & 0x7_ffff) << 2 | hi >> 29 & 3) as i64;
                let d = (d << 43) >> 43;
                assert_eq!(((pc & !0xfff) as i64 + (d << 12) + lo as i64) as u64, to);
            }
        }
    }
}
