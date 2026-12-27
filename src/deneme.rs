//! Öneri 008: sözleşmeli fonksiyonu üretilen girdilerle dener (`entobi sına`).
//!
//! Girdiler küçükten büyüğe gider; araya sınır değerleri ve önceki girdilerden alınanlar karışır (aranan sayı dizide olsun diye).
//! Aynı fonksiyon her koşuda aynı girdilerle denenir. Bulunan hata, aynı hatayı veren en küçük girdiye indirilir.

use crate::bellek::{MapObj, NIL, Obj, Val, f2v, i2v};
use crate::denetci::Checker;
use crate::ortam::Instant;
use crate::sozcuk::{Kw, Tok};
use crate::sozlesme::{Contract, refusal};
use crate::tip::*;
use crate::vm::{Fault, Vm};
use std::time::Duration;

/// Bu kadar girdi kabul edilince durulur.
const WANTED: u32 = 1000;
/// Kabul edilsin edilmesin en çok bu kadar girdi üretilir.
const TRIES: u32 = 40_000;
const TIME: Duration = Duration::from_millis(1000);
/// Olası girdisi bundan çok olmayan fonksiyonda hepsi denenir.
const ALL: usize = 1 << 16;
/// Tek çağrının geçebileceği güvenli nokta (döngü dönüşü, çağrı).
const STEPS: u32 = 300_000;

/// Elle de denenecek kadar küçük girdi: bitmeyen ya da sayı sınırını aşan çağrı burada hatadır, büyük girdide not düşülür.
fn is_small(g: &G) -> bool {
    match g {
        G::Int(x) => x.abs() <= 20,
        G::Float(x) => x.abs() <= 100.0,
        G::Some(x) => is_small(x),
        G::List(v) | G::Struct(v) | G::Variant(_, v) => v.iter().all(is_small),
        G::Map(v) => v.iter().all(|(a, b)| is_small(a) && is_small(b)),
        G::Bool(_) | G::Str(_) | G::No => true,
    }
}

/// Girdi üretilebilen tip.
pub fn known(ck: &Checker, t: &Ty) -> bool {
    fn go(ck: &Checker, t: &Ty, seen: &mut Vec<Ty>) -> bool {
        if seen.contains(t) {
            return true;
        }
        match t {
            Ty::Int | Ty::Num(_) | Ty::Money | Ty::Float | Ty::Unit(_) | Ty::Bool | Ty::Str => true,
            Ty::Array(x, n) => *n <= 64 && !crate::dilim::is_slice(t) && go(ck, x, seen),
            Ty::Optional(x) => go(ck, x, seen),
            Ty::Map(k, v) => go(ck, k, seen) && go(ck, v, seen),
            Ty::Struct(HATA_STRUCT) => false,
            Ty::Struct(s) => {
                seen.push(t.clone());
                let s = &ck.structs[*s as usize];
                !s.unique && s.bits.is_none() && s.layout.is_none() && s.param.is_none() && s.fields.iter().all(|(_, f)| go(ck, f, seen))
            }
            Ty::Enum(e) => {
                seen.push(t.clone());
                ck.enums[*e as usize].variants.iter().all(|v| v.fields.iter().all(|(_, f)| go(ck, f, seen)))
            }
            _ => false,
        }
    }
    go(ck, t, &mut Vec::new())
}

/// Üretilmiş değer.
#[derive(Clone, PartialEq)]
enum G {
    Int(i128),
    Float(f64),
    Bool(bool),
    Str(String),
    /// `yok`
    No,
    Some(Box<G>),
    List(Vec<G>),
    Map(Vec<(G, G)>),
    Struct(Vec<G>),
    Variant(u32, Vec<G>),
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        v.get(self.below(v.len() as u64) as usize)
    }
}

/// Kaynakta yazılı sabitler: `eğer x == 987654 ise` dalına rastgele sayı düşmez.
#[derive(Clone, Default)]
pub struct Words {
    ints: Vec<i128>,
    floats: Vec<f64>,
    texts: Vec<String>,
}

