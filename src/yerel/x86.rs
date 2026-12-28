//! x86-64 kodlayıcı: üreticinin kullandığı az sayıda komut biçimi. Beklenen baytlar `llvm-mc` ile üretildi (testler).

use crate::tip::Num;

use super::ara::Bit;
use super::kod::{Code, Label, To, has_code};
use super::yazmac::Reg;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum R {
    Ax = 0,
    Cx = 1,
    Dx = 2,
    Bx = 3,
    Sp = 4,
    Bp = 5,
    Si = 6,
    Di = 7,
    R8 = 8,
    R9 = 9,
    R10 = 10,
    R11 = 11,
    R12 = 12,
    R13 = 13,
    R14 = 14,
    X0 = 16,
    X1 = 17,
    X2 = 18,
    X3 = 19,
    X4 = 20,
    X5 = 21,
    X6 = 22,
    X7 = 23,
    X8 = 24,
    X9 = 25,
    X10 = 26,
    X11 = 27,
    X12 = 28,
    X13 = 29,
    X14 = 30,
    X15 = 31,
}

impl R {
    /// Ondalık (xmm) yazmacı mı?
    pub fn is_x(self) -> bool {
        self as u8 >= 16
    }
}

impl From<Reg> for R {
    fn from(r: Reg) -> R {
        use R::*;
        // 15 çağrı derinliğidir, değer taşımaz.
        const ALL: [R; 32] = [
            Ax, Cx, Dx, Bx, Sp, Bp, Si, Di, R8, R9, R10, R11, R12, R13, R14, Ax, X0, X1, X2, X3, X4, X5, X6, X7, X8, X9, X10, X11, X12,
            X13, X14, X15,
        ];
        ALL[r.0 as usize]
    }
}

/// `op xmm, xmm/m64` (F2 0F ..)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Sse {
    Sqrt = 0x51,
    Add = 0x58,
    Mul = 0x59,
    Sub = 0x5c,
    Div = 0x5e,
}

/// İşlenen: yazmaç ya da [taban + uzaklık].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum O {
    R(R),
    M(R, i32),
}

/// Koşul kodları (`jcc`, `setcc` alt dört biti). Tersi: son biti çevir.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Cc {
    O = 0,
    B = 2,
    Ae = 3,
    E = 4,
    Ne = 5,
    S = 8,
    Ns = 9,
    Be = 6,
    A = 7,
    Lt = 12,
    Ge = 13,
    Le = 14,
    Gt = 15,
}

impl Cc {
    pub fn not(self) -> Cc {
        use Cc::*;
        match self {
            E => Ne,
            Ne => E,
            Lt => Ge,
            Ge => Lt,
            Le => Gt,
            Gt => Le,
            S => Ns,
            Ns => S,
            B => Ae,
            Ae => B,
            A => Be,
            Be => A,
            O => unreachable!("iç hata: tersi kullanılmayan koşul"),
        }
    }

    /// `a cc b` yerine `b cc' a`.
    pub fn swap(self) -> Cc {
        use Cc::*;
        match self {
            Lt => Gt,
            Gt => Lt,
            Le => Ge,
            Ge => Le,
            Ae => Be,
            Be => Ae,
            B => A,
            A => B,
            c => c,
        }
    }
}

/// `81 /n` ailesi ve `r, r/m` işlem kodları.
#[derive(Clone, Copy)]
pub enum Alu {
    Add,
    Sub,
    Cmp,
    And,
    Or,
    Xor,
}

impl Alu {
    fn codes(self) -> (u8, u8) {
        match self {
            Alu::Add => (0x03, 0),
            Alu::Sub => (0x2b, 5),
            Alu::Cmp => (0x3b, 7),
            Alu::And => (0x23, 4),
            Alu::Or => (0x0b, 1),
            Alu::Xor => (0x33, 6),
        }
    }
}

/// Programın durumunun (sıfır dolu veri) başı.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Base {
    /// Komuta göre uzaklık.
    #[default]
    Fixed,
    /// `fs` tabanı durumun başıdır; değer, onu tutan sözcüğün uzaklığı.
    Fs(u32),
    /// r14. Windows `fs` tabanını saklamaz; r14'ü işletim sisteminin işlevleri korur.
    R14,
}

