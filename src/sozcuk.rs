//! Sözcük ayrıştırıcı (lexer): kaynak metni simge (token) dizisine çevirir.
//!
//! Kurallar:
//! - Kaynak UTF-8'dir; adlar Türkçe harf içerebilir (ç ğ ı İ ö ş ü).
//! - Anahtar kelimeler ayrılmıştır; birebir eşleşme gerekir ("son" yasak, "sonuç" serbest).
//! - Satır sonu deyim ayırıcıdır. Parantez/köşeli parantez içinde ve bir satır
//!   işleç, virgül ya da açık parantezle bittiğinde satır sonu yok sayılır.
//!   Bir sonraki satır `.ad` ile başlıyorsa (zincirleme çağrı) da yok sayılır.
//! - Metin içi ifade: `"Merhaba {isim}!"`. Süslü parantezin kendisi için `\{`.

use crate::hata::{Diagnostic, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kw {
    Degisken,
    Sabit,
    Eger,
    Ise,
    Yoksa,
    Son,
    Iken,
    Her,
    Icinde,
    Dongu,
    Dur,
    Devam,
    Fonksiyon,
    Dondur,
    Yapi,
    Cesit,
    Arayuz,
    Uygula,
    Esle,
    Dene,
    Yakala,
    Firlat,
    Firlatir,
    Sarar,
    Dogru,
    Yanlis,
    Yok,
    Ve,
    Veya,
    Degil,
    Kullan,
    Oz,
}

/// Anahtar kelime tablosu. Sıra belgelerde de bu şekilde listelenir.
pub const KEYWORDS: &[(&str, Kw)] = &[
    ("değişken", Kw::Degisken),
    ("sabit", Kw::Sabit),
    ("eğer", Kw::Eger),
    ("ise", Kw::Ise),
    ("yoksa", Kw::Yoksa),
    ("son", Kw::Son),
    ("döngü", Kw::Dongu),
    ("iken", Kw::Iken),
    ("her", Kw::Her),
    ("içinde", Kw::Icinde),
    ("dur", Kw::Dur),
    ("devam", Kw::Devam),
    ("fonksiyon", Kw::Fonksiyon),
    ("döndür", Kw::Dondur),
    ("yapı", Kw::Yapi),
    ("çeşit", Kw::Cesit),
    ("arayüz", Kw::Arayuz),
    ("uygula", Kw::Uygula),
    ("eşle", Kw::Esle),
    ("dene", Kw::Dene),
    ("yakala", Kw::Yakala),
    ("fırlat", Kw::Firlat),
    ("fırlatır", Kw::Firlatir),
    ("sarar", Kw::Sarar),
    ("doğru", Kw::Dogru),
    ("yanlış", Kw::Yanlis),
    ("yok", Kw::Yok),
    ("ve", Kw::Ve),
    ("veya", Kw::Veya),
    ("değil", Kw::Degil),
    ("kullan", Kw::Kullan),
    ("öz", Kw::Oz),
];

impl Tok {
    /// `=`, `+=`…
    pub fn assigns(&self) -> bool {
        matches!(self, Tok::Assign | Tok::PlusAssign | Tok::MinusAssign | Tok::StarAssign | Tok::SlashAssign | Tok::PercentAssign)
    }
}

impl Kw {
    pub fn text(self) -> &'static str {
        KEYWORDS.iter().find(|(_, k)| *k == self).map(|(s, _)| *s).unwrap_or("?")
    }
}

pub fn keyword(s: &str) -> Option<Kw> {
    KEYWORDS.iter().find(|(t, _)| *t == s).map(|(_, k)| *k)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Int(i64),
    /// `'a'`: harfin kodu (öneri 042).
    Char(char),
    /// `tam`a sığmayan yazılı sayı.
    Big(u64),
    Float(f64),
    /// Metin içi ifade içermeyen düz metin.
    Str(String),
    /// `"... {` : metin içi ifadeden önceki parça.
    StrBegin(String),
    /// `} ... {` : iki ifade arasındaki parça.
    StrMid(String),
    /// `} ..."` : son parça.
    StrEnd(String),
    Ident(String),
    Kw(Kw),
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Dot,
    Colon,
    Semi,
    Arrow,
    FatArrow,
    DotDot,
    DotDotEq,
    Question,
    QuestionQuestion,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Assign,
    PlusAssign,
    MinusAssign,
    StarAssign,
    SlashAssign,
    PercentAssign,
    AmpAssign,
    PipeAssign,
    CaretAssign,
    ShlAssign,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Pipe,
    Amp,
    Caret,
    Tilde,
    /// `>>` tek simge değildir: `dizi<dizi<tam>>` kapanışıyla karışır, ayrıştırıcı bitişik iki `>`i birleştirir.
    Shl,
    Newline,
    Eof,
}

impl Tok {
    /// Hata mesajlarında simgenin okunur adı.
    pub fn describe(&self) -> String {
        match self {
            Tok::Int(n) => format!("sayı '{n}'"),
            Tok::Big(n) => format!("sayı '{n}'"),
            Tok::Char(c) => format!("harf '{}'", c.escape_debug()),
            Tok::Float(f) => format!("sayı '{f}'"),
            Tok::Str(_) | Tok::StrBegin(_) | Tok::StrMid(_) | Tok::StrEnd(_) => "metin".into(),
            Tok::Ident(s) => format!("'{s}'"),
            Tok::Kw(k) => format!("'{}'", k.text()),
            Tok::Newline => "satır sonu".into(),
            Tok::Eof => "dosya sonu".into(),
            t => format!("'{}'", t.symbol()),
        }
    }

    pub fn symbol(&self) -> &'static str {
        match self {
            Tok::LParen => "(",
            Tok::RParen => ")",
            Tok::LBracket => "[",
            Tok::RBracket => "]",
            Tok::LBrace => "{",
            Tok::RBrace => "}",
            Tok::Comma => ",",
            Tok::Dot => ".",
            Tok::Colon => ":",
            Tok::Semi => ";",
            Tok::Arrow => "->",
            Tok::FatArrow => "=>",
            Tok::DotDot => "..",
            Tok::DotDotEq => "..=",
            Tok::Question => "?",
            Tok::QuestionQuestion => "??",
            Tok::Plus => "+",
            Tok::Minus => "-",
            Tok::Star => "*",
            Tok::Slash => "/",
            Tok::Percent => "%",
            Tok::Assign => "=",
            Tok::PlusAssign => "+=",
            Tok::MinusAssign => "-=",
            Tok::StarAssign => "*=",
            Tok::SlashAssign => "/=",
            Tok::PercentAssign => "%=",
            Tok::EqEq => "==",
            Tok::NotEq => "!=",
            Tok::Lt => "<",
            Tok::Le => "<=",
            Tok::Gt => ">",
            Tok::Ge => ">=",
            Tok::Pipe => "|",
            Tok::Amp => "&",
            Tok::Caret => "^",
            Tok::Tilde => "~",
            Tok::Shl => "<<",
            Tok::AmpAssign => "&=",
            Tok::PipeAssign => "|=",
            Tok::CaretAssign => "^=",
            Tok::ShlAssign => "<<=",
            _ => "",
        }
    }

    /// Bu simgeyle biten satır bir sonraki satırda devam eder.
    /// `>` bilerek yoktur: satır sonundaki `dizi<metin>` tip parametresini kapatır.
    pub fn continues_line(&self) -> bool {
        matches!(
            self,
            Tok::Plus
                | Tok::Minus
                | Tok::Star
                | Tok::Slash
                | Tok::Percent
                | Tok::Assign
                | Tok::PlusAssign
                | Tok::MinusAssign
                | Tok::StarAssign
                | Tok::SlashAssign
                | Tok::PercentAssign
                | Tok::AmpAssign
                | Tok::PipeAssign
                | Tok::CaretAssign
                | Tok::ShlAssign
                | Tok::Amp
                | Tok::Pipe
                | Tok::Caret
                | Tok::Tilde
                | Tok::Shl
                | Tok::EqEq
                | Tok::NotEq
                | Tok::Lt
                | Tok::Le
                | Tok::Ge
                | Tok::Comma
                | Tok::Dot
                | Tok::LParen
                | Tok::LBracket
                | Tok::Arrow
                | Tok::DotDot
                | Tok::DotDotEq
                | Tok::QuestionQuestion
                | Tok::Kw(Kw::Ve)
                | Tok::Kw(Kw::Veya)
                | Tok::Kw(Kw::Degil)
        )
    }
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
    /// Satırın ilk simgesiyse girintisi. Yalnız hatalı bloğun hangi `son` ile bittiğini seçerken bakılır; girintinin anlamı yoktur.
    pub indent: Option<u32>,
}

