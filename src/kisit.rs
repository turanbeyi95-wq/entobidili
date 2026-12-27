//! Tip parametresine kısıt (öneri 014): `fonksiyon f<T: Sıralanabilir ve Konuşan>(…)`.
//!
//! Şablon tanımda bir kez, her tip parametresi yerine opak bir yapı (`StructInfo::param`) konarak denetlenir. Denetim
//! denetçinin bir kopyasında yapılır; kopyadan yalnız tanılar alınır, üretilen koda ve örneklere dokunulmaz.
//! Değişmez: tanımda geçen gövde, kısıta uyan her tiple hatasız örneklenir.

use crate::agac::{Arg, Name};
use crate::denetci::{Checker, GKind, Item, PRELUDE};
use crate::hata::{Diagnostic, Span, closest};
use crate::tip::{E, EK, IfaceId, StructId, StructInfo, Ty};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Eq,
    Key,
    Ord,
    /// Sayı (öneri 028): sıralanır, `ondalık()` ile çevrilir.
    Number,
    Task,
    Layout,
    /// Veriye çevrilebilir (kayit.rs, öneri 022).
    Save,
    Iface(IfaceId),
}

/// Yerleşik kısıtlar: ad ve uyan tipler.
pub(crate) const BUILTIN: [(&str, Need, &str); 7] = [
    ("Eşitlenebilir", Need::Eq, "fonksiyon taşımayan her tip"),
    ("Anahtar", Need::Key, "tam sayılar, metin, mantık"),
    ("Sıralanabilir", Need::Ord, "tam sayılar, ondalık, metin"),
    ("Sayı", Need::Number, "tam sayılar, ondalık"),
    ("Aktarılabilir", Need::Task, "göreve geçebilen tipler: sayı, metin, mantık ve bunlardan kurulanlar"),
    ("Yerleşimli", Need::Layout, "tam sayılar, bitler, yerleşimli yapılar ve bunların boyu yazılı dizileri"),
    (
        crate::kayit::MARK,
        Need::Save,
        "sayı, metin, mantık; bunların dizisi, haritası ve 'T?' biçimi; 'uygula Kaydedilebilir' yazılmış yapı ve çeşit",
    ),
];

/// Opak tip parametresi: hangi şablonun kaçıncı parametresi, hangi kısıtlarla.
#[derive(Clone, Debug)]
pub struct Param {
    pub(crate) generic: u32,
    index: usize,
    needs: Vec<Need>,
}

impl Param {
    pub fn has(&self, n: Need) -> bool {
        self.needs.iter().any(|x| implies(*x, n))
    }
}

fn implies(a: Need, b: Need) -> bool {
    a == b || b == Need::Eq && matches!(a, Need::Key | Need::Ord | Need::Number | Need::Layout) || (a, b) == (Need::Number, Need::Ord)
}

/// Tanımda eksik kısıt.
#[derive(Clone, Debug)]
pub(crate) struct Lack {
    pub(crate) generic: u32,
    index: usize,
    need: Need,
    diag: Diagnostic,
}

/// Arayüzler yapılara bağlanmadan önce görülen örnek (imzadaki `Yığın<Kedi>`): denetimi sonraya kalır.
#[derive(Clone, Debug)]
pub(crate) struct Late {
    pub(crate) generic: u32,
    args: Vec<Ty>,
    span: Span,
    source: u32,
}

impl Checker {
    pub fn param_of(&self, t: &Ty) -> Option<&Param> {
        let Ty::Struct(id) = t else { return None };
        self.structs[*id as usize].param.as_ref()
    }

    fn need_name(&self, n: Need) -> String {
        match n {
            Need::Iface(i) => self.tn(&Ty::Iface(i)),
            _ => BUILTIN.iter().find(|b| b.1 == n).unwrap().0.to_string(),
        }
    }

    /// Kısıt adı arayüz adı olamaz.
    pub(crate) fn reserved_bound(&mut self, n: &Name) {
        if BUILTIN.iter().any(|b| b.0 == n.text) {
            self.err(Diagnostic::error("A004", format!("'{}' yerleşik bir kısıt adıdır, arayüze verilemez", n.text), n.span));
        }
    }

