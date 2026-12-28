//! Başka dillerin (ve Türkçede yakıştırılan) sözcüklerinin Entobi karşılığı.
//!
//! Deyim sözcükleri (`if`, `let`, `return`, `değilse`…) yazım hatası çıkarır: ayrıştırma başarısız olunca simgeler `translate` ile
//! çevrilip yeniden ayrıştırılır. Geçerli programda hiç çalışmaz; `let` adlı değişken bozulmaz. Öbürleri (`print`, `true`…) denetçide
//! "tanımlı değil" olur; öneriyi `hint` verir.

use std::collections::HashSet;

use crate::hata::{Diagnostic, Span};
use crate::sozcuk::{Kw, Tok, Token};

/// İfadeden sonra gelen `? a : b` ya da `if k else b`: başka dillerin koşullu ifadesi (öneri 017).
pub fn ternary(next: &Tok, sp: Span) -> Option<Diagnostic> {
    let foreign = match next {
        Tok::Question => "k ? a : b",
        Tok::Ident(w) if w == "if" => "a if k else b",
        _ => return None,
    };
    Some(
        Diagnostic::error("S031", format!("'{foreign}' yazımı Entobi'de yoktur"), sp)
            .note("koşula göre değer 'eğer' ile seçilir")
            .suggest("eğer koşul ise değer yoksa başkaDeğer son"),
    )
}

pub const PRINT: &str = "yaz(...)";
const INPUT: &str = "oku() — soruyu ondan önce yazBitişik(\"Adınız: \") yazar";

/// `print` ve `input` yerine akla gelen Türkçe sözcükler: yalnız çağrılıyorsa (`baskı("Merhaba")`), çünkü sık ad olurlar.
pub fn call_hint(name: &str) -> Option<&'static str> {
    Some(match crate::turkce::to_lower(name).as_str() {
        "baskı" | "baskıla" | "bas" | "bastır" | "söyle" | "göster" | "ekrana" | "ekranayaz" | "ekranayazdır" | "yazı" | "yazdir"
        | "baski" | "soyle" | "goster" => PRINT,
        "girdi" | "girdial" | "giriş" | "giris" | "gir" | "al" | "sor" | "iste" => INPUT,
        "harf" | "chr" => "harfKodundan(kod)",
        "ord" => "m.harfKodu()",
        _ => return None,
    })
}

/// Adın küçük harfle yazılmışı (`If`, `PRINT`, `Değilse`); zaten küçükse yok.
pub fn small(name: &str) -> Option<String> {
    // `If` İngilizcedir: 'ı' ile küçülmez.
    let s = if name.is_ascii() { name.to_ascii_lowercase() } else { crate::turkce::to_lower(name) };
    (s != name).then_some(s)
}

/// Tanımlı olmayan ad, tip ya da yöntem için karşılık.
pub fn hint(name: &str) -> Option<&'static str> {
    Some(match name {
        "if" => "eğer ... ise",
        "else" | "değilse" => "yoksa",
        "elif" | "elsif" => "yoksa eğer ... ise",
        "while" => "döngü ... iken",
        "for" | "foreach" => "her x liste içinde",
        "loop" => "döngü",
        "break" => "dur",
        "continue" => "devam",
        "return" => "döndür",
        "function" | "func" | "fn" | "def" | "işlev" => "fonksiyon",
        "let" | "var" => "değişken",
        "const" => "sabit",
        "and" => "ve",
        "or" => "veya",
        "not" => "değil",
        "struct" | "class" => "yapı",
        "enum" => "çeşit",
        "interface" | "trait" | "protocol" => "arayüz",
        "match" | "switch" => "eşle",
        "case" => "desen => ... (eşle içinde)",
        "default" => "yoksa => ... (eşle içinde)",
        "try" => "dene",
        "catch" | "except" => "yakala",
        "throw" | "raise" => "fırlat",
        "print" | "println" | "printf" | "puts" | "echo" | "console" | "yazdır" => PRINT,
        "input" | "readline" | "scanf" => INPUT,
        "true" | "True" => "doğru",
        "false" | "False" => "yanlış",
        "null" | "nil" | "None" | "undefined" | "NULL" | "boş" => "yok",
        "import" | "require" | "include" | "use" => "kullan \"dosya.ent\"",
        "self" | "this" => "öz",
        "end" | "done" | "endif" => "son",
        "len" | "length" | "size" | "count" => ".uzunluk()",
        "int" | "i64" | "integer" | "long" => "tam",
        "decimal" | "money" | "bigdecimal" | "Decimal" | "BigDecimal" => "para",
        "float" | "double" | "f64" | "number" => "ondalık",
        "bool" | "boolean" => "mantık",
        "string" | "str" | "String" => "metin",
        "list" | "array" | "Vec" | "vector" => "dizi<T>",
        "map" | "dict" | "HashMap" | "dictionary" => "harita<A, D>",
        "set" | "Set" | "HashSet" | "hashset" => "küme<T>() ya da küme([...])",
        "sqrt" => "karekök(x)",
        "pow" => "üs(a, b)",
        "max" => "enBüyük(a, b)",
        "min" => "enKüçük(a, b)",
        "random" | "rand" => "rastgele(alt, üst)",
        _ => return None,
    })
}

