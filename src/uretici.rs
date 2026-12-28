//! Kod üretici: tipli IR'yi yazmaç tabanlı bayt koduna çevirir.
//!
//! Yazmaç ataması Lua'daki gibi tek geçişlidir: parametreler 0..n, yereller
//! tanımlandıkları sırayla sonraki boş yazmaca, ara değerler en üste yığın
//! düzeninde yerleşir. Blok bitince bloğun yazmaçları geri verilir.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use crate::denetci::Checker;
use crate::hata::{Diagnostic, Source, Span};
use crate::komut::*;
use crate::kutuphane::imzalar::{self, Native};
use crate::tip::*;

#[derive(Debug, Clone)]
pub struct RtStruct {
    pub name: String,
    pub fields: Vec<(String, TyId)>,
    /// `bitler` ise parçaları (gösterim için).
    pub bits: Option<Vec<BitPart>>,
    /// `Küme<T>`: öğeleri yazılır (öneri 043).
    pub set: bool,
}

#[derive(Debug, Clone)]
pub struct RtVariant {
    pub name: String,
    pub fields: Vec<(String, TyId)>,
}

#[derive(Debug, Clone)]
pub struct RtEnum {
    pub name: String,
    pub variants: Vec<RtVariant>,
}

#[derive(Debug, Clone)]
pub struct IfaceSlot {
    pub iface: IfaceId,
    pub method: u32,
    pub name: String,
    pub nargs: u32,
}

/// Çalıştırılabilir program: fonksiyonlar ve çalışma anı tip bilgisi.
/// Etkileşimli kabukta her girdiyle büyür.
#[derive(Default, Clone)]
pub struct Program {
    pub chunks: Vec<Arc<Chunk>>,
    /// Sanal makineye henüz yüklenmemiş ilk parça sırası.
    pub loaded: usize,
    pub types: Vec<RtTy>,
    /// `RtTy::Unit` adları.
    pub units: Vec<String>,
    /// Tipin içinde (her derinlikte) ondalık var mı? Varsa aynı nesne bile kendine eşit olmayabilir (SayıDeğil).
    pub has_float: Vec<bool>,
    type_index: HashMap<RtTy, TyId>,
    pub structs: Vec<RtStruct>,
    pub enums: Vec<RtEnum>,
    /// Yerleşiklerin hata tipleri: ad → çeşit (denetçinin bağladığı kimlik). Kutuda: yalnız hata yolunda
    /// okunur; çalıştırıcının sıcak alanlarının yerleşimini değiştirmesin (ölçüm, öneri 002 göçü).
    pub native_errors: Box<HashMap<&'static str, u32>>,
    /// NewVariant için: (çeşit, durum, alan sayısı)
    pub variants: Vec<(u32, u32, u32)>,
    variant_index: HashMap<(u32, u32), u16>,
    pub iface_slots: Vec<IfaceSlot>,
    slot_index: HashMap<(IfaceId, u32), u16>,
    /// vtables[slot][yapı] = fonksiyon (u32::MAX: yok)
    pub vtables: Vec<Vec<u32>>,
    pub globals: Vec<String>,
    /// Çalışma anında dışlayıcılığı izlenen küresel yerler ve kaynakta görünen adları (öneri 005, 4.4).
    pub places: Vec<(crate::erisim::GPath, String)>,
    pub sources: Vec<Arc<Source>>,
    /// `başlat` yerleri: sarmalayıcı fonksiyon → aktarım bilgisi (öneri 007).
    pub tasks: HashMap<u32, crate::kutuphane::gorev::TaskInfo>,
}

impl Program {
    pub fn intern(&mut self, t: RtTy) -> TyId {
        if let Some(&i) = self.type_index.get(&t) {
            return i;
        }
        let i = self.types.len() as TyId;
        self.types.push(t.clone());
        self.type_index.insert(t, i);
        i
    }

    /// `has_float` tablosunu bütün tipler için yeniden kurar (özyineli tipler: sabit noktaya kadar).
    pub fn mark_floats(&mut self) {
        let mut has = vec![false; self.types.len()];
        loop {
            let of = |fs: &[(String, TyId)]| fs.iter().any(|(n, t)| !n.starts_with('\0') && has[*t as usize]);
            let next: Vec<bool> = self
                .types
                .iter()
                .map(|t| match *t {
                    RtTy::Float | RtTy::Unit(_) | RtTy::Iface(_) => true,
                    RtTy::Int | RtTy::U64 | RtTy::Money | RtTy::Bits(_) | RtTy::Bool | RtTy::Str | RtTy::Nil | RtTy::Func => false,
                    RtTy::Array(e) | RtTy::Map(_, e) | RtTy::Optional(e) => has[e as usize],
                    RtTy::Struct(s) => of(&self.structs[s as usize].fields),
                    RtTy::Enum(e) => self.enums[e as usize].variants.iter().any(|v| of(&v.fields)),
                })
                .collect();
            if next == has {
                self.has_float = has;
                return;
            }
            has = next;
        }
    }

    pub fn rt_ty(&mut self, t: &Ty) -> TyId {
        let r = match t {
            Ty::Num(Num::U64) | Ty::Device(_) => RtTy::U64,
            Ty::Int | Ty::Num(_) => RtTy::Int,
            Ty::Money => RtTy::Money,
            Ty::Float => RtTy::Float,
            Ty::Unit(u) => {
                let n = crate::birim::name(u);
                RtTy::Unit(self.units.iter().position(|x| *x == n).unwrap_or_else(|| {
                    self.units.push(n);
                    self.units.len() - 1
                }) as u32)
            }
            Ty::Bool => RtTy::Bool,
            Ty::Str => RtTy::Str,
            Ty::Nil | Ty::Never | Ty::Unknown => RtTy::Nil,
            Ty::Array(e, _) => {
                let e = self.rt_ty(e);
                RtTy::Array(e)
            }
            Ty::Map(k, v) => {
                let k = self.rt_ty(k);
                let v = self.rt_ty(v);
                RtTy::Map(k, v)
            }
            Ty::Struct(s) => RtTy::Struct(*s),
            Ty::Bits(s, _) => RtTy::Bits(*s),
            Ty::Enum(e) => RtTy::Enum(*e),
            Ty::Iface(i) => RtTy::Iface(*i),
            Ty::Func(_) => RtTy::Func,
            Ty::Optional(t) => {
                let t = self.rt_ty(t);
                RtTy::Optional(t)
            }
        };
        self.intern(r)
    }
}

/// Sabit boyutlu mu (öneri 005, 4.8): sayı, `mantık`, ve yalnız bunlardan oluşan yapı, çeşit ve `T?`.
/// Bunlar her profilde örtük kopyalanır (yerel derlemede yerinde durur, kopyası ayırma yapmaz).
pub(crate) fn fixed_size(t: &Ty, ck: &Checker, depth: u32) -> bool {
    if depth > 32 {
        return false; // kendine dönen tip: sabit boyutlu olamaz
    }
    match t {
        Ty::Int | Ty::Num(_) | Ty::Money | Ty::Bits(..) | Ty::Device(_) | Ty::Float | Ty::Unit(_) | Ty::Bool | Ty::Nil | Ty::Never => true,
        Ty::Optional(x) => fixed_size(x, ck, depth + 1),
        Ty::Struct(s) => ck.structs[*s as usize].fields.iter().all(|(_, f)| fixed_size(f, ck, depth + 1)),
        Ty::Enum(e) => ck.enums[*e as usize].variants.iter().all(|v| v.fields.iter().all(|(_, f)| fixed_size(f, ck, depth + 1))),
        _ => false,
    }
}

fn is_prim(t: &Ty) -> bool {
    matches!(
        t,
        Ty::Int
            | Ty::Num(_)
            | Ty::Money
            | Ty::Bits(..)
            | Ty::Device(_)
            | Ty::Float
            | Ty::Unit(_)
            | Ty::Bool
            | Ty::Nil
            | Ty::Never
            | Ty::Unknown
    )
}

// ---- değer kipi (öneri 005, 4.9; varsayılan) ----

/// Yerinde değiştirilebilen bileşik değer mi (yapı, dizi, harita; arayüz arkasında da)?
/// Çeşitler yerinde değişmez; içlerindeki bileşik değerler `eşle` bağlamasında paylaşılır.
pub(crate) fn is_composite(t: &Ty) -> bool {
    match t {
        Ty::Array(..) | Ty::Map(..) | Ty::Struct(_) | Ty::Iface(_) | Ty::Unknown => true,
        Ty::Optional(x) => is_composite(x),
        _ => false,
    }
}

/// İfadenin değeri kimsenin tutmadığı yeni bir nesne mi? Değilse kopya noktasında paylaşılır.
/// Kullanıcı fonksiyonlarının sonucu tazedir: `döndür` yer okumasını paylaşarak döner.
pub(crate) fn is_fresh(e: &E) -> bool {
    match &e.kind {
        EK::Call(..)
        | EK::CallValue(..)
        | EK::CallIface(..)
        | EK::Array(_)
        | EK::Map(_)
        | EK::NewStruct(..)
        | EK::NewVariant(..)
        | EK::Closure(..)
        | EK::FuncRef(_)
        | EK::Range(..)
        | EK::Recast(_)
        | EK::Nil => true,
        // Bileşik argümanı olmayan yerleşik var olan bir kabın öğesini döndüremez (`metin.böl`, json çözümleme).
        EK::Native(id, args) => FRESH_NATIVES.iter().any(|n| *n as u16 == *id) || args.iter().all(|a| !is_composite(&a.ty)),
        EK::Wrap(x) | EK::Unwrap(x) | EK::Upcast(x) | EK::Seq(_, x) => is_fresh(x),
        EK::Coalesce(a, b) => is_fresh(a) && is_fresh(b),
        _ => false,
    }
}

/// Yeni kap döndüren yerleşikler (öğelerini VM paylaşılmış işaretler: `uygulama::call`).
const FRESH_NATIVES: &[Native] = &[
    Native::DiziDilim,
    Native::DiziKopya,
    Native::Kopya,
    Native::DiziSuz,
    Native::DiziDonustur,
    Native::DiziBirlesik,
    Native::HaritaAnahtarlar,
    Native::HaritaDegerler,
    Native::AralikDizi,
];

/// Alıcısını (ilk argüman) değiştiren yerleşikler: alıcı bir yer olarak tekilleştirilir.
const MUTATING_NATIVES: &[Native] = &[
    Native::DiziEkle,
    Native::DiziCikar,
    Native::DiziSil,
    Native::DiziAraya,
    Native::DiziSirala,
    Native::DiziSiralaFn,
    Native::DiziTers,
    Native::DiziTemizle,
    Native::DiziEkleHepsi,
    Native::HaritaSil,
    Native::HaritaTemizle,
    Native::DosyaParcaOku,
    Native::UcOku,
    Native::UcProgramOku,
];

pub(crate) fn native_mutates(id: u16) -> bool {
    MUTATING_NATIVES.iter().any(|n| *n as u16 == id)
}

/// Yerleşiğin i. argümanı kaba konuyor ya da sonuca dönüyor mu (kopya noktası)?
pub(crate) fn native_stores(id: u16, i: usize) -> bool {
    (id == Native::DiziEkle as u16 && i == 1) || (id == Native::DiziAraya as u16 && i == 2) || (id == Native::DiziIndirge as u16 && i == 1)
}

/// Bir yer zincirinin hazırlanmış basamakları (indis ifadeleri önceden hesaplanır).
enum Step {
    Local(Reg),
    /// Küresel ve dışlayıcılığı izleniyorsa yerin sırası (`Program::places`).
    Global(u16, Option<u16>),
    Temp(Reg),
    Field(u8),
    /// İndis yazmacı ve indis ifadesinin satırı (sınır ve anahtar paniği orayı gösterir).
    Idx(Reg, u32),
    /// Dilimin sırası; başlangıcı ve uzunluğu son yazmaçta yan yana.
    Slice(Reg, u32, Reg),
    Key(Reg, u32),
    /// Daraltılmış `T?`nin ilkel içi (`tam?` iken `tam`): okurken kutu açılır, yazarken yeni kutu konur. Hep son basamaktır.
    Unbox,
}

/// Çağrı argümanlarının politikası.
#[derive(Clone, Copy)]
enum ArgMode {
    /// Kullanıcı fonksiyonunun doğrudan çağrısı: `değiştir` parametreleri yer olarak geçer (geri yazılır),
    /// `değiştir öz` alıcısı tekilleştirilip ödünç verilir, okunur argümanlar ödünç ya da paylaşılarak.
    Call(FuncId),
    /// Arayüz yöntemi: alıcı (`first`) `değiştir öz` ise yer, öteki argümanlar okunur.
    Iface { mutating: bool, replaces: bool },
    /// Fonksiyon değeri (`first`): argümanlar paylaşılır.
    Value,
    /// Kurucu (dizi, harita, yapı, çeşit, kapanış yakalaması): her değer kopya noktası.
    Ctor,
    /// Yerleşik: alıcı değiştiriliyorsa yer; yalnız kaba konan argümanlar kopya noktası.
    Native(u16),
}

#[derive(Clone, Copy, PartialEq)]
enum ArgKind {
    Plain,
    Copy,
    /// Yer: önce hazırlanır, öteki argümanlardan sonra tekilleştirilir; `değiştir` ise dönüşte geri yazılır.
    Place {
        write_back: bool,
    },
}

/// Yan etkisiz bir yer mi (değişken, alan ve indis zinciri)?
pub(crate) fn is_place(e: &E) -> bool {
    match &e.kind {
        EK::Local(_) | EK::Global(_) => true,
        EK::Field(x, _) | EK::Index(x, _, IndexKind::Array | IndexKind::Map) => is_place(x),
        EK::Unwrap(x) => is_place(x),
        EK::Upcast(x) => !is_prim(&e.ty) && is_place(x),
        _ => false,
    }
}

struct LoopCtx {
    breaks: Vec<usize>,
    continues: Vec<usize>,
}