impl Words {
    /// `at`taki fonksiyonun sabitleri; dosyanın geri kalanındakiler (çağrılan fonksiyonlar) bir kez, onunkiler sekiz kez.
    pub fn of(text: &str, at: u32) -> Words {
        let (tokens, _) = crate::sozcuk::lex(text);
        let starts = |i: usize| tokens[i].tok == Tok::Kw(Kw::Fonksiyon) && matches!(tokens.get(i + 1).map(|t| &t.tok), Some(Tok::Ident(_)));
        let from = (0..tokens.len()).rfind(|i| tokens[*i].span.start <= at && starts(*i)).unwrap_or(0);
        let to = (from + 1..tokens.len()).find(|i| starts(*i)).unwrap_or(tokens.len());
        let mut w = Words::default();
        for (i, t) in tokens.iter().enumerate() {
            for _ in 0..if (from..to).contains(&i) { 8 } else { 1 } {
                match &t.tok {
                    Tok::Int(x) => {
                        w.ints.push(*x as i128);
                        w.floats.push(*x as f64);
                    }
                    Tok::Char(c) => w.ints.push(*c as i128),
                    Tok::Float(x) => w.floats.push(*x),
                    Tok::Str(s) if s.chars().count() <= 40 => w.texts.push(s.clone()),
                    _ => {}
                }
            }
        }
        w
    }
}

struct Maker<'a> {
    ck: &'a Checker,
    words: &'a Words,
    r: Rng,
    /// Küçük değerlerin sınırı ve dizilerin boyu.
    size: u64,
    /// Büyük sayılar da üretilsin mi (döngü sınırı olan sayı her çağrıyı süre sınırına dayar).
    big: bool,
    /// Bu girdi çoğunlukla boş mu: `yok`lar, boş metinler. Hatalar "her şey boş, bir şey dolu" durumunda yığılır; alanlar
    /// birbirinden bağımsız doldurulunca beş alanlı bir yapıda o durum on binde bir çıkar.
    sparse: bool,
    /// Bu girdide üretilmiş sayılar.
    ints: Vec<i128>,
    texts: Vec<String>,
}

fn int_range(t: &Ty) -> (i128, i128) {
    match t {
        Ty::Num(n) => n.range(),
        _ => (i64::MIN as i128, i64::MAX as i128),
    }
}

