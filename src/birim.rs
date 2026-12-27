//! Ölçü birimleri (öneri 032). Birim yalnız tiptedir: `Ty::Unit` değeri her yolda olağan ondalıktır.

use std::rc::Rc;
use std::sync::OnceLock;

use crate::agac::*;
use crate::denetci::{Checker, op_is_compare};
use crate::hata::{Diagnostic, Span, closest};
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

/// Birimlerin çarpımı: (`table` sırası, üs), sıralı, üs sıfır değil. Boş: birimsiz.
pub type Units = Rc<[(u16, i32)]>;

/// Temel büyüklükler: kütle, uzunluk, akım, sıcaklık, madde, ışık, zaman (yazım sırası).
type Dims = [i32; 7];

/// Temel birimler, `Dims` sırasında; `table`ın ilk yedi satırı.
const BASE: [&str; 7] = ["kg", "m", "A", "K", "mol", "cd", "sn"];

struct Unit {
    name: String,
    dims: Dims,
    /// SI karşılığı `n / d * π^pi`.
    n: u128,
    d: u128,
    pi: i32,
}

impl Unit {
    /// Katsayısı 1 olan türetilmiş birim temel birimlere açılır.
    fn opens(&self) -> bool {
        self.n == 1 && self.d == 1 && self.pi == 0 && !BASE.contains(&self.name.as_str())
    }
}

fn table() -> &'static [Unit] {
    static T: OnceLock<Vec<Unit>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t: Vec<Unit> = Vec::new();
        let mut add = |name: String, dims: Dims, n: u128, d: u128, pi: i32| {
            debug_assert!(t.iter().all(|u| u.name != name), "{name} iki kez");
            t.push(Unit { name, dims, n, d, pi });
        };
        for (i, n) in BASE.into_iter().enumerate() {
            let mut d = [0; 7];
            d[i] = 1;
            add(n.into(), d, 1, 1, 0);
        }
        const LEN: Dims = [0, 1, 0, 0, 0, 0, 0];
        const VOL: Dims = [0, 3, 0, 0, 0, 0, 0];
        const MASS: Dims = [1, 0, 0, 0, 0, 0, 0];
        const TIME: Dims = [0, 0, 0, 0, 0, 0, 1];
        const PRESS: Dims = [1, -1, 0, 0, 0, 0, -2];
        const ENERGY: Dims = [1, 2, 0, 0, 0, 0, -2];
        let derived: [(&str, Dims); 11] = [
            ("N", [1, 1, 0, 0, 0, 0, -2]),
            ("Pa", PRESS),
            ("J", ENERGY),
            ("W", [1, 2, 0, 0, 0, 0, -3]),
            ("C", [0, 0, 1, 0, 0, 0, 1]),
            ("V", [1, 2, -1, 0, 0, 0, -3]),
            ("ohm", [1, 2, -2, 0, 0, 0, -3]),
            ("F", [-1, -2, 2, 0, 0, 0, 4]),
            ("Wb", [1, 2, -1, 0, 0, 0, -2]),
            ("T", [1, 0, -1, 0, 0, 0, -2]),
            ("H", [1, 2, -2, 0, 0, 0, -2]),
        ];
        for (n, d) in derived {
            add(n.into(), d, 1, 1, 0);
        }
        add("Hz".into(), [0, 0, 0, 0, 0, 0, -1], 1, 1, 0);
        add("radyan".into(), [0; 7], 1, 1, 0);
        add("derece".into(), [0; 7], 1, 180, 1);
        let k = 1000u128;
        let small = [("m", k), ("µ", k * k), ("n", k * k * k), ("p", k * k * k * k)];
        let big = [("k", k), ("M", k * k), ("G", k * k * k), ("T", k * k * k * k)];
        for (p, x) in small {
            for (n, d) in [("m", LEN), ("sn", TIME), ("A", [0, 0, 1, 0, 0, 0, 0]), ("mol", [0, 0, 0, 0, 1, 0, 0])] {
                add(format!("{p}{n}"), d, 1, x, 0);
            }
            // Gramın kendisi kilogramın binde biridir.
            add(format!("{p}g"), MASS, 1, x * k, 0);
            add(format!("{p}L"), VOL, 1, x * k, 0);
            for (n, d) in derived {
                add(format!("{p}{n}"), d, 1, x, 0);
            }
        }
        for (p, x) in big {
            for (n, d) in derived {
                add(format!("{p}{n}"), d, x, 1, 0);
            }
            add(format!("{p}Hz"), [0, 0, 0, 0, 0, 0, -1], x, 1, 0);
            add(format!("{p}eV"), ENERGY, 1_602_176_634 * x, 10u128.pow(28), 0);
        }
        add("km".into(), LEN, k, 1, 0);
        add("dm".into(), LEN, 1, 10, 0);
        add("cm".into(), LEN, 1, 100, 0);
        add("inç".into(), LEN, 254, 10_000, 0);
        add("g".into(), MASS, 1, k, 0);
        add("ton".into(), MASS, k, 1, 0);
        add("L".into(), VOL, 1, k, 0);
        add("dL".into(), VOL, 1, 10 * k, 0);
        add("cL".into(), VOL, 1, 100 * k, 0);
        add("dk".into(), TIME, 60, 1, 0);
        add("saat".into(), TIME, 3600, 1, 0);
        add("gün".into(), TIME, 86_400, 1, 0);
        add("bar".into(), PRESS, 100_000, 1, 0);
        add("mbar".into(), PRESS, 100, 1, 0);
        add("atm".into(), PRESS, 101_325, 1, 0);
        add("eV".into(), ENERGY, 1_602_176_634, 10u128.pow(28), 0);
        t
    })
}

