//! Öneri 005, 4.4: yerler ve dışlayıcılık. Bir yer (yerel ya da küresel kök + alan/indis zinciri) için
//! erişim yolu, iki yolun örtüşmesi ve bir ödünç sürerken gövdede aynı yere ödünç dışı erişimin aranması.
//!
//! Erişim birimi: kökten ilk indise kadar alan zinciri. İndisli erişim bütün koleksiyona erişimdir
//! (`d[0]` ile `d[1]` örtüşür; Swift SE-0176 de böyle sayar), ayrı alanlar ayrı yerlerdir (`p.x`, `p.y`).

use std::collections::{HashMap, HashSet};

use crate::hata::Span;
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Root {
    Local(LocalId),
    Global(GlobalId),
}

/// Kök ve ilk indise kadar alan sıraları.
pub type Place = (Root, Vec<u32>);

/// Yerin kökü ve erişim yolu (ilk indise kadar alan sıraları). Yer değilse `None`.
pub fn place_path(e: &E) -> Option<(Root, Vec<u32>)> {
    let mut path = Vec::new();
    let root = walk(e, &mut path)?;
    path.reverse();
    // İlk indisten sonrası aynı koleksiyonun içidir: yol orada kesilir.
    if let Some(cut) = path.iter().position(|s| *s == INDEX) {
        path.truncate(cut);
    }
    Some((root, path))
}

const INDEX: u32 = u32::MAX;

fn walk(e: &E, path: &mut Vec<u32>) -> Option<Root> {
    match &e.kind {
        EK::Local(id) => Some(Root::Local(*id)),
        EK::Global(g) => Some(Root::Global(*g)),
        EK::Field(x, i) => {
            path.push(*i);
            walk(x, path)
        }
        EK::Index(x, _, IndexKind::Array | IndexKind::Map) => {
            path.push(INDEX);
            walk(x, path)
        }
        EK::Unwrap(x) | EK::Upcast(x) => walk(x, path),
        _ => None,
    }
}

/// Yer, bir yerelin kendisiyse (alanı ya da öğesi değil) o yerel.
fn whole_local(e: &E) -> Option<LocalId> {
    match &e.kind {
        EK::Local(id) => Some(*id),
        EK::Unwrap(x) | EK::Upcast(x) => whole_local(x),
        _ => None,
    }
}

/// İki yol örtüşür mü: aynı kök ve biri ötekinin önü.
pub fn overlaps(a: &(Root, Vec<u32>), b: &(Root, Vec<u32>)) -> bool {
    a.0 == b.0 && {
        let n = a.1.len().min(b.1.len());
        a.1[..n] == b.1[..n]
    }
}

/// Ödünç (`her değiştir`, `değiştir m = …`) sürerken gövdede `borrowed` yoluyla örtüşen, ödünç adı
/// dışından yapılan erişimler. `uses`: ödünç adının açıldığı ifadelerin konumları (bunlar serbesttir).
/// `writes`: ada bütün olarak yazılan değerlerin konumları (`değiştir m = x` iken `m = 5`, `x`e yazan deyimdir).
pub fn foreign_accesses(body: &[S], borrowed: &(Root, Vec<u32>), uses: &HashSet<(u32, u32)>, writes: &HashSet<(u32, u32)>) -> Vec<Span> {
    let mut v = Visit { borrowed, uses, writes, out: Vec::new(), used: false };
    v.stmts(body);
    v.out
}

/// Ödünç adının son kullanıldığı deyimin sırası (ödünç orada biter; sonrası serbest). Hiç yoksa `None`.
pub fn last_use(body: &[S], borrowed: &(Root, Vec<u32>), uses: &HashSet<(u32, u32)>, writes: &HashSet<(u32, u32)>) -> Option<usize> {
    body.iter().rposition(|s| {
        let mut v = Visit { borrowed, uses, writes, out: Vec::new(), used: false };
        v.stmt(s);
        v.used
    })
}

struct Visit<'a> {
    borrowed: &'a (Root, Vec<u32>),
    uses: &'a HashSet<(u32, u32)>,
    writes: &'a HashSet<(u32, u32)>,
    out: Vec<Span>,
    /// Ödünç adının bir açılımı görüldü mü?
    used: bool,
}

