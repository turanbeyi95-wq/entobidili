//! `dilim<T>` (öneri 009, §6): dizinin parçasını kopyalamadan alan parametre.
//!
//! Dilim çalışırken ayrı bir değer değildir. Parametre dizinin kendisi olarak gelir; başlangıcı ve uzunluğu imzanın sonuna
//! eklenen iki gizli `tam` parametredir (`\0` ile başlayan adlar). Sonda durdukları için sınırlar bütün argümanlardan
//! sonra hesaplanır (kural 4). `d[i]`, `dizi[baş + i]` olur; sıra önce dilime (`DilimSira`), sonra diziye göre denetlenir.
//! İkinci denetim silinmez: üçlü bayatlasa bile sonuç bellek hatası değil panik olur.

use crate::agac::*;
use crate::denetci::{Checker, FnSig};
use crate::hata::{Diagnostic, Span};
use crate::kutuphane::imzalar::Native;
use crate::tip::{E, EK, IndexKind, IrBin, LocalId, S, Ty};

/// `Ty::Array`in boy alanında: tip `dilim<T>`dir.
pub const SLICE: u32 = u32::MAX;
const METHODS: &str = "dilimde bulunanlar: d[i], d[a..b], d.uzunluk(), d.boşMu(), d.dizi(), her x d içinde";

/// `v[a..b]` argümanının sınırları.
pub(crate) type Part = Option<(E, E)>;

fn bad(msg: impl Into<String>, sp: Span) -> Diagnostic {
    Diagnostic::error("T118", msg.into(), sp)
}

pub(crate) fn is_slice(t: &Ty) -> bool {
    matches!(t, Ty::Array(_, SLICE))
}

/// Dilimin ve boyu yazılı dizinin olağan dizi tipi.
fn plain(t: &Ty) -> Ty {
    match t {
        Ty::Array(x, _) => Ty::array((**x).clone()),
        t => t.clone(),
    }
}

fn mk(kind: EK, ty: Ty, span: Span) -> E {
    E { kind, ty, span }
}

fn int(kind: EK, sp: Span) -> E {
    mk(kind, Ty::Int, sp)
}

fn local(id: LocalId, sp: Span) -> E {
    int(EK::Local(id), sp)
}

fn native(n: Native, args: Vec<E>, ty: Ty, sp: Span) -> E {
    mk(EK::Native(n as u16, args), ty, sp)
}

fn add(a: E, b: E) -> E {
    match (&a.kind, &b.kind) {
        (EK::Int(0), _) => b,
        (_, EK::Int(0)) => a,
        _ => {
            let sp = b.span;
            // Baş ve uzunluk denetlenmiştir, toplam dizinin boyunu aşmaz.
            int(EK::Bin(IrBin::AddInt, Box::new(a), Box::new(b)), sp)
        }
    }
}

/// Hesabı ne bir şey değiştiren ne panik verebilen ifade.
fn simple(e: &E) -> bool {
    match &e.kind {
        EK::Int(_) | EK::Bool(_) | EK::Str(_) | EK::Float(_) | EK::Nil | EK::Local(_) | EK::Global(_) | EK::FuncRef(_) => true,
        EK::Field(x, _) | EK::Upcast(x) | EK::Unwrap(x) | EK::Recast(x) => simple(x),
        _ => false,
    }
}

fn constant(e: &E) -> bool {
    matches!(e.kind, EK::Int(_) | EK::Bool(_) | EK::Str(_) | EK::Float(_) | EK::Nil | EK::FuncRef(_))
}

/// Panik verebilir ama hiçbir yeri değiştirmez.
fn pure(e: &E) -> bool {
    match &e.kind {
        EK::Unary(_, x) | EK::Fit(x) | EK::Cut(x) => pure(x),
        EK::Bin(_, a, b) | EK::Index(a, b, _) => pure(a) && pure(b),
        EK::Field(x, _) | EK::Unwrap(x) | EK::Recast(x) => pure(x),
        EK::Native(n, xs) => {
            [Native::DiziUzunluk, Native::DilimSira, Native::DilimBas, Native::DilimBoy, Native::HamBellek].iter().any(|k| *k as u16 == *n)
                && xs.iter().all(pure)
        }
        _ => simple(e),
    }
}

