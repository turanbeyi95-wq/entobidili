//! `'a'`: harfin kodu (öneri 042). Yazılı sayı gibi konduğu yere uyar; sayı beklenmeyen yerde T137'dir.
//!
//! Denetçi `'a'`yı yazılı `tam` olarak kurar ve konumunu `chars`a yazar. Değer bir tam sayı tipine konunca ya da tam sayıyla
//! işleme girince kayıt silinir; dosyanın sonunda kalan her kayıt (`yaz('a')`, `değişken c = 'a'`) hatadır.

use crate::denetci::Checker;
use crate::hata::{Diagnostic, Span};
use crate::tip::*;

impl Checker {
    fn char_key(&self, sp: Span) -> (u32, u32, u32) {
        (self.source, sp.start, sp.end)
    }

    pub(crate) fn char_code(&mut self, c: char, sp: Span) -> E {
        self.chars.insert(self.char_key(sp), c);
        Self::mk(EK::Int(c as i64), Ty::Int, sp)
    }

    /// İfadenin yapraklarındaki, yeri henüz belli olmayan harfler.
    fn chars_in(&self, e: &E, out: &mut Vec<(Span, char)>) {
        match &e.kind {
            EK::Int(_) => out.extend(self.chars.get(&self.char_key(e.span)).map(|c| (e.span, *c))),
            EK::Unary(_, x) => self.chars_in(x, out),
            EK::Bin(_, a, b) => {
                self.chars_in(a, out);
                self.chars_in(b, out);
            }
            _ => {}
        }
    }

    fn found(&self, e: &E) -> Vec<(Span, char)> {
        let mut v = Vec::new();
        if !self.chars.is_empty() && e.ty.is_integer() {
            self.chars_in(e, &mut v);
        }
        v
    }

    /// Tipini söyleyen başka parçası olmayan harf: tip çıkarımına katılmaz.
    pub(crate) fn only_char(&self, e: &E) -> bool {
        !self.found(e).is_empty()
    }

    fn not_text(c: char, sp: Span) -> Diagnostic {
        let text = match c {
            '"' | '\\' | '{' | '}' => format!("\\{c}"),
            c => c.escape_debug().to_string().replace("\\'", "'"),
        };
        Diagnostic::error("T137", format!("tek tırnak metin değil, harfin sayısıdır ({}); burada sayı beklenmiyor", c as u32), sp)
            .note("sayı isteniyorsa tipi yazılır: değişken k: tam = 'a'")
            .suggest(format!("metin için çift tırnak: \"{text}\""))
            .fix(sp, format!("\"{text}\""))
    }

    /// `e`, `to` tipindeki yere konuyor.
    pub(crate) fn char_placed(&mut self, e: E, to: &Ty) -> E {
        let to = if let Ty::Optional(t) = to { t } else { to };
        let v = self.found(&e);
        if v.is_empty() || to.is_unknown() {
            return e;
        }
        for (sp, _) in &v {
            self.chars.remove(&self.char_key(*sp));
        }
        if !to.is_integer() {
            let (sp, c) = v[0];
            self.err(Self::not_text(c, sp));
            return Self::mk(EK::Nil, Ty::Unknown, e.span);
        }
        if *to == Ty::Num(Num::U8)
            && let Some((sp, c)) = v.iter().find(|(_, c)| !c.is_ascii())
        {
            let mut b = [0; 4];
            let bytes: Vec<String> = c.encode_utf8(&mut b).bytes().map(|b| format!("{b:#x}")).collect();
            self.err(
                Diagnostic::error("T137", format!("'{c}' tek bayt değildir: UTF-8'de {} bayt tutar", bytes.len()), *sp)
                    .note(format!("baytları: {}", bytes.join(" ")))
                    .suggest("harflerle çalışmak için metni harfler() ile gezin ya da baytları sırayla karşılaştırın"),
            );
            return Self::mk(EK::Nil, Ty::Unknown, e.span);
        }
        e
    }

    /// İki işlenenli işlem: harf, öteki yanın sayı olmasıyla sayı olur. İki yan da harfse karar dışarıya kalır.
    pub(crate) fn char_operands(&mut self, l: E, r: E) -> (E, E) {
        if self.chars.is_empty() {
            return (l, r);
        }
        match (self.found(&l).is_empty(), self.found(&r).is_empty()) {
            (false, true) => {
                let t = r.ty.clone();
                (self.char_placed(l, &t), r)
            }
            (true, false) => {
                let t = l.ty.clone();
                (l, self.char_placed(r, &t))
            }
            _ => (l, r),
        }
    }

    pub(crate) fn chars_left(&mut self) {
        for ((source, start, end), c) in std::mem::take(&mut self.chars) {
            let mut d = Self::not_text(c, Span { start, end });
            d.source = Some(source);
            self.err(d);
        }
    }
}