/// Büyüklüğün Türkçe adı (yalnız ileti için).
fn quantity(d: &Dims) -> Option<&'static str> {
    Some(match d {
        [0, 0, 0, 0, 0, 0, 0] => "birimsiz sayı",
        [0, 1, 0, 0, 0, 0, 0] => "uzunluk",
        [0, 2, 0, 0, 0, 0, 0] => "alan",
        [0, 3, 0, 0, 0, 0, 0] => "hacim",
        [1, 0, 0, 0, 0, 0, 0] => "kütle",
        [0, 0, 0, 0, 0, 0, 1] => "süre",
        [0, 1, 0, 0, 0, 0, -1] => "hız",
        [0, 1, 0, 0, 0, 0, -2] => "ivme",
        [1, 1, 0, 0, 0, 0, -2] => "kuvvet",
        [1, 1, 0, 0, 0, 0, -1] => "momentum",
        [1, 2, 0, 0, 0, 0, -2] => "enerji",
        [1, 2, 0, 0, 0, 0, -3] => "güç",
        [1, -1, 0, 0, 0, 0, -2] => "basınç",
        [1, -3, 0, 0, 0, 0, 0] => "yoğunluk",
        [0, 0, 0, 0, 0, 0, -1] => "sıklık",
        [0, 0, 0, 1, 0, 0, 0] => "sıcaklık",
        [0, 0, 1, 0, 0, 0, 0] => "elektrik akımı",
        [0, 0, 1, 0, 0, 0, 1] => "elektrik yükü",
        [1, 2, -1, 0, 0, 0, -3] => "gerilim",
        [1, 2, -2, 0, 0, 0, -3] => "direnç",
        _ => return None,
    })
}

fn dims(u: &[(u16, i32)]) -> Dims {
    let mut d = [0; 7];
    for (i, e) in u {
        table()[*i as usize].dims.iter().zip(&mut d).for_each(|(x, y)| *y += x * e);
    }
    d
}

fn combine(a: &[(u16, i32)], b: &[(u16, i32)], sign: i32) -> Units {
    let mut v = a.to_vec();
    for (i, e) in b {
        match v.iter_mut().find(|x| x.0 == *i) {
            Some(x) => x.1 += sign * e,
            None => v.push((*i, sign * e)),
        }
    }
    v.retain(|x| x.1 != 0);
    v.sort();
    v.into()
}