    /// Bu birimin şablonlarının yazılı kısıtlarını çözer, bekleyen örnekleri denetler.
    pub(crate) fn resolve_bounds(&mut self, from: usize) {
        for g in from..self.generics.len() {
            let names = match &self.generics[g].kind {
                GKind::Fn(d) => d.bounds.clone(),
                GKind::Struct(d) => d.bounds.clone(),
                GKind::Enum(d) => d.bounds.clone(),
            };
            let needs = names.iter().map(|ns| ns.iter().filter_map(|n| self.bound_named(n)).collect()).collect();
            self.generics[g].needs = needs;
        }
        self.bounds_ready = true;
        for l in std::mem::take(&mut self.late_bounds) {
            let saved = std::mem::replace(&mut self.source, l.source);
            let (nerr, nwarn) = (self.errors.len(), self.warnings.len());
            if !self.check_bounds(l.generic, &l.args, l.span) {
                self.bad_instances.push((l.generic, l.args));
            }
            self.source = saved;
            self.bind_source(nerr, nwarn, l.source);
        }
    }

    fn bound_named(&mut self, n: &Name) -> Option<Need> {
        if let Some(b) = BUILTIN.iter().find(|b| b.0 == n.text) {
            return Some(b.1);
        }
        let item = self.iface_item(n);
        if let Some(Item::Iface(i)) = item {
            return Some(Need::Iface(i));
        }
        let mut names: Vec<String> = BUILTIN.iter().map(|b| b.0.to_string()).collect();
        names.extend(self.ifaces.iter().map(|i| i.name.clone()));
        let mut d = Diagnostic::error("A003", format!("'{}' adında bir kısıt ya da arayüz yok", n.text), n.span);
        d = match closest(&n.text, names.iter().map(|s| s.as_str())) {
            Some(c) => d.suggest(format!("'{c}' mi demek istediniz?")),
            None => d.note(format!("yerleşik kısıtlar: {}", BUILTIN.map(|b| b.0).join(", "))),
        };
        self.err(d);
        None
    }

    /// `t` kısıta uyuyor mu; uymuyorsa ve nedeni `t`nin içindeki tip parametreleriyse onlar.
    fn unmet(&self, t: &Ty, n: Need) -> Option<Vec<StructId>> {
        if t.is_unknown() {
            return None;
        }
        if let (Ty::Struct(id), Some(p)) = (t, self.param_of(t)) {
            return (!p.has(n)).then(|| vec![*id]);
        }
        let ok = match n {
            Need::Eq | Need::Task => {
                let mut open = Vec::new();
                let blocked = n == Need::Task && crate::gorev_denetimi::blocked(self, t).is_some();
                let func = self.walk(t, n, &mut open, &mut Vec::new());
                if !open.is_empty() {
                    return Some(open);
                }
                !blocked && !(func && n == Need::Eq)
            }
            Need::Layout => self.is_layout_ty(t),
            Need::Save => {
                let mut open = Vec::new();
                let blocked = self.save_blocker(t, &mut open, &mut Default::default()).is_some();
                if !blocked && !open.is_empty() {
                    return Some(open);
                }
                !blocked
            }
            Need::Key => t.is_hashable(),
            Need::Ord => t.is_integer() || matches!(t, Ty::Float | Ty::Unit(_) | Ty::Money | Ty::Str),
            Need::Number => t.is_integer() || *t == Ty::Float,
            Need::Iface(i) => *t == Ty::Iface(i) || matches!(t, Ty::Struct(_) | Ty::Enum(_)) && self.assignable(t, &Ty::Iface(i)),
        };
        (!ok).then(Vec::new)
    }