#[derive(Default)]
pub struct Asm {
    pub code: Code,
    /// Uzaklığın yeri, gösterdiği, ardından gelen bayt sayısı.
    fixups: Vec<(usize, To, u8)>,
    /// Görevli program: durumun yeri iş parçacığına bağlıdır (`gorev.rs`).
    pub base: Base,
    /// Mutlak adres (32 bit) isteyen yerler.
    abs: Vec<(usize, Label)>,
}

has_code!(Asm);

impl Asm {
    pub fn finish(&mut self) {
        for (at, to, tail) in std::mem::take(&mut self.fixups) {
            let rel = i32::try_from(self.place(to) - (at as i64 + 4 + tail as i64)).expect("iç hata: 2 GB'den uzak atlama");
            self.buf[at..at + 4].copy_from_slice(&rel.to_le_bytes());
        }
        for (at, l) in std::mem::take(&mut self.abs) {
            let to = self.at.code as u32 + self.addr(l) as u32;
            self.buf[at..at + 4].copy_from_slice(&to.to_le_bytes());
        }
    }

    fn i32(&mut self, v: i32) {
        self.b(&v.to_le_bytes());
    }

    /// Etiketin 32 bitlik adresi.
    pub fn abs(&mut self, l: Label) {
        self.abs.push((self.buf.len(), l));
        self.i32(0);
    }

    fn rel(&mut self, l: Label) {
        self.rel_to(To::Label(l), 0);
    }

    fn rel_to(&mut self, to: To, tail: u8) {
        self.fixups.push((self.buf.len(), to, tail));
        self.i32(0);
    }

    /// REX.W + işlem kodu + ModRM (gerekirse SIB ve uzaklık).
    fn rm(&mut self, code: &[u8], reg: u8, o: O) {
        self.rm_x(None, true, code, reg, o);
    }

    /// Ön ek + REX + işlem kodu + ModRM.
    fn rm_x(&mut self, prefix: Option<u8>, wide: bool, code: &[u8], reg: u8, o: O) {
        let (O::R(base) | O::M(base, _)) = o;
        let (reg, base_no) = (reg & 15, base as u8 & 15);
        let (b, low) = (base_no >> 3, base_no & 7);
        self.b(prefix.as_slice());
        self.b(&[0x40 | (wide as u8) << 3 | (reg >> 3) << 2 | b]);
        self.b(code);
        let reg = (reg & 7) << 3;
        match o {
            O::R(_) => self.b(&[0xc0 | reg | low]),
            O::M(_, d) => {
                let small = i8::try_from(d).is_ok();
                self.b(&[if small { 0x40 } else { 0x80 } | reg | low]);
                if low == R::Sp as u8 {
                    self.b(&[0x24]);
                }
                if small { self.b(&[d as i8 as u8]) } else { self.i32(d) }
            }
        }
    }

    /// `mov r, o`
    pub fn get(&mut self, r: R, o: O) {
        match (r.is_x(), o) {
            _ if o == O::R(r) => {}
            (false, O::R(q)) if q.is_x() => self.rm_x(Some(0x66), true, &[0x0f, 0x7e], q as u8, O::R(r)), // movq r, xmm
            (false, _) => self.rm(&[0x8b], r as u8, o),
            (true, O::R(q)) if q.is_x() => self.rm_x(None, false, &[0x0f, 0x28], r as u8, o), // movaps
            (true, O::R(_)) => self.rm_x(Some(0x66), true, &[0x0f, 0x6e], r as u8, o),        // movq xmm, r
            (true, O::M(..)) => self.rm_x(Some(0xf2), false, &[0x0f, 0x10], r as u8, o),      // movsd
        }
    }

    /// `mov o, r`
    pub fn put(&mut self, o: O, r: R) {
        match o {
            _ if o == O::R(r) => {}
            O::R(d) if d.is_x() || r.is_x() => self.get(d, O::R(r)),
            O::M(..) if r.is_x() => self.rm_x(Some(0xf2), false, &[0x0f, 0x11], r as u8, o), // movsd
            _ => self.rm(&[0x89], r as u8, o),
        }
    }

