//! Yinelenen işin silinmesi: aynı değerlerle yapılmış hesap, sınır denetimi ve bellek okuması ikinci kez yapılmaz.
//!
//! `d[i] = d[i] + d[j]` her erişimde dizinin başlığını okur, sırayı denetler, adresi hesaplar. Aynı `i`, aynı dizi için ilkinin
//! sonucu yeni bir yazmaçta tutulur, ötekiler onu kullanır.
//!
//! Sözleşme: programın gözlenen davranışı değişmez. Silinen denetim, aynı değerlerle az önce geçmiş olandır; geçmiş denetim bir daha
//! panik vermez. Kuşkulu her durumda bilgi unutulur; unutmanın bedeli yalnız hızdır.
//!
//! Bir bilginin (`bu hesabın sonucu şu yazmaçta`) geçerli kaldığı yer:
//! 1. İşlenenlerinden ya da sonucun durduğu yazmaçtan biri yazılınca biter.
//! 2. Etikette, oraya atlayan ilk komuttan önce öğrenilmişse sürer: gelen her yol bilginin öğrenildiği yerden geçmiştir. Etikete geriden
//!    (sonraki bir komuttan) atlanıyorsa hepsi biter.
//! 3. Bellekten okunan değer, belleğe yazılınca biter. Tek ayrık durum dizi başlığıdır: dizinin öbeğindeki en çok 8 baytlık öğeye ya da
//!    ondalık bir sözcüğe yazmak hiçbir başlığı değiştirmez (`dongu.rs`, 3. dayanak).
//! 4. Adresi alınan yuva (`taken`) bellekten de yazılabilir: yeri bilinmeyen yazmada onunla ilgili bilgiler, ona yazılınca bütün okumalar biter.
//! 5. Çağrı, aygıt erişimi, görev komutu gibi burada adı geçmeyen her komutta hepsi biter.

use super::ara::{Cc, Func, Op, V};
use super::deger::FIX;
use super::dongu::{address, element, slice, target_of, written};
use super::yazmac::{visit, visit_mut};
use std::collections::{HashMap, HashSet};

/// Bilgi bu kadar komuttan eskiyse kullanılmaz: uzun yaşayan değer yazmaç tutar.
const OLDEST: usize = 160;

#[derive(PartialEq, Clone)]
enum Key {
    /// Hedefi ve satırı sıfırlanmış komut.
    Op(Op),
    /// Dizinin denetlenmiş sırası: sıra, uzunluk.
    Index(V, V),
    /// Dilimin denetlenmiş sırası: baş, sıra, uzunluk.
    Slice(V, V, V),
    /// Bu koşul tutmadı (tutsaydı panikti).
    Fails(Cc, V, V),
}

#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Pure,
    /// Bellekten okunan.
    Load,
    /// Dizi başlığından okunan.
    Head,
}

struct Fact {
    key: Key,
    kind: Kind,
    value: V,
    at: usize,
}

impl Key {
    fn has(&self, test: impl Fn(u32) -> bool) -> bool {
        let is = |v: &V| matches!(v, V::R(r) if test(*r));
        match self {
            Key::Op(op) => {
                let mut out = false;
                visit(op, |v, _| out |= is(v), |_| {});
                out
            }
            Key::Index(x, y) | Key::Fails(_, x, y) => is(x) || is(y),
            Key::Slice(x, y, z) => is(x) || is(y) || is(z),
        }
    }
}

#[derive(Default)]
struct Known {
    facts: Vec<Fact>,
    /// Yazmaçtaki değerin durduğu başka yer ve öğrenildiği komut.
    copies: HashMap<u32, (V, usize)>,
}

impl Known {
    fn clear(&mut self) {
        self.facts.clear();
        self.copies.clear();
    }

    fn find(&self, key: &Key, p: usize) -> Option<&Fact> {
        self.facts.iter().rev().find(|x| x.key == *key && p - x.at < OLDEST)
    }

