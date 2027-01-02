//! Dar sayı kuralı (öneri 009, 4.2–4.4): aritmetik değerle (`tam`da ya da `doğal64`te), bit işlemleri genişlikle çalışır.
//!
//! Denetçi önce işlem ağacını ham kurar (düğümler geçici olarak `tam`); ağaç bitince `settle` hedefi de bilerek hesap tipini,
//! bit işlemlerinin genişliğini seçer. Dar tip ve bit işlemi içermeyen ağaca dokunulmaz: eski programların kodu aynı kalır.
//! Kuralın modeli ve hakemi: `sinav/deney/sayi_modeli.py` (`coz` ve `koy` aynı ayrımı yapar).

use crate::agac::BinOp;
use crate::denetci::Checker;
use crate::hata::{Diagnostic, Span};
use crate::tip::*;

const U64: Ty = Ty::Num(Num::U64);
type Res<T> = Result<T, Box<Diagnostic>>;

/// Ağacın düğümü; `Leaf` tipi belli değerdir (yer, çağrı, yazılı sayı).
#[derive(Clone, Copy, PartialEq)]
enum Node {
    Leaf,
    Neg,
    Inv,
    Arith,
    Shl,
    Shr,
    Bits,
}

fn node(e: &E) -> Node {
    use IrBin::*;
    match &e.kind {
        EK::Unary(IrUn::NegInt, _) => Node::Neg,
        EK::Unary(IrUn::Inv, _) => Node::Inv,
        EK::Bin(AddInt | SubInt | MulInt | DivInt | ModInt | AddU | SubU | MulU | DivU | ModU, ..) => Node::Arith,
        EK::Bin(Shl | ShlU, ..) => Node::Shl,
        EK::Bin(Shr | ShrU, ..) => Node::Shr,
        EK::Bin(BitAnd | BitOr | BitXor, ..) => Node::Bits,
        _ => Node::Leaf,
    }
}

fn kids(e: &E) -> Vec<&E> {
    match &e.kind {
        EK::Unary(_, x) => vec![x],
        EK::Bin(_, a, b) => vec![a, b],
        _ => vec![],
    }
}

/// Yazılı sayı: tipi yok, konduğu yere uyar.
fn literal(e: &E) -> Option<i64> {
    match e.kind {
        EK::Int(n) if e.ty == Ty::Int => Some(n),
        _ => None,
    }
}

/// Yalnız yazılı sayılardan mı kurulu?
fn plain(e: &E) -> bool {
    if node(e) == Node::Leaf { literal(e).is_some() } else { kids(e).into_iter().all(plain) }
}

fn has_inv(e: &E) -> bool {
    node(e) == Node::Inv || node(e) != Node::Leaf && kids(e).into_iter().any(has_inv)
}

/// Dar tip ya da bit işlemi var mı?
fn uses(e: &E) -> bool {
    match node(e) {
        Node::Leaf => matches!(e.ty, Ty::Num(_)),
        Node::Neg | Node::Arith => kids(e).into_iter().any(uses),
        _ => true,
    }
}

/// Tipi belirleyen yapraklar (yazılı sayılar dışında): kaydırma sayısı tip kuralına girmez.
fn leaves<'e>(e: &'e E, out: &mut Vec<&'e E>) {
    match (node(e), kids(e)) {
        (Node::Leaf, _) if literal(e).is_none() => out.push(e),
        (Node::Leaf, _) => {}
        (Node::Arith | Node::Bits, ks) => ks.into_iter().for_each(|x| leaves(x, out)),
        (_, ks) => leaves(ks[0], out),
    }
}

fn all_leaves(e: &E, f: impl Fn(&E) -> bool) -> bool {
    let mut v = Vec::new();
    leaves(e, &mut v);
    v.into_iter().all(f)
}