impl Maker<'_> {
    fn int(&mut self, t: &Ty) -> i128 {
        let (lo, hi) = int_range(t);
        let k = self.r.below(100);
        let x = if k < 20
            && let Some(x) = self.r.pick(&self.words.ints)
        {
            x + [0, 0, 0, 1, -1][self.r.below(5) as usize]
        } else if k < 35 && !self.ints.is_empty() {
            let i = self.r.below(self.ints.len() as u64) as usize;
            self.ints[i] + [0, 0, 0, 1, -1][self.r.below(5) as usize]
        } else if k < 75 || !self.big && k < 90 {
            let x = self.r.below(self.size + 1) as i128;
            if lo < 0 && self.r.one_in(3) { -x } else { x }
        } else if k < 90 || !self.big {
            let x = self.r.below(10u64.pow(1 + self.r.0 as u32 % 6)) as i128;
            let x = if self.big { x } else { x % 1000 };
            if lo < 0 && self.r.one_in(3) { -x } else { x }
        } else if k < 95 {
            [lo, lo + 1, hi - 1, hi][self.r.below(4) as usize]
        } else {
            let p = 1i128 << self.r.below(64);
            [p, p - 1, p + 1, -p][self.r.below(4) as usize]
        };
        let x = if x < lo || x > hi { self.r.below(self.size + 1) as i128 } else { x };
        self.ints.push(x);
        x
    }

    fn float(&mut self) -> f64 {
        if self.r.one_in(6)
            && let Some(x) = self.r.pick(&self.words.floats)
        {
            return if self.r.one_in(4) { -x } else { *x };
        }
        let k = self.r.below(100);
        let small = self.r.below(self.size * 8 + 1) as f64;
        let x = match k {
            0..35 => small,
            35..60 => small / [2.0, 4.0, 10.0, 100.0][self.r.below(4) as usize],
            60..90 => self.r.next() as f64 / u64::MAX as f64 * small.max(1.0),
            90..95 if self.big => 10f64.powi(self.r.below(40) as i32 - 20) * (small + 1.0),
            95.. if self.big => [9007199254740992.0, 1e16, 0.1, 1.0 / 3.0][self.r.below(4) as usize],
            _ => small,
        };
        if self.r.one_in(3) { -x } else { x }
    }

    fn text(&mut self) -> String {
        if self.sparse && self.r.one_in(2) {
            return String::new();
        }
        if !self.texts.is_empty() && self.r.one_in(4) {
            return self.texts[self.r.below(self.texts.len() as u64) as usize].clone();
        }
        if self.r.one_in(4)
            && let Some(s) = self.r.pick(&self.words.texts)
        {
            return s.clone();
        }
        const ANY: [char; 16] = ['a', 'b', 'a', 'A', 'ı', 'I', 'i', 'İ', 'ş', ' ', '1', '0', ',', '-', '\n', '😀'];
        let digits = self.r.one_in(5);
        let n = self.r.below(self.size.min(8) + 1);
        let s: String =
            (0..n).map(|_| if digits { (b'0' + self.r.below(10) as u8) as char } else { ANY[self.r.below(16) as usize] }).collect();
        self.texts.push(s.clone());
        s
    }

    /// `None`: tip bu derinlikte bitmedi.
    fn make(&mut self, t: &Ty, depth: u32) -> Option<G> {
        if depth > 24 {
            return None;
        }
        let d = depth + 1;
        Some(match t {
            t if t.is_integer() || *t == Ty::Money => G::Int(self.int(t)),
            t if t.is_float() => G::Float(self.float()),
            Ty::Bool => G::Bool(self.r.one_in(2)),
            Ty::Str => G::Str(self.text()),
            Ty::Optional(x) => {
                if depth > 4 || self.r.below(4) < if self.sparse { 3 } else { 1 } {
                    G::No
                } else {
                    G::Some(Box::new(self.make(x, d)?))
                }
            }
            Ty::Array(x, n) => {
                let len = match (*n, depth) {
                    (0, 5..) => 0,
                    (0, _) => self.r.below(self.size.min(8) + 1),
                    (n, _) => n as u64,
                };
                let mut v = (0..len).map(|_| self.make(x, d)).collect::<Option<Vec<G>>>()?;
                // Sıralı dizi isteyen fonksiyonlar da girdi bulsun.
                if self.r.one_in(3) {
                    v.sort_by(|a, b| match (a, b) {
                        (G::Int(a), G::Int(b)) => a.cmp(b),
                        (G::Float(a), G::Float(b)) => a.total_cmp(b),
                        (G::Str(a), G::Str(b)) => crate::turkce::compare(a, b),
                        _ => std::cmp::Ordering::Equal,
                    });
                }
                G::List(v)
            }
            Ty::Map(k, x) => {
                let len = if depth > 4 { 0 } else { self.r.below(self.size.min(6) + 1) };
                let mut v: Vec<(G, G)> = Vec::new();
                for _ in 0..len {
                    let k = self.make(k, d)?;
                    if v.iter().all(|(q, _)| *q != k) {
                        v.push((k, self.make(x, d)?));
                    }
                }
                G::Map(v)
            }
            Ty::Struct(s) => {
                let ck = self.ck;
                G::Struct(ck.structs[*s as usize].fields.iter().map(|(_, f)| self.make(f, d)).collect::<Option<_>>()?)
            }
            Ty::Enum(e) => {
                let ck = self.ck;
                let vs = &ck.enums[*e as usize].variants;
                // Derinde en az alanlı durum: özyineli çeşit bitsin.
                let i = if depth > 4 { (0..vs.len()).min_by_key(|i| vs[*i].fields.len())? } else { self.r.below(vs.len() as u64) as usize };
                G::Variant(i as u32, vs[i].fields.iter().map(|(_, f)| self.make(f, d)).collect::<Option<_>>()?)
            }
            _ => return None,
        })
    }
}

