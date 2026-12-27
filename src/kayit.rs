//! Yapıyı veriye çevirme (öneri 022): `uygula Kaydedilebilir`.
//!
//! `standart/iç/kayıt`taki iki genel fonksiyonun (`kayda`, `kayıttan`) gövdesi her tip için burada, Entobi metni olarak
//! yazılır; ardından her fonksiyon gibi denetlenir ve derlenir. Üretilen gövde yalnız iki ayrıcalık taşır (`Checker::synth`):
//! tip parametresinin adıyla değer kurabilir (`T(…)`, `T.Durum(…)`) ve gizli alanları görür.
//! Biçimi (JSON, ikili kayıt) `Y` ve `O` yapılarının yöntemleri belirler; bu dosya onları bilmez.

use std::collections::HashSet;
use std::fmt::Write;

use crate::agac::{Arg, EnumDecl, ExprKind, FnDecl, Name, Stmt, StructDecl};
use crate::denetci::{Checker, Item};
use crate::hata::{Diagnostic, Span};
use crate::tip::{E, EK, Num, Ty, field_named};

pub(crate) const MARK: &str = "Kaydedilebilir";
const MODULE: &str = "iç/kayıt";

/// Üretilen gövdede tiplerin adları: alan tipleri `A0`, `A1`…
struct Text {
    out: String,
    depth: usize,
    env: Vec<(String, Ty)>,
}

/// Metni Entobi metninin içine yazılacak biçime çevirir.
fn escaped(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\n' => r.push_str("\\n"),
            '\r' => r.push_str("\\r"),
            '\t' => r.push_str("\\t"),
            '"' | '\\' | '{' | '}' => r.extend(['\\', c]),
            _ => r.push(c),
        }
    }
    r
}

impl Text {
    fn line(&mut self, s: &str) {
        let _ = writeln!(self.out, "{}{s}", "    ".repeat(self.depth));
    }

    fn open(&mut self, s: &str) {
        self.line(s);
        self.depth += 1;
    }

    fn close(&mut self) {
        self.depth -= 1;
        self.line("son");
    }

    fn name(&mut self, t: &Ty) -> String {
        if let Some((n, _)) = self.env.iter().find(|(_, x)| x == t) {
            return n.clone();
        }
        let n = format!("A{}", self.env.len());
        self.env.push((n.clone(), t.clone()));
        n
    }

    /// `x`i yazan deyim; tekil tiplerde doğrudan biçimin yöntemi çağrılır.
    fn write(&mut self, t: &Ty, x: &str) {
        let s = match t {
            Ty::Int => format!("y.yazTam({x})"),
            Ty::Num(Num::U64) => format!("y.yazDoğal({x})"),
            Ty::Num(_) => format!("y.yazTam({x}.tam())"),
            Ty::Float => format!("y.yazOndalık({x})"),
            Ty::Bool => format!("y.yazMantık({x})"),
            Ty::Str => format!("y.yazMetin({x})"),
            _ => format!("kayda<{}, Y>({x}, değiştir y)", self.name(t)),
        };
        self.line(&s);
    }

    /// Okuyan çağrı ve sonucunu tipe çeviren ek (`{}` yerine değer).
    fn read(&mut self, t: &Ty) -> (String, String) {
        let same = |s: &str| (s.to_string(), "{}".to_string());
        match t {
            Ty::Int => same(&format!("o.okuTam({}, {})", i64::MIN, i64::MAX)),
            Ty::Num(Num::U64) => same("o.okuDoğal()"),
            Ty::Num(n) => {
                let (lo, hi) = n.range();
                (format!("o.okuTam({lo}, {hi})"), format!("{{}}.{}()", n.name()))
            }
            Ty::Float => same("o.okuOndalık()"),
            Ty::Bool => same("o.okuMantık()"),
            Ty::Str => same("o.okuMetin()"),
            _ => same(&format!("kayıttan<{}, O>(değiştir o)", self.name(t))),
        }
    }