impl Visit<'_> {
    fn stmts(&mut self, b: &[S]) {
        for s in b {
            self.stmt(s);
        }
    }

    fn root_write(&mut self, r: Root, e: &E) {
        if self.writes.contains(&(e.span.start, e.span.end)) {
            self.used = true;
        } else if r == self.borrowed.0 {
            self.out.push(e.span);
        }
    }

    fn stmt(&mut self, s: &S) {
        match s {
            S::Let(_, e) | S::Expr(e) => self.expr(e),
            S::SetLocal(id, e) => {
                self.root_write(Root::Local(*id), e);
                self.expr(e);
            }
            S::SetGlobal(g, e) => {
                self.root_write(Root::Global(*g), e);
                self.expr(e);
            }
            S::SetIndex(a, b, c, _) => {
                self.expr(a);
                self.expr(b);
                self.expr(c);
            }
            S::SetField(a, i, b) => {
                // Yazılan yer alandır, bütün yapı değil: ayrı alanlar ayrı yerlerdir.
                self.expr(&E { kind: EK::Field(Box::new(a.clone()), *i), ty: b.ty.clone(), span: a.span });
                self.expr(b);
            }
            S::If(arms, other) => {
                for (c, b) in arms {
                    self.expr(c);
                    self.stmts(b);
                }
                if let Some(b) = other {
                    self.stmts(b);
                }
            }
            S::While(c, b) => {
                self.expr(c);
                self.stmts(b);
            }
            S::Loop(b, _) | S::Block(b) => self.stmts(b),
            S::ForRange { lo, hi, body, .. } => {
                self.expr(lo);
                self.expr(hi);
                self.stmts(body);
            }
            S::ForArray { arr: x, body, .. } | S::ForStr { s: x, body, .. } | S::ForMap { map: x, body, .. } => {
                self.expr(x);
                self.stmts(body);
            }
            S::Break | S::Continue | S::Return(None) => {}
            S::Return(Some(e)) => self.expr(e),
            S::Match { subject, arms, default, .. } => {
                self.expr(subject);
                for (_, b) in arms {
                    self.stmts(b);
                }
                if let Some(b) = default {
                    self.stmts(b);
                }
            }
            S::CallSplit { call, ok, err, .. } => {
                self.expr(call);
                self.stmts(ok);
                self.stmts(err);
            }
        }
    }

    fn expr(&mut self, e: &E) {
        if self.uses.contains(&(e.span.start, e.span.end)) && place_path(e).is_some() {
            // Ödünç adının kendisi; içindeki gizli indisler yerel, başka erişim yok.
            self.used = true;
            return;
        }
        if let Some(p) = place_path(e) {
            if overlaps(&p, self.borrowed) {
                // Yerin bir parçası ödünç adıyla başlıyorsa (x.alan) serbesttir: tabana in.
                if !self.contains_use(e) {
                    self.out.push(e.span);
                    return;
                }
                self.used = true;
            } else {
                // Örtüşmeyen yer: yalnız indis ifadeleri incelenir.
                self.index_exprs(e);
                return;
            }
        }
        match &e.kind {
            EK::Int(_) | EK::Float(_) | EK::Str(_) | EK::Bool(_) | EK::Nil | EK::Global(_) | EK::FuncRef(_) | EK::Local(_) => {}
            EK::Unary(_, x)
            | EK::IntToFloat(x)
            | EK::Fit(x)
            | EK::Cut(x)
            | EK::Recast(x)
            | EK::FitBits(x, _)
            | EK::ToStr(x)
            | EK::Field(x, _)
            | EK::Tag(x)
            | EK::VariantField(x, ..)
            | EK::Upcast(x)
            | EK::Wrap(x)
            | EK::Unwrap(x) => self.expr(x),
            EK::Bin(_, a, b) | EK::And(a, b) | EK::Or(a, b) | EK::Coalesce(a, b) | EK::Range(a, b, _) | EK::Index(a, b, _) => {
                self.expr(a);
                self.expr(b);
            }
            EK::Interp(xs)
            | EK::Call(_, xs)
            | EK::Native(_, xs)
            | EK::Array(xs)
            | EK::NewStruct(_, xs)
            | EK::NewVariant(_, _, xs)
            | EK::Closure(_, xs) => xs.iter().for_each(|x| self.expr(x)),
            EK::CallValue(x, xs) | EK::CallIface(x, _, _, xs) => {
                self.expr(x);
                xs.iter().for_each(|x| self.expr(x));
            }
            EK::Map(kv) => kv.iter().for_each(|(k, v)| {
                self.expr(k);
                self.expr(v);
            }),
            EK::OptChain(_, a, b) => {
                self.expr(a);
                self.expr(b);
            }
            EK::Seq(ss, x) => {
                self.stmts(ss);
                self.expr(x);
            }
        }
    }

    /// Yer zincirinde ödünç adının açıldığı bir düğüm var mı?
    fn contains_use(&self, e: &E) -> bool {
        if self.uses.contains(&(e.span.start, e.span.end)) {
            return true;
        }
        match &e.kind {
            EK::Field(x, _) | EK::Index(x, _, _) | EK::Unwrap(x) | EK::Upcast(x) => self.contains_use(x),
            _ => false,
        }
    }

    fn index_exprs(&mut self, e: &E) {
        match &e.kind {
            EK::Field(x, _) | EK::Unwrap(x) | EK::Upcast(x) => self.index_exprs(x),
            EK::Index(x, i, _) => {
                self.index_exprs(x);
                self.expr(i);
            }
            _ => {}
        }
    }
}

/// Bir fonksiyonun (çağırdıklarıyla birlikte) yazabileceği küreseller. `all`: bilinmeyen bir çağrı
/// (fonksiyon değeri, arayüz) var, her küresele yazabilir sayılır.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlobalWrites {
    pub all: bool,
    pub set: Vec<GlobalId>,
}

impl GlobalWrites {
    pub fn may_write(&self, g: GlobalId) -> bool {
        self.all || self.set.contains(&g)
    }
}

