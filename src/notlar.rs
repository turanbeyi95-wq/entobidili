//! Dil sunucusunun bilgi kaynağı (öneri 040): denetçi bir adı çözdüğünde "bu yerdeki ad şu tanımdır, tipi budur" diye not alır.
//!
//! Adları çözen ikinci bir parça yoktur; olsaydı zamanla derleyiciden sapar, ad değiştirme programı sessizce bozardı.
//! `Checker::notes` boşken (olağan derleme) hiçbir şey tutulmaz.

use std::collections::{HashMap, HashSet};

use crate::agac::{Arg, FnDecl, Name, Param, Stmt};
use crate::denetci::{Checker, GKind, Item, ModuleId, PRELUDE};
use crate::hata::Span;
use crate::kutuphane::imzalar;
use crate::tip::{EnumId, FuncId, Ty};

/// Tanımın yeri: kaynak ve adın aralığı.
pub type Place = (u32, Span);

/// Adın gösterdiği şey.
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    At(Place),
    /// Yerleşik: alıcının tipi (yöntemse) ve adı.
    Native(Option<String>, String),
    Module(ModuleId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Variable,
    Constant,
    Function,
    Method,
    Field,
    Struct,
    Enum,
    Interface,
    Variant,
    Module,
    Type,
    Keyword,
}

/// Tamamlama önerisi.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub label: String,
    pub kind: Kind,
    pub detail: String,
    /// Alıcı `yok` olabilir: `.` yerine `?.` yazılır.
    pub chained: bool,
    /// Tanımı (açıklaması için).
    pub to: Option<To>,
}

#[derive(Clone, Default)]
pub struct Notes {
    /// En dış düzey adlar.
    items: HashMap<(ModuleId, String), Place>,
    /// Alan, yöntem, durum ve durumun alanları: (kaynak, sahibinin adının yeri, ad).
    members: HashMap<(u32, u32, String), Place>,
    params: HashMap<FuncId, Vec<(String, Place)>>,
    /// (kaynak, başlangıç) → (bitiş, tanım).
    pub uses: HashMap<(u32, u32), (u32, To)>,
    /// (kaynak, başlangıç) → o yerdeki adın tipi.
    pub types: HashMap<(u32, u32), String>,
    made: HashSet<(u32, u32, u32)>,
    /// Birlikte değişen adlar: arayüz yöntemi ile onu karşılayan yöntem.
    pub same: Vec<(Place, Place)>,
    /// Tamamlanacak yer: kaynak ve konum.
    pub probe: Option<(u32, u32)>,
    pub found: Option<Vec<Candidate>>,
}

impl Notes {
    pub fn item(&self, m: ModuleId, name: &str) -> Option<Place> {
        self.items.get(&(m, name.to_string())).copied()
    }

    /// En dış düzey ad ya da üye: başka dosyadan da kullanılabilir.
    pub fn is_member_or_item(&self, p: Place) -> bool {
        self.items.values().chain(self.members.values()).any(|x| *x == p)
    }

    fn member(&self, owner: Place, name: &str) -> Option<Place> {
        self.members.get(&(owner.0, owner.1.start, name.to_string())).copied()
    }

    /// Dosyanın en dış düzey tanımları ve üyeleri.
    fn collect(&mut self, prog: &[Stmt], src: u32, mid: ModuleId) {
        for s in prog {
            let name = match s {
                Stmt::Fn(d) => &d.name,
                Stmt::Struct(d) => {
                    self.own(src, &d.name, d.fields.iter().map(|f| &f.name).chain(d.methods.iter().map(|m| &m.name)));
                    &d.name
                }
                Stmt::Enum(d) => {
                    self.own(src, &d.name, d.variants.iter().map(|v| &v.name).chain(d.methods.iter().map(|m| &m.name)));
                    for v in &d.variants {
                        self.own(src, &v.name, v.fields.iter().map(|p| &p.name));
                    }
                    &d.name
                }
                Stmt::Interface(d) => {
                    self.own(src, &d.name, d.methods.iter().map(|m| &m.name));
                    &d.name
                }
                Stmt::Let { name, .. } => name,
                _ => continue,
            };
            self.items.entry((mid, name.text.clone())).or_insert((src, name.span));
            self.define(src, name);
        }
    }