/// İndisleri hesap istemeyen yer; arada bir şey çalışmıyorsa iki kez okunabilir.
fn steady(e: &E) -> bool {
    match &e.kind {
        EK::Field(x, _) | EK::Unwrap(x) | EK::Upcast(x) => steady(x),
        EK::Index(x, i, _) => steady(x) && simple(slice_at(i).map_or(i, |s| s.0)),
        _ => matches!(e.kind, EK::Local(_) | EK::Global(_)),
    }
}

/// Kapların içinde bir yer mi (`v`, `h.x[i()]`)?
fn place(e: &E) -> bool {
    match &e.kind {
        EK::Field(x, _) | EK::Unwrap(x) | EK::Upcast(x) => place(x),
        EK::Index(x, _, IndexKind::Array | IndexKind::Map) => place(x),
        _ => matches!(e.kind, EK::Local(_) | EK::Global(_)),
    }
}

/// i. argüman, sonrası (`değiştir` yerlerinin indisleri dahil) ona yazmayan bir yerel yer: bekleyen hesaplardan sonra kopyasız okunabilir. Uzunluğu için yer ikinci kez
/// hesaplanır, indisleri bu yüzden yan etkisiz olmalıdır.
fn lone(e: &E, i: usize, out: &[E], inout: &[bool], parts: &[Part]) -> bool {
    let root = |e: &E| crate::erisim::place_path(e).map(|p| p.0);
    let Some(r @ crate::erisim::Root::Local(_)) = root(e) else { return false };
    place(e)
        && pure(e)
        && parts[i..].iter().flatten().all(|(a, b)| pure(a) && pure(b))
        && (0..out.len()).all(|j| j == i || (j < i || pure(&out[j])) && (inout.get(j) != Some(&true) || root(&out[j]) != Some(r)))
}

impl FnSig {
    /// Kaynakta yazılan parametre sayısı (sondaki gizliler hariç).
    pub(crate) fn visible(&self) -> usize {
        visible(&self.param_names)
    }

    pub(crate) fn has_slice(&self) -> bool {
        self.params.iter().any(is_slice)
    }

    /// Dilim parametrelerinin gizli başlangıç ve uzunluklarını sona ekler.
    pub(crate) fn add_slice_params(&mut self) {
        let of: Vec<String> = self.param_names.iter().zip(&self.params).filter(|(_, t)| is_slice(t)).map(|(n, _)| n.clone()).collect();
        for n in of {
            for what in ["baş", "boy"] {
                self.param_names.push(format!("\0{n}.{what}"));
                self.params.push(Ty::Int);
                self.defaults.push(None);
                self.inout.push(false);
            }
        }
    }
}

pub(crate) fn visible(names: &[String]) -> usize {
    names.iter().take_while(|n| !n.starts_with('\0')).count()
}

impl Checker {
    /// Parametre tipi: `dilim<T>` yalnız burada yazılır.
    pub(crate) fn param_type(&mut self, t: &TypeExpr) -> Ty {
        match t {
            TypeExpr::Generic(n, args, _) if n.text == "dilim" && args.len() == 1 && !self.generic_type_named("dilim") => {
                match self.resolve_type(&args[0]) {
                    Ty::Unknown => Ty::Unknown,
                    x => Ty::Array(std::rc::Rc::new(x), SLICE),
                }
            }
            _ => self.owner_type(t),
        }
    }

    pub(crate) fn slice_type_here(&mut self, sp: Span, args: usize) -> Ty {
        self.err(if args == 1 {
            bad("'dilim' yalnız adlı fonksiyonun ve yöntemin parametresinde yazılır", sp)
                .note("dilim başka bir dizinin parçasına bakar; saklansaydı dizi değişince ne göstereceği belli olmazdı")
                .suggest("saklamak için dizi<T> yazın; parçayı d.dizi() ya da v.dilim(a, b) kopyalar")
        } else {
            Diagnostic::error("T001", "'dilim' 1 tip parametresi alır", sp).suggest("örnek: dilim<bayt>")
        });
        Ty::Unknown
    }

    /// Dilimin (dizi, başlangıç, uzunluk) üçlüsü. `d`: dilim parametresinin kendisi.
    fn slice_parts(&mut self, d: E) -> (E, E, E) {
        let EK::Local(id) = d.kind else { unreachable!("iç hata: dilim parametre değil") };
        let (st, ln) = self.slice_locals(id);
        let sp = d.span;
        (E { ty: plain(&d.ty), ..d }, local(st, sp), local(ln, sp))
    }

