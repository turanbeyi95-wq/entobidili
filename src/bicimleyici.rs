//! Biçimlendirici (`entobi biçimle`): girintiyi ve satır içi boşlukları söz dizimi ağacına göre düzenler.
//!
//! Yalnız boşluk değişir: satır başı girintisi (4 boşluk), simgelerin arası ve satır sonu. Yorumlar, metinlerin
//! içi (`{…}` dahil), satırların bölünüşü olduğu gibi kalır. Ardışık boş satırlar bire indirilir.
//!
//! Satır içi kural (`Space`):
//! - İki yanı işleçli işlem, atama, `=>` ve `->`: iki yanda bir boşluk. İşleç ağaçtan tanınır; `dizi<tam>` işleç değildir.
//! - `,` ve `:`: önünde yok, ardında bir. `.`, parantezlerin içi, çağrı ve sıra parantezinin önü: yok.
//! - Kalan yerlerde birden çok boşluk bire iner; hiç yoksa eklenmez.
//! - Elle hizalanmış sütun korunur: komşu satırda aynı sütunda başlayan simge varsa iki satırın o sütuna kadarki
//!   kısmına dokunulmaz.
//! - Sonucun simgeleri kaynağınkiyle aynı değilse satır içine hiç dokunulmaz (`format`).
//!
//! Girinti kuralı:
//! - Bir bloğun (eğer, döngü, her, fonksiyon, yapı, çeşit, arayüz, eşle, dene, isimsiz
//!   fonksiyon) ilk satırıyla `son` satırı arasındaki satırlar bir düzey içeridedir;
//!   `yoksa` / `yakala` satırları bloğun kendi düzeyindedir.
//! - `eşle` kolunun gövdesi kolun satırından sonra başlıyorsa bir düzey daha içeridedir.
//! - Öğeleri alt satırlara yayılmış çağrı, dizi ve harita sabitlerinin içi bir düzey içeridedir.

use crate::agac::*;
use crate::hata::{Diagnostic, Severity, Source, Span};
use crate::sozcuk::{self, Kw, Tok};
use crate::{cozumleyici, turkce};
use std::collections::HashMap;

/// Kaynağı biçimler. Sözdizimi hatası varsa hataları döndürür.
pub fn format(text: &str) -> Result<String, Vec<Diagnostic>> {
    let text = turkce::normalize(text).into_owned();
    let src = Source::new("", text.clone());
    let (tokens, mut errs) = sozcuk::lex(&text);
    let (prog, perrs) = cozumleyici::parse(tokens.clone());
    if cozumleyici::unknown_edition(&perrs) {
        errs.clear();
    }
    errs.extend(perrs);
    // Sözcük uyarısı (U013) biçimlemeyi durdurmaz; hata varsa nedenini söyleyebilir, onlarla döner.
    if errs.iter().any(|e| e.severity == Severity::Error) {
        return Err(errs);
    }
    let n = src.line_count();
    let mut f = Fmt { src: &src, depth: vec![0i32; n + 2], tokens: &tokens, space: HashMap::new() };
    for s in &prog {
        f.stmt(s);
    }
    // Satır başındaki ilk simge ve çok satırlı metinlerin iç satırları.
    let mut first_tok: Vec<Option<Tok>> = vec![None; n + 2];
    let mut next_tok: Vec<Option<Tok>> = vec![None; n + 2];
    let mut in_string = vec![false; n + 2];
    for (i, t) in tokens.iter().enumerate() {
        if t.tok == Tok::Newline || t.tok == Tok::Eof {
            continue;
        }
        let l0 = src.line_col(t.span.start).0;
        if first_tok[l0].is_none() {
            first_tok[l0] = Some(t.tok.clone());
            next_tok[l0] = tokens.get(i + 1).map(|x| x.tok.clone());
        }
        if matches!(t.tok, Tok::Str(_) | Tok::StrBegin(_) | Tok::StrMid(_) | Tok::StrEnd(_)) {
            let l1 = src.line_col(t.span.end.saturating_sub(1).max(t.span.start)).0;
            for l in l0 + 1..=l1 {
                in_string[l] = true;
            }
        }
    }
    // Çok satırlı yorumun iç satırları da olduğu gibi kalır.
    let ends = std::iter::once(0).chain(tokens.iter().map(|t| t.span.end as usize));
    for (from, t) in ends.zip(&tokens) {
        let to = t.span.start as usize;
        for (a, b) in block_comments(text.get(from..to).unwrap_or("")) {
            let (first, last) = (src.line_col((from + a) as u32).0, src.line_col((from + b) as u32).0);
            in_string[first + 1..=last].fill(true);
        }
    }
    let gaps = f.gaps();
    let out = f.write(n, &first_tok, &next_tok, &in_string, &gaps);
    // Simgeler ve bitişik `>>` (iki simgedir, arası açılırsa anlamı değişir) aynı kalmalı.
    let kinds = |t: &[sozcuk::Token]| {
        let shr = |i: usize| t[i].tok == Tok::Gt && t.get(i + 1).is_some_and(|b| b.tok == Tok::Gt && b.span.start == t[i].span.end);
        (0..t.len()).map(|i| (t[i].tok.clone(), shr(i))).collect::<Vec<_>>()
    };
    let same = |a: &str| kinds(&sozcuk::lex(a).0) == kinds(&tokens);
    Ok(if same(&out) { out } else { f.write(n, &first_tok, &next_tok, &in_string, &[]) })
}