/// Başka dillerin yöntem adları (`d.push(x)`): aynı işi, aynı argümanlarla yapan yerleşikler. Çağıran, tipte var mı diye bakar.
pub fn method_hints(name: &str) -> &'static [&'static str] {
    match name {
        "push" | "append" | "push_back" | "add" | "ekleSona" | "sonaEkle" | "koy" => &["ekle"],
        "extend" | "addAll" | "update" | "tümünüEkle" | "hepsiniEkle" | "çokluEkle" => &["ekleHepsi"],
        "pop" | "sonSil" | "sonuSil" | "sonuÇıkar" | "sonÇıkar" | "sonuncuyuSil" => &["çıkar"],
        "insert" | "arayaEkle" | "yerleştir" => &["araya"],
        "remove" | "delete" | "discard" | "kaldır" => &["sil"],
        "union" => &["birleşim"],
        "intersection" => &["kesişim"],
        "difference" => &["fark"],
        "issubset" | "isSubset" | "is_subset" => &["altKümeMi"],
        "contains" | "includes" | "has" | "containsKey" | "içeriyorMu" | "içerirMi" | "anahtarVarMı" => &["içerir"],
        "indexOf" | "find" | "index" | "sıraBul" | "ara" => &["bul"],
        "filter" | "filtrele" | "seç" | "ayıkla" => &["süz"],
        "map" | "select" | "haritala" => &["dönüştür"],
        "reduce" | "fold" | "katla" | "biriktir" => &["indirge"],
        "forEach" | "foreach" => &["herBiri"],
        "any" | "some" | "exists" | "herhangi" | "herhangiBiri" | "herhangiMi" | "herhangiBiriMi" | "biriMi" => &["varMı"],
        "all" | "every" | "hepsi" | "tümü" | "tümüMü" | "herBiriMi" => &["hepsiMi"],
        "sort" | "sorted" | "sıralı" | "diz" => &["sırala"],
        "reverse" | "reversed" | "tersÇevir" | "tersi" => &["ters"],
        "join" | "bağla" => &["birleştir"],
        "sum" => &["toplam"],
        "boy" | "boyu" | "adet" | "sayısı" | "büyüklük" | "length" | "len" | "size" | "count" => &["uzunluk"],
        "max" => &["enBüyük"],
        "min" => &["enKüçük"],
        "mean" | "average" | "avg" => &["ortalama"],
        "first" | "ilkÖğe" | "baştaki" => &["ilk"],
        "last" | "son" | "sonÖğe" => &["sonuncu"],
        "isEmpty" | "is_empty" | "empty" | "boş" => &["boşMu"],
        "clear" | "boşalt" => &["temizle"],
        "copy" | "clone" | "kopyala" => &["kopya"],
        "slice" | "substring" | "substr" => &["dilim", "parça"],
        "keys" => &["anahtarlar"],
        "values" => &["değerler"],
        "get" => &["al"],
        "split" | "ayır" | "parçala" => &["böl"],
        "trim" | "strip" | "boşlukSil" => &["kırp"],
        "replace" | "replaceAll" => &["değiştir"],
        "büyük" | "büyüt" | "upper" | "toUpperCase" | "to_uppercase" => &["büyükHarf"],
        "küçük" | "küçült" | "lower" | "toLowerCase" | "to_lowercase" => &["küçükHarf"],
        "startsWith" | "startswith" | "starts_with" | "başlar" | "başlıyorMu" => &["ileBaşlar"],
        "endsWith" | "endswith" | "ends_with" | "biter" | "bitiyorMu" => &["ileBiter"],
        "repeat" => &["tekrarla"],
        "lines" | "splitlines" => &["satırlar"],
        "toString" | "to_string" => &["metin"],
        _ => &[],
    }
}