    fn own<'a>(&mut self, src: u32, owner: &Name, names: impl Iterator<Item = &'a Name>) {
        for n in names {
            self.members.entry((src, owner.span.start, n.text.clone())).or_insert((src, n.span));
            self.define(src, n);
        }
    }

    /// Tanımın kendi yeri de bir kullanımdır.
    fn define(&mut self, src: u32, n: &Name) {
        self.uses.insert((src, n.span.start), (n.span.end, To::At((src, n.span))));
    }
}

impl Checker {
    pub(crate) fn note_program(&mut self, prog: &[Stmt], src: u32, mid: ModuleId) {
        if let Some(n) = &mut self.notes {
            n.collect(prog, src, mid);
        }
    }

    pub(crate) fn note_params(&mut self, fid: FuncId, d: &FnDecl) {
        let src = self.source;
        if let Some(n) = &mut self.notes {
            n.params.insert(fid, d.params.iter().map(|p: &Param| (p.name.text.clone(), (src, p.name.span))).collect());
        }
    }

    /// `sp`deki `name` adı `to`yu gösteriyor. Noktalı adda (`zaman.Tarih`) aralığın sonu alınır.
    pub(crate) fn mark(&mut self, name: &str, sp: Span, to: To) {
        let src = self.source;
        // Derleyicinin kendi adları `\0` ile başlar.
        if self.synth || name.starts_with('\0') {
            return;
        }
        if let Some(n) = &mut self.notes {
            n.uses.insert((src, tail(name, sp)), (sp.end, to));
        }
    }

    /// Bu aralıktaki adı derleyici kurdu (`yakala h` kollarında eşlenen `h`): yazarın adı değildir.
    pub(crate) fn note_made(&mut self, sp: Span) {
        let src = self.source;
        if let Some(n) = &mut self.notes {
            n.made.insert((src, sp.start, sp.end));
        }
    }

    /// Yerel ad: tanımı (`at`) ve bu yerdeki tipi.
    pub(crate) fn mark_local(&mut self, name: &str, sp: Span, at: Span) {
        let made = self.notes.as_ref().is_some_and(|n| n.made.contains(&(self.source, sp.start, sp.end)));
        if self.notes.is_some() && at != Span::default() && !made {
            self.mark(name, sp, To::At((self.source, at)));
        }
    }

    pub(crate) fn note_type(&mut self, name: &str, sp: Span, ty: &Ty) {
        if self.notes.is_none() || self.synth || ty.is_unknown() || name.starts_with('\0') {
            return;
        }
        // Bu dosyanın tipi modül adı olmadan yazılır.
        let own = format!("{}.", self.modules[self.cur() as usize].short);
        let (t, src) = (self.tn(ty).replace(&own, ""), self.source);
        // Genel gövde bir kez tip parametresiyle, sonra her örnekte denetlenir: yazarın gördüğü `T`dir.
        let instance = !self.type_env.is_empty() && self.type_env.iter().all(|(_, t)| self.param_of(t).is_none());
        let at = (src, tail(name, sp));
        let n = self.notes.as_mut().unwrap();
        if !instance || !n.types.contains_key(&at) {
            n.types.insert(at, t);
        }
    }

