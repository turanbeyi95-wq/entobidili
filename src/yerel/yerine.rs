//! Küçük fonksiyonun çağrıldığı yere yazılması.
//!
//! `ızgara.al(i, j)` gibi kısa bir yöntemin çağrısı, yaptığı işten pahalıdır; ayrıca çağrı içeren döngünün hızlı kopyası çıkmaz
//! (`dongu.rs`). Çağrılanın ara kodu, yazmaçları ve etiketleri yeniden numaralanarak çağıranın içine konur.
//!
//! Sözleşme: programın gözlenen davranışı değişmez. Argümanlar çağrıdaki sırayla zaten hesaplanmıştır; panik iletisi, satırı ve
//! çağrı yığını aynıdır: komutun satır numarasının yerine, hangi çağrılardan gelindiğini söyleyen bir kayıt geçer (`Site`).
//!
//! Dayandıkları:
//! 1. Çerçeve bölgesinin girişte sıfırlanması, çıkışta bırakılması ara kodda açık komutlardır (`finish_owned`): açılan kodla
//!    birlikte gelir. Bölgeler çağıranınkilerin ardına konur.
//! 2. Çağrı derinliği sınırı yalnız özyinelemede görünür. Bir döngüden (çağrı çizgesinde) ulaşılabilen fonksiyonun içinde
//!    hiçbir çağrı açılmaz, onu çağıran da açılmaz: "çok derin" paniği aynı yerde çıkar.
//! 3. Çağrılan, çağıranın yazmaçlarına yazamaz; yalnız adresi alınmış yuvaya bellekten yazabilir. Adresi alınmamış argüman
//!    yazmacı kopyalanmadan kullanılır: çağrılan parametresine yazmaz, adresini de almaz (`body` denetler).

use super::ara::{Func, Op, Prog, Site, V};
use super::deger::FIX;
use super::dongu::addressed;
use super::yazmac::{blocks, visit, visit_mut};
use std::collections::{HashMap, HashSet};

/// Açılacak fonksiyonun komut sayısı sınırı: döngünün içinde ve dışında (orada kazanç azdır, kod ise yine büyür).
const SMALL: usize = 40;
const TINY: usize = 12;
/// Açılmış hâliyle çağıranın sınırı.
const LARGE: usize = 4000;
/// Çağıranın çerçevesine eklenebilecek sözcük. Programın en büyük çerçevesine kadar daha çoğu da olur: derinlik sınırı onunla
/// hesaplanır (işletim sistemsiz hedefte yığın gerçek bellektir).
const FRAME: u32 = 128;

/// Satır yerine kayıt taşıyan numaraların işareti.
pub const SITE: u32 = 1 << 31;

fn line_mut(op: &mut Op) -> Option<&mut u32> {
    match op {
        Op::Bin(.., l) | Op::Neg(.., l) | Op::Panic(_, l) | Op::PanicIf(.., l) | Op::Call { line: l, .. } => Some(l),
        Op::CallPtr { line, .. } | Op::GetGlobal(.., line) | Op::GlobalAddr(.., line) => line.as_mut(),
        _ => None,
    }
}

fn label_mut(op: &mut Op) -> Option<&mut u32> {
    match op {
        Op::Label(l) | Op::Jmp(l) | Op::Br(.., l) | Op::FBr(.., l) | Op::Try(.., l) | Op::Call { err: Some(l), .. } => Some(l),
        _ => None,
    }
}

/// Dönüşün ardındaki ulaşılmaz komutlar atılır.
fn trim(code: &[Op]) -> Vec<Op> {
    let (mut out, mut dead) = (Vec::new(), false);
    for op in code {
        dead &= !matches!(op, Op::Label(_));
        if !dead {
            out.push(op.clone());
        }
        dead |= matches!(op, Op::Ret(..) | Op::Jmp(_) | Op::Panic(..) | Op::Exit(_));
    }
    out
}

/// Geriye atlama var mı?
fn loops(code: &[Op]) -> bool {
    let mut seen = HashSet::new();
    code.iter().any(|op| match op {
        Op::Label(l) => {
            seen.insert(*l);
            false
        }
        op => label_mut(&mut op.clone()).is_some_and(|l| seen.contains(l)),
    })
}

/// Komut bir döngünün (geriye atlamanın) içinde mi?
fn in_loops(code: &[Op]) -> Vec<bool> {
    let mut at = HashMap::new();
    let mut open = vec![0i32; code.len() + 1];
    for (i, op) in code.iter().enumerate() {
        match op {
            Op::Label(l) => _ = at.insert(*l, i),
            op => {
                if let Some(from) = label_mut(&mut op.clone()).and_then(|l| at.get(l)) {
                    open[*from] += 1;
                    open[i + 1] -= 1;
                }
            }
        }
    }
    let mut n = 0;
    open[..code.len()]
        .iter()
        .map(|d| {
            n += d;
            n > 0
        })
        .collect()
}