    pub fn load(&mut self, r: R, base: R, d: i32) {
        self.get(r, O::M(base, d));
    }

    pub fn store(&mut self, base: R, d: i32, r: R) {
        self.put(O::M(base, d), r);
    }

    /// `lea r, [base+d]`
    pub fn lea_m(&mut self, r: R, base: R, d: i32) {
        self.rm(&[0x8d], r as u8, O::M(base, d));
    }

    /// `lea r, [base + i*8]`
    pub fn lea8(&mut self, r: R, base: R, i: R) {
        let (r, base, i) = (r as u8, base as u8, i as u8);
        self.b(&[0x48 | (r >> 3) << 2 | (i >> 3) << 1 | base >> 3, 0x8d, 0x44 | (r & 7) << 3, 0xc0 | (i & 7) << 3 | base & 7, 0]);
    }

    /// `mov r, [base + i*8]` ya da `movsd`; `store` tersi.
    pub fn move8(&mut self, r: R, base: R, i: R, store: bool) {
        let (x, r, base, i) = (r.is_x(), r as u8 & 15, base as u8, i as u8);
        let rex = 0x40 | (r >> 3) << 2 | (i >> 3) << 1 | base >> 3;
        match x {
            true => self.b(&[0xf2, rex, 0x0f, 0x10 | store as u8]),
            false => self.b(&[rex | 8, if store { 0x89 } else { 0x8b }]),
        }
        self.b(&[0x44 | (r & 7) << 3, 0xc0 | (i & 7) << 3 | base & 7, 0]);
    }

    pub fn store_i(&mut self, base: R, d: i32, v: i32) {
        self.rm(&[0xc7], 0, O::M(base, d));
        self.i32(v);
    }

    /// `op r, o`
    pub fn alu(&mut self, op: Alu, r: R, o: O) {
        self.rm(&[op.codes().0], r as u8, o);
    }

    /// `op o, v`
    pub fn alu_i(&mut self, op: Alu, o: O, v: i32) {
        let n = op.codes().1;
        if let Ok(v) = i8::try_from(v) {
            self.rm(&[0x83], n, o);
            self.b(&[v as u8]);
        } else {
            self.rm(&[0x81], n, o);
            self.i32(v);
        }
    }

    /// `shl/shr/sar/ror r, n`; `n` yoksa `cl` kadar.
    pub fn shift(&mut self, op: Bit, r: R, n: Option<u8>) {
        let ext = match op {
            Bit::Shl => 4,
            Bit::Shr => 5,
            Bit::Sar => 7,
            Bit::Ror | Bit::Ror32 => 1,
            _ => unreachable!("iç hata: kaydırma değil"),
        };
        self.rm_x(None, op != Bit::Ror32, &[if n.is_some() { 0xc1 } else { 0xd3 }], ext, O::R(r));
        n.iter().for_each(|n| self.b(&[*n]));
    }

    /// `mov r32, o`: alt 32 bit; üst yarı sıfırlanır.
    pub fn get32(&mut self, r: R, o: O) {
        self.rm_x(None, false, &[0x8b], r as u8, o);
    }

    /// `imul r, o`
    pub fn imul(&mut self, r: R, o: O) {
        self.rm(&[0x0f, 0xaf], r as u8, o);
    }

    /// `imul r, o, v`
    pub fn imul_i(&mut self, r: R, o: O, v: i32) {
        self.rm(&[0x69], r as u8, o);
        self.i32(v);
    }

    // ---- ondalık ----

    pub fn sse(&mut self, op: Sse, r: R, o: O) {
        self.rm_x(Some(0xf2), false, &[0x0f, op as u8], r as u8, o);
    }

    /// `ucomisd r, o`: büyükse A, küçükse B, eşitse E; sıralanamazsa B, E ve P.
    pub fn ucomisd(&mut self, r: R, o: O) {
        self.rm_x(Some(0x66), false, &[0x0f, 0x2e], r as u8, o);
    }

