//! Doğrusal ara kod: sanal yazmaçlar, etiketler, açık atlamalar (SSA değil). Tipli IR buraya indirilir.

use super::deger::{Dest, Loc, Rt};
use super::ondalik::{fbin, fcc, num};
pub use super::x86::Cc;
use crate::denetci::Checker;
use crate::hata::{Diagnostic, Source, Span};
use crate::kutuphane::imzalar::Native;
use crate::tip::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum V {
    /// Sanal yazmaç.
    R(u32),
    K(i64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bin {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FBin {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

/// Ondalık karşılaştırma (SayıDeğil: `Ne` dışında hep yanlış).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FCc {
    Eq,
    Ne,
    Lt,
    Le,
}

/// Bit işlemi; `Shr` işaretsiz, `Sar` işaretli. Sabit olmayan kaydırma sayısı 0..=63 olmalı.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bit {
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Sar,
    /// Sağa döndürme; 32 bitlikte üst yarı sıfırlanır.
    Ror,
    Ror32,
}

/// Yazılacak metnin parçası.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    Lit(u32),
    Int(V),
    Str(V),
    Bool(V),
    /// Değer ve yazım yordamı.
    Float(V, usize),
    /// İşaretsiz tam sayı ve yazım yordamı.
    Nat(V, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Mov(u32, V),
    /// Hedef, sabit metnin adresi.
    Str(u32, u32),
    /// Programın içindeki sabit tablonun ilk öğesi (`Prog::tables`).
    Items(u32, u32),
    Bin(Bin, u32, V, V, u32),
    /// Toplama, çıkarma, çarpma; taşarsa etikete (hedef o zaman anlamsız).
    Try(Bin, u32, V, V, u32),
    Neg(u32, V, u32),
    Not(u32, V),
    Set(Cc, u32, V, V),
    Label(u32),
    Jmp(u32),
    Br(Cc, V, V, u32),
    /// Sonuç, hedef; hata kanalı doluysa etikete atlanır (hedef o zaman hata değeridir).
    Call {
        f: usize,
        args: Vec<V>,
        d: u32,
        err: Option<u32>,
        line: u32,
    },
    /// Değer ve kanal (0 başarı, 1 hata).
    Ret(V, V),
    GetGlobal(u32, u32, Option<u32>),
    SetGlobal(u32, V),
    Write(Vec<Piece>),
    Panic(Vec<Piece>, u32),
    /// Koşul doğruysa panik.
    PanicIf(Cc, V, V, Vec<Piece>, u32),
    Exit(V),
    // ---- bellek (`deger.rs`) ----
    /// Yazmaç yuvasının adresi.
    Addr(u32, u32),
    /// Çağıranın verdiği n. argüman (gizli dönüş adresi).
    Param(u32, u32),
    GlobalAddr(u32, u32, Option<u32>),
    GlobalReady(u32),
    Load(u32, V, i32),
    Store(V, i32, V),
    /// Taşma denetimsiz toplama, çıkarma, çarpma (adres hesabı).
    Wrap(Bin, u32, V, V),
    /// Hedef, kaynak, sözcük sayısı.
    MoveMem(V, V, V),
    /// En küçük k: 2^k ≥ x (x ≥ 2).
    Class(u32, V),
    Pow2(u32, V),
    Mmap(u32, V),
    Munmap(V, V),
    /// Hedef, adres, eski boy, yeni boy: sayfalar kopyalanmadan taşınır.
    Mremap(u32, V, V, V),
    HeapAddr(u32),
    // ---- görevler (`gorev.rs`) ----
    /// Ana akışın durum bölgesi (ortak sözcükler).
    SharedAddr(u32),
    FuncAddr(u32, usize),
    /// Yeni görev bölgesi (yığın + durum); sonuç durumun adresi.
    TaskBlock(u32),
    /// Yeni iş parçacığı: sonuç (eksiyse hata kodu), yordam, durum bölgesi.
    Spawn(u32, usize, V),
    /// Başka programa dönüşecek süreç (`program.rs`): numarası (eksiyse hata kodu), koşacağı yordam, yığınının sonu, tutamacının yazılacağı yer.
    /// Bellek ortaktır; program başlayana ya da başlayamayana dek bu iş parçacığı bekler.
    Child(u32, usize, V, V),
    /// Bölünmez değiş tokuş: önceki değer, adres, yeni değer.
    Xchg(u32, V, V),
    /// Bölünmez "eskiyse değiştir": oldu mu, adres, eski, yeni.
    Cas(u32, V, V, V),
    /// Başka iş parçacığının (ya da çekirdeğin) yazdığı sözcüğü okur: ondan önce yazdıkları da bundan sonra görünür. Silinmez.
    LoadAcquire(u32, V),
    /// Sistem çağrısı: sonuç, ad, en çok altı argüman.
    Syscall(u32, super::sistem::Sys, Vec<V>),
    /// Windows işlevi: sonuç (rax'in tamamı), işlev, argümanlar (`windows.rs`).
    Win(u32, super::pe::Func, Vec<V>),
    /// "Bellek yetmedi" paniği.
    NoMem,
    /// Bekleyen çıktıyı yazar.
    Flush,
    /// Yardımcı fonksiyon çağrısı: çağrı yığınında görünmez.
    Rt {
        f: usize,
        args: Vec<V>,
        d: u32,
        /// İkinci sonuç (rdx).
        d2: Option<u32>,
    },
    /// Sabit fonksiyon bloğunun adresi (`fonksiyon.rs`).
    Desc(u32, u32),
    /// Adresi çalışırken belli olan çağrı; satır yoksa üretilen yardımcıdır (çağrı yığınında görünmez).
    CallPtr {
        code: V,
        args: Vec<V>,
        d: u32,
        line: Option<u32>,
    },
    /// Hedef = taban + 8 · sıra.
    Lea(u32, V, V),
    /// `Lea` ile okumanın ve yazmanın birleşmişi: hedef, taban, sıra; taban, sıra, değer.
    LoadX(u32, V, V),
    StoreX(V, V, V),
    // ---- ondalık (`ondalik.rs`): değer 64 bit; sabitler bit olarak `V::K` ----
    FBin(FBin, u32, V, V),
    FSet(FCc, u32, V, V),
    /// Karşılaştırmanın sonucu verilen değerse atlar.
    FBr(FCc, V, V, bool, u32),
    FNeg(u32, V),
    FAbs(u32, V),
    FSqrt(u32, V),
    I2F(u32, V),
    /// Sığmazsa en küçük tam.
    F2I(u32, V),
    Bit(Bit, u32, V, V),
    /// İşaretsiz bölüm (doğru) ya da kalan; bölen sıfır olamaz.
    DivU(bool, u32, V, V),
    /// İşaretsiz çarpımın üst 64 biti.
    MulHi(u32, V, V),
    StoreB(V, i32, V),
    /// Dar öğe: 64 bite genişleterek okur, alt baytlarını yazar.
    LoadN(u32, V, i32, Num),
    /// Aygıt kaydı: tam bir okuma ve tam bir yazma komutu, kaydın genişliğinde (öneri 009, §7.3). Silinmez, taşınmaz.
    DevLoad(u32, V, Num),
    DevStore(V, V, Num),
    /// x86 giriş/çıkış kapısı (`cekirdek.rs`): sonuç, kapı; kapı, değer.
    PortIn(u32, V, Num),
    PortOut(V, V, Num),
    /// Sekiz baytı ters çevirir.
    Bswap(u32, V),
    StoreN(V, i32, V, Num),
    /// Hedef, kaynak, bayt sayısı (ileri doğru).
    MoveBytes(V, V, V),
    /// Bayt, sıfırla genişletilmiş.
    LoadB(u32, V, i32),
    /// 10'un kuvvetleri çizelgesinin adresi.
    Powers(u32),
    /// Matematik çizelgesinin adresi.
    Table(u32, crate::matematik::Table),
    /// Tek baytlık harflerin hazır metinleri (ilkinin tutamacı).
    Chars(u32),
}

#[derive(Clone)]
pub struct Func {
    pub name: String,
    pub source: u32,
    pub params: u32,
    pub regs: u32,
    /// Çok sözcüklü değerlerin çerçevedeki sabit bölgeleri (sözcük); yazmaç numaraları `deger::FIX`ten başlar.
    pub fixed: u32,
    /// Bölgeler: (başlangıç, boy), artan sırada.
    pub regions: Vec<(u32, u32)>,
    /// Ondalık taşıyan sanal yazmaçlar: yalnız yazmaç sınıfı için ipucu.
    pub floats: HashSet<u32>,
    /// Üretilen yardımcı mı?
    pub rt: bool,
    pub labels: u32,
    pub is_main: bool,
    /// Yerine açılmış çağrıların satır kayıtları (`yerine.rs`).
    pub sites: Vec<Site>,
    pub code: Vec<Op>,
}

/// Açılmış fonksiyondaki satır ve onu çağıran satır (yine kayıt olabilir).
#[derive(Clone)]
pub struct Site {
    pub name: String,
    pub source: u32,
    pub line: u32,
    pub outer: u32,
}

/// Sabit fonksiyon bloğu: fonksiyonun ve bırakma yordamının sırası, adı (sabit metin).
#[derive(Clone, Copy, PartialEq)]
pub struct Desc {
    pub func: usize,
    pub drop: Option<usize>,
    pub name: u32,
}

pub struct Prog {
    pub descs: Vec<Desc>,
    pub funcs: Vec<Func>,
    /// `funcs` içindeki ana programlar, çalışma sırasıyla.
    pub mains: Vec<usize>,
    pub strs: Vec<String>,
    /// Sabit dizilerin öğeleri, bellekteki yazılışıyla.
    pub tables: Vec<Vec<u8>>,
    /// Ad ve sözcük sayısı.
    pub globals: Vec<(String, u32)>,
    pub sources: Vec<Arc<Source>>,
    /// Program başında rastgele tohum (harita özeti, `rastgele`) ve başlangıç anı (`geçenSüre`) gerekiyor mu?
    pub seed: bool,
    pub clock: bool,
    /// Görev başlatılıyorsa çıktı ve panik yordamları (`gorev.rs`).
    pub tasks: Option<(usize, usize)>,
    /// Web sunucusu varsa panikte koşacak yordam (`ag.rs`).
    pub net: Option<usize>,
    /// Çekirdekse `funcs` içindeki ekran yordamları: `bas`, sonra program başlamadan koşacaklar (`cekirdek.rs`).
    pub console: Option<(usize, Vec<usize>)>,
    /// Windows programında başlangıç kodunun çağırdığı yordamlar.
    pub win: Option<super::windows::Win>,
}

/// Üretilecek fonksiyon.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Item {
    User(FuncId),
    Rt(Rt),
}

/// Metin sıralaması: karşılaştırma sonucunun 0'a göre koşulu.
fn text_cc(op: IrBin) -> Option<Cc> {
    Some(match op {
        IrBin::LtStr => Cc::Lt,
        IrBin::LeStr => Cc::Le,
        IrBin::GtStr => Cc::Gt,
        IrBin::GeStr => Cc::Ge,
        _ => return None,
    })
}

pub fn empty_func() -> Func {
    Func {
        name: String::new(),
        source: 0,
        params: 0,
        regs: 0,
        fixed: 0,
        regions: vec![],
        floats: HashSet::new(),
        rt: false,
        labels: 0,
        is_main: false,
        sites: vec![],
        code: vec![],
    }
}

pub struct Lower<'a> {
    pub c: &'a Checker,
    pub sources: &'a [Arc<Source>],
    ids: HashMap<Item, usize>,
    queue: Vec<Item>,
    strs: HashMap<String, u32>,
    pub tables: Vec<Vec<u8>>,
    /// Sabit tabloyu gösteren yerellerin öğe sayısı.
    pub table_len: HashMap<LocalId, i64>,
    pub errors: Vec<(u32, Diagnostic)>,
    /// Altında işletim sistemi yok (öneri 016).
    pub kernel: bool,
    pub target: super::sistem::Target,
    pub windows: bool,
    pub descs: Vec<Desc>,
    /// Yakalayan fonksiyonların yakaladığı tipler (kapanışın kurulduğu yerden).
    pub caps: HashMap<FuncId, Vec<Ty>>,
    pub f: Func,
    pub fid: FuncId,
    /// Sıradaki boş geçici yazmaç.
    pub free: u32,
    /// (devam, dur) etiketleri.
    loops: Vec<(u32, u32)>,
    /// Yazmacında durmayan yereller: çok sözcüklü değerler ve adresle gelen parametreler.
    pub places: HashMap<LocalId, Loc>,
    /// Kopyası çıkarılmayan, kaynağından okunan yereller.
    pub lends: crate::erisim::Lends,
    /// Dizi taşıyan bölgeler: girişte sıfırlanır, çıkışta bırakılır.
    pub owned: Vec<(Loc, Ty)>,
    /// Bu blokta alınan geçici bölgeler ve bitmiş bloklardan kalan boşlar (`temp`).
    pub taken: Vec<(Ty, Loc)>,
    pub spare: Vec<(Ty, Loc)>,
    pub gwrites: Vec<crate::erisim::GlobalWrites>,
    pub loans: crate::erisim::Loans,
    /// Ödünç verilebilen küresel yerler (`odunc.rs`).
    pub loan_places: Vec<crate::erisim::GPath>,
    /// Kendini içeren `T?` ve çeşitler (`cesit.rs`).
    pub heap_types: RefCell<HashMap<Ty, bool>>,
    /// Bu fonksiyonda başlatılan görevler.
    pub tasks: HashMap<LocalId, super::gorev::TaskLocal>,
    /// Eksi olmadığı bilinen sıralar (`DilimSira`): dizinin denetiminde sondan sayma kolu gerekmez.
    pub nonneg: std::collections::HashSet<u32>,
}

