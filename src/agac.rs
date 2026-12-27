//! Soyut sözdizimi ağacı (AST). Çözümleyicinin çıktısı, tip denetçisinin girdisidir.

use crate::hata::Span;

#[derive(Clone, Debug)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum TypeExpr {
    /// `ondalık<km/saat>` içindeki birim (öneri 032).
    Unit(UnitExpr),
    /// `4 bit`: yalnız `bitler` alanında.
    Bits(i64, Span),
    /// `dizi<bayt, 16>` içindeki `16`.
    Len(i64, Span),
    /// `büyükUçlu doğal16`: yalnız `yerleşim` yazılmış yapının alanında (öneri 009, 5.2).
    Big(Box<TypeExpr>, Span),
    /// `tam`, `metin`, `Nokta`; başka modülün tipi `zaman.Tarih` (ad metni noktalı, öneri 002).
    Named(Name),
    /// `dizi<tam>`, `harita<metin, tam>`
    Generic(Name, Vec<TypeExpr>, Span),
    /// `fonksiyon(tam, tam) -> tam`
    Func(Vec<TypeExpr>, Option<Box<TypeExpr>>, Span),
    /// `tam?` (boş olabilen)
    Optional(Box<TypeExpr>, Span),
}

/// Ölçü birimi: çarpanlar ve yönü (`km/saat` → km +1, saat -1).
#[derive(Clone, Debug)]
pub struct UnitExpr {
    pub parts: Vec<(Name, i32)>,
    pub span: Span,
}