struct FnState {
    fid: FuncId,
    chunk: Chunk,
    regs: Vec<Option<Reg>>,
    /// Yazmacı çağrıdan önce ayrılmış geçiciler (`call_user`, dilim).
    held: std::collections::HashSet<LocalId>,
    free: u32,
    max: u32,
    loops: Vec<LoopCtx>,
    line: u32,
    is_main: bool,
    /// Bu fonksiyon iki kanallı döner mi (`döndür Hatalı(h)` → RetErr)?
    two_channel: bool,
    consts: HashMap<u64, u16>,
    strs: HashMap<Rc<str>, u16>,
    /// Döngü öncesi yazmaca alınmış sabitler: (bitler, ondalık mı) → yazmaç.
    hoisted: HashMap<(u64, bool), Reg>,
    /// Fonksiyon sonuna konacak hata yolları: (Jmp konumu, gövde, o andaki boş yazmaç).
    cold: Vec<(usize, Vec<S>, u32)>,
    /// Değer kipinde ödünç alınmış parametreler (yazmaç = parametre sırası): okunur parametreler ve
    /// `öz` (`değiştir öz` de: çağıran yeri tekilleştirip verir). Onlardan kopya hemen alınır (`Copy`),
    /// `öz`'e yazarken tekilleştirme gerekmez. `değiştir` parametreleri sahiplidir ve geri yazılır.
    borrowed: Vec<bool>,
    /// Değer kipi: yazılan yer önce tekilleştirildiyse (yan etkisiz sağ taraf), sağ taraftaki aynı yerin
    /// okumaları tekil yaprağın yazmacından yapılır (`h[k].adet += 1` haritaya bir kez bakar).
    subst: Option<(E, Reg)>,
    /// Değer kipi: öğeyi paylaşım biti kurmadan ödünç alan döngü değişkenleri (ondan kopya hemen alınır).
    borrowed_locals: std::collections::HashSet<LocalId>,
    /// Değer kipi: döndürülürken taşınamayan yereller (`değiştir` parametreleri, yakalanan değerler):
    /// nesneyi başka bir yer de tutar, dönüşte paylaşılır.
    no_move: std::collections::HashSet<LocalId>,
}

pub struct Gen<'a> {
    pub prog: &'a mut Program,
    ck: &'a Checker,
    f: FnState,
    /// Bu fonksiyonda yalnız okunan yereller; ilk sabit tabloda kurulur.
    lends: Option<crate::erisim::Lends>,
    /// Değer kipinde fonksiyonların yazabileceği küreseller (`erisim::global_writes`).
    replaces: Rc<Vec<bool>>,
    gwrites: Rc<Vec<crate::erisim::GlobalWrites>>,
    loans: Rc<crate::erisim::Loans>,
    pub errors: Vec<Diagnostic>,
    src: Arc<Source>,
    /// Konumsuz ifadenin (kapanışın yakaladığı değer) kopya tanısı için yedek konum.
    span_hint: Option<Span>,
}

const MAX_REGS: u32 = 250;

/// Denetçinin `from` sırasından itibaren ürettiği fonksiyonları derler.
pub fn generate(prog: &mut Program, ck: &Checker, from: usize) -> Vec<Diagnostic> {
    sync_metadata(prog, ck);
    let mut errors = Vec::new();
    // Derlenemeyen önceki girdilerin (kabuk) fonksiyon yuvaları için yer tutucu.
    while prog.chunks.len() < ck.funcs.len() {
        prog.chunks.push(Arc::new(Chunk {
            name: "<derlenmedi>".into(),
            code: vec![Op::RetNil],
            lines: vec![0],
            nregs: 1,
            ..Default::default()
        }));
    }
    let replaces = Rc::new(if crate::bellek::value_mode() { crate::erisim::replaces_self(ck) } else { Vec::new() });
    let gwrites = Rc::new(if crate::bellek::value_mode() { crate::erisim::global_writes(ck) } else { Vec::new() });
    let loans = Rc::new(if crate::bellek::value_mode() { crate::erisim::loans(ck) } else { Default::default() });
    for fid in from..ck.funcs.len() {
        let Some(f) = &ck.funcs[fid] else { continue };
        let src = prog.sources.get(f.source as usize).cloned().unwrap_or_else(|| Source::new("?", ""));
        let mut g = Gen {
            prog,
            ck,
            f: FnState {
                fid: fid as FuncId,
                chunk: Chunk { name: f.name.clone(), source: f.source, ..Default::default() },
                regs: vec![None; f.num_locals as usize],
                held: Default::default(),
                free: 0,
                max: 0,
                loops: Vec::new(),
                line: 0,
                is_main: f.name == "<ana>",
                two_channel: ck.sigs[fid].two_channel,
                consts: HashMap::new(),
                strs: HashMap::new(),
                hoisted: HashMap::new(),
                cold: Vec::new(),
                borrowed: if crate::bellek::value_mode() {
                    let sig = &ck.sigs[fid];
                    let method = sig.param_names.first().is_some_and(|n| n == "öz") && !replaces.get(fid).copied().unwrap_or(false);
                    (0..f.num_params as usize).map(|i| (method && i == 0) || !sig.inout.get(i).copied().unwrap_or(false)).collect()
                } else {
                    Vec::new()
                },
                subst: None,
                borrowed_locals: Default::default(),
                no_move: if crate::bellek::value_mode() {
                    let sig = &ck.sigs[fid];
                    // `indirge` biriktiricisi `değiştir` olsa da taşınır: yerleşik eski değeri bir daha okumaz (S-9).
                    let acc = ck.acc_lambdas.contains(&(fid as FuncId));
                    (0..f.num_params)
                        .filter(|i| !acc && sig.inout.get(*i as usize).copied().unwrap_or(false))
                        .chain(f.captures.iter().copied())
                        .collect()
                } else {
                    Default::default()
                },
            },
            lends: None,
            replaces: replaces.clone(),
            gwrites: gwrites.clone(),
            loans: loans.clone(),
            errors: Vec::new(),
            src,
            span_hint: None,
        };
        let chunk = g.function(f);
        errors.extend(g.errors);
        prog.chunks[fid] = Arc::new(chunk);
    }
    build_vtables(prog, ck);
    errors
}

fn sync_metadata(prog: &mut Program, ck: &Checker) {
    prog.structs.clear();
    for s in &ck.structs {
        let fields = s.fields.iter().map(|(n, t)| (n.clone(), prog.rt_ty(t))).collect();
        // Genel örneklerde görünen ad tip argümansızdır: Kutu<tam> → Kutu
        let name = s.name.split('<').next().unwrap_or(&s.name).to_string();
        prog.structs.push(RtStruct { name, fields, bits: s.bits.as_ref().map(|b| b.parts.clone()), set: s.is_set() });
    }
    prog.enums.clear();
    prog.native_errors = Box::new(ck.native_errors.clone());
    for e in &ck.enums {
        let variants = e
            .variants
            .iter()
            .map(|v| RtVariant { name: v.name.clone(), fields: v.fields.iter().map(|(n, t)| (n.clone(), prog.rt_ty(t))).collect() })
            .collect();
        let name = e.name.split('<').next().unwrap_or(&e.name).to_string();
        prog.enums.push(RtEnum { name, variants });
    }
    prog.globals = ck.globals.iter().map(|g| g.name.clone()).collect();
    for t in &ck.task_starts {
        let info = crate::kutuphane::gorev::TaskInfo {
            name: ck.sigs[t.func as usize].name.clone(),
            caps: t.caps.iter().map(|x| prog.rt_ty(x)).collect(),
            ret: prog.rt_ty(&t.ret),
            consts: t.consts.iter().map(|g| (*g, prog.rt_ty(&ck.globals[*g as usize].ty))).collect(),
        };
        prog.tasks.insert(t.thunk, info);
    }
}

fn build_vtables(prog: &mut Program, ck: &Checker) {
    prog.vtables.clear();
    for slot in &prog.iface_slots {
        let mname = &ck.ifaces[slot.iface as usize].methods[slot.method as usize].0;
        // Satır: önce yapılar (yapı numarası), ardından çeşitler (yapı sayısı + çeşit numarası).
        let find = |ifaces: &[IfaceId], methods: &[(String, FuncId)]| {
            if !ifaces.contains(&slot.iface) {
                return u32::MAX;
            }
            methods.iter().find(|(n, _)| n == mname).map_or(u32::MAX, |m| m.1)
        };
        let row =
            ck.structs.iter().map(|s| find(&s.ifaces, &s.methods)).chain(ck.enums.iter().map(|e| find(&e.ifaces, &e.methods))).collect();
        prog.vtables.push(row);
    }
}

impl<'a> Gen<'a> {
    // ---- değer kipi (öneri 005, 4.9) ----

    #[inline]
    fn vmode(&self) -> bool {
        crate::bellek::value_mode()
    }

    // ---- dışlayıcılık (öneri 005, 4.4) ----

    fn place_id(&mut self, p: &crate::erisim::GPath) -> u16 {
        if let Some(i) = self.prog.places.iter().position(|(q, _)| q == p) {
            return i as u16;
        }
        let name = crate::erisim::place_name(self.ck, p);
        self.prog.places.push((p.clone(), name));
        (self.prog.places.len() - 1) as u16
    }

    /// Küresel erişimin izlenen yeri; ana program denetlenmez (ödünç yalnız çağrı sürerken açıktır, o sırada
    /// ana programın kendi kodu çalışmaz).
    fn global_place(&mut self, g: crate::tip::GlobalId, sp: Span) -> Option<u16> {
        if !self.vmode() || self.f.is_main {
            return None;
        }
        let p = self.loans.access.get(&(self.f.fid, sp.start, sp.end)).filter(|p| p.0 == g).cloned().unwrap_or((g, Vec::new()));
        self.loans.checked(&p).then(|| self.place_id(&p))
    }

    /// Dışlayıcılık yerleşiği; sonucu (kullanılmaz) boş bir yazmaca gider, çağrı penceresine dokunmaz.
    fn loan_op(&mut self, n: Native, v: u16) {
        let save = self.f.free;
        let a = self.alloc();
        self.emit(Op::Native { a, id: n as u16 });
        self.emit(Op::Arg { v });
        self.f.free = save;
    }

    fn loan_check(&mut self, p: Option<u16>) {
        if let Some(p) = p {
            self.loan_op(Native::OduncDenetle, p);
        }
    }

    /// Çağrı komutundan hemen önce: süresince açık kalacak `değiştir` erişimleri. Dönen sayı `loan_end`e verilir.
    fn loan_begin(&mut self, sp: Span) -> u8 {
        let Some(v) = self.loans.sites.get(&(self.f.fid, sp.start, sp.end)).cloned() else { return 0 };
        for p in &v {
            let p = self.place_id(p);
            self.loan_op(Native::OduncAc, p);
        }
        v.len() as u8
    }

    fn loan_end(&mut self, n: u8) {
        if n > 0 {
            self.loan_op(Native::OduncKapat, n as u16);
        }
    }

    /// Kopya noktası: bileşik değer bir yerden okunuyorsa paylaşıldı bitini kur. Kaynak ödünç
    /// `öz`un kendisiyse işaretlemek yöntemin sonraki yazmalarını kopyaya saptırırdı: hemen kopyala.
    fn share_if(&mut self, e: &E, r: Reg) {
        // Kopyasız değer kopyalanmaz, taşınır (öneri 006): eski yerine bir daha bakılmaz, paylaşım yoktur.
        if self.vmode() && is_composite(&e.ty) && !is_fresh(e) && !self.ck.is_unique(&e.ty) {
            self.profile_copy(e.span, &e.ty, None, crate::erisim::place_path(e).is_some());
            if self.is_borrowed_self(e) {
                self.emit(Op::Copy { a: r });
            } else {
                self.emit(Op::Share { a: r });
            }
        }
    }

    /// `çekirdek` profili (öneri 005 D4, 4.8): sabit boyutlu olmayan değerin örtük kopyası hatadır.
    /// `fixable`: ifade bir yer (değişken, alan, indis); sonuna `.kopya()` eklemek anlamı korur.
    fn profile_copy(&mut self, sp: Span, ty: &Ty, why: Option<&str>, fixable: bool) {
        if !crate::bellek::kernel_profile() || fixed_size(ty, self.ck, 0) {
            return;
        }
        // Konumsuz ifade (yakalanan değer) kapanışın konumuyla gösterilir; oraya düzeltme eklenemez.
        let fixable = fixable && sp != Span::default();
        let sp = if sp == Span::default() { self.span_hint.unwrap_or(sp) } else { sp };
        let why =
            why.or(if self.span_hint.is_some() { Some("isimsiz fonksiyon bu değeri yakalıyor (kopyasını saklar)") } else { None });
        let tn = crate::tip::ty_name(ty, self.ck);
        let mut d = Diagnostic::error("T105", format!("'{tn}' değeri burada örtük kopyalanıyor; 'çekirdek' profilinde kopya açıkça yazılır"), sp)
            .label(why.unwrap_or("kopya burada"))
            .note("sabit boyutlu olmayan değerin kopyası yazılınca bellek ayırır; çekirdek profilinde gizli bellek ayırma yoktur (öneri 005, 4.8)")
            .suggest("kopya isteniyorsa açıkça: x.kopya(); istenmiyorsa yerinde yazın (d[i].alan = …), 'değiştir' parametre ya da 'değiştir m = …' kullanın");
        if fixable && matches!(ty, Ty::Array(..) | Ty::Map(..) | Ty::Struct(_)) {
            d = d.fix(Span { start: sp.end, end: sp.end }, ".kopya()");
        }
        d.source = Some(self.f.chunk.source);
        self.errors.push(d);
    }

    fn is_borrowed_self(&self, e: &E) -> bool {
        match &e.kind {
            EK::Local(id) => self.f.borrowed.get(*id as usize).copied().unwrap_or(false) || self.f.borrowed_locals.contains(id),
            EK::Upcast(x) | EK::Wrap(x) | EK::Unwrap(x) => self.is_borrowed_self(x),
            _ => false,
        }
    }

    /// Dönüş değeri. Değer kipinde sahipli bir yerel taşınır (çerçeve ölür, nesneye başka yer bakmıyorsa
    /// bit kurulu değildir): paylaşım biti kurulmaz, çağıranın ilk yazması kopya yapmaz. Ödünç ve
    /// `değiştir` parametreleri ile yakalanan değerler olağan kopya noktası kuralına uyar.
    fn ret_val(&mut self, e: &E) -> Reg {
        if self.vmode()
            && let EK::Local(id) = e.kind
            && !self.is_borrowed_self(e)
            && !self.f.no_move.contains(&id)
        {
            return self.expr_any(e);
        }
        self.val_any(e)
    }

    fn val_to(&mut self, e: &E, dst: Reg) {
        self.expr_to(e, dst);
        self.share_if(e, dst);
    }

    fn val_fresh(&mut self, e: &E, r: Reg) {
        self.expr_fresh(e, r);
        self.share_if(e, r);
    }

    fn val_any(&mut self, e: &E) -> Reg {
        // `öz`un yazmacının kendisi kopyalanamaz: önce ayrı yazmaca al.
        let r = if self.vmode() && self.is_borrowed_self(e) {
            let r = self.alloc();
            self.expr_fresh(e, r);
            r
        } else {
            self.expr_any(e)
        };
        self.share_if(e, r);
        r
    }

