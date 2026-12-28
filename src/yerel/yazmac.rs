//! Yazmaç ataması (A2): canlılık çözümlemesi + ağırlıklı doğrusal tarama. Her sanal yazmaç ömrü boyunca tek yerdedir:
//! bir işlemci yazmacı ya da çerçevede bir yuva. Üretici geçicilerin numaralarını yeniden kullanır; bloğundan çıkmayan her değer
//! önce kendi numarasına ayrılır (`split`), yoksa geçici, ilk ve son kullanımı arasındaki bütün kodda yaşıyor görünür.
//!
//! Konumlar: `i`. komutun okumaları 2i, yazması 2i+1. Komut hedefini okumalarından sonra yazar; okumaları kendi içindeki
//! çağrıdan sonraya kalan komutların (`Write`, `MoveMem`…) işlenenleri 2i+1'de okunmuş sayılır.
//! rax, rcx, rdx üretecin geçicileridir; r15 çağrı derinliği. Çağıran korur: rsi, rdi, r8, r11. Çağrılan korur: rbx, r9, r10, r12–r14, xmm8–xmm13
//! (dış ABI yok: paylaşım bize ait; çağrıyı aşan değer çok olduğundan korunanlar fazla).

use super::ara::{Func, Op, Piece, V};
use super::deger::FIX;
use super::x86::R;
use std::collections::HashMap;

/// İşlemci yazmacı: kodlayıcının numarasıyla.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reg(pub u8);

/// Hedefin değer taşıyabilen yazmaçları.
pub struct RegSet {
    /// Çağıranın koruduğu.
    pub volatile: &'static [Reg],
    /// Çağrılanın koruduğu.
    pub saved: &'static [Reg],
    pub f_volatile: &'static [Reg],
    pub f_saved: &'static [Reg],
    /// Bellek komutlarının ilk işlenenlerinin sırayla yüklendiği yazmaçlardan değer taşıyabilenler.
    pub args: &'static [Reg],
}

macro_rules! regs {
    ($($r:ident)*) => { &[$(Reg(R::$r as u8)),*] };
}

pub static X86: RegSet = RegSet {
    volatile: regs!(Si Di R8 R11),
    saved: regs!(Bx R12 R13 R14 R9 R10),
    // xmm0 ve xmm1 geçici.
    f_volatile: regs!(X2 X3 X4 X5 X6 X7 X14 X15),
    f_saved: regs!(X8 X9 X10 X11 X12 X13),
    args: regs!(Di Si),
};

/// Windows'un görevli programı: r14 iş parçacığının verisini gösterir (`x86.rs`, `Asm::base`).
pub static X86_BASE: RegSet =
    RegSet { volatile: X86.volatile, saved: regs!(Bx R12 R13 R9 R10), f_volatile: X86.f_volatile, f_saved: X86.f_saved, args: X86.args };

macro_rules! nums {
    ($($n:literal)*) => { &[$(Reg($n)),*] };
}

/// x0–x5, x8, x16, x17 ve d0, d1 geçici; x18 sistemindir; x27 programın verisi, x28 çağrı payı (`arm_uret.rs`). 32 + n: dn.
/// Ondalıkların korunanı dış ABI'dekiyle aynıdır.
pub static ARM: RegSet = RegSet {
    volatile: nums!(9 10 11 12 13 14 15 6 7),
    saved: nums!(19 20 21 22 23 24 25 26),
    f_volatile: nums!(34 35 36 37 38 39 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63),
    f_saved: nums!(40 41 42 43 44 45 46 47),
    args: &[],
};

impl RegSet {
    pub fn is_saved(&self, r: Reg) -> bool {
        self.saved.contains(&r) || self.f_saved.contains(&r)
    }
}

