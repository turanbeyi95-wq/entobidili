//! Hata bildirimi: kaynak konumu, Türkçe hata mesajı ve kod parçası gösterimi.
//!
//! Biçim (Rust/Elm geleneği; v1.1 belgesindeki zorunlu dört öğeyi taşır:
//! hata türü, satır+sütun, açıklama, öneri):
//!
//! ```text
//! hata[T002]: tip uyuşmazlığı
//!   --> ornek.ent:3:19
//!    |
//!  3 | değişken x: tam = "merhaba"
//!    |                   ^^^^^^^^^ 'tam' bekleniyordu, 'metin' bulundu
//!    |
//!    = öneri: metni sayıya çevirmek için "merhaba".tama() kullanın
//! ```

use std::fmt::Write as _;
use std::sync::Arc;

/// Kaynak içinde bayt aralığı. `start..end` yarı açık aralıktır.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Span {
        Span { start: start as u32, end: end as u32 }
    }
    /// İki aralığı kapsayan en küçük aralık.
    pub fn to(self, other: Span) -> Span {
        Span { start: self.start.min(other.start), end: self.end.max(other.end) }
    }
}

/// Bir kaynak dosya: adı, içeriği ve satır başlangıçları.
#[derive(Debug)]
pub struct Source {
    pub name: String,
    pub text: String,
    line_starts: Vec<u32>,
}

impl Source {
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Arc<Source> {
        let text = text.into();
        // Dosya başındaki görünmez işaret (BOM) ilk satırdan sayılmaz: sütunu kaydırmaz, iletide görünmez.
        let mut line_starts = vec![if text.starts_with('\u{feff}') { 3u32 } else { 0 }];
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(i as u32 + 1);
            }
        }
        Arc::new(Source { name: name.into(), text, line_starts })
    }

    /// Bayt konumunu (satır, sütun) çiftine çevirir; ikisi de 1'den başlar.
    /// Sütun karakter sayısıdır (bayt değil), böylece Türkçe harfler doğru sayılır.
    pub fn line_col(&self, pos: u32) -> (usize, usize) {
        let line = match self.line_starts.binary_search(&pos) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let start = self.line_starts[line] as usize;
        let mut pos = (pos as usize).clamp(start, self.text.len());
        // Konum çok baytlı bir harfin ortasındaysa harf başına çek.
        while pos > start && !self.text.is_char_boundary(pos) {
            pos -= 1;
        }
        let col = self.text[start..pos].chars().count() + 1;
        (line + 1, col)
    }

    /// 1'den başlayan satır numarasına göre satırın metni (satır sonu hariç).
    pub fn line_text(&self, line: usize) -> &str {
        let start = self.line_starts[line - 1] as usize;
        let end = self.line_starts.get(line).map(|&e| e as usize).unwrap_or(self.text.len());
        self.text[start..end].trim_end_matches(['\n', '\r'])
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// Tek bir hata ya da uyarı.
#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Kısa hata kodu, örn. "S001" (sözdizimi), "T002" (tip), "A001" (ad), "Ç001" (çalışma).
    pub code: &'static str,
    pub message: String,
    pub span: Span,
    /// İşaretin altına yazılan kısa açıklama.
    pub label: Option<String>,
    /// Ek konumlar (örn. "ilk tanım burada").
    pub secondary: Vec<(Span, String)>,
    pub notes: Vec<String>,
    pub suggestion: Option<String>,
    /// Makineyle uygulanabilir düzeltme: (değişecek aralık, yeni metin). `entobi düzelt` uygular (K10).
    pub fixes: Vec<(Span, String)>,
    /// Aralıkların kaynağı, denetlenen birimden başkaysa (başka modülün genel gövdesi o birimde denetlenir):
    /// sürücü tanıyı ve düzeltmesini o dosyaya göre çizer. `None`: birimin kendi kaynağı.
    pub source: Option<u32>,
    /// Yalnızca düzenleyicide kullanıcıya sunulan seçimli düzeltmeler.
    pub editor_actions: Vec<(String, Span, String)>,
}