/// Tipin bütün değerleri, küçükten büyüğe; `ALL`dan çoksa `None`.
fn every_value(ck: &Checker, t: &Ty, depth: u32) -> Option<Vec<G>> {
    if depth > 8 {
        return None;
    }
    let row = |ts: &mut dyn Iterator<Item = &Ty>| every_row(ck, ts, depth + 1);
    let v = match t {
        t if t.is_integer() => {
            let (lo, hi) = int_range(t);
            if hi - lo >= ALL as i128 {
                return None;
            }
            let mut v: Vec<i128> = (lo..=hi).collect();
            v.sort_by_key(|x| (x.abs(), *x < 0));
            v.into_iter().map(G::Int).collect()
        }
        Ty::Bool => vec![G::Bool(false), G::Bool(true)],
        Ty::Optional(x) => {
            let some = every_value(ck, x, depth + 1)?.into_iter().map(|g| G::Some(Box::new(g)));
            std::iter::once(G::No).chain(some).collect()
        }
        Ty::Array(x, n) if *n > 0 => row(&mut std::iter::repeat_n(&**x, *n as usize))?.into_iter().map(G::List).collect(),
        Ty::Struct(s) => row(&mut ck.structs[*s as usize].fields.iter().map(|f| &f.1))?.into_iter().map(G::Struct).collect(),
        Ty::Enum(e) => {
            let mut all = Vec::new();
            for (i, v) in ck.enums[*e as usize].variants.iter().enumerate() {
                all.extend(row(&mut v.fields.iter().map(|f| &f.1))?.into_iter().map(|w| G::Variant(i as u32, w)));
            }
            all
        }
        _ => return None,
    };
    (v.len() <= ALL).then_some(v)
}

/// Değer sıralarının hepsi (parametreler, alanlar).
fn every_row(ck: &Checker, ts: &mut dyn Iterator<Item = &Ty>, depth: u32) -> Option<Vec<Vec<G>>> {
    let mut rows = vec![Vec::new()];
    for t in ts {
        let v = every_value(ck, t, depth)?;
        if rows.len() * v.len() > ALL {
            return None;
        }
        rows = rows.iter().flat_map(|r| v.iter().map(move |g| r.iter().chain([g]).cloned().collect())).collect();
    }
    Some(rows)
}

/// Değeri sanal makinenin yığınında kurar.
fn build(vm: &mut Vm, ck: &Checker, t: &Ty, g: &G) -> Val {
    match (t, g) {
        // `doğal64` işaretsizdir; öteki tipler `tam`a sığar.
        (_, G::Int(x)) => i2v(*x as i64),
        (_, G::Float(x)) => f2v(*x),
        (_, G::Bool(x)) => i2v(*x as i64),
        (_, G::Str(s)) => vm.new_str(s.clone()),
        (_, G::No) => NIL,
        (Ty::Optional(x), G::Some(g)) => {
            let v = build(vm, ck, x, g);
            if x.is_integer() || **x == Ty::Money || x.is_float() || **x == Ty::Bool { vm.heap.alloc(Obj::Boxed(v)) } else { v }
        }
        (Ty::Array(x, _), G::List(v)) => {
            let v = v.iter().map(|g| build(vm, ck, x, g)).collect();
            vm.heap.alloc(Obj::Array(v))
        }
        (Ty::Map(k, x), G::Map(v)) => {
            let mut m = MapObj::new(**k == Ty::Str);
            m.nat = **k == Ty::Num(Num::U64);
            for (a, b) in v {
                let (ka, vb) = (build(vm, ck, k, a), build(vm, ck, x, b));
                match a {
                    G::Str(s) => m.insert_str(s, ka, vb),
                    _ => m.insert_int(ka as i64, vb),
                };
            }
            vm.heap.alloc(Obj::Map(Box::new(m)))
        }
        (Ty::Struct(s), G::Struct(v)) => {
            let fields = ck.structs[*s as usize].fields.iter().zip(v).map(|((_, f), g)| build(vm, ck, f, g)).collect();
            vm.heap.alloc(Obj::Struct { ty: *s, fields })
        }
        (Ty::Enum(e), G::Variant(i, v)) => {
            let fields = ck.enums[*e as usize].variants[*i as usize].fields.iter().zip(v).map(|((_, f), g)| build(vm, ck, f, g)).collect();
            vm.variant_value(*e, *i, fields)
        }
        _ => unreachable!("üretilen değer tipine uymuyor"),
    }
}