    /// Yer zincirinin yan etkili kısımlarını (indisler, geçici kök) soldan sağa hesaplar. `later`: yer kullanılmadan
    /// önce değerlendirilecek ifadeler; indis değişkenini değiştirebiliyorlarsa indisin değeri şimdi alınır.
    fn place_prepare(&mut self, e: &E, out: &mut Vec<Step>, later: &[&E]) {
        match &e.kind {
            EK::Local(id) => out.push(Step::Local(self.local_reg(*id))),
            EK::Global(g) => {
                let p = self.global_place(*g, e.span);
                out.push(Step::Global(*g as u16, p));
            }
            EK::Field(o, idx) => {
                self.place_prepare(o, out, later);
                out.push(Step::Field(*idx as u8));
            }
            EK::Index(o, i, kind @ (IndexKind::Array | IndexKind::Map)) => {
                let next: Vec<&E> = std::iter::once(&**i).chain(later.iter().copied()).collect();
                self.place_prepare(o, out, &next);
                let line = self.src.line_col(e.span.start).0 as u32;
                if let Some((i, st, ln)) = crate::dilim::slice_at(i) {
                    let ri = self.operand(i, later);
                    out.push(Step::Slice(ri, line, self.slice_reg(st, ln)));
                    return;
                }
                let ri = self.operand(i, later);
                out.push(if *kind == IndexKind::Array { Step::Idx(ri, line) } else { Step::Key(ri, line) });
            }
            EK::Unwrap(x) | EK::Upcast(x) if !is_prim(&e.ty) => self.place_prepare(x, out, later),
            EK::Unwrap(x) if is_place(x) => {
                self.place_prepare(x, out, later);
                out.push(Step::Unbox);
            }
            _ => {
                let r = self.alloc();
                self.expr_fresh(e, r);
                if !is_fresh(e) {
                    // Bir kaptaki öğe olabilir: yazma kaba yansımasın (geçici değere yazmak etkisizdir).
                    self.emit(Op::Share { a: r });
                }
                out.push(Step::Temp(r));
            }
        }
    }

    /// Kökten yaprağa iner: her basamakta paylaşılmış değer kopyalanır ve ebeveyne geri yazılır.
    /// Ebeveyn her zaman önce tekilleştiği için geri yazma başka bir sahibi etkilemez.
    fn place_own(&mut self, steps: &[Step]) -> Reg {
        let mut cur: Reg = 0;
        for (i, st) in steps.iter().enumerate() {
            match st {
                // Ödünç parametre (`öz`) çağrı boyunca tekildir (ondan kopya `Copy` ile alınır).
                Step::Local(r) if self.f.borrowed.get(*r as usize).copied().unwrap_or(false) => cur = *r,
                // Ardından basamak varsa kökü o basamağın birleşik komutu tekilleştirir.
                Step::Local(r) | Step::Temp(r) if i + 1 < steps.len() => cur = *r,
                Step::Local(r) | Step::Temp(r) => {
                    self.emit(Op::Own { a: *r });
                    cur = *r;
                }
                Step::Global(g, p) => {
                    self.loan_check(*p);
                    let t = self.alloc();
                    if self.f.is_main {
                        self.emit(Op::GetGlobal { a: t, g: *g });
                    } else {
                        self.emit(Op::GetGlobalChk { a: t, g: *g });
                    }
                    self.emit(Op::OwnGlobal { a: t, g: *g });
                    cur = t;
                }
                Step::Field(c) => {
                    let t = self.alloc();
                    self.emit(Op::OwnField { a: t, b: cur, c: *c });
                    cur = t;
                }
                Step::Idx(ri, line) => {
                    let t = self.alloc();
                    self.f.line = *line;
                    self.emit(Op::OwnIdx { a: t, b: cur, c: *ri });
                    cur = t;
                }
                Step::Slice(ri, line, c) => {
                    let (t, k) = (self.alloc(), self.alloc());
                    self.f.line = *line;
                    self.emit(Op::SliceAt { a: k, b: *ri, c: *c });
                    self.emit(Op::OwnIdx { a: t, b: cur, c: k });
                    cur = t;
                }
                Step::Key(rk, line) => {
                    let t = self.alloc();
                    self.f.line = *line;
                    self.emit(Op::OwnMap { a: t, b: cur, c: *rk });
                    cur = t;
                }
                Step::Unbox => {
                    let t = self.alloc();
                    self.emit(Op::Unwrap { a: t, b: cur });
                    cur = t;
                }
            }
        }
        cur
    }

    /// Yer yazımında (değer kipi) yaprağı ve yazılacak değeri hesaplar. Sağ taraf yan etkisizse yer önce
    /// tekilleştirilir ve sağ taraftaki aynı yer okumaları yapraktan yapılır; sıra gözlenemez, çünkü sağ
    /// taraf belleğe dokunmaz. Değilse önce değer (çağrılar yeri değiştirebilir), sonra tekilleştirme.
    fn owned_then_value(&mut self, place: &E, steps: &[Step], v: &E) -> (Reg, Reg) {
        if !pure_expr(v) || reads_above(place, v) {
            let rv = self.val_before_own(steps, v);
            return (self.place_own(steps), rv);
        }
        let ro = self.place_own(steps);
        let old = self.f.subst.replace((place.clone(), ro));
        let rv = self.val_any(v);
        self.f.subst = old;
        (ro, rv)
    }

    /// Yer tekilleştirilmeden önce hesaplanan değer. Değer yerin kök değişkeninin kendisiyse (`k.d.ekle(k)`)
    /// yazmacı ayrılır: tekilleştirme kökün yazmacını yeni kopyaya çevirir, değer eski nesnede kalmalıdır.
    fn val_before_own(&mut self, steps: &[Step], v: &E) -> Reg {
        let rv = self.val_any(v);
        if matches!(steps.first(), Some(Step::Local(r)) if *r == rv) {
            let t = self.alloc();
            self.emit(Op::Move { a: t, b: rv });
            return t;
        }
        rv
    }

    fn subst_reg(&self, e: &E) -> Option<Reg> {
        let (p, r) = self.f.subst.as_ref()?;
        same_place(p, e).then_some(*r)
    }

    /// Ardışık yazmaçlara argüman yerleştirir (değer kipi). `first`: CallV'de fonksiyon değeri,
    /// CallIface'te alıcı. Alıcı değiştirilecekse önce yeri hazırlanır, argümanlar hesaplanır,
    /// sonra yer tekilleştirilip alıcı yazmacına konur.
    fn args_val(&mut self, args: &[E], first: Option<&E>, mode: ArgMode) -> Reg {
        self.args_layout(args, first, mode, false).0
    }

    /// Argümanları ardışık yazmaçlara yerleştirir; `out_slot` ise sonuç için önde bir yazmaç ayrılır
    /// (`CallOut`). Dönüş: (ilk yazmaç, geri yazılacak yerler: (argümanın yazmacı, basamaklar)).
    fn args_layout(&mut self, args: &[E], first: Option<&E>, mode: ArgMode, out_slot: bool) -> (Reg, Vec<(Reg, Vec<Step>)>) {
        let vmode = self.vmode();
        let all: Vec<&E> = first.into_iter().chain(args.iter()).collect();
        let kinds: Vec<ArgKind> = all.iter().enumerate().map(|(i, a)| self.arg_kind(mode, i, a, first.is_some(), vmode)).collect();
        if !vmode && !kinds.iter().any(|k| matches!(k, ArgKind::Place { write_back: true })) && !out_slot {
            return (self.args_at(args, first), Vec::new());
        }
        // Okunur argüman, aynı çağrıda değiştirilen bir yerle aynı kökü paylaşıyorsa ödünç verilemez.
        let place_roots: Vec<_> = all
            .iter()
            .zip(&kinds)
            .filter(|(_, k)| matches!(k, ArgKind::Place { .. }))
            .filter_map(|(a, _)| crate::erisim::place_path(a).map(|p| p.0))
            .collect();
        let n = all.len().max(1);
        // `CallOut`'ta geri yazılacak yerlerin indis yazmaçları çağrı penceresinin altında kalmalı (çağrılan
        // fonksiyonun çerçevesi pencereden başlar): önce bütün argümanlar geçicilere hesaplanır, pencere sonra
        // ayrılıp değerler oraya taşınır. Değerlendirme sırası soldan sağa kalır.
        let base = if out_slot { 0 } else { self.alloc_n(n) };
        let mut slots: Vec<Reg> = Vec::with_capacity(all.len());
        let mut places: Vec<(usize, Vec<Step>, bool)> = Vec::new();
        for (i, a) in all.iter().enumerate() {
            if slots.len() > i {
                continue; // parçanın uzunluğu, başlangıcıyla birlikte hesaplandı
            }
            let r = if out_slot { self.alloc() } else { base + i as u8 };
            slots.push(r);
            if let Some(cut) = all.get(i + 1).and_then(|n| crate::dilim::cut_args(n)) {
                if out_slot {
                    self.alloc();
                }
                slots.push(r + 1);
                self.slice_cut(a, cut, r);
                continue;
            }
            let kind = match (kinds[i], mode) {
                (ArgKind::Plain, _) if vmode && is_composite(&a.ty) && self.later_writes(a, &all[i + 1..]) => ArgKind::Copy,
                (ArgKind::Plain, ArgMode::Call(_) | ArgMode::Iface { .. }) if vmode => match crate::erisim::place_path(a) {
                    Some((root, _)) if place_roots.contains(&root) => ArgKind::Copy,
                    Some((crate::erisim::Root::Global(g), _)) if self.global_may_change(mode, g) => ArgKind::Copy,
                    _ => ArgKind::Plain,
                },
                // Geri çağrılı yerleşiğin (`dönüştür`, `süz`…) alıcısı küresel ve geri çağrı ona yazabiliyorsa
                // alıcı paylaşılır: yazma kopyaya sapar, geri çağrıya ödünç verilen öğe değişmez.
                (ArgKind::Plain, ArgMode::Native(_)) if vmode && i == 0 => match crate::erisim::place_path(a) {
                    Some((crate::erisim::Root::Global(g), _)) if self.callbacks_may_write(&all, g) => ArgKind::Copy,
                    _ => ArgKind::Plain,
                },
                // `k.d[0].d.ekleHepsi(k.d)`: kaynak dizi paylaşılır ki alıcının yolu ondan ayrılsın; yoksa kaynağın
                // öğesi (alıcıyı içeren) kendi içine girer.
                (ArgKind::Plain, ArgMode::Native(n)) if vmode && n == Native::DiziEkleHepsi as u16 && i == 1 && !is_fresh(a) => {
                    match crate::erisim::place_path(a) {
                        Some((root, _)) if !place_roots.contains(&root) => ArgKind::Plain,
                        _ => ArgKind::Copy,
                    }
                }
                (k, _) => k,
            };
            match kind {
                ArgKind::Place { write_back } => {
                    let mut steps = Vec::new();
                    self.place_prepare(a, &mut steps, &all[i + 1..]);
                    places.push((i, steps, write_back));
                }
                ArgKind::Copy => self.val_to(a, r),
                ArgKind::Plain => self.expr_to(a, r),
            }
        }
        for (i, steps, _) in &places {
            let leaf = if vmode { self.place_own(steps) } else { self.place_get(steps) };
            if leaf != slots[*i] {
                self.emit(Op::Move { a: slots[*i], b: leaf });
            }
        }
        if !out_slot {
            self.f.free = base as u32 + n as u32;
            return (base, places.into_iter().filter(|p| p.2).map(|(i, s, _)| (base + i as u8, s)).collect());
        }
        let base = self.alloc_n(n + 1);
        for (i, r) in slots.iter().enumerate() {
            self.emit(Op::Move { a: base + 1 + i as u8, b: *r });
        }
        self.f.free = base as u32 + 1 + n as u32;
        (base, places.into_iter().filter(|p| p.2).map(|(i, s, _)| (base + 1 + i as u8, s)).collect())
    }

    /// Dilimin başlangıç yazmacı; uzunluk bir sonrakindedir (gizli parametreler yan yanadır).
    fn slice_reg(&self, st: &E, ln: &E) -> Reg {
        let (EK::Local(st), EK::Local(ln)) = (&st.kind, &ln.kind) else { unreachable!("iç hata: dilim") };
        let c = self.local_reg(*st);
        assert_eq!(c + 1, self.local_reg(*ln), "iç hata: dilimin başı ve boyu yan yana değil");
        c
    }

    /// Parçanın başlangıç ve uzunluğu R[r], R[r + 1]'e. `st`: [bekleyen hesaplar] kaynağın başlangıcı + `DilimBas`.
    fn slice_cut(&mut self, st: &E, cut: &[E], r: Reg) {
        let save = self.f.free;
        let mut st = st;
        if let EK::Seq(ss, x) = &st.kind {
            ss.iter().for_each(|s| self.stmt(s));
            st = x;
        }
        let from = match &st.kind {
            EK::Bin(_, from, _) => Some(&**from),
            EK::Native(..) => None,
            _ => Some(st),
        };
        let b = self.alloc_n(4);
        match from {
            Some(from) => self.expr_to(from, b),
            None => {
                self.emit(Op::LoadInt { a: b, v: 0 });
            }
        }
        for (k, x) in cut.iter().enumerate() {
            self.expr_to(x, b + 1 + k as u8);
        }
        self.set_line(st.span);
        self.emit(Op::SliceCut { a: r, b });
        self.f.free = save;
    }

    /// Okunur argümanın küresel kökü çağrı sürerken değişebilir mi? `sabit` değişmez; bilinen fonksiyon
    /// o küresele (çağırdıklarıyla) yazmıyorsa değişmez. Bilinmeyen çağrıda değişebilir sayılır.
    fn global_may_change(&self, mode: ArgMode, g: crate::tip::GlobalId) -> bool {
        if self.ck.globals.get(g as usize).is_some_and(|i| i.constant) {
            return false;
        }
        match mode {
            ArgMode::Call(fid) => self.gwrites.get(fid as usize).is_none_or(|w| w.may_write(g)),
            _ => true,
        }
    }

    /// `her` gövdesi üzerinde gezilen kabın köküne yazabilir mi? Kap bir yer değilse (geçici değer) gövde ona
    /// erişemez. Yazabiliyorsa döngü değişkeni paylaşılır (öğe ödünçteyken kaynağı değişmesin).
    fn loop_may_write(&self, coll: &E, body: &[S]) -> bool {
        match crate::erisim::place_path(coll) {
            Some((root, _)) => crate::erisim::body_writes(self.ck, body, root, &self.gwrites),
            None => false,
        }
    }