enum Mode {
    /// Metin içi ifade; içteki süslü parantez derinliği.
    Interp { braces: u32, parens: u32 },
}

pub struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    tokens: Vec<Token>,
    /// Hatalar ve sözcük uyarıları (U013).
    pub errors: Vec<Diagnostic>,
    modes: Vec<Mode>,
    /// ( ve [ derinliği (en dış düzey için).
    nesting: u32,
    /// Python taban bölmesine benzeyen yorumlar (B2); adları dosya bitince denetlenir.
    floor_comments: Vec<FloorComment>,
    /// Ana okuma. Yorum kuyruğunu okuyan iç çağrıda (false) aday aranmaz ve `//` işleçtir (`/` simgesi).
    scan_floor: bool,
}

/// `a // 5` adayı: `//`nın konumu, `//=` mi, kuyruktaki adlar (dosyada tanımlı olmalı) ve kuyrukta yine bölme
/// sayılan `//`ların konumları (`yaz(a // 2, b // 2)`).
struct FloorComment {
    at: usize,
    compound: bool,
    names: Vec<String>,
    ops: Vec<usize>,
}

/// Simgeler ve tanılar. Tanılar hata ya da uyarı olabilir (`Severity`).
/// Latin harfiyle aynı görünen Kiril ya da Yunan harfinin Latin karşılığı (öneri 031).
fn twin(c: char) -> Option<char> {
    const TWINS: &[(&str, &str)] =
        &[("авеорсухіјѕһԁԛԝ", "abeopcyxijshdqw"), ("АВЕКМНОРСТУХІЈЅԌԚԜ", "ABEKMHOPCTYXIJSGQW"), ("ΑΒΕΖΗΙΚΜΝΟΡΤΥΧο", "ABEZHIKMNOPTYXo")];
    if !('\u{370}'..'\u{530}').contains(&c) {
        return None;
    }
    TWINS.iter().find_map(|(a, b)| a.chars().position(|x| x == c).and_then(|i| b.chars().nth(i)))
}

pub fn lex(src: &str) -> (Vec<Token>, Vec<Diagnostic>) {
    lex_with(src, true)
}

fn lex_with(src: &str, scan_floor: bool) -> (Vec<Token>, Vec<Diagnostic>) {
    let mut lx = Lexer {
        src,
        bytes: src.as_bytes(),
        // Kimi düzenleyicilerin dosya başına koyduğu görünmez işaret (BOM) atlanır.
        pos: if src.starts_with('\u{feff}') { 3 } else { 0 },
        tokens: Vec::with_capacity(src.len() / 4),
        errors: Vec::new(),
        modes: Vec::new(),
        nesting: 0,
        floor_comments: Vec::new(),
        scan_floor,
    };
    lx.run();
    (lx.tokens, lx.errors)
}

impl<'a> Lexer<'a> {
    fn peek_char(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }
    fn peek_byte(&self, ahead: usize) -> u8 {
        *self.bytes.get(self.pos + ahead).unwrap_or(&0)
    }
    fn push(&mut self, tok: Tok, start: usize) {
        let blank = self.bytes[..start].iter().rev().take_while(|b| matches!(b, b' ' | b'\t')).count();
        let first = start == blank || self.bytes[start - blank - 1] == b'\n';
        self.tokens.push(Token { tok, span: Span::new(start, self.pos), indent: first.then_some(blank as u32) });
    }
    fn err(&mut self, d: Diagnostic) {
        self.errors.push(d);
    }

    /// Metin içi ifadede satır sonu yok sayılır. Parantez içindeki satır sonlarını
    /// çözümleyici ele alır (parantez içinde çok satırlı isimsiz fonksiyon olabilir).
    fn in_parens(&self) -> bool {
        matches!(self.modes.last(), Some(Mode::Interp { .. }))
    }

    fn newline(&mut self, start: usize) {
        if self.in_parens() {
            return;
        }
        match self.tokens.last() {
            None => return,
            Some(t) if t.tok == Tok::Newline || t.tok == Tok::Semi || t.tok.continues_line() => return,
            _ => {}
        }
        // Sonraki anlamlı satır `.ad` ile başlıyorsa zincir devam ediyor demektir.
        let mut p = self.pos;
        loop {
            while p < self.bytes.len() && matches!(self.bytes[p], b' ' | b'\t' | b'\r' | b'\n') {
                p += 1;
            }
            if self.bytes[p..].starts_with(b"//") {
                while p < self.bytes.len() && self.bytes[p] != b'\n' {
                    p += 1;
                }
                continue;
            }
            break;
        }
        if p + 1 < self.bytes.len() && self.bytes[p] == b'.' && self.bytes[p + 1] != b'.' {
            return;
        }
        self.tokens.push(Token { tok: Tok::Newline, span: Span::new(start, start + 1), indent: None });
    }