/// Çağrı çizgesindeki bir döngüden ulaşılabilen fonksiyonlar.
fn deep(p: &Prog) -> Vec<bool> {
    let n = p.funcs.len();
    // Adresi çalışırken belli olan çağrı, adresi alınmış her fonksiyona gidebilir.
    let mut taken: Vec<usize> = p.descs.iter().flat_map(|d| [Some(d.func), d.drop]).flatten().collect();
    for op in p.funcs.iter().flat_map(|f| &f.code) {
        if let Op::FuncAddr(_, f) | Op::Spawn(_, f, _) | Op::Child(_, f, ..) = op {
            taken.push(*f);
        }
    }
    let next: Vec<Vec<usize>> = p
        .funcs
        .iter()
        .map(|f| {
            let mut out: HashSet<usize> = HashSet::new();
            for op in &f.code {
                match op {
                    Op::Call { f, .. } | Op::Rt { f, .. } | Op::FuncAddr(_, f) | Op::Spawn(_, f, _) | Op::Child(_, f, ..) => {
                        _ = out.insert(*f)
                    }
                    Op::CallPtr { .. } => out.extend(&taken),
                    _ => {}
                }
            }
            out.into_iter().collect()
        })
        .collect();
    // Çağıranı kalmayan elenir, çağırdıkları da birer çağıran eksilir. Hiç elenmeyenler: döngüdekiler ve onlardan ulaşılabilenler.
    let mut degree = vec![0; n];
    next.iter().flatten().for_each(|f| degree[*f] += 1);
    let mut free: Vec<usize> = (0..n).filter(|f| degree[*f] == 0).collect();
    let mut left = vec![true; n];
    while let Some(f) = free.pop() {
        left[f] = false;
        for g in &next[f] {
            degree[*g] -= 1;
            if degree[*g] == 0 {
                free.push(*g);
            }
        }
    }
    left
}

/// Açılabilen fonksiyonun hazır ara kodu.
fn body(f: &Func) -> Option<Vec<Op>> {
    if f.rt || f.is_main || f.code.len() > 4 * SMALL {
        return None;
    }
    let code = trim(&f.code);
    let fits = code.iter().filter(|o| !matches!(o, Op::Label(_) | Op::Mov(..))).count() <= SMALL;
    let plain = |o: &Op| !matches!(o, Op::Spawn(..) | Op::Child(..) | Op::TaskBlock(_) | Op::Syscall(..) | Op::Win(..));
    let mut own = addressed(f);
    code.iter().for_each(|op| visit(op, |_, _| {}, |r| _ = own.insert(*r)));
    (fits && own.iter().all(|r| *r >= f.params) && !loops(&code) && code.iter().all(plain)).then_some(code)
}

/// Bütün programda açılan çağrı sayısı.
pub fn expand(p: &mut Prog) -> usize {
    let deep = deep(p);
    let mut ready: Vec<Option<Option<Vec<Op>>>> = vec![None; p.funcs.len()];
    let mut count = 0;
    let frame = p.funcs.iter().map(|f| f.fixed).max().unwrap_or(0);
    for f in 0..p.funcs.len() {
        visit_func(p, f, &deep, &mut ready, frame, &mut count);
    }
    count
}

/// Önce çağrılanlar: açılan kod kendi içindeki açılmışlarla gelir. Çizgenin bu parçasında döngü yoktur.
fn visit_func(p: &mut Prog, f: usize, deep: &[bool], ready: &mut Vec<Option<Option<Vec<Op>>>>, frame: u32, count: &mut usize) {
    if ready[f].is_some() {
        return;
    }
    if !deep[f] && !p.funcs[f].rt {
        let mut to: Vec<usize> = p.funcs[f].code.iter().filter_map(|o| if let Op::Call { f, .. } = o { Some(*f) } else { None }).collect();
        to.dedup();
        for g in to {
            visit_func(p, g, deep, ready, frame, count);
        }
        let mut host = std::mem::replace(&mut p.funcs[f], super::ara::empty_func());
        *count += inline_calls(&mut host, &p.funcs, ready, frame);
        p.funcs[f] = host;
    }
    // İçinden özyinelemeye girilebilen fonksiyon açılmaz: derinlik bir kayardı.
    let enters = p.funcs[f].code.iter().any(|o| matches!(o, Op::Call { f, .. } if deep[*f]) || matches!(o, Op::CallPtr { .. }));
    ready[f] = Some(if enters { None } else { body(&p.funcs[f]) });
}