    /// Modülün en dış düzey adı.
    pub(crate) fn mark_item(&mut self, m: ModuleId, name: &str, sp: Span, item: &Item) {
        if self.notes.is_none() {
            return;
        }
        let at = match item {
            Item::Variant(e, _) => self.variant_place(*e, name),
            Item::GenericVariant(g, _) => {
                let g = &self.generics[*g as usize];
                let GKind::Enum(d) = &g.kind else { return };
                d.variants.iter().find(|v| v.name.text == name).map(|v| (g.source, v.name.span))
            }
            _ => self.notes.as_ref().unwrap().item(m, name),
        };
        if let Some(p) = at {
            self.mark(name, sp, To::At(p));
        }
    }

    /// Dizinin boyunda yazılan sabit.
    pub(crate) fn mark_place(&mut self, name: &str, sp: Span, m: ModuleId) {
        if let Some(p) = self.notes.as_ref().and_then(|n| n.item(m, name)) {
            self.mark(name, sp, To::At(p));
        }
    }

    /// Niteliksiz ad (`find` ile aynı sıra).
    pub(crate) fn mark_name(&mut self, name: &str, sp: Span, item: &Item) {
        if self.notes.is_some() {
            let m = if self.own_items().contains_key(name) { self.cur() } else { PRELUDE };
            self.mark_item(m, name, sp, item);
        }
    }

    fn variant_place(&self, e: EnumId, name: &str) -> Option<Place> {
        let info = &self.enums[e as usize];
        self.member_place(info.module, &info.name, name)
    }

    /// `owner` tipinin (`Kutu<tam>` → `Kutu`) üyesi.
    fn member_place(&self, m: ModuleId, owner: &str, name: &str) -> Option<Place> {
        let n = self.notes.as_ref()?;
        n.member(n.item(m, owner.split('<').next().unwrap_or(owner))?, name)
    }

    fn owner_of(&self, t: &Ty) -> Option<(ModuleId, String)> {
        Some(match t {
            Ty::Struct(id) | Ty::Bits(id, _) => (self.structs[*id as usize].module, self.structs[*id as usize].name.clone()),
            Ty::Enum(id) => (self.enums[*id as usize].module, self.enums[*id as usize].name.clone()),
            Ty::Iface(id) => (self.ifaces[*id as usize].module, self.ifaces[*id as usize].name.clone()),
            Ty::Device(t) => return self.owner_of(t),
            _ => return None,
        })
    }

    fn place_of_member(&self, t: &Ty, name: &str) -> Option<Place> {
        let (m, owner) = self.owner_of(t)?;
        self.member_place(m, &owner, name)
    }

    /// Tip parametresi: gövde şablon olarak denetlenirken `t`, tanımını taşıyan opak yapıdır.
    pub(crate) fn mark_param(&mut self, n: &Name, t: &Ty) {
        if self.notes.is_some()
            && let (Ty::Struct(id), Some(p)) = (t, self.param_of(t))
        {
            // Şablonun içinden çağrılan başka şablonun imzası da bu `T` ile çözülür; oradaki ad başkadır.
            let g = &self.generics[p.generic as usize];
            if g.source == self.source && within(g.span(), n.span) {
                let at = (g.source, self.structs[*id as usize].span);
                self.mark(&n.text, n.span, To::At(at));
            }
        }
    }

    /// `x.ad`: `x`in tipi `t`.
    pub(crate) fn mark_member(&mut self, t: &Ty, name: &Name) {
        self.mark_member_as(t, name, false);
    }

    /// `x.ad(…)`: aynı adlı alan fonksiyon değilse yerleşik yöntem çağrılıyordur (`baytlar` alanı ve `x.baytlar()`).
    pub(crate) fn mark_method(&mut self, t: &Ty, name: &Name) {
        self.mark_member_as(t, name, true);
    }

