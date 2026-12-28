//! `yok` olmadığı bilinen yerler (öneri 039): denetçi akışı izler, bilinen `T?` yeri okunduğunda `T`dir.
//!
//! Bilgi kapsam kapsam tutulur (`FnCtx::known`, `scopes` ile aynı derinlikte): içeride kazanılan, kapsam kapanınca düşer; kaybedilen her
//! kapsamdan silinir. Yolların birleşmesini bilen yerler (`eğer`, `eşle`, döngü) kazanılanı `join` ile dışarı taşır. Bir yer unutulursa
//! sonuç yalnız gereksiz bir hata iletisidir, yanlış program değil.

use crate::agac::{BinOp, Block, Expr, ExprKind, Stmt, UnOp};
use crate::denetci::{Checker, FnCtx, diverges};
use crate::erisim::Root;
use crate::hata::{Diagnostic, Span};
use crate::tip::{E, EK, IrBin, LocalId, S, Ty};
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Step {
    Field(u32),
    /// Sırası (anahtarı) değişken olan öğe.
    At(Root),
    Int(i64),
    Key(std::rc::Rc<str>),
    /// Sırası hesaplanan öğe: hangisi olduğu bilinmez (`watch_place`).
    Any,
}

/// Yer: ad, ardından alanlar ve öğeler (`k.ad`, `d[i].x`).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Key {
    root: Root,
    path: Vec<Step>,
}

/// Bilgi nereden geldi? Koşuldan gelenle yinelenen denetim gereksizdir (U003, U024).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Why {
    Test,
    Write,
}

pub(crate) type Facts = HashMap<Key, Why>;
pub(crate) type Levels = Vec<Facts>;

/// Döngüden çıkan yollarda bilinenler: `devam`lar ve `dur`lar. `None`: böyle bir yol yok.
#[derive(Clone, Default)]
pub(crate) struct Exits {
    next: Option<Facts>,
    out: Option<Facts>,
    /// Girerken bilinip başa dönünce bilinmeyenler.
    lost: HashSet<Key>,
}

/// İki yoldan da gelinen yerde bilinenler.
fn meet(a: Option<Facts>, b: Option<Facts>) -> Option<Facts> {
    match (a, b) {
        (Some(a), Some(b)) => {
            let both = |w: Why, v: &Why| if w == Why::Test && *v == Why::Test { Why::Test } else { Why::Write };
            Some(a.into_iter().filter_map(|(k, w)| b.get(&k).map(|v| (k, both(w, v)))).collect())
        }
        (a, b) => a.or(b),
    }
}

impl Step {
    /// İkisi aynı öğeyi gösterebilir mi? Eksi sıra sondan sayar: `d[-1]` ile `d[3]` aynı olabilir.
    fn may_equal(&self, o: &Step) -> bool {
        match (self, o) {
            (Step::Field(a), Step::Field(b)) => a == b,
            (Step::Int(a), Step::Int(b)) => a == b || (*a < 0) != (*b < 0),
            (Step::Key(a), Step::Key(b)) => a == b,
            _ => true,
        }
    }
}

impl Key {
    /// `self`in tuttuğu yere yazılınca `k` bozulabilir mi (`k`, yerin kendisi ya da içi)?
    fn covers(&self, k: &Key) -> bool {
        self.root == k.root && self.path.len() <= k.path.len() && self.path.iter().zip(&k.path).all(|(a, b)| a.may_equal(b))
    }
}

/// Fonksiyonların yazabildiği adlar: içine atanan, `değiştir` ile verilen ya da yöntemi çağrılan her adın kökü (fazlası zararsız).
pub(crate) fn root_name(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Ident(n) => Some(n),
        ExprKind::Field(x, _) | ExprKind::Index(x, _) | ExprKind::Paren(x) | ExprKind::OptChain(x, ..) | ExprKind::Move(x) => root_name(x),
        ExprKind::Call(f, _) => root_name(f),
        _ => None,
    }
}