    /// Dizinin ve haritanın öğesi okunur, `put` içindeki `{}` yerine değer konur. Hataya eklenen `step` yalnız hatada hesaplanır.
    fn read_into(&mut self, t: &Ty, step: &str, put: &str) {
        let (call, conv) = self.read(t);
        self.line(&format!("sabit s = {call} yakala h => fırlat h.yolda({step})"));
        self.line(&put.replace("{}", &conv.replace("{}", "s")));
    }

    /// Adlı alanlar tek geçişte, hangi sırada gelirse gelsin; bilinmeyen alan atlanır. Sonuç `a0`, `a1`… adlarındadır.
    /// `outer`: verideki adlar (metin içine yazılacak biçimde); `defaults`: varsayılanı olan alanlar; `case`: çeşitte durumun verideki adı.
    fn read_fields(&mut self, fields: &[(String, Ty)], outer: &[String], defaults: &[bool], case: Option<&str>) -> Vec<String> {
        let at = |f: &str| case.map_or(format!("\"{f}\""), |c| format!("\"{c}.{f}\""));
        let wrap = case.map_or(String::new(), |c| format!(".yolda(\"{c}\")"));
        // Durumun kendi alanlarındaki hata durum adını da söyler; içteki alanınki `at` ile eklenir.
        let ask = |call: &str| case.map_or(format!("dene {call}"), |c| format!("{call} yakala h => fırlat h.yolda(\"{c}\")"));
        self.line(&ask("o.nesneAç()"));
        // Bir alanın iki kez geldiği, `T?` olmayanda değerin doluluğundan bellidir.
        let seen = |i: usize, t: &Ty| if matches!(t, Ty::Optional(_)) { format!("v{i}") } else { format!("a{i} != yok") };
        for (i, (_, t)) in fields.iter().enumerate() {
            let n = self.name(t);
            let opt = matches!(t, Ty::Optional(_));
            self.line(&format!("değişken a{i}: {n}{} = yok", if opt { "" } else { "?" }));
            if opt {
                self.line(&format!("değişken v{i} = yanlış"));
            }
        }
        self.open("döngü");
        self.line(&format!("sabit ad = {}", ask("o.sıradakiAlan()")));
        self.open("eğer ad == yok ise");
        self.line("dur");
        self.close();
        for (i, (_, t)) in fields.iter().enumerate() {
            let f = &outer[i];
            self.open(&format!("eğer ad == \"{f}\" ise"));
            self.open(&format!("eğer {} ise", seen(i, t)));
            self.line(&format!("fırlat yinelenen(\"{f}\"){wrap}"));
            self.close();
            if matches!(t, Ty::Optional(_)) {
                self.line(&format!("v{i} = doğru"));
            }
            self.line(&format!("a{i} = dene alan<{}, O>(değiştir o, {})", self.env_name(t), at(f)));
            self.line("devam");
            self.close();
        }
        self.line(&ask("o.atla()"));
        self.close();
        let mut out = Vec::new();
        for (i, (f, t)) in fields.iter().enumerate() {
            if defaults[i] {
                // `yok` yazılmışsa varsayılan değil `yok`tur.
                out.push(format!("eğer {} ise a{i} yoksa _varsayılan(\"{f}\") son", seen(i, t)));
            } else {
                if !matches!(t, Ty::Optional(_)) {
                    self.open(&format!("eğer a{i} == yok ise"));
                    self.line(&format!("fırlat eksik(\"{}\"){wrap}", outer[i]));
                    self.close();
                }
                out.push(format!("a{i}"));
            }
        }
        out
    }

    fn env_name(&self, t: &Ty) -> String {
        self.env.iter().find(|(_, x)| x == t).unwrap().0.clone()
    }

    fn list(&mut self, x: &Ty, len: u32) {
        let n = self.name(x);
        self.line(&format!("değişken r: dizi<{n}> = []"));
        self.line("dene o.diziAç()");
        self.open("döngü (dene o.sıradakiÖğe()) iken");
        self.read_into(x, "\"[{r.uzunluk()}]\"", "r.ekle({})");
        self.close();
        if len == 0 {
            self.line("döndür r");
            return;
        }
        self.open(&format!("eğer r.uzunluk() != {len} ise"));
        self.line(&format!("fırlat KayıtHatası(\"\", \"{len} öğeli dizi bekleniyordu, {{r.uzunluk()}} öğe bulundu\")"));
        self.close();
        self.line(&format!("değişken q: T = [r[0]; {len}]"));
        self.open(&format!("her i 0..{len} içinde"));
        self.line("q[i] = r[i]");
        self.close();
        self.line("döndür q");
    }