/// Öneri 005, 4.3: okunur argümanın kökü küresel bir değişkense, çağrılan fonksiyon o küresele yazabiliyorsa
/// argüman paylaşılır (anlık görüntü). Bu analiz yazamayan çağrılarda paylaşımı (ve sonraki yazmada tam kopyayı)
/// kaldırır. Sabit noktaya kadar çağrı grafiği üzerinde yayılır.
pub fn global_writes(ck: &crate::denetci::Checker) -> Vec<GlobalWrites> {
    let n = ck.funcs.len();
    let mut direct: Vec<GlobalWrites> = vec![GlobalWrites::default(); n];
    let mut callees: Vec<Vec<FuncId>> = vec![Vec::new(); n];
    for (fid, f) in ck.funcs.iter().enumerate() {
        let Some(f) = f else { continue };
        let mut s = WriteScan::new(ck);
        s.stmts(&f.body);
        direct[fid] = s.out;
        callees[fid] = s.callees;
    }
    let mut w = direct.clone();
    loop {
        let mut changed = false;
        for fid in 0..n {
            let mut cur = w[fid].clone();
            for &c in &callees[fid] {
                let Some(cw) = w.get(c as usize) else {
                    cur.all = true;
                    continue;
                };
                cur.all |= cw.all;
                for g in &cw.set {
                    if !cur.set.contains(g) {
                        cur.set.push(*g);
                    }
                }
            }
            if cur != w[fid] {
                w[fid] = cur;
                changed = true;
            }
        }
        if !changed {
            return w;
        }
    }
}

/// `öz`ü bütünüyle değiştirebilen yöntemler: `öz`ü `değiştir` argümanı yapan, `değiştir k = öz` ile adlandırıp `k`ye yazan ya da
/// böyle bir yöntemi `öz` üzerinde çağıran. Bunlarda `öz` ödünç tutamaç sayılmaz, `değiştir` parametresi gibi çağırana geri yazılır.
pub fn replaces_self(ck: &crate::denetci::Checker) -> Vec<bool> {
    let method = |f: usize| ck.sigs.get(f).is_some_and(|s| is_method(s) && s.inout.first() == Some(&true));
    let mut out = vec![false; ck.funcs.len()];
    let mut through: Vec<(usize, FuncId)> = Vec::new();
    for (fid, f) in ck.funcs.iter().enumerate() {
        let Some(f) = f else { continue };
        if !method(fid) {
            continue;
        }
        let mut s = WriteScan::new(ck);
        s.stmts(&f.body);
        for (_, via) in s.whole.iter().filter(|(id, _)| *id == 0) {
            match via {
                Some(g) => through.push((fid, *g)),
                None => out[fid] = true,
            }
        }
    }
    loop {
        let n = out.iter().filter(|x| **x).count();
        for (f, g) in &through {
            out[*f] |= out.get(*g as usize).copied().unwrap_or(true);
        }
        if out.iter().filter(|x| **x).count() == n {
            return out;
        }
    }
}

fn is_method(s: &crate::denetci::FnSig) -> bool {
    s.param_names.first().is_some_and(|n| n == "öz")
}

/// Öneri 005, 4.9: `her x d içinde` gövdesi `d`'nin köküne yazabilir mi? Yazamıyorsa döngü değişkeni öğeyi
/// paylaşım biti kurmadan ödünç alır (değişken okunurdur, ondan kopya hemen alınır). Yerel kökte gövdedeki
/// doğrudan yazmalar, küresel kökte ayrıca çağrılanların yazabildikleri (`gw`) ve bilinmeyen çağrılar sayılır.
pub fn body_writes(ck: &crate::denetci::Checker, body: &[S], root: Root, gw: &[GlobalWrites]) -> bool {
    let mut s = WriteScan::new(ck);
    s.stmts(body);
    s.writes(root, gw)
}

/// `h.al(k)` ve `d.al(i)`: kap ve anahtar.
pub fn got_from(e: &E) -> Option<(&E, &E)> {
    match &e.kind {
        EK::Native(n, args) if matches!(Native::ALL[*n as usize], Native::HaritaAl | Native::DiziAl) => Some((&args[0], &args[1])),
        _ => None,
    }
}

/// Öğelerinin hepsi yazılı sayı ya da mantık olan dizinin öğeleri (64 bit yazılışıyla). Yalnız okunuyorsa her seferinde kurulmaz:
/// sabit olarak programın içinde durur. Yalnız adlı yerele uygulanır: adsız diziyi yöntem yerinde değiştirebilir (`[3, 1].sil(0)`).
pub fn table_items(e: &E) -> Option<Vec<i64>> {
    let (EK::Array(xs), Ty::Array(t, _)) = (&e.kind, &e.ty) else { return None };
    let word = |x: &E| match x.kind {
        _ if x.ty != **t => None,
        EK::Int(v) => Some(v),
        EK::Float(v) => Some(v.to_bits() as i64),
        EK::Bool(v) => Some(v as i64),
        _ => None,
    };
    if xs.is_empty() { None } else { xs.iter().map(word).collect() }
}

/// Bir fonksiyonda kopyası çıkarılmadan kaynağından okunabilecek yereller: `sabit y = tablo[k]`, `sabit h = yapı.alan`.
///
/// Kural: `y` yalnız kurulduğu blokta ve yalnız okunur; `y`nin son geçtiği deyime kadar (o deyim dahil) kaynağın yolu ile örtüşen
/// yazma, `değiştir` ve küresel kaynakta ona yazabilen ya da bilinmeyen çağrı yoktur. O zaman kopya ile kaynak ayırt edilemez.
/// Kaynak da ödünçse (`sabit r = p.a`, `sabit y = r.b`) yol asıl köke kadar açılır: `r` artık geçmese de `p.a` değişemez.
pub struct Lends {
    /// Yerelin gövdedeki okunma sayısı; birden çok kurulan ya da yeniden yazılan yerel burada yoktur.
    reads: HashMap<LocalId, usize>,
    /// Ödünç yereller ve kaynaklarının kökten yolu.
    from: HashMap<LocalId, Place>,
}