#[derive(Clone, Default)]
pub struct Alloc {
    /// Sıra: önce tek sözcüklüler (`regs`), sonra sabit bölgelerin sözcükleri.
    pub reg: Vec<Option<Reg>>,
    /// Kullanılan, çağrılanın koruyacağı yazmaçlar.
    pub saved: Vec<Reg>,
    /// Çerçeve yuvası (yazmaçta olmayanlar); parametrelerin yeri çağıranın çerçevesidir.
    pub slot: Vec<u32>,
    pub slots: u32,
    /// Girişte yazmaca yüklenecek parametreler.
    pub load: Vec<(u32, Reg)>,
}

pub fn index(f: &Func, r: u32) -> usize {
    if r >= FIX { (f.regs + r - FIX) as usize } else { r as usize }
}

macro_rules! visitor {
    ($ad:ident $(, $m:tt)?) => {
        /// Komutun okudukları (`geç`: komutun içindeki çağrıdan sonra da okunuyor mu) ve yazdıkları.
        pub(super) fn $ad(op: &$($m)? Op, mut read: impl FnMut(&$($m)? V, bool), mut write: impl FnMut(&$($m)? u32)) {
            match op {
                Op::Mov(d, v)
                | Op::Neg(d, v, _)
                | Op::Not(d, v)
                | Op::Load(d, v, _)
                | Op::LoadAcquire(d, v)
                | Op::LoadB(d, v, _)
                | Op::LoadN(d, v, ..)
                | Op::DevLoad(d, v, _)
                | Op::Bswap(d, v)
                | Op::Class(d, v)
                | Op::Pow2(d, v)
                | Op::FNeg(d, v)
                | Op::FAbs(d, v)
                | Op::FSqrt(d, v)
                | Op::I2F(d, v)
                | Op::F2I(d, v) => {
                    read(v, false);
                    write(d);
                }
                Op::Bin(_, d, x, y, _)
                | Op::Try(_, d, x, y, _)
                | Op::Set(_, d, x, y)
                | Op::Wrap(_, d, x, y)
                | Op::Lea(d, x, y)
                | Op::LoadX(d, x, y)
                | Op::FBin(_, d, x, y)
                | Op::FSet(_, d, x, y)
                | Op::Bit(_, d, x, y)
                | Op::DivU(_, d, x, y)
                | Op::MulHi(d, x, y) => {
                    read(x, false);
                    read(y, false);
                    write(d);
                }
                Op::Str(d, _)
                | Op::Items(d, _)
                | Op::Desc(d, _)
                | Op::GetGlobal(d, ..)
                | Op::Param(d, _)
                | Op::GlobalAddr(d, ..)
                | Op::HeapAddr(d)
                | Op::SharedAddr(d)
                | Op::FuncAddr(d, _)
                | Op::TaskBlock(d)
                | Op::Addr(d, _)
                | Op::Powers(d)
                | Op::Table(d, _)
                | Op::Chars(d) => write(d),
                Op::Syscall(d, _, args) | Op::Win(d, _, args) => {
                    for a in args {
                        read(a, false);
                    }
                    write(d);
                }
                Op::Label(_) | Op::Jmp(_) | Op::GlobalReady(_) | Op::Flush | Op::NoMem => {}
                Op::PortIn(d, v, _) => {
                    read(v, false);
                    write(d);
                }
                Op::PortOut(x, y, _)
                | Op::DevStore(x, y, _)
                | Op::Br(_, x, y, _)
                | Op::FBr(_, x, y, ..)
                | Op::Ret(x, y)
                | Op::Store(x, _, y)
                | Op::StoreB(x, _, y)
                | Op::StoreN(x, _, y, _) => {
                    read(x, false);
                    read(y, false);
                }
                Op::StoreX(x, y, z) => {
                    read(x, false);
                    read(y, false);
                    read(z, false);
                }
                Op::Spawn(d, _, v) => {
                    read(v, false);
                    write(d);
                }
                Op::Child(d, _, x, y) => {
                    read(x, false);
                    read(y, false);
                    write(d);
                }
                Op::Xchg(d, a, v) => {
                    read(a, false);
                    read(v, false);
                    write(d);
                }
                Op::Cas(d, a, x, y) => {
                    read(a, false);
                    read(x, false);
                    read(y, false);
                    write(d);
                }
                Op::SetGlobal(_, v) | Op::Exit(v) => read(v, false),
                Op::Call { args, d, .. } => {
                    for a in args {
                        read(a, false);
                    }
                    write(d);
                }
                Op::CallPtr { code, args, d, .. } => {
                    for a in args {
                        read(a, false);
                    }
                    read(code, true);
                    write(d);
                }
                Op::Rt { args, d, d2, .. } => {
                    for a in args {
                        read(a, false);
                    }
                    write(d);
                    if let Some(d) = d2 {
                        write(d);
                    }
                }
                Op::Write(ps) => {
                        for p in ps {
                            if let Piece::Int(v) | Piece::Str(v) | Piece::Bool(v) | Piece::Float(v, _) | Piece::Nat(v, _) = p {
                                read(v, true);
                            }
                        }
                    }
                Op::Panic(ps, _) => {
                        for p in ps {
                            if let Piece::Int(v) | Piece::Str(v) | Piece::Bool(v) | Piece::Float(v, _) | Piece::Nat(v, _) = p {
                                read(v, false);
                            }
                        }
                    }
                Op::PanicIf(_, x, y, ps, _) => {
                    read(x, false);
                    read(y, false);
                    for p in ps {
                            if let Piece::Int(v) | Piece::Str(v) | Piece::Bool(v) | Piece::Float(v, _) | Piece::Nat(v, _) = p {
                                read(v, false);
                            }
                        }
                }
                Op::MoveMem(x, y, z) | Op::MoveBytes(x, y, z) => {
                    read(x, true);
                    read(y, true);
                    read(z, true);
                }
                Op::Mmap(d, v) => {
                    read(v, true);
                    write(d);
                }
                Op::Mremap(d, x, y, z) => {
                    read(x, true);
                    read(y, true);
                    read(z, true);
                    write(d);
                }
                Op::Munmap(x, y) => {
                    read(x, true);
                    read(y, true);
                }
            }
        }
    };
}
visitor!(visit);
visitor!(visit_mut, mut);