/// Başka dillerin ve benzer adların tam sayı tipi karşılığı (öneri 009, 4.1).
pub fn int_type_hint(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().trim_end_matches("_t") {
        "tam64" | "i64" | "int64" | "int" | "long" | "isize" => "tam",
        "i8" | "int8" | "sbyte" => "tam8",
        "i16" | "int16" | "short" => "tam16",
        "i32" | "int32" => "tam32",
        "doğal8" | "dogal8" | "u8" | "uint8" | "byte" => "bayt",
        "u16" | "uint16" | "ushort" => "doğal16",
        "u32" | "uint32" | "uint" => "doğal32",
        "doğal" | "dogal" | "u64" | "uint64" | "ulong" | "usize" | "size" => "doğal64",
        _ => return None,
    })
}

/// Satır başında yazılan sözcüğün karşılığı.
struct Word {
    /// Yerine konacak simge; `None`: birebir karşılığı yok, satırın biçimi başka.
    kw: Option<Kw>,
    /// Tanıda gösterilen karşılık.
    text: &'static str,
    form: &'static str,
    /// Sözcüğün yerine `text` yazmak doğru programa götürür.
    fix: bool,
    /// Satırda tek başına da durur (`else`, `end`).
    alone: bool,
}

fn word(name: &str) -> Option<Word> {
    exact_word(name).or_else(|| exact_word(&small(name)?))
}

fn exact_word(name: &str) -> Option<Word> {
    let w = |kw, text, form, fix, alone| Some(Word { kw, text, form, fix, alone });
    match name {
        "if" => w(Some(Kw::Eger), "eğer", "eğer x > 0 ise ... son", true, false),
        "elif" | "elsif" | "elseif" => w(Some(Kw::Yoksa), "yoksa eğer", "yoksa eğer x > 0 ise", true, false),
        "else" | "değilse" => w(Some(Kw::Yoksa), "yoksa", "eğer x > 0 ise ... yoksa ... son", true, true),
        "end" | "endif" | "done" | "fi" => w(Some(Kw::Son), "son", "her blok 'son' ile kapanır", true, true),
        "while" => w(Some(Kw::Dongu), "döngü", "döngü x < 10 iken ... son", true, false),
        "loop" => w(Some(Kw::Dongu), "döngü", "döngü ... son", true, true),
        "for" | "foreach" => w(Some(Kw::Her), "her", "her x liste içinde ... son — sayarak: her i 0..10 içinde ... son", false, false),
        "break" => w(Some(Kw::Dur), "dur", "dur", true, true),
        "continue" => w(Some(Kw::Devam), "devam", "devam", true, true),
        "return" => w(Some(Kw::Dondur), "döndür", "döndür x", true, true),
        "let" | "var" | "val" | "auto" => w(Some(Kw::Degisken), "değişken", "değişken x = 5", true, false),
        "const" => w(Some(Kw::Sabit), "sabit", "sabit X = 5", true, false),
        "def" | "func" | "function" | "fn" | "fun" | "işlev" => {
            w(Some(Kw::Fonksiyon), "fonksiyon", "fonksiyon topla(a: tam, b: tam) -> tam ... son", true, false)
        }
        "struct" | "class" | "record" => w(Some(Kw::Yapi), "yapı", "yapı Kişi, altına alanlar (ad: metin), sonuna 'son'", true, false),
        "enum" => w(Some(Kw::Cesit), "çeşit", "çeşit Renk, altına durumlar, sonuna 'son'", true, false),
        "interface" | "trait" | "protocol" => {
            w(Some(Kw::Arayuz), "arayüz", "arayüz Yazılabilir, altına yöntemler, sonuna 'son'", true, false)
        }
        "match" | "switch" => w(Some(Kw::Esle), "eşle", "eşle x, altına kollar (1 => yaz(\"bir\")), sonuna 'son'", true, false),
        "case" => w(None, "=>", "'eşle' içinde: 1 => yaz(\"bir\")", false, false),
        "default" => w(None, "yoksa =>", "'eşle' içinde: yoksa => yaz(\"başka\")", false, true),
        "try" => w(None, "yakala", "blok açılmaz, işlemin yanına yazılır: f(x) yakala h => ... — ya da ileten: dene f(x)", false, true),
        "catch" | "except" | "rescue" => w(None, "yakala", "işlemin yanına yazılır: değişken a = f(x) yakala h => 0", false, true),
        "throw" | "raise" => w(Some(Kw::Firlat), "fırlat", "fırlat Hata(\"ileti\")", true, false),
        "import" | "use" | "using" | "include" | "require" | "from" => {
            w(Some(Kw::Kullan), "kullan", "kullan standart/json — kendi dosyanız: kullan \"dosya.ent\"", false, false)
        }
        "print" | "println" | "puts" | "echo" | "yazdır" => w(None, "yaz", "yaz(\"merhaba\")", false, false),
        _ => None,
    }
}