    /// `cmpsd r, o, kip` (0 eşit, 4 farklı): bütün bitler 1 ya da 0
    pub fn cmpsd(&mut self, r: R, o: O, mode: u8) {
        self.rm_x(Some(0xf2), false, &[0x0f, 0xc2], r as u8, o);
        self.b(&[mode]);
    }

    /// `cvtsi2sd xmm, r/m64`
    pub fn cvtsi2sd(&mut self, r: R, o: O) {
        self.rm_x(Some(0xf2), true, &[0x0f, 0x2a], r as u8, o);
    }

    /// `cvttsd2si r, xmm/m64`
    pub fn cvttsd2si(&mut self, r: R, o: O) {
        self.rm_x(Some(0xf2), true, &[0x0f, 0x2c], r as u8, o);
    }

    pub fn xorps(&mut self, r: R, q: R) {
        self.rm_x(None, false, &[0x0f, 0x57], r as u8, O::R(q));
    }

    pub fn andps(&mut self, r: R, q: R) {
        self.rm_x(None, false, &[0x0f, 0x54], r as u8, O::R(q));
    }

    /// `movsd xmm, [rip+etiket]`
    pub fn load_l(&mut self, r: R, l: Label) {
        let r = r as u8 & 15;
        self.b(&[0xf2, 0x40 | (r >> 3) << 2, 0x0f, 0x10, 0x05 | (r & 7) << 3]);
        self.rel(l);
    }

    /// `mov byte [r+d], q`
    /// Bayt, 64 bite sıfırla genişletilir.
    pub fn load_b(&mut self, r: R, base: R, d: i32) {
        self.rm(&[0x0f, 0xb6], r as u8, O::M(base, d));
    }

    pub fn store_b(&mut self, base: R, d: i32, q: R) {
        self.rm_x(None, false, &[0x88], q as u8, O::M(base, d));
    }

    /// Dar öğeyi 64 bite genişleterek yükler.
    pub fn load_n(&mut self, r: R, base: R, d: i32, n: Num) {
        let (wide, code): (bool, &[u8]) = match n {
            Num::I8 => (true, &[0x0f, 0xbe]),
            Num::I16 => (true, &[0x0f, 0xbf]),
            Num::I32 => (true, &[0x63]),
            Num::U8 => (true, &[0x0f, 0xb6]),
            Num::U16 => (true, &[0x0f, 0xb7]),
            // 32 bitlik yükleme üst yarıyı sıfırlar.
            Num::U32 => (false, &[0x8b]),
            Num::U64 => (true, &[0x8b]),
        };
        self.rm_x(None, wide, code, r as u8, O::M(base, d));
    }

    pub fn store_n(&mut self, base: R, d: i32, q: R, bytes: u32) {
        let prefix = (bytes == 2).then_some(0x66);
        self.rm_x(prefix, bytes == 8, &[if bytes == 1 { 0x88 } else { 0x89 }], q as u8, O::M(base, d));
    }

    pub fn mov(&mut self, d: R, s: R) {
        self.put(O::R(d), s);
    }

    pub fn imm(&mut self, r: R, v: i64) {
        let (hi, low) = (r as u8 >> 3, r as u8 & 7);
        if v == 0 {
            if hi != 0 {
                self.b(&[0x45]);
            }
            self.b(&[0x31, 0xc0 | low << 3 | low]);
        } else if let Ok(v) = i32::try_from(v) {
            self.b(&[0x48 | hi, 0xc7, 0xc0 | low]);
            self.i32(v);
        } else if let Ok(v) = u32::try_from(v) {
            // 32 bitlik yükleme üst yarıyı sıfırlar.
            if hi != 0 {
                self.b(&[0x41]);
            }
            self.b(&[0xb8 | low]);
            self.b(&v.to_le_bytes());
        } else {
            self.b(&[0x48 | hi, 0xb8 | low]);
            self.b(&v.to_le_bytes());
        }
    }

    pub fn test(&mut self, r: R) {
        self.rm(&[0x85], r as u8, O::R(r));
    }

    pub fn jmp(&mut self, l: Label) {
        self.b(&[0xe9]);
        self.rel(l);
    }