/// Çağıranın koruduğu yazmaçları bozan komutlar.
pub(super) fn clobbers(op: &Op) -> bool {
    matches!(
        op,
        Op::Call { .. }
            | Op::CallPtr { .. }
            | Op::Rt { .. }
            | Op::Syscall(..)
            | Op::Win(..)
            | Op::Flush
            | Op::Write(_)
            | Op::MoveMem(..)
            | Op::MoveBytes(..)
            | Op::Mmap(..)
            | Op::Munmap(..)
            | Op::Mremap(..)
            | Op::TaskBlock(_)
            | Op::Spawn(..)
            | Op::Child(..)
    )
}

fn ends_block(op: &Op) -> bool {
    matches!(
        op,
        Op::Jmp(_) | Op::Br(..) | Op::Try(..) | Op::FBr(..) | Op::Ret(..) | Op::Panic(..) | Op::Exit(_) | Op::Call { err: Some(_), .. }
    )
}

struct Span {
    v: usize,
    from: usize,
    to: usize,
    weight: u64,
    crosses: bool,
}

/// Temel bloklar ve blokların canlı giriş ve çıkışları (bölmeden önceki sıralarla).
pub(super) struct Blocks {
    pub(super) starts: Vec<usize>,
    pub(super) words: usize,
    pub(super) live_in: Vec<u64>,
    live_out: Vec<u64>,
    /// Komutun içinde bulunduğu döngü sayısı.
    depth: Vec<u32>,
}

impl Blocks {
    pub(super) fn end(&self, b: usize, len: usize) -> usize {
        self.starts.get(b + 1).copied().unwrap_or(len)
    }

    pub(super) fn out(&self, b: usize, v: usize) -> bool {
        self.live_out[b * self.words + v / 64] >> (v % 64) & 1 == 1
    }
}

impl Span {
    /// Ağırlık / ömür karşılaştırması.
    fn density(&self, o: &Span) -> std::cmp::Ordering {
        let len = |s: &Span| (s.to - s.from + 1) as u128;
        (self.weight as u128 * len(o)).cmp(&(o.weight as u128 * len(self)))
    }
}