/// Programa yapıştırılabilecek yazım.
fn show(ck: &Checker, t: &Ty, g: &G, out: &mut String) {
    let mut list = |open: &str, close: &str, v: Vec<(String, &Ty, &G)>| {
        out.push_str(open);
        for (i, (label, t, g)) in v.into_iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&label);
            show(ck, t, g, out);
        }
        out.push_str(close);
    };
    match (t, g) {
        (Ty::Money, G::Int(x)) => out.push_str(&format!("{}<TL>", crate::para::text(*x as i64))),
        (_, G::Int(x)) => out.push_str(&x.to_string()),
        (_, G::Float(x)) => {
            crate::vm::fmt_float(*x, out);
            if let Ty::Unit(u) = t {
                out.push_str(&format!("<{}>", crate::birim::name(u)));
            }
        }
        (_, G::Bool(x)) => out.push_str(if *x { "doğru" } else { "yanlış" }),
        (_, G::Str(s)) => {
            out.push('"');
            for c in s.chars() {
                match c {
                    '\n' => out.push_str("\\n"),
                    '"' | '\\' | '{' => out.extend(['\\', c]),
                    c => out.push(c),
                }
            }
            out.push('"');
        }
        (_, G::No) => out.push_str("yok"),
        (Ty::Optional(x), G::Some(g)) => show(ck, x, g, out),
        (Ty::Array(x, _), G::List(v)) => list("[", "]", v.iter().map(|g| (String::new(), &**x, g)).collect()),
        (Ty::Map(k, x), G::Map(v)) => {
            let key = |g: &G| {
                let mut s = String::new();
                show(ck, k, g, &mut s);
                s + ": "
            };
            list("[", if v.is_empty() { ":]" } else { "]" }, v.iter().map(|(a, b)| (key(a), &**x, b)).collect());
        }
        (Ty::Struct(s), G::Struct(v)) => {
            let s = &ck.structs[*s as usize];
            list(&format!("{}(", s.name), ")", s.fields.iter().zip(v).map(|((n, f), g)| (format!("{n}: "), f, g)).collect());
        }
        (Ty::Enum(e), G::Variant(i, v)) => {
            let e = &ck.enums[*e as usize];
            let c = &e.variants[*i as usize];
            let head = format!("{}.{}", e.name, c.name);
            if v.is_empty() {
                out.push_str(&head);
            } else {
                list(&(head + "("), ")", c.fields.iter().zip(v).map(|((_, f), g)| (String::new(), f, g)).collect());
            }
        }
        _ => unreachable!("üretilen değer tipine uymuyor"),
    }
}