/// Yazıldığı gibi okunabilen ad: `km/saat`, `kg*m/sn2`; temel birimlerden kurulu tanınan bileşik kendi adıyla (`N`).
pub fn name(u: &[(u16, i32)]) -> String {
    if u.iter().all(|x| x.0 < 7) {
        let d = dims(u);
        if let Some(x) = table().iter().find(|x| x.opens() && x.dims == d && x.name != "Hz") {
            return x.name.clone();
        }
    }
    let part = |(i, e): &(u16, i32)| {
        let n = &table()[*i as usize].name;
        if e.abs() == 1 { n.clone() } else { format!("{n}{}", e.abs()) }
    };
    let up: Vec<String> = u.iter().filter(|x| x.1 > 0).map(part).collect();
    let mut s = if up.is_empty() { "1".into() } else { up.join("*") };
    for x in u.iter().filter(|x| x.1 < 0) {
        s.push('/');
        s += &part(x);
    }
    s
}

/// `a` biriminden `b` birimine çarpan `n / d * 10^e * π^pi`; 128 bite sığmazsa `None`.
fn ratio(a: &[(u16, i32)], b: &[(u16, i32)]) -> Option<(u128, u128, i32, i32)> {
    fn gcd(a: u128, b: u128) -> u128 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    let (mut n, mut d, mut ten, mut pi) = (1u128, 1u128, 0, 0);
    // Onun kuvvetleri ayrı tutulur: ön eklerin çoğu yalnız odur.
    let tens = |mut x: u128, at: &mut i32, sign: i32| {
        while x % 10 == 0 {
            x /= 10;
            *at += sign;
        }
        x
    };
    for (i, e) in combine(a, b, -1).iter() {
        let u = &table()[*i as usize];
        pi += u.pi * e;
        for _ in 0..e.abs() {
            let (x, y) = if *e > 0 { (u.n, u.d) } else { (u.d, u.n) };
            let (x, y) = (tens(x, &mut ten, 1), tens(y, &mut ten, -1));
            let (g, h) = (gcd(n, y), gcd(x, d));
            n = tens((n / g).checked_mul(x / h)?, &mut ten, 1);
            d = tens((d / h).checked_mul(y / g)?, &mut ten, -1);
        }
    }
    Some((n, d, ten, pi))
}

/// `n / d * 10^e`ye en yakın ondalık.
fn quotient(n: u128, d: u128, e: i32) -> f64 {
    let (mut s, mut r) = ((n / d).to_string(), n % d);
    s.push('.');
    for _ in 0..60 {
        // Sıradaki basamak `10 * r / d`; `10 * r` 128 bite sığmayabilir, kalan on kez toplanır.
        let (mut digit, mut m) = (b'0', 0);
        for _ in 0..10 {
            (digit, m) = if m >= d - r { (digit + 1, m - (d - r)) } else { (digit, m + r) };
        }
        s.push(digit as char);
        r = m;
    }
    // Atılan kuyruk tam orta noktayı bozmasın.
    s.push(if r > 0 { '1' } else { '0' });
    format!("{s}e{e}").parse().unwrap()
}

/// Çarpma ve bölmeyle çevrim: `x * .0 / .1`. Tek yuvarlama yeterse tek işlem.
fn steps(n: u128, d: u128, ten: i32, pi: i32) -> (f64, f64) {
    // İkisi de ondalıkta aynen varsa (1000 / 3600) bölmek, yuvarlanmış çarpandan doğrudur.
    let exact = |x: u128, e: i32| {
        let x = x.checked_mul(10u128.checked_pow(e.max(0) as u32)?)?;
        ((x as f64) as u128 == x && x >> 127 == 0).then_some(x as f64)
    };
    if pi == 0
        && let (Some(a), Some(b)) = (exact(n, ten), exact(d, -ten))
    {
        return (a, b);
    }
    // π'nin ilk 25 basamağı; karesi 128 bite sığmaz, orada yuvarlanmışı yeter.
    const PI: u128 = 3_141_592_653_589_793_238_462_643;
    let c = match pi {
        1 => n.checked_mul(PI).map(|n| quotient(n, d, ten - 24)),
        -1 => d.checked_mul(PI).map(|d| quotient(n, d, ten + 24)),
        _ => None,
    };
    (c.unwrap_or_else(|| quotient(n, d, ten) * std::f64::consts::PI.powi(pi)), 1.0)
}