/// Çağrı yazılışındaki ifade kullanıcı fonksiyonu çalıştırmıyor: tip kurma ya da fonksiyon değeri almayan yerleşik.
fn runs_no_code(x: &E) -> bool {
    match &x.kind {
        EK::NewStruct(..) | EK::NewVariant(..) | EK::ToStr(_) | EK::IntToFloat(_) | EK::Fit(_) | EK::Cut(_) | EK::Recast(_) => true,
        EK::Native(_, args) => !args.iter().any(|a| matches!(a.ty, Ty::Func(..) | Ty::Iface(_))),
        EK::Wrap(x) | EK::Unwrap(x) | EK::Upcast(x) => runs_no_code(x),
        _ => false,
    }
}

fn root_of(e: &E) -> Option<Root> {
    match &e.kind {
        EK::Local(id) => Some(Root::Local(*id)),
        EK::Global(g) => Some(Root::Global(*g)),
        _ => None,
    }
}

/// İfade izlenebilen bir yer mi? Eski başvuru anlamında alanı başka ad da değiştirebilir: yalnız adın kendisi izlenir.
fn key_of(e: &E) -> Option<Key> {
    let deep = crate::bellek::value_mode();
    let (x, step) = match &e.kind {
        EK::Local(_) | EK::Global(_) => return Some(Key { root: root_of(e)?, path: Vec::new() }),
        EK::Unwrap(x) => return key_of(x),
        EK::Field(x, i) if deep => (x, Step::Field(*i)),
        EK::Index(x, i, _) if deep => {
            let step = match &i.kind {
                EK::Int(n) => Step::Int(*n),
                EK::Str(s) => Step::Key((**s).into()),
                EK::Unwrap(v) => Step::At(root_of(v)?),
                _ => Step::At(root_of(i)?),
            };
            (x, step)
        }
        _ => return None,
    };
    let mut k = key_of(x)?;
    k.path.push(step);
    Some(k)
}

fn forget(c: &mut FnCtx, lost: impl Fn(&Key) -> bool, at: Span, label: &'static str) {
    for l in &mut c.known {
        l.retain(|k, _| {
            let gone = lost(k);
            if gone {
                c.lost.insert(k.clone(), (at, label));
            }
            !gone
        });
    }
    c.nil_tests.retain(|_, k| !lost(k));
}

impl Checker {
    /// Fonksiyonların yazabildiği bir küresele bağlı mı?
    fn shared(&self, k: &Key) -> bool {
        let shared = |r: &Root| matches!(r, Root::Global(g) if !self.steady.contains(g));
        shared(&k.root) || k.path.iter().any(|s| matches!(s, Step::At(r) if shared(r)))
    }

    /// İfade, şu an izlenen bir yer mi?
    pub(crate) fn place_key(&self, e: &E) -> Option<Key> {
        key_of(e).filter(|k| !(self.here().closes && self.shared(k)))
    }

    /// `e` hesaplandı. Kullanıcı kodu koştuysa fonksiyonların yazabildiği küreseller unutulur. Kopyasız değerin kapanışı (`kapanırken`)
    /// kapsam sonunda, çağrı görünmeden koşar: onu kullanan fonksiyonda böyle küreseller hiç izlenmez.
    pub(crate) fn ran(&mut self, e: &Expr, x: &E) {
        let closes = self.is_unique(&x.ty);
        if closes {
            self.cx().closes = true;
        }
        let calls = matches!(e.kind, ExprKind::Call(..) | ExprKind::OptChain(_, _, Some(_))) && !runs_no_code(x);
        if closes || calls {
            self.code_ran(closes, e.span);
        }
    }

    /// Kullanıcı kodu koştu: çağrı ya da kapanış.
    pub(crate) fn code_ran(&mut self, closing: bool, at: Span) {
        let c = self.here();
        let lost: HashSet<Key> =
            c.known.iter().flat_map(|l| l.keys()).chain(c.nil_tests.values()).filter(|k| self.shared(k)).cloned().collect();
        let label = if closing { "bu değerin kapanışı küreseli değiştirebilir" } else { "bu çağrı küreseli değiştirebilir" };
        forget(self.cx(), |k| lost.contains(k), at, label);
    }

    /// `x`in `yok` olmadığı biliniyordu ama unutuldu: hata iletisi nerede unutulduğunu gösterir.
    pub(crate) fn forgotten(&self, x: &E, d: Diagnostic) -> Diagnostic {
        match key_of(x).and_then(|k| self.here().lost.get(&k)) {
            Some((at, label)) => {
                d.secondary(*at, *label).suggest("değeri kullanmadan önce yeniden sınayın ya da sınamadan önce bir ada alın: sabit y = x")
            }
            None => d,
        }
    }