fn ident(t: &Tok) -> Option<&str> {
    match t {
        Tok::Ident(s) => Some(s),
        _ => None,
    }
}

fn line_end(t: &Tok) -> bool {
    matches!(t, Tok::Newline | Tok::Semi | Tok::Eof)
}

fn said(name: &str, text: &str, sp: Span) -> Diagnostic {
    Diagnostic::error("S031", format!("'{name}' yerine Entobi'de '{text}' yazılır"), sp).label("Entobi'de bu sözcük yok")
}

/// Yazım hatalı kaynağın simgelerindeki yabancı deyim sözcüklerini çevirir; her biri için bir tanı.
pub fn translate(t: &mut Vec<Token>) -> Vec<Diagnostic> {
    let own = declared(t);
    let mut out = Vec::new();
    let (mut i, mut first) = (0, true);
    while i + 1 < t.len() {
        let at = std::mem::replace(&mut first, matches!(t[i].tok, Tok::Newline | Tok::Semi | Tok::RBrace));
        if at && operator(t, i, &mut out) {
            i += 1;
            continue;
        }
        let Some(name) = ident(&t[i].tok).filter(|n| !own.contains(*n)).map(String::from) else {
            i += 1;
            continue;
        };
        // `a ya da b`, `a yada b`
        let two = name == "ya" && matches!(ident(&t[i + 1].tok), Some("da"));
        if !at && i > 0 && (two || name == "yada") {
            let all = if two { t[i].span.to(t[i + 1].span) } else { t[i].span };
            let said = if two { "ya da" } else { "yada" };
            let d = Diagnostic::error("S031", format!("'{said}' yerine Entobi'de 'veya' yazılır"), all);
            out.push(d.fix(all, "veya"));
            t[i].tok = Tok::Kw(Kw::Veya);
            if two {
                t.remove(i + 1);
            }
            i += 1;
            continue;
        }
        let next = &t[i + 1].tok;
        let sp = t[i].span;
        if let Some((kw, text)) = match name.as_str() {
            "and" if i > 0 && !at => Some((Kw::Ve, "ve")),
            "or" if i > 0 && !at => Some((Kw::Veya, "veya")),
            "not" if !line_end(next) => Some((Kw::Degil, "değil")),
            _ => None,
        } {
            // `a and b`: iki yanı da ifade olan yerde ad duramaz.
            if !matches!(next, Tok::Assign | Tok::Dot | Tok::Comma | Tok::RParen | Tok::Colon) {
                out.push(said(&name, text, sp).fix(sp, text));
                t[i].tok = Tok::Kw(kw);
            }
        } else if at {
            line(t, i, &name, &mut out);
        }
        i += 1;
    }
    out
}

/// `x := 5`, `x++`, `x--`: ad programın kendi adı da olabilir.
fn operator(t: &mut Vec<Token>, i: usize, out: &mut Vec<Diagnostic>) -> bool {
    let Some(name) = ident(&t[i].tok).map(String::from).filter(|_| i + 3 < t.len()) else { return false };
    let (a, b, sp) = (&t[i + 1], &t[i + 2], t[i].span);
    if a.span.end != b.span.start {
        return false;
    }
    if a.tok == Tok::Colon && b.tok == Tok::Assign {
        let all = sp.to(t[i + 2].span);
        out.push(
            Diagnostic::error("S031", "Entobi'de yeni değişken ':=' ile değil 'değişken' ile tanımlanır", all)
                .suggest(format!("değişken {name} = ..."))
                .fix(all, format!("değişken {name} =")),
        );
        t[i + 1].tok = t[i].tok.clone();
        t[i].tok = Tok::Kw(Kw::Degisken);
        return true;
    }
    for (tok, op, assign) in [(Tok::Plus, '+', Tok::PlusAssign), (Tok::Minus, '-', Tok::MinusAssign)] {
        if a.tok == tok && b.tok == tok && (line_end(&t[i + 3].tok) || t[i + 3].span.start > b.span.end) {
            let all = sp.to(b.span);
            out.push(
                Diagnostic::error("S031", format!("'{op}{op}' Entobi'de yoktur"), a.span.to(b.span))
                    .suggest(format!("{name} {op}= 1"))
                    .fix(all, format!("{name} {op}= 1")),
            );
            t[i + 1].tok = assign;
            t[i + 2].tok = Tok::Int(1);
            // Satır sonundaki işleç satırı sürdürür: sözcük ayırıcı araya satır sonu koymamıştır.
            if !line_end(&t[i + 3].tok) {
                let mut nl = t[i + 3].clone();
                nl.tok = Tok::Newline;
                t.insert(i + 3, nl);
            }
            return true;
        }
    }
    false
}