    fn mark_member_as(&mut self, t: &Ty, name: &Name, call: bool) {
        if self.notes.is_none() {
            return;
        }
        let data = call
            && match t {
                Ty::Struct(id) | Ty::Bits(id, _) => {
                    let s = &self.structs[*id as usize];
                    let field = s.fields.iter().find(|(n, _)| *n == name.text);
                    field.is_some_and(|(_, t)| !matches!(t, Ty::Func(_))) && !s.methods.iter().any(|(n, _)| *n == name.text)
                }
                _ => false,
            };
        let to = match self.place_of_member(t, &name.text).filter(|_| !data) {
            Some(p) => To::At(p),
            None => {
                // Tip parametresinin yöntemi kısıtındaki arayüzden gelir.
                if self.param_of(t).is_some() {
                    return;
                }
                To::Native(Some(self.tn(t)), name.text.clone())
            }
        };
        self.mark(&name.text, name.span, to);
    }

    pub(crate) fn mark_variant(&mut self, e: EnumId, name: &Name) {
        if self.notes.is_some()
            && let Some(p) = self.variant_place(e, &name.text)
        {
            self.mark(&name.text, name.span, To::At(p));
        }
    }

    /// `Çeşit.Durum(alan: x)`, `Yapı(alan: x)`, `f(ad: x)`.
    pub(crate) fn mark_variant_field(&mut self, e: EnumId, variant: &str, name: &Name) {
        let Some(owner) = self.notes.as_ref().and(self.variant_place(e, variant)) else { return };
        if let Some(p) = self.notes.as_ref().unwrap().member(owner, &name.text) {
            self.mark(&name.text, name.span, To::At(p));
        }
    }

    pub(crate) fn mark_args(&mut self, f: FuncId, args: &[Arg]) {
        for name in args.iter().filter_map(|a| a.name.as_ref()) {
            let p = self.notes.as_ref().and_then(|n| n.params.get(&f)?.iter().find(|(x, _)| *x == name.text).map(|x| x.1));
            if let Some(p) = p {
                self.mark(&name.text, name.span, To::At(p));
            }
        }
    }

    /// Kalıptaki `Şekil.` ya da `json.Değer.`.
    pub(crate) fn mark_qual(&mut self, q: &Name, e: EnumId) {
        if self.notes.is_none() {
            return;
        }
        let info = &self.enums[e as usize];
        let (m, name) = (info.module, info.name.split('<').next().unwrap_or("").to_string());
        let last = q.text.rsplit('.').next().unwrap_or("");
        if let Some(p) = self.notes.as_ref().unwrap().item(m, &name).filter(|_| last == name) {
            self.mark(&name, q.span, To::At(p));
        }
        if let Some((a, _)) = q.text.split_once('.') {
            let at = Span { start: q.span.start, end: q.span.start + a.len() as u32 };
            self.mark(a, at, To::Module(m));
        }
    }

    /// `uygula …` ve `<T: …>`: arayüzler ve yerleşik kısıtlar.
    pub(crate) fn probe_iface(&mut self, n: &Name) {
        if n.text.contains('.') || !self.probing(n.span) {
            return;
        }
        let mut out: Vec<Candidate> = Vec::new();
        for (b, _, about) in crate::kisit::BUILTIN {
            out.push(Candidate { label: b.into(), kind: Kind::Interface, detail: about.into(), chained: false, to: None });
        }
        for m in [self.cur(), PRELUDE] {
            let mut v: Vec<(String, Item)> =
                self.module_items(m).filter(|(_, v)| matches!(v, Item::Iface(_))).map(|(k, v)| (k.clone(), v.clone())).collect();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            out.extend(v.iter().map(|(k, it)| self.of_item(m, k, it)));
        }
        self.offer(out);
    }

    /// Tamamlanacak yer bir tip adıysa önerileri toplar; noktalı adda modülünkiler `member`da toplanır.
    pub(crate) fn probe_type(&mut self, n: &Name) -> bool {
        if let Some((head, _)) = n.text.split_once('.') {
            let at = Span { start: n.span.start, end: n.span.start + head.len() as u32 };
            if self.probing(at) {
                let v = self.module_candidates();
                self.offer(v);
            }
            return false;
        }
        if !self.probing(n.span) {
            return false;
        }
        self.probe_types(n.span);
        true
    }