    /// Argümanlardaki fonksiyon değerlerinden biri `g` küreseline yazabilir mi? Kapanış ya da fonksiyon adı
    /// değilse (değişkendeki fonksiyon) bilinmez, yazabilir sayılır.
    fn callbacks_may_write(&self, args: &[&E], g: crate::tip::GlobalId) -> bool {
        if self.ck.globals.get(g as usize).is_some_and(|i| i.constant) {
            return false;
        }
        args.iter().filter(|x| matches!(x.ty, crate::tip::Ty::Func(_))).any(|x| match &x.kind {
            EK::Closure(f, _) | EK::FuncRef(f) => self.gwrites.get(*f as usize).is_none_or(|w| w.may_write(g)),
            _ => true,
        })
    }

    fn arg_kind(&self, mode: ArgMode, i: usize, a: &E, has_first: bool, vmode: bool) -> ArgKind {
        match mode {
            ArgMode::Call(fid) => {
                let sig = &self.ck.sigs[fid as usize];
                let inout = sig.inout.get(i).copied().unwrap_or(false);
                let receiver = i == 0 && self.is_method(fid);
                if inout && is_place(a) {
                    // `değiştir öz` alıcısı tekilleştirilip ödünç verilir; `öz`ü bütünüyle değiştirebilen yöntemde
                    // `değiştir` argümanı gibi geri yazılır.
                    if receiver {
                        if vmode { ArgKind::Place { write_back: self.replaces_self(fid) } } else { ArgKind::Plain }
                    } else {
                        ArgKind::Place { write_back: true }
                    }
                } else {
                    // Okunur argüman ödünç verilir; değer kipinde args_layout küresel kökte ve aynı çağrıda
                    // değiştirilen yerle çakışmada paylaşıma çevirir.
                    ArgKind::Plain
                }
            }
            ArgMode::Iface { mutating, replaces } if i == 0 && has_first => {
                if vmode && mutating && is_place(a) {
                    ArgKind::Place { write_back: replaces }
                } else {
                    ArgKind::Plain
                }
            }
            ArgMode::Iface { .. } => ArgKind::Plain,
            ArgMode::Value if i == 0 && has_first => ArgKind::Plain,
            ArgMode::Value | ArgMode::Ctor => {
                if vmode {
                    ArgKind::Copy
                } else {
                    ArgKind::Plain
                }
            }
            ArgMode::Native(id) if vmode && i == 0 && native_mutates(id) => ArgKind::Place { write_back: false },
            ArgMode::Native(id) if vmode && native_stores(id, i) => ArgKind::Copy,
            ArgMode::Native(_) => ArgKind::Plain,
        }
    }

    /// Yer zincirinin yaprağını okur (olağan kip; tekilleştirme yok).
    fn place_get(&mut self, steps: &[Step]) -> Reg {
        let mut cur: Reg = 0;
        for st in steps {
            cur = self.step_get(st, cur);
        }
        cur
    }

    fn step_get(&mut self, st: &Step, cur: Reg) -> Reg {
        match st {
            Step::Local(r) | Step::Temp(r) => *r,
            Step::Global(g, p) => {
                self.loan_check(*p);
                let t = self.alloc();
                if self.f.is_main {
                    self.emit(Op::GetGlobal { a: t, g: *g });
                } else {
                    self.emit(Op::GetGlobalChk { a: t, g: *g });
                }
                t
            }
            Step::Field(c) => {
                let t = self.alloc();
                self.emit(Op::GetField { a: t, b: cur, c: *c });
                t
            }
            Step::Idx(ri, line) => {
                let t = self.alloc();
                self.f.line = *line;
                self.emit(Op::GetIdx { a: t, b: cur, c: *ri });
                t
            }
            Step::Slice(ri, line, c) => {
                let (t, k) = (self.alloc(), self.alloc());
                self.f.line = *line;
                self.emit(Op::SliceAt { a: k, b: *ri, c: *c });
                self.emit(Op::GetIdx { a: t, b: cur, c: k });
                t
            }
            Step::Key(rk, line) => {
                let t = self.alloc();
                self.f.line = *line;
                self.emit(Op::GetMap { a: t, b: cur, c: *rk });
                t
            }
            Step::Unbox => {
                let t = self.alloc();
                self.emit(Op::Unwrap { a: t, b: cur });
                t
            }
        }
    }

    /// Çağrıdan dönünce `değiştir` argümanlarının son değerlerini yerlerine yazar.
    fn store_back(&mut self, places: &[(Reg, Vec<Step>)]) {
        let save = self.f.free;
        for (r, steps) in places {
            self.place_store(steps, *r);
        }
        self.f.free = save;
    }

    /// `değiştir` geri yazımı: `val` yazmacındaki değeri yerin yaprağına yazar.
    fn place_store(&mut self, steps: &[Step], val: Reg) {
        let Some((last, parent)) = steps.split_last() else { return };
        if matches!(last, Step::Unbox) {
            let t = self.alloc();
            self.emit(Op::Wrap { a: t, b: val });
            return self.place_store(parent, t);
        }
        let p = if parent.is_empty() {
            0
        } else if self.vmode() {
            self.place_own(parent)
        } else {
            self.place_get(parent)
        };
        match last {
            Step::Local(r) => {
                if *r != val {
                    self.emit(Op::Move { a: *r, b: val });
                }
            }
            Step::Temp(_) | Step::Unbox => {}
            Step::Global(g, _) => {
                self.emit(Op::SetGlobal { a: val, g: *g });
            }
            Step::Field(c) => {
                self.emit(Op::SetField { a: p, b: *c, c: val });
            }
            Step::Idx(ri, line) => {
                self.f.line = *line;
                self.emit(Op::SetIdx { a: p, b: *ri, c: val });
            }
            Step::Slice(ri, line, c) => {
                let k = self.alloc();
                self.f.line = *line;
                self.emit(Op::SliceAt { a: k, b: *ri, c: *c });
                self.emit(Op::SetIdx { a: p, b: k, c: val });
            }
            Step::Key(rk, line) => {
                self.f.line = *line;
                self.emit(Op::SetMap { a: p, b: *rk, c: val });
            }
        }
    }

    /// Kullanıcı fonksiyonunun doğrudan çağrısı; sonucun yazmacını döndürür. `değiştir` parametresi varsa
    /// `CallOut`: dönüşte parametrelerin son değerleri yerlerine geri yazılır; iki kanallıda ardından
    /// `TestOut` gelir (çağıran hemen hata yoluna giden Jmp'yi yazar, `Call`'daki gibi).
    fn call_user(&mut self, fid: FuncId, args: &[E], sp: Span) -> Reg {
        let sig = &self.ck.sigs[fid as usize];
        let method = self.is_method(fid);
        let out = sig.inout.iter().enumerate().any(|(i, b)| *b && !(method && i == 0)) || self.replaces_self(fid);
        let two = sig.two_channel;
        // İki kanallı `Call`'ın ardından Jmp gelmek zorunda; erişim kapanışı için `CallOut` biçimi kullanılır.
        let out = out || two && self.loans.sites.contains_key(&(self.f.fid, sp.start, sp.end));
        if sig.has_slice() {
            // Dilimin sınırları önceki argümanların geçicilerini okur: yazmaçları çağrı bitene dek durur.
            for id in crate::dilim::held_locals(args) {
                self.bind_local(id);
                self.f.held.insert(id);
            }
        }
        let (base, places) = self.args_layout(args, None, ArgMode::Call(fid), out);
        self.set_line(sp);
        let n = self.loan_begin(sp);
        if !out {
            self.emit(Op::Call { a: base, f: fid as u16 });
            self.loan_end(n);
            return base;
        }
        self.emit(Op::CallOut { a: base, f: fid as u16 });
        self.loan_end(n);
        self.store_back(&places);
        if two {
            self.emit(Op::TestOut);
        }
        base
    }

    /// `d.ekle(x)` değer kipinde: Push ardışık yazmaç istemez; yer hazırla, değeri paylaş, tekilleştir, ekle.
    fn push_val(&mut self, args: &[E]) {
        let mut steps = Vec::new();
        self.place_prepare(&args[0], &mut steps, &[&args[1]]);
        let b = self.val_before_own(&steps, &args[1]);
        if let [Step::Local(a)] = steps[..]
            && !self.f.borrowed.get(a as usize).copied().unwrap_or(false)
        {
            self.emit(Op::PushOwn { a, b });
            return;
        }
        let a = self.place_own(&steps);
        self.emit(Op::Push { a, b });
    }

    fn replaces_self(&self, fid: FuncId) -> bool {
        self.replaces.get(fid as usize).copied().unwrap_or(false)
    }

    /// Arayüzün bu yöntemini uygulayanlardan biri `öz`ü bütünüyle değiştirebiliyor mu? Kabukta sonradan tanımlanan bir tip de
    /// uygulayabilir: orada her değiştiren yöntem için geri yazılır.
    fn iface_replaces(&self, iface: IfaceId, midx: u32) -> bool {
        let i = &self.ck.ifaces[iface as usize];
        if !self.vmode() || !i.mutating.get(midx as usize).copied().unwrap_or(false) {
            return false;
        }
        let name = &i.methods[midx as usize].0;
        let hit = |ifaces: &[IfaceId], ms: &[(String, FuncId)]| {
            ifaces.contains(&iface) && ms.iter().any(|(n, f)| n == name && self.replaces_self(*f))
        };
        self.ck.repl
            || self.ck.structs.iter().any(|s| hit(&s.ifaces, &s.methods))
            || self.ck.enums.iter().any(|e| hit(&e.ifaces, &e.methods))
    }

    fn is_method(&self, fid: FuncId) -> bool {
        self.ck.sigs[fid as usize].param_names.first().is_some_and(|n| n == "öz")
    }

    // ---- yardımcılar ----

    fn emit(&mut self, op: Op) -> usize {
        self.f.chunk.code.push(op);
        self.f.chunk.lines.push(self.f.line);
        self.f.chunk.code.len() - 1
    }

    fn here(&self) -> usize {
        self.f.chunk.code.len()
    }

    fn set_line(&mut self, sp: Span) {
        if sp.end > 0 || sp.start > 0 {
            self.f.line = self.src.line_col(sp.start).0 as u32;
        }
    }

    fn emit_jmp(&mut self) -> usize {
        self.emit(Op::jmp(0))
    }

    /// `pos` konumundaki atlamayı `target`a yönlendirir.
    fn patch(&mut self, pos: usize, target: usize) {
        let off = target as isize - (pos as isize + 1);
        let op = &mut self.f.chunk.code[pos];
        match op {
            Op::Jmp { .. } => {
                if off.unsigned_abs() > 8_000_000 {
                    self.errors.push(Diagnostic::error("Ü001", "fonksiyon çok büyük (atlama sınırı aşıldı)", Span::default()));
                }
                *op = Op::jmp(off as i32);
            }
            Op::ForPrep { off: o, .. }
            | Op::ForLoop { off: o, .. }
            | Op::ForPrepIncl { off: o, .. }
            | Op::ForLoopIncl { off: o, .. }
            | Op::IterArr { off: o, .. }
            | Op::IterMap { off: o, .. }
            | Op::IterStr { off: o, .. } => {
                if off < i16::MIN as isize || off > i16::MAX as isize {
                    self.errors.push(
                        Diagnostic::error("Ü002", "döngü gövdesi çok büyük", Span::default()).suggest("gövdeyi ayrı fonksiyonlara bölün"),
                    );
                }
                *o = off as i16;
            }
            _ => unreachable!("atlama olmayan komut yamalanamaz"),
        }
    }

    fn patch_all(&mut self, list: Vec<usize>, target: usize) {
        for p in list {
            self.patch(p, target);
        }
    }

    fn alloc(&mut self) -> Reg {
        let r = self.f.free;
        self.f.free += 1;
        if self.f.free > self.f.max {
            self.f.max = self.f.free;
        }
        if r >= MAX_REGS {
            if r == MAX_REGS {
                let sp = self.ck.funcs[self.f.fid as usize].as_ref().map_or(Span::default(), |f| f.span);
                self.errors.push(
                    Diagnostic::error("Ü003", format!("'{}' fonksiyonunda yazmaç sınırı aşıldı", self.f.chunk.name), sp)
                        .note("çok fazla yerel değişken ya da çok karmaşık bir ifade var")
                        .suggest("fonksiyonu bölün ya da ifadeyi ara değişkenlerle sadeleştirin"),
                );
            }
            return (MAX_REGS - 1) as Reg;
        }
        r as Reg
    }

    fn alloc_n(&mut self, n: usize) -> Reg {
        let base = self.f.free;
        for _ in 0..n {
            self.alloc();
        }
        base.min(MAX_REGS - 1) as Reg
    }

    fn const_limit(&mut self) {
        if self.f.chunk.consts.len() == u16::MAX as usize {
            self.errors.push(
                Diagnostic::error(
                    "Ü004",
                    format!("'{}' fonksiyonunda çok fazla sabit var (sınır 65535)", self.f.chunk.name),
                    Span::default(),
                )
                .suggest("fonksiyonu bölün ya da büyük veriyi dosyadan okuyun"),
            );
        }
    }

    fn konst(&mut self, v: u64) -> u16 {
        if let Some(&k) = self.f.consts.get(&v) {
            return k;
        }
        self.const_limit();
        let k = self.f.chunk.consts.len() as u16;
        self.f.chunk.consts.push(v);
        self.f.consts.insert(v, k);
        k
    }

    /// `sabit t = [1, 2, …]`: yazılmıyorsa tablo bir kez, yüklemede kurulur; her geçişte aynı nesne okunur.
    fn table(&mut self, id: LocalId, e: &E) -> Option<u16> {
        let items = if self.vmode() { crate::erisim::table_items(e)? } else { return None };
        let (ck, fid) = (self.ck, self.f.fid as usize);
        let body = &ck.funcs[fid].as_ref()?.body;
        if !self.lends.get_or_insert_with(|| crate::erisim::Lends::new(ck, body)).lend_table(id) {
            return None;
        }
        self.const_limit();
        let k = self.f.chunk.consts.len() as u16;
        self.f.chunk.consts.push(0);
        self.f.chunk.tables.push((k, items.into_iter().map(|v| v as u64).collect()));
        Some(k)
    }

    fn str_const(&mut self, s: &Rc<str>) -> u16 {
        if let Some(&k) = self.f.strs.get(s) {
            return k;
        }
        self.const_limit();
        let k = self.f.chunk.consts.len() as u16;
        self.f.chunk.consts.push(0);
        self.f.chunk.str_consts.push((k, Arc::from(&**s)));
        self.f.strs.insert(s.clone(), k);
        k
    }

    fn local_reg(&self, id: LocalId) -> Reg {
        self.f.regs[id as usize].expect("iç hata: yerel değişkene yazmaç atanmamış")
    }

    fn bind_local(&mut self, id: LocalId) -> Reg {
        let r = self.alloc();
        self.f.regs[id as usize] = Some(r);
        r
    }