    /// Değerin içindeki, kısıtı taşımayan tip parametrelerini toplar; fonksiyon taşıyorsa doğru döner.
    fn walk(&self, t: &Ty, n: Need, open: &mut Vec<StructId>, seen: &mut Vec<Ty>) -> bool {
        if seen.contains(t) {
            return false;
        }
        match t {
            Ty::Func(_) => true,
            Ty::Array(x, _) | Ty::Optional(x) => self.walk(x, n, open, seen),
            Ty::Map(k, v) => self.walk(k, n, open, seen) | self.walk(v, n, open, seen),
            Ty::Struct(id) => {
                seen.push(t.clone());
                let s = &self.structs[*id as usize];
                if s.param.as_ref().is_some_and(|p| !p.has(n)) {
                    open.push(*id);
                }
                s.fields.iter().fold(false, |f, (_, x)| self.walk(x, n, open, seen) | f)
            }
            Ty::Enum(id) => {
                seen.push(t.clone());
                let vs = &self.enums[*id as usize].variants;
                vs.iter().flat_map(|v| &v.fields).fold(false, |f, (_, x)| self.walk(x, n, open, seen) | f)
            }
            _ => false,
        }
    }

    /// Genel gövdede işlem kısıt istiyor: eksikse T125. Tip parametresi yoksa bir şey yapmaz.
    pub(crate) fn need(&mut self, t: &Ty, n: Need, what: &str, sp: Span) {
        for id in self.unmet(t, n).unwrap_or_default() {
            let name = self.need_name(n);
            let info = &self.structs[id as usize];
            let (tp, p) = (info.name.clone(), info.param.clone().unwrap());
            let mut d = Diagnostic::error("T125", format!("{what} için '{tp}' tipine kısıt gerekli"), sp)
                .label(format!("'{tp}' her tip olabilir"))
                .suggest(format!("tanımda '{tp}: {name}' yazın"));
            d.source = Some(self.source);
            self.lacks.push(Lack { generic: p.generic, index: p.index, need: n, diag: d });
            // Aynı eksik bu şablonda bir kez söylenir.
            self.structs[id as usize].param.as_mut().unwrap().needs.push(n);
            if let Need::Iface(i) = n {
                self.structs[id as usize].ifaces.push(i);
            }
        }
    }

    fn needs_of(&self, g: u32) -> Vec<Vec<Need>> {
        let mut out = self.generics[g as usize].needs.clone();
        out.resize(self.generics[g as usize].type_params().len(), Vec::new());
        for (_, i, n) in self.added_bounds.iter().filter(|a| a.0 == g) {
            out[*i].push(*n);
        }
        out
    }

    /// Tip başka modülün: `uygula` onun tanımına yazılır, standart kütüphaneninkine yazılamaz.
    pub(crate) fn foreign_hint(&self, t: &Ty, d: &Diagnostic) -> Option<Diagnostic> {
        let m = match t {
            Ty::Struct(i) => self.structs[*i as usize].module,
            Ty::Enum(i) => self.enums[*i as usize].module,
            _ => return None,
        };
        if m == self.cur() {
            return None;
        }
        let (tn, name) = (self.tn(t), &self.modules[m as usize].name);
        Some(d.clone().note(if m == crate::denetci::PRELUDE || name.starts_with("standart/") {
            format!("'{tn}' standart kütüphanenin tipi, tanımı değiştirilemez; gereken bilgiyi kendi tipinize aktarın")
        } else {
            format!("'{tn}' tipi '{name}' modülünde tanımlı; 'uygula' o tanıma yazılır")
        }))
    }