impl Diagnostic {
    pub fn error(code: &'static str, message: impl Into<String>, span: Span) -> Diagnostic {
        Diagnostic {
            severity: Severity::Error,
            code,
            message: message.into(),
            span,
            label: None,
            secondary: Vec::new(),
            notes: Vec::new(),
            suggestion: None,
            fixes: Vec::new(),
            editor_actions: Vec::new(),
            source: None,
        }
    }
    pub fn warning(code: &'static str, message: impl Into<String>, span: Span) -> Diagnostic {
        let mut d = Diagnostic::error(code, message, span);
        d.severity = Severity::Warning;
        d
    }
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }
    pub fn note(mut self, n: impl Into<String>) -> Self {
        self.notes.push(n.into());
        self
    }
    pub fn suggest(mut self, s: impl Into<String>) -> Self {
        self.suggestion = Some(s.into());
        self
    }
    pub fn secondary(mut self, span: Span, l: impl Into<String>) -> Self {
        self.secondary.push((span, l.into()));
        self
    }
    /// Makine düzeltmesi: `span` aralığı `text` olur (boş metin siler).
    pub fn fix(mut self, span: Span, text: impl Into<String>) -> Self {
        self.fixes.push((span, text.into()));
        self
    }
    /// Düzenleyicide kullanıcıya sunulan seçimli düzeltme.
    pub fn editor_action(mut self, title: impl Into<String>, span: Span, text: impl Into<String>) -> Self {
        self.editor_actions.push((title.into(), span, text.into()));
        self
    }
    /// Hatayı insan okunur metne çevirir. `color` açıksa ANSI renkleri kullanır.
    pub fn render(&self, src: &Source, color: bool) -> String {
        let (red, yellow, blue, bold, reset) =
            if color { ("\x1b[31;1m", "\x1b[33;1m", "\x1b[34;1m", "\x1b[1m", "\x1b[0m") } else { ("", "", "", "", "") };
        let (kind, kc) = match self.severity {
            Severity::Error => ("hata", red),
            Severity::Warning => ("uyarı", yellow),
        };
        let mut out = String::new();
        let _ = writeln!(out, "{kc}{kind}[{}]{reset}{bold}: {}{reset}", self.code, self.message);
        let (line, col) = src.line_col(self.span.start);
        let mut spans: Vec<(Span, Option<&str>, bool)> = vec![(self.span, self.label.as_deref(), true)];
        for (s, l) in &self.secondary {
            spans.push((*s, Some(l.as_str()), false));
        }
        let max_line = spans.iter().map(|(s, _, _)| src.line_col(s.start).0).max().unwrap_or(line);
        let gutter = max_line.to_string().len();
        let pad = " ".repeat(gutter);
        let _ = writeln!(out, "{pad}{blue}-->{reset} {}:{line}:{col}", src.name);
        let _ = writeln!(out, "{pad} {blue}|{reset}");
        // Ana konum önce, ek konumlar satır sırasıyla.
        spans[1..].sort_by_key(|(s, _, _)| s.start);
        for (span, label, primary) in spans {
            let (l, c) = src.line_col(span.start);
            if l > src.line_count() {
                continue;
            }
            let text = src.line_text(l);
            let (el, ec) = src.line_col(span.end.max(span.start + 1).min(src.text.len() as u32));
            let total = text.chars().count();
            let mut width = if el == l { ec.saturating_sub(c).max(1) } else { total.saturating_sub(c - 1).max(1) };
            // Uzun satırlarda yalnız hata noktasının çevresi gösterilir.
            const WIN: usize = 100;
            let (from, prefix) = if total > WIN + 20 && c > 40 { (c - 40, "…") } else { (1, "") };
            let to = (from - 1 + WIN).min(total);
            let suffix = if to < total { "…" } else { "" };
            let piece: String = text.chars().skip(from - 1).take(to - (from - 1)).collect();
            let shown = format!("{prefix}{}{suffix}", expand_tabs(&piece));
            let _ = writeln!(out, "{blue}{l:>gutter$} |{reset} {shown}");
            width = width.min(to.saturating_sub(c - 1).max(1));
            let lead: usize =
                prefix.chars().count() + text.chars().skip(from - 1).take(c - from).map(|ch| if ch == '\t' { 4 } else { 1 }).sum::<usize>();
            let (mark, mc) = if primary { ('^', kc) } else { ('-', blue) };
            let marks: String = std::iter::repeat_n(mark, width).collect();
            let _ = write!(out, "{pad} {blue}|{reset} {}{mc}{marks}", " ".repeat(lead));
            if let Some(lbl) = label {
                let _ = write!(out, " {lbl}");
            }
            let _ = writeln!(out, "{reset}");
        }
        if !self.notes.is_empty() || self.suggestion.is_some() {
            let _ = writeln!(out, "{pad} {blue}|{reset}");
        }
        for n in &self.notes {
            let _ = writeln!(out, "{pad} {blue}={reset} {bold}not:{reset} {n}");
        }
        if let Some(s) = &self.suggestion {
            let _ = writeln!(out, "{pad} {blue}={reset} {bold}öneri:{reset} {}", s.replace('\n', &format!("\n{pad}          ")));
        }
        out
    }
}

fn expand_tabs(s: &str) -> String {
    s.replace('\t', "    ")
}

/// Benzer ad önerisi için düzenleme uzaklığı (Damerau-Levenshtein, sınırlı
/// sürüm): ekleme, silme, değiştirme ve yan yana iki harfin yer değişimi 1 sayılır
/// ("ekel" → "ekle" uzaklığı 1).
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=m {
        d[0][j] = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            let mut v = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
        }
    }
    d[n][m]
}

