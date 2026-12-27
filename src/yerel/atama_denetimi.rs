//! Yazmaç atamasının denetçisi (yalnız sınama: hata ayıklama derlemesi ya da `ENTOBI_YEREL_DENETIM=1`).
//!
//! `yazmac::alloc` kodu değiştirir (değerleri böler, kopyaları siler) ve her değere bir yer verir; buradaki bir yanlış,
//! programın sessizce yanlış sonuç vermesidir ve ancak o yere denk gelen program görür. Denetçi atamanın nasıl yapıldığına
//! bakmaz: önceki ve sonraki kodu yan yana yürütür, her değerin güncel halinin hangi yerlerde durduğunu kendisi izler.
//! Okunan yerde o değer yoksa atama yanlıştır.

use super::ara::{Func, Op, V};
use super::yazmac::{Alloc, Reg, RegSet, blocks, clobbers, index, visit, visit_mut};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    Reg(Reg),
    Slot(u32),
    /// Parametrenin çağıranın çerçevesindeki yeri.
    Home(u32),
}

/// Önceki kodun değeri → güncel halinin durduğu yerler. `None`: henüz yazılmamış, içeriği önemsiz. Bulunmayan: ölü sayılmış.
type State = HashMap<usize, Option<Vec<Place>>>;

struct Check<'a> {
    old: &'a Func,
    new: &'a Func,
    al: &'a Alloc,
    set: &'a RegSet,
    /// Önceki kodda silinen komutlar.
    dead: &'a [bool],
    /// Önceki komutun sonraki koddaki sırası.
    at: Vec<usize>,
    /// Adresi alınan (yeri değişemeyen) değerler; önceki kodun sıraları.
    pinned: Vec<bool>,
}

fn regs(op: &Op) -> (Vec<(V, bool)>, Vec<u32>) {
    let (mut r, mut w) = (Vec::new(), Vec::new());
    visit(op, |v, late| r.push((*v, late)), |_| {});
    visit(op, |_, _| {}, |d| w.push(*d));
    (r, w)
}

/// Yazmaç numaraları silinmiş komut.
fn shape(op: &Op) -> Op {
    let mut op = op.clone();
    visit_mut(
        &mut op,
        |v, _| {
            if let V::R(r) = v {
                *r = 0;
            }
        },
        |_| {},
    );
    visit_mut(&mut op, |_, _| {}, |d| *d = 0);
    if let Op::Addr(_, r) = &mut op {
        *r = 0;
    }
    op
}