impl Lends {
    pub fn new(ck: &crate::denetci::Checker, body: &[S]) -> Lends {
        let mut s = WriteScan::new(ck);
        s.stmts(body);
        let (mut lets, mut reads) = (HashMap::new(), HashMap::new());
        s.lets.iter().for_each(|l| *lets.entry(*l).or_insert(0) += 1);
        s.reads.iter().for_each(|l| *reads.entry(*l).or_insert(0) += 1);
        reads.retain(|l, _| lets.get(l) == Some(&1) && !s.locals.contains(l));
        Lends { reads, from: HashMap::new() }
    }

    pub fn count(&self) -> usize {
        self.from.len()
    }

    /// Programın içindeki sabit tabloyu gösteren yerel: yazılmıyorsa kaynağı kendisidir, değişmez.
    pub fn lend_table(&mut self, id: LocalId) -> bool {
        let ok = self.reads.contains_key(&id);
        if ok {
            self.from.insert(id, (Root::Local(id), Vec::new()));
        }
        ok
    }

    pub fn is_lent(&self, id: LocalId) -> bool {
        self.from.contains_key(&id)
    }

    /// `Let(id, e)` ödünç olabilir mi? `rest`: bloğun ondan sonraki deyimleri. Olursa kaynağını not eder.
    pub fn lend(&mut self, ck: &crate::denetci::Checker, gw: &[GlobalWrites], id: LocalId, e: &E, rest: &[S]) -> bool {
        let (Some(mut left), Some((root, path))) = (self.reads.get(&id).copied(), place_path(got_from(e).map_or(e, |(x, _)| x))) else {
            return false;
        };
        let src = match root {
            Root::Local(r) if self.from.contains_key(&r) => {
                let (g, mut p) = self.from[&r].clone();
                p.extend(path);
                (g, p)
            }
            _ => (root, path),
        };
        for s in rest {
            if left == 0 {
                break;
            }
            let mut w = WriteScan::new(ck);
            w.stmt(s);
            left -= w.reads.iter().filter(|l| **l == id).count();
            let global = matches!(src.0, Root::Global(_)) && w.writes_in_calls(src.0, gw);
            if global || w.writes.iter().any(|p| overlaps(p, &src)) {
                return false;
            }
        }
        // Kalan okuma bloğun dışındadır.
        if left > 0 {
            return false;
        }
        self.from.insert(id, src);
        true
    }
}

/// `e` değerlendirilirken `root` değişebilir mi (`x + f(değiştir x)`)?
pub fn expr_writes(ck: &crate::denetci::Checker, e: &E, root: Root, gw: &[GlobalWrites]) -> bool {
    let mut s = WriteScan::new(ck);
    s.expr(e);
    s.writes(root, gw)
}

/// Küresel bir yere erişim yolu: (küresel, ilk indise kadar alan sıraları).
pub type GPath = (GlobalId, Vec<u32>);

pub fn gpath_overlaps(a: &GPath, b: &GPath) -> bool {
    a.0 == b.0 && {
        let n = a.1.len().min(b.1.len());
        a.1[..n] == b.1[..n]
    }
}

/// Yerin kaynaktaki adı: `dünya.oyuncular`.
pub fn place_name(ck: &crate::denetci::Checker, p: &GPath) -> String {
    let info = &ck.globals[p.0 as usize];
    let (mut name, mut ty) = (info.name.clone(), info.ty.clone());
    for i in &p.1 {
        while let Ty::Optional(t) = ty {
            ty = (*t).clone();
        }
        let Ty::Struct(s) = ty else { break };
        let (n, t) = &ck.structs[s as usize].fields[*i as usize];
        name = format!("{name}.{n}");
        ty = t.clone();
    }
    name
}

pub fn loan_message(held: &str, want: &str) -> String {
    format!(
        "dışlayıcılık ihlali: '{held}' şu anda başka bir yerde değiştiriliyor ('değiştir' erişimi sürüyor); buradan '{want}' kullanılamaz"
    )
}

/// Geri çağrı ya da başka fonksiyon çalıştırabilen bir ifade.
struct CallSite {
    span: Span,
    /// Çağrılan bilinmiyor mu (fonksiyon değeri, arayüz yöntemi)?
    all: bool,
    callees: Vec<FuncId>,
    /// Çağrı süresince `değiştir` erişiminde olan küresel yerler (argüman, alıcı).
    loans: Vec<GPath>,
}