/// Simgeler arasındaki metinde, birden çok satıra yayılan yorumların [başlangıç, son harf] aralıkları.
fn block_comments(s: &str) -> Vec<(usize, usize)> {
    let (b, mut i, mut out) = (s.as_bytes(), 0, Vec::new());
    while i + 1 < b.len() {
        match &b[i..i + 2] {
            b"//" => i += s[i..].find('\n').unwrap_or(b.len()),
            b"/*" => {
                let (start, mut depth) = (i, 0);
                while i + 1 < b.len() {
                    match &b[i..i + 2] {
                        b"/*" => depth += 1,
                        b"*/" => depth -= 1,
                        _ => {
                            i += 1;
                            continue;
                        }
                    }
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                }
                out.push((start, i - 1));
            }
            _ => i += 1,
        }
    }
    out
}

/// `yoksa`/`yakala` bloğun açıldığı düzeydedir (eşle içindeki `yoksa =>` hariç).
fn outdent(first: Option<&Tok>, next: Option<&Tok>) -> i32 {
    (matches!(first, Some(Tok::Kw(Kw::Yoksa | Kw::Yakala))) && next != Some(&Tok::FatArrow)) as i32
}

/// Simgenin önündeki ve ardındaki boşluk sayısı; `None`: kural yok.
type Space = (Option<usize>, Option<usize>);

/// Satır içi değişiklik: kaynağın [başlangıç, bitiş) aralığı yerine bu kadar boşluk.
type Gap = (usize, usize, usize);

struct Fmt<'a> {
    src: &'a Source,
    depth: Vec<i32>,
    tokens: &'a [sozcuk::Token],
    /// Yeri ağaçtan bilinen simgeler (işleçler, çağrı parantezi): başlangıç → boşluklar.
    space: HashMap<u32, Space>,
}