impl Check<'_> {
    fn place(&self, r: u32) -> Place {
        let v = index(self.new, r);
        match self.al.reg[v] {
            Some(r) => Place::Reg(r),
            None if (v as u32) < self.new.params => Place::Home(v as u32),
            None => Place::Slot(self.al.slot[v]),
        }
    }

    /// `p`ye yazıldı: eski içeriği gitti.
    fn lose(s: &mut State, p: impl Fn(&Place) -> bool) {
        s.values_mut().flatten().for_each(|x| x.retain(|q| !p(q)));
    }

    fn step(&self, s: &mut State, i: usize) -> Result<(), String> {
        let op = &self.old.code[i];
        if self.dead[i] {
            let Op::Mov(d, V::R(x)) = op else { return Err("silinen komut kopya değil".into()) };
            let held = s.get(&index(self.old, *x)).cloned().ok_or("silinen kopyanın kaynağı ölü")?;
            s.insert(index(self.old, *d), held);
            return Ok(());
        }
        let now = &self.new.code[self.at[i]];
        let ((or, ow), (nr, nw)) = (regs(op), regs(now));
        let read = |s: &State, late: bool| {
            for ((a, l), (b, _)) in or.iter().zip(&nr) {
                let (V::R(a), V::R(b)) = (a, b) else { continue };
                let p = self.place(*b);
                match s.get(&index(self.old, *a)) {
                    _ if *l != late => {}
                    Some(None) => {}
                    Some(Some(x)) if x.contains(&p) => {}
                    x => return Err(format!("{a} değeri {p:?} yerinde aranıyor, durduğu yer {x:?}")),
                }
            }
            Ok(())
        };
        // Bu komutlar işlenenlerini sırayla `args`a yükler: sonraki işlenen öncekinin yükleneceği yazmaçta duramaz.
        if matches!(now, Op::MoveMem(..) | Op::MoveBytes(..) | Op::Munmap(..) | Op::Mremap(..)) {
            for (k, (v, _)) in nr.iter().enumerate() {
                if let V::R(r) = v
                    && self.set.args.iter().take(k).any(|x| self.place(*r) == Place::Reg(*x))
                {
                    return Err(format!("{k}. işlenen yüklenmeden eziliyor"));
                }
            }
        }
        read(s, false)?;
        if clobbers(op) {
            Self::lose(s, |p| matches!(p, Place::Reg(r) if self.set.volatile.contains(r) || self.set.f_volatile.contains(r)));
        }
        read(s, true)?;
        for (k, (a, b)) in ow.iter().zip(&nw).enumerate() {
            let p = self.place(*b);
            if nw[..k].iter().any(|x| self.place(*x) == p) {
                return Err(format!("iki sonuç aynı yerde: {p:?}"));
            }
            Self::lose(s, |q| *q == p);
            s.insert(index(self.old, *a), Some(vec![p]));
        }
        Ok(())
    }

    /// Akıştan bağımsız koşullar.
    fn shape(&self) -> Result<(), String> {
        let (old, new, al) = (self.old, self.new, self.al);
        if self.at.last().map_or(0, |n| n + 1) != new.code.len() {
            return Err("komut sayısı tutmuyor".into());
        }
        for (i, op) in old.code.iter().enumerate().filter(|(i, _)| !self.dead[*i]) {
            let now = &new.code[self.at[i]];
            if shape(op) != shape(now) {
                return Err(format!("{i}. komut değişmiş: {op:?} → {now:?}"));
            }
            let (a, b) = (regs(op), regs(now));
            let pairs = a.0.iter().zip(&b.0).filter_map(|x| if let ((V::R(a), _), (V::R(b), _)) = x { Some((*a, *b)) } else { None });
            let addr = if let (Op::Addr(_, a), Op::Addr(_, b)) = (op, now) { Some((*a, *b)) } else { None };
            for (a, b) in pairs.chain(a.1.iter().copied().zip(b.1.iter().copied())).chain(addr) {
                if old.floats.contains(&a) != new.floats.contains(&b) {
                    return Err(format!("{i}. komutta {a} → {b}: yazmaç sınıfı değişmiş"));
                }
                if self.pinned[index(old, a)] && a != b {
                    return Err(format!("{i}. komutta adresi alınan {a} başka değere bölünmüş ({b})"));
                }
            }
        }
        for r in al.reg.iter().flatten() {
            if self.set.is_saved(*r) && !new.is_main && !al.saved.contains(r) {
                return Err(format!("{r:?} korunmuyor"));
            }
        }
        // Adresi alınan değer yazmaçta olamaz, yuvasını kimseyle paylaşamaz; bölgenin sözcükleri ardışıktır.
        let shift = |v: usize| if v < old.regs as usize { v } else { v + (new.regs - old.regs) as usize };
        let mut owner: HashMap<u32, usize> = HashMap::new();
        for v in (0..self.pinned.len()).filter(|v| self.pinned[*v]) {
            let n = shift(v);
            if al.reg[n].is_some() {
                return Err(format!("adresi alınan {v} yazmaçta"));
            }
            if v >= old.params as usize && (al.slot[n] >= al.slots || owner.insert(al.slot[n], n).is_some()) {
                return Err(format!("adresi alınan {v} yuvası geçersiz"));
            }
        }
        for (n, s) in al.slot.iter().enumerate() {
            if *s != u32::MAX && (*s >= al.slots || owner.get(s).is_some_and(|o| *o != n)) {
                return Err(format!("{n} yuvası ({s}) geçersiz ya da adresi alınanınkiyle ortak"));
            }
        }
        for (at, len) in &old.regions {
            let words = (*at..at + len).map(|w| (old.regs + w) as usize);
            let slots: Vec<u32> = words.filter(|v| self.pinned[*v]).map(|v| al.slot[shift(v)]).collect();
            if !slots.is_empty() && (slots.len() != *len as usize || slots.windows(2).any(|w| w[1] != w[0] + 1)) {
                return Err(format!("{at}. bölgenin sözcükleri ardışık değil: {slots:?}"));
            }
        }
        Ok(())
    }

    fn run(&self) -> Result<(), String> {
        self.shape()?;
        let (old, n) = (self.old, (self.old.regs + self.old.fixed) as usize);
        let bl = &blocks(old, n);
        let label: HashMap<u32, usize> =
            old.code.iter().enumerate().filter_map(|(i, op)| if let Op::Label(l) = op { Some((*l, i)) } else { None }).collect();
        let block_of = |i: usize| bl.starts.partition_point(|s| *s <= i) - 1;
        let live = |b: usize| (0..n).filter(move |v| bl.live_in[b * bl.words + v / 64] >> (v % 64) & 1 == 1);
        let mut first: State = live(0).map(|v| (v, None)).collect();
        for p in 0..old.params {
            first.insert(p as usize, Some(vec![Place::Home(p)]));
        }
        for (p, r) in &self.al.load {
            Self::lose(&mut first, |q| *q == Place::Reg(*r));
            first.entry(*p as usize).or_default().get_or_insert_default().push(Place::Reg(*r));
        }
        let mut at_start: Vec<Option<State>> = bl.starts.iter().map(|_| None).collect();
        at_start[0] = Some(first);
        let mut work = std::collections::BTreeSet::from([0usize]);
        while let Some(b) = work.pop_first() {
            let mut s = at_start[b].clone().expect("iç hata: başlangıcı olmayan blok");
            let end = bl.end(b, old.code.len());
            for i in bl.starts[b]..end {
                self.step(&mut s, i).map_err(|e| format!("{i}. komut {:?}: {e}", old.code[i]))?;
            }
            let (target, falls) = match &old.code[end - 1] {
                Op::Jmp(l) => (Some(l), false),
                Op::Br(.., l) | Op::FBr(.., l) | Op::Call { err: Some(l), .. } => (Some(l), true),
                Op::Ret(..) | Op::Panic(..) | Op::Exit(_) => (None, false),
                _ => (None, true),
            };
            for t in target.map(|l| block_of(label[l])).into_iter().chain((falls && end < old.code.len()).then_some(b + 1)) {
                // Birleşme: değer yalnız iki yoldan da gelinen yerdedir.
                let next = &mut at_start[t];
                let mut changed = next.is_none();
                match next {
                    None => *next = Some(live(t).filter_map(|v| Some((v, s.get(&v)?.clone()))).collect()),
                    Some(have) => have.retain(|v, x| {
                        let Some(y) = s.get(v) else {
                            changed = true;
                            return false;
                        };
                        match (&mut *x, y) {
                            (_, None) => {}
                            (None, Some(_)) => {
                                *x = y.clone();
                                changed = true;
                            }
                            (Some(x), Some(y)) => {
                                let n = x.len();
                                x.retain(|p| y.contains(p));
                                changed |= x.len() != n;
                            }
                        }
                        true
                    }),
                }
                if changed {
                    work.insert(t);
                }
            }
        }
        Ok(())
    }
}