    fn ty(&mut self, t: &Ty) -> TyId {
        self.prog.rt_ty(t)
    }

    // ---- fonksiyon ----

    fn function(&mut self, f: &IrFunc) -> Chunk {
        self.set_line(f.span);
        // Parametreler 0..n
        for i in 0..f.num_params {
            self.bind_local(i);
        }
        // Yakalanan değerler parametrelerden hemen sonra
        let mut caps = Vec::new();
        for &c in &f.captures {
            caps.push(self.bind_local(c));
        }
        self.f.chunk.capture_regs = caps;
        self.block(&f.body);
        self.emit(Op::RetNil);
        // Soğuk hata yolları: başarı yolunu atlamasız bırakmak için fonksiyonun sonunda (hep çıkarlar).
        let cold = std::mem::take(&mut self.f.cold);
        if !cold.is_empty() {
            let hoisted = std::mem::take(&mut self.f.hoisted);
            for (jmp, body, free) in cold {
                let h = self.here();
                self.patch(jmp, h);
                self.f.free = free;
                self.block(&body);
            }
            self.f.hoisted = hoisted;
            self.emit(Op::RetNil);
        }
        let mut chunk = std::mem::take(&mut self.f.chunk);
        chunk.two_channel = self.f.two_channel;
        chunk.nparams = f.num_params;
        chunk.ncaptures = f.captures.len() as u32;
        chunk.nregs = self.f.max.max(1);
        chunk
    }

    fn block(&mut self, b: &[S]) {
        let save = self.f.free;
        for s in b {
            self.stmt(s);
            debug_assert!(self.f.free >= save);
        }
        self.f.free = save;
    }

    // ---- deyimler ----

    fn stmt(&mut self, s: &S) {
        match s {
            S::Let(id, e) => {
                self.set_line(e.span);
                if self.f.held.contains(id) {
                    let (r, save) = (self.local_reg(*id), self.f.free);
                    self.val_to(e, r);
                    self.f.free = save;
                    return;
                }
                let table = self.table(*id, e);
                let r = self.bind_local(*id);
                match table {
                    Some(k) => {
                        self.emit(Op::LoadK { a: r, k });
                    }
                    None => self.val_fresh(e, r),
                }
            }
            S::SetLocal(id, e) => {
                self.set_line(e.span);
                let r = self.local_reg(*id);
                self.val_to(e, r);
            }
            S::SetGlobal(g, e) => {
                self.set_line(e.span);
                let save = self.f.free;
                let r = self.val_any(e);
                let p = self.global_place(*g, Span::default());
                self.loan_check(p);
                self.emit(Op::SetGlobal { a: r, g: *g as u16 });
                self.f.free = save;
            }
            S::SetIndex(o, i, v, kind) if self.vmode() => {
                self.set_line(o.span);
                let save = self.f.free;
                let mut steps = Vec::new();
                self.place_prepare(o, &mut steps, &[i, v]);
                let at = crate::dilim::slice_at(i);
                let mut ri = self.operand(at.map_or(i, |s| s.0), &[v]);
                let (ro, rv) = self.owned_then_value(o, &steps, v);
                self.set_line(o.span);
                if let Some((_, st, ln)) = at {
                    let (k, c) = (self.alloc(), self.slice_reg(st, ln));
                    self.emit(Op::SliceAt { a: k, b: ri, c });
                    ri = k;
                }
                match kind {
                    IndexKind::Array => self.emit(Op::SetIdx { a: ro, b: ri, c: rv }),
                    IndexKind::Map => self.emit(Op::SetMap { a: ro, b: ri, c: rv }),
                    IndexKind::Str => unreachable!(),
                };
                self.f.free = save;
            }
            S::SetField(o, idx, v) if self.vmode() => {
                self.set_line(o.span);
                let save = self.f.free;
                let mut steps = Vec::new();
                self.place_prepare(o, &mut steps, &[v]);
                let (ro, rv) = self.owned_then_value(o, &steps, v);
                self.emit(Op::SetField { a: ro, b: *idx as u8, c: rv });
                self.f.free = save;
            }
            S::SetIndex(o, i, v, kind) => {
                self.set_line(o.span);
                let save = self.f.free;
                let ro = self.expr_any(o);
                let ri = self.expr_any(i);
                let rv = self.expr_any(v);
                self.set_line(o.span);
                match kind {
                    IndexKind::Array => self.emit(Op::SetIdx { a: ro, b: ri, c: rv }),
                    IndexKind::Map => self.emit(Op::SetMap { a: ro, b: ri, c: rv }),
                    IndexKind::Str => unreachable!(),
                };
                self.f.free = save;
            }
            S::SetField(o, idx, v) => {
                self.set_line(o.span);
                let save = self.f.free;
                let ro = self.expr_any(o);
                let rv = self.expr_any(v);
                self.emit(Op::SetField { a: ro, b: *idx as u8, c: rv });
                self.f.free = save;
            }
            S::Expr(e) => {
                self.set_line(e.span);
                let save = self.f.free;
                match &e.kind {
                    // Değeri kullanılmayan d.ekle(x): yalnız Push.
                    EK::Native(id, args) if *id == Native::DiziEkle as u16 && self.vmode() => self.push_val(args),
                    EK::Native(id, args) if *id == Native::DiziEkle as u16 => {
                        let a = self.expr_any(&args[0]);
                        let b = self.expr_any(&args[1]);
                        self.emit(Op::Push { a, b });
                    }
                    _ => {
                        self.expr_any(e);
                    }
                }
                self.f.free = save;
            }
            S::If(brs, els) => {
                let mut ends = Vec::new();
                let n = brs.len();
                for (i, (c, b)) in brs.iter().enumerate() {
                    self.set_line(c.span);
                    let skip = self.cond_jump(c, false);
                    self.block(b);
                    if i + 1 < n || els.is_some() {
                        ends.push(self.emit_jmp());
                    }
                    let h = self.here();
                    self.patch_all(skip, h);
                }
                if let Some(b) = els {
                    self.block(b);
                }
                let h = self.here();
                self.patch_all(ends, h);
            }
            S::While(c, body) => {
                // Test sonda: jmp test; gövde: ...; test: koşul doğruysa gövdeye.
                self.set_line(c.span);
                let hsave = self.f.free;
                let prev = self.hoist_consts(Some(c), body);
                let to_test = self.emit_jmp();
                let body_start = self.here();
                self.f.loops.push(LoopCtx { breaks: vec![], continues: vec![] });
                self.block(body);
                let lp = self.f.loops.pop().unwrap();
                let test = self.here();
                self.patch(to_test, test);
                self.patch_all(lp.continues, test);
                self.set_line(c.span);
                let back = self.cond_jump(c, true);
                self.patch_all(back, body_start);
                let end = self.here();
                self.patch_all(lp.breaks, end);
                self.f.hoisted = prev;
                self.f.free = hsave;
            }
            S::Loop(body, _) => {
                let start = self.here();
                self.f.loops.push(LoopCtx { breaks: vec![], continues: vec![] });
                self.block(body);
                let lp = self.f.loops.pop().unwrap();
                let j = self.emit_jmp();
                self.patch(j, start);
                self.patch_all(lp.continues, start);
                let end = self.here();
                self.patch_all(lp.breaks, end);
            }
            S::ForRange { var, lo, hi, inclusive, body } => {
                self.set_line(lo.span);
                let save = self.f.free;
                let prev = self.hoist_consts(None, body);
                let r = self.bind_local(*var);
                let lim = self.alloc();
                self.expr_to(lo, r);
                self.expr_to(hi, lim);
                let prep = self.emit(if *inclusive { Op::ForPrepIncl { a: r, off: 0 } } else { Op::ForPrep { a: r, off: 0 } });
                let body_start = self.here();
                self.f.loops.push(LoopCtx { breaks: vec![], continues: vec![] });
                self.block(body);
                let lp = self.f.loops.pop().unwrap();
                let lpos = self.emit(if *inclusive { Op::ForLoopIncl { a: r, off: 0 } } else { Op::ForLoop { a: r, off: 0 } });
                self.patch(lpos, body_start);
                self.patch_all(lp.continues, lpos);
                let end = self.here();
                self.patch(prep, end);
                self.patch_all(lp.breaks, end);
                self.f.hoisted = prev;
                self.f.free = save;
            }
            S::ForArray { var, index, arr, body } => {
                self.set_line(arr.span);
                let save = self.f.free;
                let prev = self.hoist_consts(None, body);
                let base = self.alloc_n(2);
                let vr = self.bind_local(*var);
                debug_assert_eq!(vr, base + 2);
                let ir = index.map(|i| self.bind_local(i));
                self.expr_to(arr, base);
                // Değer kipi: gövde kaba yazabiliyorsa döngü kabın giriş anındaki değerinde gezer (kap paylaşılır,
                // gövdenin yazması kopyaya gider) ve öğeler paylaşılır; yazamıyorsa öğe ödünç alınır.
                let writes = self.vmode() && self.loop_may_write(arr, body);
                if writes {
                    if !is_fresh(arr) {
                        let fixable = crate::erisim::place_path(arr).is_some();
                        self.profile_copy(arr.span, &arr.ty, Some("döngü gövdesi bu kaba yazıyor: döngü kabın kopyasında gezer"), fixable);
                    }
                    self.emit(Op::Share { a: base });
                }
                self.emit(Op::LoadInt { a: base + 1, v: 0 });
                let share_var = writes && matches!(&arr.ty, Ty::Array(t, _) if is_composite(t));
                if self.vmode() && !share_var {
                    self.f.borrowed_locals.insert(*var);
                }
                self.loop_iter(Op::IterArr { a: base, off: 0 }, body, |g| {
                    if share_var {
                        g.emit(Op::Share { a: vr });
                    }
                    if let Some(ir) = ir {
                        g.emit(Op::AddImm { a: ir, b: base + 1, imm: -1 });
                    }
                });
                self.f.hoisted = prev;
                self.f.free = save;
            }
            S::ForMap { key, value, map, body } => {
                self.set_line(map.span);
                let save = self.f.free;
                let base = self.alloc_n(2);
                let kr = self.bind_local(*key);
                debug_assert_eq!(kr, base + 2);
                match value {
                    Some(v) => {
                        self.bind_local(*v);
                    }
                    None => {
                        self.alloc();
                    }
                }
                self.expr_to(map, base);
                self.emit(Op::LoadInt { a: base + 1, v: 0 });
                let (sk, sv) = match &map.ty {
                    Ty::Map(k, v) if self.vmode() => {
                        let w = self.loop_may_write(map, body);
                        if w {
                            if !is_fresh(map) {
                                let fixable = crate::erisim::place_path(map).is_some();
                                self.profile_copy(
                                    map.span,
                                    &map.ty,
                                    Some("döngü gövdesi bu kaba yazıyor: döngü kabın kopyasında gezer"),
                                    fixable,
                                );
                            }
                            self.emit(Op::Share { a: base });
                        }
                        (is_composite(k) && w, value.is_some() && is_composite(v) && w)
                    }
                    _ => (false, false),
                };
                if self.vmode() && !sk {
                    self.f.borrowed_locals.insert(*key);
                }
                if let Some(v) = value
                    && self.vmode()
                    && !sv
                {
                    self.f.borrowed_locals.insert(*v);
                }
                self.loop_iter(Op::IterMap { a: base, off: 0 }, body, |g| {
                    if sk {
                        g.emit(Op::Share { a: kr });
                    }
                    if sv {
                        g.emit(Op::Share { a: kr + 1 });
                    }
                });
                self.f.free = save;
            }
            S::ForStr { var, index, s, body } => {
                self.set_line(s.span);
                let save = self.f.free;
                let base = self.alloc_n(2);
                let vr = self.bind_local(*var);
                debug_assert_eq!(vr, base + 2);
                let ir = index.map(|i| self.bind_local(i));
                self.expr_to(s, base);
                self.emit(Op::LoadInt { a: base + 1, v: 0 });
                if let Some(ir) = ir {
                    self.emit(Op::LoadInt { a: ir, v: -1 });
                }
                self.loop_iter(Op::IterStr { a: base, off: 0 }, body, |g| {
                    if let Some(ir) = ir {
                        g.emit(Op::AddImm { a: ir, b: ir, imm: 1 });
                    }
                });
                self.f.free = save;
            }
            S::Break | S::Continue => {
                if self.f.loops.is_empty() {
                    return;
                }
                let j = self.emit_jmp();
                let lp = self.f.loops.last_mut().unwrap();
                if matches!(s, S::Break) {
                    lp.breaks.push(j);
                } else {
                    lp.continues.push(j);
                }
            }
            S::Return(e) => match e {
                // İki kanallı dönüş: Tamam(x) → Ret x, Hatalı(h) → RetErr h (nesne oluşmaz).
                Some(E { kind: EK::NewVariant(_, tag, fields), .. }) if self.f.two_channel && fields.len() == 1 => {
                    self.set_line(fields[0].span);
                    let save = self.f.free;
                    let r = self.ret_val(&fields[0]);
                    self.emit(if *tag == 1 { Op::RetErr { a: r } } else { Op::RetOk { a: r } });
                    self.f.free = save;
                }
                Some(e) => {
                    debug_assert!(!self.f.two_channel, "iç hata: iki kanallı fonksiyonda Sonuç dışı dönüş");
                    self.set_line(e.span);
                    let save = self.f.free;
                    let r = self.ret_val(e);
                    self.emit(Op::Ret { a: r });
                    self.f.free = save;
                }
                None => {
                    self.emit(Op::RetNil);
                }
            },
            S::Match { subject, tmp, arms, default, .. } => self.match_stmt(subject, *tmp, arms, default.as_ref()),
            S::Block(b) => self.block(b),
            S::CallSplit { call, val, ok, err, cold } => {
                // Call; Jmp → hata yolu; başarı yolu hemen burada (RetOk Jmp'yi atlar).
                self.call_into_local(call, *val);
                let to_err = self.emit_jmp();
                if *cold && ok.is_empty() {
                    self.f.cold.push((to_err, err.clone(), self.f.free));
                } else {
                    self.block(ok);
                    let to_end = self.emit_jmp();
                    let h = self.here();
                    self.patch(to_err, h);
                    self.block(err);
                    let end = self.here();
                    self.patch(to_end, end);
                }
            }
        }
    }

    /// Doğrudan çağrının ham sonucu `val` yereline (iki kanallıda bayrak açık kalır; çağıran hemen
    /// TestErr yazmalı). Sonuç, argümanların ilk yazmacına düşer; yerel o yazmaca bağlanır (Move yok).
    fn call_into_local(&mut self, e: &E, val: LocalId) {
        let base = match &e.kind {
            EK::Call(fid, args) => self.call_user(*fid, args, e.span),
            EK::Native(id, args) => self.native_try(*id, args, e.span),
            _ => unreachable!("iç hata: CallSplit çağrı değil"),
        };
        self.f.free = base as u32 + 1;
        self.f.regs[val as usize] = Some(base);
    }

