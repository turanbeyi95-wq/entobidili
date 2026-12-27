//! Öneri 007: `başlat` ile göreve giden değerlerin ve görevde çalışan kodun denetimi.

use crate::denetci::Checker;
use crate::hata::{Diagnostic, Span};
use crate::tip::*;

/// Bir `başlat` yeri.
#[derive(Clone, Debug)]
pub struct TaskStart {
    /// Üretilen sarmalayıcı (parametresiz, argümanları yakalamış).
    pub thunk: FuncId,
    pub func: FuncId,
    pub caps: Vec<Ty>,
    pub ret: Ty,
    pub span: Span,
    pub source: u32,
    /// Denetim doldurur: dokunulan sabit küreseller.
    pub consts: Vec<GlobalId>,
}

/// Tipi görev sınırından geçemeyen parçanın yolu (`Kutu.işlem`), geçebiliyorsa `None`.
pub fn blocked(ck: &Checker, t: &Ty) -> Option<String> {
    fn go(ck: &Checker, t: &Ty, path: &str, seen: &mut Vec<Ty>) -> Option<String> {
        if seen.contains(t) {
            return None;
        }
        match t {
            Ty::Func(_) => Some(format!("{path} fonksiyon taşıyor")),
            Ty::Iface(_) => Some(format!("{path} arayüz değeri taşıyor")),
            Ty::Device(_) => Some(format!("{path} aygıt taşıyor; iki görev aynı kayıtlara yazabilirdi")),
            t if ck.is_unique(t) => Some(format!("{path} kopyasız; sahibi olan blokta kalır")),
            Ty::Struct(HATA_STRUCT) => Some(format!("{path} genel 'Hata' taşıyor (denemede yalnız tipli hata)")),
            Ty::Array(x, _) | Ty::Optional(x) => go(ck, x, path, seen),
            Ty::Map(k, v) => go(ck, k, path, seen).or_else(|| go(ck, v, path, seen)),
            Ty::Struct(s) => {
                seen.push(t.clone());
                let s = &ck.structs[*s as usize];
                s.fields.iter().find_map(|(n, f)| go(ck, f, &format!("{}.{n}", s.name), seen))
            }
            Ty::Enum(e) => {
                seen.push(t.clone());
                let e = &ck.enums[*e as usize];
                e.variants.iter().find_map(|v| v.fields.iter().find_map(|(_, f)| go(ck, f, &format!("{}.{}", e.name, v.name), seen)))
            }
            _ => None,
        }
    }
    go(ck, t, "değer", &mut Vec::new())
}

/// Görevde çalışan kodun küresellere dokunması; sabitleri `consts`a yazar.
pub fn check(ck: &mut Checker) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for i in 0..ck.task_starts.len() {
        let t = ck.task_starts[i].clone();
        let mut consts = Vec::new();
        for (u, path) in crate::erisim::task_uses(ck, t.func) {
            let crate::erisim::TaskUse::Global(g) = u else {
                let mut d = Diagnostic::error("T110", "görevde 'çık' kullanılamaz", t.span)
                    .label("başlatılan fonksiyon 'çık' çağırıyor")
                    .note(format!("çağrı yolu: {}; programı bitirmek öteki görevlerin işini yarıda keserdi", path.join(" → ")))
                    .suggest("görevden bir değer ya da hata döndürün, 'çık'ı başlatan kod çağırsın");
                d.source = Some(t.source);
                out.push(d);
                continue;
            };
            let info = &ck.globals[g as usize];
            let why = if !info.constant {
                format!("'{}' değişebilen küresel; görev ona dokunamaz", info.name)
            } else if let Some(w) = blocked(ck, &info.ty) {
                format!("'{}' sabiti göreve kopyalanamaz: {w}", info.name)
            } else {
                consts.push(g);
                continue;
            };
            let mut d = Diagnostic::error("T108", "görevde küresel değişken kullanılamaz", t.span)
                .label(why)
                .note(format!("çağrı yolu: {}", path.join(" → ")))
                .suggest("değeri göreve argüman olarak verin, sonucu 'döndür' ile alın");
            d.source = Some(t.source);
            out.push(d);
        }
        ck.task_starts[i].consts = consts;
    }
    out
}

/// Akışın bir noktasında görev sonucu okunmuş mu; ulaşılmayan nokta `None`.
type Read = Option<bool>;

/// İki yolun birleşmesi: ulaşılan yolların hepsinde okunmuşsa okunmuştur.
fn join(a: Read, b: Read) -> Read {
    match (a, b) {
        (Some(x), Some(y)) => Some(x && y),
        (x, None) | (None, x) => x,
    }
}

/// `id` görevinin sonucu, bloktan hatasız çıkan her yolda okunuyor mu (öneri 007, 3.3)? Hatasız çıkış: bloğun sonu, `döndür`,
/// dıştaki döngünün `dur`/`devam`ı. Yalnız `fırlat`, `dene` ve panik muaftır. `throws`: fonksiyon iki kanallı mı.
pub fn read_on_all_paths(body: &[S], id: LocalId, throws: bool) -> bool {
    let start = body.iter().position(|s| matches!(s, S::Let(x, _) if *x == id)).map_or(0, |i| i + 1);
    let mut w = Flow { id, brk: None, depth: 0, throws, missed: false };
    let end = w.block(&body[start..], Some(false));
    end != Some(false) && !w.missed
}

struct Flow {
    id: LocalId,
    /// İçinde bulunulan döngünün `dur` ile çıkan yolları.
    brk: Read,
    depth: u32,
    throws: bool,
    /// Okunmadan hatasız çıkılan bir yol var.
    missed: bool,
}