pub fn lower(
    c: &Checker,
    sources: &[Arc<Source>],
    mains: &[FuncId],
    console: Option<super::Console>,
    target: super::sistem::Target,
) -> Result<Prog, Vec<(u32, Diagnostic)>> {
    let (ids, strs) = (HashMap::new(), HashMap::new());
    let (gwrites, loans) = (crate::erisim::global_writes(c), crate::erisim::loans(c));
    let (places, owned) = (HashMap::new(), vec![]);
    let (queue, errors, loops, f) = (vec![], vec![], vec![], empty_func());
    let mut l = Lower {
        c,
        sources,
        ids,
        queue,
        strs,
        tables: Vec::new(),
        table_len: HashMap::new(),
        errors,
        kernel: console.is_some(),
        target,
        windows: target == super::sistem::Target::Windows,
        descs: vec![],
        caps: HashMap::new(),
        f,
        fid: 0,
        free: 0,
        loops,
        places,
        lends: crate::erisim::Lends::new(c, &[]),
        owned,
        taken: vec![],
        spare: vec![],
        gwrites,
        loan_places: super::odunc::places(&loans),
        loans,
        heap_types: RefCell::default(),
        tasks: HashMap::new(),
        nonneg: Default::default(),
    };
    let main_ids: Vec<usize> = mains.iter().map(|m| l.func(*m)).collect();
    let console = console.map(|c| (l.func(c.print), c.mains.iter().chain([&c.ready]).map(|f| l.func(*f)).collect()));
    let tasks = l.has_tasks().then(|| (l.helper(Rt::TaskOut), l.helper(Rt::TaskDie)));
    let mut win = l.windows.then(|| l.win_start());
    let mut funcs = Vec::new();
    let mut lent = 0;
    loop {
        if funcs.len() == l.queue.len() {
            if let Some(w) = &mut win {
                l.win_late(w);
            }
            if funcs.len() == l.queue.len() {
                break;
            }
        }
        let id = match l.queue[funcs.len()].clone() {
            Item::User(id) => id,
            Item::Rt(k) => {
                let f = l.helper_func(&k);
                funcs.push(f);
                continue;
            }
        };
        let ir = c.funcs[id as usize].as_ref().expect("iç hata: gövdesiz fonksiyon");
        l.f = Func {
            name: ir.name.clone(),
            source: ir.source,
            params: ir.num_params,
            regs: ir.num_locals,
            is_main: mains.contains(&id),
            ..empty_func()
        };
        (l.fid, l.free) = (id, ir.num_locals);
        l.places.clear();
        l.lends = crate::erisim::Lends::new(c, &ir.body);
        l.table_len.clear();
        l.tasks.clear();
        let sig = &c.sigs[id as usize];
        for (i, t) in sig.params.iter().enumerate() {
            if sig.inout.get(i).copied().unwrap_or(false) || !l.scalar(t) {
                l.places.insert(i as u32, Loc::Mem(V::R(i as u32), 0));
            } else if t.is_float() {
                l.f.floats.insert(i as u32);
            }
        }
        l.bind_captures();
        l.block(&ir.body);
        if super::check_mode() && mains.last() == Some(&id) {
            l.drop_globals();
        }
        l.put(Op::Ret(V::K(0), V::K(0)));
        l.finish_owned();
        lent += l.lends.count();
        funcs.push(std::mem::replace(&mut l.f, empty_func()));
    }
    if std::env::var_os("ENTOBI_ISTATISTIK").is_some() {
        eprintln!("ödünç okunan yerel: {lent}");
    }
    if !l.errors.is_empty() {
        return Err(l.errors);
    }
    let (seed, clock) = (l.wants_seed(), l.wants_clock());
    let net = l.queue.iter().position(|i| *i == Item::Rt(Rt::NetFail));
    let mut strs = vec![String::new(); l.strs.len()];
    for (s, i) in std::mem::take(&mut l.strs) {
        strs[i as usize] = s;
    }
    let mut globals: Vec<(String, u32)> = c
        .globals
        .iter()
        .map(|g| (g.name.clone(), if l.unsupported(&g.ty, &mut vec![], &mut vec![]).is_none() { l.words(&g.ty) } else { 1 }))
        .collect();
    if !l.loan_places.is_empty() {
        globals.push((String::new(), 1 + l.loan_places.len() as u32));
    }
    globals.extend(l.win_globals());
    Ok(Prog {
        descs: l.descs,
        funcs,
        mains: main_ids,
        strs,
        tables: l.tables,
        globals,
        sources: sources.to_vec(),
        seed,
        clock,
        tasks,
        net,
        console,
        win,
    })
}