    /// Sıralanamaz karşılaştırmada (SayıDeğil) atlar.
    pub fn jp(&mut self, l: Label) {
        self.b(&[0x0f, 0x8a]);
        self.rel(l);
    }

    pub fn jcc(&mut self, c: Cc, l: Label) {
        self.b(&[0x0f, 0x80 | c as u8]);
        self.rel(l);
    }

    /// `call [işlevin adresinin durduğu sözcük]` (Windows)
    pub fn call_import(&mut self, slot: u32) {
        self.b(&[0xff, 0x15]);
        self.rel_to(To::Iat(slot), 0);
    }

    pub fn call(&mut self, l: Label) {
        self.b(&[0xe8]);
        self.rel(l);
    }

    /// rax = koşul ? 1 : 0
    pub fn setcc(&mut self, c: Cc) {
        self.b(&[0x0f, 0x90 | c as u8, 0xc0, 0x0f, 0xb6, 0xc0]);
    }

    /// `lea r, [rip+etiket]`
    pub fn lea(&mut self, r: R, l: Label) {
        self.b(&[0x48 | (r as u8 >> 3) << 2, 0x8d, 0x05 | (r as u8 & 7) << 3]);
        self.rel(l);
    }

    /// Durumdaki sözcüğün komutu: 64 bit işlem kodu ve ModRM (yer: `off`); `tail`: ardından gelen bayt sayısı.
    fn bss(&mut self, op: u8, reg: u8, off: u32, tail: u8) {
        assert!(reg < 8, "iç hata: sabit adresli veri yalnız ilk sekiz yazmaçla");
        match self.base {
            Base::Fixed => {
                self.b(&[0x48, op, 0x05 | reg << 3]);
                self.rel_to(To::Bss(off), tail);
            }
            // `fs` ön eki REX'ten önce.
            Base::Fs(_) => {
                self.b(&[0x64, 0x48, op, 0x04 | reg << 3, 0x25]);
                self.i32(off as i32);
            }
            Base::R14 => {
                self.b(&[0x49, op, 0x86 | reg << 3]);
                self.i32(off as i32);
            }
        }
    }

    /// `lea r, [rip+uzaklık]`: ana akışın verisi, hangi görev sorarsa sorsun.
    pub fn lea_main(&mut self, r: R, off: u32) {
        self.b(&[0x48 | (r as u8 >> 3) << 2, 0x8d, 0x05 | (r as u8 & 7) << 3]);
        self.rel_to(To::Bss(off), 0);
    }

    pub fn lea_bss(&mut self, r: R, off: u32) {
        if let Base::Fs(base) = self.base {
            self.load_bss(r, base);
            return self.lea_m(r, r, off as i32);
        }
        self.bss(0x8d, r as u8, off, 0);
    }

    pub fn load_bss(&mut self, r: R, off: u32) {
        self.bss(0x8b, r as u8, off, 0);
    }

    pub fn store_bss(&mut self, off: u32, r: R) {
        self.bss(0x89, r as u8, off, 0);
    }

    pub fn store_bss_i(&mut self, off: u32, v: i32) {
        self.bss(0xc7, 0, off, 4);
        self.i32(v);
    }

    /// `cmp qword [BSS+off], 0`
    pub fn cmp_bss_0(&mut self, off: u32) {
        self.bss(0x83, 7, off, 1);
        self.b(&[0]);
    }

    pub fn push(&mut self, r: R) {
        if r as u8 > 7 {
            self.b(&[0x41]);
        }
        self.b(&[0x50 | r as u8 & 7]);
    }

    pub fn pop(&mut self, r: R) {
        if r as u8 > 7 {
            self.b(&[0x41]);
        }
        self.b(&[0x58 | r as u8 & 7]);
    }

    pub fn ret(&mut self) {
        self.b(&[0xc3]);
    }