    /// `owner`in `name` yöntemi arayüzünkini karşılıyor.
    pub(crate) fn note_conforms(&mut self, owner: &Ty, iface: &Ty, name: &str) {
        if self.notes.is_some()
            && let (Some(a), Some(b)) = (self.place_of_member(owner, name), self.place_of_member(iface, name))
        {
            self.notes.as_mut().unwrap().same.push((a, b));
        }
    }

    // ---- Tamamlama ----

    /// İmleç bu adın üzerinde mi (daha önce bulunmadıysa)?
    fn probing(&self, sp: Span) -> bool {
        self.notes.as_ref().is_some_and(|n| {
            n.found.is_none() && n.probe.is_some_and(|(s, p)| s == self.source && sp.start <= p && p <= sp.end) && !self.synth
        })
    }

    fn offer(&mut self, mut v: Vec<Candidate>) {
        v.retain(|c| !c.label.starts_with(['_', '\0', '<']));
        self.notes.as_mut().unwrap().found = Some(v);
    }

    fn of_item(&self, m: ModuleId, name: &str, it: &Item) -> Candidate {
        let (kind, detail) = match it {
            Item::Global(g) => {
                let g = &self.globals[*g as usize];
                (if g.constant { Kind::Constant } else { Kind::Variable }, self.tn(&g.ty))
            }
            Item::Func(f) => (Kind::Function, self.signature(*f)),
            Item::Struct(_) | Item::GenericStruct(_) => (Kind::Struct, "yapı".into()),
            Item::Enum(_) | Item::GenericEnum(_) => (Kind::Enum, "çeşit".into()),
            Item::Iface(_) => (Kind::Interface, "arayüz".into()),
            Item::Variant(e, _) => (Kind::Variant, self.enums[*e as usize].name.clone()),
            Item::GenericVariant(g, _) => (Kind::Variant, self.generics[*g as usize].name().to_string()),
            Item::GenericFn(_) => (Kind::Function, "genel fonksiyon".into()),
        };
        let to = self.notes.as_ref().and_then(|n| n.item(m, name)).map(To::At);
        Candidate { label: name.into(), kind, detail, chained: false, to }
    }

    /// `(a: tam, b: metin) -> tam`; yöntemde `öz` yazılmaz.
    fn signature(&self, f: FuncId) -> String {
        let s = &self.sigs[f as usize];
        let n = crate::dilim::visible(&s.param_names);
        let ps: Vec<String> =
            s.param_names[..n].iter().zip(&s.params).filter(|(p, _)| *p != "öz").map(|(p, t)| format!("{p}: {}", self.tn(t))).collect();
        let ret = if s.ret == Ty::Nil { String::new() } else { format!(" -> {}", self.tn(&s.ret)) };
        format!("({}){ret}", ps.join(", "))
    }