    /// Görünmez yön karakterleri metnin ekrandaki sırasını değiştirir: okunan kod çalışan kod olmaz (CVE-2021-42574).
    fn bidi(&mut self) {
        let mut at = 0;
        while let Some(i) = self.bytes[at..].iter().position(|b| *b == 0xe2) {
            at += i;
            let c = self.src[at..].chars().next().unwrap();
            if matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
                self.err(
                    Diagnostic::error("S036", format!("görünmez yön karakteri (U+{:04X})", c as u32), Span::new(at, at + 3))
                        .note("yazının ekrandaki sırasını değiştirir; okuyanı yanıltmak için kullanılabilir")
                        .suggest(format!("silin; metinde gerekiyorsa kaçışla yazın: \\u{{{:x}}}", c as u32)),
                );
            }
            at += 3;
        }
    }

    fn run(&mut self) {
        self.bidi();
        while self.pos < self.bytes.len() {
            let start = self.pos;
            let b = self.bytes[self.pos];
            match b {
                b' ' | b'\t' | b'\r' => self.pos += 1,
                b'\n' => {
                    self.pos += 1;
                    self.newline(start);
                }
                // Yorum kuyruğunda `//` yine Python bölmesi olabilir (`yaz(a // 2, b // 2)`): tek `/` simgesi.
                b'/' if self.peek_byte(1) == b'/' && !self.scan_floor => {
                    self.pos += 2;
                    self.push(Tok::Slash, start);
                }
                b'/' if self.peek_byte(1) == b'/' => {
                    if let Some(c) = self.floor_comment(start) {
                        self.floor_comments.push(c);
                    }
                    while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                        self.pos += 1;
                    }
                }
                b'/' if self.peek_byte(1) == b'*' => self.block_comment(),
                b'0'..=b'9' => self.number(),
                b'"' => {
                    self.pos += 1;
                    self.string(start, true);
                }
                b'}' if matches!(self.modes.last(), Some(Mode::Interp { braces: 0, .. })) => {
                    self.modes.pop();
                    self.pos += 1;
                    self.string(start, false);
                }
                _ if b.is_ascii_alphabetic() || b == b'_' || b >= 0x80 => self.ident_or_unknown(),
                _ => self.punct(),
            }
        }
        if let Some(Mode::Interp { .. }) = self.modes.last() {
            let p = self.pos;
            self.err(
                Diagnostic::error("S003", "metin içi ifade kapatılmadı", Span::new(p, p))
                    .suggest("ifadeyi '}' ile, metni '\"' ile kapatın"),
            );
        }
        let end = self.bytes.len();
        if !matches!(self.tokens.last(), None | Some(Token { tok: Tok::Newline, .. })) {
            self.tokens.push(Token { tok: Tok::Newline, span: Span::new(end, end), indent: None });
        }
        self.tokens.push(Token { tok: Tok::Eof, span: Span::new(end, end), indent: None });
        if !self.floor_comments.is_empty() {
            self.warn_floor_division();
        }
    }

    /// B2: Python'un taban bölmesi (`a // 5`) Entobi'de yorumdur, satırın kalanı sessizce düşer
    /// (`değişken q = a // 5` → q = a). Aday: `//` bir işlenenin hemen ardından (en çok bir boşluk) aynı
    /// satırda; değer hesaplanan bir satırda (tanım, atama, döndür, koşul) ya da parantez veya metin içi ifade
    /// içinde (yorum kapanışı da yutmuş olmalı); yorum metni tek başına bir ifade kuyruğu (`5`, `b + 1`,
    /// `2) * 3`, `2 == 0 ise`). Açıklama yorumları aday olmaz: `yaz(x) // 90` (deyim), `alan: tam // kuruş`
    /// (tanım satırı), `sabit GÜN = 1440 // 24 * 60` (sayıdan sonra yalnız sayılar), `x = 1  // 1` (hizalı).
    /// Kuyruktaki adlar dosyada tanımlı olmalı (`sabit KDV = 20 // değiştirilemez` uyarmaz): dosya bitince.
    /// Parantez derinliği satır başından sayılır: çağrıya verilen isimsiz fonksiyonun gövde satırı
    /// (`d.sırala(fonksiyon(a: tam, b: tam) -> mantık` altında `döndür a // 10 < b // 10`) ayrı deyimdir.
    /// Kuyruktaki `//` yine bölme (`yaz(a // 2, b // 2)`) ya da gerçek yorum (`a // 2 // yarısı`) olabilir.
    fn floor_comment(&self, at: usize) -> Option<FloorComment> {
        let prev = self.tokens.last()?;
        if !matches!(prev.tok, Tok::Int(_) | Tok::Float(_) | Tok::Ident(_) | Tok::RParen | Tok::RBracket) {
            return None;
        }
        let gap = &self.src[prev.span.end as usize..at];
        if gap.len() > 1 || gap.contains('\n') {
            return None;
        }
        let line_end = self.src[at..].find('\n').map_or(self.src.len(), |i| at + i);
        let compound = self.src[at + 2..].starts_with('=') && !self.src[at + 2..].starts_with("==");
        let base = at + 2 + usize::from(compound);
        let mut text = &self.src[base..line_end];
        let (interp, outer) = match self.modes.last() {
            Some(Mode::Interp { parens, .. }) => (true, *parens),
            None => {
                let start = self.tokens.iter().rposition(|t| matches!(t.tok, Tok::Newline | Tok::Semi)).map_or(0, |i| i + 1);
                let line = &self.tokens[start..];
                let statement = if compound { bare_target(line) } else { value_context(line) };
                if statement {
                    (false, open_in(line))
                } else if self.nesting > 0 {
                    // Önceki satırda açılmış parantezin içi: `f(a,\n  b // 2)`.
                    (false, self.nesting)
                } else {
                    return None;
                }
            }
        };
        // Metin içi ifadede yorum '}'u ve metnin kalanını da yutar: kuyruk '}'a kadardır.
        if interp {
            text = &text[..text.find('}')?];
        }
        if compound && (interp || outer > 0) {
            return None;
        }
        // Kuyruk `//` işleç sayılarak okunur ve ilk `//`da kesilir: oradan sonrası yorumdur (`a // 2 // yarısı`,
        // `yaz(a // 2) // 8`). İfade orada tamamlanmıyorsa `//` bölme sayılır (`yaz(a // 2, b // 2)`). Uzun
        // okunuşun adları kısanınkileri kapsar: geçerli en kısa okunuş yeter. Sözcük hatasından sonraki kesmeler sayılmaz.
        let (toks, errs) = lex_with(text, false);
        let toks = &toks[..];
        let slashes = move |end: usize| (0..end).filter(move |&i| floor_op(&toks[i]));
        let end = match errs.iter().map(|e| e.span.start).min() {
            None => toks.len(),
            Some(e) => slashes(toks.len()).take_while(|&i| toks[i].span.start <= e).last()?,
        };
        let literal = matches!(prev.tok, Tok::Int(_) | Tok::Float(_));
        // Parantez sonraki satırda kapanıyor (çok satırlı çağrının son argümanı: `yaz(`↵`x // 2`↵`)`): kuyruk
        // kendi başına bir ifade olmalı; sayıdan sonra yalnız sayılar yine açıklamadır.
        let closes_next = outer > 0 && next_line_closes(&self.src[line_end..]);
        let accept = |names: &[String], closed: u32| {
            let plain = !(literal && names.is_empty());
            interp || if outer > 0 { closed > 0 || (closes_next && plain) } else { plain }
        };
        let (names, stop) = expression_tail(&toks[..end], outer, accept)?;
        let ops = slashes(stop).map(|i| base + toks[i].span.start as usize).collect();
        Some(FloorComment { at, compound, names, ops })
    }

    /// Adları dosyada tanımlı adaylar için U013 (B2). Makine düzeltmesi yok: işlenenlerin tipi burada
    /// bilinmez; tam sayılarda '/' tam karşılık, ondalıkta değil (7.5 // 2 = 3.0, 7.5 / 2 = 3.75).
    fn warn_floor_division(&mut self) {
        let declared = declared_names(&self.tokens);
        for c in std::mem::take(&mut self.floor_comments) {
            if !c.names.iter().all(|n| declared.contains(n.as_str())) {
                continue;
            }
            let ls = self.src[..c.at].rfind('\n').map_or(0, |i| i + 1);
            let le = self.src[c.at..].find('\n').map_or(self.src.len(), |i| c.at + i);
            // Öneri: satır, bölme sayılan `//`lar `/` ile yazılmış (gerçek yorum kalır).
            let (mut fixed, mut from) = (String::new(), ls);
            for &p in std::iter::once(&c.at).chain(&c.ops) {
                fixed.push_str(&self.src[from..p]);
                fixed.push('/');
                from = p + 2;
            }
            fixed.push_str(&self.src[from..le]);
            let (op, msg) = if c.compound {
                ("//=", "'//=' yorum başlatır; Python'un '//=' işleci Entobi'de '/=' ile yazılır")
            } else {
                ("//", "'//' yorum başlatır; Python'un '//' taban bölmesi Entobi'de '/' ile yazılır")
            };
            self.errors.push(
                Diagnostic::warning("U013", msg, Span::new(c.at, c.at + op.len()))
                    .label("satırın kalanı yorum sayılıyor")
                    .note(
                        "iki tam sayının bölümü tabana yuvarlanır, eksi sayılarda da Python gibi (-7 / 2 → -4); ondalık \
                         bölümde kesir kalır (7.5 / 2 → 3.75), tabana yuvarlamak için (a / b).taban()",
                    )
                    .suggest(format!("{} — yorum amaçlandıysa ayrı satıra yazın", fixed.trim())),
            );
        }
    }

    fn block_comment(&mut self) {
        let start = self.pos;
        self.pos += 2;
        let mut depth = 1;
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos..].starts_with(b"/*") {
                depth += 1;
                self.pos += 2;
            } else if self.bytes[self.pos..].starts_with(b"*/") {
                depth -= 1;
                self.pos += 2;
                if depth == 0 {
                    return;
                }
            } else {
                self.pos += 1;
            }
        }
        self.err(
            Diagnostic::error("S004", "çok satırlı yorum kapatılmadı", Span::new(start, start + 2))
                .label("yorum burada başlıyor")
                .suggest("yorumu '*/' ile kapatın"),
        );
    }

    fn number(&mut self) {
        let start = self.pos;
        let radix = if self.bytes[self.pos] == b'0' && matches!(self.peek_byte(1), b'x' | b'X') {
            16
        } else if self.bytes[self.pos] == b'0' && matches!(self.peek_byte(1), b'b' | b'B') {
            2
        } else {
            10
        };
        if radix != 10 {
            self.pos += 2;
            let ds = self.pos;
            while self.pos < self.bytes.len() && (self.bytes[self.pos].is_ascii_alphanumeric() || self.bytes[self.pos] == b'_') {
                self.pos += 1;
            }
            let digits: String = self.src[ds..self.pos].chars().filter(|&c| c != '_').collect();
            match i64::from_str_radix(&digits, radix) {
                Ok(n) => self.push(Tok::Int(n), start),
                Err(_) if u64::from_str_radix(&digits, radix).is_ok() => {
                    self.push(Tok::Big(u64::from_str_radix(&digits, radix).unwrap()), start)
                }
                Err(_) if !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix)) => {
                    self.err(Diagnostic::error("S006", "tam sayı çok büyük", Span::new(start, self.pos)).note(if radix == 16 {
                        "'tam' en çok 0x7fffffffffffffff olabilir"
                    } else {
                        "'tam' en çok 63 ikilik basamak olabilir"
                    }));
                    self.push(Tok::Int(0), start);
                }
                Err(_) => {
                    self.err(Diagnostic::error("S005", "geçersiz sayı", Span::new(start, self.pos)).label(if radix == 16 {
                        "onaltılık sayıda yalnız 0-9 ve a-f kullanılır"
                    } else {
                        "ikilik sayıda yalnız 0 ve 1 kullanılır"
                    }));
                    self.push(Tok::Int(0), start);
                }
            }
            return;
        }
        let mut is_float = false;
        self.digits();
        if self.peek_byte(0) == b'.' && self.peek_byte(1).is_ascii_digit() {
            is_float = true;
            self.pos += 1;
            self.digits();
        }
        if matches!(self.peek_byte(0), b'e' | b'E')
            && (self.peek_byte(1).is_ascii_digit() || (matches!(self.peek_byte(1), b'+' | b'-') && self.peek_byte(2).is_ascii_digit()))
        {
            is_float = true;
            self.pos += 2;
            self.digits();
        }
        let text: String = self.src[start..self.pos].chars().filter(|&c| c != '_').collect();
        // Sayının hemen ardından harf gelmesi (örn. "12abc") yazım hatasıdır.
        if let Some(c) = self.peek_char() {
            if c.is_alphabetic() {
                let s = self.pos;
                while self.peek_char().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    self.pos += self.peek_char().unwrap().len_utf8();
                }
                self.err(
                    Diagnostic::error("S005", "sayının hemen ardından harf gelemez", Span::new(start, self.pos))
                        .label("geçersiz sayı")
                        .note("adlar rakamla başlayamaz")
                        .suggest(format!("araya boşluk koyun ya da adı harfle başlatın: '{}'", &self.src[s..self.pos])),
                );
            }
        }
        if is_float {
            match text.parse::<f64>() {
                Ok(f) => self.push(Tok::Float(f), start),
                Err(_) => {
                    self.err(Diagnostic::error("S005", "geçersiz ondalık sayı", Span::new(start, self.pos)));
                    self.push(Tok::Float(0.0), start);
                }
            }
        } else {
            match text.parse::<i64>() {
                Ok(n) => self.push(Tok::Int(n), start),
                // 2^63 yalnız eksi işaretiyle geçerlidir (en küçük tam sayı); ayrıştırıcı denetler.
                Err(_) if text == "9223372036854775808" => self.push(Tok::Int(i64::MIN), start),
                Err(_) if text.parse::<u64>().is_ok() => self.push(Tok::Big(text.parse().unwrap()), start),
                Err(_) => {
                    self.err(
                        Diagnostic::error("S006", "tam sayı çok büyük", Span::new(start, self.pos))
                            .note("'tam' tipi -9223372036854775808 ile 9223372036854775807 arasındadır")
                            .suggest("daha büyük değerler için ondalık sayı kullanın (sonuna .0 ekleyin)"),
                    );
                    self.push(Tok::Int(0), start);
                }
            }
        }
    }

    fn digits(&mut self) {
        while self.pos < self.bytes.len() && (self.bytes[self.pos].is_ascii_digit() || self.bytes[self.pos] == b'_') {
            self.pos += 1;
        }
    }

    /// `'a'`, `'\n'`: harfin kodu (öneri 042). Aynı satırda kapanan başka her şey çift tırnaklı metin sayılır.
    fn char_code(&mut self, start: usize) {
        let line = self.src[start + 1..].split('\n').next().unwrap_or("");
        let mut cs = line.chars();
        let one = match cs.next() {
            Some('\\') => match cs.next() {
                Some('n') => Some('\n'),
                Some('t') => Some('\t'),
                Some('r') => Some('\r'),
                Some('0') => Some('\0'),
                Some(c @ ('\\' | '\'' | '"' | '{' | '}')) => Some(c),
                Some('u') if cs.as_str().starts_with('{') => {
                    let hex = cs.as_str()[1..].split('}').next().unwrap_or("");
                    let c = hex.bytes().all(|b| b.is_ascii_hexdigit()).then(|| u32::from_str_radix(hex, 16).ok().and_then(char::from_u32));
                    cs = cs.as_str().get(hex.len() + 2..).unwrap_or("").chars();
                    c.flatten()
                }
                _ => None,
            },
            Some('\'') | None => None,
            c => c,
        };
        if let (Some(c), Some('\'')) = (one, cs.next()) {
            self.pos = start + 1 + line.len() - cs.as_str().len();
            return self.push(Tok::Char(c), start);
        }
        let Some(n) = line.find('\'') else {
            self.pos += 1;
            let d = Diagnostic::error("S001", "beklenmeyen karakter '\''", Span::new(start, self.pos));
            return self.err(d.suggest("metinler çift tırnakla yazılır: \"merhaba\""));
        };
        self.pos = start + n + 2;
        let (body, sp) = (&line[..n], Span::new(start, self.pos));
        let mut d = Diagnostic::error("S001", "tek tırnağın içinde tek harf durur", sp);
        d = if body.contains(['"', '{', '\\']) {
            d.suggest("metinler çift tırnakla yazılır: \"merhaba\"")
        } else {
            d.suggest(format!("metinler çift tırnakla yazılır: \"{body}\"")).fix(sp, format!("\"{body}\""))
        };
        self.err(d);
        self.push(Tok::Str(body.to_string()), start);
    }

    /// Metin gövdesini okur. `first` doğruysa açılış tırnağından, değilse
    /// metin içi ifadenin kapanan `}`inden sonra başlar.
    fn string(&mut self, start: usize, first: bool) {
        let mut buf = String::new();
        loop {
            let Some(c) = self.peek_char() else {
                self.err(
                    Diagnostic::error("S002", "metin kapatılmadı", Span::new(start, start + 1))
                        .label("metin burada başlıyor")
                        .suggest("metni '\"' ile kapatın"),
                );
                self.push(if first { Tok::Str(buf) } else { Tok::StrEnd(buf) }, start);
                return;
            };
            match c {
                '"' => {
                    self.pos += 1;
                    self.push(if first { Tok::Str(buf) } else { Tok::StrEnd(buf) }, start);
                    return;
                }
                '{' if self.literal_brace(self.pos) => {
                    // `{{` iki düz süslü parantezdir (Python'da f-metin dışında da öyle); ikisi birlikte kaçışlanır.
                    let p = self.pos;
                    let n = if self.peek_byte(1) == b'{' { 2 } else { 1 };
                    let (lit, esc) = if n == 2 { ("{{", "\\{\\{") } else { ("{", "\\{") };
                    self.err(
                        Diagnostic::error("S028", "metindeki '{' metin içi ifade başlatır", Span::new(p, p + n))
                            .label("ardından gelen bir ifade değil")
                            .suggest(format!("süslü parantezin kendisi için '{esc}' yazın: \"{esc}\""))
                            .note("metin içi ifade: \"Merhaba {ad}\"; süslü parantez: \"\\{\" ve \"\\}\"")
                            .fix(Span::new(p, p + n), esc),
                    );
                    // Kurtarma: kastedilen düz süslü parantezdir; metin olduğu gibi sürer.
                    buf.push_str(lit);
                    self.pos += n;
                }
                '{' if self.unclosed_interp(self.pos) => {
                    // T4c (C13): satırda '}' yok, metin ise kapanıyor: `"a{x"`. Eskiden ardıl S002/S010/S003
                    // satır sonunu gösterirdi. Niyet iki yönlü (düz '{' ya da unutulmuş '}'), makine düzeltmesi yok.
                    let p = self.pos;
                    self.err(
                        Diagnostic::error("S003", "metin içi ifade kapatılmadı", Span::new(p, p + 1))
                            .label("burada açılıyor; satırda '}' yok")
                            .suggest("süslü parantezin kendisi için '\\{' yazın; metin içi ifadeyse '}' ile kapatın: \"a{x}\"")
                            .note("metin içi ifade: \"Merhaba {ad}\"; süslü parantez: \"\\{\" ve \"\\}\""),
                    );
                    buf.push('{');
                    self.pos += 1;
                }
                '{' => {
                    self.pos += 1;
                    self.push(if first { Tok::StrBegin(buf) } else { Tok::StrMid(buf) }, start);
                    self.modes.push(Mode::Interp { braces: 0, parens: 0 });
                    return;
                }
                '\n' if first => {
                    // Çok satırlı metne izin verilir; satır sonu metne dahil edilir.
                    buf.push('\n');
                    self.pos += 1;
                }
                '\\' => {
                    let es = self.pos;
                    self.pos += 1;
                    let Some(e) = self.peek_char() else { continue };
                    self.pos += e.len_utf8();
                    match e {
                        'n' => buf.push('\n'),
                        't' => buf.push('\t'),
                        'r' => buf.push('\r'),
                        '0' => buf.push('\0'),
                        '\\' => buf.push('\\'),
                        '"' => buf.push('"'),
                        '{' => buf.push('{'),
                        '}' => buf.push('}'),
                        'u' => {
                            // \u{1F600}
                            if self.peek_byte(0) == b'{' {
                                let hs = self.pos + 1;
                                let mut p = hs;
                                while p < self.bytes.len() && self.bytes[p].is_ascii_hexdigit() {
                                    p += 1;
                                }
                                if p < self.bytes.len() && self.bytes[p] == b'}' {
                                    if let Some(ch) = u32::from_str_radix(&self.src[hs..p], 16).ok().and_then(char::from_u32) {
                                        buf.push(ch);
                                        self.pos = p + 1;
                                        continue;
                                    }
                                }
                            }
                            self.err(
                                Diagnostic::error("S007", "geçersiz unicode kaçışı", Span::new(es, self.pos))
                                    .suggest("biçim: \\u{00E7} (ç)"),
                            );
                        }
                        other => {
                            self.err(
                                Diagnostic::error("S007", format!("bilinmeyen kaçış dizisi '\\{other}'"), Span::new(es, self.pos))
                                    .note("geçerli kaçışlar: \\n \\t \\r \\0 \\\\ \\\" \\{ \\} \\u{...}"),
                            );
                        }
                    }
                }
                c => {
                    buf.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
    }

    /// R4: metin içindeki `{` her zaman metin içi ifade başlatır; Python alışkanlığıyla yazılan `"{" + x + "}"`
    /// iç içe metin olarak okunup sessizce ` + x + ` yazdırıyordu, `"{"` tek başına da dosyanın kalanını yutuyordu.
    /// `at`taki `{`in ardından bir ifade başlayamıyorsa düz süslü parantez kastedilmiştir:
    /// - hemen (boşluklardan sonra) `\`, `{` ya da `}` geliyorsa (`"{\"ad\": 1}"`, `"{{"`, `"{}"`);
    /// - tırnak geliyor ve o iç metin satır içinde kapanmıyorsa ya da kapanınca ardından bir ifadeyi sürdüren
    ///   işleç (`.`, `[`, `+`, `==`, `ve`, …) gelmiyorsa (`"{" + x + "}"`, `"{" + a + ", "`, `c == "{" ise`).
    ///
    /// Kendi metin içi ifadesi olan iç metin (`"{"iç {1 + 2}"}"`) ve sürdürülen iç metin (`"{"abc"[i]}"`) geçerlidir.
    /// `{` ifade başlatıyor ama satırda hiç `}` yok ve satırın kalanında tek sayıda (kaçışsız) tırnak var: metin
    /// ifade kapanmadan bitiyor (`"a{x"`). Çok satırlı ifade (`"{x +↵1}"`) ve içinde metin geçen ifade
    /// (`"{f("a",↵…)}"`) tutulmaz.
    fn unclosed_interp(&self, at: usize) -> bool {
        let b = self.bytes;
        // İçteki metin kendi ifadesini açıyorsa satır sonunda ikisi de açık kalabilir: `"a{f("b{(↵1)}")}"`.
        let mut quotes = 0;
        let mut p = at + 1;
        while p < b.len() && b[p] != b'\n' {
            match b[p] {
                b'}' => return false,
                b'{' if quotes % 2 == 1 => return false,
                b'\\' => p += 1,
                b'"' => quotes += 1,
                _ => {}
            }
            p += 1;
        }
        quotes % 2 == 1
    }

    fn literal_brace(&self, at: usize) -> bool {
        let b = self.bytes;
        let mut p = at + 1;
        while p < b.len() && (b[p] == b' ' || b[p] == b'\t') {
            p += 1;
        }
        match b.get(p) {
            // Hiçbir ifade `\`, `{` ya da `}` ile başlamaz (`"{\"ad\": 1}"`, `"{{"`, `"{}"`).
            Some(b'\\' | b'{' | b'}') => return true,
            Some(b'"') => {}
            _ => return false,
        }
        let mut q = p + 1;
        loop {
            match b.get(q) {
                None | Some(b'\n') => return true,
                Some(b'\\') => q += 2,
                Some(b'{') => return false,
                Some(b'"') => break,
                Some(_) => q += 1,
            }
        }
        let mut r = q + 1;
        while r < b.len() && (b[r] == b' ' || b[r] == b'\t') {
            r += 1;
        }
        match b.get(r) {
            Some(b'.' | b'[' | b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'!' | b'<' | b'>' | b'?') => false,
            // Metinden sonra gelebilen sözcük işleçleri yalnız 've' ve 'veya'.
            Some(_) => !["ve", "veya"].iter().any(|w| {
                b[r..].starts_with(w.as_bytes())
                    && b.get(r + w.len()).is_none_or(|&c| !(c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80))
            }),
            None => true,
        }
    }

    fn ident_or_unknown(&mut self) {
        let start = self.pos;
        let c = self.peek_char().unwrap();
        if !(c.is_alphabetic() || c == '_') {
            self.pos += c.len_utf8();
            let mut d = Diagnostic::error("S001", format!("beklenmeyen karakter '{c}'"), Span::new(start, self.pos));
            d = match c {
                '“' | '”' | '„' => d.suggest("düz tırnak kullanın: \""),
                '‘' | '’' => d.suggest("metin için düz çift tırnak kullanın: \""),
                '–' | '—' => d.suggest("eksi işareti için '-' kullanın"),
                '≤' => d.suggest("'<=' kullanın"),
                '≥' => d.suggest("'>=' kullanın"),
                '≠' => d.suggest("'!=' kullanın"),
                '×' => d.suggest("çarpma için '*' kullanın"),
                '÷' => d.suggest("bölme için '/' kullanın"),
                _ => d,
            };
            self.err(d);
            return;
        }
        while let Some(c) = self.peek_char() {
            if c.is_alphanumeric() || c == '_' {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        let text = &self.src[start..self.pos];
        if let Some((i, c, latin)) = text.char_indices().find_map(|(i, c)| twin(c).map(|l| (i, c, l))) {
            let fixed: String = text.chars().map(|c| twin(c).unwrap_or(c)).collect();
            let kind = if ('\u{370}'..'\u{400}').contains(&c) { "Yunan" } else { "Kiril" };
            self.err(
                Diagnostic::error(
                    "S037",
                    format!("'{text}' adındaki '{c}' {kind} harfi; Latin '{latin}' ile aynı görünür"),
                    Span::new(start, self.pos),
                )
                .label(format!("{}. harf", text[..i].chars().count() + 1))
                .note("aynı görünen iki ayrı ad okuyanı yanıltır")
                .suggest(format!("Latin harfiyle yazın: {fixed}"))
                .fix(Span::new(start, self.pos), fixed),
            );
        }
        let text = &self.src[start..self.pos];
        let tok = match keyword(text) {
            Some(k) => Tok::Kw(k),
            None => Tok::Ident(text.to_string()),
        };
        self.push(tok, start);
    }

    fn punct(&mut self) {
        let start = self.pos;
        let b0 = self.bytes[self.pos];
        let b1 = self.peek_byte(1);
        let b2 = self.peek_byte(2);
        let (tok, len) = match (b0, b1) {
            (b'-', b'>') => (Tok::Arrow, 2),
            (b'=', b'>') => (Tok::FatArrow, 2),
            (b'.', b'.') if b2 == b'=' => (Tok::DotDotEq, 3),
            (b'.', b'.') => (Tok::DotDot, 2),
            (b'=', b'=') => (Tok::EqEq, 2),
            (b'!', b'=') => (Tok::NotEq, 2),
            (b'<', b'<') if b2 == b'=' => (Tok::ShlAssign, 3),
            (b'<', b'<') => (Tok::Shl, 2),
            (b'&', b'=') => (Tok::AmpAssign, 2),
            (b'|', b'=') => (Tok::PipeAssign, 2),
            (b'^', b'=') => (Tok::CaretAssign, 2),
            (b'<', b'=') => (Tok::Le, 2),
            (b'>', b'=') => (Tok::Ge, 2),
            (b'+', b'=') => (Tok::PlusAssign, 2),
            (b'-', b'=') => (Tok::MinusAssign, 2),
            (b'*', b'=') => (Tok::StarAssign, 2),
            (b'/', b'=') => (Tok::SlashAssign, 2),
            (b'%', b'=') => (Tok::PercentAssign, 2),
            (b'?', b'?') => (Tok::QuestionQuestion, 2),
            (b'(', _) => (Tok::LParen, 1),
            (b')', _) => (Tok::RParen, 1),
            (b'[', _) => (Tok::LBracket, 1),
            (b']', _) => (Tok::RBracket, 1),
            (b'{', _) => (Tok::LBrace, 1),
            (b'}', _) => (Tok::RBrace, 1),
            (b',', _) => (Tok::Comma, 1),
            (b'.', _) => (Tok::Dot, 1),
            (b':', _) => (Tok::Colon, 1),
            (b';', _) => (Tok::Semi, 1),
            (b'?', _) => (Tok::Question, 1),
            (b'+', _) => (Tok::Plus, 1),
            (b'-', _) => (Tok::Minus, 1),
            (b'*', _) => (Tok::Star, 1),
            (b'/', _) => (Tok::Slash, 1),
            (b'%', _) => (Tok::Percent, 1),
            (b'=', _) => (Tok::Assign, 1),
            (b'<', _) => (Tok::Lt, 1),
            (b'>', _) => (Tok::Gt, 1),
            (b'|', _) => (Tok::Pipe, 1),
            (b'&', _) => (Tok::Amp, 1),
            (b'^', _) => (Tok::Caret, 1),
            (b'~', _) => (Tok::Tilde, 1),
            (b'\'', _) => return self.char_code(start),
            _ => {
                self.pos += 1;
                let mut d = Diagnostic::error("S001", format!("beklenmeyen karakter '{}'", b0 as char), Span::new(start, self.pos));
                d = match b0 {
                    b'!' => d.suggest("değilleme için 'değil' kullanın: değil hazır"),
                    b'#' => d.suggest("yorum satırı için '//' kullanın"),
                    _ => d,
                };
                self.err(d);
                return;
            }
        };
        self.pos += len;
        // Parantez derinliği ve metin içi ifade süslü parantez takibi.
        match &tok {
            Tok::LParen | Tok::LBracket => match self.modes.last_mut() {
                Some(Mode::Interp { parens, .. }) => *parens += 1,
                None => self.nesting += 1,
            },
            Tok::RParen | Tok::RBracket => match self.modes.last_mut() {
                Some(Mode::Interp { parens, .. }) => *parens = parens.saturating_sub(1),
                None => self.nesting = self.nesting.saturating_sub(1),
            },
            Tok::LBrace => {
                if let Some(Mode::Interp { braces, .. }) = self.modes.last_mut() {
                    *braces += 1;
                }
            }
            Tok::RBrace => {
                if let Some(Mode::Interp { braces, .. }) = self.modes.last_mut() {
                    *braces = braces.saturating_sub(1);
                }
            }
            _ => {}
        }
        // `|` ile `||` gibi alışkanlıklar için öneri
        if tok == Tok::Pipe && self.peek_byte(0) == b'|' {
            self.pos += 1;
            self.err(
                Diagnostic::error("S001", "'||' Entobi'de yoktur", Span::new(start, self.pos))
                    .suggest("mantıksal 'veya' için 'veya' kullanın: a veya b"),
            );
            return;
        }
        if tok == Tok::Amp && self.peek_byte(0) == b'&' {
            self.pos += 1;
            self.err(
                Diagnostic::error("S001", "'&&' Entobi'de yoktur", Span::new(start, self.pos))
                    .suggest("mantıksal 've' için 've' kullanın: a ve b"),
            );
            return;
        }
        self.push(tok, start);
    }
}

/// Satırda bir değer hesaplanıyor mu (B2): tanım, atama, döndür, koşul, `her`, `eşle`. Deyim olarak yazılan
/// çağrı (`yaz(x) // 90`) ve alan tanımı (`tutar: tam // kuruş`) değil.
fn value_context(line: &[Token]) -> bool {
    let first = line.first().map(|t| &t.tok);
    if matches!(first, Some(Tok::Kw(Kw::Degisken | Kw::Sabit | Kw::Dondur | Kw::Eger | Kw::Iken | Kw::Her | Kw::Esle)))
        || (first == Some(&Tok::Kw(Kw::Yoksa)) && line.get(1).map(|t| &t.tok) == Some(&Tok::Kw(Kw::Eger)))
    {
        return true;
    }
    let mut depth = 0i32;
    for t in line {
        match t.tok {
            Tok::LParen | Tok::LBracket => depth += 1,
            Tok::RParen | Tok::RBracket => depth -= 1,
            Tok::Assign | Tok::PlusAssign | Tok::MinusAssign | Tok::StarAssign | Tok::SlashAssign | Tok::PercentAssign if depth == 0 => {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Satırda açılıp henüz kapanmamış `(` ve `[` sayısı; satırdan önce açılanların kapanışı sayılmaz (`son))`).
fn open_in(line: &[Token]) -> u32 {
    line.iter().fold(0, |d, t| match t.tok {
        Tok::LParen | Tok::LBracket => d + 1,
        Tok::RParen | Tok::RBracket => d.saturating_sub(1),
        _ => d,
    })
}

/// `r //= 5`: satırda yalnız atanabilir bir hedef var (`r`, `d[i]`, `öz.toplam`).
fn bare_target(line: &[Token]) -> bool {
    let mut depth = 0i32;
    matches!(line.first().map(|t| &t.tok), Some(Tok::Ident(_) | Tok::Kw(Kw::Oz)))
        && line.iter().all(|t| {
            match t.tok {
                Tok::LBracket => depth += 1,
                Tok::RBracket => depth -= 1,
                Tok::Ident(_) | Tok::Dot | Tok::Kw(Kw::Oz) => {}
                _ => return depth > 0,
            }
            true
        })
}

/// Yorum metni bir ifadenin devamı mı (B2): işlenen, işleç, işlenen … ve yorumun yuttuğu kapanışlar (`5`,
/// `b + 1`, `2)`, `(n - 1)) * 2`, `2, b)`, `2 == 0 ise`). `outer`: yorumun başladığı yerde açık parantez sayısı.
/// Kuyruktaki `//` (iki baytlık `/` simgesi) kesme yeridir: okunuş orada biter ve `accept` geçerse sonrası yorumdur
/// (`a // 2 // yarısı`), geçmezse `//` bölme sayılır (`yaz(a // 2, b // 2)`). Tek geçiş: satırdaki `//` sayısı işi
/// katlamaz. `accept`: adlar ve yutulan kapanış sayısı. Sonuç: işlenen konumundaki adlar (yöntem ve alan adları
/// değil) ve okunuşun bittiği simgenin sırası.
fn expression_tail(toks: &[Token], outer: u32, accept: impl Fn(&[String], u32) -> bool) -> Option<(Vec<String>, usize)> {
    let len = toks.iter().position(|t| matches!(t.tok, Tok::Newline | Tok::Eof)).unwrap_or(toks.len());
    let cut = |i: usize| i < len && floor_op(&toks[i]);
    let (mut depth, mut closed, mut operand) = (0u32, 0u32, true);
    let mut names = Vec::new();
    let mut i = 0;
    while i < len {
        let t = &toks[i].tok;
        let next = toks[..len].get(i + 1).map(|t| &t.tok);
        if !operand && cut(i) {
            if depth == 0 && accept(&names, closed) {
                return Some((names, i));
            }
            operand = true;
        } else if operand {
            match t {
                Tok::Minus | Tok::Kw(Kw::Degil) => {}
                Tok::Int(_) | Tok::Float(_) | Tok::Char(_) => operand = false,
                // Metin ilk işlenen olamaz (`ad // "Ayşe"` açıklamadır), sonrakiler olabilir: `2) + s + " " * k`.
                Tok::Str(_) if i > 0 => operand = false,
                Tok::Ident(n) => {
                    names.push(n.clone());
                    operand = false;
                }
                Tok::LParen | Tok::LBracket => depth += 1,
                _ => return None,
            }
        } else {
            match t {
                Tok::Plus
                | Tok::Minus
                | Tok::Star
                | Tok::Slash
                | Tok::Percent
                | Tok::Lt
                | Tok::Le
                | Tok::Gt
                | Tok::Ge
                | Tok::EqEq
                | Tok::NotEq
                | Tok::QuestionQuestion
                | Tok::DotDot
                | Tok::DotDotEq
                | Tok::Kw(Kw::Ve | Kw::Veya) => operand = true,
                // Yöntem ya da alan (`d.uzunluk()`), boş çağrı.
                Tok::Dot if matches!(next, Some(Tok::Ident(_))) => i += 1,
                Tok::LParen if next == Some(&Tok::RParen) => i += 1,
                Tok::LParen | Tok::LBracket => {
                    depth += 1;
                    operand = true;
                }
                Tok::RParen | Tok::RBracket if depth > 0 => depth -= 1,
                Tok::RParen | Tok::RBracket if closed < outer => closed += 1,
                Tok::Comma if depth > 0 || closed < outer => operand = true,
                // Okunuşun son simgesi.
                Tok::Kw(Kw::Ise | Kw::Icinde) if depth == 0 && (next.is_none() || cut(i + 1)) => {
                    return accept(&names, closed).then_some((names, i + 1));
                }
                _ => return None,
            }
        }
        i += 1;
    }
    (!operand && depth == 0 && accept(&names, closed)).then_some((names, len))
}

/// Sonraki dolu satır (boş ve yalnız yorum olan satırlar atlanır) kapanış parantezi ile mi başlıyor (B2)?
fn next_line_closes(rest: &str) -> bool {
    rest.lines().map(str::trim_start).find(|l| !l.is_empty() && !l.starts_with("//")).is_some_and(|l| l.starts_with([')', ']']))
}

/// Yorum kuyruğundaki `//` (iki baytlık `/` simgesi, B2).
fn floor_op(t: &Token) -> bool {
    t.tok == Tok::Slash && t.span.end - t.span.start == 2
}

/// Dosyada değer olarak tanımlanan adlar (B2): `değişken`, `sabit`, `her`, `yakala`, `fonksiyon` ardındaki ad
/// ve parametreler (`(a: tam, b: tam)`). Tip ve durum adları değil: `// Kayıt`, `// tam` açıklamadır.
fn declared_names(tokens: &[Token]) -> std::collections::HashSet<&str> {
    let tok = |i: usize, back: usize| i.checked_sub(back).map(|j| &tokens[j].tok);
    let mut out = std::collections::HashSet::new();
    for (i, t) in tokens.iter().enumerate() {
        let Tok::Ident(n) = &t.tok else { continue };
        let after_kw = matches!(tok(i, 1), Some(Tok::Kw(Kw::Degisken | Kw::Sabit | Kw::Her | Kw::Yakala | Kw::Fonksiyon)));
        // `her i, m … içinde`
        let second_loop_var = tok(i, 1) == Some(&Tok::Comma) && tok(i, 3) == Some(&Tok::Kw(Kw::Her));
        let param = matches!(tok(i, 1), Some(Tok::LParen | Tok::Comma)) && tokens.get(i + 1).map(|t| &t.tok) == Some(&Tok::Colon);
        if after_kw || second_loop_var || param {
            out.insert(n.as_str());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<Tok> {
        let (t, e) = lex(s);
        assert!(e.is_empty(), "{e:?}");
        t.into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn temel() {
        assert_eq!(
            toks("değişken yaş = 25"),
            vec![Tok::Kw(Kw::Degisken), Tok::Ident("yaş".into()), Tok::Assign, Tok::Int(25), Tok::Newline, Tok::Eof]
        );
    }

    #[test]
    fn anahtar_benzeri_ad() {
        assert_eq!(toks("sonuç")[0], Tok::Ident("sonuç".into()));
        assert_eq!(toks("son")[0], Tok::Kw(Kw::Son));
    }

    #[test]
    fn metin_ici_ifade() {
        assert_eq!(
            toks("\"a{x}b{y}c\""),
            vec![
                Tok::StrBegin("a".into()),
                Tok::Ident("x".into()),
                Tok::StrMid("b".into()),
                Tok::Ident("y".into()),
                Tok::StrEnd("c".into()),
                Tok::Newline,
                Tok::Eof
            ]
        );
    }

    #[test]
    fn aralik_ve_ondalik() {
        assert_eq!(toks("1..10")[..3], [Tok::Int(1), Tok::DotDot, Tok::Int(10)]);
        assert_eq!(toks("3.25")[0], Tok::Float(3.25));
        assert_eq!(toks("1_000")[0], Tok::Int(1000));
    }

    #[test]
    fn satir_devami() {
        let t = toks("a +\n b\nc");
        assert_eq!(
            t,
            vec![Tok::Ident("a".into()), Tok::Plus, Tok::Ident("b".into()), Tok::Newline, Tok::Ident("c".into()), Tok::Newline, Tok::Eof]
        );
        let t = toks("x\n  .y()");
        assert_eq!(t[1], Tok::Dot);
    }

    /// B2: Python'un taban bölmesine benzeyen yorum U013 uyarısı alır; açıklama yorumu almaz.
    #[test]
    fn taban_bolmesi_uyarisi() {
        let diags = |s: &str| {
            let src = format!("değişken a = 17\ndeğişken b = 5\ndeğişken d = [1, 2]\n{s}\n");
            lex(&src).1.into_iter().filter(|d| d.code == "U013").collect::<Vec<_>>()
        };
        let u013 = |s: &str| diags(s).len();
        for s in [
            "değişken q = a // 5",
            "değişken q = a//5",
            "değişken q = a // b",
            "değişken q = (a + b) // 2",
            "q = a // 10 % 10",
            "q += a // 2",
            "a //= 5",
            "d[0] //= 2",
            "döndür a // b",
            "yaz(a // 5)",
            "yaz(d[a // 2])",
            "yaz(f(a // 2, b))",
            "eğer a // 2 == 0 ise",
            "her i 0..a // 2 içinde",
            "yaz(\"{a // 5}\")",
            "değişken q = a // d.uzunluk()",
            "değişken q = a // 2 // yarısı",
            "eşle a // 10",
            // Çağrıya verilen isimsiz fonksiyonun gövde satırı parantez içinde de ayrı deyimdir.
            "yaz(d.dönüştür(fonksiyon(x: tam) -> tam\n    döndür x // 2\nson))",
            "yaz(d.dönüştür(fonksiyon(x: tam) -> tam\n    değişken y = x // 2\n    döndür y\nson))",
            "d.süz(fonksiyon(x: tam) -> mantık\n    eğer x // 2 == 5 ise\n        döndür doğru\n    son\n    döndür yanlış\nson)",
            "d.sırala(fonksiyon(x: tam, y: tam) -> mantık\n    döndür x // 10 < y // 10\nson)",
            "f(fonksiyon(x: tam)\n    değişken y = x\n    y //= 2\nson)",
            "f(fonksiyon(x: tam)\n    yaz(x // 2)\nson)",
        ] {
            assert_eq!(u013(s), 1, "uyarmalı: {s}");
        }
        for s in [
            "sabit KDV = 20 // değiştirilemez",
            "sabit GÜN = 1440 // 24 * 60",
            "yaz(a) // 90",
            "yaz(a) // Hesap(sahip: \"Ayşe\", bakiye: 100.0)",
            "tutar: tam // kuruş",
            "dönem: tam // yıl * 100 + ay",
            "değişken x = 1  // 1",
            "değişken x = a  // 5",
            "değişken t = a + b // toplam ve fark",
            "değişken o = a / b // tam / tam",
            "değişken k = d[0] // ilk öğe",
            "değişken s = \"x\" // açıklama",
            "eğer a > 0 ise // a pozitif",
            "yaz(\n    a, // ilk\n    b // ikinci\n)",
            "değişken y = a // 0: kuzey, 1: doğu",
            "değişken m = 7 // (2^63 - 1) % 10",
            "0 => b += a // kuzey",
            "değişken u = \"http://örnek\"",
            "f(fonksiyon(x: tam)\n    yaz(x) // 90\nson)",
            "f(fonksiyon(x: tam) -> tam\n    döndür x * 2 // iki katı\nson)",
            "f(fonksiyon(x: tam) -> tam\n    döndür 1440 // 24 * 60\nson)",
        ] {
            assert_eq!(u013(s), 0, "uyarmamalı: {s}");
        }
        let (_, d) = lex("değişken a = 17\ndeğişken q = a // 5\n");
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].severity, crate::hata::Severity::Warning);
        assert_eq!(d[0].suggestion.as_deref(), Some("değişken q = a / 5 — yorum amaçlandıysa ayrı satıra yazın"));
        // Kuyrukta Python'un ikinci '//'su varken de uyarır. Öneri bölme sayılan bütün '//'ları '/' yapar; ifade ilk
        // '//'da tamamlanıyorsa sonrası gerçek yorumdur ve kalır (sonuç açıklaması: `// 8`).
        for (s, fixed) in [
            ("yaz(a // 2, b // 2)", "yaz(a / 2, b / 2)"),
            ("yaz(a // 3600, a // 60 % 60)", "yaz(a / 3600, a / 60 % 60)"),
            ("değişken m = (d[a // 2 - 1] + d[a // 2]) / 2", "değişken m = (d[a / 2 - 1] + d[a / 2]) / 2"),
            ("değişken e = [a // 2, b // 2]", "değişken e = [a / 2, b / 2]"),
            ("değişken s = \" \" * (a // 2) + \"x\" + \" \" * (a - a // 2)", "değişken s = \" \" * (a / 2) + \"x\" + \" \" * (a - a / 2)"),
            ("değişken p = a // (b // 2)", "değişken p = a / (b / 2)"),
            ("f(fonksiyon(x: tam) -> tam\n    döndür x // (x // 5 + 1)\nson)", "döndür x / (x / 5 + 1)"),
            ("yaz(a // 2, b // 2) // iki yarı", "yaz(a / 2, b / 2) // iki yarı"),
            ("değişken q = a // 2 // yarısı", "değişken q = a / 2 // yarısı"),
            ("değişken q = a // 2 // 8", "değişken q = a / 2 // 8"),
            ("yaz(a // 2) // 8", "yaz(a / 2) // 8"),
        ] {
            let d = diags(s);
            assert_eq!(d.len(), 1, "uyarmalı: {s}");
            assert_eq!(d[0].suggestion.as_deref(), Some(format!("{fixed} — yorum amaçlandıysa ayrı satıra yazın").as_str()), "{s}");
        }
        // Metin ilk işlenen olamaz: açıklamadır.
        assert_eq!(u013("değişken s = a // \"Ayşe\""), 0);
    }
}