/// Daha küçük komşular, en küçükten başlayarak.
fn smaller(g: &G) -> Vec<G> {
    /// Bir parçası küçülmüş kopyalar.
    fn parts(v: &[G], back: impl Fn(Vec<G>) -> G) -> Vec<G> {
        let mut out = Vec::new();
        for (i, x) in v.iter().enumerate() {
            for y in smaller(x) {
                let mut w = v.to_vec();
                w[i] = y;
                out.push(back(w));
            }
        }
        out
    }
    match g {
        G::Int(0) | G::No | G::Bool(false) => Vec::new(),
        G::Int(x) => {
            let mut v = vec![0, x / 2, x - x.signum()];
            if *x < 0 && *x > i64::MIN as i128 {
                v.insert(1, -x);
            }
            v.dedup();
            v.into_iter().filter(|y| y != x).map(G::Int).collect()
        }
        G::Float(x) => {
            let key = |x: f64| (x.is_sign_negative(), if x.fract() == 0.0 { 0 } else { x.to_string().len() }, x.abs());
            let near = [
                0.0,
                1.0,
                -1.0,
                x.trunc(),
                x.trunc() + x.signum(),
                (x / 2.0).trunc(),
                x.abs(),
                x / 2.0,
                (x * 10.0).round() / 10.0,
                x - x.signum(),
            ];
            near.into_iter().filter(|y| y.is_finite() && key(*y) < key(*x)).map(G::Float).collect()
        }
        G::Bool(true) => vec![G::Bool(false)],
        G::Str(s) => {
            let c: Vec<char> = s.chars().collect();
            let mut v = Vec::new();
            for i in 0..c.len() {
                v.push(G::Str(c[..i].iter().chain(&c[i + 1..]).collect()));
            }
            for i in 0..c.len() {
                let simple = ['a', ' '].into_iter().take_while(|x| *x != c[i]);
                v.extend(simple.map(|x| G::Str(c[..i].iter().chain(&[x]).chain(&c[i + 1..]).collect())));
            }
            v
        }
        G::Some(x) => std::iter::once(G::No).chain(smaller(x).into_iter().map(|y| G::Some(Box::new(y)))).collect(),
        G::List(v) => {
            let mut out: Vec<G> = Vec::new();
            for i in 0..v.len() {
                out.push(G::List(v[..i].iter().chain(&v[i + 1..]).cloned().collect()));
            }
            out.extend(parts(v, G::List));
            out
        }
        G::Map(v) => {
            let mut out: Vec<G> = (0..v.len()).map(|i| G::Map(v[..i].iter().chain(&v[i + 1..]).cloned().collect())).collect();
            let (keys, vals): (Vec<G>, Vec<G>) = v.iter().cloned().unzip();
            out.extend(parts(&vals, |w| G::Map(keys.iter().cloned().zip(w).collect())));
            // Aynı anahtar iki kez geçmesin.
            let twice = |w: &[G]| (1..w.len()).any(|i| w[..i].contains(&w[i]));
            out.extend(parts(&keys, |w| G::Map(if twice(&w) { v.clone() } else { w.into_iter().zip(vals.iter().cloned()).collect() })));
            out.retain(|x| x != g);
            out
        }
        G::Struct(v) => parts(v, G::Struct),
        G::Variant(i, v) => parts(v, |w| G::Variant(*i, w)),
    }
}

enum Verdict {
    Kept,
    /// `ister` girdiyi kabul etmedi.
    Refused,
    /// Süre, bellek ya da yığın sınırı.
    Limit(String),
    /// Sayı sınırı aşıldı: panik verir, yanlış sonuç vermez.
    Overflow(String),
    Broken(String),
}

pub struct Report {
    pub ok: Option<bool>,
    pub text: String,
    pub notes: Vec<String>,
}

struct Trial<'a> {
    vm: &'a mut Vm,
    ck: &'a Checker,
    c: &'a Contract,
    params: &'a [Ty],
}