    pub(crate) fn known(&self, k: &Key) -> Option<Why> {
        let c = self.here();
        c.known.iter().rev().find_map(|l| l.get(k)).or_else(|| c.capture_known.get(k)).copied()
    }

    /// Okunan yer: `T?` ama `yok` olmadığı biliniyorsa `T`.
    pub(crate) fn view(&self, e: E) -> E {
        let Ty::Optional(t) = &e.ty else { return e };
        match self.place_key(&e) {
            Some(k) if self.known(&k).is_some() => {
                let (ty, span) = ((**t).clone(), e.span);
                E { kind: EK::Unwrap(Box::new(e)), ty, span }
            }
            _ => e,
        }
    }

    /// `view`in tersi: bilinen yerin `T?` hâli ve bilginin kaynağı.
    pub(crate) fn unviewed(&self, e: E) -> (E, Option<Why>) {
        let why = match &e.kind {
            EK::Unwrap(x) if matches!(x.ty, Ty::Optional(_)) => self.place_key(x).and_then(|k| self.known(&k)),
            _ => None,
        };
        match (why, e.kind) {
            (Some(_), EK::Unwrap(x)) => (*x, why),
            (_, kind) => (E { kind, ..e }, None),
        }
    }

    /// Tip çıkarılırken sayılan tip: atamayla bilinen yerde yazılmış olan (`T?`), sınanmış yerde `T`.
    pub(crate) fn declared_ty<'e>(&self, e: &'e E) -> &'e Ty {
        match &e.kind {
            EK::Unwrap(x) if self.place_key(x).and_then(|k| self.known(&k)) == Some(Why::Write) => &x.ty,
            _ => &e.ty,
        }
    }

    fn learn(&mut self, k: Key, why: Why) {
        self.cx().lost.remove(&k);
        self.cx().known.last_mut().unwrap().insert(k, why);
    }

    /// Yazılan değer `yok` olamıyorsa yer bilinir.
    pub(crate) fn wrote(&mut self, place: &E, value: &Ty) {
        let given = matches!(place.ty, Ty::Optional(_)) && !matches!(value, Ty::Optional(_) | Ty::Nil | Ty::Unknown | Ty::Never);
        self.touched(place, given);
        if given && let Some(k) = self.place_key(place) {
            self.learn(k, Why::Write);
        }
    }

    /// Yer değişti (ya da değiştirilmek üzere verildi). `T` olarak verilen `T?` yer (`Unwrap`) `yok` olamaz, içi değişebilir.
    pub(crate) fn changed(&mut self, place: &E) {
        self.touched(place, matches!(place.kind, EK::Unwrap(_)));
    }

    /// `full`: yere yazılan `yok` olamaz; aynı öğe olabilecek yerler (`d[0]`a yazılınca `d[i]`) bilinir kalır, içleri unutulur.
    fn touched(&mut self, place: &E, full: bool) {
        // Köküne dek izlenebilen en uzun parça: `f(i).x` izlenmez, `d[f(i)].x` için `d` değişmiş sayılır.
        let mut e = place;
        let mut kept = full;
        let k = loop {
            if let Some(k) = self.place_key(e) {
                break k;
            }
            match &e.kind {
                // İçine yazılan kap `yok` olmaz.
                EK::Field(x, _) | EK::Index(x, _, _) => (e, kept) = (x, true),
                EK::Unwrap(x) | EK::Upcast(x) => e = x,
                _ => return,
            }
        };
        let at = Step::At(k.root);
        let whole = k.path.is_empty();
        let broken = |x: &Key| k.covers(x) && !(kept && x.path.len() == k.path.len()) || whole && x.path.contains(&at);
        forget(self.cx(), broken, place.span, "burada değişiyor");
    }

    /// `yer == yok`, `yer != yok` denetlenirken: `narrowing` yerin anahtarını buradan alır.
    pub(crate) fn note_nil_test(&mut self, sp: Span, place: &E) {
        if let Some(k) = self.place_key(place) {
            self.cx().nil_tests.insert((sp.start, sp.end), k);
        }
    }

    /// `yok` ile karşılaştırılan yan: bilinen yer de `T?` olarak karşılaştırılır.
    pub(crate) fn nil_side(&mut self, e: E, op: BinOp, sp: Span) -> E {
        let (raw, why) = self.unviewed(e);
        if matches!(raw.ty, Ty::Optional(_)) {
            self.note_nil_test(sp, &raw);
        }
        if why == Some(Why::Test) {
            self.warn_settled(op, sp);
        }
        raw
    }

    /// `değer ?? döndür x`: değer `yok` ise deyim çalışır.
    pub(crate) fn or_leave(&mut self, e: E, ty: Ty, leave: &Stmt, sp: Span) -> E {
        let mk = |kind, ty: &Ty| E { kind, ty: ty.clone(), span: sp };
        let id = self.new_local();
        let opt = e.ty.clone();
        let at = |ty| mk(EK::Local(id), ty);
        let none = mk(EK::Bin(IrBin::Eq, Box::new(at(&opt)), Box::new(mk(EK::Nil, &Ty::Nil))), &Ty::Bool);
        let mut b = Vec::new();
        self.push_scope();
        self.stmt(leave, &mut b);
        self.pop_scope();
        let value = mk(EK::Unwrap(Box::new(at(&opt))), &ty);
        mk(EK::Seq(vec![S::Let(id, e), S::If(vec![(none, b)], None)], Box::new(value)), &ty)
    }

    pub(crate) fn local_ty(&self, id: LocalId) -> Ty {
        self.here().scopes.iter().flat_map(|s| s.values()).find(|v| v.id == id).map_or(Ty::Unknown, |v| v.ty.clone())
    }

    /// Az önce denetlenen koşul tutunca ve tutmayınca bilinenler.
    pub(crate) fn narrowing(&self, cond: &Expr) -> (Vec<Key>, Vec<Key>) {
        match &cond.kind {
            ExprKind::Binary(op @ (BinOp::Ne | BinOp::Eq), ..) => {
                let k: Vec<Key> = self.here().nil_tests.get(&(cond.span.start, cond.span.end)).cloned().into_iter().collect();
                if *op == BinOp::Ne { (k, Vec::new()) } else { (Vec::new(), k) }
            }
            ExprKind::Binary(op @ (BinOp::And | BinOp::Or), l, r) => {
                // `a veya b`, `değil (değil a ve değil b)`dir: yalnız `ve` yazılır, `veya`da iki uç yer değiştirir.
                let and = *op == BinOp::And;
                let side = |e| {
                    let (yes, no) = self.narrowing(e);
                    if and { (yes, no) } else { (no, yes) }
                };
                let ((mut a, mut b), (c, d)) = (side(l), side(r));
                // Tutmayınca: ya sol tutmamıştır ya da sol tutmuş, sağ tutmamıştır; ikisinde de bilinen kalır.
                b.retain(|k| a.contains(k) || d.contains(k));
                a.extend(c);
                if !and {
                    std::mem::swap(&mut a, &mut b);
                }
                (a, b)
            }
            ExprKind::Unary(UnOp::Not, e) => {
                let (a, b) = self.narrowing(e);
                (b, a)
            }
            ExprKind::Paren(e) => self.narrowing(e),
            _ => Default::default(),
        }
    }

    pub(crate) fn learn_all(&mut self, ks: Vec<Key>) {
        ks.into_iter().for_each(|k| self.learn(k, Why::Test));
    }

    /// Şu anda bilinenlerin hepsi.
    pub(crate) fn facts(&self) -> Facts {
        self.here().known.iter().flat_map(|l| l.iter().map(|(k, w)| (k.clone(), *w))).collect()
    }

    pub(crate) fn levels(&self) -> Levels {
        self.here().known.clone()
    }

    pub(crate) fn set_levels(&mut self, l: Levels) {
        self.cx().known = l;
    }

    /// Bu kol normal bitiyorsa sonunda bilinenler.
    pub(crate) fn path_end(&self, b: &[S]) -> Option<Facts> {
        (!diverges(b)).then(|| self.facts())
    }

    /// Yolların birleştiği yer: yalnız hepsinde bilinen kalır. Hiçbir yol buraya gelmiyorsa (`ends` boş) dokunulmaz.
    pub(crate) fn join(&mut self, ends: Vec<Facts>) {
        let Some(mut all) = ends.into_iter().fold(None, |a, b| meet(a, Some(b))) else { return };
        let known = &mut self.cx().known;
        known.iter_mut().for_each(|l| l.retain(|k, w| all.remove(k).inspect(|v| *w = *v).is_some()));
        known.last_mut().unwrap().extend(all);
    }

    /// `dur`, `devam`: buradaki hâl döngünün ardına ya da başına gider.
    pub(crate) fn note_exit(&mut self, stop: bool) {
        if let Some(depth) = self.here().loops.checked_sub(1) {
            self.leave_loop(depth, stop, self.facts());
        }
    }

    /// Döngünün başı: gövdenin sonunda ya da bir `devam`da bilinmeyenler burada da bilinmez.
    fn at_head(&mut self) {
        let c = self.cx();
        let lost = &c.exits[c.loops as usize].lost;
        c.known.iter_mut().for_each(|l| l.retain(|k, _| !lost.contains(k)));
    }

    fn leave_loop(&mut self, depth: u32, stop: bool, now: Facts) {
        let Some(x) = self.cx().exits.get_mut(depth as usize) else { return };
        let to = if stop { &mut x.out } else { &mut x.next };
        *to = meet(to.take(), Some(now));
    }

    /// Döngü: başında bilinen, her turun sonunda da bilinmelidir. Tutmayan bilgi atılıp döngü yeniden denetlenir; bilgi her turda
    /// azaldığı için biter.
    pub(crate) fn loop_stmt(&mut self, s: &Stmt, out: &mut Vec<S>) {
        let start = self.levels();
        let mut lost = HashSet::new();
        loop {
            let marks = (self.errors.len(), self.warnings.len());
            let depth = self.cx().loops as usize;
            self.cx().exits.truncate(depth);
            self.cx().exits.push(Exits { lost: lost.clone(), ..Exits::default() });
            let mut tmp = Vec::new();
            let after = match s {
                Stmt::While { cond, body, .. } if !matches!(cond.kind, ExprKind::Bool(true)) => {
                    self.at_head();
                    Some(self.while_once(cond, body, &mut tmp))
                }
                // `döngü doğru iken`, koşulsuz `döngü`dür: ardına yalnız `dur` ile varılır.
                Stmt::Loop { body, .. } | Stmt::While { body, .. } => {
                    let b = self.loop_body(Vec::new(), body);
                    let stops = self.cx().exits.last().unwrap().out.is_some();
                    tmp.push(S::Loop(b, stops));
                    None
                }
                // Dolaşılan dizi döngüye girmeden bir kez hesaplanır: orada gövdenin unutturduğu daha bilinir.
                _ => {
                    self.for_once(s, &mut tmp);
                    Some(self.facts())
                }
            };
            let Exits { next: back, out: stops, .. } = self.cx().exits.pop().unwrap();
            let before = lost.len();
            if let Some(back) = &back {
                lost.extend(start.iter().flat_map(|l| l.keys()).filter(|k| !back.contains_key(k)).cloned());
            }
            self.set_levels(start.clone());
            if lost.len() > before {
                self.errors.truncate(marks.0);
                self.warnings.truncate(marks.1);
                continue;
            }
            self.join(meet(after, stops).into_iter().collect());
            out.append(&mut tmp);
            return;
        }
    }

    /// Döngünün gövdesi; `gain`: koşulun tutmasından gelen. Sonu `devam` gibidir. Ardında, gövdeden önceki hâl sürer: döngünün
    /// bittiği yer başıdır.
    pub(crate) fn loop_body(&mut self, gain: Vec<Key>, body: &Block) -> Vec<S> {
        self.at_head();
        let head = self.levels();
        self.cx().loops += 1;
        let (b, end) = self.branch(gain, body);
        self.cx().loops -= 1;
        self.set_levels(head);
        if let Some(end) = end {
            self.leave_loop(self.here().loops, false, end);
        }
        b
    }

    /// Kol: `gain` (koşulun tutmasından gelen) bilinerek denetlenir. Normal bitiyorsa sonunda bilinenlerle döner.
    pub(crate) fn branch(&mut self, gain: Vec<Key>, body: &Block) -> (Vec<S>, Option<Facts>) {
        self.push_scope();
        self.learn_all(gain);
        let mut b = Vec::new();
        self.block_in_scope(body, &mut b, false);
        let end = self.path_end(&b);
        self.pop_scope();
        (b, end)
    }

    /// Koşul tutmayınca: sınandığı andaki hâl ve sınamanın öğrettiği.
    fn while_once(&mut self, cond: &Expr, body: &Block, out: &mut Vec<S>) -> Facts {
        let c = self.expr(cond, Some(&Ty::Bool));
        let c = self.coerce(c, &Ty::Bool, cond.span);
        let (yes, no) = self.narrowing(cond);
        let b = self.loop_body(yes, body);
        out.push(S::While(c, b));
        let mut after = self.facts();
        after.extend(no.into_iter().map(|k| (k, Why::Test)));
        after
    }

    /// Yazılacak yerin yolu (`k.adres.no = f(değiştir k)`) sağ yan hesaplanırken `yok` olmuş olabilir.
    /// Yerin `yok` olmadığı başka yoldan belli.
    pub(crate) fn assume(&mut self, place: &E, why: Why) {
        if let Some(k) = self.place_key(place) {
            self.learn(k, why);
        }
    }

    pub(crate) fn place_gone(&mut self, sp: Span) {
        self.err(
            Diagnostic::error("T031", "değiştirilen yer, aynı satırda daha sonra hesaplanan ifade yüzünden 'yok' olabilir", sp)
                .suggest("o ifadeyi önce bir ada alın, sonra yeri yeniden sınayın"),
        );
    }

    /// `yer?.yöntem(…)`: yer sınandıktan sonra argümanlar hesaplanır. Dönen anahtar, argümanlar yeri `yok` yapabiliyorsa bilinmez olur.
    /// `tmp`: sınanan değer.
    pub(crate) fn watch_place(&mut self, tmp: LocalId, place: &E) -> Option<Key> {
        fn key(e: &E) -> Option<Key> {
            let (x, step) = match &e.kind {
                EK::Local(id) => return Some(Key { root: Root::Local(*id), path: Vec::new() }),
                EK::Global(g) => return Some(Key { root: Root::Global(*g), path: Vec::new() }),
                EK::Unwrap(x) | EK::Upcast(x) => return key(x),
                EK::Field(x, i) => (x, Step::Field(*i)),
                EK::Index(x, _, _) => (x, Step::Any),
                _ => return None,
            };
            let mut k = key(x)?;
            k.path.push(step);
            Some(k)
        }
        self.learn(Key { root: Root::Local(tmp), path: Vec::new() }, Why::Test);
        self.assume(place, Why::Test);
        let k = key(place)?;
        self.learn(k.clone(), Why::Test);
        Some(k)
    }

    pub(crate) fn still_there(&mut self, place: &E) {
        let mut e = place;
        loop {
            match &e.kind {
                EK::Unwrap(x) => {
                    if self.place_key(x).is_some_and(|k| self.known(&k).is_none()) {
                        return self.place_gone(place.span);
                    }
                    e = x;
                }
                EK::Field(x, _) | EK::Index(x, _, _) | EK::Upcast(x) => e = x,
                _ => return,
            }
        }
    }

    /// Kapanış `from` yerelini kopyaladı: kopyanın içindekiler de o anda bilindiği gibidir ve hiç değişmez.
    pub(crate) fn capture_facts(&mut self, level: usize, from: LocalId, to: LocalId) {
        let outer = &self.ctx[level - 1];
        let all = outer.known.iter().flatten().chain(&outer.capture_known);
        let new: Vec<_> = all
            .filter(|(k, _)| k.root == Root::Local(from) && k.path.iter().all(|s| !matches!(s, Step::At(_))))
            .map(|(k, w)| (Key { root: Root::Local(to), path: k.path.clone() }, *w))
            .collect();
        self.ctx[level].capture_known.extend(new);
    }

    /// `x == yok`, `x` bir koşulla zaten sınanmış.
    pub(crate) fn warn_settled(&mut self, op: BinOp, sp: Span) {
        let (always, why) = if op == BinOp::Eq {
            ("yanlış", "bu satıra 'yok' ulaşamaz")
        } else {
            ("doğru", "bu satıra yalnız 'yok' olmayan değer ulaşır")
        };
        self.warnings.push(
            Diagnostic::warning("U024", format!("bu karşılaştırmanın sonucu belli: hep {always}"), sp)
                .note(format!("değer daha önce sınandı; {why}")),
        );
    }
}