    fn map(&mut self, k: &Ty, v: &Ty) {
        let (next, conv) = match k {
            Ty::Str => ("o.sıradakiMetin()".to_string(), "k".to_string()),
            Ty::Bool => ("o.sıradakiMantık()".to_string(), "k".to_string()),
            Ty::Num(Num::U64) => ("o.sıradakiDoğal()".to_string(), "k".to_string()),
            Ty::Num(n) => {
                let (lo, hi) = n.range();
                (format!("o.sıradakiTam({lo}, {hi})"), format!("k.{}()", n.name()))
            }
            _ => (format!("o.sıradakiTam({}, {})", i64::MIN, i64::MAX), "k".to_string()),
        };
        self.line("değişken r: T = [:]");
        self.line("dene o.haritaAç()");
        self.open("döngü");
        self.line(&format!("sabit k = dene {next}"));
        self.open("eğer k == yok ise");
        self.line("döndür r");
        self.close();
        self.line(&format!("sabit a = {conv}"));
        self.open("eğer r.içerir(a) ise");
        self.line("fırlat yinelenenAnahtar(\"{k}\")");
        self.close();
        self.read_into(v, "\"[{k}]\"", "r[a] = {}");
        self.close();
    }
}

impl Checker {
    /// `standart/iç/kayıt`taki `kayda` ya da `kayıttan` mı?
    fn save_template(&self, g: u32) -> Option<bool> {
        let d = &self.generics[g as usize];
        let m = self.module_of_source(d.source);
        match d.name() {
            "kayda" | "kayıttan" if self.modules.get(m as usize).is_some_and(|m| m.name.ends_with(MODULE)) => Some(d.name() == "kayda"),
            _ => None,
        }
    }

    /// Kayıt fonksiyonunun bu tip için gövdesi; olağan genel fonksiyonda ve şablonun tanım denetiminde `None`.
    pub(crate) fn save_body(&mut self, g: u32, d: &FnDecl, env: &[(String, Ty)]) -> Option<(FnDecl, Vec<(String, Ty)>)> {
        let writes = self.save_template(g)?;
        let t = env.iter().find(|(n, _)| n == "T").unwrap().1.clone();
        if self.param_of(&t).is_some() {
            return None;
        }
        if let Ty::Struct(id) = t {
            self.ensure_struct_defaults(id, d.name.span);
        }
        let mut x = Text { out: String::new(), depth: 1, env: env.to_vec() };
        x.out.push_str("fonksiyon f()\n");
        if writes {
            self.write_text(&t, &mut x)
        } else {
            self.read_text(&t, &mut x)
        }
        x.out.push_str("son\n");
        if std::env::var_os("ENTOBI_KAYIT").is_some() {
            eprintln!("// {}\n{}", self.tn(&t), x.out);
        }
        // Konumlar şablonun adını gösterir: hata izinde kaynakta olmayan bir satır görünmesin.
        let (mut tokens, errs) = crate::sozcuk::lex(&x.out);
        tokens.iter_mut().for_each(|t| t.span = d.name.span);
        let (mut prog, more) = crate::cozumleyici::parse(tokens);
        let Some(Stmt::Fn(f)) = prog.pop() else { panic!("iç hata: kayıt kodu çözümlenemedi: {errs:?} {more:?}\n{}", x.out) };
        assert!(errs.is_empty() && more.is_empty(), "iç hata: kayıt kodu: {errs:?} {more:?}\n{}", x.out);
        Some((FnDecl { body: f.body, ..d.clone() }, x.env))
    }

    /// `standart/zaman`ın `Tarih`i: alan alan değil, tek metin olarak saklanır.
    fn is_date(&self, id: u32) -> bool {
        let s = &self.structs[id as usize];
        s.name == "Tarih" && self.modules.get(s.module as usize).is_some_and(|m| m.name == "standart/zaman")
    }

