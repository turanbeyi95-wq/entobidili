//! Sayaçlı döngünün hızlı kopyası.
//!
//! `her i a..b içinde`, `her i a..=b içinde` ve sayacı gövdenin sonunda artan `döngü i < b iken` döngülerinin en içtekinde her tur aynı işler yinelenir: dizinin başlığını okumak, `i * n + j`de taşma,
//! her öğede sınır denetimi. Bunlar döngüye girmeden bir kez yapılır; bütün turlar için tutuyorsa döngünün denetimsiz kopyası,
//! tutmuyorsa özgün döngü koşar.
//!
//! Sözleşme: programın gözlenen davranışı (çıktı, panik, paniğin sırası ve satırı) değişmez. Hızlı kopyanın önünde yazılan her
//! denetim tutmazsa özgün döngüye atlar; o noktaya kadar yalnız yeni yazmaçlara yazılmıştır. Yani yanlış bir tahminin bedeli
//! hız, doğru sanılan yanlış bir ispatın bedeli yanlış programdır: kuşkulu her durumda komut olduğu gibi bırakılır.
//!
//! İspatın dayandıkları:
//! 1. Sayaç yalnız sondaki artışla değişir, artış artıdır, artış ve sınır döngüde değişmez; hızlı kopyada `a <= i < b`. `i <= b` biçiminde
//!    sınır `b + 1`dir; `b + 1` ve sınır + artış taşıyorsa özgün döngü.
//! 2. Değişmeyen `t` için `t + i`, iki uçta (`t + a`, `t + b`) taşmıyorsa arada da taşmaz; `0 <= t + a` ve `t + b <= uzunluk` ise sıra
//!    hep sınırdadır.
//! 3. Dizinin öbekteki öğesine yazmak hiçbir çerçeve yuvasını değiştirmez. Öğe 8 ya da 1 baytsa, ya da yazılan ondalıksa, dizi
//!    başlığını da değiştirmez (başlık üç sözcüktür, sözcükleri ondalık değildir).
//! 4. Bellekten okuma öne ancak ilk turda koşulsuz yapılıyorsa ya da adresi değişmeyen bir parametreyse alınır: önündeki koşullu bir
//!    adım adresin geçerliliğini denetliyor olabilir.

use super::ara::{Bin, Cc, Func, Op, V};
use super::cesit::SMALL;
use super::deger::FIX;
use super::yazmac::{blocks, index, visit, visit_mut};
use std::collections::{HashMap, HashSet};

/// Gövdenin komut sayısı sınırı: kopya kodu büyütür.
const LONGEST: usize = 240;

/// Döngüdeki bir değer.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Sym {
    /// Her turda aynı.
    Same(V),
    /// Aynı kalan + sayaç; taşmadığı ispatlı.
    Plus(V),
}

/// Döngünün önünde yapılanlar.
struct Before {
    code: Vec<Op>,
    /// Özgün döngünün etiketi.
    slow: u32,
    i: u32,
    end: V,
}

/// Atlama komutunun etiketi.
fn target(op: &mut Op) -> Option<&mut u32> {
    match op {
        Op::Jmp(l) | Op::Br(.., l) | Op::FBr(.., l) | Op::Try(.., l) | Op::Call { err: Some(l), .. } => Some(l),
        _ => None,
    }
}

pub(super) fn target_of(op: &Op) -> Option<u32> {
    match op {
        Op::Jmp(l) | Op::Br(.., l) | Op::FBr(.., l) | Op::Try(.., l) | Op::Call { err: Some(l), .. } => Some(*l),
        _ => None,
    }
}

pub(super) fn written(op: &Op) -> Vec<u32> {
    let mut out = Vec::new();
    visit(op, |_, _| {}, |d| out.push(*d));
    out
}

impl Before {
    /// Sonucu yalnız işlenenlerine bağlı komut (hedefi 0 yazılır); aynısı varsa onun sonucu.
    fn once(&mut self, f: &mut Func, op: Op, float: bool) -> V {
        let bare = |op: &Op| {
            let mut op = op.clone();
            visit_mut(&mut op, |_, _| {}, |d| *d = 0);
            op
        };
        if let Some(old) = self.code.iter().find(|x| bare(x) == op && !written(x).is_empty()) {
            return V::R(written(old)[0]);
        }
        let t = f.regs;
        f.regs += 1;
        if float {
            f.floats.insert(t);
        }
        let mut op = op;
        visit_mut(&mut op, |_, _| {}, |d| *d = t);
        self.code.push(op);
        V::R(t)
    }