    /// Dilim adı izinsiz yerde (değer olarak) kullanıldı.
    pub(crate) fn slice_as_value(&mut self, name: &str, captured: bool, sp: Span) -> E {
        self.err(if captured {
            bad(format!("'{name}' dilimi isimsiz fonksiyonun içinden kullanılamaz"), sp)
                .note("isimsiz fonksiyon saklanabilir, dilim çağrı bitince geçersizdir")
                .suggest(format!("önce kopyalayın: değişken {name}2 = {name}.dizi()"))
        } else {
            bad(format!("'{name}' bir dilim; değer olarak kullanılamaz"), sp)
                .note(METHODS)
                .suggest(format!("öğelerini kopyalayın: {name}.dizi(); ya da dilim<T> alan bir fonksiyona verin"))
        });
        mk(EK::Nil, Ty::Unknown, sp)
    }

    /// `d[i]`nin dizideki yeri. Dilim değilse olduğu gibi döner.
    pub(crate) fn slice_index(&mut self, o: E, i: E) -> (E, E) {
        if !is_slice(&o.ty) {
            return (o, i);
        }
        let (arr, st, ln) = self.slice_parts(o);
        let sp = i.span;
        (arr, native(Native::DilimSira, vec![i, st, ln], Ty::Int, sp))
    }

    /// Argüman dışında yazılan `v[a..b]`.
    pub(crate) fn part_as_value(&mut self, o: &E, idx: &Expr, sp: Span) -> bool {
        let ExprKind::Range(a, b, _) = &idx.kind else { return false };
        let of = match &o.ty {
            Ty::Array(..) => "dilim",
            Ty::Str => "parça",
            _ => return false,
        };
        for x in [a, b] {
            let _ = self.expr(x, Some(&Ty::Int));
        }
        self.err(if of == "dilim" {
            bad("parça yalnız 'dilim<T>' bekleyen argümanda yazılır", sp)
                .note("burada sonuç saklanır ya da değişir; kopya açıkça alınır")
                .suggest(if is_slice(&o.ty) { "kopyası: d.dizi().dilim(a, b)" } else { "kopyası: v.dilim(a, b)" })
        } else {
            bad("metnin parçası köşeli ayraçla alınmaz", sp).suggest("m.parça(a, b)")
        });
        true
    }

    /// `d.uzunluk()`, `d.boşMu()`, `d.dizi()`.
    pub(crate) fn slice_method(&mut self, o: E, name: &Name, args: &[Arg], sp: Span) -> E {
        self.mark(&name.text, name.span, crate::notlar::To::Native(Some("dizi".into()), name.text.clone()));
        let (arr, st, ln) = self.slice_parts(o);
        let what = name.text.as_str();
        if matches!(what, "uzunluk" | "boşMu" | "dizi") {
            self.check_args(what, &[], &[], args, sp);
        }
        match what {
            "uzunluk" => E { span: sp, ..ln },
            "boşMu" => mk(EK::Bin(IrBin::EqInt, Box::new(ln), Box::new(int(EK::Int(0), sp))), Ty::Bool, sp),
            "dizi" => slice_copy(arr, st, ln, sp),
            _ => {
                for a in args {
                    let _ = self.expr(&a.value, None);
                }
                let d = Diagnostic::error("T067", format!("dilimin '{what}' yöntemi yok"), name.span).note(METHODS);
                self.err(match what {
                    "ekle" | "sil" | "çıkar" | "araya" | "temizle" | "ekleHepsi" => {
                        d.suggest("dilim boyunu değiştiremez; parametreyi 'değiştir d: dizi<T>' yapın")
                    }
                    "dilim" => d.suggest("dilim<T> bekleyen argümanda parça: d[a..b]; kopyası: d.dizi().dilim(a, b)"),
                    "sırala" | "ters" => {
                        d.suggest(format!("d.dizi().{what}() yalnız kopyayı değiştirirdi; öğeleri d[i] ile yer değiştirin"))
                    }
                    _ => d.suggest(format!("kopyası üzerinde: d.dizi().{what}(...)")),
                });
                mk(EK::Nil, Ty::Unknown, sp)
            }
        }
    }