    fn write_text(&self, t: &Ty, x: &mut Text) {
        match t {
            Ty::Struct(id) if self.is_date(*id) => x.line("y.yazTarih(tarihMetni(x))"),
            Ty::Optional(u) => {
                x.open("eğer x == yok ise");
                x.line("y.yazYok()");
                x.line("döndür");
                x.close();
                x.write(u, "x");
            }
            Ty::Money => x.line("y.yazPara(_paraYazı(x))"),
            Ty::Array(u, 0) if **u == Ty::Num(Num::U8) => x.line("y.yazBaytlar(x)"),
            Ty::Array(u, _) => {
                x.line("y.diziAç(x.uzunluk())");
                x.open("her a x içinde");
                x.line("y.yeniÖğe()");
                x.write(u, "a");
                x.close();
                x.line("y.diziKapat()");
            }
            Ty::Map(k, v) => {
                x.line("y.haritaAç(x.uzunluk())");
                x.open("her k, a x içinde");
                x.line(match **k {
                    Ty::Str => "y.anahtarMetin(k)",
                    Ty::Bool => "y.anahtarMantık(k)",
                    Ty::Num(Num::U64) => "y.anahtarDoğal(k)",
                    Ty::Int => "y.anahtarTam(k)",
                    _ => "y.anahtarTam(k.tam())",
                });
                x.write(v, "a");
                x.close();
                x.line("y.haritaKapat()");
            }
            Ty::Struct(id) => {
                let fields: Vec<_> = self.structs[*id as usize].fields.iter().filter(|f| field_named(&f.0)).collect();
                x.line(&format!("y.nesneAç({})", fields.len()));
                for (n, t) in fields {
                    x.line(&format!("y.yazAlan(\"{}\")", self.outer_text(false, *id, "", n)));
                    x.write(t, &format!("x.{n}"));
                }
                x.line("y.nesneKapat()");
            }
            Ty::Enum(id) => {
                x.open("eşle x");
                for v in &self.enums[*id as usize].variants {
                    let case = self.outer_text(true, *id, &v.name, "");
                    if v.fields.is_empty() {
                        x.line(&format!("{} => y.yazDurum(\"{case}\")", v.name));
                        continue;
                    }
                    let names: Vec<String> = (0..v.fields.len()).map(|i| format!("b{i}")).collect();
                    x.open(&format!("{}({}) =>", v.name, names.join(", ")));
                    x.line(&format!("y.durumAç(\"{case}\", {})", v.fields.len()));
                    for ((n, t), b) in v.fields.iter().zip(&names) {
                        x.line(&format!("y.yazAlan(\"{}\")", self.outer_text(true, *id, &v.name, n)));
                        x.write(t, b);
                    }
                    x.line("y.durumKapat()");
                    x.depth -= 1;
                }
                x.close();
            }
            _ => x.write(t, "x"),
        }
    }