    pub fn syscall(&mut self) {
        self.b(&[0x0f, 0x05]);
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    /// Beklenen baytlar: `llvm-mc --x86-asm-syntax=intel --show-encoding -triple=x86_64`.
    #[test]
    fn kodlama_altin_baytlari() {
        let t = |want: &[u8], f: &dyn Fn(&mut Asm)| {
            let mut a = Asm::default();
            f(&mut a);
            assert_eq!(a.buf, want);
        };
        t(&[0x48, 0x8b, 0x45, 0xf8], &|a| a.load(R::Ax, R::Bp, -8)); // mov rax, [rbp-8]
        t(&[0x48, 0x8b, 0x8d, 0xf8, 0xfe, 0xff, 0xff], &|a| a.load(R::Cx, R::Bp, -264)); // mov rcx, [rbp-264]
        t(&[0x48, 0x89, 0x54, 0x24, 0x10], &|a| a.store(R::Sp, 16, R::Dx)); // mov [rsp+16], rdx
        t(&[0x48, 0xc7, 0x45, 0xf0, 0xff, 0xff, 0xff, 0xff], &|a| a.store_i(R::Bp, -16, -1)); // mov qword ptr [rbp-16], -1
        t(&[0x48, 0x8d, 0x45, 0xf0], &|a| a.lea_m(R::Ax, R::Bp, -16)); // lea rax, [rbp-16]
        t(&[0x48, 0x03, 0x45, 0x10], &|a| a.alu(Alu::Add, R::Ax, O::M(R::Bp, 16))); // add rax, [rbp+16]
        t(&[0x48, 0x83, 0xe9, 0x05], &|a| a.alu_i(Alu::Sub, O::R(R::Cx), 5)); // sub rcx, 5
        t(&[0x48, 0x81, 0xfa, 0xe8, 0x03, 0, 0], &|a| a.alu_i(Alu::Cmp, O::R(R::Dx), 1000)); // cmp rdx, 1000
        t(&[0x48, 0x83, 0x7d, 0xf8, 0x07], &|a| a.alu_i(Alu::Cmp, O::M(R::Bp, -8), 7)); // cmp qword ptr [rbp-8], 7
        t(&[0x48, 0x0f, 0xaf, 0x45, 0xf8], &|a| a.imul(R::Ax, O::M(R::Bp, -8))); // imul rax, [rbp-8]
        t(&[0x48, 0x69, 0xc0, 0xe8, 0x03, 0, 0], &|a| a.imul_i(R::Ax, O::R(R::Ax), 1000)); // imul rax, rax, 1000
        t(&[0x48, 0x89, 0xe5], &|a| a.mov(R::Bp, R::Sp)); // mov rbp, rsp
        t(&[0x48, 0xb8, 0x89, 0x67, 0x45, 0x23, 0x01, 0, 0, 0], &|a| a.imm(R::Ax, 0x123456789)); // movabs rax, 0x123456789
        t(&[0x0f, 0x9c, 0xc0, 0x0f, 0xb6, 0xc0], &|a| a.setcc(Cc::Lt)); // setl al ; movzx eax, al
        t(&[0x48, 0x85, 0xc9], &|a| a.test(R::Cx)); // test rcx, rcx
    }

    /// Üst yazmaçlar (REX bitleri) ve özel taban kodları (r12: SIB, r13: uzaklık zorunlu).
    #[test]
    fn ust_yazmac_kodlamasi() {
        let mut a = Asm::default();
        let mut t = |want: &[u8], f: &dyn Fn(&mut Asm)| {
            a.buf.clear();
            f(&mut a);
            assert_eq!(a.buf, want);
        };
        t(&[0x41, 0x51], &|a| a.push(R::R9)); // push r9
        t(&[0x41, 0x59], &|a| a.pop(R::R9)); // pop r9
        t(&[0x4d, 0x8b, 0x65, 0x08], &|a| a.load(R::R12, R::R13, 8)); // mov r12, [r13+8]
        t(&[0x4d, 0x89, 0x4c, 0x24, 0x08], &|a| a.store(R::R12, 8, R::R9)); // mov [r12+8], r9
        t(&[0x4f, 0x8d, 0x54, 0xe5, 0], &|a| a.lea8(R::R10, R::R13, R::R12)); // lea r10, [r13+r12*8+0]
        t(&[0x4a, 0x8d, 0x44, 0xcb, 0], &|a| a.lea8(R::Ax, R::Bx, R::R9)); // lea rax, [rbx+r9*8+0]
        t(&[0x49, 0x83, 0xc3, 0xfb], &|a| a.alu_i(Alu::Add, O::R(R::R11), -5)); // add r11, -5
        t(&[0x49, 0x81, 0x7c, 0x24, 0x10, 0xe8, 0x03, 0, 0], &|a| a.alu_i(Alu::Cmp, O::M(R::R12, 16), 1000)); // cmp qword ptr [r12+16], 1000
        t(&[0x4d, 0x0f, 0xaf, 0xce], &|a| a.imul(R::R9, O::R(R::R14))); // imul r9, r14
        t(&[0x4c, 0x69, 0xca, 0x18, 0, 0, 0], &|a| a.imul_i(R::R9, O::R(R::Dx), 24)); // imul r9, rdx, 24
        t(&[0x45, 0x31, 0xed], &|a| a.imm(R::R13, 0)); // xor r13d, r13d
        t(&[0x49, 0xc7, 0xc6, 0xff, 0xff, 0xff, 0xff], &|a| a.imm(R::R14, -1)); // mov r14, -1
        t(&[0x49, 0xb9, 0x89, 0x67, 0x45, 0x23, 0x01, 0, 0, 0], &|a| a.imm(R::R9, 0x123456789)); // movabs r9, 0x123456789
        t(&[0x41, 0xb9, 0xff, 0xff, 0xff, 0xff], &|a| a.imm(R::R9, 0xffff_ffff)); // mov r9d, 0xffffffff
        t(&[0xb8, 0xef, 0xcd, 0xab, 0x89], &|a| a.imm(R::Ax, 0x89ab_cdef)); // mov eax, 0x89abcdef
        t(&[0x48, 0xc1, 0xe0, 0x19], &|a| a.shift(Bit::Shl, R::Ax, Some(25))); // shl rax, 25
        t(&[0x49, 0xc1, 0xec, 0x07], &|a| a.shift(Bit::Shr, R::R12, Some(7))); // shr r12, 7
        t(&[0x48, 0xc1, 0xfb, 0x03], &|a| a.shift(Bit::Sar, R::Bx, Some(3))); // sar rbx, 3
        t(&[0x49, 0xd3, 0xf9], &|a| a.shift(Bit::Sar, R::R9, None)); // sar r9, cl
        t(&[0x41, 0xc1, 0xcc, 0x07], &|a| a.shift(Bit::Ror32, R::R12, Some(7))); // ror r12d, 7
        t(&[0x49, 0xc1, 0xcc, 0x07], &|a| a.shift(Bit::Ror, R::R12, Some(7))); // ror r12, 7
        t(&[0x44, 0x8b, 0xe7], &|a| a.get32(R::R12, O::R(R::Di))); // mov r12d, edi
        t(&[0x40, 0x8b, 0x45, 0xf8], &|a| a.get32(R::Ax, O::M(R::Bp, -8))); // mov eax, [rbp-8]
        t(&[0x4d, 0x85, 0xe4], &|a| a.test(R::R12)); // test r12, r12
        t(&[0x4c, 0x8d, 0x65, 0xf8], &|a| a.lea_m(R::R12, R::Bp, -8)); // lea r12, [rbp-8]
    }

    /// Gereksiz REX (0x40) atılıp karşılaştırılır: kodlayıcı onu ondalık komutlarda hep yazar, anlamı değişmez.
    #[test]
    fn ondalik_kodlamasi() {
        let mut a = Asm::default();
        let mut t = |want: &[u8], f: &dyn Fn(&mut Asm)| {
            a.buf.clear();
            f(&mut a);
            let at = matches!(a.buf[0], 0x66 | 0xf2) as usize;
            if a.buf[at] == 0x40 && want[at] != 0x40 {
                a.buf.remove(at);
            }
            assert_eq!(a.buf, want);
        };
        t(&[0x66, 0x4c, 0x0f, 0x7e, 0xc8], &|a| a.get(R::Ax, O::R(R::X9))); // movq rax, xmm9
        t(&[0x66, 0x49, 0x0f, 0x7e, 0xcc], &|a| a.get(R::R12, O::R(R::X1))); // movq r12, xmm1
        t(&[0x66, 0x4c, 0x0f, 0x6e, 0xe1], &|a| a.get(R::X12, O::R(R::Cx))); // movq xmm12, rcx
        t(&[0x41, 0x0f, 0x28, 0xd7], &|a| a.put(O::R(R::X2), R::X15)); // movaps xmm2, xmm15
        t(&[0xf2, 0x45, 0x0f, 0x10, 0x44, 0x24, 0x08], &|a| a.load(R::X8, R::R12, 8)); // movsd xmm8, qword ptr [r12+8]
        t(&[0xf2, 0x0f, 0x11, 0x5c, 0x24, 0x10], &|a| a.store(R::Sp, 16, R::X3)); // movsd qword ptr [rsp+16], xmm3
        t(&[0xf2, 0x44, 0x0f, 0x58, 0xc9], &|a| a.sse(Sse::Add, R::X9, O::R(R::X1))); // addsd xmm9, xmm1
        t(&[0xf2, 0x0f, 0x5c, 0x55, 0xf8], &|a| a.sse(Sse::Sub, R::X2, O::M(R::Bp, -8))); // subsd xmm2, qword ptr [rbp-8]
        t(&[0xf2, 0x41, 0x0f, 0x59, 0xc2], &|a| a.sse(Sse::Mul, R::X0, O::R(R::X10))); // mulsd xmm0, xmm10
        t(&[0xf2, 0x0f, 0x5e, 0xc1], &|a| a.sse(Sse::Div, R::X0, O::R(R::X1))); // divsd xmm0, xmm1
        t(&[0xf2, 0x0f, 0x51, 0xdb], &|a| a.sse(Sse::Sqrt, R::X3, O::R(R::X3))); // sqrtsd xmm3, xmm3
        t(&[0x66, 0x45, 0x0f, 0x2e, 0xc8], &|a| a.ucomisd(R::X9, O::R(R::X8))); // ucomisd xmm9, xmm8
        t(&[0xf2, 0x41, 0x0f, 0xc2, 0xc1, 0x04], &|a| a.cmpsd(R::X0, O::R(R::X9), 4)); // cmpneqsd xmm0, xmm9
        t(&[0xf2, 0x4d, 0x0f, 0x2a, 0xcc], &|a| a.cvtsi2sd(R::X9, O::R(R::R12))); // cvtsi2sd xmm9, r12
        t(&[0xf2, 0x4d, 0x0f, 0x2c, 0xcc], &|a| a.cvttsd2si(R::R9, O::R(R::X12))); // cvttsd2si r9, xmm12
        t(&[0x44, 0x0f, 0x57, 0xc9], &|a| a.xorps(R::X9, R::X1)); // xorps xmm9, xmm1
        t(&[0x0f, 0x54, 0xd1], &|a| a.andps(R::X2, R::X1)); // andps xmm2, xmm1
        t(&[0x4d, 0x0f, 0xb6, 0x4c, 0x24, 0x03], &|a| a.load_b(R::R9, R::R12, 3)); // movzx r9, byte ptr [r12+3]
        t(&[0x41, 0x88, 0x74, 0x24, 0x03], &|a| a.store_b(R::R12, 3, R::Si)); // mov byte ptr [r12+3], sil
        t(&[0x48, 0x23, 0xc1], &|a| a.alu(Alu::And, R::Ax, O::R(R::Cx))); // and rax, rcx (yükleme biçimi)
        t(&[0x48, 0x0b, 0x45, 0xf8], &|a| a.alu(Alu::Or, R::Ax, O::M(R::Bp, -8))); // or rax, qword ptr [rbp-8]
    }

    #[test]
    fn atlama_uzakligi() {
        let mut a = Asm::default();
        let l = a.label();
        a.jmp(l);
        a.b(&[0x90, 0x90]);
        a.bind(l);
        a.finish();
        assert_eq!(a.buf, [0xe9, 2, 0, 0, 0, 0x90, 0x90]);
    }
}