/// Sık karıştırılan yazımlar.
fn hint(n: &str) -> Option<&'static str> {
    Some(match n {
        "s" => "saniye 'sn', saat 'saat' yazılır: m/sn, km/saat",
        "sa" | "h" => "saat: 'saat'",
        "min" | "dak" | "dakika" => "dakika: 'dk'",
        "saniye" => "saniye: 'sn'",
        "ms" => "milisaniye: 'msn'",
        "metre" => "metre: 'm'",
        "l" | "lt" | "Lt" | "litre" => "litre: 'L'",
        "gr" | "gram" => "gram: 'g'",
        "Kg" | "KG" | "kilo" => "kilogram: 'kg'",
        "Ω" | "Ohm" => "ohm: 'ohm'",
        "rad" => "radyan: 'radyan'",
        "deg" | "°" => "derece: 'derece'",
        "in" | "inch" => "inç: 'inç'",
        "lira" | "try" | "₺" => "lira TL yazılır: 12.50<TL>",
        "kuruş" | "kr" => "kuruş liranın yüzde biridir: 0.05<TL>; değişkende n * 0.01<TL>",
        "usd" | "eur" | "dolar" | "avro" | "euro" => "para tipi yalnız TL; başka para birimi sayıyla tutulur",
        "rpm" => "dakikadaki dönüş: 1/dk",
        "°C" | "santigrat" => "sıcaklık kelvindir: (20.0 + 273.15) * 1<K>",
        _ => return None,
    })
}

fn number(t: &Ty) -> bool {
    t.is_integer() || *t == Ty::Float
}

/// Birimi tipten siler; dizi ve `T?` içindeki de.
fn plain(t: &Ty) -> Ty {
    match t {
        Ty::Unit(_) => Ty::Float,
        Ty::Array(x, n) => Ty::Array(Rc::new(plain(x)), *n),
        Ty::Optional(x) => Ty::optional(plain(x)),
        t => t.clone(),
    }
}

fn dress(t: &Ty, u: &Units) -> Ty {
    match t {
        Ty::Float => unit_ty(u.clone()),
        Ty::Array(x, n) => Ty::Array(Rc::new(dress(x, u)), *n),
        Ty::Optional(x) => Ty::optional(dress(x, u)),
        t => t.clone(),
    }
}

fn unit_ty(u: Units) -> Ty {
    if u.is_empty() { Ty::Float } else { Ty::Unit(u) }
}

/// Değer aynıdır, yalnız tipteki birim değişir.
pub(crate) fn strip(e: E) -> E {
    E { ty: plain(&e.ty), ..e }
}

fn tag(e: E, u: &Units) -> E {
    E { ty: dress(&e.ty, u), ..e }
}