/// Öneri 005, 4.4: küresel yerlerin çalışma anı dışlayıcılığı. Bir ödünç başkasına ancak bir çağrı
/// sürerken görünür; işaret yalnız çağrılanın örtüşen bir yere dokunabildiği çağrıların etrafına konur,
/// denetim yalnız böyle ödünç verilebilen yerlerin erişimlerine. Ötekiler bedel ödemez.
#[derive(Default)]
pub struct Loans {
    /// (fonksiyon, çağrı konumu) → çağrı süresince işaretlenecek yerler.
    pub sites: std::collections::HashMap<(FuncId, u32, u32), Vec<GPath>>,
    /// (fonksiyon, küresel düğümünün konumu) → erişim yolu (aynı konum birden çoksa ortak ön ek).
    pub access: std::collections::HashMap<(FuncId, u32, u32), GPath>,
    contested: Vec<GPath>,
    /// Kabuk: sonraki girdi, derlenmiş fonksiyonun dokunduğu yeri ödünç verebilir; hepsi denetlenir.
    every: bool,
}

impl Loans {
    pub fn checked(&self, p: &GPath) -> bool {
        self.every || self.contested.iter().any(|c| gpath_overlaps(c, p))
    }
}

/// Gövdedeki çağrıların konumları (denetçi, blok süren ödüncü bunlara bağlar).
pub fn call_spans(ck: &crate::denetci::Checker, body: &[S]) -> Vec<Span> {
    let mut s = WriteScan::new(ck);
    s.stmts(body);
    s.sites.into_iter().map(|c| c.span).collect()
}