fn inline_calls(host: &mut Func, funcs: &[Func], ready: &[Option<Option<Vec<Op>>>], frame: u32) -> usize {
    let is = |o: &Op| matches!(o, Op::Call { f, .. } if matches!(ready[*f], Some(Some(_))));
    if !host.code.iter().any(is) {
        return 0;
    }
    let pinned = addressed(host);
    let (code, mut count, frame) = (std::mem::take(&mut host.code), 0, frame.max(host.fixed + FRAME));
    let mut left = LARGE.saturating_sub(code.len());
    let inside = in_loops(&code);
    for (op, inside) in code.into_iter().zip(inside) {
        let Op::Call { f, args, d, err, line } = &op else {
            host.code.push(op);
            continue;
        };
        match &ready[*f] {
            Some(Some(b)) if b.len() <= left.min(if inside { usize::MAX } else { TINY }) && host.fixed + funcs[*f].fixed <= frame => {
                left -= b.len();
                count += 1;
                paste(host, &funcs[*f], b, args, *d, *err, *line, &pinned);
            }
            _ => host.code.push(op),
        }
    }
    count
}

#[allow(clippy::too_many_arguments)]
fn paste(host: &mut Func, g: &Func, code: &[Op], args: &[V], d: u32, err: Option<u32>, line: u32, pinned: &HashSet<u32>) {
    let (regs, labels, end) = (host.regs, host.labels, host.labels + g.labels);
    host.regs += g.regs;
    host.labels += g.labels + 1;
    let fixed = host.fixed;
    host.fixed += g.fixed;
    host.regions.extend(g.regions.iter().map(|(at, len)| (at + fixed, *len)));
    let moved = |r: u32| if r >= FIX { r + fixed } else { r + regs };
    host.floats.extend(g.floats.iter().map(|r| moved(*r)));
    let params = g.params as usize;
    let value: Vec<V> = args
        .iter()
        .map(|a| match a {
            V::R(r) if pinned.contains(r) => {
                host.regs += 1;
                host.code.push(Op::Mov(host.regs - 1, *a));
                V::R(host.regs - 1)
            }
            a => *a,
        })
        .collect();
    let mut lines: HashMap<u32, u32> = HashMap::new();
    let last = code.len() - 1;
    let mut jumped = false;
    for (at, op) in code.iter().enumerate() {
        let mut op = op.clone();
        visit_mut(
            &mut op,
            |v, _| {
                if let V::R(r) = v {
                    *v = if (*r as usize) < params { value[*r as usize] } else { V::R(moved(*r)) };
                }
            },
            |r| *r = moved(*r),
        );
        if let Some(l) = label_mut(&mut op) {
            *l += labels;
        }
        if let Some(l) = line_mut(&mut op) {
            *l = site(&mut host.sites, g, &mut lines, *l, line);
        }
        match op {
            Op::Addr(x, r) => host.code.push(Op::Addr(x, moved(r))),
            Op::Param(x, i) => host.code.push(Op::Mov(x, value[i as usize])),
            Op::Ret(v, channel) => {
                host.code.push(Op::Mov(d, v));
                match (err, channel) {
                    (None, _) | (_, V::K(0)) => {}
                    (Some(l), V::K(_)) => {
                        host.code.push(Op::Jmp(l));
                        continue;
                    }
                    (Some(l), c) => host.code.push(Op::Br(super::x86::Cc::Ne, c, V::K(0), l)),
                }
                if at != last {
                    host.code.push(Op::Jmp(end));
                    jumped = true;
                }
            }
            op => host.code.push(op),
        }
    }
    if jumped {
        host.code.push(Op::Label(end));
    }
}

/// Çağrılandaki satırın çağıran içindeki kaydı.
fn site(sites: &mut Vec<Site>, g: &Func, seen: &mut HashMap<u32, u32>, l: u32, outer: u32) -> u32 {
    if let Some(s) = seen.get(&l) {
        return *s;
    }
    let s = if l & SITE == 0 {
        Site { name: g.name.clone(), source: g.source, line: l, outer }
    } else {
        let s = g.sites[(l & !SITE) as usize].clone();
        Site { outer: site(sites, g, seen, s.outer, outer), ..s }
    };
    sites.push(s);
    let id = SITE | (sites.len() as u32 - 1);
    seen.insert(l, id);
    id
}

/// Yazmaçların o anda tuttuğu bilinen çerçeve adresleri: yazmaç → yuva.
type Known = HashMap<u32, u32>;