impl TypeExpr {
    pub fn span(&self) -> Span {
        match self {
            TypeExpr::Named(n) => n.span,
            TypeExpr::Unit(u) => u.span,
            TypeExpr::Bits(_, s) | TypeExpr::Len(_, s) | TypeExpr::Big(_, s) => *s,
            TypeExpr::Generic(_, _, s) | TypeExpr::Func(_, _, s) | TypeExpr::Optional(_, s) => *s,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    /// `a ?? b`: a boşsa b
    Coalesce,
    // Bit işlemleri (öneri 009): `&` `|` `^` `<<` `>>`.
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And => "ve",
            BinOp::Or => "veya",
            BinOp::Coalesce => "??",
            BinOp::BitAnd => "&",
            BinOp::BitOr => "|",
            BinOp::BitXor => "^",
            BinOp::Shl => "<<",
            BinOp::Shr => ">>",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    /// `~x`: bütün bitleri çevirir.
    Inv,
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum InterpPart {
    Lit(String),
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub struct Arg {
    pub name: Option<Name>,
    pub value: Expr,
    /// `f(değiştir x)`: çağrı yerindeki `değiştir` işaretinin konumu (öneri 005, 4.3).
    pub inout: Option<Span>,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Int(i64),
    /// `'a'`: harfin kodu; sayı beklenen yerde (öneri 042).
    Char(char),
    /// `tam`a sığmayan yazılı sayı (yalnız `doğal64` olabilir).
    Big(u64),
    Float(f64),
    Str(String),
    Interp(Vec<InterpPart>),
    Bool(bool),
    Nil,
    Ident(String),
    SelfRef,
    Array(Vec<Expr>),
    /// `[değer; n]`: `değer`in `n` kopyası.
    Fill(Box<Expr>, Box<Expr>),
    /// `["a": 1, "b": 2]`, boş harita `[:]`
    Map(Vec<(Expr, Expr)>),
    Unary(UnOp, Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Arg>),
    /// Çağrılanın yazılmış tip argümanları: `f<tam>(…)`; yalnız `Call`ın çağrılanı olur (öneri 022).
    TypeArgs(Box<Expr>, Vec<TypeExpr>),
    /// `9.81<m/sn2>` (öneri 032)
    Quantity(Box<Expr>, UnitExpr),
    Index(Box<Expr>, Box<Expr>),
    Field(Box<Expr>, Name),
    /// `a..b` (b hariç) ya da `a..=b` (b dahil)
    Range(Box<Expr>, Box<Expr>, bool),
    Lambda(Box<FnDecl>),
    /// Güvenli zincirleme: `x?.alan` ya da `x?.yöntem(...)`; x yoksa sonuç yok.
    OptChain(Box<Expr>, Name, Option<Vec<Arg>>),
    /// `x olarak tam` yerine şimdilik tip dönüşümleri yöntemle yapılır; ayrılmış.
    Paren(Box<Expr>),
    /// `taşı d`: sahipliği devreder (öneri 006, 3.3).
    Move(Box<Expr>),
    /// `dene x`: Sonuç değerini açar; hatalıysa fonksiyondan hatayla döner.
    Try(Box<Expr>),
    /// `x yakala h => ...` ya da kollu biçim.
    Catch(Box<CatchExpr>),
    /// Değer veren `eğer` ya da `eşle` (öneri 017): `Stmt::If`/`Stmt::Match`; her kol tek deyimdir, `Stmt::Give` ya da
    /// akışı bitiren deyim.
    Choice(Box<Stmt>),
    /// `??`nin sağındaki çıkış: döndür, fırlat, dur, devam (öneri 039).
    Leave(Box<Stmt>),
    /// `güvensiz "gerekçe" x` (öneri 009, §7.2); konum gerekçenin sonuna kadardır.
    Unsafe(Span, Box<Expr>),
    /// `bellek<T>(adres, n)` (öneri 009, §7.4).
    Memory(Box<TypeExpr>, Vec<Arg>),
    /// `aygıt<T>(adres)` (öneri 009, §7.3).
    Device(Box<TypeExpr>, Vec<Arg>),
}

/// `yakala` kolunun gövdesi: bir değer ya da akışı bitiren deyim (döndür, fırlat, dur, devam).
#[derive(Clone, Debug)]
pub enum ArmBody {
    Value(Expr),
    Stmt(Box<Stmt>),
}

#[derive(Clone, Debug)]
pub struct CatchArm {
    pub patterns: Vec<Pattern>,
    pub body: ArmBody,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct CatchExpr {
    pub subject: Expr,
    /// Hata değerinin adı (`_` ya da yazılmamışsa yok).
    pub var: Option<Name>,
    /// Tek kollu biçim: `yakala h => gövde`.
    pub single: Option<ArmBody>,
    pub arms: Vec<CatchArm>,
    pub default: Option<ArmBody>,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: Name,
    pub ty: TypeExpr,
    /// Varsayılan değer: `kdv: tam = 20`
    pub default: Option<Expr>,
    /// `değiştir d: dizi<tam>`: çağıranın yerine değiştirilebilir erişim (öneri 005, 4.3).
    pub inout: bool,
    /// `taşı d: Dosya`: sahiplik çağrılana geçer (öneri 006, 3.3).
    pub moved: bool,
    /// Yalnız çeşit durumunun alanında: `yarıçap: ondalık olarak "radius"` (öneri 022).
    pub outer: Option<Name>,
}

#[derive(Clone, Debug)]
pub struct FnDecl {
    /// `(x) => ifade` (öneri 024): tipler beklenen yerden gelir (`params[_].ty` okunmaz), gövde tek `döndür`dür.
    pub short: bool,
    pub name: Name,
    /// Genel tip parametreleri: `fonksiyon f<T, U>(...)`
    pub type_params: Vec<Name>,
    /// Tip parametrelerinin kısıtları, aynı sırayla (`T: Sıralanabilir ve Konuşan`; öneri 014).
    pub bounds: Vec<Vec<Name>>,
    /// Yöntemlerde ilk parametre `öz` ise doğru.
    pub has_self: bool,
    /// `değiştir öz`: yöntem alıcısını değiştirir (öneri 005, 4.3).
    pub self_inout: bool,
    /// `taşı öz`: yöntem alıcısını bitirir (öneri 006, 3.3).
    pub self_moved: bool,
    /// `öz` sözcüğünün konumu (makine düzeltmesi `değiştir` ekler).
    pub self_span: Span,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    /// `fırlatır H`: hata döndürebilen fonksiyon (öneri 001).
    pub throws: Option<TypeExpr>,
    pub body: Block,
    pub span: Span,
    /// `açık fonksiyon`: modül dışından görünür (öneri 002).
    pub public: bool,
    /// `güvensiz fonksiyon`: çağrısı `güvensiz "gerekçe"` ister (öneri 009, §7.2).
    pub unsafe_: bool,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub name: Name,
    pub ty: TypeExpr,
    pub default: Option<Expr>,
    /// `açık ad: tip`
    pub public: bool,
    /// `ad: metin olarak "first_name"`: kaydedilen verideki adı (öneri 022).
    pub outer: Option<Name>,
}

#[derive(Clone, Debug)]
pub struct StructDecl {
    pub name: Name,
    /// `kopyasız yapı` (öneri 006): değerin tek sahibi vardır.
    pub unique: bool,
    /// `bitler Ad: taban` (öneri 009, 5.3): alanlar taban sayının bitleridir.
    pub bits: Option<Name>,
    /// `yapı Ad yerleşim 16` (öneri 009, 5.2): alanların baytlardaki yeri bellidir, toplam boy yazılıdır.
    pub layout: Option<(i64, Span)>,
    pub type_params: Vec<Name>,
    /// Tip parametrelerinin kısıtları, aynı sırayla (`T: Sıralanabilir ve Konuşan`; öneri 014).
    pub bounds: Vec<Vec<Name>>,
    pub fields: Vec<Field>,
    pub methods: Vec<FnDecl>,
    pub interfaces: Vec<Name>,
    pub span: Span,
    pub public: bool,
}

#[derive(Clone, Debug)]
pub struct Variant {
    pub name: Name,
    /// `Kırmızı olarak "red"`: kaydedilen verideki adı (öneri 022).
    pub outer: Option<Name>,
    pub fields: Vec<Param>,
    /// `sarar Durum(h: H)`: `dene`/`fırlat` H hatasını bu duruma sarar (öneri 001, 4.6).
    pub wraps: bool,
}

#[derive(Clone, Debug)]
pub struct EnumDecl {
    pub name: Name,
    /// `çeşit Ad genişler`: modül dışında `eşle` `yoksa` ister (öneri 015).
    pub grows: Option<Span>,
    pub type_params: Vec<Name>,
    /// Tip parametrelerinin kısıtları, aynı sırayla (`T: Sıralanabilir ve Konuşan`; öneri 014).
    pub bounds: Vec<Vec<Name>>,
    pub interfaces: Vec<Name>,
    pub variants: Vec<Variant>,
    pub methods: Vec<FnDecl>,
    pub span: Span,
    pub public: bool,
}

#[derive(Clone, Debug)]
pub struct InterfaceMethod {
    pub name: Name,
    pub params: Vec<Param>,
    /// `değiştir öz`: uygulayan yöntemler de alıcıyı değiştirir.
    pub self_inout: bool,
    pub ret: Option<TypeExpr>,
    pub span: Span,
    /// Yazılmışsa gereksizdir: arayüz yöntemleri arayüzle birlikte açıktır (U008).
    pub public: bool,
}

#[derive(Clone, Debug)]
pub struct InterfaceDecl {
    pub name: Name,
    pub methods: Vec<InterfaceMethod>,
    pub span: Span,
    pub public: bool,
}

#[derive(Clone, Debug)]
pub enum Pattern {
    /// Tam sayı, ondalık, metin, mantık sabiti.
    Lit(Expr),
    /// `1..5`, `1..=5`
    Range(Expr, Expr, bool),
    /// `Daire(r)` ya da `Şekil.Daire(r)`; bağlanan adlar (`_` yok sayar). `qual`: `Şekil.` ön eki;
    /// başka modülde `json.Değer.Sayı(x)` için `qual` metni "json.Değer" (noktalı yol).
    /// Genel `Hata` üzerinde `Tip(h)` tip kalıbıdır, `Tip.Durum(..)` asıl hatanın durumuna bakar.
    Variant { qual: Option<Name>, name: Name, bindings: Vec<Name>, span: Span },
}

#[derive(Clone, Debug)]
pub struct MatchArm {
    pub patterns: Vec<Pattern>,
    pub body: Block,
    pub span: Span,
}

pub type Block = Vec<Stmt>;

#[derive(Clone, Debug)]
pub enum Stmt {
    /// `public`: `açık sabit` (öneri 002).
    Let {
        name: Name,
        constant: bool,
        /// `değiştir m = h[k]`: `m` bir yerin adıdır, yazmak o yere yazar (öneri 005, S-8).
        inout: bool,
        ty: Option<TypeExpr>,
        init: Expr,
        span: Span,
        public: bool,
    },
    Assign {
        target: Expr,
        op: Option<BinOp>,
        value: Expr,
        span: Span,
    },
    Expr(Expr),
    If {
        branches: Vec<(Expr, Block)>,
        otherwise: Option<Block>,
        span: Span,
    },
    While {
        cond: Expr,
        body: Block,
        span: Span,
    },
    Loop {
        body: Block,
        span: Span,
    },
    For {
        index: Option<Name>,
        var: Name,
        /// `her değiştir x d içinde`: `x` öğenin kendisidir, yazmak kaba yazar (öneri 005, S-3).
        inout: bool,
        iter: Expr,
        body: Block,
        span: Span,
    },
    Break(Span),
    Continue(Span),
    Return(Option<Expr>, Span),
    Fn(FnDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
    Interface(InterfaceDecl),
    Match {
        subject: Expr,
        arms: Vec<MatchArm>,
        default: Option<Block>,
        span: Span,
    },
    Try {
        body: Block,
        var: Option<Name>,
        handler: Block,
        span: Span,
    },
    Throw(Expr, Span),
    /// Sözleşme satırı (öneri 008): `ister koşul`, `sağlar koşul`. `text` koşulun kaynaktaki yazımıdır (`sozlesme::fill`).
    Contract {
        ensures: bool,
        cond: Expr,
        text: String,
        span: Span,
    },
    /// `ExprKind::Choice` kolunun değeri; yalnız çözümleyici kurar.
    Give(Expr),
    /// `kullan standart/json`, `kullan "moduller/para" olarak p` (öneri 002).
    Import {
        path: ImportPath,
        path_span: Span,
        alias: Option<Name>,
        span: Span,
    },
}

/// `kullan` yolu (öneri 002, 4.2).
#[derive(Clone, Debug)]
pub enum ImportPath {
    /// Paket adıyla başlayan yalın yol: `standart/json` → ["standart", "json"].
    Package(Vec<Name>),
    /// Bu projenin dosyası, kökten yol: `"moduller/para"`.
    File(String),
}

impl ImportPath {
    /// Kullanıcıya gösterilen yazım: `standart/json` ya da `"moduller/para"`.
    pub fn display(&self) -> String {
        match self {
            ImportPath::Package(parts) => parts.iter().map(|n| n.text.as_str()).collect::<Vec<_>>().join("/"),
            ImportPath::File(p) => format!("\"{p}\""),
        }
    }
}

impl Stmt {
    pub fn span(&self) -> Span {
        match self {
            Stmt::Let { span, .. }
            | Stmt::Assign { span, .. }
            | Stmt::If { span, .. }
            | Stmt::While { span, .. }
            | Stmt::Loop { span, .. }
            | Stmt::For { span, .. }
            | Stmt::Match { span, .. }
            | Stmt::Try { span, .. }
            | Stmt::Contract { span, .. }
            | Stmt::Import { span, .. } => *span,
            Stmt::Expr(e) | Stmt::Give(e) => e.span,
            Stmt::Break(s) | Stmt::Continue(s) | Stmt::Return(_, s) | Stmt::Throw(_, s) => *s,
            Stmt::Fn(f) => f.span,
            Stmt::Struct(s) => s.span,
            Stmt::Enum(e) => e.span,
            Stmt::Interface(i) => i.span,
        }
    }
}