pub fn loans(ck: &crate::denetci::Checker) -> Loans {
    let n = ck.funcs.len();
    let mut out = Loans { every: ck.repl, ..Default::default() };
    let mut touch: Vec<Vec<GPath>> = vec![Vec::new(); n];
    let mut all = vec![false; n];
    let mut callees: Vec<Vec<FuncId>> = vec![Vec::new(); n];
    let mut sites = Vec::new();
    // Değer olarak dolaşabilen fonksiyonlar: bilinmeyen çağrı bunlardan birine gider.
    let mut escaped: HashSet<FuncId> = HashSet::new();
    let methods = ck.structs.iter().map(|s| (&s.ifaces, &s.methods)).chain(ck.enums.iter().map(|e| (&e.ifaces, &e.methods)));
    for (ifaces, ms) in methods {
        if !ifaces.is_empty() {
            escaped.extend(ms.iter().map(|m| m.1));
        }
    }
    for (fid, f) in ck.funcs.iter().enumerate() {
        let Some(f) = f else { continue };
        let mut s = WriteScan::new(ck);
        s.stmts(&f.body);
        for (p, sp) in s.touch {
            let key = (fid as FuncId, sp.start, sp.end);
            out.access
                .entry(key)
                .and_modify(|old| {
                    let k = old.1.iter().zip(&p.1).take_while(|(a, b)| a == b).count();
                    old.1.truncate(k);
                })
                .or_insert_with(|| p.clone());
            if !touch[fid].contains(&p) {
                touch[fid].push(p);
            }
        }
        all[fid] = s.out.all;
        callees[fid] = s.callees;
        escaped.extend(s.escaped);
        for mut c in s.sites {
            if let Some(v) = ck.block_loans.get(&(f.source, c.span.start, c.span.end)) {
                c.loans.extend(v.iter().cloned());
            }
            if !c.loans.is_empty() {
                sites.push((fid as FuncId, c));
            }
        }
    }
    if sites.is_empty() {
        return out;
    }
    // Çağrılanlara sabit noktaya dek yayılır.
    loop {
        let mut changed = false;
        for fid in 0..n {
            for i in 0..callees[fid].len() {
                let c = callees[fid][i] as usize;
                if c >= n || c == fid {
                    continue;
                }
                if all[c] && !all[fid] {
                    all[fid] = true;
                    changed = true;
                }
                for j in 0..touch[c].len() {
                    if !touch[fid].contains(&touch[c][j]) {
                        let p = touch[c][j].clone();
                        touch[fid].push(p);
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    for (fid, c) in sites {
        let unknown = c.all || c.callees.iter().any(|f| all.get(*f as usize).copied().unwrap_or(true));
        for l in c.loans {
            let hits = |f: &FuncId| touch.get(*f as usize).is_none_or(|t| t.iter().any(|p| gpath_overlaps(p, &l)));
            if !(c.callees.iter().any(hits) || unknown && (out.every || escaped.iter().any(hits))) {
                continue;
            }
            if !out.contested.contains(&l) {
                out.contested.push(l.clone());
            }
            let v = out.sites.entry((fid, c.span.start, c.span.end)).or_default();
            if !v.contains(&l) {
                v.push(l);
            }
        }
    }
    out
}

struct WriteScan<'a> {
    ck: &'a crate::denetci::Checker,
    out: GlobalWrites,
    callees: Vec<FuncId>,
    /// Bütün olarak yazılan ya da `değiştir` verilen yereller; alıcı olarak verildiyse çağrılan yöntem.
    whole: Vec<(LocalId, Option<FuncId>)>,
    /// Yazılan yerel kökler.
    locals: Vec<LocalId>,
    /// Dokunulan (okunan ya da yazılan) küresel yerler ve kök düğümünün konumu.
    touch: Vec<(GPath, Span)>,
    /// Okunan `sabit` küreseller (yalnız görev denetimi kullanır).
    consts: Vec<GlobalId>,
    /// Değer olarak alınan fonksiyonlar.
    escaped: Vec<FuncId>,
    sites: Vec<CallSite>,
    /// Yazılan ya da `değiştir` verilen yerler, yollarıyla (yalnız `Lends` kullanır).
    writes: Vec<Place>,
    /// Okunan yereller, her okuma için bir kez (yalnız `Lends` kullanır).
    reads: Vec<LocalId>,
    /// `Let` ile kurulan yereller (yalnız `Lends` kullanır).
    lets: Vec<LocalId>,
    /// Çağrılan arayüz yöntemleri ve `çık` (yalnız görev denetimi kullanır).
    iface_calls: Vec<(IfaceId, u32)>,
    exits: bool,
    outside: Vec<&'static str>,
}

impl<'a> WriteScan<'a> {
    /// Çağrılanlardan biri ya da bilinmeyen bir çağrı küresele yazabilir mi?
    fn writes_in_calls(&self, root: Root, gw: &[GlobalWrites]) -> bool {
        let Root::Global(g) = root else { return false };
        self.ck.globals.get(g as usize).is_none_or(|i| !i.constant)
            && (self.out.all || self.callees.iter().any(|f| gw.get(*f as usize).is_none_or(|w| w.may_write(g))))
    }

    fn writes(&self, root: Root, gw: &[GlobalWrites]) -> bool {
        match root {
            Root::Local(id) => self.locals.contains(&id),
            Root::Global(g) => {
                self.ck.globals.get(g as usize).is_none_or(|i| !i.constant)
                    && (self.out.may_write(g) || self.callees.iter().any(|f| gw.get(*f as usize).is_none_or(|w| w.may_write(g))))
            }
        }
    }

    fn new(ck: &'a crate::denetci::Checker) -> WriteScan<'a> {
        WriteScan {
            ck,
            out: GlobalWrites::default(),
            callees: Vec::new(),
            whole: Vec::new(),
            locals: Vec::new(),
            consts: Vec::new(),
            touch: Vec::new(),
            escaped: Vec::new(),
            sites: Vec::new(),
            writes: Vec::new(),
            reads: Vec::new(),
            lets: Vec::new(),
            iface_calls: Vec::new(),
            exits: false,
            outside: Vec::new(),
        }
    }

    /// `e` (ve `field` verilmişse onun o alanı) küresel bir yerse erişimi kaydeder; yalnız indisleri yürür.
    fn touch_place(&mut self, e: &E, field: Option<u32>) -> bool {
        let mut path = Vec::new();
        path.extend(field);
        let Some(Root::Global(g)) = walk(e, &mut path) else { return false };
        path.reverse();
        if let Some(cut) = path.iter().position(|s| *s == INDEX) {
            path.truncate(cut);
        }
        let mut n = e;
        loop {
            match &n.kind {
                EK::Field(x, _) | EK::Unwrap(x) | EK::Upcast(x) => n = x,
                EK::Index(x, i, _) => {
                    self.expr(i);
                    n = x;
                }
                _ => break,
            }
        }
        if !self.ck.globals.get(g as usize).is_some_and(|i| i.constant) {
            self.touch.push(((g, path), n.span));
        } else if !self.consts.contains(&g) {
            self.consts.push(g);
        }
        true
    }

    fn loan(&self, e: &E, to: &mut Vec<GPath>) {
        if let Some((Root::Global(g), p)) = place_path(e) {
            to.push((g, p));
        }
    }

    fn place(&mut self, e: &E) {
        self.writes.extend(place_path(e));
        match place_path(e) {
            Some((Root::Global(g), _)) if !self.out.set.contains(&g) => self.out.set.push(g),
            Some((Root::Local(id), _)) if !self.locals.contains(&id) => self.locals.push(id),
            _ => {}
        }
    }

    fn stmts(&mut self, b: &[S]) {
        for s in b {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &S) {
        match s {
            S::Let(id, e) => {
                self.lets.push(*id);
                self.expr(e);
            }
            S::Expr(e) | S::Return(Some(e)) => self.expr(e),
            S::SetLocal(id, e) => {
                self.writes.push((Root::Local(*id), Vec::new()));
                if !self.locals.contains(id) {
                    self.locals.push(*id);
                }
                self.whole.push((*id, None));
                self.expr(e);
            }
            S::SetGlobal(g, e) => {
                self.writes.push((Root::Global(*g), Vec::new()));
                if !self.out.set.contains(g) {
                    self.out.set.push(*g);
                }
                self.touch.push(((*g, Vec::new()), Span::default()));
                self.expr(e);
            }
            S::SetIndex(a, b, c, _) => {
                self.place(a);
                self.expr(a);
                self.expr(b);
                self.expr(c);
            }
            S::SetField(a, i, b) => {
                self.place(a);
                // Yazılan yer alandır: `place`in eklediği yol uzar.
                if place_path(a).is_some() {
                    self.writes.pop();
                    self.writes.extend(place_path(&E { kind: EK::Field(Box::new(a.clone()), *i), ty: b.ty.clone(), span: a.span }));
                }
                if !self.touch_place(a, Some(*i)) {
                    self.expr(a);
                }
                self.expr(b);
            }
            S::If(arms, other) => {
                for (c, b) in arms {
                    self.expr(c);
                    self.stmts(b);
                }
                if let Some(b) = other {
                    self.stmts(b);
                }
            }
            S::While(c, b) => {
                self.expr(c);
                self.stmts(b);
            }
            S::Loop(b, _) | S::Block(b) => self.stmts(b),
            S::ForRange { lo, hi, body, .. } => {
                self.expr(lo);
                self.expr(hi);
                self.stmts(body);
            }
            S::ForArray { arr: x, body, .. } | S::ForStr { s: x, body, .. } | S::ForMap { map: x, body, .. } => {
                self.expr(x);
                self.stmts(body);
            }
            S::Break | S::Continue | S::Return(None) => {}
            S::Match { subject, arms, default, .. } => {
                self.expr(subject);
                for (_, b) in arms {
                    self.stmts(b);
                }
                if let Some(b) = default {
                    self.stmts(b);
                }
            }
            S::CallSplit { call, ok, err, .. } => {
                self.expr(call);
                self.stmts(ok);
                self.stmts(err);
            }
        }
    }

    fn expr(&mut self, e: &E) {
        if self.touch_place(e, None) {
            return;
        }
        match &e.kind {
            EK::Local(id) => self.reads.push(*id),
            EK::Int(_) | EK::Float(_) | EK::Str(_) | EK::Bool(_) | EK::Nil | EK::Global(_) => {}
            EK::FuncRef(f) => {
                self.callees.push(*f);
                self.escaped.push(*f);
            }
            EK::Closure(f, xs) => {
                self.callees.push(*f);
                self.escaped.push(*f);
                xs.iter().for_each(|x| self.expr(x));
            }
            EK::Call(f, xs) => {
                self.callees.push(*f);
                let inout = self.ck.sigs.get(*f as usize).map(|s| s.inout.clone()).unwrap_or_default();
                let mut loans = Vec::new();
                for (i, x) in xs.iter().enumerate() {
                    if inout.get(i).copied().unwrap_or(false) {
                        self.place(x);
                        self.loan(x, &mut loans);
                        if let Some(id) = whole_local(x) {
                            let receiver = i == 0 && self.ck.sigs.get(*f as usize).is_some_and(is_method);
                            self.whole.push((id, receiver.then_some(*f)));
                        }
                    }
                    self.expr(x);
                }
                self.sites.push(CallSite { span: e.span, all: false, callees: vec![*f], loans });
            }
            EK::Native(id, xs) => {
                self.exits |= *id == crate::kutuphane::imzalar::Native::Cik as u16;
                let n = Native::ALL[*id as usize];
                if crate::kutuphane::imzalar::outside(n) {
                    self.outside.push(if n == Native::GorevBaslat { "başlat" } else { n.name() });
                }
                if crate::uretici::native_mutates(*id)
                    && let Some(r) = xs.first()
                {
                    self.place(r);
                }
                if xs.iter().any(|x| matches!(x.ty, Ty::Func(_))) {
                    let mut c = CallSite { span: e.span, all: false, callees: Vec::new(), loans: Vec::new() };
                    if crate::uretici::native_mutates(*id) {
                        self.loan(&xs[0], &mut c.loans);
                    }
                    for x in xs.iter().filter(|x| matches!(x.ty, Ty::Func(_))) {
                        match &x.kind {
                            EK::Closure(f, _) | EK::FuncRef(f) => c.callees.push(*f),
                            _ => c.all = true,
                        }
                    }
                    self.sites.push(c);
                }
                for x in xs {
                    // Yerleşiğe değer olarak verilen fonksiyon (geri çağrı) bilinmeyen çağrıdır; kapanış ya da
                    // fonksiyon adı ise yukarıda çağrılan olarak sayılır.
                    if matches!(x.ty, Ty::Func(_)) && !matches!(x.kind, EK::Closure(..) | EK::FuncRef(_)) {
                        self.out.all = true;
                    }
                    self.expr(x);
                }
            }
            EK::CallValue(x, xs) | EK::CallIface(x, _, _, xs) => {
                self.out.all = true;
                if let EK::CallIface(_, i, m, _) = &e.kind {
                    self.iface_calls.push((*i, *m));
                }
                // Arayüz yönteminin alıcısı `değiştir öz` olabilir.
                if matches!(e.kind, EK::CallIface(..)) {
                    self.place(x);
                }
                let mut loans = Vec::new();
                if let EK::CallIface(_, i, m, _) = &e.kind
                    && self.ck.ifaces[*i as usize].mutating.get(*m as usize).copied().unwrap_or(false)
                {
                    self.loan(x, &mut loans);
                    self.whole.extend(whole_local(x).map(|id| (id, None)));
                }
                self.sites.push(CallSite { span: e.span, all: true, callees: Vec::new(), loans });
                self.expr(x);
                xs.iter().for_each(|x| self.expr(x));
            }
            EK::Unary(_, x)
            | EK::IntToFloat(x)
            | EK::Fit(x)
            | EK::Cut(x)
            | EK::Recast(x)
            | EK::FitBits(x, _)
            | EK::ToStr(x)
            | EK::Field(x, _)
            | EK::Tag(x)
            | EK::VariantField(x, ..)
            | EK::Upcast(x)
            | EK::Wrap(x)
            | EK::Unwrap(x) => self.expr(x),
            EK::Bin(_, a, b) | EK::And(a, b) | EK::Or(a, b) | EK::Coalesce(a, b) | EK::Range(a, b, _) | EK::Index(a, b, _) => {
                self.expr(a);
                self.expr(b);
            }
            EK::Interp(xs) | EK::Array(xs) | EK::NewStruct(_, xs) | EK::NewVariant(_, _, xs) => xs.iter().for_each(|x| self.expr(x)),
            EK::Map(kv) => kv.iter().for_each(|(k, v)| {
                self.expr(k);
                self.expr(v);
            }),
            EK::OptChain(_, a, b) => {
                self.expr(a);
                self.expr(b);
            }
            EK::Seq(ss, x) => {
                self.stmts(ss);
                self.expr(x);
            }
        }
    }
}

/// İfadenin içinde deyim var mı (`dene`, `yakala`)? Varsa hesabı yarıda bırakıp dönebilir.
pub fn has_stmts(e: &E) -> bool {
    match &e.kind {
        EK::Seq(..) => true,
        EK::Int(_) | EK::Float(_) | EK::Str(_) | EK::Bool(_) | EK::Nil | EK::Local(_) | EK::Global(_) | EK::FuncRef(_) => false,
        EK::Unary(_, x)
        | EK::IntToFloat(x)
        | EK::Fit(x)
        | EK::Cut(x)
        | EK::Recast(x)
        | EK::FitBits(x, _)
        | EK::ToStr(x)
        | EK::Field(x, _)
        | EK::Tag(x)
        | EK::VariantField(x, ..)
        | EK::Upcast(x)
        | EK::Wrap(x)
        | EK::Unwrap(x) => has_stmts(x),
        EK::Bin(_, a, b)
        | EK::And(a, b)
        | EK::Or(a, b)
        | EK::Coalesce(a, b)
        | EK::Range(a, b, _)
        | EK::Index(a, b, _)
        | EK::OptChain(_, a, b) => has_stmts(a) || has_stmts(b),
        EK::Interp(xs)
        | EK::Call(_, xs)
        | EK::Native(_, xs)
        | EK::Array(xs)
        | EK::NewStruct(_, xs)
        | EK::NewVariant(_, _, xs)
        | EK::Closure(_, xs) => xs.iter().any(has_stmts),
        EK::CallValue(x, xs) | EK::CallIface(x, _, _, xs) => has_stmts(x) || xs.iter().any(has_stmts),
        EK::Map(kv) => kv.iter().any(|(k, v)| has_stmts(k) || has_stmts(v)),
    }
}

/// Görevden ulaşılan kodun yaptığı, görevde denetlenen iş.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TaskUse {
    Global(GlobalId),
    /// `çık(...)`
    Exit,
    /// Programın dışına dokunan yerleşik: dosya, ağ, saat, ekran… (yalnız `reach` verir).
    Outside(&'static str),
}

/// `f` görev olarak başlatılırsa dokunulan küreseller, `çık` ve her biri için çağrı yolu (öneri 007). Göreve fonksiyon ve
/// arayüz değeri giremediği için bilinmeyen çağrı yalnız ulaşılan kodun kurduğu değerlere gider: fonksiyon değerleri
/// `callees` içindedir; arayüz çağrısında o arayüzü uygulayan tiplerin o yöntemi sayılır.
pub fn task_uses(ck: &crate::denetci::Checker, f: FuncId) -> Vec<(TaskUse, Vec<String>)> {
    reach(ck, f).into_iter().filter(|(u, _)| !matches!(u, TaskUse::Outside(_))).collect()
}

/// `task_uses` ile dış dünyaya dokunan yerleşikler (öneri 008: sözleşme denemesi onları çağırmaz).
pub fn reach(ck: &crate::denetci::Checker, f: FuncId) -> Vec<(TaskUse, Vec<String>)> {
    let mut from: std::collections::HashMap<FuncId, FuncId> = Default::default();
    let mut queue = std::collections::VecDeque::from([f]);
    let mut seen = HashSet::from([f]);
    let mut out: Vec<(TaskUse, Vec<String>)> = Vec::new();
    while let Some(id) = queue.pop_front() {
        let Some(Some(func)) = ck.funcs.get(id as usize) else { continue };
        let mut s = WriteScan::new(ck);
        s.stmts(&func.body);
        let globals = s.touch.iter().map(|((g, _), _)| g).chain(&s.consts).map(|g| TaskUse::Global(*g));
        for u in globals.chain(s.exits.then_some(TaskUse::Exit)).chain(s.outside.iter().map(|n| TaskUse::Outside(n))) {
            if out.iter().all(|(x, _)| *x != u) {
                let mut path = vec![func.name.clone()];
                let mut at = id;
                while let Some(p) = from.get(&at) {
                    at = *p;
                    path.push(ck.funcs[at as usize].as_ref().map_or(String::new(), |f| f.name.clone()));
                }
                path.reverse();
                out.push((u, path));
            }
        }
        // `callees` değer olarak alınanları (kapanış, fonksiyon adı) da taşır.
        let mut next = s.callees;
        for (i, m) in s.iface_calls {
            let name = &ck.ifaces[i as usize].methods[m as usize].0;
            let structs = ck.structs.iter().map(|x| (&x.ifaces, &x.methods));
            let enums = ck.enums.iter().map(|x| (&x.ifaces, &x.methods));
            let user = structs.chain(enums).filter(|(ifs, _)| ifs.contains(&i));
            next.extend(user.flat_map(|(_, ms)| ms.iter().filter(|(n, _)| n == name).map(|x| x.1)));
        }
        for c in next {
            if seen.insert(c) {
                from.insert(c, id);
                queue.push_back(c);
            }
        }
    }
    out
}