/// `~` yüzünden daha geniş tipte başka değer verirdi. 1: fark yalnız üst bitlerde, `~`siz yanla `&` giderir;
/// 2: `>>` üst bitleri aşağı indirdi, giderilemez.
fn short(e: &E) -> u8 {
    let ks = kids(e);
    match (node(e), &e.kind) {
        (Node::Inv, _) if int_range(&e.ty).is_some_and(|r| r.0 == 0) => short(ks[0]).max(1),
        (Node::Shr, _) if short(ks[0]) > 0 => 2,
        (Node::Bits, EK::Bin(op, ..)) => {
            let (a, b) = (short(ks[0]), short(ks[1]));
            if *op == IrBin::BitAnd && a.max(b) < 2 { a.min(b) } else { a.max(b) }
        }
        _ => 0,
    }
}

/// İki tam sayı tipini de kayıpsız alan en dar tip (`doğal64` ile işaretli tipin ortağı yok).
pub fn join_int(a: &Ty, b: &Ty) -> Option<Ty> {
    let all = [Num::I8, Num::U8, Num::I16, Num::U16, Num::I32, Num::U32].map(Ty::Num);
    all.into_iter().chain([Ty::Int, U64]).find(|t| int_fits(a, t) && int_fits(b, t))
}

fn target(want: Option<&Ty>) -> Option<Ty> {
    match want? {
        Ty::Optional(t) => target(Some(t)),
        t if t.is_integer() => Some(t.clone()),
        _ => None,
    }
}

fn mk(kind: EK, ty: Ty, span: Span) -> E {
    E { kind, ty, span }
}

fn bin(op: IrBin, a: E, b: E, ty: Ty, span: Span) -> E {
    mk(EK::Bin(op, Box::new(a), Box::new(b)), ty, span)
}

/// Yazılı sayıları tutan i128'e sığmayacak kadar büyük ara sonuç bir hatadır.
fn small(v: Option<i128>, sp: Span) -> Res<i128> {
    v.filter(|v| v.unsigned_abs() < 1 << 100).ok_or_else(|| Box::new(Diagnostic::error("T112", "sabit ifadenin sonucu çok büyük", sp)))
}