    /// `dilim<T>` bekleyen argüman: dizinin kendisi ya da parçası. Dönen değer dilimse tipi `dilim<T>` kalır.
    pub(crate) fn slice_source(&mut self, a: &Expr, elem: Option<&Ty>) -> (E, Part) {
        match &a.kind {
            ExprKind::Unsafe(head, x) => return self.claimed(*head, |s| s.slice_source(x, elem)),
            ExprKind::Memory(t, args) => return (self.memory(t, args, a.span), None),
            _ => {}
        }
        let want = elem.map(|t| Ty::array(t.clone()));
        if let ExprKind::Index(obj, idx) = &a.kind
            && let ExprKind::Range(lo, hi, incl) = &idx.kind
        {
            self.slice_ok = true;
            let o = self.expr(obj, None);
            if o.ty.is_unknown() {
                return (o, None);
            }
            if !matches!(o.ty, Ty::Array(..)) {
                if !self.part_as_value(&o, idx, a.span) {
                    let tn = self.tn(&o.ty);
                    self.err(bad(format!("'{tn}' tipinin parçası alınamaz"), a.span).note("parça dizi, dizi<T, N> ve dilimden alınır"));
                }
                return (mk(EK::Nil, Ty::Unknown, a.span), None);
            }
            if *incl {
                self.err(bad("parçada '..=' yazılamaz; son sınır hariçtir", idx.span).suggest("v[a..b + 1]"));
            }
            let mut bound = |x: &Expr| {
                let e = self.expr(x, Some(&Ty::Int));
                self.coerce(crate::denetci::wide_index(e, IndexKind::Array), &Ty::Int, x.span)
            };
            let (lo, hi) = (bound(lo), bound(hi));
            if let Ty::Array(_, n) = o.ty
                && n > 0
                && n != SLICE
                && let (Some(x), Some(y)) = (self.const_of(&lo), self.const_of(&hi))
            {
                let at = |k: i64| if k < 0 { k + n as i64 } else { k };
                if at(x) < 0 || at(y) > n as i64 || at(x) > at(y) {
                    self.err(bad(format!("[{x}..{y}] parçası dizinin dışında"), idx.span).label(format!("dizi {n} öğeli")));
                }
            }
            return (o, Some((lo, hi)));
        }
        self.slice_ok = true;
        let e = self.expr(a, want.as_ref());
        self.slice_ok = false;
        (e, None)
    }

    /// `pass_arg`a verilecek olağan dizi görünümü; öğe tipi parametreninkidir ya da tanıyı orası verir.
    pub(crate) fn slice_view(e: &E) -> E {
        E { ty: plain(&e.ty), ..e.clone() }
    }