pub fn alloc(f: &mut Func, set: &RegSet) -> Alloc {
    if cfg!(debug_assertions) || super::check_mode() { checked(f, set) } else { assign(f, set).0 }
}

/// Sonucu `atama_denetimi` ile doğrulanan atama.
pub(super) fn checked(f: &mut Func, set: &RegSet) -> Alloc {
    let old = f.clone();
    let (out, dead) = assign(f, set);
    super::atama_denetimi::check(&old, f, &out, &dead, set);
    out
}

/// Atama ve silinen komutlar.
fn assign(f: &mut Func, set: &RegSet) -> (Alloc, Vec<bool>) {
    let n = (f.regs + f.fixed) as usize;
    // Adresi alınan yuva bellekte kalır; bölgenin bir sözcüğünün adresi alındıysa bütün bölge.
    let mut fixed = vec![false; n];
    for op in &f.code {
        if let Op::Addr(_, r) = op {
            if *r < FIX {
                fixed[*r as usize] = true;
            } else {
                let (at, len) = *f.regions.iter().rev().find(|(at, _)| *at <= r - FIX).expect("iç hata: bölgesiz sözcük");
                (at..at + len).for_each(|w| fixed[(f.regs + w) as usize] = true);
            }
        }
    }
    let mut blocks = blocks(f, n);
    let old = f.regs as usize;
    split(f, &blocks, &fixed);
    let dead = copies(f, &mut blocks, old as u32, &fixed);
    let new = f.regs as usize - old;
    fixed.splice(old..old, std::iter::repeat_n(false, new));
    let n = n + new;
    let mut out = Alloc { reg: vec![None; n], slot: vec![u32::MAX; n], ..Default::default() };
    let spans = spans(f, &blocks, &fixed, old);
    let ranges: Vec<(usize, usize, usize)> = spans.iter().map(|x| (x.v, x.from, x.to)).collect();
    scan(f, spans, &mut out, set);
    // Kalanlar yuvaya. Bölge sözcükleri artan sırada ardışık kalır.
    for v in f.params as usize..n {
        if fixed[v] {
            out.slot[v] = out.slots;
            out.slots += 1;
        }
    }
    // Ömrü bitenin yuvası sonrakine geçer (`ranges` başlangıç sırasındadır).
    let mut free: std::collections::BinaryHeap<std::cmp::Reverse<(usize, u32)>> = Default::default();
    for (v, from, to) in ranges {
        if v < f.params as usize || out.reg[v].is_some() {
            continue;
        }
        let slot = match free.peek() {
            Some(std::cmp::Reverse((end, s))) if *end < from => {
                let s = *s;
                free.pop();
                s
            }
            _ => {
                out.slots += 1;
                out.slots - 1
            }
        };
        out.slot[v] = slot;
        free.push(std::cmp::Reverse((to, slot)));
    }
    (out, dead)
}