impl Checker {
    /// Yazılmış birimi (`km/saat`, `m/sn2`) çözer.
    pub(crate) fn units(&mut self, u: &UnitExpr) -> Option<Units> {
        let mut all: Units = Rc::new([]);
        for (n, sign) in &u.parts {
            // Mikro: klavyedeki im (U+00B5) ile Yunan harfi (U+03BC) aynıdır.
            let text = n.text.replace('μ', "µ");
            let find = |x: &str| table().iter().position(|u| u.name == x);
            let split = text.len() - 1;
            let hit = find(&text).map(|i| (i, 1)).or_else(|| {
                let e = text.as_bytes()[split].wrapping_sub(b'0');
                (2..=9).contains(&e).then(|| find(&text[..split]).map(|i| (i, e as i32))).flatten()
            });
            let Some((i, e)) = hit else {
                let base = text.trim_end_matches(|c: char| c.is_ascii_digit());
                let mut d = Diagnostic::error("T133", format!("'{text}' adında bir birim yok"), n.span);
                if let Some(h) = hint(base).or_else(|| hint(&base.to_lowercase())) {
                    d = d.suggest(h);
                } else if let Some(c) = closest(base, table().iter().map(|u| u.name.as_str())).filter(|_| base.chars().count() > 3) {
                    d = d.suggest(format!("'{c}' mi demek istediniz?"));
                } else {
                    d = d.note("üs, birimin ardına yazılan rakamdır: m2, sn2");
                }
                self.err(d);
                return None;
            };
            let x = &table()[i];
            let one: Vec<(u16, i32)> = if x.opens() {
                x.dims.iter().enumerate().filter(|x| *x.1 != 0).map(|(i, e)| (i as u16, *e)).collect()
            } else {
                vec![(i as u16, 1)]
            };
            all = combine(&all, &one, sign * e);
        }
        Some(all)
    }

    /// `ondalık<km/saat>`
    pub(crate) fn unit_type(&mut self, u: &UnitExpr) -> Ty {
        if crate::para::is_tl(u) != Some(false) {
            self.no_money_unit(u.span);
            return Ty::Unknown;
        }
        self.units(u).map_or(Ty::Unknown, unit_ty)
    }

    /// `5<m>`
    pub(crate) fn quantity(&mut self, x: &Expr, u: &UnitExpr, sp: Span) -> E {
        match crate::para::is_tl(u) {
            Some(true) => return self.money(x, sp),
            None => {
                self.no_money_unit(u.span);
                return Self::mk(EK::Nil, Ty::Unknown, sp);
            }
            _ => {}
        }
        let v = self.expr(x, Some(&Ty::Float));
        let v = self.coerce(v, &Ty::Float, x.span);
        match self.units(u) {
            Some(u) => tag(E { span: sp, ..v }, &u),
            None => Self::mk(EK::Nil, Ty::Unknown, sp),
        }
    }

    /// Hangi işlemin neden olmadığını büyüklük adıyla söyler.
    fn unit_clash(&mut self, what: &str, a: &Ty, b: &Ty, sp: Span) {
        let (ta, tb) = (self.tn(a), self.tn(b));
        let d = Diagnostic::error("T134", format!("{what} aynı birimi ister: '{ta}' ve '{tb}'"), sp);
        // Birimsiz taraf hangisiyse öneri onadır.
        let d = if number(b) { self.unit_advice(b, a, d) } else { self.unit_advice(a, b, d) };
        self.err(d);
    }

    /// `from` tipindeki değer `to` olmalıyken ne yapılacağı.
    pub(crate) fn unit_advice(&self, from: &Ty, to: &Ty, d: Diagnostic) -> Diagnostic {
        let of = |t: &Ty| if let Ty::Unit(u) = t { Some(dims(u)) } else { None };
        match (from, to) {
            (Ty::Unit(_), Ty::Unit(_)) => {
                let (x, y) = (of(from).unwrap(), of(to).unwrap());
                let Ty::Unit(t) = to else { unreachable!() };
                if x == y {
                    return d.suggest(format!("önce çevirin: x.çevir<{}>()", name(t)));
                }
                match (quantity(&x), quantity(&y)) {
                    (Some(p), Some(q)) => d.note(format!("{p} ile {q} ayrı büyüklüklerdir")),
                    _ => d.note("ayrı büyüklükler birbirine çevrilemez"),
                }
            }
            (t, Ty::Unit(u)) if number(t) => d.suggest(format!("sayıya birimini verin: 5<{0}>, değişkende x * 1<{0}>", name(u))),
            (Ty::Unit(u), t) if number(t) => {
                if name(u) == "derece" {
                    return d.suggest("açı radyan olmalı: x.çevir<radyan>()");
                }
                d.suggest(format!("birimden ayırın: x / 1<{}>", name(u)))
            }
            _ => d,
        }
    }