    /// Koşul doğruysa özgün döngüye.
    fn leave_if(&mut self, cc: Cc, x: V, y: V) {
        let op = Op::Br(cc, x, y, self.slow);
        if !self.code.contains(&op) {
            self.code.push(op);
        }
    }

    /// x işlem y; taşarsa özgün döngü. `None`: sabitlerle taşıyor.
    fn calc(&mut self, f: &mut Func, b: Bin, x: V, y: V) -> Option<V> {
        match (b, x, y) {
            (_, V::K(x), V::K(y)) => match b {
                Bin::Add => x.checked_add(y),
                Bin::Sub => x.checked_sub(y),
                Bin::Mul => x.checked_mul(y),
                _ => None,
            }
            .map(V::K),
            (Bin::Add, v, V::K(0)) | (Bin::Add, V::K(0), v) | (Bin::Sub, v, V::K(0)) => Some(v),
            (Bin::Add | Bin::Sub | Bin::Mul, ..) => Some(self.once(f, Op::Try(b, 0, x, y, self.slow), false)),
            _ => None,
        }
    }

    /// `t + i`nin ilk ve bitiş değerleri; ikisi de sığıyorsa aradakiler de sığar.
    fn ends(&mut self, f: &mut Func, t: V) -> Option<(V, V)> {
        Some((self.calc(f, Bin::Add, t, V::R(self.i))?, self.calc(f, Bin::Add, t, self.end)?))
    }

    /// Sıra bütün turlarda 0..uzunluk içinde mi?
    fn inside(&mut self, f: &mut Func, i: Sym, len: V) -> bool {
        match i {
            Sym::Same(V::K(k)) if k < 0 => false,
            Sym::Same(x) => {
                self.leave_if(Cc::Ae, x, len);
                true
            }
            Sym::Plus(t) => {
                let Some((first, end)) = self.ends(f, t) else { return false };
                self.leave_if(Cc::Ae, first, len);
                self.leave_if(Cc::Gt, end, len);
                true
            }
        }
    }
}

/// Bir döngü: `code[head]` baş etiketi, `code[back]` geri atlama. Üç biçimi:
///
/// - `her i a..b`: `baş: gövde; i += 1; Br i < b → baş`
/// - `her i a..=b`: `baş: gövde; Br i >= b → son; i += 1; Jmp baş`
/// - `döngü i < b iken`: `Jmp sına; baş: gövde; i += artış; sına: [Load b]; Br i < b → baş`
struct Loop {
    /// Hızlı kopyanın konduğu yer: baş etiketin ya da sınamaya atlayan komutun önü.
    entry: usize,
    head: usize,
    back: usize,
    /// Gövdenin bittiği yer (sayacın artışı ve sınama dışında).
    tail: usize,
    i: u32,
    step: V,
    end: V,
    /// `i <= end`.
    closed: bool,
    /// Sınır her sınamada bellekten okunuyor: yazmacı, adresi.
    test: Option<(u32, V, i32)>,
}