    fn read_text(&self, t: &Ty, x: &mut Text) {
        match t {
            Ty::Struct(id) if self.is_date(*id) => x.line("döndür dene metinTarihi(dene o.okuMetin())"),
            Ty::Optional(u) => {
                x.open("eğer dene o.yokMu() ise");
                x.line("döndür yok");
                x.close();
                let (call, conv) = x.read(u);
                x.line(&format!("sabit s = dene {call}"));
                x.line(&format!("döndür {}", conv.replace("{}", "s")));
            }
            Ty::Array(u, 0) if **u == Ty::Num(Num::U8) => x.line("döndür dene o.okuBaytlar()"),
            Ty::Array(u, n) => x.list(u, *n),
            Ty::Map(k, v) => x.map(k, v),
            Ty::Struct(id) => {
                let s = &self.structs[*id as usize];
                let named = |i: &usize| field_named(&s.fields[*i].0);
                let at: Vec<usize> = (0..s.fields.len()).filter(named).collect();
                let fields: Vec<(String, Ty)> = at.iter().map(|i| s.fields[*i].clone()).collect();
                let defaults: Vec<bool> = at.iter().map(|i| s.defaults.get(*i).is_some_and(|d| d.is_some())).collect();
                let outer: Vec<String> = fields.iter().map(|(n, _)| self.outer_text(false, *id, "", n)).collect();
                let vals = x.read_fields(&fields, &outer, &defaults, None);
                x.line(&format!("döndür T({})", vals.join(", ")));
            }
            Ty::Enum(id) => {
                let vs = &self.enums[*id as usize].variants;
                x.line("sabit durum = dene o.durumAç()");
                x.open("eşle durum");
                for v in vs {
                    let case = self.outer_text(true, *id, &v.name, "");
                    x.open(&format!("\"{case}\" =>"));
                    x.line(&format!("dene o.durumAlanı({}, \"{case}\")", if v.fields.is_empty() { "yanlış" } else { "doğru" }));
                    if v.fields.is_empty() {
                        x.line(&format!("döndür T.{}", v.name));
                    } else {
                        let outer: Vec<String> = v.fields.iter().map(|(n, _)| self.outer_text(true, *id, &v.name, n)).collect();
                        let vals = x.read_fields(&v.fields, &outer, &vec![false; v.fields.len()], Some(&case));
                        x.line("dene o.durumKapat()");
                        x.line(&format!("döndür T.{}({})", v.name, vals.join(", ")));
                    }
                    x.depth -= 1;
                }
                let names: Vec<String> = vs.iter().map(|v| self.outer_text(true, *id, &v.name, "")).collect();
                x.line(&format!("yoksa => fırlat bilinmeyenDurum(durum, \"{}\")", names.join(", ")));
                x.close();
            }
            Ty::Money => {
                x.line("sabit s = dene o.okuPara()");
                x.line("döndür s.para() yakala _ => fırlat tutarDeğil(s)");
            }
            _ => {
                let (call, conv) = x.read(t);
                x.line(&format!("sabit s = dene {call}"));
                x.line(&format!("döndür {}", conv.replace("{}", "s")));
            }
        }
    }

    /// Kaydedilmesini engelleyen iç tip; kaydedilebiliyorsa `None`. Kısıtı olmayan tip parametreleri `open`a eklenir.
    pub(crate) fn save_blocker(&self, t: &Ty, open: &mut Vec<u32>, seen: &mut HashSet<Ty>) -> Option<Ty> {
        match t {
            Ty::Int | Ty::Num(_) | Ty::Money | Ty::Float | Ty::Bool | Ty::Str | Ty::Unknown => None,
            Ty::Array(..) if crate::dilim::is_slice(t) => Some(t.clone()),
            Ty::Array(x, _) | Ty::Optional(x) => self.save_blocker(x, open, seen),
            Ty::Map(k, _) if **k == Ty::Money => Some(Ty::Money),
            Ty::Map(_, v) => self.save_blocker(v, open, seen),
            Ty::Struct(id) => {
                let s = &self.structs[*id as usize];
                if let Some(p) = &s.param {
                    if !p.has(crate::kisit::Need::Save) {
                        open.push(*id);
                    }
                    return None;
                }
                if !self.saved.contains(&(false, *id)) || s.unique {
                    return Some(t.clone());
                }
                if !seen.insert(t.clone()) {
                    return None;
                }
                s.fields.iter().filter(|f| field_named(&f.0)).find_map(|(_, x)| self.save_blocker(x, open, seen))
            }
            Ty::Enum(id) if self.saved.contains(&(true, *id)) => {
                let vs = &self.enums[*id as usize].variants;
                if !seen.insert(t.clone()) {
                    return None;
                }
                vs.iter().flat_map(|v| &v.fields).find_map(|(_, x)| self.save_blocker(x, open, seen))
            }
            _ => Some(t.clone()),
        }
    }

    /// Alanın (`field`) ya da durumun (`field` boş) verideki adı, Entobi metninin içine yazılacak biçimde.
    fn outer_text(&self, is_enum: bool, id: u32, case: &str, field: &str) -> String {
        match self.outer.get(&(is_enum, id, case.to_string(), field.to_string())) {
            Some(n) => escaped(n),
            None => if field.is_empty() { case } else { field }.to_string(),
        }
    }