impl Lower<'_> {
    pub fn wants_seed(&self) -> bool {
        self.queue.iter().any(|i| matches!(i, Item::Rt(Rt::MapPut(..) | Rt::Rand)))
    }

    pub fn wants_clock(&self) -> bool {
        self.queue.contains(&Item::Rt(Rt::Clock(true)))
    }

    fn item(&mut self, i: Item) -> usize {
        *self.ids.entry(i.clone()).or_insert_with(|| {
            self.queue.push(i);
            self.queue.len() - 1
        })
    }

    /// Program görev başlatıyor mu? Durum o zaman iş parçacığı başınadır.
    pub fn has_tasks(&self) -> bool {
        !self.c.task_starts.is_empty()
    }

    pub fn func(&mut self, id: FuncId) -> usize {
        self.item(Item::User(id))
    }

    pub fn helper(&mut self, k: Rt) -> usize {
        self.item(Item::Rt(k))
    }

    pub fn no(&mut self, what: &str, sp: Span) {
        let d = Diagnostic::error("Y001", format!("yerel derleme bunu henüz desteklemiyor: {what}"), sp)
            .note("program 'entobi dosya.ent' ile yine çalışır; bu bir Entobi eksiğidir, lütfen programla birlikte bildirin");
        self.errors.push((self.f.source, d));
    }

    /// 0: kaynakta karşılığı yok (derleyicinin kurduğu ara fonksiyon), çağrı yığınında görünmez.
    pub fn line(&self, sp: Span) -> u32 {
        if sp == Span::default() {
            return 0;
        }
        self.sources[self.f.source as usize].line_col(sp.start).0 as u32
    }

    pub fn label(&mut self) -> u32 {
        self.f.labels += 1;
        self.f.labels - 1
    }

    pub fn put(&mut self, op: Op) {
        // Geçici numarası yeniden kullanılır: üzerine yazılan sıranın "denetlendi" işareti düşer.
        if !self.nonneg.is_empty() {
            super::yazmac::visit(&op, |_, _| {}, |d| _ = self.nonneg.remove(d));
        }
        let op = if self.windows { self.to_windows(op) } else { op };
        self.f.code.push(op);
    }

    pub fn tmp(&mut self) -> u32 {
        self.free += 1;
        self.f.regs = self.f.regs.max(self.free);
        self.free - 1
    }

    pub fn str(&mut self, s: &str) -> u32 {
        let n = self.strs.len() as u32;
        *self.strs.entry(s.to_string()).or_insert(n)
    }

    pub fn check_ty(&mut self, t: &Ty, sp: Span) -> bool {
        let what = self.unsupported(t, &mut Vec::new(), &mut Vec::new());
        if let Some(w) = what {
            self.no(w, sp);
        }
        what.is_none()
    }

    /// Sonraki ifadelerden biri `e`'nin okunduğu yeri değiştirebilir mi?
    pub fn later_writes(&self, e: &E, later: &[&E]) -> bool {
        crate::uretici::later_writes(self.c, &self.gwrites, e, later)
    }

    /// İşlenen: sonraki ifade okunduğu yeri değiştirebiliyorsa değeri şimdi alınır.
    pub fn operand(&mut self, e: &E, later: &[&E]) -> V {
        if e.ty == Ty::Str && !super::metin::builds(e) && self.check_ty(&e.ty, e.span) && self.later_writes(e, later) {
            // Yer sonradan değişince eski metin bırakılabilir: bir tutan daha.
            let t = self.temp(&e.ty);
            self.into(e, t);
            return self.load(t);
        }
        let v = self.expr(e);
        // `d.uzunluk()` gibi: sonuç, değerin çerçevedeki sözcüğünün kendisi olabilir.
        let inside = matches!(v, V::R(r) if r >= super::deger::FIX) && !later.iter().all(|x| crate::uretici::pure_expr(x));
        if !matches!(v, V::R(_)) || e.ty == Ty::Str || !(inside || self.later_writes(e, later)) {
            return v;
        }
        let t = self.tmp_of(&e.ty);
        self.put(Op::Mov(t, v));
        V::R(t)
    }

    pub fn block(&mut self, b: &[S]) {
        let mark = self.taken.len();
        for (i, s) in b.iter().enumerate() {
            let save = self.free;
            match s {
                S::Let(l, e) if self.lend(*l, e, &b[i + 1..]) => {}
                _ => self.stmt(s),
            }
            self.free = save;
        }
        // Geçici değer bloğundan uzun yaşamaz (`lend`in verdiği ad da): `eşle`nin kolları aynı bölgeyi paylaşır.
        self.spare.extend(self.taken.drain(mark..));
    }

    pub fn stmt(&mut self, s: &S) {
        match s {
            S::Let(l, E { kind: EK::Native(n, args), span, .. }) if Native::ALL[*n as usize] == Native::GorevBaslat => {
                // Hata yazılsa da indirme sürer: sonucu okuyan yerler başlatılmış görevi arar.
                self.check_target(Native::GorevBaslat, *span);
                self.start_task(*l, &args[0], *span)
            }
            S::Let(l, E { kind: EK::Native(n, args), ty, span }) if Native::ALL[*n as usize] == Native::HamBellek => {
                self.memory_let(*l, args, ty, *span)
            }
            S::Let(l, e) => self.set_local(*l, e, true),
            // İz numarası değerin kendi yerine yazılır.
            S::SetLocal(_, E { kind: EK::Native(n, args), span, .. }) if Native::ALL[*n as usize] == Native::IzEkle => {
                self.add_trace(&args[0], &args[1], *span)
            }
            S::SetLocal(l, e) => self.set_local(*l, e, false),
            S::SetGlobal(g, e) => self.set_global(*g, e),
            S::Expr(e) if self.scalar(&e.ty) => {
                self.expr(e);
            }
            S::Expr(e) => {
                if self.check_ty(&e.ty, e.span) {
                    self.read(e);
                }
            }
            S::If(branches, other) => {
                let end = self.label();
                for (c, b) in branches {
                    let next = self.label();
                    self.branch(c, false, next);
                    self.block(b);
                    self.put(Op::Jmp(end));
                    self.put(Op::Label(next));
                }
                if let Some(b) = other {
                    self.block(b);
                }
                self.put(Op::Label(end));
            }
            S::While(c, b) => {
                // Koşul altta: dönüş başına tek atlama.
                let (top, cont, end) = (self.label(), self.label(), self.label());
                self.put(Op::Jmp(cont));
                self.put(Op::Label(top));
                self.looped(b, cont, end);
                self.put(Op::Label(cont));
                self.branch(c, true, top);
                self.put(Op::Label(end));
            }
            S::Loop(b, _) => {
                let (top, end) = (self.label(), self.label());
                self.put(Op::Label(top));
                self.looped(b, top, end);
                self.put(Op::Jmp(top));
                self.put(Op::Label(end));
            }
            S::ForRange { var, lo, hi, inclusive, body } => {
                let (top, cont, end) = (self.label(), self.label(), self.label());
                self.expr_to(lo, *var);
                let lim = self.tmp();
                self.expr_to(hi, lim);
                let (i, lim, line) = (V::R(*var), V::R(lim), self.line(lo.span));
                self.put(Op::Br(if *inclusive { Cc::Gt } else { Cc::Ge }, i, lim, end));
                self.put(Op::Label(top));
                self.looped(body, cont, end);
                self.put(Op::Label(cont));
                // Kapsayıcı aralıkta sınır en büyük tam sayı olabilir: önce sına, sonra artır.
                if *inclusive {
                    self.put(Op::Br(Cc::Ge, i, lim, end));
                }
                self.put(Op::Bin(Bin::Add, *var, i, V::K(1), line));
                self.put(if *inclusive { Op::Jmp(top) } else { Op::Br(Cc::Lt, i, lim, top) });
                self.put(Op::Label(end));
            }
            S::Break => {
                let l = self.loops.last().expect("iç hata: döngü dışında dur").1;
                self.put(Op::Jmp(l));
            }
            S::Continue => {
                let l = self.loops.last().expect("iç hata: döngü dışında devam").0;
                self.put(Op::Jmp(l));
            }
            S::Return(None) => self.put(Op::Ret(V::K(0), V::K(0))),
            S::Return(Some(e)) => match &e.kind {
                // İki kanallı dönüş: Sonuç nesnesi kurulmaz.
                EK::NewVariant(_, tag, xs) if xs.len() == 1 && self.c.sigs[self.fid as usize].two_channel => self.ret(&xs[0], *tag as i64),
                _ => self.ret(e, 0),
            },
            S::Match { subject, tmp, arms, default, .. } if !self.scalar(&subject.ty) => {
                self.match_case(subject, *tmp, arms, default.as_deref())
            }
            S::Match { subject, tmp, arms, default, .. } => {
                self.expr_to(subject, *tmp);
                let (x, end) = (V::R(*tmp), self.label());
                let far = self.dispatch(x, arms);
                for (k, (pats, body)) in arms.iter().enumerate() {
                    let next = self.enter_arm(x, pats, far.as_ref().map(|f| f.0[k]));
                    self.block(body);
                    self.put(Op::Jmp(end));
                    self.put(Op::Label(next));
                }
                if let Some((_, miss)) = far {
                    self.put(Op::Label(miss));
                }
                if let Some(b) = default {
                    self.block(b);
                }
                self.put(Op::Label(end));
            }
            S::Block(b) => self.block(b),
            S::CallSplit { call, val, ok, err, .. } => {
                let (bad, end) = (self.label(), self.label());
                let d = self.split_dest(&call.ty, *val);
                self.split_call(call, d, bad);
                let place = self.places.get(val).copied();
                if let (Some(l), Dest::Split(_, None, _)) = (place, d) {
                    self.store(l, V::R(*val));
                }
                self.block(ok);
                self.put(Op::Jmp(end));
                self.put(Op::Label(bad));
                // Hata değeri yazmaçta ya da kendi bölgesindedir; başarı değerinin bölgesi boş.
                self.places.remove(val);
                if let Dest::Split(_, _, Some(l)) = d {
                    self.places.insert(*val, l);
                }
                self.block(err);
                self.places.remove(val);
                if let Some(l) = place {
                    self.places.insert(*val, l);
                }
                self.put(Op::Label(end));
            }
            S::SetIndex(o, i, v, _) => self.set_index(o, i, v),
            S::SetField(o, i, v) => self.set_field(o, *i, v),
            S::ForArray { var, index, arr, body } => self.for_array(*var, *index, arr, body),
            S::ForMap { key, value, map, body } => self.for_map(*key, *value, map, body),
            S::ForStr { var, index, s, body } => self.for_text(*var, *index, s, body),
        }
    }

    fn ret(&mut self, e: &E, ch: i64) {
        // `indirge`nin `değiştir` biriktiricisi zaten çağıranın yerindedir.
        if self.c.acc_lambdas.contains(&self.fid) {
            return self.put(Op::Ret(V::K(0), V::K(0)));
        }
        let v = if e.ty == Ty::Str {
            self.own_text(e)
        } else if self.scalar(&e.ty) {
            self.expr(e)
        } else {
            // Hata bölgesinin adresi, varsa başarı bölgesininkinden sonra gelir.
            let slot = match &self.c.sigs[self.fid as usize].ret {
                Ty::Enum(r) if ch == 1 => !self.scalar(&self.c.enums[*r as usize].variants[0].fields[0].1) as u32,
                _ => 0,
            };
            self.ret_many(e, slot);
            V::K(0)
        };
        self.put(Op::Ret(v, V::K(ch)));
    }

    pub fn looped(&mut self, b: &[S], cont: u32, end: u32) {
        self.loops.push((cont, end));
        self.block(b);
        self.loops.pop();
    }

    /// `e` değeri `want` ise `l` etiketine atlar.
    fn branch(&mut self, e: &E, want: bool, l: u32) {
        match &e.kind {
            EK::Bool(b) if *b == want => self.put(Op::Jmp(l)),
            EK::Bool(_) => {}
            EK::Unary(IrUn::Not, x) => self.branch(x, !want, l),
            EK::And(a, b) | EK::Or(a, b) => {
                // `ve` yanlışta, `veya` doğruda erken biter.
                let early = matches!(e.kind, EK::Or(..));
                if early == want {
                    self.branch(a, want, l);
                    self.branch(b, want, l);
                } else {
                    let skip = self.label();
                    self.branch(a, early, skip);
                    self.branch(b, want, l);
                    self.put(Op::Label(skip));
                }
            }
            EK::Bin(op, a, b) if fcc(*op, &a.ty).is_some() => {
                let (cc, x, y) = self.fcmp(*op, a, b);
                self.put(Op::FBr(cc, x, y, want, l));
            }
            EK::Bin(op, a, b) if text_cc(*op).is_some() => {
                let (cc, v) = (text_cc(*op).unwrap(), self.compare_text(a, b));
                self.put(Op::Br(if want { cc } else { cc.not() }, v, V::K(0), l));
            }
            EK::Bin(op, a, b)
                if op.is_compare()
                    && self.scalar(&a.ty)
                    && self.scalar(&b.ty)
                    && !(a.ty == Ty::Str && matches!(op, IrBin::Eq | IrBin::Ne)) =>
            {
                let Some(cc) = self.cc(*op, a) else { return };
                let (x, y) = (self.operand(a, &[b]), self.expr(b));
                self.put(Op::Br(if want { cc } else { cc.not() }, x, y, l));
            }
            EK::Bin(op @ (IrBin::Eq | IrBin::Ne), a, b) if !self.scalar(&a.ty) || !self.scalar(&b.ty) => {
                let v = self.equal(a, b);
                self.put(Op::Br(if want == (*op == IrBin::Eq) { Cc::Ne } else { Cc::E }, v, V::K(0), l));
            }
            _ => {
                let v = self.expr(e);
                self.put(Op::Br(if want { Cc::Ne } else { Cc::E }, v, V::K(0), l));
            }
        }
    }

    fn fcmp(&mut self, op: IrBin, a: &E, b: &E) -> (FCc, V, V) {
        let (cc, swap) = fcc(op, &a.ty).expect("iç hata: ondalık karşılaştırma değil");
        let (x, y) = (self.operand(a, &[b]), self.expr(b));
        if swap { (cc, y, x) } else { (cc, x, y) }
    }

    fn cc(&mut self, op: IrBin, a: &E) -> Option<Cc> {
        use IrBin::*;
        Some(match op {
            EqInt => Cc::E,
            NeInt => Cc::Ne,
            LtInt => Cc::Lt,
            LeInt => Cc::Le,
            GtInt => Cc::Gt,
            GeInt => Cc::Ge,
            Eq if self.check_ty(&a.ty, a.span) => Cc::E,
            Ne if self.check_ty(&a.ty, a.span) => Cc::Ne,
            Eq | Ne => return None,
            _ => unreachable!("iç hata: metin ve ondalık karşılaştırma ayrı işlenir"),
        })
    }

    pub fn expr_to(&mut self, e: &E, d: u32) {
        if e.ty.is_float() {
            self.f.floats.insert(d);
        }
        let v = self.expr_in(e, Some(d));
        if v != V::R(d) {
            self.put(Op::Mov(d, v));
        }
    }

    pub fn expr(&mut self, e: &E) -> V {
        self.expr_in(e, None)
    }

    /// Değeri üretir; `want` verilmişse yeni değer oraya yazılabilir (dönen işlenen yine geçerlidir).
    fn expr_in(&mut self, e: &E, want: Option<u32>) -> V {
        if !self.check_ty(&e.ty, e.span) {
            return V::K(0);
        }
        if super::metin::builds(e) {
            let t = self.temp(&e.ty);
            self.into(e, t);
            return self.load(t);
        }
        let line = self.line(e.span);
        macro_rules! dst {
            () => {
                want.unwrap_or_else(|| self.tmp_of(&e.ty))
            };
        }
        match &e.kind {
            EK::Int(n) => V::K(*n),
            EK::Float(f) => num(*f),
            EK::Bool(b) => V::K(*b as i64),
            EK::Nil => V::K(0),
            EK::Str(s) => {
                let (d, k) = (dst!(), self.str(s));
                self.put(Op::Str(d, k));
                V::R(d)
            }
            EK::Local(l) if !self.places.contains_key(l) => V::R(*l),
            EK::Local(_)
            | EK::Field(..)
            | EK::Index(_, _, IndexKind::Array | IndexKind::Map)
            | EK::Unwrap(_)
            | EK::Upcast(_)
            | EK::VariantField(..) => self.read_scalar(e),
            EK::Coalesce(a, b) => self.coalesce(a, b),
            EK::OptChain(t, a, b) => {
                self.chain(*t, a, b, None);
                V::K(0)
            }
            EK::Global(g) => {
                let d = dst!();
                self.loan_check(*g, e.span, line);
                let chk = if self.f.is_main { None } else { Some(line) };
                self.put(Op::GetGlobal(d, *g, chk));
                V::R(d)
            }
            EK::Unary(IrUn::NegInt, x) => {
                let v = self.expr(x);
                let d = dst!();
                self.put(Op::Neg(d, v, line));
                V::R(d)
            }
            EK::Unary(IrUn::NegFloat, x) => {
                let v = self.expr(x);
                let d = dst!();
                self.put(Op::FNeg(d, v));
                V::R(d)
            }
            EK::Unary(IrUn::Inv, x) => {
                let v = self.expr(x);
                self.invert(v, &e.ty)
            }
            EK::Fit(x) => self.fit(x, &e.ty, line),
            EK::Recast(x) => self.expr(x),
            EK::FitBits(x, n) => self.fit_bits(x, *n, line),
            EK::Cut(x) => {
                if let Some((x, op, k)) = super::dar::rotation(x, &e.ty) {
                    let v = self.expr(x);
                    return self.bit(op, v, V::K(k));
                }
                let v = self.expr(x);
                self.cut(v, &e.ty)
            }
            EK::IntToFloat(x) => {
                let v = self.expr(x);
                self.int_to_float(v)
            }
            EK::Unary(IrUn::Not, x) => {
                let v = self.expr(x);
                let d = dst!();
                self.put(Op::Not(d, v));
                V::R(d)
            }
            EK::Bin(op, a, b) if fcc(*op, &a.ty).is_some() => {
                let (cc, x, y) = self.fcmp(*op, a, b);
                let d = dst!();
                self.put(Op::FSet(cc, d, x, y));
                V::R(d)
            }
            EK::Bin(op, a, b) if fbin(*op).is_some() => {
                let (x, y) = (self.operand(a, &[b]), self.expr(b));
                let d = dst!();
                self.put(Op::FBin(fbin(*op).unwrap(), d, x, y));
                V::R(d)
            }
            EK::Bin(op, a, b) => {
                if let Some(v) = self.num_bin(*op, a, b, line) {
                    return v;
                }
                let bin = match op {
                    IrBin::AddInt => Bin::Add,
                    IrBin::SubInt => Bin::Sub,
                    IrBin::MulInt => Bin::Mul,
                    IrBin::DivInt => Bin::Div,
                    IrBin::ModInt => Bin::Mod,
                    IrBin::Eq | IrBin::Ne if !self.scalar(&a.ty) || !self.scalar(&b.ty) || a.ty == Ty::Str => {
                        let v = self.equal(a, b);
                        if *op == IrBin::Eq {
                            return v;
                        }
                        let d = dst!();
                        self.put(Op::Not(d, v));
                        return V::R(d);
                    }
                    _ if text_cc(*op).is_some() => {
                        let v = self.compare_text(a, b);
                        return self.set(text_cc(*op).unwrap(), v, V::K(0));
                    }
                    _ if op.is_compare() => {
                        let Some(cc) = self.cc(*op, a) else { return V::K(0) };
                        let (x, y) = (self.operand(a, &[b]), self.expr(b));
                        let d = dst!();
                        self.put(Op::Set(cc, d, x, y));
                        return V::R(d);
                    }
                    _ => unreachable!("iç hata: metin birleştirme burada olmaz"),
                };
                let (x, y) = (self.operand(a, &[b]), self.expr(b));
                let d = dst!();
                self.put(Op::Bin(bin, d, x, y, line));
                V::R(d)
            }
            EK::And(..) | EK::Or(..) => {
                // Hedef, işlenen olarak okunan yerel olabilir (`a = b ve a`): sonuç ayrı yazmaçta kurulur.
                let (d, no, end) = (self.tmp(), self.label(), self.label());
                self.branch(e, false, no);
                self.put(Op::Mov(d, V::K(1)));
                self.put(Op::Jmp(end));
                self.put(Op::Label(no));
                self.put(Op::Mov(d, V::K(0)));
                self.put(Op::Label(end));
                V::R(d)
            }
            EK::Call(f, args) => {
                if self.c.funcs[*f as usize].as_ref().is_some_and(|f| !matches!(f.ret, Ty::Enum(_)) || f.ret == e.ty) {
                    let d = dst!();
                    self.call(*f, args, Dest::One(d), None, e.span);
                    return V::R(d);
                }
                self.no("bu çağrı", e.span);
                V::K(0)
            }
            EK::NewVariant(_, tag, _) => V::K(*tag as i64),
            EK::Tag(x) if self.scalar(&x.ty) => self.expr(x),
            EK::Tag(x) => {
                if !self.check_ty(&x.ty, x.span) {
                    return V::K(0);
                }
                let l = self.read(x);
                self.tag(&x.ty, l)
            }
            EK::Seq(ss, x) => {
                for s in ss {
                    self.stmt(s);
                }
                self.expr_in(x, want)
            }
            EK::ToStr(x) if x.ty == Ty::Str => self.expr_in(x, want),
            EK::CallValue(f, args) => self.call_value(f, args, None, e),
            EK::CallIface(o, i, m, args) => self.call_iface(o, *i, *m, args, None, e),
            EK::Native(n, args) => self.native(Native::ALL[*n as usize], args, e),
            _ => {
                self.no("bu ifade", e.span);
                V::K(0)
            }
        }
    }

    /// Metin ifadesini yazılacak parçalara ayırır. Bütün parçalar önce hesaplanır: panik yarım çıktı bırakmaz.
    pub fn pieces(&mut self, e: &E, out: &mut Vec<Piece>, later: &[&E]) {
        match &e.kind {
            EK::Str(s) => {
                let k = self.str(s);
                out.push(Piece::Lit(k));
            }
            EK::Interp(xs) => {
                for (i, x) in xs.iter().enumerate() {
                    let later: Vec<&E> = xs[i + 1..].iter().chain(later.iter().copied()).collect();
                    self.pieces(x, out, &later);
                }
            }
            EK::Bin(IrBin::Concat, a, b) => {
                let next: Vec<&E> = std::iter::once(&**b).chain(later.iter().copied()).collect();
                self.pieces(a, out, &next);
                self.pieces(b, out, later);
            }
            EK::ToStr(x) => self.show_piece(x, out, later),
            _ => {
                let v = self.operand(e, later);
                out.push(Piece::Str(v));
            }
        }
    }

    fn native(&mut self, n: Native, args: &[E], e: &E) -> V {
        if !self.check_target(n, e.span) {
            return V::K(0);
        }
        let mut ps = Vec::new();
        match n {
            Native::KapiOku8 | Native::KapiOku16 | Native::KapiOku32 | Native::KapiYaz8 | Native::KapiYaz16 | Native::KapiYaz32 => {
                return self.port_native(n, args);
            }
            Native::Yaz | Native::YazBitisik => {
                self.pieces(&args[0], &mut ps, &[]);
                if n == Native::Yaz {
                    let nl = self.str("\n");
                    ps.push(Piece::Lit(nl));
                }
                self.put(Op::Write(ps));
            }
            Native::Panik => {
                self.pieces(&args[0], &mut ps, &[]);
                let line = self.line(e.span);
                self.put(Op::Panic(ps, line));
            }
            Native::Dogrula => {
                let (c, ok, line) = (self.operand(&args[0], &[&args[1]]), self.label(), self.line(e.span));
                let k = self.str("doğrulama başarısız: ");
                ps.push(Piece::Lit(k));
                self.pieces(&args[1], &mut ps, &[]);
                self.put(Op::Br(Cc::Ne, c, V::K(0), ok));
                self.put(Op::Panic(ps, line));
                self.put(Op::Label(ok));
            }
            Native::Cik => {
                let v = self.expr(&args[0]);
                self.put(Op::Exit(v));
            }
            Native::AnaHata => self.die_with(&args[0], e.span),
            Native::DosyaVarMi => {
                let path = self.expr(&args[0]);
                return self.rt(Rt::FileExists, vec![path]);
            }
            Native::HataTipMi => return self.holds_type(args),
            Native::AygitKur | Native::AygitYer | Native::AygitOge | Native::KayitOku | Native::KayitYaz => {
                return self.device_native(n, args, e);
            }
            Native::DilimSira | Native::DilimBas | Native::DilimBoy => return self.slice_native(n, args, e),
            Native::DosyaKapat => {
                let fd = self.expr(&args[0]);
                self.sys(super::sistem::Sys::Close, vec![fd]);
            }
            Native::GorevSonuc | Native::GorevKapat => return self.task_native(n, args, e).unwrap(),
            Native::UcBaglan | Native::UcOku | Native::UcYaz | Native::UcIsi => {
                return self.socket_native(n, args).unwrap();
            }
            Native::UcProgramAc | Native::UcProgramOku | Native::UcProgramIsi => return self.program_native(n, args).unwrap(),
            _ if args.first().is_some_and(|a| matches!(a.ty, Ty::Array(..))) => return self.array_native(n, args, e),
            _ if args.first().is_some_and(|a| matches!(a.ty, Ty::Map(..))) => return self.map_native(n, args, e),
            _ => match self
                .number_native(n, args, e)
                .or_else(|| self.math_native(n, args, e))
                .or_else(|| (n == Native::WindowsYolu).then_some(V::K(self.windows as i64)))
                .or_else(|| self.clock_native(n, args, e))
                .or_else(|| self.net_native(n, args))
                .or_else(|| self.text_value(n, args, e))
            {
                Some(v) => return v,
                None => self.no(&format!("'{}' yerleşiği", n.name()), e.span),
            },
        }
        V::K(0)
    }
}
