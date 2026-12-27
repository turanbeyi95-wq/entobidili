//! Tip sistemi ve tip denetçisinin ürettiği tipli ara gösterim (IR).

use crate::hata::Span;
use std::rc::Rc;

pub type StructId = u32;
pub type EnumId = u32;
pub type IfaceId = u32;
pub type FuncId = u32;
pub type LocalId = u32;
pub type GlobalId = u32;

/// `Hata` yerleşik yapısının numarası (her programda ilk yapı).
pub const HATA_STRUCT: StructId = 0;
/// Hata'nın gizli alanları (1: asıl tipli değer, 2: neden).
pub const HATA_ASIL: &str = "\0asıl";
pub const HATA_NEDEN: &str = "\0neden";

/// Yerleşimli yapının ayrılmış alanı (`_`; öneri 009, 5.2): kod göremez; eşitlikte sayılır, sıfır değilse `_: 1` diye yazılır.
/// Tipi hep tam sayı ya da `dizi<bayt, n>`dir.
pub const RESERVED_FIELD: &str = "\u{1}_";

/// Alanı kod görebilir mi (`Hata`nın iç alanları ve ayrılmış alanlar görünmez)?
pub fn field_named(name: &str) -> bool {
    !name.starts_with(['\0', '\u{1}'])
}

/// Boyu belli tam sayı. Dardakiler `i64` olarak (işaretliyse işaretle, değilse sıfırla genişletilmiş), `doğal64` bitleriyle tutulur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Num {
    I8,
    I16,
    I32,
    U8,
    U16,
    U32,
    U64,
}

impl Num {
    /// Dardan genişe (`doğal64` ayrı durur: `tam`a sığmaz).
    pub const ALL: [Num; 7] = [Num::I8, Num::U8, Num::I16, Num::U16, Num::I32, Num::U32, Num::U64];

    pub fn name(self) -> &'static str {
        match self {
            Num::I8 => "tam8",
            Num::I16 => "tam16",
            Num::I32 => "tam32",
            Num::U8 => "bayt",
            Num::U16 => "doğal16",
            Num::U32 => "doğal32",
            Num::U64 => "doğal64",
        }
    }
    pub fn parse(s: &str) -> Option<Num> {
        Num::ALL.into_iter().find(|n| n.name() == s)
    }
    pub fn bits(self) -> u32 {
        match self {
            Num::I8 | Num::U8 => 8,
            Num::I16 | Num::U16 => 16,
            Num::I32 | Num::U32 => 32,
            Num::U64 => 64,
        }
    }
    pub fn signed(self) -> bool {
        matches!(self, Num::I8 | Num::I16 | Num::I32)
    }
    /// En küçük ve en büyük değer.
    pub fn range(self) -> (i128, i128) {
        let b = self.bits();
        if self.signed() { (-(1 << (b - 1)), (1 << (b - 1)) - 1) } else { (0, (1 << b) - 1) }
    }
    /// Alt bitleri tutar, gerisini atar (`sarmalıBayt()`…).
    pub fn cut(self, x: i64) -> i64 {
        match self {
            Num::I8 => x as i8 as i64,
            Num::I16 => x as i16 as i64,
            Num::I32 => x as i32 as i64,
            Num::U8 => x as u8 as i64,
            Num::U16 => x as u16 as i64,
            Num::U32 => x as u32 as i64,
            Num::U64 => x,
        }
    }
    pub fn code(self) -> u8 {
        self as u8
    }
}

/// Tam sayı tipinin aralığı; başka tipte yok.
pub fn int_range(t: &Ty) -> Option<(i128, i128)> {
    match t {
        Ty::Int => Some((i64::MIN as i128, i64::MAX as i128)),
        Ty::Num(n) => Some(n.range()),
        _ => None,
    }
}

/// `from`un her değeri `to`ya sığar mı (ikisi de tam sayı tipi)?
pub fn int_fits(from: &Ty, to: &Ty) -> bool {
    matches!((int_range(from), int_range(to)), (Some(a), Some(b)) if b.0 <= a.0 && a.1 <= b.1)
}

/// `Fit` komutunun ve iletisinin kodu: hedef (7 = `tam`), +8 kaynak `doğal64`. Bit alanında 128 + genişlik, +64 kaynak `doğal64`.
/// `Fit`in hedefi `ondalık`: değer aynen sığmalı (öneri 025).
pub const FIT_FLOAT: u8 = 127;

/// `tam`ın değeri `ondalık`ta aynen var mı?
#[inline(always)]
pub fn exact_float(x: i64) -> bool {
    x.wrapping_add(1 << 53) as u64 <= 1 << 54 || x as f64 as i128 == x as i128
}