    /// `test`e uyan yazmaçlar değişti.
    fn forget(&mut self, test: impl Fn(u32) -> bool + Copy) {
        let hit = |v: V| matches!(v, V::R(r) if test(r));
        self.facts.retain(|x| !hit(x.value) && !x.key.has(test));
        self.copies.retain(|d, (v, _)| !test(*d) && !hit(*v));
    }

    /// İşlenenlerin yerine durdukları ilk yazmaç; `only`: yalnız ona uyanlar.
    fn renamed(&self, f: &Func, op: &Op, only: impl Fn(u32) -> bool) -> Op {
        let mut op = op.clone();
        visit_mut(&mut op, |v, _| *v = self.first(f, *v, &only), |_| {});
        op
    }

    fn first(&self, f: &Func, v: V, only: &impl Fn(u32) -> bool) -> V {
        match v {
            V::R(r) => match self.copies.get(&r) {
                Some((V::R(t), _)) if f.floats.contains(&r) == f.floats.contains(t) && only(*t) => V::R(*t),
                _ => v,
            },
            _ => v,
        }
    }
}

/// Komut yalnız hedefini yazıyor mu, belleğe dokunmuyor mu, çağrı yapmıyor mu?
fn plain(op: &Op) -> bool {
    matches!(
        op,
        Op::Mov(..)
            | Op::Neg(..)
            | Op::Not(..)
            | Op::Load(..)
            | Op::LoadB(..)
            | Op::LoadN(..)
            | Op::LoadX(..)
            | Op::Bswap(..)
            | Op::FNeg(..)
            | Op::FAbs(..)
            | Op::FSqrt(..)
            | Op::FRound(..)
            | Op::I2F(..)
            | Op::F2I(..)
            | Op::Bin(..)
            | Op::Try(..)
            | Op::Set(..)
            | Op::Wrap(..)
            | Op::Lea(..)
            | Op::FBin(..)
            | Op::FSet(..)
            | Op::Bit(..)
            | Op::DivU(..)
            | Op::MulHi(..)
            | Op::Str(..)
            | Op::Addr(..)
            | Op::Label(_)
            | Op::Jmp(_)
            | Op::Br(..)
            | Op::FBr(..)
            | Op::Ret(..)
            | Op::Panic(..)
            | Op::PanicIf(..)
    )
}

/// Hesabın anahtarı: hedefi ve satırı dışında aynı komut aynı sonucu verir.
fn key(op: &Op) -> Option<(Key, Kind)> {
    let mut k = op.clone();
    let kind = match &mut k {
        Op::Bin(.., line) => {
            *line = 0;
            Kind::Pure
        }
        Op::Wrap(..) | Op::Bit(..) | Op::FBin(..) => Kind::Pure,
        Op::Load(..) => Kind::Load,
        _ => return None,
    };
    visit_mut(&mut k, |_, _| {}, |d| *d = 0);
    Some((Key::Op(k), kind))
}