/// `code[back]` ile biten döngünün biçimi; `at`: etiketlerin yeri, `from`: onlara atlayanların ilki ve sonuncusu.
fn shape(code: &[Op], back: usize, at: &[usize], from: &[(usize, usize)]) -> Option<Loop> {
    // `i += artış`: sayacın sonundaki artışı.
    let step = |p: usize, i: u32| match &code[p] {
        Op::Bin(Bin::Add, d, V::R(x), s, _) if *d == i && *x == i && *s != V::R(i) && !matches!(s, V::K(..=0)) => Some(*s),
        _ => None,
    };
    let one = |head: usize, h: u32| head < back && from[h as usize] == (back, back);
    if let Op::Jmp(h) = &code[back] {
        let head = at[*h as usize];
        let (Op::Br(Cc::Ge, V::R(i), end, _), true) = (&code[back - 2], one(head, *h)) else { return None };
        let plain = step(back - 1, *i) == Some(V::K(1)) && back - 2 > head;
        return plain.then_some(Loop {
            entry: head,
            head,
            back,
            tail: back - 2,
            i: *i,
            step: V::K(1),
            end: *end,
            closed: true,
            test: None,
        });
    }
    let Op::Br(cc, x, y, h) = &code[back] else { return None };
    let (i, end, closed) = match (cc, x, y) {
        (Cc::Lt | Cc::Le, V::R(i), end) => (*i, *end, *cc == Cc::Le),
        (Cc::Gt | Cc::Ge, end, V::R(i)) => (*i, *end, *cc == Cc::Ge),
        _ => return None,
    };
    let head = at[*h as usize];
    if !one(head, *h) || head == 0 {
        return None;
    }
    if !closed && step(back - 1, i) == Some(V::K(1)) {
        return Some(Loop { entry: head, head, back, tail: back - 1, i, step: V::K(1), end, closed, test: None });
    }
    let (test, label) = match &code[back - 1] {
        Op::Load(t, a, o) if end == V::R(*t) && *a != end => (Some((*t, *a, *o)), back - 2),
        _ => (None, back - 1),
    };
    // Sınamaya yalnız döngünün girişinden atlanır (`devam` artışı atlar).
    let Op::Label(l) = &code[label] else { return None };
    if label <= head + 1 || code[head - 1] != Op::Jmp(*l) || from[*l as usize] != (head - 1, head - 1) {
        return None;
    }
    Some(Loop { entry: head - 1, head, back, tail: label - 1, i, step: step(label - 1, i)?, end, closed, test })
}

/// Bellek yazmalarının dokunabildikleri.
struct Stores {
    any: bool,
    /// Çerçeve yuvaları (adresi alınanlar) değişebilir.
    frame: bool,
    /// Dizi başlıkları değişebilir.
    heads: bool,
    /// Ondalık olmayan bir değer yazılıyor.
    ints: bool,
}

/// Dizi öğesine erişim: `Mov t, i; Br i < n → son; Wrap t = i + n; PanicIf t >= n; son:`. Sıra ve uzunluk.
pub(super) fn element(code: &[Op], p: usize) -> Option<(u32, V, V)> {
    let [Op::Mov(t, i), Op::Br(Cc::B, i2, n, l), Op::Wrap(Bin::Add, t2, i3, n2), Op::PanicIf(Cc::Ae, V::R(t3), n3, ..), Op::Label(l2)] =
        code.get(p..p + 5)?
    else {
        return None;
    };
    (i == i2 && i == i3 && n == n2 && n == n3 && t == t2 && t == t3 && l == l2 && *i != V::R(*t) && *n != V::R(*t)).then_some((*t, *i, *n))
}

/// Dilimin sırası: `Wrap t = baş + i; Br i < n → son; Wrap t = i + n; PanicIf t >= n; Wrap t = baş + t; son:`.
pub(super) fn slice(code: &[Op], p: usize) -> Option<(u32, V, V, V)> {
    let [
        Op::Wrap(Bin::Add, t, s, i),
        Op::Br(Cc::B, i2, n, l),
        Op::Wrap(Bin::Add, t2, i3, n2),
        Op::PanicIf(Cc::Ae, V::R(t3), n3, ..),
        Op::Wrap(Bin::Add, t4, s2, V::R(t5)),
        Op::Label(l2),
    ] = code.get(p..p + 6)?
    else {
        return None;
    };
    let same = i == i2 && i == i3 && n == n2 && n == n3 && s == s2 && l == l2 && [t2, t3, t4, t5].iter().all(|x| *x == t);
    (same && ![*i, *n, *s].contains(&V::R(*t))).then_some((*t, *s, *i, *n))
}

/// `element`in ardından öğenin adresi: tabanı ve öğe boyu.
pub(super) fn address(code: &[Op], p: usize, t: u32) -> Option<(V, i64)> {
    match (code.get(p)?, code.get(p + 1)) {
        (Op::Lea(d, b, V::R(x)), _) if *d == t && *x == t => Some((*b, 8)),
        (Op::Wrap(Bin::Add, d, b, V::R(x)), _) if *d == t && *x == t => Some((*b, 1)),
        (Op::Wrap(Bin::Mul, d, V::R(x), V::K(size)), Some(Op::Wrap(Bin::Add, d2, b, V::R(x2))))
            if [d, x, d2, x2].iter().all(|r| **r == t) =>
        {
            Some((*b, *size))
        }
        _ => None,
    }
}