/// Adaylar arasından `name`e en yakın olanı döndürür (yeterince yakınsa).
pub fn closest<'a>(name: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let folded = crate::turkce::ascii_fold(name);
    let limit = (name.chars().count() / 3).max(1);
    let mut best: Option<(usize, &str)> = None;
    let upper = |s: &str| s.chars().next().is_some_and(|ch| ch.is_uppercase());
    for c in candidates {
        if c == name {
            continue;
        }
        // Büyük harfli ad (tip) için küçük harfli aday (değişken/anahtar kelime) önerme; tersi de.
        // `Yaz` → `yaz`: yalnız ilk harfin büyüklüğü farklıysa aynı addır (telefon klavyesi satır başını büyütür).
        if crate::turkce::to_lower(name) == c {
            return Some(c);
        }
        if upper(c) != upper(name) && crate::turkce::ascii_fold(c) != folded {
            continue;
        }
        // Türkçe harfsiz yazım (eger ↔ eğer) her zaman en iyi adaydır.
        let d = if crate::turkce::ascii_fold(c) == folded { 0 } else { edit_distance(name, c) };
        // Eşit uzaklıkta adın kendisi karar verir: aday sırası karma tablodan gelebilir, öneri her
        // çalıştırmada aynı olmalı.
        if d <= limit && best.is_none_or(|(bd, bc)| d < bd || (d == bd && c < bc)) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uzaklik() {
        assert_eq!(edit_distance("ekel", "ekle"), 1);
        assert_eq!(edit_distance("isimm", "isim"), 1);
        assert_eq!(edit_distance("kitap", "kitap"), 0);
        assert_eq!(closest("ekel", ["ekle", "sil", "uzunluk"]), Some("ekle"));
        assert_eq!(closest("dongu", ["döngü", "dur"]), Some("döngü"));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn linux_kodlari() {
        for n in 1..=133 {
            let e = std::io::Error::from_raw_os_error(n);
            assert_eq!(linux_hata(n), io_hata(&e), "{n}");
            assert!(linux_kind(n) == std::io::ErrorKind::Other || linux_kind(n) == e.kind(), "{n}");
        }
    }

    #[test]
    fn satir_sutun() {
        let s = Source::new("t", "ab\nçğü x");
        assert_eq!(s.line_col(0), (1, 1));
        let p = s.text.find('x').unwrap() as u32;
        assert_eq!(s.line_col(p), (2, 5));
        let s = Source::new("t", "\u{feff}yaz(x)\n");
        assert_eq!((s.line_col(0), s.line_col(3), s.line_col(7)), ((1, 1), (1, 1), (1, 5)));
        assert_eq!(s.line_text(1), "yaz(x)");
    }
}

/// İşletim sistemi giriş/çıkış hatasının Türkçe açıklaması (ham İngilizce ileti gösterilmez).
pub fn io_hata(e: &std::io::Error) -> String {
    io_text(e.kind(), e.raw_os_error())
}

/// Linux hata kodunun türü. Derleyici, ürettiği programa kodların anlamını buradan yazar: çalıştığı bilgisayara sorsaydı Windows'ta üretilen
/// Linux programı Windows'un kodlarını taşırdı.
pub fn linux_kind(code: i32) -> std::io::ErrorKind {
    use std::io::ErrorKind::*;
    match code {
        1 | 13 => PermissionDenied,
        2 => NotFound,
        17 => AlreadyExists,
        18 => CrossesDevices,
        20 => NotADirectory,
        21 => IsADirectory,
        28 => StorageFull,
        30 => ReadOnlyFilesystem,
        39 => DirectoryNotEmpty,
        _ => Other,
    }
}

/// `io_hata`, Linux hata kodundan.
pub fn linux_hata(code: i32) -> String {
    io_text(linux_kind(code), Some(code))
}

fn io_text(kind: std::io::ErrorKind, raw: Option<i32>) -> String {
    use std::io::ErrorKind::*;
    match kind {
        NotFound => "dosya ya da klasör bulunamadı".into(),
        PermissionDenied => "erişim izni yok".into(),
        AlreadyExists => "zaten var".into(),
        InvalidData => "dosya geçerli UTF-8 metin değil".into(),
        IsADirectory => "bu bir klasör, dosya değil".into(),
        NotADirectory => "yolun bir parçası klasör değil".into(),
        StorageFull => "diskte yer kalmadı".into(),
        ReadOnlyFilesystem => "dosya sistemi salt okunur".into(),
        DirectoryNotEmpty => "klasör boş değil".into(),
        Unsupported if cfg!(target_arch = "wasm32") => "bu ortamda yok (tarayıcıda dosyaya ve ağa erişilemez)".into(),
        CrossesDevices => "hedef başka diskte; önce kopyalayın, sonra eskisini silin".into(),
        _ => match raw {
            // Yalnız `kesinleştir`i başarısız olmuş açık dosyada görülür.
            Some(9) => "önceki kesinleştirme başarısız oldu; bu açık dosyaya güvenilemez, dosyayı yeniden açın".into(),
            Some(n) => format!("işletim sistemi hatası (kod {n})"),
            None => "giriş/çıkış hatası".into(),
        },
    }
}
