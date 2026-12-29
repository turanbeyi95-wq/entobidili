//! `oku("Adınız: ")`: soru `oku`ya yazılmış. Öteki dillerden gelenin ve ilk programını yazanın en doğal yazımıdır; ileti, yazanın kendi
//! satırının doğrusunu gösterir, `entobi düzelt` de onu yazar.

use std::sync::Arc;

use crate::agac::*;
use crate::denetci::Checker;
use crate::hata::{Diagnostic, Source, Span};

/// Denetlenen dosyanın metni ve o an denetlenen deyim.
#[derive(Clone)]
pub struct Unit {
    id: u32,
    src: Arc<Source>,
    stmt: Option<Span>,
    /// Ad verilen yanıtlar.
    named: u32,
}

impl Unit {
    pub fn new(id: u32, src: Arc<Source>) -> Unit {
        Unit { id, src, stmt: None, named: 0 }
    }
}

/// Sorunun ayrı yazılmışı: imleç soruya yapışmasın diye sonuna boşluk konur.
fn spaced(q: &str) -> String {
    let body = q.strip_suffix('"').filter(|b| !b.is_empty() && !b.ends_with([' ', '"', '\n']) && !b.ends_with("\\n"));
    body.map_or_else(|| q.to_string(), |b| format!("{b} \""))
}

impl Checker {
    /// Denetlenen deyimi değiştirir, öncekini verir.
    pub(crate) fn enter_stmt(&mut self, s: Option<Span>) -> Option<Span> {
        self.unit.as_mut().and_then(|u| std::mem::replace(&mut u.stmt, s))
    }
    /// Verilen aralıktaki kaynak kodunu alır.
    pub(crate) fn source_slice(&self, span: Span) -> Option<String> {
        let u = self.unit.as_ref().filter(|u| u.id == self.source)?;
        u.src.text.get(span.start as usize..span.end as usize).map(str::to_owned)
    }

    /// `d`: fazla argüman iletisi; `sp`: `oku(…)` çağrısı.
    pub(crate) fn question(&mut self, d: Diagnostic, args: &[Arg], sp: Span) -> Diagnostic {
        const PLAIN: &str = "soruyu ondan önce yazın:\nyazBitişik(\"Adınız: \")\nsabit cevap = oku()";
        let source = self.source;
        let (Some(u), [a]) = (self.unit.as_mut().filter(|u| u.id == source), args) else { return d.suggest(PLAIN) };
        if !matches!(a.value.kind, ExprKind::Str(_) | ExprKind::Interp(_)) {
            return d.suggest(PLAIN);
        }
        let text = &u.src.text;
        let part = |a: u32, b: u32| text.get(a as usize..b as usize).unwrap_or("");
        let ask = format!("yazBitişik({})", spaced(part(a.value.span.start, a.value.span.end)));
        let bare = u.stmt == Some(sp);
        let name = (1..).map(|i| if i == 1 { "cevap".to_string() } else { format!("cevap{i}") }).filter(|n| !text.contains(n.as_str()));
        let read = format!("sabit {} = oku()", name.clone().next().unwrap_or_default());
        // Soru deyimin önüne taşınabiliyorsa (kendi satırında başlar, `oku`dan önce çalışan ya da onu koşula bağlayan bir şey yok).
        if let Some(st) = u.stmt {
            let line = text[..st.start as usize].rfind('\n').map_or(0, |i| i as u32 + 1);
            let (indent, before) = (part(line, st.start).trim_start_matches('\u{feff}'), part(st.start, sp.start));
            let before = before.strip_prefix("eğer ").unwrap_or(before);
            if indent.trim().is_empty() && ![")", "=>", "??", "\n", "eğer ", " ve ", " veya "].iter().any(|x| before.contains(x)) {
                if bare {
                    let i = u.named as usize;
                    u.named += 1;
                    let read = format!("sabit {} = oku()", name.skip(i).next().unwrap_or_default());
                    return d
                        .suggest(format!("soruyu ondan önce yazın, yanıta ad verin:\n{ask}\n{read}"))
                        .fix(sp, format!("{ask}\n{indent}{read}"));
                }
                let end = text[sp.end as usize..].find('\n').map_or(text.len(), |i| sp.end as usize + i) as u32;
                let line = format!("{}oku(){}", part(st.start, sp.start), part(sp.end, end).trim_end());
                return d
                    .suggest(format!("soruyu ondan önce yazın:\n{ask}\n{line}"))
                    .fix(Span { start: st.start, end: st.start }, format!("{ask}\n{indent}"))
                    .fix(sp, "oku()");
            }
        }
        d.suggest(format!("soruyu ondan önce yazın:\n{ask}\n{read}"))
    }
}
