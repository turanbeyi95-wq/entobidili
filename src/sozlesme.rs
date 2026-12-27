//! Öneri 008: `ister` (çağıranın sağlaması gereken) ve `sağlar` (dönüşteki söz).
//!
//! `ister` her çalışmada, gövdeden önce denetlenir. `sağlar` yalnız `entobi sına`da: her `döndür`de değer `sonuç` adına konur ve
//! koşullar çalışır; öteki kiplerde yalnız tipi denetlenir. `sına` ayrıca sözleşmeli fonksiyonları kendi ürettiği girdilerle dener
//! (`deneme.rs`); onun çağırdığı sarmalayıcıları da burası kurar.

use crate::agac::*;
use crate::denetci::{Checker, FnSig};
use crate::hata::{Diagnostic, Span};
use crate::tip::*;
use std::collections::HashMap;

/// Koşul tutmayınca verilen iletinin başı; deneme, girdinin reddedildiğini bundan ve çağrı derinliğinden anlar.
pub fn refusal(name: &str) -> String {
    format!("'{name}' çağrılamaz: ")
}

/// İçinde bulunulan fonksiyonun sözleri.
#[derive(Clone, Default)]
pub(crate) struct Promises {
    clauses: Vec<(Expr, String)>,
    name: String,
    /// Parametrelerin kapsamı: sözler iç adları görmez.
    depth: usize,
    /// `önce(x)` yerleri → girişte alınan kopya.
    before: HashMap<(u32, u32), (LocalId, Ty)>,
    /// Girişteki tip denetimi sürüyor: `önce` kopyaları buraya yazılır.
    entry: Option<Vec<S>>,
    active: bool,
    /// Koşullar okunuyor: `önce(x)` yalnız burada anlamlıdır.
    checking: bool,
}

/// Denenecek fonksiyon: `thunk` aynı parametreleri alır, sonucu atar.
#[derive(Clone)]
pub struct Contract {
    pub func: FuncId,
    pub thunk: FuncId,
    pub name: String,
    pub span: Span,
    /// Neden denenmez.
    pub skip: Option<String>,
    pub words: crate::deneme::Words,
}

/// Koşulların kaynaktaki yazımı (iletide geçer).
pub fn fill(prog: &mut [Stmt], text: &str) {
    let fill_fn = |d: &mut FnDecl| {
        for s in &mut d.body {
            let Stmt::Contract { cond, text: t, .. } = s else { break };
            let words: Vec<&str> = text.get(cond.span.start as usize..cond.span.end as usize).unwrap_or("").split_whitespace().collect();
            *t = words.join(" ");
        }
    };
    for s in prog {
        match s {
            Stmt::Fn(d) => fill_fn(d),
            Stmt::Struct(d) => d.methods.iter_mut().for_each(fill_fn),
            Stmt::Enum(d) => d.methods.iter_mut().for_each(fill_fn),
            _ => {}
        }
    }
}

/// Metne çevrilip iletiye konabilecek kısa değer.
fn short(t: &Ty) -> bool {
    match t {
        Ty::Optional(x) => short(x),
        t => t.is_integer() || t.is_float() || matches!(t, Ty::Bool | Ty::Str),
    }
}

/// Koşulda geçen adlar.
fn names(e: &Expr) -> Vec<String> {
    crate::denetci::free_names(e)
}

impl Checker {
    /// Koşul tutmuyorsa `panik("baş söz (ad = değer, …)")`.
    fn clause_check(&mut self, cond: E, head: &str, text: &str, shown: Vec<(String, E)>, sp: Span) -> S {
        let lit = |s: String| Self::mk(EK::Str(s.as_str().into()), Ty::Str, sp);
        let mut parts = vec![lit(format!("{head}{text}"))];
        for (i, (n, e)) in shown.into_iter().enumerate() {
            parts.push(lit(format!("{}{n} = ", if i == 0 { " (" } else { ", " })));
            let quote = if e.ty == Ty::Str { "\"" } else { "" };
            let e = self.to_str(e);
            parts.extend([lit(quote.into()), e, lit(quote.into())]);
        }
        if parts.len() > 1 {
            parts.push(lit(")".into()));
        }
        let msg = Self::mk(EK::Interp(parts), Ty::Str, sp);
        let no = Self::mk(EK::Unary(IrUn::Not, Box::new(cond)), Ty::Bool, sp);
        let stop = Self::mk(EK::Native(crate::kutuphane::imzalar::Native::Panik as u16, vec![msg]), Ty::Never, sp);
        S::If(vec![(no, vec![S::Expr(stop)])], None)
    }