    /// İfadenin başındaki ad: görünen her şey.
    pub(crate) fn probe_names(&mut self, name: &str, sp: Span, expect: Option<&Ty>) {
        if name.starts_with('\0') || !self.probing(sp) {
            return;
        }
        let mut out: Vec<Candidate> = Vec::new();
        let mut seen = HashSet::new();
        // Beklenen çeşidin durumları önce.
        if let Some(Ty::Enum(e)) = expect.map(|t| if let Ty::Optional(t) = t { &**t } else { t }) {
            let info = &self.enums[*e as usize];
            let pre = if info.module == self.cur() || info.module == PRELUDE { String::new() } else { self.variant_prefix(*e) };
            for v in &info.variants {
                let label = format!("{pre}{}", v.name);
                seen.insert(label.clone());
                let to = self.variant_place(*e, &v.name).map(To::At);
                out.push(Candidate { label, kind: Kind::Variant, detail: info.name.clone(), chained: false, to });
            }
        }
        for (name, ty, constant, at) in self.visible_locals() {
            if seen.insert(name.clone()) {
                let kind = if constant { Kind::Constant } else { Kind::Variable };
                let to = (at != Span::default()).then_some(To::At((self.source, at)));
                out.push(Candidate { label: name, kind, detail: self.tn(&ty), chained: false, to });
            }
        }
        let cur = self.cur();
        for m in [cur, PRELUDE] {
            let mut items: Vec<(String, Item)> = self.module_items(m).map(|(k, v)| (k.clone(), v.clone())).collect();
            items.sort_by(|a, b| a.0.cmp(&b.0));
            for (k, it) in items {
                if seen.insert(k.clone()) {
                    out.push(self.of_item(m, &k, &it));
                }
            }
        }
        out.extend(self.module_candidates());
        // Aşağıda tanımlanan ve henüz denetlenmemiş değişkenler (fonksiyon gövdesi onlardan önce denetlenebilir).
        let mut later: Vec<(String, Place)> =
            self.notes.as_ref().unwrap().items.iter().filter(|(k, _)| k.0 == cur).map(|(k, p)| (k.1.clone(), *p)).collect();
        later.sort_by(|a, b| a.0.cmp(&b.0));
        for (label, p) in later {
            if seen.insert(label.clone()) {
                out.push(Candidate { label, kind: Kind::Variable, detail: String::new(), chained: false, to: Some(To::At(p)) });
            }
        }
        for n in imzalar::GLOBAL_NAMES {
            if seen.insert(n.to_string()) {
                let to = Some(To::Native(None, n.to_string()));
                out.push(Candidate { label: n.to_string(), kind: Kind::Function, detail: "yerleşik".into(), chained: false, to });
            }
        }
        for n in ["PI", "E"] {
            let to = Some(To::Native(None, n.to_string()));
            out.push(Candidate { label: n.into(), kind: Kind::Constant, detail: "ondalık".into(), chained: false, to });
        }
        for (k, _) in crate::sozcuk::KEYWORDS {
            out.push(Candidate { label: k.to_string(), kind: Kind::Keyword, detail: String::new(), chained: false, to: None });
        }
        self.offer(out);
    }

    /// `x.` ardından gelebilecekler.
    pub(crate) fn probe_members(&mut self, t: &Ty, sp: Span) {
        if t.is_unknown() || !self.probing(sp) {
            return;
        }
        let (t, chained) = match t {
            Ty::Optional(t) => (&**t, true),
            t => (t, false),
        };
        let mut out = self.members_of(t);
        out.iter_mut().for_each(|c| c.chained = chained);
        self.offer(out);
    }