    /// İki kanallı çağrının hemen ardından: Jmp hata; Tamam(R[base]); Jmp son; hata: Hatalı(R[base]).
    fn materialize_result(&mut self, eid: EnumId, base: Reg) {
        let to_err = self.emit_jmp();
        let v = self.variant_desc(eid, 0, 1);
        self.emit(Op::NewVariant { a: base, v });
        let to_end = self.emit_jmp();
        let h = self.here();
        self.patch(to_err, h);
        let v = self.variant_desc(eid, 1, 1);
        self.emit(Op::NewVariant { a: base, v });
        let end = self.here();
        self.patch(to_end, end);
    }

    /// Hata verebilen yerleşik: NativeTry; Arg. Ardından çağıran hata yoluna giden Jmp'yi yazmalı.
    fn native_try(&mut self, id: u16, args: &[E], span: Span) -> Reg {
        let base = self.args_val(args, None, ArgMode::Native(id));
        self.set_line(span);
        self.emit(Op::NativeTry { a: base, id });
        let t = match args.first() {
            Some(a) => self.ty(&a.ty),
            None => 0,
        };
        self.emit(Op::Arg { v: t });
        base
    }

    /// Dolaşma döngüsü: üst: Iter (bittiyse çık); gövde; üste dön.
    fn loop_iter(&mut self, iter: Op, body: &[S], prologue: impl Fn(&mut Gen)) {
        let top = self.emit(iter);
        prologue(self);
        self.f.loops.push(LoopCtx { breaks: vec![], continues: vec![] });
        self.block(body);
        let lp = self.f.loops.pop().unwrap();
        let j = self.emit_jmp();
        self.patch(j, top);
        self.patch_all(lp.continues, top);
        let end = self.here();
        self.patch(top, end);
        self.patch_all(lp.breaks, end);
    }

    fn match_stmt(&mut self, subject: &E, tmp: LocalId, arms: &[(Vec<IrPat>, Vec<S>)], default: Option<&Vec<S>>) {
        self.set_line(subject.span);
        let save = self.f.free;
        let r = self.bind_local(tmp);
        self.expr_to(subject, r);
        let is_enum = matches!(subject.ty, Ty::Enum(_));
        let tag_r = if is_enum {
            let t = self.alloc();
            self.emit(Op::GetTag { a: t, b: r });
            Some(t)
        } else {
            None
        };
        let mut ends = Vec::new();
        for (pats, body) in arms {
            let mut to_body = Vec::new();
            for p in pats {
                let ts = self.f.free;
                match p {
                    IrPat::Int(n) => to_body.push(self.jump_eq_int(r, *n)),
                    IrPat::Float(f) => {
                        let t = self.alloc();
                        let k = self.konst(f.to_bits());
                        self.emit(Op::LoadK { a: t, k });
                        self.emit(Op::JEqF { a: r, b: t, k: true });
                        to_body.push(self.emit_jmp());
                    }
                    IrPat::Str(s) => {
                        let t = self.alloc();
                        let k = self.str_const(s);
                        self.emit(Op::LoadK { a: t, k });
                        let res = self.alloc();
                        self.emit(Op::EqDeep { a: res, b: r, c: t });
                        let st = self.ty(&Ty::Str);
                        self.emit(Op::Arg { v: st });
                        self.emit(Op::Test { a: res, k: true });
                        to_body.push(self.emit_jmp());
                    }
                    IrPat::Bool(b) => {
                        self.emit(Op::Test { a: r, k: *b });
                        to_body.push(self.emit_jmp());
                    }
                    IrPat::Range(lo, hi) => {
                        // lo <= r <= hi
                        let skip = self.jump_cmp_int_k(r, *lo, CmpK::Lt, true);
                        let to = self.jump_cmp_int_k(r, *hi, CmpK::Le, true);
                        to_body.push(to);
                        let h = self.here();
                        self.patch(skip, h);
                    }
                    IrPat::Variant(tag, _) => to_body.push(self.jump_eq_int(tag_r.unwrap(), *tag as i64)),
                }
                self.f.free = ts;
            }
            let next_arm = self.emit_jmp();
            let body_pos = self.here();
            self.patch_all(to_body, body_pos);
            let bs = self.f.free;
            for p in pats {
                if let IrPat::Variant(_, binds) = p {
                    for (fi, local) in binds {
                        let br = self.bind_local(*local);
                        self.emit(Op::VariantField { a: br, b: r, c: *fi as u8 });
                        // Bağlama tipi burada bilinmiyor; ilkel değerde Share etkisizdir.
                        if self.vmode() {
                            self.emit(Op::Share { a: br });
                        }
                    }
                }
            }
            self.block(body);
            self.f.free = bs;
            ends.push(self.emit_jmp());
            let h = self.here();
            self.patch(next_arm, h);
        }
        if let Some(d) = default {
            self.block(d);
        }
        let end = self.here();
        self.patch_all(ends, end);
        self.f.free = save;
    }

    /// R[r] == n ise atlayan komut çifti; Jmp konumunu döndürür.
    fn jump_eq_int(&mut self, r: Reg, n: i64) -> usize {
        self.jump_cmp_int_k(r, n, CmpK::Eq, true)
    }

    fn jump_cmp_int_k(&mut self, r: Reg, n: i64, cmp: CmpK, k: bool) -> usize {
        if let Ok(imm) = i8::try_from(n) {
            let op = match cmp {
                CmpK::Eq => Op::JEqIK { a: r, imm, k },
                CmpK::Lt => Op::JLtIK { a: r, imm, k },
                CmpK::Le => Op::JLeIK { a: r, imm, k },
            };
            self.emit(op);
        } else {
            let t = self.alloc();
            self.load_int(t, n);
            let op = match cmp {
                CmpK::Eq => Op::JEqI { a: r, b: t, k },
                CmpK::Lt => Op::JLtI { a: r, b: t, k },
                CmpK::Le => Op::JLeI { a: r, b: t, k },
            };
            self.emit(op);
            self.f.free -= 1;
        }
        self.emit_jmp()
    }

    fn load_int(&mut self, dst: Reg, n: i64) {
        if let Ok(v) = i16::try_from(n) {
            self.emit(Op::LoadInt { a: dst, v });
        } else {
            let k = self.konst(n as u64);
            self.emit(Op::LoadK { a: dst, k });
        }
    }

    // ---- koşullu atlama ----

    /// `e` değeri `jump_if` olduğunda atlayan komutları üretir; yamalanacak
    /// Jmp konumlarını döndürür. ve/veya kısa devre yapılır.
    fn cond_jump(&mut self, e: &E, jump_if: bool) -> Vec<usize> {
        match &e.kind {
            EK::Bool(b) => {
                if *b == jump_if {
                    vec![self.emit_jmp()]
                } else {
                    vec![]
                }
            }
            EK::Unary(IrUn::Not, x) => self.cond_jump(x, !jump_if),
            EK::And(a, b) => {
                if !jump_if {
                    let mut j = self.cond_jump(a, false);
                    j.extend(self.cond_jump(b, false));
                    j
                } else {
                    let skip = self.cond_jump(a, false);
                    let j = self.cond_jump(b, true);
                    let h = self.here();
                    self.patch_all(skip, h);
                    j
                }
            }
            EK::Or(a, b) => {
                if jump_if {
                    let mut j = self.cond_jump(a, true);
                    j.extend(self.cond_jump(b, true));
                    j
                } else {
                    let skip = self.cond_jump(a, true);
                    let j = self.cond_jump(b, false);
                    let h = self.here();
                    self.patch_all(skip, h);
                    j
                }
            }
            EK::Bin(op, l, r) if op.is_compare() => {
                let save = self.f.free;
                let j = self.compare_jump(*op, l, r, jump_if);
                self.f.free = save;
                vec![j]
            }
            _ => {
                let save = self.f.free;
                let r = self.expr_any(e);
                self.emit(Op::Test { a: r, k: jump_if });
                self.f.free = save;
                vec![self.emit_jmp()]
            }
        }
    }

    fn compare_jump(&mut self, op: IrBin, l: &E, r: &E, jump_if: bool) -> usize {
        use IrBin::*;
        // Tam sayı ile küçük sabit karşılaştırması: tek komut.
        let imm_of = |e: &E| match e.kind {
            EK::Int(n) => i8::try_from(n).ok(),
            _ => None,
        };
        if matches!(op, EqInt | NeInt | LtInt | LeInt | GtInt | GeInt) {
            if let Some(imm) = imm_of(r) {
                let a = self.expr_any(l);
                let o = match op {
                    EqInt => Op::JEqIK { a, imm, k: jump_if },
                    NeInt => Op::JEqIK { a, imm, k: !jump_if },
                    LtInt => Op::JLtIK { a, imm, k: jump_if },
                    LeInt => Op::JLeIK { a, imm, k: jump_if },
                    GtInt => Op::JGtIK { a, imm, k: jump_if },
                    _ => Op::JGeIK { a, imm, k: jump_if },
                };
                self.emit(o);
                return self.emit_jmp();
            }
            if let Some(imm) = imm_of(l) {
                // imm < x  ≡  x > imm
                let a = self.expr_any(r);
                let o = match op {
                    EqInt => Op::JEqIK { a, imm, k: jump_if },
                    NeInt => Op::JEqIK { a, imm, k: !jump_if },
                    LtInt => Op::JGtIK { a, imm, k: jump_if },
                    LeInt => Op::JGeIK { a, imm, k: jump_if },
                    GtInt => Op::JLtIK { a, imm, k: jump_if },
                    _ => Op::JLeIK { a, imm, k: jump_if },
                };
                self.emit(o);
                return self.emit_jmp();
            }
        }
        // yok ile karşılaştırma: değerin sıfır olup olmadığı.
        if matches!(op, Eq | Ne) && (matches!(r.kind, EK::Nil) || matches!(l.kind, EK::Nil)) {
            let x = if matches!(r.kind, EK::Nil) { l } else { r };
            let a = self.expr_any(x);
            // x != yok  ⇔  R[a] != 0
            let k = if op == Ne { jump_if } else { !jump_if };
            self.emit(Op::Test { a, k });
            return self.emit_jmp();
        }
        let a = self.operand(l, &[r]);
        let b = self.expr_any(r);
        let o = match op {
            EqInt => Op::JEqI { a, b, k: jump_if },
            NeInt => Op::JEqI { a, b, k: !jump_if },
            LtInt => Op::JLtI { a, b, k: jump_if },
            LeInt => Op::JLeI { a, b, k: jump_if },
            GtInt => Op::JLtI { a: b, b: a, k: jump_if },
            GeInt => Op::JLeI { a: b, b: a, k: jump_if },
            EqFloat => Op::JEqF { a, b, k: jump_if },
            NeFloat => Op::JEqF { a, b, k: !jump_if },
            LtFloat => Op::JLtF { a, b, k: jump_if },
            LeFloat => Op::JLeF { a, b, k: jump_if },
            GtFloat => Op::JLtF { a: b, b: a, k: jump_if },
            GeFloat => Op::JLeF { a: b, b: a, k: jump_if },
            LtStr => Op::JLtS { a, b, k: jump_if },
            LeStr => Op::JLeS { a, b, k: jump_if },
            GtStr => Op::JLtS { a: b, b: a, k: jump_if },
            GeStr => Op::JLeS { a: b, b: a, k: jump_if },
            Eq | Ne => {
                let t = self.alloc();
                self.emit(Op::EqDeep { a: t, b: a, c: b });
                let ty = self.ty(&l.ty);
                self.emit(Op::Arg { v: ty });
                let k = if op == Eq { jump_if } else { !jump_if };
                self.emit(Op::Test { a: t, k });
                return self.emit_jmp();
            }
            _ => unreachable!(),
        };
        self.emit(o);
        self.emit_jmp()
    }

    // ---- ifadeler ----

    /// Değeri bir yazmaçta üretir; yerel değişkense kopyalamadan onun yazmacını döndürür.
    fn expr_any(&mut self, e: &E) -> Reg {
        if let Some(r) = self.subst_reg(e) {
            return r;
        }
        match e.kind {
            EK::Local(id) => return self.local_reg(id),
            EK::Int(n) => {
                if let Some(&r) = self.f.hoisted.get(&(n as u64, false)) {
                    return r;
                }
            }
            EK::Float(f) => {
                if let Some(&r) = self.f.hoisted.get(&(f.to_bits(), true)) {
                    return r;
                }
            }
            _ => {}
        }
        let r = self.alloc();
        self.expr_fresh(e, r);
        r
    }

    /// `r` yığının en üstünde yeni ayrılmış bir yazmaçsa: ifade ara değerlerini
    /// r'den başlayarak kullanabilir; çağrılar sonucu doğrudan r'ye bırakır (Move yok).
    fn expr_fresh(&mut self, e: &E, r: Reg) {
        if self.f.free == r as u32 + 1 {
            self.f.free = r as u32;
            self.expr_to(e, r);
            self.f.free = r as u32 + 1;
        } else {
            self.expr_to(e, r);
        }
    }

    /// Ardışık yazmaçlara argüman yerleştirir; ilk yazmacı döndürür.
    fn args_at(&mut self, args: &[E], extra_first: Option<&E>) -> Reg {
        let base = self.f.free.min(MAX_REGS - 1) as Reg;
        if let Some(f) = extra_first {
            let r = self.alloc();
            self.expr_fresh(f, r);
        }
        for a in args {
            let r = self.alloc();
            self.expr_fresh(a, r);
        }
        if args.is_empty() && extra_first.is_none() {
            self.alloc();
        }
        base
    }