impl Checker {
    fn int_name(&self, t: &Ty) -> &'static str {
        if let Ty::Num(n) = t { n.name() } else { "tam" }
    }

    fn too_big(&self, v: i128, t: &Ty, sp: Span) -> Box<Diagnostic> {
        let ((lo, hi), n) = (int_range(t).unwrap(), self.int_name(t));
        Box::new(Diagnostic::error("T112", format!("{v}, '{n}' tipine sığmıyor"), sp).label(format!("'{n}' {lo} ile {hi} arasındadır")))
    }

    fn no_width(&self, sp: Span) -> Box<Diagnostic> {
        Box::new(
            Diagnostic::error("T113", "genişlik belli değil", sp)
                .label("sonuç kaç bitlik sayıyla çalışıldığına bağlı")
                .note("dar sayılarla hesap 'tam'da yapılır; '~' ve 'sarmalı…' ise genişlik ister")
                .suggest("tipi yazın: ~(a + b).doğal16() ya da a.sarmalıTopla(b); sabitte sayının kendisini: 0xFF"),
        )
    }

    fn no_widen(&self, from: &Ty, to: &Ty, sp: Span) -> Box<Diagnostic> {
        let (a, b) = (self.int_name(from), self.int_name(to));
        Box::new(
            Diagnostic::error("T113", format!("'~' sonucu kendiliğinden '{b}' olmaz"), sp)
                .label(format!("'{a}' genişliğinde çevrildi"))
                .note("eklenen üst bitlerin 0 mı 1 mi olacağı belli değil")
                .suggest(format!("önce genişletin: ~x.{b}()")),
        )
    }

    fn no_mix(&self, from: &Ty, to: &Ty, sp: Span) -> Box<Diagnostic> {
        let (a, b) = (self.int_name(from), self.int_name(to));
        Box::new(
            Diagnostic::error("T114", format!("'{a}' ile '{b}' birlikte hesaplanamaz"), sp)
                .note("'doğal64' 'tam'a sığmaz, 'doğal64' de eksi olamaz")
                .suggest("birini açıkça çevirin: x.doğal64() ya da x.tam() (sığmazsa panik)"),
        )
    }

    /// Tipi yazılmamış, değeri belli `sabit` yazılı sayı gibidir.
    pub(crate) fn known_const(&self, e: &E) -> Option<i64> {
        match &e.kind {
            EK::Global(g) => self.global_lits.get(g).copied(),
            EK::Local(l) => self.local_lit(*l),
            _ => None,
        }
        .filter(|_| e.ty == Ty::Int)
    }

    fn open_consts(&self, e: &mut E) {
        if node(e) == Node::Leaf {
            if let Some(n) = self.known_const(e) {
                e.kind = EK::Int(n);
            }
            return;
        }
        match &mut e.kind {
            EK::Unary(_, x) => self.open_consts(x),
            EK::Bin(_, a, b) => {
                self.open_consts(a);
                self.open_consts(b);
            }
            _ => {}
        }
    }

    /// Yalnız yazılı sayılardan kurulu ifadenin değeri (sınırsız hesap).
    fn const_value(&self, e: &E, width: Option<&Ty>) -> Res<i128> {
        let sp = e.span;
        let at = |e: &E| self.const_value(e, width);
        let ks = kids(e);
        let v = match (node(e), &e.kind) {
            (Node::Leaf, _) => Some(literal(e).unwrap() as i128),
            (Node::Neg, _) => Some(-self.const_value(ks[0], None)?),
            (Node::Inv, _) => {
                let Some(t) = width else { return Err(self.no_width(sp)) };
                let (v, (lo, hi)) = (at(ks[0])?, int_range(t).unwrap());
                if v < lo || v > hi {
                    return Err(self.too_big(v, t, ks[0].span));
                }
                Some(if lo == 0 { hi - v } else { -1 - v })
            }
            (n, EK::Bin(op, a, b)) => {
                if n != Node::Bits && has_inv(e) {
                    return Err(self.no_width(sp));
                }
                let (x, y) = (at(a)?, at(b)?);
                match n {
                    Node::Shl | Node::Shr if y < 0 => {
                        return Err(Box::new(Diagnostic::error("T112", format!("kaydırma sayısı eksi olamaz: {y}"), b.span)));
                    }
                    Node::Shl if x == 0 => Some(0),
                    Node::Shl => x.checked_mul(1i128.checked_shl(y.min(126) as u32).unwrap_or(0)),
                    Node::Shr => Some(x >> y.min(126)),
                    Node::Arith if y == 0 && matches!(op, IrBin::DivInt | IrBin::ModInt) => {
                        return Err(Box::new(Diagnostic::error("T112", "sıfıra bölme", sp)));
                    }
                    _ => match op {
                        IrBin::AddInt => x.checked_add(y),
                        IrBin::SubInt => x.checked_sub(y),
                        IrBin::MulInt => x.checked_mul(y),
                        IrBin::DivInt => Some(x.div_euclid(y) - (y < 0 && x.rem_euclid(y) != 0) as i128),
                        IrBin::ModInt => Some(x - y * (x.div_euclid(y) - (y < 0 && x.rem_euclid(y) != 0) as i128)),
                        IrBin::BitAnd => Some(x & y),
                        IrBin::BitOr => Some(x | y),
                        _ => Some(x ^ y),
                    },
                }
            }
            _ => unreachable!("iç hata: sabit ifade düğümü"),
        };
        small(v, sp)
    }

    /// Genişliğe bağlı işlem (`~`, `sarmalı…`) dar sayılardan hesaplanmış `tam` üzerinde yazılamaz.
    fn need_width(&self, e: &E) -> Res<()> {
        // `doğal64` varsa bütün hesap onda yapılır: genişlik belli.
        if plain(e) || !all_leaves(e, |x| x.ty != U64) {
            return Ok(());
        }
        let ks = kids(e);
        match node(e) {
            Node::Arith | Node::Neg | Node::Shl if all_leaves(e, |x| x.ty != Ty::Int && x.ty != U64) => Err(self.no_width(e.span)),
            Node::Bits => ks.into_iter().try_for_each(|x| self.need_width(x)),
            Node::Shr => self.need_width(ks[0]),
            _ => Ok(()),
        }
    }

    fn pass(&self, e: &E, to: &Ty) -> Res<()> {
        if !int_fits(&e.ty, to) {
            return Err(self.no_mix(&e.ty, to, e.span));
        }
        if short(e) > 0 && e.ty != *to {
            return Err(self.no_widen(&e.ty, to, e.span));
        }
        Ok(())
    }

    /// Hesabın bir yanı.
    fn side(&self, e: E, calc: &Ty) -> Res<E> {
        if plain(&e) {
            if has_inv(&e) {
                return Err(self.no_width(e.span));
            }
            return self.solve(e, Some(calc));
        }
        let x = self.solve(e, Some(calc).filter(|t| **t == U64))?;
        self.pass(&x, calc)?;
        Ok(x)
    }

    /// Hesap tipini ve genişlikleri bütün ağaca bakarak seçer.
    fn solve(&self, e: E, want: Option<&Ty>) -> Res<E> {
        let sp = e.span;
        if plain(&e) {
            let (v, t) = (self.const_value(&e, want)?, want.cloned().unwrap_or(Ty::Int));
            let (lo, hi) = int_range(&t).unwrap();
            if v < lo || v > hi {
                return Err(self.too_big(v, &t, sp));
            }
            if has_inv(&e) && lo == 0 {
                // `~`den geldiği belli kalsın (`short`).
                let x = mk(EK::Int((hi - v) as u64 as i64), t.clone(), sp);
                return Ok(mk(EK::Unary(IrUn::Inv, Box::new(x)), t, sp));
            }
            return Ok(mk(EK::Int(v as i64), t, sp));
        }
        if node(&e) == Node::Leaf {
            return Ok(e);
        }
        let calc = if want == Some(&U64) || !all_leaves(&e, |x| x.ty != U64) { U64 } else { Ty::Int };
        let big = calc == U64;
        let alt = big.then_some(&U64);
        let n = node(&e);
        match e.kind {
            EK::Unary(IrUn::Inv, x) => {
                self.need_width(&x)?;
                let x = self.solve(*x, alt)?;
                let t = x.ty.clone();
                Ok(mk(EK::Unary(IrUn::Inv, Box::new(x)), t, sp))
            }
            EK::Unary(op, x) => {
                if big {
                    return Err(Box::new(
                        Diagnostic::error("T114", "'doğal64' eksi olamaz", sp).suggest("önce işaretli tipe çevirin: -x.tam()"),
                    ));
                }
                let x = self.side(*x, &calc)?;
                Ok(mk(EK::Unary(op, Box::new(x)), Ty::Int, sp))
            }
            EK::Bin(op, a, b) if n == Node::Arith => {
                let (a, b) = (self.side(*a, &calc)?, self.side(*b, &calc)?);
                let op = match op {
                    IrBin::AddInt if big => IrBin::AddU,
                    IrBin::SubInt if big => IrBin::SubU,
                    IrBin::MulInt if big => IrBin::MulU,
                    IrBin::DivInt if big => IrBin::DivU,
                    IrBin::ModInt if big => IrBin::ModU,
                    op => op,
                };
                Ok(bin(op, a, b, calc, sp))
            }
            EK::Bin(_, a, b) if n == Node::Shl => {
                let a = self.side(*a, &calc)?;
                let b = self.count(*b)?;
                Ok(bin(if big { IrBin::ShlU } else { IrBin::Shl }, a, b, calc, sp))
            }
            EK::Bin(_, a, b) if n == Node::Shr => {
                let lit = plain(&a);
                if lit && has_inv(&a) {
                    return Err(self.no_width(a.span));
                }
                let a = self.solve(*a, if lit { Some(&calc) } else { alt })?;
                let (t, b) = (a.ty.clone(), self.count(*b)?);
                Ok(bin(if t == U64 { IrBin::ShrU } else { IrBin::Shr }, a, b, t, sp))
            }
            EK::Bin(op, a, b) => {
                let (a, b) = match (plain(&a), plain(&b)) {
                    (true, _) => {
                        let b = self.solve(*b, alt)?;
                        (self.beside(*a, &b.ty, big)?, b)
                    }
                    (_, true) => {
                        let a = self.solve(*a, alt)?;
                        let b = self.beside(*b, &a.ty, big)?;
                        (a, b)
                    }
                    _ => (self.solve(*a, alt)?, self.solve(*b, alt)?),
                };
                let Some(t) = join_int(&a.ty, &b.ty) else { return Err(self.no_mix(&a.ty, &b.ty, sp)) };
                self.pass(&a, &t)?;
                self.pass(&b, &t)?;
                Ok(bin(op, a, b, t, sp))
            }
            _ => unreachable!("iç hata: işlem düğümü"),
        }
    }

    /// Bit işleminde yazılı sayı yanındakinin tipini alır, sığmıyorsa `tam`dır.
    fn beside(&self, lit: E, t: &Ty, big: bool) -> Res<E> {
        let strict = big || has_inv(&lit);
        match self.solve(lit.clone(), Some(t)) {
            Err(_) if !strict => self.solve(lit, Some(&Ty::Int)),
            r => r,
        }
    }

    /// Kaydırma sayısı: her tam sayı tipi olabilir, `tam`a çevrilir.
    fn count(&self, e: E) -> Res<E> {
        let x = self.solve(e, None)?;
        Ok(if x.ty == U64 { mk(EK::Fit(Box::new(x.clone())), Ty::Int, x.span) } else { x })
    }

    fn give_up(&mut self, d: Box<Diagnostic>, sp: Span) -> E {
        self.err(*d);
        mk(EK::Nil, Ty::Unknown, sp)
    }

    /// Biten işlem ağacına tiplerini verir. `want`: konacağı yerin tipi (biliniyorsa).
    pub(crate) fn settle(&mut self, mut e: E, want: Option<&Ty>) -> E {
        if !e.ty.is_integer() || node(&e) == Node::Leaf {
            return e;
        }
        let want = target(want);
        if !uses(&e) && !matches!(want, Some(Ty::Num(_))) {
            return e;
        }
        self.open_consts(&mut e);
        let sp = e.span;
        match self.solve(e, want.as_ref()) {
            Ok(e) => e,
            Err(d) => self.give_up(d, sp),
        }
    }

    /// Tam sayıyı `to` tipli yere koyar (4.2 kural 2 ve 3).
    pub(crate) fn place_int(&mut self, mut e: E, to: &Ty, span: Span) -> E {
        self.open_consts(&mut e);
        let e = match self.solve(e, Some(to)) {
            Ok(e) => e,
            Err(d) => return self.give_up(d, span),
        };
        if e.ty == *to {
            return e;
        }
        let sp = e.span;
        let fits = int_fits(&e.ty, to);
        if fits && short(&e) > 0 {
            let d = self.no_widen(&e.ty, to, sp);
            return self.give_up(d, sp);
        }
        if fits || node(&e) != Node::Leaf && all_leaves(&e, |x| int_fits(&x.ty, to)) {
            return mk(EK::Fit(Box::new(e)), to.clone(), sp);
        }
        let (want, got) = (self.int_name(to), self.int_name(&e.ty));
        let call = if node(&e) == Node::Leaf { format!(".{want}()") } else { format!("(...).{want}()") };
        let mut d = Diagnostic::error("T002", "tip uyuşmazlığı", span)
            .label(format!("'{want}' bekleniyordu, '{got}' bulundu"))
            .note(format!("her '{got}' değeri '{want}' tipine sığmaz"))
            .suggest(format!("açıkça çevirin: {call} (sığmazsa panik)"));

        if let Some(original) = self.source_slice(sp) {
            d = d.editor_action(format!(".{want}() ile dönüştür (sığmazsa panik)"), sp, format!("({original}).{want}()"));
        }

        self.err(d);
        mk(EK::Nil, Ty::Unknown, sp)
    }

    /// Ham bit işlemi ve `~` (tipleri `settle` verir).
    pub(crate) fn raw_bits(op: BinOp, l: E, r: E, sp: Span) -> E {
        let k = match op {
            BinOp::BitAnd => IrBin::BitAnd,
            BinOp::BitOr => IrBin::BitOr,
            BinOp::BitXor => IrBin::BitXor,
            BinOp::Shl => IrBin::Shl,
            _ => IrBin::Shr,
        };
        bin(k, l, r, Ty::Int, sp)
    }

    /// Bütün tam sayı tipleri karşılaştırılabilir; sonuç matematikteki sonuçtur (4.2 kural 6).
    pub(crate) fn compare_ints(&mut self, op: BinOp, l: E, r: E, sp: Span) -> E {
        let k = match op {
            BinOp::Eq => IrBin::EqInt,
            BinOp::Ne => IrBin::NeInt,
            BinOp::Lt => IrBin::LtInt,
            BinOp::Le => IrBin::LeInt,
            BinOp::Gt => IrBin::GtInt,
            _ => IrBin::GeInt,
        };
        if l.ty != U64 && r.ty != U64 {
            return bin(k, l, r, Ty::Bool, sp);
        }
        let nonneg = |e: &E| literal(e).is_some_and(|n| n >= 0) || int_range(&e.ty).is_some_and(|r| r.0 == 0);
        if !nonneg(&l) || !nonneg(&r) {
            let c = bin(if l.ty == U64 { IrBin::CmpUS } else { IrBin::CmpSU }, l, r, Ty::Int, sp);
            return bin(k, c, mk(EK::Int(0), Ty::Int, sp), Ty::Bool, sp);
        }
        if matches!(op, BinOp::Eq | BinOp::Ne) {
            return bin(k, l, r, Ty::Bool, sp);
        }
        // İşaretsiz sıra: iki yanın üst biti çevrilince işaretli karşılaştırmadır.
        let flip = |e: E| {
            let s = e.span;
            match e.kind {
                EK::Int(n) => mk(EK::Int(n ^ i64::MIN), Ty::Int, s),
                _ => bin(IrBin::BitXor, e, mk(EK::Int(i64::MIN), Ty::Int, s), Ty::Int, s),
            }
        };
        bin(k, flip(l), flip(r), Ty::Bool, sp)
    }

    /// Tam sayı değerinin yöntemi (4.4): çevirme, sarma, bitler. Başka yöntemse alıcı geri verilir.
    pub(crate) fn int_method(&mut self, o: E, name: &str, args: &mut Vec<E>, sp: Span) -> Result<E, E> {
        let ty = o.ty.clone();
        let to = |s: &str| if s == "tam" { Some(Ty::Int) } else { Num::parse(s).map(Ty::Num) };
        if args.is_empty()
            && let Some(t) = to(name)
        {
            if let (Some(n), Some((lo, hi))) = (literal(&o), int_range(&t))
                && !(lo..=hi).contains(&(n as i128))
            {
                let d = self.too_big(n as i128, &t, sp);
                return Ok(self.give_up(d, sp));
            }
            return Ok(if t == ty { o } else { mk(EK::Fit(Box::new(o)), t, sp) });
        }
        let Some(rest) = name.strip_prefix("sarmalı") else { return Err(o) };
        if args.is_empty() {
            let t = to(&rest.to_lowercase()).filter(|_| rest.starts_with(char::is_uppercase));
            return match t {
                Some(Ty::Int) => Ok(mk(EK::Cut(Box::new(o)), Ty::Int, sp)),
                Some(t) => Ok(mk(EK::Cut(Box::new(o)), t, sp)),
                None => Err(o),
            };
        }
        let op = match rest {
            "Topla" => IrBin::AddW,
            "Çıkar" => IrBin::SubW,
            "Çarp" => IrBin::MulW,
            "Kaydır" => IrBin::ShlW,
            _ => return Err(o),
        };
        if let Err(d) = self.need_width(&o) {
            return Ok(self.give_up(d, sp));
        }
        let x = args.pop().unwrap();
        Ok(self.cut(bin(op, o, x, Ty::Int, sp), &ty))
    }

    /// 64 bitlik sonucu tipin genişliğine keser.
    pub(crate) fn cut(&self, mut e: E, t: &Ty) -> E {
        let sp = e.span;
        if *t == Ty::Int || *t == U64 {
            e.ty = t.clone();
            return e;
        }
        mk(EK::Cut(Box::new(e)), t.clone(), sp)
    }

    /// Yöntemin alıcısının genişliği belli mi (`bitDöndürSola`…)?
    pub(crate) fn width_known(&mut self, o: &E) -> bool {
        match self.need_width(o) {
            Ok(()) => true,
            Err(d) => {
                self.err(*d);
                false
            }
        }
    }
}