    fn members_of(&self, t: &Ty) -> Vec<Candidate> {
        let mut out = Vec::new();
        let place = |n: &str| self.place_of_member(t, n).map(To::At);
        let native = |n: &str| Candidate {
            label: n.into(),
            kind: Kind::Method,
            detail: "yerleşik".into(),
            chained: false,
            to: Some(To::Native(Some(self.tn(t)), n.into())),
        };
        let mut user = |methods: &[(String, FuncId)]| {
            for (n, f) in methods {
                if self.method_visible(t, n, &self.sigs[*f as usize]) {
                    out.push(Candidate { label: n.clone(), kind: Kind::Method, detail: self.signature(*f), chained: false, to: place(n) });
                }
            }
        };
        match t {
            // Tip parametresinin yöntemleri kısıtından gelir.
            Ty::Struct(id) if self.param_of(t).is_some() => {
                let mut v: Vec<Candidate> = Vec::new();
                for i in &self.structs[*id as usize].ifaces {
                    v.extend(self.members_of(&Ty::Iface(*i)).into_iter().filter(|c| !matches!(c.to, Some(To::Native(..)))));
                }
                if self.param_of(t).is_some_and(|p| p.has(crate::kisit::Need::Number)) {
                    v.push(native("ondalık"));
                }
                return v;
            }
            Ty::Struct(id) | Ty::Bits(id, _) => {
                let s = &self.structs[*id as usize];
                user(&s.methods);
                for (i, (n, ft)) in s.fields.iter().enumerate().filter(|_| !s.is_set()) {
                    if !self.member_hidden(s.module, s.field_public.get(i).copied().unwrap_or(true)) {
                        out.push(Candidate { label: n.clone(), kind: Kind::Field, detail: self.tn(ft), chained: false, to: place(n) });
                    }
                }
                if *id == crate::tip::HATA_STRUCT {
                    out.extend(["mesaj", "neden", "iz"].map(native));
                }
                if s.bits.is_some() {
                    out.push(native("sayı"));
                }
                if s.bits.is_some() || s.layout.is_some() {
                    out.push(native("baytlar"));
                }
            }
            Ty::Enum(id) => user(&self.enums[*id as usize].methods),
            Ty::Iface(id) => {
                for (n, ft) in &self.ifaces[*id as usize].methods {
                    let detail = self.tn(&Ty::Func(ft.clone()));
                    out.push(Candidate { label: n.clone(), kind: Kind::Method, detail, chained: false, to: place(n) });
                }
            }
            Ty::Device(t) => return self.members_of(t),
            _ => {}
        }
        if self.is_error_type(t) && !out.iter().any(|c| c.label == "iz") {
            out.push(native("iz"));
        }
        for n in imzalar::method_names(t) {
            if !out.iter().any(|c| c.label == *n) {
                out.push(native(n));
            }
        }
        out
    }

    /// `modül.` ardından: açık adlar.
    pub(crate) fn probe_module(&mut self, m: ModuleId, sp: Span) {
        if !self.probing(sp) {
            return;
        }
        let mut items: Vec<(String, Item)> = self
            .module_items(m)
            .filter(|(k, v)| !matches!(v, Item::Variant(..) | Item::GenericVariant(..)) && self.is_public(m, k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));
        let v = items.iter().map(|(k, it)| self.of_item(m, k, it)).collect();
        self.offer(v);
    }

    /// `Çeşit.` ardından ve kalıplarda: durumlar.
    pub(crate) fn probe_variants(&mut self, names: Vec<(String, Vec<String>)>, owner: &str, e: Option<EnumId>, sp: Span) {
        if !self.probing(sp) {
            return;
        }
        let mut v: Vec<Candidate> = names
            .into_iter()
            .map(|(n, fields)| {
                let to = e.and_then(|e| self.variant_place(e, &n)).map(To::At);
                let detail = if fields.is_empty() { owner.to_string() } else { format!("{owner} ({})", fields.join(", ")) };
                Candidate { label: n, kind: Kind::Variant, detail, chained: false, to }
            })
            .collect();
        // Kalıpta durum modül adıyla da yazılır: `zaman.TarihHatası.…`.
        v.extend(self.module_candidates());
        self.offer(v);
    }

    pub(crate) fn probe_enum(&mut self, e: EnumId, sp: Span) {
        if self.probing(sp) {
            let info = self.enums[e as usize].clone();
            let names = info.variants.iter().map(|v| (v.name.clone(), v.fields.iter().map(|f| f.0.clone()).collect())).collect();
            self.probe_variants(names, &info.name, Some(e), sp);
        }
    }

    /// Yerleşimi yazılmış tipin adından sonra: `Başlık.yeni()`, `Başlık.boy`.
    pub(crate) fn probe_static(&mut self, id: crate::tip::StructId, name: &Name) {
        let t = self.struct_ty(id);
        let mut names = vec!["yeni", "boy", "baytlardan"];
        if matches!(t, Ty::Bits(..)) {
            names.push("sayıdan");
        }
        let owner = self.tn(&t);
        let to = |n: &str| To::Native(Some(owner.clone()), n.into());
        if names.contains(&name.text.as_str()) {
            self.mark(&name.text, name.span, to(&name.text));
        }
        if self.probing(name.span) {
            let one = |n: &&str| Candidate {
                label: n.to_string(),
                kind: if *n == "boy" { Kind::Constant } else { Kind::Method },
                detail: owner.clone(),
                chained: false,
                to: Some(to(n)),
            };
            let v = names.iter().map(one).collect();
            self.offer(v);
        }
    }