    /// Çağrının dilim argümanlarını tamamlar: `out` görünen argümanlar, `parts` onların sınırları (dilim olmayanlarda `None`),
    /// `from` dilim argümanlarının denetimden önceki tipleri. Gizli başlangıç ve uzunlukları sona ekler.
    ///
    /// Sıra (kural 4): argümanlar soldan sağa, parçada dizi, `a`, `b`; sonra bütün sınır denetimleri. Hesaplanacak bir şey
    /// kalmayan sıradan çağrıda geçici açılmaz.
    pub(crate) fn finish_slices(&mut self, out: &mut Vec<E>, params: &[Ty], inout: &[bool], from: &[Ty], parts: Vec<Part>, sp: Span) {
        let n = out.len();
        if !params[..n].iter().any(is_slice) || out.iter().any(|e| e.ty.is_unknown()) {
            out.resize(params.len(), int(EK::Int(0), sp));
            return;
        }
        // i. argümandan sonra hesaplanacak bir şey var mı?
        let quiet = |i: usize, out: &[E]| {
            (i + 1..n).all(|j| simple(&out[j]) || inout.get(j) == Some(&true) && steady(&out[j]))
                && (i + 1..n).all(|j| parts[j].as_ref().is_none_or(|(a, b)| simple(a) && simple(b)))
                // Önceki parçanın sınır paniği, bu parçanın `a`, `b` hesabından önce gelmemeli; `değiştir` yerleri de (bu ve
                // öncekiler) ancak bütün argümanlardan sonra denetlenir.
                && parts[i].as_ref().is_none_or(|(a, b)| {
                    let first = parts[..i].iter().all(|p| p.is_none()) && (0..=i).all(|j| inout.get(j) != Some(&true) || simple(&out[j]));
                    simple(a) && simple(b) || first && pure(a) && pure(b)
                })
        };
        let quiet: Vec<bool> = (0..n).map(|i| quiet(i, out)).collect();
        // Sırası gelmiş ama konacak yeri olmayan hesaplar; sonraki argümanın başına, kalmazsa gizli parametreye konur.
        let mut carry: Vec<S> = Vec::new();
        let mut views = Vec::new();
        for i in 0..n {
            let io = inout.get(i) == Some(&true);
            let e = std::mem::replace(&mut out[i], int(EK::Int(0), sp));
            let source = match e.kind {
                EK::Local(id) if is_slice(&from[i]) => Some(self.slice_locals(id)),
                _ => None,
            };
            if crate::guvensiz::is_memory(&e) {
                // Sahibi olmayan tampon kendi yerelinde durur: iki kez hesaplanmaz, yerel üretici onu bırakmaz.
                let (t, ty, asp) = (self.new_local(), e.ty.clone(), e.span);
                let l = mk(EK::Local(t), ty.clone(), asp);
                carry.push(S::Let(t, e));
                out[i] = if io { l.clone() } else { mk(EK::Seq(std::mem::take(&mut carry), Box::new(l.clone())), ty, asp) };
                views.push((l, None, from[i].clone(), None, asp));
                continue;
            }
            let calm = |carry: &[S]| carry.iter().all(|s| matches!(s, S::Let(_, x) if pure(x)));
            let mut e = if carry.is_empty() || constant(&e) || simple(&e) && calm(&carry) {
                e
            } else if io || place(&e) && calm(&carry) {
                self.carry_into_place(e, &mut carry, io)
            } else if lone(&e, i, out, inout, &parts) {
                let (ty, esp) = (e.ty.clone(), e.span);
                mk(EK::Seq(std::mem::take(&mut carry), Box::new(e)), ty, esp)
            } else {
                let (t, ty, esp) = (self.new_local(), e.ty.clone(), e.span);
                let mut pre = std::mem::take(&mut carry);
                pre.push(S::Let(t, e));
                mk(EK::Seq(pre, Box::new(mk(EK::Local(t), ty.clone(), esp))), ty, esp)
            };
            if !is_slice(&params[i]) {
                out[i] = e;
                continue;
            }
            let asp = e.span;
            // Uzunluğun okunacağı görünüm.
            let mut now = false;
            let view = if source.is_some() || quiet[i] && steady(&e) {
                E { span: asp, ..e.clone() }
            } else if io || place(&e) {
                let (arg, view) = if steady(&e) { (e.clone(), e) } else { self.pin_place(e) };
                e = arg;
                now = !io;
                view
            } else if let EK::Seq(_, x) = &e.kind {
                (**x).clone()
            } else {
                let (t, ty) = (self.new_local(), e.ty.clone());
                let l = mk(EK::Local(t), ty.clone(), asp);
                e = mk(EK::Seq(vec![S::Let(t, e)], Box::new(l.clone())), ty, asp);
                l
            };
            // Okunan parça yazıldığı andaki diziye bakar: uzunluğu da o andakidir.
            let view = if now && matches!(from[i], Ty::Array(_, 0)) {
                let t = self.new_local();
                carry.push(S::Let(t, native(Native::DiziUzunluk, vec![view], Ty::Int, asp)));
                local(t, asp)
            } else {
                view
            };
            let part = parts[i].clone().map(|(a, b)| {
                let mut hold = |x: E| {
                    if constant(&x) || quiet[i] {
                        return x;
                    }
                    let (t, xsp) = (self.new_local(), x.span);
                    carry.push(S::Let(t, x));
                    local(t, xsp)
                };
                let a = hold(a);
                (a, hold(b))
            });
            out[i] = e;
            views.push((view, source, from[i].clone(), part, asp));
        }
        for (view, source, ty, part, asp) in views {
            let (base, len) = match &ty {
                _ if source.is_some() => source.map(|(st, ln)| (local(st, asp), local(ln, asp))).unwrap(),
                Ty::Array(_, n) if *n > 0 => (int(EK::Int(0), asp), int(EK::Int(*n as i64), asp)),
                _ if view.ty == Ty::Int => (int(EK::Int(0), asp), view),
                _ => (int(EK::Int(0), asp), native(Native::DiziUzunluk, vec![view], Ty::Int, asp)),
            };
            let (st, ln) = match part {
                None => (base, len),
                Some((a, b)) => {
                    let cut = native(Native::DilimBoy, vec![len.clone(), a.clone(), b.clone()], Ty::Int, asp);
                    let st = if matches!(a.kind, EK::Int(0)) {
                        base
                    } else {
                        add(base, native(Native::DilimBas, vec![len, a, b], Ty::Int, asp))
                    };
                    (st, cut)
                }
            };
            let st = if carry.is_empty() { st } else { int(EK::Seq(std::mem::take(&mut carry), Box::new(st)), asp) };
            out.extend([st, ln]);
        }
    }