    /// Örneğin tipleri şablonun kısıtlarına uyuyor mu; uymuyorsa hata kullanım yerindedir (T124).
    pub(crate) fn check_bounds(&mut self, g: u32, args: &[Ty], sp: Span) -> bool {
        if !self.bounds_ready {
            self.late_bounds.push(Late { generic: g, args: args.to_vec(), span: sp, source: self.source });
            return true;
        }
        let mut ok = true;
        for (i, needs) in self.needs_of(g).into_iter().enumerate() {
            let Some(t) = args.get(i) else { break };
            for n in needs {
                let gname = self.generics[g as usize].name().to_string();
                match self.unmet(t, n) {
                    None => {}
                    Some(open) if !open.is_empty() => self.need(t, n, &format!("'{gname}'"), sp),
                    Some(_) => {
                        ok = false;
                        let (tn, nn) = (self.tn(t), self.need_name(n));
                        let tp = self.generics[g as usize].type_params()[i].text.clone();
                        let d = Diagnostic::error("T124", format!("'{gname}' için '{tn}' tipi uygun değil"), sp)
                            .label(format!("'{tp}: {nn}' isteniyor"));
                        let foreign = matches!(n, Need::Iface(_)).then(|| self.foreign_hint(t, &d)).flatten();
                        let d = match (n, t) {
                            _ if foreign.is_some() => foreign.unwrap(),
                            (Need::Iface(_), Ty::Struct(_)) => d.suggest(format!("yapı {tn} uygula {nn}")),
                            (Need::Iface(_), Ty::Enum(_)) => d.suggest(format!("çeşit {tn} uygula {nn}")),
                            (Need::Iface(_), _) => d.note(format!("'{nn}' arayüzünü yalnız yapı ve çeşit uygular")),
                            (Need::Save, _) => match self.save_blocker(t, &mut Vec::new(), &mut Default::default()) {
                                Some(b) if b != *t => {
                                    let bn = self.tn(&b);
                                    self.save_hint(&b, d.note(format!("içindeki '{bn}' kaydedilemiyor")))
                                }
                                _ => self.save_hint(t, d),
                            },
                            _ => d.note(format!("'{nn}' olan tipler: {}", BUILTIN.iter().find(|b| b.1 == n).unwrap().2)),
                        };
                        self.err(d);
                    }
                }
            }
        }
        ok
    }

    /// Bu birimin şablonlarını tanımda denetler. Eksik kısıtlar birbirini doğurabilir (`f<T>` içinden `g<T>`):
    /// yeni eksik çıkmayana dek bulunanlar yazılmış sayılıp yinelenir.
    pub(crate) fn check_templates(&mut self, from: usize) {
        // Giriş modülünün şablonları her çalıştırmada aynıdır: yalnız sınama derlemesinde denetlenir.
        if from == self.generics.len() || self.cur() == PRELUDE && !cfg!(debug_assertions) {
            return;
        }
        let mut lacks: Vec<Lack> = Vec::new();
        let errors = loop {
            let (funcs, errors) = (std::mem::take(&mut self.funcs), std::mem::take(&mut self.errors));
            let mut probe = self.clone();
            probe.funcs.resize_with(funcs.len(), || None);
            probe.queue.clear();
            (self.funcs, self.errors) = (funcs, errors);
            probe.added_bounds = lacks.iter().map(|l| (l.generic, l.index, l.need)).collect();
            for g in from..self.generics.len() {
                let n = probe.errors.len();
                probe.check_template(g as u32);
                if probe.errors.len() > n {
                    self.broken.insert(g as u32);
                }
            }
            if probe.lacks.is_empty() {
                self.notes = probe.notes;
                break probe.errors;
            }
            lacks.append(&mut probe.lacks);
        };
        self.errors.extend(errors);
        // Düzeltme parametre başına tektir: eksiklerin hepsini bir kerede yazar.
        for i in 0..lacks.len() {
            let l = &lacks[i];
            self.broken.insert(l.generic);
            let mut d = l.diag.clone();
            if !lacks[..i].iter().any(|x| (x.generic, x.index) == (l.generic, l.index)) {
                let all: Vec<Need> = lacks.iter().filter(|x| (x.generic, x.index) == (l.generic, l.index)).map(|x| x.need).collect();
                let names: Vec<String> =
                    all.iter().filter(|n| !all.iter().any(|m| m != *n && implies(*m, **n))).map(|n| self.need_name(*n)).collect();
                let g = &self.generics[l.generic as usize];
                let bounds = match &g.kind {
                    GKind::Fn(d) => &d.bounds,
                    GKind::Struct(d) => &d.bounds,
                    GKind::Enum(d) => &d.bounds,
                };
                let (at, link) = match bounds.get(l.index).and_then(|b| b.last()) {
                    Some(b) => (b.span.end, " ve "),
                    None => (g.type_params()[l.index].span.end, ": "),
                };
                d = d.fix(Span { start: at, end: at }, format!("{link}{}", names.join(" ve ")));
            }
            self.errors.push(d);
        }
    }