pub fn fit_code(from: &Ty, to: &Ty) -> u8 {
    if *to == Ty::Float {
        return FIT_FLOAT;
    }
    let t = if let Ty::Num(n) = to { n.code() } else { 7 };
    t + if *from == Ty::Num(Num::U64) { 8 } else { 0 }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    Int,
    /// `tam`dan başka tam sayı tipleri (öneri 009): saklama tipidir, değer her yolda 64 bitlik yazmaçta durur.
    Num(Num),
    Float,
    /// `ondalık<km/saat>` (öneri 032): değer her yolda olağan ondalıktır, birim yalnız tiptedir.
    Unit(crate::birim::Units),
    /// `para` (öneri 036): değer her yolda kuruş sayısıdır.
    Money,
    Bool,
    Str,
    /// `yok`: değer yok. Hem fonksiyonların "dönüş yok" tipi hem `yok` sabitinin tipi.
    Nil,
    /// `dizi<T>`; ikinci alan `dizi<T, N>`nin boyu (öneri 009, 5.4), 0: boy tipte yazılı değil.
    Array(Rc<Ty>, u32),
    Map(Rc<Ty>, Rc<Ty>),
    Struct(StructId),
    /// `bitler` (öneri 009, 5.3): `structs` kaydı ve taban tipi. Değer her yolda taban sayının kendisidir.
    Bits(StructId, Num),
    Enum(EnumId),
    Iface(IfaceId),
    Func(Rc<FnTy>),
    /// `T?`: T ya da yok.
    Optional(Rc<Ty>),
    /// `aygıt<T>` (öneri 009, §7.3): aygıt belleğindeki adres. Değer her yolda adresin kendisidir.
    Device(Rc<Ty>),
    /// Hiç değer üretmeyen ifade (döndür, fırlat). Her tipe atanabilir.
    Never,
    /// Hata sonrası toparlanma tipi: yeni hata üretmemek için her şeyle uyumludur.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FnTy {
    pub params: Vec<Ty>,
    pub ret: Ty,
}

impl Ty {
    pub fn array(t: Ty) -> Ty {
        Ty::Array(Rc::new(t), 0)
    }
    pub fn fixed(t: Ty, n: u32) -> Ty {
        Ty::Array(Rc::new(t), n)
    }
    pub fn map(k: Ty, v: Ty) -> Ty {
        Ty::Map(Rc::new(k), Rc::new(v))
    }
    pub fn optional(t: Ty) -> Ty {
        match t {
            Ty::Optional(_) | Ty::Nil | Ty::Unknown => t,
            t => Ty::Optional(Rc::new(t)),
        }
    }
    pub fn func(params: Vec<Ty>, ret: Ty) -> Ty {
        Ty::Func(Rc::new(FnTy { params, ret }))
    }
    pub fn is_numeric(&self) -> bool {
        matches!(self, Ty::Int | Ty::Float)
    }
    /// Çalışırken ondalık mı (birimli ya da birimsiz)?
    pub fn is_float(&self) -> bool {
        matches!(self, Ty::Float | Ty::Unit(_))
    }
    pub fn is_integer(&self) -> bool {
        matches!(self, Ty::Int | Ty::Num(_))
    }
    pub fn is_unknown(&self) -> bool {
        matches!(self, Ty::Unknown)
    }
    /// Harita anahtarı olabilir mi? (eşitliği ve özeti kararlı tipler)
    pub fn is_hashable(&self) -> bool {
        matches!(self, Ty::Int | Ty::Num(_) | Ty::Money | Ty::Str | Ty::Bool | Ty::Unknown)
    }
}

/// Tip adlarını Türkçe yazmak için ad tablosu gerekir (yapı/seçenek adları).
pub trait TypeNames {
    fn struct_name(&self, id: StructId) -> &str;
    fn enum_name(&self, id: EnumId) -> &str;
    fn iface_name(&self, id: IfaceId) -> &str;
    /// Başka modülün tipi tanıda nitelikli yazılır: `zaman.` (öneri 002, 4.6).
    fn type_prefix(&self, _t: &Ty) -> Option<String> {
        None
    }
}