/// Adresi alınan yazmaçlar: bölgenin bir sözcüğünün adresi alındıysa hepsi.
pub(super) fn addressed(f: &Func) -> HashSet<u32> {
    let mut out = HashSet::new();
    for op in &f.code {
        let Op::Addr(_, r) = op else { continue };
        if *r < FIX {
            out.insert(*r);
        } else if let Some((at, len)) = f.regions.iter().rev().find(|(at, _)| *at <= r - FIX) {
            out.extend((*at..at + len).map(|w| FIX + w));
        }
    }
    out
}

/// En içteki uygun döngüler, sondan başa.
fn loops(f: &Func, taken: &HashSet<u32>) -> Vec<Loop> {
    let code = &f.code;
    let mut at = vec![usize::MAX; f.labels as usize];
    // Etikete atlayan komutların ilki ve sonuncusu.
    let mut from = vec![(usize::MAX, 0usize); f.labels as usize];
    for (p, op) in code.iter().enumerate() {
        if let Op::Label(l) = op {
            at[*l as usize] = p;
        }
        if let Some(l) = target_of(op) {
            let x = &mut from[l as usize];
            *x = (x.0.min(p), x.1.max(p));
        }
    }
    let mut out = Vec::new();
    for back in (2..code.len()).rev() {
        let Some(l) = shape(code, back, &at, &from) else { continue };
        let (head, i) = (l.head, l.i);
        if back - head > LONGEST || back - head < 3 || taken.contains(&i) {
            continue;
        }
        // Bellekten okunan sınırın yazmacı gövdede başka işe kullanılabilir.
        let fixed = [Some(l.step), l.test.is_none().then_some(l.end)];
        if fixed.iter().flatten().any(|v| matches!(v, V::R(r) if *r == i || taken.contains(r))) {
            continue;
        }
        let fits = code[head + 1..l.tail].iter().enumerate().all(|(k, op)| {
            let p = head + 1 + k;
            let plain = matches!(
                op,
                Op::Mov(..)
                    | Op::Neg(..)
                    | Op::Not(..)
                    | Op::Load(..)
                    | Op::LoadB(..)
                    | Op::LoadN(..)
                    | Op::Bswap(..)
                    | Op::FNeg(..)
                    | Op::FAbs(..)
                    | Op::FSqrt(..)
                    | Op::FRound(..)
                    | Op::I2F(..)
                    | Op::F2I(..)
                    | Op::Bin(..)
                    | Op::Set(..)
                    | Op::Wrap(..)
                    | Op::Lea(..)
                    | Op::FBin(..)
                    | Op::FSet(..)
                    | Op::Bit(..)
                    | Op::DivU(..)
                    | Op::MulHi(..)
                    | Op::Str(..)
                    | Op::Label(_)
                    | Op::Jmp(_)
                    | Op::Br(..)
                    | Op::FBr(..)
                    | Op::Ret(..)
                    | Op::Store(..)
                    | Op::StoreB(..)
                    | Op::StoreN(..)
                    | Op::Panic(..)
                    | Op::PanicIf(..)
            );
            let local = match op {
                // İçerideki etikete dışarıdan gelinmez.
                Op::Label(l) => from[*l as usize].0 == usize::MAX || from[*l as usize].0 > head && from[*l as usize].1 < back,
                // Geriye atlama iç döngüdür.
                _ => target_of(op).is_none_or(|l| at[l as usize] > p),
            };
            plain && local && written(op).iter().all(|d| *d != i && !fixed.contains(&Some(V::R(*d))))
        });
        if fits {
            out.push(l);
        }
    }
    out
}