fn line(t: &mut Vec<Token>, i: usize, name: &str, out: &mut Vec<Diagnostic>) {
    let sp = t[i].span;
    let after = |n: usize| &t[(i + n).min(t.len() - 1)].tok;
    if let Some(w) = word(name) {
        let next = after(1);
        let colon = *next == Tok::Colon;
        if matches!(next, Tok::Dot | Tok::LBracket | Tok::Comma | Tok::RParen) || next.assigns() || (colon || line_end(next)) && !w.alone {
            return;
        }
        // `else if x`
        if w.kw == Some(Kw::Yoksa) && matches!(after(1), Tok::Ident(s) if s == "if") {
            let all = sp.to(t[i + 1].span);
            out.push(said(&format!("{name} if"), "yoksa eğer", all).suggest("biçim: yoksa eğer x > 0 ise").fix(all, "yoksa eğer"));
            t[i].tok = Tok::Kw(Kw::Yoksa);
            t[i + 1].tok = Tok::Kw(Kw::Eger);
            return;
        }
        let mut d = said(name, w.text, sp);
        if w.form != w.text {
            d = d.suggest(format!("biçim: {}", w.form));
        }
        let muted = w.kw == Some(Kw::Degisken) && matches!(after(1), Tok::Ident(s) if s == "mut") && ident(after(2)).is_some();
        let whole = if muted { sp.to(t[i + 1].span) } else { sp };
        // `print(x)`: yalnız ad değişir.
        let call = w.text == "yaz" && *after(1) == Tok::LParen;
        out.push(if w.fix || call { d.fix(whole, w.text) } else { d });
        if let Some(k) = w.kw {
            t[i].tok = Tok::Kw(k);
        }
        if muted {
            t.remove(i + 1);
        }
        return;
    }
    // `int x = 5`, `tam x = 5`, `int topla(...)`
    let known = matches!(name, "tam" | "ondalık" | "metin" | "mantık" | "bayt" | "dizi" | "harita" | "void");
    let ty = int_type_hint(name).or_else(|| hint(name).filter(|h| TYPES.contains(h)));
    let Some(ty) = ty.or(known.then_some(name)).map(String::from) else { return };
    let Some(var) = ident(after(1)).map(String::from) else { return };
    let all = sp.to(t[i + 1].span);
    if *after(2) == Tok::LParen {
        let ret = if name == "void" { String::new() } else { format!(" -> {ty}") };
        out.push(
            Diagnostic::error("S031", "fonksiyon 'fonksiyon' sözcüğüyle başlar; dönüş tipi sona yazılır", all)
                .suggest(format!("biçim: fonksiyon {var}(a: tam){ret} ... son")),
        );
        t[i].tok = Tok::Kw(Kw::Fonksiyon);
    } else if *after(2) == Tok::Assign && name != "void" {
        let d = Diagnostic::error("S031", "değişken tipiyle değil 'değişken' sözcüğüyle başlar; tip addan sonra yazılır", all);
        let plain = !ty.contains('<') && !matches!(ty.as_str(), "dizi" | "harita");
        let form = if plain { format!("değişken {var}: {ty}") } else { format!("değişken {var}") };
        out.push(d.suggest(format!("{form} = ...")).fix(all, form));
        t[i].tok = Tok::Kw(Kw::Degisken);
    }
}

const TYPES: &[&str] = &["tam", "ondalık", "mantık", "metin", "dizi<T>", "harita<A, D>"];

/// Kaynağın kendisinin tanımladığı adlar; bunlar yabancı sözcük sayılmaz.
fn declared(t: &[Token]) -> HashSet<String> {
    let defines = |k: &Tok| matches!(k, Tok::Kw(Kw::Degisken | Kw::Sabit | Kw::Fonksiyon | Kw::Her | Kw::Yapi | Kw::Cesit | Kw::Arayuz));
    let pairs = t.windows(2).filter(|w| defines(&w[0].tok));
    pairs.filter_map(|w| ident(&w[1].tok)).map(String::from).collect()
}