impl Fmt<'_> {
    fn write(&self, n: usize, first_tok: &[Option<Tok>], next_tok: &[Option<Tok>], in_string: &[bool], gaps: &[Gap]) -> String {
        let f = self;
        let src = self.src;
        let mut gaps = gaps.iter().peekable();
        let mut out = String::with_capacity(src.text.len());
        let mut blank_run = 0;
        let mut written = vec![0; n + 2];
        let enclosing = self.enclosing();
        for line in 1..=n {
            let raw = src.line_text(line);
            if in_string[line] {
                out.push_str(raw);
                out.push('\n');
                blank_run = 0;
                continue;
            }
            let body = raw.trim();
            if body.is_empty() {
                blank_run += 1;
                if blank_run == 1 && !out.is_empty() {
                    out.push('\n');
                }
                continue;
            }
            blank_run = 0;
            let mut d = f.depth[line] - outdent(first_tok[line].as_ref(), next_tok[line].as_ref());
            if let Some(tok) = &first_tok[line] {
                let i = self.tokens.partition_point(|t| self.line(t.span.start) < line);
                let prev = self.tokens[..i].iter().rev().find(|t| t.tok != Tok::Newline).map(|t| &t.tok);
                let closes = matches!(tok, Tok::RParen | Tok::RBracket);
                if let Some(open) = enclosing[i] {
                    let l = self.line(self.tokens[open].span.start);
                    let inner = self.line(self.tokens[open + 1].span.start);
                    if closes {
                        // Kapanan parantez, açıldığı satırın düzeyindedir.
                        d = written[l];
                    } else if inner > l {
                        // Satır sonunda açılan parantezin içi o satırdan bir düzey içeridedir (blok başlığında da).
                        d += written[l] + 1 - self.depth[inner];
                    }
                }
                let goes_on = |p: &Tok| p.continues_line() && !matches!(p, Tok::Comma | Tok::LParen | Tok::LBracket);
                if !closes && (*tok == Tok::Dot || prev.is_some_and(goes_on)) {
                    // Önceki satırın süren ifadesi.
                    d += 1;
                }
            }
            written[line] = d;
            for _ in 0..d.max(0) {
                out.push_str("    ");
            }
            // `body`, kaynağın bir dilimidir; aradaki değişiklikler sırayla uygulanır.
            let mut pos = body.as_ptr() as usize - src.text.as_ptr() as usize;
            let end = pos + body.len();
            while let Some(&(a, b, w)) = gaps.next_if(|g| g.0 < end) {
                if a >= pos {
                    out.push_str(&src.text[pos..a]);
                    out.extend(std::iter::repeat_n(' ', w));
                    pos = b;
                }
            }
            out.push_str(&src.text[pos..end]);
            out.push('\n');
        }
        while out.ends_with("\n\n") {
            out.pop();
        }
        out
    }

    /// Aynı satırdaki komşu simgelerin arasında değişecek boşluklar, kaynak sırasıyla.
    fn gaps(&self) -> Vec<Gap> {
        let t = self.tokens;
        let text = &self.src.text;
        // Simgelerin satırı ve satırın ilk simgesinden uzaklığı (harf); satır başına: başlangıç simgesi.
        let mut at: Vec<(usize, usize)> = Vec::with_capacity(t.len());
        let mut rows: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, x) in t.iter().enumerate() {
            let (line, col) = self.src.line_col(x.span.start);
            let row = rows.entry(line).or_default();
            let first = row.first().map_or(col, |&j| self.src.line_col(t[j].span.start).1);
            if !matches!(x.tok, Tok::Newline | Tok::Eof) {
                row.push(i);
            }
            at.push((line, col - first));
        }
        // Önündeki boşluk (yalnız boşluksa); satırın ilk simgesinde ve yorumdan sonra yok.
        let gap = |i: usize| -> Option<&str> {
            let prev = i.checked_sub(1)?;
            let s = &text[t[prev].span.end as usize..t[i].span.start as usize];
            (at[prev].0 == at[i].0 && !matches!(t[i].tok, Tok::Newline | Tok::Eof) && s.chars().all(|c| c == ' ' || c == '\t')).then_some(s)
        };
        let level = |line: usize| {
            let row = rows.get(&line)?;
            let tok = |i: usize| row.get(i).map(|&j| &t[j].tok);
            Some(self.depth[line] - outdent(tok(0), tok(1)))
        };
        // Hizalı sütun: iki satırın bu simgeye kadarki kısmı dokunulmaz.
        let mut frozen: HashMap<usize, usize> = HashMap::new();
        for i in 0..t.len() {
            if gap(i).is_none_or(|g| g.len() < 2) {
                continue;
            }
            let (line, col) = at[i];
            for near in [line.wrapping_sub(1), line + 1] {
                let Some(row) = rows.get(&near).filter(|_| level(near) == level(line)) else { continue };
                if let Some(&j) = row.iter().find(|&&j| at[j].1 == col && gap(j).is_some_and(|g| !g.is_empty())) {
                    for (l, k) in [(line, i), (near, j)] {
                        let e = frozen.entry(l).or_insert(k);
                        *e = (*e).max(k);
                    }
                }
            }
        }
        let mut out = Vec::new();
        let mut interp = 0;
        for i in 0..t.len() {
            match t[i].tok {
                Tok::StrBegin(_) => interp += 1,
                Tok::StrEnd(_) => {
                    interp -= 1;
                    continue;
                }
                _ => {}
            }
            let inside = interp - matches!(t[i].tok, Tok::StrBegin(_)) as i32;
            let Some(g) = gap(i).filter(|_| inside == 0 && frozen.get(&at[i].0).is_none_or(|&k| i > k)) else { continue };
            let (a, b) = (self.around(i - 1).1, self.around(i).0);
            // Sıfır isteyen kazanır: `(-1`, `f(, )`, `a.b`.
            let want = match (a, b) {
                (Some(0), _) | (_, Some(0)) => 0,
                (Some(_), _) | (_, Some(_)) => 1,
                _ => g.chars().count().min(1),
            };
            if g.chars().count() != want || g.contains('\t') {
                out.push((t[i - 1].span.end as usize, t[i].span.start as usize, want));
            }
        }
        out
    }

    /// Her simgenin önünde açık olan en içteki parantez.
    fn enclosing(&self) -> Vec<Option<usize>> {
        let mut open = Vec::new();
        let each = self.tokens.iter().enumerate().map(|(i, t)| {
            let before = open.last().copied();
            match t.tok {
                Tok::LParen | Tok::LBracket => open.push(i),
                Tok::RParen | Tok::RBracket => _ = open.pop(),
                _ => {}
            }
            before
        });
        each.collect()
    }

    /// Simgenin önünde ve ardında istenen boşluk.
    fn around(&self, i: usize) -> Space {
        let t = &self.tokens[i];
        if let Some(&s) = self.space.get(&t.span.start) {
            return s;
        }
        match &t.tok {
            x if x.assigns() => (Some(1), Some(1)),
            Tok::AmpAssign | Tok::PipeAssign | Tok::CaretAssign | Tok::ShlAssign => (Some(1), Some(1)),
            Tok::FatArrow | Tok::Arrow => (Some(1), Some(1)),
            Tok::Comma | Tok::Colon => (Some(0), Some(1)),
            Tok::Dot => (Some(0), Some(0)),
            // `ad(…)`: çağrı, tanım, çeşit durumu; `fonksiyon(…)`: isimsiz fonksiyon ve tipi.
            Tok::LParen if i > 0 && matches!(self.tokens[i - 1].tok, Tok::Ident(_) | Tok::Kw(Kw::Fonksiyon)) => (Some(0), Some(0)),
            Tok::LParen | Tok::LBracket => (None, Some(0)),
            Tok::RParen | Tok::RBracket => (Some(0), None),
            _ => (None, None),
        }
    }

    /// İki ifadenin arasındaki işleç: iki yanında bir boşluk. `>>` iki simgedir, arası açılmaz.
    fn infix(&mut self, a: Span, b: Span) {
        let ops: Vec<_> = self.between(a.end, b.start);
        match ops[..] {
            [x] => _ = self.space.insert(x, (Some(1), Some(1))),
            [x, y] => {
                self.space.insert(x, (Some(1), Some(0)));
                self.space.insert(y, (Some(0), Some(1)));
            }
            _ => {}
        }
    }

    /// Aralıktaki simgelerin başlangıçları.
    fn between(&self, from: u32, to: u32) -> Vec<u32> {
        let i = self.tokens.partition_point(|t| t.span.start < from);
        self.tokens[i..].iter().take_while(|t| t.span.end <= to).filter(|t| t.tok != Tok::Newline).map(|t| t.span.start).collect()
    }

    /// Çağrının ve sıranın parantezi önündekine bitişiktir.
    fn attached(&mut self, after: Span) {
        let i = self.tokens.partition_point(|t| t.span.start < after.end);
        if let Some(t) = self.tokens.get(i).filter(|t| matches!(t.tok, Tok::LParen | Tok::LBracket)) {
            self.space.insert(t.span.start, (Some(0), Some(0)));
        }
    }

    fn line(&self, pos: u32) -> usize {
        self.src.line_col(pos).0
    }
    fn first(&self, sp: Span) -> usize {
        self.line(sp.start)
    }
    fn last(&self, sp: Span) -> usize {
        self.line(sp.end.saturating_sub(1).max(sp.start))
    }
    /// Bloğun ilk ve son satırı arasındaki satırlar bir düzey içeride.
    fn inner(&mut self, sp: Span) {
        let (a, b) = (self.first(sp), self.last(sp));
        for l in a + 1..b {
            self.depth[l] += 1;
        }
    }
    /// Verilen aralığın (ilk satır hariç değil) tüm satırları bir düzey içeride.
    fn shift(&mut self, from: usize, to: usize) {
        for l in from..=to {
            self.depth[l] += 1;
        }
    }

    fn block(&mut self, b: &Block) {
        for s in b {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let { init, .. } => self.expr(init),
            Stmt::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            Stmt::Expr(e) | Stmt::Throw(e, _) | Stmt::Give(e) => self.expr(e),
            Stmt::Contract { cond, .. } => {
                self.expr(cond);
                // `ister (a) > 0`: bitişik ayraç çağrı olurdu.
                self.space.insert(cond.span.start, (Some(1), None));
            }
            Stmt::Return(e, _) => {
                if let Some(e) = e {
                    self.expr(e);
                }
            }
            Stmt::If { branches, otherwise, span } => {
                self.inner(*span);
                for (c, b) in branches {
                    self.expr(c);
                    self.block(b);
                }
                if let Some(b) = otherwise {
                    self.block(b);
                }
            }
            Stmt::While { cond, body, span } => {
                self.inner(*span);
                self.expr(cond);
                self.block(body);
            }
            Stmt::Loop { body, span } => {
                self.inner(*span);
                self.block(body);
            }
            Stmt::For { iter, body, span, .. } => {
                self.inner(*span);
                // `her x (a + b) içinde`: buradaki ad çağrı değildir.
                if self.src.text[iter.span.start as usize..].starts_with('(') {
                    self.space.insert(iter.span.start, (Some(1), Some(0)));
                }
                self.expr(iter);
                self.block(body);
            }
            Stmt::Fn(d) => self.func(d),
            Stmt::Struct(d) => {
                self.inner(d.span);
                for f in &d.fields {
                    if let Some(e) = &f.default {
                        self.expr(e);
                    }
                }
                for m in &d.methods {
                    self.func(m);
                }
            }
            Stmt::Enum(d) => {
                self.inner(d.span);
                for m in &d.methods {
                    self.func(m);
                }
            }
            Stmt::Interface(d) => self.inner(d.span),
            Stmt::Match { subject, arms, default, span } => {
                self.inner(*span);
                self.expr(subject);
                for a in arms {
                    let arm_line = self.first(a.span);
                    self.arm_body(&a.body, arm_line);
                }
                if let Some(d) = default {
                    // 'yoksa =>' satırı: gövdenin ilk deyiminden önceki en yakın 'yoksa' satırı.
                    let arm_line = d.first().map(|s| self.first(s.span())).unwrap_or(0);
                    let yoksa_line = self.yoksa_line_before(arm_line, self.first(*span));
                    self.arm_body(d, yoksa_line);
                }
            }
            Stmt::Try { body, handler, span, .. } => {
                self.inner(*span);
                self.block(body);
                self.block(handler);
            }
            Stmt::Break(_) | Stmt::Continue(_) | Stmt::Import { .. } => {}
        }
    }

    fn yoksa_line_before(&self, line: usize, min: usize) -> usize {
        let mut l = line;
        while l > min {
            if self.src.line_text(l).trim_start().starts_with("yoksa") {
                return l;
            }
            l -= 1;
        }
        line
    }

    /// Kolun satırından sonra başlayan gövde, aralarındaki yorumlarla birlikte bir düzey içeride.
    fn arm_body(&mut self, body: &Block, arm_line: usize) {
        let mut from = arm_line + 1;
        for s in body {
            let (a, b) = (self.first(s.span()), self.last(s.span()));
            if a > arm_line {
                self.shift(from, b);
            }
            from = from.max(b + 1);
            self.stmt(s);
        }
    }

    fn func(&mut self, d: &FnDecl) {
        // `fonksiyon ad<T>(…)`
        let i = self.tokens.partition_point(|t| t.span.start < d.span.start);
        if let Some(t) = self.tokens[i..].iter().find(|t| t.tok == Tok::LParen) {
            self.space.insert(t.span.start, (Some(0), Some(0)));
        }
        d.params.iter().filter_map(|p| p.default.as_ref()).for_each(|e| self.expr(e));
        self.inner(d.span);
        self.block(&d.body);
    }

    /// Alt satırlara yayılmış argüman/öğe listesi: ikinci satırdan kapanışa kadar içeride.
    fn list(&mut self, items: &[&Expr], open_line: usize, close: Span) {
        // Satırı başlatan öğe varsa; `f(fonksiyon() … son), x)` yayılmış sayılmaz.
        let spread = items.iter().any(|e| {
            let before = self.src.text[..e.span.start as usize].trim_end_matches([' ', '\t']);
            self.first(e.span) > open_line && before.ends_with('\n')
        });
        if !spread {
            return;
        }
        let close_line = self.last(close);
        let closes_alone = {
            let t = self.src.line_text(close_line).trim_start();
            t.starts_with(')') || t.starts_with(']')
        };
        let end = if closes_alone { close_line.saturating_sub(1) } else { close_line };
        if end > open_line {
            self.shift(open_line + 1, end);
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Lambda(d) if d.short => {
                let [Stmt::Return(Some(v), _)] = &d.body[..] else { return };
                let (a, b) = (self.first(v.span), self.last(v.span));
                if a > self.first(d.span) {
                    self.shift(a, b);
                }
                self.expr(v);
            }
            ExprKind::Lambda(d) => self.func(d),
            ExprKind::Call(c, args) => {
                self.attached(c.span);
                self.expr(c);
                let items: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
                let open = self.last(c.span);
                self.list(&items, open, e.span);
                for a in args {
                    self.expr(&a.value);
                }
            }
            ExprKind::Array(items) => {
                let v: Vec<&Expr> = items.iter().collect();
                let open = self.first(e.span);
                self.list(&v, open, e.span);
                for x in items {
                    self.expr(x);
                }
            }
            ExprKind::Map(pairs) => {
                let v: Vec<&Expr> = pairs.iter().map(|p| &p.0).collect();
                let open = self.first(e.span);
                self.list(&v, open, e.span);
                for (k, x) in pairs {
                    self.expr(k);
                    self.expr(x);
                }
            }
            ExprKind::Interp(parts) => {
                for p in parts {
                    if let InterpPart::Expr(x) = p {
                        self.expr(x);
                    }
                }
            }
            ExprKind::Unary(_, x) => {
                // `-x`, `~x` bitişiktir; `değil x` sözcüktür.
                if let [op] = self.between(e.span.start, x.span.start)[..] {
                    if !self.src.text[op as usize..].starts_with(Kw::Degil.text()) {
                        self.space.insert(op, (None, Some(0)));
                    }
                }
                self.expr(x)
            }
            ExprKind::Quantity(x, _) => {
                // `9.81<m/sn2>`: baştan sona bitişik.
                for t in self.between(x.span.end, e.span.end) {
                    self.space.insert(t, (Some(0), Some(0)));
                }
                if let Some(close) = self.between(x.span.end, e.span.end).last() {
                    self.space.insert(*close, (Some(0), None));
                }
            }
            ExprKind::TypeArgs(x, ts) => {
                if matches!(ts[..], [TypeExpr::Unit(_)]) {
                    for t in self.between(x.span.end, e.span.end) {
                        self.space.insert(t, (Some(0), Some(0)));
                    }
                }
                // `ad<tam>(…)`: tip argümanları ada bitişiktir.
                if let [open, .., close] = self.between(x.span.end, e.span.end)[..] {
                    self.space.insert(open, (Some(0), Some(0)));
                    self.space.insert(close, (Some(0), None));
                }
                self.expr(x)
            }
            ExprKind::Paren(x) | ExprKind::Field(x, _) | ExprKind::Try(x) | ExprKind::Move(x) | ExprKind::Unsafe(_, x) => self.expr(x),
            ExprKind::Memory(_, args) | ExprKind::Device(_, args) => args.iter().for_each(|a| self.expr(&a.value)),
            ExprKind::Choice(s) | ExprKind::Leave(s) => self.stmt(s),
            ExprKind::Catch(c) => {
                self.expr(&c.subject);
                if c.single.is_none() {
                    // Kollu biçim: kollar 'yakala' satırı ile 'son' arasında, bir düzey içeride.
                    let sp = Span { start: c.subject.span.end.saturating_sub(1), end: e.span.end };
                    self.inner(sp);
                }
                let bodies = c.single.iter().chain(c.arms.iter().map(|a| &a.body)).chain(c.default.iter());
                for b in bodies {
                    match b {
                        ArmBody::Value(x) => self.expr(x),
                        ArmBody::Stmt(s) => self.stmt(s),
                    }
                }
            }
            ExprKind::OptChain(x, _, args) => {
                self.expr(x);
                for a in args.iter().flatten() {
                    self.expr(&a.value);
                }
            }
            ExprKind::Binary(_, a, b) => {
                self.infix(a.span, b.span);
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Index(a, b) => {
                self.attached(a.span);
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Range(a, b, _) => {
                self.expr(a);
                self.expr(b);
                // `a-1..=b+1` gibi sıkı yazım olduğu gibi kalır.
                for x in [a, b] {
                    if let ExprKind::Binary(_, l, r) = &x.kind {
                        self.between(l.span.end, r.span.start).iter().for_each(|op| _ = self.space.insert(*op, (None, None)));
                    }
                }
            }
            ExprKind::Fill(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::format;

    #[test]
    fn girinti() {
        let girdi = "eğer x > 1 ise\nyaz(1)\n  yoksa\n        yaz(2)\nson\n";
        assert_eq!(format(girdi).unwrap(), "eğer x > 1 ise\n    yaz(1)\nyoksa\n    yaz(2)\nson\n");
    }

    #[test]
    fn esle_ve_isimsiz() {
        let girdi = "eşle k\n\"a\" =>\nyaz(1)\nyaz(2)\n\"b\" => yaz(3)\nyoksa =>\nyaz(4)\nson\nd.dönüştür(fonksiyon(x: tam) -> tam\ndöndür x\nson)\n";
        let beklenen = "eşle k\n    \"a\" =>\n        yaz(1)\n        yaz(2)\n    \"b\" => yaz(3)\n    yoksa =>\n        yaz(4)\nson\nd.dönüştür(fonksiyon(x: tam) -> tam\n    döndür x\nson)\n";
        assert_eq!(format(girdi).unwrap(), beklenen);
    }

    #[test]
    fn yayilmis_liste_ve_yorum() {
        let girdi = "değişken d = [\n1,\n   2,\n]\n// yorum\n\n\n\nyaz(d)   \n";
        assert_eq!(format(girdi).unwrap(), "değişken d = [\n    1,\n    2,\n]\n// yorum\n\nyaz(d)\n");
    }

    /// Sözcük uyarısı (U013, B2) biçimlemeyi durdurmaz.
    #[test]
    fn uyari_bicimlemeyi_durdurmaz() {
        assert_eq!(
            format("değişken a = 17\neğer a > 1 ise\na = a // 5\nson\n").unwrap(),
            "değişken a = 17\neğer a > 1 ise\n    a = a // 5\nson\n"
        );
        // Hata varsa uyarı nedenini söyler: hatalarla birlikte döner.
        let e = format("değişken a = 17\nyaz(a // 5)\n").unwrap_err();
        assert!(e.iter().any(|d| d.code == "S010") && e.iter().any(|d| d.code == "U013"), "{e:?}");
    }

    /// Tek satırlık girdiler: (bozuk, düzgün).
    #[test]
    fn satir_ici_bosluk() {
        for (girdi, beklenen) in [
            ("değişken x=3", "değişken x = 3"),
            ("x+=a*-b", "x += a * -b"),
            ("yaz( \"a\" ,x )", "yaz(\"a\", x)"),
            ("yaz (d [ 0 ] , d . uzunluk ( ))", "yaz(d[0], d.uzunluk())"),
            ("değişken h:harita<metin,tam> =[ \"a\":1 ]", "değişken h: harita<metin, tam> = [\"a\": 1]"),
            ("yaz(a<b, a>>2, değil (a==b))", "yaz(a < b, a >> 2, değil (a == b))"),
            ("yaz(x   +   1)   // iki  boşluk", "yaz(x + 1)   // iki  boşluk"),
            // Metnin içi, `{…}` dahil, olduğu gibi kalır.
            ("yaz(\"a  ,b={x+1}\"+\"c\")", "yaz(\"a  ,b={x+1}\" + \"c\")"),
        ] {
            let cikti = format(girdi).unwrap();
            assert_eq!(cikti.trim_end(), beklenen);
            assert_eq!(format(&cikti).unwrap(), cikti);
        }
        let dongu = "her x (a+b) içinde\n    yaz(x)\nson\nher i 0..n-1 içinde\n    yaz(i)\nson\n";
        assert_eq!(format(dongu).unwrap(), dongu.replace("a+b", "a + b"));
    }

    /// Çok satırlı metin ve yorumun içi olduğu gibi kalır, ardındaki satırlar düzenlenir.
    #[test]
    fn cok_satirli_metin_ve_yorum() {
        for (girdi, beklenen) in [
            ("yaz(\"bir\n   iki  ,x\n üç\", 1)\n  yaz(2)\n", "yaz(\"bir\n   iki  ,x\n üç\", 1)\nyaz(2)\n"),
            ("/* a /* b */\n  c */\n   // d\n  yaz(1)\n", "/* a /* b */\n  c */\n// d\nyaz(1)\n"),
        ] {
            assert_eq!(format(girdi).unwrap(), beklenen);
        }
    }

    /// Elle hizalanmış sütun korunur; komşusu olmayan geniş boşluk bire iner.
    #[test]
    fn hizali_sutun() {
        let hizali = "sabit a    = 1\nsabit uzun = 2\nsabit üç   = 3\n";
        assert_eq!(format(hizali).unwrap(), hizali);
        assert_eq!(format("sabit a    = 1\nyaz(a)\n").unwrap(), "sabit a = 1\nyaz(a)\n");
    }

    #[test]
    fn devam_satiri_ve_yorum() {
        let girdi = "değişken a = d\n.sırala()\neğer a == b veya\na == c ise\n/* iç\n   satır */\nyaz(1)\nson\neşle k\n1 =>\n// yorum\nyaz(2)\nson\n";
        let beklenen = "değişken a = d\n    .sırala()\neğer a == b veya\n        a == c ise\n    /* iç\n   satır */\n    yaz(1)\nson\neşle k\n    1 =>\n        // yorum\n        yaz(2)\nson\n";
        let cikti = format(girdi).unwrap();
        assert_eq!(cikti, beklenen);
        assert_eq!(format(&cikti).unwrap(), cikti);
    }

    #[test]
    fn degismezlik() {
        // Biçimlenmiş metin yeniden biçimlenince aynı kalmalı.
        let girdi = "yapı A\n    x: tam\n    fonksiyon f(öz) -> tam\n        döndür öz.x\n    son\nson\n";
        assert_eq!(format(girdi).unwrap(), girdi);
    }
}