pub fn ty_name(t: &Ty, n: &dyn TypeNames) -> String {
    match t {
        Ty::Int => "tam".into(),
        Ty::Num(n) => n.name().into(),
        Ty::Float => "ondalık".into(),
        Ty::Unit(u) => format!("ondalık<{}>", crate::birim::name(u)),
        Ty::Money => "para".into(),
        Ty::Bool => "mantık".into(),
        Ty::Str => "metin".into(),
        Ty::Nil => "yok".into(),
        Ty::Array(e, 0) => format!("dizi<{}>", ty_name(e, n)),
        Ty::Array(e, crate::dilim::SLICE) => format!("dilim<{}>", ty_name(e, n)),
        Ty::Array(e, k) => format!("dizi<{}, {k}>", ty_name(e, n)),
        Ty::Map(k, v) => format!("harita<{}, {}>", ty_name(k, n), ty_name(v, n)),
        Ty::Struct(id) | Ty::Bits(id, _) => format!("{}{}", n.type_prefix(t).unwrap_or_default(), n.struct_name(*id)),
        Ty::Enum(id) => format!("{}{}", n.type_prefix(t).unwrap_or_default(), n.enum_name(*id)),
        Ty::Iface(id) => format!("{}{}", n.type_prefix(t).unwrap_or_default(), n.iface_name(*id)),
        Ty::Func(f) => {
            let ps: Vec<String> = f.params.iter().map(|p| ty_name(p, n)).collect();
            if f.ret == Ty::Nil {
                format!("fonksiyon({})", ps.join(", "))
            } else {
                format!("fonksiyon({}) -> {}", ps.join(", "), ty_name(&f.ret, n))
            }
        }
        Ty::Optional(t) => format!("{}?", ty_name(t, n)),
        Ty::Device(t) => format!("aygıt<{}>", ty_name(t, n)),
        Ty::Never => "hiç".into(),
        Ty::Unknown => "?".into(),
    }
}

// ---------------------------------------------------------------------------
// Tipli ara gösterim
// ---------------------------------------------------------------------------

/// Tipe özel işlemler. Tip denetçisi hangi işlemin kullanılacağını seçer,
/// böylece sanal makine çalışma anında tip sınamaz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IrBin {
    AddInt,
    SubInt,
    MulInt,
    DivInt,
    ModInt,
    AddFloat,
    SubFloat,
    MulFloat,
    DivFloat,
    ModFloat,
    Concat,
    EqInt,
    NeInt,
    LtInt,
    LeInt,
    EqFloat,
    NeFloat,
    LtFloat,
    LeFloat,
    LtStr,
    LeStr,
    GtInt,
    GeInt,
    GtFloat,
    GeFloat,
    GtStr,
    GeStr,
    /// Genel (yapısal) eşitlik: metin, mantık, dizi, yapı...
    Eq,
    Ne,
    // ---- öneri 009 (`dar_sayi.rs`) ----
    BitAnd,
    BitOr,
    BitXor,
    /// `tam`da `× 2ⁿ`: sığmazsa panik.
    Shl,
    /// Tabana yuvarlanan `/ 2ⁿ`.
    Shr,
    // `doğal64` hesabı (taşma panik).
    AddU,
    SubU,
    MulU,
    DivU,
    ModU,
    ShlU,
    ShrU,
    // 64 bitte sarar.
    AddW,
    SubW,
    MulW,
    ShlW,
    /// İşaretli ile `doğal64`, `doğal64` ile işaretli: -1, 0, 1.
    CmpSU,
    CmpUS,
    /// `tam` ile `ondalık`, `ondalık` ile `tam` (öneri 025): -1, 0, 1; `SayıDeğil`de 2.
    CmpIF,
    CmpFI,
}

/// `Num` komutunun işlemleri (sırası bayt kodunda durur).
pub const NUM_OPS: [IrBin; 15] = {
    use IrBin::*;
    [AddU, SubU, MulU, DivU, ModU, ShlU, ShrU, AddW, SubW, MulW, ShlW, CmpSU, CmpUS, CmpIF, CmpFI]
};

