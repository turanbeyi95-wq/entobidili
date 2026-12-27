//! Türkçe metin kuralları: büyük/küçük harf dönüşümü, alfabe sıralaması,
//! harf sadeleştirme. Rust standart kütüphanesi bunları Türkçeye göre yapmaz:
//! `'i'.to_uppercase()` "I" verir (doğrusu "İ"), `"I".to_lowercase()` "i" verir
//! (doğrusu "ı"). Bu modül yerel ayardan bağımsız, Türkçe kurallı sürümleri sağlar.

use std::cmp::Ordering;

/// Türkçe kurallı büyük harfe çevirme.
pub fn to_upper(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'i' => out.push('İ'),
            'ı' => out.push('I'),
            _ => out.extend(c.to_uppercase()),
        }
    }
    out
}

/// Türkçe kurallı küçük harfe çevirme.
pub fn to_lower(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            'I' => out.push('ı'),
            'İ' => out.push('i'),
            // "I" + birleşik nokta (U+0307) = "İ"nin ayrışık yazımı
            'i' if chars.peek() == Some(&'\u{307}') => {
                chars.next();
                out.push('i');
            }
            _ => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// Türkçe harfleri ASCII karşılığına indirger: "eğer" → "eger", "İçeAktar" → "IceAktar".
/// Yalnızca öneri üretmek için kullanılır; ad eşleştirmesi her zaman tam eşleşmedir.
pub fn ascii_fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'ç' => 'c',
            'Ç' => 'C',
            'ğ' => 'g',
            'Ğ' => 'G',
            'ı' => 'i',
            'İ' => 'I',
            'ö' => 'o',
            'Ö' => 'O',
            'ş' => 's',
            'Ş' => 'S',
            'ü' => 'u',
            'Ü' => 'U',
            'â' => 'a',
            'Â' => 'A',
            'î' => 'i',
            'Î' => 'I',
            'û' => 'u',
            'Û' => 'U',
            c => c,
        })
        .collect()
}

/// Türk alfabesindeki sıra (küçük harf). q, w, x Latin yerlerine konur.
/// Dönen değer: (birincil sıra, büyük harf mi). Harf değilse None.
pub fn letter_key(c: char) -> Option<(u32, bool)> {
    const ALFABE: &[char] = &[
        'a', 'b', 'c', 'ç', 'd', 'e', 'f', 'g', 'ğ', 'h', 'ı', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'ö', 'p', 'q', 'r', 's', 'ş', 't', 'u',
        'ü', 'v', 'w', 'x', 'y', 'z',
    ];
    let (lower, upper) = match c {
        'I' => ('ı', true),
        'İ' => ('i', true),
        'â' | 'Â' => ('a', c == 'Â'),
        'î' | 'Î' => ('i', c == 'Î'),
        'û' | 'Û' => ('u', c == 'Û'),
        _ if c.is_uppercase() => (c.to_lowercase().next().unwrap_or(c), true),
        _ => (c, false),
    };
    ALFABE.iter().position(|&a| a == lower).map(|p| (p as u32, upper))
}

/// Türk alfabesine göre karşılaştırma. Önce harf sırası (büyük/küçük ayrımı
/// gözetmeden), eşitlikte küçük harf önce gelir; harf olmayanlar kod noktasına göre.
/// Örn: "çay" > "cam", "ılık" < "ilk", "Zeytin" > "armut".
pub fn compare(a: &str, b: &str) -> Ordering {
    // Hızlı yol: iki metin de yalnız küçük ASCII harf ve ASCII ise Türk sırası
    // bayt sırasıyla aynıdır.
    if a.bytes().all(|b| b.is_ascii_lowercase()) && b.bytes().all(|b| b.is_ascii_lowercase()) {
        return a.cmp(b);
    }
    let mut tie = Ordering::Equal;
    let mut ia = a.chars();
    let mut ib = b.chars();
    loop {
        match (ia.next(), ib.next()) {
            (None, None) => return tie,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                if x == y {
                    continue;
                }
                match (letter_key(x), letter_key(y)) {
                    (Some((px, ux)), Some((py, uy))) => {
                        if px != py {
                            return px.cmp(&py);
                        }
                        if tie == Ordering::Equal {
                            tie = ux.cmp(&uy);
                        }
                    }
                    // Harfler, rakam ve noktalama işaretlerinden sonra gelir.
                    (Some(_), None) => return Ordering::Greater,
                    (None, Some(_)) => return Ordering::Less,
                    (None, None) => return x.cmp(&y),
                }
            }
        }
    }
}

/// Birleştirici (combining) işaret mi? Ayrışık yazılmış Türkçe harfleri
/// ("c" + U+0327 gibi) yakalayıp kullanıcıyı uyarmak için.
pub fn is_combining_mark(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

/// Ayrışık yazımı (taban harf + birleştirici işaret) birleşik Türkçe harfe çevirir.
/// Yalnızca Türkçede kullanılan çiftleri kapsar; NFC'nin Türkçe alt kümesidir.
pub fn compose_turkish(base: char, mark: char) -> Option<char> {
    Some(match (base, mark) {
        ('c', '\u{327}') => 'ç',
        ('C', '\u{327}') => 'Ç',
        ('s', '\u{327}') => 'ş',
        ('S', '\u{327}') => 'Ş',
        ('g', '\u{306}') => 'ğ',
        ('G', '\u{306}') => 'Ğ',
        ('o', '\u{308}') => 'ö',
        ('O', '\u{308}') => 'Ö',
        ('u', '\u{308}') => 'ü',
        ('U', '\u{308}') => 'Ü',
        ('I', '\u{307}') => 'İ',
        ('a', '\u{302}') => 'â',
        ('A', '\u{302}') => 'Â',
        ('i', '\u{302}') => 'î',
        ('I', '\u{302}') => 'Î',
        ('U', '\u{302}') => 'Û',
        ('u', '\u{302}') => 'û',
        _ => return None,
    })
}

/// Metni ayrışık Türkçe harflerden arındırır (ç, ğ, ö, ş, ü, İ birleşik yazılır).
pub fn normalize(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.chars().any(is_combining_mark) {
        return std::borrow::Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if is_combining_mark(c) {
            if let Some(prev) = out.pop() {
                match compose_turkish(prev, c) {
                    Some(m) => out.push(m),
                    None => {
                        out.push(prev);
                        out.push(c);
                    }
                }
                continue;
            }
        }
        out.push(c);
    }
    std::borrow::Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buyuk_kucuk() {
        assert_eq!(to_upper("istanbul ılık"), "İSTANBUL ILIK");
        assert_eq!(to_lower("İSTANBUL ILIK"), "istanbul ılık");
        assert_eq!(to_upper("çğöşü"), "ÇĞÖŞÜ");
    }

    #[test]
    fn siralama() {
        assert_eq!(compare("cam", "çay"), Ordering::Less);
        assert_eq!(compare("çay", "dal"), Ordering::Less);
        assert_eq!(compare("ılık", "ilk"), Ordering::Less);
        assert_eq!(compare("armut", "Zeytin"), Ordering::Less);
        assert_eq!(compare("şeker", "su"), Ordering::Greater);
        assert_eq!(compare("öz", "oz"), Ordering::Greater);
        assert_eq!(compare("ali", "Ali"), Ordering::Less);
    }

    #[test]
    fn sadelestirme() {
        assert_eq!(ascii_fold("eğer içeAktar döndür"), "eger iceAktar dondur");
        assert_eq!(normalize("c\u{327}ay"), "çay");
    }
}