    /// Bekleyen hesapları yerin ilk indisinin önüne koyar; indis yoksa beklemeye devam ederler. `late`: yer çağrı anında
    /// çözülür, sabit indisin denetimi zaten sonradır.
    fn carry_into_place(&mut self, e: E, carry: &mut Vec<S>, late: bool) -> E {
        let E { kind, ty, span } = e;
        let kind = match kind {
            EK::Field(x, i) => EK::Field(Box::new(self.carry_into_place(*x, carry, late)), i),
            EK::Unwrap(x) => EK::Unwrap(Box::new(self.carry_into_place(*x, carry, late))),
            EK::Upcast(x) => EK::Upcast(Box::new(self.carry_into_place(*x, carry, late))),
            EK::Index(x, i, k) if slice_at(&i).is_some() => {
                let x = self.carry_into_place(*x, carry, late);
                let i = if carry.is_empty() { *i } else { inside(*i, |j| before(carry, j)) };
                EK::Index(Box::new(x), Box::new(i), k)
            }
            EK::Index(x, i, k) => {
                let x = self.carry_into_place(*x, carry, late);
                let i = if carry.is_empty() || late && constant(&i) { *i } else { before(carry, *i) };
                EK::Index(Box::new(x), Box::new(i), k)
            }
            k => k,
        };
        E { kind, ty, span }
    }

    /// Yeri ikiye ayırır: argüman (indisler geçiciye de yazılır) ve aynı yeri geçicilerden okuyan görünüm.
    fn pin_place(&mut self, e: E) -> (E, E) {
        let E { kind, ty, span } = e;
        let two = |a: EK, b: EK| (mk(a, ty.clone(), span), mk(b, ty.clone(), span));
        match kind {
            EK::Field(x, i) => {
                let (a, b) = self.pin_place(*x);
                two(EK::Field(Box::new(a), i), EK::Field(Box::new(b), i))
            }
            EK::Unwrap(x) => {
                let (a, b) = self.pin_place(*x);
                two(EK::Unwrap(Box::new(a)), EK::Unwrap(Box::new(b)))
            }
            EK::Upcast(x) => {
                let (a, b) = self.pin_place(*x);
                two(EK::Upcast(Box::new(a)), EK::Upcast(Box::new(b)))
            }
            EK::Index(x, i, k) => {
                let (a, b) = self.pin_place(*x);
                if let Some((j, ..)) = slice_at(&i) {
                    // Yalnız sıra sabitlenir; dilimin sınırı yer çözülürken denetlenir (dizideki gibi).
                    if constant(j) {
                        return two(EK::Index(Box::new(a), i.clone(), k), EK::Index(Box::new(b), i, k));
                    }
                    let t = self.new_local();
                    let view = inside((*i).clone(), |j| mk(EK::Local(t), j.ty, j.span));
                    let arg = inside(*i, |j| {
                        let l = mk(EK::Local(t), j.ty.clone(), j.span);
                        before(&mut vec![S::Let(t, j)], l)
                    });
                    return two(EK::Index(Box::new(a), Box::new(arg), k), EK::Index(Box::new(b), Box::new(view), k));
                }
                if constant(&i) {
                    return two(EK::Index(Box::new(a), i.clone(), k), EK::Index(Box::new(b), i, k));
                }
                let (t, ity, isp) = (self.new_local(), i.ty.clone(), i.span);
                let l = mk(EK::Local(t), ity.clone(), isp);
                let held = mk(EK::Seq(vec![S::Let(t, *i)], Box::new(l.clone())), ity, isp);
                two(EK::Index(Box::new(a), Box::new(held), k), EK::Index(Box::new(b), Box::new(l), k))
            }
            k => two(k.clone(), k),
        }
    }