/// Bloğunun içinde yazılıp orada biten her değere yeni numara verir.
fn split(f: &mut Func, blocks: &Blocks, fixed: &[bool]) {
    let old = f.regs;
    let (mut left, mut name) = (vec![0u32; fixed.len()], vec![u32::MAX; fixed.len()]);
    for b in 0..blocks.starts.len() {
        let range = blocks.starts[b]..blocks.end(b, f.code.len());
        let at = |r: u32| if r >= FIX { (old + r - FIX) as usize } else { r as usize };
        let mut seen = Vec::new();
        for op in &f.code[range.clone()] {
            visit(op, |v, _| seen.extend(if let V::R(r) = v { Some(at(*r)) } else { None }), |_| {});
            visit(
                op,
                |_, _| {},
                |d| {
                    left[at(*d)] += 1;
                    seen.push(at(*d));
                },
            );
        }
        // Sondan başa: `name[v]`, `v`nin sıradaki okumasının adı (`u32::MAX`: okuma yok); `left[v]`, bloğun kalanındaki yazmalar.
        let (mut regs, mut floats) = (f.regs, Vec::new());
        let mut fresh = |r: u32| {
            floats.extend(f.floats.contains(&r).then_some(regs));
            regs += 1;
            regs - 1
        };
        for &v in &seen {
            name[v] = if blocks.out(b, v) { v as u32 } else { u32::MAX };
        }
        for op in f.code[range].iter_mut().rev() {
            visit_mut(
                op,
                |_, _| {},
                |d| {
                    let v = at(*d);
                    left[v] -= 1;
                    let n = std::mem::replace(&mut name[v], u32::MAX);
                    if !fixed[v] && n != v as u32 {
                        *d = if n == u32::MAX { fresh(*d) } else { n };
                    }
                },
            );
            visit_mut(
                op,
                |x, _| {
                    let V::R(r) = x else { return };
                    let v = at(*r);
                    if name[v] == u32::MAX {
                        name[v] = if fixed[v] || left[v] == 0 { v as u32 } else { fresh(*r) };
                    }
                    if name[v] != v as u32 {
                        *r = name[v];
                    }
                },
                |_| {},
            );
        }
        f.regs = regs;
        f.floats.extend(floats);
    }
}

pub(super) fn blocks(f: &Func, n: usize) -> Blocks {
    let code = &f.code;
    let mut starts = vec![0usize];
    let mut label_block = vec![usize::MAX; f.labels as usize];
    for (i, op) in code.iter().enumerate() {
        if (matches!(op, Op::Label(_)) || i > 0 && ends_block(&code[i - 1])) && *starts.last().unwrap() != i {
            starts.push(i);
        }
        if let Op::Label(l) = op {
            label_block[*l as usize] = starts.len() - 1;
        }
    }
    let nb = starts.len();
    let end = |b: usize| starts.get(b + 1).copied().unwrap_or(code.len());
    let words = n.div_ceil(64);
    let (mut gen_, mut kill) = (vec![0u64; nb * words], vec![0u64; nb * words]);
    let mut depth = vec![0u32; code.len()];
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); nb];
    for b in 0..nb {
        for op in &code[starts[b]..end(b)] {
            let (g, k) = (&mut gen_[b * words..(b + 1) * words], &mut kill[b * words..(b + 1) * words]);
            visit(
                op,
                |v, _| {
                    if let V::R(r) = v {
                        let v = index(f, *r);
                        if k[v / 64] >> (v % 64) & 1 == 0 {
                            g[v / 64] |= 1 << (v % 64);
                        }
                    }
                },
                |_| {},
            );
            visit(
                op,
                |_, _| {},
                |d| {
                    let v = index(f, *d);
                    k[v / 64] |= 1 << (v % 64);
                },
            );
        }
        let last = end(b) - 1;
        let (target, falls) = match &code[last] {
            Op::Jmp(l) => (Some(*l), false),
            Op::Br(.., l) | Op::FBr(.., l) | Op::Try(.., l) | Op::Call { err: Some(l), .. } => (Some(*l), true),
            Op::Ret(..) | Op::Panic(..) | Op::Exit(_) => (None, false),
            _ => (None, true),
        };
        if let Some(l) = target {
            let t = label_block[l as usize];
            succ[b].push(t);
            // Geri atlama: döngü gövdesinin kullanımları ağır basar.
            if starts[t] <= last {
                depth[starts[t]..=last].iter_mut().for_each(|d| *d += 1);
            }
        }
        if falls && b + 1 < nb {
            succ[b].push(b + 1);
        }
    }
    let (mut live_in, mut live_out) = (gen_.clone(), vec![0u64; nb * words]);
    loop {
        let mut changed = false;
        for b in (0..nb).rev() {
            for w in 0..words {
                let o = succ[b].iter().fold(0, |a, s| a | live_in[s * words + w]);
                let i = gen_[b * words + w] | o & !kill[b * words + w];
                changed |= i != live_in[b * words + w];
                live_out[b * words + w] = o;
                live_in[b * words + w] = i;
            }
        }
        if !changed {
            break;
        }
    }
    Blocks { starts, words, live_in, live_out, depth }
}