impl Trial<'_> {
    fn run(&mut self, args: &[G], steps: u32) -> Verdict {
        match self.call(args, steps) {
            Verdict::Limit(why) | Verdict::Overflow(why) if args.iter().all(is_small) => Verdict::Broken(why),
            v => v,
        }
    }

    fn call(&mut self, args: &[G], steps: u32) -> Verdict {
        // Sabit boylu dizi küçültülemez, dar sayı sığmalı.
        let fits = |t: &Ty, g: &G| match (t, g) {
            (t, G::Int(x)) => (int_range(t).0..=int_range(t).1).contains(x),
            (Ty::Array(_, n), G::List(v)) => *n == 0 || *n as usize == v.len(),
            _ => true,
        };
        if !self.params.iter().zip(args).all(|(t, g)| self.every(t, g, &fits)) {
            return Verdict::Refused;
        }
        let (ck, params) = (self.ck, self.params);
        let r = self.vm.trial(self.c.thunk, steps, |vm| params.iter().zip(args).map(|(t, g)| build(vm, ck, t, g)).collect());
        let h = match r {
            None => return Verdict::Limit("çağrı bitmedi; sonsuz döngü olabilir".into()),
            Some(Ok(()) | Err(Fault::Exit(_))) => return Verdict::Kept,
            Some(Err(Fault::Panic(h) | Fault::Unhandled(h) | Fault::Fail(h))) => h,
        };
        let msg = self.vm.error_message(h);
        let name = self.c.name.rsplit('.').next().unwrap_or("");
        let name = name.split('<').next().unwrap_or("");
        let line = self.vm.last_trace.first().map(|t| format!(" (satır {})", t.line)).unwrap_or_default();
        if self.vm.last_trace.len() == 2 && msg.starts_with(&refusal(name)) {
            Verdict::Refused
        } else if msg.starts_with("yığın taşması") {
            Verdict::Limit(msg + &line)
        } else if msg.starts_with("tam sayı taşması") || msg.starts_with("sayı taşması") {
            Verdict::Overflow(msg + &line)
        } else {
            Verdict::Broken(msg + &line)
        }
    }

    /// `f` değerin her parçasında doğru mu?
    fn every(&self, t: &Ty, g: &G, f: &dyn Fn(&Ty, &G) -> bool) -> bool {
        f(t, g)
            && match (t, g) {
                (Ty::Optional(x), G::Some(g)) => self.every(x, g, f),
                (Ty::Array(x, _), G::List(v)) => v.iter().all(|g| self.every(x, g, f)),
                (Ty::Map(k, x), G::Map(v)) => v.iter().all(|(a, b)| self.every(k, a, f) && self.every(x, b, f)),
                (Ty::Struct(s), G::Struct(v)) => self.ck.structs[*s as usize].fields.iter().zip(v).all(|((_, t), g)| self.every(t, g, f)),
                (Ty::Enum(e), G::Variant(i, v)) => {
                    self.ck.enums[*e as usize].variants[*i as usize].fields.iter().zip(v).all(|((_, t), g)| self.every(t, g, f))
                }
                _ => true,
            }
    }

    fn call_text(&self, args: &[G]) -> String {
        let mut s = String::new();
        let sig = &self.ck.sigs[self.c.func as usize];
        let method = self.c.name.contains('.');
        let head = if method {
            show(self.ck, &self.params[0], &args[0], &mut s);
            s.push('.');
            1
        } else {
            0
        };
        s.push_str(self.c.name.rsplit('.').next().unwrap());
        s.push('(');
        for i in head..args.len() {
            if i > head {
                s.push_str(", ");
            }
            if sig.inout.get(i) == Some(&true) {
                s.push_str("değiştir ");
            }
            show(self.ck, &self.params[i], &args[i], &mut s);
        }
        s + ")"
    }
}