/// Gövdedeki yazmalar ve dizi başlığını okuyan komutların yerleri (3. dayanak).
fn stores(f: &Func, body: &[Op]) -> (Stores, HashSet<usize>) {
    let mut out = Stores { any: false, frame: false, heads: false, ints: false };
    let mut head = HashSet::new();
    // Öbekteki bir dizi öğesinin adresini taşıyan yazmaçlar ve öğe boyu.
    let mut elem: HashMap<u32, i64> = HashMap::new();
    let mut fresh: Option<(usize, u32, i64)> = None;
    for (p, op) in body.iter().enumerate() {
        if let Some((t, _, n)) = element(body, p)
            && let Some((b, size)) = address(body, p + 5, t)
        {
            // Taban ve uzunluk aynı başlıktan: ardışık iki okuma ya da ardışık iki yuva.
            let loaded = p >= 2
                && matches!((&body[p - 2], &body[p - 1]), (Op::Load(x, a, o), Op::Load(y, a2, o2))
                    if V::R(*x) == b && V::R(*y) == n && a == a2 && *o2 == o + 8 && *a != b);
            if loaded {
                head.extend([p - 2, p - 1]);
            }
            let slots = matches!((b, n), (V::R(b), V::R(n)) if b >= FIX && n == b + 1);
            if loaded || slots {
                fresh = Some((p + 5 + (size != 8 && size != 1) as usize, t, size));
            }
        }
        match op {
            Op::Label(_) if !(p >= 4 && element(body, p - 4).is_some()) && !(p >= 5 && slice(body, p - 5).is_some()) => elem.clear(),
            Op::Store(a, _, v) | Op::StoreN(a, _, v, _) | Op::StoreB(a, _, v) => {
                let float = matches!(v, V::R(r) if f.floats.contains(r));
                let size = if let V::R(a) = a { elem.get(a).copied() } else { None };
                out.any = true;
                out.ints |= !float;
                out.frame |= size.is_none();
                out.heads |= match size {
                    Some(1 | 8) => false,
                    Some(_) => !float,
                    None => true,
                };
            }
            _ => {}
        }
        for d in written(op) {
            elem.remove(&d);
        }
        if let Some((at, t, size)) = fresh
            && at == p
        {
            elem.insert(t, size);
            fresh = None;
        }
    }
    (out, head)
}

/// Gövdedeki her etikete atlayan ilk komutun yeri. Gövdede geriye atlama yoktur; `p`de öğrenilen bir bilgi, ilk atlayanı `p`den sonra
/// olan etikette de doğrudur: oraya gelen her yol `p`den geçmiştir.
fn sources(body: &[Op]) -> HashMap<u32, usize> {
    let mut out = HashMap::new();
    for (p, op) in body.iter().enumerate() {
        if let Some(l) = target_of(op) {
            out.entry(l).or_insert(p);
        }
    }
    out
}