/// Bloktan çıkmayan `d = s` kopyasını kaldırır: `d`nin son okumasına dek `s`ye yazılmıyorsa okumalar `s`den yapılır.
fn copies(f: &mut Func, blocks: &mut Blocks, old: u32, fixed: &[bool]) -> Vec<bool> {
    let at = |r: u32| if r >= FIX { (old + r - FIX) as usize } else { r as usize };
    // Numaranın bloktaki yazma ve son okuma yerleri.
    let (mut writes, mut last): (HashMap<u32, Vec<usize>>, HashMap<u32, usize>) = Default::default();
    let mut dead = vec![false; f.code.len()];
    for b in 0..blocks.starts.len() {
        let range = blocks.starts[b]..blocks.end(b, f.code.len());
        (writes.clear(), last.clear());
        for i in range.clone() {
            visit(
                &f.code[i],
                |v, _| {
                    if let V::R(r) = v {
                        last.insert(*r, i);
                    }
                },
                |d| writes.entry(*d).or_default().push(i),
            );
        }
        let mut same: HashMap<u32, u32> = HashMap::new();
        for i in range {
            visit_mut(
                &mut f.code[i],
                |v, _| {
                    if let V::R(r) = v
                        && let Some(s) = same.get(r)
                    {
                        *r = *s;
                    }
                },
                |_| {},
            );
            let Op::Mov(d, V::R(s)) = f.code[i] else { continue };
            // `split`in verdiği numaraya blokta bir kez yazılır.
            if !(old..FIX).contains(&d) || (s < old || s >= FIX) && fixed[at(s)] || f.floats.contains(&d) != f.floats.contains(&s) {
                continue;
            }
            let end = last.get(&d).copied().unwrap_or(i);
            if writes.get(&s).is_some_and(|w| w.iter().any(|w| (i..=end).contains(w))) {
                continue;
            }
            same.insert(d, s);
            dead[i] = true;
            let e = last.entry(s).or_insert(end);
            *e = end.max(*e);
        }
    }
    let mut gone = 0;
    let mut next = blocks.starts.iter_mut().peekable();
    for (i, dead) in dead.iter().enumerate() {
        if next.peek().is_some_and(|s| **s == i) {
            *next.next().unwrap() -= gone;
        }
        gone += *dead as usize;
    }
    let mut keep = dead.iter();
    f.code.retain(|_| !keep.next().unwrap());
    let mut keep = dead.iter();
    blocks.depth.retain(|_| !keep.next().unwrap());
    dead
}

/// Canlı aralıklar (blokların canlı giriş ve çıkışlarını örten tek aralık) ve kullanım ağırlıkları. `old`: bölmeden önceki yazmaç sayısı;
/// yeniler bloktan çıkmaz.
fn spans(f: &Func, blocks: &Blocks, fixed: &[bool], old: usize) -> Vec<Span> {
    let (code, n, new) = (&f.code, fixed.len(), f.regs as usize - old);
    let Blocks { starts, words, live_in, live_out, depth } = blocks;
    let words = *words;
    let mut s: Vec<Span> = (0..n).map(|v| Span { v, from: usize::MAX, to: 0, weight: 0, crosses: false }).collect();
    fn grow(s: &mut Span, p: usize) {
        s.from = s.from.min(p);
        s.to = s.to.max(p);
    }
    for b in 0..starts.len() {
        for w in 0..words {
            for (set, p) in
                [(live_in[b * words + w], 2 * starts[b]), (live_out[b * words + w], (2 * blocks.end(b, code.len())).saturating_sub(1))]
            {
                let mut set = set;
                while set != 0 {
                    let v = w * 64 + set.trailing_zeros() as usize;
                    grow(&mut s[if v < old { v } else { v + new }], p);
                    set &= set - 1;
                }
            }
        }
    }
    let cell = std::cell::RefCell::new(&mut s);
    for (i, op) in code.iter().enumerate() {
        let w = 10u64.pow(depth[i].min(8));
        let mark = |r: u32, p: usize| {
            let x = &mut cell.borrow_mut()[index(f, r)];
            grow(x, p);
            x.weight += w;
        };
        visit(
            op,
            |v, late| {
                if let V::R(r) = v {
                    mark(*r, 2 * i + late as usize);
                }
            },
            |d| mark(*d, 2 * i + 1),
        );
    }
    // Parametre girişte yüklenir: aralığı en baştan başlar.
    for x in s.iter_mut().take(f.params as usize) {
        if x.weight > 0 {
            x.from = 0;
        }
    }
    let calls: Vec<usize> = code.iter().enumerate().filter(|(_, o)| clobbers(o)).map(|(i, _)| i).collect();
    s.retain(|x| x.weight > 0 && !fixed[x.v]);
    for x in &mut s {
        // İlk çağrı c: 2c ≥ from; 2c < to ise değer çağrıyı aşıyor.
        let c = calls.partition_point(|c| 2 * c < x.from);
        x.crosses = calls.get(c).is_some_and(|c| 2 * c < x.to);
    }
    s.sort_by_key(|x| (x.from, x.v));
    s
}