    /// En az bir işleneni birimli hesap ya da karşılaştırma; işlenenlerden biri sayı değilse geri verir.
    pub(crate) fn unit_binary(&mut self, op: BinOp, l: E, r: E, sp: Span) -> Result<E, (E, E)> {
        let of = |t: &Ty| match t {
            Ty::Unit(u) => Some(u.clone()),
            t if number(t) => Some(Rc::new([]) as Units),
            _ => None,
        };
        let (Some(a), Some(b)) = (of(&l.ty), of(&r.ty)) else { return Err((l, r)) };
        let u = match op {
            BinOp::Mul => combine(&a, &b, 1),
            BinOp::Div => combine(&a, &b, -1),
            BinOp::Add | BinOp::Sub | BinOp::Mod | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne => {
                if a != b {
                    self.unit_clash(&format!("'{}'", op.symbol()), &l.ty, &r.ty, sp);
                    let t = if op_is_compare(op) { Ty::Bool } else { Ty::Unknown };
                    return Ok(Self::mk(EK::Nil, t, sp));
                }
                a
            }
            _ => return Err((l, r)),
        };
        let e = self.binary_typed(op, strip(l), strip(r), sp);
        Ok(tag(e, &u))
    }

    pub(crate) fn unit_neg(e: E, sp: Span) -> E {
        let Ty::Unit(u) = e.ty.clone() else { unreachable!("iç hata: birimsiz değer") };
        tag(Self::mk(EK::Unary(IrUn::NegFloat, Box::new(strip(e))), Ty::Float, sp), &u)
    }

