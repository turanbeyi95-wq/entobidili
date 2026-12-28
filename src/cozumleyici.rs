//! Çözümleyici (parser): simge dizisini AST'ye çevirir.
//!
//! Yöntem: deyimler için özyinelemeli iniş, ifadeler için öncelik tırmanışı.
//! Hata olduğunda satır sonuna kadar atlayıp devam eder; böylece tek seferde
//! birden çok hata raporlanır.

use crate::agac::*;
use crate::denetci::BUILTIN_TYPES;
use crate::hata::{Diagnostic, Span};
use crate::sozcuk::{KEYWORDS, Kw, Tok, Token};
use crate::turkce::ascii_fold;

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    pub errors: Vec<Diagnostic>,
    /// Anahtar kelimeye çevrilen simgelerin yeri ve yazıldıkları hâli.
    fixed: Vec<(usize, String)>,
    /// İç içelik derinliği (ifade + deyim); aşırı derin girdi yığını taşırmasın.
    depth: u32,
    /// Çeşit durumunun alanları okunuyor: `olarak` yazılabilir.
    in_variant: bool,
    /// Tek satırda `eğer … yoksa eğer … son son`: zincir tek `son` ile kapanır, ikincisi dıştaki bloğu kapatmış olabilir.
    spare_end: Option<Span>,
    /// `son` bekleyen bloklar: açan simgenin sırası ve gövdesi. Yalnız hatadan sonra toparlanırken okunur.
    open: Vec<(usize, Body)>,
    /// `outline`; ilk hatada kurulur.
    ends: Vec<End>,
}

/// Bir simgeden sonrası, blok yapısına kaba bakışla.
#[derive(Clone, Copy)]
struct End {
    /// Bu simgenin içinde bulunduğu bloğu kapatan `son`; yoksa `u32::MAX`.
    son: u32,
    /// Ondan önce bloğun kendi `yoksa`sı var mı?
    more: bool,
    /// Satırın kalanında `=>` ya da `son` var mı?
    single: bool,
}

/// Blok gövdesinin biçimi: başlığı bozuk blok buna göre atlanır.
#[derive(Clone, Copy, PartialEq)]
enum Body {
    /// Deyimler.
    Code,
    /// `eşle` ve `yakala` kolları, değer veren `eğer`, tip tanımları: içinde başka bloklar olabilir.
    Other,
    /// `arayüz`: içindeki `fonksiyon` satırlarının gövdesi yoktur.
    Flat,
}

/// İç içe ifade/blok sınırı ve tek ifadedeki işleç zinciri sınırı.
const MAX_DEPTH: u32 = 1000;
const MAX_CHAIN: usize = 10_000;

/// Bu derleyicinin bildiği en yeni dil sürümü (öneri 037); satırı olmayan dosya 1. sürümdür.
const EDITION: i64 = 1;
const EDITION_CODE: &str = "S039";

/// Ayrıştırma sırasında oluşan, satır atlayarak toparlanacak hata.
struct Bail;
type PResult<T> = Result<T, Bail>;

/// Dosya bilinmeyen bir dil sürümüyle mi yazılmış? Öyleyse sözcük hataları dahil öteki tanıların anlamı yoktur.
pub fn unknown_edition(errors: &[Diagnostic]) -> bool {
    matches!(errors, [d] if d.code == EDITION_CODE)
}

pub fn parse(tokens: Vec<Token>) -> (Vec<Stmt>, Vec<Diagnostic>) {
    let (prog, errors, mut again) = parse_tokens(tokens);
    if errors.is_empty() || unknown_edition(&errors) {
        return (prog, errors);
    }
    // Başka dilin deyim sözcüğü (`if`, `let`) varsa asıl hata odur; ondan sonraki yapı hataları onun yankısıdır.
    let mut foreign = crate::yabanci::translate(&mut again);
    let Some(from) = foreign.first().map(|d| d.span.start) else { return (prog, errors) };
    let (prog, rest, _) = parse_tokens(again);
    let echo = |c: &str| matches!(c, "S010" | "S011" | "S012" | "S013" | "S014" | "S015" | "S016" | "S017" | "S022");
    foreign.extend(rest.into_iter().filter(|e| e.span.start < from || !echo(e.code)));
    foreign.sort_by_key(|d| d.span.start);
    (prog, foreign)
}

/// Ağaç, tanılar ve simgelerin yazıldığı hâli.
fn parse_tokens(tokens: Vec<Token>) -> (Vec<Stmt>, Vec<Diagnostic>, Vec<Token>) {
    let mut p = Parser {
        tokens,
        pos: 0,
        errors: Vec::new(),
        fixed: Vec::new(),
        depth: 0,
        in_variant: false,
        spare_end: None,
        open: Vec::new(),
        ends: Vec::new(),
    };
    let prog = p.program();
    for (i, name) in p.fixed {
        p.tokens[i].tok = Tok::Ident(name);
    }
    (prog, p.errors, p.tokens)
}

/// `Eğer`: yalnız ilk harfi büyük yazılmış anahtar kelime.
fn capitalized(name: &str, kw: &str) -> bool {
    let mut c = name.chars();
    c.next().is_some_and(|f| crate::turkce::to_lower(&f.to_string()) + c.as_str() == kw && !kw.starts_with(f))
}

/// Anahtar kelimenin Türkçe harfsiz (`eger`) ya da büyük harfle başlayan (`Eğer`, `Eger`) yazımı.
fn miswritten(name: &str, kw: &str) -> bool {
    let mut c = name.chars();
    let lower = c.next().map_or(String::new(), |f| crate::turkce::to_lower(&f.to_string()) + c.as_str());
    name != kw && ascii_fold(&lower) == ascii_fold(kw)
}

/// Bir blok hangi anahtar kelimelerle bitebilir.
const BLOCK_END: &[Kw] = &[Kw::Son];

impl Parser {
    // ---- simge yardımcıları ----