fn scan(f: &Func, spans: Vec<Span>, out: &mut Alloc, set: &RegSet) {
    // `Mov` ile bağlı değerler aynı yazmaca konabilirse komut düşer.
    let mut hint = vec![usize::MAX; out.reg.len()];
    for op in &f.code {
        if let Op::Mov(d, V::R(s)) = op {
            let (d, s) = (index(f, *d), index(f, *s));
            hint[d] = s;
            if hint[s] == usize::MAX {
                hint[s] = d;
            }
        }
    }
    let mut float = vec![false; out.reg.len()];
    f.floats.iter().for_each(|r| float[index(f, *r)] = true);
    let mut active: Vec<(Span, Reg)> = Vec::new();
    for x in spans {
        active.retain(|(a, _)| a.to >= x.from);
        // Parametrenin yazmaca alınması bir yükleme, korunan yazmacın ilk kullanımı bir saklama + geri yükleme ister.
        let entry = (x.v < f.params as usize) as u64;
        if x.weight <= entry {
            continue;
        }
        let (volatile, saved): (&[Reg], &[Reg]) = if float[x.v] { (set.f_volatile, set.f_saved) } else { (set.volatile, set.saved) };
        let pool: Vec<Reg> = if x.crosses { saved.to_vec() } else { volatile.iter().chain(saved).copied().collect() };
        let free = |r: &Reg| active.iter().all(|(_, a)| a != r);
        let worth = |r: &Reg| f.is_main || !set.is_saved(*r) || out.saved.contains(r) || x.weight > 2 + entry;
        let want = out.reg.get(hint[x.v]).copied().flatten();
        let pick = want.filter(|r| pool.contains(r) && free(r) && worth(r)).or_else(|| pool.iter().copied().find(|r| free(r) && worth(r)));
        let r = match pick {
            Some(r) => r,
            None => {
                // Yer yok: yazmacı en seyrek kullanan (ağırlık / ömür) belleğe gider; kısa ömürlü ara değer uzun ömürlüden önce gelir.
                let victim =
                    active.iter().enumerate().filter(|(_, (_, r))| pool.contains(r)).min_by(|(_, (a, _)), (_, (b, _))| a.density(b));
                let Some((i, r)) = victim.filter(|(_, (a, _))| a.density(&x).is_lt()).map(|(i, (_, r))| (i, *r)) else { continue };
                if !worth(&r) {
                    continue;
                }
                let (a, _) = active.swap_remove(i);
                out.reg[a.v] = None;
                r
            }
        };
        if set.is_saved(r) && !out.saved.contains(&r) {
            out.saved.push(r);
        }
        out.reg[x.v] = Some(r);
        active.push((x, r));
    }
    if f.is_main {
        out.saved.clear();
    }
    out.load = (0..f.params).filter_map(|p| Some((p, out.reg[p as usize]?))).collect();
}