impl IrBin {
    pub fn is_compare(self) -> bool {
        use IrBin::*;
        matches!(
            self,
            EqInt
                | NeInt
                | LtInt
                | LeInt
                | GtInt
                | GeInt
                | EqFloat
                | NeFloat
                | LtFloat
                | LeFloat
                | GtFloat
                | GeFloat
                | LtStr
                | LeStr
                | GtStr
                | GeStr
                | Eq
                | Ne
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IrUn {
    NegInt,
    NegFloat,
    Not,
    /// Bütün bitler; genişliği ifadenin tipi verir.
    Inv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexKind {
    Array,
    Map,
    Str,
}

#[derive(Clone, Debug)]
pub struct E {
    pub kind: EK,
    pub ty: Ty,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum EK {
    Int(i64),
    Float(f64),
    Str(Rc<str>),
    Bool(bool),
    Nil,
    Local(LocalId),
    Global(GlobalId),
    /// Fonksiyonun kendisi (değer olarak).
    FuncRef(FuncId),
    Unary(IrUn, Box<E>),
    Bin(IrBin, Box<E>, Box<E>),
    And(Box<E>, Box<E>),
    Or(Box<E>, Box<E>),
    Coalesce(Box<E>, Box<E>),
    IntToFloat(Box<E>),
    /// Tam sayı tipleri arasında geçiş: hedef (ifadenin tipi) kaynağı kapsamıyorsa denetlenir, sığmazsa panik.
    Fit(Box<E>),
    /// Hedefin genişliğine keser (`sarmalıBayt()`).
    Cut(Box<E>),
    /// Aynı 64 bit başka tiple okunur (`bitler` ↔ sayı, `mantık` → sayı); kod üretmez.
    Recast(Box<E>),
    /// Eksi olmayan sayı bu kadar bite sığmalı; sığmazsa panik (`bitler` alanına yazma).
    FitBits(Box<E>, u32),
    ToStr(Box<E>),
    /// Parçaların hepsi metindir.
    Interp(Vec<E>),
    Call(FuncId, Vec<E>),
    Native(u16, Vec<E>),
    CallValue(Box<E>, Vec<E>),
    /// Arayüz yöntemi çağrısı: nesne, arayüz, yöntem sırası, argümanlar.
    CallIface(Box<E>, IfaceId, u32, Vec<E>),
    Array(Vec<E>),
    Map(Vec<(E, E)>),
    Range(Box<E>, Box<E>, bool),
    Index(Box<E>, Box<E>, IndexKind),
    Field(Box<E>, u32),
    NewStruct(StructId, Vec<E>),
    NewVariant(EnumId, u32, Vec<E>),
    Closure(FuncId, Vec<E>),
    /// Seçenek değerinin durum numarası (eşle için).
    Tag(Box<E>),
    /// Seçenek değerinin o an bilinen durumunun i. alanı (eşle bağlamaları için): değer, durum, alan sırası.
    VariantField(Box<E>, u32, u32),
    /// Bir arayüz tipine yükseltme (değer aynı kalır, yalnız tip değişir).
    Upcast(Box<E>),
    /// T → T? (ilkel tipler kutulanır; başvuru tipleri olduğu gibi kalır).
    Wrap(Box<E>),
    /// T? → T (yalnız 'yok' olmadığı bilinen yerde; daraltma sonrası).
    Unwrap(Box<E>),
    /// Güvenli zincirleme: nesne `yerel`e yazılır; yok değilse `erişim` (yerel üzerinden,
    /// sonucu T? olarak) hesaplanır, yoksa sonuç yok.
    OptChain(LocalId, Box<E>, Box<E>),
    /// Önce deyimleri çalıştır, sonra ifadenin değerini ver (`dene`, `yakala` indirgemesi).
    /// Deyimler fonksiyondan dönebilir; tanımladıkları yereller yalnız bu ifadede yaşar.
    Seq(Vec<S>, Box<E>),
}

#[derive(Clone, Debug)]
pub enum IrPat {
    Int(i64),
    Float(f64),
    Str(Rc<str>),
    Bool(bool),
    Range(i64, i64),
    /// Seçenek durumu; bağlamalar: (alan sırası, yerel).
    Variant(u32, Vec<(u32, LocalId)>),
}

#[derive(Clone, Debug)]
pub enum S {
    Let(LocalId, E),
    SetLocal(LocalId, E),
    SetGlobal(GlobalId, E),
    SetIndex(E, E, E, IndexKind),
    SetField(E, u32, E),
    Expr(E),
    If(Vec<(E, Vec<S>)>, Option<Vec<S>>),
    While(E, Vec<S>),
    /// Koşulsuz döngü; ikincisi: `dur` ile çıkılıyor mu (`dur` bir ifadenin içinde de olabilir).
    Loop(Vec<S>, bool),
    ForRange {
        var: LocalId,
        lo: E,
        hi: E,
        inclusive: bool,
        body: Vec<S>,
    },
    ForArray {
        var: LocalId,
        index: Option<LocalId>,
        arr: E,
        body: Vec<S>,
    },
    ForMap {
        key: LocalId,
        value: Option<LocalId>,
        map: E,
        body: Vec<S>,
    },
    ForStr {
        var: LocalId,
        index: Option<LocalId>,
        s: E,
        body: Vec<S>,
    },
    Break,
    Continue,
    Return(Option<E>),
    Match {
        subject: E,
        tmp: LocalId,
        arms: Vec<(Vec<IrPat>, Vec<S>)>,
        default: Option<Vec<S>>,
        exhaustive: bool,
    },
    Block(Vec<S>),
    /// İki kanallı (hatalı) çağrı: sonuç `val` yereline yazılır; başarıda `ok`, hatada `err` çalışır
    /// (`val` o zaman hata değeridir). Ara `Sonuç` nesnesi oluşmaz (öneri 001, 4.10).
    /// `cold`: hata yolu her zaman fonksiyondan çıkar (dene iletimi); kodu fonksiyonun sonuna konur.
    CallSplit {
        call: E,
        val: LocalId,
        ok: Vec<S>,
        err: Vec<S>,
        cold: bool,
    },
}

#[derive(Debug, Clone)]
pub struct IrFunc {
    pub name: String,
    pub num_params: u32,
    pub num_locals: u32,
    /// Kapanışın yakaladığı değerlerin yazılacağı yereller (giriş sırasıyla).
    pub captures: Vec<LocalId>,
    pub body: Vec<S>,
    pub ret: Ty,
    pub span: Span,
    /// Fonksiyonun tanımlandığı kaynak dosya (çoklu dosya desteği için).
    pub source: u32,
}

#[derive(Debug, Clone)]
pub struct StructInfo {
    /// `kopyasız yapı` (öneri 006).
    pub unique: bool,
    /// Şablon tanımda denetlenirken tip parametresinin yerini tutan opak tip (kisit.rs).
    pub param: Option<crate::kisit::Param>,
    pub name: String,
    pub fields: Vec<(String, Ty)>,
    pub defaults: Vec<Option<E>>,
    pub methods: Vec<(String, FuncId)>,
    pub ifaces: Vec<IfaceId>,
    pub span: Span,
    /// Tanımlandığı modül ve görünürlük (öneri 002). Genel örnekte şablonunki.
    pub module: u32,
    pub public: bool,
    /// Alan başına `açık` (fields ile aynı sıra).
    pub field_public: Vec<bool>,
    pub bits: Option<BitsInfo>,
    pub layout: Option<LayoutInfo>,
}

impl StructInfo {
    /// Giriş modülündeki `Küme<T>` (öneri 043).
    pub fn is_set(&self) -> bool {
        self.module == crate::denetci::PRELUDE && self.name.starts_with("Küme<")
    }
}

/// `yerleşim` yazılmış yapı (öneri 009, 5.2).
#[derive(Debug, Clone)]
pub struct LayoutInfo {
    /// Yazılan boy (bayt).
    pub size: u32,
    /// Alan başına `büyükUçlu` (fields ile aynı sıra; dizide öğenindir).
    pub big: Vec<bool>,
}

/// `bitler` tipinin yerleşimi, düşük bitten yükseğe.
#[derive(Debug, Clone)]
pub struct BitsInfo {
    pub base: Num,
    /// Taban yanlış yazıldı (tanı verildi): bit toplamı denetlenmez.
    pub bad: bool,
    pub parts: Vec<BitPart>,
}

#[derive(Debug, Clone)]
pub struct BitPart {
    pub name: String,
    pub off: u32,
    pub width: u32,
    pub ty: Ty,
    /// `fields`teki sırası; ayrılmış (`_`) alanda yok.
    pub field: Option<u32>,
}

impl BitPart {
    pub fn mask(&self) -> u64 {
        u64::MAX >> (64 - self.width)
    }
}

#[derive(Debug, Clone)]
pub struct VariantInfo {
    pub name: String,
    pub fields: Vec<(String, Ty)>,
    /// `sarar`: tek alanının tipindeki hata `dene`/`fırlat` ile bu duruma sarılır.
    pub wraps: bool,
}

#[derive(Debug, Clone)]
pub struct EnumInfo {
    pub name: String,
    /// `genişler`: durum eklenebilir, dışarıda `eşle` `yoksa` ister (öneri 015).
    pub grows: bool,
    pub variants: Vec<VariantInfo>,
    pub methods: Vec<(String, FuncId)>,
    pub ifaces: Vec<IfaceId>,
    pub span: Span,
    pub module: u32,
    pub public: bool,
}

#[derive(Debug, Clone)]
pub struct IfaceInfo {
    pub name: String,
    /// Yöntem adı ve tipi (öz hariç parametreler).
    pub methods: Vec<(String, Rc<FnTy>)>,
    /// Yöntem `değiştir öz` mü (methods ile aynı sıra; öneri 005).
    pub mutating: Vec<bool>,
    pub module: u32,
    pub public: bool,
}

#[derive(Debug, Clone)]
pub struct GlobalInfo {
    pub name: String,
    pub ty: Ty,
    pub constant: bool,
}
