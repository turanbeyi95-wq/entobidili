//! Tanımların başlığı ve açıklaması: kullanıcı tanımında kaynak metinden, yerleşikte Dil Rehberi'nin tablolarından.

use crate::hata::Span;

/// Yerleşiklerin tek açıklaması rehberdedir; ikinci bir metin yazılmaz.
pub const GUIDE: &str = include_str!("../../belgeler/DIL_REHBERI.md");

/// Adın bulunduğu satırın başı.
fn line_start(text: &str, at: u32) -> usize {
    text[..at as usize].rfind('\n').map_or(0, |i| i + 1)
}

/// Tanımın hemen üstündeki `//` satırları. Tanım satırının başında değilse (parametre) boş.
pub fn comment(text: &str, at: u32) -> String {
    if !names(text, Span { start: at, end: at }) {
        return String::new();
    }
    let from = line_start(text, at);
    let mut v: Vec<&str> = Vec::new();
    for l in text[..from].lines().rev() {
        match l.trim().strip_prefix("//") {
            Some(c) if !c.starts_with(['>', '!']) => v.push(c.trim()),
            _ => break,
        }
    }
    v.reverse();
    v.join("\n")
}

/// Dosyanın başındaki açıklama.
pub fn leading(text: &str) -> String {
    let v: Vec<&str> = text.lines().map_while(|l| l.trim().strip_prefix("//").map(str::trim)).collect();
    v.join("\n")
}