/// Hızlı kopya: önündeki denetimler ve gövde. `None`: kazanç yok.
fn copy(f: &mut Func, l: &Loop, taken: &HashSet<u32>, slow: u32) -> Option<(Vec<Op>, Vec<Op>, V)> {
    let body: Vec<Op> = f.code[l.head + 1..l.tail].to_vec();
    let mut changed: HashSet<u32> = body.iter().flat_map(written).collect();
    changed.insert(l.i);
    let (stores, heads) = stores(f, &body);
    let mut before = Before { code: Vec::new(), slow, i: l.i, end: l.end };
    if let Some((t, a, o)) = l.test {
        // Sınırın okunması: özgün döngü de girerken okur. Gövdedeki yazmalar o sözcüğe dokunmamalı.
        let head = heads.iter().any(|p| matches!(&body[*p], Op::Load(_, a2, o2) if *a2 == a && *o2 == o));
        let moves = matches!(a, V::R(r) if changed.contains(&r) || taken.contains(&r) && stores.frame);
        if moves || if head { stores.heads } else { stores.any } {
            return None;
        }
        before.end = before.once(f, Op::Load(0, a, o), false);
        before.code.push(Op::Mov(t, before.end));
    }
    if l.closed {
        before.end = before.calc(f, Bin::Add, before.end, V::K(1))?;
    }
    if l.step != V::K(1) {
        if matches!(l.step, V::R(_)) {
            before.leave_if(Cc::Le, l.step, V::K(0));
        }
        before.calc(f, Bin::Add, before.end, l.step)?;
    }
    // Döngü boş aralıkta hiç koşmaz: başındaki denetim görünmüyorsa burada yapılır.
    if !matches!(&f.code[l.head - 1], Op::Br(Cc::Ge, V::R(i), end, _) if *i == l.i && *end == before.end) {
        before.leave_if(Cc::Ge, V::R(l.i), before.end);
    }
    let mut known: HashMap<u32, (Sym, usize)> = HashMap::new();
    let from = sources(&body);
    let mut out: Vec<Op> = Vec::with_capacity(body.len());
    // İlk turda buraya koşulsuz geliniyor mu?
    let mut certain = true;
    let mut gain = 0;
    let look = |known: &HashMap<u32, (Sym, usize)>, v: V| match v {
        V::K(_) => Some(Sym::Same(v)),
        V::R(r) => match known.get(&r) {
            Some((s, _)) => Some(*s),
            None if r == l.i => Some(Sym::Plus(V::K(0))),
            None if changed.contains(&r) || taken.contains(&r) && stores.frame => None,
            None => Some(Sym::Same(v)),
        },
    };
    let fixed: HashSet<V> = {
        let all: HashSet<u32> = f.code.iter().flat_map(written).collect();
        (0..f.params).filter(|r| !all.contains(r) && !taken.contains(r)).map(V::R).collect()
    };
    let mut p = 0;
    while p < body.len() {
        if let Some((t, i, n)) = element(&body, p) {
            if let (Some(s), Some(Sym::Same(n))) = (look(&known, i), look(&known, n))
                && before.inside(f, s, n)
            {
                out.push(Op::Mov(t, i));
                known.insert(t, (s, p));
                gain += 1;
                p += 5;
                continue;
            }
            for op in &body[p..p + 5] {
                out.push(renamed(f, &known, op));
                known.remove(&t);
            }
            p += 5;
            continue;
        }
        if let Some((t, start, i, n)) = slice(&body, p) {
            let (s, i, n) = (look(&known, start), look(&known, i), look(&known, n));
            if let (Some(Sym::Same(s)), Some(Sym::Plus(k)), Some(Sym::Same(n))) = (s, i, n)
                && let Some(sum) = before.calc(f, Bin::Add, s, k)
                && before.ends(f, sum).is_some()
                && before.inside(f, Sym::Plus(k), n)
            {
                out.push(Op::Wrap(Bin::Add, t, sum, V::R(l.i)));
                known.insert(t, (Sym::Plus(sum), p));
                gain += 1;
                p += 6;
                continue;
            }
            for op in &body[p..p + 6] {
                out.push(renamed(f, &known, op));
                known.remove(&t);
            }
            p += 6;
            continue;
        }
        let op = renamed(f, &known, &body[p]);
        let place = p;
        p += 1;
        // Komutun yerine geçen ve hedefinin yeni değeri.
        let (new, value) = match &op {
            Op::Label(l) => {
                let limit = from.get(l).copied().unwrap_or(usize::MAX);
                known.retain(|_, (_, at)| *at < limit);
                certain = false;
                (op, None)
            }
            Op::PanicIf(cc, x, y, ..) => match (look(&known, *x), look(&known, *y)) {
                (Some(Sym::Same(x)), Some(Sym::Same(y))) if !matches!((x, y), (V::K(_), V::K(_))) => {
                    before.leave_if(*cc, x, y);
                    gain += 1;
                    continue;
                }
                (Some(s), Some(Sym::Same(n))) if *cc == Cc::Ae && before.inside(f, s, n) => {
                    gain += 1;
                    continue;
                }
                _ => {
                    certain = false;
                    (op, None)
                }
            },
            Op::Br(..) | Op::FBr(..) | Op::Jmp(_) | Op::Ret(..) | Op::Panic(..) => {
                certain = false;
                (op, None)
            }
            Op::Mov(_, v) => {
                let s = look(&known, *v);
                (op, s)
            }
            Op::Bin(b @ (Bin::Add | Bin::Sub | Bin::Mul), d, x, y, _) => {
                let sum = match (look(&known, *x), look(&known, *y)) {
                    (Some(Sym::Same(x)), Some(Sym::Same(y))) => before.calc(f, *b, x, y).map(Sym::Same),
                    (Some(Sym::Plus(t)), Some(Sym::Same(c))) | (Some(Sym::Same(c)), Some(Sym::Plus(t))) if *b == Bin::Add => {
                        before.calc(f, Bin::Add, t, c).filter(|t| before.ends(f, *t).is_some()).map(Sym::Plus)
                    }
                    (Some(Sym::Plus(t)), Some(Sym::Same(c))) if *b == Bin::Sub => {
                        before.calc(f, Bin::Sub, t, c).filter(|t| before.ends(f, *t).is_some()).map(Sym::Plus)
                    }
                    _ => None,
                };
                gain += sum.is_some() as usize;
                match sum {
                    Some(Sym::Same(t)) => (Op::Mov(*d, t), sum),
                    Some(Sym::Plus(t)) => (Op::Wrap(Bin::Add, *d, t, V::R(l.i)), sum),
                    None => (op, None),
                }
            }
            Op::Wrap(b, d, x, y) => match (b, look(&known, *x), look(&known, *y)) {
                (_, Some(Sym::Same(x)), Some(Sym::Same(y))) => {
                    let t = before.once(f, Op::Wrap(*b, 0, x, y), false);
                    (Op::Mov(*d, t), Some(Sym::Same(t)))
                }
                // Adres hesabı: sonucun `t + i` olduğu bilinir ama taşmadığı ispatlanmaz.
                (Bin::Add, Some(Sym::Same(c)), Some(Sym::Plus(t))) | (Bin::Add, Some(Sym::Plus(t)), Some(Sym::Same(c))) => {
                    let t = if t == V::K(0) { c } else { before.once(f, Op::Wrap(Bin::Add, 0, c, t), false) };
                    (Op::Wrap(Bin::Add, *d, t, V::R(l.i)), None)
                }
                _ => (op, None),
            },
            Op::Lea(d, x, y) => match (look(&known, *x), look(&known, *y)) {
                (Some(Sym::Same(x)), Some(Sym::Same(y))) => {
                    let t = before.once(f, Op::Lea(0, x, y), false);
                    (Op::Mov(*d, t), Some(Sym::Same(t)))
                }
                (Some(Sym::Same(x)), Some(Sym::Plus(t))) => {
                    let t = if t == V::K(0) { x } else { before.once(f, Op::Lea(0, x, t), false) };
                    (Op::Lea(*d, t, V::R(l.i)), None)
                }
                _ => (op, None),
            },
            Op::Load(d, a, o) => {
                let float = f.floats.contains(d);
                let stays = if heads.contains(&place) { !stores.heads } else { !stores.any || !stores.ints && counts(&body, p, *d) };
                match look(&known, *a) {
                    // Değişmeyen parametre ya geçerli bir adrestir ya da küçük bir sayı ("yok"); öteki adresler koşula bağlı olabilir.
                    Some(Sym::Same(a)) if stays && !certain && fixed.contains(&a) => {
                        before.leave_if(Cc::B, a, V::K(SMALL));
                        let t = before.once(f, Op::Load(0, a, *o), float);
                        gain += 1;
                        (Op::Mov(*d, t), Some(Sym::Same(t)))
                    }
                    Some(Sym::Same(a))
                        if stays && (certain || before.code.iter().any(|x| matches!(x, Op::Load(_, b, k) if *b == a && k == o))) =>
                    {
                        let t = before.once(f, Op::Load(0, a, *o), float);
                        gain += 1;
                        (Op::Mov(*d, t), Some(Sym::Same(t)))
                    }
                    _ => (op, None),
                }
            }
            _ => (op, None),
        };
        for d in written(&new) {
            known.remove(&d);
            if let Some(s) = value {
                known.insert(d, (s, place));
            }
        }
        out.push(new);
    }
    if let Some((t, a, o)) = l.test {
        // Özgün döngü yazmacı her sınamada tazeler; okunmuyorsa `sweep` siler.
        let v = before.once(f, Op::Load(0, a, o), false);
        out.push(Op::Mov(t, v));
    }
    if gain == 0 {
        return None;
    }
    Some((before.code, out, before.end))
}

