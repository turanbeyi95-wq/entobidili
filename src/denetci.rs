//! Tip denetçisi: AST'yi denetler, adları çözer, tipleri çıkarır ve tipli IR üretir.
//!
//! Sıra: (1) tip adları, (2) alanlar/imzalar, (3) arayüz uyumu, (4) ana gövde
//! (en dış düzey değişkenler küresel olur), (5) fonksiyon gövdeleri.
//! Fonksiyon gövdeleri en sonda denetlendiği için bir fonksiyon, dosyada
//! kendisinden sonra tanımlanan küresel değişkenleri ve fonksiyonları kullanabilir.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;

use crate::agac::*;
use crate::dilim::{SLICE, is_slice};
use crate::erisim::{Root, foreign_accesses, last_use, overlaps, place_path};
use crate::hata::{Diagnostic, Span, closest};
use crate::kisit::Need;
use crate::kutuphane::imzalar::{self, Native};
use crate::sozcuk::KEYWORDS;
use crate::tip::*;
use crate::yerlesim::LayFn;
use crate::yok_bilgisi::{Exits, Facts, Key, Levels, Why, root_name};

#[derive(Clone, Debug)]
pub(crate) enum Item {
    Global(GlobalId),
    Func(FuncId),
    Struct(StructId),
    Enum(EnumId),
    Iface(IfaceId),
    Variant(EnumId, u32),
    /// Genel şablonlar (sıra `generics` içinde)
    GenericFn(u32),
    GenericStruct(u32),
    GenericEnum(u32),
    /// Genel çeşidin niteliksiz durumu: (şablon, durum)
    GenericVariant(u32, u32),
}

/// Modül sırası (öneri 002). 0 her zaman giriş modülüdür.
pub type ModuleId = u32;
/// Giriş modülü (`standart/giriş`): adları her dosyada en düşük öncelikle görünür.
pub const PRELUDE: ModuleId = 0;

/// Bir `kullan` satırının bağladığı modül.
#[derive(Clone, Debug)]
struct ImportRef {
    module: ModuleId,
    /// `kullan` satırının tamamı (kullanılmazsa silme düzeltmesi için).
    stmt_span: Span,
    used: bool,
}

/// Bir dosyanın ad alanı (öneri 002, 4.1).
#[derive(Clone, Debug, Default)]
pub struct ModuleInfo {
    /// Tanılarda görünen kimlik: `standart/json`, `moduller/para`, ana dosyanın adı.
    pub name: String,
    /// Varsayılan erişim adı (yolun son parçası); tanılarda `json.Değer` yazmak için.
    pub short: String,
    items: HashMap<String, Item>,
    /// En dış düzeyde `açık` yazılmış adlar.
    public: HashSet<String>,
    /// Erişim adı → modül (`kullan` satırları).
    imports: HashMap<String, ImportRef>,
    /// En dış düzeyde en az bir `açık` bildirim var: kütüphane (öneri 002, 4.5). Yoksa eski düzen
    /// ya da program: geçiş döneminde bütün adları başka dosyalardan görünür (bölüm 5).
    pub library: bool,
    /// Modülün (ilk) kaynağı: başka modülden gelen kod denetlenirken şu anki kaynak buna çevrilir.
    pub source: Option<u32>,
}

#[derive(Clone, Debug)]
pub(crate) enum GKind {
    Fn(FnDecl),
    Struct(StructDecl),
    Enum(EnumDecl),
}

/// Genel şablon: her farklı tip argümanı listesi için ayrı örnek üretilir
/// (tek biçimlileştirme; çalışma anı maliyeti yok).
#[derive(Clone, Debug)]
pub(crate) struct Generic {
    pub(crate) kind: GKind,
    pub(crate) source: u32,
    /// Çözülmüş kısıtlar, parametre sırasıyla (öneri 014).
    pub(crate) needs: Vec<Vec<crate::kisit::Need>>,
    instances: Vec<(Vec<Ty>, u32)>,
}

impl Generic {
    pub(crate) fn span(&self) -> Span {
        match &self.kind {
            GKind::Fn(d) => d.span,
            GKind::Struct(d) => d.span,
            GKind::Enum(d) => d.span,
        }
    }
    pub(crate) fn type_params(&self) -> &[Name] {
        match &self.kind {
            GKind::Fn(d) => &d.type_params,
            GKind::Struct(d) => &d.type_params,
            GKind::Enum(d) => &d.type_params,
        }
    }
    pub(crate) fn name(&self) -> &str {
        match &self.kind {
            GKind::Fn(d) => &d.name.text,
            GKind::Struct(d) => &d.name.text,
            GKind::Enum(d) => &d.name.text,
        }
    }
    fn public(&self) -> bool {
        match &self.kind {
            GKind::Fn(d) => d.public,
            GKind::Struct(d) => d.public,
            GKind::Enum(d) => d.public,
        }
    }
}

/// Sabit ifadesi tek bir skaler hazır değer mi (kütüphane sabiti, öneri 002 4.5)?
fn is_scalar_literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Char(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) => true,
        ExprKind::Unary(UnOp::Neg, x) => matches!(x.kind, ExprKind::Int(_) | ExprKind::Float(_)),
        ExprKind::Paren(x) => is_scalar_literal(x),
        _ => false,
    }
}

/// İfadede geçen yalın adlar (T095 için). İsimsiz fonksiyon gövdelerine girilmez.
fn idents_in_expr(e: &Expr, out: &mut Vec<(String, Span)>) {
    match &e.kind {
        ExprKind::Ident(n) => out.push((n.clone(), e.span)),
        ExprKind::Interp(parts) => {
            for p in parts {
                if let InterpPart::Expr(x) = p {
                    idents_in_expr(x, out);
                }
            }
        }
        ExprKind::Array(xs) => xs.iter().for_each(|x| idents_in_expr(x, out)),
        ExprKind::Fill(a, b) => {
            idents_in_expr(a, out);
            idents_in_expr(b, out);
        }
        ExprKind::Map(kv) => kv.iter().for_each(|(k, v)| {
            idents_in_expr(k, out);
            idents_in_expr(v, out);
        }),
        ExprKind::Unary(_, x)
        | ExprKind::Paren(x)
        | ExprKind::TypeArgs(x, _)
        | ExprKind::Quantity(x, _)
        | ExprKind::Try(x)
        | ExprKind::Move(x)
        | ExprKind::Field(x, _)
        | ExprKind::Unsafe(_, x) => idents_in_expr(x, out),
        ExprKind::Memory(_, args) | ExprKind::Device(_, args) => args.iter().for_each(|a| idents_in_expr(&a.value, out)),
        ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) | ExprKind::Range(a, b, _) => {
            idents_in_expr(a, out);
            idents_in_expr(b, out);
        }
        ExprKind::Call(f, args) => {
            idents_in_expr(f, out);
            args.iter().for_each(|a| idents_in_expr(&a.value, out));
        }
        ExprKind::OptChain(x, _, args) => {
            idents_in_expr(x, out);
            if let Some(args) = args {
                args.iter().for_each(|a| idents_in_expr(&a.value, out));
            }
        }
        ExprKind::Catch(c) => idents_in_expr(&c.subject, out),
        ExprKind::Choice(s) => {
            let give = |b: &Block, out: &mut Vec<(String, Span)>| {
                if let [Stmt::Give(x)] = &b[..] {
                    idents_in_expr(x, out)
                }
            };
            match &**s {
                Stmt::If { branches, otherwise, .. } => {
                    for (c, b) in branches {
                        idents_in_expr(c, out);
                        give(b, out);
                    }
                    otherwise.iter().for_each(|b| give(b, out));
                }
                Stmt::Match { subject, arms, default, .. } => {
                    idents_in_expr(subject, out);
                    for a in arms {
                        let mut names = Vec::new();
                        give(&a.body, &mut names);
                        // Kalıptan bağlanan ad modülün adı değildir.
                        let bound = |n: &str| {
                            a.patterns
                                .iter()
                                .any(|p| matches!(p, Pattern::Variant { bindings, .. } if bindings.iter().any(|b| b.text == n)))
                        };
                        out.extend(names.into_iter().filter(|(n, _)| !bound(n)));
                    }
                    default.iter().for_each(|b| give(b, out));
                }
                _ => {}
            }
        }
        _ => {}
    }
}

#[derive(Clone, Debug)]
pub struct FnSig {
    pub name: String,
    pub param_names: Vec<String>,
    pub params: Vec<Ty>,
    pub ret: Ty,
    /// Parametre varsayılanları (params ile aynı sıra). Her çağrıda, çağıranın yerel
    /// adlarını görmeyen temiz bir bağlamda denetlenir ve yeniden hesaplanır.
    pub defaults: Vec<Option<Expr>>,
    /// `fırlatır H`: hata tipi. Varsa `ret` = `Sonuç<T, H>` (çağıranın gördüğü değer).
    pub throws: Option<Ty>,
    /// İki kanallı dönüş (değer + hata bayrağı): yalnız doğrudan çağrılan hatalı fonksiyonlar.
    /// İsimsiz fonksiyonlar ve fonksiyon değeri uyarlayıcıları `Sonuç` nesnesi döndürür.
    pub two_channel: bool,
    /// Tanımlandığı modül ve `açık` mı (öneri 002).
    pub module: ModuleId,
    pub public: bool,
    /// Parametre `değiştir` mi (params ile aynı sıra; yöntemde 0 = `öz`; öneri 005, 4.3).
    pub inout: Vec<bool>,
    /// `güvensiz fonksiyon`: çağrısı iddia ister (öneri 009, §7.2).
    pub unsafe_: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct LocalVar {
    pub(crate) id: LocalId,
    pub(crate) ty: Ty,
    constant: bool,
    /// Dış fonksiyondan yakalanmış (kapanışta değiştirilemez).
    pub(crate) captured: bool,
    /// Ödünç bağlama (`her değiştir x`, `değiştir m = yer`): ad bir yerin adıdır; her kullanımda o yer
    /// açılır. İkinci öğe `FnCtx::borrows` sırası.
    alias: Option<(Rc<E>, usize)>,
    /// `Sonuç` tutan değişkenin tanım yeri; okununca `results`ta işaretlenir (öneri 001, 4.4 d).
    result_at: Option<ResultAt>,
    /// Görev tutamacı (`başlat`) ise sonucunun tipi, tanımlandığı döngü derinliği ve yeri (öneri 007).
    task: Option<(Ty, u32, Span)>,
    /// Tanımdaki adın yeri; derleyicinin kendi adlarında boş.
    at: Span,
}

/// `Sonuç` tutan bir değişkenin tanımı: (kaynak, adın başlangıcı). Genel gövde ve isimsiz fonksiyon birden
/// çok kez denetlenebilir; aynı tanımın bir denetimde okunması yeter.
type ResultAt = (u32, u32);

/// Salt okunur yerel türü (öneri 005, 4.3–4.5). Değer kipinde içi de değiştirilemez.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ro {
    Param,
    /// İsimsiz fonksiyonun parametresi: `değiştir` alamaz, düzeltme yerel kopya önerir.
    LambdaParam,
    /// `indirge` geri çağrısının biriktiricisi: `değiştir` önerilir (S-9).
    AccParam,
    SelfParam,
    Const,
    Loop,
    Bind,
    /// Kapanışın yakaladığı dış değişken: kapanış kopyasını görür, içine yazmak her çağrıda kaybolur (4.7).
    Capture,
}

/// `require_mutable` için erişim biçimi.
enum Mut {
    Write,
    Inout,
    /// `değiştir öz` yöntemin alıcısı (yöntem adı).
    Receiver(String),
}

/// Açık bir ödünç: süresince ödünç verilen yere yalnız ödünç adıyla erişilir (4.4).
#[derive(Clone)]
struct Borrow {
    name: String,
    path: (Root, Vec<u32>),
    /// Ödünç adının açıldığı ifadelerin konumları (dışlayıcılık denetiminde serbest).
    uses: HashSet<(u32, u32)>,
    /// Yer başka bir ödünç adıyla yazıldıysa (`değiştir n = m.alan`) o ödünçler: n'nin kullanımı onların da kullanımıdır.
    parents: Vec<usize>,
    /// Ada bütün olarak yazılan değerlerin konumları.
    writes: HashSet<(u32, u32)>,
    /// `değiştir m = yer` için: (kapsam derinliği, bloğun çıktısında başladığı sıra). Döngüde `None`.
    scope: Option<(usize, usize)>,
}

#[derive(Clone)]
pub(crate) struct FnCtx {
    pub(crate) scopes: Vec<HashMap<String, LocalVar>>,
    /// `yok` olmadığı bilinen yerler, `scopes` ile aynı derinlikte (`yok_bilgisi.rs`, öneri 039).
    pub(crate) known: Levels,
    /// Kapanışın yakaladığı kopyalar için aynısı; kopya değişmez.
    pub(crate) capture_known: Facts,
    /// Denetlenen `yer == yok` karşılaştırmaları: konum → yer.
    pub(crate) nil_tests: HashMap<(u32, u32), Key>,
    pub(crate) exits: Vec<Exits>,
    /// Kopyasız değer kullanıldı: kapanışı görünmeyen bir yerde koşar (`Checker::ran`).
    pub(crate) closes: bool,
    /// Tek bir değerin hesaplandığı yer (varsayılan değer, sözleşme): buradan fonksiyondan çıkılamaz.
    pub(crate) value_of: Option<&'static str>,
    /// Unutulan yerler ve nerede unutuldukları; yalnız hata iletisi için.
    pub(crate) lost: HashMap<Key, (Span, &'static str)>,
    /// Salt okunur yereller: kimlik → (tür, ad, ad konumu).
    ro: HashMap<LocalId, (Ro, String, Span)>,
    borrows: Vec<Borrow>,
    /// `sağlar` satırları (öneri 008).
    pub(crate) promises: crate::sozlesme::Promises,
    next_local: u32,
    ret: Ty,
    pub(crate) loops: u32,
    is_main: bool,
    /// Kapanış (isimsiz fonksiyon) mı? Yalnız kapanışlar dış yerelleri yakalar.
    is_lambda: bool,
    /// Yakalanan değerler, dış bağlamın ifadeleri olarak.
    capture_exprs: Vec<E>,
    capture_locals: Vec<LocalId>,
    capture_names: HashMap<String, LocalVar>,
    /// `global_lits`in yerel karşılığı.
    lits: HashMap<LocalId, i64>,
    /// `global_searches`ün yerel karşılığı.
    pub(crate) searches: HashSet<LocalId>,
    /// Hata döndürebilen fonksiyonda (başarı tipi, hata tipi); `ret` o zaman `Sonuç<T, H>`.
    throws: Option<(Ty, Ty)>,
    /// Çok kollu `yakala`nın kolları denetleniyor (T046 önerisi: kolda `eşle` yazılamaz).
    catch_arms: bool,
    /// İçinde olunan değer veren `eğer`/`eşle`lerin sonuç yereli ve beklenen tipi (öneri 017).
    gives: Vec<(LocalId, Option<Ty>)>,
    /// `değiştir` biriktiricili isimsiz fonksiyon: değersiz `döndür` biriktiriciyi döndürür.
    acc_ret: Option<LocalId>,
    /// Kısa fonksiyonun ifadesi (öneri 024): içindeki `döndür` yasaktır, dönüş tipi ondan çıkmaz.
    short: Option<Span>,
    /// Dilim parametresi → gizli başlangıç ve uzunluk.
    slices: HashMap<LocalId, (LocalId, LocalId)>,
    /// Yerellerin adları (`sahiplik.rs` tanıları).
    names: HashMap<LocalId, String>,
}

impl FnCtx {
    /// Değişken bundan sonra tipi belli olmayan (yan hata vermeyen) değer sayılır.
    pub(crate) fn forget_type(&mut self, id: LocalId) {
        self.scopes.iter_mut().flat_map(|s| s.values_mut()).filter(|v| v.id == id).for_each(|v| v.ty = Ty::Unknown);
    }

    fn new(ret: Ty, is_main: bool, is_lambda: bool) -> FnCtx {
        FnCtx {
            scopes: vec![HashMap::new()],
            known: vec![Facts::new()],
            capture_known: Facts::new(),
            nil_tests: HashMap::new(),
            closes: false,
            value_of: None,
            lost: HashMap::new(),
            exits: Vec::new(),
            ro: HashMap::new(),
            borrows: Vec::new(),
            promises: Default::default(),
            next_local: 0,
            searches: HashSet::new(),
            ret,
            loops: 0,
            is_main,
            is_lambda,
            capture_exprs: Vec::new(),
            capture_locals: Vec::new(),
            capture_names: HashMap::new(),
            lits: HashMap::new(),
            throws: None,
            catch_arms: false,
            gives: Vec::new(),
            acc_ret: None,
            short: None,
            slices: HashMap::new(),
            names: HashMap::new(),
        }
    }
}

/// D3: eşlenen değeri açan `dene`/`yakala` silinebilir mi (`result_opener`)?
#[derive(Clone, Copy)]
enum Unopen {
    /// Silinir (aralık): eşle Sonuç'u eşler, kollar tutar ve kapsayıcıdır. Makine düzeltmesi.
    Delete(Span),
    /// Kollar Tamam/Hatalı ama bu durum yok, `yoksa` da yok: silmek T040 verirdi; tek `Tamam` kolunda kullanıcı
    /// büyük olasılıkla hatayı iletmek istiyordu. Düzeltme yok; öneri eksik kolu da söyler.
    Missing(&'static str),
    /// Silinemez: `dene f().g()` zinciri açar ya da kollar karışık.
    Keep,
}

#[derive(Clone)]
pub(crate) struct Pending {
    fid: FuncId,
    decl: FnDecl,
    self_ty: Option<Ty>,
    /// Genel örnekte tip parametresi bağlamaları.
    pub(crate) env: Vec<(String, Ty)>,
    source: u32,
    /// Genel örnekse şablonu.
    pub(crate) generic: Option<u32>,
    /// Genel örnekse "f<tam>" gibi etiket (hata notu için).
    pub(crate) label: Option<String>,
}

#[derive(Clone)]
pub struct Checker {
    pub errors: Vec<Diagnostic>,
    /// Çağrılan ad: bilinmiyorsa değişken değil fonksiyon önerilir.
    called: Span,
    pub warnings: Vec<Diagnostic>,
    /// Kopyasız değer tutan yerel adların yeri (öneri 031): okunmasa da bloğun sonunda kapanır.
    pub owner_lets: HashSet<u32>,
    /// Denetlenen dosyanın en dış düzeydeki kopyasız değişkenleri: fonksiyondan görünmezler, iletisi bunu söyler.
    pub(crate) outer_uniques: HashSet<String>,
    /// Sayı beklendiği henüz görülmemiş `'a'`lar: (kaynak, konum) → harf (harf_sayisi.rs).
    pub(crate) chars: BTreeMap<(u32, u32, u32), char>,
    pub structs: Vec<StructInfo>,
    pub enums: Vec<EnumInfo>,
    pub ifaces: Vec<IfaceInfo>,
    pub globals: Vec<GlobalInfo>,
    /// Tipi yazılmamış, değeri derlemede belli tam sayı sabitleri (öneri 009, 4.2): yazılı sayı gibi her genişliğe uyar.
    pub(crate) global_lits: HashMap<GlobalId, i64>,
    /// İlk değeri `bul` sonucu olan küreseller (arama.rs).
    pub(crate) global_searches: HashSet<GlobalId>,
    /// En dış düzeydeki `sabit`lerin yazıldığı ifadeler (`değişken`de `None`): tiplerdeki boy (`dizi<bayt, N>`) küreseller denetlenmeden çözülür.
    pub(crate) const_asts: HashMap<(ModuleId, String), Option<Expr>>,
    pub funcs: Vec<Option<IrFunc>>,
    pub sigs: Vec<FnSig>,
    /// `indirge`'nin `değiştir` biriktiricili geri çağrıları (öneri 005 S-9): ilk parametre sahiplidir ve
    /// dönüşte taşınır (yerleşik biriktiricinin eski değerini bir daha okumaz).
    pub acc_lambdas: HashSet<FuncId>,
    /// `başlat` yerleri (öneri 007).
    pub task_starts: Vec<crate::gorev_denetimi::TaskStart>,
    /// Sözleşmeli fonksiyonlar (öneri 008); `test_mode`: `sağlar` da denetlenir (`entobi sına`).
    pub contracts: Vec<crate::sozlesme::Contract>,
    pub test_mode: bool,
    /// Denetlenen modülün sözleşmeleri denenecek (`entobi sına`nın verilen dosyası).
    pub trying: bool,
    /// Sıradaki isimsiz fonksiyon `indirge`'nin geri çağrısı: ilk parametresi `değiştir` olabilir.
    acc_lambda_ok: bool,
    /// Sıradaki ifade bir dilim adı olabilir (indis, yöntem, döngü ya da `dilim<T>` argümanı); her ifade girişinde söner.
    pub(crate) slice_ok: bool,
    /// `taşı` parametreleri: (fonksiyon, sıra).
    pub(crate) moved: HashSet<(FuncId, u32)>,
    /// Kopyasız yapı → kapatan işlev (`sahiplik.rs` üretir).
    pub(crate) closers: HashMap<StructId, FuncId>,
    /// Gövdelerin yerel adları; `sahiplik::check` tüketir.
    pub(crate) local_names: HashMap<FuncId, HashMap<LocalId, String>>,
    /// Çözülen tip bir parametrenin tipi.
    pub(crate) param_ty: bool,
    /// Süren `güvensiz` (öneri 009, §7.2).
    pub(crate) claim: Option<crate::guvensiz::Claim>,
    /// Program ham bellek kullanıyor: sanal makinede çalışmaz.
    pub raw_memory: bool,
    /// Denetlenen dosyanın metni (soru.rs).
    pub unit: Option<crate::soru::Unit>,
    /// Dizin yazımının tabanı (yeri) ve öğelerinin büyük uçlu olup olmadığı (aygit.rs `index_base`).
    pub(crate) device_base: Option<Span>,
    pub(crate) device_big: bool,
    /// Blok süren küresel ödünçler (`her değiştir`, `değiştir m = yer`): (kaynak, çağrı konumu) → ödünç yerler.
    /// Üretici bu çağrıları çalışma anı dışlayıcılık işaretiyle sarar (öneri 005, 4.4).
    pub block_loans: HashMap<(u32, u32, u32), Vec<crate::erisim::GPath>>,
    /// Modüller (öneri 002); her birinin kendi ad tablosu var. 0 = giriş modülü.
    pub modules: Vec<ModuleInfo>,
    /// Kaynak (dosya ya da kabuk girdisi) → modül. Şu anki modül şu anki kaynaktan bulunur;
    /// başka modülün kodu (genel örnek, varsayılan değer) denetlenirken kaynak da o modülünkidir.
    src_module: HashMap<u32, ModuleId>,
    pub(crate) ctx: Vec<FnCtx>,
    pub(crate) source: u32,
    /// Dil sunucusu için tutulan notlar (notlar.rs); olağan derlemede boş.
    pub notes: Option<Box<crate::notlar::Notes>>,
    /// Etkileşimli kabukta: son ifadenin değerini yazdır, yeniden tanıma izin ver.
    pub repl: bool,
    /// Fonksiyon gövdelerinde geçen adlar: en dış düzeyde bu adlarla tanımlanan
    /// değişkenler küresel olur, diğerleri ana programın yazmaçlarında kalır.
    fn_names: HashSet<String>,
    /// Fonksiyonların yazabildiği en dış düzey adlar.
    fn_writes: HashSet<String>,
    /// Fonksiyonların yazmadığı küreseller.
    pub(crate) steady: HashSet<GlobalId>,
    /// Denetlenen dosya `kullan` ile yüklenen bir modül mü? Öyleyse en dış düzey
    /// değişkenlerin hepsi küreseldir: başka dosyalar onları okuyabilir.
    module: bool,
    pub(crate) generics: Vec<Generic>,
    /// Kısıt denetimi (kisit.rs): kısıtlar çözüldü mü, sonraya kalan örnekler, kısıta uymayan örnekler.
    pub(crate) bounds_ready: bool,
    pub(crate) late_bounds: Vec<crate::kisit::Late>,
    pub(crate) bad_instances: Vec<(u32, Vec<Ty>)>,
    /// Tanımda denetimde bulunan eksik kısıtlar ve yazılmış sayılanlar.
    pub(crate) lacks: Vec<crate::kisit::Lack>,
    pub(crate) added_bounds: Vec<(u32, usize, crate::kisit::Need)>,
    /// Tanımı hatalı şablonlar: örneklerinin hataları gösterilmez.
    pub(crate) broken: HashSet<u32>,
    /// Örnek yapı/çeşit → (şablon, tip argümanları); (çeşit mi, sıra) anahtarlı.
    pub(crate) instance_of: HashMap<(bool, u32), (u32, Vec<Ty>)>,
    /// Etkin tip parametresi bağlamaları (genel gövde denetlenirken).
    pub(crate) type_env: Vec<(String, Ty)>,
    /// `uygula Kaydedilebilir` yazılmış yapılar ve çeşitler: (çeşit mi, sıra) (kayit.rs).
    pub(crate) saved: HashSet<(bool, u32)>,
    /// `olarak "…"`: (çeşit mi, tip, durum, alan) → verideki ad (öneri 022).
    pub(crate) outer: HashMap<(bool, u32, String, String), String>,
    /// Derleyicinin yazdığı kayıt gövdesi denetleniyor (kayit.rs): gizli alanlar görünür, `T(…)` değer kurar.
    pub(crate) synth: bool,
    /// Denetlenecek fonksiyon gövdeleri (genel örnekler sonradan eklenir).
    pub(crate) queue: VecDeque<Pending>,
    /// Şu an açılmakta olan parametre varsayılanları: (fonksiyon, sıra, ifade konumu).
    /// Aynı varsayılan yeniden açılmak istenirse döngü vardır (`f(a = f())`).
    default_stack: Vec<(String, usize, Span)>,
    /// Alan varsayılanları henüz denetlenmemiş yapılar. İlk oluşturmada (o ana dek
    /// bildirilmiş küreselleri görerek) ya da dosya sonunda denetlenir.
    pending_defaults: HashMap<StructId, StructDecl>,
    /// Şu an alan varsayılanları denetlenen yapılar (döngü tespiti).
    defaults_checking: HashSet<StructId>,
    /// Durum adı → onu taşıyan (çeşit, sıra) listesi. Birden çoksa yalın ad beklenen tipe göre çözülür.
    variant_names: HashMap<String, Vec<(EnumId, u32)>>,
    /// Hatalı fonksiyon → değer olarak kullanım uyarlayıcısı.
    adapters: HashMap<FuncId, FuncId>,
    /// Yerleşimli tiplerin üretilen işlevleri: iş, tip, büyük uçlu mu (yerlesim.rs).
    pub(crate) layout_fns: HashMap<(LayFn, Ty, bool), FuncId>,
    /// Tipli hata → genel Hata çevirici fonksiyonlar (tip kimliği + neden zinciri korunur).
    pub hata_wrappers: HashMap<Ty, FuncId>,
    /// Yerleşiklerin hata tipleri: ad → çeşit kimliği (VM tipli hatayı bununla kurar).
    pub native_errors: HashMap<&'static str, EnumId>,
    /// Tipler birleştiriliyor (karışık aritmetik, karşılaştırma, çıkarılan öğe tipi): genişleme B3
    /// uyarısı vermez; uyarı yalnız ondalık beklenen yere giren bölmede (`coerce_unify`).
    unifying: bool,
    /// `Sonuç` tutan değişken tanımları: ad, yer, okundu mu.
    results: HashMap<ResultAt, (String, Span, bool)>,
    /// `Sonuç` tutan küreseller.
    result_globals: HashMap<GlobalId, ResultAt>,
    /// B3 uyarısı verilmiş yerler (kaynak, başlangıç, bitiş): varsayılan değer ve genel gövde birden çok kez,
    /// başka birimlerden de denetlenir; aynı yer bütün oturumda bir kez uyarılır.
    int_div_warned: HashSet<(u32, u32, u32)>,
}

impl TypeNames for Checker {
    fn struct_name(&self, id: StructId) -> &str {
        &self.structs[id as usize].name
    }
    fn enum_name(&self, id: EnumId) -> &str {
        &self.enums[id as usize].name
    }
    fn iface_name(&self, id: IfaceId) -> &str {
        &self.ifaces[id as usize].name
    }
    fn type_prefix(&self, t: &Ty) -> Option<String> {
        let m = match t {
            Ty::Struct(id) | Ty::Bits(id, _) => self.structs[*id as usize].module,
            Ty::Enum(id) => self.enums[*id as usize].module,
            Ty::Iface(id) => self.ifaces[*id as usize].module,
            _ => return None,
        };
        let cur = self.cur();
        if m == cur || m == PRELUDE || self.modules.is_empty() {
            return None;
        }
        // Bu dosyadaki erişim adı (`olarak` dahil), yoksa modülün varsayılan adı.
        let alias = self.modules[cur as usize].imports.iter().filter(|(_, r)| r.module == m).map(|(a, _)| a.clone()).min();
        Some(format!("{}.", alias.unwrap_or_else(|| self.modules[m as usize].short.clone())))
    }
}

pub(crate) const BUILTIN_TYPES: &[&str] = &[
    "tam", "tam8", "tam16", "tam32", "bayt", "doğal16", "doğal32", "doğal64", "ondalık", "para", "mantık", "metin", "yok", "dizi",
    "harita", "Hata",
];

impl Checker {
    pub fn new() -> Checker {
        let mut c = Checker {
            errors: Vec::new(),
            called: Span::default(),
            warnings: Vec::new(),
            owner_lets: HashSet::new(),
            outer_uniques: HashSet::new(),
            chars: BTreeMap::new(),
            structs: Vec::new(),
            enums: Vec::new(),
            ifaces: Vec::new(),
            globals: Vec::new(),
            global_lits: HashMap::new(),
            global_searches: HashSet::new(),
            const_asts: HashMap::new(),
            funcs: Vec::new(),
            sigs: Vec::new(),
            acc_lambdas: HashSet::new(),
            task_starts: Vec::new(),
            contracts: Vec::new(),
            trying: false,
            test_mode: false,
            acc_lambda_ok: false,
            slice_ok: false,
            moved: HashSet::new(),
            closers: HashMap::new(),
            local_names: HashMap::new(),
            param_ty: false,
            claim: None,
            raw_memory: false,
            device_base: None,
            unit: None,
            device_big: false,
            block_loans: HashMap::new(),
            modules: Vec::new(),
            src_module: HashMap::new(),
            ctx: Vec::new(),
            notes: None,
            source: 0,
            repl: false,
            fn_names: HashSet::new(),
            fn_writes: HashSet::new(),
            steady: HashSet::new(),
            module: false,
            generics: Vec::new(),
            bounds_ready: true,
            late_bounds: Vec::new(),
            bad_instances: Vec::new(),
            lacks: Vec::new(),
            added_bounds: Vec::new(),
            broken: HashSet::new(),
            instance_of: HashMap::new(),
            type_env: Vec::new(),
            saved: HashSet::new(),
            outer: HashMap::new(),
            synth: false,
            queue: VecDeque::new(),
            default_stack: Vec::new(),
            pending_defaults: HashMap::new(),
            defaults_checking: HashSet::new(),
            variant_names: HashMap::new(),
            adapters: HashMap::new(),
            layout_fns: HashMap::new(),
            hata_wrappers: HashMap::new(),
            native_errors: HashMap::new(),
            unifying: false,
            results: HashMap::new(),
            result_globals: HashMap::new(),
            int_div_warned: HashSet::new(),
        };
        // Yerleşik Hata yapısı: her zaman 0 numaralı yapı. Gizli alanlar (adı \0 ile başlar, kullanıcı
        // yazamaz): asıl tipli hata değeri (yoksa yok) ve neden zinciri (öneri 001, 4.5).
        c.structs.push(StructInfo {
            name: "Hata".into(),
            unique: false,
            fields: vec![
                ("mesaj".into(), Ty::Str),
                (HATA_ASIL.into(), Ty::Unknown),
                (HATA_NEDEN.into(), Ty::Optional(Rc::new(Ty::Struct(HATA_STRUCT)))),
            ],
            defaults: vec![None, Some(Self::mk(EK::Nil, Ty::Unknown, Span::default())), Some(Self::mk(EK::Nil, Ty::Nil, Span::default()))],
            methods: Vec::new(),
            ifaces: Vec::new(),
            span: Span::default(),
            module: PRELUDE,
            public: true,
            field_public: vec![true, false, false],
            bits: None,
            layout: None,
            param: None,
        });
        // Giriş modülü her zaman 0 numaralıdır; `Hata` onun adıdır.
        c.add_module("standart/giriş", "giriş", false);
        c.modules[PRELUDE as usize].items.insert("Hata".into(), Item::Struct(HATA_STRUCT));
        c
    }

    pub fn tn(&self, t: &Ty) -> String {
        ty_name(t, self)
    }

    pub(crate) fn err(&mut self, d: Diagnostic) {
        self.errors.push(d);
    }

    /// Denetim başka bir kaynağa (başka modülün genel gövdesi, imzası, varsayılan değeri) geçip döndüğünde:
    /// o sırada çıkan, kaynağı henüz bağlanmamış tanılar o kaynağa bağlanır. Böylece tanı ve makine
    /// düzeltmesi kullanan dosyaya değil, konumların ait olduğu dosyaya çizilir. İç içe geçişte içteki önce
    /// bağlar; birimin kendi kaynağı da açıkça yazılır ki dıştaki geçiş onu sahiplenmesin
    /// (`check_program` sonunda yeniden `None` olur).
    pub(crate) fn bind_source(&mut self, nerr: usize, nwarn: usize, src: u32) {
        for d in self.errors.iter_mut().skip(nerr).chain(self.warnings.iter_mut().skip(nwarn)) {
            d.source.get_or_insert(src);
        }
    }

    pub(crate) fn ctx_depth(&self) -> usize {
        self.ctx.len()
    }

    pub(crate) fn is_type_param(&self, n: &str) -> bool {
        self.type_env.iter().any(|(k, _)| k == n)
    }

    pub(crate) fn cx(&mut self) -> &mut FnCtx {
        self.ctx.last_mut().expect("bağlam yok")
    }
    pub(crate) fn here(&self) -> &FnCtx {
        self.ctx.last().expect("bağlam yok")
    }

    // =====================================================================
    // Modüller (belgeler/oneriler/002-moduller.md)
    // =====================================================================

    /// Yeni bir modül açar (sürücü her derleme birimi için çağırır).
    pub fn add_module(&mut self, name: &str, short: &str, library: bool) -> ModuleId {
        let id = self.modules.len() as ModuleId;
        self.modules.push(ModuleInfo { name: name.into(), short: short.into(), library, ..Default::default() });
        id
    }

    /// `kullan` satırını kaydeder: erişim adı → modül.
    pub fn add_import(&mut self, mid: ModuleId, alias: &Name, target: ModuleId, stmt_span: Span) {
        self.mark(&alias.text, alias.span, crate::notlar::To::Module(target));
        let m = &mut self.modules[mid as usize];
        if let Some(old) = m.imports.get(&alias.text) {
            let d = if old.module == target {
                Diagnostic::error("A002", format!("'{}' modülü bu dosyada zaten kullanılıyor", alias.text), stmt_span)
                    .label("ikinci kullan")
                    .suggest("bu satırı silin")
                    .fix(stmt_span, "")
            } else {
                Diagnostic::error("A002", format!("'{}' erişim adı iki ayrı modüle verilmiş", alias.text), alias.span)
                    .label("ikinci kullan")
                    .suggest("birine 'olarak' ile başka bir ad verin: kullan ... olarak başkaAd")
            };
            self.errors.push(d);
            return;
        }
        m.imports.insert(alias.text.clone(), ImportRef { module: target, stmt_span, used: false });
    }

    /// Şu anki modül: şu anki kaynağın modülü.
    pub(crate) fn cur(&self) -> ModuleId {
        self.src_module.get(&self.source).copied().unwrap_or(PRELUDE)
    }

    pub(crate) fn module_of_source(&self, src: u32) -> ModuleId {
        self.src_module.get(&src).copied().unwrap_or(PRELUDE)
    }

    /// Şu anki modülün kendi ad tablosu.
    pub(crate) fn own_items(&self) -> &HashMap<String, Item> {
        &self.modules[self.cur() as usize].items
    }

    pub(crate) fn own_items_mut(&mut self) -> &mut HashMap<String, Item> {
        let c = self.cur() as usize;
        &mut self.modules[c].items
    }

    /// Giriş modülünün adı (hata modelinin `Sonuç`, `HataTürü`… gibi, kullanıcı gölgelese de).
    /// Modülün en dış düzeydeki fonksiyonu.
    pub fn public_fn(&self, module: ModuleId, name: &str) -> Option<FuncId> {
        match self.modules[module as usize].items.get(name) {
            Some(Item::Func(f)) => Some(*f),
            _ => None,
        }
    }

    fn prelude_item(&self, name: &str) -> Option<Item> {
        self.modules.get(PRELUDE as usize).and_then(|m| m.items.get(name)).cloned()
    }

    /// Niteliksiz ad: dosyanın kendi adları, sonra giriş modülü (öneri 002, 4.6). Uyarı vermez.
    fn find(&self, name: &str) -> Option<Item> {
        if let Some(it) = self.synth_item(name) {
            return Some(it);
        }
        if let Some(it) = self.own_items().get(name) {
            return Some(it.clone());
        }
        self.prelude_item(name)
    }

    /// Kullanım yerindeki niteliksiz ad: dosyanın kendi adları, sonra giriş modülü. Başka modülün adı
    /// modül adıyla yazılır (öneri 002, 4.3); bulunamazsa tanı `m.ad` önerir ve düzeltmesini verir.
    fn find_at(&mut self, name: &str, _sp: Span) -> Option<Item> {
        self.find(name)
    }

    /// Bu dosyada `m` modülünün erişim adı (`kullan … olarak a` dahil).
    fn alias_for(&self, m: ModuleId) -> Option<String> {
        self.modules[self.cur() as usize].imports.iter().filter(|(_, r)| r.module == m).map(|(a, _)| a.clone()).min()
    }

    /// İfade bir modülün erişim adı mı (`json` in `json.çözümle(m)`)? Yerel değişken öncelikli.
    fn module_alias(&mut self, e: &Expr) -> Option<ModuleId> {
        let ExprKind::Ident(n) = &e.kind else { return None };
        if self.lookup_local(n).is_some() {
            return None;
        }
        let c = self.cur() as usize;
        let r = self.modules[c].imports.get_mut(n)?;
        r.used = true;
        let m = r.module;
        self.mark(n, e.span, crate::notlar::To::Module(m));
        Some(m)
    }

    /// Nitelikli ad `m.ad`: `m` modülünün açık tanımı. Durum adları burada aranmaz (tipiyle yazılır).
    fn member(&mut self, m: ModuleId, name: &Name) -> Option<Item> {
        self.probe_module(m, name.span);
        let mi = &self.modules[m as usize];
        let mname = mi.name.clone();
        let short = self.alias_for(m).unwrap_or_else(|| mi.short.clone());
        match mi.items.get(&name.text).cloned() {
            Some(Item::Variant(eid, _)) => {
                let en = self.enums[eid as usize].name.clone();
                self.err(
                    Diagnostic::error("A001", format!("'{short}.{}' bir durum adı; durum tipiyle yazılır", name.text), name.span)
                        .suggest(format!("{short}.{en}.{}", name.text)),
                );
                None
            }
            Some(Item::GenericVariant(g, _)) => {
                let en = self.generics[g as usize].name().to_string();
                self.err(
                    Diagnostic::error("A001", format!("'{short}.{}' bir durum adı; durum tipiyle yazılır", name.text), name.span)
                        .suggest(format!("{short}.{en}.{}", name.text)),
                );
                None
            }
            Some(it) => {
                if mi.library && !mi.public.contains(&name.text) {
                    self.err(
                        Diagnostic::error("A006", format!("'{}' {mname} modülünde gizli", name.text), name.span)
                            .label("gizli ad")
                            .note(format!("gizli adlar yalnız tanımlandıkları dosyada ({mname}) kullanılabilir"))
                            .suggest(format!("dışa açmak için {mname} içinde tanımın başına 'açık' yazın")),
                    );
                    return None;
                }
                self.mark_item(m, &name.text, name.span, &it);
                Some(it)
            }
            None => {
                let names: Vec<String> = mi
                    .items
                    .iter()
                    .filter(|(k, v)| !matches!(v, Item::Variant(..) | Item::GenericVariant(..)) && (!mi.library || mi.public.contains(*k)))
                    .map(|(k, _)| k.clone())
                    .collect();
                let mut d = Diagnostic::error("A001", format!("{mname} modülünde '{}' adlı açık bir tanım yok", name.text), name.span);
                if let Some(c) = closest(&name.text, names.iter().map(|s| s.as_str())) {
                    d = d.suggest(format!("'{short}.{c}' mi demek istediniz?"));
                }
                self.err(d);
                None
            }
        }
    }

    /// Tip yolu: `Tip` (bu dosya ya da giriş) ya da `modül.Tip`. Yerel değişkenle gölgelenmişse yok.
    pub(crate) fn type_path_item(&mut self, e: &Expr) -> Option<Item> {
        match &e.kind {
            ExprKind::Ident(n) => {
                if self.lookup_local(n).is_some() {
                    return None;
                }
                let it = self.find(n).filter(|i| {
                    matches!(i, Item::Struct(_) | Item::Enum(_) | Item::Iface(_) | Item::GenericStruct(_) | Item::GenericEnum(_))
                })?;
                self.mark_name(n, e.span, &it);
                Some(it)
            }
            ExprKind::Field(obj, tname) => {
                let m = self.module_alias(obj)?;
                let mi = &self.modules[m as usize];
                // Sessiz yokla: değer adıysa (fonksiyon, sabit) tip yolu değildir, üstteki çağıran işler.
                match mi.items.get(&tname.text) {
                    Some(Item::Struct(_) | Item::Enum(_) | Item::Iface(_) | Item::GenericStruct(_) | Item::GenericEnum(_)) => {
                        self.member(m, tname)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Üye (alan, yöntem) başka bir kütüphane modülünde ve gizli mi?
    pub(crate) fn member_hidden(&self, owner: ModuleId, public: bool) -> bool {
        !public && !self.synth && owner != self.cur() && owner != PRELUDE && self.modules.get(owner as usize).is_some_and(|m| m.library)
    }

    /// Yöntem bu dosyadan çağrılabilir mi? Arayüzü karşılayan yöntem açık arayüzle birlikte açıktır.
    pub(crate) fn method_visible(&self, oty: &Ty, mname: &str, s: &FnSig) -> bool {
        if !self.member_hidden(s.module, s.public) {
            return true;
        }
        let ifaces = match oty {
            Ty::Struct(id) => self.structs[*id as usize].ifaces.clone(),
            Ty::Enum(id) => self.enums[*id as usize].ifaces.clone(),
            _ => Vec::new(),
        };
        ifaces.iter().any(|i| {
            let ii = &self.ifaces[*i as usize];
            (ii.public || ii.module == PRELUDE || ii.module == self.cur()) && ii.methods.iter().any(|(n, _)| n == mname)
        })
    }

    fn mark_alias_used(&mut self, a: &str) {
        let c = self.cur() as usize;
        if let Some(r) = self.modules[c].imports.get_mut(a) {
            r.used = true;
        }
    }

    /// Kalıptaki tip niteliği (`Tip.` ya da `modül.Tip.`) eşlenen çeşidi mi gösteriyor?
    fn pattern_qual_matches(&mut self, q: &Name, eid: EnumId) -> bool {
        let item = self.type_name_item(q);
        match item {
            Some(Item::Enum(id)) => id == eid,
            Some(Item::GenericEnum(g)) => self.instance_of.get(&(true, eid)).is_some_and(|(tg, _)| *tg == g),
            _ => false,
        }
    }

    /// Yalın `name`, konduğu yerin beklediği başka modül çeşidinin durumu mu (öneri 046)? Bu dosyanın fonksiyonu, yapısı ya da
    /// değişkeni öne geçer; aynı adlı durum geçmez: onu da beklenen tip seçer. Kendi ve giriş çeşitleri `pick_variant`te.
    fn expected_case(&self, name: &str, expect: Option<&Ty>) -> Option<Item> {
        let e = self.expected_foreign(expect)?;
        if !matches!(self.find(name), None | Some(Item::Variant(..) | Item::GenericVariant(..))) {
            return None;
        }
        let tag = self.enums[e as usize].variants.iter().position(|v| v.name == name)?;
        Some(Item::Variant(e, tag as u32))
    }

    /// Beklenen tip başka modülün çeşidiyse o çeşit (`çeşit?` de).
    fn expected_foreign(&self, expect: Option<&Ty>) -> Option<EnumId> {
        let mut t = expect?;
        while let Ty::Optional(x) = t {
            t = x;
        }
        let Ty::Enum(e) = t else { return None };
        let m = self.enums[*e as usize].module;
        (m != self.cur() && m != PRELUDE).then_some(*e)
    }

    /// Bulunamayan ad beklenen çeşidin bir durumuna benziyorsa onu önerir.
    fn unknown_case(&mut self, name: &str, expect: Option<&Ty>, sp: Span) -> bool {
        let Some(e) = self.expected_foreign(expect).filter(|_| name.starts_with(char::is_uppercase)) else { return false };
        let en = &self.enums[e as usize];
        let Some(c) = closest(name, en.variants.iter().map(|v| v.name.as_str())) else { return false };
        let d = Diagnostic::error("T043", format!("'{}' çeşidinde '{name}' durumu yok", self.tn(&Ty::Enum(e))), sp)
            .suggest(format!("'{c}' mi demek istediniz?"));
        self.err(d);
        true
    }

    /// Ad bu dosyada bir modülün erişim adı mı? (yerel değişken denetlenmeden)
    fn alias_target(&self, n: &str) -> Option<ModuleId> {
        self.modules[self.cur() as usize].imports.get(n).map(|r| r.module)
    }

    /// Noktalı ad metni (`zaman.Tarih`, kalıpta `json.Değer`): modül + ad. Erişim adı değilse yok.
    pub(crate) fn split_qualified(&mut self, text: &str) -> Option<(ModuleId, String)> {
        let (a, rest) = text.split_once('.')?;
        let c = self.cur() as usize;
        let r = self.modules[c].imports.get_mut(a)?;
        r.used = true;
        Some((r.module, rest.to_string()))
    }

    /// Noktalı tip adını (`zaman.Tarih`) çözer.
    fn qualified_type_item(&mut self, n: &Name) -> Option<Item> {
        let Some((m, rest)) = self.split_qualified(&n.text) else {
            let a = n.text.split('.').next().unwrap_or("");
            self.err(
                Diagnostic::error("A001", format!("'{a}' bu dosyada kullanılan bir modül değil"), n.span)
                    .suggest(format!("modülü dosyanın başında alın: kullan standart/{a}  ya da  kullan \"yol/{a}\"")),
            );
            return None;
        };
        let head = n.text.len() - rest.len() - 1;
        let at = Span { start: n.span.start, end: n.span.start + head as u32 };
        self.mark(&n.text[..head], at, crate::notlar::To::Module(m));
        let name = Name { text: rest, span: n.span };
        let it = self.member(m, &name)?;
        if matches!(it, Item::Struct(_) | Item::Enum(_) | Item::Iface(_) | Item::GenericStruct(_) | Item::GenericEnum(_)) {
            Some(it)
        } else {
            self.err(Diagnostic::error("T001", format!("'{}' bir tip değil", n.text), n.span));
            None
        }
    }

    // =====================================================================
    // Program
    // =====================================================================

    /// En dış düzeydeki `açık` adları modülün açık kümesine yazar; üye düzeyinde etkisiz `açık`
    /// ve arayüz yöntemlerinde gereksiz `açık` için uyarı verir (öneri 002, 4.4–4.5).
    fn collect_public(&mut self, prog: &[Stmt]) {
        let c = self.cur() as usize;
        let library = self.modules[c].library;
        for s in prog {
            if let Stmt::Let { name, constant, init, .. } = s {
                self.const_asts.insert((c as ModuleId, name.text.clone()), constant.then(|| init.clone()));
            }
            let (name, public) = match s {
                Stmt::Fn(d) => (&d.name, d.public),
                Stmt::Struct(d) => (&d.name, d.public),
                Stmt::Enum(d) => (&d.name, d.public),
                Stmt::Interface(d) => (&d.name, d.public),
                Stmt::Let { name, public, .. } => (name, *public),
                _ => continue,
            };
            if public {
                self.modules[c].public.insert(name.text.clone());
            }
            // Gizli tipin (ya da programdaki tipin) açık üyesi etkisizdir.
            let type_open = public && library;
            let members: Vec<&Name> = match s {
                Stmt::Struct(d) => d
                    .fields
                    .iter()
                    .filter(|f| f.public)
                    .map(|f| &f.name)
                    .chain(d.methods.iter().filter(|m| m.public).map(|m| &m.name))
                    .collect(),
                Stmt::Enum(d) => d.methods.iter().filter(|m| m.public).map(|m| &m.name).collect(),
                _ => Vec::new(),
            };
            if !type_open {
                for m in members {
                    let why = if library {
                        format!("'{}' tipi gizli", name.text)
                    } else {
                        "bu dosya bir program (en dış düzeyde açık ad yok)".to_string()
                    };
                    self.warnings.push(
                        Diagnostic::warning("U011", format!("'{}' üyesindeki 'açık' etkisiz", m.text), m.span).note(why).suggest(format!(
                            "tipi dışa açmak için 'açık {}' yazın ya da üyedeki 'açık'ı silin",
                            if matches!(s, Stmt::Enum(_)) { "çeşit" } else { "yapı" }
                        )),
                    );
                }
            }
            if let Stmt::Interface(d) = s {
                for m in d.methods.iter().filter(|m| m.public) {
                    self.warnings.push(
                        Diagnostic::warning("U008", format!("'{}' yönteminde 'açık' gereksiz", m.name.text), m.name.span)
                            .note("arayüz yöntemleri arayüzle birlikte açıktır")
                            .suggest("'açık' kelimesini silin"),
                    );
                }
            }
        }
    }

    /// Bir program parçasını (dosya ya da kabuk girdisi) denetler.
    /// Dönen değer: parçanın ana fonksiyonu.
    pub fn check_program(&mut self, prog: &[Stmt], source: u32, mid: ModuleId, module: bool) -> FuncId {
        self.source = source;
        self.src_module.insert(source, mid);
        let nerr0 = self.errors.len();
        let nwarn0 = self.warnings.len();
        if self.modules[mid as usize].source.is_none() {
            self.modules[mid as usize].source = Some(source);
        }
        self.module = module;
        self.collect_public(prog);
        self.note_program(prog, source, mid);
        let (sig_start, struct_start) = (self.sigs.len(), self.structs.len());
        self.fn_names.clear();
        self.outer_uniques.clear();
        for s in prog {
            names_in_fns(s, false, &mut self.fn_names);
        }
        // Yazılan adlar `=ad` diye işaretlidir (`fv_write`).
        self.fn_writes = self.fn_names.iter().filter_map(|n| n.strip_prefix('=')).map(String::from).collect();
        let gen_start = self.generics.len();
        self.bounds_ready = false;
        // 1) Tip adları
        let mut struct_ids = Vec::new();
        let mut enum_ids = Vec::new();
        let mut iface_ids = Vec::new();
        for s in prog {
            match s {
                Stmt::Struct(d) if !d.type_params.is_empty() => {
                    self.check_type_params(&d.type_params);
                    self.no_generic_layout(d);
                    if d.unique {
                        self.err(
                            Diagnostic::error("T122", "kopyasız yapı tip parametresi alamaz", d.name.span)
                                .suggest("her tip için ayrı bir kopyasız yapı yazın"),
                        );
                    }
                    let g = self.generics.len() as u32;
                    if self.declare_item(&d.name, Item::GenericStruct(g)) {
                        self.generics.push(Generic { kind: GKind::Struct(d.clone()), source, needs: Vec::new(), instances: Vec::new() });
                    }
                }
                Stmt::Enum(d) if !d.type_params.is_empty() => {
                    self.check_type_params(&d.type_params);
                    let g = self.generics.len() as u32;
                    if self.declare_item(&d.name, Item::GenericEnum(g)) {
                        self.generics.push(Generic { kind: GKind::Enum(d.clone()), source, needs: Vec::new(), instances: Vec::new() });
                        for (i, v) in d.variants.iter().enumerate() {
                            if !self.own_items().contains_key(&v.name.text) {
                                self.own_items_mut().insert(v.name.text.clone(), Item::GenericVariant(g, i as u32));
                            }
                        }
                    }
                }
                Stmt::Struct(d) => {
                    let id = self.structs.len() as StructId;
                    let bits = d.bits.as_ref().map(|b| self.bits_info(b));
                    let layout = self.layout_info(d);
                    if self.declare_item(&d.name, Item::Struct(id)) {
                        self.structs.push(StructInfo {
                            name: d.name.text.clone(),
                            unique: d.unique,
                            fields: Vec::new(),
                            defaults: Vec::new(),
                            methods: Vec::new(),
                            ifaces: Vec::new(),
                            span: d.span,
                            module: mid,
                            public: d.public,
                            field_public: Vec::new(),
                            bits,
                            layout,
                            param: None,
                        });
                        struct_ids.push((id, d));
                    }
                }
                Stmt::Enum(d) => {
                    let id = self.enums.len() as EnumId;
                    if self.declare_item(&d.name, Item::Enum(id)) {
                        self.enums.push(EnumInfo {
                            grows: d.grows.is_some(),
                            name: d.name.text.clone(),
                            variants: Vec::new(),
                            methods: Vec::new(),
                            ifaces: Vec::new(),
                            span: d.span,
                            module: mid,
                            public: d.public,
                        });
                        enum_ids.push((id, d));
                    }
                }
                Stmt::Interface(d) => {
                    self.reserved_bound(&d.name);
                    let id = self.ifaces.len() as IfaceId;
                    if self.declare_item(&d.name, Item::Iface(id)) {
                        self.ifaces.push(IfaceInfo {
                            name: d.name.text.clone(),
                            methods: Vec::new(),
                            mutating: Vec::new(),
                            module: mid,
                            public: d.public,
                        });
                        iface_ids.push((id, d));
                    }
                }
                _ => {}
            }
        }
        if mid != PRELUDE {
            for s in prog {
                if let Stmt::Enum(EnumDecl { name, grows: Some(at), public: false, .. }) = s {
                    self.warnings.push(
                        Diagnostic::warning("U015", format!("'{}' açık değil; 'genişler' gereksiz", name.text), *at)
                            .note("işaret, çeşidi başka modülden eşleyen kod içindir")
                            .suggest("silin ya da çeşidi 'açık' yapın")
                            .fix(Span { start: name.span.end, end: at.end }, ""),
                    );
                }
            }
        }
        // 2) Arayüz yöntemleri, alanlar, durumlar, imzalar
        for (id, d) in &iface_ids {
            let mut methods = Vec::new();
            for m in &d.methods {
                let params = m.params.iter().map(|p| self.resolve_type(&p.ty)).collect();
                let ret = m.ret.as_ref().map_or(Ty::Nil, |t| self.resolve_type(t));
                methods.push((m.name.text.clone(), Rc::new(FnTy { params, ret })));
                for p in m.params.iter().filter(|p| p.inout) {
                    self.inout_not_here(p.name.span, "arayüz yönteminin parametresi");
                }
            }
            self.ifaces[*id as usize].methods = methods;
            self.ifaces[*id as usize].mutating = d.methods.iter().map(|m| m.self_inout).collect();
        }
        let mut pending = Vec::new();
        for (id, d) in &struct_ids {
            let mut fields: Vec<(String, Ty)> = Vec::new();
            let mut fpub: Vec<bool> = Vec::new();
            for f in d.fields.iter().filter(|_| d.bits.is_none() && d.layout.is_none()) {
                if fields.iter().any(|(n, _)| *n == f.name.text) {
                    self.err(Diagnostic::error("A002", format!("'{}' alanı iki kez tanımlanmış", f.name.text), f.name.span));
                    continue;
                }
                let t = self.owner_type(&f.ty);
                fields.push((f.name.text.clone(), t));
                fpub.push(f.public);
            }
            if d.bits.is_some() {
                self.declare_bits(*id, d);
            } else if d.layout.is_some() {
                self.declare_layout(*id, d);
            } else {
                self.structs[*id as usize].fields = fields;
                self.structs[*id as usize].field_public = fpub;
            }
            let self_ty = self.struct_ty(*id);
            let mut methods = Vec::new();
            for m in &d.methods {
                if self.structs[*id as usize].fields.iter().any(|(n, _)| *n == m.name.text) {
                    self.err(Diagnostic::error("A002", format!("'{}' hem alan hem yöntem adı olamaz", m.name.text), m.name.span));
                }
                let fid = self.declare_fn_sig(m, Some(&self_ty));
                methods.push((m.name.text.clone(), fid));
                pending.push(Pending {
                    fid,
                    decl: m.clone(),
                    self_ty: Some(self_ty.clone()),
                    env: Vec::new(),
                    source,
                    generic: None,
                    label: None,
                });
            }
            self.structs[*id as usize].methods = methods;
            self.note_outer_struct(*id, d);
            self.check_unique_struct(*id, d);
        }
        for (id, d) in &enum_ids {
            let mut variants = Vec::new();
            for v in &d.variants {
                // Yinelenen durum atlanır: sıra, listedeki yeridir.
                let tag = variants.len() as u32;
                if variants.iter().any(|x: &VariantInfo| x.name == v.name.text) {
                    self.err(Diagnostic::error("A002", format!("'{}' durumu iki kez tanımlanmış", v.name.text), v.name.span));
                    continue;
                }
                let fields = v.fields.iter().map(|p| (p.name.text.clone(), self.resolve_type(&p.ty))).collect();
                variants.push(VariantInfo { name: v.name.text.clone(), fields, wraps: v.wraps });
                self.variant_names.entry(v.name.text.clone()).or_default().push((*id, tag));
                // Niteliksiz kullanım (Daire(2.0)) için ad, dosyada çakışma yoksa. Giriş modülünün aynı
                // adlı durumu ayrı tablodadır; bu ad onu kapsam kuralıyla gölgeler (öneri 002, 4.3).
                if !self.own_items().contains_key(&v.name.text) {
                    self.own_items_mut().insert(v.name.text.clone(), Item::Variant(*id, tag));
                }
            }
            self.enums[*id as usize].variants = variants;
            self.note_outer_enum(*id, d);
            self.check_wraps(*id, d);
            let self_ty = Ty::Enum(*id);
            let mut methods = Vec::new();
            for m in &d.methods {
                let fid = self.declare_fn_sig(m, Some(&self_ty));
                methods.push((m.name.text.clone(), fid));
                pending.push(Pending {
                    fid,
                    decl: m.clone(),
                    self_ty: Some(self_ty.clone()),
                    env: Vec::new(),
                    source,
                    generic: None,
                    label: None,
                });
            }
            self.enums[*id as usize].methods = methods;
        }
        for s in prog {
            if let Stmt::Fn(d) = s {
                if !d.type_params.is_empty() {
                    self.check_type_params(&d.type_params);
                    let g = self.generics.len() as u32;
                    if self.declare_item(&d.name, Item::GenericFn(g)) {
                        self.generics.push(Generic { kind: GKind::Fn(d.clone()), source, needs: Vec::new(), instances: Vec::new() });
                    }
                    continue;
                }
                let fid = self.declare_fn_sig(d, None);
                if self.declare_item(&d.name, Item::Func(fid)) {
                    pending.push(Pending { fid, decl: d.clone(), self_ty: None, env: Vec::new(), source, generic: None, label: None });
                }
            }
        }
        // 2b) Kütüphanede çalışan kod yok; açık yerlerde gizli tip yok (öneri 002, 4.4–4.5).
        if self.modules[mid as usize].library {
            self.check_library_top(prog);
            self.check_public_types(prog);
        }
        // 3) Arayüz uyumu
        let owners = struct_ids
            .iter()
            .map(|(id, d)| (Ty::Struct(*id), &d.interfaces))
            .chain(enum_ids.iter().map(|(id, d)| (Ty::Enum(*id), &d.interfaces)))
            .collect::<Vec<_>>();
        for (owner, ifaces) in owners {
            for iname in ifaces {
                if self.mark_saved(&owner, iname) {
                    continue;
                }
                match self.iface_item(iname) {
                    Some(Item::Iface(iid)) => {
                        self.check_conformance(owner.clone(), iid, iname.span);
                        match owner {
                            Ty::Struct(id) => self.structs[id as usize].ifaces.push(iid),
                            Ty::Enum(id) => self.enums[id as usize].ifaces.push(iid),
                            _ => {}
                        }
                    }
                    _ => {
                        let mut d = Diagnostic::error("A003", format!("'{}' adında bir arayüz yok", iname.text), iname.span);
                        let names: Vec<String> = self.ifaces.iter().map(|i| i.name.clone()).collect();
                        if let Some(c) = closest(&iname.text, names.iter().map(|s| s.as_str())) {
                            d = d.suggest(format!("'{c}' mi demek istediniz?"));
                        }
                        self.err(d);
                    }
                }
            }
        }
        struct_ids.iter().for_each(|(id, d)| self.check_saved_struct(*id, d));
        enum_ids.iter().for_each(|(id, d)| self.check_saved_enum(*id, d));
        self.resolve_bounds(gen_start);
        // 4) Alan varsayılanları: en dış düzey adları görebilsinler diye burada değil,
        //    yapı ilk oluşturulurken (ya da dosya sonunda) denetlenir.
        for (id, d) in &struct_ids {
            if d.fields.iter().any(|f| f.default.is_some()) {
                let mut d = (*d).clone();
                if d.bits.is_some() {
                    d.fields.retain(|f| f.name.text != "_"); // `fields` ile aynı sıra
                }
                self.pending_defaults.insert(*id, d);
            } else {
                self.structs[*id as usize].defaults = vec![None; self.structs[*id as usize].fields.len()];
            }
        }
        // 5) Ana gövde
        let main_fid = self.funcs.len() as FuncId;
        self.funcs.push(None);
        self.sigs.push(FnSig {
            name: "<ana>".into(),
            param_names: vec![],
            params: vec![],
            ret: Ty::Nil,
            defaults: vec![],
            throws: None,
            two_channel: false,
            module: mid,
            public: false,
            inout: vec![],
            unsafe_: false,
        });
        self.ctx.push(FnCtx::new(Ty::Nil, true, false));
        let mut body = Vec::new();
        let n = prog.len();
        for (i, s) in prog.iter().enumerate() {
            match s {
                Stmt::Fn(_) | Stmt::Struct(_) | Stmt::Enum(_) | Stmt::Interface(_) | Stmt::Import { .. } => {}
                Stmt::Expr(e) if self.repl && i == n - 1 => {
                    let ex = self.expr_void_ok(e, None);
                    if matches!(ex.ty, Ty::Nil | Ty::Never | Ty::Unknown) {
                        body.push(S::Expr(ex));
                    } else {
                        let sp = ex.span;
                        let s = self.to_str(ex);
                        body.push(S::Expr(E { kind: EK::Native(Native::Yaz as u16, vec![s]), ty: Ty::Nil, span: sp }));
                    }
                }
                _ => self.stmt(s, &mut body),
            }
        }
        self.close_scope_tasks(&mut body);
        let main_ctx = self.ctx.pop().unwrap();
        self.local_names.insert(main_fid, main_ctx.names);
        self.funcs[main_fid as usize] = Some(IrFunc {
            name: "<ana>".into(),
            num_params: 0,
            num_locals: main_ctx.next_local,
            captures: Vec::new(),
            body,
            ret: Ty::Nil,
            span: Span::default(),
            source,
        });
        // 6) Fonksiyon gövdeleri (genel örnekler bu sırada kuyruğa eklenebilir)
        self.check_templates(gen_start);
        if self.trying {
            self.sample_generics(gen_start);
        }
        self.queue.extend(pending);
        while let Some(p) = self.queue.pop_front() {
            self.run_pending(p);
        }
        // 7) Hiç oluşturulmamış yapıların alan varsayılanları: hataları bu dosyada çıksın.
        let mut rest: Vec<StructId> = self.pending_defaults.keys().copied().collect();
        rest.sort_unstable();
        for id in rest {
            self.ensure_struct_defaults(id, Span::default());
        }
        self.check_endless_structs(struct_start);
        // 8) Parametre varsayılanları: hiç çağrılmasa da denetlenir (`fonksiyon f(a: tam = "x")`).
        //    Çağrılarda yeniden denetlenince çıkan aynı hatalar aşağıda tekilleştirilir.
        for fi in sig_start..self.sigs.len() {
            let sig = self.sigs[fi].clone();
            for (i, d) in sig.defaults.iter().enumerate() {
                if let (Some(d), Some(pty)) = (d, sig.params.get(i)) {
                    if !contains_unknown(pty) {
                        self.expand_default(sig.module, &sig.name, &sig.param_names, i, d, pty, d.span);
                    }
                }
            }
        }
        if self.modules[mid as usize].library {
            self.check_public_defaults(prog);
        }
        // Kullanılmayan `kullan` (genel şablonu olan modülde gövdeler sonra denetlenebildiği için yapılmaz).
        let has_generics = prog.iter().any(|s| match s {
            Stmt::Fn(d) => !d.type_params.is_empty(),
            Stmt::Struct(d) => !d.type_params.is_empty(),
            Stmt::Enum(d) => !d.type_params.is_empty(),
            _ => false,
        });
        // Hata varken yapılmaz: çözülemeyen ad (ör. modül adı unutulmuş `iki(4)`) modülü kullanılmamış
        // gösterir; satırı silmek (makine düzeltmesi) asıl düzeltmeyi bozardı.
        if !self.repl && !has_generics && mid != PRELUDE && self.errors.len() == nerr0 {
            let mut unused: Vec<(String, Span)> =
                self.modules[mid as usize].imports.iter().filter(|(_, r)| !r.used).map(|(a, r)| (a.clone(), r.stmt_span)).collect();
            unused.sort_by_key(|(_, sp)| sp.start);
            for (a, sp) in unused {
                self.warnings
                    .push(Diagnostic::warning("U007", format!("'{a}' modülü kullanılmıyor"), sp).suggest("bu satırı silin").fix(sp, ""));
            }
        }
        self.check_unread_results(self.errors.len() == nerr0);
        self.chars_left();
        // Birimin kendi kaynağına bağlanmış tanılar (`bind_source`) yeniden bağsız: sürücü onları birimle çizer.
        for d in self.errors.iter_mut().skip(nerr0).chain(self.warnings.iter_mut().skip(nwarn0)) {
            if d.source == Some(source) {
                d.source = None;
            }
        }
        // Aynı genel gövdenin birden çok örneği aynı hatayı tekrarlayabilir.
        let mut seen = HashSet::new();
        self.errors.retain(|e| seen.insert((e.code, e.source, e.span.start, e.message.clone())));
        main_fid
    }

    /// Kendini doğrudan (`T?`, dizi, harita ya da çeşit olmadan) içeren yapı: bir tanesini oluşturmak için bir başkası gerekir,
    /// hiç değeri olamaz ve bellekte boyutu yoktur (T111). Döngü bir kez, ilk tanımlanan yapısında söylenir.
    fn check_endless_structs(&mut self, from: usize) {
        for start in from..self.structs.len() {
            let mut path: Vec<(StructId, usize)> = vec![(start as StructId, 0)];
            let mut seen = HashSet::new();
            while let Some((s, i)) = path.last_mut() {
                let fields = &self.structs[*s as usize].fields;
                let Some((_, t)) = fields.get(*i) else {
                    path.pop();
                    continue;
                };
                *i += 1;
                let mut t = t;
                while let Ty::Array(x, 1..) = t {
                    t = x;
                }
                let Ty::Struct(next) = t else { continue };
                if *next as usize != start {
                    if *next as usize > start && seen.insert(*next) {
                        path.push((*next, 0));
                    }
                    continue;
                }
                let steps: Vec<String> = path
                    .iter()
                    .map(|(s, i)| {
                        let st = &self.structs[*s as usize];
                        format!("{}.{}", st.name, st.fields[*i - 1].0)
                    })
                    .collect();
                let st = &self.structs[start];
                let (n, sp, module, layout) = (st.name.clone(), st.span, st.module, st.layout.is_some());
                let mut d = Diagnostic::error("T111", format!("'{n}' yapısı kendini doğrudan içeriyor; hiçbir değeri oluşturulamaz"), sp)
                    .label(format!("{} yine '{n}' ister", steps.join(" → ")));
                d = match layout {
                    true => d.suggest("yerleşimli yapı yalnız başka tipleri içerir; alanın tipini düzeltin"),
                    false => d.suggest(format!("alanı '{n}?' (yok olabilir) ya da 'dizi<{n}>' yapın")),
                };
                if module != self.cur() {
                    d.source = self.modules[module as usize].source;
                }
                self.err(d);
                break;
            }
        }
    }

    /// İlk en dış düzey `açık` bildirimin konumu (D003'ün ikinci işareti).
    fn first_public_span(prog: &[Stmt]) -> Option<Span> {
        prog.iter().find_map(|s| match s {
            Stmt::Fn(d) if d.public => Some(d.name.span),
            Stmt::Struct(d) if d.public => Some(d.name.span),
            Stmt::Enum(d) if d.public => Some(d.name.span),
            Stmt::Interface(d) if d.public => Some(d.name.span),
            Stmt::Let { name, public: true, .. } => Some(name.span),
            _ => None,
        })
    }

    /// Kütüphane modülünde çalışan kod (D003): tanım ve skaler hazır değerli `sabit` dışındaki her
    /// en dış düzey deyim. Tanı çakışmayı iki yerden gösterir (öneri 002, 4.5).
    fn check_library_top(&mut self, prog: &[Stmt]) {
        let pub_span = Self::first_public_span(prog);
        for st in prog {
            let why = match st {
                Stmt::Fn(_) | Stmt::Struct(_) | Stmt::Enum(_) | Stmt::Interface(_) | Stmt::Import { .. } => continue,
                Stmt::Let { constant: true, init, .. } if is_scalar_literal(init) => continue,
                Stmt::Let { constant: true, .. } => "değeri skaler bir hazır değer olmayan sabit (çalışma anında kurulur)",
                Stmt::Let { .. } => "değişken",
                _ => "çalışan kod",
            };
            let mut d = Diagnostic::error("D003", "bu dosyada hem açık ad hem çalışan kod var", st.span()).label(why);
            if let Some(ps) = pub_span {
                d = d.secondary(ps, "bu 'açık' dosyayı kütüphane yapıyor");
            }
            d = d
                .note("kütüphane kullanıldığında hiçbir kod kendiliğinden çalışmaz; sabit yalnız tek bir sayı, metin ya da mantık değeri olabilir")
                .suggest("program kalacaksa 'açık'ları kaldırın; kütüphane olacaksa kodu bir fonksiyona ya da ayrı bir program dosyasına taşıyın");
            self.err(d);
        }
    }

    /// Açık yerlerdeki her tip dışarıdan erişilebilir olmalı (T091, öneri 002 4.4).
    fn check_public_types(&mut self, prog: &[Stmt]) {
        for st in prog {
            match st {
                Stmt::Fn(d) if d.public && d.type_params.is_empty() => {
                    if let Some(Item::Func(fid)) = self.own_items().get(&d.name.text).cloned() {
                        self.require_sig_accessible(fid, &d.name, "açık fonksiyonun imzasında");
                    }
                }
                Stmt::Struct(d) if d.public && d.type_params.is_empty() => {
                    let Some(Item::Struct(sid)) = self.own_items().get(&d.name.text).cloned() else { continue };
                    let st = self.structs[sid as usize].clone();
                    for (i, f) in d.fields.iter().enumerate().filter(|_| d.bits.is_none()) {
                        if f.public {
                            if let Some((_, t)) = st.fields.get(i) {
                                self.require_accessible(t, f.name.span, "açık alanda");
                            }
                        }
                    }
                    for m in d.methods.iter().filter(|m| m.public) {
                        if let Some((_, fid)) = st.methods.iter().find(|(n, _)| *n == m.name.text) {
                            self.require_sig_accessible(*fid, &m.name, "açık yöntemin imzasında");
                        }
                    }
                }
                Stmt::Enum(d) if d.public && d.type_params.is_empty() => {
                    let Some(Item::Enum(eid)) = self.own_items().get(&d.name.text).cloned() else { continue };
                    let en = self.enums[eid as usize].clone();
                    for (v, vd) in en.variants.iter().zip(&d.variants) {
                        for ((_, t), p) in v.fields.iter().zip(&vd.fields) {
                            self.require_accessible(t, p.name.span, "açık çeşidin durumunda");
                        }
                    }
                    for m in d.methods.iter().filter(|m| m.public) {
                        if let Some((_, fid)) = en.methods.iter().find(|(n, _)| *n == m.name.text) {
                            self.require_sig_accessible(*fid, &m.name, "açık yöntemin imzasında");
                        }
                    }
                }
                Stmt::Interface(d) if d.public => {
                    let Some(Item::Iface(iid)) = self.own_items().get(&d.name.text).cloned() else { continue };
                    let ms = self.ifaces[iid as usize].methods.clone();
                    for ((_, ft), md) in ms.iter().zip(&d.methods) {
                        let t = Ty::Func(ft.clone());
                        self.require_accessible(&t, md.name.span, "açık arayüzün yönteminde");
                    }
                }
                _ => {}
            }
        }
    }

    fn require_sig_accessible(&mut self, fid: FuncId, name: &Name, place: &str) {
        let sig = self.sigs[fid as usize].clone();
        // `öz` parametresi tipin kendisidir.
        let skip = usize::from(sig.param_names.first().is_some_and(|n| n == "öz"));
        for t in sig.params.iter().skip(skip).chain(std::iter::once(&sig.ret)) {
            self.require_accessible(t, name.span, place);
        }
    }

    fn require_accessible(&mut self, t: &Ty, sp: Span, place: &str) {
        if let Some(n) = self.private_part(t) {
            let kind = if n.1 { "çeşit" } else { "yapı" };
            self.err(
                Diagnostic::error("T091", format!("'{}' gizli; {place} kullanılamaz", n.0), sp)
                    .note("kullanan dosya adını yazamayacağı bir tipi elde etmemeli")
                    .suggest(format!("tipi dışa açın: açık {kind} {}", n.0)),
            );
        }
    }

    /// Tipin içindeki (genel argümanlar, öğe ve fonksiyon tipleri dahil) bu modülün gizli tipi: (ad, çeşit mi).
    fn private_part(&self, t: &Ty) -> Option<(String, bool)> {
        let cur = self.cur();
        match t {
            Ty::Struct(id) | Ty::Bits(id, _) => {
                let st = &self.structs[*id as usize];
                if st.module == cur && !st.public {
                    return Some((st.name.split('<').next().unwrap_or("").to_string(), false));
                }
                let args = self.instance_of.get(&(false, *id)).map(|x| x.1.clone()).unwrap_or_default();
                args.iter().find_map(|a| self.private_part(a))
            }
            Ty::Enum(id) => {
                let en = &self.enums[*id as usize];
                if en.module == cur && !en.public {
                    return Some((en.name.split('<').next().unwrap_or("").to_string(), true));
                }
                let args = self.instance_of.get(&(true, *id)).map(|x| x.1.clone()).unwrap_or_default();
                args.iter().find_map(|a| self.private_part(a))
            }
            Ty::Iface(id) => {
                let i = &self.ifaces[*id as usize];
                (i.module == cur && !i.public).then(|| (i.name.clone(), false))
            }
            Ty::Array(e, _) | Ty::Optional(e) => self.private_part(e),
            Ty::Map(k, v) => self.private_part(k).or_else(|| self.private_part(v)),
            Ty::Func(f) => f.params.iter().find_map(|p| self.private_part(p)).or_else(|| self.private_part(&f.ret)),
            _ => None,
        }
    }

    /// Açık fonksiyonun (ve açık yapının açık alanının) varsayılanı yalnız açık adlara başvurur
    /// (T095; Swift'in kuralı). Varsayılan çağrı yerinde açılır; çağıran gizli adı göremez.
    fn check_public_defaults(&mut self, prog: &[Stmt]) {
        let mut defaults: Vec<&Expr> = Vec::new();
        for st in prog {
            match st {
                Stmt::Fn(d) if d.public => defaults.extend(d.params.iter().filter_map(|p| p.default.as_ref())),
                Stmt::Struct(d) if d.public => {
                    defaults.extend(d.fields.iter().filter(|f| f.public).filter_map(|f| f.default.as_ref()));
                    for m in d.methods.iter().filter(|m| m.public) {
                        defaults.extend(m.params.iter().filter_map(|p| p.default.as_ref()));
                    }
                }
                Stmt::Enum(d) if d.public => {
                    for m in d.methods.iter().filter(|m| m.public) {
                        defaults.extend(m.params.iter().filter_map(|p| p.default.as_ref()));
                    }
                }
                _ => {}
            }
        }
        let c = self.cur() as usize;
        for def in defaults {
            let mut names = Vec::new();
            idents_in_expr(def, &mut names);
            for (n, sp) in names {
                let hidden = match self.modules[c].items.get(&n) {
                    Some(Item::Variant(eid, _)) => !self.enums[*eid as usize].public,
                    Some(Item::GenericVariant(g, _)) => !self.generics[*g as usize].public(),
                    Some(_) => !self.modules[c].public.contains(&n),
                    None => false,
                };
                if hidden {
                    self.err(
                        Diagnostic::error("T095", format!("açık bir varsayılan değer gizli '{n}' adına başvuruyor"), sp)
                            .note("varsayılan değer çağrının yapıldığı yerde hesaplanır; başka dosya gizli adı göremez")
                            .suggest(format!("'{n}' adını 'açık' yapın ya da parametreyi 'x: T? = yok' yapıp gövdede 'x ?? {n}' yazın")),
                    );
                }
            }
        }
    }

    // =====================================================================
    // Genel tipler (tek biçimlileştirme)
    // =====================================================================

    fn instance_name(&self, g: u32, args: &[Ty]) -> String {
        let a: Vec<String> = args.iter().map(|t| self.tn(t)).collect();
        format!("{}<{}>", self.generics[g as usize].name(), a.join(", "))
    }

    fn find_instance(&self, g: u32, args: &[Ty]) -> Option<u32> {
        self.generics[g as usize].instances.iter().find(|(a, _)| a == args).map(|x| x.1)
    }

    /// Tipin iç içe kaç genel tip ya da kap taşıdığı.
    fn type_depth(&self, t: &Ty) -> usize {
        let inst =
            |key: (bool, u32)| self.instance_of.get(&key).map_or(0, |(_, a)| 1 + a.iter().map(|t| self.type_depth(t)).max().unwrap_or(0));
        match t {
            Ty::Struct(i) => inst((false, *i)),
            Ty::Enum(i) => inst((true, *i)),
            Ty::Optional(e) | Ty::Array(e, _) => 1 + self.type_depth(e),
            Ty::Map(k, v) => 1 + self.type_depth(k).max(self.type_depth(v)),
            Ty::Func(f) => 1 + f.params.iter().chain([&f.ret]).map(|t| self.type_depth(t)).max().unwrap_or(0),
            _ => 0,
        }
    }

    /// Sonsuz örnekleme iç içeliği büyütür; çok sayıda ama düz tip olağandır (`Sonuç<…>`, `json.oku<…>`).
    fn check_instance_count(&mut self, g: u32, args: &[Ty], span: Span) -> bool {
        let deep = args.iter().any(|t| self.type_depth(t) > 40 || self.tn(t).len() > 4000);
        if deep || self.generics[g as usize].instances.len() >= 4096 {
            let n = self.generics[g as usize].name().to_string();
            self.err(
                Diagnostic::error("T071", format!("'{n}' için çok fazla farklı tip örneği üretildi"), span)
                    .note("genel bir tip kendini her seferinde daha büyük bir tiple kullanıyor olabilir (sonsuz örnekleme)"),
            );
            return false;
        }
        true
    }

    pub(crate) fn env_for(&self, g: u32, args: &[Ty]) -> Vec<(String, Ty)> {
        self.generics[g as usize].type_params().iter().map(|n| n.text.clone()).zip(args.iter().cloned()).collect()
    }

    fn arity_ok(&mut self, g: u32, args: &[Ty], span: Span) -> bool {
        let want = self.generics[g as usize].type_params().len();
        if want != args.len() {
            let n = self.generics[g as usize].name().to_string();
            self.err(Diagnostic::error("T072", format!("'{n}' {want} tip parametresi alır, {} verildi", args.len()), span));
            return false;
        }
        true
    }

    pub(crate) fn instantiate_fn(&mut self, g: u32, args: Vec<Ty>, span: Span) -> Option<FuncId> {
        if !self.no_unique_args(&args, span) || !self.check_bounds(g, &args, span) {
            return None;
        }
        if let Some(f) = self.find_instance(g, &args) {
            return Some(f);
        }
        if !self.arity_ok(g, &args, span) || !self.check_instance_count(g, &args, span) {
            return None;
        }
        let GKind::Fn(d) = self.generics[g as usize].kind.clone() else { return None };
        let src = self.generics[g as usize].source;
        let env = self.env_for(g, &args);
        let label = self.instance_name(g, &args);
        let saved = std::mem::replace(&mut self.type_env, env.clone());
        // İmza şablonun modülünde çözülür (hijyen, öneri 002 4.6).
        let (nerr, nwarn) = (self.errors.len(), self.warnings.len());
        let saved_src = std::mem::replace(&mut self.source, src);
        let fid = self.declare_fn_sig(&d, None);
        self.source = saved_src;
        self.bind_source(nerr, nwarn, src);
        self.type_env = saved;
        self.sigs[fid as usize].name = label.clone();
        self.generics[g as usize].instances.push((args, fid));
        self.queue.push_back(Pending { fid, decl: d, self_ty: None, env, source: src, generic: Some(g), label: Some(label) });
        Some(fid)
    }

    /// `fid` örneğinin tip parametresi bağlamaları.
    fn instance_env(&self, g: u32, fid: FuncId) -> Vec<(String, Ty)> {
        match self.generics[g as usize].instances.iter().find(|(_, f)| *f == fid) {
            Some((args, _)) => self.env_for(g, args),
            None => Vec::new(),
        }
    }

    pub(crate) fn instantiate_struct(&mut self, g: u32, args: Vec<Ty>, span: Span) -> Ty {
        if !self.no_unique_args(&args, span) || !self.check_bounds(g, &args, span) {
            return Ty::Unknown;
        }
        if let Some(id) = self.find_instance(g, &args) {
            return Ty::Struct(id);
        }
        if !self.arity_ok(g, &args, span) || !self.check_instance_count(g, &args, span) {
            return Ty::Unknown;
        }
        let GKind::Struct(d) = self.generics[g as usize].kind.clone() else { return Ty::Unknown };
        let src = self.generics[g as usize].source;
        let name = self.instance_name(g, &args);
        let id = self.structs.len() as StructId;
        let owner = self.module_of_source(src);
        self.structs.push(StructInfo {
            name: name.clone(),
            unique: false,
            fields: Vec::new(),
            defaults: Vec::new(),
            methods: Vec::new(),
            ifaces: Vec::new(),
            span: d.span,
            module: owner,
            public: d.public,
            field_public: d.fields.iter().map(|f| f.public).collect(),
            bits: None,
            layout: None,
            param: None,
        });
        self.note_outer_struct(id, &d);
        self.generics[g as usize].instances.push((args.clone(), id));
        self.instance_of.insert((false, id), (g, args.clone()));
        let env = self.env_for(g, &args);
        let saved = std::mem::replace(&mut self.type_env, env.clone());
        let (nerr, nwarn) = (self.errors.len(), self.warnings.len());
        let saved_src = std::mem::replace(&mut self.source, src);
        let mut fields: Vec<(String, Ty)> = Vec::new();
        for f in &d.fields {
            if fields.iter().any(|(n, _)| *n == f.name.text) {
                continue;
            }
            let t = self.resolve_type(&f.ty);
            fields.push((f.name.text.clone(), t));
        }
        self.structs[id as usize].fields = fields;
        let self_ty = Ty::Struct(id);
        let mut methods = Vec::new();
        for m in &d.methods {
            if !m.type_params.is_empty() {
                self.err(Diagnostic::error("T073", "genel yapının yöntemleri ayrıca tip parametresi alamaz", m.name.span));
            }
            let fid = self.declare_fn_sig(m, Some(&self_ty));
            methods.push((m.name.text.clone(), fid));
            self.queue.push_back(Pending {
                fid,
                decl: m.clone(),
                self_ty: Some(self_ty.clone()),
                env: env.clone(),
                source: src,
                generic: Some(g),
                label: Some(name.clone()),
            });
        }
        self.structs[id as usize].methods = methods;
        for iname in &d.interfaces {
            if self.mark_saved(&Ty::Struct(id), iname) {
                continue;
            }
            if let Some(Item::Iface(iid)) = self.iface_item(iname) {
                self.check_conformance(Ty::Struct(id), iid, iname.span);
                self.structs[id as usize].ifaces.push(iid);
            } else {
                self.err(Diagnostic::error("A003", format!("'{}' adında bir arayüz yok", iname.text), iname.span));
            }
        }
        let mut defaults = Vec::new();
        self.ctx.push(FnCtx::new(Ty::Nil, false, false));
        for (i, f) in d.fields.iter().enumerate() {
            match &f.default {
                Some(def) => {
                    let fty = self.structs[id as usize].fields.get(i).map(|x| x.1.clone()).unwrap_or(Ty::Unknown);
                    let e = self.expr(def, Some(&fty));
                    defaults.push(Some(self.coerce(e, &fty, def.span)));
                }
                None => defaults.push(None),
            }
        }
        self.ctx.pop();
        self.structs[id as usize].defaults = defaults;
        self.type_env = saved;
        self.source = saved_src;
        self.bind_source(nerr, nwarn, src);
        Ty::Struct(id)
    }

    pub(crate) fn instantiate_enum(&mut self, g: u32, args: Vec<Ty>, span: Span) -> Ty {
        if !self.check_bounds(g, &args, span) {
            return Ty::Unknown;
        }
        if let Some(id) = self.find_instance(g, &args) {
            return Ty::Enum(id);
        }
        if !self.arity_ok(g, &args, span) || !self.check_instance_count(g, &args, span) {
            return Ty::Unknown;
        }
        let GKind::Enum(d) = self.generics[g as usize].kind.clone() else { return Ty::Unknown };
        let src = self.generics[g as usize].source;
        let name = self.instance_name(g, &args);
        let id = self.enums.len() as EnumId;
        let owner = self.module_of_source(src);
        self.enums.push(EnumInfo {
            grows: d.grows.is_some(),
            name: name.clone(),
            variants: Vec::new(),
            methods: Vec::new(),
            ifaces: Vec::new(),
            span: d.span,
            module: owner,
            public: d.public,
        });
        self.generics[g as usize].instances.push((args.clone(), id));
        self.instance_of.insert((true, id), (g, args.clone()));
        let env = self.env_for(g, &args);
        let saved = std::mem::replace(&mut self.type_env, env.clone());
        let (nerr, nwarn) = (self.errors.len(), self.warnings.len());
        let saved_src = std::mem::replace(&mut self.source, src);
        let mut variants = Vec::new();
        for v in &d.variants {
            let fields = v.fields.iter().map(|p| (p.name.text.clone(), self.resolve_type(&p.ty))).collect();
            variants.push(VariantInfo { name: v.name.text.clone(), fields, wraps: v.wraps });
        }
        self.enums[id as usize].variants = variants;
        self.note_outer_enum(id, &d);
        self.check_wraps(id, &d);
        let self_ty = Ty::Enum(id);
        let mut methods = Vec::new();
        for m in &d.methods {
            let fid = self.declare_fn_sig(m, Some(&self_ty));
            methods.push((m.name.text.clone(), fid));
            self.queue.push_back(Pending {
                fid,
                decl: m.clone(),
                self_ty: Some(self_ty.clone()),
                env: env.clone(),
                source: src,
                generic: Some(g),
                label: Some(name.clone()),
            });
        }
        self.enums[id as usize].methods = methods;
        for iname in &d.interfaces {
            if self.mark_saved(&Ty::Enum(id), iname) {
                continue;
            }
            if let Some(Item::Iface(iid)) = self.iface_item(iname) {
                self.check_conformance(Ty::Enum(id), iid, iname.span);
                self.enums[id as usize].ifaces.push(iid);
            } else {
                self.err(Diagnostic::error("A003", format!("'{}' adında bir arayüz yok", iname.text), iname.span));
            }
        }
        self.type_env = saved;
        self.source = saved_src;
        self.bind_source(nerr, nwarn, src);
        Ty::Enum(id)
    }

    /// Yazılı sayının ya da tipsiz `sabit`in değeri.
    fn untyped_int(&self, e: &E) -> Option<i128> {
        match e.kind {
            EK::Int(n) if e.ty == Ty::Int => Some(n as i128),
            _ => self.known_const(e).map(|n| n as i128),
        }
    }

    /// Argümanlardan tip çıkarımı. Dar sayı varsa yazılı sayılar sona kalır, sığdıkları tipi değiştirmez: `f(a, 5)` → `bayt`.
    fn infer_args(&self, tps: &[Name], items: &[(&TypeExpr, &E)], b: &mut [Option<Ty>]) {
        for (p, e) in items.iter().filter(|(_, e)| self.untyped_int(e).is_none() && !self.only_char(e)) {
            self.infer_bind(tps, p, self.declared_ty(e), b);
        }
        for (p, e) in items.iter().filter(|(_, e)| !self.only_char(e)) {
            let Some(n) = self.untyped_int(e) else { continue };
            let at = if let TypeExpr::Named(x) = p { tps.iter().position(|t| t.text == x.text) } else { None };
            let fits = |t: &Ty| matches!(t, Ty::Num(_)) && int_range(t).is_some_and(|(lo, hi)| lo <= n && n <= hi);
            if !at.is_some_and(|i| b[i].as_ref().is_some_and(fits)) {
                self.infer_bind(tps, p, &e.ty, b);
            }
        }
    }

    /// `[a, 5]`: yazılı sayı yanındaki dar tipe sığıyorsa tipi belirlemez (öneri 009, 4.5).
    fn join_items(&self, es: &[E]) -> Ty {
        self.join_typed(es, |x| &x.ty)
    }

    /// `join_items`, ama atamayla bilinen yer (`değişken a: tam? = 3`) yazılmış tipiyle katılır: `[a]` bir `dizi<tam?>`dır.
    fn join_declared(&self, es: &[E]) -> Ty {
        self.join_typed(es, |x| self.declared_ty(x))
    }

    fn join_typed<'e>(&self, es: &'e [E], ty: impl Fn(&'e E) -> &'e Ty) -> Ty {
        if es.iter().any(|x| matches!(x.ty, Ty::Num(_))) {
            let t = join_types(es.iter().filter(|x| self.untyped_int(x).is_none()).map(&ty));
            if let Some((lo, hi)) = int_range(&t)
                && es.iter().filter_map(|x| self.untyped_int(x)).all(|n| lo <= n && n <= hi)
            {
                return t;
            }
        }
        join_types(es.iter().map(ty))
    }

    /// Kalıp tipi `pat` ile gerçek tip `actual` karşılaştırılarak tip parametreleri bağlanır.
    fn infer_bind(&self, tps: &[Name], pat: &TypeExpr, actual: &Ty, b: &mut [Option<Ty>]) {
        match pat {
            TypeExpr::Unit(..) | TypeExpr::Bits(..) | TypeExpr::Len(..) | TypeExpr::Big(..) => {}
            TypeExpr::Named(n) => {
                let Some(i) = tps.iter().position(|t| t.text == n.text) else { return };
                if matches!(actual, Ty::Unknown | Ty::Never | Ty::Nil) || contains_unknown(actual) {
                    return;
                }
                match &b[i] {
                    None => b[i] = Some(actual.clone()),
                    Some(Ty::Int) if *actual == Ty::Float => b[i] = Some(Ty::Float),
                    // `f("x", y)`, `y: metin?`: ortak tip `metin?`.
                    Some(t) if matches!(actual, Ty::Optional(x) if **x == *t) => b[i] = Some(actual.clone()),
                    Some(t) if t.is_integer() && actual.is_integer() => b[i] = crate::dar_sayi::join_int(t, actual).or(b[i].take()),
                    _ => {}
                }
            }
            TypeExpr::Generic(n, args, _) => match (n.text.as_str(), actual) {
                ("dizi", Ty::Array(e, n)) if (args.len() == 1) == (*n == 0) && !args.is_empty() => self.infer_bind(tps, &args[0], e, b),
                ("dilim", Ty::Array(e, _)) if args.len() == 1 => self.infer_bind(tps, &args[0], e, b),
                ("harita", Ty::Map(k, v)) if args.len() == 2 => {
                    self.infer_bind(tps, &args[0], k, b);
                    self.infer_bind(tps, &args[1], v, b);
                }
                (_, Ty::Struct(id)) | (_, Ty::Enum(id)) => {
                    let key = (matches!(actual, Ty::Enum(_)), *id);
                    if let Some((g, targs)) = self.instance_of.get(&key) {
                        if self.generics[*g as usize].name() == n.text {
                            for (p, t) in args.iter().zip(targs) {
                                self.infer_bind(tps, p, t, b);
                            }
                        }
                    }
                }
                _ => {}
            },
            TypeExpr::Optional(p, _) => match actual {
                Ty::Optional(t) => self.infer_bind(tps, p, t, b),
                t => self.infer_bind(tps, p, t, b),
            },
            TypeExpr::Func(ps, r, _) => {
                if let Ty::Func(ft) = actual {
                    for (p, t) in ps.iter().zip(&ft.params) {
                        self.infer_bind(tps, p, t, b);
                    }
                    if let Some(r) = r {
                        self.infer_bind(tps, r, &ft.ret, b);
                    }
                }
            }
        }
    }

    /// Dönüş tipi `ret`, beklenen `x`: `dizi<T>` döndüren çağrı `dizi<tam>?` beklenen yere de konur.
    fn infer_expected(&self, tps: &[Name], ret: &TypeExpr, x: &Ty, b: &mut [Option<Ty>]) {
        let inner = if let (TypeExpr::Generic(..), Ty::Optional(t)) = (ret, x) { t } else { x };
        self.infer_bind(tps, ret, inner, b);
    }

    /// Argümanları parametre sırasına yerleştirir (adlandırılmış argümanlar ada göre).
    /// Her argüman beklenen tip olmadan denetlenir (genel çağrılar için).
    /// `has_default[i]`: o parametre verilmeyebilir (yuvası `None` kalır).
    fn slot_args<'a>(
        &mut self,
        what: &str,
        names: &[String],
        has_default: &[bool],
        slices: &mut [Option<(Ty, crate::dilim::Part)>],
        wants: &[Ty],
        generic: Option<u32>,
        args: &'a [Arg],
        sp: Span,
    ) -> Option<Vec<Option<(E, &'a Arg)>>> {
        let mut slots: Vec<Option<(E, &'a Arg)>> = vec![None; names.len()];
        let mut pos = 0;
        let mut ok = true;
        for a in args {
            let idx = match &a.name {
                Some(n) => match names.iter().position(|x| *x == n.text) {
                    Some(i) => i,
                    None => {
                        self.err(Diagnostic::error("T061", format!("'{what}' için '{}' adında parametre yok", n.text), n.span));
                        ok = false;
                        continue;
                    }
                },
                None => {
                    pos += 1;
                    pos - 1
                }
            };
            let e = match slices.get_mut(idx) {
                // Kısa fonksiyonun parametre tipleri öteki argümanlardan çıkar: en son denetlenir (aşağıda).
                _ if generic.is_some() && wants.is_empty() && is_short(&a.value) => Self::mk(EK::Nil, Ty::Unknown, a.value.span),
                Some(Some(at)) => {
                    let elem = if let Some(Ty::Array(t, _)) = wants.get(idx) { Some(&**t) } else { None };
                    let (e, part) = self.slice_source(&a.value, elem);
                    *at = (e.ty.clone(), part);
                    if is_slice(&e.ty) { Self::slice_view(&e) } else { e }
                }
                _ => self.expr(&a.value, wants.get(idx)),
            };
            if idx >= slots.len() {
                ok = false;
                continue;
            }
            if slots[idx].is_some() {
                self.err(Diagnostic::error("T063", format!("'{}' parametresine iki kez değer verildi", names[idx]), a.value.span));
                ok = false;
                continue;
            }
            slots[idx] = Some((e, a));
        }
        if args.len() > names.len() {
            self.err(Diagnostic::error("T064", format!("'{what}' {} argüman alır, {} verildi", names.len(), args.len()), sp));
            return None;
        }
        let missing: Vec<String> = slots
            .iter()
            .zip(names)
            .enumerate()
            .filter(|(i, (s, _))| s.is_none() && !has_default.get(*i).copied().unwrap_or(false))
            .map(|(_, (_, n))| n.clone())
            .collect();
        if !missing.is_empty() {
            self.err(Diagnostic::error("T065", format!("'{what}' çağrısında eksik argüman: {}", missing.join(", ")), sp));
            return None;
        }
        if !ok {
            return None;
        }
        if let Some(g) = generic.filter(|_| wants.is_empty()) {
            self.late_short_fns(g, &mut slots);
        }
        Some(slots)
    }

    /// Genel çağrıda kısa fonksiyon argümanları (öneri 024): `T` öteki argümanlardan, `U` ifadeden bağlanır.
    fn late_short_fns(&mut self, g: u32, slots: &mut [Option<(E, &Arg)>]) {
        if !slots.iter().flatten().any(|(_, a)| is_short(&a.value)) {
            return;
        }
        let GKind::Fn(d) = self.generics[g as usize].kind.clone() else { return };
        let src = self.generics[g as usize].source;
        let mut b = vec![None; d.type_params.len()];
        let items: Vec<_> = d.params.iter().zip(slots.iter()).filter_map(|(p, s)| Some((&p.ty, s.as_ref()?))).collect();
        let items: Vec<_> = items.into_iter().filter(|(_, s)| !is_short(&s.1.value)).map(|(p, s)| (p, &s.0)).collect();
        self.infer_args(&d.type_params, &items, &mut b);
        for (p, s) in d.params.iter().zip(slots.iter_mut()) {
            if let Some((e, a)) = s.as_mut().filter(|s| is_short(&s.1.value)) {
                *e = self.bind_short(&d.type_params, src, &p.ty, a, &mut b);
            }
        }
    }

    /// `at` kalıbındaki yere verilen kısa fonksiyon: belli tip parametreleriyle denetlenir, ötekiler ondan bağlanır.
    fn bind_short(&mut self, tps: &[Name], src: u32, at: &TypeExpr, a: &Arg, b: &mut [Option<Ty>]) -> E {
        let open: Vec<&str> = tps.iter().zip(b.iter()).filter(|(_, t)| t.is_none()).map(|(n, _)| n.text.as_str()).collect();
        let env = tps.iter().zip(b.iter()).filter_map(|(n, t)| Some((n.text.clone(), t.clone()?))).collect();
        let saved = (std::mem::replace(&mut self.type_env, env), std::mem::replace(&mut self.source, src));
        let mut ty = |t: &TypeExpr| if mentions(t, &open) { Ty::Unknown } else { self.resolve_type(t) };
        let want = if let TypeExpr::Func(ps, r, _) = at {
            let params = ps.iter().map(&mut ty).collect();
            Ty::func(params, r.as_ref().map_or(Ty::Nil, |t| ty(t)))
        } else {
            ty(at)
        };
        (self.type_env, self.source) = saved;
        let e = self.expr(&a.value, Some(&want));
        self.infer_bind(tps, at, &e.ty, b);
        e
    }

    /// Tip parametresi adları: yinelenemez, yerleşik tip adı olamaz (`f<tam>` yerleşik tipi gölgelerdi).
    fn check_type_params(&mut self, tps: &[Name]) {
        for (i, t) in tps.iter().enumerate() {
            if matches!(t.text.as_str(), "tam" | "ondalık" | "para" | "mantık" | "metin" | "yok" | "dizi" | "harita") {
                self.err(
                    Diagnostic::error("T080", format!("'{}' yerleşik bir tip adı; tip parametresi olamaz", t.text), t.span)
                        .suggest("tip parametresine T, U gibi bir ad verin: fonksiyon f<T>(x: T) -> T"),
                );
            } else if tps[..i].iter().any(|p| p.text == t.text) {
                self.err(Diagnostic::error("T080", format!("'{}' tip parametresi iki kez yazılmış", t.text), t.span));
            }
        }
    }

    /// Bağlanamayan tip parametresi varsa hata verir.
    fn finish_bindings(&mut self, g: u32, b: Vec<Option<Ty>>, sp: Span) -> Option<Vec<Ty>> {
        let tps: Vec<String> = self.generics[g as usize].type_params().iter().map(|n| n.text.clone()).collect();
        let name = self.generics[g as usize].name().to_string();
        let missing: Vec<&String> = tps.iter().zip(&b).filter(|(_, x)| x.is_none()).map(|(n, _)| n).collect();
        if !missing.is_empty() {
            let m: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
            self.err(
                Diagnostic::error("T070", format!("'{name}' kullanımında '{}' tipi çıkarılamadı", m.join("', '")), sp)
                    .note("genel tipler argümanlardan ya da beklenen tipten çıkarılır")
                    .suggest(if matches!(self.generics[g as usize].kind, GKind::Enum(_)) {
                        format!("tipi belirtin, örn: değişken x: {name}<tam> = ...")
                    } else {
                        format!("tipi çağrıda yazın, örn: {name}<{}>(...)", vec!["tam"; tps.len()].join(", "))
                    }),
            );
            return None;
        }
        Some(b.into_iter().map(|x| x.unwrap()).collect())
    }

    /// Genel çağrının tipleri argümanlardan, yetmezse beklenen tipten.
    fn infer_call(&mut self, g: u32, d: &FnDecl, es: &[Option<(E, &Arg)>], sp: Span, expect: Option<&Ty>) -> Option<FuncId> {
        let mut b = vec![None; d.type_params.len()];
        let items: Vec<_> = d.params.iter().zip(es).filter_map(|(p, e)| Some((&p.ty, &e.as_ref()?.0))).collect();
        self.infer_args(&d.type_params, &items, &mut b);
        if let (Some(r), Some(x)) = (&d.ret, expect) {
            self.infer_expected(&d.type_params, r, x, &mut b);
        }
        // Argümanlardan birinde zaten hata varsa tip çıkarılamaması onun sonucudur: ikinci hata verme. Hata yoksa bilinmeyen
        // tip boş `[]` ya da `[:]` demektir (`f(kimlik([:]))`): söylenir, yoksa argüman sessizce `yok` olurdu.
        if b.iter().any(|x| x.is_none()) && !self.errors.is_empty() && es.iter().flatten().any(|(e, _)| contains_unknown(&e.ty)) {
            return None;
        }
        let targs = self.finish_bindings(g, b, sp)?;
        self.instantiate_fn(g, targs, sp)
    }

    /// Çağrının kendisi hatalı: argümanlardaki hatalar yine söylensin.
    fn unknown_call(&mut self, args: &[Arg], sp: Span) -> E {
        for a in args {
            let _ = self.expr(&a.value, None);
        }
        Self::mk(EK::Nil, Ty::Unknown, sp)
    }

    /// `f<T>(…)`, `modül.Yapı<T>(…)`: tipleri yazılmış çağrı (öneri 022). `sp`: bütün çağrı, `asp`: `f<T>`.
    fn typed_call(&mut self, callee: &Expr, asp: Span, ts: &[TypeExpr], args: &[Arg], sp: Span) -> E {
        let (name, item) = match &callee.kind {
            ExprKind::Ident(n) if self.lookup_local(n).is_none() => {
                let it = self.find(n);
                if let Some(it) = &it {
                    self.mark_name(n, callee.span, it);
                }
                (n.as_str(), it)
            }
            ExprKind::Field(o, m) => match self.module_alias(o) {
                Some(id) => match self.member(id, m) {
                    Some(it) => (m.text.as_str(), Some(it)),
                    None => return self.unknown_call(args, sp),
                },
                None => (m.text.as_str(), None),
            },
            ExprKind::Ident(n) => (n.as_str(), None),
            _ => unreachable!("çözümleyici yalnız ad verir"),
        };
        let g = match item {
            Some(Item::GenericFn(g) | Item::GenericStruct(g)) => g,
            _ => {
                let value = matches!(&callee.kind, ExprKind::Ident(_)) && self.names_value(callee);
                // Bilinmeyen ad kendi tanısını alır.
                let n = self.errors.len();
                if item.is_none()
                    && !value
                    && !matches!(name, "dizi" | "harita")
                    && self.call(callee, args, sp, None).ty.is_unknown()
                    && self.errors.len() > n
                {
                    return Self::mk(EK::Nil, Ty::Unknown, sp);
                }
                let cut = Span { start: callee.span.end, end: asp.end };
                let d = if value {
                    Diagnostic::error("S019", "karşılaştırmalar zincirlenemez", asp).suggest(
                        "iki karşılaştırmayı 've' ile bağlayın: 0 < x ve x < 10 — ayrı değerlerse ayraç içine alın: (a < b), (c > d)",
                    )
                } else if matches!(name, "dizi" | "harita") && matches!(callee.kind, ExprKind::Ident(_)) {
                    let (t, empty) = if name == "dizi" { ("dizi<tam>", "[]") } else { ("harita<metin, tam>", "[:]") };
                    Diagnostic::error("S025", format!("'{name}' çağrılarak kurulmaz"), asp)
                        .suggest(format!("tipi yazın, değeri boş verin: değişken x: {t} = {empty}"))
                } else if matches!(item, Some(Item::GenericEnum(_) | Item::GenericVariant(..))) {
                    Diagnostic::error("S025", format!("'{name}' için tip çağrıda yazılamaz"), asp)
                        .suggest("tipi değişkende yazın: değişken x: Seçenek<tam> = Seçenek.Durum(...)")
                } else {
                    Diagnostic::error("S025", format!("'{name}' tip argümanı almaz"), cut)
                        .note("tip argümanı yalnız tanımında tip parametresi olan fonksiyon ve yapıda yazılır: fonksiyon f<T>(...)")
                        .fix(cut, "")
                };
                self.err(d);
                return self.unknown_call(args, sp);
            }
        };
        let targs: Vec<Ty> = ts.iter().map(|t| self.resolve_type(t)).collect();
        if targs.iter().any(contains_unknown) {
            return self.unknown_call(args, sp);
        }
        if let GKind::Fn(_) = self.generics[g as usize].kind {
            return self.generic_call(g, targs, args, sp, None);
        }
        match self.instantiate_struct(g, targs, sp) {
            Ty::Struct(id) => self.construct(id, args, sp),
            _ => self.unknown_call(args, sp),
        }
    }

    /// `x: Küme<bayt> = küme([1, 2])`: dizi yalnız yazılı sayılarsa öğe tipini beklenen dar tip belirler (öneri 043).
    /// Boş: tipler argümanlardan çıkarılır.
    fn narrow_targs(&self, d: &FnDecl, args: &[Arg], expect: Option<&Ty>) -> Vec<Ty> {
        fn literal(e: &Expr) -> bool {
            match &e.kind {
                ExprKind::Int(_) | ExprKind::Char(_) => true,
                ExprKind::Unary(_, x) => literal(x),
                _ => false,
            }
        }
        let digits = |a: &Arg| matches!(&a.value.kind, ExprKind::Array(xs) if !xs.is_empty() && xs.iter().all(literal));
        let (Some(r), Some(x), true) = (&d.ret, expect, args.iter().any(digits)) else { return Vec::new() };
        let mut b = vec![None; d.type_params.len()];
        self.infer_expected(&d.type_params, r, x, &mut b);
        let ts: Option<Vec<Ty>> = b.into_iter().collect();
        ts.filter(|ts| ts.iter().any(|t| matches!(t, Ty::Num(_)))).unwrap_or_default()
    }

    /// `given`: çağrıda yazılmış tipler (`f<tam>(…)`); boşsa argümanlardan ve beklenen tipten çıkarılır.
    fn generic_call(&mut self, g: u32, given: Vec<Ty>, args: &[Arg], sp: Span, expect: Option<&Ty>) -> E {
        let GKind::Fn(d) = self.generics[g as usize].kind.clone() else { return Self::mk(EK::Nil, Ty::Unknown, sp) };
        if d.unsafe_ {
            self.need_claim(&format!("'{}' çağrısı", d.name.text), sp);
        }
        let names: Vec<String> = d.params.iter().map(|p| p.name.text.clone()).collect();
        let has_default: Vec<bool> = d.params.iter().map(|p| p.default.is_some()).collect();
        let is_part = |t: &TypeExpr| matches!(t, TypeExpr::Generic(n, xs, _) if n.text == "dilim" && xs.len() == 1);
        let mut cuts: Vec<Option<(Ty, crate::dilim::Part)>> = d.params.iter().map(|p| is_part(&p.ty).then_some((Ty::Nil, None))).collect();
        // Tipler belliyse argümanlar da beklenen tipleriyle denetlenir (`f<tam>([])`).
        let given = if given.is_empty() { self.narrow_targs(&d, args, expect) } else { given };
        let known = !given.is_empty();
        let mut found = None;
        if known {
            found = self.instantiate_fn(g, given, sp);
            if found.is_none() {
                return self.unknown_call(args, sp);
            }
        }
        let wants = found.map_or(Vec::new(), |f| self.sigs[f as usize].params.clone());
        let Some(es) = self.slot_args(&d.name.text, &names, &has_default, &mut cuts, &wants, Some(g), args, sp) else {
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        };
        let fid = match found {
            Some(f) => f,
            None => match self.infer_call(g, &d, &es, sp, expect) {
                Some(f) => f,
                None => return Self::mk(EK::Nil, Ty::Unknown, sp),
            },
        };
        self.mark_args(fid, args);
        let sig = self.sigs[fid as usize].clone();
        let mut out = Vec::new();
        let mut places = Vec::new();
        for (i, (e, t)) in es.into_iter().zip(&sig.params).enumerate() {
            match (e, &sig.defaults.get(i).cloned().flatten()) {
                (Some((e, a)), _) => {
                    // `fonksiyon(T) -> U?`: ifadeden `U` bağlandı, asıl dönüş tipi şimdi belli.
                    let e = if is_short(&a.value) && !e.ty.is_unknown() && e.ty != *t { self.expr(&a.value, Some(t)) } else { e };
                    let want = sig.inout.get(i).copied().unwrap_or(false);
                    let whole = if let (Ty::Array(x, _), true) = (t, is_slice(t)) { Some(Ty::array((**x).clone())) } else { None };
                    let e = if whole.is_some() { Self::slice_view(&e) } else { e };
                    out.push(self.pass_arg(&d.name.text, &names[i], a, e, whole.as_ref().unwrap_or(t), want, &mut places));
                }
                (None, Some(def)) => {
                    // Varsayılan ifadede tip parametreleri bu örneğin tipleridir.
                    let env = self.instance_env(g, fid);
                    let saved = std::mem::replace(&mut self.type_env, env);
                    let owner = self.module_of_source(self.generics[g as usize].source);
                    let e = self.expand_default(owner, &d.name.text, &names, i, def, t, sp);
                    self.type_env = saved;
                    out.push(e);
                }
                (None, None) => out.push(Self::mk(EK::Nil, Ty::Unknown, sp)),
            }
        }
        let refs: Vec<(&E, Span)> = places.iter().map(|(e, s): &(E, Span)| (e, *s)).collect();
        self.check_inout_overlap(&refs);
        let (from, parts) = cuts.into_iter().map(|c| c.unwrap_or((Ty::Nil, None))).unzip::<_, _, Vec<_>, Vec<_>>();
        self.finish_slices(&mut out, &sig.params, &sig.inout, &from, parts, sp);
        Self::mk(EK::Call(fid, out), sig.ret, sp)
    }

    /// Genel yapı oluşturma: `Kutu(5)` → Kutu<tam>
    fn generic_construct(&mut self, g: u32, args: &[Arg], sp: Span, expect: Option<&Ty>) -> E {
        if let Some(Ty::Struct(id)) = expect {
            if self.instance_of.get(&(false, *id)).is_some_and(|x| x.0 == g) {
                return self.construct(*id, args, sp);
            }
        }
        let GKind::Struct(d) = self.generics[g as usize].kind.clone() else { return Self::mk(EK::Nil, Ty::Unknown, sp) };
        // Varsayılanı olmayan alanlar zorunlu; tip çıkarımı verilen alanlardan.
        let mut b = vec![None; d.type_params.len()];
        let (mut seen, mut late) = (Vec::new(), Vec::new());
        let mut pos = 0;
        for a in args {
            let idx = match &a.name {
                Some(n) => d.fields.iter().position(|f| f.name.text == n.text),
                None => {
                    pos += 1;
                    Some(pos - 1)
                }
            };
            match idx.and_then(|i| d.fields.get(i)) {
                Some(f) if is_short(&a.value) => late.push((&f.ty, a)),
                Some(f) => seen.push((&f.ty, self.expr(&a.value, None))),
                None => {}
            }
        }
        self.infer_args(&d.type_params, &seen.iter().map(|(t, e)| (*t, e)).collect::<Vec<_>>(), &mut b);
        let src = self.generics[g as usize].source;
        // Argümandaki hata söylendi: tipin çıkarılamaması onun sonucudur.
        let failed = !self.errors.is_empty() && seen.iter().any(|(_, e)| e.ty.is_unknown());
        if failed || late.into_iter().any(|(t, a)| self.bind_short(&d.type_params, src, t, a, &mut b).ty.is_unknown()) {
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        let Some(targs) = self.finish_bindings(g, b, sp) else { return Self::mk(EK::Nil, Ty::Unknown, sp) };
        let Ty::Struct(id) = self.instantiate_struct(g, targs, sp) else { return Self::mk(EK::Nil, Ty::Unknown, sp) };
        self.construct(id, args, sp)
    }

    /// Genel çeşit durumu: `Var(5)` → Seçenek<tam>.Var
    fn generic_variant(&mut self, g: u32, tag: u32, args: Option<&[Arg]>, sp: Span, expect: Option<&Ty>) -> E {
        let eid = match expect {
            Some(Ty::Enum(id)) if self.instance_of.get(&(true, *id)).is_some_and(|x| x.0 == g) => Some(*id),
            Some(Ty::Optional(inner)) => match &**inner {
                Ty::Enum(id) if self.instance_of.get(&(true, *id)).is_some_and(|x| x.0 == g) => Some(*id),
                _ => None,
            },
            _ => None,
        };
        let eid = match eid {
            Some(id) => id,
            None => {
                let GKind::Enum(d) = self.generics[g as usize].kind.clone() else { return Self::mk(EK::Nil, Ty::Unknown, sp) };
                let v = &d.variants[tag as usize];
                let mut b = vec![None; d.type_params.len()];
                let (mut seen, mut late) = (Vec::new(), Vec::new());
                if let Some(args) = args {
                    for (i, a) in args.iter().enumerate() {
                        let idx = match &a.name {
                            Some(n) => v.fields.iter().position(|f| f.name.text == n.text),
                            None => Some(i),
                        };
                        match idx.and_then(|i| v.fields.get(i)) {
                            Some(f) if is_short(&a.value) => late.push((&f.ty, a)),
                            Some(f) => seen.push((&f.ty, self.expr(&a.value, None))),
                            None => {}
                        }
                    }
                }
                self.infer_args(&d.type_params, &seen.iter().map(|(t, e)| (*t, e)).collect::<Vec<_>>(), &mut b);
                let src = self.generics[g as usize].source;
                // Argümandaki hata söylendi: tipin çıkarılamaması onun sonucudur.
                let failed = !self.errors.is_empty() && seen.iter().any(|(_, e)| e.ty.is_unknown());
                if failed || late.into_iter().any(|(t, a)| self.bind_short(&d.type_params, src, t, a, &mut b).ty.is_unknown()) {
                    return Self::mk(EK::Nil, Ty::Unknown, sp);
                }
                let Some(targs) = self.finish_bindings(g, b, sp) else { return Self::mk(EK::Nil, Ty::Unknown, sp) };
                match self.instantiate_enum(g, targs, sp) {
                    Ty::Enum(id) => id,
                    _ => return Self::mk(EK::Nil, Ty::Unknown, sp),
                }
            }
        };
        match args {
            Some(a) => self.construct_variant(eid, tag, a, sp),
            None => self.variant_value(eid, tag, sp),
        }
    }

    fn declare_item(&mut self, name: &Name, item: Item) -> bool {
        if BUILTIN_TYPES.contains(&name.text.as_str()) {
            self.err(
                Diagnostic::error("A004", format!("'{}' yerleşik bir tip adıdır, yeniden tanımlanamaz", name.text), name.span)
                    .suggest(format!("farklı bir ad seçin, örn. '{}1'", name.text)),
            );
            return false;
        }
        if self.alias_target(&name.text).is_some() {
            self.err(
                Diagnostic::error("A002", format!("'{}' bu dosyada bir modülün erişim adı", name.text), name.span)
                    .label("ikinci tanım")
                    .suggest("tanıma başka bir ad verin ya da modülü 'kullan ... olarak başkaAd' ile alın"),
            );
            return false;
        }
        if let Some(old) = self.own_items().get(&name.text).cloned() {
            if self.repl || matches!(old, Item::Variant(..)) {
                if let (Item::Variant(eid, _), false, Item::Func(_) | Item::GenericFn(_) | Item::Global(_)) = (&old, self.repl, &item) {
                    self.warn_variant_shadow(name, *eid);
                }
                self.own_items_mut().insert(name.text.clone(), item);
                return true;
            }
            self.err(Diagnostic::error("A002", format!("'{}' zaten tanımlı", name.text), name.span).label("ikinci tanım"));
            return false;
        }
        self.own_items_mut().insert(name.text.clone(), item);
        true
    }

    /// Fonksiyon/değişken bir çeşit durumuyla aynı adı taşıyor: yalın ad artık tanımı gösterir.
    fn warn_variant_shadow(&mut self, name: &Name, eid: EnumId) {
        if self.enums[eid as usize].module != self.cur() {
            return;
        }
        let en = self.enums[eid as usize].name.clone();
        let n = &name.text;
        self.warnings.push(
            Diagnostic::warning("U005", format!("'{n}' adı '{en}.{n}' durumunu gölgeliyor"), name.span)
                .note(format!("yalın '{n}' artık bu tanımı gösterir"))
                .suggest(format!("durum için '{en}.{n}' yazın ya da farklı bir ad seçin")),
        );
    }

    /// Yalın durum adını çözer: aynı ad birden çok çeşitte varsa beklenen tipe bakılır,
    /// bağlam yoksa belirsizlik hatası verilir.
    fn pick_variant(&mut self, name: &str, eid: EnumId, tag: u32, expect: Option<&Ty>, sp: Span) -> (EnumId, u32) {
        // Beklenen tipin gösterdiği başka modül durumu seçilmiş gelir (`expected_case`); burada yalnız bu dosyanın ve giriş modülünün
        // çeşitleri aranır (öneri 002, 4.3; öneri 046).
        let cur = self.cur();
        if !matches!(self.enums[eid as usize].module, m if m == cur || m == PRELUDE) {
            return (eid, tag);
        }
        let cands: Vec<(EnumId, u32)> = self
            .variant_names
            .get(name)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|(e, _)| matches!(self.enums[*e as usize].module, m if m == cur || m == PRELUDE))
            .collect();
        if cands.len() <= 1 {
            return (eid, tag);
        }
        let want = match expect {
            Some(Ty::Enum(e)) => Some(*e),
            Some(Ty::Optional(inner)) => match &**inner {
                Ty::Enum(e) => Some(*e),
                _ => None,
            },
            _ => None,
        };
        if let Some(c) = want.and_then(|w| cands.iter().find(|(e, _)| *e == w)) {
            return *c;
        }
        let own: Vec<&(EnumId, u32)> = cands.iter().filter(|(e, _)| self.enums[*e as usize].module == cur).collect();
        if own.len() == 1 {
            return *own[0];
        }
        let opts: Vec<String> = cands.iter().map(|(e, _)| format!("{}.{name}", self.enums[*e as usize].name)).collect();
        self.err(
            Diagnostic::error("T078", format!("'{name}' birden çok çeşitte tanımlı: {}", opts.join(", ")), sp)
                .suggest(format!("hangisi olduğunu yazın: {}", opts[0])),
        );
        (eid, tag)
    }

    fn declare_fn_sig(&mut self, d: &FnDecl, self_ty: Option<&Ty>) -> FuncId {
        self.note_params(self.sigs.len() as FuncId, d);
        let mut params = Vec::new();
        let mut names = Vec::new();
        if let Some(st) = self_ty {
            if d.has_self {
                params.push(st.clone());
                names.push("öz".to_string());
            }
        }
        let mut inout = Vec::new();
        if self_ty.is_some() && d.has_self {
            inout.push(d.self_inout);
        }
        for p in &d.params {
            if names.contains(&p.name.text) {
                self.err(Diagnostic::error("A002", format!("'{}' parametresi iki kez yazılmış", p.name.text), p.name.span));
            }
            params.push(self.param_type(&p.ty));
            names.push(p.name.text.clone());
            inout.push(p.inout);
            if p.inout && p.default.is_some() {
                self.inout_not_here(p.name.span, "varsayılan değeri olan parametre ('değiştir' bir yer ister)");
            }
        }
        let mut ret = d.ret.as_ref().map_or(Ty::Nil, |t| self.owner_type(t));
        let throws = d.throws.as_ref().map(|t| self.resolve_type(t));
        if let Some(h) = &throws {
            ret = self.result_ty(ret, h.clone(), d.name.span);
        }
        let mut defaults: Vec<Option<Expr>> = vec![None; params.len() - d.params.len()];
        defaults.extend(d.params.iter().map(|p| p.default.clone()));
        let fid = self.funcs.len() as FuncId;
        self.funcs.push(None);
        let two_channel = throws.is_some();
        let module = self.cur();
        let mut sig = FnSig {
            name: d.name.text.clone(),
            param_names: names,
            params,
            ret,
            defaults,
            throws,
            two_channel,
            module,
            public: d.public,
            inout,
            unsafe_: d.unsafe_,
        };
        sig.add_slice_params();
        self.sigs.push(sig);
        self.note_moved(fid, d);
        fid
    }

    // =====================================================================
    // Hata modeli (belgeler/oneriler/001-hata-modeli.md)
    // =====================================================================

    /// Yerleşik `Sonuç<T, H>` örneği (giriş modülünde tanımlı).
    fn result_ty(&mut self, ok: Ty, h: Ty, sp: Span) -> Ty {
        match self.prelude_item("Sonuç") {
            Some(Item::GenericEnum(g)) => self.instantiate_enum(g, vec![ok, h], sp),
            _ => Ty::Unknown,
        }
    }

    /// Tip bir `Sonuç<T, H>` örneği mi? (çeşit, T, H)
    pub(crate) fn result_parts(&self, t: &Ty) -> Option<(EnumId, Ty, Ty)> {
        let Ty::Enum(eid) = t else { return None };
        let (g, args) = self.instance_of.get(&(true, *eid))?;
        match self.prelude_item("Sonuç") {
            Some(Item::GenericEnum(sg)) if sg == *g && args.len() == 2 => Some((*eid, args[0].clone(), args[1].clone())),
            _ => None,
        }
    }

    /// `fırlatır H`: H genel `Hata` ya da `HataTürü` arayüzünü uygulayan bir yapı olmalı.
    fn check_error_type(&mut self, h: &Ty, sp: Span) {
        if self.is_unique(h) {
            self.err(Diagnostic::error("T086", "kopyasız tip hata tipi olamaz", sp).note("hata, iletilirken kopyalanabilir"));
        }
        let iface = match self.prelude_item("HataTürü") {
            Some(Item::Iface(i)) => Some(i),
            _ => None,
        };
        let ok = match h {
            Ty::Unknown | Ty::Struct(HATA_STRUCT) => true,
            Ty::Struct(sid) => iface.is_some_and(|i| self.structs[*sid as usize].ifaces.contains(&i)),
            Ty::Enum(eid) => iface.is_some_and(|i| self.enums[*eid as usize].ifaces.contains(&i)),
            _ => false,
        };
        if !ok {
            let t = self.tn(h);
            let mut d = Diagnostic::error("T086", format!("'{t}' hata tipi olarak kullanılamaz"), sp)
                .note("hata tipi 'HataTürü' arayüzünü uygulamalı: her hata Türkçe bir açıklama verebilmeli");
            d = if matches!(h, Ty::Struct(_) | Ty::Enum(_)) {
                let k = if matches!(h, Ty::Struct(_)) { "yapı" } else { "çeşit" };
                d.suggest(format!("{k} {t} uygula HataTürü ... fonksiyon mesaj(öz) -> metin ... son"))
            } else {
                d.suggest("genel hata için: fırlatır Hata")
            };
            self.err(d);
        }
    }

    /// Hata değerinin Türkçe açıklaması (`mesaj()` yöntemi ya da Hata'nın alanı).
    fn error_message_expr(&mut self, e: E, sp: Span) -> Option<E> {
        match &e.ty {
            Ty::Struct(HATA_STRUCT) => Some(Self::mk(EK::Field(Box::new(e), 0), Ty::Str, sp)),
            Ty::Struct(_) | Ty::Enum(_) => {
                let methods = match &e.ty {
                    Ty::Struct(sid) => &self.structs[*sid as usize].methods,
                    Ty::Enum(eid) => &self.enums[*eid as usize].methods,
                    _ => unreachable!(),
                };
                let fid = methods.iter().find(|(n, _)| n == "mesaj").map(|m| m.1)?;
                (self.sigs[fid as usize].ret == Ty::Str && self.sigs[fid as usize].params.len() == 1)
                    .then(|| Self::mk(EK::Call(fid, vec![e]), Ty::Str, sp))
            }
            _ => None,
        }
    }

    /// `IzBasla(hata, taze)`: taze kurulan değer başka yerden görülemez, sanal makine onu kopyalamadan izler.
    fn start_trace(&self, h: E, t: Ty, sp: Span) -> E {
        let fresh = match &h.kind {
            EK::NewStruct(..) => true,
            EK::NewVariant(_, _, xs) => !xs.is_empty(),
            EK::Call(f, _) => self.hata_wrappers.values().any(|w| w == f),
            _ => false,
        };
        Self::mk(EK::Native(Native::IzBasla as u16, vec![h, Self::mk(EK::Bool(fresh), Ty::Bool, sp)]), t, sp)
    }

    /// Tipli hata olabilir mi: `mesaj(öz) -> metin` yöntemli yapı ya da çeşit (Hata'nın kendisi değil).
    pub fn is_error_type(&self, t: &Ty) -> bool {
        let methods = match t {
            Ty::Struct(sid) if *sid != HATA_STRUCT => &self.structs[*sid as usize].methods,
            Ty::Enum(eid) => &self.enums[*eid as usize].methods,
            _ => return false,
        };
        methods.iter().any(|(n, f)| n == "mesaj" && self.sigs[*f as usize].ret == Ty::Str && self.sigs[*f as usize].params.len() == 1)
    }

    /// Yalnız mesajlı genel Hata (asıl tip yok).
    fn plain_hata(m: E, sp: Span) -> E {
        let nil = Self::mk(EK::Nil, Ty::Unknown, sp);
        Self::mk(EK::NewStruct(HATA_STRUCT, vec![m, nil.clone(), nil]), Ty::Struct(HATA_STRUCT), sp)
    }

    /// `t` tipli hatayı genel Hata'ya çeviren fonksiyon: mesaj, asıl değer ve neden (sarar durumunun
    /// taşıdığı hata, o da Hata'ya çevrilerek). Tip başına bir kez üretilir; özyinelemeli tipler için
    /// kimlik önce kaydedilir.
    fn hata_wrapper(&mut self, t: &Ty) -> FuncId {
        if let Some(&f) = self.hata_wrappers.get(t) {
            return f;
        }
        let sp = Span::default();
        let hata = Ty::Struct(HATA_STRUCT);
        let opt = Ty::Optional(Rc::new(hata.clone()));
        let fid = self.funcs.len() as FuncId;
        let name = format!("{} → Hata", self.tn(t));
        self.funcs.push(None);
        self.sigs.push(FnSig {
            name: name.clone(),
            param_names: vec!["h".into()],
            params: vec![t.clone()],
            ret: hata.clone(),
            defaults: vec![None],
            throws: None,
            two_channel: false,
            module: PRELUDE,
            public: true,
            inout: vec![false],
            unsafe_: false,
        });
        self.hata_wrappers.insert(t.clone(), fid);
        let x = Self::mk(EK::Local(0), t.clone(), sp);
        let msg = self.error_message_expr(x.clone(), sp).unwrap_or_else(|| Self::mk(EK::Str("".into()), Ty::Str, sp));
        // Yereller: 0 = h, 1 = neden, 2 = eşle geçicisi, 3.. = sarılan alanlar.
        let mut body = vec![S::Let(1, Self::mk(EK::Nil, opt.clone(), sp))];
        let mut num_locals = 3;
        if let Ty::Enum(eid) = t {
            let vs = self.enums[*eid as usize].variants.clone();
            let mut arms = Vec::new();
            for (k, v) in vs.iter().enumerate() {
                if !v.wraps || v.fields.len() != 1 {
                    continue;
                }
                let fty = v.fields[0].1.clone();
                let l = num_locals;
                let fe = Self::mk(EK::Local(l), fty.clone(), sp);
                let inner = if fty == hata {
                    fe
                } else if self.is_error_type(&fty) {
                    let w = self.hata_wrapper(&fty);
                    Self::mk(EK::Call(w, vec![fe]), hata.clone(), sp)
                } else {
                    continue;
                };
                num_locals += 1;
                let val = self.coerce(inner, &opt, sp);
                arms.push((vec![IrPat::Variant(k as u32, vec![(0, l)])], vec![S::SetLocal(1, val)]));
            }
            if !arms.is_empty() {
                body.push(S::Match { subject: x.clone(), tmp: 2, arms, default: Some(Vec::new()), exhaustive: false });
            }
        }
        let fields = vec![msg, Self::mk(EK::Upcast(Box::new(x)), Ty::Unknown, sp), Self::mk(EK::Local(1), opt, sp)];
        body.push(S::Return(Some(Self::mk(EK::NewStruct(HATA_STRUCT, fields), hata.clone(), sp))));
        self.funcs[fid as usize] =
            Some(IrFunc { name, num_params: 1, num_locals, captures: Vec::new(), body, ret: hata, span: sp, source: self.source });
        fid
    }

    /// `sarar` durumları: tek alanlı olmalı, aynı hata tipini iki durum saramaz (tanım yerinde denetlenir).
    fn check_wraps(&mut self, eid: EnumId, d: &EnumDecl) {
        let vs = self.enums[eid as usize].variants.clone();
        for (i, v) in vs.iter().enumerate() {
            if !v.wraps {
                continue;
            }
            let span = d.variants.iter().find(|x| x.name.text == v.name).map_or(d.span, |x| x.name.span);
            if v.fields.len() != 1 {
                self.err(
                    Diagnostic::error("T087", format!("'sarar' durumu '{}' tek alanlı olmalı", v.name), span)
                        .note("sarılan hata bu alanda durur")
                        .suggest(format!("sarar {}(hata: DosyaHatası)", v.name)),
                );
                continue;
            }
            if let Some(o) = vs[..i].iter().find(|o| o.wraps && o.fields.len() == 1 && o.fields[0].1 == v.fields[0].1) {
                let t = self.tn(&v.fields[0].1);
                self.err(
                    Diagnostic::error("T087", format!("'{t}' hatasını iki durum sarıyor: '{}' ve '{}'", o.name, v.name), span)
                        .note("'dene' bir hatayı hangi duruma saracağını tek anlamlı bilmeli")
                        .suggest("birindeki 'sarar' kelimesini kaldırın"),
                );
            }
        }
    }

    /// Hata değerini hedef hata tipine çevirir (`dene`, `fırlat`; öneri 001, 4.6).
    fn convert_err(&mut self, e: E, to: &Ty, sp: Span) -> E {
        if e.ty.is_unknown() || to.is_unknown() || e.ty == Ty::Never {
            return e;
        }
        if self.assignable(&e.ty, to) {
            return self.coerce(e, to, sp);
        }
        if let Ty::Enum(eid) = to {
            let tag = self.enums[*eid as usize].variants.iter().position(|v| v.wraps && v.fields.len() == 1 && v.fields[0].1 == e.ty);
            if let Some(tag) = tag {
                return Self::mk(EK::NewVariant(*eid, tag as u32, vec![e]), to.clone(), sp);
            }
        }
        if *to == Ty::Struct(HATA_STRUCT) {
            let from = e.ty.clone();
            if from == Ty::Str {
                return Self::plain_hata(e, sp);
            }
            if self.is_error_type(&from) {
                let w = self.hata_wrapper(&from);
                return Self::mk(EK::Call(w, vec![e]), Ty::Struct(HATA_STRUCT), sp);
            }
            let a = self.tn(&from);
            self.err(
                Diagnostic::error("T081", format!("'{a}' hata olarak iletilemez"), sp)
                    .note("hata tipinin mesaj(öz) -> metin yöntemi olmalı"),
            );
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        let (a, b) = (self.tn(&e.ty), self.tn(to));
        self.err(
            Diagnostic::error("T081", format!("'{a}' hatası '{b}' hatasına dönüştürülemez"), sp)
                .note(format!("bu fonksiyon 'fırlatır {b}' diye bildirilmiş"))
                .suggest(format!("hatayı çevirin: ... yakala h => fırlat {b}(...) — ya da imzayı 'fırlatır Hata' yapın")),
        );
        Self::mk(EK::Nil, Ty::Unknown, sp)
    }

    /// Hatalı sonucun yukarı iletilmesi: fonksiyondan `Hatalı(h)` ile dön; en dış düzeyde programı
    /// hatayla bitir. Hata değeri `err` (kaynak hata tipinde).
    fn propagate(&mut self, err: E, sp: Span) -> S {
        let cx = self.ctx.last().unwrap();
        let (throws, ret, is_main) = (cx.throws.clone(), cx.ret.clone(), cx.is_main);
        let to = match (throws, is_main) {
            (Some((_, h)), _) => h,
            (None, true) => Ty::Struct(HATA_STRUCT),
            _ => return S::Expr(Self::mk(EK::Nil, Ty::Unknown, sp)),
        };
        let conv = self.convert_err(err.clone(), &to, sp);
        let c = self.new_local();
        let cv = Self::mk(EK::Local(c), to, sp);
        // Dönen, izin bağlandığı oluşumdur (`IzBasla` gibi).
        let trace = S::SetLocal(c, Self::mk(EK::Native(Native::IzEkle as u16, vec![err, cv.clone()]), cv.ty.clone(), sp));
        let exit = if is_main && self.ctx.last().unwrap().throws.is_none() {
            S::Expr(Self::mk(EK::Native(Native::AnaHata as u16, vec![cv]), Ty::Never, sp))
        } else {
            S::Return(Some(self.result_value(&ret, 1, cv, sp)))
        };
        let mut b = vec![S::Let(c, conv), trace];
        b.extend(self.open_tasks(0));
        b.push(exit);
        S::Block(b)
    }

    /// `Tamam(x)` (tag 0) ya da `Hatalı(h)` (tag 1) değeri.
    fn result_value(&self, res: &Ty, tag: u32, v: E, sp: Span) -> E {
        match res {
            Ty::Enum(eid) => Self::mk(EK::NewVariant(*eid, tag, vec![v]), res.clone(), sp),
            _ => Self::mk(EK::Nil, Ty::Unknown, sp),
        }
    }

    /// Hatalı fonksiyon bağlamını kurar; başarı tipini döndürür (hatalı değilse dönüş tipi).
    fn enter_throws(&mut self, sig: &FnSig, d: &FnDecl) -> Ty {
        let Some(h) = &sig.throws else { return sig.ret.clone() };
        let sp = d.throws.as_ref().map_or(d.name.span, |t| t.span());
        self.check_error_type(h, sp);
        let ok = self.result_parts(&sig.ret).map_or(Ty::Unknown, |(_, ok, _)| ok);
        self.ctx.last_mut().unwrap().throws = Some((ok.clone(), h.clone()));
        ok
    }

    /// Başarıda değer vermeyen hatalı fonksiyon sona ulaşırsa `Tamam(yok)` döner.
    fn implicit_ok_return(&mut self, ret: &Ty, ok: &Ty, body: &mut Vec<S>) {
        if self.ctx.last().unwrap().throws.is_some() && *ok == Ty::Nil && !returns(body) {
            let v = self.result_value(ret, 0, Self::mk(EK::Nil, Ty::Nil, Span::default()), Span::default());
            body.push(S::Return(Some(v)));
        }
    }

    /// Sonuç tipindeki değeri açar: Tamam ise değer, Hatalı ise hata iletilir.
    fn open_result(&mut self, e: E, opened: &mut bool) -> E {
        let Some((_, ok, h)) = self.result_parts(&e.ty) else { return e };
        *opened = true;
        let sp = e.span;
        if self.is_two_channel(&e) {
            let v = self.new_local();
            let on_err = self.propagate(Self::mk(EK::Local(v), h, sp), sp);
            let split = S::CallSplit { call: e, val: v, ok: Vec::new(), err: vec![on_err], cold: true };
            return Self::mk(EK::Seq(vec![split], Box::new(Self::mk(EK::Local(v), ok.clone(), sp))), ok, sp);
        }
        let rty = e.ty.clone();
        let tmp = self.new_local();
        let tmp2 = self.new_local();
        let errl = self.new_local();
        let on_err = self.propagate(Self::mk(EK::Local(errl), h, sp), sp);
        let m = S::Match {
            subject: Self::mk(EK::Local(tmp), rty.clone(), sp),
            tmp: tmp2,
            arms: vec![(vec![IrPat::Variant(1, vec![(0, errl)])], vec![on_err])],
            default: Some(Vec::new()),
            exhaustive: false,
        };
        let val = Self::mk(EK::VariantField(Box::new(Self::mk(EK::Local(tmp), rty, sp)), 0, 0), ok.clone(), sp);
        Self::mk(EK::Seq(vec![S::Let(tmp, e), m], Box::new(val)), ok, sp)
    }

    /// İki kanallı (hatalı, doğrudan) çağrı mı?
    fn is_two_channel(&self, e: &E) -> bool {
        match e.kind {
            EK::Call(fid, _) => self.sigs[fid as usize].two_channel,
            EK::Native(id, _) => imzalar::throws_id(id),
            _ => false,
        }
    }

    /// Yerleşiğin çağıranın gördüğü dönüş tipi: hata verebiliyorsa `Sonuç<ret, H>`.
    fn native_ret(&mut self, n: Native, ret: Ty) -> Ty {
        let Some(h) = imzalar::throws(n) else { return ret };
        // Hata tipi önce giriş modülünde, sonra yerleşiğin ait olduğu modülde (AğHatası → web) aranır;
        // kimliği VM'e tabloyla geçer, çalışma anında adla aranmaz (öneri 001 uygulama turu #5).
        let item = self.prelude_item(h).or_else(|| (!imzalar::owner(n).is_empty()).then(|| self.own_items().get(h).cloned()).flatten());
        match item {
            Some(Item::Enum(eid)) => {
                self.native_errors.insert(h, eid);
                let h = Ty::Enum(eid);
                self.result_ty(ret, h, Span::default())
            }
            _ => Ty::Unknown,
        }
    }

    /// Hatalı fonksiyonun değer olarak kullanımı: `Sonuç` nesnesi döndüren uyarlayıcı (öneri 001, 4.3).
    fn value_adapter(&mut self, f: FuncId) -> FuncId {
        if let Some(&a) = self.adapters.get(&f) {
            return a;
        }
        let s = self.sigs[f as usize].clone();
        let n = s.params.len() as u32;
        let args = (0..n).map(|i| Self::mk(EK::Local(i), s.params[i as usize].clone(), Span::default())).collect();
        let call = Self::mk(EK::Call(f, args), s.ret.clone(), Span::default());
        let fid = self.funcs.len() as FuncId;
        self.funcs.push(Some(IrFunc {
            name: s.name.clone(),
            num_params: n,
            num_locals: n,
            captures: Vec::new(),
            body: vec![S::Return(Some(call))],
            ret: s.ret.clone(),
            span: Span::default(),
            source: self.source,
        }));
        self.sigs.push(FnSig { two_channel: false, ..s });
        self.adapters.insert(f, fid);
        fid
    }

    /// Ad bir değer mi (yerel ya da küresel), yoksa tip/çeşit adı mı?
    fn names_value(&mut self, x: &Expr) -> bool {
        match &x.kind {
            ExprKind::Ident(n) => self.lookup_local(n).is_some() || matches!(self.find(n), Some(Item::Global(_))),
            ExprKind::Field(o, _) => self.names_value(o),
            _ => true,
        }
    }

    /// `dene` işleneni: sonek zincirinin her halkası (alıcı) açılır; argümanlara dokunulmaz.
    /// `expect`: zincirin sonunda beklenen başarı tipi.
    fn dene_chain(&mut self, x: &Expr, expect: Option<&Ty>, opened: &mut bool) -> E {
        match &x.kind {
            ExprKind::Call(callee, args) => {
                if let ExprKind::Field(obj, m) = &callee.kind {
                    // `dene g.sonuç()`: g görev; alıcı olarak açılmaz.
                    let task = matches!(&obj.kind, ExprKind::Ident(n) if self.lookup_local(n).is_some_and(|v| v.task.is_some()));
                    if !task && self.names_value(obj) {
                        let o = self.dene_chain(obj, None, opened);
                        let o = self.open_result(o, opened);
                        return self.method_call_on(o, m, args, x.span);
                    }
                }
                self.expr_void_ok(x, expect)
            }
            ExprKind::Field(obj, name) if self.names_value(obj) => {
                let o = self.dene_chain(obj, None, opened);
                let o = self.open_result(o, opened);
                self.field_on(o, name, x.span)
            }
            ExprKind::Paren(inner) => self.dene_chain(inner, expect, opened),
            _ => self.expr_void_ok(x, None),
        }
    }

    fn try_expr(&mut self, x: &Expr, sp: Span, expect: Option<&Ty>) -> E {
        let cx = self.ctx.last().unwrap();
        if cx.throws.is_none() && !cx.is_main {
            self.err(
                Diagnostic::error("T082", "'dene' yalnız hata döndürebilen fonksiyonda kullanılabilir", sp)
                    .note("'dene', hatayı bu fonksiyonu çağırana iletir")
                    .suggest("imzaya hata tipi ekleyin: fonksiyon f(...) -> T fırlatır Hata — ya da hatayı yerinde ele alın: ... yakala h => ..."),
            );
            self.expr_void_ok(x, None);
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        let mut opened = false;
        let e = self.dene_chain(x, expect, &mut opened);
        let e = self.open_result(e, &mut opened);
        if !opened && !contains_unknown(&e.ty) {
            let t = self.tn(&e.ty);
            self.err(
                Diagnostic::error("T085", "gereksiz 'dene': bu ifade hata döndürmüyor", sp)
                    .label(format!("'{t}' tipinde"))
                    .suggest("'dene' kelimesini silin"),
            );
        }
        e
    }

    /// `x yakala h => ...` / kollu biçim (öneri 001, 4.4 b).
    /// `discard`: değer kullanılmıyor (deyim); başarı değeri atılır, kollar eylem olabilir.
    /// `expect`: beklenen tip. Bir kol `yok` veriyorsa ve beklenen tip `T?` ya da yazılmamışsa ifade `T?` olur
    /// (öneri 004; Swift `try?`, Rust `.ok()`): `değişken n = m.tam() yakala _ => yok`.
    fn catch_expr(&mut self, c: &CatchExpr, sp: Span, discard: bool, expect: Option<&Ty>) -> E {
        // `yok` veren kolla `T?` beklenirken işlemin kendisi `T` verir.
        let want = match expect {
            // Çağrı dışında (değer veren koşul) beklenen tip sonucun kendisidir.
            _ if !is_call(&c.subject) => None,
            Some(Ty::Optional(t)) if catch_nil_arm(c).is_some() => Some(&**t),
            t => t,
        };
        let s = self.expr(&c.subject, want);
        let Some((_, ok, h)) = self.result_parts(&s.ty) else {
            if !contains_unknown(&s.ty) {
                let t = self.tn(&s.ty);
                self.err(
                    Diagnostic::error("T083", "'yakala' yalnız hata döndürebilen bir işlemin sonucunda kullanılabilir", c.subject.span)
                        .label(format!("'{t}' tipinde"))
                        .note("eski blok biçimi satır başında yalnız 'dene' ile başlar: dene ... yakala hata ... son"),
                );
            }
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        };
        // A1: `yakala Boş => 0` durum ayırmaz; `Boş` her hatayı tutan ad olurdu.
        if let (Some(n), Some(_)) = (&c.var, &c.single) {
            self.case_binding_error(n, &h, None);
        }
        let rty = s.ty.clone();
        let ok = if discard { Ty::Nil } else { ok };
        // Öneri 004: başarı değeri `T?`ye sarılır, `yok` kolu doğrudan atanır.
        let nil_arm = if matches!(ok, Ty::Nil | Ty::Optional(_)) || contains_unknown(&ok) { None } else { catch_nil_arm(c) };
        // Beklenen tip başarı tipinden başkaysa (`metin` yerde `tam()`) genişler; uyuşmazlığı olağan tanı söyler.
        let widen = nil_arm.is_some()
            && match expect {
                None | Some(Ty::Optional(_) | Ty::Unknown) => true,
                Some(t) => *t != ok && !(*t == Ty::Float && ok == Ty::Int),
            };
        // C7 (T1): `yok` kolu `yok` alamayan beklenen tipe giriyor. Tek, yerinde tanı; kolun ve sonucun ardıl
        // uyuşmazlıkları çıkmasın diye ifade içte genişletilir, tipi bilinmez sayılır.
        let plain_target = match (nil_arm, expect) {
            (Some(at), Some(t)) if !widen => Some((at, t.clone())),
            _ => None,
        };
        if let Some((at, t)) = &plain_target {
            let tn = self.tn(t);
            let sample = match t {
                Ty::Int => "0",
                Ty::Float => "0.0",
                Ty::Str => "\"\"",
                Ty::Bool => "yanlış",
                _ => "…",
            };
            self.err(
                Diagnostic::error("T002", format!("'yakala' kolu 'yok' veriyor, burada '{tn}' bekleniyor"), *at)
                    .label(format!("'{tn}' tipi 'yok' alamaz"))
                    .note(format!("'yok' veren kolla ifade '{tn}?' olur; bu yer (değişken, dönüş, parametre) '{tn}' istiyor"))
                    .suggest(format!(
                        "bir '{tn}' değeri verin: yakala _ => {sample} — ya da bu yerin tipini '{tn}?' yazın (fonksiyonda dönüş tipi)"
                    )),
            );
        }
        let widen = widen || plain_target.is_some();
        let inner = ok.clone();
        // `ondalık?` yerde tam başarı değeri ondalığa çevrilip sarılır (`tam?` → `ondalık?` genişlemesi yok).
        let ok = match expect {
            Some(Ty::Optional(u)) if widen && **u == Ty::Float && ok == Ty::Int => Ty::Float,
            Some(Ty::Float) if widen && ok == Ty::Int => Ty::Float,
            _ => ok,
        };
        let ok = if widen { Ty::Optional(Rc::new(ok)) } else { ok };
        let tmp = self.new_local();
        let tmp2 = self.new_local();
        let okl = self.new_local();
        self.push_scope();
        let res_name = format!("\u{0}yakala{tmp}");
        let res = self.declare_local_named(&res_name, Span::default(), ok.clone(), false);
        let err_name = c.var.as_ref().map_or_else(|| format!("\u{0}hata{tmp}"), |n| n.text.clone());
        let errl = self.declare_local_named(&err_name, c.var.as_ref().map_or(Span::default(), |n| n.span), h.clone(), true);
        let to_stmt = |b: &ArmBody| -> Block {
            match b {
                // `yakala _ => yok`: bilerek yok sayma, kol boştur.
                ArmBody::Value(x) if ok == Ty::Nil && matches!(x.kind, ExprKind::Nil) => Vec::new(),
                ArmBody::Value(x) if ok == Ty::Nil => vec![Stmt::Expr(x.clone())],
                ArmBody::Value(x) => vec![Stmt::Assign {
                    target: Expr { kind: ExprKind::Ident(res_name.clone()), span: x.span },
                    op: None,
                    value: x.clone(),
                    span: x.span,
                }],
                ArmBody::Stmt(s) => vec![(**s).clone()],
            }
        };
        let mut handler = Vec::new();
        if let Some(b) = &c.single {
            self.block_in_scope(&to_stmt(b), &mut handler, true);
        } else {
            let arms: Vec<MatchArm> =
                c.arms.iter().map(|a| MatchArm { patterns: a.patterns.clone(), body: to_stmt(&a.body), span: a.span }).collect();
            let default = c.default.as_ref().map(|b| to_stmt(b));
            let subject = Expr { kind: ExprKind::Ident(err_name.clone()), span: c.subject.span };
            self.note_made(subject.span);
            let prev = std::mem::replace(&mut self.cx().catch_arms, true);
            self.match_stmt(&subject, &arms, default.as_ref(), sp, &mut handler);
            self.cx().catch_arms = prev;
        }
        self.pop_scope();
        let m = S::Match {
            subject: Self::mk(EK::Local(tmp), rty, sp),
            tmp: tmp2,
            arms: vec![
                (
                    vec![IrPat::Variant(0, vec![(0, okl)])],
                    vec![S::SetLocal(res, self.coerce(Self::mk(EK::Local(okl), inner.clone(), sp), &ok, sp))],
                ),
                (vec![IrPat::Variant(1, vec![(0, errl)])], handler),
            ],
            default: None,
            exhaustive: true,
        };
        let init = Self::mk(EK::Nil, ok.clone(), sp);
        let result = Box::new(Self::mk(EK::Local(res), ok.clone(), sp));
        let ok = if plain_target.is_some() { Ty::Unknown } else { ok };
        if self.is_two_channel(&s) {
            let S::Match { mut arms, .. } = m else { unreachable!() };
            let handler = arms.pop().unwrap().1;
            let mut err = vec![S::Let(errl, Self::mk(EK::Local(okl), h, sp))];
            err.extend(handler);
            let ok_set = vec![S::SetLocal(res, self.coerce(Self::mk(EK::Local(okl), inner, sp), &ok, sp))];
            let split = S::CallSplit { call: s, val: okl, ok: ok_set, err, cold: false };
            return Self::mk(EK::Seq(vec![S::Let(res, init), split], result), ok, sp);
        }
        Self::mk(EK::Seq(vec![S::Let(tmp, s), S::Let(res, init), m], result), ok, sp)
    }

    /// Değer veren `eğer`/`eşle` (öneri 017): deyimin kendisi olarak denetlenir, kollar sonuç yereline yazar. Tip kollar
    /// görüldükten sonra belli olur; kollardaki yazmalar o zaman dönüştürülür.
    fn choice(&mut self, s: &Stmt, sp: Span, expect: Option<&Ty>) -> E {
        let res = self.new_local();
        self.push_scope();
        self.cx().gives.push((res, expect.cloned()));
        let mut out = vec![S::Let(res, Self::mk(EK::Nil, Ty::Unknown, sp))];
        self.stmt(s, &mut out);
        self.cx().gives.pop();
        self.pop_scope();
        let mut slots = Vec::new();
        gives_mut(&mut out[1..], res, &mut slots);
        if slots.is_empty() {
            self.err(
                Diagnostic::error("T126", "kolların hiçbiri değer vermiyor", sp)
                    .note("her kol fonksiyondan ya da döngüden çıkıyor")
                    .suggest("satır başında olağan 'eğer' ya da 'eşle' yazın"),
            );
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        let items: Vec<E> = slots.iter_mut().map(|x| std::mem::replace(*x, Self::mk(EK::Nil, Ty::Unknown, sp))).collect();
        // Yerin tipi, en az bir kol ona uyuyorsa ölçüttür: beklenen tip bazı yerlerde yalnız ipucudur.
        // Tam sayının sığıp sığmadığını dönüştürme söyler (`bayt` yerde 200).
        let int = |t: &Ty| t.is_integer() || matches!(t, Ty::Optional(u) if u.is_integer());
        let fits = |x: &E, t: &Ty| self.assignable(&x.ty, t) || x.ty.is_integer() && int(t);
        let want = expect.filter(|t| !contains_unknown(t) && items.iter().any(|x| fits(x, t)));
        let ty = want.cloned().unwrap_or_else(|| self.join_declared(&items));
        let first = items[0].span;
        let loose = want.is_none() && items.iter().all(|x| self.only_char(x));
        for (slot, x) in slots.into_iter().zip(items) {
            let at = x.span;
            let number = |t: &Ty| match t {
                Ty::Optional(u) => u.is_integer() || u.is_numeric(),
                t => t.is_integer() || t.is_numeric(),
            };
            *slot = if loose {
                x
            } else if want.is_some() {
                self.coerce(x, &ty, at)
            } else if x.ty.is_unknown() || number(&x.ty) && number(&ty) || self.assignable(&x.ty, &ty) {
                self.coerce_unify(x, &ty, at)
            } else {
                let (a, b) = (self.tn(&ty), self.tn(&x.ty));
                let mut d = Diagnostic::error("T002", "kolların değerleri aynı tipte değil", at)
                    .label(format!("bu kol '{b}' veriyor"))
                    .secondary(first, format!("ilk kol '{a}'"))
                    .note("değer veren 'eğer' ve 'eşle'nin tek tipi vardır");
                if self.result_parts(&ty).is_some() != self.result_parts(&x.ty).is_some() {
                    d = d.suggest("hata verebilen kolu açın: dene f(...) — ya da: f(...) yakala _ => değer");
                }
                self.err(d);
                E { ty: ty.clone(), ..x }
            };
        }
        out[0] = S::Let(res, Self::mk(EK::Nil, ty.clone(), sp));
        let result = Self::mk(EK::Local(res), ty.clone(), sp);
        Self::mk(EK::Seq(out, Box::new(result)), ty, sp)
    }

    /// Yapı ya da çeşit (`owner`) arayüzün bütün yöntemlerini aynı imzayla tanımlıyor mu?
    fn check_conformance(&mut self, owner: Ty, iid: IfaceId, span: Span) {
        let iface = self.ifaces[iid as usize].clone();
        let (kind, oname, methods) = match owner {
            Ty::Struct(id) => ("yapısı", self.structs[id as usize].name.clone(), self.structs[id as usize].methods.clone()),
            Ty::Enum(id) => ("çeşidi", self.enums[id as usize].name.clone(), self.enums[id as usize].methods.clone()),
            _ => return,
        };
        let place = if kind == "yapısı" { "yapıya" } else { "çeşide" };
        for (mname, mty) in &iface.methods {
            self.note_conforms(&owner, &Ty::Iface(iid), mname);
            match methods.iter().find(|(n, _)| n == mname) {
                None => {
                    let sig = self.tn(&Ty::Func(mty.clone()));
                    self.err(
                        Diagnostic::error("T010", format!("'{oname}' {kind} '{}' arayüzünü tam uygulamıyor", iface.name), span)
                            .label(format!("'{mname}' yöntemi eksik"))
                            .suggest(format!("{place} ekleyin: fonksiyon {mname}(öz, ...) — beklenen tip: {sig}")),
                    );
                }
                Some((_, fid)) if self.sigs[*fid as usize].unsafe_ => {
                    self.err(
                        Diagnostic::error("T119", format!("'{mname}' yöntemi 'güvensiz fonksiyon'; arayüz yöntemi olamaz"), span)
                            .note("arayüz üzerinden çağrıda hangi yöntemin çalışacağı görünmez; gerekçe istenemezdi"),
                    );
                }
                Some((_, fid)) if self.sigs[*fid as usize].two_channel => {
                    self.err(
                        Diagnostic::error("T088", format!("'{mname}' yöntemi 'fırlatır' ile bildirilmiş; arayüz yöntemi olamaz"), span)
                            .note("arayüz yöntemlerinde hata döndürme henüz desteklenmiyor (öneri 001)")
                            .suggest("yöntem 'Sonuç<T, H>' döndürsün ve arayüz de aynı tipi yazsın"),
                    );
                }
                Some((_, fid))
                    if self.sigs[*fid as usize].inout.first().copied().unwrap_or(false)
                        != iface
                            .mutating
                            .get(iface.methods.iter().position(|(n, _)| n == mname).unwrap_or(0))
                            .copied()
                            .unwrap_or(false) =>
                {
                    let want =
                        iface.mutating.get(iface.methods.iter().position(|(n, _)| n == mname).unwrap_or(0)).copied().unwrap_or(false);
                    let (a, b) = if want { ("'değiştir öz'", "'öz'") } else { ("'öz'", "'değiştir öz'") };
                    self.err(
                        Diagnostic::error("T104", format!("'{mname}' yöntemi arayüzde {a} ile, {kind} {b} ile tanımlanmış"), span)
                            .note("alıcıyı değiştiren yöntem arayüzde de 'değiştir öz' ile bildirilir (öneri 005)"),
                    );
                }
                Some((_, fid)) => {
                    let sig = &self.sigs[*fid as usize];
                    // `öz`süz yöntemde (T012) ilk parametre düşülmez.
                    let skip = usize::from(sig.param_names.first().is_some_and(|n| n == "öz"));
                    let got: Vec<Ty> = sig.params.iter().skip(skip).cloned().collect();
                    if got != mty.params || sig.ret != mty.ret {
                        let want = self.tn(&Ty::Func(mty.clone()));
                        let have = self.tn(&Ty::func(got, sig.ret.clone()));
                        self.err(
                            Diagnostic::error("T011", format!("'{mname}' yöntemi '{}' arayüzündeki imzaya uymuyor", iface.name), span)
                                .note(format!("arayüz: {want}"))
                                .note(format!("{}: {have}", if kind == "yapısı" { "yapı  " } else { "çeşit " })),
                        );
                    }
                }
            }
        }
    }

    /// Kuyruktaki gövdeyi denetler.
    pub(crate) fn run_pending(&mut self, p: Pending) {
        let nerr = self.errors.len();
        let nwarn = self.warnings.len();
        let quiet = p.label.is_some()
            && p.generic.is_some_and(|g| {
                self.broken.contains(&g) || self.bad_instances.iter().any(|(b, args)| *b == g && self.env_for(g, args) == p.env)
            });
        let body = p.generic.and_then(|g| self.save_body(g, &p.decl, &p.env));
        let synth = body.is_some();
        let (decl, env) = body.unwrap_or_else(|| (p.decl.clone(), p.env.clone()));
        let saved_env = std::mem::replace(&mut self.type_env, env);
        let saved_src = std::mem::replace(&mut self.source, p.source);
        let saved_synth = std::mem::replace(&mut self.synth, synth);
        self.check_fn_body(p.fid, &decl, p.self_ty);
        self.synth = saved_synth;
        self.type_env = saved_env;
        self.source = saved_src;
        if synth {
            self.warnings.truncate(nwarn);
        }
        if quiet {
            self.errors.truncate(nerr);
        }
        self.bind_source(nerr, nwarn, p.source);
        if let Some(label) = &p.label {
            for e in &mut self.errors[nerr..] {
                e.notes.push(format!("bu hata '{label}' örneğinde oluştu"));
            }
        }
    }

    fn check_fn_body(&mut self, fid: FuncId, d: &FnDecl, self_ty: Option<Ty>) {
        let sig = self.sigs[fid as usize].clone();
        self.ctx.push(FnCtx::new(sig.ret.clone(), false, false));
        let ok_ty = self.enter_throws(&sig, d);
        if self_ty.is_some() && !d.has_self {
            // öz'süz yöntem: tip üzerinden çağrılır (Tip.yöntem()) — şimdilik desteklenmiyor.
            self.err(
                Diagnostic::error("T012", format!("'{}' yönteminin ilk parametresi 'öz' olmalı", d.name.text), d.name.span)
                    .suggest(format!("fonksiyon {}(öz, ...)", d.name.text)),
            );
        }
        let mut hidden = sig.visible() as LocalId;
        for (i, t) in sig.params.iter().enumerate().filter(|(_, t)| is_slice(t)) {
            debug_assert!(is_slice(t));
            self.cx().slices.insert(i as LocalId, (hidden, hidden + 1));
            hidden += 2;
        }
        for (i, name) in sig.param_names.iter().enumerate() {
            let ty = sig.params[i].clone();
            if let Some(p) = d.params.iter().find(|p| p.name.text == *name) {
                self.alias_shadow(&p.name);
            }
            let inout = sig.inout.get(i).copied().unwrap_or(false);
            if inout || self.moved.contains(&(fid, i as u32)) {
                let at = if name == "öz" {
                    d.self_span
                } else {
                    d.params.iter().find(|p| p.name.text == *name).map_or(Span::default(), |p| p.name.span)
                };
                self.declare_local_named(name, at, ty, false);
            } else if i == 0 && name == "öz" && self_ty.is_some() {
                self.declare_local_ro(&Name { text: name.clone(), span: d.self_span }, ty, Ro::SelfParam);
            } else {
                let sp = d.params.iter().find(|p| p.name.text == *name).map_or(d.name.span, |p| p.name.span);
                self.declare_local_ro(&Name { text: name.clone(), span: sp }, ty, Ro::Param);
            }
        }
        let mut body = Vec::new();
        let rest = self.enter_contract(fid, d, &ok_ty, &mut body);
        self.block_in_scope(rest, &mut body, false);
        if ok_ty == Ty::Nil && !returns(&body) {
            self.keep_promises(Self::mk(EK::Nil, Ty::Nil, d.span), d.span, &mut body);
        }
        self.implicit_ok_return(&sig.ret, &ok_ty, &mut body);
        if ok_ty != Ty::Nil && !matches!(ok_ty, Ty::Unknown) && !returns(&body) {
            let r = self.tn(&ok_ty);
            self.err(
                Diagnostic::error("T013", format!("'{}' fonksiyonu her durumda değer döndürmüyor", d.name.text), d.span)
                    .label(format!("'{r}' döndürmesi gerekiyor"))
                    .note("fonksiyonun sonuna ulaşan bir yol var ve orada 'döndür' yok")
                    .suggest("son satıra bir 'döndür ...' ekleyin"),
            );
        }
        let ctx = self.ctx.pop().unwrap();
        self.local_names.insert(fid, ctx.names);
        self.funcs[fid as usize] = Some(IrFunc {
            name: d.name.text.clone(),
            num_params: sig.params.len() as u32,
            num_locals: ctx.next_local,
            captures: Vec::new(),
            body,
            ret: sig.ret,
            span: d.span,
            source: self.source,
        });
    }

    /// Derleyicinin ürettiği işlevin imzası; gövdesi sonra gelir (`set_layout_fn`), işlev o sırada kendini çağırabilir.
    pub(crate) fn add_layout_sig(&mut self, name: String, params: Vec<Ty>, inout: Vec<bool>, ret: Ty) -> FuncId {
        let fid = self.funcs.len() as FuncId;
        self.funcs.push(None);
        self.sigs.push(FnSig {
            name,
            param_names: vec![String::new(); params.len()],
            defaults: vec![None; params.len()],
            params,
            ret,
            throws: None,
            two_channel: false,
            module: PRELUDE,
            public: true,
            inout,
            unsafe_: false,
        });
        fid
    }

    pub(crate) fn set_layout_fn(&mut self, fid: FuncId, name: String, num_params: u32, num_locals: u32, body: Vec<S>, ret: Ty) {
        let f = IrFunc { name, num_params, num_locals, captures: Vec::new(), body, ret, span: Span::default(), source: self.source };
        self.funcs[fid as usize] = Some(f);
    }

    // =====================================================================
    // Tipler
    // =====================================================================

    /// Tip adı: noktalıysa `modül.Tip`, değilse bu dosya, giriş, sonra geçiş kuralı.
    fn type_name_item(&mut self, n: &Name) -> Option<Item> {
        if n.text.contains('.') {
            return self.qualified_type_item(n);
        }
        let it = self.find(&n.text)?;
        self.mark_name(&n.text, n.span, &it);
        Some(it)
    }

    /// `uygula` listesindeki arayüz adı.
    pub(crate) fn iface_item(&mut self, n: &Name) -> Option<Item> {
        self.probe_iface(n);
        self.type_name_item(n)
    }

    /// Ad (sessizce, uyarısız) genel bir yapı ya da çeşit şablonunu mu gösteriyor?
    pub(crate) fn generic_type_named(&self, text: &str) -> bool {
        let it = match text.split_once('.') {
            Some((a, rest)) => {
                let Some(m) = self.alias_target(a) else { return true };
                self.modules[m as usize].items.get(rest).cloned()
            }
            None => self.find(text),
        };
        matches!(it, Some(Item::GenericStruct(_) | Item::GenericEnum(_)))
    }

    /// Kopyasız tipin yazılabildiği yer: değişken, parametre, dönüş tipi, alan.
    pub(crate) fn owner_type(&mut self, t: &TypeExpr) -> Ty {
        self.param_ty = matches!(t, TypeExpr::Named(_));
        self.resolve_type(t)
    }

    pub(crate) fn resolve_type(&mut self, t: &TypeExpr) -> Ty {
        let param = std::mem::take(&mut self.param_ty);
        match t {
            TypeExpr::Named(n) if self.probe_type(n) => Ty::Unknown,
            TypeExpr::Named(n) => match n.text.as_str() {
                "tam" => Ty::Int,
                n if Num::parse(n).is_some() => Ty::Num(Num::parse(n).unwrap()),
                "ondalık" => Ty::Float,
                "para" => Ty::Money,
                "mantık" => Ty::Bool,
                "metin" => Ty::Str,
                "yok" => Ty::Nil,
                "dizi" | "harita" => {
                    let ex = if n.text == "dizi" { "dizi<tam>" } else { "harita<metin, tam>" };
                    self.err(
                        Diagnostic::error("T001", format!("'{}' tipinin öğe tipi belirtilmeli", n.text), n.span)
                            .suggest(format!("örnek: {ex}")),
                    );
                    Ty::Unknown
                }
                "dilim" if self.type_name_item(n).is_none() => self.slice_type_here(n.span, 0),
                name if self.type_env.iter().any(|(k, _)| k == name) => {
                    let t = self.type_env.iter().rev().find(|(k, _)| k == name).map(|x| x.1.clone()).unwrap();
                    self.mark_param(n, &t);
                    t
                }
                name => match self.type_name_item(n) {
                    Some(Item::GenericStruct(_)) | Some(Item::GenericEnum(_)) => {
                        self.err(
                            Diagnostic::error("T072", format!("'{name}' genel bir tiptir, tip parametresi yazılmalı"), n.span)
                                .suggest(format!("örnek: {name}<tam>")),
                        );
                        Ty::Unknown
                    }
                    Some(Item::Struct(id)) => self.unique_type(id, n.span, param),
                    Some(Item::Enum(id)) => Ty::Enum(id),
                    Some(Item::Iface(id)) => Ty::Iface(id),
                    // Noktalı adın hatası (modül yok, gizli…) zaten verildi.
                    _ if name.contains('.') => Ty::Unknown,
                    _ => {
                        let d = Diagnostic::error("T001", format!("'{name}' adında bir tip yok"), n.span);
                        let (mut d, known) = self.with_qualified(d, name, n.span, true);
                        if known {
                        } else if let Some(h) = crate::yabanci::int_type_hint(name) {
                            d = d.suggest(format!("Entobi'de bunun karşılığı: {h}")).fix(n.span, h);
                        } else if let Some(h) = crate::yabanci::hint(name).or_else(|| self.small_hint(name)) {
                            d = d.suggest(format!("Entobi'de bunun karşılığı: {h}"));
                        } else {
                            let mut cands: Vec<String> = BUILTIN_TYPES.iter().map(|s| s.to_string()).collect();
                            for (k, v) in self.own_items().iter().chain(self.modules[PRELUDE as usize].items.iter()) {
                                if matches!(v, Item::Struct(_) | Item::Enum(_) | Item::Iface(_)) {
                                    cands.push(k.clone());
                                }
                            }
                            if let Some(c) = closest(name, cands.iter().map(|s| s.as_str())) {
                                d = d.suggest(format!("'{c}' mi demek istediniz?"));
                            }
                        }
                        self.err(d);
                        Ty::Unknown
                    }
                },
            },
            TypeExpr::Generic(n, ..) if self.probe_type(n) => Ty::Unknown,
            TypeExpr::Generic(n, args, span) if n.text != "dizi" && n.text != "harita" && self.generic_type_named(&n.text) => {
                let item = self.type_name_item(n);
                let targs: Vec<Ty> = args.iter().map(|a| self.resolve_type(a)).collect();
                if targs.iter().any(|t| t.is_unknown()) {
                    return Ty::Unknown;
                }
                match item {
                    Some(Item::GenericStruct(g)) => self.instantiate_struct(g, targs, *span),
                    Some(Item::GenericEnum(g)) => self.instantiate_enum(g, targs, *span),
                    _ => Ty::Unknown,
                }
            }
            TypeExpr::Generic(n, args, span) => match (n.text.as_str(), args.len()) {
                ("ondalık", 1) if matches!(args[0], TypeExpr::Unit(_)) => {
                    let TypeExpr::Unit(u) = &args[0] else { unreachable!() };
                    self.unit_type(u)
                }
                ("dizi", 1) => Ty::array(self.resolve_type(&args[0])),
                ("dizi", 2) => self.fixed_type(&args[0], &args[1]),
                ("dilim", k) => {
                    for a in args {
                        let _ = self.resolve_type(a);
                    }
                    self.slice_type_here(*span, k)
                }
                ("aygıt", _) => self.device_type(args, *span),
                ("harita", 2) => {
                    let k = self.resolve_type(&args[0]);
                    let v = self.resolve_type(&args[1]);
                    self.need(&k, Need::Key, "harita anahtarı", args[0].span());
                    if !k.is_hashable() && self.param_of(&k).is_none() {
                        let kn = self.tn(&k);
                        self.err(
                            Diagnostic::error("T015", format!("'{kn}' harita anahtarı olamaz"), args[0].span())
                                .note("harita anahtarı tam, metin ya da mantık olabilir"),
                        );
                    }
                    Ty::map(k, v)
                }
                ("dizi", _) | ("harita", _) => {
                    let want = if n.text == "dizi" { 1 } else { 2 };
                    self.err(Diagnostic::error("T001", format!("'{}' {want} tip parametresi alır", n.text), *span).note(if want == 1 {
                        "boyu tipte yazılı dizi: dizi<bayt, 16>"
                    } else {
                        "örnek: harita<metin, tam>"
                    }));
                    Ty::Unknown
                }
                _ => {
                    self.err(Diagnostic::error("T001", format!("'{}' tip parametresi almaz", n.text), *span));
                    Ty::Unknown
                }
            },
            TypeExpr::Func(ps, r, _) => {
                let params = ps.iter().map(|p| self.resolve_type(p)).collect();
                let ret = r.as_ref().map_or(Ty::Nil, |t| self.resolve_type(t));
                Ty::func(params, ret)
            }
            TypeExpr::Optional(inner, _) => Ty::optional(self.resolve_type(inner)),
            TypeExpr::Len(n, sp) => {
                self.err(
                    Diagnostic::error("T001", format!("burada tip beklenir, '{n}' bir sayı"), *sp)
                        .note("tipin içinde sayı yalnız dizinin boyudur: dizi<bayt, 16>"),
                );
                Ty::Unknown
            }
            TypeExpr::Big(x, sp) => {
                self.err(
                    Diagnostic::error("T117", "'büyükUçlu' burada yazılamaz", Span { start: sp.start, end: x.span().start })
                        .note("uç sırası baytlardaki yerin özelliğidir: yalnız yerleşimli yapının alanında, sayının ya da 'bitler'in önünde yazılır")
                        .suggest("alanda: kapı: büyükUçlu doğal16; dizide: dizi<büyükUçlu doğal16, 8>; değişkende değer olağan sayıdır"),
                );
                self.resolve_type(x);
                Ty::Unknown
            }
            TypeExpr::Unit(..) | TypeExpr::Bits(..) => Ty::Unknown, // ayrıştırıcı yalnız `bitler` alanında üretir
        }
    }

    /// `from` tipindeki değer `to` tipine atanabilir mi? (Gerekirse dönüştürerek.)
    pub(crate) fn assignable(&self, from: &Ty, to: &Ty) -> bool {
        if from == to {
            return true;
        }
        match (from, to) {
            (Ty::Unknown, _) | (_, Ty::Unknown) | (Ty::Never, _) => true,
            (Ty::Int, Ty::Float) => true,
            (Ty::Num(n), Ty::Float) => *n != Num::U64,
            (a, b) if a.is_integer() && b.is_integer() => int_fits(a, b),
            (Ty::Nil, Ty::Optional(_)) => true,
            (f, Ty::Optional(inner)) => self.assignable(f, inner),
            (Ty::Struct(s), Ty::Iface(i)) => self.structs[*s as usize].ifaces.contains(i),
            (Ty::Enum(e), Ty::Iface(i)) => self.enums[*e as usize].ifaces.contains(i),
            (Ty::Array(_, n), Ty::Array(_, m)) if n != m => false,
            (Ty::Array(..), Ty::Array(..)) | (Ty::Map(..), Ty::Map(..)) => {
                (contains_unknown(from) || contains_unknown(to)) && fill(from, to).is_some_and(|t| t == *to || contains_unknown(to))
            }
            _ => false,
        }
    }

    fn lossy_literal(&mut self, n: i64, sp: Span) {
        self.err(
            Diagnostic::error("T131", format!("{n} ondalıkta aynen yok"), sp)
                .label(format!("en yakın ondalık {}", crate::kutuphane::uygulama::fstr(n as f64)))
                .note("ondalık, 2^53'ten (9007199254740992) büyük tam sayıların hepsini tutamaz")
                .suggest("değer değişmesin istiyorsanız tipi 'tam' yapın; en yakını yeterliyse sonuna '.0' yazın"),
        );
    }

    /// Tam sayının en yakın ondalığı (hesap işleneni ya da hep sığan dar tip).
    fn widen(e: E) -> E {
        let sp = e.span;
        let kind = match e.kind {
            EK::Int(n) => EK::Float(n as f64),
            _ if e.ty == Ty::Float => return e,
            _ => EK::IntToFloat(Box::new(e)),
        };
        E { kind, ty: Ty::Float, span: sp }
    }

    /// `tam` ile `ondalık` karşılaştırması: gerçek değerlerle (öneri 025). Tam taraf ondalığa aynen sığıyorsa düz ondalık karşılaştırma.
    fn compare_mixed(&mut self, op: BinOp, l: E, r: E, sp: Span) -> E {
        use IrBin::*;
        let (int, flip) = if l.ty == Ty::Float { (&r, true) } else { (&l, false) };
        let exact = if let EK::Int(n) = int.kind { exact_float(n) } else { int.ty != Ty::Int };
        let bin = |k: IrBin, l: E, r: E, t: Ty| Self::mk(EK::Bin(k, Box::new(l), Box::new(r)), t, sp);
        if exact {
            let k = match op {
                BinOp::Eq => EqFloat,
                BinOp::Ne => NeFloat,
                BinOp::Lt => LtFloat,
                BinOp::Le => LeFloat,
                BinOp::Gt => GtFloat,
                _ => GeFloat,
            };
            return bin(k, Self::widen(l), Self::widen(r), Ty::Bool);
        }
        let n = |n: i64| Self::mk(EK::Int(n), Ty::Int, sp);
        let c = bin(if flip { CmpFI } else { CmpIF }, l, r, Ty::Int);
        // Sıra -1, 0, 1; `SayıDeğil`de 2: `!=` dışında hepsi yanlış olmalı.
        match op {
            BinOp::Eq => bin(EqInt, c, n(0), Ty::Bool),
            BinOp::Ne => bin(NeInt, c, n(0), Ty::Bool),
            BinOp::Lt => bin(LtInt, c, n(0), Ty::Bool),
            BinOp::Le => bin(LeInt, c, n(0), Ty::Bool),
            BinOp::Gt => bin(EqInt, c, n(1), Ty::Bool),
            _ => bin(EqInt, bin(BitAnd, c, n(2), Ty::Int), n(0), Ty::Bool),
        }
    }

    /// Değeri hedef tipe uydurur ya da hata verir.
    pub(crate) fn coerce(&mut self, e: E, to: &Ty, span: Span) -> E {
        // `yok` olmadığı bilinen yer `T?` olarak isteniyor: açıp yeniden sarmadan verilir.
        let e = match e {
            E { kind: EK::Unwrap(x), .. } if matches!(to, Ty::Optional(_)) && x.ty == *to => return *x,
            e => e,
        };
        let e = self.char_placed(e, to);
        if e.ty == *to || to.is_unknown() || e.ty.is_unknown() || e.ty == Ty::Never {
            return e;
        }
        if e.ty.is_integer() {
            match to {
                Ty::Optional(t) if t.is_integer() => {
                    let v = self.coerce(e, t, span);
                    let sp = v.span;
                    return E { kind: EK::Wrap(Box::new(v)), ty: to.clone(), span: sp };
                }
                t if t.is_integer() => return self.place_int(e, t, span),
                _ => {}
            }
        }
        if let Ty::Iface(i) = to
            && self.param_of(&e.ty).is_some()
        {
            let what = format!("'{}' beklenen yer", self.tn(to));
            self.need(&e.ty, Need::Iface(*i), &what, span);
        }
        if !self.assignable(&e.ty, to) {
            let (want, got) = (self.tn(to), self.tn(&e.ty));
            let mut d = Diagnostic::error("T002", "tip uyuşmazlığı", span).label(format!("'{want}' bekleniyordu, '{got}' bulundu"));
            let opens_to = self.result_parts(&e.ty).is_some_and(|(_, ok, _)| self.assignable(&ok, to));
            d = match (&e.ty, to) {
                _ if opens_to => d
                    .note("değer, hata döndürebilen bir işlemin sonucu (Sonuç)")
                    .suggest("değeri açın: dene f(...) (hatayı iletir) ya da f(...) yakala h => varsayılan"),
                (Ty::Bits(..), t) if t.is_integer() => d.suggest("sayısını alın: b.sayı()"),
                (t, Ty::Bits(..)) if t.is_integer() => d.suggest(format!("sayıdan kurun: {want}.sayıdan(n)")),
                (Ty::Array(x, n), Ty::Array(y, 0)) if *n > 0 && x == y => d.suggest("öğeleri olağan diziye kopyalayın: d.dizi()"),
                (Ty::Array(x, 0), Ty::Array(y, n)) if *n > 0 && x == y => {
                    d.note("boyu tipte yazılı diziye yalnız aynı boylu dizi ya da öğeleri yazılmış dizi konur")
                }
                (Ty::Money, _) | (_, Ty::Money) if *to != Ty::Str && !matches!(e.ty, Ty::Optional(_) | Ty::Nil) => {
                    self.money_advice(&e.ty, to, d)
                }
                (Ty::Unit(_), _) | (_, Ty::Unit(_)) => self.unit_advice(&e.ty, to, d),
                (Ty::Str, Ty::Int) => {
                    let d = d.suggest("metni tam sayıya çevirmek için .tam() kullanın");
                    if let Some(original) = self.source_slice(e.span) {
                        d.editor_action(".tam() ile dönüştür (dene)", e.span, format!("dene ({original}).tam()"))
                    } else {
                        d
                    }
                }
                (Ty::Str, Ty::Float) => {
                    let d = d.suggest("metni ondalık sayıya çevirmek için .ondalık() kullanın");
                    if let Some(original) = self.source_slice(e.span) {
                        d.editor_action(".ondalık() ile dönüştür (dene)", e.span, format!("dene ({original}).ondalık()"))
                    } else {
                        d
                    }
                }
                (Ty::Num(Num::U64), Ty::Float) => d.note("büyük 'doğal64' ondalığa tam sığmaz").suggest("açıkça çevirin: .ondalık()"),
                (Ty::Float, Ty::Num(n)) => d.suggest(format!("önce tam sayıya çevirin: .tam().{0}() ya da .yuvarla().{0}()", n.name())),
                (Ty::Str, Ty::Num(n)) => d.suggest(format!("önce tam sayıya çevirin: .tam() (hata döndürebilir), sonra .{}()", n.name())),
                (Ty::Float, Ty::Int) => {
                    let d = d.suggest("ondalığı tam sayıya çevirmek için .tam() ya da .yuvarla() kullanın");
                    if let Some(original) = self.source_slice(e.span) {
                        d.editor_action(".tam() ile dönüştür", e.span, format!("({original}).tam()")).editor_action(
                            ".yuvarla() ile dönüştür",
                            e.span,
                            format!("({original}).yuvarla()"),
                        )
                    } else {
                        d
                    }
                }
                (Ty::Nil, t) => {
                    d.note(format!("'{want}' tipi 'yok' alamaz")).suggest(format!("'yok' olabilmesi için tipi '{}?' yazın", self.tn(t)))
                }
                (Ty::Optional(_), Ty::Str) => d
                    .note("değer 'yok' olabilir")
                    .suggest("varsayılan vermek için '?? \"\"' kullanın ya da önce 'eğer x != yok ise' ile kontrol edin"),
                (_, Ty::Str) => d.suggest("değeri metne çevirmek için .metin() kullanın ya da \"{x}\" yazın"),
                (Ty::Optional(inner), t) if **inner == *t => self.forgotten(
                    &e,
                    d.note("değer 'yok' olabilir")
                        .suggest("varsayılan vermek için '?? değer' kullanın ya da önce 'eğer x != yok ise' ile kontrol edin"),
                ),
                (Ty::Struct(HATA_STRUCT), t) if self.is_error_type(t) => d
                    .note("yakalanan genel 'Hata' kolda da genel kalır; türün değeri kolda adlandırılır")
                    .suggest(format!("f(...) yakala, altına: {want}(c) => ... c ..., sonra yoksa => ..., sonuna 'son'")),
                (Ty::Struct(s), Ty::Iface(i)) => {
                    let (sn, iname) = (self.structs[*s as usize].name.clone(), self.ifaces[*i as usize].name.clone());
                    d.suggest(format!("yapı tanımına ekleyin: yapı {sn} uygula {iname}"))
                }
                _ => d,
            };
            self.err(d);
            return E { ty: to.clone(), ..e };
        }
        // Yerin tipi eksik (`[[]].bul([1.5])`), değerinki tam: değer tipini korur.
        if contains_unknown(to) && fill(&e.ty, to).as_ref() == Some(&e.ty) {
            return e;
        }
        match (&e.ty, to) {
            (Ty::Int | Ty::Num(_), Ty::Float) => {
                if !self.unifying {
                    self.warn_int_division(&e);
                }
                if let EK::Int(n) = e.kind
                    && !exact_float(n)
                {
                    self.lossy_literal(n, e.span);
                }
                // `tam`ın değeri aynen sığmalı; dar tipler hep sığar.
                if e.ty == Ty::Int && !matches!(e.kind, EK::Int(_)) {
                    let sp = e.span;
                    return E { kind: EK::Fit(Box::new(e)), ty: Ty::Float, span: sp };
                }
                Self::widen(e)
            }
            (Ty::Nil, Ty::Optional(_)) => E { ty: to.clone(), ..e },
            (_, Ty::Optional(inner)) => {
                let inner = (**inner).clone();
                let v = self.coerce(e, &inner, span);
                let sp = v.span;
                E { kind: EK::Wrap(Box::new(v)), ty: to.clone(), span: sp }
            }
            (Ty::Struct(_) | Ty::Enum(_), Ty::Iface(_)) => {
                let sp = e.span;
                E { kind: EK::Upcast(Box::new(e)), ty: to.clone(), span: sp }
            }
            (Ty::Array(..), Ty::Array(..)) | (Ty::Map(..), Ty::Map(..)) => self.fill_literal(e, to, span),
            _ => E { ty: to.clone(), ..e },
        }
    }

    /// Tipi eksik kalmış dizi ya da harita (`[]`, `[[]]`, `[yok]`) yerin tipini alır; sabitin öğeleri de öyle. Sabit olmayan
    /// ifade (`[yok].kopya()`, `[[:]][0]`) eksik tipiyle kurulmuştur, sonradan tamamlanamaz: hata.
    fn fill_literal(&mut self, e: E, to: &Ty, span: Span) -> E {
        let kind = match (e.kind, to) {
            (EK::Array(xs), Ty::Array(t, _)) => EK::Array(xs.into_iter().map(|x| self.coerce_item(x, t)).collect()),
            (EK::Map(kv), Ty::Map(k, v)) => {
                EK::Map(kv.into_iter().map(|(a, b)| (self.coerce_item(a, k), self.coerce_item(b, v))).collect())
            }
            (kind, _) => {
                if contains_unknown(&e.ty) && !contains_unknown(to) {
                    let want = self.tn(to);
                    self.err(
                        Diagnostic::error("T003", "ifadenin tipi çıkarılamadı", span)
                            .note("boş kabın ya da 'yok' öğenin tipi kabın yazıldığı yerde belli olmalı")
                            .suggest(format!("kabı önce tipli bir değişkene alın: değişken x: {want} = ...")),
                    );
                }
                kind
            }
        };
        E { kind, ty: to.clone(), span: e.span }
    }

    fn coerce_item(&mut self, x: E, t: &Ty) -> E {
        let sp = x.span;
        self.coerce_unify(x, t, sp)
    }

    /// Tipleri birleştiren genişletme (karışık aritmetik, karşılaştırma, çıkarılan dizi/harita tipi,
    /// enBüyük/enKüçük): `coerce` ile aynı, ama B3 uyarısı vermez.
    fn coerce_unify(&mut self, e: E, to: &Ty, span: Span) -> E {
        let prev = std::mem::replace(&mut self.unifying, true);
        let r = self.coerce(e, to, span);
        self.unifying = prev;
        r
    }

    /// B3: `tam / tam` sonucu ondalık beklenen yere giriyor (tipli değişken, parametre, dönüş, alan):
    /// kesir genişlemeden önce atılır (7 / 2 → 3.0). Anlam değişmez; uyarı, öneri ve bir tarafa
    /// `.ondalık()` ekleyen makine düzeltmesi (U012; zincirde ilk bölmeye, işlenende başka tam bölme varsa
    /// düzeltme yok). Taban isteyen `(x / y).ondalık()` yazar.
    pub(crate) fn warn_int_division(&mut self, e: &E) {
        // Ondalığa giden tam işlem zincirinin içindeki bölme de (`t / n * 100`, `t / n + 1`): kesir orada atılır.
        // `%` içine inilmez: bölmeyi ondalığa çevirmek kalanın anlamını değiştirirdi.
        match &e.kind {
            EK::Bin(IrBin::DivInt, ..) => self.warn_one_int_division(e),
            EK::Bin(IrBin::AddInt | IrBin::SubInt | IrBin::MulInt, l, r) => {
                self.warn_int_division(l);
                self.warn_int_division(r);
            }
            EK::Unary(IrUn::NegInt, x) => self.warn_int_division(x),
            _ => {}
        }
    }

    fn warn_one_int_division(&mut self, e: &E) {
        let EK::Bin(IrBin::DivInt, l, r) = &e.kind else { return };
        // Kalansız sabit bölme (`10 / 2`) bir şey kaybetmez.
        if let (EK::Int(a), EK::Int(b)) = (&l.kind, &r.kind) {
            if *b != 0 && a.checked_rem(*b) == Some(0) {
                return;
            }
        }
        // Varsayılan değer ve genel gövde birden çok kez (başka birimlerden de) denetlenir: aynı yer bir kez.
        if !self.int_div_warned.insert((self.source, e.span.start, e.span.end)) {
            return;
        }
        // Sonuna `.ondalık()` eklenebilen taraf: ad, sabit, çağrı, alan, dizin. İkisi de değilse sol
        // taraf paranteze alınır.
        let postfix = |x: &E| {
            matches!(
                x.kind,
                EK::Int(_)
                    | EK::Local(_)
                    | EK::Global(_)
                    | EK::Call(..)
                    | EK::Native(..)
                    | EK::CallValue(..)
                    | EK::CallIface(..)
                    | EK::Index(..)
                    | EK::Field(..)
                    | EK::Unwrap(_)
            )
        };
        let end = |x: &E| Span { start: x.span.end, end: x.span.end };
        // Zincirde (`t / n / c` = `(t / n) / c`) kesir ilk bölmede atılır: düzeltme onun bir tarafını çevirir,
        // zincirin kalanı kendiliğinden ondalık bölme olur. Dış bölmenin sağını çevirmek kesri kurtarmazdı.
        let (mut head, mut first) = (&**l, &**r);
        let mut operands = vec![first];
        while let EK::Bin(IrBin::DivInt, hl, hr) = &head.kind {
            (head, first) = (&**hl, &**hr);
            operands.push(first);
        }
        operands.push(head);
        let how = if operands.len() > 2 {
            "ondalık bölme için zincirin ilk bölmesini çevirin: x.ondalık() / y / z — taban isteniyorsa açıkça: (x / y / z).ondalık()"
        } else {
            "ondalık bölme için bir tarafı çevirin: x.ondalık() / y — taban isteniyorsa açıkça: (x / y).ondalık()"
        };
        let mut d = Diagnostic::warning("U012", "tam sayı bölmesi ondalığa çevriliyor; kesir önce atılır (7 / 2 → 3.0)", e.span)
            .label("iki tam sayının bölümü tabana yuvarlanır")
            .note("'/' iki tam sayı arasında tam bölmedir (Python'daki '//' gibi)")
            .suggest(how);
        d = if operands.iter().any(|x| has_int_division(x)) {
            // İşlenenin içinde başka tam bölme (`t / (n / c)`, `(t / n + 1) / c`): tek çevirme oradaki kesri
            // kurtarmaz, hangisinin taban olması istendiği de bilinmez. Makine düzeltmesi yok.
            d.note("işlenenlerin içinde de tam bölme var; tek tarafı çevirmek oradaki kesri kurtarmaz, kesir isteniyorsa onu da çevirin")
        } else if postfix(head) {
            d.fix(end(head), ".ondalık()")
        } else if postfix(first) {
            d.fix(end(first), ".ondalık()")
        } else {
            d.fix(Span { start: head.span.start, end: head.span.start }, "(").fix(end(head), ").ondalık()")
        };
        self.warnings.push(d);
    }

    // =====================================================================
    // Yerel değişkenler ve ad çözümü
    // =====================================================================

    pub(crate) fn slice_locals(&mut self, id: LocalId) -> (LocalId, LocalId) {
        self.cx().slices[&id]
    }

    pub(crate) fn new_local(&mut self) -> LocalId {
        let c = self.cx();
        let id = c.next_local;
        c.next_local += 1;
        id
    }

    /// Yerel ad bu dosyadaki bir modülün erişim adını gölgeleyemez (A008, öneri 002 4.3).
    fn alias_shadow(&mut self, n: &Name) {
        if self.alias_target(&n.text).is_none() {
            return;
        }
        self.errors.push(
            Diagnostic::error("A008", format!("'{}' adı bu dosyada bir modülün erişim adı; yerel ad onu gölgeleyemez", n.text), n.span)
                .note(format!("bu kapsamda '{}.x' modülü değil bu yerel değeri gösterir", n.text))
                .suggest(format!("yerel ada başka bir ad verin ya da modülü 'kullan ... olarak {}Modülü' ile alın", n.text)),
        );
    }

    fn declare_local_named(&mut self, name: &str, at: Span, ty: Ty, constant: bool) -> LocalId {
        let id = self.new_local();
        self.mark_local(name, at, at);
        self.note_type(name, at, &ty);
        self.cx().names.insert(id, name.to_string());
        self.cx()
            .scopes
            .last_mut()
            .unwrap()
            .insert(name.to_string(), LocalVar { id, ty, constant, captured: false, alias: None, result_at: None, task: None, at });
        id
    }

    /// Salt okunur yerel (öneri 005): sabit, döngü değişkeni, eşle bağlaması, okunur parametre.
    fn declare_local_ro(&mut self, name: &Name, ty: Ty, ro: Ro) -> LocalId {
        let id =
            self.declare_local_named(&name.text, name.span, ty, !matches!(ro, Ro::Param | Ro::LambdaParam | Ro::AccParam | Ro::SelfParam));
        self.cx().ro.insert(id, (ro, name.text.clone(), name.span));
        id
    }

    fn declare_loop_var(&mut self, name: &Name, ty: Ty) -> LocalId {
        self.declare_local_ro(name, ty, Ro::Loop)
    }

    fn declare_binding(&mut self, name: &Name, ty: Ty) -> LocalId {
        self.declare_local_ro(name, ty, Ro::Bind)
    }

    fn inout_not_here(&mut self, sp: Span, what: &str) {
        self.err(
            Diagnostic::error("T103", format!("'değiştir' burada yazılamaz: {what}"), sp)
                .note("'değiştir' yalnız adlandırılmış fonksiyonun ve yöntemin parametresinde, çağrıda, 'her' döngüsünde ve yerel bağlamada yazılır (öneri 005)"),
        );
    }

    /// Değer kipinde (öneri 005) yerin değiştirilebilir olduğunu denetler. `how`: düz yazma, `değiştir`
    /// argümanı ya da `değiştir öz` yöntemin alıcısı. Yer olmayan değere yazmak serbesttir (geçicidir),
    /// ama `değiştir` bir yer ister.
    fn require_mutable(&mut self, e: &E, sp: Span, how: Mut) {
        if !matches!(how, Mut::Write) {
            self.still_there(e);
            self.changed(e);
        }
        let Some((root, _)) = place_path(e) else {
            match how {
                // Hatalı ifadenin kendi tanısı var; eski başvuru anlamında yazma paylaşılan nesneye ulaşır.
                Mut::Write if e.ty.is_unknown() || !crate::bellek::value_mode() => {}
                Mut::Write => {
                    let part = match e.ty {
                        Ty::Bits(..) => "geçici değerin bit alanına yazılamaz",
                        Ty::Array(..) | Ty::Map(..) => "geçici değerin öğesine yazılamaz",
                        _ => "geçici değerin alanına yazılamaz",
                    };
                    self.err(
                        Diagnostic::error("S016", part, sp)
                            .note("yazılan hiçbir yere ulaşmaz: fonksiyon sonucu ve yazılı değer bir değişkende durmaz")
                            .suggest("önce bir değişkene alın: değişken b = ...; b.alan = ... ya da b[i] = ..."),
                    );
                }
                Mut::Inout => self.err(
                    Diagnostic::error("T098", "'değiştir' argümanı bir yer olmalı (değişken, alan ya da indis)", sp)
                        .note("fonksiyon sonucu gibi geçici bir değeri değiştirmek bir yere ulaşmaz")
                        .suggest("önce bir değişkene alın: değişken x = ...; f(değiştir x)"),
                ),
                Mut::Receiver(m) => self.err(
                    Diagnostic::error("T098", format!("'{m}' alıcısını değiştirir; geçici bir değer üzerinde çağrılamaz"), sp)
                        .suggest("önce bir değişkene alın: değişken x = ...; x.yöntem()"),
                ),
            }
            return;
        };
        if !crate::bellek::value_mode() {
            return;
        }
        match root {
            Root::Global(g) => {
                if self.globals[g as usize].constant {
                    let name = self.globals[g as usize].name.clone();
                    self.err(
                        Diagnostic::error("T101", format!("'{name}' sabittir; içi de değiştirilemez"), sp)
                            .note("değer anlamında sabit derindir: alanları ve öğeleri de değişmez (öneri 005, 4.5)")
                            .suggest("değişmesi gerekiyorsa 'sabit' yerine 'değişken' ile tanımlayın"),
                    );
                }
            }
            Root::Local(id) => {
                let Some((ro, name, decl)) = self.ctx.last().unwrap().ro.get(&id).cloned() else { return };
                let d = match ro {
                    Ro::Param => Diagnostic::error(
                        "T099",
                        format!("'{name}' parametresi okunur; değiştirmek için imzada 'değiştir {name}' yazın"),
                        sp,
                    )
                    .label("burada değiştiriliyor")
                    .secondary(decl, "okunur parametre")
                    .note("parametre çağıranın değerinin ödünç görünümüdür; değiştirilen parametre çağrıda da 'değiştir' ile işaretlenir")
                    .suggest(if self.is_unique(&e.ty) {
                        format!("fonksiyon devralacaksa imzada 'taşı {name}' yazın")
                    } else {
                        let part = if self.cx().slices.contains_key(&id) { ".dizi()" } else { "" };
                        format!("yalnız yerel bir değişiklikse kopyalayın: değişken {name}2 = {name}{part}")
                    })
                    .fix(Span { start: decl.start, end: decl.start }, "değiştir "),
                    Ro::AccParam => Diagnostic::error(
                        "T099",
                        format!("'{name}' biriktiricisi okunur; yerinde büyütmek için 'değiştir {name}' yazın"),
                        sp,
                    )
                    .label("burada değiştiriliyor")
                    .secondary(decl, "okunur biriktirici")
                    .note("kopyalayıp büyütmek her adımda bütün biriktiriciyi kopyalar")
                    .suggest(format!(
                        "fonksiyon(değiştir {name}: ..., x: ...) {name}.ekle(x) son  (dönüş tipi ve 'döndür {name}' gerekmez)"
                    )),
                    Ro::LambdaParam => {
                        Diagnostic::error("T099", format!("'{name}' parametresi okunur; isimsiz fonksiyon parametresi değiştirilemez"), sp)
                            .label("burada değiştiriliyor")
                            .secondary(decl, "okunur parametre")
                            .suggest(format!("yerel bir kopya alın: değişken {name}2 = {name}"))
                    }
                    Ro::SelfParam => Diagnostic::error("T100", "bu yöntem 'öz'ü değiştiriyor; tanımda 'değiştir öz' yazın", sp)
                        .label("burada değiştiriliyor")
                        .secondary(decl, "okunur 'öz'")
                        .note("değiştiren yöntem alıcısında işaret istemez: h.yatır(100) (öneri 005, 4.3)")
                        .fix(Span { start: decl.start, end: decl.start }, "değiştir "),
                    Ro::Const => Diagnostic::error("T101", format!("'{name}' sabittir; içi de değiştirilemez"), sp)
                        .secondary(decl, "sabit")
                        .note("değer anlamında sabit derindir: alanları ve öğeleri de değişmez (öneri 005, 4.5)")
                        .suggest("değişmesi gerekiyorsa 'sabit' yerine 'değişken' ile tanımlayın"),
                    Ro::Loop => Diagnostic::error("T101", format!("'{name}' döngü değişkeni öğenin kopyasıdır; değiştirilemez"), sp)
                        .secondary(decl, "döngü değişkeni")
                        .note("öğeyi yerinde değiştirmek için döngü değişkeninin önüne 'değiştir' yazın")
                        .suggest(format!("her değiştir {name} ... içinde"))
                        .fix(Span { start: decl.start, end: decl.start }, "değiştir "),
                    Ro::Bind => Diagnostic::error("T101", format!("'{name}' eşleşen değerin kopyasıdır; değiştirilemez"), sp)
                        .secondary(decl, "bağlama")
                        .suggest(format!("değiştirmek için yerel bir değişkene alın: değişken {name}2 = {name}")),
                    Ro::Capture => Diagnostic::error("T026", format!("'{name}' dış fonksiyondan yakalandı; içi de değiştirilemez"), sp)
                        .label("burada değiştiriliyor")
                        .note("isimsiz fonksiyon dıştaki değişkenin kopyasını görür; kopyaya yazılan her çağrıda kaybolur (öneri 005, 4.7)")
                        .suggest("değişen durum için en dış düzeyde bir değişken kullanın ya da sonucu döndürün"),
                };
                self.err(d);
            }
        }
    }

    /// Ödünç bağlamanın yeri: indis ifadeleri bir kez hesaplanıp gizli yerellere alınır (sonra değişen
    /// bir değişken ödünç verilen yeri kaydırmasın). Yer değilse `None`.
    fn borrow_place(&mut self, e: E, out: &mut Vec<S>) -> Option<E> {
        let E { kind, ty, span } = e;
        let kind = match kind {
            EK::Local(_) | EK::Global(_) => kind,
            EK::Field(x, i) => EK::Field(Box::new(self.borrow_place(*x, out)?), i),
            EK::Index(x, i, k @ (IndexKind::Array | IndexKind::Map)) => {
                let x = self.borrow_place(*x, out)?;
                let i = if matches!(i.kind, EK::Int(_) | EK::Str(_) | EK::Bool(_)) {
                    *i
                } else {
                    let t = self.new_local();
                    let (ity, isp) = (i.ty.clone(), i.span);
                    out.push(S::Let(t, *i));
                    Self::mk(EK::Local(t), ity, isp)
                };
                EK::Index(Box::new(x), Box::new(i), k)
            }
            EK::Unwrap(x) => EK::Unwrap(Box::new(self.borrow_place(*x, out)?)),
            _ => return None,
        };
        Some(E { kind, ty, span })
    }

    /// `name` adını `place` yerine bağlar (kapsamın sonuna dek).
    fn open_borrow(&mut self, name: &Name, place: E, scope: Option<(usize, usize)>) {
        let Some(path) = place_path(&place) else { return };
        let bi = self.cx().borrows.len();
        // Yerin kendi düğümleri (bağlama satırındaki konumlar) gövdede ancak ödünç adının açılımıyla görünür.
        let mut uses = HashSet::new();
        let mut n = &place;
        loop {
            uses.insert((n.span.start, n.span.end));
            match &n.kind {
                EK::Field(x, _) | EK::Index(x, _, _) | EK::Unwrap(x) | EK::Upcast(x) => n = x,
                _ => break,
            }
        }
        let from = |b: &Borrow| b.uses.iter().any(|x| uses.contains(x));
        let parents: Vec<usize> = self.cx().borrows.iter().enumerate().filter(|(_, b)| from(b)).map(|x| x.0).collect();
        self.cx().borrows.push(Borrow { name: name.text.clone(), path, uses, parents, writes: HashSet::new(), scope });
        let id = self.new_local();
        self.mark_local(&name.text, name.span, name.span);
        self.note_type(&name.text, name.span, &place.ty);
        let v = LocalVar {
            id,
            ty: place.ty.clone(),
            constant: false,
            captured: false,
            alias: Some((Rc::new(place), bi)),
            result_at: None,
            task: None,
            at: name.span,
        };
        self.cx().scopes.last_mut().unwrap().insert(name.text.clone(), v);
    }

    /// Ödünç adının kullanımı: kendisi ve türediği ödünçler.
    fn each_borrow(&mut self, i: usize, f: impl Fn(&mut Borrow) -> bool) {
        let all = &mut self.cx().borrows;
        let Some(b) = all.get(i) else { return };
        for j in b.parents.clone().into_iter().chain([i]) {
            f(&mut all[j]);
        }
    }

    /// `old` konumlu ödünç adı açılımı `new` konumuyla yeniden yazıldıysa o da serbesttir.
    pub(crate) fn mark_borrow_use(&mut self, old: Span, new: Span) {
        if let Some(c) = self.ctx.last_mut() {
            for b in c.borrows.iter_mut() {
                if b.uses.contains(&(old.start, old.end)) {
                    b.uses.insert((new.start, new.end));
                }
            }
        }
    }

    /// `place` ödünç adının kendisiyse ona konan değer (`new` konumlu) ada bütün olarak yazılmış sayılır.
    pub(crate) fn mark_borrow_write(&mut self, place: Span, new: Span) {
        if let Some(c) = self.ctx.last_mut() {
            for b in c.borrows.iter_mut().filter(|b| b.uses.contains(&(place.start, place.end))) {
                b.writes.insert((new.start, new.end));
            }
        }
    }

    /// Ödünç süresince ödünç verilen yere ödünç adı dışından erişim: T102. `değiştir m = yer` ödüncü
    /// `m`'nin son kullanıldığı deyimde biter (Rust'ın NLL'i gibi); sonrasında yere doğrudan erişilebilir.
    fn close_borrow(&mut self, body: &[S]) {
        let Some(b) = self.cx().borrows.pop() else { return };
        let body = match b.scope {
            Some(_) => &body[..last_use(body, &b.path, &b.uses, &b.writes).map_or(0, |i| i + 1)],
            None => body,
        };
        if let Some(sp) = foreign_accesses(body, &b.path, &b.uses, &b.writes).first() {
            self.err(
                Diagnostic::error(
                    "T102",
                    format!("bu yer şu anda '{}' adıyla ödünç verildi; bu blokta ona yalnız '{}' ile erişilir", b.name, b.name),
                    *sp,
                )
                .note("aynı yere aynı anda iki yoldan erişim dışlanır (öneri 005, 4.4)")
                .suggest(format!("'{}' adını kullanın ya da erişimi bloğun dışına taşıyın", b.name)),
            );
        }
        if let Root::Global(g) = b.path.0 {
            for sp in crate::erisim::call_spans(self, body) {
                let v = self.block_loans.entry((self.source, sp.start, sp.end)).or_default();
                let p = (g, b.path.1.clone());
                if !v.contains(&p) {
                    v.push(p);
                }
            }
        }
    }

    /// Bloğun sonunda, bu kapsamda açılmış `değiştir m = yer` bağlamalarını kapatır.
    fn close_scope_borrows(&mut self, out: &[S]) {
        let depth = self.cx().scopes.len();
        while let Some(Some((d, start))) = self.cx().borrows.last().map(|b| b.scope) {
            if d != depth {
                break;
            }
            self.close_borrow(&out[start.min(out.len())..]);
        }
    }

    /// Bir `değiştir` argümanı, `değiştir öz` alıcısı ya da değiştiren yerleşiğin alıcısı: aynı çağrıdaki iki
    /// değiştirilen yer örtüşemez (T102).
    fn check_inout_overlap(&mut self, places: &[(&E, Span)]) {
        // Sonraki argümanlar da hesaplandı: verilen yer hâlâ orada mı?
        places.iter().for_each(|(e, _)| self.still_there(e));
        for (i, (a, asp)) in places.iter().enumerate() {
            let Some(pa) = place_path(a) else { continue };
            for (b, bsp) in &places[i + 1..] {
                if place_path(b).is_some_and(|pb| overlaps(&pa, &pb)) {
                    // `v[a..b]` argümanının yeri `v`dir, argümandan önce biter.
                    let parts = a.span.end < asp.end && b.span.end < bsp.end;
                    self.err(
                        Diagnostic::error("T102", "aynı çağrıda aynı yere iki 'değiştir' erişimi", *bsp)
                            .secondary(*asp, "ilk erişim")
                            .note("indisli erişim bütün koleksiyona erişimdir: d[0] ile d[1] de örtüşür (öneri 005, 4.4)")
                            .suggest(if parts {
                                "iki parçayla birlikte çalışan fonksiyona bütün dilimi ve bölme yerini verin: f(değiştir v, m)"
                            } else {
                                "iki öğeyi ara değişkenle değiş tokuş edin: değişken t = d[i]; d[i] = d[j]; d[j] = t"
                            }),
                    );
                    return;
                }
            }
        }
    }

    /// Değiştiren yerleşiğin (`d.ekle`, `h.sil`) alıcısı değiştirilebilir olmalı.
    fn check_native_receiver(&mut self, e: &E) {
        if let EK::Native(id, args) = &e.kind
            && crate::uretici::native_mutates(*id)
            && let Some(r) = args.first()
            // `m.böl(",").çıkar()`: geçici alıcı kaybolur ama sonuç kullanılır.
            && (e.ty == Ty::Nil || place_path(r).is_some())
        {
            self.require_mutable(r, r.span, Mut::Write);
            self.still_there(r);
            self.changed(r);
        }
    }

    pub(crate) fn scope_depth(&self) -> usize {
        self.ctx.last().unwrap().scopes.len()
    }
    /// `depth`ten içerideki kapsamları kaldırır (`show_scopes` geri koyar).
    pub(crate) fn hide_scopes(&mut self, depth: usize) -> Hidden {
        // Orada yazılan koşul her `döndür`de aynı biçimde denetlenir: o ana özgü bilgi kullanılmaz.
        let known = std::mem::replace(&mut self.cx().known, vec![Facts::new(); depth]);
        Hidden(self.cx().scopes.split_off(depth), known)
    }
    pub(crate) fn show_scopes(&mut self, h: Hidden) {
        self.cx().scopes.extend(h.0);
        self.cx().known = h.1;
    }
    /// Bu bağlamdaki yerelin değeri.
    pub(crate) fn param_value(&mut self, name: &str, sp: Span) -> Option<E> {
        let v = self.lookup_local(name)?;
        Some(self.local_expr(&v, sp))
    }
    pub(crate) fn declare_fixed(&mut self, name: &str, ty: Ty) -> LocalId {
        self.declare_local_named(name, Span::default(), ty, true)
    }
    /// Yöntemin ait olduğu tipin adı.
    pub(crate) fn method_owner(&self, f: FuncId) -> Option<&str> {
        let s = self.structs.iter().map(|x| (&x.name, &x.methods));
        s.chain(self.enums.iter().map(|x| (&x.name, &x.methods))).find(|(_, ms)| ms.iter().any(|m| m.1 == f)).map(|x| x.0.as_str())
    }
    pub(crate) fn push_scope(&mut self) {
        self.cx().scopes.push(HashMap::new());
        self.cx().known.push(Facts::new());
    }
    pub(crate) fn pop_scope(&mut self) {
        self.cx().scopes.pop();
        self.cx().known.pop();
    }

    /// Main'in en dış kapsamında mıyız? (Orada tanımlananlar küreseldir.)
    pub(crate) fn at_global_scope(&self) -> bool {
        let c = self.ctx.last().unwrap();
        c.is_main && c.scopes.len() == 1
    }

    /// `level` düzeyindeki bağlamda yereli arar; kapanışlarda gerekirse yakalar.
    fn resolve_local(&mut self, level: usize, name: &str) -> Option<LocalVar> {
        {
            let c = &self.ctx[level];
            for s in c.scopes.iter().rev() {
                if let Some(v) = s.get(name) {
                    return Some(v.clone());
                }
            }
            if let Some(v) = c.capture_names.get(name) {
                return Some(v.clone());
            }
            if !c.is_lambda || level == 0 {
                return None;
            }
        }
        let outer = self.resolve_local(level - 1, name)?;
        // Ödünç adı yakalanırsa yerin o anki değeri kopyalanır (`değiştir` kaçamaz, öneri 005 4.3).
        let alias_capture = outer.alias.as_ref().map(|(p, bi)| {
            let e = (**p).clone();
            if let Some(b) = self.ctx[level - 1].borrows.get_mut(*bi) {
                b.uses.insert((e.span.start, e.span.end));
            }
            e
        });
        // Yakala: kapanış oluşturulurken dış değer kopyalanır.
        let c = &mut self.ctx[level];
        let id = c.next_local;
        c.next_local += 1;
        c.capture_exprs.push(alias_capture.unwrap_or(E { kind: EK::Local(outer.id), ty: outer.ty.clone(), span: Span::default() }));
        c.capture_locals.push(id);
        self.capture_facts(level, outer.id, id);
        if let Some(n) = self.ctx[level - 1].lits.get(&outer.id).copied() {
            self.ctx[level].lits.insert(id, n);
        }
        let c = &mut self.ctx[level];
        let v = LocalVar {
            id,
            ty: outer.ty.clone(),
            constant: true,
            captured: true,
            alias: None,
            result_at: outer.result_at,
            task: outer.task.clone(),
            at: outer.at,
        };
        c.capture_names.insert(name.to_string(), v.clone());
        c.ro.insert(id, (Ro::Capture, name.to_string(), Span::default()));
        Some(v)
    }

    pub(crate) fn local_lit(&self, id: LocalId) -> Option<i64> {
        self.ctx.last()?.lits.get(&id).copied()
    }

    fn lookup_local(&mut self, name: &str) -> Option<LocalVar> {
        let lvl = self.ctx.len() - 1;
        self.resolve_local(lvl, name)
    }

    fn all_names_in_scope(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for c in &self.ctx {
            for s in &c.scopes {
                v.extend(s.keys().cloned());
            }
        }
        v.extend(self.own_items().keys().cloned());
        v.extend(self.modules[PRELUDE as usize].items.keys().cloned());
        v.extend(self.modules[self.cur() as usize].imports.keys().cloned());
        v.extend(imzalar::GLOBAL_NAMES.iter().map(|s| s.to_string()));
        v.extend(KEYWORDS.iter().map(|(k, _)| k.to_string()));
        v
    }

    /// Görünen yereller, içten dışa: ad, tip, sabit mi, tanımın yeri.
    pub(crate) fn visible_locals(&self) -> Vec<(String, Ty, bool, Span)> {
        let mut out = Vec::new();
        for c in self.ctx.iter().rev() {
            for s in c.scopes.iter().rev() {
                let mut v: Vec<_> = s.iter().map(|(n, l)| (n.clone(), l.ty.clone(), l.constant, l.at)).collect();
                v.sort_by(|a, b| a.0.cmp(&b.0));
                out.extend(v);
            }
            if !c.is_lambda {
                break;
            }
        }
        out
    }
    pub(crate) fn module_items(&self, m: ModuleId) -> impl Iterator<Item = (&String, &Item)> {
        self.modules[m as usize].items.iter()
    }
    pub(crate) fn is_public(&self, m: ModuleId, name: &str) -> bool {
        let m = &self.modules[m as usize];
        !m.library || m.public.contains(name)
    }
    /// Bu dosyanın modül erişim adları.
    pub(crate) fn aliases(&self) -> Vec<String> {
        let mut v: Vec<String> = self.modules[self.cur() as usize].imports.keys().cloned().collect();
        v.sort();
        v
    }

    /// Bu dosyanın kullandığı modüllerde `name` adlı açık tanımların ve açık çeşit durumlarının modül adıyla yazımı (`m.ad`,
    /// `m.Tip.Durum`; öneri 002 4.3). `types`: yalnız tip aranıyor, durum sayılmaz.
    fn qualified_names(&self, name: &str, types: bool) -> Vec<String> {
        let mut imports: Vec<(&String, ModuleId)> = self.modules[self.cur() as usize].imports.iter().map(|(a, r)| (a, r.module)).collect();
        imports.sort();
        let (mut out, mut seen) = (Vec::new(), HashSet::new());
        for (a, m) in imports {
            if !seen.insert(m) {
                continue;
            }
            let mi = &self.modules[m as usize];
            match mi.items.get(name) {
                Some(Item::Variant(..) | Item::GenericVariant(..)) | None => {}
                Some(_) if mi.public.contains(name) => out.push(format!("{a}.{name}")),
                _ => {}
            }
            // Aynı adlı durum birkaç çeşitte olabilir; tablo yalnız sonuncuyu tutar.
            if !types {
                let own = self.variant_names.get(name).into_iter().flatten().map(|(e, _)| &self.enums[*e as usize]);
                out.extend(own.filter(|e| e.module == m && e.public && !e.name.contains('<')).map(|e| format!("{a}.{}.{name}", e.name)));
            }
        }
        out
    }

    /// Bulunamayan ad kullanılan modüllerde varsa uzun yazımını önerir. Tek yazım varsa makine düzeltmesi de verilir; birden çoksa
    /// seçmek kullanıcınındır. Doğru: öneri eklendi.
    fn with_qualified(&self, d: Diagnostic, name: &str, sp: Span, types: bool) -> (Diagnostic, bool) {
        let mut names = self.qualified_names(name, types);
        let what =
            if types { "başka modülün tipi modül adıyla yazılır" } else { "başka modülün adları modül adıyla yazılır" };
        match names.len() {
            0 => (d, false),
            1 => {
                let q = names.remove(0);
                (d.note(what).suggest(q.clone()).fix(sp, q), true)
            }
            _ => (d.note(what).suggest(format!("hangisi olduğunu yazın: {}", names.join(" ya da "))), true),
        }
    }

    fn unknown_name(&mut self, name: &str, span: Span) {
        self.unknown_target(name, span, false);
    }

    /// `Print`, `Değilse`: küçük harflisinin karşılığı; küçük harflisi programda tanımlıysa kastedilen odur.
    fn small_hint(&self, name: &str) -> Option<&'static str> {
        let small = crate::yabanci::small(name)?;
        crate::yabanci::hint(&small).filter(|_| !self.all_names_in_scope().iter().any(|n| n.as_str() == small))
    }

    /// `assigned`: ada değer veriliyor (`ad = 5`); büyük olasılıkla tanım unutulmuştur.
    fn unknown_target(&mut self, name: &str, span: Span, assigned: bool) {
        // Tanımı unutulan adın sonraki kullanımları aynı hatanın yankısıdır.
        let define = format!("ilk kez değer verilen ad 'değişken' ile tanımlanır: değişken {name} = ...");
        if self.errors.iter().any(|d| d.suggestion.as_ref() == Some(&define)) {
            return;
        }
        let d = Diagnostic::error("A001", format!("'{name}' tanımlı değil"), span).label("bu ad bulunamadı");
        let (mut d, known) = self.with_qualified(d, name, span, false);
        if known {
            self.err(d);
            return;
        }
        if self.outer_uniques.contains(name) && self.ctx.first().is_some_and(|c| !c.is_main) {
            d = d
                .label("en dış düzeydeki kopyasız değer buradan görünmez")
                .note("kopyasız değerin tek sahibi vardır; fonksiyon onu yalnız parametre olarak alabilir")
                .suggest(format!("parametre ekleyin: fonksiyon f({name}: Tip), değiştirecekse 'değiştir {name}: Tip'"));
            self.err(d);
            return;
        }
        let called = self.called == span;
        if called && matches!(name, "ister" | "sağlar" | "önce") {
            d = d.suggest(match name {
                "önce" => "'önce(x)' yalnız 'sağlar' satırında yazılır: sağlar d.uzunluk() == önce(d.uzunluk())".to_string(),
                _ => format!("sözleşme ayraçsız, fonksiyonun ilk satırlarında yazılır: {name} n > 0"),
            });
        } else if let Some(h) =
            crate::yabanci::hint(name).or_else(|| crate::yabanci::call_hint(name).filter(|_| called)).or_else(|| self.small_hint(name))
        {
            d = d.suggest(format!("Entobi'de bunun karşılığı: {h}"));
            if called && h == crate::yabanci::PRINT && !matches!(name, "printf" | "console") {
                d = d.fix(span, "yaz");
            }
        } else {
            let names = self.all_names_in_scope();
            if let Some(c) = closest(name, names.iter().map(|s| s.as_str())) {
                d = d.suggest(format!("'{c}' mi demek istediniz?"));
                if crate::turkce::to_lower(name) == c {
                    let c = c.to_string();
                    d = d.note("büyük ve küçük harf ayrıdır").fix(span, c);
                }
            } else if assigned {
                d = d.suggest(define);
            } else if called {
                d = d.note(format!("bu adda bir fonksiyon yok; kendiniz yazabilirsiniz: fonksiyon {name}(...) ... son"));
            } else {
                d = d.note(format!("kullanmadan önce tanımlayın: değişken {name} = ..."));
            }
        }
        self.err(d);
    }

    // =====================================================================
    // Deyimler
    // =====================================================================

    pub(crate) fn block_in_scope(&mut self, b: &[Stmt], out: &mut Vec<S>, new_scope: bool) {
        if new_scope {
            self.push_scope();
        }
        for s in b {
            self.stmt(s, out);
        }
        self.close_scope_borrows(out);
        self.close_scope_tasks(out);
        if new_scope {
            self.pop_scope();
        }
    }

    pub(crate) fn for_once(&mut self, s: &Stmt, out: &mut Vec<S>) {
        match s {
            Stmt::For { index, var, iter, body, inout: true, .. } => self.for_inout(index.as_ref(), var, iter, body, out),
            Stmt::For { index, var, iter, body, .. } => self.for_stmt(index.as_ref(), var, iter, body, out),
            _ => unreachable!("döngü deyimi bekleniyordu"),
        }
    }

    /// `değişken g = başlat f(x)`: argümanları yakalayan parametresiz sarmalayıcı kurulur, görev onu çalıştırır.
    fn start_task(&mut self, name: &Name, call: &Expr, sp: Span, out: &mut Vec<S>) {
        let e = self.expr_void_ok(call, None);
        if e.ty.is_unknown() {
            // Ad yine tanınsın: sonraki `g.sonuç()` ikinci bir hata üretmesin.
            self.declare_task(name, Ty::Unknown);
            return;
        }
        let bad = |why: &str| {
            Diagnostic::error("T107", format!("'başlat' burada kullanılamaz: {why}"), call.span)
                .suggest("işi adlandırılmış bir fonksiyona koyun: değişken g = başlat f(...)")
        };
        let (fid, xs) = match e.kind {
            EK::Call(f, xs) => (f, xs),
            _ => {
                self.err(bad("yalnız adlandırılmış bir fonksiyonun çağrısı başlatılabilir"));
                self.declare_task(name, Ty::Unknown);
                return;
            }
        };
        if self.repl && self.at_global_scope() {
            self.err(bad("etkileşimli kabuğun en dış düzeyinde görev başlatılamaz"));
        }
        let sig = self.sigs[fid as usize].clone();
        if sig.inout.iter().any(|b| *b) {
            self.err(bad("'değiştir' parametresi görev sınırını geçemez"));
        }
        if sig.has_slice() {
            self.err(bad("dilim görev sınırını geçemez; görevin belleği ayrıdır, dizi<T> parametresi kopyalar"));
        }
        for (t, what) in sig.params.iter().map(|t| (t, "argüman")).chain([(&e.ty, "sonuç")]) {
            self.need(t, Need::Task, "'başlat'", call.span);
            if let Some(w) = crate::gorev_denetimi::blocked(self, t) {
                self.err(Diagnostic::error("T109", format!("{what} görev sınırını geçemez: {w}"), call.span).note(
                    "görevin kendi belleği vardır; yalnız sayı, metin, mantık ve bunlardan kurulan dizi, harita, yapı, çeşit taşınır",
                ));
            }
        }
        let n = xs.len() as u32;
        let args = (0..n).zip(&sig.params).map(|(i, t)| Self::mk(EK::Local(i), t.clone(), sp)).collect();
        let thunk = self.funcs.len() as FuncId;
        self.funcs.push(Some(IrFunc {
            name: "<görev>".into(),
            num_params: 0,
            num_locals: n,
            captures: (0..n).collect(),
            body: vec![S::Return(Some(Self::mk(EK::Call(fid, args), e.ty.clone(), sp)))],
            ret: e.ty.clone(),
            span: sp,
            source: self.source,
        }));
        self.sigs.push(FnSig {
            name: "<görev>".into(),
            param_names: vec![],
            params: vec![],
            ret: e.ty.clone(),
            defaults: vec![],
            throws: None,
            two_channel: false,
            module: self.cur(),
            public: false,
            inout: vec![],
            unsafe_: false,
        });
        self.task_starts.push(crate::gorev_denetimi::TaskStart {
            thunk,
            func: fid,
            caps: sig.params.clone(),
            ret: e.ty.clone(),
            span: call.span,
            source: self.source,
            consts: Vec::new(),
        });
        let f = Self::mk(EK::Closure(thunk, xs), Ty::func(vec![], e.ty.clone()), sp);
        let id = self.declare_task(name, e.ty);
        out.push(S::Let(id, Self::mk(EK::Native(Native::GorevBaslat as u16, vec![f]), Ty::Int, sp)));
    }

    fn declare_task(&mut self, name: &Name, ret: Ty) -> LocalId {
        if self.ctx.last().unwrap().scopes.last().unwrap().contains_key(&name.text) {
            self.err(Diagnostic::error("A002", format!("'{}' bu blokta zaten tanımlı", name.text), name.span));
        }
        self.alias_shadow(name);
        let result_at = self.note_result(name, &ret);
        let id = self.declare_local_ro(name, Ty::Int, Ro::Const);
        let loops = self.cx().loops;
        if let Some(v) = self.cx().scopes.last_mut().unwrap().get_mut(&name.text) {
            v.result_at = result_at;
            v.task = Some((ret, loops, name.span));
        }
        id
    }

    /// Kopyasız değerin sahibi olan değişken; en dış düzeyde de ana gövdenin yerelidir.
    pub(crate) fn declare_unique(&mut self, name: &Name, constant: bool, ty: Ty) -> LocalId {
        if self.ctx.last().unwrap().scopes.last().unwrap().contains_key(&name.text) {
            self.err(Diagnostic::error("A002", format!("'{}' bu blokta zaten tanımlı", name.text), name.span));
        }
        self.alias_shadow(name);
        if constant { self.declare_local_ro(name, ty, Ro::Const) } else { self.declare_local_named(&name.text, name.span, ty, false) }
    }

    /// Bloktan çıkışta yapılacak iş: görev beklenir. `loops`: en az bu döngü derinliğinde tanımlananlar.
    fn leave_action(v: &LocalVar, loops: u32) -> Option<(LocalId, S)> {
        if v.captured {
            return None;
        }
        match &v.task {
            Some(t) if t.1 >= loops => Some((v.id, Self::task_join((v.id, t.2)))),
            _ => None,
        }
    }

    /// Bekleme kodda yazmaz: orada çıkan panik, görevin başlatıldığı satırı gösterir.
    fn task_join((id, sp): (LocalId, Span)) -> S {
        let g = Self::mk(EK::Local(id), Ty::Int, sp);
        S::Expr(Self::mk(EK::Native(Native::GorevKapat as u16, vec![g]), Ty::Nil, sp))
    }

    /// Bloğun olağan sonu: bu kapsamda başlatılan görevler beklenir.
    fn close_scope_tasks(&mut self, out: &mut Vec<S>) {
        // Hata verebilen görevin sonucu, bloğun sonuna varan her yolda okunmalı (hiç okunmuyorsa `check_unread_results` söyler).
        let mut watch: Vec<(LocalId, ResultAt)> = self
            .ctx
            .last()
            .unwrap()
            .scopes
            .last()
            .unwrap()
            .values()
            .filter(|v| v.task.is_some() && !v.captured)
            .filter_map(|v| v.result_at.map(|r| (v.id, r)))
            .collect();
        watch.sort();
        let throws = self.ctx.last().unwrap().throws.is_some();
        for (id, at) in watch {
            let Some((name, sp, true)) = self.results.get(&at).cloned() else { continue };
            if !crate::gorev_denetimi::read_on_all_paths(out, id, throws) {
                self.err(
                    Diagnostic::error("T084", "hata yok sayılamaz", sp)
                        .label(format!("'{name}' görevinin sonucu bazı yollarda okunmuyor"))
                        .note("görev hata verebilir; okunmayan yolda hatası sessizce kaybolur")
                        .suggest(format!("sonucu koşullu bölümden önce alın: değişken x = {name}.sonuç() yakala h => ...")),
                );
            }
        }
        let here = self.ctx.last().unwrap().scopes.last().unwrap().values();
        let mut ids: Vec<(LocalId, S)> = here.filter_map(|v| Self::leave_action(v, 0)).collect();
        ids.sort_by_key(|x| x.0);
        if !ids.is_empty() && !returns(out) {
            out.extend(ids.into_iter().map(|x| x.1));
        }
    }

    /// Erken çıkışta beklenecek görevler: bu fonksiyonda, en az `loops` döngü derinliğinde tanımlananlar.
    fn open_tasks(&self, loops: u32) -> Vec<S> {
        let scopes = &self.ctx.last().unwrap().scopes;
        let mut ids: Vec<(LocalId, S)> = scopes.iter().flat_map(|s| s.values()).filter_map(|v| Self::leave_action(v, loops)).collect();
        ids.sort_by_key(|x| x.0);
        ids.into_iter().map(|x| x.1).collect()
    }

    /// `döndür x`, `fırlat h`: önce değer hesaplanır, sonra fonksiyonun açık görevleri beklenir.
    fn close_tasks_before_return(&mut self, out: &mut Vec<S>) {
        let joins = self.open_tasks(0);
        if joins.is_empty() {
            return;
        }
        let Some(S::Return(v)) = out.pop() else { return };
        let mut hoist = |c: &mut Checker, e: E| {
            let id = c.new_local();
            let r = Self::mk(EK::Local(id), e.ty.clone(), e.span);
            out.push(S::Let(id, e));
            r
        };
        // İki kanallı fonksiyonda dönüş `Tamam(x)` biçiminde kalmalı (üretici onu nesnesiz döndürür): x öne alınır.
        let throws = self.ctx.last().unwrap().throws.is_some();
        let v = v.map(|e| match e.kind {
            EK::NewVariant(id, tag, mut xs) if throws && xs.len() == 1 => {
                let x = hoist(self, xs.remove(0));
                Self::mk(EK::NewVariant(id, tag, vec![x]), e.ty, e.span)
            }
            _ => hoist(self, e),
        });
        out.extend(joins);
        out.push(S::Return(v));
    }

    pub(crate) fn stmt(&mut self, s: &Stmt, out: &mut Vec<S>) {
        let outer = self.enter_stmt(match s {
            Stmt::Let { .. } | Stmt::Assign { .. } | Stmt::Expr(_) | Stmt::Return(..) | Stmt::If { .. } | Stmt::Match { .. } => {
                Some(s.span())
            }
            _ => None,
        });
        self.stmt_inner(s, out);
        self.enter_stmt(outer);
        if matches!(s, Stmt::Return(..) | Stmt::Throw(..)) && matches!(out.last(), Some(S::Return(_))) {
            self.close_tasks_before_return(out);
        }
    }

    fn stmt_inner(&mut self, s: &Stmt, out: &mut Vec<S>) {
        match s {
            Stmt::Let { name, init, inout: true, .. } => {
                // `değiştir m = yer` (öneri 005, S-8): m kapsam sonuna dek yerin adıdır.
                if self.at_global_scope() {
                    self.inout_not_here(name.span, "programın en dış düzeyi (bağlama bir blok ya da fonksiyon içinde yazılır)");
                    return;
                }
                let e = self.expr(init, None);
                if e.ty.is_unknown() {
                    return;
                }
                let bit = crate::bitler::is_bit_read(&e);
                // Ad, yazılmış tipiyle bağlanır (`T?`); o an dolu olduğu bilgisi yanında gelir ve ada yazılınca güncellenir.
                let (e, why) = self.unviewed(e);
                let Some(place) = self.borrow_place(e, out) else {
                    if bit {
                        self.no_bit_borrow(init.span);
                        return;
                    }
                    self.require_mutable(&Self::mk(EK::Nil, Ty::Unknown, init.span), init.span, Mut::Inout);
                    return;
                };
                if let Some(why) = why {
                    self.assume(&place, why);
                }
                // Bağlamak yazma değildir: bilinenler ada yazılınca unutulur.
                self.require_mutable(&place, init.span, Mut::Write);
                self.alias_shadow(name);
                let depth = self.cx().scopes.len();
                let start = out.len();
                self.open_borrow(name, place, Some((depth, start)));
            }
            Stmt::Let { name, ty, init, span, .. } if matches!(&init.kind, ExprKind::Call(c, _) if matches!(&c.kind, ExprKind::Ident(n) if n == "<başlat>")) =>
            {
                let ExprKind::Call(_, a) = &init.kind else { unreachable!() };
                if let Some(t) = ty {
                    self.err(
                        Diagnostic::error("T107", "görev değişkenine tip yazılmaz", t.span())
                            .suggest(format!("değişken {} = başlat f(...)", name.text)),
                    );
                }
                self.start_task(name, &a[0].value, *span, out);
            }
            Stmt::Let { name, constant, ty, init, span, .. } => {
                let want = ty.as_ref().map(|t| self.owner_type(t));
                let e = self.expr(init, want.as_ref());
                let e = match &want {
                    Some(w) if self.is_unique(&e.ty) => self.coerce(e, w, init.span),
                    _ => e,
                };
                let e = match self.unique_let(name, *constant, e, *span, out) {
                    Ok(()) => return,
                    Err(e) => e,
                };
                let known = if *constant && want.is_none() { self.const_of(&e) } else { None };
                let given = e.ty.clone();
                let e = match &want {
                    Some(w) => self.coerce(e, w, init.span),
                    // `değişken a: tam? = 3`ten sonra `değişken b = a`: tipi `a`nınki gibi `tam?`dır, o an dolu olduğu da bilinir.
                    None => match self.unviewed(e) {
                        (raw, Some(Why::Write)) => raw,
                        (raw, Some(Why::Test)) => self.view(raw),
                        (e, None) => e,
                    },
                };
                let vty = match &want {
                    Some(w) => w.clone(),
                    None => self.infer_var_type(&e, name, *span),
                };
                let as_global = self.at_global_scope()
                    && (self.repl || self.module || self.fn_names.contains(&name.text) || self.ctx.last().unwrap().next_local > 150);
                if self.at_global_scope() && !as_global {
                    // Fonksiyonlarda kullanılmayan en dış düzey değişken: ana programın yazmacında.
                    if BUILTIN_TYPES.contains(&name.text.as_str()) {
                        self.declare_item(name, Item::Global(0));
                        return;
                    }
                    match self.own_items().get(&name.text).cloned() {
                        Some(Item::Variant(eid, _)) if !self.repl => self.warn_variant_shadow(name, eid),
                        Some(Item::Variant(..)) | None => {}
                        Some(_) => {
                            self.err(Diagnostic::error("A002", format!("'{}' zaten tanımlı", name.text), name.span).label("ikinci tanım"))
                        }
                    }
                    if self.ctx.last().unwrap().scopes.last().unwrap().contains_key(&name.text) {
                        self.err(
                            Diagnostic::error("A002", format!("'{}' zaten tanımlı", name.text), name.span)
                                .suggest(format!("yeni değer atamak için 'değişken' yazmadan: {} = ...", name.text)),
                        );
                    }
                    self.alias_shadow(name);
                    let result_at = self.note_result(name, &vty);
                    let id = if *constant {
                        self.declare_local_ro(name, vty, Ro::Const)
                    } else {
                        self.declare_local_named(&name.text, name.span, vty, false)
                    };
                    if let Some(v) = self.cx().scopes.last_mut().unwrap().get_mut(&name.text) {
                        v.result_at = result_at;
                    }
                    if let Some(n) = known {
                        self.cx().lits.insert(id, n);
                    }
                    if self.is_search(&e) {
                        self.cx().searches.insert(id);
                    }
                    let place = E { kind: EK::Local(id), ty: self.local_ty(id), span: name.span };
                    out.push(S::Let(id, e));
                    self.wrote(&place, &given);
                } else if as_global {
                    if BUILTIN_TYPES.contains(&name.text.as_str()) {
                        self.declare_item(name, Item::Global(0));
                        return;
                    }
                    let gid = self.globals.len() as GlobalId;
                    // Kabukta sonraki girdi, açık küreseli başka modül okuyabilir.
                    if !self.repl
                        && !self.modules[self.cur() as usize].public.contains(&name.text)
                        && let Some(at) = self.note_result(name, &vty)
                    {
                        self.result_globals.insert(gid, at);
                    }
                    // Fonksiyonların yazmadığı ad yerel gibidir: çağrı onu değiştiremez.
                    let shared =
                        self.repl || self.modules[self.cur() as usize].public.contains(&name.text) || self.fn_writes.contains(&name.text);
                    if *constant || !shared {
                        self.steady.insert(gid);
                    }
                    let place = E { kind: EK::Global(gid), ty: vty.clone(), span: name.span };
                    self.note_type(&name.text, name.span, &vty);
                    self.globals.push(GlobalInfo { name: name.text.clone(), ty: vty, constant: *constant });
                    if let Some(n) = known {
                        self.global_lits.insert(gid, n);
                    }
                    if self.is_search(&e) {
                        self.global_searches.insert(gid);
                    }
                    if self.declare_item(name, Item::Global(gid)) {
                        out.push(S::SetGlobal(gid, e));
                        self.wrote(&place, &given);
                    }
                } else {
                    if self.ctx.last().unwrap().scopes.last().unwrap().contains_key(&name.text) {
                        self.err(
                            Diagnostic::error("A002", format!("'{}' bu blokta zaten tanımlı", name.text), name.span)
                                .suggest(format!("yeni değer atamak için 'değişken' yazmadan: {} = ...", name.text)),
                        );
                    }
                    self.alias_shadow(name);
                    let result_at = self.note_result(name, &vty);
                    let id = if *constant {
                        self.declare_local_ro(name, vty, Ro::Const)
                    } else {
                        self.declare_local_named(&name.text, name.span, vty, false)
                    };
                    if let Some(v) = self.cx().scopes.last_mut().unwrap().get_mut(&name.text) {
                        v.result_at = result_at;
                    }
                    if let Some(n) = known {
                        self.cx().lits.insert(id, n);
                    }
                    if self.is_search(&e) {
                        self.cx().searches.insert(id);
                    }
                    let place = E { kind: EK::Local(id), ty: self.local_ty(id), span: name.span };
                    out.push(S::Let(id, e));
                    self.wrote(&place, &given);
                }
            }
            Stmt::Assign { target, op, value, span } => self.assign(target, *op, value, *span, out),
            Stmt::Expr(e) => {
                // Değeri kullanılmayan `f() yakala h => eylem`: kollar değer üretmek zorunda değil.
                let ex = match &e.kind {
                    ExprKind::Catch(c) => self.catch_expr(c, e.span, true, None),
                    ExprKind::Unsafe(head, x) if matches!(x.kind, ExprKind::Catch(_)) => {
                        let ExprKind::Catch(c) = &x.kind else { unreachable!() };
                        self.claimed(*head, |s| s.catch_expr(c, x.span, true, None))
                    }
                    _ => self.expr_void_ok(e, None),
                };
                if self.result_parts(&ex.ty).is_some() {
                    self.err(
                        Diagnostic::error("T084", "hata yok sayılamaz", e.span)
                            .label("bu işlem hata döndürebilir")
                            .note("hatayı iletin ya da yerinde ele alın; bilerek yok saymak da açıkça yazılır")
                            .suggest("dene ... (hatayı iletir) — ya da: ... yakala _ => yok"),
                    );
                }
                // Değer üretmeyen ifade (çağrı, `a?.b()` gibi) zaten yan etkisi için yazılır.
                let no_value = matches!(ex.ty, Ty::Unknown | Ty::Never) || (ex.ty == Ty::Nil && !matches!(ex.kind, EK::Nil));
                let e = if let ExprKind::Unsafe(_, x) = &e.kind { x } else { e };
                let call = |x: &Expr| matches!(x.kind, ExprKind::Call(..));
                let is_call = call(e) || matches!(&e.kind, ExprKind::Try(x) if call(x));
                if let EK::Native(id, args) = &ex.kind
                    && let Some(n) = Native::ALL.get(*id as usize)
                    && crate::kutuphane::imzalar::only_value(*n)
                {
                    let name = n.name();
                    let mut d = Diagnostic::warning("U016", format!("'{name}' yeni değer verir, sonucu kullanılmıyor"), e.span).note(
                        if matches!(n, Native::DiziDonustur | Native::DiziSuz) {
                            "diziyi değiştirmez; her öğeyle bir iş yapılacaksa 'her x dizi içinde' döngüsü yazılır"
                        } else {
                            "yazıldığı değeri değiştirmez; bu satırın etkisi yok"
                        },
                    );
                    if let ExprKind::Call(f, _) = &e.kind
                        && let ExprKind::Field(x, _) = &f.kind
                        && let ExprKind::Ident(v) = &x.kind
                        && args.first().is_some_and(|a| a.ty == ex.ty)
                    {
                        let list = if args.len() == 1 { "" } else { "..." };
                        d = d.suggest(format!("değişken güncellenecekse: {v} = {v}.{name}({list})"));
                    } else {
                        d = d.suggest("sonucu bir değişkene verin ya da yaz(...) ile yazdırın");
                    }
                    self.warnings.push(d);
                }
                if !is_call && !no_value && !crate::aygit::is_register(&ex) {
                    self.warnings.push(
                        Diagnostic::warning("U001", "ifadenin değeri kullanılmıyor", e.span)
                            .suggest("yazdırmak için yaz(...) kullanın ya da bir değişkene atayın"),
                    );
                }
                out.push(S::Expr(ex));
            }
            Stmt::If { branches, otherwise, .. } => {
                let mut brs = Vec::new();
                let mut ends = Vec::new();
                self.push_scope();
                for (cond, body) in branches {
                    // Önceki koşulların tutmadığı bilinir: eğer x == yok ise … yoksa eğer x > 0 ise (burada x: T).
                    let c = self.expr(cond, Some(&Ty::Bool));
                    let c = self.coerce(c, &Ty::Bool, cond.span);
                    let (yes, no) = self.narrowing(cond);
                    let tested = self.levels();
                    let (b, end) = self.branch(yes, body);
                    ends.extend(end);
                    self.set_levels(tested);
                    self.learn_all(no);
                    brs.push((c, b));
                }
                let els = match otherwise {
                    Some(b) => {
                        let (b, end) = self.branch(Vec::new(), b);
                        ends.extend(end);
                        Some(b)
                    }
                    None => {
                        ends.push(self.facts());
                        None
                    }
                };
                self.pop_scope();
                self.join(ends);
                out.push(S::If(brs, els));
            }
            Stmt::While { .. } | Stmt::Loop { .. } | Stmt::For { .. } => self.loop_stmt(s, out),
            Stmt::Give(x) => {
                let (res, expect) = self.cx().gives.last().cloned().unwrap();
                let v = self.expr(x, expect.as_ref());
                out.push(if v.ty == Ty::Never { S::Expr(v) } else { S::SetLocal(res, v) });
            }
            Stmt::Break(sp) | Stmt::Continue(sp) => {
                if self.ctx.last().unwrap().loops == 0 {
                    let w = if matches!(s, Stmt::Break(_)) { "dur" } else { "devam" };
                    self.err(Diagnostic::error("T020", format!("'{w}' yalnızca döngü içinde kullanılabilir"), *sp));
                }
                self.note_exit(matches!(s, Stmt::Break(_)));
                let loops = self.cx().loops;
                out.extend(self.open_tasks(loops));
                out.push(if matches!(s, Stmt::Break(_)) { S::Break } else { S::Continue });
            }
            Stmt::Return(_, sp) | Stmt::Throw(_, sp) if self.here().value_of.is_some() => {
                let (at, w) = (self.here().value_of.unwrap(), if matches!(s, Stmt::Return(..)) { "döndür" } else { "fırlat" });
                self.err(
                    Diagnostic::error("S041", format!("{at} içinde '{w}' yazılmaz"), *sp)
                        .note("orada yalnız bir değer hesaplanır; fonksiyondan çıkılamaz")
                        .suggest("çıkış yerine bir değer yazın: x ?? 0"),
                );
            }
            Stmt::Return(v, sp) => {
                if self.ctx.last().unwrap().is_main {
                    self.err(
                        Diagnostic::error("T021", "'döndür' yalnızca fonksiyon içinde kullanılabilir", *sp)
                            .suggest("programı sonlandırmak için çık(0) kullanın"),
                    );
                    return;
                }
                if self.ctx.last().unwrap().short.is_some_and(|at| at != *sp) {
                    self.err(
                        Diagnostic::error("S034", "kısa fonksiyonda 'döndür' yazılmaz", *sp)
                            .note("gövde tek ifadedir, değeri kendiliğinden döner")
                            .suggest("değeri yazın: f(x) yakala _ => 0 — erken çıkmak gerekiyorsa uzun biçim: fonksiyon(...) -> ... son"),
                    );
                    return;
                }
                let ret = self.ctx.last().unwrap().ret.clone();
                if let Some(id) = self.ctx.last().unwrap().acc_ret {
                    if let Some(v) = v {
                        self.err(
                            Diagnostic::error("T022", "'değiştir' biriktiricili fonksiyon değer döndürmez", v.span)
                                .note("biriktirici yerinde değişir ve kendiliğinden döner; değersiz 'döndür' erken çıkar"),
                        );
                    }
                    out.push(S::Return(Some(Self::mk(EK::Local(id), ret, *sp))));
                    return;
                }
                if let Some((ok, _)) = self.ctx.last().unwrap().throws.clone() {
                    // Hatalı fonksiyonda 'döndür' her zaman başarıdır (öneri 001, 4.3).
                    let val = match v {
                        None => {
                            if ok != Ty::Nil && !ok.is_unknown() {
                                let r = self.tn(&ok);
                                self.err(
                                    Diagnostic::error("T022", format!("'döndür' bir '{r}' değeri vermeli"), *sp)
                                        .suggest("örnek: döndür sonuç"),
                                );
                            }
                            Self::mk(EK::Nil, Ty::Nil, *sp)
                        }
                        Some(v) if ok == Ty::Nil => {
                            let e = self.expr_void_ok(v, None);
                            if e.ty != Ty::Nil && !e.ty.is_unknown() {
                                let got = self.tn(&e.ty);
                                self.err(
                                    Diagnostic::error("T022", "bu fonksiyon başarıda değer döndürmez", v.span)
                                        .label(format!("'{got}' döndürülüyor")),
                                );
                            }
                            e
                        }
                        Some(v) => {
                            let e = self.expr(v, Some(&ok));
                            let e = self.coerce(e, &ok, v.span);
                            self.move_here(e)
                        }
                    };
                    let val = self.keep_promises(val, *sp, out);
                    let r = self.result_value(&ret, 0, val, *sp);
                    out.push(S::Return(Some(r)));
                    return;
                }
                match v {
                    None => {
                        if ret != Ty::Nil && !ret.is_unknown() {
                            let r = self.tn(&ret);
                            self.err(
                                Diagnostic::error("T022", format!("'döndür' bir '{r}' değeri vermeli"), *sp).suggest("örnek: döndür sonuç"),
                            );
                        }
                        self.keep_promises(Self::mk(EK::Nil, Ty::Nil, *sp), *sp, out);
                        out.push(S::Return(None));
                    }
                    Some(v) => {
                        if ret == Ty::Nil {
                            // Değer döndürmeyen fonksiyonda 'döndür g()' (g de değer döndürmüyor) serbest.
                            let e = self.expr_void_ok(v, None);
                            if e.ty != Ty::Nil && !e.ty.is_unknown() {
                                let got = self.tn(&e.ty);
                                self.err(
                                    Diagnostic::error("T022", "bu fonksiyon değer döndürmez", v.span)
                                        .label(format!("'{got}' döndürülüyor"))
                                        .suggest(format!("fonksiyon imzasına dönüş tipi ekleyin: ... -> {got}")),
                                );
                            }
                            let e = self.keep_promises(e, *sp, out);
                            out.push(S::Return(Some(e)));
                        } else {
                            let e = self.expr(v, Some(&ret));
                            let e = self.coerce(e, &ret, v.span);
                            let e = self.move_here(e);
                            let e = self.keep_promises(e, *sp, out);
                            out.push(S::Return(Some(e)));
                        }
                    }
                }
            }
            Stmt::Contract { ensures, span, .. } => self.misplaced_contract(*ensures, *span),
            Stmt::Fn(d) => {
                // İç fonksiyon: kapanış olarak yerel sabite bağlanır.
                let lambda = Expr { kind: ExprKind::Lambda(Box::new(d.clone())), span: d.span };
                let e = self.expr(&lambda, None);
                if self.at_global_scope() {
                    // check_program bunları zaten ele aldı; buraya yalnız iç bloklardan gelinir.
                    return;
                }
                let id = self.declare_local_named(&d.name.text, d.name.span, e.ty.clone(), true);
                out.push(S::Let(id, e));
            }
            Stmt::Struct(d) => self.not_top(d.span, "yapı"),
            Stmt::Enum(d) => self.not_top(d.span, "çeşit"),
            Stmt::Interface(d) => self.not_top(d.span, "arayüz"),
            Stmt::Import { span, .. } => self.not_top(*span, "kullan"),
            Stmt::Match { subject, arms, default, span } => self.match_stmt(subject, arms, default.as_ref(), *span, out),
            Stmt::Try { span, .. } => {
                // Gövde denetlenmez: içindeki eski 'fırlat'lar zincirleme hata üretmesin.
                self.err(
                    Diagnostic::error("T089", "eski 'dene … yakala … son' bloğu kaldırıldı", *span)
                        .note("beklenen hatalar artık değer olarak döner; programcı hataları (dizi sınırı, sıfıra bölme, panik) tutulamaz")
                        .suggest("hatayı yerinde ele alın: f() yakala h => ...  — ya da iletin: dene f()"),
                );
            }
            Stmt::Throw(e, sp) if self.ctx.last().unwrap().throws.is_some() => {
                // Hatalı fonksiyonda 'fırlat' hatayı değer olarak döndürür; yığın çözülmez.
                let (_, h) = self.ctx.last().unwrap().throws.clone().unwrap();
                let ret = self.ctx.last().unwrap().ret.clone();
                let ex = self.expr(e, Some(&h));
                let conv = self.convert_err(ex, &h, e.span);
                // Hata dönüş izi burada başlar (öneri 001, 4.7).
                let c = self.new_local();
                let ht = conv.ty.clone();
                // IzBasla izi başlatır ve oluşumu (gerekirse kopyasını) döndürür.
                out.push(S::Let(c, self.start_trace(conv, ht, *sp)));
                let cv = Self::mk(EK::Local(c), h, *sp);
                let r = self.result_value(&ret, 1, cv, *sp);
                out.push(S::Return(Some(r)));
            }
            Stmt::Throw(e, sp) if self.ctx.last().unwrap().is_main => {
                // En dış düzeyde 'fırlat' programı hatayla bitirir (çıkış kodu 1), en dış 'dene' gibi.
                let hata = Ty::Struct(HATA_STRUCT);
                let ex = self.expr(e, Some(&hata));
                let conv = self.convert_err(ex, &hata, e.span);
                let c = self.new_local();
                out.push(S::Let(c, self.start_trace(conv, hata.clone(), *sp)));
                let cv = Self::mk(EK::Local(c), hata, *sp);
                out.push(S::Expr(Self::mk(EK::Native(Native::AnaHata as u16, vec![cv]), Ty::Never, *sp)));
            }
            Stmt::Throw(e, sp) => {
                let _ = self.expr(e, None);
                self.err(
                    Diagnostic::error("T090", "'fırlat' yalnız hata döndürebilen fonksiyonda kullanılabilir", *sp)
                        .note("fonksiyon hata verebileceğini imzasında söylemeli; çağıran da onu ele almak zorunda kalır")
                        .suggest("imzaya ekleyin: fonksiyon ad(...) -> T fırlatır Hata — programcı hatası için: panik(\"...\")"),
                );
            }
        }
    }

    fn not_top(&mut self, span: Span, what: &str) {
        if self.at_global_scope() {
            return;
        }
        self.err(Diagnostic::error("T024", format!("'{what}' yalnızca dosyanın en dış düzeyinde kullanılabilir"), span));
    }

    fn infer_var_type(&mut self, e: &E, name: &Name, span: Span) -> Ty {
        match &e.ty {
            Ty::Nil => {
                self.err(
                    Diagnostic::error("T003", format!("'{}' değişkeninin tipi çıkarılamadı", name.text), span)
                        .note("'yok' tek başına tip belirtmez")
                        .suggest(format!("tipi yazın: değişken {}: metin? = yok", name.text)),
                );
                Ty::Unknown
            }
            Ty::Never => Ty::Unknown,
            // Başlangıç ifadesi zaten hata verdi; ikinci (zincirleme) hata yazılmaz.
            Ty::Unknown => Ty::Unknown,
            t if contains_unknown(t) => {
                self.err(
                    Diagnostic::error("T003", format!("'{}' değişkeninin tipi çıkarılamadı", name.text), span)
                        .note("boş dizi ya da haritanın öğe tipi belli değil")
                        .suggest(format!("tipi yazın: değişken {}: dizi<tam> = []", name.text)),
                );
                Ty::Unknown
            }
            t => t.clone(),
        }
    }

    /// Yere yazılacak değer ve dönüştürülmeden önceki tipi. `read`: yerin okunuşu (`yok` olmadığı biliniyorsa `T`).
    fn assigned(&mut self, place: &E, read: E, op: Option<BinOp>, value: &Expr, span: Span) -> (E, Ty) {
        let Some(op) = op else {
            let e = self.expr(value, Some(&place.ty));
            let given = e.ty.clone();
            return (self.coerce(e, &place.ty, value.span), given);
        };
        let ty = read.ty.clone();
        let e = self.compound(op, read, value, &ty, span);
        (self.coerce(e, &place.ty, span), ty)
    }

    fn assign(&mut self, target: &Expr, op: Option<BinOp>, value: &Expr, span: Span, out: &mut Vec<S>) {
        match &target.kind {
            ExprKind::Ident(name) if self.lookup_local(name).is_some_and(|v| v.alias.is_some()) => {
                // Ödünç adına atama yere yazar: `x = v` → `d[i] = v`.
                let v = self.lookup_local(name).unwrap();
                self.mark_local(name, target.span, v.at);
                let read = self.local_expr(&v, target.span);
                let place = self.unviewed(read.clone()).0;
                let (rhs, given) = self.assigned(&place, read, op, value, span);
                let at = rhs.span;
                if let Some((_, bi)) = v.alias {
                    self.each_borrow(bi, |b| b.writes.insert((at.start, at.end)));
                }
                if let Some(s) = place_setter(&place, rhs) {
                    out.push(s);
                }
                self.wrote(&place, &given);
            }
            ExprKind::Ident(name)
                if crate::bellek::value_mode()
                    && self.lookup_local(name).is_some_and(|v| {
                        self.ctx
                            .last()
                            .unwrap()
                            .ro
                            .get(&v.id)
                            .is_some_and(|r| matches!(r.0, Ro::Param | Ro::LambdaParam | Ro::AccParam | Ro::SelfParam | Ro::Loop))
                    }) =>
            {
                let v = self.lookup_local(name).unwrap();
                self.mark_local(name, target.span, v.at);
                let e = self.local_expr(&v, target.span);
                self.require_mutable(&e, target.span, Mut::Write);
                let _ = self.expr(value, None);
            }
            ExprKind::Ident(name) => {
                self.probe_names(name, target.span, None);
                let (read, constant, captured, write): (E, bool, bool, Box<dyn Fn(E) -> S>) = if let Some(v) = self.lookup_local(name) {
                    self.mark_local(name, target.span, v.at);
                    let id = v.id;
                    (self.local_expr(&v, target.span), v.constant, v.captured, Box::new(move |e| S::SetLocal(id, e)))
                } else {
                    match self.find_at(name, target.span) {
                        Some(Item::Global(g)) => {
                            self.mark_name(name, target.span, &Item::Global(g));
                            let gi = self.globals[g as usize].clone();
                            (
                                self.view(E { kind: EK::Global(g), ty: gi.ty.clone(), span: target.span }),
                                gi.constant,
                                false,
                                Box::new(move |e| S::SetGlobal(g, e)),
                            )
                        }
                        Some(_) => {
                            self.err(Diagnostic::error("T025", format!("'{name}' bir değişken değil, değer atanamaz"), target.span));
                            return;
                        }
                        None => {
                            self.unknown_target(name, target.span, op.is_none());
                            return;
                        }
                    }
                };
                if captured {
                    self.err(
                        Diagnostic::error("T026", format!("'{name}' dış fonksiyondan yakalandı, değiştirilemez"), target.span)
                            .note("isimsiz fonksiyonlar dıştaki değişkenlerin kopyasını görür")
                            .suggest(if crate::bellek::value_mode() {
                                "değişen durum için en dış düzeyde bir değişken kullanın ya da sonucu döndürün"
                            } else {
                                "değişen bir durum için bir dizi ya da yapı kullanın"
                            }),
                    );
                } else if constant {
                    self.err(
                        Diagnostic::error("T027", format!("'{name}' sabittir, değeri değiştirilemez"), target.span)
                            .suggest(format!("değişmesi gerekiyorsa 'sabit' yerine 'değişken' ile tanımlayın")),
                    );
                }
                let place = self.unviewed(read.clone()).0;
                let (rhs, given) = self.assigned(&place, read, op, value, span);
                out.push(write(rhs));
                self.wrote(&place, &given);
            }
            ExprKind::Index(obj, idx) => {
                let (o, big) = self.index_base(obj);
                if matches!(o.ty, Ty::Device(_)) {
                    let at = self.device_item(o, big, idx, target.span);
                    return self.device_assign(at, target, op, value, out);
                }
                self.require_mutable(&o, target.span, Mut::Write);
                if self.part_as_value(&o, idx, target.span) {
                    let _ = self.expr(value, None);
                    return;
                }
                let i = self.expr(idx, narrow_key(&o.ty));
                let Some((kind, ity, vty)) = self.index_types(&o, &i, target.span, true) else { return };
                let i = self.coerce(wide_index(i, kind), &ity, idx.span);
                let (o, i) = self.slice_index(o, i);
                match op {
                    None => {
                        let place = E { kind: EK::Index(Box::new(o), Box::new(i), kind), ty: vty, span: target.span };
                        let (v, given) = self.assigned(&place, place.clone(), None, value, span);
                        self.still_there(&place);
                        self.wrote(&place, &given);
                        out.extend(place_setter(&place, v));
                    }
                    Some(op) => {
                        // a[i] op= v  →  t1 = a; t2 = i; t1[t2] = t1[t2] op v
                        // (a ve i zaten yerel değişken ya da sabitse kopya alınmaz)
                        let t1 = self.stable_place(o, out);
                        self.mark_borrow_use(t1.span, target.span);
                        let t2 = self.stable(i, out);
                        let lo = |sp| E { span: sp, ..t1.clone() };
                        let li = |sp| E { span: sp, ..t2.clone() };
                        let place = E {
                            kind: EK::Index(Box::new(lo(target.span)), Box::new(li(target.span)), kind),
                            ty: vty.clone(),
                            span: target.span,
                        };
                        let (b, given) = self.assigned(&place, self.view(place.clone()), Some(op), value, span);
                        self.still_there(&place);
                        self.wrote(&place, &given);
                        out.push(S::SetIndex(lo(target.span), li(target.span), b, kind));
                    }
                }
            }
            ExprKind::Field(obj, fname) => {
                let o = self.expr(obj, None);
                if matches!(o.ty, Ty::Device(_)) {
                    let at = self.device_field(o, fname, target.span);
                    return self.device_assign(at, target, op, value, out);
                }
                if self.register_bit(&o, obj, fname, value, target.span) {
                    return;
                }
                self.require_mutable(&o, target.span, Mut::Write);
                if matches!(o.ty, Ty::Bits(..)) {
                    return self.assign_bits(o, fname, op, value, (target.span, span), out);
                }
                let Some((idx, fty)) = self.field_of(&o, fname) else { return };
                match op {
                    None => {
                        let place = E { kind: EK::Field(Box::new(o), idx), ty: fty, span: target.span };
                        let (v, given) = self.assigned(&place, place.clone(), None, value, span);
                        self.still_there(&place);
                        self.wrote(&place, &given);
                        out.extend(place_setter(&place, v));
                    }
                    Some(op) => {
                        let t1 = self.stable_place(o, out);
                        self.mark_borrow_use(t1.span, target.span);
                        let lo = || E { span: target.span, ..t1.clone() };
                        let place = E { kind: EK::Field(Box::new(lo()), idx), ty: fty.clone(), span: target.span };
                        let (b, given) = self.assigned(&place, self.view(place.clone()), Some(op), value, span);
                        self.still_there(&place);
                        self.wrote(&place, &given);
                        out.push(S::SetField(lo(), idx, b));
                    }
                }
            }
            _ => self.err(Diagnostic::error("S016", "atama hedefi geçersiz", target.span)),
        }
    }

    /// İki kez okunacak bir ifadeyi kararlı hale getirir: yerel değişken ya da
    /// sabitse olduğu gibi döner, değilse gizli bir yerele atanır.
    /// Bileşik atamanın tabanı (`a.b[i].c += x`'te `a.b[i]`). Değer kipinde (öneri 005) taban bir
    /// kopyaya alınırsa yazma yere ulaşmaz: yer korunur, yalnız indisler bir kez hesaplanıp yerele alınır.
    pub(crate) fn stable_place(&mut self, e: E, out: &mut Vec<S>) -> E {
        if !crate::bellek::value_mode() {
            return self.stable(e, out);
        }
        let E { kind, ty, span } = e;
        let kind = match kind {
            EK::Local(_) | EK::Global(_) => kind,
            EK::Field(x, idx) => EK::Field(Box::new(self.stable_place(*x, out)), idx),
            EK::Index(x, i, k) => {
                let x = self.stable_place(*x, out);
                EK::Index(Box::new(x), Box::new(self.stable(*i, out)), k)
            }
            EK::Unwrap(x) => EK::Unwrap(Box::new(self.stable_place(*x, out))),
            EK::Upcast(x) => EK::Upcast(Box::new(self.stable_place(*x, out))),
            other => return self.stable(E { kind: other, ty, span }, out),
        };
        E { kind, ty, span }
    }

    pub(crate) fn stable(&mut self, e: E, out: &mut Vec<S>) -> E {
        if matches!(e.kind, EK::Local(_) | EK::Int(_) | EK::Str(_) | EK::Bool(_)) {
            return e;
        }
        let t = self.new_local();
        let (ty, span) = (e.ty.clone(), e.span);
        out.push(S::Let(t, e));
        E { kind: EK::Local(t), ty, span }
    }

    pub(crate) fn field_of(&mut self, o: &E, fname: &Name) -> Option<(u32, Ty)> {
        self.probe_members(&o.ty, fname.span);
        self.mark_member(&o.ty, fname);
        match &o.ty {
            Ty::Struct(sid) | Ty::Bits(sid, _) => {
                let st = &self.structs[*sid as usize];
                if st.is_set() && self.cur() != PRELUDE && !self.synth {
                    let mut d = Diagnostic::error("T030", format!("'{}' tipinin '{}' alanı yok", st.name, fname.text), fname.span);
                    if st.methods.iter().any(|(n, _)| *n == fname.text) {
                        d = d.suggest(format!("'{0}' bir yöntemdir; çağırmak için {0}() yazın", fname.text));
                    }
                    self.err(d);
                    return None;
                }
                if let Some(i) = st.fields.iter().position(|(n, _)| *n == fname.text) {
                    let public = st.field_public.get(i).copied().unwrap_or(true);
                    let (owner, sname) = (st.module, st.name.clone());
                    let ty = st.fields[i].1.clone();
                    let bits = st.bits.is_some();
                    if self.member_hidden(owner, public) {
                        let mname = self.modules[owner as usize].name.clone();
                        self.err(
                            Diagnostic::error(
                                "A006",
                                format!("'{sname}' {} '{}' alanı gizli", if bits { "tipinin" } else { "yapısının" }, fname.text),
                                fname.span,
                            )
                            .label("gizli alan")
                            .note(format!("gizli alanlar yalnız {mname} içinde kullanılabilir"))
                            .suggest(format!("dışa açmak için {mname} içinde alanın başına 'açık' yazın")),
                        );
                        return None;
                    }
                    return Some((i as u32, ty));
                }
                let hata_methods: &[&str] = if *sid == HATA_STRUCT { &["neden", "iz"] } else { &[] };
                let names: Vec<String> = st
                    .fields
                    .iter()
                    .map(|f| f.0.clone())
                    .filter(|n| field_named(n))
                    .chain(st.methods.iter().map(|m| m.0.clone()))
                    .chain(hata_methods.iter().map(|m| m.to_string()))
                    .collect();
                let sname = st.name.clone();
                let (st_bits, layout) = (st.bits.is_some(), st.layout.is_some());
                let is_method = st_bits && fname.text == "sayı"
                    || st.methods.iter().any(|(n, _)| *n == fname.text)
                    || hata_methods.contains(&fname.text.as_str());
                let param = st.param.is_some();
                let what = if st_bits || param { "tipinde" } else { "yapısında" };
                let mut d = Diagnostic::error("T030", format!("'{sname}' {what} '{}' alanı yok", fname.text), fname.span);
                if param {
                    d = d
                        .label(format!("'{sname}' tip parametresi: her tip olabilir"))
                        .note("arayüz alan bildirmez; değeri veren bir yöntem ya da fonksiyon parametresi kullanın");
                }
                if is_method {
                    d = d.suggest(format!("'{}' bir yöntemdir; çağırmak için {}() yazın", fname.text, fname.text));
                } else if fname.text == "_" && (st_bits || layout) {
                    d = d.note("'_' ayrılmış alandır; okunamaz ve yazılamaz, değeri korunur").suggest("gerekiyorsa tanımda alana ad verin");
                } else if let Some(c) = closest(&fname.text, names.iter().map(|s| s.as_str())) {
                    d = d.suggest(format!("'{c}' mi demek istediniz?"));
                }
                self.err(d);
                None
            }
            Ty::Unknown => None,
            Ty::Optional(_) => {
                let d = Diagnostic::error("T031", "'yok' olabilen değerin alanına erişilemez", o.span)
                    .suggest("önce kontrol edin: eğer x != yok ise ... son");
                self.err(self.forgotten(&o, d));
                None
            }
            t => {
                let tn = self.tn(t);
                self.err(Diagnostic::error("T030", format!("'{tn}' tipinin '{}' alanı yok", fname.text), fname.span));
                None
            }
        }
    }

    /// İndeksleme tipleri: (tür, indeks tipi, değer tipi).
    pub(crate) fn index_types(&mut self, o: &E, i: &E, span: Span, write: bool) -> Option<(IndexKind, Ty, Ty)> {
        match &o.ty {
            Ty::Array(t, n) => {
                let (t, n) = ((**t).clone(), if *n == SLICE { 0 } else { *n });
                self.check_fixed_index(n, i);
                Some((IndexKind::Array, Ty::Int, t))
            }
            Ty::Map(k, v) => Some((IndexKind::Map, (**k).clone(), (**v).clone())),
            Ty::Str if !write => Some((IndexKind::Str, Ty::Int, Ty::Str)),
            Ty::Str => {
                self.err(
                    Diagnostic::error("T032", "metinler değiştirilemez; harf atanamaz", span)
                        .suggest("yeni bir metin oluşturun, örn. m.değiştir(\"a\", \"b\")"),
                );
                None
            }
            Ty::Unknown => {
                let _ = i;
                None
            }
            t => {
                let tn = self.tn(t);
                self.err(Diagnostic::error("T033", format!("'{tn}' indekslenemez"), span).note("indekslenebilenler: dizi, harita, metin"));
                None
            }
        }
    }

    /// `her değiştir x d içinde` (öneri 005, S-3): `x` her turda `d[i]`nin adıdır; haritada
    /// `her k, değiştir v h içinde`, `v` `h[k]`nin adıdır. Gövdede `d`'ye yalnız `x` ile erişilir.
    fn for_inout(&mut self, index: Option<&Name>, var: &Name, iter: &Expr, body: &Block, out: &mut Vec<S>) {
        self.slice_ok = true;
        let it = self.expr(iter, None);
        if it.ty.is_unknown() {
            return;
        }
        let ty = it.ty.clone();
        let (it, range) = if is_slice(&ty) {
            let (d, lo, hi) = self.slice_range(it);
            (d, Some((lo, hi)))
        } else {
            (it, None)
        };
        let Some(place) = self.borrow_place(it, out) else {
            self.require_mutable(&Self::mk(EK::Nil, Ty::Unknown, iter.span), iter.span, Mut::Inout);
            return;
        };
        self.require_mutable(&place, iter.span, Mut::Write);
        let sp = iter.span;
        self.push_scope();
        match ty {
            Ty::Array(t, _) => {
                // Dilimde sayaç dizinin sırasıdır; yazılan ad dilimin sırasını gösterir.
                let shown = index.map(|n| self.declare_loop_var(n, Ty::Int));
                let ix = if range.is_some() { self.new_local() } else { shown.unwrap_or_else(|| self.new_local()) };
                let elem = Self::mk(
                    EK::Index(Box::new(place.clone()), Box::new(Self::mk(EK::Local(ix), Ty::Int, sp)), IndexKind::Array),
                    (*t).clone(),
                    sp,
                );
                self.alias_shadow(var);
                self.open_borrow(var, elem, None);
                let mut b = self.loop_body(Vec::new(), body);
                self.close_borrow(&b);
                self.pop_scope();
                if let Some((lo, hi)) = range {
                    if let Some(n) = shown {
                        let k = Self::mk(EK::Local(ix), Ty::Int, sp);
                        b.insert(0, S::Let(n, Self::mk(EK::Bin(IrBin::SubInt, Box::new(k), Box::new(lo.clone())), Ty::Int, sp)));
                    }
                    out.push(S::ForRange { var: ix, lo, hi, inclusive: false, body: b });
                    return;
                }
                let len = Self::mk(EK::Native(Native::DiziUzunluk as u16, vec![place]), Ty::Int, sp);
                out.push(S::ForRange { var: ix, lo: Self::mk(EK::Int(0), Ty::Int, sp), hi: len, inclusive: false, body: b });
            }
            Ty::Map(k, v) => {
                let Some(kn) = index else {
                    self.pop_scope();
                    self.err(
                        Diagnostic::error("T035", "haritada 'değiştir' ile dolaşırken anahtar adı da yazılır", var.span)
                            .suggest(format!("her k, değiştir {} h içinde", var.text)),
                    );
                    return;
                };
                let key = self.declare_loop_var(kn, (*k).clone());
                let elem = Self::mk(
                    EK::Index(Box::new(place.clone()), Box::new(Self::mk(EK::Local(key), (*k).clone(), sp)), IndexKind::Map),
                    (*v).clone(),
                    sp,
                );
                self.alias_shadow(var);
                self.open_borrow(var, elem, None);
                let b = self.loop_body(Vec::new(), body);
                self.close_borrow(&b);
                self.pop_scope();
                let keys = Self::mk(EK::Native(Native::HaritaAnahtarlar as u16, vec![place]), Ty::array((*k).clone()), sp);
                out.push(S::ForArray { var: key, index: None, arr: keys, body: b });
            }
            t => {
                self.pop_scope();
                let tn = self.tn(&t);
                self.err(
                    Diagnostic::error("T035", format!("'değiştir' ile '{tn}' üzerinde dolaşılamaz"), iter.span)
                        .note("'her değiştir' dizi ve harita öğelerini yerinde değiştirir"),
                );
            }
        }
    }

    /// `her x d içinde`, `d` dilim. Okunur dilimin dizisi çağrı boyunca değişmez: öğeler yerinden okunur. `değiştir`
    /// dilimde ve bileşik öğede döngü bir görüntüde gezer (öneri 005, 4.4).
    fn for_slice(&mut self, index: Option<&Name>, var: &Name, d: E, body: &Block, out: &mut Vec<S>) {
        let Ty::Array(t, _) = d.ty.clone() else { return };
        let sp = d.span;
        let EK::Local(id) = d.kind else { return };
        let fixed = matches!(*t, Ty::Int | Ty::Num(_) | Ty::Money | Ty::Float | Ty::Unit(_) | Ty::Bool | Ty::Bits(..))
            && self.cx().ro.contains_key(&id);
        self.push_scope();
        self.alias_shadow(var);
        let ix = index.map(|n| self.declare_loop_var(n, Ty::Int));
        let v = self.declare_loop_var(var, (*t).clone());
        let mut b = self.loop_body(Vec::new(), body);
        self.pop_scope();
        if !fixed {
            let arr = self.slice_snapshot(d);
            out.push(S::ForArray { var: v, index: ix, arr, body: b });
            return;
        }
        let (arr, lo, hi) = self.slice_range(d);
        let k = self.new_local();
        let at = |id| Box::new(Self::mk(EK::Local(id), Ty::Int, sp));
        let mut head = vec![S::Let(v, Self::mk(EK::Index(Box::new(arr), at(k), IndexKind::Array), (*t).clone(), sp))];
        if let Some(n) = ix {
            head.push(S::Let(n, Self::mk(EK::Bin(IrBin::SubInt, at(k), Box::new(lo.clone())), Ty::Int, sp)));
        }
        head.append(&mut b);
        out.push(S::ForRange { var: k, lo, hi, inclusive: false, body: head });
    }

    fn for_stmt(&mut self, index: Option<&Name>, var: &Name, iter: &Expr, body: &Block, out: &mut Vec<S>) {
        // Aralık: doğrudan sayaçlı döngüye derlenir (dizi oluşturulmaz).
        if let ExprKind::Range(lo, hi, incl) = &iter.kind {
            let l = self.expr(lo, Some(&Ty::Int));
            let l = self.coerce(l, &Ty::Int, lo.span);
            let h = self.expr(hi, Some(&Ty::Int));
            let h = self.coerce(h, &Ty::Int, hi.span);
            if let Some(ix) = index {
                self.err(
                    Diagnostic::error("T034", "aralık döngüsünde sıra değişkeni kullanılamaz", ix.span)
                        .suggest(format!("her {} içinde ...", var.text)),
                );
            }
            self.push_scope();
            self.alias_shadow(var);
            let v = self.declare_loop_var(var, Ty::Int);
            let b = self.loop_body(Vec::new(), body);
            self.pop_scope();
            out.push(S::ForRange { var: v, lo: l, hi: h, inclusive: *incl, body: b });
            return;
        }
        self.slice_ok = true;
        let it = self.expr(iter, None);
        if is_slice(&it.ty) {
            return self.for_slice(index, var, it, body, out);
        }
        // Küme: öğeleri iç haritanın anahtarlarıdır; sıra isteniyorsa dizileri alınır.
        let it = match &it.ty {
            Ty::Struct(s) if self.structs[*s as usize].is_set() => {
                let (sp, map) = (it.span, self.structs[*s as usize].fields[0].1.clone());
                let items = Ty::array(if let Ty::Map(k, _) = &map { (**k).clone() } else { Ty::Unknown });
                let keys = Self::mk(EK::Field(Box::new(it), 0), map, sp);
                if index.is_none() { keys } else { Self::mk(EK::Native(Native::HaritaAnahtarlar as u16, vec![keys]), items, sp) }
            }
            _ => it,
        };
        self.push_scope();
        let s = match it.ty.clone() {
            Ty::Array(t, _) => {
                let ix = index.map(|n| self.declare_loop_var(n, Ty::Int));
                let v = self.declare_loop_var(var, (*t).clone());
                let b = self.loop_body(Vec::new(), body);
                S::ForArray { var: v, index: ix, arr: it, body: b }
            }
            Ty::Map(k, val) => {
                let (key_name, val_name) = match index {
                    Some(ix) => (ix, Some(var)),
                    None => (var, None),
                };
                let key = self.declare_loop_var(key_name, (*k).clone());
                let value = val_name.map(|n| self.declare_loop_var(n, (*val).clone()));
                let b = self.loop_body(Vec::new(), body);
                S::ForMap { key, value, map: it, body: b }
            }
            Ty::Str => {
                let ix = index.map(|n| self.declare_loop_var(n, Ty::Int));
                let v = self.declare_loop_var(var, Ty::Str);
                let b = self.loop_body(Vec::new(), body);
                S::ForStr { var: v, index: ix, s: it, body: b }
            }
            Ty::Unknown => {
                self.pop_scope();
                return;
            }
            t => {
                let tn = self.tn(&t);
                self.err(
                    Diagnostic::error("T035", format!("'{tn}' üzerinde dolaşılamaz"), iter.span)
                        .note("'her' ile dolaşılabilenler: dizi, harita, metin, aralık (0..10)"),
                );
                self.pop_scope();
                return;
            }
        };
        self.pop_scope();
        out.push(s);
    }

    /// D3: eşlenen ifade `dene f()` ya da `f() yakala …` ise Sonuç zaten açılmıştır; Tamam/Hatalı kolu
    /// için (açan kelime, silinebilirlik) döner. Silme yalnız bütün kollar Tamam/Hatalı ise, `dene` doğrudan
    /// bir çağrıyı açıyorsa (`dene f().g()` zinciri açar, silinemez) ve silince eşle kapsayıcı kalıyorsa
    /// (iki durum da ya da `yoksa` var; yoksa T040 verirdi) önerilir.
    fn result_opener(&mut self, subject: &Expr, arms: &[MatchArm], has_default: bool) -> Option<(&'static str, Unopen)> {
        let pats = || arms.iter().flat_map(|a| &a.patterns);
        let is = |p: &Pattern, n: &str| matches!(p, Pattern::Variant { qual: None, name, .. } if name.text == n);
        let all_result = pats().all(|p| is(p, "Tamam") || is(p, "Hatalı"));
        let missing = ["Tamam", "Hatalı"].into_iter().find(|n| !has_default && !pats().any(|p| is(p, n)));
        let unopen = |ok: bool, sp: Span| match missing {
            _ if !(ok && all_result) => Unopen::Keep,
            Some(m) => Unopen::Missing(m),
            None => Unopen::Delete(sp),
        };
        match &subject.kind {
            ExprKind::Paren(inner) => self.result_opener(inner, arms, has_default),
            ExprKind::Try(x) => {
                let direct = match &x.kind {
                    ExprKind::Call(callee, _) => match &callee.kind {
                        ExprKind::Ident(_) | ExprKind::TypeArgs(..) => true,
                        ExprKind::Field(o, _) => self.module_alias(o).is_some() || self.plain_receiver(o),
                        _ => false,
                    },
                    _ => false,
                };
                Some(("dene", unopen(direct, Span { start: subject.span.start, end: x.span.start })))
            }
            ExprKind::Catch(c) => Some(("yakala", unopen(true, Span { start: c.subject.span.end, end: subject.span.end }))),
            _ => None,
        }
    }

    /// `dene` silinince anlamı değişmeyen alıcı mı (D3): sabit ya da tipi Sonuç olmayan yerel/küresel ad.
    /// `dene f().g()` gibi zincirde alıcının kendisi açılır; orada silmek kodu bozar.
    fn plain_receiver(&mut self, e: &Expr) -> bool {
        let ty = match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Interp(_) | ExprKind::Bool(_) => return true,
            ExprKind::Paren(x) => return self.plain_receiver(x),
            ExprKind::Ident(n) => match self.lookup_local(n) {
                Some(l) => l.ty,
                None => match self.find(n) {
                    Some(Item::Global(g)) => self.globals[g as usize].ty.clone(),
                    _ => return false,
                },
            },
            _ => return false,
        };
        !ty.is_unknown() && self.result_parts(&ty).is_none()
    }

    /// Uzun yazımda durum adının önü: başka modülün çeşidinde `json.Değer.`, kendi ve giriş modülünde boş.
    pub(crate) fn variant_prefix(&self, eid: EnumId) -> String {
        let en = &self.enums[eid as usize];
        if en.module == self.cur() || en.module == PRELUDE {
            return String::new();
        }
        let base = en.name.split('<').next().unwrap_or("");
        self.alias_for(en.module).map_or(String::new(), |a| format!("{a}.{base}."))
    }

    /// Yalın `Tamam`/`Hatalı` giriş modülündeki Sonuç'un durumu mu? (Dosyada aynı adlı durum varsa o gösterir.)
    fn is_result_case(&self, qual: &Option<Name>, name: &Name) -> bool {
        qual.is_none()
            && match (self.find(&name.text), self.prelude_item("Sonuç")) {
                (Some(Item::GenericVariant(g, _)), Some(Item::GenericEnum(sg))) => g == sg,
                _ => false,
            }
    }

    /// D3: Sonuç olmayan değerde Tamam/Hatalı kalıbı. Gerçeği söyleyen notlar; `dene`/`yakala` açtıysa ve
    /// silinebiliyorsa (`result_opener`) öneri; silmek kapsayıcı eşle veriyorsa açanı silen düzeltme de.
    /// Öneri verildiyse doğru döner.
    fn result_case_notes(&self, d: Diagnostic, tn: &str, opened: Option<(&'static str, Unopen)>) -> (Diagnostic, bool) {
        let d = d.note(format!("eşlenen değer '{tn}' tipinde; 'Tamam' ve 'Hatalı' Sonuç durumlarıdır"));
        let Some((kw, how)) = opened else { return (d, false) };
        let d = d.note(format!("'{kw}' Sonuç'u zaten açtı"));
        let what = if kw == "dene" { "'dene' kelimesini" } else { "'yakala …' kısmını" };
        match how {
            Unopen::Delete(sp) => (
                d.suggest(format!("Sonuç'u eşlemek için {what} silin; değeri eşlemek için kollara '{tn}' kalıpları yazın")).fix(sp, ""),
                true,
            ),
            Unopen::Missing(m) => {
                let arm = if m == "Tamam" { "Tamam(v) => …" } else { "Hatalı(h) => …" };
                let s = format!(
                    "Sonuç'u eşlemek için {what} silin ve '{arm}' kolunu da yazın; değeri eşlemek için kollara '{tn}' kalıpları yazın"
                );
                (d.suggest(s), true)
            }
            Unopen::Keep => (d, false),
        }
    }

    fn match_stmt(&mut self, subject: &Expr, arms: &[MatchArm], default: Option<&Block>, span: Span, out: &mut Vec<S>) {
        let subj = self.expr(subject, None);
        if subj.ty == Ty::Struct(HATA_STRUCT) {
            return self.hata_match(subj, arms, default, span, out);
        }
        let sty = subj.ty.clone();
        let opened = self.result_opener(subject, arms, default.is_some());
        let tmp = self.new_local();
        let mut ir_arms = Vec::new();
        let mut covered: Vec<u32> = Vec::new();
        // Hatalı kalıp varsa "eksik durum" hatası yazılmaz (zincirleme hata olurdu).
        let mut bad_pattern = false;
        let (tested, mut ends) = (self.levels(), Vec::new());
        for arm in arms {
            let mut pats = Vec::new();
            self.push_scope();
            for p in &arm.patterns {
                if let Some(ip) = self.pattern(p, &sty, arm.patterns.len() > 1, opened) {
                    if let IrPat::Variant(tag, _) = &ip {
                        if covered.contains(tag) {
                            let pspan = match p {
                                Pattern::Variant { span, .. } => *span,
                                _ => arm.span,
                            };
                            self.warnings.push(Diagnostic::warning("U002", "bu durum daha önce ele alındı, bu kol hiç çalışmaz", pspan));
                        }
                        covered.push(*tag);
                    }
                    pats.push(ip);
                } else {
                    bad_pattern = true;
                }
            }
            let mut b = Vec::new();
            self.block_in_scope(&arm.body, &mut b, false);
            ends.extend(self.path_end(&b));
            self.pop_scope();
            self.set_levels(tested.clone());
            ir_arms.push((pats, b));
        }
        let def = default.map(|b| {
            let (b, end) = self.branch(Vec::new(), b);
            ends.extend(end);
            self.set_levels(tested.clone());
            b
        });
        let mut exhaustive = def.is_some();
        if let Ty::Enum(eid) = &sty {
            let en = &self.enums[*eid as usize];
            let missing: Vec<String> =
                en.variants.iter().enumerate().filter(|(i, _)| !covered.contains(&(*i as u32))).map(|(_, v)| v.name.clone()).collect();
            if missing.is_empty() {
                exhaustive = true;
            }
            if en.grows && en.module != self.cur() && !self.synth && def.is_none() {
                if !bad_pattern {
                    let mut d =
                        Diagnostic::error("T040", format!("'{}' genişleyebilir bir çeşit: 'yoksa =>' kolu gerekli", self.tn(&sty)), span)
                            .note("sonraki sürümlerde yeni durum eklenebilir; o durum bu kola düşer (öneri 015)")
                            .suggest("yoksa => … kolunu ekleyin");
                    if !missing.is_empty() {
                        d = d.label(format!("ele alınmayan: {}", missing.join(", ")));
                    }
                    self.err(d);
                }
            } else if !missing.is_empty() && def.is_none() && !bad_pattern {
                let ename = en.name.clone();
                self.err(
                    Diagnostic::error("T040", format!("'{ename}' için tüm durumlar ele alınmamış"), span)
                        .label(format!("eksik: {}", missing.join(", ")))
                        .suggest("eksik durumları ekleyin ya da bir 'yoksa =>' kolu yazın"),
                );
            }
        } else if def.is_none() && !bad_pattern && !sty.is_unknown() && arms.iter().any(|a| matches!(a.body[..], [Stmt::Give(_)])) {
            // Değer veren `eşle` (öneri 017): hiçbir kol tutmazsa değer olmazdı.
            let has = |b: bool| ir_arms.iter().flat_map(|a| &a.0).any(|p| matches!(p, IrPat::Bool(v) if *v == b));
            if !(has(true) && has(false)) {
                self.err(
                    Diagnostic::error("T040", "değer veren 'eşle'de 'yoksa =>' kolu eksik", span)
                        .label("hiçbir kalıp tutmazsa değer ne olacak?")
                        .suggest("son kol olarak ekleyin: yoksa => başkaDeğer"),
                );
            }
        }
        if !exhaustive {
            ends.push(self.facts());
        }
        self.join(ends);
        out.push(S::Match { subject: subj, tmp, arms: ir_arms, default: def, exhaustive });
    }

    /// Genel `Hata` üzerinde eşleme (öneri 001, 4.5): kol, hatanın asıl tipine bakar.
    /// `Tip(h)` o tipteki hatayı `h` olarak bağlar; `Tip.Durum(a, b)` çeşidin o durumunu, alanlarıyla.
    /// Küme açık olduğu için `yoksa` zorunludur. `eğer … değilse eğer` zincirine indirgenir.
    fn hata_match(&mut self, subj: E, arms: &[MatchArm], default: Option<&Block>, span: Span, out: &mut Vec<S>) {
        let sp = subj.span;
        let h = self.new_local();
        out.push(S::Let(h, subj));
        let asil = self.new_local();
        let hv = Self::mk(EK::Local(h), Ty::Struct(HATA_STRUCT), sp);
        out.push(S::Let(asil, Self::mk(EK::Field(Box::new(hv), 1), Ty::Unknown, sp)));
        let mut branches = Vec::new();
        let mut bad = false;
        let (tested, mut ends) = (self.levels(), Vec::new());
        for arm in arms {
            self.push_scope();
            let mut tests = Vec::new();
            let mut body = Vec::new();
            for p in &arm.patterns {
                match self.hata_pattern(p, asil, arm.patterns.len() > 1) {
                    Some((t, binds)) => {
                        tests.push(t);
                        body.extend(binds);
                    }
                    None => bad = true,
                }
            }
            self.block_in_scope(&arm.body, &mut body, false);
            ends.extend(self.path_end(&body));
            self.pop_scope();
            self.set_levels(tested.clone());
            if let Some(cond) = tests.into_iter().reduce(|a, b| Self::mk(EK::Or(Box::new(a), Box::new(b)), Ty::Bool, sp)) {
                branches.push((cond, body));
            }
        }
        let def = default.map(|b| {
            let (b, end) = self.branch(Vec::new(), b);
            ends.extend(end);
            self.set_levels(tested);
            b
        });
        self.join(ends);
        if def.is_none() && !bad {
            self.err(
                Diagnostic::error("T040", "genel 'Hata' üzerinde eşlemede 'yoksa =>' kolu gerekli", span)
                    .note("genel Hata her hata tipini taşıyabilir; durumların hepsi sayılamaz")
                    .suggest("yoksa => fırlat h"),
            );
        }
        if branches.is_empty() {
            out.push(S::Block(def.unwrap_or_default()));
        } else {
            out.push(S::If(branches, def));
        }
    }

    /// Genel Hata kalıbı: (koşul, bağlama deyimleri). `asil`: hatanın asıl değerini tutan yerel.
    fn hata_pattern(&mut self, p: &Pattern, asil: LocalId, multi: bool) -> Option<(E, Vec<S>)> {
        let Pattern::Variant { qual, name, bindings, span } = p else {
            let sp = match p {
                Pattern::Lit(e) | Pattern::Range(e, _, _) => e.span,
                Pattern::Variant { span, .. } => *span,
            };
            self.err(
                Diagnostic::error("T041", "genel 'Hata' üzerinde yalnız tip kalıbı yazılır", sp)
                    .suggest("DosyaHatası(d) => ...  ya da  DosyaHatası.Bulunamadı(yol) => ..."),
            );
            return None;
        };
        let sp = *span;
        // Tip kalıbı `Tip(h)` ya da `modül.Tip(h)`; durum kalıbı `Tip.Durum(..)` ya da `modül.Tip.Durum(..)`.
        let module_type = match qual {
            Some(q) if !q.text.contains('.') && self.find(&q.text).is_none() => self.alias_target(&q.text),
            _ => None,
        };
        let type_pat = qual.is_none() || module_type.is_some();
        let tname = if type_pat { name } else { qual.as_ref().unwrap() };
        self.probe_error_types(tname);
        let found = match (qual, module_type) {
            (Some(q), Some(m)) => {
                self.mark_alias_used(&q.text);
                self.member(m, name)
            }
            (Some(q), None) if q.text.contains('.') => self.qualified_type_item(q),
            _ => self.find_at(&tname.text, tname.span),
        };
        if let Some(it) = found.as_ref().filter(|_| !tname.text.contains('.') && module_type.is_none()) {
            self.mark_name(&tname.text, tname.span, it);
        }
        if found.is_none() && (module_type.is_some() || tname.text.contains('.')) {
            return None; // hata verildi
        }
        let ty = match found.as_ref() {
            Some(Item::Struct(sid)) if *sid != HATA_STRUCT => Ty::Struct(*sid),
            Some(Item::Enum(eid)) => Ty::Enum(*eid),
            Some(Item::Struct(_)) => {
                self.err(
                    Diagnostic::error("T041", "her değer zaten 'Hata'; kalan hatalar için 'yoksa' yazılır", tname.span)
                        .suggest("yoksa => ..."),
                );
                return None;
            }
            Some(Item::Variant(eid, _)) if qual.is_none() => {
                let en = self.enums[*eid as usize].name.clone();
                self.err(
                    Diagnostic::error("T041", format!("genel 'Hata' üzerinde durum adı tipiyle yazılır: '{en}.{}'", name.text), sp)
                        .note("genel Hata birçok tipten hata taşıyabilir; durum adı tek başına belirsiz kalır")
                        .suggest(format!("{en}.{}(...)", name.text)),
                );
                return None;
            }
            _ if tname.text == "_" => {
                self.err(
                    Diagnostic::error("T043", "'_' kalıbı yok; kalan durumlar için 'yoksa' yazılır", tname.span).suggest("yoksa => ..."),
                );
                return None;
            }
            _ => {
                let d = Diagnostic::error("T043", format!("'{}' adlı hata tipi yok", tname.text), tname.span);
                let (d, _) = self.with_qualified(d, &tname.text, tname.span, false);
                self.err(d);
                return None;
            }
        };
        if !self.is_error_type(&ty) {
            let t = self.tn(&ty);
            self.err(
                Diagnostic::error("T041", format!("'{t}' bir hata tipi değil; genel 'Hata' onu taşıyamaz"), tname.span)
                    .note("hata tipleri HataTürü arayüzünü uygular: fonksiyon mesaj(öz) -> metin"),
            );
            return None;
        }
        if multi && bindings.iter().any(|b| b.text != "_") {
            self.err(Diagnostic::error("T045", "birden çok kalıplı kolda ad bağlanamaz", sp));
            return None;
        }
        // Asıl değerin tipi durağan bilinmez (`Unknown`); sınanan tipte okunuşu ters yönde `Upcast`tır.
        let av = |t: Ty| {
            let raw = Self::mk(EK::Local(asil), Ty::Unknown, sp);
            if t.is_unknown() { raw } else { Self::mk(EK::Upcast(Box::new(raw)), t, sp) }
        };
        let code = match &ty {
            Ty::Struct(sid) => *sid as i64,
            Ty::Enum(eid) => -(*eid as i64) - 1,
            _ => unreachable!(),
        };
        let test = |tag: i64| {
            let args = vec![av(Ty::Unknown), Self::mk(EK::Int(code), Ty::Int, sp), Self::mk(EK::Int(tag), Ty::Int, sp)];
            Self::mk(EK::Native(Native::HataTipMi as u16, args), Ty::Bool, sp)
        };
        let mut binds = Vec::new();
        if type_pat {
            // Tip kalıbı: Tip, Tip(h), modül.Tip(h)
            if bindings.len() > 1 {
                let t = self.tn(&ty);
                self.err(
                    Diagnostic::error("T044", format!("tip kalıbı tek ad bağlar: '{t}(h)'"), sp)
                        .note("alanlar için durumu yazın: Tip.Durum(a, b)"),
                );
                return None;
            }
            if let Some(b) = bindings.first().filter(|b| b.text != "_") {
                // A1: `DosyaHatası(Bulunamadı)` iç içe kalıp değil; durum kalıbı tam olarak bunu yazar.
                if let Ty::Enum(eid) = &ty {
                    if self.enums[*eid as usize].variants.iter().any(|v| v.name == b.text) {
                        let q = qual.as_ref().map_or(String::new(), |q| format!("{}.", q.text));
                        let fixed = format!("{q}{}.{}", name.text, b.text);
                        let t = self.tn(&ty);
                        self.err(
                            Diagnostic::error("T046", format!("'{}' bir '{t}' durumu; kalıbın içinde durum yazılamaz", b.text), b.span)
                                .label("burada yeni bir ad bağlanır")
                                .note(format!("tip kalıbı '{t}(ad)' her '{t}' hatasını tutar; durum, tip adından sonra noktayla yazılır"))
                                .suggest(fixed.clone())
                                .fix(sp, fixed),
                        );
                        return None;
                    }
                }
                let id = self.declare_binding(b, ty.clone());
                binds.push(S::Let(id, av(ty)));
            }
            return Some((test(-1), binds));
        }
        // Durum kalıbı: Çeşit.Durum(alanlar)
        let Ty::Enum(eid) = ty else {
            let q = qual.as_ref().unwrap();
            self.err(Diagnostic::error("T041", format!("'{}' bir yapı; durumu yok", q.text), sp).suggest(format!("{}(h) => ...", q.text)));
            return None;
        };
        self.probe_enum(eid, name.span);
        self.mark_variant(eid, name);
        let en = self.enums[eid as usize].clone();
        let Some(tag) = en.variants.iter().position(|v| v.name == name.text) else {
            let mut d = Diagnostic::error("T043", format!("'{}' seçeneğinde '{}' durumu yok", en.name, name.text), name.span);
            if let Some(c) = closest(&name.text, en.variants.iter().map(|v| v.name.as_str())) {
                d = d.suggest(format!("'{c}' mi demek istediniz?"));
            }
            self.err(d);
            return None;
        };
        let v = &en.variants[tag];
        if !bindings.is_empty() && bindings.len() != v.fields.len() {
            self.err(
                Diagnostic::error("T044", format!("'{}' durumu {} alan taşır, {} ad yazılmış", v.name, v.fields.len(), bindings.len()), sp)
                    .suggest(format!("{}.{}({})", en.name, v.name, v.fields.iter().map(|f| f.0.as_str()).collect::<Vec<_>>().join(", "))),
            );
            return None;
        }
        let mut case_name = false;
        for (i, b) in bindings.iter().enumerate() {
            case_name |= self.case_binding_error(b, &v.fields[i].1, Some((qual, name, &bindings[..], i)));
        }
        if case_name {
            return None;
        }
        for (i, b) in bindings.iter().enumerate() {
            if b.text == "_" {
                continue;
            }
            let fty = v.fields[i].1.clone();
            let id = self.declare_binding(b, fty.clone());
            binds.push(S::Let(id, Self::mk(EK::VariantField(Box::new(av(Ty::Enum(eid))), tag as u32, i as u32), fty, sp)));
        }
        Some((test(tag as i64), binds))
    }

    /// Ad bağlanan yere (durum kalıbının alanı, tek kollu `yakala`nın adı) yazılmış ad, orada beklenen
    /// tipin bir durumu ya da genel `Hata` beklenirken bir hata tipi ya da hata tipinin durumu mu (A1)? İç içe
    /// kalıp olmadığı için bu yazım her değeri tutan yeni bir ad olurdu. Öyleyse (tanım, iç kol) döner:
    /// ("bir 'SayıHatası' durumu", "Boş"), ("bir hata tipi", "DosyaHatası(d)") ya da genel Hata'da
    /// ("bir 'DosyaHatası' durumu", "DosyaHatası.Bulunamadı(yol)").
    fn case_name_in_binding(&self, name: &str, ty: &Ty) -> Option<(String, String)> {
        match ty {
            Ty::Optional(t) => self.case_name_in_binding(name, t),
            Ty::Enum(eid) => {
                self.enums[*eid as usize].variants.iter().find(|v| v.name == name)?;
                Some((format!("bir '{}' durumu", self.tn(ty)), self.case_arm(*eid, name, false)))
            }
            // Genel Hata her hata tipini taşır: ad bir hata tipi ya da bir hata tipinin durumu olabilir. Dış konumda
            // da öyle tanınır (`Bulunamadı(y) =>` için T041 'DosyaHatası.Bulunamadı'); orada durum tipiyle yazılır.
            Ty::Struct(HATA_STRUCT) => match self.error_item(name)? {
                Item::Variant(eid, _) => Some((format!("bir '{}' durumu", self.tn(&Ty::Enum(eid))), self.case_arm(eid, name, true))),
                Item::Struct(s) => Some(("bir hata tipi".to_string(), format!("{}(d)", self.tn(&Ty::Struct(s))))),
                Item::Enum(e) => Some(("bir hata tipi".to_string(), format!("{}(d)", self.tn(&Ty::Enum(e))))),
                _ => None,
            },
            _ => None,
        }
    }

    /// Genel `Hata` beklenen yerdeki ad bir hata tipi ya da bir hata tipinin durumu mu (A1)? Önce bu dosya ve
    /// giriş modülü (`find`), yoksa kullanılan modüllerin açık adları: başka modülün hata tipi ya da durumu da
    /// iç konumda her hatayı tutan değişken olmaz.
    fn error_item(&self, name: &str) -> Option<Item> {
        self.visible_item(name, |it| match it {
            Item::Variant(eid, _) | Item::Enum(eid) => self.is_error_type(&Ty::Enum(*eid)),
            Item::Struct(s) => self.is_error_type(&Ty::Struct(*s)),
            _ => false,
        })
    }

    /// Ad bağlanan yere yazılmış, beklenen tipe ait olmayan durum ya da hata tipi adı: herhangi bir çeşidin
    /// durumu (`Hatalı(Mavi)`, `yakala TarihBiçimi`) ya da bir hata tipi (`yakala DosyaHatası` sayı hatasında).
    fn foreign_case(&self, name: &str) -> Option<Item> {
        self.visible_item(name, |it| match it {
            Item::Variant(..) => true,
            Item::Enum(e) => self.is_error_type(&Ty::Enum(*e)),
            Item::Struct(s) => self.is_error_type(&Ty::Struct(*s)),
            _ => false,
        })
    }

    /// Niteliksiz adın görünen tanımı, `pick` uyuyorsa: önce bu dosya ve giriş modülü (`find`; orada başka
    /// bir şeyse aranmaz), yoksa kullanılan modüllerin açık adları (ad sırasıyla).
    fn visible_item(&self, name: &str, pick: impl Fn(&Item) -> bool) -> Option<Item> {
        if let Some(it) = self.find(name) {
            return pick(&it).then_some(it);
        }
        let mut imports: Vec<(&String, ModuleId)> = self.modules[self.cur() as usize].imports.iter().map(|(a, r)| (a, r.module)).collect();
        imports.sort();
        imports.into_iter().find_map(|(_, m)| {
            let mi = &self.modules[m as usize];
            let it = mi.items.get(name)?;
            let visible = match it {
                Item::Variant(eid, _) => self.enums[*eid as usize].public,
                _ => mi.public.contains(name),
            };
            (visible && pick(it)).then(|| it.clone())
        })
    }

    /// Önerideki durum kolu: `Boş`, `Geçersiz(girdi, tip)`. `with_type`: genel Hata'da durum her zaman tipiyle yazılır
    /// (`DosyaHatası.Bulunamadı(yol)`, `zaman.TarihHatası.TarihBiçimi(girdi)`).
    fn case_arm(&self, eid: EnumId, vname: &str, with_type: bool) -> String {
        let en = &self.enums[eid as usize];
        let mut pre = if with_type { self.variant_prefix(eid) } else { String::new() };
        if pre.is_empty() && with_type {
            pre = format!("{}.", en.name.split('<').next().unwrap_or(""));
        }
        let fields: Vec<&str> =
            en.variants.iter().find(|v| v.name == vname).map_or(Vec::new(), |v| v.fields.iter().map(|f| f.0.as_str()).collect());
        if fields.is_empty() { format!("{pre}{vname}") } else { format!("{pre}{vname}({})", fields.join(", ")) }
    }

    /// A1: ad bağlanan yere durum ya da hata tipi adı yazılmışsa T046 verir. Kalıpta `outer`, dış kalıbın
    /// `i`. alanı (`qual`, `name`, `bindings`); tek kollu `yakala`da yok. Makine düzeltmesi yok: öbür
    /// durumların nasıl ele alınacağı yazılmamış, her otomatik yazım ya her değeri tutmaya döner ya da uydurur.
    fn case_binding_error(&mut self, b: &Name, ty: &Ty, outer: Option<(&Option<Name>, &Name, &[Name], usize)>) -> bool {
        let Some((what, arm)) = self.case_name_in_binding(&b.text, ty) else { return self.foreign_case_binding(b, ty, outer.is_some()) };
        let n = &b.text;
        let thing = if what.ends_with("tipi") { "tip" } else { "durum" };
        let d = match outer {
            Some((qual, name, bindings, i)) => {
                // Önerideki ad, kalıbın öbür adlarıyla çakışmasın.
                let h = if bindings.iter().any(|x| x.text == "h") { "hata" } else { "h" };
                let q = qual.as_ref().map_or(String::new(), |q| format!("{}.", q.text));
                let names: Vec<&str> = bindings.iter().enumerate().map(|(j, x)| if j == i { h } else { x.text.as_str() }).collect();
                let o = format!("{q}{}({})", name.text, names.join(", "));
                // `yakala` kolu tek ifadedir; iç ayrım orada değil `eşle` ile yazılır. Alan `T?` ise `eşle` ancak
                // daraltmadan sonra durum kalıbı alır (`Renk?` üzerinde `Mavi =>` T041 olurdu).
                let optional = matches!(ty, Ty::Optional(_));
                let suggestion = if self.ctx.last().is_some_and(|c| c.catch_arms) {
                    format!("{o} => … ile bağlayın; iç durumu ({arm}) ayırmak için 'yakala' yerine 'eşle' kullanın")
                } else if optional {
                    format!(
                        "{o} => eğer {h} != yok ise, içinde eşle {h}, alt satırlarda kollar ({arm} => …, yoksa => …); ikisi de son ile kapanır"
                    )
                } else {
                    format!("{o} => eşle {h}, alt satırlarda kollar ({arm} => …, yoksa => …) ve son")
                };
                let mut d = Diagnostic::error("T046", format!("'{n}' {what}; kalıbın içinde {thing} yazılamaz"), b.span)
                    .label("burada yeni bir ad bağlanır")
                    .note(format!("iç içe kalıp yok; bu yazım, her değeri tutan '{n}' adlı yeni bir değişken olurdu"));
                if optional {
                    d = d.note(format!("alan '{}' tipinde: durumlar yok olmadığı sınandıktan sonra eşlenir", self.tn(ty)));
                }
                d.suggest(suggestion)
            }
            None => Diagnostic::error("T046", format!("'{n}' {what}; tek kollu 'yakala' {thing} ayırmaz"), b.span)
                .label("burada hatanın adı yazılır")
                .note(format!("bu yazım, her hatayı tutan '{n}' adlı yeni bir değişken olurdu"))
                .suggest(format!("yakala h, alt satırlarda kollar ({arm} => …, yoksa => …) ve son")),
        };
        self.err(d);
        true
    }

    /// Ad bağlanan yere beklenen tipe ait olmayan bir durum ya da hata tipi adı yazılmış (`"x".tam()` sonucunda
    /// `Hatalı(Mavi)`, `yakala TarihBiçimi => 0`): eskiden her değeri tutan yeni bir değişken olup sessizce her
    /// hatayı yakalıyordu. T046; makine düzeltmesi yok (niyet bilinmez).
    fn foreign_case_binding(&mut self, b: &Name, ty: &Ty, in_pattern: bool) -> bool {
        if contains_unknown(ty) {
            return false;
        }
        let Some(it) = self.foreign_case(&b.text) else { return false };
        let n = &b.text;
        let what = match it {
            Item::Variant(eid, _) => format!("bir '{}' durumu", self.tn(&Ty::Enum(eid))),
            _ => "bir hata tipi".to_string(),
        };
        let tn = self.tn(ty);
        let mut d = Diagnostic::error("T046", format!("'{n}' {what}; burada '{tn}' tipinde bir değer bağlanır"), b.span)
            .label("burada yeni bir ad bağlanır")
            .note(format!("bu yazım, her değeri tutan '{n}' adlı yeni bir değişken olurdu"));
        let base = match ty {
            Ty::Optional(t) => &**t,
            t => t,
        };
        if let Ty::Enum(eid) = base {
            let cases: Vec<String> = self.enums[*eid as usize].variants.iter().map(|v| self.case_arm(*eid, &v.name, false)).collect();
            d = d.note(format!("'{}' durumları: {}", self.tn(base), cases.join(", ")));
        }
        let fix = if in_pattern {
            "başka bir ad yazın (ör. h); durumu ayırmak için kolda 'eşle h' kullanın"
        } else {
            "başka bir ad yazın: yakala h => …; durumları ayırmak için: yakala h, alt satırlarda kollar ve son"
        };
        self.err(d.suggest(fix));
        true
    }

    /// `opened`: eşlenen değeri açan `dene`/`yakala` (D3, `result_opener`).
    fn pattern(&mut self, p: &Pattern, sty: &Ty, multi: bool, opened: Option<(&'static str, Unopen)>) -> Option<IrPat> {
        match p {
            Pattern::Lit(e) => {
                let ex = self.expr(e, Some(sty));
                let ex = self.char_placed(ex, sty);
                let ex = if matches!((&ex.kind, sty), (EK::Int(_), Ty::Num(_))) { self.coerce(ex, sty, e.span) } else { ex };
                if ex.ty == Ty::Unknown {
                    return None;
                }
                let r = match (&ex.kind, sty) {
                    (EK::Int(n), Ty::Int) => IrPat::Int(*n),
                    (EK::Int(n), Ty::Float) => {
                        // Aynen sığan yazılı sayı buraya ondalık olarak gelir.
                        self.lossy_literal(*n, ex.span);
                        return None;
                    }
                    (EK::Int(n), t @ Ty::Num(_)) if ex.ty == *t => IrPat::Int(*n),
                    (EK::Float(f), Ty::Float) => IrPat::Float(*f),
                    (EK::Str(s), Ty::Str) => IrPat::Str(s.clone()),
                    (EK::Bool(b), Ty::Bool) => IrPat::Bool(*b),
                    (_, Ty::Unknown) => return None,
                    _ => {
                        let (pt, st) = (self.tn(&ex.ty), self.tn(sty));
                        let mut d = Diagnostic::error("T041", "kalıp, eşlenen değerin tipine uymuyor", e.span)
                            .label(format!("'{st}' bekleniyordu, '{pt}' bulundu"));
                        if !matches!(ex.kind, EK::Int(_) | EK::Float(_) | EK::Str(_) | EK::Bool(_)) {
                            d = d.note("kalıplarda yalnız sabit değerler, aralıklar ve çeşit durumları kullanılabilir");
                        }
                        self.err(d);
                        return None;
                    }
                };
                Some(r)
            }
            Pattern::Range(lo, hi, incl) => {
                let l = self.expr(lo, Some(&Ty::Int));
                let h = self.expr(hi, Some(&Ty::Int));
                let (l, h) = (self.char_placed(l, sty), self.char_placed(h, sty));
                match (&l.kind, &h.kind, sty) {
                    (EK::Int(a), EK::Int(b), t) if t.is_integer() => Some(IrPat::Range(*a, if *incl { *b } else { b - 1 })),
                    (.., Ty::Unknown) => None,
                    _ => {
                        self.err(Diagnostic::error(
                            "T042",
                            "aralık kalıbı tam sayı sabitleriyle ve tam sayı değer üzerinde kullanılır",
                            lo.span.to(hi.span),
                        ));
                        None
                    }
                }
            }
            Pattern::Variant { qual, name, bindings, span } => {
                let Ty::Enum(eid) = sty else {
                    if name.text == "_" {
                        self.err(
                            Diagnostic::error("T043", "'_' kalıbı yok; kalan durumlar için 'yoksa' yazılır", name.span)
                                .suggest("yoksa => ..."),
                        );
                    } else if !sty.is_unknown() && self.is_result_case(qual, name) {
                        // D3: `eşle dene "5".tam()` sonrası `Tamam(v) =>`: değer Sonuç değil, dene onu açtı.
                        let st = self.tn(sty);
                        let d = Diagnostic::error("T041", format!("'{}' kalıbı '{st}' değerine uymuyor", name.text), *span);
                        let (d, _) = self.result_case_notes(d, &st, opened);
                        self.err(d);
                    } else if !sty.is_unknown() {
                        // Ad bir sabit değişkene işaret ediyor olabilir; desteklenmez.
                        let st = self.tn(sty);
                        self.err(
                            Diagnostic::error("T041", format!("'{}' bir çeşit durumu değil", name.text), *span)
                                .note(format!("eşlenen değer '{st}' tipinde; kalıplarda yalnız sabit değerler yazılabilir")),
                        );
                    }
                    // Hata söylendi: kolun gövdesi bu adları "tanımlı değil" diye yinelemesin.
                    for b in bindings.iter().filter(|b| b.text != "_") {
                        self.declare_binding(b, Ty::Unknown);
                    }
                    return None;
                };
                self.probe_enum(*eid, name.span);
                self.mark_variant(*eid, name);
                let en = self.enums[*eid as usize].clone();
                if let Some(q) = qual {
                    self.mark_qual(q, *eid);
                }
                if let Some(q) = qual {
                    let base = en.name.split('<').next().unwrap_or("");
                    if !self.pattern_qual_matches(q, *eid) && q.text != base {
                        let mut d = Diagnostic::error(
                            "T043",
                            format!("eşlenen değer '{}' tipinde, kalıp '{}' tipini yazıyor", en.name, q.text),
                            q.span,
                        );
                        if en.variants.iter().any(|v| v.name == name.text) {
                            d = d.suggest(format!("{base}.{}", name.text));
                        }
                        self.err(d);
                        return None;
                    }
                }
                let Some(tag) = en.variants.iter().position(|v| v.name == name.text) else {
                    if name.text == "_" {
                        self.err(
                            Diagnostic::error("T043", "'_' kalıbı yok; kalan durumlar için 'yoksa' yazılır", name.span)
                                .suggest("yoksa => ..."),
                        );
                        return None;
                    }
                    let tn = self.tn(sty);
                    let mut d = Diagnostic::error("T043", format!("'{tn}' seçeneğinde '{}' durumu yok", name.text), name.span);
                    if self.is_result_case(qual, name) {
                        let (d2, given) = self.result_case_notes(d, &tn, opened);
                        d = d2;
                        if !given {
                            let ex: Vec<String> = en
                                .variants
                                .iter()
                                .take(3)
                                .map(|v| {
                                    let f: Vec<&str> = v.fields.iter().map(|f| f.0.as_str()).collect();
                                    if f.is_empty() { v.name.clone() } else { format!("{}({})", v.name, f.join(", ")) }
                                })
                                .collect();
                            d = d.suggest(format!("kollara '{tn}' durumlarını yazın: {} …", ex.join(", ")));
                        }
                    } else if let Some(c) = closest(&name.text, en.variants.iter().map(|v| v.name.as_str())) {
                        d = d.suggest(format!("'{c}' mi demek istediniz?"));
                    } else if qual.is_none() && bindings.is_empty() && name.text.starts_with(char::is_lowercase) {
                        d = d.suggest("kalan durumlar için: yoksa => …");
                    }
                    self.err(d);
                    // Adlar yine tanımlanır (tip bilinmiyor): kol gövdesinde "tanımlı değil" zinciri olmasın.
                    for b in bindings.iter().filter(|b| b.text != "_") {
                        self.declare_binding(b, Ty::Unknown);
                    }
                    return None;
                };
                let v = &en.variants[tag];
                if !bindings.is_empty() && bindings.len() != v.fields.len() {
                    self.err(
                        Diagnostic::error(
                            "T044",
                            format!("'{}' durumu {} alan taşır, {} ad yazılmış", v.name, v.fields.len(), bindings.len()),
                            *span,
                        )
                        .suggest(format!(
                            "{}({})",
                            v.name,
                            v.fields.iter().map(|f| f.0.as_str()).collect::<Vec<_>>().join(", ")
                        )),
                    );
                    // Adlar yine tanımlanır (tip bilinmiyor): kol gövdesinde "tanımlı değil" zinciri olmasın.
                    for (i, b) in bindings.iter().enumerate() {
                        if b.text != "_" {
                            let ty = v.fields.get(i).map(|f| f.1.clone()).unwrap_or(Ty::Unknown);
                            self.declare_binding(b, ty);
                        }
                    }
                    return None;
                }
                // A1: alana yazılan durum adı, her değeri tutan yeni bir ad olmaz (iç içe kalıp yok).
                let mut case_name = false;
                for (i, b) in bindings.iter().enumerate() {
                    case_name |= self.case_binding_error(b, &v.fields[i].1, Some((qual, name, &bindings[..], i)));
                }
                if case_name {
                    return None;
                }
                if multi && bindings.iter().any(|b| b.text != "_") {
                    self.err(Diagnostic::error("T045", "birden çok kalıplı kolda ad bağlanamaz", *span));
                    return None;
                }
                let mut binds = Vec::new();
                for (i, b) in bindings.iter().enumerate() {
                    if b.text == "_" {
                        continue;
                    }
                    let id = self.declare_binding(b, v.fields[i].1.clone());
                    binds.push((i as u32, id));
                }
                Some(IrPat::Variant(tag as u32, binds))
            }
        }
    }

    // =====================================================================
    // İfadeler
    // =====================================================================

    pub(crate) fn mk(kind: EK, ty: Ty, span: Span) -> E {
        E { kind, ty, span }
    }

    pub(crate) fn to_str(&mut self, e: E) -> E {
        if e.ty == Ty::Str {
            return e;
        }
        let sp = e.span;
        if self.result_parts(&e.ty).is_some() {
            self.warnings.push(
                Diagnostic::warning("U006", "hata döndürebilen işlemin sonucu (Sonuç) metne çevriliyor", sp)
                    .note("yazılan 'Tamam(...)' ya da 'Hatalı(...)' olur")
                    .suggest("'dene' unutulmuş olabilir: dene f(...) — ya da: f(...) yakala h => ..."),
            );
        }
        Self::mk(EK::ToStr(Box::new(e)), Ty::Str, sp)
    }

    /// Değer beklenen yerde ifade denetimi. Değer döndürmeyen çağrının sonucu (tipi `Nil`,
    /// ama `yok` sabiti değil) burada hatadır; tek başına deyim olarak `expr_void_ok` kullanılır.
    /// "Değer yok" ile `yok` değeri aynı tipte (`Ty::Nil`) tutulur; ayrım kullanım yerinde yapılır.
    pub(crate) fn expr(&mut self, e: &Expr, expect: Option<&Ty>) -> E {
        let ex = self.expr_void_ok(e, expect);
        if ex.ty == Ty::Nil && !matches!(ex.kind, EK::Nil) {
            let what = match &e.kind {
                ExprKind::Call(f, _) => match &f.kind {
                    ExprKind::Ident(n) => Some(n.clone()),
                    ExprKind::Field(_, m) => Some(m.text.clone()),
                    ExprKind::TypeArgs(f, _) => match &f.kind {
                        ExprKind::Ident(n) | ExprKind::Field(_, Name { text: n, .. }) => Some(n.clone()),
                        _ => None,
                    },
                    _ => None,
                },
                ExprKind::OptChain(_, m, Some(_)) => Some(m.text.clone()),
                _ => None,
            };
            let msg = match &what {
                Some(n) => format!("'{n}' değer döndürmüyor; sonucu bir değer olarak kullanılamaz"),
                None => "bu ifade değer üretmiyor; sonucu bir değer olarak kullanılamaz".to_string(),
            };
            let mut d = Diagnostic::error("T079", msg, e.span).label("değer üretmiyor");
            let place = match &e.kind {
                ExprKind::Call(f, _) if matches!(ex.kind, EK::Native(..)) => match &f.kind {
                    ExprKind::Field(r, m) => match &r.kind {
                        ExprKind::Ident(x) => Some((x, &m.text)),
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            };
            if let Some((x, m)) = place {
                d = d.suggest(format!("'{m}' işi '{x}' üzerinde yapar; önce ayrı satırda çağırın: {x}.{m}(...), sonra {x} adını kullanın"));
            } else if matches!(ex.kind, EK::Native(..)) {
                d = d.note("ayrı satırda, tek başına çağrılır");
            } else if let Some(n) = what {
                d = d.suggest(format!("değer döndürmesi gerekiyorsa imzaya dönüş tipi ekleyin: fonksiyon {n}(...) -> tam"));
            }
            self.err(d);
            return Self::mk(EK::Nil, Ty::Unknown, e.span);
        }
        // Hata verilmeden tipi bilinmeyen değer: boş kabın öğesi (`[:].al(k)`, `her x [] içinde`). Söylenmezse sonraki işlemler
        // onu hatalı ifade sayıp sessizce `yok` yapardı.
        if ex.ty.is_unknown() && self.errors.is_empty() {
            self.untyped(e.span);
        }
        ex
    }

    fn untyped(&mut self, sp: Span) {
        self.err(
            Diagnostic::error("T003", "ifadenin tipi çıkarılamadı", sp)
                .note("boş dizi ya da haritanın öğe tipi belli değil")
                .suggest("boş kabı önce tipli bir değişkene alın: değişken x: dizi<tam> = []"),
        );
    }

    /// Sonucu kullanılmayan ifade (deyim olarak çağrı): değer üretmemesi serbest.
    pub(crate) fn expr_void_ok(&mut self, e: &Expr, expect: Option<&Ty>) -> E {
        let x = self.expr_kind(e, expect);
        if self.notes.is_some() {
            match &e.kind {
                ExprKind::Ident(n) => self.note_type(n, e.span, &x.ty),
                ExprKind::SelfRef => self.note_type("öz", e.span, &x.ty),
                ExprKind::Field(_, n) | ExprKind::OptChain(_, n, None) => self.note_type(&n.text, n.span, &x.ty),
                _ => {}
            }
        }
        self.ran(e, &x);
        x
    }

    fn expr_kind(&mut self, e: &Expr, expect: Option<&Ty>) -> E {
        let sp = e.span;
        let slice_ok = std::mem::take(&mut self.slice_ok);
        match &e.kind {
            ExprKind::Int(n) => match expect {
                Some(Ty::Float) if exact_float(*n) => Self::mk(EK::Float(*n as f64), Ty::Float, sp),
                _ => Self::mk(EK::Int(*n), Ty::Int, sp),
            },
            ExprKind::Char(c) => self.char_code(*c, sp),
            ExprKind::Big(n) => {
                let of = |t: &Ty| *t == Ty::Num(Num::U64);
                if !expect.is_some_and(|t| of(t) || matches!(t, Ty::Optional(t) if of(t))) {
                    return self.big_int(sp);
                }
                Self::mk(EK::Int(*n as i64), Ty::Num(Num::U64), sp)
            }
            ExprKind::Float(f) => Self::mk(EK::Float(*f), Ty::Float, sp),
            ExprKind::Str(s) => Self::mk(EK::Str(Rc::from(s.as_str())), Ty::Str, sp),
            ExprKind::Bool(b) => Self::mk(EK::Bool(*b), Ty::Bool, sp),
            ExprKind::Nil => Self::mk(EK::Nil, Ty::Nil, sp),
            ExprKind::Paren(inner) => {
                self.slice_ok = slice_ok;
                self.expr_void_ok(inner, expect)
            }
            ExprKind::Try(x) => self.try_expr(x, sp, expect),
            ExprKind::Unsafe(head, x) => self.claimed(*head, |s| s.expr_void_ok(x, expect)),
            ExprKind::Memory(t, args) => self.memory_as_value(t, args, sp),
            ExprKind::Device(t, args) => self.device_new(t, args, sp),
            ExprKind::Catch(c) => self.catch_expr(c, sp, false, expect),
            ExprKind::Choice(s) => self.choice(s, sp, expect),
            ExprKind::Move(x) => self.move_expr(x, sp),
            ExprKind::Interp(parts) => {
                let mut out = Vec::new();
                for p in parts {
                    match p {
                        InterpPart::Lit(s) => out.push(Self::mk(EK::Str(Rc::from(s.as_str())), Ty::Str, sp)),
                        InterpPart::Expr(x) => {
                            let ex = self.expr(x, None);
                            out.push(self.to_str(ex));
                        }
                    }
                }
                Self::mk(EK::Interp(out), Ty::Str, sp)
            }
            ExprKind::Ident(name) => {
                let e = self.ident(name, sp, expect);
                if is_slice(&e.ty) {
                    let captured = !matches!(e.kind, EK::Local(id) if self.cx().slices.contains_key(&id));
                    if captured || !slice_ok {
                        return self.slice_as_value(name, captured, sp);
                    }
                }
                e
            }
            ExprKind::SelfRef => match self.lookup_local("öz") {
                Some(v) => self.local_expr(&v, sp),
                None => {
                    self.err(
                        Diagnostic::error("A005", "'öz' yalnızca yöntem içinde kullanılabilir", sp)
                            .note("'öz', yöntemin çağrıldığı nesnedir"),
                    );
                    Self::mk(EK::Nil, Ty::Unknown, sp)
                }
            },
            ExprKind::Array(items) => {
                let expect = literal_hint(expect);
                let (want_elem, len) = match expect {
                    Some(Ty::Array(t, n)) => (Some((**t).clone()), *n),
                    _ => (None, 0),
                };
                if !self.literal_len_ok(items.len(), len, sp) {
                    return Self::mk(EK::Nil, Ty::Unknown, sp);
                }
                if items.is_empty() {
                    return match want_elem {
                        Some(t) => Self::mk(EK::Array(vec![]), Ty::array(t), sp),
                        None => Self::mk(EK::Array(vec![]), Ty::array(Ty::Unknown), sp),
                    };
                }
                let mut es: Vec<E> = items.iter().map(|x| self.expr(x, want_elem.as_ref())).collect();
                // Öğe tipi yazılmamışsa çıkarılır: genişleme birleştirmedir (B3 uyarısı yok).
                let inferred = want_elem.is_none();
                let elem = match want_elem {
                    Some(t) => t,
                    None => self.join_declared(&es),
                };
                // `['a', 'b']`: sayı beklendiğini söyleyen öğe yok (öneri 042).
                if inferred && es.iter().all(|x| self.only_char(x)) {
                    return Self::mk(EK::Array(es), Ty::array(elem), sp);
                }
                es = es
                    .into_iter()
                    .zip(items)
                    .map(|(x, it)| if inferred { self.coerce_unify(x, &elem, it.span) } else { self.coerce(x, &elem, it.span) })
                    .collect();
                Self::mk(EK::Array(es), if len > 0 { Ty::fixed(elem, len) } else { Ty::array(elem) }, sp)
            }
            ExprKind::Fill(v, n) => self.filled_array(v, n, literal_hint(expect), sp),
            ExprKind::Map(pairs) => {
                let (wk, wv) = match literal_hint(expect) {
                    Some(Ty::Map(k, v)) => (Some((**k).clone()), Some((**v).clone())),
                    _ => (None, None),
                };
                if pairs.is_empty() {
                    return Self::mk(EK::Map(vec![]), Ty::map(wk.unwrap_or(Ty::Unknown), wv.unwrap_or(Ty::Unknown)), sp);
                }
                let mut ks = Vec::new();
                let mut vs = Vec::new();
                for (k, v) in pairs {
                    ks.push(self.expr(k, wk.as_ref()));
                    vs.push(self.expr(v, wv.as_ref()));
                }
                let inferred = wv.is_none();
                let loose = (wk.is_none() && ks.iter().all(|x| self.only_char(x)), inferred && vs.iter().all(|x| self.only_char(x)));
                let kt = wk.unwrap_or_else(|| ks[0].ty.clone());
                let vt = wv.unwrap_or_else(|| self.join_declared(&vs));
                self.need(&kt, Need::Key, "harita anahtarı", pairs[0].0.span);
                if !kt.is_hashable() && self.param_of(&kt).is_none() {
                    let kn = self.tn(&kt);
                    self.err(
                        Diagnostic::error("T015", format!("'{kn}' harita anahtarı olamaz"), pairs[0].0.span)
                            .note("harita anahtarı tam, metin ya da mantık olabilir"),
                    );
                }
                for (i, (k, _)) in pairs.iter().enumerate() {
                    if matches!(k.kind, ExprKind::Int(_) | ExprKind::Str(_) | ExprKind::Bool(_))
                        && let Some((first, _)) = pairs[..i].iter().find(|(x, _)| crate::supheli::same(x, k))
                    {
                        self.err(
                            Diagnostic::error("T132", "haritada aynı anahtar iki kez yazılmış", k.span)
                                .secondary(first.span, "ilk değeri burada verildi")
                                .note("ikinci değer birincisini sessizce silerdi"),
                        );
                    }
                }
                let mut out = Vec::new();
                for ((k, v), (ka, va)) in ks.into_iter().zip(vs).zip(pairs) {
                    let k = if loose.0 { k } else { self.coerce(k, &kt, ka.span) };
                    let v = if loose.1 {
                        v
                    } else if inferred {
                        self.coerce_unify(v, &vt, va.span)
                    } else {
                        self.coerce(v, &vt, va.span)
                    };
                    out.push((k, v));
                }
                Self::mk(EK::Map(out), Ty::map(kt, vt), sp)
            }
            ExprKind::Unary(UnOp::Neg | UnOp::Inv, _) => {
                let e = self.num_raw(e, expect);
                self.settle(e, expect)
            }
            ExprKind::Unary(op, x) => {
                let ex = self.expr(x, if *op == UnOp::Not { Some(&Ty::Bool) } else { expect });
                match (op, &ex.ty) {
                    (UnOp::Not, Ty::Bool) => Self::mk(EK::Unary(IrUn::Not, Box::new(ex)), Ty::Bool, sp),
                    (_, Ty::Unknown) => ex,
                    (_, t) => {
                        let tn = self.tn(t);
                        self.err(Diagnostic::error("T051", format!("'değil' mantık değeri ister, '{tn}' bulundu"), x.span));
                        Self::mk(EK::Nil, Ty::Unknown, sp)
                    }
                }
            }
            ExprKind::Binary(op, l, r) => {
                match op {
                    BinOp::And | BinOp::Or => {
                        let le = self.expr(l, Some(&Ty::Bool));
                        let le = self.coerce(le, &Ty::Bool, l.span);
                        // `x != yok ve x > 3`: sağ taraf daraltılmış x'i görür.
                        let (yes, no) = self.narrowing(l);
                        self.push_scope();
                        self.learn_all(if *op == BinOp::And { yes } else { no });
                        let re = self.expr(r, Some(&Ty::Bool));
                        self.pop_scope();
                        let re = self.coerce(re, &Ty::Bool, r.span);
                        let k = if *op == BinOp::And { EK::And(Box::new(le), Box::new(re)) } else { EK::Or(Box::new(le), Box::new(re)) };
                        Self::mk(k, Ty::Bool, sp)
                    }
                    BinOp::Coalesce => {
                        let le = self.expr(l, None);
                        let le = match self.unviewed(le.clone()) {
                            (raw, Some(Why::Write)) => raw,
                            _ => le,
                        };
                        let inner = match &le.ty {
                            Ty::Optional(t) => (**t).clone(),
                            Ty::Unknown => Ty::Unknown,
                            t => {
                                let tn = self.tn(t);
                                self.warnings.push(Diagnostic::warning(
                                    "U003",
                                    format!("'??' gereksiz: sol taraf '{tn}' tipinde ve hiçbir zaman yok olmaz"),
                                    l.span,
                                ));
                                // Sol taraf hiç yok olmadığı için sonuç doğrudan odur.
                                match &r.kind {
                                    ExprKind::Leave(st) => self.stmt(st, &mut Vec::new()),
                                    _ => _ = self.expr(r, Some(t)),
                                }
                                return le;
                            }
                        };
                        if let ExprKind::Leave(st) = &r.kind {
                            return self.or_leave(le, inner, st, sp);
                        }
                        let re = self.expr(r, Some(&inner));
                        // `a ?? b`, ikisi de `T?`: sonuç yine `T?` (`f(x) ?? g(x) ?? 0` ve `T` yerine `tam?` gelen genel gövde).
                        if re.ty == le.ty && matches!(le.ty, Ty::Optional(_)) {
                            let t = le.ty.clone();
                            return Self::mk(EK::Coalesce(Box::new(le), Box::new(re)), t, sp);
                        }
                        let re = self.coerce(re, &inner, r.span);
                        // `["a": []].al(k) ?? [1.5]`: sol taraf eksik tipiyle kurulmuş, sağ onu tamamlayamaz.
                        if contains_unknown(&inner) && !contains_unknown(&re.ty) {
                            self.untyped(l.span);
                        }
                        Self::mk(EK::Coalesce(Box::new(le), Box::new(re)), inner, sp)
                    }
                    _ if !op_is_compare(*op) => {
                        let e = self.num_raw(e, expect);
                        self.settle(e, expect)
                    }
                    _ => {
                        let le = self.expr(l, None);
                        // Sağ taraf sol tarafın tipine göre yorumlanır (ör. `x == yok`, `s == Tamam(1)`).
                        let hint = if matches!(le.ty, Ty::Float | Ty::Num(Num::U64))
                            || matches!(op, BinOp::Eq | BinOp::Ne) && !le.ty.is_integer()
                        {
                            Some(le.ty.clone())
                        } else {
                            None
                        };
                        let re = self.expr(r, hint.as_ref().filter(|t| **t != Ty::Num(Num::U64) || matches!(r.kind, ExprKind::Big(_))));
                        let (le, re) = match (&l.kind, &r.kind) {
                            (_, ExprKind::Nil) if matches!(op, BinOp::Eq | BinOp::Ne) => (self.nil_side(le, *op, sp), re),
                            (ExprKind::Nil, _) if matches!(op, BinOp::Eq | BinOp::Ne) => (le, self.nil_side(re, *op, sp)),
                            _ => (le, re),
                        };
                        if self.old_search_test(*op, l, r, &le, &re, sp) {
                            return Self::mk(EK::Nil, Ty::Bool, sp);
                        }
                        // SayıDeğil kendine eşit değildir: ondalıkta (ve onu taşıyabilen tipte) bilerek yazılır.
                        if op_is_compare(*op)
                            && (le.ty.is_integer() || matches!(le.ty, Ty::Str | Ty::Bool))
                            && crate::supheli::repeated(l, r)
                        {
                            self.warnings.push(
                                Diagnostic::warning("U019", "değer kendisiyle karşılaştırılıyor; sonuç hep aynıdır", sp)
                                    .suggest("iki yandan biri başka bir değer olmalı"),
                            );
                        }
                        if matches!(op, BinOp::Eq | BinOp::Ne) && le.ty.is_float() | re.ty.is_float() {
                            self.warn_float_equality(l, r, &le, &re, sp);
                        }
                        self.binary_typed(*op, le, re, sp)
                    }
                }
            }
            ExprKind::Range(lo, hi, incl) => {
                let l = self.expr(lo, Some(&Ty::Int));
                let l = self.coerce(l, &Ty::Int, lo.span);
                let h = self.expr(hi, Some(&Ty::Int));
                let h = self.coerce(h, &Ty::Int, hi.span);
                Self::mk(EK::Range(Box::new(l), Box::new(h), *incl), Ty::array(Ty::Int), sp)
            }
            ExprKind::Index(obj, idx) => {
                let (o, big) = self.index_base(obj);
                if matches!(o.ty, Ty::Device(_)) {
                    return self.device_item(o, big, idx, sp);
                }
                if self.part_as_value(&o, idx, sp) {
                    return Self::mk(EK::Nil, Ty::Unknown, sp);
                }
                let i = self.expr(idx, narrow_key(&o.ty));
                match self.index_types(&o, &i, sp, false) {
                    Some((kind, ity, vty)) => {
                        let i = self.coerce(wide_index(i, kind), &ity, idx.span);
                        let (o, i) = self.slice_index(o, i);
                        self.view(Self::mk(EK::Index(Box::new(o), Box::new(i), kind), vty, sp))
                    }
                    None => Self::mk(EK::Nil, Ty::Unknown, sp),
                }
            }
            ExprKind::Field(obj, name) => self.field_expr(obj, name, sp, expect),
            ExprKind::Call(callee, args) => self.call(callee, args, sp, expect),
            ExprKind::Quantity(x, u) => self.quantity(x, u, sp),
            ExprKind::TypeArgs(..) => unreachable!("yalnız çağrılanda bulunur"),
            ExprKind::Lambda(d) if d.short => self.short_fn(d, sp, expect),
            ExprKind::Lambda(d) => self.lambda(d, sp),
            ExprKind::OptChain(obj, name, args) => self.opt_chain(obj, name, args.as_deref(), sp),
            ExprKind::Leave(_) => unreachable!("yalnız '??' sağında bulunur"),
        }
    }

    /// `Sonuç` tutan değişkeni kaydeder; hiç okunmazsa hata sessizce kaybolurdu (T084).
    fn note_result(&mut self, name: &Name, ty: &Ty) -> Option<ResultAt> {
        self.result_parts(ty)?;
        let at = (self.source, name.span.start);
        self.results.entry(at).or_insert_with(|| (name.text.clone(), name.span, false));
        Some(at)
    }

    fn result_read(&mut self, at: Option<ResultAt>) {
        if let Some(r) = at.and_then(|a| self.results.get_mut(&a)) {
            r.2 = true;
        }
    }

    /// Hiç okunmayan `Sonuç` değişkenleri. Başka hata varken yapılmaz: okuma, denetlenemeyen kodda olabilir.
    fn check_unread_results(&mut self, clean: bool) {
        let mut unread: Vec<_> = self.results.drain().filter(|(_, r)| clean && !r.2).collect();
        self.result_globals.clear();
        unread.sort_by_key(|(at, _)| *at);
        for ((src, _), (name, sp, _)) in unread {
            let mut d = Diagnostic::error("T084", "hata yok sayılamaz", sp)
                .label(format!("'{name}' hata taşıyabilir ama hiç okunmuyor"))
                .note("okunmayan sonuçtaki hata sessizce kaybolur")
                .suggest("dene ... (hatayı iletir) — ya da: ... yakala _ => yok");
            d.source = Some(src);
            self.err(d);
        }
    }

    fn ident(&mut self, name: &str, sp: Span, expect: Option<&Ty>) -> E {
        self.probe_names(name, sp, expect);
        if let Some(v) = self.lookup_local(name) {
            self.mark_local(name, sp, v.at);
            self.result_read(v.result_at);
            if v.task.is_some() {
                self.err(
                    Diagnostic::error("T107", format!("'{name}' bir görev; değer olarak kullanılamaz"), sp)
                        .suggest(format!("sonucu alın: {name}.sonuç()")),
                );
                return Self::mk(EK::Nil, Ty::Unknown, sp);
            }
            if self.unique_captured(&v, name, sp) {
                return Self::mk(EK::Nil, Ty::Unknown, sp);
            }
            return self.local_expr(&v, sp);
        }
        if self.find(name).is_none() && self.alias_target(name).is_some() {
            self.err(
                Diagnostic::error("T052", format!("'{name}' bir modülün erişim adı; değer olarak kullanılamaz"), sp)
                    .suggest(format!("modülün bir tanımını yazın: {name}.ad")),
            );
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        // Sıra: dosyanın kendi adı, giriş modülü, yerleşik, geçiş kuralıyla başka modül.
        let case = self.expected_case(name, expect);
        let item = match self.find(name) {
            _ if case.is_some() => case,
            Some(it) => Some(it),
            None if name == "PI" || name == "E" || imzalar::GLOBAL_NAMES.contains(&name) => None,
            None => self.find_at(name, sp),
        };
        match &item {
            Some(it) => self.mark_name(name, sp, it),
            None if name == "PI" || name == "E" || imzalar::GLOBAL_NAMES.contains(&name) => {
                self.mark(name, sp, crate::notlar::To::Native(None, name.into()))
            }
            None => {}
        }
        self.item_value(name, item, sp, expect)
    }

    /// Bir adın (niteliksiz ya da `modül.ad`) değer olarak kullanımı.
    fn item_value(&mut self, name: &str, item: Option<Item>, sp: Span, expect: Option<&Ty>) -> E {
        match item {
            Some(Item::Global(g)) => {
                let t = self.globals[g as usize].ty.clone();
                self.result_read(self.result_globals.get(&g).copied());
                self.view(Self::mk(EK::Global(g), t, sp))
            }
            Some(Item::Func(f)) => {
                if self.sigs[f as usize].inout.iter().any(|b| *b) {
                    self.inout_not_here(sp, &format!("'{name}' 'değiştir' parametresi aldığı için değer olarak kullanılamaz"));
                }
                if self.takes_moved(f) {
                    self.err(
                        Diagnostic::error("T103", format!("'{name}' 'taşı' parametresi aldığı için değer olarak kullanılamaz"), sp)
                            .note("fonksiyon tipinde sahipliğin geçtiği görünmezdi"),
                    );
                }
                if self.sigs[f as usize].unsafe_ {
                    self.err(
                        Diagnostic::error("T119", format!("'{name}' bir 'güvensiz fonksiyon'; değer olarak kullanılamaz"), sp)
                            .note("değer üzerinden çağrıda gerekçe istenemezdi")
                            .suggest("isimsiz fonksiyonla sarın; gövdesi kendi gerekçesini yazar"),
                    );
                    return Self::mk(EK::Nil, Ty::Unknown, sp);
                }
                if self.sigs[f as usize].has_slice() {
                    self.err(
                        Diagnostic::error("T118", format!("'{name}' dilim aldığı için değer olarak kullanılamaz"), sp)
                            .suggest("dizi<T> alan bir isimsiz fonksiyonla sarın"),
                    );
                    return Self::mk(EK::Nil, Ty::Unknown, sp);
                }
                let f = if self.sigs[f as usize].two_channel { self.value_adapter(f) } else { f };
                let s = &self.sigs[f as usize];
                Self::mk(EK::FuncRef(f), Ty::func(s.params.clone(), s.ret.clone()), sp)
            }
            Some(Item::Variant(eid, tag)) => {
                let (eid, tag) = self.pick_variant(name, eid, tag, expect, sp);
                self.mark_variant(eid, &Name { text: name.into(), span: sp });
                self.variant_value(eid, tag, sp)
            }
            Some(Item::GenericVariant(g, tag)) => {
                let exp = expect.cloned();
                self.generic_variant(g, tag, None, sp, exp.as_ref())
            }
            Some(Item::GenericFn(_)) => {
                self.err(
                    Diagnostic::error("T074", format!("'{name}' genel bir fonksiyondur; değer olarak kullanılamaz"), sp)
                        .suggest("isimsiz bir fonksiyonla sarın: fonksiyon(x: tam) -> tam döndür f(x) son"),
                );
                Self::mk(EK::Nil, Ty::Unknown, sp)
            }
            Some(Item::GenericStruct(_)) | Some(Item::GenericEnum(_)) => {
                self.err(Diagnostic::error("T052", format!("'{name}' bir tip adıdır, değer olarak kullanılamaz"), sp));
                Self::mk(EK::Nil, Ty::Unknown, sp)
            }
            Some(Item::Struct(_)) | Some(Item::Enum(_)) | Some(Item::Iface(_)) => {
                self.err(
                    Diagnostic::error("T052", format!("'{name}' bir tip adıdır, değer olarak kullanılamaz"), sp)
                        .suggest(format!("yeni bir değer için: {name}(...)")),
                );
                Self::mk(EK::Nil, Ty::Unknown, sp)
            }
            None => {
                if self.unknown_case(name, expect, sp) {
                    return Self::mk(EK::Nil, Ty::Unknown, sp);
                }
                if name == "PI" {
                    return Self::mk(EK::Float(std::f64::consts::PI), Ty::Float, sp);
                }
                if name == "E" {
                    return Self::mk(EK::Float(std::f64::consts::E), Ty::Float, sp);
                }
                if imzalar::GLOBAL_NAMES.contains(&name) {
                    self.err(
                        Diagnostic::error("T053", format!("'{name}' yerleşik bir fonksiyondur; çağırmadan değer olarak kullanılamaz"), sp)
                            .suggest(format!("çağırmak için {name}(...) yazın ya da isimsiz fonksiyonla sarın")),
                    );
                } else {
                    self.unknown_name(name, sp);
                }
                Self::mk(EK::Nil, Ty::Unknown, sp)
            }
        }
    }

    fn local_expr(&mut self, v: &LocalVar, sp: Span) -> E {
        if let Some((place, bi)) = &v.alias {
            // Yerin bütün basamakları kullanımın konumunu taşır: panik, bağlamanın değil kullanımın satırını gösterir.
            let mut e = (**place).clone();
            let mut n = &mut e;
            loop {
                n.span = sp;
                match &mut n.kind {
                    EK::Field(x, _) | EK::Index(x, _, _) | EK::Unwrap(x) | EK::Upcast(x) => n = x,
                    _ => break,
                }
            }
            self.each_borrow(*bi, |b| b.uses.insert((sp.start, sp.end)));
            return self.view(e);
        }
        self.view(Self::mk(EK::Local(v.id), v.ty.clone(), sp))
    }

    fn variant_value(&mut self, eid: EnumId, tag: u32, sp: Span) -> E {
        let v = &self.enums[eid as usize].variants[tag as usize];
        if !v.fields.is_empty() {
            let (vn, n) = (v.name.clone(), v.fields.len());
            self.err(
                Diagnostic::error("T054", format!("'{vn}' durumu {n} değer taşır; çağrı olarak yazılmalı"), sp)
                    .suggest(format!("{vn}(...)")),
            );
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        Self::mk(EK::NewVariant(eid, tag, vec![]), Ty::Enum(eid), sp)
    }

    /// Bir ad, yerel değişkenle gölgelenmemiş bir çeşit tipini mi gösteriyor?
    fn enum_name(&mut self, e: &Expr) -> Option<EnumId> {
        match self.type_path_item(e) {
            Some(Item::Enum(id)) => Some(id),
            _ => None,
        }
    }

    /// Bir ad, yerel değişkenle gölgelenmemiş genel bir çeşit şablonunu mu gösteriyor?
    fn generic_enum_name(&mut self, e: &Expr) -> Option<u32> {
        // Önce sessiz yokla: tip yolunun uyarısı/hatası enum_name ile bir kez verilir.
        let quiet = match &e.kind {
            ExprKind::Ident(n) => self.find(n),
            ExprKind::Field(obj, t) => match &obj.kind {
                ExprKind::Ident(a) => self.alias_target(a).and_then(|m| self.modules[m as usize].items.get(&t.text).cloned()),
                _ => None,
            },
            _ => None,
        };
        if !matches!(quiet, Some(Item::GenericEnum(_))) {
            return None;
        }
        match self.type_path_item(e) {
            Some(Item::GenericEnum(g)) => Some(g),
            _ => None,
        }
    }

    fn generic_variant_tag(&mut self, g: u32, name: &Name) -> Option<u32> {
        let GKind::Enum(d) = &self.generics[g as usize].kind else { return None };
        if self.notes.is_some() {
            let names = d.variants.iter().map(|v| (v.name.text.clone(), v.fields.iter().map(|f| f.name.text.clone()).collect())).collect();
            let owner = d.name.text.clone();
            self.probe_variants(names, &owner, None, name.span);
            self.mark_item(PRELUDE, &name.text, name.span, &Item::GenericVariant(g, 0));
        }
        let GKind::Enum(d) = &self.generics[g as usize].kind else { return None };
        match d.variants.iter().position(|v| v.name.text == name.text) {
            Some(t) => Some(t as u32),
            None => {
                let ename = d.name.text.clone();
                let names: Vec<String> = d.variants.iter().map(|v| v.name.text.clone()).collect();
                let mut diag = Diagnostic::error("T043", format!("'{ename}' çeşidinde '{}' durumu yok", name.text), name.span);
                if let Some(c) = closest(&name.text, names.iter().map(|s| s.as_str())) {
                    diag = diag.suggest(format!("'{c}' mi demek istediniz?"));
                }
                self.err(diag);
                None
            }
        }
    }

    fn field_expr(&mut self, obj: &Expr, name: &Name, sp: Span, expect: Option<&Ty>) -> E {
        // `modül.SABİT`, `modül.f` (fonksiyon değeri).
        if let Some(m) = self.module_alias(obj) {
            let item = self.member(m, name);
            if item.is_none() {
                return Self::mk(EK::Nil, Ty::Unknown, sp);
            }
            return self.item_value(&name.text, item, sp, expect);
        }
        if let Some(g) = self.generic_enum_name(obj) {
            return match self.generic_variant_tag(g, name) {
                Some(tag) => self.generic_variant(g, tag, None, sp, expect),
                None => Self::mk(EK::Nil, Ty::Unknown, sp),
            };
        }
        if let Some(eid) = self.enum_name(obj) {
            self.probe_enum(eid, name.span);
            self.mark_variant(eid, name);
            let en = self.enums[eid as usize].clone();
            return match en.variants.iter().position(|v| v.name == name.text) {
                Some(tag) => self.variant_value(eid, tag as u32, sp),
                None => {
                    let mut d = Diagnostic::error("T043", format!("'{}' seçeneğinde '{}' durumu yok", en.name, name.text), name.span);
                    if let Some(c) = closest(&name.text, en.variants.iter().map(|v| v.name.as_str())) {
                        d = d.suggest(format!("'{c}' mi demek istediniz?"));
                    }
                    self.err(d);
                    Self::mk(EK::Nil, Ty::Unknown, sp)
                }
            };
        }
        if let Some(sid) = self.data_type_name(obj) {
            self.probe_static(sid, name);
            return self.data_member(sid, name, sp);
        }
        if let Some(e) = self.plain_struct_member(obj, name, sp) {
            return e;
        }
        // Dilim ve görev, yöntemi çağrılmadan okununca tanı verir; tipi yine de bellidir.
        if let ExprKind::Ident(n) = &obj.kind
            && let Some(v) = self.lookup_local(n)
        {
            self.probe_members(&v.ty, name.span);
        }
        let o = self.expr(obj, None);
        self.field_on(o, name, sp)
    }

    /// Denetlenmiş bir değerin alanı.
    fn field_on(&mut self, o: E, name: &Name, sp: Span) -> E {
        self.probe_members(&o.ty, name.span);
        self.mark_member(&o.ty, name);
        if matches!(o.ty, Ty::Device(_)) {
            return self.device_field(o, name, sp);
        }
        if let Ty::Struct(sid) | Ty::Bits(sid, _) = &o.ty {
            let st = &self.structs[*sid as usize];
            if st.methods.iter().any(|(n, _)| *n == name.text) && !st.fields.iter().any(|(n, _)| *n == name.text) {
                self.err(
                    Diagnostic::error("T055", format!("'{}' bir yöntemdir, çağrılmadan kullanılamaz", name.text), name.span)
                        .suggest(format!("{}()", name.text)),
                );
                return Self::mk(EK::Nil, Ty::Unknown, sp);
            }
        }
        if !matches!(o.ty, Ty::Struct(_) | Ty::Bits(..) | Ty::Unknown | Ty::Optional(_)) {
            let names = imzalar::method_names(&o.ty);
            if names.contains(&name.text.as_str()) {
                self.err(
                    Diagnostic::error("T055", format!("'{}' bir yöntemdir, çağrılmadan kullanılamaz", name.text), name.span)
                        .suggest(format!("{}()", name.text)),
                );
                return Self::mk(EK::Nil, Ty::Unknown, sp);
            }
        }
        match self.field_of(&o, name) {
            Some((idx, _)) if matches!(o.ty, Ty::Bits(..)) => E { span: sp, ..self.bit_read(o, idx) },
            Some((idx, t)) => self.view(Self::mk(EK::Field(Box::new(o), idx), t, sp)),
            None => Self::mk(EK::Nil, Ty::Unknown, sp),
        }
    }

    /// `x?.alan` / `x?.yöntem(...)`: x yoksa sonuç yok, değilse erişimin sonucu (T?).
    fn opt_chain(&mut self, obj: &Expr, name: &Name, args: Option<&[Arg]>, sp: Span) -> E {
        let o = self.expr(obj, None);
        self.probe_members(if let Ty::Optional(t) = &o.ty { t } else { &o.ty }, name.span);
        let o = match self.unviewed(o.clone()) {
            (raw, Some(Why::Write)) => raw,
            _ => o,
        };
        let inner = match &o.ty {
            Ty::Optional(t) => (**t).clone(),
            Ty::Unknown => return Self::mk(EK::Nil, Ty::Unknown, sp),
            t => {
                let tn = self.tn(t);
                self.warnings.push(
                    Diagnostic::warning("U004", format!("'?.' gereksiz: '{tn}' tipindeki değer hiçbir zaman yok olmaz"), name.span)
                        .suggest("'.' kullanın"),
                );
                return match args {
                    Some(a) => self.method_call_on(o, name, a, sp),
                    None => self.field_on(o, name, sp),
                };
            }
        };
        let tmp = self.new_local();
        let local = Self::mk(EK::Local(tmp), o.ty.clone(), o.span);
        let view = Self::mk(EK::Unwrap(Box::new(local)), inner, o.span);
        self.push_scope();
        let watch = self.watch_place(tmp, &o);
        let acc = match args {
            Some(a) => self.method_call_on(view, name, a, sp),
            None => self.field_on(view, name, sp),
        };
        if acc.ty.is_unknown() {
            self.pop_scope();
            return acc;
        }
        let (mut o, mut acc, mut pre) = (o, acc, Vec::new());
        let changes = self.mutating_receiver(&mut acc).is_some();
        if changes && watch.is_some_and(|k| self.known(&k).is_none()) {
            self.place_gone(o.span);
        } else if changes {
            self.chain_receiver(&mut o, &mut acc, name, &mut pre);
        }
        self.pop_scope();
        let rty = if acc.ty == Ty::Nil { Ty::Nil } else { Ty::optional(acc.ty.clone()) };
        let acc = if rty == Ty::Nil { acc } else { self.coerce(acc, &rty, sp) };
        let chain = Self::mk(EK::OptChain(tmp, Box::new(o), Box::new(acc)), rty.clone(), sp);
        if pre.is_empty() { chain } else { Self::mk(EK::Seq(pre, Box::new(chain)), rty, sp) }
    }

    /// `x?.ekle(...)`: değiştiren çağrı `?.`nin geçici görünümüne değil, değerin kendi yerine yazar. Yerin indisleri bir kez
    /// hesaplanır; yazma izni ve çakışma denetimi o yer için yapılır.
    fn chain_receiver(&mut self, o: &mut E, acc: &mut E, name: &Name, pre: &mut Vec<S>) {
        // Yöntem, yerin `yok` olmadığı bilinen içini değiştirir; yeri `yok` yapamaz.
        let ty = if let Ty::Optional(t) = &o.ty { (**t).clone() } else { o.ty.clone() };
        self.require_mutable(&Self::mk(EK::Unwrap(Box::new(o.clone())), ty, o.span), o.span, Mut::Receiver(name.text.clone()));
        let Some(place) = self.borrow_place(o.clone(), pre) else { return };
        *o = place.clone();
        self.assume(&place, Why::Test);
        let Some(recv) = self.mutating_receiver(acc) else { return };
        let sp = recv.span;
        *recv = Self::mk(EK::Unwrap(Box::new(place)), recv.ty.clone(), sp);
        if let EK::Call(f, args) = &acc.kind {
            let inout = &self.sigs[*f as usize].inout;
            let args = args.clone();
            let places: Vec<(&E, Span)> = args.iter().zip(inout).filter(|(_, b)| **b).map(|(e, _)| (e, e.span)).collect();
            self.check_inout_overlap(&places);
        }
    }

    /// Alıcısını değiştiren yöntem çağrısının alıcısı.
    fn mutating_receiver<'e>(&self, call: &'e mut E) -> Option<&'e mut E> {
        match &mut call.kind {
            EK::Call(f, args) if self.sigs[*f as usize].inout.first() == Some(&true) => args.first_mut(),
            EK::CallIface(o, i, m, _) if self.ifaces[*i as usize].mutating.get(*m as usize) == Some(&true) => Some(o),
            EK::Native(id, args) if crate::uretici::native_mutates(*id) => args.first_mut(),
            _ => None,
        }
    }

    fn lambda(&mut self, d: &FnDecl, sp: Span) -> E {
        // `indirge`'nin geri çağrısında ilk parametre `değiştir` olabilir (S-9; Swift `reduce(into:)`): biriktirici
        // yerinde büyür, fonksiyon değer döndürmez, biriktirici kendiliğinden döner. İç içe isimsiz fonksiyonlar
        // bu izni almaz.
        let acc_ok = std::mem::take(&mut self.acc_lambda_ok);
        let acc = acc_ok && d.params.first().is_some_and(|p| p.inout);
        let params: Vec<Ty> = d.params.iter().map(|p| self.resolve_type(&p.ty)).collect();
        let mut ret = d.ret.as_ref().map_or(Ty::Nil, |t| self.resolve_type(t));
        if acc {
            if let Some(t) = &d.ret {
                self.err(
                    Diagnostic::error("T103", "'değiştir' biriktiricili fonksiyon değer döndürmez", t.span())
                        .note("biriktirici yerinde değişir ve kendiliğinden döner")
                        .suggest(format!("dönüş tipini silin: fonksiyon(değiştir {}: ..., ...)", d.params[0].name.text)),
                );
            }
            ret = params[0].clone();
        }
        let throws = d.throws.as_ref().map(|t| self.resolve_type(t));
        if let Some(h) = &throws {
            ret = self.result_ty(ret, h.clone(), d.name.span);
        }
        let fid = self.funcs.len() as FuncId;
        self.funcs.push(None);
        let name = if d.name.text == "<isimsiz>" { "<isimsiz>".to_string() } else { d.name.text.clone() };
        self.sigs.push(FnSig {
            name: name.clone(),
            param_names: d.params.iter().map(|p| p.name.text.clone()).collect(),
            params: params.clone(),
            ret: ret.clone(),
            defaults: vec![None; params.len()],
            throws: None,
            two_channel: false,
            module: self.cur(),
            public: false,
            inout: (0..params.len()).map(|i| acc && i == 0).collect(),
            unsafe_: false,
        });
        if acc {
            self.acc_lambdas.insert(fid);
        }
        for (i, p) in d.params.iter().enumerate().filter(|(_, p)| p.inout) {
            if acc && i == 0 {
                continue;
            }
            let why = if acc_ok {
                "'indirge' geri çağrısında yalnız ilk parametre (biriktirici)"
            } else {
                "isimsiz fonksiyonun parametresi (fonksiyon değeri yer alamaz; yalnız 'indirge' biriktiricisi olabilir)"
            };
            self.inout_not_here(p.name.span, why);
        }
        if let Some(p) = d.params.iter().find(|p| p.default.is_some()) {
            self.err(
                Diagnostic::error("T075", "isimsiz fonksiyon parametreleri varsayılan değer alamaz", p.name.span)
                    .note("isimsiz fonksiyonlar değer olarak çağrılır; adlandırılmış fonksiyon kullanın"),
            );
        }
        self.ctx.push(FnCtx::new(ret.clone(), false, true));
        self.sigs[fid as usize].throws = throws;
        let sig = self.sigs[fid as usize].clone();
        let ok_ty = self.enter_throws(&sig, d);
        for (i, (p, t)) in d.params.iter().zip(&params).enumerate() {
            self.alias_shadow(&p.name);
            if acc && i == 0 {
                let id = self.declare_local_named(&p.name.text, p.name.span, t.clone(), false);
                self.cx().acc_ret = Some(id);
            } else if acc_ok && i == 0 {
                self.declare_local_ro(&p.name, t.clone(), Ro::AccParam);
            } else {
                self.declare_local_ro(&p.name, t.clone(), Ro::LambdaParam);
            }
        }
        let mut body = Vec::new();
        self.block_in_scope(&d.body, &mut body, false);
        if let Some(id) = self.ctx.last().unwrap().acc_ret
            && !returns(&body)
        {
            body.push(S::Return(Some(Self::mk(EK::Local(id), ret.clone(), d.span))));
        }
        self.implicit_ok_return(&ret, &ok_ty, &mut body);
        if ok_ty != Ty::Nil && !ok_ty.is_unknown() && !returns(&body) {
            self.err(
                Diagnostic::error("T013", "isimsiz fonksiyon her durumda değer döndürmüyor", d.span)
                    .suggest("son satıra bir 'döndür ...' ekleyin"),
            );
        }
        let ctx = self.ctx.pop().unwrap();
        self.local_names.insert(fid, ctx.names);
        self.funcs[fid as usize] = Some(IrFunc {
            name,
            num_params: params.len() as u32,
            num_locals: ctx.next_local,
            captures: ctx.capture_locals,
            body,
            ret: ret.clone(),
            span: d.span,
            source: self.source,
        });
        Self::mk(EK::Closure(fid, ctx.capture_exprs), Ty::func(params, ret), sp)
    }

    /// `(x) => ifade` (öneri 024): parametre tipleri beklenen tipten, dönüş tipi (beklenen belli değilse) ifadeden.
    fn short_fn(&mut self, d: &FnDecl, sp: Span, expect: Option<&Ty>) -> E {
        let bad = Self::mk(EK::Nil, Ty::Unknown, sp);
        let long = "uzun biçimde tipler yazılır: fonksiyon(x: tam) -> tam döndür x + 1 son";
        let want = match expect {
            Some(Ty::Func(f)) => f.clone(),
            Some(Ty::Optional(t)) if matches!(&**t, Ty::Func(_)) => {
                let Ty::Func(f) = &**t else { unreachable!() };
                f.clone()
            }
            // Çağrının kendisi hatalıysa beklenen tip o yüzden belli değildir.
            None | Some(Ty::Unknown) if !self.errors.is_empty() => return bad,
            None | Some(Ty::Unknown) => {
                let d = Diagnostic::error("T130", "kısa fonksiyonun tipi belli değil", sp).label("bu yer bir fonksiyon tipi beklemiyor");
                self.err(d.suggest(long));
                return bad;
            }
            Some(t) => {
                let t = self.tn(t);
                self.err(Diagnostic::error("T002", "tip uyuşmazlığı", sp).label(format!("'{t}' bekleniyordu, fonksiyon bulundu")));
                return bad;
            }
        };
        let n = want.params.len();
        if d.params.len() != n {
            let names = if n <= 3 { ["a", "b", "c"][..n].join(", ") } else { "...".into() };
            let msg = format!("buraya {n} parametreli fonksiyon verilir, {} yazıldı", d.params.len());
            self.err(Diagnostic::error("T068", msg, d.name.span).suggest(format!("({names}) => ...")));
            return bad;
        }
        if let Some((p, _)) = d.params.iter().zip(&want.params).find(|(_, t)| contains_unknown(t)) {
            if self.errors.is_empty() {
                let msg = format!("'{}' parametresinin tipi belli değil", p.name.text);
                self.err(
                    Diagnostic::error("T130", msg, p.name.span)
                        .note("boş dizinin öğe tipi, genel fonksiyonun tip parametresi gibi: çağrıdan çıkmıyor")
                        .suggest(long),
                );
            }
            return bad;
        }
        let known = !contains_unknown(&want.ret);
        let fid = self.funcs.len() as FuncId;
        self.funcs.push(None);
        self.sigs.push(FnSig {
            name: d.name.text.clone(),
            param_names: d.params.iter().map(|p| p.name.text.clone()).collect(),
            params: want.params.clone(),
            ret: want.ret.clone(),
            defaults: vec![None; n],
            throws: None,
            two_channel: false,
            module: self.cur(),
            public: false,
            inout: vec![false; n],
            unsafe_: false,
        });
        let acc_ok = std::mem::take(&mut self.acc_lambda_ok);
        self.ctx.push(FnCtx::new(want.ret.clone(), false, true));
        self.cx().short = d.body.first().map(|s| s.span());
        for (i, (p, t)) in d.params.iter().zip(&want.params).enumerate() {
            self.alias_shadow(&p.name);
            self.declare_local_ro(&p.name, t.clone(), if acc_ok && i == 0 { Ro::AccParam } else { Ro::LambdaParam });
        }
        let mut body = Vec::new();
        let [Stmt::Return(Some(v), _)] = &d.body[..] else { unreachable!("çözümleyici tek 'döndür' üretir") };
        let ret = if want.ret == Ty::Nil {
            // Değer beklenmiyor: `(x) => h.sil(x)` olağan deyim gibidir.
            self.block_in_scope(&vec![Stmt::Expr(v.clone())], &mut body, false);
            Ty::Nil
        } else if known {
            self.block_in_scope(&d.body, &mut body, false);
            want.ret.clone()
        } else {
            let e = self.expr_void_ok(v, None);
            self.close_scope_borrows(&mut body);
            let ret = self.short_ret(v, &e);
            body.push(if ret == Ty::Nil { S::Expr(e) } else { S::Return(Some(self.move_here(e))) });
            self.sigs[fid as usize].ret = ret.clone();
            ret
        };
        let ctx = self.ctx.pop().unwrap();
        self.local_names.insert(fid, ctx.names);
        self.funcs[fid as usize] = Some(IrFunc {
            name: d.name.text.clone(),
            num_params: n as u32,
            num_locals: ctx.next_local,
            captures: ctx.capture_locals,
            body,
            ret: ret.clone(),
            span: d.span,
            source: self.source,
        });
        Self::mk(EK::Closure(fid, ctx.capture_exprs), Ty::func(want.params.clone(), ret), sp)
    }

    /// Kısa fonksiyonun ifadesinden çıkan dönüş tipi; değer vermeyen ifadede `yok`.
    fn short_ret(&mut self, v: &Expr, e: &E) -> Ty {
        if self.result_parts(&e.ty).is_some() {
            self.err(
                Diagnostic::error("T084", "hata yok sayılamaz", v.span)
                    .label("bu işlem hata döndürebilir")
                    .suggest("hatayı kısa fonksiyonun içinde ele alın: (x) => f(x) yakala _ => 0"),
            );
            return Ty::Unknown;
        }
        let literal = matches!(strip_paren(v).kind, ExprKind::Nil);
        if e.ty == Ty::Never || e.ty == Ty::Nil && !literal {
            return Ty::Nil;
        }
        if literal || contains_unknown(&e.ty) {
            if self.errors.is_empty() {
                self.err(
                    Diagnostic::error("T130", "kısa fonksiyonun sonucunun tipi belli değil", v.span)
                        .suggest("uzun biçimde dönüş tipini yazın: fonksiyon(x: tam) -> tam? döndür yok son"),
                );
            }
            return Ty::Unknown;
        }
        e.ty.clone()
    }

    fn big_int(&mut self, sp: Span) -> E {
        self.err(
            Diagnostic::error("S006", "tam sayı çok büyük", sp)
                .note("'tam' tipi -9223372036854775808 ile 9223372036854775807 arasındadır")
                .suggest(
                    "0 ile 18446744073709551615 arası için tipi yazın: değişken x: doğal64 = ...; daha büyüğü için ondalık sayı kullanın",
                ),
        );
        Self::mk(EK::Nil, Ty::Unknown, sp)
    }

    /// Tipi yazılmamış `sabit`in derlemede belli tam sayı değeri.
    pub(crate) fn const_of(&self, e: &E) -> Option<i64> {
        match &e.kind {
            EK::Int(n) if e.ty == Ty::Int => Some(*n),
            _ if e.ty != Ty::Int => None,
            EK::Unary(IrUn::NegInt, x) => self.const_of(x)?.checked_neg(),
            EK::Bin(op, a, b) => {
                let (a, b) = (self.const_of(a)?, self.const_of(b)?);
                match op {
                    IrBin::AddInt => a.checked_add(b),
                    IrBin::SubInt => a.checked_sub(b),
                    IrBin::MulInt => a.checked_mul(b),
                    IrBin::DivInt if a >= 0 && b > 0 => Some(a / b),
                    _ => None,
                }
            }
            _ => self.known_const(e),
        }
    }

    /// Aritmetik ve bit işlemi ağacı, ham: tam sayı düğümlerinin tipini bütün ağacı görünce `settle` verir (öneri 009).
    fn num_raw(&mut self, e: &Expr, expect: Option<&Ty>) -> E {
        let sp = e.span;
        match &e.kind {
            ExprKind::Paren(x) => self.num_raw(x, expect),
            ExprKind::Big(n) => Self::mk(EK::Int(*n as i64), Ty::Num(Num::U64), sp),
            ExprKind::Unary(op @ (UnOp::Neg | UnOp::Inv), x) => {
                let ex = self.num_raw(x, expect);
                match (op, &ex.ty) {
                    (UnOp::Neg, t) if t.is_integer() => Self::mk(EK::Unary(IrUn::NegInt, Box::new(ex)), Ty::Int, sp),
                    (UnOp::Inv, t) if t.is_integer() => Self::mk(EK::Unary(IrUn::Inv, Box::new(ex)), Ty::Int, sp),
                    (UnOp::Neg, Ty::Money) => Self::money_neg(ex, sp),
                    (UnOp::Neg, Ty::Unit(_)) => Self::unit_neg(ex, sp),
                    (UnOp::Neg, Ty::Float) => Self::mk(EK::Unary(IrUn::NegFloat, Box::new(ex)), Ty::Float, sp),
                    (_, Ty::Unknown) => ex,
                    (_, t) => {
                        let tn = self.tn(t);
                        let d = if *op == UnOp::Neg {
                            Diagnostic::error("T051", format!("'{tn}' değerinin eksisi alınamaz"), x.span)
                        } else {
                            let d = Diagnostic::error("T051", format!("'~' tam sayı ister, '{tn}' bulundu"), x.span);
                            if *t == Ty::Bool { d.suggest("mantık değerini tersine çevirmek için 'değil' kullanın") } else { d }
                        };
                        self.err(d);
                        Self::mk(EK::Nil, Ty::Unknown, sp)
                    }
                }
            }
            ExprKind::Binary(op, l, r) if !matches!(op, BinOp::And | BinOp::Or | BinOp::Coalesce) && !op_is_compare(*op) => {
                let le = self.num_raw(l, None);
                let hint = operand_hint(&le.ty);
                let re = self.num_raw(r, hint.as_ref());
                self.binary_typed(*op, le, re, sp)
            }
            _ => self.expr(e, expect),
        }
    }

    /// `yer op= değer`in sağ tarafı: `yer op (değer)`, yerin tipine konur.
    pub(crate) fn compound(&mut self, op: BinOp, read: E, value: &Expr, ty: &Ty, sp: Span) -> E {
        let r = self.num_raw(value, operand_hint(ty).as_ref().filter(|t| **t != Ty::Float));
        // B3: `toplam += t / n` (toplam ondalık) de ondalık yere giren bölmedir.
        if *ty == Ty::Float {
            self.warn_int_division(&r);
        }
        let b = self.binary_typed(op, read, r, sp);
        let b = self.settle(b, Some(ty));
        self.coerce(b, ty, sp)
    }

    /// `x.yakınMı(y, pay)`: `y` aynı birimdedir, pay birimsizdir.
    pub(crate) fn is_near(&mut self, o: E, args: &[Arg], sp: Span) -> E {
        let names = ["y", "pay"].map(String::from);
        let pay = Expr { kind: ExprKind::Float(1e-9), span: sp };
        let types = [o.ty.clone(), Ty::Float];
        let a = self.check_args_d(self.cur(), "yakınMı", &names, &types, &[None, Some(pay)], &[], args, sp);
        self.prelude_call("_yakınMı", std::iter::once(o).chain(a).map(crate::birim::strip).collect(), sp)
    }

    /// `a + b == c`: ondalık hesabın sonucu tam eşitlikle sorulmaz (öneri 033, U023).
    fn warn_float_equality(&mut self, l: &Expr, r: &Expr, le: &E, re: &E, sp: Span) {
        fn bare(e: &Expr) -> &Expr {
            if let ExprKind::Paren(x) = &e.kind { bare(x) } else { e }
        }
        let sum = |e: &Expr, t: &Ty| {
            t.is_float() && matches!(bare(e).kind, ExprKind::Binary(BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod, ..))
        };
        // Ondalıkta aynen duran sabitle (0.0, 2.5) karşılaştırma bilerek kesindir.
        let plain = |e: &Expr| {
            let mut e = e;
            while let ExprKind::Paren(x) | ExprKind::Quantity(x, _) | ExprKind::Unary(UnOp::Neg, x) = &e.kind {
                e = x;
            }
            match &e.kind {
                ExprKind::Int(_) => true,
                // `1.0 / 0.0`: sonsuzun yazımı.
                ExprKind::Binary(BinOp::Div, _, z) => matches!(bare(z).kind, ExprKind::Float(0.0)),
                // d basamaklı kesir ancak 2^d ile çarpılınca tam oluyorsa aynen durur.
                ExprKind::Float(f) => {
                    let digits = f.to_string().split_once('.').map_or(0, |x| x.1.len());
                    (0..digits).fold(*f, |f, _| f * 2.0).fract() == 0.0
                }
                _ => false,
            }
        };
        if !(sum(l, &le.ty) || sum(r, &re.ty)) || plain(l) || plain(r) {
            return;
        }
        self.warnings.push(
            Diagnostic::warning("U023", "ondalık hesabın sonucu tam eşitlikle karşılaştırılıyor", sp)
                .note("ondalık hesap yuvarlanır: 0.1 + 0.2 == 0.3 yanlıştır")
                .suggest("yakınlığını sorun: (0.1 + 0.2).yakınMı(0.3)"),
        );
    }

    /// İkili işlemin tipini belirler ve tipe özel işlemi seçer. Tam sayı işlemi ham döner (`settle`).
    pub(crate) fn binary_typed(&mut self, op: BinOp, l: E, r: E, sp: Span) -> E {
        use IrBin::*;
        let (l, r) = self.char_operands(l, r);
        let ints = l.ty.is_integer() && r.ty.is_integer();
        let bits = matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr);
        if ints && bits {
            return Self::raw_bits(op, l, r, sp);
        }
        let (l, r) = if ints && !op_is_compare(op) { (l, r) } else { (self.settle(l, None), self.settle(r, None)) };
        if ints && op_is_compare(op) && (l.ty != Ty::Int || r.ty != Ty::Int) && l.ty.is_integer() && r.ty.is_integer() {
            return self.compare_ints(op, l, r, sp);
        }
        let (lt, rt) = (l.ty.clone(), r.ty.clone());
        if lt.is_unknown() || rt.is_unknown() {
            let t = if op_is_compare(op) { Ty::Bool } else { Ty::Unknown };
            return Self::mk(EK::Nil, t, sp);
        }
        let (l, r) = if lt == Ty::Money || rt == Ty::Money {
            match self.money_binary(op, l, r, sp) {
                Ok(e) => return e,
                Err(x) => x,
            }
        } else if matches!(lt, Ty::Unit(_)) || matches!(rt, Ty::Unit(_)) {
            match self.unit_binary(op, l, r, sp) {
                Ok(e) => return e,
                Err(x) => x,
            }
        } else {
            (l, r)
        };
        let num = |c: &mut Checker, l: E, r: E| -> (E, E, bool) {
            if l.ty.is_integer() && r.ty.is_integer() {
                (l, r, true)
            } else {
                // Karışık işlem (`b + t / n`, `t / n > 0.5`): tam tarafın bölmesi kesri atmış olarak genişler.
                if r.ty == Ty::Float {
                    c.warn_int_division(&l);
                }
                if l.ty == Ty::Float {
                    c.warn_int_division(&r);
                }
                (l, r, false)
            }
        };
        let bin = |k: IrBin, l: E, r: E, t: Ty| Self::mk(EK::Bin(k, Box::new(l), Box::new(r)), t, sp);
        let number = |t: &Ty| t.is_numeric() || t.is_integer();
        match op {
            BinOp::Add if lt == Ty::Str || rt == Ty::Str => {
                if lt == Ty::Nil || rt == Ty::Nil {
                    self.err(
                        Diagnostic::error("T050", "'yok' metne + ile eklenemez", sp).suggest("metin içinde yazın: \"değer: {x ?? \"-\"}\""),
                    );
                }
                let l = self.to_str(l);
                let r = self.to_str(r);
                bin(Concat, l, r, Ty::Str)
            }
            // Eksik tip (`d + []`) öteki taraftan tamamlanır.
            BinOp::Add
                if matches!((&lt, &rt), (Ty::Array(_, 0), Ty::Array(_, 0)))
                    && (lt == rt || contains_unknown(&lt) || contains_unknown(&rt))
                    && fill(&lt, &rt).is_some() =>
            {
                let t = fill(&lt, &rt).unwrap();
                let (ls, rs) = (l.span, r.span);
                let (l, r) = (self.coerce_unify(l, &t, ls), self.coerce_unify(r, &t, rs));
                Self::mk(EK::Native(Native::DiziBirlesik as u16, vec![l, r]), t, sp)
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod if number(&lt) && number(&rt) => {
                let (l, r, int) = num(self, l, r);
                let (l, r) = if int { (l, r) } else { (Self::widen(l), Self::widen(r)) };
                let k = match (op, int) {
                    (BinOp::Add, true) => AddInt,
                    (BinOp::Sub, true) => SubInt,
                    (BinOp::Mul, true) => MulInt,
                    (BinOp::Div, true) => DivInt,
                    (BinOp::Mod, true) => ModInt,
                    (BinOp::Add, false) => AddFloat,
                    (BinOp::Sub, false) => SubFloat,
                    (BinOp::Mul, false) => MulFloat,
                    (BinOp::Div, false) => DivFloat,
                    (_, false) => ModFloat,
                    _ => unreachable!(),
                };
                bin(k, l, r, if int { Ty::Int } else { Ty::Float })
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge if number(&lt) && number(&rt) => {
                let (l, r, int) = num(self, l, r);
                if l.ty != r.ty && !int {
                    return self.compare_mixed(op, l, r, sp);
                }
                let k = match (op, int) {
                    (BinOp::Lt, true) => LtInt,
                    (BinOp::Le, true) => LeInt,
                    (BinOp::Gt, true) => GtInt,
                    (BinOp::Ge, true) => GeInt,
                    (BinOp::Lt, false) => LtFloat,
                    (BinOp::Le, false) => LeFloat,
                    (BinOp::Gt, false) => GtFloat,
                    (_, false) => GeFloat,
                    _ => unreachable!(),
                };
                bin(k, l, r, Ty::Bool)
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge if lt == Ty::Str && rt == Ty::Str => {
                let k = match op {
                    BinOp::Lt => LtStr,
                    BinOp::Le => LeStr,
                    BinOp::Gt => GtStr,
                    _ => GeStr,
                };
                bin(k, l, r, Ty::Bool)
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge if lt == rt && self.param_of(&lt).is_some() => {
                self.need(&lt, Need::Ord, &format!("'{}'", op.symbol()), sp);
                bin(LtInt, l, r, Ty::Bool)
            }
            BinOp::Eq | BinOp::Ne => {
                let eq = op == BinOp::Eq;
                if lt != Ty::Nil && rt != Ty::Nil {
                    self.need(&lt, Need::Eq, &format!("'{}'", op.symbol()), sp);
                }
                if number(&lt) && number(&rt) {
                    let (l, r, int) = num(self, l, r);
                    if l.ty != r.ty && !int {
                        return self.compare_mixed(op, l, r, sp);
                    }
                    let k = match (eq, int) {
                        (true, true) => EqInt,
                        (false, true) => NeInt,
                        (true, false) => EqFloat,
                        (false, false) => NeFloat,
                    };
                    return bin(k, l, r, Ty::Bool);
                }
                let compatible = lt == rt
                    || self.assignable(&lt, &rt)
                    || self.assignable(&rt, &lt)
                    || matches!((&lt, &rt), (Ty::Optional(_), Ty::Nil) | (Ty::Nil, Ty::Optional(_)));
                if !compatible {
                    let (a, b) = (self.tn(&lt), self.tn(&rt));
                    let mut d = Diagnostic::error("T056", format!("'{a}' ile '{b}' karşılaştırılamaz"), sp);
                    if rt == Ty::Nil || lt == Ty::Nil {
                        d = d.note("yalnız 'yok' olabilen (T?) değerler yok ile karşılaştırılabilir");
                    } else if matches!(lt, Ty::Bits(..)) && number(&rt) || matches!(rt, Ty::Bits(..)) && number(&lt) {
                        d = d.suggest("sayısını karşılaştırın: b.sayı() == n");
                    }
                    self.err(d);
                }
                // T? ile T: T tarafı sarılır, karşılaştırma T? üzerinden yapılır (ilkel kutular açılır).
                let (l, r) = match (&lt, &rt) {
                    (Ty::Optional(_), t) if !matches!(t, Ty::Optional(_) | Ty::Nil) && compatible => {
                        let rs = r.span;
                        (l, self.coerce_unify(r, &lt, rs))
                    }
                    (t, Ty::Optional(_)) if !matches!(t, Ty::Optional(_) | Ty::Nil) && compatible => {
                        let ls = l.span;
                        (self.coerce_unify(l, &rt, ls), r)
                    }
                    // Yapı ile arayüz, tipi eksik kap (`x == []`) ile dolu tip: ortak tipte karşılaştırılır.
                    (Ty::Nil, _) | (_, Ty::Nil) => (l, r),
                    _ if lt != rt && compatible => {
                        let (ls, rs) = (l.span, r.span);
                        if self.assignable(&lt, &rt) && !contains_unknown(&rt) {
                            (self.coerce_unify(l, &rt, ls), r)
                        } else {
                            (l, self.coerce_unify(r, &lt, rs))
                        }
                    }
                    _ => (l, r),
                };
                let l = if matches!(lt, Ty::Optional(_)) || !matches!(rt, Ty::Optional(_)) { l } else { E { ty: rt.clone(), ..l } };
                if matches!(lt, Ty::Func(_)) || matches!(rt, Ty::Func(_)) {
                    self.err(Diagnostic::error("T056", "fonksiyonlar karşılaştırılamaz", sp));
                }
                let (yes, no) = if matches!((&l.ty, &r.ty), (Ty::Bits(..), Ty::Bits(..)) | (Ty::Device(_), Ty::Device(_))) {
                    (EqInt, NeInt)
                } else {
                    (Eq, Ne)
                };
                bin(if eq { yes } else { no }, l, r, Ty::Bool)
            }
            _ => {
                let (a, b) = (self.tn(&lt), self.tn(&rt));
                let mut d = Diagnostic::error("T057", format!("'{}' işlemi '{a}' ve '{b}' için tanımlı değil", op.symbol()), sp);
                if op == BinOp::BitXor && lt == Ty::Float {
                    d = d.suggest("kuvvet almak için: üs(x, 2)");
                }
                if [&lt, &rt].iter().any(|t| self.param_of(t).is_some()) {
                    d = d.note(
                        "tip parametresinde hesap yoktur: 'T: Sayı' kısıtıyla x.ondalık() yazın ya da işlemi fonksiyon olarak alın: f: fonksiyon(T, T) -> T",
                    );
                } else if matches!(op, BinOp::Sub | BinOp::Mul | BinOp::Div) && (lt == Ty::Str || rt == Ty::Str) {
                    d = d.note("metinlerde yalnız '+' (birleştirme) kullanılır");
                    if op == BinOp::Mul {
                        d = d.suggest("metni tekrarlamak için m.tekrarla(n) kullanın");
                    }
                } else if bits && lt == Ty::Bool && rt == Ty::Bool {
                    d = d.suggest("mantık değerlerini 've' / 'veya' ile bağlayın; farklı mı diye bakmak için '!=' kullanın");
                } else if matches!(lt, Ty::Bits(..)) || matches!(rt, Ty::Bits(..)) {
                    d = d.suggest("bitler tipinin alanıyla ya da sayısıyla hesaplayın: b.alan, b.sayı()");
                } else if [&lt, &rt].iter().any(|t| matches!(t, Ty::Array(_, n) if *n > 0)) {
                    d = d.note("boyu tipte yazılı dizinin öğe sayısı değişmez").suggest("öğeleri olağan diziye kopyalayın: d.dizi() + [1]");
                } else if bits && (lt == Ty::Float || rt == Ty::Float) {
                    d = d.note("bit işlemleri yalnız tam sayılarda vardır");
                } else if self.result_parts(&lt).is_some() || self.result_parts(&rt).is_some() {
                    d = d
                        .note("değerlerden biri hata döndürebilen bir işlemin sonucu (Sonuç)")
                        .suggest("değeri açın: dene f(...) (hatayı iletir) ya da f(...) yakala h => varsayılan");
                } else if matches!((&lt, &rt), (Ty::Optional(_), _) | (_, Ty::Optional(_))) {
                    d = d
                        .note("değerlerden biri 'yok' olabilir")
                        .suggest("'?? varsayılan' ile ya da 'eğer x != yok ise' ile önce kontrol edin");
                    d = self.forgotten(&r, self.forgotten(&l, d));
                }
                self.err(d);
                let t = if op_is_compare(op) { Ty::Bool } else { Ty::Unknown };
                Self::mk(EK::Nil, t, sp)
            }
        }
    }

    // =====================================================================
    // Çağrılar
    // =====================================================================

    pub(crate) fn args_positional(&mut self, args: &[Arg], what: &str) -> bool {
        if let Some(a) = args.iter().find(|a| a.name.is_some()) {
            self.err(Diagnostic::error("T060", format!("'{what}' adlandırılmış argüman almaz"), a.name.as_ref().unwrap().span));
            return false;
        }
        true
    }

    /// Argümanları imzaya göre denetler (adlandırılmış argümanlar parametre adına göre yerleşir).
    pub(crate) fn check_args(&mut self, fname: &str, names: &[String], params: &[Ty], args: &[Arg], sp: Span) -> Vec<E> {
        let cur = self.cur();
        // Yerleşikte ad yoktur: tek hata verilir, argüman sırasıyla denetlenir.
        if names.is_empty() && !params.is_empty() && !self.args_positional(args, fname) {
            let args: Vec<Arg> = args.iter().map(|a| Arg { name: None, ..a.clone() }).collect();
            return self.check_args_d(cur, fname, names, params, &[], &[], &args, sp);
        }
        self.check_args_d(cur, fname, names, params, &[], &[], args, sp)
    }

    /// `owner`: çağrılan fonksiyonun modülü (varsayılanlar orada çözülür).
    #[allow(clippy::too_many_arguments)]
    fn check_args_d(
        &mut self,
        owner: ModuleId,
        fname: &str,
        names: &[String],
        params: &[Ty],
        defaults: &[Option<Expr>],
        inout: &[bool],
        args: &[Arg],
        sp: Span,
    ) -> Vec<E> {
        // Sondaki gizli parametreler (dilimlerin başlangıç ve uzunlukları) yazılmaz, sonda doldurulur.
        let all = params;
        let vis = if names.is_empty() { params.len() } else { crate::dilim::visible(names) };
        let (names, params) = (&names[..names.len().min(vis)], &params[..vis]);
        let mut parts: Vec<crate::dilim::Part> = vec![None; vis];
        let mut from: Vec<Ty> = vec![Ty::Nil; vis];
        let mut slots: Vec<Option<E>> = vec![None; params.len()];
        let mut places: Vec<(E, Span)> = Vec::new();
        let mut pos = 0usize;
        let mut seen_named = false;
        for a in args {
            let idx = match &a.name {
                Some(n) => {
                    seen_named = true;
                    match names.iter().position(|x| *x == n.text) {
                        Some(i) => i,
                        None => {
                            let mut d =
                                Diagnostic::error("T061", format!("'{fname}' fonksiyonunun '{}' adında parametresi yok", n.text), n.span);
                            if let Some(c) = closest(&n.text, names.iter().map(|s| s.as_str())) {
                                d = d.suggest(format!("'{c}' mi demek istediniz?"));
                            }
                            self.err(d);
                            let _ = self.expr(&a.value, None);
                            continue;
                        }
                    }
                }
                None => {
                    if seen_named {
                        self.err(Diagnostic::error("T062", "adlandırılmış argümanlardan sonra sıralı argüman yazılamaz", a.value.span));
                    }
                    let i = pos;
                    pos += 1;
                    i
                }
            };
            if idx >= params.len() {
                // Yeri olmayan kısa fonksiyonun tipi de olmaz: yalnız argüman sayısı söylenir.
                if !is_short(&a.value) {
                    let _ = self.expr(&a.value, None);
                }
                continue;
            }
            if slots[idx].is_some() {
                self.err(Diagnostic::error(
                    "T063",
                    format!("'{}' parametresine iki kez değer verildi", names.get(idx).map_or("?", |s| s)),
                    a.value.span,
                ));
                continue;
            }
            let want = inout.get(idx).copied().unwrap_or(false);
            let pname = names.get(idx).cloned().unwrap_or_else(|| format!("{}.", idx + 1));
            if let (Ty::Array(t, _), true) = (&params[idx], is_slice(&params[idx])) {
                let (e, part) = self.slice_source(&a.value, Some(t));
                (from[idx], parts[idx]) = (e.ty.clone(), part);
                let whole = Ty::array((**t).clone());
                slots[idx] = Some(self.pass_arg(fname, &pname, a, Self::slice_view(&e), &whole, want, &mut places));
                continue;
            }
            let e = self.expr(&a.value, Some(&params[idx]));
            slots[idx] = Some(self.pass_arg(fname, &pname, a, e, &params[idx], want, &mut places));
        }
        let refs: Vec<(&E, Span)> = places.iter().map(|(e, s)| (e, *s)).collect();
        self.check_inout_overlap(&refs);
        let given = args.len();
        if given > params.len() {
            let mut d = Diagnostic::error("T064", format!("'{fname}' {} argüman alır, {given} verildi", params.len()), sp)
                .note(format!("imza: {fname}({})", self.param_list(names, params)));
            if fname == "oku" && params.is_empty() {
                d = self.question(d, args, sp);
            } else if crate::supheli::comma_decimal(args) {
                d = d.suggest("ondalık sayı virgülle değil noktayla yazılır (3.14)");
            } else if fname == "yuvarla" && given == 1 {
                d = d.suggest("göstermek için x.biçimle(2) (metin verir); sayı olarak (x * 100).yuvarla() / 100.0");
            }
            self.err(d);
        }
        let mut out = Vec::new();
        let mut missing = Vec::new();
        for (i, s) in slots.into_iter().enumerate() {
            match s {
                Some(e) => out.push(e),
                None if defaults.get(i).is_some_and(|d| d.is_some()) => {
                    let def = defaults[i].clone().unwrap();
                    let e = self.expand_default(owner, fname, names, i, &def, &params[i], sp);
                    out.push(e);
                }
                None => {
                    missing.push(names.get(i).cloned().unwrap_or_else(|| format!("{}. argüman", i + 1)));
                    out.push(Self::mk(EK::Nil, params[i].clone(), sp));
                }
            }
        }
        // Varsayılanlar da hesaplandı: verilen yerler hâlâ orada mı?
        places.iter().for_each(|(e, _)| self.still_there(e));
        if !missing.is_empty() && given <= params.len() {
            self.err(
                Diagnostic::error("T065", format!("'{fname}' çağrısında eksik argüman: {}", missing.join(", ")), sp)
                    .note(format!("imza: {fname}({})", self.param_list(names, params))),
            );
        }
        self.finish_slices(&mut out, all, inout, &from, parts, sp);
        out
    }

    /// Denetlenmiş argümanı parametresine geçirir: okunur parametreye dönüştürür, `değiştir` parametresinde işareti, yerin
    /// değiştirilebilirliğini ve tipin aynılığını denetler (öneri 005, 4.3). Çakışma için yerleri `places`e ekler.
    #[allow(clippy::too_many_arguments)]
    fn pass_arg(&mut self, fname: &str, pname: &str, a: &Arg, e: E, param: &Ty, want: bool, places: &mut Vec<(E, Span)>) -> E {
        match (a.inout, want) {
            (Some(m), false) => self.err(
                Diagnostic::error("T097", format!("'{fname}' fonksiyonunun '{pname}' parametresi 'değiştir' değil; işaret gereksiz"), m)
                    .note("yalnız imzada 'değiştir' yazılmış parametreye çağrıda 'değiştir' yazılır (öneri 005)")
                    .fix(Span { start: m.start, end: a.value.span.start }, ""),
            ),
            (None, true) => self.err(
                Diagnostic::error("T096", format!("'{pname}' parametresi değiştirilir; çağrıda 'değiştir' yazın"), a.value.span)
                    .note("fonksiyon bu argümanı değiştirir; çağrıdaki işaret bunu okuyana gösterir (öneri 005, 4.3)")
                    .fix(Span { start: a.value.span.start, end: a.value.span.start }, "değiştir "),
            ),
            _ => {}
        }
        if !want {
            return self.coerce(e, param, a.value.span);
        }
        // `yok` olmadığı bilinen yer, `T?` isteyen parametreye olduğu gibi verilir.
        let e = if matches!(param, Ty::Optional(_)) { self.unviewed(e).0 } else { e };
        if e.ty != *param && !e.ty.is_unknown() && !param.is_unknown() {
            let (w, g) = (self.tn(param), self.tn(&e.ty));
            self.err(
                Diagnostic::error("T098", format!("'değiştir' argümanının tipi '{w}' olmalı, '{g}' verildi"), a.value.span)
                    .note("değiştirilen yer parametrenin tipini taşır; dönüşüm yapılamaz"),
            );
        }
        if crate::bitler::is_bit_read(&e) {
            self.no_bit_borrow(a.value.span);
            return e;
        }
        if crate::guvensiz::is_memory(&e) {
            return e;
        }
        self.require_mutable(&e, a.value.span, Mut::Inout);
        places.push((e.clone(), a.value.span));
        e
    }

    fn no_bit_borrow(&mut self, sp: Span) {
        self.err(
            Diagnostic::error("T098", "bit alanı 'değiştir' ile verilemez", sp)
                .label("bir sayının içindeki bitler")
                .note("değiştiren kod alanın genişliğini bilmez, sığmayan değer yazabilirdi")
                .suggest("bir değişkene alın, sonra geri yazın: değişken t = b.alan; f(değiştir t); b.alan = t"),
        );
    }

    /// Verilmeyen argümanın varsayılan ifadesini çağrı yerinde, çağıranın yerellerini
    /// görmeyen temiz bir bağlamda denetler. Aynı varsayılan açılırken yeniden gerekirse döngüdür.
    /// `owner`: fonksiyonun tanımlandığı modül; varsayılan orada çözülür (hijyen, öneri 002 4.6).
    #[allow(clippy::too_many_arguments)]
    fn expand_default(&mut self, owner: ModuleId, fname: &str, names: &[String], i: usize, def: &Expr, pty: &Ty, sp: Span) -> E {
        let key = (fname.to_string(), i, def.span);
        if self.default_stack.contains(&key) {
            let pname = names.get(i).cloned().unwrap_or_else(|| format!("{}.", i + 1));
            self.err(
                Diagnostic::error("T076", format!("'{fname}' fonksiyonunun '{pname}' varsayılanı kendini yeniden gerektiriyor"), sp)
                    .label("bu çağrı aynı varsayılanı yeniden açar")
                    .note("varsayılan değer her çağrıda hesaplanır; bu döngü hiç bitmezdi")
                    .suggest(format!("varsayılan ifadedeki çağrıya '{pname}' için açık bir değer verin")),
            );
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        self.default_stack.push(key);
        let saved_src = self.source;
        let (nerr, nwarn) = (self.errors.len(), self.warnings.len());
        if let Some(src) = self.modules.get(owner as usize).and_then(|m| m.source) {
            self.source = src;
        }
        let src = self.source;
        let whole = if let (Ty::Array(t, _), true) = (pty, is_slice(pty)) { Some(Ty::array((**t).clone())) } else { None };
        let pty = whole.as_ref().unwrap_or(pty);
        self.ctx.push(FnCtx::new(Ty::Nil, false, false));
        self.cx().value_of = Some("varsayılan değer");
        let e = self.expr(def, Some(pty));
        let e = self.coerce(e, pty, def.span);
        self.ctx.pop();
        if !self.ctx.is_empty() && !is_scalar_literal(def) {
            self.code_ran(false, sp);
        }
        self.source = saved_src;
        self.bind_source(nerr, nwarn, src);
        self.default_stack.pop();
        self.adopt_locals(e)
    }

    /// Başka bağlamda (temiz `FnCtx`) denetlenmiş varsayılan ifadeyi bu fonksiyona yerleştirir: ifadenin kendi
    /// yerelleri (`yakala`, `eşle`, `?.` geçicileri; 0'dan numaralı) bu fonksiyonun boş numaralarına kaydırılır.
    /// Eskiden kaydırılmıyordu: yazmacı olmayan yerel üretecide çöküyor, çok yerelli çağıranda onun
    /// değişkenlerinin üstüne yazıyordu (sessiz yanlış).
    pub(crate) fn adopt_locals(&mut self, mut e: E) -> E {
        let mut n = 0;
        map_locals_e(&mut e, &mut |id| n = n.max(*id + 1));
        // Bağlam yoksa ifade yalnız denetlendi (çağrılmayan varsayılan, 8. aşama), bir yere yerleşmiyor.
        if let (true, Some(c)) = (n > 0, self.ctx.last_mut()) {
            let base = c.next_local;
            c.next_local += n;
            map_locals_e(&mut e, &mut |id| *id += base);
        }
        e
    }

    fn param_list(&self, names: &[String], params: &[Ty]) -> String {
        params
            .iter()
            .enumerate()
            .map(|(i, t)| match names.get(i) {
                Some(n) => format!("{n}: {}", self.tn(t)),
                None => self.tn(t),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Bir adın (niteliksiz ya da `modül.ad`) çağrısı. `None`: fonksiyon değeri çağrısı olarak sürer.
    fn call_item(&mut self, name: &str, item: Option<Item>, csp: Span, args: &[Arg], sp: Span, expect: Option<&Ty>) -> Option<E> {
        match item {
            Some(Item::Func(fid)) => {
                let s = self.sigs[fid as usize].clone();
                if s.unsafe_ {
                    self.need_claim(&format!("'{}' çağrısı", s.name), sp);
                }
                self.mark_args(fid, args);
                let a = self.check_args_d(s.module, &s.name, &s.param_names, &s.params, &s.defaults, &s.inout, args, sp);
                Some(Self::mk(EK::Call(fid, a), s.ret, sp))
            }
            Some(Item::Struct(sid)) => Some(self.construct(sid, args, sp)),
            Some(Item::Variant(eid, tag)) => {
                let (eid, tag) = self.pick_variant(name, eid, tag, expect, csp);
                self.mark_variant(eid, &Name { text: name.into(), span: csp });
                Some(self.construct_variant(eid, tag, args, sp))
            }
            Some(Item::GenericFn(g)) => Some(self.generic_call(g, Vec::new(), args, sp, expect)),
            Some(Item::GenericStruct(g)) => Some(self.generic_construct(g, args, sp, expect)),
            Some(Item::GenericVariant(g, tag)) => Some(self.generic_variant(g, tag, Some(args), sp, expect)),
            Some(Item::GenericEnum(_)) => {
                self.err(
                    Diagnostic::error("T066", format!("'{name}' çağrılamaz"), csp).suggest(format!("bir durum seçin: {name}.Durum(...)")),
                );
                Some(Self::mk(EK::Nil, Ty::Unknown, sp))
            }
            Some(Item::Global(_)) => None,
            Some(Item::Enum(_)) | Some(Item::Iface(_)) => {
                self.err(
                    Diagnostic::error("T066", format!("'{name}' çağrılamaz"), csp).suggest(format!("bir durum seçin: {name}.Durum(...)")),
                );
                Some(Self::mk(EK::Nil, Ty::Unknown, sp))
            }
            None => None,
        }
    }

    fn call(&mut self, callee: &Expr, args: &[Arg], sp: Span, expect: Option<&Ty>) -> E {
        match &callee.kind {
            ExprKind::Ident(name) if self.synth && name == "_varsayılan" => return self.field_default(args, sp),
            ExprKind::Ident(name) if self.lookup_local(name).is_none() => {
                self.probe_names(name, callee.span, expect);
                if name == "önce"
                    && let Some(e) = self.before_call(args, sp)
                {
                    return e;
                }
                if self.find(name).is_none() && self.alias_target(name).is_some() {
                    self.err(
                        Diagnostic::error("T066", format!("'{name}' bir modülün erişim adı; çağrılamaz"), callee.span)
                            .suggest(format!("modülün bir fonksiyonunu çağırın: {name}.fonksiyon(...)")),
                    );
                    return Self::mk(EK::Nil, Ty::Unknown, sp);
                }
                // Sıra: dosyanın kendi adı, giriş modülü, yerleşik, geçiş kuralıyla başka modül.
                let case = self.expected_case(name, expect);
                let item = match self.find(name) {
                    _ if case.is_some() => case,
                    Some(it) => {
                        self.mark_name(name, callee.span, &it);
                        Some(it)
                    }
                    None => {
                        self.mark(name, callee.span, crate::notlar::To::Native(None, name.clone()));
                        if let Some(e) = self.builtin_call(name, args, sp, callee.span) {
                            return e;
                        }
                        self.find_at(name, callee.span)
                    }
                };
                if item.is_none() && self.unknown_case(name, expect, callee.span) {
                    return Self::mk(EK::Nil, Ty::Unknown, sp);
                }
                if let Some(e) = self.call_item(name, item, callee.span, args, sp, expect) {
                    return e;
                }
            }
            ExprKind::Field(obj, mname) => return self.method_call(obj, mname, args, sp, expect),
            ExprKind::TypeArgs(f, ts) if matches!(ts[..], [TypeExpr::Unit(_)]) => {
                let (ExprKind::Field(obj, _), TypeExpr::Unit(u)) = (&f.kind, &ts[0]) else { unreachable!() };
                return self.convert(obj, u, args, sp);
            }
            ExprKind::TypeArgs(f, ts) => return self.typed_call(f, callee.span, ts, args, sp),
            _ => {}
        }
        // Fonksiyon değeri çağrısı
        self.called = callee.span;
        let f = self.expr(callee, None);
        match f.ty.clone() {
            Ty::Func(ft) => {
                if !self.args_positional(args, "fonksiyon değeri") {
                    return Self::mk(EK::Nil, ft.ret.clone(), sp);
                }
                let names: Vec<String> = Vec::new();
                let a = self.check_args("fonksiyon", &names, &ft.params, args, sp);
                Self::mk(EK::CallValue(Box::new(f), a), ft.ret.clone(), sp)
            }
            Ty::Unknown => {
                for a in args {
                    let _ = self.expr(&a.value, None);
                }
                Self::mk(EK::Nil, Ty::Unknown, sp)
            }
            t => {
                let tn = self.tn(&t);
                self.err(Diagnostic::error("T066", format!("'{tn}' tipindeki değer çağrılamaz"), callee.span));
                Self::mk(EK::Nil, Ty::Unknown, sp)
            }
        }
    }

    /// Yapının alan varsayılanlarını gerekiyorsa şimdi denetler. Varsayılan, denetlenmekte
    /// olan yapıyı yeniden gerektiriyorsa (döngü) hata verip yanlış döner.
    pub(crate) fn ensure_struct_defaults(&mut self, sid: StructId, sp: Span) -> bool {
        if self.defaults_checking.contains(&sid) {
            let name = self.structs[sid as usize].name.clone();
            self.err(
                Diagnostic::error("T077", format!("'{name}' yapısının alan varsayılanı yine '{name}' oluşturuyor"), sp)
                    .label("bu oluşturma aynı varsayılanları yeniden gerektirir")
                    .note("alan varsayılanı her oluşturmada hesaplanır; bu döngü hiç bitmezdi")
                    .suggest(format!("alan tipini '{name}?' yapıp varsayılanı 'yok' verin ya da tüm alanları açıkça yazın")),
            );
            return false;
        }
        let Some(d) = self.pending_defaults.remove(&sid) else { return true };
        self.defaults_checking.insert(sid);
        let saved_env = std::mem::take(&mut self.type_env);
        // Alan varsayılanı yapının modülünde çözülür (hijyen, öneri 002 4.6).
        let saved_src = self.source;
        let (nerr, nwarn) = (self.errors.len(), self.warnings.len());
        let owner = self.structs[sid as usize].module;
        if let Some(src) = self.modules.get(owner as usize).and_then(|m| m.source) {
            self.source = src;
        }
        let src = self.source;
        let mut defaults = Vec::new();
        self.ctx.push(FnCtx::new(Ty::Nil, false, false));
        for f in &d.fields {
            let Some(def) = &f.default else {
                defaults.push(None);
                continue;
            };
            let fty = self.structs[sid as usize].fields.iter().find(|(n, _)| *n == f.name.text).map(|x| x.1.clone());
            let fty = fty.unwrap_or(Ty::Unknown);
            let e = self.expr(def, Some(&fty));
            let e = self.coerce(e, &fty, def.span);
            defaults.push(Some(e));
        }
        self.ctx.pop();
        self.source = saved_src;
        self.bind_source(nerr, nwarn, src);
        self.type_env = saved_env;
        self.defaults_checking.remove(&sid);
        self.structs[sid as usize].defaults = defaults;
        true
    }

    fn construct(&mut self, sid: StructId, args: &[Arg], sp: Span) -> E {
        let st = self.structs[sid as usize].clone();
        if st.is_set() && self.cur() != PRELUDE && !self.synth {
            let ts = st.name.trim_start_matches("Küme");
            self.err(
                Diagnostic::error("A006", format!("'{}' böyle kurulmaz", st.name), sp)
                    .suggest(format!("boş küme: küme{ts}() — öğeleriyle: küme([a, b])")),
            );
            return self.unknown_call(args, sp);
        }
        // Gizli alanı olan yapı başka modülde kurucuyla oluşturulamaz (öneri 002, 4.4).
        let hidden = st.fields.iter().zip(st.field_public.iter().chain(std::iter::repeat(&true))).any(|(f, p)| field_named(&f.0) && !p);
        if hidden && self.member_hidden(st.module, false) {
            let mn = self.modules[st.module as usize].name.clone();
            self.err(
                Diagnostic::error(
                    "A006",
                    format!(
                        "'{}' {} gizli alanları var; başka dosyada oluşturulamaz",
                        st.name,
                        if st.bits.is_some() { "tipinin" } else { "yapısının" }
                    ),
                    sp,
                )
                .note(format!("yapıyı {mn} sunduğu bir fonksiyonla oluşturun; değişmezi o modül korur"))
                .suggest(format!("alanların hepsi dışarıdan verilecekse {mn} içinde her alanı 'açık' yapın")),
            );
            for a in args {
                let _ = self.expr(&a.value, None);
            }
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        // Gizli alanlar (Hata'nın iç alanları) kullanıcıdan değer almaz; varsayılanla dolar.
        let visible: Vec<usize> = (0..st.fields.len()).filter(|i| field_named(&st.fields[*i].0)).collect();
        let names: Vec<String> = visible.iter().map(|i| st.fields[*i].0.clone()).collect();
        let tys: Vec<Ty> = visible.iter().map(|i| st.fields[*i].1.clone()).collect();
        let self_ty = self.struct_ty(sid);
        // Varsayılanı olan alanlar verilmeyebilir.
        let mut slots: Vec<Option<E>> = vec![None; tys.len()];
        let mut pos = 0;
        for a in args {
            let idx = match &a.name {
                Some(n) => match names.iter().position(|x| *x == n.text).inspect(|_| self.mark_member(&self_ty, n)) {
                    Some(i) => i,
                    None => {
                        let mut d = Diagnostic::error("T030", format!("'{}' yapısında '{}' alanı yok", st.name, n.text), n.span);
                        if n.text == "_" {
                            d = d.note("ayrılmış alan kurucuda yazılmaz, 0 olur");
                        } else if let Some(c) = closest(&n.text, names.iter().map(|s| s.as_str())) {
                            d = d.suggest(format!("'{c}' mi demek istediniz?"));
                        }
                        self.err(d);
                        continue;
                    }
                },
                None => {
                    pos += 1;
                    pos - 1
                }
            };
            if idx >= tys.len() {
                self.err(Diagnostic::error(
                    "T064",
                    format!("'{}' yapısının {} alanı var, fazla değer verildi", st.name, tys.len()),
                    a.value.span,
                ));
                continue;
            }
            if slots[idx].is_some() {
                self.err(Diagnostic::error("T063", format!("'{}' alanına iki kez değer verildi", names[idx]), a.value.span));
                continue;
            }
            let e = self.expr(&a.value, Some(&tys[idx]));
            slots[idx] = Some(self.coerce(e, &tys[idx], a.value.span));
        }
        // Eksik alan varsa varsayılanlar gerekir (döngüde ayrıca 'eksik alan' denmez).
        let cyclic = slots.iter().any(|s| s.is_none()) && !self.ensure_struct_defaults(sid, sp);
        let st = self.structs[sid as usize].clone();
        let mut out = Vec::new();
        let mut missing = Vec::new();
        let mut slots = slots.into_iter();
        for (i, (n, t)) in st.fields.iter().enumerate() {
            let given = if field_named(n) { slots.next().flatten() } else { None };
            out.push(match (given, st.defaults.get(i).cloned().flatten()) {
                (Some(e), _) => e,
                (None, Some(d)) => self.adopt_locals(d),
                _ if n == RESERVED_FIELD => self.reserved_value(t, sp),
                _ => {
                    missing.push(n.clone());
                    Self::mk(EK::Nil, t.clone(), sp)
                }
            });
        }
        if !missing.is_empty() && !cyclic {
            let ex: Vec<String> = names.iter().map(|n| format!("{n}: ...")).collect();
            self.err(
                Diagnostic::error("T065", format!("'{}' oluşturulurken eksik alan: {}", st.name, missing.join(", ")), sp).suggest(format!(
                    "{}({})",
                    st.name,
                    ex.join(", ")
                )),
            );
        }
        if st.bits.is_some() {
            return self.bits_new(sid, out, sp);
        }
        Self::mk(EK::NewStruct(sid, out), Ty::Struct(sid), sp)
    }

    fn construct_variant(&mut self, eid: EnumId, tag: u32, args: &[Arg], sp: Span) -> E {
        let v = self.enums[eid as usize].variants[tag as usize].clone();
        let names: Vec<String> = v.fields.iter().map(|f| f.0.clone()).collect();
        let tys: Vec<Ty> = v.fields.iter().map(|f| f.1.clone()).collect();
        if tys.is_empty() {
            self.err(
                Diagnostic::error("T054", format!("'{}' durumu değer taşımaz; parantezsiz yazın", v.name), sp).suggest(v.name.clone()),
            );
            return Self::mk(EK::NewVariant(eid, tag, vec![]), Ty::Enum(eid), sp);
        }
        for n in args.iter().filter_map(|a| a.name.as_ref()) {
            self.mark_variant_field(eid, &v.name, n);
        }
        let a = self.check_args(&v.name, &names, &tys, args, sp);
        Self::mk(EK::NewVariant(eid, tag, a), Ty::Enum(eid), sp)
    }

    /// Dar sayılarda `enBüyük`, `enKüçük`: sonuç ikisini de kayıpsız alan en dar tipte.
    fn extreme(&mut self, name: &str, a: E, b: E, sp: Span) -> E {
        let items = [a, b];
        let t = self.join_items(&items);
        let u64t = Ty::Num(Num::U64);
        let [a, b] = items.map(|x| {
            let at = x.span;
            let to = if t == u64t { &u64t } else { &Ty::Int };
            self.coerce(x, to, at)
        });
        if t == u64t {
            return self.prelude_call(&format!("_{name}Doğal"), vec![a, b], sp);
        }
        let n = if name == "enBüyük" { Native::EnBuyukTam } else { Native::EnKucukTam };
        let e = Self::mk(EK::Native(n as u16, vec![a, b]), Ty::Int, sp);
        if t == Ty::Int { e } else { Self::mk(EK::Cut(Box::new(e)), t, sp) }
    }

    fn builtin_call(&mut self, name: &str, args: &[Arg], sp: Span, nsp: Span) -> Option<E> {
        match name {
            "yaz" | "yazBitişik" => {
                self.args_positional(args, "yaz");
                let native = if name == "yaz" { Native::Yaz } else { Native::YazBitisik };
                let mut parts = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        parts.push(Self::mk(EK::Str(Rc::from(" ")), Ty::Str, sp));
                    }
                    let e = self.expr(&a.value, None);
                    parts.push(self.to_str(e));
                }
                let arg = match parts.len() {
                    0 => Self::mk(EK::Str(Rc::from("")), Ty::Str, sp),
                    1 => parts.pop().unwrap(),
                    _ => Self::mk(EK::Interp(parts), Ty::Str, sp),
                };
                Some(Self::mk(EK::Native(native as u16, vec![arg]), Ty::Nil, sp))
            }
            "enBüyük" | "enKüçük" => {
                self.args_positional(args, name);
                if args.len() != 2 {
                    self.err(Diagnostic::error("T064", format!("'{name}' 2 argüman alır, {} verildi", args.len()), sp));
                    return Some(Self::mk(EK::Nil, Ty::Unknown, sp));
                }
                let big = Ty::Num(Num::U64);
                let [a, b] = [0, 1].map(|i| {
                    let x = &args[i].value;
                    self.expr(x, matches!(x.kind, ExprKind::Big(_)).then_some(&big))
                });
                if a.ty.is_integer() && b.ty.is_integer() && (a.ty != Ty::Int || b.ty != Ty::Int) {
                    return Some(self.extreme(name, a, b, sp));
                }
                if a.ty == Ty::Money || b.ty == Ty::Money {
                    return Some(self.money_extreme(name, a, b, sp));
                }
                if matches!(a.ty, Ty::Unit(_)) || matches!(b.ty, Ty::Unit(_)) {
                    return Some(self.unit_extreme(name, a, b, sp));
                }
                let int = a.ty == Ty::Int && b.ty == Ty::Int;
                let t = if int { Ty::Int } else { Ty::Float };
                let a = self.coerce_unify(a, &t, args[0].value.span);
                let b = self.coerce_unify(b, &t, args[1].value.span);
                let n = match (name, int) {
                    ("enBüyük", true) => Native::EnBuyukTam,
                    ("enBüyük", false) => Native::EnBuyukOnd,
                    (_, true) => Native::EnKucukTam,
                    _ => Native::EnKucukOnd,
                };
                Some(Self::mk(EK::Native(n as u16, vec![a, b]), t, sp))
            }
            "karekök" if args.len() == 1 && args[0].name.is_none() => {
                let x = self.expr(&args[0].value, Some(&Ty::Float));
                if matches!(x.ty, Ty::Unit(_)) {
                    return Some(self.unit_root(x, sp));
                }
                let x = self.coerce(x, &Ty::Float, args[0].value.span);
                Some(Self::mk(EK::Native(Native::Karekok as u16, vec![x]), Ty::Float, sp))
            }
            _ => {
                let sig = imzalar::global(name)?;
                let owners = imzalar::owner(sig.native);
                if !owners.is_empty() && !owners.contains(&self.modules[self.cur() as usize].name.as_str()) {
                    return None;
                }
                let a = if matches!(sig.native, Native::DosyaParcaOku | Native::DosyaParcaYaz) {
                    let names = ["tampon", "no", "konum", "yol", "\0tampon.baş", "\0tampon.boy"].map(String::from);
                    self.check_args_d(self.cur(), name, &names, &sig.params, &[], &[sig.native == Native::DosyaParcaOku], args, sp)
                } else if matches!(sig.native, Native::UcOku | Native::UcYaz) {
                    let names = ["tampon", "no", "\0tampon.baş", "\0tampon.boy"].map(String::from);
                    self.check_args_d(self.cur(), name, &names, &sig.params, &[], &[sig.native == Native::UcOku], args, sp)
                } else if sig.native == Native::UcProgramOku {
                    let names = ["tampon", "no", "süre", "\0tampon.baş", "\0tampon.boy"].map(String::from);
                    self.check_args_d(self.cur(), name, &names, &sig.params, &[], &[true], args, sp)
                } else {
                    self.check_args(name, &[], &sig.params, args, sp)
                };
                let _ = nsp;
                self.raw_memory |= sig.native == Native::DosyaEsle;
                if crate::guvensiz::is_port(sig.native) {
                    self.raw_memory = true;
                    self.need_claim(&format!("'{name}'"), sp);
                }
                let ret = self.native_ret(sig.native, sig.ret);
                Some(Self::mk(EK::Native(sig.native as u16, a), ret, sp))
            }
        }
    }

    fn method_call(&mut self, obj: &Expr, mname: &Name, args: &[Arg], sp: Span, expect: Option<&Ty>) -> E {
        if let ExprKind::Ident(n) = &obj.kind
            && self.lookup_local(n).is_some_and(|v| v.task.is_some())
        {
            self.probe_task(mname.span);
        }
        if let ExprKind::Ident(n) = &obj.kind
            && let Some(LocalVar { task: Some((ret, ..)), captured, id, result_at, at, .. }) = self.lookup_local(n)
            && mname.text == "sonuç"
            && args.is_empty()
        {
            self.mark_local(n, obj.span, at);
            self.mark(&mname.text, mname.span, crate::notlar::To::Native(Some("görev".into()), mname.text.clone()));
            self.result_read(result_at);
            if captured {
                self.err(
                    Diagnostic::error("T107", format!("'{n}' görevi isimsiz fonksiyonun içinden okunamaz"), sp)
                        .suggest(format!("önce sonucu alın: değişken x = {n}.sonuç()")),
                );
            }
            let g = Self::mk(EK::Local(id), Ty::Int, obj.span);
            return Self::mk(EK::Native(Native::GorevSonuc as u16, vec![g]), ret, sp);
        }
        // `modül.f(...)`, `modül.Yapı(...)` (öneri 002, 4.3).
        if let Some(m) = self.module_alias(obj) {
            let item = self.member(m, mname);
            if item.is_none() {
                for a in args {
                    let _ = self.expr(&a.value, None);
                }
                return Self::mk(EK::Nil, Ty::Unknown, sp);
            }
            if let Some(e) = self.call_item(&mname.text, item, mname.span, args, sp, expect) {
                return e;
            }
            // Modülün küresel değişkeni bir fonksiyon değeri: değer çağrısı.
            let callee = Expr { kind: ExprKind::Field(Box::new(obj.clone()), mname.clone()), span: obj.span.to(mname.span) };
            let f = self.field_expr(obj, mname, callee.span, None);
            return match f.ty.clone() {
                Ty::Func(ft) => {
                    let names: Vec<String> = Vec::new();
                    let a = self.check_args("fonksiyon", &names, &ft.params, args, sp);
                    Self::mk(EK::CallValue(Box::new(f), a), ft.ret.clone(), sp)
                }
                _ => {
                    self.err(Diagnostic::error("T066", format!("'{}' çağrılamaz", mname.text), mname.span));
                    Self::mk(EK::Nil, Ty::Unknown, sp)
                }
            };
        }
        if let Some(g) = self.generic_enum_name(obj) {
            return match self.generic_variant_tag(g, mname) {
                Some(tag) => self.generic_variant(g, tag, Some(args), sp, expect),
                None => Self::mk(EK::Nil, Ty::Unknown, sp),
            };
        }
        // Seçenek durumu oluşturma: Şekil.Daire(2.0)
        if let Some(eid) = self.enum_name(obj) {
            self.probe_enum(eid, mname.span);
            self.mark_variant(eid, mname);
            let en = self.enums[eid as usize].clone();
            return match en.variants.iter().position(|v| v.name == mname.text) {
                Some(tag) => self.construct_variant(eid, tag as u32, args, sp),
                None => {
                    let mut d = Diagnostic::error("T043", format!("'{}' seçeneğinde '{}' durumu yok", en.name, mname.text), mname.span);
                    if let Some(c) = closest(&mname.text, en.variants.iter().map(|v| v.name.as_str())) {
                        d = d.suggest(format!("'{c}' mi demek istediniz?"));
                    }
                    self.err(d);
                    Self::mk(EK::Nil, Ty::Unknown, sp)
                }
            };
        }
        if let Some(sid) = self.data_type_name(obj) {
            self.probe_static(sid, mname);
            return match self.data_static(sid, mname, args, sp) {
                Some(e) => e,
                None => self.data_member(sid, mname, sp),
            };
        }
        if let Some(e) = self.plain_struct_member(obj, mname, sp) {
            for a in args {
                let _ = self.expr(&a.value, None);
            }
            return e;
        }
        self.slice_ok = true;
        let o = self.expr(obj, None);
        if is_slice(&o.ty) {
            return self.slice_method(o, mname, args, sp);
        }
        self.method_call_on(o, mname, args, sp)
    }

    /// Denetlenmiş bir değer üzerinde yöntem çağrısı.
    pub(crate) fn prelude_call(&mut self, name: &str, args: Vec<E>, sp: Span) -> E {
        let Some(Item::Func(f)) = self.prelude_item(name) else { return Self::mk(EK::Nil, Ty::Unknown, sp) };
        let ret = self.sigs[f as usize].ret.clone();
        Self::mk(EK::Call(f, args), ret, sp)
    }

    /// Giriş modülündeki genel fonksiyonun `targs` örneği.
    pub(crate) fn prelude_generic(&mut self, name: &str, targs: Vec<Ty>, sp: Span) -> Option<FuncId> {
        let Some(Item::GenericFn(g)) = self.prelude_item(name) else { return None };
        self.instantiate_fn(g, targs, sp)
    }

    /// Tip içinde yazılan ad yerel bir değişkense: değeri belli `sabit`in değeri, değilse `Some(None)`.
    pub(crate) fn local_const(&self, name: &str) -> Option<Option<i64>> {
        self.ctx.iter().rev().find_map(|c| {
            let v = c.scopes.iter().rev().find_map(|s| s.get(name))?;
            Some(c.lits.get(&v.id).copied())
        })
    }

    pub(crate) fn knows(&self, name: &str) -> bool {
        BUILTIN_TYPES.contains(&name) || self.find(name).is_some()
    }

    /// `m.AD` bu dosyadan görülebiliyor mu; görülmüyorsa tanı verir.
    pub(crate) fn visible(&mut self, m: ModuleId, name: &Name) -> bool {
        self.member(m, name).is_some()
    }

    pub(crate) fn import_of(&self, m: ModuleId, alias: &str) -> Option<ModuleId> {
        self.modules[m as usize].imports.get(alias).map(|r| r.module)
    }

    /// Tam sayı yöntemleri (öneri 009, 4.4). Tanınmayan adda alıcı geri verilir.
    fn number_method(&mut self, o: E, mname: &Name, args: &[Arg], sp: Span) -> Result<E, E> {
        let (name, ty) = (mname.text.as_str(), o.ty.clone());
        let n = match ty {
            Ty::Num(n) => Some(n),
            _ => None,
        };
        let params: &[Ty] = match name {
            "sarmalıKaydır" | "bitDöndürSola" | "bitDöndürSağa" => &[Ty::Int],
            "sarmalıTopla" | "sarmalıÇıkar" | "sarmalıÇarp" | "doyumluTopla" | "doyumluÇıkar" => std::slice::from_ref(&ty),
            "onaltılı" | "ikili" if !args.is_empty() => &[Ty::Int],
            "ondalık" if n != Some(Num::U64) => return Err(o),
            _ if imzalar::INT_METHODS.contains(&name)
                && imzalar::method(&ty, name).is_none()
                && imzalar::method(&Ty::Int, name).is_none()
                || name == "ondalık" =>
            {
                &[]
            }
            _ => return Err(o),
        };
        let mut a = self.check_args(name, &[], params, args, sp);
        a.truncate(params.len());
        let o = match self.int_method(o, name, &mut a, sp) {
            Ok(e) => return Ok(e),
            Err(o) => o,
        };
        if name == "ondalık" {
            return Ok(self.prelude_call("_ondalıkDoğal", vec![o], sp));
        }
        let genis = !matches!(name, "onaltılı" | "ikili");
        if genis && !self.width_known(&o) {
            return Ok(Self::mk(EK::Nil, Ty::Unknown, sp));
        }
        let int = |v: i64| Self::mk(EK::Int(v), Ty::Int, sp);
        let u64t = Ty::Num(Num::U64);
        if name.starts_with("doyumlu") {
            let mut v = vec![o, a.remove(0)];
            if ty == u64t {
                return Ok(self.prelude_call(&format!("_{name}Doğal"), v, sp));
            }
            let (lo, hi) = int_range(&ty).unwrap();
            v.extend([int(lo as i64), int(hi as i64)]);
            let e = self.prelude_call(&format!("_{name}"), v, sp);
            return Ok(self.cut(e, &ty));
        }
        // Bitler sıfırla genişletilir: tam8 -1 → 0xff.
        let boy = n.map_or(64, |n| n.bits()) as i64;
        let bits = match n {
            Some(k) if k.signed() => {
                let u = [Num::U8, Num::U16, Num::U32].into_iter().find(|u| u.bits() == k.bits()).unwrap();
                self.cut(o, &Ty::Num(u))
            }
            _ => o,
        };
        let bits = Self::mk(EK::Cut(Box::new(bits)), u64t.clone(), sp);
        Ok(match name {
            "birSayısı" => self.prelude_call("_birSayısı", vec![bits], sp),
            "baştakiSıfır" | "sondakiSıfır" => self.prelude_call(&format!("_{name}"), vec![bits, int(boy)], sp),
            "onaltılı" | "ikili" => {
                let min = a.pop().unwrap_or_else(|| int(1));
                self.prelude_call("_tabanda", vec![bits, int(if name == "ikili" { 1 } else { 4 }), min], sp)
            }
            "baytlarıÇevir" => {
                let e = self.prelude_call("_baytlarıÇevir", vec![bits, int(boy)], sp);
                Self::mk(EK::Cut(Box::new(e)), ty, sp)
            }
            // Miktar yazılmamış; tanı verildi.
            _ if a.is_empty() => Self::nothing(sp),
            _ if matches!(a[0].kind, EK::Int(_)) => {
                // Yazılı miktar (özet, şifre): işlev çağrılmaz.
                let EK::Int(k) = a[0].kind else { unreachable!() };
                let left = if name == "bitDöndürSağa" { k.rem_euclid(boy).wrapping_neg() } else { k }.rem_euclid(boy);
                if left == 0 {
                    return Ok(Self::mk(EK::Cut(Box::new(bits)), ty, sp));
                }
                // İki kez okunur: değişken değilse önce hesaplanır. Yerel üretici bu biçimi tek komuta çevirir (`yerel/dar.rs`).
                let mut root = &bits;
                while let EK::Cut(x) = &root.kind {
                    root = x;
                }
                let (first, x) = if matches!(root.kind, EK::Local(_)) {
                    (None, bits)
                } else {
                    let t = self.new_local();
                    let raw = n
                        .map_or(u64t.clone(), |n| Ty::Num([Num::U8, Num::U16, Num::U32, Num::U64][n.bits().trailing_zeros() as usize - 3]));
                    (Some(S::Let(t, bits)), Self::mk(EK::Cut(Box::new(Self::mk(EK::Local(t), raw, sp))), u64t.clone(), sp))
                };
                let part = |op, by| Self::mk(EK::Bin(op, Box::new(x.clone()), Box::new(int(by))), u64t.clone(), sp);
                let e = EK::Bin(IrBin::BitOr, Box::new(part(IrBin::ShlW, left)), Box::new(part(IrBin::ShrU, boy - left)));
                let e = Self::mk(EK::Cut(Box::new(Self::mk(e, u64t.clone(), sp))), ty.clone(), sp);
                match first {
                    Some(s) => Self::mk(EK::Seq(vec![s], Box::new(e)), ty, sp),
                    None => e,
                }
            }
            _ => {
                let mut k = a.remove(0);
                if name == "bitDöndürSağa" {
                    // -(n % boy): en küçük `tam`da da taşmaz.
                    let m = Self::mk(EK::Bin(IrBin::ModInt, Box::new(k), Box::new(int(boy))), Ty::Int, sp);
                    k = Self::mk(EK::Unary(IrUn::NegInt, Box::new(m)), Ty::Int, sp);
                }
                let e = self.prelude_call("_bitDöndür", vec![bits, k, int(boy)], sp);
                Self::mk(EK::Cut(Box::new(e)), ty, sp)
            }
        })
    }

    pub(crate) fn method_call_on(&mut self, mut o: E, mname: &Name, args: &[Arg], sp: Span) -> E {
        self.probe_members(&o.ty, mname.span);
        self.mark_method(&o.ty, mname);
        if matches!(o.ty, Ty::Device(_)) {
            return self.device_method(o, mname, args, sp);
        }
        let mut oty = o.ty.clone();
        // Genel Hata da HataTürü gibi okunur: h.mesaj() (alan h.mesaj da geçerli).
        if oty == Ty::Struct(HATA_STRUCT) && args.is_empty() {
            match mname.text.as_str() {
                "mesaj" => return Self::mk(EK::Field(Box::new(o), 0), Ty::Str, sp),
                // Sarılmış alt hata (`sarar` durumunun taşıdığı), Hata'ya çevrilmiş.
                "neden" => return Self::mk(EK::Field(Box::new(o), 2), Ty::Optional(Rc::new(Ty::Struct(HATA_STRUCT))), sp),
                // Hata dönüş izi metni (fırlatıldığı yer + dene satırları).
                "iz" => return Self::mk(EK::Native(Native::HataIzi as u16, vec![o]), Ty::Str, sp),
                _ => {}
            }
        }
        // Her hata tipinde: hata dönüş izi (kullanıcının kendi 'iz' yöntemi yoksa).
        if mname.text == "iz" && args.is_empty() && self.is_error_type(&oty) {
            let own = match &oty {
                Ty::Struct(sid) => self.structs[*sid as usize].methods.iter().any(|(n, _)| n == "iz"),
                Ty::Enum(eid) => self.enums[*eid as usize].methods.iter().any(|(n, _)| n == "iz"),
                _ => false,
            };
            if !own {
                return Self::mk(EK::Native(Native::HataIzi as u16, vec![o]), Ty::Str, sp);
            }
        }
        if matches!(oty, Ty::Bits(..)) && mname.text == "sayı" {
            self.check_args("sayı", &[], &[], args, sp);
            return self.bits_number(o, sp);
        }
        if matches!(oty, Ty::Bits(..)) && mname.text == "kopya" {
            self.check_args("kopya", &[], &[], args, sp);
            return Self::mk(EK::Recast(Box::new(o)), oty, sp);
        }
        if oty == Ty::Str && mname.text == "para" {
            self.check_args("para", &[], &[], args, sp);
            return self.prelude_call("_paraOku", vec![o], sp);
        }
        if oty == Ty::Str && mname.text == "tam" && !args.is_empty() {
            let mut a = self.check_args("tam", &[], &[Ty::Int], args, sp);
            a.truncate(1);
            a.insert(0, o);
            return self.prelude_call("_tabandan", a, sp);
        }
        o = match self.to_bytes(o, mname, args, sp) {
            Ok(e) => return e,
            Err(o) => o,
        };
        if self.param_of(&oty).is_some() {
            return self.param_method(o, mname, args, sp);
        }
        if let Ty::Array(t, _) = &oty {
            match mname.text.as_str() {
                "içerir" | "bul" => self.need(&t.clone(), Need::Eq, &format!("'{}'", mname.text), mname.span),
                "sırala" if args.is_empty() && self.param_of(t).is_some() => {
                    self.need(&t.clone(), Need::Ord, "'sırala'", mname.span);
                    let e = Self::mk(EK::Native(Native::DiziSirala as u16, vec![o]), Ty::Nil, sp);
                    self.check_native_receiver(&e);
                    return e;
                }
                _ => {}
            }
        }
        // Kullanıcı tanımlı yöntemler
        let user_method = match &oty {
            Ty::Struct(sid) | Ty::Bits(sid, _) => self.structs[*sid as usize].methods.iter().find(|(n, _)| *n == mname.text).map(|m| m.1),
            Ty::Enum(eid) => self.enums[*eid as usize].methods.iter().find(|(n, _)| *n == mname.text).map(|m| m.1),
            _ => None,
        };
        if let Some(fid) = user_method {
            let s = self.sigs[fid as usize].clone();
            if !self.method_visible(&oty, &mname.text, &s) {
                let mn = self.modules[s.module as usize].name.clone();
                self.err(
                    Diagnostic::error("A006", format!("'{}' yöntemi {mn} modülünde gizli", mname.text), mname.span)
                        .label("gizli yöntem")
                        .suggest(format!("dışa açmak için {mn} içinde yöntemin başına 'açık' yazın")),
                );
                return Self::mk(EK::Nil, Ty::Unknown, sp);
            }
            if s.unsafe_ {
                self.need_claim(&format!("'{}' çağrısı", mname.text), sp);
            }
            // İlk parametre `öz` (alıcı) ise argümanlardan düşülür. `öz`süz yöntemde T012 tanımda verilir;
            // çağrı yazılan parametrelere göre denetlenir, alıcı geçmez (A8: eskiden burada çöküyordu).
            let skip = usize::from(s.param_names.first().is_some_and(|n| n == "öz"));
            self.mark_args(fid, args);
            let inout = s.inout.get(skip..).unwrap_or(&[]);
            let a = self.check_args_d(s.module, &s.name, &s.param_names[skip..], &s.params[skip..], &s.defaults[skip..], inout, args, sp);
            if skip == 0 {
                return Self::mk(EK::Call(fid, a), s.ret, sp);
            }
            if s.inout.first().copied().unwrap_or(false) {
                self.require_mutable(&o, o.span, Mut::Receiver(mname.text.clone()));
                let mut places = vec![(&o, o.span)];
                places.extend(a.iter().zip(inout).filter(|(_, b)| **b).map(|(e, _)| (e, e.span)));
                self.check_inout_overlap(&places);
            }
            let o = if self.moved.contains(&(fid, 0)) { self.move_here(o) } else { o };
            let mut all = vec![o];
            all.extend(a);
            return Self::mk(EK::Call(fid, all), s.ret, sp);
        }
        // Fonksiyon tipli alan: n.işlem(3)
        if let Ty::Struct(sid) = &oty {
            let st = &self.structs[*sid as usize];
            if let Some(i) = st.fields.iter().position(|(n, _)| *n == mname.text) {
                if let Ty::Func(ft) = st.fields[i].1.clone() {
                    let f = Self::mk(EK::Field(Box::new(o), i as u32), Ty::Func(ft.clone()), mname.span);
                    let a = self.check_args(&mname.text, &[], &ft.params, args, sp);
                    return Self::mk(EK::CallValue(Box::new(f), a), ft.ret.clone(), sp);
                }
            }
        }
        if let Ty::Iface(iid) = &oty {
            let ifc = self.ifaces[*iid as usize].clone();
            if let Some(mi) = ifc.methods.iter().position(|(n, _)| *n == mname.text) {
                let ft = ifc.methods[mi].1.clone();
                let a = self.check_args(&mname.text, &[], &ft.params, args, sp);
                if ifc.mutating.get(mi).copied().unwrap_or(false) {
                    self.require_mutable(&o, o.span, Mut::Receiver(mname.text.clone()));
                }
                return Self::mk(EK::CallIface(Box::new(o), *iid, mi as u32, a), ft.ret.clone(), sp);
            }
        }
        if let Ty::Optional(_) = &oty {
            let d = Diagnostic::error("T031", format!("'yok' olabilen değer üzerinde '{}' çağrılamaz", mname.text), o.span)
                .suggest("önce kontrol edin (eğer x != yok ise) ya da varsayılan verin (x ?? ...)");
            self.err(self.forgotten(&o, d));
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        if oty.is_unknown() {
            for a in args {
                let _ = self.expr(&a.value, None);
            }
            return Self::mk(EK::Nil, Ty::Unknown, sp);
        }
        o = match self.fixed_method(o, mname, args, sp) {
            Ok(e) => return e,
            Err(o) => o,
        };
        // Geri çağrı alan dizi yöntemleri
        if let Ty::Array(t, _) = &oty {
            let t = (**t).clone();
            if let Some(e) = self.array_hof(&o, &t, mname, args, sp) {
                self.check_native_receiver(&e);
                return e;
            }
        }
        if oty.is_integer() && mname.text != "metin" {
            match self.number_method(o, mname, args, sp) {
                Ok(e) => return e,
                // Kalanlar `tam`ın yöntemleridir (`mutlak`, `üs`…); dar sayı ona örtük geçer.
                Err(x) if oty != Ty::Num(Num::U64) => {
                    o = if imzalar::method(&Ty::Int, &mname.text).is_some() { self.coerce(x, &Ty::Int, sp) } else { x };
                    oty = o.ty.clone();
                }
                Err(x) => o = x,
            }
        }
        if matches!(&oty, Ty::Unit(_)) || matches!(&oty, Ty::Array(x, _) if matches!(**x, Ty::Unit(_))) {
            match self.unit_method(o, mname, args, sp) {
                Ok(e) => return e,
                Err(x) => o = x,
            }
        }
        if oty == Ty::Money || matches!(&oty, Ty::Array(x, _) if **x == Ty::Money) {
            match self.money_method(o, mname, args, sp) {
                Ok(e) => return e,
                Err(x) => o = x,
            }
        }
        if oty == Ty::array(Ty::Num(Num::U64)) && mname.text == "toplam" && args.is_empty() {
            return self.prelude_call("_toplamDoğal", vec![o], sp);
        }
        if oty == Ty::Float && mname.text == "yakınMı" {
            return self.is_near(o, args, sp);
        }
        // Her sayı tipinde `ondalık()` vardır (öneri 028): genel gövde hepsiyle örneklenir.
        if oty == Ty::Float && mname.text == "ondalık" && args.is_empty() {
            return o;
        }
        if let Ty::Array(t, 0) = &oty
            && args.is_empty()
            && self.param_of(t).is_some()
            && matches!(mname.text.as_str(), "enBüyük" | "enKüçük" | "ortalama")
        {
            let t = (**t).clone();
            self.need(&t, Need::Number, &format!("'{}'", mname.text), mname.span);
            let ret = if mname.text == "ortalama" { Ty::Float } else { t };
            return Self::mk(EK::Native(Native::DiziIlk as u16, vec![o]), ret, sp);
        }
        if let Ty::Array(t, 0) = &oty
            && args.is_empty()
            && (t.is_integer() || **t == Ty::Float)
        {
            let name = match mname.text.as_str() {
                "enBüyük" => "_enBüyüğü",
                "enKüçük" => "_enKüçüğü",
                "ortalama" if **t == Ty::Num(Num::U64) => "_ortalamaDoğal",
                _ => "",
            };
            if name == "_ortalamaDoğal" || !name.is_empty() && **t == Ty::Float {
                return self.prelude_call(&format!("{name}{}", if **t == Ty::Float { "Ondalık" } else { "" }), vec![o], sp);
            }
            if !name.is_empty() {
                let (t, ret) = (vec![(**t).clone()], (**t).clone());
                let f = self.prelude_generic(name, t, sp).unwrap_or(0);
                return Self::mk(EK::Call(f, vec![o]), ret, sp);
            }
        }
        if let Some(sig) = imzalar::method(&oty, &mname.text) {
            let a = self.check_args(&mname.text, &[], &sig.params, args, sp);
            let (o, sig, a) = self.fill_receiver(o, mname, sig, a);
            let mut all = vec![o];
            all.extend(a);
            if sig.native == Native::DiziOrtalama {
                all.push(Self::mk(EK::Bool(oty == Ty::array(Ty::Float)), Ty::Bool, sp));
            }
            let ret = self.native_ret(sig.native, sig.ret);
            let e = Self::mk(EK::Native(sig.native as u16, all), ret, sp);
            self.check_native_receiver(&e);
            return e;
        }
        if let Ty::Struct(id) = &oty
            && let Some(e) = self.needs_layout(*id, mname, sp)
        {
            return e;
        }
        // Bulunamadı: öneri üret.
        let tn = self.tn(&oty);
        let mut cands: Vec<String> = imzalar::method_names(&oty).iter().map(|s| s.to_string()).collect();
        match &oty {
            Ty::Struct(sid) | Ty::Bits(sid, _) => cands.extend(self.structs[*sid as usize].methods.iter().map(|m| m.0.clone())),
            Ty::Enum(eid) => cands.extend(self.enums[*eid as usize].methods.iter().map(|m| m.0.clone())),
            Ty::Iface(iid) => cands.extend(self.ifaces[*iid as usize].methods.iter().map(|m| m.0.clone())),
            _ => {}
        }
        let mut d = Diagnostic::error("T067", format!("'{tn}' tipinin '{}' yöntemi yok", mname.text), mname.span);
        if self.result_parts(&oty).is_some() {
            d = d
                .note("bu değer hata döndürebilen bir işlemin sonucu (Sonuç); önce açılmalı")
                .suggest(format!("dene f(...).{}(...) — ya da: (f(...) yakala h => ...).{}(...)", mname.text, mname.text));
        } else if let Some(h) = crate::yabanci::method_hints(&mname.text).iter().find(|h| cands.iter().any(|c| c == *h)) {
            d = d.suggest(format!("Entobi'de bunun karşılığı: .{h}(...)")).fix(mname.span, *h);
        } else if let Some(h) = crate::yabanci::hint(&mname.text) {
            d = d.suggest(format!("Entobi'de bunun karşılığı: {h}"));
        } else if let Some(c) = closest(&mname.text, cands.iter().map(|s| s.as_str())) {
            d = d.suggest(format!("'{c}' mi demek istediniz?"));
        } else if mname.text == "sırala" {
            d = d.note("sıralama için öğeler tam, ondalık ya da metin olmalı; aksi halde karşılaştırma fonksiyonu verin");
        }
        self.err(d);
        for a in args {
            let _ = self.expr(&a.value, None);
        }
        Self::mk(EK::Nil, Ty::Unknown, sp)
    }

    /// Alıcının öğe tipi eksikse (`[[]].bul([1])`, `[:].içerir(k)`) argümanlar tamamlar.
    fn fill_receiver(&mut self, o: E, name: &Name, sig: imzalar::Sig, args: Vec<E>) -> (E, imzalar::Sig, Vec<E>) {
        if !contains_unknown(&o.ty) {
            return (o, sig, args);
        }
        let mut full = o.ty.clone();
        for (p, a) in sig.params.iter().zip(&args) {
            let whole = match &o.ty {
                _ if *p == o.ty => a.ty.clone(),
                Ty::Array(t, _) if *p == **t => Ty::array(a.ty.clone()),
                Ty::Map(k, _) if *p == **k => Ty::map(a.ty.clone(), Ty::Unknown),
                _ => continue,
            };
            full = fill(&full, &whole).unwrap_or(full);
        }
        let Some(sig) = imzalar::method(&full, &name.text).filter(|_| full != o.ty) else { return (o, sig, args) };
        let sp = o.span;
        let o = self.coerce(o, &full, sp);
        let args = args.into_iter().zip(&sig.params).map(|(a, t)| self.coerce_item(a, t)).collect();
        (o, sig, args)
    }

    /// dönüştür, süz, varMı, hepsiMi, indirge, herBiri, sırala(fonksiyon)
    fn array_hof(&mut self, o: &E, t: &Ty, mname: &Name, args: &[Arg], sp: Span) -> Option<E> {
        let m = mname.text.as_str();
        // Alıcının öğe tipi eksikse (`[].süz(...)`, `[[]].dönüştür(...)`) geri çağrının parametresi tamamlar.
        let fits = |a: &Ty, b: &Ty| a == b || contains_unknown(&Ty::array(b.clone())) && fill(b, a).as_ref() == Some(a);
        let filled = |c: &mut Checker, f: &E, i: usize| -> (E, Ty) {
            match &f.ty {
                Ty::Func(ft) if ft.params[i] != *t => {
                    let to = Ty::array(ft.params[i].clone());
                    (c.coerce(o.clone(), &to, o.span), ft.params[i].clone())
                }
                _ => (o.clone(), t.clone()),
            }
        };
        let expect_fn = |params: Vec<Ty>, ret: Ty| Ty::func(params, ret);
        let one_fn_arg = |c: &mut Checker, want_params: Vec<Ty>, ret_hint: Option<Ty>| -> Option<E> {
            if args.len() != 1 {
                c.err(Diagnostic::error("T064", format!("'{m}' 1 argüman (fonksiyon) alır, {} verildi", args.len()), sp));
                return None;
            }
            let hint = ret_hint.or(is_short(&args[0].value).then_some(Ty::Unknown)).map(|r| expect_fn(want_params.clone(), r));
            let f = c.expr(&args[0].value, hint.as_ref());
            match &f.ty {
                Ty::Func(ft) if ft.params.len() == want_params.len() && ft.params.iter().zip(&want_params).all(|(a, b)| fits(a, b)) => {
                    Some(f)
                }
                Ty::Unknown => None,
                other => {
                    let (got, want) = (c.tn(other), c.tn(&expect_fn(want_params, Ty::Unknown)));
                    c.err(
                        Diagnostic::error("T068", format!("'{m}' yöntemine uygun fonksiyon verilmedi"), args[0].value.span)
                            .label(format!("'{got}' verildi"))
                            .note(format!("beklenen biçim: {}", want.replace(" -> ?", " -> ..."))),
                    );
                    None
                }
            }
        };
        // Hata verildi; "yöntemi yok" ayrıca söylenmesin.
        let bad = Some(Self::mk(EK::Nil, Ty::Unknown, sp));
        let r = match m {
            "dönüştür" => {
                let Some(f) = one_fn_arg(self, vec![t.clone()], None) else { return bad };
                let Ty::Func(ft) = f.ty.clone() else { return None };
                Self::mk(EK::Native(Native::DiziDonustur as u16, vec![filled(self, &f, 0).0, f]), Ty::array(ft.ret.clone()), sp)
            }
            "süz" | "varMı" | "hepsiMi" => {
                let Some(f) = one_fn_arg(self, vec![t.clone()], Some(Ty::Bool)) else { return bad };
                if let Ty::Func(ft) = &f.ty {
                    if ft.ret != Ty::Bool {
                        self.err(Diagnostic::error("T068", format!("'{m}' için fonksiyon mantık döndürmeli"), args[0].value.span));
                    }
                }
                let (o, t) = filled(self, &f, 0);
                let (n, ty) = match m {
                    "varMı" => (Native::DiziVarMi, Ty::Bool),
                    "hepsiMi" => (Native::DiziHepsiMi, Ty::Bool),
                    _ => (Native::DiziSuz, Ty::array(t)),
                };
                Self::mk(EK::Native(n as u16, vec![o, f]), ty, sp)
            }
            "herBiri" => {
                let Some(f) = one_fn_arg(self, vec![t.clone()], args.first().is_some_and(|a| is_short(&a.value)).then_some(Ty::Nil)) else {
                    return bad;
                };
                Self::mk(EK::Native(Native::DiziHerBiri as u16, vec![filled(self, &f, 0).0, f]), Ty::Nil, sp)
            }
            "sırala" if args.len() == 1 => {
                let Some(f) = one_fn_arg(self, vec![t.clone(), t.clone()], Some(Ty::Bool)) else { return bad };
                if let Ty::Func(ft) = &f.ty {
                    if ft.ret != Ty::Bool {
                        self.err(
                            Diagnostic::error("T068", "'sırala' için fonksiyon mantık döndürmeli", args[0].value.span)
                                .note("fonksiyon, a b'den önce gelecekse doğru döndürmeli"),
                        );
                    }
                }
                Self::mk(EK::Native(Native::DiziSiralaFn as u16, vec![filled(self, &f, 0).0, f]), Ty::Nil, sp)
            }
            "indirge" => {
                if args.len() != 2 {
                    self.err(
                        Diagnostic::error("T064", format!("'indirge' 2 argüman alır (başlangıç, fonksiyon), {} verildi", args.len()), sp)
                            .suggest("örnek: d.indirge(0, (t, x) => t + x)"),
                    );
                    return Some(Self::mk(EK::Nil, Ty::Unknown, sp));
                }
                let init = self.expr(&args[0].value, None);
                let acc = init.ty.clone();
                self.acc_lambda_ok = matches!(args[1].value.kind, ExprKind::Lambda(_));
                // `yok` ile başlayan birikimin tipi belli değildir.
                let start = if acc == Ty::Nil { Ty::Unknown } else { acc.clone() };
                let short = is_short(&args[1].value).then(|| expect_fn(vec![start.clone(), t.clone()], start));
                let errors = self.errors.len();
                let f = self.expr(&args[1].value, short.as_ref());
                if short.is_some()
                    && self.errors.len() > errors
                    && let Some(e) = self.errors.last_mut().filter(|e| e.code == "T002")
                {
                    e.suggestion = Some(if acc == Ty::Int && *t == Ty::Float {
                        "birikimin tipi başlangıç değerininkidir; ondalık toplamak için 0.0 ile başlayın".into()
                    } else {
                        "birikimin tipi başlangıç değerininkidir; başka tip gerekiyorsa uzun biçimi yazın: fonksiyon(t: ..., x: ...) -> ..."
                            .into()
                    });
                }
                self.acc_lambda_ok = false;
                match &f.ty {
                    // Öğe geri çağrıya çevrilmeden gider ve her sonuç bir sonraki biriktiricidir: tipler birebir aynı olmalı.
                    Ty::Func(ft)
                        if ft.params.len() == 2
                            && self.assignable(&acc, &ft.params[0])
                            && ft.ret == ft.params[0]
                            && fits(&ft.params[1], t) =>
                    {
                        let ret = ft.ret.clone();
                        let init = self.coerce(init, &ret, args[0].value.span);
                        Self::mk(EK::Native(Native::DiziIndirge as u16, vec![filled(self, &f, 1).0, init, f]), ret, sp)
                    }
                    Ty::Unknown => Self::mk(EK::Nil, Ty::Unknown, sp),
                    other => {
                        let (got, a, e) = (self.tn(other), self.tn(&acc), self.tn(t));
                        self.err(
                            Diagnostic::error("T068", "'indirge' yöntemine uygun fonksiyon verilmedi", args[1].value.span)
                                .label(format!("'{got}' verildi"))
                                .note(format!("beklenen biçim: fonksiyon(toplam: {a}, öğe: {e}) -> {a}")),
                        );
                        Self::mk(EK::Nil, Ty::Unknown, sp)
                    }
                }
            }
            _ => return None,
        };
        Some(r)
    }
}

impl Default for Checker {
    fn default() -> Self {
        Self::new()
    }
}

fn strip_paren(e: &Expr) -> &Expr {
    if let ExprKind::Paren(x) = &e.kind { strip_paren(x) } else { e }
}

/// Tip yazımında bu adlardan biri geçiyor mu?
fn mentions(t: &TypeExpr, names: &[&str]) -> bool {
    match t {
        TypeExpr::Unit(..) | TypeExpr::Bits(..) | TypeExpr::Len(..) => false,
        TypeExpr::Named(n) => names.contains(&n.text.as_str()),
        TypeExpr::Generic(_, xs, _) => xs.iter().any(|x| mentions(x, names)),
        TypeExpr::Func(ps, r, _) => ps.iter().any(|x| mentions(x, names)) || r.as_ref().is_some_and(|x| mentions(x, names)),
        TypeExpr::Big(x, _) | TypeExpr::Optional(x, _) => mentions(x, names),
    }
}

/// `(x) => ifade` mi?
fn is_short(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Lambda(d) if d.short)
}

pub(crate) fn op_is_compare(op: BinOp) -> bool {
    matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
}

/// Blok her yolda döndürüyor/fırlatıyor mu?
pub fn returns(b: &[S]) -> bool {
    b.iter().any(stmt_returns)
}

fn stmt_returns(s: &S) -> bool {
    match s {
        S::Return(_) => true,
        S::Expr(e) => e.ty == Ty::Never,
        S::If(brs, Some(els)) => brs.iter().all(|(_, b)| returns(b)) && returns(els),
        S::Loop(_, stops) => !stops,
        S::Block(b) => returns(b),
        S::Match { arms, default, exhaustive, .. } => {
            *exhaustive && arms.iter().all(|(_, b)| returns(b)) && default.as_ref().is_none_or(|d| returns(d))
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Fonksiyon gövdelerinde serbest kalan adlar (sözdizimsel kapsam analizi)
//
// Bir fonksiyon (ya da isimsiz fonksiyon) içinde tanımlanmadan kullanılan bir ad,
// dış düzeydeki bir değişkene işaret ediyor olabilir; en dış düzeyde bu adla
// tanımlanan değişken küresel olmalıdır. Parametreler, yereller, döngü
// değişkenleri ve kalıp bağlamaları ayıklanır.
// ---------------------------------------------------------------------------

type Scopes = Vec<HashSet<String>>;

/// `inside`: bir fonksiyon gövdesindeyiz (adlar kayda değer). `sc`: o fonksiyonun kapsamları.
fn names_in_fns(s: &Stmt, inside: bool, out: &mut HashSet<String>) {
    let mut sc: Scopes = Vec::new();
    fv_stmt(s, inside, &mut sc, out);
}

fn bind(sc: &mut Scopes, inside: bool, name: &str) {
    if inside {
        if let Some(top) = sc.last_mut() {
            top.insert(name.to_string());
        }
    }
}

fn fv_block(b: &Block, inside: bool, sc: &mut Scopes, out: &mut HashSet<String>, binds: &[&str]) {
    sc.push(HashSet::new());
    for n in binds {
        bind(sc, inside, n);
    }
    for s in b {
        fv_stmt(s, inside, sc, out);
    }
    sc.pop();
}

/// Yeni fonksiyon gövdesi: `nested` ise dış kapsamlar görünür kalır (kapanış).
fn fv_fn(d: &FnDecl, inside: bool, sc: &mut Scopes, out: &mut HashSet<String>, self_param: bool) {
    // Varsayılan değerler yerel ad görmez: içlerindeki adlar küresel olmalıdır.
    for p in &d.params {
        if let Some(def) = &p.default {
            let mut fresh: Scopes = vec![HashSet::new()];
            fv_expr(def, true, &mut fresh, out);
        }
    }
    let mut params: Vec<&str> = d.params.iter().map(|p| p.name.text.as_str()).collect();
    if self_param {
        params.push("öz");
    }
    if inside {
        fv_block(&d.body, true, sc, out, &params);
    } else {
        let mut fresh: Scopes = Vec::new();
        fv_block(&d.body, true, &mut fresh, out, &params);
    }
}

/// Fonksiyon gövdesinde yazılan yerin kökü (`fn_writes`). Yerel ad da işaretlenir: fazlası yalnız bilgiyi azaltır.
fn fv_write(place: &Expr, inside: bool, out: &mut HashSet<String>) {
    if inside && let Some(n) = root_name(place) {
        out.insert(format!("={n}"));
    }
}

fn fv_stmt(s: &Stmt, inside: bool, sc: &mut Scopes, out: &mut HashSet<String>) {
    match s {
        Stmt::Let { name, init, inout, .. } => {
            if *inout {
                fv_write(init, inside, out);
            }
            fv_expr(init, inside, sc, out);
            bind(sc, inside, &name.text);
        }
        Stmt::Assign { target, value, .. } => {
            fv_write(target, inside, out);
            fv_expr(target, inside, sc, out);
            fv_expr(value, inside, sc, out);
        }
        Stmt::Expr(e) | Stmt::Throw(e, _) | Stmt::Give(e) | Stmt::Contract { cond: e, .. } => fv_expr(e, inside, sc, out),
        Stmt::Return(e, _) => {
            if let Some(e) = e {
                fv_expr(e, inside, sc, out);
            }
        }
        Stmt::If { branches, otherwise, .. } => {
            for (c, b) in branches {
                fv_expr(c, inside, sc, out);
                fv_block(b, inside, sc, out, &[]);
            }
            if let Some(b) = otherwise {
                fv_block(b, inside, sc, out, &[]);
            }
        }
        Stmt::While { cond, body, .. } => {
            fv_expr(cond, inside, sc, out);
            fv_block(body, inside, sc, out, &[]);
        }
        Stmt::Loop { body, .. } => fv_block(body, inside, sc, out, &[]),
        Stmt::For { index, var, iter, body, inout, .. } => {
            if *inout {
                fv_write(iter, inside, out);
            }
            fv_expr(iter, inside, sc, out);
            let mut b = vec![var.text.as_str()];
            if let Some(i) = index {
                b.push(i.text.as_str());
            }
            fv_block(body, inside, sc, out, &b);
        }
        Stmt::Fn(d) => {
            // İç fonksiyon dış kapsamı görür; en dış düzeydeki fonksiyon görmez.
            bind(sc, inside, &d.name.text);
            fv_fn(d, inside, sc, out, false);
        }
        Stmt::Struct(d) => {
            for m in &d.methods {
                fv_fn(m, false, sc, out, true);
            }
            for f in &d.fields {
                if let Some(e) = &f.default {
                    let mut fresh: Scopes = vec![HashSet::new()];
                    fv_expr(e, true, &mut fresh, out);
                }
            }
        }
        Stmt::Enum(d) => {
            for m in &d.methods {
                fv_fn(m, false, sc, out, true);
            }
        }
        Stmt::Match { subject, arms, default, .. } => {
            fv_expr(subject, inside, sc, out);
            for a in arms {
                let mut b: Vec<&str> = Vec::new();
                for p in &a.patterns {
                    match p {
                        Pattern::Variant { bindings, .. } => b.extend(bindings.iter().map(|n| n.text.as_str())),
                        Pattern::Lit(e) => fv_expr(e, inside, sc, out),
                        Pattern::Range(x, y, _) => {
                            fv_expr(x, inside, sc, out);
                            fv_expr(y, inside, sc, out);
                        }
                    }
                }
                fv_block(&a.body, inside, sc, out, &b);
            }
            if let Some(b) = default {
                fv_block(b, inside, sc, out, &[]);
            }
        }
        Stmt::Try { body, var, handler, .. } => {
            fv_block(body, inside, sc, out, &[]);
            let b: Vec<&str> = var.iter().map(|v| v.text.as_str()).collect();
            fv_block(handler, inside, sc, out, &b);
        }
        Stmt::Break(_) | Stmt::Continue(_) | Stmt::Interface(_) | Stmt::Import { .. } => {}
    }
}

/// İfadedeki serbest adlar, sıralı.
pub(crate) fn free_names(e: &Expr) -> Vec<String> {
    let mut out = HashSet::new();
    fv_expr(e, true, &mut Vec::new(), &mut out);
    let mut v: Vec<String> = out.into_iter().filter(|n| !n.starts_with('=')).collect();
    v.sort();
    v
}

pub(crate) struct Hidden(Vec<HashMap<String, LocalVar>>, Levels);

fn fv_expr(e: &Expr, inside: bool, sc: &mut Scopes, out: &mut HashSet<String>) {
    match &e.kind {
        ExprKind::Ident(n) => {
            if inside && !sc.iter().any(|s| s.contains(n)) {
                out.insert(n.clone());
            }
        }
        ExprKind::Interp(parts) => {
            for p in parts {
                if let InterpPart::Expr(x) = p {
                    fv_expr(x, inside, sc, out);
                }
            }
        }
        ExprKind::Array(items) => {
            for x in items {
                fv_expr(x, inside, sc, out);
            }
        }
        ExprKind::Fill(a, b) => {
            fv_expr(a, inside, sc, out);
            fv_expr(b, inside, sc, out);
        }
        ExprKind::Map(pairs) => {
            for (k, v) in pairs {
                fv_expr(k, inside, sc, out);
                fv_expr(v, inside, sc, out);
            }
        }
        ExprKind::Unary(_, x)
        | ExprKind::Paren(x)
        | ExprKind::TypeArgs(x, _)
        | ExprKind::Quantity(x, _)
        | ExprKind::Field(x, _)
        | ExprKind::Try(x)
        | ExprKind::Move(x)
        | ExprKind::Unsafe(_, x) => fv_expr(x, inside, sc, out),
        ExprKind::Memory(_, args) | ExprKind::Device(_, args) => args.iter().for_each(|a| fv_expr(&a.value, inside, sc, out)),
        ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) | ExprKind::Range(a, b, _) => {
            fv_expr(a, inside, sc, out);
            fv_expr(b, inside, sc, out);
        }
        ExprKind::Catch(c) => {
            fv_expr(&c.subject, inside, sc, out);
            sc.push(HashSet::new());
            if let Some(v) = &c.var {
                bind(sc, inside, &v.text);
            }
            let arm = |b: &ArmBody, sc: &mut Scopes, out: &mut HashSet<String>| match b {
                ArmBody::Value(x) => fv_expr(x, inside, sc, out),
                ArmBody::Stmt(s) => fv_stmt(s, inside, sc, out),
            };
            for b in c.single.iter().chain(c.default.iter()) {
                arm(b, sc, out);
            }
            for a in &c.arms {
                sc.push(HashSet::new());
                for p in &a.patterns {
                    if let Pattern::Variant { bindings, .. } = p {
                        for n in bindings {
                            bind(sc, inside, &n.text);
                        }
                    }
                }
                arm(&a.body, sc, out);
                sc.pop();
            }
            sc.pop();
        }
        ExprKind::Call(c, args) => {
            // Yöntem alıcısını değiştirebilir.
            if matches!(c.kind, ExprKind::Field(..)) {
                fv_write(c, inside, out);
            }
            args.iter().filter(|a| a.inout.is_some()).for_each(|a| fv_write(&a.value, inside, out));
            fv_expr(c, inside, sc, out);
            for a in args {
                fv_expr(&a.value, inside, sc, out);
            }
        }
        ExprKind::Lambda(d) => fv_fn(d, inside, sc, out, false),
        ExprKind::Choice(s) | ExprKind::Leave(s) => fv_stmt(s, inside, sc, out),
        ExprKind::OptChain(x, _, args) => {
            fv_write(x, inside, out);
            args.iter().flatten().filter(|a| a.inout.is_some()).for_each(|a| fv_write(&a.value, inside, out));
            fv_expr(x, inside, sc, out);
            for a in args.iter().flatten() {
                fv_expr(&a.value, inside, sc, out);
            }
        }
        _ => {}
    }
}

/// Değer veren kolların `res` yereline yazdığı ifadeler (`choice`).
fn gives_mut<'a>(b: &'a mut [S], res: LocalId, out: &mut Vec<&'a mut E>) {
    for s in b {
        match s {
            S::SetLocal(id, e) if *id == res => out.push(e),
            S::If(brs, els) => {
                brs.iter_mut().for_each(|(_, b)| gives_mut(b, res, out));
                els.iter_mut().for_each(|b| gives_mut(b, res, out));
            }
            S::Match { arms, default, .. } => {
                arms.iter_mut().for_each(|(_, b)| gives_mut(b, res, out));
                default.iter_mut().for_each(|b| gives_mut(b, res, out));
            }
            S::Block(b) => gives_mut(b, res, out),
            _ => {}
        }
    }
}

/// Tam aritmetik ifadenin kendisinde tam bölme var mı (`n / c`, `t / n + 1`)? Çağrı, dizin ve alanın içine
/// bakılmaz: oradaki bölme başka bir yerin değeridir (B3 düzeltmesi).
fn has_int_division(e: &E) -> bool {
    match &e.kind {
        EK::Bin(IrBin::DivInt, ..) => true,
        EK::Bin(IrBin::AddInt | IrBin::SubInt | IrBin::MulInt | IrBin::ModInt, l, r) => has_int_division(l) || has_int_division(r),
        EK::Unary(IrUn::NegInt, x) => has_int_division(x),
        _ => false,
    }
}

fn is_call(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Paren(x) => is_call(x),
        k => matches!(k, ExprKind::Call(..)),
    }
}

/// `yok` veren ilk `yakala` kolunun konumu (`yakala _ => yok`, kollu biçimde bir kol ya da `yoksa`). Öneri 004.
fn catch_nil_arm(c: &CatchExpr) -> Option<Span> {
    fn nil(b: &ArmBody) -> Option<Span> {
        let ArmBody::Value(x) = b else { return None };
        let mut y = x;
        while let ExprKind::Paren(inner) = &y.kind {
            y = inner;
        }
        matches!(y.kind, ExprKind::Nil).then_some(x.span)
    }
    c.single.iter().chain(c.arms.iter().map(|a| &a.body)).chain(c.default.iter()).find_map(nil)
}

/// İfadedeki her yerel kimliğini (okuma, tanım, döngü değişkeni, kalıp bağlaması, geçici) ziyaret eder.
/// Kapanışın gövdesi ayrı fonksiyondur; yalnız yakaladığı ifadeler bu fonksiyonun yerellerini anar.
pub(crate) fn map_locals_e(e: &mut E, f: &mut impl FnMut(&mut LocalId)) {
    match &mut e.kind {
        EK::Int(_) | EK::Float(_) | EK::Str(_) | EK::Bool(_) | EK::Nil | EK::Global(_) | EK::FuncRef(_) => {}
        EK::Local(id) => f(id),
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
        | EK::Unwrap(x) => map_locals_e(x, f),
        EK::Bin(_, a, b) | EK::And(a, b) | EK::Or(a, b) | EK::Coalesce(a, b) | EK::Range(a, b, _) | EK::Index(a, b, _) => {
            map_locals_e(a, f);
            map_locals_e(b, f);
        }
        EK::Interp(xs)
        | EK::Call(_, xs)
        | EK::Native(_, xs)
        | EK::Array(xs)
        | EK::NewStruct(_, xs)
        | EK::NewVariant(_, _, xs)
        | EK::Closure(_, xs) => xs.iter_mut().for_each(|x| map_locals_e(x, f)),
        EK::CallValue(x, xs) | EK::CallIface(x, _, _, xs) => {
            map_locals_e(x, f);
            xs.iter_mut().for_each(|x| map_locals_e(x, f));
        }
        EK::Map(kv) => kv.iter_mut().for_each(|(k, v)| {
            map_locals_e(k, f);
            map_locals_e(v, f);
        }),
        EK::OptChain(id, a, b) => {
            f(id);
            map_locals_e(a, f);
            map_locals_e(b, f);
        }
        EK::Seq(ss, x) => {
            map_locals_ss(ss, f);
            map_locals_e(x, f);
        }
    }
}

fn map_locals_ss(ss: &mut [S], f: &mut impl FnMut(&mut LocalId)) {
    for s in ss {
        map_locals_s(s, f);
    }
}

fn map_locals_s(s: &mut S, f: &mut impl FnMut(&mut LocalId)) {
    match s {
        S::Let(id, e) | S::SetLocal(id, e) => {
            f(id);
            map_locals_e(e, f);
        }
        S::SetGlobal(_, e) | S::Expr(e) => map_locals_e(e, f),
        S::SetIndex(a, b, c, _) => {
            map_locals_e(a, f);
            map_locals_e(b, f);
            map_locals_e(c, f);
        }
        S::SetField(a, _, b) => {
            map_locals_e(a, f);
            map_locals_e(b, f);
        }
        S::If(arms, other) => {
            for (c, b) in arms {
                map_locals_e(c, f);
                map_locals_ss(b, f);
            }
            if let Some(b) = other {
                map_locals_ss(b, f);
            }
        }
        S::While(c, b) => {
            map_locals_e(c, f);
            map_locals_ss(b, f);
        }
        S::Loop(b, _) | S::Block(b) => map_locals_ss(b, f),
        S::ForRange { var, lo, hi, body, .. } => {
            f(var);
            map_locals_e(lo, f);
            map_locals_e(hi, f);
            map_locals_ss(body, f);
        }
        S::ForArray { var, index, arr: x, body } | S::ForStr { var, index, s: x, body } => {
            f(var);
            if let Some(i) = index {
                f(i);
            }
            map_locals_e(x, f);
            map_locals_ss(body, f);
        }
        S::ForMap { key, value, map, body } => {
            f(key);
            if let Some(v) = value {
                f(v);
            }
            map_locals_e(map, f);
            map_locals_ss(body, f);
        }
        S::Break | S::Continue => {}
        S::Return(e) => {
            if let Some(e) = e {
                map_locals_e(e, f);
            }
        }
        S::Match { subject, tmp, arms, default, .. } => {
            map_locals_e(subject, f);
            f(tmp);
            for (pats, body) in arms {
                for p in pats {
                    if let IrPat::Variant(_, bs) = p {
                        bs.iter_mut().for_each(|(_, id)| f(id));
                    }
                }
                map_locals_ss(body, f);
            }
            if let Some(b) = default {
                map_locals_ss(b, f);
            }
        }
        S::CallSplit { call, val, ok, err, .. } => {
            map_locals_e(call, f);
            f(val);
            map_locals_ss(ok, f);
            map_locals_ss(err, f);
        }
    }
}

/// Yere yazan deyim: `x` → SetLocal, `a.b` → SetField, `d[i]` → SetIndex; `Unwrap` sarılarak yazılır.
pub(crate) fn place_setter(place: &E, v: E) -> Option<S> {
    match &place.kind {
        EK::Local(id) => Some(S::SetLocal(*id, v)),
        EK::Global(g) => Some(S::SetGlobal(*g, v)),
        EK::Field(x, i) => Some(S::SetField((**x).clone(), *i, v)),
        EK::Index(x, i, k) => Some(S::SetIndex((**x).clone(), (**i).clone(), v, *k)),
        EK::Unwrap(x) => {
            let sp = v.span;
            place_setter(x, E { kind: EK::Wrap(Box::new(v)), ty: x.ty.clone(), span: sp })
        }
        _ => None,
    }
}

/// Tipin bir parçası belli değil mi? Boş kabın öğesi (`dizi<?>`) ve yalnız `yok` taşıyan kabın öğesi (`dizi<yok>`) belli değildir.
fn contains_unknown(t: &Ty) -> bool {
    match t {
        Ty::Unknown => true,
        Ty::Optional(e) => contains_unknown(e),
        Ty::Array(e, _) => **e == Ty::Nil || contains_unknown(e),
        Ty::Map(k, v) => **v == Ty::Nil || contains_unknown(k) || contains_unknown(v),
        Ty::Func(f) => f.params.iter().any(contains_unknown) || contains_unknown(&f.ret),
        _ => false,
    }
}

/// Belli olmayan parçaları birbirinden tamamlanan iki tip (`dizi<?>`, `dizi<tam>`); başka fark varsa `None`.
fn fill(a: &Ty, b: &Ty) -> Option<Ty> {
    Some(match (a, b) {
        _ if a == b => a.clone(),
        (Ty::Unknown, t) | (t, Ty::Unknown) => t.clone(),
        (Ty::Nil, Ty::Optional(_)) => b.clone(),
        (Ty::Optional(_), Ty::Nil) => a.clone(),
        (Ty::Array(x, n), Ty::Array(y, m)) if n == m => Ty::Array(std::rc::Rc::new(fill(x, y)?), *n),
        (Ty::Map(k, v), Ty::Map(l, w)) => Ty::map(fill(k, l)?, fill(v, w)?),
        (Ty::Optional(x), Ty::Optional(y)) => Ty::optional(fill(x, y)?),
        _ => return None,
    })
}

/// Tipi yazılmamış dizi ve haritanın öğe tipi: öğelerin ortak tipi. Tam ve ondalık karışıksa ondalık, `yok` varsa `T?`; hatalı öğe
/// ve boş kap tipi belirlemez, öteki öğeler tamamlar. Uyuşmayan öğe atlanır (hatasını dönüştürme verir).
fn join_types<'t>(ts: impl Iterator<Item = &'t Ty>) -> Ty {
    fn join(a: &Ty, b: &Ty) -> Option<Ty> {
        match (a, b) {
            (Ty::Never, t) | (t, Ty::Never) => Some(t.clone()),
            (Ty::Int, Ty::Float) | (Ty::Float, Ty::Int) => Some(Ty::Float),
            (Ty::Num(n), Ty::Float) | (Ty::Float, Ty::Num(n)) if *n != Num::U64 => Some(Ty::Float),
            (a, b) if a.is_integer() && b.is_integer() => crate::dar_sayi::join_int(a, b),
            (Ty::Unknown, _) | (_, Ty::Unknown) => fill(a, b),
            (Ty::Nil, t) | (t, Ty::Nil) => Some(Ty::optional(t.clone())),
            (Ty::Optional(x), Ty::Optional(y)) => join(x, y).map(Ty::optional),
            (Ty::Optional(x), y) | (y, Ty::Optional(x)) => join(x, y).map(Ty::optional),
            _ => fill(a, b),
        }
    }
    ts.fold(Ty::Unknown, |t, x| join(&t, x).unwrap_or(t))
}

/// Dizi ve harita yazımının beklenen tipi: `T?` yerine `T`; eksik tip (`[] == [1]`de solun tipi) öğeyi belirlemez.
fn literal_hint(t: Option<&Ty>) -> Option<&Ty> {
    let t = match t? {
        Ty::Optional(t) => &**t,
        t => t,
    };
    Some(t).filter(|t| !contains_unknown(t))
}

/// Sol işlenenin sağ tarafa verdiği ipucu: ondalık ya da dar sayı dizisi (`d + [5]`).
fn operand_hint(t: &Ty) -> Option<Ty> {
    match t {
        Ty::Float => Some(Ty::Float),
        Ty::Array(x, _) if matches!(**x, Ty::Num(_)) => Some(Ty::array((**x).clone())),
        _ => None,
    }
}

/// Dizi ve metin sırası `doğal64` olabilir (öneri 009, §9/2): sıra zaten denetlenir, `tam`a sığmayan da panik olur.
pub(crate) fn wide_index(i: E, kind: IndexKind) -> E {
    if kind == IndexKind::Map || i.ty != Ty::Num(Num::U64) {
        return i;
    }
    let span = i.span;
    E { kind: EK::Fit(Box::new(i)), ty: Ty::Int, span }
}

/// Dar sayı anahtarlı haritanın anahtar tipi (indis ifadesinin ipucu).
fn narrow_key(t: &Ty) -> Option<&Ty> {
    let Ty::Map(k, _) = t else { return None };
    Some(&**k).filter(|k| matches!(k, Ty::Num(_)))
}

/// Blok normal akışla sona ulaşamıyor mu? (döndür, fırlat, dur, devam, çık)
pub(crate) fn diverges(b: &[S]) -> bool {
    b.iter().any(|s| match s {
        S::Return(_) | S::Break | S::Continue => true,
        S::Expr(e) => e.ty == Ty::Never,
        S::If(brs, Some(els)) => brs.iter().all(|(_, b)| diverges(b)) && diverges(els),
        S::Block(b) => diverges(b),
        S::Loop(_, stops) => !stops,
        S::Match { arms, default, exhaustive, .. } => {
            *exhaustive && arms.iter().all(|(_, b)| diverges(b)) && default.as_ref().is_none_or(|d| diverges(d))
        }
        _ => false,
    })
}