impl Flow {
    /// Görevin bloğundan hatasız çıkış.
    fn leave(&mut self, at: Read) -> Read {
        self.missed |= at == Some(false);
        None
    }

    fn block(&mut self, b: &[S], mut at: Read) -> Read {
        for s in b {
            if at.is_none() {
                return None;
            }
            at = self.stmt(s, at);
        }
        at
    }

    /// Gövdesi hiç dönmeyebilen döngü: yalnız `at` (koşul ya da dolaşılan değer) sayılır.
    fn maybe_loop(&mut self, body: &[S], at: Read) -> Read {
        let save = self.brk.take();
        self.depth += 1;
        self.block(body, at);
        self.depth -= 1;
        let brk = std::mem::replace(&mut self.brk, save);
        join(at, brk)
    }

    fn stmt(&mut self, s: &S, at: Read) -> Read {
        match s {
            S::Let(_, e) | S::SetLocal(_, e) | S::SetGlobal(_, e) => self.expr(e, at),
            S::Expr(e) => {
                let r = self.expr(e, at);
                if e.ty == Ty::Never { None } else { r }
            }
            S::SetIndex(a, b, c, _) => {
                let x = self.expr(a, at);
                let x = self.expr(b, x);
                self.expr(c, x)
            }
            S::SetField(a, _, c) => {
                let x = self.expr(a, at);
                self.expr(c, x)
            }
            S::If(branches, other) => {
                let (mut cond, mut out) = (at, None);
                for (c, b) in branches {
                    cond = self.expr(c, cond);
                    let r = self.block(b, cond);
                    out = join(out, r);
                }
                let last = match other {
                    Some(b) => self.block(b, cond),
                    None => cond,
                };
                join(out, last)
            }
            S::While(c, b) => {
                let x = self.expr(c, at);
                self.maybe_loop(b, x)
            }
            S::Loop(b, _) => {
                let save = self.brk.take();
                self.depth += 1;
                self.block(b, at);
                self.depth -= 1;
                std::mem::replace(&mut self.brk, save)
            }
            S::ForRange { lo, hi, body, .. } => {
                let x = self.expr(lo, at);
                let x = self.expr(hi, x);
                self.maybe_loop(body, x)
            }
            S::ForArray { arr: e, body, .. } | S::ForMap { map: e, body, .. } | S::ForStr { s: e, body, .. } => {
                let x = self.expr(e, at);
                self.maybe_loop(body, x)
            }
            S::Break | S::Continue if self.depth == 0 => self.leave(at),
            S::Break => {
                self.brk = join(self.brk, at);
                None
            }
            S::Continue => None,
            // İki kanallı fonksiyonda hata dönüşü `Hatalı(h)` biçimindedir (denetci.rs `propagate`, `fırlat`).
            S::Return(Some(E { kind: EK::NewVariant(_, 1, _), .. })) if self.throws => None,
            S::Return(e) => {
                let x = e.as_ref().map_or(at, |e| self.expr(e, at));
                self.leave(x)
            }
            S::Match { subject, arms, default, exhaustive, .. } => {
                let x = self.expr(subject, at);
                let mut out = if default.is_none() && !exhaustive { x } else { None };
                for (_, b) in arms {
                    let r = self.block(b, x);
                    out = join(out, r);
                }
                if let Some(b) = default {
                    let r = self.block(b, x);
                    out = join(out, r);
                }
                out
            }
            S::Block(b) => self.block(b, at),
            S::CallSplit { call, ok, err, .. } => {
                let x = self.expr(call, at);
                let (a, b) = (self.block(ok, x), self.block(err, x));
                join(a, b)
            }
        }
    }

    fn all<'a>(&mut self, xs: impl IntoIterator<Item = &'a E>, at: Read) -> Read {
        xs.into_iter().fold(at, |a, x| self.expr(x, a))
    }

    fn expr(&mut self, e: &E, at: Read) -> Read {
        at?;
        match &e.kind {
            EK::Native(n, xs) if *n == crate::kutuphane::imzalar::Native::GorevSonuc as u16 => {
                if matches!(xs[0].kind, EK::Local(x) if x == self.id) { Some(true) } else { at }
            }
            EK::Int(_) | EK::Float(_) | EK::Str(_) | EK::Bool(_) | EK::Nil | EK::Local(_) | EK::Global(_) | EK::FuncRef(_) => at,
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
            | EK::Unwrap(x) => self.expr(x, at),
            EK::Bin(_, a, b) | EK::Range(a, b, _) | EK::Index(a, b, _) => {
                let x = self.expr(a, at);
                self.expr(b, x)
            }
            // Sağ taraf çalışmayabilir.
            EK::And(a, b) | EK::Or(a, b) | EK::Coalesce(a, b) | EK::OptChain(_, a, b) => {
                let x = self.expr(a, at);
                let y = self.expr(b, x);
                join(x, y)
            }
            EK::Interp(xs) | EK::Array(xs) | EK::Call(_, xs) | EK::Native(_, xs) | EK::Closure(_, xs) => self.all(xs, at),
            EK::NewStruct(_, xs) | EK::NewVariant(_, _, xs) => self.all(xs, at),
            EK::CallValue(f, xs) | EK::CallIface(f, _, _, xs) => {
                let x = self.expr(f, at);
                self.all(xs, x)
            }
            EK::Map(kv) => self.all(kv.iter().flat_map(|(k, v)| [k, v]), at),
            EK::Seq(ss, x) => {
                let y = self.block(ss, at);
                self.expr(x, y)
            }
        }
    }
}