    /// `başlat` ile kurulan görevin tek yöntemi.
    pub(crate) fn probe_task(&mut self, sp: Span) {
        if self.probing(sp) {
            let one = Candidate { label: "sonuç".into(), kind: Kind::Method, detail: "görevin sonucu".into(), chained: false, to: None };
            self.offer(vec![one]);
        }
    }

    /// Genel `Hata` üzerindeki kalıp: hata tipleri.
    pub(crate) fn probe_error_types(&mut self, n: &Name) {
        if n.text.contains('.') || !self.probing(n.span) {
            return;
        }
        let mut out = Vec::new();
        for m in [self.cur(), PRELUDE] {
            let mut v: Vec<(String, Item)> = self
                .module_items(m)
                .filter(|(_, it)| match it {
                    Item::Struct(id) => *id != crate::tip::HATA_STRUCT && self.is_error_type(&Ty::Struct(*id)),
                    Item::Enum(id) => self.is_error_type(&Ty::Enum(*id)),
                    _ => false,
                })
                .map(|(k, it)| (k.clone(), it.clone()))
                .collect();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            out.extend(v.iter().map(|(k, it)| self.of_item(m, k, it)));
        }
        out.extend(self.module_candidates());
        self.offer(out);
    }

    fn module_candidates(&self) -> Vec<Candidate> {
        let one = |a| Candidate { label: a, kind: Kind::Module, detail: "modül".into(), chained: false, to: None };
        self.aliases().into_iter().map(one).collect()
    }

    /// Tip beklenen yer.
    pub(crate) fn probe_types(&mut self, sp: Span) {
        if !self.probing(sp) {
            return;
        }
        let mut out: Vec<Candidate> = Vec::new();
        for g in self.generics.iter().filter(|g| g.source == self.source && within(g.span(), sp)) {
            for t in g.type_params() {
                let to = Some(To::At((g.source, t.span)));
                out.push(Candidate { label: t.text.clone(), kind: Kind::Type, detail: "tip parametresi".into(), chained: false, to });
            }
        }
        for t in crate::denetci::BUILTIN_TYPES.iter().chain(&["dilim"]) {
            out.push(Candidate { label: t.to_string(), kind: Kind::Type, detail: "yerleşik tip".into(), chained: false, to: None });
        }
        for m in [self.cur(), PRELUDE] {
            let mut items: Vec<(String, Item)> = self
                .module_items(m)
                .filter(|(_, v)| {
                    matches!(v, Item::Struct(_) | Item::Enum(_) | Item::Iface(_) | Item::GenericStruct(_) | Item::GenericEnum(_))
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            items.sort_by(|a, b| a.0.cmp(&b.0));
            for (k, it) in items {
                out.push(self.of_item(m, &k, &it));
            }
        }
        out.extend(self.module_candidates());
        // `Hata` hem yerleşiktir hem giriş modülünde tanımlıdır.
        let mut seen = HashSet::new();
        out.retain(|c| seen.insert(c.label.clone()));
        self.offer(out);
    }
}

fn within(outer: Span, inner: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// Tanımı kaynakta olmayan tip ve kısıt adları.
pub fn is_builtin_type(n: &str) -> bool {
    crate::denetci::BUILTIN_TYPES.contains(&n)
        || ["dilim", "bellek", "aygıt", "bit"].contains(&n)
        || crate::kisit::BUILTIN.iter().any(|b| b.0 == n)
}

fn tail(name: &str, sp: Span) -> u32 {
    if (sp.end - sp.start) as usize > name.len() { sp.end - name.len() as u32 } else { sp.start }
}