/// Akış yönünde izlenen adresler. Etikete gelen her yolda aynı olan bilinir; değişmeyene kadar yinelenir (bilgi yalnız azalır).
/// `each`: son turda her komut, o komuttan önce bilinenlerle.
fn follow(f: &Func, word: impl Fn(u32, i64) -> Option<u32>, mut each: impl FnMut(usize, &Known)) {
    let mut at: Vec<Option<Known>> = vec![None; f.labels as usize];
    let meet = |to: &mut Option<Known>, from: &Known| match to {
        None => {
            *to = Some(from.clone());
            true
        }
        Some(t) => {
            let n = t.len();
            t.retain(|p, r| from.get(p) == Some(r));
            t.len() != n
        }
    };
    let mut done = false;
    loop {
        let (mut now, mut changed) = (Some(Known::new()), false);
        for (i, op) in f.code.iter().enumerate() {
            if let Op::Label(l) = op {
                if let Some(k) = &now {
                    changed |= meet(&mut at[*l as usize], k);
                }
                now = at[*l as usize].clone();
            }
            // Ulaşılmayan komut (ya da daha gelinmemiş etiket).
            let Some(k) = &mut now else { continue };
            if done {
                each(i, k);
            }
            let new = match op {
                Op::Addr(_, r) => Some(*r),
                Op::Wrap(super::ara::Bin::Add, _, V::R(q), V::K(o)) => k.get(q).and_then(|r| word(*r, *o)),
                Op::Mov(_, V::R(q)) => k.get(q).copied(),
                _ => None,
            };
            visit(op, |_, _| {}, |d| _ = k.remove(d));
            if let (Some(r), Op::Addr(d, _) | Op::Wrap(_, d, ..) | Op::Mov(d, _)) = (new, op)
                && *d < FIX
            {
                k.insert(*d, r);
            }
            if let Some(l) = label_mut(&mut op.clone())
                && !matches!(op, Op::Label(_))
            {
                changed |= meet(&mut at[*l as usize], k);
            }
            if matches!(op, Op::Jmp(_) | Op::Ret(..) | Op::Panic(..) | Op::Exit(_)) {
                now = None;
            }
        }
        if done {
            return;
        }
        done = !changed;
    }
}

/// Çerçevedeki yeri belli adresten okuma ve yazma, yuvanın kendisine çevrilir: açılan yöntemin `öz.x`i yine çağıranın alanı olur.
/// Adresi başka işte kullanılmayan yapı bellekte durmak zorunda kalmaz, sözcükleri yazmaca yerleşebilir. Dönen: çevrilen komut.
pub fn fold(f: &mut Func) -> usize {
    if f.code.len() > 5 * LARGE {
        return 0;
    }
    // Bölgenin sonu (tek yuvada kendisi).
    let end = |r: u32| match r < FIX {
        true => r + 1,
        false => f.regions.iter().rev().find(|(at, _)| *at <= r - FIX).map_or(r, |(at, len)| FIX + at + len),
    };
    let word = |r: u32, o: i64| (o >= 0 && o % 8 == 0 && o / 8 < (end(r) - r) as i64).then(|| r + (o / 8) as u32);
    let mut new: Vec<(usize, Op)> = Vec::new();
    follow(f, word, |i, k| {
        let slot = |b: &V, o: i32| if let V::R(p) = b { k.get(p).and_then(|r| word(*r, o as i64)) } else { None };
        match &f.code[i] {
            Op::Load(d, b, o) => new.extend(slot(b, *o).map(|r| (i, Op::Mov(*d, V::R(r))))),
            Op::Store(b, o, v) => new.extend(slot(b, *o).map(|r| (i, Op::Mov(r, *v)))),
            _ => {}
        }
    });
    if new.is_empty() {
        return 0;
    }
    let count = new.len();
    new.into_iter().for_each(|(i, op)| f.code[i] = op);
    while sweep(f) {}
    count
}

/// Sonucu okunmayan adres hesaplarını siler.
fn sweep(f: &mut Func) -> bool {
    let fixed = addressed(f);
    let n = (f.regs + f.fixed) as usize;
    let blocks = blocks(f, n);
    let mut keep = vec![true; f.code.len()];
    for b in 0..blocks.starts.len() {
        // Sondan başa: bloğun kalanında okunacak mı (`None`: blokta geçmedi, çıkıştaki hâli).
        let mut live: HashMap<u32, bool> = HashMap::new();
        for i in (blocks.starts[b]..blocks.end(b, f.code.len())).rev() {
            let op = &f.code[i];
            if let Op::Addr(d, _) | Op::Wrap(_, d, ..) | Op::Mov(d, _) = op
                && *d < FIX
                && !fixed.contains(d)
                && !live.get(d).copied().unwrap_or_else(|| blocks.out(b, *d as usize))
            {
                keep[i] = false;
                continue;
            }
            visit(op, |_, _| {}, |d| _ = live.insert(*d, false));
            visit(op, |v, _| _ = if let V::R(r) = v { live.insert(*r, true) } else { None }, |_| {});
        }
    }
    let mut k = keep.iter();
    f.code.retain(|_| *k.next().unwrap());
    keep.contains(&false)
}