    fn clause_cond(&mut self, cond: &Expr) -> E {
        let saved = self.cx().value_of.replace("sözleşme");
        let e = self.expr(cond, Some(&Ty::Bool));
        self.cx().value_of = saved;
        if e.ty != Ty::Bool && !e.ty.is_unknown() {
            let t = self.tn(&e.ty);
            self.err(
                Diagnostic::error("T002", "tip uyuşmazlığı", cond.span)
                    .label(format!("sözleşme koşulu 'mantık' olmalı, '{t}' bulundu"))
                    .suggest("karşılaştırma yazın: ister n > 0"),
            );
        }
        e
    }

    /// Gövdenin başındaki sözleşmeyi işler: `ister` denetimleri `out`a, sözler bağlama. Kalan gövdeyi verir.
    pub(crate) fn enter_contract<'d>(&mut self, fid: FuncId, d: &'d FnDecl, ok: &Ty, out: &mut Vec<S>) -> &'d [Stmt] {
        let n = d.body.iter().take_while(|s| matches!(s, Stmt::Contract { .. })).count();
        let (head, rest) = d.body.split_at(n);
        if n == 0 {
            return rest;
        }
        let mut clauses = Vec::new();
        for s in head {
            let Stmt::Contract { ensures, cond, text, .. } = s else { unreachable!() };
            if *ensures {
                clauses.push((cond.clone(), text.clone()));
                continue;
            }
            let e = self.clause_cond(cond);
            let mut shown = Vec::new();
            for n in names(cond) {
                if d.params.iter().any(|p| p.name.text == n)
                    && let Some(v) = self.param_value(&n, cond.span)
                    && short(&v.ty)
                {
                    shown.push((n, v));
                }
            }
            let c = self.clause_check(e, &refusal(&d.name.text), &format!("ister {text}"), shown, cond.span);
            out.push(c);
        }
        let skip = d.params.iter().any(|p| p.name.text == "sonuç").then(|| "'sonuç' adlı parametre var".to_string());
        if let (Some(_), Some((c, _))) = (&skip, clauses.first()) {
            self.err(
                Diagnostic::error("S038", "'sağlar' yazılan fonksiyonun 'sonuç' adlı parametresi olamaz", c.span)
                    .note("'sağlar' içinde 'sonuç' dönen değerdir"),
            );
            clauses.clear();
        }
        let depth = self.scope_depth();
        self.cx().promises = Promises { clauses, name: d.name.text.clone(), depth, entry: Some(Vec::new()), ..Default::default() };
        // Tip denetimi bir kez, girişte; ürettiği kod atılır, yalnız `önce` kopyaları kalır.
        let errors = self.errors.len();
        let val = Self::mk(EK::Nil, ok.clone(), d.name.span);
        let mut scratch = Vec::new();
        self.promise_checks(if *ok == Ty::Nil { None } else { Some(val) }, d.name.span, &mut scratch);
        let good = self.errors.len() == errors;
        let on = self.test_mode && good;
        let p = &mut self.cx().promises;
        let entry = p.entry.take().unwrap();
        p.active = on;
        if on {
            out.extend(entry);
        }
        self.contracts.push(Contract {
            func: fid,
            thunk: 0,
            name: self.sigs[fid as usize].name.clone(),
            span: d.name.span,
            skip: None,
            words: Default::default(),
        });
        rest
    }

    /// Sözlerin denetimi; değer `sonuç` yereline konur ve oradan verilir.
    fn promise_checks(&mut self, val: Option<E>, sp: Span, out: &mut Vec<S>) -> Option<E> {
        let (clauses, name, depth) = {
            let p = &mut self.cx().promises;
            p.checking = true;
            (std::mem::take(&mut p.clauses), p.name.clone(), p.depth)
        };
        let hidden = self.hide_scopes(depth);
        self.push_scope();
        let kept = val.map(|v| {
            let ty = v.ty.clone();
            let id = self.declare_fixed("sonuç", ty.clone());
            out.push(S::Let(id, v));
            Self::mk(EK::Local(id), ty, sp)
        });
        let gate = |on| {
            let on = Self::mk(EK::Bool(on), Ty::Bool, sp);
            Self::mk(EK::Native(crate::kutuphane::imzalar::Native::SozDenetimi as u16, vec![on]), Ty::Bool, sp)
        };
        let mut checks = Vec::new();
        for (c, text) in &clauses {
            let e = self.clause_cond(c);
            let shown = kept.iter().filter(|v| crate::deneme::known(self, &v.ty)).map(|v| ("sonuç".to_string(), v.clone())).collect();
            let s = self.clause_check(e, &format!("'{name}' sözünü tutmadı: "), &format!("sağlar {text}"), shown, c.span);
            checks.push(s);
        }
        checks.push(S::Expr(gate(false)));
        out.push(S::If(vec![(gate(true), checks)], None));
        self.pop_scope();
        self.show_scopes(hidden);
        self.cx().promises.clauses = clauses;
        self.cx().promises.checking = false;
        kept
    }

    /// `döndür`den hemen önce: sözler denetlenir.
    pub(crate) fn keep_promises(&mut self, val: E, sp: Span, out: &mut Vec<S>) -> E {
        if !self.cx().promises.active || self.cx().promises.clauses.is_empty() {
            return val;
        }
        let quiet = (self.errors.len(), self.warnings.len());
        let v = if val.ty == Ty::Nil {
            out.push(S::Expr(val.clone()));
            self.promise_checks(None, sp, out);
            Self::mk(EK::Nil, Ty::Nil, sp)
        } else {
            let v = self.promise_checks(Some(val), sp, out).unwrap();
            self.move_here(v)
        };
        self.errors.truncate(quiet.0);
        self.warnings.truncate(quiet.1);
        v
    }

    /// `önce(x)`: `x`in fonksiyona girişteki değeri. Söz denetlenmiyorsa `None`.
    pub(crate) fn before_call(&mut self, args: &[Arg], sp: Span) -> Option<E> {
        if !self.cx().promises.checking {
            return None;
        }
        if let Some((id, ty)) = self.cx().promises.before.get(&(sp.start, sp.end)).cloned() {
            return Some(Self::mk(EK::Local(id), ty, sp));
        }
        self.cx().promises.entry.as_ref()?;
        let [a] = args else {
            self.err(Diagnostic::error("T064", "'önce' tek değer alır", sp).suggest("örnek: sağlar d.uzunluk() == önce(d.uzunluk())"));
            return Some(Self::mk(EK::Nil, Ty::Unknown, sp));
        };
        let depth = self.cx().promises.depth;
        let hidden = self.hide_scopes(depth);
        let e = self.expr(&a.value, None);
        self.show_scopes(hidden);
        let ty = e.ty.clone();
        let id = self.new_local();
        let p = &mut self.cx().promises;
        p.entry.as_mut().unwrap().push(S::Let(id, e));
        p.before.insert((sp.start, sp.end), (id, ty.clone()));
        Some(Self::mk(EK::Local(id), ty, sp))
    }

    /// `ister`/`sağlar` gövdenin başında değil ya da yeri sözleşme almaz.
    pub(crate) fn misplaced_contract(&mut self, ensures: bool, sp: Span) {
        let w = if ensures { "sağlar" } else { "ister" };
        self.err(
            Diagnostic::error("S038", format!("'{w}' yalnız fonksiyonun ilk satırlarında yazılır"), sp)
                .note("sözleşme en dış düzeydeki fonksiyonun ve yöntemin parçasıdır; gövdeden önce gelir")
                .suggest("gövdenin ortasında denetim için: doğrula(koşul, \"açıklama\")"),
        );
    }

    /// Sözleşmeli genel fonksiyon, kısıtını karşılayan ilk iki tiple örneklenir ki denenebilsin.
    pub(crate) fn sample_generics(&mut self, from: usize) {
        for g in from..self.generics.len() {
            let crate::denetci::GKind::Fn(d) = &self.generics[g].kind else { continue };
            if !matches!(d.body.first(), Some(Stmt::Contract { .. })) {
                continue;
            }
            let (n, span) = (d.type_params.len(), d.name.span);
            let (errors, warnings) = (self.errors.len(), self.warnings.len());
            let fits = |ck: &mut Self, t: &Ty| {
                let ok = ck.instantiate_fn(g as u32, vec![t.clone(); n], span).is_some();
                ck.errors.truncate(errors);
                ck.warnings.truncate(warnings);
                ok
            };
            let _ = [Ty::Int, Ty::Str, Ty::Float].iter().filter(|t| fits(self, t)).take(2).count();
        }
    }

    /// `sına` için: `main` modülünün sözleşmeli fonksiyonlarına, aynı parametreleri alıp sonucu atan sarmalayıcı kurar.
    pub fn add_trials(&mut self, main: crate::denetci::ModuleId, text: &str) {
        let mut all = std::mem::take(&mut self.contracts);
        all.retain(|c| self.sigs[c.func as usize].module == main);
        for c in &mut all {
            let sig = self.sigs[c.func as usize].clone();
            if let Some(owner) = self.method_owner(c.func) {
                c.name = format!("{owner}.{}", c.name);
            }
            c.skip = self.trial_blocker(c.func, &sig, main);
            if c.skip.is_none() {
                c.thunk = self.trial_thunk(c.func, &sig);
                c.words = crate::deneme::Words::of(text, c.span.start);
            }
        }
        all.sort_by_key(|c| c.span.start);
        self.contracts = all;
    }

    fn trial_blocker(&self, f: FuncId, sig: &FnSig, main: crate::denetci::ModuleId) -> Option<String> {
        if sig.unsafe_ {
            return Some("güvensiz fonksiyon".into());
        }
        if let Some((t, n)) = sig.params.iter().zip(&sig.param_names).find(|(t, _)| !crate::deneme::known(self, t)) {
            return Some(format!("'{n}' parametresinin '{}' tipine girdi üretilemiyor", self.tn(t)));
        }
        if let Some((s, n)) =
            sig.params.iter().zip(&sig.param_names).find_map(|(t, n)| Some((self.sealed_part(t, main, &mut Vec::new())?, n)))
        {
            return Some(format!("'{n}' parametresindeki '{s}' tipinin gizli alanı var; değeri yalnız kendi modülü kurar"));
        }
        crate::erisim::reach(self, f).into_iter().find_map(|(u, path)| {
            let what = match u {
                crate::erisim::TaskUse::Global(g) if self.globals[g as usize].constant => return None,
                crate::erisim::TaskUse::Global(g) => format!("'{}' küresel değişkenini kullanıyor", self.globals[g as usize].name),
                crate::erisim::TaskUse::Exit => "'çık' çağırıyor".into(),
                crate::erisim::TaskUse::Outside(n) => format!("'{n}' çağırıyor"),
            };
            Some(if path.len() > 1 { format!("{what} ({})", path.join(" → ")) } else { what })
        })
    }

    /// Tipin içinde, bu modülün kurucuyla oluşturamayacağı yapı (öneri 002, 4.4): uydurma değer onun sözünü bozardı.
    fn sealed_part(&self, t: &Ty, main: crate::denetci::ModuleId, seen: &mut Vec<Ty>) -> Option<String> {
        match t {
            Ty::Array(x, _) | Ty::Optional(x) => self.sealed_part(x, main, seen),
            Ty::Map(k, v) => self.sealed_part(k, main, seen).or_else(|| self.sealed_part(v, main, seen)),
            Ty::Struct(_) | Ty::Enum(_) if seen.contains(t) => None,
            Ty::Struct(s) => {
                seen.push(t.clone());
                let s = &self.structs[*s as usize];
                if s.module != main && s.field_public.iter().any(|p| !p) && self.modules.get(s.module as usize).is_some_and(|m| m.library) {
                    return Some(s.name.clone());
                }
                s.fields.iter().find_map(|(_, f)| self.sealed_part(f, main, seen))
            }
            Ty::Enum(e) => {
                seen.push(t.clone());
                self.enums[*e as usize].variants.iter().flat_map(|v| &v.fields).find_map(|(_, f)| self.sealed_part(f, main, seen))
            }
            _ => None,
        }
    }

    fn trial_thunk(&mut self, f: FuncId, sig: &FnSig) -> FuncId {
        let sp = Span::default();
        let n = sig.params.len() as u32;
        let args = sig.params.iter().enumerate().map(|(i, t)| Self::mk(EK::Local(i as u32), t.clone(), sp)).collect();
        let call = Self::mk(EK::Call(f, args), sig.ret.clone(), sp);
        // Fırlatılan hata sözleşmeye aykırı değildir.
        let body = if sig.two_channel {
            vec![S::CallSplit { call, val: n, ok: Vec::new(), err: Vec::new(), cold: false }]
        } else {
            vec![S::Expr(call)]
        };
        let id = self.add_layout_sig("<deneme>".into(), sig.params.clone(), vec![false; n as usize], Ty::Nil);
        self.set_layout_fn(id, "<deneme>".into(), n, n + 1, body, Ty::Nil);
        id
    }
}
