//! Öneri 031: derlenen ama büyük olasılıkla yazanın istediğini yapmayan kod (U017–U022).
//!
//! Tip gerektirmeyen, yalnız ağaca bakan uyarılar. Ölçüt yanlış alarmdır: kesin gereksiz olan söylenir, üslup söylenmez.
//! Tipe bağlı olanlar (U016, `a == a`) denetçidedir.

use std::collections::HashSet;

use crate::agac::*;
use crate::hata::{Diagnostic, Span};

struct Var<'a> {
    name: &'a Name,
    read: bool,
    written: bool,
    /// Uyarılmaz: parametre, döngü ve kalıp adı, `_` ile başlayan, kaynak tutan değer.
    quiet: bool,
}

struct Look<'a> {
    src: &'a str,
    /// Değeri okunmasa da işi olan tanımlar (`kopyasız` değer): adın başlangıcı.
    owners: &'a HashSet<u32>,
    scopes: Vec<Vec<Var<'a>>>,
    out: Vec<Diagnostic>,
}

pub fn check(prog: &[Stmt], src: &str, owners: &HashSet<u32>) -> Vec<Diagnostic> {
    let mut l = Look { src, owners, scopes: vec![Vec::new()], out: Vec::new() };
    l.stmts(prog); // en dış düzey kapanmaz: oradaki adlar için uyarılmaz
    l.out
}

/// Aynı değeri verdiği kesin iki ifade: yalnız ad, alan, öğe, sabit ve işlem; çağrı her seferinde başka değer verebilir.
pub fn same(a: &Expr, b: &Expr) -> bool {
    use ExprKind::*;
    match (&a.kind, &b.kind) {
        (Paren(x), _) => same(x, b),
        (_, Paren(y)) => same(a, y),
        (Int(x), Int(y)) => x == y,
        (Float(x), Float(y)) => x.to_bits() == y.to_bits(),
        (Str(x), Str(y)) => x == y,
        (Bool(x), Bool(y)) => x == y,
        (Ident(x), Ident(y)) => x == y,
        (Nil, Nil) | (SelfRef, SelfRef) => true,
        (Field(x, n), Field(y, m)) => n.text == m.text && same(x, y),
        (Index(x, i), Index(y, j)) => same(x, y) && same(i, j),
        (Unary(o, x), Unary(p, y)) => o == p && same(x, y),
        (Binary(o, x, u), Binary(p, y, v)) => o == p && same(x, y) && same(u, v),
        _ => false,
    }
}

/// Bilerek yazılmamış yineleme. İki sabit (`3 == 3`, `doğru ve doğru`) ders ya da deneme satırıdır.
pub fn repeated(a: &Expr, b: &Expr) -> bool {
    use ExprKind::*;
    !matches!(bare(a).kind, Int(_) | Float(_) | Str(_) | Bool(_)) && same(a, b)
}

fn bare(e: &Expr) -> &Expr {
    if let ExprKind::Paren(x) = &e.kind { bare(x) } else { e }
}