    fn peek(&self) -> &Tok {
        &self.tokens[self.pos].tok
    }
    fn peek_at(&self, n: usize) -> &Tok {
        &self.tokens[(self.pos + n).min(self.tokens.len() - 1)].tok
    }
    fn span(&self) -> Span {
        self.tokens[self.pos].span
    }
    fn prev_span(&self) -> Span {
        self.tokens[self.pos.saturating_sub(1)].span
    }
    fn advance(&mut self) -> Token {
        let t = self.tokens[self.pos].clone();
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        t
    }
    fn at(&self, t: &Tok) -> bool {
        self.peek() == t
    }
    fn at_kw(&self, k: Kw) -> bool {
        *self.peek() == Tok::Kw(k)
    }
    fn eat(&mut self, t: &Tok) -> bool {
        if self.at(t) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn eat_kw(&mut self, k: Kw) -> bool {
        self.eat(&Tok::Kw(k))
    }
    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Tok::Newline | Tok::Semi) {
            self.advance();
        }
    }
    /// Parantez/köşeli parantez içinde satır sonlarını atla.
    fn nl(&mut self) {
        while matches!(self.peek(), Tok::Newline) {
            self.advance();
        }
    }

    fn error_here(&mut self, msg: impl Into<String>) -> Diagnostic {
        let span = self.span();
        let msg = msg.into();
        let expr = msg.starts_with("ifade bekleniyordu");
        let mut d = Diagnostic::error("S010", msg, span);
        // "eger" gibi Türkçe harfsiz yazılmış anahtar kelime için öneri.
        if let Tok::Ident(name) = self.peek() {
            let folded = ascii_fold(name);
            if let Some((kw, _)) = KEYWORDS.iter().find(|(k, _)| ascii_fold(k) == folded) {
                d = d.suggest(format!("'{name}' yerine anahtar kelime '{kw}' mi demek istediniz?"));
            }
        }
        if self.at(&Tok::LBrace) {
            d = d.note(if expr {
                "Entobi'de süslü parantez kullanılmaz; harita köşeli ayraçla yazılır: [\"elma\": 3, \"armut\": 5], boş harita: [:]"
            } else {
                "Entobi'de bloklar süslü parantezle değil, 'son' ile kapanır"
            });
        }
        d
    }

    fn expect(&mut self, t: Tok, ctx: &str) -> PResult<Span> {
        if self.at(&t) {
            return Ok(self.advance().span);
        }
        if matches!(t, Tok::RParen | Tok::RBracket) && self.at_kw(Kw::Ise) {
            // `yaz(x > 3 ise "a" yoksa "b" son)`
            self.missing_opener(Kw::Ise)?;
        }
        let found = self.peek().describe();
        let d = self.error_here(format!("{ctx} '{}' bekleniyordu, {found} bulundu", t.symbol()));
        self.errors.push(d);
        Err(Bail)
    }

    fn expect_kw(&mut self, k: Kw, ctx: &str) -> PResult<Span> {
        self.fix_ascii_kw_at(k);
        if self.at_kw(k) {
            return Ok(self.advance().span);
        }
        let found = self.peek().describe();
        let mut d = self.error_here(format!("{ctx} '{}' bekleniyordu, {found} bulundu", k.text()));
        if k == Kw::Ise && self.at(&Tok::Colon) {
            d = d.suggest("koşuldan sonra ':' yerine 'ise' yazın: eğer x > 0 ise");
        }
        self.errors.push(d);
        Err(Bail)
    }

    /// Koşuldan sonra 'ise' / 'iken' (T4b, T4d). Satır sonunda eksikse, ':' yazılmışsa ya da 'değil' koşulun
    /// arkasına yazılmışsa tanı makine düzeltmesi taşır ve ayrıştırma bloğa sürer (ardıl S012 çıkmaz).
    fn cond_keyword(&mut self, k: Kw, cond: &Expr, ctx: &str) -> PResult<()> {
        self.fix_ascii_kw_at(k);
        if self.eat_kw(k) {
            return Ok(());
        }
        let word = k.text();
        let form = if k == Kw::Ise { "eğer x > 0 ise" } else { "döngü sayı < 10 iken" };
        let found = self.peek().describe();
        let mut d = self.error_here(format!("{ctx} '{word}' bekleniyordu, {found} bulundu"));
        if self.at_kw(Kw::Degil) && *self.peek_at(1) == Tok::Kw(k) {
            // `eğer x > 3 değil ise`: 'değil' koşulun önüne yazılır.
            let degil = self.advance().span;
            self.advance();
            let compound = matches!(cond.kind, ExprKind::Binary(BinOp::And | BinOp::Or, ..));
            let (open, close) = if compound { ("değil (", ")") } else { ("değil ", "") };
            d = d
                .note("'değil' koşulun önüne yazılır: eğer değil x > 3 ise")
                .suggest("'değil'i koşulun başına alın")
                .fix(Span { start: cond.span.end, end: degil.end }, close)
                .fix(Span { start: cond.span.start, end: cond.span.start }, open);
            self.errors.push(d);
            return Ok(());
        }
        if self.at(&Tok::Colon) {
            let colon = self.advance().span;
            let gap = if colon.start == cond.span.end { " " } else { "" };
            d = d.suggest(format!("koşuldan sonra ':' yerine '{word}' yazın: {form}")).fix(colon, format!("{gap}{word}"));
            self.errors.push(d);
            return Ok(());
        }
        if matches!(self.peek(), Tok::Newline) {
            d = d.suggest(format!("biçim: {form}")).fix(Span { start: cond.span.end, end: cond.span.end }, format!(" {word}"));
            if k == Kw::Iken {
                d = d.note("sonsuz döngü için yalnız 'döngü' yazılır");
            }
            self.errors.push(d);
            return Ok(());
        }
        d = d.suggest(format!("biçim: {form}"));
        self.errors.push(d);
        Err(Bail)
    }

    fn ident(&mut self, ctx: &str) -> PResult<Name> {
        match self.peek().clone() {
            Tok::Ident(text) => {
                let span = self.advance().span;
                Ok(Name { text, span })
            }
            Tok::Kw(k) => {
                let span = self.span();
                let word = k.text();
                let d = Diagnostic::error("S011", format!("'{word}' bir anahtar kelimedir, {ctx} olarak kullanılamaz"), span)
                    .label("ayrılmış kelime")
                    .note("anahtar kelimeler değişken, fonksiyon ya da tip adı olamaz; bir harf farklı ad serbesttir")
                    .suggest(format!("'{word}_değeri' ya da '{word}1' gibi farklı bir ad deneyin"));
                self.errors.push(d);
                self.advance();
                // Ardından tanımın gerisi geliyorsa sözcük ad sayılıp okunur: gövde ve 'son' yankı hatası vermez.
                let named = match ctx {
                    "fonksiyon adı" | "yöntem adı" => matches!(self.peek(), Tok::LParen | Tok::Lt),
                    "değişken adı" | "sabit adı" => matches!(self.peek(), Tok::Colon | Tok::Assign),
                    "parametre adı" | "alan adı" => self.at(&Tok::Colon),
                    "yapı adı" | "çeşit adı" | "arayüz adı" => matches!(self.peek(), Tok::Newline | Tok::Lt | Tok::LParen),
                    "alan ya da yöntem adı" => true,
                    _ => false,
                };
                if named { Ok(Name { text: word.to_string(), span }) } else { Err(Bail) }
            }
            _ => {
                let found = self.peek().describe();
                let d = self.error_here(format!("{ctx} bekleniyordu, {found} bulundu"));
                self.errors.push(d);
                Err(Bail)
            }
        }
    }

    /// Hata sonrası toparlanma: satır sonuna kadar atla.
    fn synchronize(&mut self) {
        while !matches!(self.peek(), Tok::Newline | Tok::Semi | Tok::Eof) {
            // Blok sonlarında dur; böylece dıştaki blok 'son'unu kaybetmeyiz.
            if matches!(self.peek(), Tok::Kw(Kw::Son)) {
                return;
            }
            self.advance();
        }
    }

    /// Deyim sonu: satır sonu, ';', dosya sonu ya da blok kapatan kelime.
    fn end_of_stmt(&mut self) -> PResult<()> {
        match self.peek() {
            Tok::Newline | Tok::Semi => {
                self.advance();
                Ok(())
            }
            Tok::Eof => Ok(()),
            Tok::Kw(Kw::Son | Kw::Yoksa | Kw::Yakala) => Ok(()),
            _ => {
                if self.bare_call() {
                    return self.end_of_stmt();
                }
                if let Tok::Kw(k @ (Kw::Ise | Kw::Iken)) = *self.peek() {
                    return self.missing_opener(k);
                }
                let found = self.peek().describe();
                let d = self.error_here(format!("deyim burada bitmeliydi, {found} bulundu"));
                // `değişken x = 3,14`
                let near = |i: usize| self.tokens.get(i).filter(|t| matches!(t.tok, Tok::Int(_)));
                let comma = self.tokens[self.pos].span;
                let decimal = matches!(self.peek(), Tok::Comma)
                    && self.pos.checked_sub(1).and_then(near).is_some_and(|t| t.span.end == comma.start)
                    && near(self.pos + 1).is_some_and(|t| t.span.start == comma.end);
                let d = if decimal {
                    d.suggest("ondalık sayı virgülle değil noktayla yazılır (3.14)").fix(comma, ".")
                } else {
                    d.note("her deyim ayrı satıra yazılır (aynı satırda ayırmak için ';')")
                };
                self.errors.push(d);
                Err(Bail)
            }
        }
    }

    /// `x > 3 ise`, `sayı < 10 iken`: koşulun önündeki `eğer` ya da `döngü` unutulmuş.
    fn missing_opener(&mut self, k: Kw) -> PResult<()> {
        // Koşulun başı: satır başı ya da kapsayan ayraçtan, virgülden, atamadan, `döndür`den sonrası.
        let (mut at, mut depth, mut line) = (self.pos, 0, false);
        while at > 0 && !line {
            match self.tokens[at - 1].tok {
                Tok::RParen | Tok::RBracket => depth += 1,
                Tok::LParen | Tok::LBracket if depth > 0 => depth -= 1,
                Tok::LParen | Tok::LBracket => break,
                Tok::Assign | Tok::Comma | Tok::FatArrow | Tok::Kw(Kw::Dondur) if depth == 0 => break,
                Tok::Newline | Tok::Semi => {
                    line = true;
                    break;
                }
                _ => {}
            }
            at -= 1;
        }
        line |= at == 0;
        // `yoksa` satır başında da olsa koşul ondan sonra başlar.
        at += (line && self.tokens[at].tok == Tok::Kw(Kw::Yoksa)) as usize;
        self.opener_error(k, at);
        self.open.push((at, if line { Body::Code } else { Body::Other }));
        Err(Bail)
    }

    fn opener_error(&mut self, k: Kw, at: usize) {
        let word = if k == Kw::Ise { "eğer" } else { "döngü" };
        let start = self.tokens[at].span.start;
        let d = Diagnostic::error("S022", format!("koşulun önünde '{word}' eksik"), Span { start, end: self.prev_span().end })
            .suggest(format!("koşulun önüne '{word}' yazın"))
            .fix(Span { start, end: start }, format!("{word} "));
        self.errors.push(d);
    }

    /// `yoksa x > 3 ise`: `eğer` unutulmuş. Hata yazılır, koşul yazılmış gibi okunur. `yoksa ? eğer x > 3 ise`: fazlalık atlanır.
    fn else_without_if(&mut self) -> bool {
        let junk =
            |t: &Tok| !matches!(t, Tok::Newline | Tok::Ident(_) | Tok::Kw(_) | Tok::Int(_) | Tok::LParen | Tok::LBracket | Tok::Minus);
        if let Some(n) = (1..3).find(|&n| *self.peek_at(n) == Tok::Kw(Kw::Eger))
            && (0..n).all(|k| junk(self.peek_at(k)))
        {
            let found = self.peek().describe();
            let d = self.error_here(format!("'yoksa' sonrası 'eğer' ya da kolun kendisi bekleniyordu, {found} bulundu"));
            self.errors.push(d);
            self.pos += n + 1;
            return true;
        }
        let line = self.tokens[self.pos..].iter().take_while(|t| t.tok != Tok::Newline);
        let Some(n) = line.take_while(|t| !matches!(t.tok, Tok::Kw(Kw::Eger | Kw::Son))).position(|t| t.tok == Tok::Kw(Kw::Ise)) else {
            return false;
        };
        let at = self.pos;
        self.pos += n;
        self.opener_error(Kw::Ise, at);
        self.pos = at;
        true
    }

    /// `yaz "Kaldı"`: bilinen fonksiyonun ya da yöntemin ardından ayraçsız değer. Hata yazılır, değerler okunup geçilir.
    fn bare_call(&mut self) -> bool {
        let value = match self.peek() {
            Tok::Str(_) | Tok::StrBegin(_) | Tok::Int(_) | Tok::Char(_) | Tok::Float(_) | Tok::Ident(_) => true,
            Tok::Kw(k) => matches!(k, Kw::Dogru | Kw::Yanlis | Kw::Yok | Kw::Degil),
            _ => false,
        };
        let before = |i: usize| self.pos.checked_sub(i).map(|p| &self.tokens[p].tok);
        let Some(Tok::Ident(name)) = before(1) else { return false };
        if !value {
            return false;
        }
        let globals = &crate::kutuphane::imzalar::GLOBAL_NAMES;
        let written = name.clone();
        // `Yaz "a"`: iki yanlış tek iletide düzelir.
        let small = crate::yabanci::small(name).filter(|s| !globals.contains(&written.as_str()) && globals.contains(&s.as_str()));
        let cased = small.is_some();
        let name = small.unwrap_or(written);
        // `oku` değer almaz: `oku "Ad: "` ayraçla da düzelmez, sorunun nereye yazılacağı söylenir.
        let hint = crate::yabanci::call_hint(if name == "oku" { "girdi" } else { &name });
        let known = matches!(before(2), Some(Tok::Dot))
            || globals.contains(&name.as_str())
            || hint.is_some()
            || self.tokens.windows(2).any(|w| w[0].tok == Tok::Kw(Kw::Fonksiyon) && w[1].tok == Tok::Ident(name.clone()));
        if !known {
            return false;
        }
        let (at, start) = (self.prev_span(), self.span());
        let print = hint == Some(crate::yabanci::PRINT);
        let right = if print { "yaz" } else { &name };
        let plain = match self.peek() {
            Tok::Str(s) if !s.contains(['"', '\\', '\n', '{']) => Some(format!("\"{s}\"")),
            Tok::Int(n) => Some(n.to_string()),
            Tok::Ident(w) => Some(w.clone()),
            _ => None,
        };
        let n = self.errors.len();
        let mut count = 0;
        let mut read = self.expr().is_ok();
        while read && self.eat(&Tok::Comma) {
            count += 1;
            read = self.expr().is_ok();
        }
        self.errors.truncate(n);
        let end = self.prev_span();
        let whole = read && matches!(self.peek(), Tok::Newline | Tok::Semi | Tok::Eof | Tok::Kw(Kw::Son | Kw::Yoksa | Kw::Yakala));
        let shown = plain.filter(|_| whole && count == 0 && end == start).unwrap_or("...".into());
        let mut d =
            Diagnostic::error("S035", format!("'{name}' çağrılırken değer ayraç içinde yazılır"), at.to(if whole { end } else { start }))
                .label("ayraç eksik")
                .suggest(match hint {
                    Some(h) if !print => h.to_string(),
                    _ => format!("{right}({shown})"),
                });
        if whole && (hint.is_none() || print) {
            d = d.fix(Span { start: at.start, end: start.start }, format!("{right}("));
            d = d.fix(Span { start: end.end, end: end.end }, ")");
        }
        self.errors.push(if cased { d.note(format!("büyük ve küçük harf ayrıdır: '{name}'")) } else { d });
        if !whole {
            self.synchronize();
        }
        true
    }

    // ---- deyimler ----

    fn program(&mut self) -> Vec<Stmt> {
        let mut out = Vec::new();
        self.skip_newlines();
        if self.at_edition() && !self.edition() {
            return out;
        }
        self.skip_newlines();
        while !self.at(&Tok::Eof) {
            if self.at_kw(Kw::Son) {
                let d = Diagnostic::error("S012", "fazladan 'son'", self.span());
                self.errors.push(match self.spare_end.take() {
                    Some(at) => Diagnostic::error("S012", "fazladan 'son'", at)
                        .label("'eğer' bir önceki 'son' ile kapandı; bu, dıştaki bloğu kapatıyor")
                        .secondary(self.span(), "bu yüzden buradaki 'son' boşta kaldı")
                        .note("'yoksa eğer' yeni blok açmaz: bütün zincir tek 'son' ile biter")
                        .suggest("ikinci 'son'u silin"),
                    None => d.label("bu 'son' hiçbir bloğu kapatmıyor").suggest("bu satırı silin ya da açık blokları kontrol edin"),
                });
                self.advance();
                self.skip_newlines();
                continue;
            }
            self.stmt_into(&mut out);
            self.skip_newlines();
        }
        out
    }

    /// `entobi 1` (öneri 037): `entobi` yalnız ardında sayı varken özeldir.
    fn at_edition(&self) -> bool {
        matches!(self.peek(), Tok::Ident(n) if n == "entobi")
            && matches!(self.peek_at(1), Tok::Int(_) | Tok::Float(_))
            && matches!(self.peek_at(2), Tok::Newline | Tok::Semi | Tok::Eof)
    }

    /// Dil sürümü satırını okur. Bilinmeyen sürümde `false`: dosyanın geri kalanı bu derleyicinin kurallarıyla okunmaz.
    fn edition(&mut self) -> bool {
        let start = self.advance().span;
        let n = self.advance();
        if n.tok == Tok::Int(EDITION) {
            return true;
        }
        let sp = start.to(n.span);
        self.errors.push(match n.tok {
            Tok::Int(v) if v > EDITION => Diagnostic::error(EDITION_CODE, format!("dosya Entobi dilinin {v}. sürümüyle yazılmış"), sp)
                .label(format!("bu derleyici {EDITION}. sürüme kadar bilir"))
                .suggest("Entobi'yi yenileyin"),
            _ => Diagnostic::error(EDITION_CODE, "dil sürümü 1'den başlayan bir tam sayıdır", sp)
                .label("Entobi'nin yayın numarası değil, dilin sürümü yazılır")
                .suggest(format!("'entobi {EDITION}' yazın ya da satırı silin"))
                .fix(sp, format!("entobi {EDITION}")),
        });
        false
    }

    /// `closers` içindeki kelimelerden biri görülene kadar deyim okur.
    fn block(&mut self, closers: &[Kw]) -> Block {
        let mut out = Vec::new();
        self.skip_newlines();
        loop {
            self.fix_ascii_keyword();
            match self.peek() {
                Tok::Eof => break,
                Tok::Kw(k) if closers.contains(k) => break,
                _ => {}
            }
            self.stmt_into(&mut out);
            self.skip_newlines();
        }
        out
    }

    /// Bloğu kapatan 'son'u bekler; yoksa bloğun açıldığı yeri gösterir.
    fn close_block(&mut self, opener: &str, open_span: Span) -> PResult<Span> {
        if let Some(i) = self.open.iter().rposition(|&(at, _)| self.tokens[at].span.start == open_span.start) {
            self.open.truncate(i);
        }
        if self.at_kw(Kw::Son) {
            // Aynı satırda açılan blok bu 'son'u gerçekten istiyordu.
            let line = self.tokens[..self.pos].iter().rev().take_while(|t| t.tok != Tok::Newline);
            if self.spare_end == Some(self.span()) && line.last().is_some_and(|t| t.span.start <= open_span.start) {
                self.spare_end = None;
            }
            return Ok(self.advance().span);
        }
        let found = self.peek().describe();
        let d = Diagnostic::error("S013", format!("'{opener}' bloğu kapatılmadı"), self.span())
            .label(format!("'son' bekleniyordu, {found} bulundu"))
            .secondary(open_span, format!("'{opener}' burada açıldı"))
            .suggest(format!("'{opener}' bloğunun sonuna 'son' yazın"));
        self.errors.push(d);
        Err(Bail)
    }

    fn enter(&mut self) -> PResult<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.depth -= 1;
            let d = Diagnostic::error("S025", "çok derin iç içe yapı", self.span())
                .note(format!("en fazla {MAX_DEPTH} düzey iç içe ifade ya da blok yazılabilir"))
                .suggest("iç kısımları ara değişkenlere ya da fonksiyonlara ayırın");
            self.errors.push(d);
            // Kalan girdiyi atla: aynı hatanın binlerce kez tekrarlanmasını önle.
            while !self.at(&Tok::Eof) {
                self.advance();
            }
            return Err(Bail);
        }
        Ok(())
    }

    /// `açık` bildirim ön eki mi? Bağlama duyarlıdır: başka yerde sıradan addır (öneri 002, 4.4).
    fn at_public_prefix(&self) -> bool {
        matches!(self.peek(), Tok::Ident(w) if w == "açık")
            && (matches!(self.peek_at(1), Tok::Kw(Kw::Fonksiyon | Kw::Yapi | Kw::Cesit | Kw::Arayuz | Kw::Sabit | Kw::Degisken))
                || self.at_bits(1)
                || self.at_unique(1)
                || self.at_unsafe_fn(1))
    }

    /// `kopyasız yapı …` (öneri 006); `kopyasız` başka yerde sıradan addır.
    fn at_unique(&self, n: usize) -> bool {
        matches!(self.peek_at(n), Tok::Ident(w) if w == "kopyasız") && matches!(self.peek_at(n + 1), Tok::Kw(Kw::Yapi))
    }

    /// `taşı d`, `taşı öz`; `taşı(…)` ve `m.taşı` sıradan addır.
    fn at_move(&self) -> bool {
        matches!(self.peek(), Tok::Ident(w) if w == "taşı") && matches!(self.peek_at(1), Tok::Ident(_) | Tok::Kw(Kw::Oz))
    }

    /// `güvensiz fonksiyon …`; `güvensiz` başka yerde sıradan addır.
    fn at_unsafe_fn(&self, n: usize) -> bool {
        matches!(self.peek_at(n), Tok::Ident(w) if w == "güvensiz") && matches!(self.peek_at(n + 1), Tok::Kw(Kw::Fonksiyon))
    }

    /// `ister koşul` / `sağlar koşul` (öneri 008). Bağlama duyarlıdır: ardından ifade başlar; `ister(x)` çağrıdır, `ister (x) > 0` değil.
    fn at_contract(&self) -> bool {
        let gap = self.tokens[self.pos].span.end < self.tokens[(self.pos + 1).min(self.tokens.len() - 1)].span.start;
        matches!(self.peek(), Tok::Ident(w) if w == "ister" || w == "sağlar")
            && match self.peek_at(1) {
                Tok::Ident(_) | Tok::Int(_) | Tok::Char(_) | Tok::Float(_) | Tok::Str(_) => true,
                Tok::Kw(k) => matches!(k, Kw::Degil | Kw::Dogru | Kw::Yanlis | Kw::Oz | Kw::Eger),
                Tok::LParen => gap,
                _ => false,
            }
    }

    /// `fonksiyon …` ya da `güvensiz fonksiyon …` bildirimi.
    fn any_fn_decl(&mut self, method: bool) -> PResult<FnDecl> {
        let unsafe_ = self.at_unsafe_fn(0);
        if unsafe_ {
            self.advance();
        }
        let mut f = self.fn_decl(method)?;
        f.unsafe_ = unsafe_;
        Ok(f)
    }

    /// Yapı, çeşit ya da arayüz gövdesinde `açık fonksiyon …` ya da `açık ad: tip`.
    /// `açık: tip` adı 'açık' olan alandır, `açık(x: tam)` adı 'açık' olan durumdur.
    fn at_member_public_prefix(&self) -> bool {
        matches!(self.peek(), Tok::Ident(w) if w == "açık") && matches!(self.peek_at(1), Tok::Kw(Kw::Fonksiyon) | Tok::Ident(_))
    }

    /// `açık fonksiyon`, `açık yapı`, `açık çeşit`, `açık arayüz`, `açık sabit`.
    fn public_decl(&mut self) -> PResult<Stmt> {
        let kw = self.advance().span; // açık
        if self.at_kw(Kw::Degisken) {
            let d = Diagnostic::error("S027", "'açık' değişkene uygulanamaz", kw)
                .note("kütüphane modülünde değişken olamaz; dışa tanımlar ve skaler sabitler açılır")
                .suggest("değişmeyen bir değerse 'açık sabit AD = 1'; değişen durumu bir fonksiyonun döndürdüğü değerde tutun");
            self.errors.push(d);
            return self.statement_inner();
        }
        let mut st = self.statement_inner()?;
        match &mut st {
            Stmt::Fn(f) => f.public = true,
            Stmt::Struct(d) => d.public = true,
            Stmt::Enum(d) => d.public = true,
            Stmt::Interface(d) => d.public = true,
            Stmt::Let { public, .. } => *public = true,
            _ => {}
        }
        Ok(st)
    }

    fn statement(&mut self) -> PResult<Stmt> {
        self.enter()?;
        let r = self.statement_inner();
        self.depth -= 1;
        r
    }

    fn statement_inner(&mut self) -> PResult<Stmt> {
        self.fix_ascii_keyword();
        if self.at_public_prefix() {
            return self.public_decl();
        }
        let start = self.span();
        if self.at_edition() {
            self.advance();
            let sp = start.to(self.advance().span);
            let d = Diagnostic::error("S040", "dil sürümü dosyanın ilk satırında yazılır", sp).suggest("satırı en başa taşıyın");
            self.errors.push(d);
            return Err(Bail);
        }
        if self.at_bits(0) {
            return self.bits_decl();
        }
        if self.at_unique(0) {
            self.advance();
            let mut st = self.struct_decl()?;
            if let Stmt::Struct(d) = &mut st {
                d.unique = true;
            }
            return Ok(st);
        }
        let stmt = match self.peek().clone() {
            Tok::Kw(Kw::Degisken) | Tok::Kw(Kw::Sabit) => {
                let constant = self.at_kw(Kw::Sabit);
                self.advance();
                let name = self.ident(if constant { "sabit adı" } else { "değişken adı" })?;
                let ty = if self.eat(&Tok::Colon) { Some(self.type_expr()?) } else { None };
                if !self.at(&Tok::Assign) {
                    let mut d = self
                        .error_here(format!("'{}' için başlangıç değeri bekleniyordu", name.text))
                        .note("Entobi'de her değişken tanımlanırken bir değer alır");
                    // T4a: öneri tipe uysun (`metin` → `""`, `T?` → `yok`, `dizi<T>` → `[]`); tip yoksa örnek kalır.
                    let kw = if constant { "sabit" } else { "değişken" };
                    match ty.as_ref().map(|t| (t, empty_value(t))) {
                        Some((t, Some(v))) if matches!(self.peek(), Tok::Newline | Tok::Semi | Tok::Eof) => {
                            d = d
                                .suggest(format!("tipin sonuna boş başlangıç değerini ekleyin: = {v}"))
                                .fix(Span { start: t.span().end, end: t.span().end }, format!(" = {v}"));
                        }
                        Some(_) => d = d.suggest(format!("biçim: {kw} {}: Tip = değer", name.text)),
                        None => d = d.suggest(format!("örnek: {kw} {} = 0 (tip yazarsanız: {kw} {}: metin = \"\")", name.text, name.text)),
                    }
                    self.errors.push(d);
                    return Err(Bail);
                }
                self.advance();
                // Öneri 007: `değişken g = başlat f(x)`; ağaçta `<başlat>(f(x))`.
                let task = matches!(self.peek(), Tok::Ident(w) if w == "başlat") && matches!(self.peek_at(1), Tok::Ident(_));
                let kw = task.then(|| self.advance().span);
                let mut init = self.expr()?;
                if let Some(kw) = kw {
                    let span = kw.to(init.span);
                    let callee = Expr { kind: ExprKind::Ident("<başlat>".into()), span: kw };
                    let arg = Arg { name: None, value: init, inout: None };
                    init = Expr { kind: ExprKind::Call(Box::new(callee), vec![arg]), span };
                }
                let span = start.to(init.span);
                Stmt::Let { name, constant, inout: false, ty, init, span, public: false }
            }
            Tok::Ident(ref s) if s == "değiştir" && matches!(self.peek_at(1), Tok::Ident(_)) && *self.peek_at(2) == Tok::Assign => {
                // `değiştir m = h[k]`: yerel ödünç bağlama (öneri 005, S-8).
                self.advance();
                let name = self.ident("değişken adı")?;
                self.advance();
                let init = self.expr()?;
                let span = start.to(init.span);
                Stmt::Let { name, constant: false, inout: true, ty: None, init, span, public: false }
            }
            Tok::Kw(Kw::Eger) => return self.if_stmt(),
            Tok::Kw(Kw::Iken) => {
                let d = Diagnostic::error("S022", "'iken' koşuldan sonra yazılır", start)
                    .suggest("koşullu döngü biçimi: döngü sayı < 10 iken ... son");
                self.errors.push(d);
                self.advance();
                return Err(Bail);
            }
            Tok::Kw(Kw::Dongu) => {
                self.opened(Body::Code);
                self.advance();
                if matches!(self.peek(), Tok::Newline | Tok::Semi) {
                    // Sonsuz döngü: döngü ... son
                    let body = self.block(BLOCK_END);
                    let end = self.close_block("döngü", start)?;
                    Stmt::Loop { body, span: start.to(end) }
                } else {
                    // Koşullu döngü: döngü koşul iken ... son
                    let cond = self.expr()?;
                    if matches!(cond.kind, ExprKind::Bool(true)) && matches!(self.peek(), Tok::Newline | Tok::Semi) {
                        // T4b: `döngü doğru` sonsuz döngüdür; Entobi'de yalnız `döngü` yazılır. Gövdeyle sürülür.
                        let d = self
                            .error_here("koşullu döngüde koşuldan sonra 'iken' bekleniyordu")
                            .note("sonsuz döngü 'döngü doğru' değil, yalnız 'döngü' yazılır; 'dur' ile çıkılır")
                            .suggest("sonsuz döngü için yalnız: döngü")
                            .fix(Span { start: start.end, end: cond.span.end }, "");
                        self.errors.push(d);
                    } else {
                        self.cond_keyword(Kw::Iken, &cond, "koşullu döngüde koşuldan sonra")?;
                    }
                    let body = self.block(BLOCK_END);
                    let end = self.close_block("döngü", start)?;
                    Stmt::While { cond, body, span: start.to(end) }
                }
            }
            Tok::Kw(Kw::Her) => {
                self.opened(Body::Code);
                self.advance();
                let mut inout = self.at_inout();
                if inout {
                    self.advance();
                }
                let first = self.ident("döngü değişkeni")?;
                let (index, var) = if self.eat(&Tok::Comma) {
                    if inout {
                        let d = self.error_here("'değiştir' öğe değişkeninin önüne yazılır").suggest("biçim: her i, değiştir x d içinde");
                        self.errors.push(d);
                    }
                    inout = self.at_inout();
                    if inout {
                        self.advance();
                    }
                    (Some(first), self.ident("döngü değişkeni")?)
                } else {
                    (None, first)
                };
                let iter = if self.at_kw(Kw::Icinde) {
                    let icinde = self.span();
                    let names = match &index {
                        Some(i) => format!("{}, {}", i.text, var.text),
                        None => var.text.clone(),
                    };
                    let d = self
                        .error_here("'içinde' dolaşılan değerden sonra yazılır")
                        .suggest(format!("biçim: her {names} liste içinde ... son"));
                    self.advance();
                    // Değer de bozuksa asıl tanı yine bu olsun (değerin kendi hatası ardından gelir).
                    let errors_before = self.errors.len();
                    let it = match self.expr() {
                        Ok(it) => it,
                        Err(b) => {
                            self.errors.insert(errors_before, d);
                            return Err(b);
                        }
                    };
                    // T4e: öneri ilk adı da korusun; düzeltme 'içinde'yi değerin arkasına taşır.
                    let d = d
                        .fix(Span { start: icinde.start, end: it.span.start }, "")
                        .fix(Span { start: it.span.end, end: it.span.end }, " içinde");
                    self.errors.push(d);
                    // Düzeltilmiş biçimle devam: sonraki 'içinde' beklenmez.
                    let body = self.block(BLOCK_END);
                    let end = self.close_block("her", start)?;
                    self.end_of_stmt()?;
                    return Ok(Stmt::For { index, var, inout, iter: it, body, span: start.to(end) });
                } else {
                    self.expr()?
                };
                self.fix_ascii_kw_at(Kw::Icinde);
                if !self.at_kw(Kw::Icinde) {
                    let d = self
                        .error_here("'her' döngüsünde dolaşılan değerden sonra 'içinde' bekleniyordu")
                        .suggest(format!("biçim: her {} liste içinde ... son", var.text));
                    self.errors.push(d);
                    return Err(Bail);
                }
                self.advance();
                let body = self.block(BLOCK_END);
                let end = self.close_block("her", start)?;
                Stmt::For { index, var, inout, iter, body, span: start.to(end) }
            }
            Tok::Kw(Kw::Dur) => {
                self.advance();
                Stmt::Break(start)
            }
            Tok::Kw(Kw::Devam) => {
                self.advance();
                Stmt::Continue(start)
            }
            Tok::Kw(Kw::Dondur) => {
                self.advance();
                let value = match self.peek() {
                    Tok::Newline | Tok::Semi | Tok::Eof | Tok::Kw(Kw::Son | Kw::Yoksa) => None,
                    _ => Some(self.expr()?),
                };
                let span = value.as_ref().map_or(start, |v| start.to(v.span));
                Stmt::Return(value, span)
            }
            Tok::Ident(w) if self.at_contract() => {
                let ensures = w == "sağlar";
                self.advance();
                let cond = self.expr()?;
                let span = start.to(cond.span);
                Stmt::Contract { ensures, cond, text: String::new(), span }
            }
            Tok::Kw(Kw::Fonksiyon) if matches!(self.peek_at(1), Tok::Ident(_) | Tok::Kw(_)) => Stmt::Fn(self.fn_decl(false)?),
            Tok::Ident(_) if self.at_unsafe_fn(0) => Stmt::Fn(self.any_fn_decl(false)?),
            Tok::Kw(Kw::Yapi) => return self.struct_decl(),
            Tok::Kw(Kw::Cesit) => return self.enum_decl(),
            Tok::Kw(Kw::Arayuz) => return self.interface_decl(),
            Tok::Kw(Kw::Esle) => return self.match_stmt(),
            // Eski blok biçimi: satırda yalnız 'dene'. Ardından ifade gelirse `dene x` ifadesidir.
            Tok::Kw(Kw::Dene) if matches!(self.peek_at(1), Tok::Newline | Tok::Eof) => {
                self.opened(Body::Code);
                self.advance();
                let body = self.block(&[Kw::Yakala, Kw::Son]);
                if !self.at_kw(Kw::Yakala) {
                    let d = Diagnostic::error("S014", "'dene' bloğunda 'yakala' eksik", self.span())
                        .secondary(start, "'dene' burada açıldı")
                        .suggest("hatayı karşılamak için: yakala hata ... son");
                    self.errors.push(d);
                    return Err(Bail);
                }
                self.advance();
                let var = if let Tok::Ident(_) = self.peek() { Some(self.ident("hata değişkeni")?) } else { None };
                let handler = self.block(BLOCK_END);
                let end = self.close_block("dene", start)?;
                Stmt::Try { body, var, handler, span: start.to(end) }
            }
            Tok::Kw(Kw::Firlat) => {
                self.advance();
                let e = self.expr()?;
                let span = start.to(e.span);
                Stmt::Throw(e, span)
            }
            Tok::Kw(Kw::Kullan) => {
                self.advance();
                let path_start = self.span();
                let path = match self.peek().clone() {
                    Tok::Str(s) => {
                        self.advance();
                        ImportPath::File(s)
                    }
                    Tok::Ident(_) => {
                        // Yalın yol: paket adı ve modül yolu, '/' ile (`standart/json`).
                        // Not: `kullan json` (paket adı eksik) sürücüde düzeltme önerir.
                        let mut parts = vec![self.ident("paket adı")?];
                        while self.eat(&Tok::Slash) {
                            parts.push(self.ident("modül adı")?);
                        }
                        ImportPath::Package(parts)
                    }
                    _ => {
                        let d = self
                            .error_here("'kullan' sonrası modül yolu bekleniyordu")
                            .note("standart modül yalın yazılır, bu projenin dosyası tırnak içinde")
                            .suggest("örnek: kullan standart/json  ya da  kullan \"moduller/para\"");
                        self.errors.push(d);
                        return Err(Bail);
                    }
                };
                let path_span = path_start.to(self.prev_span());
                // `olarak` yalnız burada anahtar kelimedir (öneri 002, 4.2).
                let alias = if matches!(self.peek(), Tok::Ident(w) if w == "olarak") {
                    self.advance();
                    Some(self.ident("modülün erişim adı")?)
                } else {
                    None
                };
                Stmt::Import { path, path_span, alias, span: start.to(self.prev_span()) }
            }
            Tok::Kw(k @ (Kw::Son | Kw::Yoksa | Kw::Yakala | Kw::Ise | Kw::Icinde)) => {
                let d = Diagnostic::error("S015", format!("'{}' burada beklenmiyordu", k.text()), start)
                    .label("bu kelimeyi karşılayan bir blok yok");
                self.errors.push(d);
                self.advance();
                return Err(Bail);
            }
            _ => {
                let target = self.expr()?;
                let op = match self.peek() {
                    Tok::Assign => Some(None),
                    Tok::PlusAssign => Some(Some(BinOp::Add)),
                    Tok::MinusAssign => Some(Some(BinOp::Sub)),
                    Tok::StarAssign => Some(Some(BinOp::Mul)),
                    Tok::SlashAssign => Some(Some(BinOp::Div)),
                    Tok::PercentAssign => Some(Some(BinOp::Mod)),
                    Tok::AmpAssign => Some(Some(BinOp::BitAnd)),
                    Tok::PipeAssign => Some(Some(BinOp::BitOr)),
                    Tok::CaretAssign => Some(Some(BinOp::BitXor)),
                    Tok::ShlAssign => Some(Some(BinOp::Shl)),
                    Tok::Gt if self.shr_at(&Tok::Ge) => {
                        self.advance();
                        Some(Some(BinOp::Shr))
                    }
                    _ => None,
                };
                match op {
                    Some(op) => {
                        self.advance();
                        if !matches!(target.kind, ExprKind::Ident(_) | ExprKind::Index(..) | ExprKind::Field(..)) {
                            let d = Diagnostic::error("S016", "atama hedefi geçersiz", target.span)
                                .label("buna değer atanamaz")
                                .note("atanabilenler: değişken (x), dizi öğesi (d[0]), alan (n.x)");
                            self.errors.push(d);
                            return Err(Bail);
                        }
                        let value = self.expr()?;
                        let span = target.span.to(value.span);
                        Stmt::Assign { target, op, value, span }
                    }
                    None => Stmt::Expr(target),
                }
            }
        };
        self.end_of_stmt()?;
        Ok(stmt)
    }

    /// Deyim başında `eger`, `dongu`, `dondur` gibi Türkçe harfsiz ya da `Eğer`, `Son` gibi büyük harfle yazılmış bir
    /// anahtar kelime varsa hatayı bildirir ve doğru kelime yazılmış gibi devam eder.
    fn fix_ascii_keyword(&mut self) {
        let Tok::Ident(name) = self.peek().clone() else { return };
        let Some(&(k, kw)) = KEYWORDS.iter().find(|(k, _)| miswritten(&name, k)) else { return };
        // Atama, çağrı, alan erişimi ya da indeksleme ise gerçek bir ad olabilir. Satır sonu da
        // (tek başına değişken adı), yalnız tek başına satır olabilen anahtar kelimeler hariç:
        // `dongu` (sonsuz döngü), `dondur` (değersiz dönüş) ve `Son` (telefon klavyesi satır başını büyütür).
        let line_end = matches!(self.peek_at(1), Tok::Newline | Tok::Eof | Tok::Semi);
        if matches!(
            self.peek_at(1),
            Tok::Assign
                | Tok::PlusAssign
                | Tok::MinusAssign
                | Tok::StarAssign
                | Tok::SlashAssign
                | Tok::PercentAssign
                | Tok::LParen
                | Tok::Dot
                | Tok::LBracket
        ) || (line_end && !matches!(kw, Kw::Dongu | Kw::Dondur) && !capitalized(&name, k))
        {
            return;
        }
        self.replace_ascii_keyword(kw);
    }

    /// Şu anki simge, `kw` anahtar kelimesinin Türkçe harfsiz yazımıysa (`icinde`, `degil`)
    /// hata yazar ve simgeyi anahtar kelimeye çevirir (ayrıştırma zincirleme hata vermeden sürer).
    fn fix_ascii_kw_at(&mut self, kw: Kw) -> bool {
        let Tok::Ident(name) = self.peek() else { return false };
        if !miswritten(name, kw.text()) {
            return false;
        }
        self.replace_ascii_keyword(kw);
        true
    }

    fn replace_ascii_keyword(&mut self, kw: Kw) {
        let Tok::Ident(name) = self.peek().clone() else { return };
        let d = Diagnostic::error("S024", format!("'{name}' yerine '{}' yazılmalı", kw.text()), self.span())
            .label(if capitalized(&name, kw.text()) { "küçük harfle yazılır" } else { "Türkçe harfler eksik" })
            .note("anahtar kelimeler küçük harfle ve Türkçe harfleriyle birebir yazılır")
            .fix(self.span(), kw.text());
        self.errors.push(d);
        self.tokens[self.pos].tok = Tok::Kw(kw);
        self.fixed.push((self.pos, name));
    }

    fn if_stmt(&mut self) -> PResult<Stmt> {
        self.opened(Body::Code);
        let start = self.advance().span; // eğer
        let mut branches = Vec::new();
        let mut otherwise = None;
        let cond = self.expr()?;
        self.cond_keyword(Kw::Ise, &cond, "koşuldan sonra")?;
        let body = self.block(&[Kw::Yoksa, Kw::Son]);
        branches.push((cond, body));
        loop {
            if self.at_kw(Kw::Yoksa) {
                self.advance();
                if self.eat_kw(Kw::Eger) || self.else_without_if() {
                    let cond = self.expr()?;
                    self.cond_keyword(Kw::Ise, &cond, "koşuldan sonra")?;
                    let body = self.block(&[Kw::Yoksa, Kw::Son]);
                    branches.push((cond, body));
                    continue;
                }
                let body = self.block(&[Kw::Yoksa, Kw::Son]);
                if self.at_kw(Kw::Yoksa) {
                    let d = Diagnostic::error("S017", "'yoksa' bloğundan sonra başka 'yoksa' gelemez", self.span())
                        .suggest("ara koşullar için 'yoksa eğer ... ise' kullanın ve düz 'yoksa'yı en sona koyun");
                    self.errors.push(d);
                    return Err(Bail);
                }
                otherwise = Some(body);
            }
            break;
        }
        let end = self.close_block("eğer", start)?;
        self.end_of_stmt()?;
        Ok(Stmt::If { branches, otherwise, span: start.to(end) })
    }

    /// `değiştir` niteleyicisi mi? Bağlama duyarlı: ardından bir ad (ya da `öz`) gelmeli; `s.değiştir(...)`
    /// yöntemi ve `değiştir(...)` çağrısı ad olarak kalır.
    fn at_inout(&self) -> bool {
        matches!(self.peek(), Tok::Ident(s) if s == "değiştir") && matches!(self.peek_at(1), Tok::Ident(_) | Tok::Kw(Kw::Oz))
    }

    fn params(&mut self, allow_self: bool) -> PResult<(bool, bool, bool, Span, Vec<Param>)> {
        self.expect(Tok::LParen, "parametre listesi için")?;
        self.nl();
        let mut has_self = false;
        let mut self_inout = false;
        let mut self_span = Span::default();
        let mut params = Vec::new();
        if allow_self && self.at_inout() && matches!(self.peek_at(1), Tok::Kw(Kw::Oz)) {
            self.advance();
            self_inout = true;
        }
        let self_moved = allow_self && self.at_move() && matches!(self.peek_at(1), Tok::Kw(Kw::Oz));
        if self_moved {
            self.advance();
        }
        if allow_self && self.at_kw(Kw::Oz) {
            self_span = self.advance().span;
            has_self = true;
            self.nl();
            if self.eat(&Tok::Comma) {
                self.nl();
            } else if !self.at(&Tok::RParen) {
                let d = self.error_here("'öz' sonrası ',' ya da ')' bekleniyordu");
                self.errors.push(d);
                return Err(Bail);
            }
        }
        while !self.at(&Tok::RParen) {
            let inout = self.at_inout();
            let moved = !inout && self.at_move();
            if inout || moved {
                self.advance();
            }
            if self.at_kw(Kw::Oz) && matches!(self.peek_at(1), Tok::Comma | Tok::RParen) {
                // Hata yazılır, 'öz' yokmuş gibi sürer.
                let d = Diagnostic::error("S011", "'öz' yalnız bir tipin yöntemlerinde ve ilk sırada yazılır", self.span())
                    .label("burada hangi değeri göstereceği belli değil")
                    .note("yöntem, 'yapı', 'çeşit' ya da 'arayüz' bloğunun içine yazılan fonksiyondur")
                    .suggest("fonksiyonu tipin içine taşıyın ya da parametreye ad ve tip verin: a: TipAdı");
                self.errors.push(d);
                self.advance();
                self.nl();
                if !self.eat(&Tok::Comma) {
                    break;
                }
                self.nl();
                continue;
            }
            let name = self.ident("parametre adı")?;
            if matches!(self.peek(), Tok::Comma | Tok::RParen | Tok::Assign) {
                // Tip yazılmış gibi sürer: gövde ve 'son' yankı hatası vermez (S010 denetimi zaten durdurur).
                let d = Diagnostic::error("S010", format!("'{}' parametresinin tipi belirtilmeli", name.text), name.span)
                    .label("tipi yok")
                    .suggest(format!("örnek: {}: tam", name.text));
                self.errors.push(d);
                let ty = TypeExpr::Named(Name { text: "tam".into(), span: name.span });
                let default = if self.eat(&Tok::Assign) { Some(self.expr()?) } else { None };
                params.push(Param { name, ty, default, inout, moved, outer: None });
                self.nl();
                if !self.eat(&Tok::Comma) {
                    break;
                }
                self.nl();
                continue;
            }
            if !self.at(&Tok::Colon) {
                let d = self
                    .error_here(format!("'{}' parametresinin tipi belirtilmeli", name.text))
                    .suggest(format!("örnek: {}: tam", name.text));
                self.errors.push(d);
                return Err(Bail);
            }
            self.advance();
            let ty = self.type_expr()?;
            let outer = if self.in_variant { self.outer_name()? } else { None };
            let default = if self.eat(&Tok::Assign) { Some(self.expr()?) } else { None };
            params.push(Param { name, ty, default, inout, moved, outer });
            self.nl();
            if !self.eat(&Tok::Comma) {
                break;
            }
            self.nl();
        }
        self.nl();
        self.expect(Tok::RParen, "parametre listesini kapatmak için")?;
        Ok((has_self, self_inout, self_moved, self_span, params))
    }

    /// İsteğe bağlı genel tip parametreleri ve kısıtları: `<T, U: Sıralanabilir ve Konuşan>`
    fn type_params(&mut self) -> PResult<(Vec<Name>, Vec<Vec<Name>>)> {
        let (mut out, mut bounds) = (Vec::new(), Vec::new());
        if self.eat(&Tok::Lt) {
            loop {
                out.push(self.ident("tip parametresi adı")?);
                let mut needs = Vec::new();
                if self.eat(&Tok::Colon) {
                    needs.push(self.qualified("kısıt adı")?);
                    while self.eat_kw(Kw::Ve) {
                        needs.push(self.qualified("kısıt adı")?);
                    }
                }
                bounds.push(needs);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            self.expect(Tok::Gt, "tip parametrelerini kapatmak için")?;
        }
        Ok((out, bounds))
    }

    /// `Ad` ya da `modül.Ad`
    fn qualified(&mut self, what: &str) -> PResult<Name> {
        let n = self.ident(what)?;
        if !self.at(&Tok::Dot) || !matches!(self.peek_at(1), Tok::Ident(_)) {
            return Ok(n);
        }
        self.advance();
        let t = self.ident(what)?;
        Ok(Name { text: format!("{}.{}", n.text, t.text), span: n.span.to(t.span) })
    }

    fn fn_decl(&mut self, method: bool) -> PResult<FnDecl> {
        self.opened(Body::Code);
        let start = self.advance().span; // fonksiyon
        let name = self.ident("fonksiyon adı")?;
        let (type_params, bounds) = self.type_params()?;
        let (has_self, self_inout, self_moved, self_span, params) = self.params(method)?;
        let ret = if self.eat(&Tok::Arrow) { Some(self.type_expr()?) } else { None };
        let throws = self.throws_clause()?;
        let body = self.block(BLOCK_END);
        let end = self.close_block("fonksiyon", start)?;
        Ok(FnDecl {
            short: false,
            name,
            type_params,
            bounds,
            has_self,
            self_inout,
            self_moved,
            self_span,
            params,
            ret,
            throws,
            body,
            span: start.to(end),
            public: false,
            unsafe_: false,
        })
    }

    /// İmzadaki `fırlatır H` (öneri 001). Tipsiz `fırlatır` 1. aşamada yazılamaz.
    fn throws_clause(&mut self) -> PResult<Option<TypeExpr>> {
        if !self.at_kw(Kw::Firlatir) {
            return Ok(None);
        }
        self.advance();
        if matches!(self.peek(), Tok::Newline | Tok::Eof) {
            let d = self
                .error_here("'fırlatır' sonrası hata tipi bekleniyordu")
                .note("hata tipi yazılır: kendi tipiniz ya da genel 'Hata'")
                .suggest("örnek: fonksiyon oku(yol: metin) -> metin fırlatır Hata");
            self.errors.push(d);
            return Ok(None);
        }
        Ok(Some(self.type_expr()?))
    }

    fn struct_decl(&mut self) -> PResult<Stmt> {
        self.opened(Body::Other);
        let start = self.advance().span; // yapı
        let name = self.ident("yapı adı")?;
        let (type_params, bounds) = self.type_params()?;
        let mut layout = self.layout_size(&name)?;
        let interfaces = self.implements()?;
        if layout.is_none() && !interfaces.is_empty() {
            let at = self.span();
            layout = self.layout_size(&name)?;
            if layout.is_some() {
                let d = Diagnostic::error("S010", "'yerleşim' 'uygula'dan önce yazılır", at)
                    .suggest(format!("yapı {} yerleşim … uygula {}", name.text, interfaces[0].text));
                self.errors.push(d);
            }
        }
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        self.header_end()?;
        self.skip_newlines();
        while !self.at_kw(Kw::Son) && !self.at(&Tok::Eof) {
            let base = (self.open.len(), self.pos);
            let r: PResult<()> = (|| {
                // `açık fonksiyon …` ya da `açık ad: tip`; `açık: tip` ise adı 'açık' olan alandır.
                let public = self.at_member_public_prefix();
                if public {
                    self.advance();
                }
                if self.at_kw(Kw::Fonksiyon) || self.at_unsafe_fn(0) {
                    let mut m = self.any_fn_decl(true)?;
                    m.public = public;
                    methods.push(m);
                } else {
                    let fname = self.ident("alan adı")?;
                    if !self.at(&Tok::Colon) {
                        let d = self
                            .error_here(format!("'{}' alanının tipi belirtilmeli", fname.text))
                            .suggest(format!("örnek: {}: metin", fname.text));
                        self.errors.push(d);
                        return Err(Bail);
                    }
                    self.advance();
                    let ty = self.type_expr()?;
                    let outer = self.outer_name()?;
                    let default = if self.eat(&Tok::Assign) { Some(self.expr()?) } else { None };
                    if default.is_some() && self.at_outer() {
                        let d = self
                            .error_here("'olarak' varsayılan değerden önce yazılır")
                            .suggest(format!("örnek: {}: metin olarak \"name\" = \"\"", fname.text));
                        self.errors.push(d);
                        return Err(Bail);
                    }
                    fields.push(Field { name: fname, ty, default, public, outer });
                }
                self.end_of_stmt()
            })();
            if r.is_err() {
                self.recover(base, &mut Vec::new());
            }
            self.skip_newlines();
        }
        let end = self.close_block("yapı", start)?;
        self.end_of_stmt()?;
        self.check_outer(&name, &interfaces, fields.iter().map(|f| (&f.name, &f.outer)));
        Ok(Stmt::Struct(StructDecl {
            name,
            unique: false,
            bits: None,
            layout,
            type_params,
            bounds,
            fields,
            methods,
            interfaces,
            span: start.to(end),
            public: false,
        }))
    }

    /// `yerleşim 16`: yapının bayt olarak boyu. Bağlama duyarlıdır; `yerleşim` başka yerde sıradan addır.
    fn layout_size(&mut self, name: &Name) -> PResult<Option<(i64, Span)>> {
        // `yapı A yerleşim: tam`: satır atlanmamış, adı 'yerleşim' olan alan.
        if !matches!(self.peek(), Tok::Ident(w) if w == "yerleşim") || *self.peek_at(1) == Tok::Colon {
            return Ok(None);
        }
        let at = self.advance().span;
        if let Tok::Int(n) = *self.peek() {
            return Ok(Some((n, self.advance().span)));
        }
        let d = self
            .error_here("yerleşimin boyu bekleniyordu")
            .note("boy, yapının bayt sayısıdır; alanların toplamıyla karşılaştırılır")
            .suggest(format!("örnek: yapı {} yerleşim 16", name.text));
        self.errors.push(d);
        while !matches!(self.peek(), Tok::Newline | Tok::Eof) {
            self.advance();
        }
        Ok(Some((0, at)))
    }

    /// `bitler Ad: taban` mı? Bağlama duyarlıdır; `bitler` başka yerde sıradan addır.
    fn at_bits(&self, i: usize) -> bool {
        matches!(self.peek_at(i), Tok::Ident(w) if w == "bitler") && matches!(self.peek_at(i + 1), Tok::Ident(_)) && {
            matches!(self.peek_at(i + 2), Tok::Colon | Tok::Newline | Tok::Kw(Kw::Uygula))
        }
    }

    /// Bir sayının içindeki alanlar (öneri 009, 5.3).
    fn bits_decl(&mut self) -> PResult<Stmt> {
        self.opened(Body::Other);
        let start = self.advance().span; // bitler
        let name = self.ident("tip adı")?;
        let interfaces = self.implements()?;
        if let Some(i) = interfaces.first() {
            self.errors.push(
                Diagnostic::error("S010", "'bitler' arayüz uygulayamaz", i.span)
                    .note("değeri bir sayıdır; arayüz değeri olarak taşınamaz")
                    .suggest(format!("örnek: bitler {}: bayt", name.text)),
            );
        }
        let base = if self.eat(&Tok::Colon) {
            self.ident("taban tipi")?
        } else {
            if interfaces.is_empty() {
                let d = self
                    .error_here(format!("'{}' bitlerinin taban tipi yazılmalı", name.text))
                    .note("taban, bitlerin durduğu sayıdır: bayt, doğal16, doğal32 ya da doğal64")
                    .suggest(format!("örnek: bitler {}: bayt", name.text));
                self.errors.push(d);
            }
            Name { text: String::new(), span: name.span }
        };
        let (mut fields, mut methods) = (Vec::new(), Vec::new());
        self.skip_newlines();
        while !self.at_kw(Kw::Son) && !self.at(&Tok::Eof) {
            let base = (self.open.len(), self.pos);
            let r: PResult<()> = (|| {
                let public = self.at_member_public_prefix();
                if public {
                    self.advance();
                }
                if self.at_kw(Kw::Fonksiyon) || self.at_unsafe_fn(0) {
                    let mut m = self.any_fn_decl(true)?;
                    m.public = public;
                    methods.push(m);
                    return self.end_of_stmt();
                }
                let fname = self.ident("alan adı")?;
                self.expect(Tok::Colon, "alan adından sonra")?;
                let at = self.span();
                let ty = match self.peek().clone() {
                    Tok::Int(n) if matches!(self.peek_at(1), Tok::Ident(w) if w == "bit") => {
                        self.advance();
                        TypeExpr::Bits(n, at.to(self.advance().span))
                    }
                    Tok::Ident(t) if t == "mantık" => TypeExpr::Named(self.ident("tip adı")?),
                    _ => {
                        let d = self
                            .error_here(format!("'{}' alanının genişliği bekleniyordu", fname.text))
                            .note("'bitler' alanı 'n bit' ya da 'mantık' (1 bit) olur")
                            .suggest(format!("örnek: {}: 4 bit", fname.text));
                        self.errors.push(d);
                        return Err(Bail);
                    }
                };
                let default = if self.eat(&Tok::Assign) { Some(self.expr()?) } else { None };
                fields.push(Field { name: fname, ty, default, public, outer: None });
                self.end_of_stmt()
            })();
            if r.is_err() {
                self.recover(base, &mut Vec::new());
            }
            self.skip_newlines();
        }
        let end = self.close_block("bitler", start)?;
        self.end_of_stmt()?;
        let (type_params, bounds, interfaces) = (Vec::new(), Vec::new(), Vec::new());
        Ok(Stmt::Struct(StructDecl {
            name,
            unique: false,
            bits: Some(base),
            layout: None,
            type_params,
            bounds,
            fields,
            methods,
            interfaces,
            span: start.to(end),
            public: false,
        }))
    }

    /// Çeşit adından sonraki `genişler` (öneri 015). Bağlama duyarlıdır; başka yerde sıradan addır.
    fn grows(&mut self) -> Option<Span> {
        matches!(self.peek(), Tok::Ident(w) if w == "genişler").then(|| self.advance().span)
    }

    fn enum_decl(&mut self) -> PResult<Stmt> {
        self.opened(Body::Other);
        let start = self.advance().span; // çeşit
        let name = self.ident("çeşit adı")?;
        let (type_params, bounds) = self.type_params()?;
        let mut grows = self.grows();
        let interfaces = self.implements()?;
        if !interfaces.is_empty()
            && let Some(at) = self.grows()
        {
            grows = Some(at);
            let d = Diagnostic::error("S010", "'genişler' 'uygula'dan önce yazılır", at)
                .suggest(format!("çeşit {} genişler uygula {}", name.text, interfaces[0].text));
            self.errors.push(d);
        }
        let mut variants = Vec::new();
        let mut methods = Vec::new();
        self.header_end()?;
        self.skip_newlines();
        while !self.at_kw(Kw::Son) && !self.at(&Tok::Eof) {
            let base = (self.open.len(), self.pos);
            let r: PResult<()> = (|| {
                if self.at_member_public_prefix() {
                    if matches!(self.peek_at(1), Tok::Kw(Kw::Fonksiyon)) || self.at_unsafe_fn(1) {
                        self.advance();
                        let mut m = self.any_fn_decl(true)?;
                        m.public = true;
                        methods.push(m);
                        return self.end_of_stmt();
                    }
                    let d = self
                        .error_here("çeşit durumu 'açık' alamaz")
                        .label("gereksiz")
                        .note("açık çeşidin durumları çeşitle birlikte açıktır")
                        .suggest("'açık' kelimesini silin; çeşidi açmak için: açık çeşit Ad");
                    self.errors.push(d);
                    self.advance();
                }
                if self.at_kw(Kw::Fonksiyon) || self.at_unsafe_fn(0) {
                    methods.push(self.any_fn_decl(true)?);
                } else {
                    let wraps = self.eat_kw(Kw::Sarar);
                    let vname = self.ident("çeşit durumu adı")?;
                    self.in_variant = true;
                    let fields = if self.at(&Tok::LParen) { self.params(false).map(|p| p.4) } else { Ok(Vec::new()) };
                    self.in_variant = false;
                    let fields = fields?;
                    let outer = self.outer_name()?;
                    variants.push(Variant { name: vname, outer, fields, wraps });
                }
                self.end_of_stmt()
            })();
            if r.is_err() {
                self.recover(base, &mut Vec::new());
            }
            self.skip_newlines();
        }
        let end = self.close_block("çeşit", start)?;
        self.end_of_stmt()?;
        self.check_outer(&name, &interfaces, variants.iter().map(|v| (&v.name, &v.outer)));
        for v in &variants {
            self.check_outer(&name, &interfaces, v.fields.iter().map(|f| (&f.name, &f.outer)));
        }
        Ok(Stmt::Enum(EnumDecl { name, grows, type_params, bounds, interfaces, variants, methods, span: start.to(end), public: false }))
    }

    fn at_outer(&self) -> bool {
        matches!(self.peek(), Tok::Ident(w) if w == "olarak")
    }

    /// `olarak "first_name"`: alanın ya da durumun kaydedilen verideki adı (öneri 022). Bağlama duyarlıdır.
    fn outer_name(&mut self) -> PResult<Option<Name>> {
        if !self.at_outer() {
            return Ok(None);
        }
        self.advance();
        if let Tok::Str(s) = self.peek().clone() {
            let span = self.advance().span;
            if s.is_empty() {
                self.errors.push(Diagnostic::error("S033", "verideki ad boş olamaz", span));
            }
            return Ok(Some(Name { text: s, span }));
        }
        let d = self
            .error_here("verideki ad tırnak içinde bekleniyordu")
            .note("'olarak', alanın kaydedilen verideki (JSON, veritabanı) adını söyler; içinde \"{…}\" ifadesi olamaz")
            .suggest("örnek: ad: metin olarak \"first_name\"");
        self.errors.push(d);
        Err(Bail)
    }

    /// Verideki adlar yalnız `Kaydedilebilir` tipte anlamlıdır ve birbirinden farklı olmalıdır.
    fn check_outer<'a>(&mut self, owner: &Name, interfaces: &[Name], items: impl Iterator<Item = (&'a Name, &'a Option<Name>)>) {
        let items: Vec<_> = items.collect();
        for (i, (_, outer)) in items.iter().enumerate() {
            let Some(o) = outer else { continue };
            if !interfaces.iter().any(|n| n.text == crate::kayit::MARK) {
                self.errors.push(
                    Diagnostic::error("S033", format!("'olarak' yalnız '{}' tipte yazılır", crate::kayit::MARK), o.span)
                        .note("alanın kaydedilen verideki adını söyler; bu tip kaydedilmiyor")
                        .suggest(format!("tanımın ilk satırı: {} uygula {}", owner.text, crate::kayit::MARK)),
                );
                return;
            }
            // Aynı ad iki `olarak`ta ise yalnız ikincisinde söylenir.
            let same = |(j, (n, x)): (usize, &(&Name, &Option<Name>))| {
                j != i && if let Some(x) = x { j < i && x.text == o.text } else { n.text == o.text }
            };
            if let Some((_, (n, _))) = items.iter().enumerate().find(|x| same((x.0, x.1))) {
                self.errors.push(
                    Diagnostic::error("S033", format!("verideki '{}' adı iki kez kullanılmış", o.text), o.span)
                        .note(format!("'{}' de bu adla kaydediliyor; okurken hangisine ait olduğu bilinemezdi", n.text)),
                );
            }
        }
    }

    /// Tanımın başlığından sonra üyeler gelir. Başlıkta kalan simge üye sanılırsa sonraki satırlar da yanlış okunurdu.
    fn header_end(&mut self) -> PResult<()> {
        if matches!(self.peek(), Tok::Newline | Tok::Semi | Tok::Eof | Tok::Ident(_) | Tok::Kw(_)) {
            return Ok(());
        }
        let found = self.peek().describe();
        let d = self.error_here(format!("tanımın adından sonra satır sonu bekleniyordu, {found} bulundu"));
        self.errors.push(d);
        Err(Bail)
    }

    /// `uygula A, B` (yapı ve çeşit bildiriminde).
    fn implements(&mut self) -> PResult<Vec<Name>> {
        let mut out = Vec::new();
        if self.eat_kw(Kw::Uygula) {
            loop {
                out.push(self.qualified("arayüz adı")?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
        }
        Ok(out)
    }

    fn interface_decl(&mut self) -> PResult<Stmt> {
        self.opened(Body::Flat);
        let start = self.advance().span; // arayüz
        let name = self.ident("arayüz adı")?;
        let mut methods = Vec::new();
        self.skip_newlines();
        while !self.at_kw(Kw::Son) && !self.at(&Tok::Eof) {
            let r: PResult<()> = (|| {
                let public = self.at_member_public_prefix() && matches!(self.peek_at(1), Tok::Kw(Kw::Fonksiyon));
                if public {
                    self.advance();
                }
                if self.at_unsafe_fn(0) {
                    let d = Diagnostic::error("S030", "arayüz yöntemi 'güvensiz' olamaz", self.span())
                        .note("arayüz üzerinden çağrıda hangi yöntemin çalışacağı görünmez; gerekçe neyi savunduğunu bilemezdi")
                        .suggest("yöntem olağan olsun; gövdesindeki iddia kendi 'güvensiz \"gerekçe\"' önekini yazar");
                    self.errors.push(d);
                    self.advance();
                }
                let ms = self.expect_kw(Kw::Fonksiyon, "arayüz içinde")?;
                let mname = self.ident("yöntem adı")?;
                let (_, self_inout, self_moved, self_span, params) = self.params(true)?;
                if self_moved {
                    let d =
                        Diagnostic::error("S010", "arayüz yöntemi 'taşı öz' alamaz", self_span).note("kopyasız değer arayüz değeri olamaz");
                    self.errors.push(d);
                }
                let ret = if self.eat(&Tok::Arrow) { Some(self.type_expr()?) } else { None };
                methods.push(InterfaceMethod { name: mname, params, self_inout, ret, span: ms.to(self.prev_span()), public });
                self.end_of_stmt()
            })();
            if r.is_err() {
                self.synchronize();
            }
            self.skip_newlines();
        }
        let end = self.close_block("arayüz", start)?;
        self.end_of_stmt()?;
        Ok(Stmt::Interface(InterfaceDecl { name, methods, span: start.to(end), public: false }))
    }

    fn match_stmt(&mut self) -> PResult<Stmt> {
        let s = self.match_block(false)?;
        self.end_of_stmt()?;
        Ok(s)
    }

    /// `value`: değer veren `eşle` (öneri 017); kollar tek değerdir.
    fn match_block(&mut self, value: bool) -> PResult<Stmt> {
        self.opened(Body::Other);
        let start = self.advance().span; // eşle
        let subject = self.expr()?;
        let mut arms = Vec::new();
        let mut default = None;
        self.skip_newlines();
        loop {
            if self.at_kw(Kw::Son) || self.at(&Tok::Eof) {
                break;
            }
            if self.at_kw(Kw::Yoksa) {
                let ys = self.advance().span;
                if !self.eat(&Tok::FatArrow) {
                    let d = self.error_here("'yoksa' kolunda '=>' bekleniyordu").suggest("biçim: yoksa => yaz(\"bilinmiyor\")");
                    self.errors.push(d);
                    return Err(Bail);
                }
                if default.is_some() {
                    self.errors.push(Diagnostic::error("S023", "'eşle' içinde birden çok 'yoksa' kolu", ys));
                }
                default = Some(if value { self.match_give()? } else { self.arm_body() });
                continue;
            }
            let arm_start = self.span();
            let base = (self.open.len(), self.pos);
            let r: PResult<MatchArm> = (|| {
                let mut patterns = vec![self.pattern()?];
                while self.eat(&Tok::Comma) {
                    patterns.push(self.pattern()?);
                }
                if !self.eat(&Tok::FatArrow) {
                    let found = self.peek().describe();
                    let mut d = self.error_here(format!("kalıptan sonra '=>' bekleniyordu, {found} bulundu"));
                    if self.at(&Tok::Arrow) {
                        d = d.suggest("eşle kollarında '->' değil '=>' kullanılır");
                    } else {
                        d = d.suggest("biçim: 1, 2 => yaz(\"küçük\")");
                    }
                    self.errors.push(d);
                    return Err(Bail);
                }
                let body = if value { self.match_give()? } else { self.arm_body() };
                Ok(MatchArm { patterns, body, span: arm_start.to(self.prev_span()) })
            })();
            match r {
                Ok(a) => arms.push(a),
                Err(Bail) if value => return Err(Bail),
                Err(Bail) => {
                    self.recover(base, &mut Vec::new());
                    // Bozuk kolun gövdesi: sonraki kola dek.
                    self.arm_body();
                }
            }
        }
        let end = self.close_block("eşle", start)?;
        Ok(Stmt::Match { subject, arms, default, span: start.to(end) })
    }

    /// Satırda en dış düzeyde '=>' var mı? (Yeni bir eşle kolu başlıyor demektir.) `yakala`dan sonraki '=>' o
    /// yakala'nındır, kol oku değildir (A10): `değişken n = s.tam() yakala _ => 0` kol gövdesinde bir deyimdir.
    fn line_has_fat_arrow(&self) -> bool {
        let mut depth = 0i32;
        for t in &self.tokens[self.pos..] {
            match t.tok {
                Tok::Newline | Tok::Eof => return false,
                Tok::LParen | Tok::LBracket => depth += 1,
                Tok::RParen | Tok::RBracket => depth -= 1,
                Tok::FatArrow if depth == 0 => return true,
                Tok::Kw(Kw::Yakala) if depth == 0 => return false,
                _ => {}
            }
        }
        false
    }

    /// Satırda, şu anki konumdan sonra (içinde bulunulan parantez kapandıktan sonra da) '=>' var mı? Kalıpta
    /// görülen `(` ya da `.` ancak öyleyse iç içe kalıptır (`Hatalı(Geçersiz(g, t)) =>`); yoksa satır bir kol
    /// değildir (çok satırlı `yakala` bloğundaki deyim, kol sanılan satır) ve "iç içe kalıp" yanlış neden olur.
    /// `yakala`dan sonraki '=>' sayılmaz (A10, `line_has_fat_arrow`).
    fn arrow_after(&self) -> bool {
        let mut depth = 0i32;
        for t in &self.tokens[self.pos..] {
            match t.tok {
                Tok::Newline | Tok::Eof => return false,
                Tok::LParen | Tok::LBracket => depth += 1,
                Tok::RParen | Tok::RBracket => depth -= 1,
                Tok::FatArrow if depth <= 0 => return true,
                Tok::Kw(Kw::Yakala) if depth <= 0 => return false,
                _ => {}
            }
        }
        false
    }

    /// Kol gövdesi: bir sonraki kol, 'yoksa =>' ya da 'son' gelene kadar.
    fn arm_body(&mut self) -> Block {
        let mut out = Vec::new();
        self.skip_newlines();
        loop {
            match self.peek() {
                Tok::Eof | Tok::Kw(Kw::Son) => break,
                Tok::Kw(Kw::Yoksa) if *self.peek_at(1) == Tok::FatArrow => break,
                _ if self.line_has_fat_arrow() => break,
                _ => {}
            }
            self.stmt_into(&mut out);
            self.skip_newlines();
        }
        out
    }

    fn pattern(&mut self) -> PResult<Pattern> {
        // Seçenek durumu: Ad, Ad(x, y), Tip.Ad(x)
        if let Tok::Ident(_) = self.peek() {
            let mut name = self.ident("durum adı")?;
            let mut qual: Option<Name> = None;
            // `Tip.Durum`, başka modülde `modül.Tip.Durum`: son parça durum, öncesi noktalı yol.
            while self.at(&Tok::Dot) {
                self.advance();
                let next = self.ident("durum adı")?;
                let prev = std::mem::replace(&mut name, next);
                qual = Some(match qual {
                    None => prev,
                    Some(q) => Name { text: format!("{}.{}", q.text, prev.text), span: q.span.to(prev.span) },
                });
            }
            let mut bindings = Vec::new();
            if self.eat(&Tok::LParen) {
                while !self.at(&Tok::RParen) {
                    let b = self.ident("bağlanacak ad")?;
                    // İç içe kalıp yok (A1): `Hatalı(Geçersiz(g, t)) =>`, `Hatalı(SayıHatası.Boş) =>`. Satırda
                    // kalıptan sonra '=>' yoksa satır kol değildir: eski ileti (')' bekleniyordu).
                    if (self.at(&Tok::LParen) || self.at(&Tok::Dot)) && self.arrow_after() {
                        let inner = if self.at(&Tok::LParen) { format!("{}(…)", b.text) } else { format!("{}.…", b.text) };
                        let d = Diagnostic::error("S010", "kalıbın içinde kalıp yazılamaz (iç içe kalıp yok)", b.span.to(self.span()))
                            .suggest(format!("{}(h) => eşle h, alt satırlarda kollar ({inner} => …, yoksa => …) ve son", name.text));
                        self.errors.push(d);
                        return Err(Bail);
                    }
                    bindings.push(b);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RParen, "durum kalıbını kapatmak için")?;
            }
            let span = qual.as_ref().map_or(name.span, |q| q.span).to(self.prev_span());
            return Ok(Pattern::Variant { qual, name, bindings, span });
        }
        let lo = self.unary()?;
        match self.peek() {
            Tok::DotDot | Tok::DotDotEq => {
                let incl = self.at(&Tok::DotDotEq);
                self.advance();
                let hi = self.unary()?;
                Ok(Pattern::Range(lo, hi, incl))
            }
            _ => Ok(Pattern::Lit(lo)),
        }
    }

    // ---- tipler ----

    fn type_expr(&mut self) -> PResult<TypeExpr> {
        let start = self.span();
        let mut ty = if self.at_kw(Kw::Fonksiyon) {
            self.advance();
            self.expect(Tok::LParen, "fonksiyon tipinde")?;
            let mut params = Vec::new();
            while !self.at(&Tok::RParen) {
                params.push(self.type_expr()?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            self.expect(Tok::RParen, "fonksiyon tipini kapatmak için")?;
            let mut ret = if self.eat(&Tok::Arrow) { Some(Box::new(self.type_expr()?)) } else { None };
            // `fonksiyon(metin) -> metin fırlatır H`: sonuç değeri `Sonuç<metin, H>`.
            if let Some(h) = self.throws_clause()? {
                let sp = start.to(self.prev_span());
                let ok = ret.map_or(TypeExpr::Named(Name { text: "yok".into(), span: sp }), |b| *b);
                ret = Some(Box::new(TypeExpr::Generic(Name { text: "Sonuç".into(), span: sp }, vec![ok, h], sp)));
            }
            TypeExpr::Func(params, ret, start.to(self.prev_span()))
        } else if self.at_kw(Kw::Yok) {
            let span = self.advance().span;
            TypeExpr::Named(Name { text: "yok".into(), span })
        } else if matches!((self.peek(), self.peek_at(1)), (Tok::Int(_), Tok::Ident(w)) if w == "bit") {
            let d = self
                .error_here("bit genişliği yalnız 'bitler' tanımında yazılır")
                .suggest("bitleri ayrı tipte toplayın: bitler Bayraklar: bayt … son — alanın tipi: Bayraklar");
            self.errors.push(d);
            return Err(Bail);
        } else if matches!((self.peek(), self.peek_at(1)), (Tok::Ident(w), Tok::Ident(_)) if w == "büyükUçlu") {
            self.advance();
            let t = self.type_expr()?;
            return Ok(TypeExpr::Big(Box::new(t), start.to(self.prev_span())));
        } else {
            let mut name = self.ident("tip adı")?;
            // Başka modülün tipi: `zaman.Tarih` (öneri 002).
            if self.at(&Tok::Dot) && matches!(self.peek_at(1), Tok::Ident(_)) {
                self.advance();
                let t = self.ident("tip adı")?;
                name = Name { text: format!("{}.{}", name.text, t.text), span: name.span.to(t.span) };
            }
            if name.text == "ondalık" && self.units_end(0).is_some() {
                let u = self.units();
                TypeExpr::Generic(name, vec![TypeExpr::Unit(u)], start.to(self.prev_span()))
            } else if self.eat(&Tok::Lt) {
                let mut args = Vec::new();
                loop {
                    // Dizinin boyu: `dizi<bayt, 16>`.
                    args.push(match *self.peek() {
                        Tok::Int(n) => TypeExpr::Len(n, self.advance().span),
                        _ => self.type_expr()?,
                    });
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::Gt, "tip parametrelerini kapatmak için")?;
                TypeExpr::Generic(name, args, start.to(self.prev_span()))
            } else {
                TypeExpr::Named(name)
            }
        };
        while self.at(&Tok::Question) {
            self.advance();
            ty = TypeExpr::Optional(Box::new(ty), start.to(self.prev_span()));
        }
        Ok(ty)
    }

    // ---- ifadeler ----

    fn expr(&mut self) -> PResult<Expr> {
        self.enter()?;
        let r = if self.at_claim() { self.claim() } else { self.or_expr() };
        let r = match r {
            Ok(e) if self.at_kw(Kw::Yakala) => self.catch_expr(e),
            r => r,
        };
        self.depth -= 1;
        if r.is_ok()
            && let Some(d) = crate::yabanci::ternary(self.peek(), self.span())
        {
            self.errors.push(d);
            return Err(Bail);
        }
        r
    }

    /// `güvensiz "gerekçe" ifade` mi? Gerekçesi unutulmuş yazım da (`güvensiz f(x)`) tanınır.
    fn at_claim(&self) -> bool {
        matches!(self.peek(), Tok::Ident(w) if w == "güvensiz")
            && matches!(self.peek_at(1), Tok::Str(_) | Tok::StrBegin(_) | Tok::Ident(_) | Tok::Kw(Kw::Dene))
    }

    /// Sağındaki ifadenin tamamını kapsar (öneri 009, §7.2).
    fn claim(&mut self) -> PResult<Expr> {
        let start = self.advance().span;
        let bad = |sp: Span, msg: &str| {
            Diagnostic::error("S030", msg, sp)
                .note("gerekçe, derleyicinin denetleyemediği şeyin neden doğru olduğunu sonraki okuyana söyler")
                .suggest("örnek: güvensiz \"önyükleyici 4096 baytı bu adrese eşledi\" bellek<bayt>(adres, 4096)")
        };
        match self.peek().clone() {
            Tok::Str(s) => {
                let sp = self.advance().span;
                if s.trim().is_empty() {
                    self.errors.push(bad(sp, "'güvensiz' gerekçesi boş olamaz"));
                }
            }
            Tok::StrBegin(s) => {
                let d = bad(self.span(), "'güvensiz' gerekçesi düz metin olmalı; içinde ifade yazılamaz");
                self.errors.push(d);
                self.interp(s)?;
            }
            _ => self.errors.push(bad(start, "'güvensiz' gerekçesi yazılmamış")),
        }
        let head = start.to(self.prev_span());
        let x = self.expr()?;
        let span = start.to(x.span);
        Ok(Expr { kind: ExprKind::Unsafe(head, Box::new(x)), span })
    }

    /// `bellek<T>(…)`, `aygıt<T>(…)`: `bellek < x` karşılaştırması olabilir, o zaman geri dönülür.
    fn memory(&mut self) -> Option<PResult<Expr>> {
        let device = match self.peek() {
            Tok::Ident(w) if w == "bellek" => false,
            Tok::Ident(w) if w == "aygıt" => true,
            _ => return None,
        };
        if *self.peek_at(1) != Tok::Lt {
            return None;
        }
        let (pos, errs, start) = (self.pos, self.errors.len(), self.span());
        self.advance();
        self.advance();
        let ty = self.type_expr();
        if let (Ok(ty), true, Tok::LParen) = (ty, self.eat(&Tok::Gt), self.peek()) {
            let head = Expr { kind: ExprKind::Nil, span: start };
            return Some(self.call_args(head).map(|c| match c.kind {
                ExprKind::Call(_, args) if device => Expr { kind: ExprKind::Device(Box::new(ty), args), span: c.span },
                ExprKind::Call(_, args) => Expr { kind: ExprKind::Memory(Box::new(ty), args), span: c.span },
                k => Expr { kind: k, span: c.span },
            }));
        }
        self.pos = pos;
        self.errors.truncate(errs);
        None
    }

    /// `x yakala h => gövde` ya da kollu biçim (öneri 001, 4.4 b):
    /// ```text
    /// x yakala h
    ///     Bulunamadı(_) => ""
    ///     yoksa => fırlat h
    /// son
    /// ```
    fn catch_expr(&mut self, subject: Expr) -> PResult<Expr> {
        let mut line = self.tokens[self.pos..].iter().take_while(|t| t.tok != Tok::Newline);
        if !line.any(|t| matches!(t.tok, Tok::FatArrow | Tok::Kw(Kw::Son))) {
            self.opened(Body::Other);
        }
        let start = self.advance().span; // yakala
        let var = match self.peek() {
            Tok::Ident(n) if n == "_" => {
                self.advance();
                None
            }
            Tok::Ident(_) => Some(self.ident("hata değişkeni")?),
            _ => None,
        };
        // Tek kollu `yakala` kalıp almaz (A1): `yakala Geçersiz(g, t) => …`, `yakala SayıHatası.Boş => …`.
        // Satırda '=>' yoksa kalıp değildir: aşağıdaki genel ileti.
        if let Some(v) = var.as_ref().filter(|_| (self.at(&Tok::LParen) || self.at(&Tok::Dot)) && self.arrow_after()) {
            let inner = if self.at(&Tok::LParen) { format!("{}(…)", v.text) } else { format!("{}.…", v.text) };
            let d = Diagnostic::error("S010", "tek kollu 'yakala' kalıp almaz; burada hatanın adı yazılır", v.span.to(self.span()))
                .suggest(format!("yakala h, alt satırlarda kollar ({inner} => …, yoksa => …) ve son"));
            self.errors.push(d);
            return Err(Bail);
        }
        let mut c = CatchExpr { subject, var, single: None, arms: Vec::new(), default: None };
        if self.eat(&Tok::FatArrow) {
            if matches!(self.peek(), Tok::Newline | Tok::Eof) {
                // T4f (C9): kol değeri '=>' ile aynı satırda; alt satırdaki deyimler kol gövdesi olmaz.
                let d = self
                    .error_here("'yakala' kolunun değeri '=>' ile aynı satırda yazılır")
                    .note("'yakala' kolu tek ifadedir: yakala _ => 0 (değer yerine döndür, fırlat, dur ya da devam olabilir)")
                    .suggest("birden çok deyim için 'eşle' kullanın: eşle f(), alt satırlarda Tamam(v) => … ve Hatalı(h) =>, onun altında deyimler, son");
                self.errors.push(d);
                return Err(Bail);
            }
            c.single = Some(self.arm_value(false)?);
        } else if matches!(self.peek(), Tok::Newline) {
            self.skip_newlines();
            while !self.at_kw(Kw::Son) && !self.at(&Tok::Eof) {
                let arm_start = self.span();
                if self.at_kw(Kw::Yoksa) && *self.peek_at(1) == Tok::FatArrow {
                    self.advance();
                    self.advance();
                    c.default = Some(self.arm_value(false)?);
                } else if let (true, Tok::Ident(n), Tok::FatArrow) = (self.at_kw(Kw::Yoksa), self.peek_at(1).clone(), self.peek_at(2)) {
                    let d = Diagnostic::error("S010", "'yoksa' kolunda ad yazılmaz; hatanın adı 'yakala' satırındadır", self.span())
                        .suggest(format!(
                            "yakala {n}, alt satırlarda kollar, en sonda yoksa => … (kolların hepsi '{n}' adını kullanabilir)"
                        ));
                    self.errors.push(d);
                    self.advance();
                    let named = self.ident("hata değişkeni")?;
                    c.var.get_or_insert(named); // kol gövdesinde "tanımlı değil" zinciri olmasın
                    self.advance();
                    c.default = Some(self.arm_value(false)?);
                } else if !self.line_has_fat_arrow() {
                    // C9: satırda '=>' yok, kol değil bir deyim (yakala bloğu sanılmış). Kalıp gibi okumak yanlış
                    // neden söylerdi ("iç içe kalıp", "')' bekleniyordu"). Satırda '=>' varsa satırdaki bir
                    // yakala'nındır (`değişken m = s.tam() yakala _ => 0`, A10).
                    let mut line = self.tokens[self.pos..].iter().take_while(|t| !matches!(t.tok, Tok::Newline | Tok::Eof));
                    let msg = if line.any(|t| t.tok == Tok::FatArrow) {
                        "'yakala' kolu bekleniyordu; bu satır bir deyim ('=>' satırdaki 'yakala'ya ait)"
                    } else {
                        "'yakala' kolu bekleniyordu; bu satırda '=>' yok"
                    };
                    let d = Diagnostic::error("S010", msg, self.span())
                        .note("'yakala' kolu tek satırdır: Kalıp => değer (değer yerine döndür, fırlat, dur ya da devam olabilir)")
                        .suggest("birden çok deyim için 'eşle' kullanın: eşle f(), alt satırlarda Tamam(v) => … ve Hatalı(h) =>, onun altında deyimler, son");
                    self.errors.push(d);
                    return Err(Bail);
                } else {
                    let mut patterns = vec![self.pattern()?];
                    while self.eat(&Tok::Comma) {
                        patterns.push(self.pattern()?);
                    }
                    self.expect(Tok::FatArrow, "kalıptan sonra")?;
                    let body = self.arm_value(false)?;
                    c.arms.push(CatchArm { patterns, body, span: arm_start.to(self.prev_span()) });
                }
                if !matches!(self.peek(), Tok::Newline | Tok::Kw(Kw::Son)) {
                    let d = self.error_here("'yakala' kolundan sonra satır sonu bekleniyordu");
                    self.errors.push(d);
                    return Err(Bail);
                }
                self.skip_newlines();
            }
            self.close_block("yakala", start)?;
        } else {
            let d = self
                .error_here("'yakala' sonrası '=>' ya da yeni satırda kollar bekleniyordu")
                .suggest("örnek: değişken n = metin.tam() yakala _ => 0");
            self.errors.push(d);
            return Err(Bail);
        }
        let span = c.subject.span.to(self.prev_span());
        Ok(Expr { kind: ExprKind::Catch(Box::new(c)), span })
    }

    /// Değer veren `eğer` (öneri 017): `eğer k ise a yoksa eğer l ise b yoksa c son`. Değerler alt satırda olabilir.
    fn choice_if(&mut self) -> PResult<Expr> {
        let first = self.pos;
        self.opened(Body::Other);
        let start = self.advance().span; // eğer
        let mut branches = Vec::new();
        let mut otherwise = None;
        loop {
            let cond = self.expr()?;
            self.cond_keyword(Kw::Ise, &cond, "koşuldan sonra")?;
            let inline = !self.at(&Tok::Newline);
            branches.push((cond, self.if_give(start)?));
            self.choice_next(start, first, inline)?;
            if !self.eat_kw(Kw::Yoksa) {
                break;
            }
            if self.eat_kw(Kw::Eger) || self.else_without_if() {
                continue;
            }
            otherwise = Some(self.if_give(start)?);
            // Tek satırlık yazımda `son` da o satırdadır: alt satırdaki `son` dışarıdaki bloğundur.
            if self.after_newlines() == Some(Kw::Son) && !self.one_line(first) {
                self.skip_newlines();
            }
            break;
        }
        if self.at_kw(Kw::Yoksa) {
            let d = Diagnostic::error("S017", "'yoksa' kolundan sonra başka 'yoksa' gelemez", self.span())
                .suggest("ara koşullar için 'yoksa eğer ... ise' kullanın ve düz 'yoksa'yı en sona koyun");
            self.errors.push(d);
            self.skip_choice();
            return Err(Bail);
        }
        let last = self.prev_span();
        if self.spare_end == Some(self.span()) {
            self.spare_end = None;
        }
        let closed = self.eat_kw(Kw::Son);
        if !closed && otherwise.is_some() {
            // `… yoksa b ? son`: eksik olan `son` değil, aradaki simge fazla.
            let line = self.tokens[self.pos..].iter().take_while(|t| t.tok != Tok::Newline);
            if line.enumerate().any(|(i, t)| i > 0 && t.tok == Tok::Kw(Kw::Son)) {
                let found = self.peek().describe();
                let d = self.error_here(format!("'yoksa' kolunun değerinden sonra 'son' bekleniyordu, {found} bulundu"));
                self.errors.push(d);
                return Err(Bail);
            }
        }
        self.open.pop();
        if closed && branches.len() > 1 && self.at_kw(Kw::Son) {
            self.spare_end = Some(self.span());
        }
        if otherwise.is_none() {
            let form = if closed {
                "'son' sözcüğünden önce ekleyin: yoksa başkaDeğer"
            } else {
                "satırın sonuna ekleyin: yoksa başkaDeğer son"
            };
            let d = Diagnostic::error("S032", "değer veren 'eğer'de 'yoksa' kolu eksik", start)
                .label("koşul tutmazsa değer ne olacak?")
                .suggest(format!("{form} (değer yoksa: yoksa yok)"));
            self.errors.push(d);
        } else if !closed {
            let found = self.peek().describe();
            let d = Diagnostic::error("S013", "'eğer' bloğu kapatılmadı", Span { start: last.end, end: last.end })
                .label(format!("'son' bekleniyordu, {found} bulundu"))
                .secondary(start, "'eğer' burada açıldı")
                .note("değer veren 'eğer' de 'son' ile biter: eğer k ise a yoksa b son")
                .suggest("son değerden sonra 'son' yazın")
                .fix(Span { start: last.end, end: last.end }, " son");
            self.errors.push(d);
        }
        let span = start.to(self.prev_span());
        Ok(Expr { kind: ExprKind::Choice(Box::new(Stmt::If { branches, otherwise, span })), span })
    }

    /// Değer veren `eğer`/`eşle`nin kapanışından sonraki yer ve oraya kadar kendi `yoksa`sının geçip geçmediği.
    fn choice_end(&mut self) -> Option<(usize, bool)> {
        self.outline();
        let e = self.ends[self.pos];
        (e.son != u32::MAX).then_some((e.son as usize + 1, e.more))
    }

    /// Her simge için `End`, sondan başa tek geçişte: çok hatalı dosyada her hata kalanı yeniden taramasın.
    fn outline(&mut self) {
        if !self.ends.is_empty() {
            return;
        }
        let none = End { son: u32::MAX, more: false, single: false };
        let mut ends = vec![none; self.tokens.len() + 1];
        for (i, t) in self.tokens.iter().enumerate().rev() {
            let next = ends[i + 1];
            let single = t.tok != Tok::Newline && (next.single || matches!(t.tok, Tok::FatArrow | Tok::Kw(Kw::Son)));
            ends[i] = match t.tok {
                Tok::Kw(Kw::Son) => End { son: i as u32, more: false, single },
                Tok::Kw(Kw::Yoksa) => End { more: true, single, ..next },
                // İçteki bloğu atla.
                _ if self.opener(i, single).is_some() => match next.son {
                    u32::MAX => End { single, ..none },
                    s => End { single, ..ends[s as usize + 1] },
                },
                _ => End { single, ..next },
            };
        }
        self.ends = ends;
    }

    /// Bozuk koldan sonra ifadenin kendi `son`una kadar atlar: kalan kollar ardıl hata çıkarmasın.
    fn skip_choice(&mut self) {
        self.open.pop();
        if let Some((pos, _)) = self.choice_end() {
            self.pos = pos;
        }
    }

    /// Şu anki simge `son` bekleyen bir blok açıyor.
    fn opened(&mut self, body: Body) {
        self.open.push((self.pos, body));
    }

    /// `i` sırasındaki simge `son` isteyen bir blok açar mı? Çözümlenmemiş metin için, komşu simgelere bakılarak.
    /// `single`: satırın kalanında `=>` ya da `son` var.
    fn opener(&self, i: usize, single: bool) -> Option<Body> {
        let near = |n: usize| &self.tokens[(i + n).min(self.tokens.len() - 1)].tok;
        let prev = i.checked_sub(1).map_or(&Tok::Newline, |p| &self.tokens[p].tok);
        match &self.tokens[i].tok {
            // `yoksa eğer`, arada fazladan bir simge olsa da.
            Tok::Kw(Kw::Eger) if *prev == Tok::Kw(Kw::Yoksa) => None,
            Tok::Kw(Kw::Eger) if !matches!(prev, Tok::Newline | Tok::FatArrow) && i > 1 && self.tokens[i - 2].tok == Tok::Kw(Kw::Yoksa) => {
                None
            }
            Tok::Kw(Kw::Eger) if self.tokens[i].indent.is_none() => Some(Body::Other),
            Tok::Kw(Kw::Eger | Kw::Dongu | Kw::Her) => Some(Body::Code),
            // `f: fonksiyon(tam) -> tam`: tip.
            Tok::Kw(Kw::Fonksiyon) if matches!(prev, Tok::Colon | Tok::Arrow | Tok::Lt) => None,
            Tok::Kw(Kw::Fonksiyon) => Some(Body::Code),
            Tok::Kw(Kw::Dene) if *near(1) == Tok::Newline => Some(Body::Code),
            // Satır başındaki `yakala` eski `dene` bloğunundur; `yakala h => 0` tek kolludur.
            Tok::Kw(Kw::Yakala) if self.tokens[i].indent.is_none() && !single => Some(Body::Other),
            Tok::Kw(Kw::Esle | Kw::Yapi | Kw::Cesit) => Some(Body::Other),
            Tok::Kw(Kw::Arayuz) => Some(Body::Flat),
            _ => None,
        }
    }

    /// Bir deyimi okur. Hatalıysa satırını atlar; başlığı okunamayan bloğun gövdesini de o bloğunki sayar, yoksa bloğun
    /// kendi `son`u "fazladan" görünürdü. Gövdedeki deyimler yitmesin diye dıştakilere katılır.
    fn stmt_into(&mut self, out: &mut Vec<Stmt>) {
        let base = (self.open.len(), self.pos);
        match self.statement() {
            Ok(s) => {
                out.push(s);
                self.open.truncate(base.0);
            }
            Err(Bail) => self.recover(base, out),
        }
    }

    /// `from`da başlayan hatalı deyimin `[` ya da `(` ayracı açık kaldıysa kapanışına gider. Kapanış, deyimle aynı girintide satır
    /// başında aranır: hata ayracın unutulması ise dosyanın kalanı yutulmasın.
    fn to_closing(&mut self, from: usize) -> bool {
        let brackets = self.tokens[from..self.pos].iter().fold(0, |n, t| match t.tok {
            Tok::LBracket | Tok::LParen => n + 1,
            Tok::RBracket | Tok::RParen => (n - 1).max(0),
            _ => n,
        });
        if brackets <= 0 {
            return false;
        }
        let indent = self.tokens[..=from].iter().rev().find_map(|t| t.indent);
        let next = self.tokens[self.pos..].iter().position(|t| t.indent.is_some() && t.indent <= indent);
        let Some(n) = next else { return false };
        let found = matches!(self.tokens[self.pos + n].tok, Tok::RBracket | Tok::RParen);
        if found {
            self.pos += n;
        }
        found
    }

    /// Hatalı satırın kalanını atlar, `base`den sonra açılan blokları kapanışlarına dek tüketir.
    fn recover(&mut self, (base, from): (usize, usize), out: &mut Vec<Stmt>) {
        self.outline();
        let mut brackets = true;
        loop {
            // Atlanan sözcükler de blok açıp kapatabilir: `açık ? fonksiyon f()`, `döndür ? eğer k ise 1 yoksa 2 son`.
            while !matches!(self.peek(), Tok::Newline | Tok::Semi | Tok::Eof) {
                if self.at_kw(Kw::Son) {
                    if self.open.len() == base {
                        return;
                    }
                    self.open.pop();
                } else if let Some(b) = self.opener(self.pos, self.ends[self.pos].single) {
                    self.opened(b);
                }
                self.advance();
            }
            if std::mem::take(&mut brackets) && self.to_closing(from) {
                continue;
            }
            if self.open.len() == base {
                return;
            }
            let Some((at, body)) = self.open.pop() else { return };
            let indent = self.tokens[..=at].iter().rev().find_map(|t| t.indent);
            // Açıldığı satırdan solda duran kapanış dıştaki bloğundur: bu blok `son` ile değil, örneğin `}` ile bitmiş.
            let outer = |p: &Self| p.tokens[p.pos].indent.is_some_and(|i| indent.is_some_and(|o| i < o));
            // Kapatılmamış bozuk başlıklar iç içe sayılır: sınırdan sonrası okunmadan atlanır.
            if body == Body::Code && self.depth < MAX_DEPTH / 2 {
                self.depth += 1;
                loop {
                    out.append(&mut self.block(&[Kw::Yoksa, Kw::Yakala, Kw::Son]));
                    if self.at_kw(Kw::Son) || self.at(&Tok::Eof) || outer(self) {
                        break;
                    }
                    let other = self.eat_kw(Kw::Yoksa);
                    if !other {
                        self.advance();
                    }
                    if !other || self.at_kw(Kw::Eger) || self.else_without_if() {
                        // `yakala h` ya da `yoksa eğer k ise`: satırın kalanı.
                        while !matches!(self.peek(), Tok::Newline | Tok::Eof | Tok::Kw(Kw::Ise | Kw::Son)) {
                            self.advance();
                        }
                        self.eat_kw(Kw::Ise);
                    }
                }
                self.depth -= 1;
            } else if body == Body::Flat {
                while !self.at_kw(Kw::Son) && !self.at(&Tok::Eof) {
                    self.advance();
                }
            } else if let Some((end, _)) = self.choice_end() {
                self.pos = end - 1;
            }
            if outer(self) {
                self.open.truncate(base);
                return;
            }
            self.eat_kw(Kw::Son);
        }
    }

    /// `first` simgesinden buraya kadar satır sonu geçmedi mi?
    fn one_line(&self, first: usize) -> bool {
        self.tokens[first..self.pos].iter().all(|t| t.tok != Tok::Newline)
    }

    /// Boş satırlardan sonraki anahtar sözcük.
    fn after_newlines(&self) -> Option<Kw> {
        match self.tokens[self.pos..].iter().find(|t| t.tok != Tok::Newline)?.tok {
            Tok::Kw(k) => Some(k),
            _ => None,
        }
    }

    /// `eğer` kolu: değer alt satırda olabilir.
    fn if_give(&mut self, open: Span) -> PResult<Block> {
        self.skip_newlines();
        if self.at(&Tok::Eof) {
            self.close_block("eğer", open)?;
        }
        self.give()
    }

    /// `eğer` kolunun değerinden sonra `yoksa` ya da `son` gelir.
    /// `first`: ifadenin ilk simgesi; `inline`: değer `ise` ile aynı satırda.
    fn choice_next(&mut self, open: Span, first: usize, inline: bool) -> PResult<()> {
        let end = self.pos;
        if self.after_newlines() == Some(Kw::Son) && self.one_line(first) {
            return Ok(());
        }
        self.skip_newlines();
        if self.at(&Tok::Eof) {
            self.close_block("eğer", open)?;
        }
        if self.at_kw(Kw::Yoksa) || self.at_kw(Kw::Son) {
            return Ok(());
        }
        if inline && self.pos > end || self.choice_end().is_none_or(|(_, more)| !more) {
            // Ne `yoksa` ne `son` yazılmış: sonraki satır başka deyimdir (S032).
            self.pos = end;
            return Ok(());
        }
        let found = self.peek().describe();
        let d = self
            .error_here(format!("değer veren 'eğer'in kolundan sonra 'yoksa' bekleniyordu, {found} bulundu"))
            .note("kol tek bir değerdir (ya da döndür, fırlat, dur, devam); içine başka deyim yazılmaz")
            .suggest("birden çok deyim için değişkene önce bir değer verin, sonra satır başında 'eğer' ile değiştirin; ya da işi bir fonksiyona alın");
        self.errors.push(d);
        self.skip_choice();
        Err(Bail)
    }

    /// Değer veren kolun gövdesi: tek deyimlik blok.
    fn give(&mut self) -> PResult<Block> {
        Ok(vec![match self.arm_value(true)? {
            ArmBody::Value(x) => Stmt::Give(x),
            ArmBody::Stmt(s) => *s,
        }])
    }

    /// Değer veren `eşle` kolu: `=>` ile aynı satırda tek değer.
    fn match_give(&mut self) -> PResult<Block> {
        let note = "değer veren 'eşle'nin kolu tek satırdır: Kalıp => değer (değer yerine döndür, fırlat, dur ya da devam olabilir)";
        let fix = "birden çok deyim için değişkene önce bir değer verin, sonra satır başında 'eşle' ile değiştirin; ya da işi bir fonksiyona alın";
        if matches!(self.peek(), Tok::Newline | Tok::Eof) {
            let d = self.error_here("kolun değeri '=>' ile aynı satırda yazılır").note(note).suggest(fix);
            self.errors.push(d);
            self.skip_choice();
            return Err(Bail);
        }
        let b = self.give()?;
        if !matches!(self.peek(), Tok::Newline | Tok::Kw(Kw::Son)) {
            let d = self.error_here("kolun değerinden sonra satır sonu bekleniyordu").note(note);
            self.errors.push(d);
            self.skip_choice();
            return Err(Bail);
        }
        self.skip_newlines();
        Ok(b)
    }

    /// Kol gövdesi: bir değer ya da akışı bitiren deyim. `whole`: değer `yakala` ya da `güvensiz` ile kurulabilir.
    fn arm_value(&mut self, whole: bool) -> PResult<ArmBody> {
        let start = self.span();
        let s = match self.peek() {
            Tok::Kw(Kw::Dondur) => {
                self.advance();
                let value = match self.peek() {
                    Tok::Newline | Tok::Semi | Tok::Eof | Tok::RParen | Tok::Kw(Kw::Son | Kw::Yoksa) => None,
                    _ => Some(self.expr()?),
                };
                let span = value.as_ref().map_or(start, |v| start.to(v.span));
                Stmt::Return(value, span)
            }
            Tok::Kw(Kw::Firlat) => {
                self.advance();
                let e = self.expr()?;
                let span = start.to(e.span);
                Stmt::Throw(e, span)
            }
            Tok::Kw(Kw::Dur) => {
                self.advance();
                Stmt::Break(start)
            }
            Tok::Kw(Kw::Devam) => {
                self.advance();
                Stmt::Continue(start)
            }
            _ if whole => return Ok(ArmBody::Value(self.expr()?)),
            _ => return Ok(ArmBody::Value(self.or_expr()?)),
        };
        Ok(ArmBody::Stmt(Box::new(s)))
    }

    fn chain_limit(&mut self, n: usize) -> PResult<()> {
        if n > MAX_CHAIN {
            let d = Diagnostic::error("S026", "ifade çok uzun", self.span())
                .note(format!("tek ifadede en fazla {MAX_CHAIN} işlem zincirlenebilir"))
                .suggest("ifadeyi ara değişkenlere bölün");
            self.errors.push(d);
            return Err(Bail);
        }
        Ok(())
    }

    fn bin(&mut self, op: BinOp, l: Expr, r: Expr) -> Expr {
        let span = l.span.to(r.span);
        Expr { kind: ExprKind::Binary(op, Box::new(l), Box::new(r)), span }
    }

    fn or_expr(&mut self) -> PResult<Expr> {
        let mut l = self.and_expr()?;
        let mut n = 0;
        while self.eat_kw(Kw::Veya) {
            n += 1;
            self.chain_limit(n)?;
            let r = self.and_expr()?;
            l = self.bin(BinOp::Or, l, r);
        }
        Ok(l)
    }

    fn and_expr(&mut self) -> PResult<Expr> {
        let mut l = self.not_expr()?;
        let mut n = 0;
        while self.eat_kw(Kw::Ve) {
            n += 1;
            self.chain_limit(n)?;
            let r = self.not_expr()?;
            l = self.bin(BinOp::And, l, r);
        }
        Ok(l)
    }

    fn not_expr(&mut self) -> PResult<Expr> {
        // `değil değil x`: özyineleme yerine döngü (aşırı uzun zincir yığını taşırmasın).
        let mut starts = Vec::new();
        // `degil x`: ardından ifade gelen 'degil' adı yazım hatasıdır ('degil' adlı değişken
        // kendinden sonra başka bir ifadeyle birleşemez).
        if matches!(self.peek(), Tok::Ident(_))
            && matches!(self.peek_at(1), Tok::Ident(_) | Tok::Int(_) | Tok::Float(_) | Tok::Str(_) | Tok::LParen | Tok::Kw(_))
            && !matches!(self.peek_at(1), Tok::Kw(Kw::Ve | Kw::Veya | Kw::Ise | Kw::Iken | Kw::Icinde | Kw::Son))
        {
            self.fix_ascii_kw_at(Kw::Degil);
        }
        while self.at_kw(Kw::Degil) {
            starts.push(self.advance().span);
        }
        let mut e = self.cmp_expr()?;
        for start in starts.into_iter().rev() {
            let span = start.to(e.span);
            e = Expr { kind: ExprKind::Unary(UnOp::Not, Box::new(e)), span };
        }
        Ok(e)
    }

    fn cmp_expr(&mut self) -> PResult<Expr> {
        let l = self.coalesce_expr()?;
        let op = match self.peek() {
            // `x >>= 2`: karşılaştırma değil, bileşik atama.
            Tok::Gt if self.shr_at(&Tok::Ge) => return Ok(l),
            Tok::EqEq => BinOp::Eq,
            Tok::NotEq => BinOp::Ne,
            Tok::Lt => BinOp::Lt,
            Tok::Le => BinOp::Le,
            Tok::Gt => BinOp::Gt,
            Tok::Ge => BinOp::Ge,
            Tok::Assign => {
                // `eğer x = 5 ise` yaygın bir hatadır.
                if matches!(self.peek_at(1), Tok::Int(_) | Tok::Char(_) | Tok::Float(_) | Tok::Str(_) | Tok::Ident(_) | Tok::Kw(Kw::Dogru | Kw::Yanlis))
                    // `x = f(eğer k ise 1 yoksa 2 son)`: o 'ise' sağ taraftaki 'eğer'indir.
                    // `x = k.ise`: noktadan sonraki 'ise' alan adıdır.
                    && let Some(ise) = self
                        .tokens
                        .windows(2)
                        .skip(self.pos)
                        .position(|w| w[0].tok != Tok::Dot && matches!(w[1].tok, Tok::Newline | Tok::Kw(Kw::Ise | Kw::Eger)))
                        .map(|n| self.pos + n + 1)
                        .filter(|&i| self.tokens[i].tok == Tok::Kw(Kw::Ise))
                    // `t = k ise 1 yoksa 2 son`: atama doğru, eksik olan 'eğer'dir.
                    && (self.tokens[ise + 1].tok == Tok::Newline
                        || self.tokens[..self.pos].iter().rev().take_while(|t| t.tok != Tok::Newline).any(|t| t.tok == Tok::Kw(Kw::Eger)))
                {
                    let d = Diagnostic::error("S018", "koşulda '=' kullanılamaz", self.span())
                        .label("bu atama işleci")
                        .suggest("eşitlik karşılaştırması için '==' kullanın");
                    self.errors.push(d);
                    BinOp::Eq
                } else {
                    return Ok(l);
                }
            }
            _ => return Ok(l),
        };
        self.advance();
        let r = self.coalesce_expr()?;
        let e = self.bin(op, l, r);
        if matches!(self.peek(), Tok::EqEq | Tok::NotEq | Tok::Lt | Tok::Le | Tok::Gt | Tok::Ge) {
            let d = Diagnostic::error("S019", "karşılaştırmalar zincirlenemez", self.span());
            // `5 <m>`: sonuncu `sayı < ad >`.
            let d = match &e.kind {
                ExprKind::Binary(BinOp::Lt, a, b)
                    if matches!((&a.kind, &b.kind), (ExprKind::Int(_) | ExprKind::Float(_), ExprKind::Ident(_))) && self.at(&Tok::Gt) =>
                {
                    d.suggest("birimse sayıya bitişik yazılır: 5<m>; karşılaştırmaysa 've' ile bağlanır: 0 < x ve x < 10")
                }
                _ => d.suggest("iki karşılaştırmayı 've' ile bağlayın: 0 < x ve x < 10"),
            };
            self.errors.push(d);
            return Err(Bail);
        }
        Ok(e)
    }

    fn coalesce_expr(&mut self) -> PResult<Expr> {
        let l = self.range_expr()?;
        if self.eat(&Tok::QuestionQuestion) {
            let r = if matches!(self.peek(), Tok::Kw(Kw::Dondur | Kw::Firlat | Kw::Dur | Kw::Devam)) {
                let start = self.span();
                let ArmBody::Stmt(s) = self.arm_value(false)? else { unreachable!() };
                Expr { kind: ExprKind::Leave(s), span: start.to(self.prev_span()) }
            } else {
                self.coalesce_expr()?
            };
            return Ok(self.bin(BinOp::Coalesce, l, r));
        }
        Ok(l)
    }

    fn range_expr(&mut self) -> PResult<Expr> {
        let l = self.bit_expr()?;
        if matches!(self.peek(), Tok::DotDot | Tok::DotDotEq) {
            let incl = self.at(&Tok::DotDotEq);
            self.advance();
            let r = self.bit_expr()?;
            let span = l.span.to(r.span);
            return Ok(Expr { kind: ExprKind::Range(Box::new(l), Box::new(r), incl), span });
        }
        Ok(l)
    }

    /// Bitişik `>` ve `next`: `>>` ya da `>>=`.
    fn shr_at(&self, next: &Tok) -> bool {
        self.at(&Tok::Gt) && self.peek_at(1) == next && self.tokens[self.pos + 1].span.start == self.span().end
    }

    fn bit_op(&self) -> Option<BinOp> {
        Some(match self.peek() {
            Tok::Amp => BinOp::BitAnd,
            Tok::Pipe => BinOp::BitOr,
            Tok::Caret => BinOp::BitXor,
            Tok::Shl => BinOp::Shl,
            Tok::Gt if self.shr_at(&Tok::Gt) => BinOp::Shr,
            _ => return None,
        })
    }

    /// Bit işleçleri karşılaştırmadan sıkıdır; birbirleriyle ve aritmetikle ayraçsız karışamaz (öneri 009, 4.3).
    fn bit_expr(&mut self) -> PResult<Expr> {
        let mut l = self.add_expr()?;
        let mut n = 0;
        let mut first = None;
        while let Some(op) = self.bit_op() {
            n += 1;
            self.chain_limit(n)?;
            if first.is_some_and(|f| f != op) {
                self.mixed_bits(op, &l);
            } else if let ExprKind::Binary(o, ..) = l.kind
                && first.is_none()
            {
                self.mixed_bits(o, &l);
            }
            first = Some(op);
            self.advance();
            if op == BinOp::Shr {
                self.advance();
            }
            let r = self.add_expr()?;
            if let ExprKind::Binary(o, ..) = r.kind {
                self.mixed_bits(o, &r);
            }
            l = self.bin(op, l, r);
        }
        Ok(l)
    }

    fn mixed_bits(&mut self, op: BinOp, e: &Expr) {
        let d = Diagnostic::error("S029", format!("bit işlemi '{}' ile ayraçsız karışamaz", op.symbol()), e.span)
            .label("hangisinin önce yapılacağı yazılmalı")
            .note("diller burada ayrışır; okuyan yanılmasın diye ayraç istenir")
            .suggest("önce yapılacak işlemi ayraca alın: (a << 8) | b")
            .fix(Span { start: e.span.end, end: e.span.end }, ")")
            .fix(Span { start: e.span.start, end: e.span.start }, "(");
        self.errors.push(d);
    }

    fn add_expr(&mut self) -> PResult<Expr> {
        let mut l = self.mul_expr()?;
        let mut n = 0;
        loop {
            n += 1;
            self.chain_limit(n)?;
            let op = match self.peek() {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => return Ok(l),
            };
            self.advance();
            let r = self.mul_expr()?;
            l = self.bin(op, l, r);
        }
    }

    fn mul_expr(&mut self) -> PResult<Expr> {
        let mut l = self.unary()?;
        let mut n = 0;
        loop {
            n += 1;
            self.chain_limit(n)?;
            let op = match self.peek() {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Percent => BinOp::Mod,
                _ => return Ok(l),
            };
            self.advance();
            let r = self.unary()?;
            l = self.bin(op, l, r);
        }
    }

    fn unary(&mut self) -> PResult<Expr> {
        if self.at_claim() {
            // `2 * güvensiz "…" f(x) + 1`: neyi kapsadığı okunmaz.
            let sp = self.span();
            let x = self.claim()?;
            let d = Diagnostic::error("S030", "'güvensiz' ifadenin başına yazılır", sp)
                .note("sağındaki ifadenin tamamını kapsar; ortada yazılınca nereye kadar geçerli olduğu görünmez")
                .suggest("başa alın: güvensiz \"gerekçe\" dene f(x) — ya da ayraca alın: 2 * (güvensiz \"gerekçe\" f(x))");
            self.errors.push(d);
            return Ok(x);
        }
        if self.at_kw(Kw::Dene) {
            let start = self.advance().span;
            let x = self.unary()?;
            let span = start.to(x.span);
            return Ok(Expr { kind: ExprKind::Try(Box::new(x)), span });
        }
        if self.at_move() {
            let start = self.advance().span;
            let x = self.postfix()?;
            let span = start.to(x.span);
            if matches!(x.kind, ExprKind::Call(..) | ExprKind::OptChain(..)) {
                let d = Diagnostic::error("T128", "'taşı' yalnız bir değişkenin adından önce yazılır", span)
                    .note("çağrının sonucu zaten yenidir; 'taşı öz' alan yöntem de alıcısını kendisi devralır: d.bitir()")
                    .fix(Span { start: start.start, end: x.span.start }, "");
                self.errors.push(d);
                return Ok(x);
            }
            return Ok(Expr { kind: ExprKind::Move(Box::new(x)), span });
        }
        let mut starts = Vec::new();
        while matches!(self.peek(), Tok::Minus | Tok::Tilde) {
            starts.push((self.at(&Tok::Minus), self.advance().span));
        }
        // Sözcük ayırıcı 9223372036854775808'i (2^63) Int(i64::MIN) olarak verir; eksisiz geçersiz.
        let lit_pos = self.pos;
        let mut e = self.postfix()?;
        // 2^63 eksisiz yazılmışsa `tam`a sığmaz, `doğal64` olabilir (denetçi bakar).
        if !matches!(starts.last(), Some((true, _))) && matches!(self.tokens[lit_pos].tok, Tok::Int(i64::MIN)) {
            big_literal(&mut e);
        }
        let mut raw = matches!(e.kind, ExprKind::Int(_));
        for (minus, start) in starts.into_iter().rev() {
            let span = start.to(e.span);
            if !minus {
                raw = false;
                e = Expr { kind: ExprKind::Unary(UnOp::Inv, Box::new(e)), span };
                continue;
            }
            if matches!(e.kind, ExprKind::Int(i64::MIN)) && !raw {
                // -(-9223372036854775808) = 2^63: tam sayı sınırının dışında.
                let d = Diagnostic::error("S006", "tam sayı taşması", span)
                    .note("'tam' tipi -9223372036854775808 ile 9223372036854775807 arasındadır");
                self.errors.push(d);
            }
            raw = false;
            // Sabit katlama: -5 doğrudan sabit olur (en küçük tam sayı dahil).
            e = match e.kind {
                ExprKind::Int(n) => Expr { kind: ExprKind::Int(n.wrapping_neg()), span },
                ExprKind::Float(f) => Expr { kind: ExprKind::Float(-f), span },
                _ => Expr { kind: ExprKind::Unary(UnOp::Neg, Box::new(e)), span },
            };
        }
        Ok(e)
    }

    /// `i` uzaklığındaki `<` bir ölçü birimini mi açıyor (`<km/saat>`, `<1/sn>`)? Kapatan `>`in uzaklığı.
    fn units_end(&self, mut i: usize) -> Option<usize> {
        if *self.peek_at(i) != Tok::Lt {
            return None;
        }
        if *self.peek_at(i + 1) == Tok::Int(1) && *self.peek_at(i + 2) == Tok::Slash {
            i += 2;
        }
        loop {
            if !matches!(self.peek_at(i + 1), Tok::Ident(_)) {
                return None;
            }
            match self.peek_at(i + 2) {
                Tok::Star | Tok::Slash => i += 2,
                Tok::Gt => return Some(i + 2),
                _ => return None,
            }
        }
    }

    /// `units_end`in tanıdığı birim.
    fn units(&mut self) -> UnitExpr {
        let open = self.advance().span;
        let (mut parts, mut sign) = (Vec::new(), 1);
        loop {
            let t = self.advance();
            match t.tok {
                Tok::Ident(text) => parts.push((Name { text, span: t.span }, sign)),
                Tok::Star => sign = 1,
                Tok::Slash => sign = -1,
                Tok::Gt => return UnitExpr { parts, span: Span::new(open.end as usize, t.span.start as usize) },
                _ => {}
            }
        }
    }

    fn postfix(&mut self) -> PResult<Expr> {
        let mut e = self.primary()?;
        // `9.81<m/sn2>`: sayıya bitişik `<birim>` (öneri 032). Öteki okunuşu zincir karşılaştırmadır, o da hatadır.
        if matches!(e.kind, ExprKind::Int(_) | ExprKind::Float(_)) && self.span().start == e.span.end && self.units_end(0).is_some() {
            let u = self.units();
            let span = e.span.to(self.prev_span());
            e = Expr { kind: ExprKind::Quantity(Box::new(e), u), span };
        }
        loop {
            match self.peek() {
                Tok::LParen => {
                    e = self.call_args(e)?;
                }
                Tok::Lt
                    if matches!(&e.kind, ExprKind::Field(_, n) if n.text == "çevir")
                        && (self.units_end(0).is_some() || (self.peek_at(1), self.peek_at(2)) == (&Tok::Int(1), &Tok::Gt)) =>
                {
                    let u = self.units();
                    let span = e.span.to(self.prev_span());
                    e = Expr { kind: ExprKind::TypeArgs(Box::new(e), vec![TypeExpr::Unit(u)]), span };
                }
                Tok::Lt if matches!(e.kind, ExprKind::Ident(_) | ExprKind::Field(..)) && self.at_type_args() => {
                    self.advance();
                    let mut ts = vec![self.type_expr()?];
                    while self.eat(&Tok::Comma) {
                        ts.push(self.type_expr()?);
                    }
                    let span = e.span.to(self.expect(Tok::Gt, "tip argümanlarını kapatmak için")?);
                    e = Expr { kind: ExprKind::TypeArgs(Box::new(e), ts), span };
                }
                Tok::LBracket => {
                    self.advance();
                    self.nl();
                    let idx = self.expr()?;
                    self.nl();
                    let end = self.expect(Tok::RBracket, "indeksi kapatmak için")?;
                    let span = e.span.to(end);
                    e = Expr { kind: ExprKind::Index(Box::new(e), Box::new(idx)), span };
                }
                Tok::Question if *self.peek_at(1) == Tok::Dot => {
                    self.advance();
                    self.advance();
                    let name = match self.peek().clone() {
                        Tok::Kw(k) => {
                            let span = self.advance().span;
                            Name { text: k.text().to_string(), span }
                        }
                        _ => self.ident("alan ya da yöntem adı")?,
                    };
                    let args = if self.at(&Tok::LParen) {
                        // Çağrıyı normal yolla ayrıştırıp argümanları al.
                        let dummy = Expr { kind: ExprKind::Nil, span: name.span };
                        let call = self.call_args(dummy)?;
                        match call.kind {
                            ExprKind::Call(_, a) => Some(a),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    let span = e.span.to(self.prev_span());
                    e = Expr { kind: ExprKind::OptChain(Box::new(e), name, args), span };
                }
                Tok::Dot => {
                    self.advance();
                    // Noktadan sonra anahtar kelimeler de ad olabilir: liste.son()
                    let name = match self.peek().clone() {
                        Tok::Kw(k) => {
                            let span = self.advance().span;
                            Name { text: k.text().to_string(), span }
                        }
                        _ => self.ident("alan ya da yöntem adı")?,
                    };
                    let span = e.span.to(name.span);
                    e = Expr { kind: ExprKind::Field(Box::new(e), name), span };
                }
                _ => return Ok(e),
            }
        }
    }

    /// `f<T>(`: tip argümanı mı, karşılaştırma mı? `a < b > (c)` zincirdir, karşılaştırma olarak zaten geçersizdir. Tek belirsiz
    /// yazım argüman listesindeki `x < a, b > (c)`dir: adların hepsi tip adı gibi yazılmışsa (yerleşik ya da büyük harfle) tiptir.
    fn at_type_args(&self) -> bool {
        let (mut angle, mut comma, mut typeish) = (0, false, true);
        // Açık `fonksiyon(`lardaki `<` derinliği: `f<fonksiyon(dizi<tam>) -> tam>(…)`.
        let mut parens = Vec::new();
        let mut skip = 0;
        for i in 0..200 {
            if i < skip {
                continue;
            }
            match self.peek_at(i) {
                // `ondalık<km/saat>`
                Tok::Ident(t) if t == "ondalık" && self.units_end(i + 1).is_some() => skip = self.units_end(i + 1).unwrap() + 1,
                Tok::Lt => angle += 1,
                Tok::Gt if parens.last() == Some(&angle) => return false,
                Tok::Gt => {
                    angle -= 1;
                    if angle == 0 {
                        return *self.peek_at(i + 1) == Tok::LParen && (typeish || !comma);
                    }
                }
                Tok::Comma => comma |= angle == 1 && parens.is_empty(),
                Tok::Ident(w) if *self.peek_at(i + 1) != Tok::Dot => {
                    typeish &= BUILTIN_TYPES.contains(&w.as_str()) || w.starts_with(char::is_uppercase);
                }
                Tok::Ident(_) | Tok::Dot | Tok::Question | Tok::Arrow | Tok::Kw(Kw::Fonksiyon | Kw::Yok | Kw::Firlatir) => {}
                Tok::Int(_) if angle > 1 => {}
                Tok::LParen if matches!(self.peek_at(i - 1), Tok::Kw(Kw::Fonksiyon)) => parens.push(angle),
                Tok::RParen if parens.last() == Some(&angle) => {
                    parens.pop();
                }
                _ => return false,
            }
        }
        false
    }

    /// `(` ile başlayan argüman listesini ayrıştırır ve çağrı ifadesi kurar.
    fn call_args(&mut self, mut e: Expr) -> PResult<Expr> {
        self.advance();
        self.nl();
        let mut args = Vec::new();
        while !self.at(&Tok::RParen) {
            let name = if matches!(self.peek(), Tok::Ident(_)) && *self.peek_at(1) == Tok::Colon {
                let n = self.ident("argüman adı")?;
                self.advance();
                Some(n)
            } else {
                None
            };
            let inout = if self.at_inout() {
                let sp = self.span();
                self.advance();
                Some(sp)
            } else {
                None
            };
            let value = if self.at_short_fn() { self.short_fn()? } else { self.expr()? };
            args.push(Arg { name, value, inout });
            self.nl();
            if !self.eat(&Tok::Comma) {
                break;
            }
            self.nl();
        }
        self.nl();
        let end = self.expect(Tok::RParen, "çağrıyı kapatmak için")?;
        let span = e.span.to(end);
        e = Expr { kind: ExprKind::Call(Box::new(e), args), span };
        Ok(e)
    }

    /// `(a, b) =>` (öneri 024); yanlış yazılmışları da (`x =>`, `(x: tam) =>`, `|x|`) alır ki doğrusu söylensin.
    fn at_short_fn(&self) -> bool {
        match self.peek() {
            Tok::Ident(_) => *self.peek_at(1) == Tok::FatArrow,
            Tok::Pipe => matches!(self.peek_at(1), Tok::Ident(_)),
            Tok::LParen if matches!(self.peek_at(1), Tok::Ident(_) | Tok::RParen | Tok::Kw(_)) => {
                let mut depth = 0;
                for (i, t) in self.tokens[self.pos..].iter().enumerate() {
                    match t.tok {
                        Tok::LParen => depth += 1,
                        Tok::RParen => depth -= 1,
                        Tok::Newline | Tok::Eof => return false,
                        _ => {}
                    }
                    if depth == 0 {
                        return *self.peek_at(i + 1) == Tok::FatArrow;
                    }
                }
                false
            }
            _ => false,
        }
    }

    /// `(a, b) => ifade`: çağrının argümanında kısa isimsiz fonksiyon (öneri 024).
    fn short_fn(&mut self) -> PResult<Expr> {
        let start = self.span();
        let mut params = Vec::new();
        let mut typed = false;
        let bar = self.at(&Tok::Pipe);
        let bare = !bar && !self.at(&Tok::LParen);
        if !bare {
            self.advance();
        }
        while let Tok::Ident(_) = self.peek() {
            let name = self.ident("parametre adı")?;
            if self.eat(&Tok::Colon) {
                typed = true;
                self.type_expr()?;
            }
            params.push(Param { ty: TypeExpr::Named(name.clone()), name, default: None, inout: false, moved: false, outer: None });
            if bare || !self.eat(&Tok::Comma) {
                break;
            }
        }
        if !bare && !self.eat(if bar { &Tok::Pipe } else { &Tok::RParen }) {
            let d = self.error_here(format!("kısa fonksiyonun parametresinde yalnız ad yazılır, {} bulundu", self.peek().describe()));
            self.errors.push(
                Diagnostic { code: "S034", ..d }
                    .note("'değiştir', 'taşı' ve varsayılan değer yalnız uzun biçimde olur: fonksiyon(...) ... son"),
            );
            return Err(Bail);
        }
        let head = start.to(self.prev_span());
        let names: Vec<_> = params.iter().map(|p| p.name.text.as_str()).collect();
        let right = format!("({})", names.join(", "));
        if bar || bare || typed {
            let say = if typed {
                "kısa fonksiyonun parametresine tip yazılmaz; tip çağrılan yerden gelir"
            } else {
                "kısa fonksiyonun parametreleri ayraç içinde yazılır"
            };
            let d = Diagnostic::error("S034", say, head).suggest(format!("{right} => ..."));
            // `|x| x > 5`te ok da yok.
            let arrow = if self.at(&Tok::FatArrow) { "" } else { " =>" };
            self.errors.push(d.fix(head, format!("{right}{arrow}")));
        }
        if !self.eat(&Tok::FatArrow) && !bar {
            unreachable!("at_short_fn '=>' gördü");
        }
        self.nl();
        let long = format!(
            "birden çok adım için: fonksiyon({}) -> ... döndür ... son",
            names.iter().map(|n| format!("{n}: ...")).collect::<Vec<_>>().join(", ")
        );
        if self.at_kw(Kw::Dondur) {
            let sp = self.advance().span;
            let cut = Span { start: sp.start, end: self.span().start };
            let d = Diagnostic::error("S034", "kısa fonksiyonda 'döndür' yazılmaz; '=>' işaretinden sonraki değer kendiliğinden döner", sp);
            self.errors.push(d.note(long.clone()).fix(cut, ""));
        }
        let body = self.expr()?;
        if self.peek().assigns() {
            let d = self.error_here("kısa fonksiyonun gövdesi tek ifadedir, atama yazılmaz").suggest(long);
            self.errors.push(Diagnostic { code: "S034", ..d });
            return Err(Bail);
        }
        let (span, at) = (start.to(body.span), body.span);
        let f = FnDecl {
            short: true,
            name: Name { text: "<isimsiz>".into(), span: head },
            type_params: Vec::new(),
            bounds: Vec::new(),
            has_self: false,
            self_inout: false,
            self_moved: false,
            self_span: Span::default(),
            params,
            ret: None,
            throws: None,
            body: vec![Stmt::Return(Some(body), at)],
            span,
            public: false,
            unsafe_: false,
        };
        Ok(Expr { kind: ExprKind::Lambda(Box::new(f)), span })
    }

    fn primary(&mut self) -> PResult<Expr> {
        let start = self.span();
        if let Some(r) = self.memory() {
            return r;
        }
        // `yaz(başlat f(1))`: görev yalnız değişken tanımında başlatılır; çağrı yine okunur ki başka hata çıkmasın.
        if matches!(self.peek(), Tok::Ident(w) if w == "başlat") && matches!(self.peek_at(1), Tok::Ident(_)) {
            self.errors.push(
                Diagnostic::error("T107", "'başlat' yalnız değişken tanımında yazılır", start)
                    .suggest("önce görevi başlatın: değişken g = başlat f(...); sonra sonucu alın: g.sonuç()"),
            );
            self.advance();
            return self.primary();
        }
        let kind = match self.peek().clone() {
            Tok::Big(n) => {
                self.advance();
                ExprKind::Big(n)
            }
            Tok::Int(n) => {
                self.advance();
                ExprKind::Int(n)
            }
            Tok::Char(c) => {
                self.advance();
                ExprKind::Char(c)
            }
            Tok::Float(f) => {
                self.advance();
                ExprKind::Float(f)
            }
            Tok::Str(s) => {
                self.advance();
                ExprKind::Str(s)
            }
            Tok::StrBegin(s) => return self.interp(s),
            Tok::Kw(Kw::Dogru) => {
                self.advance();
                ExprKind::Bool(true)
            }
            Tok::Kw(Kw::Yanlis) => {
                self.advance();
                ExprKind::Bool(false)
            }
            Tok::Kw(Kw::Yok) => {
                self.advance();
                ExprKind::Nil
            }
            Tok::Kw(Kw::Oz) => {
                self.advance();
                ExprKind::SelfRef
            }
            Tok::Ident(name) => {
                self.advance();
                ExprKind::Ident(name)
            }
            Tok::LParen if self.at_short_fn() => {
                let d = Diagnostic::error("S034", "kısa fonksiyon yalnız bir çağrının argümanında yazılır", start)
                    .note("parametrelerin tipi çağrılan fonksiyondan gelir: sayılar.süz((x) => x > 5)")
                    .suggest("burada uzun biçimi yazın: fonksiyon(x: tam) -> tam döndür x + 1 son");
                self.errors.push(d);
                // Kalanı okunur ki ardından ilgisiz hata çıkmasın.
                let n = self.errors.len();
                let r = self.short_fn();
                self.errors.truncate(n);
                return r;
            }
            Tok::LParen => {
                self.advance();
                self.nl();
                let e = self.expr()?;
                self.nl();
                let end = self.expect(Tok::RParen, "parantezi kapatmak için")?;
                return Ok(Expr { kind: ExprKind::Paren(Box::new(e)), span: start.to(end) });
            }
            Tok::LBracket => {
                self.advance();
                self.nl();
                if self.eat(&Tok::Colon) {
                    self.nl();
                    let end = self.expect(Tok::RBracket, "boş haritayı kapatmak için")?;
                    return Ok(Expr { kind: ExprKind::Map(Vec::new()), span: start.to(end) });
                }
                if self.at(&Tok::RBracket) {
                    let end = self.advance().span;
                    return Ok(Expr { kind: ExprKind::Array(Vec::new()), span: start.to(end) });
                }
                let first = self.expr()?;
                self.nl();
                if self.eat(&Tok::Colon) {
                    self.nl();
                    let v = self.expr()?;
                    let mut pairs = vec![(first, v)];
                    self.nl();
                    while self.eat(&Tok::Comma) {
                        self.nl();
                        if self.at(&Tok::RBracket) {
                            break;
                        }
                        let k = self.expr()?;
                        self.nl();
                        self.expect(Tok::Colon, "harita öğesinde")?;
                        self.nl();
                        let v = self.expr()?;
                        pairs.push((k, v));
                        self.nl();
                    }
                    self.nl();
                    let end = self.expect(Tok::RBracket, "haritayı kapatmak için")?;
                    return Ok(Expr { kind: ExprKind::Map(pairs), span: start.to(end) });
                }
                if self.eat(&Tok::Semi) {
                    self.nl();
                    let n = self.expr()?;
                    self.nl();
                    let end = self.expect(Tok::RBracket, "diziyi kapatmak için")?;
                    return Ok(Expr { kind: ExprKind::Fill(Box::new(first), Box::new(n)), span: start.to(end) });
                }
                let mut items = vec![first];
                while self.eat(&Tok::Comma) {
                    self.nl();
                    if self.at(&Tok::RBracket) {
                        break;
                    }
                    items.push(self.expr()?);
                    self.nl();
                }
                self.nl();
                let end = self.expect(Tok::RBracket, "diziyi kapatmak için")?;
                return Ok(Expr { kind: ExprKind::Array(items), span: start.to(end) });
            }
            Tok::Kw(Kw::Fonksiyon) => {
                // İsimsiz fonksiyon: fonksiyon(x: tam) -> tam ... son
                self.opened(Body::Code);
                let fstart = self.advance().span;
                let (_, _, _, _, params) = self.params(false)?;
                let ret = if self.eat(&Tok::Arrow) { Some(self.type_expr()?) } else { None };
                if self.at(&Tok::FatArrow) {
                    self.open.pop();
                    let cut = fstart.to(self.span());
                    let names: Vec<_> = params.iter().map(|p: &Param| p.name.text.as_str()).collect();
                    let short = format!("({}) =>", names.join(", "));
                    let d = Diagnostic::error("S034", "kısa fonksiyonda 'fonksiyon' sözcüğü ve tip yazılmaz", cut)
                        .suggest(format!("{short} ..."));
                    self.errors.push(d.fix(cut, short));
                    return Err(Bail);
                }
                let throws = self.throws_clause()?;
                let body = self.block(BLOCK_END);
                let end = self.close_block("fonksiyon", fstart)?;
                let span = fstart.to(end);
                let name = Name { text: "<isimsiz>".into(), span: fstart };
                let f = FnDecl {
                    short: false,
                    name,
                    type_params: Vec::new(),
                    bounds: Vec::new(),
                    has_self: false,
                    self_inout: false,
                    self_moved: false,
                    self_span: Span::default(),
                    params,
                    ret,
                    throws,
                    body,
                    span,
                    public: false,
                    unsafe_: false,
                };
                return Ok(Expr { kind: ExprKind::Lambda(Box::new(f)), span });
            }
            Tok::Kw(Kw::Eger) => {
                return self.choice_if();
            }
            Tok::Kw(Kw::Esle) => {
                let s = self.match_block(true)?;
                return Ok(Expr { span: s.span(), kind: ExprKind::Choice(Box::new(s)) });
            }
            Tok::Kw(k) => {
                let word = k.text();
                let d = Diagnostic::error("S020", format!("'{word}' burada kullanılamaz"), start).label("ifade bekleniyordu");
                let before = |n: usize| self.pos.checked_sub(n).map(|i| &self.tokens[i].tok);
                self.errors.push(match (k, before(1)) {
                    (Kw::Dondur | Kw::Firlat | Kw::Dur | Kw::Devam, Some(Tok::LParen)) if before(2) == Some(&Tok::QuestionQuestion) => {
                        d.suggest(format!("ayraçsız yazın: ... ?? {word}"))
                    }
                    (Kw::Dondur | Kw::Firlat | Kw::Dur | Kw::Devam, _) => d
                        .note(format!("'{word}' değer vermez; ifadede yalnız '??' işlecinin ya da 'yakala ... =>' kolunun sağında durur"))
                        .suggest(format!("değer yoksa çıkmak için: sabit y = x ?? {word}")),
                    (Kw::Degil, Some(op)) if !matches!(op, Tok::Newline) => {
                        d.note("'değil' karşılaştırmadan ve hesaptan sonra uygulanır").suggest(match op {
                            Tok::EqEq => "eşit olmamak için: a != b — tersiyle karşılaştırmak için ayraç: a == (değil b)",
                            _ => "ayraç içine alın: (değil b)",
                        })
                    }
                    _ => d.note(format!("'{word}' bir anahtar kelimedir; değer yerine kullanılamaz")),
                });
                return Err(Bail);
            }
            other => {
                let d = self.error_here(format!("ifade bekleniyordu, {} bulundu", other.describe()));
                self.errors.push(d);
                return Err(Bail);
            }
        };
        Ok(Expr { kind, span: start })
    }

    fn interp(&mut self, first: String) -> PResult<Expr> {
        let start = self.advance().span;
        let mut parts = Vec::new();
        if !first.is_empty() {
            parts.push(InterpPart::Lit(first));
        }
        loop {
            if matches!(self.peek(), Tok::StrMid(_) | Tok::StrEnd(_)) {
                let d = Diagnostic::error("S021", "metin içinde boş '{}'", self.span())
                    .suggest("süslü parantez içine bir ifade yazın ya da süslü parantez için \\{ kullanın");
                self.errors.push(d);
            } else {
                let e = self.expr()?;
                parts.push(InterpPart::Expr(e));
            }
            match self.peek().clone() {
                Tok::StrMid(s) => {
                    self.advance();
                    if !s.is_empty() {
                        parts.push(InterpPart::Lit(s));
                    }
                }
                Tok::StrEnd(s) => {
                    let end = self.advance().span;
                    if !s.is_empty() {
                        parts.push(InterpPart::Lit(s));
                    }
                    return Ok(Expr { kind: ExprKind::Interp(parts), span: start.to(end) });
                }
                _ => {
                    let d = self.error_here("metin içi ifade '}' ile kapatılmalı");
                    self.errors.push(d);
                    return Err(Bail);
                }
            }
        }
    }
}

/// Tipin boş başlangıç değeri (T4a önerisi); bilinmeyen tipte yok.
fn empty_value(t: &TypeExpr) -> Option<&'static str> {
    match t {
        TypeExpr::Optional(..) => Some("yok"),
        TypeExpr::Named(n) => match n.text.as_str() {
            t if t == "tam" || crate::tip::Num::parse(t).is_some() => Some("0"),
            "ondalık" => Some("0.0"),
            "metin" => Some("\"\""),
            "mantık" => Some("yanlış"),
            _ => None,
        },
        TypeExpr::Generic(n, a, _) => match n.text.as_str() {
            "dizi" if a.len() == 1 => Some("[]"),
            "harita" => Some("[:]"),
            _ => None,
        },
        TypeExpr::Func(..) | TypeExpr::Unit(..) | TypeExpr::Bits(..) | TypeExpr::Len(..) | TypeExpr::Big(..) => None,
    }
}

/// `9223372036854775808` ya da `9223372036854775808.metin()`: en içteki yazılı sayı.
fn big_literal(e: &mut Expr) {
    match &mut e.kind {
        ExprKind::Int(i64::MIN) => e.kind = ExprKind::Big(1 << 63),
        ExprKind::Call(x, _) | ExprKind::Field(x, _) | ExprKind::Index(x, _) => big_literal(x),
        _ => {}
    }
}