/// `(` yerindeki ayracın kapanışı (sonrası). Metinlerin içi atlanır.
fn matching(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut quoted = false;
    let mut skip = false;
    for (i, c) in text[open..].char_indices() {
        if skip {
            skip = false;
            continue;
        }
        match c {
            '\\' if quoted => skip = true,
            '"' => quoted = !quoted,
            '(' | '[' if !quoted => depth += 1,
            ')' | ']' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Ad satırındaki tanımın kendi adı mı (parametresi değil)?
pub fn names(text: &str, sp: Span) -> bool {
    !text[line_start(text, sp.start)..sp.start as usize].contains(['(', ','])
}

/// Tanımın kaynaktaki başlığı: satırı, ayraç satır sonunda açıksa kapanana dek.
pub fn header(text: &str, sp: Span) -> Option<String> {
    let from = line_start(text, sp.start);
    let end_of = |i: usize| text[i..].find('\n').map_or(text.len(), |n| i + n);
    let mut end = end_of(sp.end as usize);
    if let Some(p) = text[sp.end as usize..end].find('(')
        && let Some(m) = matching(text, sp.end as usize + p)
    {
        end = end.max(end_of(m));
    }
    let h = text[from..end].lines().map(str::trim).collect::<Vec<_>>().join(" ");
    // Satır sonundaki açıklama başlığın parçası değildir.
    let h = h.split(" //").next().unwrap_or(&h).trim().to_string();
    (!h.is_empty()).then_some(h)
}

/// Başlık bir fonksiyon ya da tip tanımı mı (değişken değil)?
pub fn is_definition(h: &str) -> bool {
    let first = h.split_whitespace().find(|w| !matches!(*w, "açık" | "güvensiz" | "kopyasız" | "kesme"));
    let first = first.unwrap_or("");
    ["fonksiyon", "yapı", "çeşit", "arayüz", "bitler", "yerleşim"].iter().any(|k| first.split('(').next() == Some(*k))
}

/// `ad(…)` ve dönüş tipi; tanımda ayraç yoksa `None`.
pub fn call_form(text: &str, sp: Span) -> Option<String> {
    let name = &text[sp.start as usize..sp.end as usize];
    let mut at = sp.end as usize;
    if text[at..].starts_with('<') {
        at += text[at..].find('>')? + 1;
    }
    if !text[at..].starts_with('(') {
        return None;
    }
    let end = matching(text, at)?;
    let inner: Vec<&str> = text[at..end].lines().map(str::trim).collect();
    let rest = text[end..].lines().next().unwrap_or("");
    let ret = if rest.trim_start().starts_with("->") || rest.trim_start().starts_with("fırlatır") {
        rest.split(" =>").next().unwrap_or("").split(" //").next().unwrap_or("").trim_end()
    } else {
        ""
    };
    let args = inner.join(" ");
    // Alıcı çağrıda yazılmaz.
    let args = ["(değiştir öz, ", "(taşı öz, ", "(öz, "].iter().find_map(|p| args.strip_prefix(p).map(|r| format!("({r}"))).unwrap_or(args);
    let args = if matches!(args.as_str(), "(öz)" | "(değiştir öz)" | "(taşı öz)") { "()".to_string() } else { args };
    Some(format!("{name}{args}{ret}"))
}

/// Çağrı biçimindeki parametreler: `f(a: tam, b: dizi<tam>)` → iki parça.
pub fn params(sig: &str) -> Vec<String> {
    let Some(open) = sig.find('(') else { return Vec::new() };
    let Some(end) = matching(sig, open) else { return Vec::new() };
    let (mut out, mut depth, mut cur) = (Vec::new(), 0, String::new());
    let mut prev = ' ';
    for c in sig[open + 1..end - 1].chars() {
        match c {
            '(' | '[' | '<' => depth += 1,
            '>' if matches!(prev, '-' | '=') => {}
            ')' | ']' | '>' => depth -= 1,
            _ => {}
        }
        prev = c;
        if c == ',' && depth == 0 {
            out.push(std::mem::take(&mut cur).trim().to_string());
        } else {
            cur.push(c);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Yerleşiğin rehberdeki yazılışı ve açıklaması. `recv`: yöntemse alıcının tipi.
pub fn native(recv: Option<&str>, name: &str) -> Option<(String, String)> {
    let section = match recv {
        None => "Genel",
        Some(t) => match t.split('<').next().unwrap_or(t) {
            "dizi" => "`dizi<T>`",
            "harita" => "`harita<A, D>`",
            "metin" => "`metin`",
            "ondalık" => "`ondalık`",
            "tam" | "bayt" | "tam8" | "tam16" | "tam32" | "doğal8" | "doğal16" | "doğal32" | "doğal64" => "`tam`",
            _ => "Her tipte",
        },
    };
    let find = |section: &str| {
        let head = format!("\n### {section}");
        let body = &GUIDE[GUIDE.find(&head)? + head.len()..];
        let body = &body[..body.find("\n#").unwrap_or(body.len())];
        body.lines().filter_map(|l| l.strip_prefix("| ")).find_map(|row| {
            let (sigs, about) = row.split_once(" | ")?;
            let sig = sigs.split('`').skip(1).step_by(2).find(|s| s.split(['(', ' ', '[']).next() == Some(name))?;
            Some((sig.to_string(), about.trim_end_matches('|').trim().to_string()))
        })
    };
    find(section).or_else(|| recv.and_then(|_| find("Her tipte")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bicimler() {
        let t = "// Toplar.\naçık fonksiyon topla(a: tam,\n    b: dizi<tam> = [1]) -> tam // not\nson\n";
        let i = t.find("topla").unwrap() as u32;
        let sp = Span { start: i, end: i + 5 };
        assert_eq!(comment(t, i), "Toplar.");
        assert_eq!(header(t, sp).unwrap(), "açık fonksiyon topla(a: tam, b: dizi<tam> = [1]) -> tam");
        assert_eq!(call_form(t, sp).unwrap(), "topla(a: tam, b: dizi<tam> = [1]) -> tam");
        assert_eq!(
            params("f(a: harita<tam, metin>, g: fonksiyon(tam) -> tam, c)"),
            ["a: harita<tam, metin>", "g: fonksiyon(tam) -> tam", "c"]
        );
    }

    /// Her yerleşiğin rehberde yazılışı ve açıklaması var.
    #[test]
    fn yerlesikler_rehberde() {
        use crate::kutuphane::imzalar;
        use crate::tip::{Num, Ty};
        let mut missing = Vec::new();
        for n in imzalar::GLOBAL_NAMES {
            if native(None, n).is_none() && !n.starts_with("soket") {
                missing.push(n.to_string());
            }
        }
        let map = Ty::Map(Ty::Str.into(), Ty::Int.into());
        for (t, s) in [
            (Ty::Int, "tam"),
            (Ty::Float, "ondalık"),
            (Ty::Str, "metin"),
            (Ty::array(Ty::Num(Num::U8)), "dizi<bayt>"),
            (map, "harita<metin, tam>"),
        ] {
            for n in imzalar::method_names(&t) {
                if native(Some(s), n).is_none() {
                    missing.push(format!("{s}.{n}"));
                }
            }
        }
        assert!(missing.is_empty(), "rehberde yok: {}", missing.join(", "));
    }
}