/// `old`: atamadan önceki kod; `dead`: ondan silinen komutlar.
pub fn check(old: &Func, new: &Func, al: &Alloc, dead: &[bool], set: &RegSet) {
    let mut n = 0;
    let at = dead.iter().map(|d| if *d { n } else { (n, n += 1).0 }).collect();
    let mut pinned = vec![false; (old.regs + old.fixed) as usize];
    for op in &old.code {
        if let Op::Addr(_, r) = op {
            let whole = old.regions.iter().find(|(at, len)| *r >= super::deger::FIX && (*at..at + len).contains(&(r - super::deger::FIX)));
            match whole {
                Some((at, len)) => (*at..at + len).for_each(|w| pinned[(old.regs + w) as usize] = true),
                None => pinned[*r as usize] = true,
            }
        }
    }
    if let Err(e) = (Check { old, new, al, set, dead, at, pinned }).run() {
        panic!("iç hata: yazmaç ataması yanlış ('{}'): {e}", old.name);
    }
}

#[cfg(test)]
mod sinama {
    use super::super::ara::{Bin, Cc, FBin, FCc, Piece};
    use super::super::deger::FIX;
    use super::*;

    struct Rng(u64);

    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((self.0 >> 33) % n as u64) as usize
        }

        fn one(&mut self, x: &[u32]) -> u32 {
            x[self.below(x.len())]
        }
    }

    /// Anlamı olmayan ama biçimce doğru bir fonksiyon: az değerli ve çok değerli, döngülü, çağrılı.
    fn random(r: &mut Rng) -> Func {
        let many = [4, 9, 20, 40][r.below(4)];
        let (regs, params) = (4 + r.below(many) as u32, r.below(4) as u32);
        let mut regions = Vec::new();
        let mut fixed = 0;
        for _ in 0..r.below(4) {
            let n = 1 + r.below(3) as u32;
            regions.push((fixed, n));
            fixed += n;
        }
        let labels = 1 + r.below(8) as u32;
        let all: Vec<u32> = (0..regs).chain((0..fixed).map(|w| FIX + w)).collect();
        let share = [0, 3, 6][r.below(3)];
        let floats: std::collections::HashSet<u32> = (params..regs - 1).filter(|_| r.below(10) < share).collect();
        let fl: Vec<u32> = all.iter().copied().filter(|x| floats.contains(x)).collect();
        let ints: Vec<u32> = all.iter().copied().filter(|x| !floats.contains(x)).collect();
        let mut code: Vec<Op> = all[params as usize..].iter().filter(|_| r.below(8) > 0).map(|d| Op::Mov(*d, V::K(1))).collect();
        let calls = [1, 10][r.below(2)];
        for l in 0..labels {
            code.push(Op::Label(l));
            for _ in 0..r.below(14) {
                let v = |r: &mut Rng| if r.below(6) == 0 { V::K(7) } else { V::R(r.one(&ints)) };
                let d = r.one(&ints);
                let op = match r.below(20 + calls) {
                    0..4 => Op::Mov(d, v(r)),
                    4..8 => Op::Bin(Bin::Add, d, v(r), v(r), 1),
                    8 => Op::Load(d, v(r), 0),
                    9 => Op::Store(v(r), 0, v(r)),
                    10 => Op::PanicIf(Cc::Ae, v(r), v(r), vec![Piece::Int(v(r))], 1),
                    11 | 12 if !fl.is_empty() => Op::Mov(r.one(&fl), V::R(r.one(&fl))),
                    13 | 14 if !fl.is_empty() => Op::FBin(FBin::Add, r.one(&fl), V::R(r.one(&fl)), V::R(r.one(&fl))),
                    15 => Op::Br(Cc::Lt, v(r), v(r), r.below(labels as usize) as u32),
                    16 if !fl.is_empty() => Op::FBr(FCc::Lt, V::R(r.one(&fl)), V::R(r.one(&fl)), true, r.below(labels as usize) as u32),
                    17 if r.below(4) == 0 => Op::Addr(d, r.one(&all[params as usize..])),
                    18 | 19 => Op::Mov(d, V::R(r.one(&ints))),
                    20 | 23 => Op::Call { f: 0, args: vec![v(r), v(r)], d, err: (r.below(2) == 0).then_some(0), line: 1 },
                    21 | 24 => {
                        let e = r.one(&ints);
                        Op::Rt { f: 0, args: vec![v(r)], d, d2: (e != d).then_some(e) }
                    }
                    22 => Op::Write(vec![Piece::Int(v(r)), Piece::Str(v(r))]),
                    25 => Op::MoveMem(v(r), v(r), v(r)),
                    26 => Op::CallPtr { code: v(r), args: vec![v(r)], d, line: None },
                    27 => Op::Mremap(d, v(r), v(r), v(r)),
                    28 => Op::Mmap(d, v(r)),
                    29 => Op::Munmap(v(r), v(r)),
                    _ => Op::Not(d, v(r)),
                };
                code.push(op);
            }
            match r.below(5) {
                0 => code.push(Op::Jmp(r.below(labels as usize) as u32)),
                1 => code.push(Op::Ret(V::R(r.one(&ints)), V::K(0))),
                _ => {}
            }
        }
        code.push(Op::Ret(V::R(r.one(&ints)), V::R(r.one(&ints))));
        let (name, is_main) = ("rastgele".to_string(), r.below(4) == 0);
        Func { name, source: 0, params, regs, fixed, regions, floats, rt: false, labels, is_main, sites: vec![], code }
    }

    #[test]
    fn rastgele_atamalar() {
        let mut r = Rng(1);
        let (mut spilled, mut dropped) = (0, 0);
        for _ in 0..6000 {
            let mut f = random(&mut r);
            let n = f.code.len();
            super::super::yazmac::checked(&mut f.clone(), &super::super::yazmac::ARM);
            let a = super::super::yazmac::checked(&mut f, &super::super::yazmac::X86);
            spilled += (a.slots > f.fixed) as usize;
            dropped += n - f.code.len();
        }
        // Sınama boşa dönmesin: yeri yetmeyen ve kopyası silinen çok örnek olmalı.
        assert!(spilled > 1000 && dropped > 1000, "{spilled} taşan, {dropped} silinen");
    }
}
