//! Biçimlendirici (`entobi biçimle`): girintiyi söz dizimi ağacına göre düzenler.
//!
//! Yalnız satır başı girintisi (4 boşluk) ve satır sonu boşlukları değişir; yorumlar,
//! satır içi düzen ve çok satırlı metinler olduğu gibi kalır. Ardışık boş satırlar bire
//! indirilir. Kural:
//! - Bir bloğun (eğer, döngü, her, fonksiyon, yapı, çeşit, arayüz, eşle, dene, isimsiz
//!   fonksiyon) ilk satırıyla `son` satırı arasındaki satırlar bir düzey içeridedir;
//!   `yoksa` / `yakala` satırları bloğun kendi düzeyindedir.
//! - `eşle` kolunun gövdesi kolun satırından sonra başlıyorsa bir düzey daha içeridedir.
//! - Öğeleri alt satırlara yayılmış çağrı, dizi ve harita sabitlerinin içi bir düzey içeridedir.

use crate::agac::*;
use crate::hata::{Diagnostic, Severity, Source, Span};
use crate::sozcuk::{self, Kw, Tok};
use crate::{cozumleyici, turkce};

/// Kaynağı biçimler. Sözdizimi hatası varsa hataları döndürür.
pub fn format(text: &str) -> Result<String, Vec<Diagnostic>> {
    let text = turkce::normalize(text).into_owned();
    let src = Source::new("", text.clone());
    let (tokens, mut errs) = sozcuk::lex(&text);
    let (prog, perrs) = cozumleyici::parse(tokens.clone());
    errs.extend(perrs);
    // Sözcük uyarısı (U013) biçimlemeyi durdurmaz; hata varsa nedenini söyleyebilir, onlarla döner.
    if errs.iter().any(|e| e.severity == Severity::Error) {
        return Err(errs);
    }
    let n = src.line_count();
    let mut f = Fmt { src: &src, depth: vec![0i32; n + 2] };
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
    let mut out = String::with_capacity(text.len());
    let mut blank_run = 0;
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
        let mut d = f.depth[line];
        // `yoksa`/`yakala` bloğun açıldığı düzeydedir (eşle içindeki `yoksa =>` hariç).
        if let Some(Tok::Kw(Kw::Yoksa | Kw::Yakala)) = &first_tok[line] {
            if next_tok[line] != Some(Tok::FatArrow) {
                d -= 1;
            }
        }
        for _ in 0..d.max(0) {
            out.push_str("    ");
        }
        out.push_str(body.trim_end());
        out.push('\n');
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    Ok(out)
}

struct Fmt<'a> {
    src: &'a Source,
    depth: Vec<i32>,
}

impl Fmt<'_> {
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

    /// Kol gövdesindeki, kolun satırından sonra başlayan deyimler bir düzey içeride.
    fn arm_body(&mut self, body: &Block, arm_line: usize) {
        for s in body {
            let (a, b) = (self.first(s.span()), self.last(s.span()));
            if a > arm_line {
                self.shift(a, b);
            }
            self.stmt(s);
        }
    }

    fn func(&mut self, d: &FnDecl) {
        self.inner(d.span);
        self.block(&d.body);
    }

    /// Alt satırlara yayılmış argüman/öğe listesi: ikinci satırdan kapanışa kadar içeride.
    fn list(&mut self, items: &[&Expr], open_line: usize, close: Span) {
        let spread = items.iter().any(|e| self.first(e.span) > open_line);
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
            ExprKind::Lambda(d) => self.func(d),
            ExprKind::Call(c, args) => {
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
            ExprKind::Unary(_, x)
            | ExprKind::Paren(x)
            | ExprKind::TypeArgs(x, _)
            | ExprKind::Field(x, _)
            | ExprKind::Try(x)
            | ExprKind::Move(x)
            | ExprKind::Unsafe(_, x) => self.expr(x),
            ExprKind::Memory(_, args) | ExprKind::Device(_, args) => args.iter().for_each(|a| self.expr(&a.value)),
            ExprKind::Choice(s) => self.stmt(s),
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
            ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) | ExprKind::Fill(a, b) | ExprKind::Range(a, b, _) => {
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

    #[test]
    fn degismezlik() {
        // Biçimlenmiş metin yeniden biçimlenince aynı kalmalı.
        let girdi = "yapı A\n    x: tam\n    fonksiyon f(öz) -> tam\n        döndür öz.x\n    son\nson\n";
        assert_eq!(format(girdi).unwrap(), girdi);
    }
}