/// Bir sözleşmeyi dener.
pub fn trial(vm: &mut Vm, ck: &Checker, c: &Contract) -> Report {
    if let Some(why) = &c.skip {
        return Report { ok: None, text: format!("{}: denenmedi, {why}", c.name), notes: Vec::new() };
    }
    let params = ck.sigs[c.func as usize].params.clone();
    let seed = c.name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let mut m = Maker { ck, words: &c.words, r: Rng(seed), size: 1, big: true, sparse: false, ints: Vec::new(), texts: Vec::new() };
    let mut t = Trial { vm, ck, c, params: &params };
    let start = Instant::now();
    let (mut kept, mut tries, mut refused) = (0, 0, 0);
    let (mut limits, mut overs): (Vec<String>, Vec<String>) = Default::default();
    // Girdi → kabul edildi mi; aynısı yeniden denenmez.
    let (mut seen, mut again) = (std::collections::HashMap::new(), 0);
    let mut every = every_row(ck, &mut params.iter(), 0).map(Vec::into_iter);
    let mut complete = false;
    loop {
        let args = if let Some(rows) = &mut every {
            let Some(args) = rows.next().filter(|_| start.elapsed() < 5 * TIME) else {
                complete = rows.len() == 0;
                break;
            };
            args
        } else {
            if kept == WANTED || tries == TRIES || start.elapsed() > TIME {
                break;
            }
            tries += 1;
            m.size = 1 + (tries as u64 / 40).min(9);
            m.sparse = m.r.one_in(3);
            m.ints.clear();
            m.texts.clear();
            let Some(args) = params.iter().map(|p| m.make(p, 0)).collect::<Option<Vec<G>>>() else { continue };
            args
        };
        // Az parametreli fonksiyonda aynı girdi tekrar tekrar sayılmasın.
        let text = t.call_text(&args);
        if let Some(ok) = seen.get(&text) {
            again += *ok as u32;
            continue;
        }
        let mut v = t.run(&args, STEPS);
        if matches!(&v, Verdict::Broken(w) if w.starts_with("çağrı bitmedi")) {
            // Yavaş ama biten çağrı on kat süreyle ayrılır.
            v = t.run(&args, 10 * STEPS);
        }
        seen.insert(text.clone(), matches!(v, Verdict::Kept));
        match v {
            Verdict::Kept => kept += 1,
            Verdict::Refused => refused += 1,
            Verdict::Limit(_) => {
                limits.push(text);
                // Büyük sayı hep süre sınırına dayanıyorsa bir kısmı yeter.
                m.big &= limits.len() < 6;
            }
            Verdict::Overflow(_) => overs.push(text),
            Verdict::Broken(why) => {
                let (args, why) = shrink(&mut t, args, why);
                return Report { ok: Some(false), text: format!("{}: {why}", t.call_text(&args)), notes: Vec::new() };
            }
        }
    }
    let mut notes = Vec::new();
    // Kabul edilenler yinelenip duruyorsa kabul edilecek başka girdi yoktur (`ister n >= 0 ve n <= 20`).
    if kept > 0 && kept < WANTED / 10 && refused > 20 * kept && again < 5 * kept && !complete {
        notes.push(format!("koşul dar: üretilen girdilerin {refused} tanesini 'ister' kabul etmedi"));
    }
    let least = |v: &[String]| v.iter().min_by_key(|s| s.chars().count()).cloned().unwrap_or_default();
    if !overs.is_empty() {
        notes.push(format!("{} girdide sayı sınırı aşıldı, program panikle durur; ör. {}", overs.len(), least(&overs)));
    }
    if !limits.is_empty() {
        notes.push(format!("{} girdide çağrı bitmeden kesildi (uzun döngü ya da derin özyineleme); ör. {}", limits.len(), least(&limits)));
    }
    if kept == 0 {
        let why = if limits.is_empty() && overs.is_empty() {
            "üretilen girdilerin hiçbiri 'ister' koşulunu sağlamadı"
        } else {
            "hiçbir çağrı sona ulaşmadı"
        };
        return Report { ok: None, text: format!("{}: denenmedi, {why}", c.name), notes };
    }
    let text = if complete && limits.is_empty() && overs.is_empty() {
        format!("{}: olası {kept} girdinin hepsi denendi", c.name)
    } else {
        format!("{}: {kept} girdide denendi", c.name)
    };
    Report { ok: Some(true), text, notes }
}

/// Hatayı veren girdiyi küçültür.
fn shrink(t: &mut Trial, mut args: Vec<G>, mut why: String) -> (Vec<G>, String) {
    let start = Instant::now();
    'again: loop {
        for i in 0..args.len() {
            for g in smaller(&args[i]) {
                if start.elapsed() > TIME {
                    return (args, why);
                }
                let mut next = args.clone();
                next[i] = g;
                if let Verdict::Broken(w) = t.run(&next, STEPS) {
                    (args, why) = (next, w);
                    continue 'again;
                }
            }
        }
        return (args, why);
    }
}