    fn expr_to(&mut self, e: &E, dst: Reg) {
        if let Some(r) = self.subst_reg(e) {
            if r != dst {
                self.emit(Op::Move { a: dst, b: r });
            }
            return;
        }
        let entry = self.f.free;
        match &e.kind {
            EK::Int(n) => self.load_int(dst, *n),
            EK::Float(f) => {
                let k = self.konst(f.to_bits());
                self.emit(Op::LoadK { a: dst, k });
            }
            EK::Str(s) => {
                let k = self.str_const(s);
                self.emit(Op::LoadK { a: dst, k });
            }
            EK::Bool(true) => {
                self.emit(Op::LoadTrue { a: dst });
            }
            EK::Bool(false) | EK::Nil => {
                self.emit(Op::LoadNil { a: dst });
            }
            EK::Local(id) => {
                let r = self.local_reg(*id);
                if r != dst {
                    self.emit(Op::Move { a: dst, b: r });
                }
            }
            EK::Global(g) => {
                if *g > u16::MAX as u32 {
                    self.errors.push(Diagnostic::error("Ü005", "çok fazla küresel değişken (sınır 65535)", e.span));
                }
                let p = self.global_place(*g, e.span);
                self.loan_check(p);
                let g = *g as u16;
                if self.f.is_main {
                    self.emit(Op::GetGlobal { a: dst, g });
                } else {
                    self.emit(Op::GetGlobalChk { a: dst, g });
                }
            }
            EK::FuncRef(f) => {
                self.emit(Op::Closure { a: dst, f: *f as u16 });
            }
            EK::Unary(op, x) => {
                let r = self.expr_any(x);
                let o = match op {
                    IrUn::NegInt => Op::NegI { a: dst, b: r },
                    IrUn::NegFloat => Op::NegF { a: dst, b: r },
                    IrUn::Not => Op::Not { a: dst, b: r },
                    IrUn::Inv => Op::Inv { a: dst, b: r, t: fit_code(&Ty::Int, &e.ty) },
                };
                self.emit(o);
            }
            EK::Bin(op, l, r) => self.binary(*op, l, r, dst, e),
            EK::And(..) | EK::Or(..) => {
                // Değer olarak: koşul atlamasıyla doğru/yanlış yükle.
                let t = self.alloc();
                let fls = self.cond_jump(e, false);
                self.emit(Op::LoadTrue { a: t });
                let j = self.emit_jmp();
                let h = self.here();
                self.patch_all(fls, h);
                self.emit(Op::LoadNil { a: t });
                let end = self.here();
                self.patch(j, end);
                if t != dst {
                    self.emit(Op::Move { a: dst, b: t });
                }
            }
            EK::Coalesce(l, r) => {
                let t = self.alloc();
                self.expr_to(l, t);
                self.emit(Op::Test { a: t, k: false });
                let to_else = self.emit_jmp();
                if is_prim(&e.ty) {
                    self.emit(Op::Unwrap { a: t, b: t });
                }
                let to_end = self.emit_jmp();
                let h = self.here();
                self.patch(to_else, h);
                self.expr_to(r, t);
                let end = self.here();
                self.patch(to_end, end);
                if t != dst {
                    self.emit(Op::Move { a: dst, b: t });
                }
            }
            EK::Fit(x) if int_fits(&x.ty, &e.ty) => self.expr_to(x, dst),
            EK::Fit(x) => {
                let r = self.expr_any(x);
                self.set_line(e.span);
                self.emit(Op::Fit { a: dst, b: r, t: fit_code(&x.ty, &e.ty) });
            }
            EK::Recast(x) => self.expr_to(x, dst),
            EK::FitBits(x, n) => {
                let r = self.expr_any(x);
                self.set_line(e.span);
                let from = if x.ty == Ty::Num(Num::U64) { 64 } else { 0 };
                self.emit(Op::Fit { a: dst, b: r, t: 128 + from + *n as u8 });
            }
            EK::Cut(x) => {
                let r = self.expr_any(x);
                self.emit(Op::Cut { a: dst, b: r, t: fit_code(&Ty::Int, &e.ty) });
            }
            EK::IntToFloat(x) => {
                let r = self.expr_any(x);
                self.emit(Op::IntToFloat { a: dst, b: r });
            }
            EK::ToStr(x) => {
                let r = self.expr_any(x);
                self.emit(Op::ToStr { a: dst, b: r });
                let t = self.ty(&x.ty);
                self.emit(Op::Arg { v: t });
            }
            EK::Interp(parts) => {
                if parts.len() == 1 {
                    self.expr_to(&parts[0], dst);
                } else if parts.len() <= 200 {
                    // Metne çevrilecek parçalar ham değer olarak yerleşir; Fmt doğrudan biçimler.
                    let base = self.f.free.min(MAX_REGS - 1) as Reg;
                    let mut tys = Vec::with_capacity(parts.len());
                    for (i, p) in parts.iter().enumerate() {
                        let inner = match &p.kind {
                            EK::ToStr(x) => x.as_ref(),
                            _ => p,
                        };
                        let r = self.alloc();
                        // Biçimleme en sonda: sonraki parça kabı değiştiriyorsa (`"{d} {d.çıkar()}"`) şimdiki değer paylaşılır.
                        let later: Vec<&E> = parts[i + 1..].iter().collect();
                        if self.later_writes(inner, &later) {
                            self.val_fresh(inner, r);
                        } else {
                            self.expr_fresh(inner, r);
                        }
                        tys.push(self.ty(&inner.ty));
                    }
                    self.emit(Op::Fmt { a: dst, b: base, n: parts.len() as u8 });
                    for t in tys {
                        self.emit(Op::Arg { v: t });
                    }
                } else {
                    let t = self.alloc();
                    self.expr_to(&parts[0], t);
                    for p in &parts[1..] {
                        let s = self.f.free;
                        let r = self.expr_any(p);
                        self.emit(Op::Concat { a: t, b: t, c: r });
                        self.f.free = s;
                    }
                    self.emit(Op::Move { a: dst, b: t });
                }
            }
            EK::Call(fid, args) => {
                let base = self.call_user(*fid, args, e.span);
                // İki kanallı çağrının sonucu değer olarak kullanılıyor: Tamam/Hatalı nesnesi burada oluşur.
                if let (true, Ty::Enum(eid)) = (self.ck.sigs[*fid as usize].two_channel, &e.ty) {
                    self.materialize_result(*eid, base);
                }
                if base != dst {
                    self.emit(Op::Move { a: dst, b: base });
                }
            }
            EK::Native(id, args) if *id == Native::DiziEkle as u16 && self.vmode() => {
                self.push_val(args);
                self.emit(Op::LoadNil { a: dst });
            }
            EK::Native(id, args) if *id == Native::DiziEkle as u16 => {
                let a = self.expr_any(&args[0]);
                let b = self.expr_any(&args[1]);
                self.emit(Op::Push { a, b });
                self.emit(Op::LoadNil { a: dst });
            }
            EK::Native(id, args) if *id == Native::DilimSira as u16 => {
                let b = self.expr_any(&args[0]);
                let c = self.slice_reg(&args[1], &args[2]);
                self.set_line(e.span);
                self.emit(Op::SliceAt { a: dst, b, c });
            }
            EK::Native(id, args) if *id == Native::DiziUzunluk as u16 => {
                let a = self.expr_any(&args[0]);
                self.emit(Op::Len { a: dst, b: a });
            }
            EK::Native(id, args) if imzalar::throws_id(*id) => {
                let base = self.native_try(*id, args, e.span);
                // Değer olarak kullanılıyor: Tamam/Hatalı nesnesi burada oluşur.
                if let Ty::Enum(eid) = &e.ty {
                    self.materialize_result(*eid, base);
                }
                if base != dst {
                    self.emit(Op::Move { a: dst, b: base });
                }
            }
            EK::Native(id, args) => {
                let base = self.args_val(args, None, ArgMode::Native(*id));
                self.set_line(e.span);
                let n = self.loan_begin(e.span);
                self.emit(Op::Native { a: base, id: *id });
                let t = match args.first() {
                    Some(a) => self.ty(&a.ty),
                    None => 0,
                };
                self.emit(Op::Arg { v: t });
                self.loan_end(n);
                if base != dst {
                    self.emit(Op::Move { a: dst, b: base });
                }
            }
            EK::CallValue(f, args) => {
                let base = self.args_val(args, Some(f), ArgMode::Value);
                self.set_line(e.span);
                let n = self.loan_begin(e.span);
                self.emit(Op::CallV { a: base, n: args.len() as u8 });
                self.loan_end(n);
                if base != dst {
                    self.emit(Op::Move { a: dst, b: base });
                }
            }
            EK::CallIface(obj, iface, midx, args) => {
                let slot = self.iface_slot(*iface, *midx, args.len() as u32);
                let mutating = self.ck.ifaces[*iface as usize].mutating.get(*midx as usize).copied().unwrap_or(false);
                let replaces = self.iface_replaces(*iface, *midx) && is_place(obj);
                let (base, places) = self.args_layout(args, Some(obj), ArgMode::Iface { mutating, replaces }, replaces);
                self.set_line(e.span);
                let n = self.loan_begin(e.span);
                let out = if replaces { crate::komut::IFACE_OUT } else { 0 };
                self.emit(Op::CallIface { a: base, slot: slot | out });
                self.loan_end(n);
                self.store_back(&places);
                if base != dst {
                    self.emit(Op::Move { a: dst, b: base });
                }
            }
            EK::Array(items) => {
                if items.len() <= 200 {
                    let base = if items.is_empty() { dst } else { self.args_val(items, None, ArgMode::Ctor) };
                    self.emit(Op::NewArray { a: dst, b: base, n: items.len() as u8 });
                } else {
                    let t = self.alloc();
                    self.emit(Op::NewArray { a: t, b: t, n: 0 });
                    for it in items {
                        let s = self.f.free;
                        let r = self.val_any(it);
                        self.emit(Op::Push { a: t, b: r });
                        self.f.free = s;
                    }
                    self.emit(Op::Move { a: dst, b: t });
                }
            }
            EK::Map(pairs) => {
                let kind: u16 = match &e.ty {
                    Ty::Map(k, _) if **k == Ty::Str => 1,
                    Ty::Map(k, _) if **k == Ty::Num(Num::U64) => 2,
                    _ => 0,
                };
                if pairs.len() <= 100 {
                    let base = self.alloc_n((pairs.len() * 2).max(1));
                    for (i, (k, v)) in pairs.iter().enumerate() {
                        self.val_to(k, base + 2 * i as u8);
                        self.val_to(v, base + 2 * i as u8 + 1);
                    }
                    self.emit(Op::NewMap { a: dst, b: base, n: pairs.len() as u8 });
                    self.emit(Op::Arg { v: kind });
                } else {
                    let t = self.alloc();
                    self.emit(Op::NewMap { a: t, b: t, n: 0 });
                    self.emit(Op::Arg { v: kind });
                    for (k, v) in pairs {
                        let s = self.f.free;
                        let rk = self.val_any(k);
                        let rv = self.val_any(v);
                        self.emit(Op::SetMap { a: t, b: rk, c: rv });
                        self.f.free = s;
                    }
                    self.emit(Op::Move { a: dst, b: t });
                }
            }
            EK::Range(lo, hi, incl) => {
                let a = self.expr_any(lo);
                let b = self.expr_any(hi);
                self.set_line(e.span);
                self.emit(if *incl { Op::RangeIncl { a: dst, b: a, c: b } } else { Op::Range { a: dst, b: a, c: b } });
            }
            EK::Index(o, i, kind) => {
                let ro = self.operand(o, &[i]);
                let ri = self.expr_any(i);
                self.set_line(e.span);
                let op = match kind {
                    IndexKind::Array => Op::GetIdx { a: dst, b: ro, c: ri },
                    IndexKind::Map => Op::GetMap { a: dst, b: ro, c: ri },
                    IndexKind::Str => Op::GetStrIdx { a: dst, b: ro, c: ri },
                };
                self.emit(op);
            }
            EK::Field(o, idx) => {
                let ro = self.expr_any(o);
                self.emit(Op::GetField { a: dst, b: ro, c: *idx as u8 });
            }
            EK::NewStruct(sid, fields) => {
                let base = self.args_val(fields, None, ArgMode::Ctor);
                self.emit(Op::NewStruct { a: base, s: *sid as u16 });
                if base != dst {
                    self.emit(Op::Move { a: dst, b: base });
                }
            }
            EK::NewVariant(eid, tag, fields) => {
                let v = self.variant_desc(*eid, *tag, fields.len() as u32);
                let base = if fields.is_empty() { dst } else { self.args_val(fields, None, ArgMode::Ctor) };
                self.emit(Op::NewVariant { a: base, v });
                if base != dst {
                    self.emit(Op::Move { a: dst, b: base });
                }
            }
            EK::Closure(fid, caps) => {
                if caps.is_empty() {
                    self.emit(Op::Closure { a: dst, f: *fid as u16 });
                } else {
                    let prev = self.span_hint.replace(e.span);
                    let base = self.args_val(caps, None, ArgMode::Ctor);
                    self.span_hint = prev;
                    self.emit(Op::Closure { a: base, f: *fid as u16 });
                    if base != dst {
                        self.emit(Op::Move { a: dst, b: base });
                    }
                }
            }
            EK::Tag(x) => {
                let r = self.expr_any(x);
                self.emit(Op::GetTag { a: dst, b: r });
            }
            EK::VariantField(x, _, i) => {
                let r = self.expr_any(x);
                self.emit(Op::VariantField { a: dst, b: r, c: *i as u8 });
            }
            EK::Upcast(x) => self.expr_to(x, dst),
            EK::Wrap(x) => {
                if is_prim(&x.ty) {
                    let r = self.expr_any(x);
                    self.emit(Op::Wrap { a: dst, b: r });
                } else {
                    self.expr_to(x, dst);
                }
            }
            EK::Seq(stmts, result) => {
                // dst yeni ayrılmış en üst yazmaçsa (free == dst) kimse onu okumaz: deyimlerin ilk yereli
                // doğrudan dst olabilir (sonuçta Move gerekmez). Değilse (dst bir yerelin yazmacı olabilir)
                // yereller dst'ın üstünde yaşar ve dst'ı ezmezler.
                if self.f.free < dst as u32 {
                    self.f.free = dst as u32 + 1;
                }
                for s in stmts {
                    self.stmt(s);
                }
                self.expr_to(result, dst);
            }
            EK::OptChain(tmp, obj, acc) => {
                let r = self.bind_local(*tmp);
                self.expr_to(obj, r);
                self.emit(Op::Test { a: r, k: false });
                let to_nil = self.emit_jmp();
                self.expr_to(acc, dst);
                let to_end = self.emit_jmp();
                let h = self.here();
                self.patch(to_nil, h);
                self.emit(Op::LoadNil { a: dst });
                let end = self.here();
                self.patch(to_end, end);
            }
            EK::Unwrap(x) => {
                if is_prim(&e.ty) {
                    let r = self.expr_any(x);
                    self.emit(Op::Unwrap { a: dst, b: r });
                } else {
                    self.expr_to(x, dst);
                }
            }
        }
        // Ara değerleri geri ver (dst'ın kendisi çağıranın sorumluluğunda).
        self.f.free = entry;
    }

    /// İşlenen. Sonra değerlendirilecek ifade onun kökünü değiştirebiliyorsa (`x + artır(değiştir x)`) değeri şimdi
    /// alınır: işlenenler soldan sağa okunur.
    fn operand(&mut self, e: &E, later: &[&E]) -> Reg {
        if !self.later_writes(e, later) {
            return self.expr_any(e);
        }
        let t = self.alloc();
        self.val_fresh(e, t);
        t
    }