/// Kodda bir geçiş: `want`taki komutların sonucu yeni bir yazmaca alınır, yineleyenler onu okur. `want` yoksa deneme geçişidir: her
/// sonuç alınmış sayılır, kod değişmez. Döndürdüğü: sonucu yeniden kullanılan komutların yeri, silinen komut sayısı.
fn pass(f: &mut Func, taken: &HashSet<u32>, want: Option<&HashSet<usize>>) -> (HashSet<usize>, usize) {
    let code = std::mem::take(&mut f.code);
    // Etikete atlayan komutların ilki ve sonuncusu.
    let mut from = vec![(usize::MAX, 0usize); f.labels as usize];
    for (p, op) in code.iter().enumerate() {
        if let Some(l) = target_of(op) {
            let x = &mut from[l as usize];
            *x = (x.0.min(p), x.1.max(p));
        }
    }
    let mut known = Known::default();
    let (mut used, mut dropped) = (HashSet::new(), 0);
    let mut out: Vec<Op> = Vec::with_capacity(code.len() + 16);
    let new = f.regs;
    let ours = |r: u32| (new..FIX).contains(&r);
    let kept = |at: usize| want.is_none_or(|w| w.contains(&at));
    let mut new_floats = Vec::new();
    // Dizi öğesinin adresini taşıyan yazmaçlar ve öğe boyu; sıradaki komut böyle bir adres kuracaksa yeri.
    let mut elem: HashMap<u32, i64> = HashMap::new();
    let mut coming: Option<(usize, i64)> = None;
    let mut heads: HashSet<usize> = HashSet::new();
    let mut p = 0;
    while p < code.len() {
        // Denetlenmiş sıra: beş ya da altı komutluk kalıp tek parça işlenir.
        let whole = element(&code, p).map(|(t, i, n)| (t, [i, n, n], 5)).or(slice(&code, p).map(|(t, s, i, n)| (t, [s, i, n], 6)));
        if let Some((t, args, len)) = whole.filter(|w| !taken.contains(&w.0)) {
            if len == 5
                && let Some((b, size)) = address(&code, p + 5, t)
            {
                let n = args[1];
                // Taban ve uzunluk aynı başlıktan.
                let loaded = p >= 2
                    && matches!((&code[p - 2], &code[p - 1]), (Op::Load(x, a, o), Op::Load(y, a2, o2))
                        if V::R(*x) == b && V::R(*y) == n && a == a2 && *o2 == o + 8 && *a != b);
                if loaded || matches!((b, n), (V::R(b), V::R(n)) if b >= FIX && n == b + 1) {
                    coming = Some((p + 5 + (size != 8 && size != 1) as usize, size));
                }
            }
            let [a, b, c] = args.map(|v| known.first(f, v, &|_| true));
            let k = if len == 5 { Key::Index(a, b) } else { Key::Slice(a, b, c) };
            if let Some(x) = known.find(&k, p) {
                let v = x.value;
                used.insert(x.at);
                dropped += 1;
                known.forget(|r| r == t);
                known.copies.insert(t, (v, p));
                out.push(Op::Mov(t, v));
            } else {
                let keep = kept(p) && !k.has(|r| r == t);
                let h = if keep { f.regs } else { t };
                f.regs += keep as u32;
                known.forget(|r| r == t);
                for op in &code[p..p + len] {
                    let mut op = known.renamed(f, op, ours);
                    let swap = |r: &mut u32| *r = if *r == t { h } else { *r };
                    visit_mut(
                        &mut op,
                        |v, _| {
                            if let V::R(r) = v {
                                swap(r)
                            }
                        },
                        swap,
                    );
                    out.push(op);
                }
                if keep {
                    out.push(Op::Mov(t, V::R(h)));
                    known.copies.insert(t, (V::R(h), p));
                    known.facts.push(Fact { key: k, kind: Kind::Pure, value: V::R(h), at: p });
                }
            }
            elem.remove(&t);
            p += len;
            continue;
        }
        let place = p;
        p += 1;
        let op = &code[place];
        if let (Op::Load(x, a, o), Some(Op::Load(y, a2, o2))) = (op, code.get(p))
            && let Some((t, _, n)) = element(&code, p + 1)
            && address(&code, p + 6, t).is_some_and(|(b, _)| b == V::R(*x))
            && (n, *a2, *o2) == (V::R(*y), *a, o + 8)
            && *a != V::R(*x)
        {
            heads.extend([place, p]);
        }
        let size = coming.take_if(|(at, _)| *at == place).map(|(_, s)| s);
        let same = known.renamed(f, op, |_| true);
        let mut shown = known.renamed(f, op, ours);
        match op {
            Op::Label(l) => {
                let (first, last) = from[*l as usize];
                let limit = if first != usize::MAX && last > place { 0 } else { first };
                known.facts.retain(|x| x.at < limit);
                known.copies.retain(|_, (_, at)| *at < limit);
                elem.clear();
            }
            Op::PanicIf(cc, ..) => {
                let Op::PanicIf(_, x, y, ..) = same else { unreachable!() };
                let k = Key::Fails(*cc, x, y);
                if known.find(&k, place).is_some() {
                    dropped += 1;
                    continue;
                }
                known.facts.push(Fact { key: k, kind: Kind::Pure, value: V::K(0), at: place });
            }
            Op::Store(..) | Op::StoreN(..) | Op::StoreB(..) => {
                let (a, v) = match op {
                    Op::Store(a, _, v) | Op::StoreN(a, _, v, _) | Op::StoreB(a, _, v) => (*a, *v),
                    _ => unreachable!(),
                };
                let float = matches!(v, V::R(r) if f.floats.contains(&r));
                let size = if let V::R(a) = a { elem.get(&a).copied() } else { None };
                let safe = match size {
                    Some(1 | 2 | 4 | 8) => true,
                    Some(_) => float,
                    None => false,
                };
                known.facts.retain(|x| x.kind == Kind::Pure || x.kind == Kind::Head && safe);
                if size.is_none() {
                    known.forget(|r| taken.contains(&r));
                }
            }
            _ if !plain(op) => {
                known.clear();
                elem.clear();
            }
            _ => {}
        }
        let dest = written(op);
        let mut fact = None;
        if let ([d], Some((k, kind))) = (&dest[..], key(&same))
            && !taken.contains(d)
        {
            let kind = if kind == Kind::Load && heads.contains(&place) { Kind::Head } else { kind };
            let class = f.floats.contains(d);
            let hit = known.find(&k, place).filter(|x| matches!(x.value, V::R(r) if f.floats.contains(&r) == class));
            if let Some(x) = hit {
                used.insert(x.at);
                dropped += 1;
                fact = Some((None, x.value));
                shown = Op::Mov(*d, x.value);
            } else if kept(place) && !k.has(|r| r == *d) {
                // İşlenenin üstüne yazan (`x = x + 1`) yeniden kullanılamaz.
                let h = f.regs;
                f.regs += 1;
                if class {
                    f.floats.insert(h);
                    new_floats.push(h);
                }
                visit_mut(&mut shown, |_, _| {}, |x| *x = h);
                fact = Some((Some((k, kind)), V::R(h)));
            }
        }
        for d in &dest {
            if taken.contains(d) {
                known.facts.retain(|x| x.kind == Kind::Pure);
            }
            known.forget(|r| r == *d);
            elem.remove(d);
        }
        if let Some((k, value)) = fact {
            let d = dest[0];
            if let Some((key, kind)) = k {
                known.facts.push(Fact { key, kind, value, at: place });
            }
            if value != V::R(d) {
                known.copies.insert(d, (value, place));
                if matches!(written(&shown)[..], [h] if V::R(h) == value) {
                    out.push(shown);
                    shown = Op::Mov(d, value);
                }
            }
        } else if let Op::Mov(d, v) = &same
            && !taken.contains(d)
            && *v != V::R(*d)
            && !matches!(v, V::R(r) if taken.contains(r))
        {
            known.copies.insert(*d, (*v, place));
        }
        if let ([d], Some(size)) = (&dest[..], size) {
            elem.insert(*d, size);
        }
        out.push(shown);
    }
    f.code = out;
    if want.is_none() {
        f.code = code;
        f.regs = new;
        new_floats.iter().for_each(|h| _ = f.floats.remove(h));
    }
    (used, dropped)
}

/// Silinen yinelemelerin sayısı.
pub fn share(f: &mut Func, taken: &HashSet<u32>) -> usize {
    let (want, _) = pass(f, taken, None);
    if want.is_empty() {
        return 0;
    }
    pass(f, taken, Some(&want)).1
}