    /// `x.çevir<km/saat>()`
    pub(crate) fn convert(&mut self, obj: &Expr, u: &UnitExpr, args: &[Arg], sp: Span) -> E {
        let mut o = self.expr(obj, None);
        self.check_args("çevir", &[], &[], args, sp);
        if crate::para::is_tl(u) != Some(false) {
            self.err(Diagnostic::error("T134", "'çevir' paraya çevirmez", sp).suggest("en yakın kuruş: 1<TL>.çarp(x)"));
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        let (from, to) = match (&o.ty, self.units(u)) {
            (Ty::Unit(a), Some(b)) => (a.clone(), b),
            // Radyan birimsiz sayıdır: `x.çevir<derece>()`.
            (t, Some(b)) if number(t) && dims(&b) == [0; 7] => (Rc::new([]) as Units, b),
            (Ty::Unknown, _) | (_, None) => return Self::mk(EK::Nil, Ty::Unknown, sp),
            (t, Some(b)) => {
                let tn = self.tn(t);
                let mut d = Diagnostic::error("T134", format!("'çevir' birimli sayı ister, '{tn}' bulundu"), obj.span);
                if number(t) && !b.is_empty() {
                    d = d.suggest(format!("önce birimini verin: x * 1<{}>", name(&b)));
                }
                self.err(d);
                return Self::mk(EK::Nil, Ty::Unknown, sp);
            }
        };
        if dims(&from) != dims(&to) {
            let (a, b) = (name(&from), name(&to));
            let d = Diagnostic::error("T134", format!("'{a}' birimi '{b}' birimine çevrilemez"), sp);
            let d = match (quantity(&dims(&from)), quantity(&dims(&to))) {
                (Some(p), Some(q)) => d.note(format!("{p} ile {q} ayrı büyüklüklerdir")),
                _ => d.note("ayrı büyüklükler birbirine çevrilemez"),
            };
            self.err(d);
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        let Some((n, d, ten, pi)) = ratio(&from, &to) else {
            self.err(Diagnostic::error("T134", "bu çevrimin çarpanı çok büyük", sp).suggest("iki adımda çevirin"));
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        };
        if o.ty.is_integer() {
            o = self.coerce(o, &Ty::Float, obj.span);
        }
        let (mul, div) = steps(n, d, ten, pi);
        let step = |k: IrBin, a: E, b: f64| {
            if b == 1.0 {
                return a;
            }
            let b = Self::mk(EK::Float(b), Ty::Float, sp);
            Self::mk(EK::Bin(k, Box::new(a), Box::new(b)), Ty::Float, sp)
        };
        let e = step(IrBin::DivFloat, step(IrBin::MulFloat, strip(o), mul), div);
        tag(E { span: sp, ..e }, &to)
    }

    /// Birimli sayının ya da birimli sayı dizisinin yöntemi; olağan yolda kalan için değeri geri verir.
    pub(crate) fn unit_method(&mut self, o: E, mname: &Name, args: &[Arg], sp: Span) -> Result<E, E> {
        let m = mname.text.as_str();
        if let Ty::Array(x, _) = &o.ty {
            let Ty::Unit(u) = &**x else { return Err(o) };
            // `sırala(f)` öğeyi geri çağrıya verir: olağan yol.
            if !(matches!(m, "toplam" | "ortalama" | "enBüyük" | "enKüçük") || m == "sırala" && args.is_empty()) {
                return Err(o);
            }
            let u = u.clone();
            let e = self.method_call_on(strip(o), mname, args, sp);
            return Ok(tag(e, &u));
        }
        let Ty::Unit(u) = o.ty.clone() else { return Err(o) };
        match m {
            "metin" | "kopya" => Err(o),
            "yakınMı" => Ok(self.is_near(o, args, sp)),
            "mutlak" => {
                let e = self.method_call_on(strip(o), mname, args, sp);
                Ok(tag(e, &u))
            }
            "biçimle" | "yerelBiçim" => {
                let e = self.method_call_on(strip(o), mname, args, sp);
                let unit = Self::mk(EK::Str(Rc::from(format!(" {}", name(&u)))), Ty::Str, sp);
                Ok(Self::mk(EK::Interp(vec![e, unit]), Ty::Str, sp))
            }
            _ => {
                let tn = self.tn(&o.ty);
                let d = Diagnostic::error("T067", format!("'{tn}' tipinin '{m}' yöntemi yok"), mname.span);
                let d = if m == "çevir" {
                    d.suggest("hedef birimi yazın: x.çevir<m>()")
                } else if crate::kutuphane::imzalar::method(&Ty::Float, m).is_some() {
                    d.note("sonuç hangi birimin sayısı olduğunu yitirirdi")
                        .suggest(format!("önce birimden ayırın: (x / 1<{}>).{m}()", name(&u)))
                } else {
                    d.note("yöntemleri: çevir<birim>(), mutlak(), yakınMı(y), metin(), biçimle(basamak), yerelBiçim(basamak)")
                };
                self.err(d);
                Ok(Self::mk(EK::Nil, Ty::Unknown, sp))
            }
        }
    }

    /// Birimli argüman alan yerleşik fonksiyon: `karekök(x)`; `enBüyük(a, b)` çağıranda iki değerle gelir.
    pub(crate) fn unit_root(&mut self, x: E, sp: Span) -> E {
        let Ty::Unit(u) = x.ty.clone() else { unreachable!("iç hata: birimsiz değer") };
        if u.iter().any(|x| x.1 % 2 != 0) {
            self.err(
                Diagnostic::error("T134", format!("'{}' biriminin karekökü yok", name(&u)), x.span)
                    .note("kök alınınca üsler yarılanır; her üs çift olmalı (m2 → m)"),
            );
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        let half: Units = u.iter().map(|x| (x.0, x.1 / 2)).collect();
        tag(Self::mk(EK::Native(Native::Karekok as u16, vec![strip(x)]), Ty::Float, sp), &half)
    }

    pub(crate) fn unit_extreme(&mut self, fname: &str, a: E, b: E, sp: Span) -> E {
        if a.ty != b.ty {
            self.unit_clash(&format!("'{fname}'"), &a.ty, &b.ty, sp);
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        let Ty::Unit(u) = a.ty.clone() else { unreachable!("iç hata: birimsiz değer") };
        let n = if fname == "enBüyük" { Native::EnBuyukOnd } else { Native::EnKucukOnd };
        tag(Self::mk(EK::Native(n as u16, vec![strip(a), strip(b)]), Ty::Float, sp), &u)
    }
}