    fn later_writes(&self, e: &E, later: &[&E]) -> bool {
        later_writes(self.ck, &self.gwrites, e, later)
    }

    fn binary(&mut self, op: IrBin, l: &E, r: &E, dst: Reg, e: &E) {
        use IrBin::*;
        // Anlık değerli toplama/çıkarma: x + 1, x - 1. Yalnız n ≥ 0: taşma iletisi işlemi anlık değerin işaretinden bilir.
        if let EK::Int(n @ 0..) = r.kind {
            let imm = match op {
                AddInt => i8::try_from(n).ok(),
                SubInt => n.checked_neg().and_then(|m| i8::try_from(m).ok()),
                _ => None,
            };
            if let Some(imm) = imm {
                let a = self.expr_any(l);
                self.set_line(e.span);
                self.emit(Op::AddImm { a: dst, b: a, imm });
                return;
            }
        }
        if matches!(op, Eq | Ne) && (matches!(r.kind, EK::Nil) || matches!(l.kind, EK::Nil)) {
            let x = if matches!(r.kind, EK::Nil) { l } else { r };
            let a = self.expr_any(x);
            self.emit(Op::IsNil { a: dst, b: a });
            if op == Ne {
                self.emit(Op::Not { a: dst, b: dst });
            }
            return;
        }
        let a = self.operand(l, &[r]);
        let b = self.expr_any(r);
        self.set_line(e.span);
        let o = match op {
            AddInt => Op::AddI { a: dst, b: a, c: b },
            SubInt => Op::SubI { a: dst, b: a, c: b },
            MulInt => Op::MulI { a: dst, b: a, c: b },
            DivInt => Op::DivI { a: dst, b: a, c: b },
            ModInt => Op::ModI { a: dst, b: a, c: b },
            BitAnd => Op::AndI { a: dst, b: a, c: b },
            BitOr => Op::OrI { a: dst, b: a, c: b },
            BitXor => Op::XorI { a: dst, b: a, c: b },
            Shl => Op::ShlI { a: dst, b: a, c: b },
            Shr => Op::ShrI { a: dst, b: a, c: b },
            AddU | SubU | MulU | DivU | ModU | ShlU | ShrU | AddW | SubW | MulW | ShlW | CmpSU | CmpUS | CmpIF | CmpFI => {
                self.emit(Op::Num { a: dst, b: a, c: b });
                self.emit(Op::Arg { v: NUM_OPS.iter().position(|x| *x == op).unwrap() as u16 });
                return;
            }
            AddFloat => Op::AddF { a: dst, b: a, c: b },
            SubFloat => Op::SubF { a: dst, b: a, c: b },
            MulFloat => Op::MulF { a: dst, b: a, c: b },
            DivFloat => Op::DivF { a: dst, b: a, c: b },
            ModFloat => Op::ModF { a: dst, b: a, c: b },
            Concat => Op::Concat { a: dst, b: a, c: b },
            EqInt => Op::EqI { a: dst, b: a, c: b },
            LtInt => Op::LtI { a: dst, b: a, c: b },
            LeInt => Op::LeI { a: dst, b: a, c: b },
            GtInt => Op::LtI { a: dst, b, c: a },
            GeInt => Op::LeI { a: dst, b, c: a },
            EqFloat => Op::EqF { a: dst, b: a, c: b },
            LtFloat => Op::LtF { a: dst, b: a, c: b },
            LeFloat => Op::LeF { a: dst, b: a, c: b },
            GtFloat => Op::LtF { a: dst, b, c: a },
            GeFloat => Op::LeF { a: dst, b, c: a },
            LtStr => Op::LtS { a: dst, b: a, c: b },
            LeStr => Op::LeS { a: dst, b: a, c: b },
            GtStr => Op::LtS { a: dst, b, c: a },
            GeStr => Op::LeS { a: dst, b, c: a },
            NeInt => {
                self.emit(Op::EqI { a: dst, b: a, c: b });
                self.emit(Op::Not { a: dst, b: dst });
                return;
            }
            NeFloat => {
                self.emit(Op::EqF { a: dst, b: a, c: b });
                self.emit(Op::Not { a: dst, b: dst });
                return;
            }
            Eq | Ne => {
                self.emit(Op::EqDeep { a: dst, b: a, c: b });
                let t = self.ty(&l.ty);
                self.emit(Op::Arg { v: t });
                if op == Ne {
                    self.emit(Op::Not { a: dst, b: dst });
                }
                return;
            }
        };
        self.emit(o);
    }

    /// Döngüde işlem işleni olarak kullanılan büyük tam sayı ve ondalık sabitleri
    /// döngüden önce yazmaçlara yükler. Önceki tabloyu döndürür (döngü sonunda geri konur).
    fn hoist_consts(&mut self, cond: Option<&E>, body: &[S]) -> HashMap<(u64, bool), Reg> {
        let prev = self.f.hoisted.clone();
        let mut found: Vec<(u64, bool)> = Vec::new();
        if let Some(c) = cond {
            consts_in_expr(c, &mut found);
        }
        consts_in_block(body, &mut found);
        for key in found {
            if self.f.hoisted.contains_key(&key) || self.f.hoisted.len() >= 8 || self.f.free + 16 > MAX_REGS {
                continue;
            }
            let r = self.alloc();
            if key.1 {
                let k = self.konst(key.0);
                self.emit(Op::LoadK { a: r, k });
            } else {
                self.load_int(r, key.0 as i64);
            }
            self.f.hoisted.insert(key, r);
        }
        prev
    }

    fn iface_slot(&mut self, iface: IfaceId, method: u32, nargs: u32) -> u16 {
        if let Some(&s) = self.prog.slot_index.get(&(iface, method)) {
            return s;
        }
        let s = self.prog.iface_slots.len() as u16;
        let name = self.ck.ifaces[iface as usize].methods[method as usize].0.clone();
        self.prog.iface_slots.push(IfaceSlot { iface, method, name, nargs });
        self.prog.slot_index.insert((iface, method), s);
        s
    }

    fn variant_desc(&mut self, eid: EnumId, tag: u32, n: u32) -> u16 {
        if let Some(&v) = self.prog.variant_index.get(&(eid, tag)) {
            return v;
        }
        let v = self.prog.variants.len() as u16;
        self.prog.variants.push((eid, tag, n));
        self.prog.variant_index.insert((eid, tag), v);
        v
    }
}

#[derive(Clone, Copy)]
enum CmpK {
    Eq,
    Lt,
    Le,
}

// ---- döngüde sabit toplama (dışarı taşıma için) ----

fn big_const(e: &E) -> Option<(u64, bool)> {
    match e.kind {
        EK::Int(n) if i8::try_from(n).is_err() => Some((n as u64, false)),
        EK::Float(f) => Some((f.to_bits(), true)),
        _ => None,
    }
}

fn consts_in_block(b: &[S], out: &mut Vec<(u64, bool)>) {
    for s in b {
        match s {
            S::Let(_, e) | S::SetLocal(_, e) | S::SetGlobal(_, e) | S::Expr(e) => consts_in_expr(e, out),
            S::Return(Some(e)) => consts_in_expr(e, out),
            S::SetIndex(a, b, c, _) => {
                consts_in_expr(a, out);
                consts_in_expr(b, out);
                consts_in_expr(c, out);
            }
            S::SetField(a, _, c) => {
                consts_in_expr(a, out);
                consts_in_expr(c, out);
            }
            S::If(brs, els) => {
                for (c, b) in brs {
                    consts_in_expr(c, out);
                    consts_in_block(b, out);
                }
                if let Some(b) = els {
                    consts_in_block(b, out);
                }
            }
            S::Block(b) | S::Loop(b, _) => consts_in_block(b, out),
            // İç döngüler kendi sabitlerini taşır.
            _ => {}
        }
    }
}

fn consts_in_expr(e: &E, out: &mut Vec<(u64, bool)>) {
    match &e.kind {
        EK::Bin(_, l, r) => {
            for x in [l, r] {
                if let Some(k) = big_const(x) {
                    if !out.contains(&k) {
                        out.push(k);
                    }
                }
                consts_in_expr(x, out);
            }
        }
        EK::Unary(_, x)
        | EK::IntToFloat(x)
        | EK::Fit(x)
        | EK::Cut(x)
        | EK::Recast(x)
        | EK::FitBits(x, _)
        | EK::ToStr(x)
        | EK::Field(x, _)
        | EK::Wrap(x)
        | EK::Unwrap(x)
        | EK::Upcast(x) => consts_in_expr(x, out),
        EK::And(a, b) | EK::Or(a, b) | EK::Coalesce(a, b) | EK::Index(a, b, _) => {
            consts_in_expr(a, out);
            consts_in_expr(b, out);
        }
        EK::Call(_, args) | EK::Native(_, args) | EK::Interp(args) | EK::Array(args) => {
            for a in args {
                consts_in_expr(a, out);
            }
        }
        _ => {}
    }
}

/// Belleğe yazmayan, çağrı yapmayan ifade (okuma, aritmetik, karşılaştırma). Hata verebilir ama yan etkisi yok.
pub(crate) fn pure_expr(e: &E) -> bool {
    match &e.kind {
        EK::Int(_) | EK::Float(_) | EK::Str(_) | EK::Bool(_) | EK::Nil | EK::Local(_) | EK::Global(_) => true,
        EK::Unary(_, x)
        | EK::IntToFloat(x)
        | EK::Fit(x)
        | EK::Cut(x)
        | EK::Recast(x)
        | EK::FitBits(x, _)
        | EK::Field(x, _)
        | EK::Tag(x)
        | EK::VariantField(x, ..)
        | EK::Upcast(x)
        | EK::Unwrap(x) => pure_expr(x),
        EK::Bin(_, a, b) | EK::And(a, b) | EK::Or(a, b) | EK::Coalesce(a, b) | EK::Index(a, b, _) => pure_expr(a) && pure_expr(b),
        _ => false,
    }
}

/// Yazılan değer, yazılan yeri içeren bir kaptan mı geliyor (`k.d[0] = k`, `p[i].d = p[j]`)? Öyleyse değer yerden
/// önce paylaşılmalı: yer önce tekilleştirilirse kap kendisini içerir. İndisler çalışma anında eşit çıkabilir
/// sayılır. `v` yan etkisizdir (`pure_expr`).
pub(crate) fn reads_above(place: &E, v: &E) -> bool {
    if !is_composite(&v.ty) {
        return false;
    }
    match &v.kind {
        EK::Coalesce(a, b) | EK::Bin(_, a, b) => reads_above(place, a) || reads_above(place, b),
        EK::Wrap(x) => reads_above(place, x),
        _ => {
            let mut up = strip(place);
            while let EK::Field(o, _) | EK::Index(o, ..) = &up.kind {
                up = strip(o);
                if may_same_place(up, v) {
                    return true;
                }
            }
            false
        }
    }
}

fn strip(e: &E) -> &E {
    match &e.kind {
        EK::Unwrap(x) | EK::Upcast(x) | EK::Wrap(x) => strip(x),
        _ => e,
    }
}

/// `same_place`in gevşeği: indisler eşit sayılır, çeşit alanından okunan değer kökün her yerinde olabilir.
fn may_same_place(a: &E, b: &E) -> bool {
    let (a, b) = (strip(a), strip(b));
    match (&a.kind, &b.kind) {
        (EK::Local(x), EK::Local(y)) => x == y,
        (EK::Global(x), EK::Global(y)) => x == y,
        (EK::Field(x, i), EK::Field(y, j)) => i == j && may_same_place(x, y),
        (EK::Index(x, ..), EK::Index(y, ..)) => may_same_place(x, y),
        (_, EK::VariantField(..)) => same_root(a, b),
        _ => false,
    }
}

fn same_root(a: &E, b: &E) -> bool {
    fn root(e: &E) -> &E {
        match &e.kind {
            EK::Field(x, _) | EK::Index(x, ..) | EK::VariantField(x, ..) | EK::Unwrap(x) | EK::Upcast(x) | EK::Wrap(x) => root(x),
            _ => e,
        }
    }
    match (&root(a).kind, &root(b).kind) {
        (EK::Local(x), EK::Local(y)) => x == y,
        (EK::Global(x), EK::Global(y)) => x == y,
        _ => false,
    }
}

/// İki ifade aynı yeri mi gösterir (yerel/küresel kök, aynı alanlar, aynı yerel ya da sabit indisler)?
fn same_place(a: &E, b: &E) -> bool {
    match (&a.kind, &b.kind) {
        (EK::Local(x), EK::Local(y)) => x == y,
        (EK::Global(x), EK::Global(y)) => x == y,
        (EK::Field(x, i), EK::Field(y, j)) => i == j && same_place(x, y),
        (EK::Index(x, i, k1), EK::Index(y, j, k2)) => {
            k1 == k2
                && same_place(x, y)
                && match (&i.kind, &j.kind) {
                    (EK::Local(p), EK::Local(q)) => p == q,
                    (EK::Int(p), EK::Int(q)) => p == q,
                    _ => false,
                }
        }
        (EK::Unwrap(x), EK::Unwrap(y)) | (EK::Upcast(x), EK::Upcast(y)) => same_place(x, y),
        _ => false,
    }
}

/// `later` ifadelerinden biri `e`'nin okunduğu yerin kökünü değiştirebilir mi?
pub(crate) fn later_writes(ck: &Checker, gw: &[crate::erisim::GlobalWrites], e: &E, later: &[&E]) -> bool {
    let mut e = e;
    // Tip çevirmeleri değeri yerin yazmacında bırakabilir (`i.tam() + f(değiştir i)`).
    while let EK::ToStr(x) | EK::Wrap(x) | EK::Recast(x) | EK::Fit(x) | EK::FitBits(x, _) | EK::Cut(x) = &e.kind {
        e = x;
    }
    if later.iter().all(|x| pure_expr(x)) {
        return false;
    }
    // Bileşik değer yerin kendisi olabilir: `a ?? b`nin kolu, yerleşiğin döndürdüğü öğe (`h.al(k)`, `d.sonuncu()`).
    if is_composite(&e.ty) && !is_fresh(e) {
        match &e.kind {
            EK::Coalesce(a, b) => return later_writes(ck, gw, a, later) || later_writes(ck, gw, b, later),
            EK::Native(_, args) => return args.iter().any(|a| is_composite(&a.ty) && later_writes(ck, gw, a, later)),
            EK::Seq(_, x) => return later_writes(ck, gw, x, later),
            _ => {}
        }
    }
    let Some((root, _)) = crate::erisim::place_path(e) else { return false };
    later.iter().any(|x| crate::erisim::expr_writes(ck, x, root, gw))
}