    /// `her x d içinde`nin gezeceği (dizi, baş, son).
    pub(crate) fn slice_range(&mut self, d: E) -> (E, E, E) {
        let (arr, st, ln) = self.slice_parts(d);
        let end = add(st.clone(), ln);
        (arr, st, end)
    }

    /// Dilimin öğeleri ayrı bir dizi olarak.
    pub(crate) fn slice_snapshot(&mut self, d: E) -> E {
        let sp = d.span;
        let (arr, st, ln) = self.slice_parts(d);
        slice_copy(arr, st, ln, sp)
    }

    /// `Tip.baytlardan(d, s)`: dilimdeki `s`, dizideki yer olur; sığmıyorsa -1 (sonuç `yok`).
    pub(crate) fn slice_bytes_at(&mut self, d: E, s: E, size: u64) -> (E, E) {
        let (arr, st, ln) = self.slice_parts(d);
        let sp = s.span;
        let (t, r) = (self.new_local(), self.new_local());
        let bin = |op, a: E, b: E, ty| mk(EK::Bin(op, Box::new(a), Box::new(b)), ty, sp);
        let room = bin(IrBin::SubInt, ln, int(EK::Int(size as i64), sp), Ty::Int);
        let fits = bin(IrBin::LeInt, local(t, sp), room, Ty::Bool);
        let positive = bin(IrBin::LeInt, int(EK::Int(0), sp), local(t, sp), Ty::Bool);
        let ok = mk(EK::And(Box::new(positive), Box::new(fits)), Ty::Bool, sp);
        let pre = vec![S::Let(t, s), S::Let(r, int(EK::Int(-1), sp)), S::If(vec![(ok, vec![S::SetLocal(r, add(st, local(t, sp)))])], None)];
        (arr, int(EK::Seq(pre, Box::new(local(r, sp))), sp))
    }
}

/// `d[i]`nin dizideki sırasıysa (i, başlangıç, uzunluk).
pub(crate) fn slice_at(i: &E) -> Option<(&E, &E, &E)> {
    match &i.kind {
        EK::Native(n, xs) if *n == Native::DilimSira as u16 => Some((&xs[0], &xs[1], &xs[2])),
        _ => None,
    }
}

/// `DilimSira(i, …)` içindeki `i`yi değiştirir.
fn inside(e: E, f: impl FnOnce(E) -> E) -> E {
    let EK::Native(n, mut xs) = e.kind else { unreachable!("iç hata: dilim sırası değil") };
    let i = xs.remove(0);
    xs.insert(0, f(i));
    E { kind: EK::Native(n, xs), ..e }
}

fn before(carry: &mut Vec<S>, e: E) -> E {
    let (ty, sp) = (e.ty.clone(), e.span);
    mk(EK::Seq(std::mem::take(carry), Box::new(e)), ty, sp)
}

/// Dilim çağrısının argümanlarında açılan, başka argümandan da okunan geçiciler (`finish_slices`in koyduğu yerler).
pub(crate) fn held_locals(args: &[E]) -> Vec<LocalId> {
    fn go(e: &E, out: &mut Vec<LocalId>) {
        match &e.kind {
            EK::Seq(ss, x) => {
                for s in ss {
                    if let S::Let(id, v) = s {
                        out.push(*id);
                        go(v, out);
                    }
                }
                go(x, out);
            }
            EK::Field(x, _) | EK::Unwrap(x) | EK::Upcast(x) => go(x, out),
            EK::Index(x, i, _) => {
                go(x, out);
                go(slice_at(i).map_or(i, |s| s.0), out);
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    args.iter().for_each(|a| go(a, &mut out));
    out
}

/// Gizli uzunluk parçanınkiyse (kaynağın uzunluğu, a, b).
pub(crate) fn cut_args(ln: &E) -> Option<&[E]> {
    match &ln.kind {
        EK::Native(n, xs) if *n == Native::DilimBoy as u16 => Some(xs),
        _ => None,
    }
}

fn slice_copy(arr: E, st: E, ln: E, sp: Span) -> E {
    let ty = arr.ty.clone();
    let end = add(st.clone(), ln);
    native(Native::DiziDilim, vec![arr, st, end], ty, sp)
}