/// Okunan değerle tam sayı hesabı yapılıyor mu? (Yapı kopyası ondalık sözcüğü de tam sayı yazmacından geçirir.)
fn counts(body: &[Op], from: usize, d: u32) -> bool {
    for op in &body[from..] {
        if matches!(op, Op::Bin(_, _, x, y, _) if [*x, *y].contains(&V::R(d))) {
            return true;
        }
        if matches!(op, Op::Label(_)) || written(op).contains(&d) {
            return false;
        }
    }
    false
}

/// Okunan yazmaçların yerine, döngüde değişmeyen aynı değerdekiler.
fn renamed(f: &Func, known: &HashMap<u32, (Sym, usize)>, op: &Op) -> Op {
    let mut op = op.clone();
    visit_mut(
        &mut op,
        |v, _| {
            if let V::R(r) = v
                && let Some((Sym::Same(V::R(t)), _)) = known.get(r)
                && f.floats.contains(r) == f.floats.contains(t)
            {
                *r = *t;
            }
        },
        |_| {},
    );
    op
}

/// Sonucu okunmayan yan etkisiz komutları siler; bir kez kullanılan öğe adresini okumanın ya da yazmanın içine alır.
fn sweep(f: &mut Func, taken: &HashSet<u32>) {
    let n = (f.regs + f.fixed) as usize;
    let blocks = blocks(f, n);
    let mut keep = vec![true; f.code.len()];
    let mut live = vec![false; n];
    let mut code = std::mem::take(&mut f.code);
    for b in 0..blocks.starts.len() {
        (0..n).for_each(|v| live[v] = blocks.out(b, v));
        for p in (blocks.starts[b]..blocks.end(b, code.len())).rev() {
            if p > blocks.starts[b]
                && let Op::Lea(x, base, i) = code[p - 1]
                && !taken.contains(&x)
            {
                let free = !live[index(f, x)];
                let one = match code[p] {
                    Op::Load(d, V::R(a), 0) if a == x && (free || d == x) => Some(Op::LoadX(d, base, i)),
                    Op::Store(V::R(a), 0, v) if a == x && free && v != V::R(x) => Some(Op::StoreX(base, i, v)),
                    _ => None,
                };
                if let Some(one) = one {
                    code[p] = one;
                    keep[p - 1] = false;
                }
            }
            if !keep[p] {
                continue;
            }
            let op = &code[p];
            let pure = matches!(op, Op::Mov(..) | Op::Wrap(..) | Op::Lea(..) | Op::Load(..) | Op::LoadX(..) | Op::Set(..) | Op::Not(..));
            if pure && written(op).iter().all(|d| !live[index(f, *d)] && !taken.contains(d)) {
                keep[p] = false;
                continue;
            }
            written(op).iter().for_each(|d| live[index(f, *d)] = false);
            visit(
                op,
                |v, _| {
                    if let V::R(r) = v {
                        live[index(f, *r)] = true;
                    }
                },
                |_| {},
            );
        }
    }
    let mut keep = keep.iter();
    code.retain(|_| *keep.next().unwrap());
    f.code = code;
}

