//! İşçi: bir isteği baştan denetleyerek yanıtlar. Durum tutmaz; açık metinler her istekte gelir, bu yüzden çökerse
//! yenisi hiçbir şey sormadan kaldığı yerden sürer.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::aciklama;
use super::json::{Json, obj};
use crate::agac::{FnDecl, Name, Stmt};
use crate::hata::{Diagnostic, Severity, Source, Span};
use crate::notlar::{Candidate, Kind, Notes, Place, To};
use crate::surucu::{Service, Session, find_root, is_ident};

/// Düzenleyicinin yeri: satır ve UTF-16 birimiyle sütun, sıfırdan başlar.
pub fn position(src: &Source, at: u32) -> Json {
    let (line, _) = src.line_col(at);
    let text = src.line_text(line);
    let from = text.as_ptr() as usize - src.text.as_ptr() as usize;
    let upto = (at as usize).saturating_sub(from).min(text.len());
    let col = text.char_indices().take_while(|(i, _)| *i < upto).map(|(_, c)| c.len_utf16() as u32).sum::<u32>();
    obj([("line", (line as u32 - 1).into()), ("character", col.into())])
}

/// Yerin bayt karşılığı; satırın sonunu aşan sütun satır sonudur.
pub fn offset(src: &Source, p: &Json) -> u32 {
    let line = p.get("line").num().unwrap_or(0) as usize + 1;
    if line > src.line_count() {
        return src.text.len() as u32;
    }
    let text = src.line_text(line);
    let from = text.as_ptr() as usize - src.text.as_ptr() as usize;
    let mut left = p.get("character").num().unwrap_or(0);
    for (i, c) in text.char_indices() {
        if left < c.len_utf16() as u32 {
            return (from + i) as u32;
        }
        left -= c.len_utf16() as u32;
    }
    (from + text.len()) as u32
}

fn range(src: &Source, sp: Span) -> Json {
    obj([("start", position(src, sp.start)), ("end", position(src, sp.end))])
}

fn edit(src: &Source, sp: Span, text: &str) -> Json {
    obj([("range", range(src, sp)), ("newText", text.into())])
}

/// `file:///ev/a%C3%A7.ent` → yol. Dosya olmayan adreste `None`.
pub fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = &rest[rest.find('/')?..];
    let mut out = Vec::new();
    let b = rest.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| rest.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    let s = String::from_utf8(out).ok()?;
    // Windows: `/c:/ev` → `c:/ev`.
    let drive = cfg!(windows) && s.as_bytes().get(2) == Some(&b':');
    Some(PathBuf::from(if drive { &s[1..] } else { &s }))
}