    pub(crate) fn note_outer_struct(&mut self, id: u32, d: &StructDecl) {
        for f in &d.fields {
            if let Some(o) = &f.outer {
                self.outer.insert((false, id, String::new(), f.name.text.clone()), o.text.clone());
            }
        }
    }

    pub(crate) fn note_outer_enum(&mut self, id: u32, d: &EnumDecl) {
        for v in &d.variants {
            let names = std::iter::once((String::new(), &v.outer)).chain(v.fields.iter().map(|p| (p.name.text.clone(), &p.outer)));
            for (field, outer) in names {
                if let Some(o) = outer {
                    self.outer.insert((true, id, v.name.text.clone(), field), o.text.clone());
                }
            }
        }
    }

    /// `uygula` listesindeki `Kaydedilebilir`i işaretler; ad oysa doğru döner.
    pub(crate) fn mark_saved(&mut self, owner: &Ty, n: &Name) -> bool {
        if n.text != MARK {
            return false;
        }
        match owner {
            Ty::Struct(id) if self.structs[*id as usize].unique => {
                let name = self.structs[*id as usize].name.clone();
                self.err(
                    Diagnostic::error("T129", format!("kopyasız '{name}' kaydedilemez"), n.span)
                        .note("kopyasız değer dosya, bağlantı gibi dışarıdaki bir şeyin sahibidir; veriye çevrilip geri kurulamaz"),
                );
            }
            Ty::Struct(id) => drop(self.saved.insert((false, *id))),
            Ty::Enum(id) => drop(self.saved.insert((true, *id))),
            _ => self.err(
                Diagnostic::error("T129", format!("'bitler' tipine '{MARK}' yazılamaz"), n.span)
                    .suggest("taban sayısını saklayın: x.taban()"),
            ),
        }
        true
    }

    /// `Kaydedilebilir` yazılmış tipin alanları da kaydedilebilir olmalı; hata alanın yerindedir.
    /// Okuyan gövde alan başına iki, `T?` olanda üç yazmaç tutar (`read_fields`); sanal makinede bir fonksiyonun 250 yazmacı var.
    fn check_saved_width(&mut self, name: &Name, fields: &[(String, Ty)]) {
        let regs: usize = fields.iter().map(|(_, t)| if matches!(t, Ty::Optional(_)) { 3 } else { 2 }).sum();
        if regs > 230 {
            self.err(
                Diagnostic::error("T129", format!("'{}' kaydedilemez: çok fazla alanı var ({})", name.text, fields.len()), name.span)
                    .suggest("birlikte duran alanları ayrı bir yapıda toplayın"),
            );
        }
    }

    pub(crate) fn check_saved_struct(&mut self, id: u32, d: &StructDecl) {
        if self.saved.contains(&(false, id)) {
            let fields = self.structs[id as usize].fields.clone();
            self.check_saved_width(&d.name, &fields);
            for f in &d.fields {
                let t = self.structs[id as usize].fields.iter().find(|(n, _)| *n == f.name.text).map(|x| x.1.clone());
                self.check_saved_field(&d.name.text, &f.name.text, t, f.ty.span());
            }
        }
    }

    pub(crate) fn check_saved_enum(&mut self, id: u32, d: &EnumDecl) {
        if self.saved.contains(&(true, id)) {
            for (i, v) in d.variants.iter().enumerate() {
                let fields = self.enums[id as usize].variants[i].fields.clone();
                self.check_saved_width(&v.name, &fields);
                for p in &v.fields {
                    let (n, t) = (&p.name, &p.ty);
                    let ty = self.enums[id as usize].variants[i].fields.iter().find(|(m, _)| *m == n.text).map(|x| x.1.clone());
                    self.check_saved_field(&d.name.text, &n.text, ty, t.span());
                }
            }
        }
    }