impl<'a> Look<'a> {
    fn text(&self, s: Span) -> &'a str {
        self.src.get(s.start as usize..s.end as usize).unwrap_or("")
    }

    fn bind(&mut self, name: &'a Name, quiet: bool) {
        let quiet = quiet || name.text.starts_with('_') || self.owners.contains(&name.span.start);
        self.scopes.last_mut().unwrap().push(Var { name, read: false, written: false, quiet });
    }

    fn var(&mut self, n: &str) -> Option<&mut Var<'a>> {
        self.scopes.iter_mut().rev().find_map(|s| s.iter_mut().rev().find(|v| v.name.text == n))
    }

    fn pop(&mut self) {
        for v in self.scopes.pop().unwrap() {
            if v.read || v.quiet {
                continue;
            }
            let n = &v.name.text;
            let m =
                if v.written { "adlı değişkene değer veriliyor ama hiç okunmuyor" } else { "adlı değişken hiç kullanılmıyor" };
            self.out.push(
                Diagnostic::warning("U017", format!("'{n}' {m}"), v.name.span)
                    .note("yazım yanlışı ya da unutulmuş bir adım olabilir; dıştaki aynı adlı değişkene değer vermek için 'değişken' yazılmaz")
                    .suggest(format!("gerekmiyorsa satırı silin; bilerek duruyorsa adı '_' ile başlatın: _{n}")),
            );
        }
    }

    fn block(&mut self, b: &'a [Stmt], names: impl IntoIterator<Item = &'a Name>) {
        self.scopes.push(Vec::new());
        for n in names {
            self.bind(n, true);
        }
        self.stmts(b);
        self.pop();
    }

    fn stmts(&mut self, b: &'a [Stmt]) {
        let mut ended = None;
        for s in b {
            let decl = matches!(s, Stmt::Fn(_) | Stmt::Struct(_) | Stmt::Enum(_) | Stmt::Interface(_) | Stmt::Import { .. });
            if let (Some((word, at)), false) = (ended, decl) {
                self.out.push(
                    Diagnostic::warning("U018", "bu satır hiç çalışmaz", s.span())
                        .secondary(at, format!("'{word}' bu bloğu burada bitiriyor"))
                        .suggest("satırı silin ya da bloğu bitiren deyimin önüne alın"),
                );
                ended = None;
            }
            self.stmt(s);
            match s {
                Stmt::Return(_, at) => ended = Some(("döndür", *at)),
                Stmt::Throw(_, at) => ended = Some(("fırlat", *at)),
                Stmt::Break(at) => ended = Some(("dur", *at)),
                Stmt::Continue(at) => ended = Some(("devam", *at)),
                _ => {}
            }
        }
    }

    fn stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Let { name, init, inout, .. } => {
                self.expr(init);
                let task = matches!(&init.kind, ExprKind::Call(c, _) if matches!(&c.kind, ExprKind::Ident(n) if n == "<başlat>"));
                self.bind(name, *inout || task);
            }
            Stmt::Assign { target, op, value, span } => {
                self.expr(value);
                if op.is_none() && same(target, value) {
                    self.out.push(
                        Diagnostic::warning("U019", "değer kendisine veriliyor; satırın etkisi yok", *span)
                            .suggest("yapının alanı kastediliyorsa: öz.ad = ad"),
                    );
                }
                // Yalnız yazmak okumak değildir; alana ya da öğeye yazmak kabı kullanır.
                if let ExprKind::Ident(n) = &target.kind {
                    if let Some(v) = self.var(n) {
                        v.written = true;
                    }
                } else {
                    self.expr(target);
                }
            }
            Stmt::Expr(e) | Stmt::Throw(e, _) | Stmt::Give(e) | Stmt::Return(Some(e), _) | Stmt::Contract { cond: e, .. } => self.expr(e),
            Stmt::If { branches, otherwise, .. } => {
                for (i, (c, b)) in branches.iter().enumerate() {
                    self.expr(c);
                    if let Some((first, _)) = branches[..i].iter().find(|(x, _)| same(x, c)) {
                        self.out.push(
                            Diagnostic::warning("U019", "bu koşul yukarıda denendi, bu kol hiç çalışmaz", c.span)
                                .secondary(first.span, "aynı koşul burada"),
                        );
                    }
                    self.block(b, []);
                }
                if let Some(b) = otherwise {
                    self.block(b, []);
                }
            }
            Stmt::While { cond, body, .. } => {
                self.expr(cond);
                self.block(body, []);
            }
            Stmt::Loop { body, .. } => self.block(body, []),
            Stmt::For { index, var, iter, body, .. } => {
                self.expr(iter);
                self.block(body, index.iter().chain([var]));
            }
            Stmt::Fn(d) => {
                self.bind(&d.name, true);
                self.func(d);
            }
            Stmt::Struct(d) => {
                d.fields.iter().filter_map(|f| f.default.as_ref()).for_each(|e| self.expr(e));
                d.methods.iter().for_each(|m| self.func(m));
            }
            Stmt::Enum(d) => d.methods.iter().for_each(|m| self.func(m)),
            Stmt::Match { subject, arms, default, .. } => {
                self.expr(subject);
                let mut seen: Vec<(i128, i128, Span)> = Vec::new();
                let mut lits: Vec<&Expr> = Vec::new();
                for a in arms {
                    let mut names = Vec::new();
                    for p in &a.patterns {
                        match p {
                            Pattern::Variant { bindings, .. } => names.extend(bindings),
                            Pattern::Lit(e) => match int(e) {
                                Some(n) => self.covered(&mut seen, (n, n, e.span)),
                                None => {
                                    if let Some(x) = lits.iter().find(|x| same(x, e)) {
                                        self.dead_arm(e.span, x.span);
                                    }
                                    lits.push(e);
                                }
                            },
                            Pattern::Range(x, y, incl) => {
                                if let (Some(lo), Some(hi)) = (int(x), int(y)) {
                                    self.covered(&mut seen, (lo, if *incl { hi } else { hi - 1 }, x.span.to(y.span)));
                                }
                            }
                        }
                    }
                    self.block(&a.body, names);
                }
                if let Some(b) = default {
                    self.block(b, []);
                }
            }
            Stmt::Try { body, var, handler, .. } => {
                self.block(body, []);
                self.block(handler, var);
            }
            Stmt::Return(None, _) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Interface(_) | Stmt::Import { .. } => {}
        }
    }

    /// Tam sayı kalıbı önceki tek bir kalıbın içinde kalıyorsa kol çalışmaz.
    fn covered(&mut self, seen: &mut Vec<(i128, i128, Span)>, p: (i128, i128, Span)) {
        if let Some((_, _, at)) = seen.iter().find(|(lo, hi, _)| *lo <= p.0 && p.1 <= *hi && p.0 <= p.1) {
            self.dead_arm(p.2, *at);
        }
        seen.push(p);
    }

    fn dead_arm(&mut self, at: Span, first: Span) {
        self.out.push(
            Diagnostic::warning("U002", "bu değer daha önce ele alındı, bu kalıp hiç eşleşmez", at).secondary(first, "ilk kalıp burada"),
        );
    }

    fn func(&mut self, d: &'a FnDecl) {
        d.params.iter().filter_map(|p| p.default.as_ref()).for_each(|e| self.expr(e));
        self.block(&d.body, d.params.iter().map(|p| &p.name));
    }

    fn arm(&mut self, b: &'a ArmBody) {
        match b {
            ArmBody::Value(e) => self.expr(e),
            ArmBody::Stmt(s) => self.stmt(s),
        }
    }

    fn args(&mut self, args: &'a [Arg]) {
        args.iter().for_each(|a| self.expr(&a.value));
    }

    fn expr(&mut self, e: &'a Expr) {
        match &e.kind {
            ExprKind::Ident(n) => {
                // `modül.ad` da tek ad olarak gelebilir; bulunmayan ad burada konu değildir.
                if let Some(v) = self.var(n) {
                    v.read = true;
                }
            }
            ExprKind::Interp(ps) => ps.iter().for_each(|p| {
                if let InterpPart::Expr(x) = p {
                    self.expr(x)
                }
            }),
            ExprKind::Array(xs) => xs.iter().for_each(|x| self.expr(x)),
            ExprKind::Map(kv) => kv.iter().for_each(|(k, v)| {
                self.expr(k);
                self.expr(v);
            }),
            ExprKind::Unary(op, x) => {
                if let (UnOp::Neg, ExprKind::Call(f, _)) = (op, &x.kind)
                    && let ExprKind::Field(n, name) = &f.kind
                    && matches!(n.kind, ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Quantity(..))
                {
                    let (num, whole) = (self.text(n.span), self.text(x.span));
                    self.out.push(
                        Diagnostic::warning("U020", format!("eksi, '{}' yönteminin sonucuna uygulanıyor", name.text), e.span)
                            .label(format!("-({whole})"))
                            .suggest(format!(
                                "eksi sayının yöntemi için: (-{num}){}; sonucun eksisi için: -({whole})",
                                &whole[num.len()..]
                            )),
                    );
                }
                self.expr(x);
            }
            ExprKind::Binary(op, a, b) => {
                match op {
                    BinOp::BitXor => self.xor(a, b, e.span),
                    BinOp::And | BinOp::Or if repeated(a, b) => self.out.push(
                        Diagnostic::warning("U019", format!("'{}' işlecinin iki yanında aynı koşul var", op.symbol()), e.span)
                            .suggest("koşullardan biri yanlış yazılmış olabilir"),
                    ),
                    _ => {}
                }
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Fill(a, b) | ExprKind::Index(a, b) | ExprKind::Range(a, b, _) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Paren(x)
            | ExprKind::TypeArgs(x, _)
            | ExprKind::Quantity(x, _)
            | ExprKind::Try(x)
            | ExprKind::Move(x)
            | ExprKind::Field(x, _)
            | ExprKind::Unsafe(_, x) => self.expr(x),
            ExprKind::Memory(_, args) | ExprKind::Device(_, args) => self.args(args),
            ExprKind::Call(f, args) => {
                if matches!(&f.kind, ExprKind::Ident(n) if n == "yaz") {
                    self.comma(args);
                }
                self.expr(f);
                self.args(args);
            }
            ExprKind::OptChain(x, _, args) => {
                self.expr(x);
                args.iter().for_each(|a| self.args(a));
            }
            ExprKind::Lambda(d) => self.func(d),
            ExprKind::Choice(s) | ExprKind::Leave(s) => self.stmt(s),
            ExprKind::Catch(c) => {
                self.expr(&c.subject);
                self.scopes.push(Vec::new());
                if let Some(v) = &c.var {
                    self.bind(v, true);
                }
                c.single.iter().chain(&c.default).for_each(|b| self.arm(b));
                for a in &c.arms {
                    self.scopes.push(Vec::new());
                    for p in &a.patterns {
                        if let Pattern::Variant { bindings, .. } = p {
                            bindings.iter().for_each(|n| self.bind(n, true));
                        }
                    }
                    self.arm(&a.body);
                    self.pop();
                }
                self.pop();
            }
            ExprKind::Int(_)
            | ExprKind::Char(_)
            | ExprKind::Big(_)
            | ExprKind::Float(_)
            | ExprKind::Str(_)
            | ExprKind::Bool(_)
            | ExprKind::Nil
            | ExprKind::SelfRef => {}
        }
    }

    /// `2 ^ 10`, `x ^ 2`: üs sanılan bit işlemi. Onaltılı ya da ikili yazılmış sayı bilerek yazılmıştır.
    fn xor(&mut self, a: &'a Expr, b: &'a Expr, at: Span) {
        let dec = |l: &Self, e: &'a Expr| match bare(e).kind {
            ExprKind::Int(n) if l.text(bare(e).span).bytes().all(|c| c.is_ascii_digit()) => Some(n),
            _ => None,
        };
        let (x, y) = (dec(self, a), dec(self, b));
        if !(matches!(x, Some(2 | 10)) && y.is_some() || x.is_none() && matches!(y, Some(2 | 3))) {
            return;
        }
        // `-x ^ 2`: üssü alınacak olan x mi eksi x mi, yazan bilir (`a + b ^ 2` ayraç ister, S029).
        let whole = matches!(a.kind, ExprKind::Unary(..));
        let (l, n) = (self.text(a.span), y.unwrap_or(0));
        let base = if whole { "x" } else { l };
        self.out.push(
            Diagnostic::warning("U021", "'^' üs almaz: bitleri farklı olan yerleri 1 yapar (dışlayan veya)", at)
                .suggest(format!("kuvvet için: {base}.üs({n}); bit işlemi kastediliyorsa sayıyı onaltılı yazın: {l} ^ {n:#x}")),
        );
    }

    /// `yaz(3,14)`: virgülle yazılmış ondalık sayı iki ayrı değerdir.
    fn comma(&mut self, args: &'a [Arg]) {
        let digits = |l: &Self, e: &Expr| matches!(e.kind, ExprKind::Int(_)) && l.text(e.span).bytes().all(|c| c.is_ascii_digit());
        let glued = |a: &Arg, b: &Arg| a.value.span.end + 1 == b.value.span.start;
        for (i, w) in args.windows(2).enumerate() {
            let alone = (i == 0 || !glued(&args[i - 1], &w[0])) && args.get(i + 2).is_none_or(|c| !glued(&w[1], c));
            if digits(self, &w[0].value) && digits(self, &w[1].value) && glued(&w[0], &w[1]) && alone {
                let (a, b) = (self.text(w[0].value.span), self.text(w[1].value.span));
                self.out.push(
                    Diagnostic::warning(
                        "U022",
                        "virgül iki ayrı değer yazar; ondalık sayı noktayla yazılır",
                        w[0].value.span.to(w[1].value.span),
                    )
                    .suggest(format!("ondalık sayı için: {a}.{b}; iki ayrı değer için virgülden sonra boşluk bırakın: {a}, {b}")),
                );
            }
        }
    }
}

/// `f(2,5)`: araya boşluk konmadan yazılmış iki tam sayı; virgüllü ondalık yazımı.
pub fn comma_decimal(args: &[Arg]) -> bool {
    args.windows(2).any(|w| {
        let (a, b) = (&w[0].value, &w[1].value);
        matches!((&a.kind, &b.kind), (ExprKind::Int(_), ExprKind::Int(_))) && a.span.end + 1 == b.span.start
    })
}

fn int(e: &Expr) -> Option<i128> {
    match &bare(e).kind {
        ExprKind::Int(n) => Some(*n as i128),
        ExprKind::Char(c) => Some(*c as i128),
        ExprKind::Big(n) => Some(*n as i128),
        ExprKind::Unary(UnOp::Neg, x) => int(x).map(|n| -n),
        _ => None,
    }
}