    fn check_template(&mut self, g: u32) {
        let src = self.generics[g as usize].source;
        let saved = std::mem::replace(&mut self.source, src);
        let module = self.cur();
        let names: Vec<Name> = self.generics[g as usize].type_params().to_vec();
        let mut args = Vec::new();
        for (index, (n, needs)) in names.iter().zip(self.needs_of(g)).enumerate() {
            let ifaces = needs.iter().filter_map(|n| if let Need::Iface(i) = n { Some(*i) } else { None }).collect();
            args.push(Ty::Struct(self.structs.len() as StructId));
            self.mark(&n.text, n.span, crate::notlar::To::At((src, n.span)));
            self.structs.push(StructInfo {
                name: n.text.clone(),
                unique: false,
                fields: Vec::new(),
                defaults: Vec::new(),
                methods: Vec::new(),
                ifaces,
                span: n.span,
                module,
                public: true,
                field_public: Vec::new(),
                bits: None,
                layout: None,
                param: Some(Param { generic: g, index, needs }),
            });
        }
        let env = self.env_for(g, &args);
        match self.generics[g as usize].kind {
            GKind::Fn(_) => drop(self.instantiate_fn(g, args, names[0].span)),
            GKind::Struct(_) => drop(self.instantiate_struct(g, args, names[0].span)),
            GKind::Enum(_) => drop(self.instantiate_enum(g, args, names[0].span)),
        }
        // Yalnız bu şablonun gövdeleri: içinde geçen öteki şablonlar kendi tanımlarında denetlenir.
        for mut p in std::mem::take(&mut self.queue) {
            if p.generic == Some(g) && p.env == env {
                p.label = None;
                self.run_pending(p);
            }
        }
        self.source = saved;
    }

    /// Tip parametresinin yöntemi yalnız kısıtındaki arayüzlerden gelir.
    pub(crate) fn param_method(&mut self, o: E, mname: &Name, args: &[Arg], sp: Span) -> E {
        let Ty::Struct(id) = o.ty else { unreachable!() };
        let ifaces = self.structs[id as usize].ifaces.clone();
        let with = |c: &Checker, i: IfaceId| c.ifaces[i as usize].methods.iter().any(|(n, _)| *n == mname.text);
        if let Some(i) = ifaces.into_iter().find(|i| with(self, *i)) {
            // Çağrı arayüz üzerinden denetlenir; alıcının yeri (değiştiren yöntem) aynı kalır.
            return self.method_call_on(E { ty: Ty::Iface(i), ..o }, mname, args, sp);
        }
        if mname.text == "ondalık" && args.is_empty() {
            self.need(&o.ty, Need::Number, "'ondalık' yöntemi", mname.span);
            return Self::mk(EK::IntToFloat(Box::new(o)), Ty::Float, sp);
        }
        // Yöntemi bildiren tek arayüz varsa eksik olan odur.
        let found: Vec<IfaceId> = (0..self.ifaces.len() as IfaceId).filter(|i| with(self, *i)).collect();
        if let [i] = found[..] {
            self.need(&o.ty, Need::Iface(i), &format!("'{}' yöntemi", mname.text), mname.span);
            return self.param_method(o, mname, args, sp);
        }
        let tn = self.tn(&o.ty);
        let mut d = Diagnostic::error("T067", format!("'{tn}' tipinin '{}' yöntemi yok", mname.text), mname.span)
            .label(format!("'{tn}' tip parametresi: yöntemleri kısıtındaki arayüzlerden gelir"));
        if mname.text == "metin" {
            d = d.suggest("metne çevirmek için: \"{x}\"");
        }
        self.err(d);
        for a in args {
            let _ = self.expr(&a.value, None);
        }
        Self::mk(EK::Nil, Ty::Unknown, sp)
    }
}