/// Hızlı kopya çıkarılan döngü sayısı, o kopyalarda kalan denetim ile okumalar ve silinen yinelemeler (`tekrar.rs`).
pub fn speed_up(f: &mut Func) -> [usize; 3] {
    if f.rt {
        return [0; 3];
    }
    let taken = addressed(f);
    let (mut count, mut left) = (0, 0);
    for l in loops(f, &taken) {
        let (slow, top) = (f.labels, f.labels + 1);
        let Some((before, mut body, end)) = copy(f, &l, &taken, slow) else { continue };
        f.labels += 2;
        count += 1;
        left += body.iter().filter(|op| matches!(op, Op::PanicIf(..) | Op::Bin(..) | Op::Load(..) | Op::LoadN(..))).count();
        let mut names: HashMap<u32, u32> = HashMap::new();
        for op in &body {
            if let Op::Label(l) = op {
                names.insert(*l, f.labels);
                f.labels += 1;
            }
        }
        for op in &mut body {
            if let Op::Label(l) = op {
                *l = names[l];
            } else if let Some(l) = target(op)
                && let Some(new) = names.get(l)
            {
                *l = *new;
            }
        }
        let exit = match &f.code.get(l.back + 1) {
            Some(Op::Label(x)) => *x,
            _ => {
                f.labels += 1;
                f.code.insert(l.back + 1, Op::Label(f.labels - 1));
                f.labels - 1
            }
        };
        let mut fast = before;
        fast.push(Op::Label(top));
        fast.append(&mut body);
        fast.extend([Op::Wrap(Bin::Add, l.i, V::R(l.i), l.step), Op::Br(Cc::Lt, V::R(l.i), end, top), Op::Jmp(exit), Op::Label(slow)]);
        f.code.splice(l.entry..l.entry, fast);
    }
    let shared = super::tekrar::share(f, &taken);
    sweep(f, &taken);
    [count, left, shared]
}