    /// Genel tipin örneği mi: tanımı `T` için denetlenmez, eksik kullanıldığı alanda söylenir.
    fn is_instance(&self, t: &Ty) -> bool {
        match t {
            Ty::Struct(i) => self.instance_of.contains_key(&(false, *i)),
            Ty::Enum(i) => self.instance_of.contains_key(&(true, *i)),
            _ => false,
        }
    }

    fn check_saved_field(&mut self, owner: &str, field: &str, t: Option<Ty>, sp: Span) {
        let Some(b) = t.as_ref().and_then(|t| self.save_blocker(t, &mut Vec::new(), &mut HashSet::new())) else { return };
        // Alanın kendi tipi işaretliyse eksik onun tanımında söylenir.
        let mut own = t.unwrap();
        while let Ty::Array(x, _) | Ty::Optional(x) | Ty::Map(_, x) = &own {
            own = (**x).clone();
        }
        if own != b && !matches!(own, Ty::Struct(_) | Ty::Enum(_) if self.is_instance(&own)) {
            return;
        }
        let tn = self.tn(&b);
        let d = Diagnostic::error("T129", format!("'{owner}' kaydedilemez: '{field}' alanındaki '{tn}' tipi '{MARK}' değil"), sp);
        let d = self.save_hint(&b, d);
        self.err(d);
    }

    /// Kaydedilemeyen tip için ne yapılacağı.
    pub(crate) fn save_hint(&self, b: &Ty, d: Diagnostic) -> Diagnostic {
        if let Ty::Unit(u) = b {
            let n = crate::birim::name(u);
            return d
                .note("yazılan sayının birimini okuyan bilemez")
                .suggest(format!("birimi alanın adına yazıp sayıyı saklayın: x / 1<{n}>, okurken x * 1<{n}>"));
        }
        if *b == Ty::Money {
            return d
                .note("para değer olarak kaydedilir, harita anahtarı olarak kaydedilmez")
                .suggest("anahtarı kuruş tutun: harita<tam, …>, k.kuruş()");
        }
        let tn = self.tn(b);
        if let Some(d) = self.foreign_hint(b, &d) {
            return if matches!(b, Ty::Enum(_)) && tn == "json.Değer" {
                d.suggest("JSON metnini saklayın: json.metni(değer)")
            } else {
                d
            };
        }
        match b {
            Ty::Struct(i) if !self.structs[*i as usize].unique => d.suggest(format!("yapı {tn} uygula {MARK}")),
            Ty::Enum(_) => d.suggest(format!("çeşit {tn} uygula {MARK}")),
            Ty::Func(_) => d.note("fonksiyon veri değildir, saklanamaz"),
            _ => d.note("saklanabilenler: sayı, metin, mantık; bunların dizisi, haritası ve 'T?' biçimi; 'uygula Kaydedilebilir' yazılmış yapı ve çeşit"),
        }
    }

    fn bound_type(&self, name: &str) -> Option<&Ty> {
        self.type_env.iter().find(|(n, _)| n == name).map(|x| &x.1)
    }

    /// Üretilen gövdede `_varsayılan("alan")`: yapının o alanının varsayılanı.
    pub(crate) fn field_default(&mut self, args: &[Arg], sp: Span) -> E {
        let (Some(Ty::Struct(id)), ExprKind::Str(f)) = (self.bound_type("T").cloned(), &args[0].value.kind) else { unreachable!() };
        let s = &self.structs[id as usize];
        let i = s.fields.iter().position(|(n, _)| **n == **f).unwrap();
        // Varsayılan çözülemediyse hatası tanımında söylenir.
        match s.defaults.get(i).cloned().flatten() {
            Some(e) => self.adopt_locals(E { span: sp, ..e }),
            None => Self::mk(EK::Nil, Ty::Unknown, sp),
        }
    }

    /// Üretilen gövdede tip parametresinin adı (`T(…)`, `T.Durum`).
    pub(crate) fn synth_item(&self, name: &str) -> Option<Item> {
        if !self.synth || name != "T" {
            return None;
        }
        match self.bound_type(name)?.clone() {
            Ty::Struct(id) => Some(Item::Struct(id)),
            Ty::Enum(id) => Some(Item::Enum(id)),
            _ => None,
        }
    }
}