pub fn uri_of(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', if cfg!(windows) { "/" } else { "\\" });
    let s = s.strip_prefix("//?/").unwrap_or(&s);
    let mut out = String::from(if s.starts_with('/') { "file://" } else { "file:///" });
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn real(p: &Path) -> PathBuf {
    crate::ortam::real_path(p).unwrap_or_else(|_| p.to_path_buf())
}

type Open = HashMap<PathBuf, String>;

struct Analysis {
    s: Session,
    /// Ana dosyanın kaynağı.
    main: u32,
    found: Vec<(Arc<Source>, Diagnostic)>,
    /// Hata yok.
    ok: bool,
}

impl Analysis {
    fn notes(&self) -> &Notes {
        self.s.checker.notes.as_ref().expect("iç hata: not yok")
    }
    fn source(&self, id: u32) -> &Arc<Source> {
        &self.s.vm.prog.sources[id as usize]
    }
    /// Kaynağın diskteki yolu; standart kütüphanede yok.
    fn file(&self, id: u32) -> Option<PathBuf> {
        let n = &self.source(id).name;
        (!n.starts_with('<')).then(|| real(Path::new(n)))
    }
    /// Ana dosyada bu yerdeki ad.
    fn symbol(&self, at: u32) -> Option<(Span, To)> {
        let hit = |(k, v): (&(u32, u32), &(u32, To))| {
            (k.0 == self.main && k.1 <= at && at <= v.0).then(|| (Span { start: k.1, end: v.0 }, v.1.clone()))
        };
        // Bitişik iki adın (`a|b`) sınırında sağdaki seçilir.
        let found = self.notes().uses.iter().filter_map(hit).max_by_key(|x| x.0.start);
        // Yerleşik tip adının tanımı yoktur, not da alınmaz.
        found.or_else(|| {
            let text = &self.source(self.main).text;
            let w = word_at(text, at.min(text.len() as u32));
            let name = &text[w.start as usize..w.end as usize];
            crate::notlar::is_builtin_type(name).then(|| (w, To::Native(None, name.into())))
        })
    }
}

fn analyse(path: &Path, text: &str, open: &Open, probe: Option<u32>) -> Analysis {
    let mut s = Session::new(Box::new(std::io::sink()));
    s.json = true;
    s.warnings = true;
    s.color = false;
    s.service = Some(Service { open: open.clone(), probe, ..Default::default() });
    let ok = s.compile_main(&path.display().to_string(), path, text).is_ok();
    let v = s.service.as_ref().unwrap();
    let (main, found) = (v.main.unwrap_or(0), v.found.take());
    if s.checker.notes.is_none() {
        s.checker.notes = Some(Default::default());
    }
    Analysis { s, main, found, ok }
}

struct Doc {
    path: PathBuf,
    text: String,
    src: Arc<Source>,
    open: Open,
}

/// İstek: `{"iş", "uri", "konum", "açık": {uri: metin}, …}`. Hata: kullanıcıya gösterilecek neden.
pub fn answer(q: &Json) -> Result<Json, String> {
    let mut open = Open::new();
    let mut own = Vec::new();
    if let Json::Obj(v) = q.get("açık") {
        for (u, t) in v {
            if let (Some(p), Some(t)) = (path_of(u), t.str()) {
                let p = real(&p);
                own.push((uri_of(&p), u.clone()));
                open.insert(p, t.to_string());
            }
        }
    }
    let path = q.get("uri").str().and_then(path_of).ok_or("dosya adresi okunamadı")?;
    let path = real(&path);
    let text = match open.get(&path) {
        Some(t) => t.clone(),
        None => std::fs::read_to_string(&path).map_err(|e| crate::hata::io_hata(&e))?,
    };
    let src = Source::new(path.display().to_string(), text.clone());
    let doc = Doc { path, text, src, open };
    let at = offset(&doc.src, q.get("konum"));
    let mut out = match q.get("iş").str().unwrap_or("") {
        "tanı" => diagnostics(&doc),
        "tamamla" => complete(&doc, at),
        "bilgi" => hover(&doc, at),
        "imza" => signature(&doc, at),
        "tanım" => definition(&doc, at),
        "kullanımlar" => references(&doc, at, q.get("tanımla") != &Json::Bool(false)),
        "adlanır" => {
            let (sp, _) = renamable(&analyse(&doc.path, &doc.text, &doc.open, None), at)?;
            range(&doc.src, sp)
        }
        "adDeğiştir" => rename(&doc, at, q.get("ad").str().unwrap_or(""))?,
        "liste" => symbols(&doc),
        "biçimle" => match crate::bicimleyici::format(&doc.text) {
            Ok(t) if t != doc.text => vec![edit(&doc.src, Span { start: 0, end: doc.text.len() as u32 }, &t)].into(),
            _ => Json::Arr(Vec::new()),
        },
        w => return Err(format!("bilinmeyen iş: {w}")),
    };
    own.retain(|(a, b)| a != b);
    if !own.is_empty() {
        rename_uris(&mut out, &own);
    }
    Ok(out)
}

/// Açık belge, düzenleyicinin verdiği adresle anılır. Diskteki yazım ayrı olabilir (bağlı klasör, Windows'ta büyük/küçük harf);
/// düzenleyici ayrı adresi ayrı belge sayar ve kaydedilmemiş metnin üstüne diskteki hali yazar.
fn rename_uris(j: &mut Json, own: &[(String, String)]) {
    let put = |s: &mut String| {
        if let Some((_, u)) = own.iter().find(|(a, _)| a == s) {
            *s = u.clone();
        }
    };
    match j {
        Json::Arr(v) => v.iter_mut().for_each(|x| rename_uris(x, own)),
        Json::Obj(v) => {
            for (k, x) in v {
                match x {
                    Json::Str(s) if k == "uri" => put(s),
                    _ => rename_uris(x, own),
                }
                put(k);
            }
        }
        _ => {}
    }
}

// ---- Tanı ----

fn diagnostics(doc: &Doc) -> Json {
    let a = analyse(&doc.path, &doc.text, &doc.open, None);
    let mut out = Vec::new();
    for (src, d) in &a.found {
        let mut msg = d.message.clone();
        if let Some(l) = &d.label {
            msg.push_str(&format!(" — {l}"));
        }
        for n in &d.notes {
            msg.push_str(&format!("\nnot: {n}"));
        }
        if let Some(o) = &d.suggestion {
            msg.push_str(&format!("\nöneri: {o}"));
        }
        let here = Arc::ptr_eq(src, a.source(a.main));
        let place = |sp: Span| obj([("uri", uri_of(Path::new(&src.name)).into()), ("range", range(src, sp))]);
        let mut related: Vec<Json> =
            d.secondary.iter().map(|(sp, l)| obj([("location", place(*sp)), ("message", l.as_str().into())])).collect();
        // Kullanılan dosyadaki hata bu dosyanın başında gösterilir.
        let at = if here {
            range(src, d.span)
        } else {
            msg = format!("{}:{}: {msg}", src.name, src.line_col(d.span.start).0);
            related.insert(0, obj([("location", place(d.span)), ("message", "burada".into())]));
            range(&doc.src, Span { start: 0, end: 0 })
        };
        let mut v = vec![
            ("range".to_string(), at),
            ("severity".into(), if d.severity == Severity::Warning { 2 } else { 1 }.into()),
            ("code".into(), d.code.into()),
            ("source".into(), "entobi".into()),
            ("message".into(), msg.into()),
        ];
        if !related.is_empty() && !src.name.starts_with('<') {
            v.push(("relatedInformation".into(), related.into()));
        }
        // Düzeltme tanının içinde gider; düğmeye basılınca yeniden denetlemek gerekmez.
        if here && !d.fixes.is_empty() && src.text == doc.text {
            v.push(("data".into(), d.fixes.iter().map(|(sp, t)| edit(src, *sp, t)).collect::<Vec<_>>().into()));
        }
        // Kullanıcının seçerek uygulayacağı, yalnızca düzenleyiciye ait düzeltmeler.
        // `fixes` alanından ayrı tutulur; `entobi düzelt` bunları uygulamaz.
        if here && !d.editor_actions.is_empty() && src.text == doc.text {
            v.push((
                "editorActions".into(),
                d.editor_actions
                    .iter()
                    .map(|(title, sp, text)| {
                        obj([("title", title.as_str().into()), ("edit", edit(src, *sp, text))])
                    })
                    .collect::<Vec<_>>()
                    .into(),
            ));
        }
        out.push(Json::Obj(v));
    }
    out.into()
}

// ---- Tamamlama ----

/// İmleçteki yarım sözcüğün yerine konan ad: anahtar sözcük (`ve`) ya da başka bir ad sanılmasın.
const HOLE: &str = "tamamlanan_ad_";

fn type_hole() -> String {
    HOLE.replacen('t', "T", 1)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// İmlecin üstündeki sözcük.
fn word_at(text: &str, at: u32) -> Span {
    let at = at as usize;
    let start = text[..at].char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(at, |x| x.0);
    let end = text[at..].find(|c| !is_word(c)).map_or(text.len(), |i| at + i);
    Span { start: start as u32, end: end as u32 }
}

/// Yarım programın çözümlenebilir olabilecek biçimleri, en olasısı önce. İmleçteki sözcük `HOLE` olmuştur.
fn repairs(text: &str, w: Span) -> Vec<String> {
    let (before, after) = (&text[..w.start as usize], &text[w.end as usize..]);
    let line_end = after.find('\n').unwrap_or(after.len());
    let (rest, below) = after.split_at(line_end);
    // Açık ayraçlar, içten dışa.
    let (tokens, _) = crate::sozcuk::lex(&format!("{before}{HOLE}"));
    let mut closers: Vec<&str> = Vec::new();
    for t in &tokens {
        use crate::sozcuk::Tok::*;
        match &t.tok {
            LParen => closers.push(")"),
            LBracket => closers.push("]"),
            LBrace => closers.push("}"),
            StrBegin(_) => closers.push("}\""),
            RParen | RBracket | RBrace | StrEnd(_) => {
                closers.pop();
            }
            _ => {}
        }
    }
    let close: String = closers.iter().rev().copied().collect();
    let mut out = vec![format!("{before}{HOLE}{after}")];
    // `Çift<A, |>(…)`, `tablo<|, metin>(…)`: karşılaştırma değil tip argümanı; büyük harfle tanınır.
    let typed = before.rfind('<').is_some_and(|i| {
        before[..i].ends_with(is_word)
            && before[i + 1..].chars().all(|c| is_word(c) || ", ?<>".contains(c))
            && !before[i + 1..].starts_with(' ')
    });
    if typed {
        out.insert(0, format!("{before}{}{after}", type_hole()));
        out.insert(1, format!("{before}{}>(){}", type_hole(), &after[line_end..]));
    }
    for tail in ["", " ise", " iken", " içinde [0]", " => 0"] {
        for cut in [false, true] {
            // Satırın geri kalanı yarım bir ifade olabilir: önce onunla, sonra onsuz.
            let rest = if cut { "" } else { rest };
            for close in [close.as_str(), ""] {
                let s = format!("{before}{HOLE}{close}{rest}{tail}{below}");
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
    }
    // Kapanmamış bloklar: gövdenin sonu yazılmamış.
    let first = format!("{before}{HOLE}{close}");
    out.push(format!("{first}\nson{below}"));
    out.push(format!("{first} ise\nson{below}"));
    out.push(format!("{first}{}", "\nson".repeat(4)));
    out
}

/// İmleçteki yarım satırı onarıp denetler; `good` olan ilk sonuç.
fn repaired<R>(doc: &Doc, w: Span, good: impl Fn(&Analysis) -> Option<R>) -> Option<R> {
    let hole = Span { start: w.start, end: w.start + HOLE.len() as u32 };
    let mut tries = Vec::new();
    for t in repairs(&doc.text, w) {
        // Yorumda ya da metnin içindeysek önerilecek bir şey yok.
        let (tokens, errs) = crate::sozcuk::lex(&t);
        let hit = |x: &crate::sozcuk::Token| {
            x.span.start == hole.start && matches!(&x.tok, crate::sozcuk::Tok::Ident(n) if n.eq_ignore_ascii_case(HOLE))
        };
        if tokens.iter().any(hit) {
            let faults = errs.len() + crate::cozumleyici::parse(tokens).1.len();
            tries.push((faults, t));
        }
    }
    // Denetim çözümlemeden kat kat pahalıdır: yalnız en az söz dizimi hatalı biçimler denetlenir.
    tries.sort_by_key(|x| x.0);
    tries.iter().take(4).find_map(|(_, t)| good(&analyse(&doc.path, t, &doc.open, Some(hole.end))))
}

fn complete(doc: &Doc, at: u32) -> Json {
    let w = word_at(&doc.text, at);
    let before = &doc.text[..w.start as usize];
    let line = &before[before.rfind('\n').map_or(0, |i| i + 1)..];
    let list = |v: Vec<Json>| obj([("isIncomplete", false.into()), ("items", v.into())]);
    if let Some(rest) = line.trim_start().strip_prefix("kullan ") {
        let item = |label: &str| obj([("label", label.into()), ("kind", 9.into()), ("textEdit", edit(&doc.src, w, label))]);
        return list(match rest.trim() {
            "" => vec![item("standart")],
            "standart/" => crate::surucu::public_modules().map(item).collect(),
            _ => Vec::new(),
        });
    }
    // Sayının içinde (`1.5`) öneri olmaz.
    if doc.text[w.start as usize..].starts_with(|c: char| c.is_ascii_digit()) {
        return list(Vec::new());
    }
    let dot = before.ends_with('.') && !before.ends_with("..") && !before.ends_with("?.");
    let items = repaired(doc, w, |a| {
        let found = a.notes().found.as_ref()?;
        Some(found.iter().map(|c| completion(doc, a, c, w, dot)).collect::<Vec<_>>())
    });
    list(items.unwrap_or_default())
}

fn completion(doc: &Doc, a: &Analysis, c: &Candidate, w: Span, dot: bool) -> Json {
    let kind = match c.kind {
        Kind::Variable => 6,
        Kind::Constant => 21,
        Kind::Function => 3,
        Kind::Method => 2,
        Kind::Field => 5,
        Kind::Struct => 22,
        Kind::Enum => 13,
        Kind::Interface => 8,
        Kind::Variant => 20,
        Kind::Module => 9,
        Kind::Type => 25,
        Kind::Keyword => 14,
    };
    let mut detail = c.detail.clone();
    let mut about = String::new();
    match &c.to {
        Some(To::At(p)) => about = aciklama::comment(&a.source(p.0).text, p.1.start),
        Some(To::Native(recv, name)) => {
            if let Some((sig, text)) = aciklama::native(recv.as_deref(), name) {
                (detail, about) = (sig, text);
            }
        }
        _ => {}
    }
    let mut v = vec![
        ("label".to_string(), c.label.as_str().into()),
        ("kind".into(), kind.into()),
        // Anahtar sözcükler sonda.
        ("sortText".into(), format!("{}{}", if c.kind == Kind::Keyword { 2 } else { 1 }, c.label).into()),
        ("textEdit".into(), edit(&doc.src, w, &c.label)),
    ];
    if !detail.is_empty() {
        v.push(("detail".into(), detail.into()));
    }
    if !about.is_empty() {
        v.push(("documentation".into(), obj([("kind", "markdown".into()), ("value", about.into())])));
    }
    if c.chained && dot {
        let at = w.start - 1;
        v.push(("additionalTextEdits".into(), vec![edit(&doc.src, Span { start: at, end: at }, "?")].into()));
    }
    Json::Obj(v)
}

// ---- Bilgi ve imza ----

/// Hedefin başlığı ve açıklaması.
fn describe(a: &Analysis, to: &To, ty: Option<&str>) -> Option<(String, String)> {
    match to {
        To::At(p) => {
            let text = &a.source(p.0).text;
            let name = &text[p.1.start as usize..p.1.end as usize];
            let head = aciklama::header(text, p.1);
            let head = match (head, ty) {
                // Parametre de fonksiyonun satırındadır; başlığın kendi adı ilk ayraçtan önce gelir.
                (Some(h), t) if aciklama::is_definition(&h) && (t.is_none() || aciklama::names(text, p.1)) => h,
                (_, Some(t)) => format!("{name}: {t}"),
                (h, None) => h.unwrap_or_else(|| name.to_string()),
            };
            Some((head, aciklama::comment(text, p.1.start)))
        }
        To::Native(recv, name) => {
            let doc = aciklama::native(recv.as_deref(), name);
            let head = match (&doc, ty) {
                (Some((s, _)), _) => s.clone(),
                (None, Some(t)) => format!("{name}: {t}"),
                (None, None) => name.clone(),
            };
            Some((head, doc.map(|d| d.1).unwrap_or_default()))
        }
        To::Module(m) => {
            let m = &a.s.checker.modules[*m as usize];
            let about = m.source.map(|s| aciklama::leading(&a.source(s).text)).unwrap_or_default();
            Some((format!("kullan {}", m.name), about))
        }
    }
}

fn hover(doc: &Doc, at: u32) -> Json {
    let a = analyse(&doc.path, &doc.text, &doc.open, None);
    let Some((sp, to)) = a.symbol(at) else { return Json::Null };
    let ty = a.notes().types.get(&(a.main, sp.start)).map(|s| s.as_str());
    let Some((head, about)) = describe(&a, &to, ty) else { return Json::Null };
    let mut md = format!("```entobi\n{head}\n```");
    if !about.is_empty() {
        md.push_str(&format!("\n\n{about}"));
    }
    obj([("contents", obj([("kind", "markdown".into()), ("value", md.into())])), ("range", range(a.source(a.main), sp))])
}

fn signature(doc: &Doc, at: u32) -> Json {
    // İmleci saran çağrı: açık kalan son `(`, önündeki ad ve arada kalan virgüller.
    let (tokens, _) = crate::sozcuk::lex(&doc.text[..at as usize]);
    use crate::sozcuk::Tok::*;
    let mut stack: Vec<(usize, u32)> = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        match &t.tok {
            LParen | LBracket | LBrace | StrBegin(_) => stack.push((i, 0)),
            RParen | RBracket | RBrace | StrEnd(_) => {
                stack.pop();
            }
            Comma => {
                if let Some(x) = stack.last_mut() {
                    x.1 += 1;
                }
            }
            _ => {}
        }
    }
    let Some(&(i, nth)) = stack.last() else { return Json::Null };
    if i == 0 || !matches!(tokens[i].tok, LParen) {
        return Json::Null;
    }
    let Ident(name) = &tokens[i - 1].tok else { return Json::Null };
    // `fonksiyon f(` bir tanımdır.
    if i >= 2 && matches!(tokens[i - 2].tok, Kw(crate::sozcuk::Kw::Fonksiyon)) {
        return Json::Null;
    }
    let callee = tokens[i - 1].span;
    // Adıyla verilen argüman: `f(boy: |`.
    let named = tokens[i + 1..].windows(2).rev().find_map(|w| match (&w[0].tok, &w[1].tok) {
        (Ident(n), Colon) => Some(n.clone()),
        (Comma, _) => Some(String::new()),
        _ => None,
    });
    let look = |a: &Analysis| -> Option<Json> {
        let (_, to) = a.notes().uses.get(&(a.main, callee.start))?;
        let (label, about) = match to {
            To::At(p) => {
                let text = &a.source(p.0).text;
                let sig = aciklama::call_form(text, p.1).or_else(|| fields_of(a, *p, name))?;
                (sig, aciklama::comment(text, p.1.start))
            }
            To::Native(recv, n) => aciklama::native(recv.as_deref(), n).filter(|s| s.0.contains('('))?,
            To::Module(_) => return None,
        };
        let params = aciklama::params(&label);
        let active = match named.as_deref() {
            Some(n) if !n.is_empty() => params.iter().position(|p| p.split(':').next().unwrap_or("").trim() == n).map_or(nth, |i| i as u32),
            _ => nth,
        };
        let ps: Vec<Json> = params.iter().map(|p| obj([("label", p.as_str().into())])).collect();
        let sig = obj([
            ("label", label.into()),
            ("documentation", obj([("kind", "markdown".into()), ("value", about.into())])),
            ("parameters", ps.into()),
        ]);
        Some(obj([("signatures", vec![sig].into()), ("activeSignature", 0.into()), ("activeParameter", active.into())]))
    };
    look(&analyse(&doc.path, &doc.text, &doc.open, None))
        .or_else(|| repaired(doc, word_at(&doc.text, at), look))
        .or_else(|| {
            // `f()` ile dene: argümanlar bozuk olabilir.
            let upto = tokens[i].span.end as usize;
            let after = &doc.text[at as usize..];
            let t = format!("{}){}", &doc.text[..upto], &after[after.find('\n').unwrap_or(after.len())..]);
            look(&analyse(&doc.path, &t, &doc.open, None))
        })
        .unwrap_or(Json::Null)
}

/// Yapının kurucusu: `Nokta(x: tam, y: tam)`.
fn fields_of(a: &Analysis, p: Place, name: &str) -> Option<String> {
    let c = &a.s.checker;
    let st = c
        .structs
        .iter()
        .find(|s| s.name.split('<').next() == Some(name) && c.modules.get(s.module as usize).is_some_and(|m| m.source == Some(p.0)))?;
    let fs: Vec<String> = st.fields.iter().map(|(n, t)| format!("{n}: {}", c.tn(t))).collect();
    Some(format!("{name}({})", fs.join(", ")))
}

// ---- Gezinme ve ad değiştirme ----

fn definition(doc: &Doc, at: u32) -> Json {
    let a = analyse(&doc.path, &doc.text, &doc.open, None);
    let (file, src, sp) = match a.symbol(at) {
        Some((_, To::At(p))) => (a.file(p.0), a.source(p.0), p.1),
        Some((_, To::Module(m))) => match a.s.checker.modules[m as usize].source {
            Some(s) => (a.file(s), a.source(s), Span { start: 0, end: 0 }),
            None => return Json::Null,
        },
        _ => return Json::Null,
    };
    file.map_or(Json::Null, |f| obj([("uri", uri_of(&f).into()), ("range", range(src, sp))]))
}

/// Bir adın dosyalardaki yeri.
type Spot = (PathBuf, u32);

/// Bir dosya denetiminin projeyle ilgili notları, dosya yoluyla.
#[derive(Default)]
struct Uses {
    /// Yer → (uzunluk, tanımın yeri).
    at: BTreeMap<Spot, (u32, Spot)>,
    /// Standart kütüphanenin arayüzünü karşılayan yöntemler: adları orada yazılı.
    fixed: HashSet<Spot>,
    same: Vec<(Spot, Spot)>,
    texts: BTreeMap<PathBuf, Arc<Source>>,
}

impl Uses {
    fn add(&mut self, a: &Analysis) {
        let files: HashMap<u32, PathBuf> = (0..a.s.vm.prog.sources.len() as u32).filter_map(|i| Some((i, a.file(i)?))).collect();
        for (i, f) in &files {
            self.texts.insert(f.clone(), a.source(*i).clone());
        }
        let spot = |p: &Place| Some((files.get(&p.0)?.clone(), p.1.start));
        for ((s, from), (to, target)) in &a.notes().uses {
            if let (Some(f), To::At(p)) = (files.get(s), target)
                && let Some(t) = spot(p)
            {
                self.at.insert((f.clone(), *from), (to - from, t));
            }
        }
        for (x, y) in &a.notes().same {
            self.fixed.extend(spot(x).filter(|_| spot(y).is_none()));
        }
        self.same.extend(a.notes().same.iter().filter_map(|(x, y)| Some((spot(x)?, spot(y)?))));
    }

    /// Birlikte değişen tanımlar.
    fn group(&self, first: Spot) -> HashSet<Spot> {
        let mut g = HashSet::from([first]);
        loop {
            let n = g.len();
            for (a, b) in &self.same {
                if g.contains(a) || g.contains(b) {
                    g.extend([a.clone(), b.clone()]);
                }
            }
            if g.len() == n {
                return g;
            }
        }
    }

    fn of(&self, g: &HashSet<Spot>) -> Vec<(Spot, u32)> {
        self.at.iter().filter(|(_, (_, t))| g.contains(t)).map(|(at, (n, _))| (at.clone(), *n)).collect()
    }
}

/// Projenin `.ent` dosyaları (gizli klasörler ve derleme çıktısı dışında).
fn project_files(root: &Path) -> Vec<PathBuf> {
    let (mut out, mut dirs) = (Vec::new(), vec![(root.to_path_buf(), 0)]);
    while let Some((d, depth)) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let (p, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() && depth < 8 && !name.starts_with('.') && name != "target" && name != "node_modules" {
                dirs.push((p, depth + 1));
            } else if t.is_file() && name.ends_with(".ent") {
                out.push(p);
            }
        }
        if out.len() > 2000 {
            break;
        }
    }
    out.sort();
    out
}

/// Adı kullanabilecek öteki dosyalar: adı geçiren ve tanımın dosyasını `kullan`an.
fn other_files(doc: &Doc, name: &str) -> Vec<(PathBuf, String)> {
    let root = find_root(doc.path.parent().unwrap_or(Path::new(".")));
    project_files(&root)
        .into_iter()
        .map(|p| real(&p))
        .filter(|p| *p != doc.path)
        .filter_map(|p| {
            let t = doc.open.get(&p).cloned().or_else(|| std::fs::read_to_string(&p).ok())?;
            (t.contains(name) && t.contains("kullan \"")).then_some((p, t))
        })
        .collect()
}

fn is_local(a: &Analysis, p: Place) -> bool {
    !a.notes().is_member_or_item(p)
}

fn references(doc: &Doc, at: u32, with_def: bool) -> Json {
    let a = analyse(&doc.path, &doc.text, &doc.open, None);
    let Some((sp, To::At(p))) = a.symbol(at) else { return Json::Null };
    let Some(f) = a.file(p.0) else { return Json::Null };
    let mut u = Uses::default();
    u.add(&a);
    if !is_local(&a, p) {
        for (path, text) in other_files(doc, &a.source(a.main).text[sp.start as usize..sp.end as usize]) {
            u.add(&analyse(&path, &text, &doc.open, None));
        }
    }
    let g = u.group((f, p.1.start));
    let spots = u.of(&g).into_iter().filter(|(s, _)| with_def || !g.contains(s));
    let locs =
        spots.map(|((f, from), n)| obj([("uri", uri_of(&f).into()), ("range", range(&u.texts[&f], Span { start: from, end: from + n }))]));
    locs.collect::<Vec<_>>().into()
}

/// Adı değiştirilebilen ad ve tanımı.
fn renamable(a: &Analysis, at: u32) -> Result<(Span, Place), String> {
    match a.symbol(at) {
        None => Err("burada adı değiştirilecek bir ad yok".into()),
        Some((_, To::Native(..))) => Err("bu ad Entobi'nin kendisinin; değiştirilemez".into()),
        Some((_, To::Module(_))) => Err("modülün adı dosyasının adıdır; `olarak` ile başka ad verebilirsiniz".into()),
        Some((sp, To::At(p))) => match a.file(p.0) {
            Some(_) => Ok((sp, p)),
            None => Err("bu ad standart kütüphanenin; değiştirilemez".into()),
        },
    }
}

fn rename(doc: &Doc, at: u32, new: &str) -> Result<Json, String> {
    let new = crate::turkce::normalize(new.trim()).into_owned();
    if !is_ident(&new) || new == "_" || new == "öz" {
        return Err(format!("'{new}' bir ad olamaz: ad harf ya da '_' ile başlar, harf, rakam ve '_' içerir, anahtar sözcük değildir"));
    }
    let broken = |a: &Analysis| {
        let e = a.found.iter().find(|(_, d)| d.severity == Severity::Error);
        e.map_or("denetlenemedi".to_string(), |(s, d)| format!("{}:{}: {}", s.name, s.line_col(d.span.start).0, d.message))
    };
    let a = analyse(&doc.path, &doc.text, &doc.open, None);
    if !a.ok {
        return Err(format!("programda hata varken ad değiştirilemez, kullanımların hepsi bilinemez — {}", broken(&a)));
    }
    let (sp, p) = renamable(&a, at)?;
    let old = a.source(a.main).text[sp.start as usize..sp.end as usize].to_string();
    // Önceki notlar, dosya dosya: sonrakiyle karşılaştırılacak.
    let mut files = vec![(doc.path.clone(), doc.text.clone())];
    // Kapsam bitince çağrılan yöntem adından tanınır.
    if old == "kapanırken" || new == "kapanırken" {
        return Err("'kapanırken' yönteminin adı dilin kendisinindir; değiştirilemez".into());
    }
    let mut each = vec![Uses::default()];
    each[0].add(&a);
    let def = (a.file(p.0).unwrap(), p.1.start);
    if !is_local(&a, p) {
        for (path, text) in other_files(doc, &old) {
            let b = analyse(&path, &text, &doc.open, None);
            let mut u = Uses::default();
            u.add(&b);
            if !u.texts.contains_key(&def.0) {
                continue;
            }
            if !b.ok {
                return Err(format!("bu adı kullanabilecek bir dosyada hata var, önce onu düzeltin — {}", broken(&b)));
            }
            files.push((path, text));
            each.push(u);
        }
    }
    let mut all = Uses::default();
    for u in &each {
        all.at.extend(u.at.iter().map(|(k, v)| (k.clone(), v.clone())));
        all.same.extend(u.same.iter().cloned());
        all.fixed.extend(u.fixed.iter().cloned());
        all.texts.extend(u.texts.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    let g = all.group(def);
    if !g.is_disjoint(&all.fixed) {
        return Err(format!("'{old}' yönteminin adını standart kütüphanenin arayüzü istiyor; değiştirilemez"));
    }
    let mut edits: BTreeMap<PathBuf, Vec<(u32, u32)>> = BTreeMap::new();
    for ((f, from), n) in all.of(&g) {
        // Kısa yazımda ad kaynakta başka görünebilir; o zaman ne yapılacağı bilinmez.
        if all.texts[&f].text.get(from as usize..(from + n) as usize) != Some(old.as_str()) {
            return Err(format!("'{old}' bir yerde başka biçimde yazılmış; ad değiştirilemedi"));
        }
        edits.entry(f).or_default().push((from, n));
    }
    // Değişmiş metinleri denetle: derlenmeli ve her ad eskisiyle aynı tanımı göstermeli (ad çakışması anlamı sessizce değiştirebilir).
    let mut open = doc.open.clone();
    for (f, v) in &edits {
        let src = &all.texts[f].text;
        // Metin birleşik harfe çevrilmişse düzenleyicideki yerler tutmaz.
        let disk = doc.open.get(f).cloned().or_else(|| std::fs::read_to_string(f).ok());
        if disk.as_deref() != Some(src.as_str()) {
            return Err(format!("{} ayrık yazılmış harfler içeriyor; önce dosyayı biçimleyin", f.display()));
        }
        let mut t = String::new();
        let mut upto = 0;
        for (from, n) in v {
            t.push_str(&src[upto..*from as usize]);
            t.push_str(&new);
            upto = (from + n) as usize;
        }
        t.push_str(&src[upto..]);
        open.insert(f.clone(), t);
    }
    let moved = |s: &Spot| -> Spot {
        let before = edits.get(&s.0).map_or(0, |v| v.iter().take_while(|(from, _)| *from < s.1).count());
        (s.0.clone(), (s.1 as i64 + before as i64 * (new.len() as i64 - old.len() as i64)) as u32)
    };
    for ((path, text), was) in files.iter().zip(&each) {
        let text = open.get(path).unwrap_or(text).clone();
        let b = analyse(path, &text, &open, None);
        if !b.ok {
            return Err(format!("'{new}' adıyla program derlenmiyor — {}", broken(&b)));
        }
        let mut now = Uses::default();
        now.add(&b);
        let want: BTreeMap<Spot, Spot> = was.at.iter().map(|(k, v)| (moved(k), moved(&v.1))).collect();
        let got: BTreeMap<Spot, Spot> = now.at.into_iter().map(|(k, v)| (k, v.1)).collect();
        if want != got {
            return Err(format!("'{new}' adı başka bir adla çakışıyor; programın anlamı değişirdi"));
        }
    }
    let changes = edits.iter().map(|(f, v)| {
        let src = &all.texts[f];
        let es: Vec<Json> = v.iter().map(|(from, n)| edit(src, Span { start: *from, end: from + n }, &new)).collect();
        (uri_of(f), es.into())
    });
    Ok(obj([("changes", Json::Obj(changes.collect()))]))
}

// ---- Tanımların listesi ----

fn symbols(doc: &Doc) -> Json {
    let text = crate::turkce::normalize(&doc.text).into_owned();
    let src = Source::new("", text);
    let (tokens, _) = crate::sozcuk::lex(&src.text);
    let (prog, _) = crate::cozumleyici::parse(tokens);
    let item = |n: &Name, whole: Span, kind: u32, children: Vec<Json>| {
        // Seçilecek aralık bütünün içinde olmalı.
        let whole = Span { start: whole.start.min(n.span.start), end: whole.end.max(n.span.end) };
        obj([
            ("name", n.text.as_str().into()),
            ("kind", kind.into()),
            ("range", range(&src, whole)),
            ("selectionRange", range(&src, n.span)),
            ("children", children.into()),
        ])
    };
    let one = |n: &Name, kind: u32| item(n, n.span, kind, Vec::new());
    let methods = |v: &[FnDecl]| v.iter().map(|m| item(&m.name, m.span, 6, Vec::new())).collect::<Vec<_>>();
    let mut out = Vec::new();
    for s in &prog {
        out.push(match s {
            Stmt::Fn(d) => item(&d.name, d.span, 12, Vec::new()),
            Stmt::Struct(d) => {
                let kids = d.fields.iter().map(|f| one(&f.name, 8)).chain(methods(&d.methods)).collect();
                item(&d.name, d.span, 23, kids)
            }
            Stmt::Enum(d) => {
                let kids = d.variants.iter().map(|v| one(&v.name, 22)).chain(methods(&d.methods)).collect();
                item(&d.name, d.span, 10, kids)
            }
            Stmt::Interface(d) => item(&d.name, d.span, 11, d.methods.iter().map(|m| one(&m.name, 6)).collect()),
            Stmt::Let { name, constant, .. } => one(name, if *constant { 14 } else { 13 }),
            _ => continue,
        });
    }
    out.into()
}
