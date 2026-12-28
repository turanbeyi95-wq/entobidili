//! Çok sözcüklü değerler: `yapı` yerinde durur (alanlar 8 baytlık sözcükler, ardışık), `dizi` üç sözcüktür:
//! (adres, uzunluk, kapasite). Dizi tamponunun tek sahibi vardır; kopya derindir, bırakma yeri derleme anında bellidir.
//! Çöp toplayıcı yok; `T?` ve alanlı çeşitlerin yerleşimi `cesit.rs`te (yalnız kendini içeren tipler sayaçlı kutudadır).
//!
//! Değişmezler:
//! 1. İçinde dizi taşıyan her çerçeve bölgesi (`region`) girişte sıfırlanır ve her an geçerlidir: ya boş (adres 0) ya sahip.
//!    Bu yüzden bırakma her çıkışta koşulsuz yapılabilir; taşınan değerin kaynağı sıfırlanır.
//! 2. `into` yalnız boş ve başka adla görünmeyen bir yere yazar. Var olan yere yazma: önce geçici, sonra bırak ve taşı.
//! 3. `Loc::Mem` tabanı, altındaki dizi büyüyene ya da bırakılana kadar geçerlidir: yer, yan etkili ifadelerden sonra çözülür.

use super::ara::{Bin, FCc, Func, Lower, Op, Piece, V, empty_func};
use super::x86::Cc;
use crate::erisim::{Root, place_path};
use crate::kutuphane::imzalar::{Native, throws_id};
use crate::tip::*;
use crate::uretici::{is_place, pure_expr, reads_above};
use std::rc::Rc;

/// Çerçevedeki sabit bölgelerin yazmaç numaraları buradan başlar.
pub const FIX: u32 = 1 << 24;
/// Bu boydan (2^k) büyük parçalar doğrudan işletim sisteminden alınır ve geri verilir.
pub const BIG: i64 = 20;
const CHUNK: i64 = 1 << 22;
/// Ayırıcının durumu: sınıf başına boş listesi (64), sonra sıradaki boş adres ve sonu; denetim kipinde canlı parça sayısı;
/// sonra ondalık yazımının tamponu (boy + en çok 24 bayt) ve harf imleci.
/// sonra harita özetinin iki gizli sözcüğü, standart girdinin tamponu (`girdi.rs`), en son hata izleri (`arayuz.rs`).
pub const HEAP_WORDS: u32 = CHILD + 1;
pub const LIVE: u32 = 66;
pub const TEXT: u32 = 67;
/// Harf imleci: metin, harf sırası, o harfin adresi (`yontem.rs`).
pub const CURSOR: u32 = TEXT + 5;
/// `harita.rs`: program başında doldurulur (`uret.rs`).
pub const SEED: u32 = CURSOR + 3;
/// Rastgele üretecin durumu; tohumla birlikte doldurulur. Programın başladığı an (saniye, nanosaniye; `saat.rs`).
pub const RNG: u32 = SEED + 2;
pub const START: u32 = RNG + 1;
pub const INPUT: u32 = START + 2;
/// Başlangıçtaki yığın göstergesi: komut satırı argümanları (`dosya.rs`).
pub const ARGS: u32 = INPUT + 4;
pub const TRACES: u32 = ARGS + 1;
/// Görevler (`gorev.rs`): iş parçacığının `fs` tabanı; görev mi; başlattığı açık görevler ve boş bölgeler (`NEXT` ile zincir).
pub const SELF: u32 = TRACES + super::arayuz::TRACE_WORDS;
pub const IN_TASK: u32 = SELF + 1;
pub const OPEN: u32 = IN_TASK + 1;
pub const POOL: u32 = OPEN + 1;
pub const NEXT: u32 = POOL + 1;
/// İş parçacığının numarası (bitince çekirdek sıfırlar), sarmalayıcısı, sonucunun yeri, çıktısı, panik iletisi.
pub const TID: u32 = NEXT + 1;
pub const ENV: u32 = TID + 1;
pub const RESULT: u32 = ENV + 1;
pub const OUT: u32 = RESULT + 1;
pub const MSG: u32 = OUT + 1;
/// Yalıtma çizelgeleri: (adres, uzunluk, kapasite).
pub const ROWS: u32 = MSG + 1;
pub const LATERS: u32 = ROWS + 3;
/// Yalnız ana akışın bölgesinde kullanılan ortak sözcükler: boş parça deposu, girdinin kilidi.
pub const DEPOT: u32 = LATERS + 3;
pub const INPUT_LOCK: u32 = DEPOT + 64;
/// Açık web sunucularının zinciri (`ag.rs`).
pub const NET: u32 = INPUT_LOCK + 1;
/// Çekirdekte ekran kodu koşarken 1 (`cekirdek.rs`).
pub const BUSY: u32 = NET + 1;
/// Başlatılmakta olan programa verilenlerin adresi (`program.rs`).
pub const CHILD: u32 = BUSY + 1;

/// Değerin yeri: çerçevede ardışık yazmaçlar ya da adres + uzaklık.
#[derive(Clone, Copy, Debug)]
pub enum Loc {
    Frame(u32),
    Mem(V, i32),
    /// Dizinin sıkışık öğesi (`dizi<bayt>`…): yalnız `load`, `store` ve `raw_addr` ile kullanılır.
    Small(V, i32, Num),
}

impl Loc {
    pub fn at(self, words: u32) -> Loc {
        match self {
            Loc::Frame(r) => Loc::Frame(r + words),
            Loc::Mem(b, o) => Loc::Mem(b, o + 8 * words as i32),
            Loc::Small(..) => {
                debug_assert!(words == 0, "iç hata: sıkışık öğenin içi yok");
                self
            }
        }
    }
}

/// Üretilen yardımcı fonksiyonlar. `Ty` dizinin öğe tipidir.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Rt {
    /// Windows'un karşılıkları (`windows.rs`).
    Win(super::windows::Shim),
    /// Web sunucusu ve adres kodlaması (`ag.rs`).
    NetListen,
    NetError,
    NetWait,
    NetAccept,
    NetScan,
    NetClose,
    NetText,
    NetBody,
    NetReply,
    NetSend,
    NetFail,
    UrlEncode,
    UrlDecode,
    Lossy,
    /// İşletim sistemi hatasının metni (`dosya.rs`).
    ErrorText,
    /// Standart girdiden satır, UTF-8 denetimi (`girdi.rs`).
    ReadLine,
    ReadLineShared,
    /// Görevler (`gorev.rs`). `Iso…`: yalıtma; bayrak, tek sahipli parçaların yerinde kalmasıdır.
    TaskNew,
    TaskRun(FuncId),
    TaskWait,
    TaskClose,
    TaskOut,
    TaskDie,
    Donate,
    IsoText(bool),
    IsoBox(Ty, bool),
    IsoIn(Ty, bool),
    IsoItems(Ty, bool),
    IsoMap(Ty, bool),
    IsoPush,
    IsoLater,
    Settle,
    RawItems(Ty),
    MapRaw(Ty),
    /// Dosyalar ve komut satırı (`dosya.rs`); `WriteFile(true)` sona ekler.
    ReadFile,
    WriteFile(bool),
    ReadBytes,
    WriteBytes,
    MapFile,
    TextBytes,
    ReplaceFile,
    /// Klasör ve yol (`klasor.rs`).
    PathInfo,
    ReadDir,
    OpenFile,
    FileChunk(bool),
    FileAct,
    /// Soketler (`soket.rs`).
    SockOpen,
    SockMove(bool),
    SockAct,
    /// Başka programlar (`program.rs`).
    ProcOpen,
    ProcChild,
    ProcRead,
    ProcAct,
    Environment,
    MakeDir,
    RemovePath,
    RemoveTree,
    RemoveAt,
    RenamePath,
    FileError,
    FileExists,
    Args,
    /// Saat, bekleme, rastgele sayı, tam sayı üssü (`saat.rs`); `Clock(true)` program başından beri.
    Clock(bool),
    Sleep,
    Rand,
    RandRange,
    IntPow,
    /// Matematik yordamı (`matematik.rs`).
    Math(crate::matematik::Sub),
    Utf8,
    /// Hata izi (`arayuz.rs`): ekleme (aynı kimlik mi kalıyor), metni (programı bitiren iletideki gibi mi).
    Trace(bool),
    TraceText(bool),
    Alloc,
    Free,
    Grow,
    Copy(Ty),
    Drop(Ty),
    Eq(Ty),
    StrEq,
    FloatText,
    IntText,
    /// `doğal64`.
    NatText,
    // ---- metin (`metin.rs`) ----
    NewText,
    DropText,
    Append,
    Quote,
    Show(Ty),
    // ---- metin yöntemleri (`yontem.rs`) ----
    Count,
    Chars,
    Skip,
    Sub,
    Slice,
    At,
    Find,
    Trim,
    Reverse,
    Repeat,
    Replace,
    Split,
    Letters,
    Lines,
    Join(Ty),
    Char,
    PutChar,
    FromCode,
    Case(bool),
    Compare,
    // ---- sayı biçimleri (`bicim.rs`) ----
    Fixed,
    Grouped,
    Place,
    // ---- metinden sayı (`sayi.rs`): ondalık mı ----
    Parse(bool),
    ParseError(bool),
    Midpoint,
    // ---- `T?` ve alanlı çeşit (`cesit.rs`): `Ty` değerin kendi tipidir ----
    CopyIn(Ty),
    DropIn(Ty),
    DropBox(Ty),
    OwnBox(Ty),
    EqIn(Ty),
    // ---- harita (`harita.rs`): (anahtar metin mi, girişin sözcük sayısı) ya da haritanın tipi ----
    MapFind(bool, u32),
    MapPut(bool, u32),
    MapRoom(bool, u32),
    MapIndex(bool, u32),
    MapCopy(Ty),
    MapDrop(Ty),
    MapDel(Ty),
    MapEq(Ty),
    /// Değerler mi, anahtarlar mı.
    MapList(Ty, bool),
    // ---- dizi yöntemleri (`dizi.rs`): öğe tipi ya da öğenin sözcük sayısı ----
    IndexOf(Ty),
    Sum(Ty),
    Flip(Ty),
    /// Öğe boyu (bayt).
    Gap(u32),
    Iota,
    // ---- fonksiyon değeri (`fonksiyon.rs`) ----
    DropFunc,
    DropEnv(FuncId),
    /// Ondalık mı.
    Sort(bool),
    SortNat,
    SortSmall(Num),
    SortText,
}

/// Yazılacak yerin hazırlanmış basamakları: indisler önceden, sınır denetimi `resolve`da.
pub enum Step {
    At(Loc),
    Global(GlobalId, crate::hata::Span),
    Field(u32),
    /// İndis, öğe tipi, satır.
    Idx(V, Ty, u32),
    /// Dilimin sırası, öğe tipi, satır, (başlangıç, uzunluk).
    Slice(V, Ty, u32, (V, V)),
    /// Harita anahtarı, haritanın biçimi, satır.
    Key(V, Ty, u32),
    /// Dolu olduğu bilinen `T?`nin içi (T).
    Unwrap(Rc<Ty>),
}

impl Lower<'_> {
    // ---- yerleşim ----

    /// Tek sözcüklü, değeriyle taşınan.
    pub fn scalar(&self, t: &Ty) -> bool {
        !matches!(t, Ty::Array(..) | Ty::Map(..) | Ty::Struct(_) | Ty::Optional(_) | Ty::Func(_) | Ty::Iface(_) | Ty::Unknown)
            && !self.wide(t)
    }

    /// Tek sözcüklü ve sahipliği olmayan (metin değil).
    pub fn plain(&self, t: &Ty) -> bool {
        self.scalar(t) && *t != Ty::Str
    }

    /// Tipin bu denemede desteklenmeyen parçası.
    pub fn unsupported(&self, t: &Ty, inline: &mut Vec<StructId>, seen: &mut Vec<Ty>) -> Option<&'static str> {
        match t {
            Ty::Int
            | Ty::Num(_)
            | Ty::Money
            | Ty::Bits(..)
            | Ty::Device(_)
            | Ty::Float
            | Ty::Unit(_)
            | Ty::Bool
            | Ty::Str
            | Ty::Nil
            | Ty::Never
            | Ty::Func(_) => None,
            Ty::Array(x, _) => self.unsupported(x, &mut Vec::new(), seen),
            Ty::Struct(s) => {
                if inline.contains(s) {
                    return Some("kendini doğrudan içeren yapı");
                }
                if seen.contains(t) {
                    return None;
                }
                seen.push(t.clone());
                inline.push(*s);
                let r = self.c.structs[*s as usize].fields.iter().find_map(|(_, f)| self.unsupported(f, inline, seen));
                inline.pop();
                r
            }
            Ty::Iface(_) | Ty::Unknown => {
                if seen.contains(t) {
                    return None;
                }
                seen.push(t.clone());
                self.holders(t).iter().find_map(|x| self.unsupported(x, &mut Vec::new(), seen))
            }
            Ty::Map(k, v) if k.is_hashable() => {
                self.unsupported(k, &mut Vec::new(), seen).or_else(|| self.unsupported(v, &mut Vec::new(), seen))
            }
            Ty::Optional(_) | Ty::Enum(_) => {
                if seen.contains(t) {
                    return None;
                }
                seen.push(t.clone());
                let (mut fresh, boxed) = (Vec::new(), self.on_heap(t));
                let inline = if boxed { &mut fresh } else { inline };
                match t {
                    Ty::Optional(x) => self.unsupported(x, inline, seen),
                    Ty::Enum(e) => self.c.enums[*e as usize]
                        .variants
                        .iter()
                        .flat_map(|v| &v.fields)
                        .find_map(|(_, f)| self.unsupported(f, inline, seen)),
                    _ => unreachable!(),
                }
            }
            _ => Some("bu tipte değer"),
        }
    }

    pub fn words(&self, t: &Ty) -> u32 {
        match t {
            Ty::Array(..) => 3,
            Ty::Struct(s) => {
                self.c.structs[*s as usize].fields.iter().map(|(_, f)| self.words(f)).sum::<u32>().max(1) + self.traced(t) as u32
            }
            Ty::Optional(_) | Ty::Enum(_) if self.on_heap(t) => 1,
            Ty::Optional(x) => self.opt_off(x) + self.words(x),
            Ty::Enum(e) if self.wide(t) => 1 + self.payload_words(*e) + self.traced(t) as u32,
            _ => 1,
        }
    }

    /// Dizide sıkışık duran öğenin genişliği: dar sayılar ve `mantık` (bir bayt).
    pub fn dense(t: &Ty) -> Option<Num> {
        match t {
            Ty::Num(n) | Ty::Bits(_, n) if n.bits() < 64 => Some(*n),
            Ty::Bool => Some(Num::U8),
            _ => None,
        }
    }

    /// Dizi öğesinin boyu (bayt): sıkışık duranlar dışında 8'in katıdır.
    pub fn size(&self, t: &Ty) -> i64 {
        Self::dense(t).map_or(8 * self.words(t) as i64, |n| n.bits() as i64 / 8)
    }

    /// Dizi tamponunda `b + o` adresindeki `t` öğesi.
    pub fn cell(&self, t: &Ty, b: V, o: i32) -> Loc {
        Self::dense(t).map_or(Loc::Mem(b, o), |n| Loc::Small(b, o, n))
    }

    /// `n` öğeyi topluca kopyalar.
    pub fn move_items(&mut self, t: &Ty, to: V, from: V, n: V) {
        let size = self.size(t);
        let k = self.calc(Bin::Mul, n, V::K(if size < 8 { size } else { size / 8 }));
        self.put(if size < 8 { Op::MoveBytes(to, from, k) } else { Op::MoveMem(to, from, k) });
    }

    /// `bytes` baytlık öğeleri topluca kopyalar.
    pub fn move_span(&mut self, t: &Ty, to: V, from: V, bytes: V) {
        if self.size(t) < 8 {
            return self.put(Op::MoveBytes(to, from, bytes));
        }
        let k = self.bit(super::ara::Bit::Shr, bytes, V::K(3));
        self.put(Op::MoveMem(to, from, k));
    }

    fn field_off(&self, s: StructId, i: u32) -> u32 {
        self.c.structs[s as usize].fields[..i as usize].iter().map(|(_, f)| self.words(f)).sum()
    }

    /// Değerin içindeki sahipler: (sözcük uzaklığı, tip). Dizi, metin, kutu ya da yerinde duran (durumuna göre sahip taşıyan) çeşit.
    /// `T?`nin içi de listededir: `yok`ken sözcükleri 0'dır.
    pub fn handles(&self, t: &Ty) -> Vec<(u32, Ty)> {
        match t {
            Ty::Array(..) | Ty::Map(..) | Ty::Str | Ty::Func(_) => vec![(0, t.clone())],
            _ if self.on_heap(t) => vec![(0, t.clone())],
            Ty::Optional(x) => self.handles(x).into_iter().map(|(o, y)| (self.opt_off(x) + o, y)).collect(),
            Ty::Enum(e) if self.c.enums[*e as usize].variants.iter().any(|v| v.fields.iter().any(|f| !self.handles(&f.1).is_empty())) => {
                vec![(0, t.clone())]
            }
            Ty::Struct(s) => {
                let (mut out, mut at) = (Vec::new(), 0);
                for (_, f) in &self.c.structs[*s as usize].fields {
                    out.extend(self.handles(f).into_iter().map(|(o, x)| (at + o, x)));
                    at += self.words(f);
                }
                out
            }
            _ => vec![],
        }
    }

    /// Ondalık sözcüklerin uzaklıkları.
    fn float_words(&self, t: &Ty, at: u32, out: &mut Vec<u32>) {
        match t {
            Ty::Float | Ty::Unit(_) => out.push(at),
            Ty::Optional(x) if !self.on_heap(t) => self.float_words(x, at + self.opt_off(x), out),
            Ty::Struct(s) => {
                let mut at = at;
                for (_, f) in &self.c.structs[*s as usize].fields {
                    self.float_words(f, at, out);
                    at += self.words(f);
                }
            }
            _ => {}
        }
    }

    // ---- temel işlemler ----

    pub fn load_ty(&mut self, l: Loc, t: &Ty) -> V {
        match l {
            Loc::Mem(b, o) if t.is_float() => {
                let d = self.tmp_of(t);
                self.put(Op::Load(d, b, o));
                V::R(d)
            }
            _ => self.load(l),
        }
    }

    pub fn load(&mut self, l: Loc) -> V {
        match l {
            Loc::Frame(r) => V::R(r),
            Loc::Mem(b, o) => {
                let d = self.tmp();
                self.put(Op::Load(d, b, o));
                V::R(d)
            }
            Loc::Small(b, o, n) => {
                let d = self.tmp();
                self.put(Op::LoadN(d, b, o, n));
                V::R(d)
            }
        }
    }

    pub fn store(&mut self, l: Loc, v: V) {
        self.put(match l {
            Loc::Frame(r) => Op::Mov(r, v),
            Loc::Mem(b, o) => Op::Store(b, o, v),
            Loc::Small(b, o, n) => Op::StoreN(b, o, v, n),
        });
    }

    /// Değerin 8 baytlık sözcüklerinin adresi. Sıkışık öğe için geçici bir sözcüğe konmuş kopyasınınki.
    pub fn addr(&mut self, l: Loc) -> V {
        if let Loc::Small(..) = l {
            let v = self.load(l);
            let t = self.scratch(1);
            self.store(t, v);
            return self.addr(t);
        }
        self.raw_addr(l)
    }

    /// Yerin kendi adresi (öğeleri topluca taşımak için).
    pub fn raw_addr(&mut self, l: Loc) -> V {
        if let Loc::Mem(b, 0) | Loc::Small(b, 0, _) = l {
            return b;
        }
        let d = self.tmp();
        self.put(match l {
            Loc::Frame(r) => Op::Addr(d, r),
            Loc::Mem(b, o) | Loc::Small(b, o, _) => Op::Wrap(Bin::Add, d, b, V::K(o as i64)),
        });
        V::R(d)
    }

    pub fn rt(&mut self, k: Rt, args: Vec<V>) -> V {
        let (f, d) = (self.helper(k), self.tmp());
        self.put(Op::Rt { f, args, d, d2: None });
        V::R(d)
    }

    pub fn words_copy(&mut self, n: u32, dst: Loc, src: Loc) {
        if n > 8 {
            let (d, s) = (self.addr(dst), self.addr(src));
            self.put(Op::MoveMem(d, s, V::K(n as i64)));
            return;
        }
        for i in 0..n {
            let save = self.free;
            let v = self.load(src.at(i));
            self.store(dst.at(i), v);
            self.free = save;
        }
    }

    /// Dolu olmayan yere derin kopya.
    pub fn copy(&mut self, t: &Ty, dst: Loc, src: Loc) {
        if matches!(t, Ty::Array(..)) {
            return self.copy_owner(t, dst, src);
        }
        let hs = self.handles(t);
        self.words_copy(self.words(t), dst, src);
        for (o, x) in hs {
            self.copy_owner(&x, dst.at(o), src.at(o));
        }
    }

    /// Sahip olunan değerin kopyası; dizi dışındakilerin sözcükleri `dst`ye konmuş olmalı. `yok` olan `T?`nin içindeki metin 0'dır.
    pub fn copy_owner(&mut self, t: &Ty, dst: Loc, src: Loc) {
        let Ty::Array(x, _) = t else {
            if !matches!(t, Ty::Str | Ty::Map(..) | Ty::Func(_)) {
                return self.copy_case(t, dst);
            }
            let (v, skip) = (self.load(dst), self.label());
            self.put(Op::Br(Cc::E, v, V::K(0), skip));
            if *t == Ty::Str {
                self.retain(v);
            } else if matches!(t, Ty::Func(_)) {
                self.retain_func(v);
            } else {
                let q = self.rt(Rt::MapCopy(t.clone()), vec![v]);
                self.store(dst, q);
            }
            return self.put(Op::Label(skip));
        };
        let (p, n) = (self.load(src), self.load(src.at(1)));
        let q = self.rt(Rt::Copy((**x).clone()), vec![p, n]);
        self.store(dst, q);
        self.store(dst.at(1), n);
        self.store(dst.at(2), n);
    }

    /// Taşıma: kaynak boş kalır.
    pub fn shift(&mut self, t: &Ty, dst: Loc, src: Loc) {
        self.words_copy(self.words(t), dst, src);
        self.zero(t, src);
    }

    pub fn zero(&mut self, t: &Ty, l: Loc) {
        for (o, x) in self.handles(t) {
            (0..self.words(&x)).for_each(|i| self.store(l.at(o + i), V::K(0)));
        }
    }

    /// Değerin dizilerini ve metinlerini bırakır; yer boş kalır.
    pub fn drop(&mut self, t: &Ty, l: Loc) {
        for (o, x) in self.handles(t) {
            let save = self.free;
            let (h, skip) = (l.at(o), self.label());
            if !matches!(x, Ty::Str | Ty::Array(..) | Ty::Map(..) | Ty::Func(_)) {
                self.drop_case(&x, h);
                self.zero(&x, h);
                self.free = save;
                continue;
            }
            let p = self.load(h);
            self.put(Op::Br(Cc::E, p, V::K(0), skip));
            if let Ty::Array(y, _) = &x {
                let (n, c) = (self.load(h.at(1)), self.load(h.at(2)));
                self.rt(Rt::Drop((**y).clone()), vec![p, n, c]);
            } else if matches!(x, Ty::Map(..)) {
                self.rt(Rt::MapDrop(x.clone()), vec![p]);
            } else if matches!(x, Ty::Func(_)) {
                self.rt(Rt::DropFunc, vec![p]);
            } else {
                self.rt(Rt::DropText, vec![p]);
            }
            self.zero(&x, h);
            self.put(Op::Label(skip));
            self.free = save;
        }
    }

    pub fn replace(&mut self, t: &Ty, dst: Loc, tmp: Loc) {
        self.drop(t, dst);
        self.shift(t, dst, tmp);
    }

    // ---- bölgeler ----

    fn region(&mut self, t: &Ty) -> Loc {
        let l = self.bare_region(t);
        if !self.handles(t).is_empty() {
            self.owned.push((l, t.clone()));
        }
        l
    }

    /// Sahibi olmayan bölge: sıfırlanmaz, bırakılmaz.
    fn bare_region(&mut self, t: &Ty) -> Loc {
        let l = Loc::Frame(FIX + self.f.fixed);
        let mut fs = Vec::new();
        self.float_words(t, self.f.fixed, &mut fs);
        self.f.floats.extend(fs.into_iter().map(|w| FIX + w));
        self.f.regions.push((self.f.fixed, self.words(t)));
        self.f.fixed += self.words(t);
        l
    }

    /// İfade için boş bir geçici bölge: varsa bitmiş bir bloğunki. Döngünün önceki turundan ya da o bloktan kalan bırakılır.
    pub fn temp(&mut self, t: &Ty) -> Loc {
        let l = match self.spare.iter().position(|(x, _)| x == t) {
            Some(i) => self.spare.swap_remove(i).1,
            None => self.region(t),
        };
        self.taken.push((t.clone(), l));
        self.drop(t, l);
        l
    }

    /// Çok sözcüklü yerelin bölgesi.
    pub fn local(&mut self, id: LocalId, t: &Ty) -> Loc {
        if let Some(l) = self.places.get(&id) {
            return *l;
        }
        let l = self.region(t);
        self.places.insert(id, l);
        l
    }

    /// Denetim kipi: sonda küreseller de bırakılır ki canlı kalan yalnız sızıntı olsun (olağan kipte süreçle birlikte gider).
    pub fn drop_globals(&mut self) {
        let c = self.c;
        for (g, i) in c.globals.iter().enumerate() {
            if !self.plain(&i.ty) && self.unsupported(&i.ty, &mut Vec::new(), &mut Vec::new()).is_none() {
                let l = self.global(g as GlobalId, None);
                self.drop(&i.ty, l);
            }
        }
    }

    /// Girişte sıfırlama ve tek çıkışta bırakma (değişmez 1).
    pub fn finish_owned(&mut self) {
        self.taken.clear();
        self.spare.clear();
        let owned = std::mem::take(&mut self.owned);
        if owned.is_empty() {
            return;
        }
        let (rv, rc, end) = (self.tmp(), self.tmp(), self.label());
        let body = std::mem::take(&mut self.f.code);
        owned.iter().for_each(|(l, t)| self.zero(t, *l));
        for op in body {
            if let Op::Ret(v, ch) = op {
                self.put(Op::Mov(rv, v));
                self.put(Op::Mov(rc, ch));
                self.put(Op::Jmp(end));
            } else {
                self.put(op);
            }
        }
        self.put(Op::Label(end));
        owned.iter().for_each(|(l, t)| self.drop(t, *l));
        self.put(Op::Ret(V::R(rv), V::R(rc)));
    }

    // ---- okuma ----

    fn root_loc(&mut self, e: &E) -> Loc {
        match &e.kind {
            EK::Local(id) if self.scalar(&e.ty) => self.places.get(id).copied().unwrap_or(Loc::Frame(*id)),
            EK::Local(id) => self.local(*id, &e.ty),
            EK::Global(g) => {
                let line = self.line(e.span);
                self.loan_check(*g, e.span, line);
                self.global(*g, (!self.f.is_main).then_some(line))
            }
            _ => unreachable!("iç hata: yer kökü değil"),
        }
    }

    fn global(&mut self, g: GlobalId, chk: Option<u32>) -> Loc {
        let d = self.tmp();
        self.put(Op::GlobalAddr(d, g, chk));
        Loc::Mem(V::R(d), 0)
    }

    /// Değerin durduğu yer (yalnız okumak için). Yer olmayan ifade geçici bölgeye kurulur.
    pub fn read(&mut self, e: &E) -> Loc {
        match &e.kind {
            EK::Local(_) | EK::Global(_) => self.root_loc(e),
            EK::Field(o, i) => {
                let Ty::Struct(s) = o.ty else { unreachable!("iç hata: yapı olmayan alan") };
                if !self.check_ty(&o.ty, o.span) {
                    return Loc::Frame(0);
                }
                let off = self.field_off(s, *i);
                self.read(o).at(off)
            }
            EK::Index(o, i, IndexKind::Array) => {
                if !self.check_ty(&o.ty, o.span) {
                    return Loc::Frame(0);
                }
                let l = self.read_operand(o, &[i]);
                let v = self.expr(i);
                // Sabit tablonun boyu bellidir: sığdığı kanıtlı sıra denetlenmez (`t[(c ^ b) & 0xff]`, 256 öğe).
                if let EK::Local(id) = o.kind
                    && self.table_len.get(&id).is_some_and(|n| most(i).is_some_and(|m| m < *n))
                {
                    let (base, t) = (self.load(l), self.tmp());
                    self.at_index(t, base, v, self.size(&e.ty));
                    return self.cell(&e.ty, V::R(t), 0);
                }
                let line = self.line(e.span);
                self.elem(l, v, &e.ty, line)
            }
            EK::Index(o, i, IndexKind::Map) => {
                if !self.check_ty(&o.ty, o.span) {
                    return Loc::Frame(0);
                }
                let line = self.line(e.span);
                self.read_key(o, i, line)
            }
            EK::Unwrap(x) => {
                if !self.check_ty(&x.ty, x.span) {
                    return Loc::Frame(0);
                }
                let l = self.read(x);
                self.opt_payload(&x.ty, l)
            }
            EK::Upcast(x) if x.ty.is_unknown() => {
                let l = self.read(x);
                self.held_value(l)
            }
            // Görev kapanana dek sonucu yerinde durur ve değişmez.
            EK::Native(n, args) if Native::ALL[*n as usize] == Native::GorevSonuc => {
                if !self.check_ty(&e.ty, e.span) {
                    return Loc::Frame(0);
                }
                self.task_result(&args[0], e.span)
            }
            EK::VariantField(x, tag, i) => {
                if !self.check_ty(&x.ty, x.span) {
                    return Loc::Frame(0);
                }
                let l = self.read(x);
                self.variant_field(&x.ty, l, *tag, *i)
            }
            // Gizli yerelde duran değer (ham bellek, geçici argüman) oradan okunur: ona yazacak başka ad yoktur.
            EK::Seq(ss, x)
                if !self.scalar(&e.ty) && matches!(x.kind, EK::Local(l) if ss.iter().any(|s| matches!(s, S::Let(t, _) if *t == l))) =>
            {
                ss.iter().for_each(|s| self.stmt(s));
                self.read(x)
            }
            _ => {
                let t = self.temp(&e.ty);
                self.into(e, t);
                t
            }
        }
    }

    /// Sonraki ifadeler kökünü değiştirebiliyorsa değerin kopyası.
    pub fn read_operand(&mut self, e: &E, later: &[&E]) -> Loc {
        if !self.later_writes(e, later) {
            return self.read(e);
        }
        let t = self.temp(&e.ty);
        self.into(e, t);
        t
    }

    pub fn read_scalar(&mut self, e: &E) -> V {
        let l = self.read(e);
        self.load_ty(l, &e.ty)
    }

    /// Dizinin i. öğesinin yeri; sınır denetimli.
    fn elem(&mut self, h: Loc, i: V, x: &Ty, line: u32) -> Loc {
        if let V::R(k) = i
            && self.nonneg.remove(&k)
        {
            // Dilimin sırası az önce denetlendi (`slice_at`), bu ikinci denetim yedektir. Geçici numarası fonksiyon boyunca
            // yazmaç tutar: uzunluğun yerini adres, sıranın yerini öğenin adresi alır.
            let len = self.load(h.at(1));
            let lits = ["dizi sınırı aşıldı: indeks ", ", dizinin uzunluğu "].map(|t| Piece::Lit(self.str(t)));
            self.put(Op::PanicIf(Cc::Ae, i, len, vec![lits[0], Piece::Int(i), lits[1], Piece::Int(len)], line));
            let base = match (h, len) {
                (Loc::Mem(b, o), V::R(d)) => {
                    self.put(Op::Load(d, b, o));
                    len
                }
                _ => self.load(h),
            };
            let size = self.size(x);
            if size != 1 && size != 8 {
                self.put(Op::Wrap(Bin::Mul, k, i, V::K(size)));
                self.put(Op::Wrap(Bin::Add, k, base, i));
            } else {
                self.at_index(k, base, i, size);
            }
            return self.cell(x, i, 0);
        }
        let (base, len) = (self.load(h), self.load(h.at(1)));
        // Tek işaretsiz karşılaştırma sınır içini tanır; eksi indis yavaş yolda sondan sayılır.
        let (t, ok) = (self.tmp(), self.label());
        let (a, b) = (self.str("dizi sınırı aşıldı: indeks "), self.str(", dizinin uzunluğu "));
        let text = vec![Piece::Lit(a), Piece::Int(i), Piece::Lit(b), Piece::Int(len)];
        self.put(Op::Mov(t, i));
        if matches!(i, V::K(0..)) {
            self.put(Op::PanicIf(Cc::Ae, i, len, text, line));
        } else {
            self.put(Op::Br(Cc::B, i, len, ok));
            self.put(Op::Wrap(Bin::Add, t, i, len));
            self.put(Op::PanicIf(Cc::Ae, V::R(t), len, text, line));
            self.put(Op::Label(ok));
        }
        self.at_index(t, base, V::R(t), self.size(x));
        self.cell(x, V::R(t), 0)
    }

    /// d = taban + i · öğe boyu (bayt).
    pub fn at_index(&mut self, d: u32, base: V, i: V, size: i64) {
        match size {
            8 => self.put(Op::Lea(d, base, i)),
            1 => self.put(Op::Wrap(Bin::Add, d, base, i)),
            _ => {
                self.put(Op::Wrap(Bin::Mul, d, i, V::K(size)));
                self.put(Op::Wrap(Bin::Add, d, base, V::R(d)));
            }
        }
    }

    // ---- yer olarak kullanma ----

    /// Yerin yan etkili kısımları (indisler) soldan sağa; sınır denetimi `resolve`a kalır (sanal makinedeki sıra).
    pub fn prepare(&mut self, e: &E, out: &mut Vec<Step>, later: &[&E]) {
        match &e.kind {
            EK::Global(g) => out.push(Step::Global(*g, e.span)),
            EK::Local(_) => {
                let l = self.root_loc(e);
                out.push(Step::At(l));
            }
            EK::Field(o, i) => {
                self.prepare(o, out, later);
                let Ty::Struct(s) = o.ty else { unreachable!("iç hata: yapı olmayan alan") };
                out.push(Step::Field(self.field_off(s, *i)));
            }
            EK::Index(o, i, IndexKind::Array) => {
                let next: Vec<&E> = std::iter::once(&**i).chain(later.iter().copied()).collect();
                self.prepare(o, out, &next);
                if let Some((i, st, ln)) = crate::dilim::slice_at(i) {
                    let v = self.operand(i, later);
                    let of = (self.expr(st), self.expr(ln));
                    out.push(Step::Slice(v, e.ty.clone(), self.line(e.span), of));
                    return;
                }
                let v = self.operand(i, later);
                out.push(Step::Idx(v, e.ty.clone(), self.line(e.span)));
            }
            EK::Index(o, i, IndexKind::Map) => {
                let next: Vec<&E> = std::iter::once(&**i).chain(later.iter().copied()).collect();
                self.prepare(o, out, &next);
                let v = self.operand(i, later);
                out.push(Step::Key(v, o.ty.clone(), self.line(e.span)));
            }
            EK::Unwrap(x) => {
                self.prepare(x, out, later);
                let Ty::Optional(t) = &x.ty else { unreachable!("iç hata: yok olamayan değer açılıyor") };
                out.push(Step::Unwrap(t.clone()));
            }
            _ => {
                let l = if self.scalar(&e.ty) {
                    self.no("bu ifadeyi yerinde değiştirme", e.span);
                    Loc::Frame(0)
                } else {
                    self.read(e)
                };
                out.push(Step::At(l));
            }
        }
    }

    pub fn resolve(&mut self, steps: &[Step]) -> Loc {
        let mut l = Loc::Frame(0);
        for s in steps {
            l = match s {
                Step::At(x) => *x,
                Step::Global(g, sp) => {
                    let line = self.line(*sp);
                    self.loan_check(*g, *sp, line);
                    self.global(*g, (!self.f.is_main).then_some(line))
                }
                Step::Field(o) => l.at(*o),
                Step::Idx(v, x, line) => self.elem(l, *v, x, *line),
                Step::Slice(v, x, line, of) => {
                    let k = self.slice_at(*v, *of, *line);
                    self.elem(l, k, x, *line)
                }
                Step::Key(k, t, line) => self.at_key(l, *k, t, *line),
                Step::Unwrap(t) => self.opt_place(&Ty::Optional(t.clone()), l),
            };
        }
        l
    }

    /// Sağ taraf yan etkisizse önce yer çözülür, sonra değer; değilse tersi (sanal makinedeki sıra).
    fn place_and_value(&mut self, place: &E, steps: &[Step], v: &E) -> (Loc, Val) {
        if pure_expr(v) && !reads_above(place, v) {
            let l = self.resolve(steps);
            return (l, self.val(v));
        }
        let x = self.val(v);
        (self.resolve(steps), x)
    }

    pub fn val(&mut self, e: &E) -> Val {
        if self.plain(&e.ty) {
            return Val::One(self.expr(e));
        }
        let t = self.temp(&e.ty);
        self.into(e, t);
        Val::Many(t)
    }

    pub fn put_val(&mut self, t: &Ty, dst: Loc, v: Val) {
        match v {
            Val::One(v) => self.store(dst, v),
            Val::Many(s) => self.replace(t, dst, s),
        }
    }

    pub fn set_field(&mut self, o: &E, i: u32, v: &E) {
        if !self.check_ty(&o.ty, o.span) {
            return;
        }
        let Ty::Struct(s) = o.ty else { unreachable!("iç hata: yapı olmayan alan") };
        let place = E { kind: EK::Field(Box::new(o.clone()), i), ty: v.ty.clone(), span: o.span };
        if self.grow_text(&place, v) {
            return;
        }
        let mut steps = Vec::new();
        self.prepare(o, &mut steps, &[v]);
        let (l, x) = self.place_and_value(o, &steps, v);
        let off = self.field_off(s, i);
        self.put_val(&v.ty, l.at(off), x);
    }

    pub fn set_index(&mut self, o: &E, i: &E, v: &E) {
        if !self.check_ty(&o.ty, o.span) {
            return;
        }
        let mut steps = Vec::new();
        self.prepare(o, &mut steps, &[i, v]);
        let at = crate::dilim::slice_at(i);
        let mut ri = self.operand(at.map_or(i, |s| s.0), &[v]);
        let (l, x) = self.place_and_value(o, &steps, v);
        if let Some((_, st, ln)) = at {
            let (of, line) = ((self.expr(st), self.expr(ln)), self.line(o.span));
            ri = self.slice_at(ri, of, line);
        }
        let d = if matches!(o.ty, Ty::Map(..)) {
            self.put_key(&o.ty, l, ri)
        } else {
            let line = self.line(o.span);
            self.elem(l, ri, &v.ty, line)
        };
        self.put_val(&v.ty, d, x);
    }

    /// `sabit y = tablo[k]`: yalnız okunan yerel, kaynağı değişmiyorsa kopyalanmaz; adı kaynağın yeridir (`erisim::Lends`).
    pub fn lend(&mut self, id: LocalId, e: &E, rest: &[S]) -> bool {
        if let Some(t) = self.table_bytes(e)
            && self.lends.lend_table(id)
        {
            self.table_len.insert(id, t.1 as i64);
            let l = self.table(&e.ty, t);
            self.places.insert(id, l);
            return true;
        }
        // Küçük, belleği olmayan değer kopyayla yazmaçta kalır; o daha hızlıdır.
        if self.scalar(&e.ty) && e.ty != Ty::Str || self.handles(&e.ty).is_empty() && self.words(&e.ty) <= 8 {
            return false;
        }
        // `h.al(k)`: `T?` kapta durmaz, dış sözcükleri yerelin kendi bölgesinde kurulur.
        let got = crate::erisim::got_from(e);
        let steady = match got {
            Some((x, k)) => !self.on_heap(&e.ty) && !self.later_writes(x, &[k]) && self.steady(x) && self.check_ty(&e.ty, e.span),
            None => self.steady(e),
        };
        if !steady || !self.lends.lend(self.c, &self.gwrites, id, e, rest) {
            return false;
        }
        if let Some((x, k)) = got {
            let l = self.bare_region(&e.ty);
            self.view_into(x, k, &e.ty, l);
            self.places.insert(id, l);
            return true;
        }
        match self.read(e) {
            l @ Loc::Frame(_) => self.places.insert(id, l),
            l => {
                let a = self.addr(l);
                self.put(Op::Mov(id, a));
                self.places.insert(id, Loc::Mem(V::R(id), 0))
            }
        };
        true
    }

    /// Sabit tablonun bellekteki baytları ve öğe sayısı.
    fn table_bytes(&self, e: &E) -> Option<(Vec<u8>, usize)> {
        let xs = crate::erisim::table_items(e)?;
        let n = self.size(&Self::item_of(&e.ty)) as usize;
        Some((xs.iter().flat_map(|v| v.to_le_bytes().into_iter().take(n)).collect(), xs.len()))
    }

    /// Sabit tablonun yeri: bırakılmayan bölgede adres, uzunluk, sığa 0.
    fn table(&mut self, t: &Ty, (bytes, n): (Vec<u8>, usize)) -> Loc {
        let k = self.tables.iter().position(|x| *x == bytes).unwrap_or_else(|| {
            self.tables.push(bytes);
            self.tables.len() - 1
        });
        let (l, p) = (self.bare_region(t), self.tmp());
        self.put(Op::Items(p, k as u32));
        self.store(l, V::R(p));
        self.store(l.at(1), V::K(n as i64));
        self.store(l.at(2), V::K(0));
        l
    }

    /// Okununca geçici bölgeye değil kaynağın kendisine varan yer mi? Kopyasız değerin parçası, o kapanınca gideceği için sayılmaz.
    fn steady(&mut self, e: &E) -> bool {
        self.check_ty(&e.ty, e.span)
            && !self.c.is_unique(&e.ty)
            && match &e.kind {
                EK::Local(_) | EK::Global(_) => true,
                EK::Field(x, _) | EK::Unwrap(x) => self.steady(x),
                EK::Index(x, i, IndexKind::Array | IndexKind::Map) => !self.later_writes(x, &[i]) && self.steady(x),
                _ => false,
            }
    }

    /// Hiçbir yeri okumadan kurulan değer (`yok`, `Artı`): eskisi bırakılıp yerine yazılır, geçici bölge gerekmez.
    fn bare_value(&self, e: &E) -> bool {
        match &e.kind {
            EK::Nil => matches!(e.ty, Ty::Optional(_)),
            EK::Wrap(x) => self.bare_value(x),
            EK::NewVariant(_, _, xs) => xs.is_empty(),
            _ => false,
        }
    }

    /// Yerele atama (`Let` de: döngüde önceki turun değeri bırakılır).
    pub fn set_local(&mut self, id: LocalId, e: &E, fresh: bool) {
        if !self.check_ty(&e.ty, e.span) {
            return;
        }
        if self.plain(&e.ty) {
            return match self.places.get(&id).copied() {
                Some(l) => {
                    let v = self.expr(e);
                    self.store(l, v);
                }
                None => self.expr_to(e, id),
            };
        }
        let l = self.local(id, &e.ty);
        if fresh || self.bare_value(e) {
            self.drop(&e.ty, l);
            self.into(e, l);
        } else if !self.grow_text(&E { kind: EK::Local(id), ty: e.ty.clone(), span: e.span }, e) {
            let t = self.temp(&e.ty);
            self.into(e, t);
            self.replace(&e.ty, l, t);
        }
    }

    pub fn set_global(&mut self, g: GlobalId, e: &E) {
        if self.grow_text(&E { kind: EK::Global(g), ty: e.ty.clone(), span: e.span }, e) {
            return;
        }
        if self.plain(&e.ty) {
            let (v, line) = (self.expr(e), self.line(e.span));
            self.loan_check(g, crate::hata::Span::default(), line);
            return self.put(Op::SetGlobal(g, v));
        }
        if !self.check_ty(&e.ty, e.span) {
            return;
        }
        let t = self.temp(&e.ty);
        self.into(e, t);
        let line = self.line(e.span);
        self.loan_check(g, crate::hata::Span::default(), line);
        let l = self.global(g, None);
        self.replace(&e.ty, l, t);
        self.put(Op::GlobalReady(g));
    }

    // ---- değer kurma ----

    /// Çok sözcüklü değeri boş bir yere kurar (değişmez 2).
    pub fn into(&mut self, e: &E, dst: Loc) {
        if !self.check_ty(&e.ty, e.span) {
            return;
        }
        if self.text_into(e, dst) {
            return;
        }
        match &e.kind {
            EK::Nil if matches!(e.ty, Ty::Optional(_)) => self.store(dst, V::K(0)),
            // `yakala` sonucunun yer tutucusu: okunmadan önce mutlaka yazılır.
            EK::Nil => {}
            EK::Wrap(x) => self.wrap_into(x, &e.ty, dst),
            EK::NewVariant(_, tag, xs) => self.variant_into(&e.ty, *tag, xs, dst),
            EK::Coalesce(a, b) => self.coalesce_into(a, b, dst),
            EK::OptChain(t, a, b) => self.chain(*t, a, b, Some(dst)),
            EK::NewStruct(_, xs) => {
                let mut at = 0;
                for x in xs {
                    self.into_any(x, dst.at(at));
                    at += self.words(&x.ty);
                }
                self.no_trace(&e.ty, dst);
            }
            EK::Upcast(x) if !x.ty.is_unknown() => self.upcast_into(x, &e.ty, dst),
            EK::CallIface(o, i, m, args) => {
                self.call_iface(o, *i, *m, args, Some(dst), e);
            }
            EK::Array(xs) if xs.is_empty() => self.zero(&e.ty, dst),
            EK::Array(xs) => {
                let size = self.size(&xs[0].ty);
                let p = self.rt(Rt::Alloc, vec![V::K(size * xs.len() as i64)]);
                // Uzunluk öğe öğe artar: yarıda çıkılırsa yalnız kurulmuş öğeler bırakılır.
                self.store(dst, p);
                self.store(dst.at(1), V::K(0));
                self.store(dst.at(2), V::K(xs.len() as i64));
                for (i, x) in xs.iter().enumerate() {
                    let save = self.free;
                    let l = self.cell(&x.ty, p, size as i32 * i as i32);
                    self.zero(&x.ty, l);
                    self.store(dst.at(1), V::K(i as i64 + 1));
                    self.into_any(x, l);
                    self.free = save;
                }
            }
            EK::Map(pairs) => self.map_into(&e.ty, pairs, dst),
            EK::Local(_)
            | EK::Global(_)
            | EK::Field(..)
            | EK::Index(_, _, IndexKind::Array | IndexKind::Map)
            | EK::Unwrap(_)
            | EK::Upcast(_)
            | EK::VariantField(..) => {
                let s = self.read(e);
                self.copy(&e.ty, dst, s);
            }
            EK::Call(f, _) if self.c.sigs[*f as usize].two_channel => self.result_into(e, dst),
            EK::Native(n, _) if throws_id(*n) => self.result_into(e, dst),
            EK::Call(f, args) => self.call(*f, args, Dest::Many(dst), None, e.span),
            EK::CallValue(f, args) => {
                self.call_value(f, args, Some(dst), e);
            }
            EK::Closure(f, caps) => self.func_into(*f, caps, dst),
            EK::FuncRef(f) => self.func_into(*f, &[], dst),
            EK::Seq(ss, x) => {
                ss.iter().for_each(|s| self.stmt(s));
                self.into(x, dst);
            }
            EK::Native(n, _) if !self.check_target(Native::ALL[*n as usize], e.span) => {}
            EK::Native(n, args) => match Native::ALL[*n as usize] {
                Native::GorevSonuc => {
                    let s = self.read(e);
                    self.copy(&e.ty, dst, s);
                }
                Native::DiziKopya | Native::Kopya => {
                    let s = self.read(&args[0]);
                    self.copy(&e.ty, dst, s);
                }
                Native::IzBasla => {
                    self.into(&args[0], dst);
                    self.start_trace(&e.ty, dst, e.span);
                }
                Native::Oku => self.input_line(e, dst),
                Native::Argumanlar => self.args_into(e, dst),
                Native::DiziCikar => {
                    let s = self.pop(&args[0], e);
                    self.shift(&e.ty, dst, s);
                }
                n @ (Native::MetinBul | Native::DiziBul) => self.search_into(n, args, dst),
                Native::HaritaAl | Native::DiziAl => self.get_into(&args[0], &args[1], &e.ty, dst),
                n if matches!(args.first().map(|a| &a.ty), Some(Ty::Array(..))) => {
                    if self.check_ty(&args[0].ty, args[0].span) && !self.list_into(n, args, e, dst) {
                        self.no(&format!("dizinin '{}' yöntemi", n.name()), e.span);
                    }
                }
                n => match self.map_list(n, args).or_else(|| self.text_array(n, args)).or_else(|| self.program_array(n, args)) {
                    Some((p, n)) => [p, n, n].into_iter().enumerate().for_each(|(i, v)| self.store(dst.at(i as u32), v)),
                    None => self.no(&format!("'{}' yerleşiği", n.name()), e.span),
                },
            },
            EK::Range(a, b, incl) => self.range_into(a, b, *incl, e, dst),
            _ => self.no("bu ifade", e.span),
        }
    }

    pub fn into_any(&mut self, e: &E, dst: Loc) {
        if self.plain(&e.ty) {
            let v = self.expr(e);
            self.store(dst, v);
        } else {
            self.into(e, dst);
        }
    }

    // ---- dönüş ve çağrı ----

    /// Çok sözcüklü dönüş; `slot`: gizli adreslerden kaçıncısı.
    pub fn ret_many(&mut self, e: &E, slot: u32) {
        if !self.check_ty(&e.ty, e.span) {
            return;
        }
        if let EK::Seq(ss, x) = &e.kind {
            ss.iter().for_each(|s| self.stmt(s));
            return self.ret_many(x, slot);
        }
        let d = self.tmp();
        self.put(Op::Param(d, self.f.params + slot));
        let dst = Loc::Mem(V::R(d), 0);
        // Kendi bölgesi olan yerel taşınır; ödünç parametre ve döngü değişkeni kopyalanır.
        if let EK::Local(id) = e.kind
            && let Some(l @ Loc::Frame(_)) = self.places.get(&id).copied()
            && !self.lends.is_lent(id)
        {
            return self.shift(&e.ty, dst, l);
        }
        // Kurma sırasında dönülebiliyorsa (`dene`, `yakala … => döndür`) çağıranın yeri yarım değerle kalırdı.
        if crate::erisim::has_stmts(e) {
            let t = self.temp(&e.ty);
            self.into(e, t);
            return self.shift(&e.ty, dst, t);
        }
        self.into(e, dst);
    }

    pub fn call(&mut self, f: FuncId, args: &[E], d: Dest, err: Option<u32>, sp: crate::hata::Span) {
        let inout = self.c.sigs[f as usize].inout.clone();
        let inout = |i: usize| inout.get(i).copied().unwrap_or(false);
        let roots: Vec<Root> = args.iter().enumerate().filter(|(i, _)| inout(*i)).filter_map(|(_, a)| Some(place_path(a)?.0)).collect();
        let (mut vs, mut late) = (Vec::new(), Vec::new());
        for (i, a) in args.iter().enumerate() {
            let later: Vec<&E> = args[i + 1..].iter().collect();
            if !self.check_ty(&a.ty, a.span) {
                return;
            }
            if inout(i) {
                let mut steps = Vec::new();
                self.prepare(a, &mut steps, &later);
                late.push((i, steps));
                vs.push(V::K(0));
            } else if self.scalar(&a.ty) && !(a.ty == Ty::Str && self.moving(f, a, &roots)) {
                let v = self.operand(a, &later);
                vs.push(v);
            } else {
                // Okunur bileşik argüman adresle geçer; çağrı sürerken değişebiliyorsa kopyası.
                let l = if self.moving(f, a, &roots) {
                    let t = self.temp(&a.ty);
                    self.into(a, t);
                    t
                } else {
                    self.read_operand(a, &later)
                };
                let p = if a.ty == Ty::Str { self.load(l) } else { self.addr(l) };
                vs.push(p);
            }
        }
        // Sıkışık öğe `değiştir` ile geçemez: geçici sözcükle gider, çağrıdan sonra geri yazılır. Çağrı sürerken dizi ödünçtedir,
        // ne okunur ne taşınır.
        let mut back = Vec::new();
        for (i, steps) in late {
            let l = self.resolve(&steps);
            if let Loc::Small(..) = l {
                let (t, v) = (self.scratch(1), self.load(l));
                self.store(t, v);
                back.push((l, t));
                vs[i] = self.addr(t);
            } else {
                vs[i] = self.addr(l);
            }
        }
        let d = match d {
            Dest::One(d) => d,
            Dest::Many(l) => {
                let p = self.addr(l);
                vs.push(p);
                self.tmp()
            }
            Dest::Split(d, ok, bad) => {
                for l in [ok, bad].into_iter().flatten() {
                    let p = self.addr(l);
                    vs.push(p);
                }
                d
            }
        };
        let (f, line) = (self.func(f), self.line(sp));
        let restore = |g: &mut Self| {
            for (l, t) in &back {
                // Çağrılan, sözcüğü adresinden yazdı: yazmaç kopyası değil bellek okunur.
                let p = g.addr(*t);
                let v = g.load(Loc::Mem(p, 0));
                g.store(*l, v);
            }
        };
        let Some(bad) = err.filter(|_| self.lends(sp) || !back.is_empty()) else {
            let open = self.loan_begin(sp);
            self.put(Op::Call { f, args: vs, d, err, line });
            self.loan_end(&open);
            return restore(self);
        };
        // Ödünç hata yolunda da kapanır.
        let (failed, ok) = (self.label(), self.label());
        let open = self.loan_begin(sp);
        self.put(Op::Call { f, args: vs, d, err: Some(failed), line });
        self.loan_end(&open);
        restore(self);
        self.put(Op::Jmp(ok));
        self.put(Op::Label(failed));
        self.loan_end(&open);
        restore(self);
        self.put(Op::Jmp(bad));
        self.put(Op::Label(ok));
    }

    /// Argümanın yeri çağrı sürerken değişebilir mi?
    fn moving(&self, f: FuncId, a: &E, roots: &[Root]) -> bool {
        is_place(a)
            && place_path(a).is_some_and(|(r, _)| {
                roots.contains(&r)
                    || matches!(r, Root::Global(g) if !self.c.globals[g as usize].constant && self.gwrites[f as usize].may_write(g))
            })
    }

    /// İki kanallı çağrının başarı değeri için yer (çok sözcüklüyse).
    pub fn split_dest(&mut self, result: &Ty, val: LocalId) -> Dest {
        let part = |i: usize| match result {
            Ty::Enum(e) => self.c.enums[*e as usize].variants[i].fields[0].1.clone(),
            _ => Ty::Nil,
        };
        let (ok, bad) = (part(0), part(1));
        let bad = (!self.scalar(&bad)).then(|| self.temp(&bad));
        if self.plain(&ok) {
            if ok.is_float() {
                self.f.floats.insert(val);
            }
            return Dest::Split(val, None, bad);
        }
        let l = self.local(val, &ok);
        self.drop(&ok, l);
        // Metin yazmaçta döner; çağıran başarı yolunda bölgeye alır.
        Dest::Split(val, (ok != Ty::Str).then_some(l), bad)
    }

    // ---- dizi yerleşikleri, dolaşma, eşitlik ----

    pub fn array_native(&mut self, n: Native, args: &[E], e: &E) -> V {
        if !self.check_ty(&args[0].ty, args[0].span) {
            return V::K(0);
        }
        let Ty::Array(x, _) = &args[0].ty else { unreachable!("iç hata: dizi değil") };
        match n {
            Native::DiziUzunluk => {
                let l = self.read(&args[0]);
                return self.load(l.at(1));
            }
            Native::DiziBosMu => {
                let l = self.read(&args[0]);
                let (n, d) = (self.load(l.at(1)), self.tmp());
                self.put(Op::Set(Cc::E, d, n, V::K(0)));
                return V::R(d);
            }
            Native::DiziEkle => {
                let size = self.size(x);
                let mut steps = Vec::new();
                self.prepare(&args[0], &mut steps, &[&args[1]]);
                let v = self.val(&args[1]);
                let h = self.resolve(&steps);
                let (len, cap, room) = (self.load(h.at(1)), self.load(h.at(2)), self.label());
                self.put(Op::Br(Cc::Ne, len, cap, room));
                let p = self.load(h);
                let (f, q, c) = (self.helper(Rt::Grow), self.tmp(), self.tmp());
                self.put(Op::Rt { f, args: vec![p, len, cap, V::K(size)], d: q, d2: Some(c) });
                self.store(h, V::R(q));
                self.store(h.at(2), V::R(c));
                self.put(Op::Label(room));
                let (base, t) = (self.load(h), self.tmp());
                self.at_index(t, base, len, size);
                let dst = self.cell(x, V::R(t), 0);
                match v {
                    Val::One(v) => self.store(dst, v),
                    Val::Many(s) => self.shift(x, dst, s),
                }
                let n = self.tmp();
                self.put(Op::Wrap(Bin::Add, n, len, V::K(1)));
                self.store(h.at(1), V::R(n));
            }
            Native::DiziCikar if self.plain(&e.ty) => {
                let l = self.pop(&args[0], e);
                return self.load_ty(l, &e.ty);
            }
            Native::DiziCikar | Native::DiziSil | Native::DiziIlk | Native::DiziSonuncu | Native::DiziIndirge if !self.plain(&e.ty) => {
                let t = self.temp(&e.ty);
                self.into(e, t);
                return if e.ty == Ty::Str { self.load(t) } else { V::K(0) };
            }
            Native::DiziTemizle => {
                let mut steps = Vec::new();
                self.prepare(&args[0], &mut steps, &[]);
                let l = self.resolve(&steps);
                self.drop(&args[0].ty, l);
            }
            _ => match self.list_value(n, args, e) {
                Some(v) => return v,
                None => self.no(&format!("dizinin '{}' yöntemi", n.name()), e.span),
            },
        }
        V::K(0)
    }

    /// Uzunluğu bir azaltır; çıkan öğenin yeri (hemen okunmalı).
    fn pop(&mut self, d: &E, e: &E) -> Loc {
        let mut steps = Vec::new();
        self.prepare(d, &mut steps, &[]);
        let h = self.resolve(&steps);
        let (len, line, k) = (self.load(h.at(1)), self.line(e.span), self.str("boş diziden öğe çıkarılamaz"));
        self.put(Op::PanicIf(Cc::E, len, V::K(0), vec![Piece::Lit(k)], line));
        let t = self.tmp();
        self.put(Op::Wrap(Bin::Sub, t, len, V::K(1)));
        self.store(h.at(1), V::R(t));
        let base = self.load(h);
        self.at_index(t, base, V::R(t), self.size(&e.ty));
        self.cell(&e.ty, V::R(t), 0)
    }

    pub fn for_array(&mut self, var: LocalId, index: Option<LocalId>, arr: &E, body: &[S]) {
        if !self.check_ty(&arr.ty, arr.span) {
            return;
        }
        let Ty::Array(x, _) = &arr.ty else { unreachable!("iç hata: dizi değil") };
        let size = self.size(x);
        // Gövde kabın köküne yazabiliyorsa döngü giriş anındaki kopyada gezer.
        let writes = place_path(arr).is_some_and(|(r, _)| crate::erisim::body_writes(self.c, body, r, &self.gwrites));
        let h = if writes {
            let t = self.temp(&arr.ty);
            self.into(arr, t);
            t
        } else {
            self.read(arr)
        };
        let (p, end, cur) = (self.tmp(), self.tmp(), self.tmp());
        let (base, len) = (self.load(h), self.load(h.at(1)));
        self.put(Op::Mov(p, base));
        self.put(Op::Wrap(Bin::Mul, end, len, V::K(size)));
        self.put(Op::Wrap(Bin::Add, end, V::R(p), V::R(end)));
        if let Some(i) = index {
            self.put(Op::Mov(i, V::K(-1)));
        }
        if x.is_float() {
            self.f.floats.insert(var);
        }
        if !self.scalar(x) {
            self.places.insert(var, Loc::Mem(V::R(cur), 0));
        }
        let (top, cont, out) = (self.label(), self.label(), self.label());
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        if self.scalar(x) {
            self.put(match self.cell(x, V::R(p), 0) {
                Loc::Small(b, o, n) => Op::LoadN(var, b, o, n),
                _ => Op::Load(var, V::R(p), 0),
            });
        } else {
            self.put(Op::Mov(cur, V::R(p)));
        }
        self.put(Op::Wrap(Bin::Add, p, V::R(p), V::K(size)));
        if let Some(i) = index {
            self.put(Op::Wrap(Bin::Add, i, V::R(i), V::K(1)));
        }
        self.looped(body, cont, out);
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Ne, V::R(p), V::R(end), top));
        self.put(Op::Label(out));
    }

    /// `a` ve `b` eşit değilse `no` etiketine atlar.
    pub fn ne_jump(&mut self, t: &Ty, a: Loc, b: Loc, no: u32) {
        let save = self.free;
        match t {
            Ty::Array(x, _) => {
                let args = vec![self.load(a), self.load(a.at(1)), self.load(b), self.load(b.at(1))];
                let r = self.rt(Rt::Eq((**x).clone()), args);
                self.put(Op::Br(Cc::E, r, V::K(0), no));
            }
            Ty::Map(..) => {
                let args = vec![self.load(a), self.load(b)];
                let r = self.rt(Rt::MapEq(t.clone()), args);
                self.put(Op::Br(Cc::E, r, V::K(0), no));
            }
            Ty::Struct(s) => {
                let fs = self.c.structs[*s as usize].fields.clone();
                let mut at = 0;
                for (n, f) in &fs {
                    // Gizli iç alanlar karşılaştırılmaz.
                    if !n.starts_with('\0') {
                        self.ne_jump(f, a.at(at), b.at(at), no);
                    }
                    at += self.words(f);
                }
            }
            Ty::Str => {
                let (x, y) = (self.load(a), self.load(b));
                let r = self.rt(Rt::StrEq, vec![x, y]);
                self.put(Op::Br(Cc::E, r, V::K(0), no));
            }
            Ty::Float | Ty::Unit(_) => {
                let (x, y) = (self.load_ty(a, t), self.load_ty(b, t));
                self.put(Op::FBr(FCc::Eq, x, y, false, no));
            }
            Ty::Optional(_) | Ty::Enum(_) | Ty::Iface(_) if !self.scalar(t) => self.ne_case(t, a, b, no),
            _ => {
                let (x, y) = (self.load(a), self.load(b));
                self.put(Op::Br(Cc::Ne, x, y, no));
            }
        }
        self.free = save;
    }

    /// Metin, yapı ve dizi eşitliği: 0/1.
    pub fn equal(&mut self, a: &E, b: &E) -> V {
        if !self.check_ty(&a.ty, a.span) || !self.check_ty(&b.ty, b.span) {
            return V::K(0);
        }
        if a.ty == Ty::Str {
            let (x, y) = (self.operand(a, &[b]), self.expr(b));
            return self.rt(Rt::StrEq, vec![x, y]);
        }
        for (x, nil) in [(a, b), (b, a)] {
            if matches!((&x.ty, &nil.kind), (Ty::Optional(_), EK::Nil)) {
                let l = self.read(x);
                let w = self.load(l);
                return self.set(Cc::E, w, V::K(0));
            }
        }
        let (x, y) = (self.read_operand(a, &[b]), self.read(b));
        let (d, no) = (self.tmp(), self.label());
        self.put(Op::Mov(d, V::K(0)));
        self.ne_jump(&a.ty, x, y, no);
        self.put(Op::Mov(d, V::K(1)));
        self.put(Op::Label(no));
        V::R(d)
    }

    // ---- yardımcı fonksiyonların gövdesi ----

    pub fn helper_func(&mut self, k: &Rt) -> Func {
        let (name, params) = match k {
            Rt::Win(k) => (k.name().0.into(), k.name().1),
            Rt::Alloc => ("_ayır".into(), 1),
            Rt::StrEq => ("_eşit.metin".into(), 2),
            Rt::Free => ("_bırak".into(), 2),
            Rt::FloatText => ("_ondalık.metin".into(), 2),
            Rt::IntText => ("_tam.metin".into(), 2),
            Rt::NatText => ("_doğal64.metin".into(), 2),
            Rt::NewText => ("_yeni.metin".into(), 1),
            Rt::DropText => ("_bırak.metin".into(), 1),
            Rt::Append => ("_ekle.metin".into(), 3),
            Rt::Quote => ("_tırnakla.metin".into(), 2),
            Rt::Show(t) => (format!("_göster<{}>", ty_name(t, self.c)), 3),
            Rt::Count => ("_harf.say".into(), 2),
            Rt::Chars => ("_uzunluk.metin".into(), 1),
            Rt::Skip => ("_harf.atla".into(), 2),
            Rt::Sub => ("_kes.metin".into(), 2),
            Rt::Slice => ("_parça.metin".into(), 4),
            Rt::At => ("_burada.metin".into(), 2),
            Rt::Find => ("_bul.metin".into(), 3),
            Rt::Trim => ("_kırp.metin".into(), 1),
            Rt::Reverse => ("_ters.metin".into(), 1),
            Rt::Repeat => ("_tekrarla.metin".into(), 2),
            Rt::Replace => ("_değiştir.metin".into(), 3),
            Rt::Split => ("_böl.metin".into(), 2),
            Rt::Letters => ("_harfler.metin".into(), 1),
            Rt::Lines => ("_satırlar.metin".into(), 1),
            Rt::Join(t) => (format!("_birleştir.dizi<{}>", ty_name(t, self.c)), 3),
            Rt::Char => ("_harf.oku".into(), 1),
            Rt::PutChar => ("_harf.yaz".into(), 2),
            Rt::FromCode => ("_harf.metin".into(), 1),
            Rt::Case(true) => ("_büyük.metin".into(), 1),
            Rt::Case(false) => ("_küçük.metin".into(), 1),
            Rt::Compare => ("_karşılaştır.metin".into(), 2),
            Rt::Fixed => ("_biçimle.ondalık".into(), 3),
            Rt::Grouped => ("_biçimle.tam".into(), 1),
            Rt::Place => ("_yerleştir.basamak".into(), 5),
            Rt::Parse(f) => (format!("_oku.{}", if *f { "ondalık" } else { "tam" }), 1),
            Rt::ParseError(f) => (format!("_oku.hata.{}", if *f { "ondalık" } else { "tam" }), 3),
            Rt::Midpoint => ("_oku.orta".into(), 5),
            Rt::CopyIn(t) => (format!("_kopyala<{}>", ty_name(t, self.c)), 1),
            Rt::DropIn(t) => (format!("_bırak<{}>", ty_name(t, self.c)), 1),
            Rt::DropBox(t) => (format!("_bırak.kutu<{}>", ty_name(t, self.c)), 1),
            Rt::OwnBox(t) => (format!("_ayır.kutu<{}>", ty_name(t, self.c)), 1),
            Rt::EqIn(t) => (format!("_eşit<{}>", ty_name(t, self.c)), 2),
            Rt::MapFind(s, w) => (format!("_harita.bul.{}{w}", if *s { "metin" } else { "tam" }), 2),
            Rt::MapPut(s, w) => (format!("_harita.koy.{}{w}", if *s { "metin" } else { "tam" }), 2),
            Rt::MapRoom(s, w) => (format!("_harita.yer.{}{w}", if *s { "metin" } else { "tam" }), 1),
            Rt::MapIndex(s, w) => (format!("_harita.tablo.{}{w}", if *s { "metin" } else { "tam" }), 1),
            Rt::MapCopy(t) => (format!("_kopyala<{}>", ty_name(t, self.c)), 1),
            Rt::MapDrop(t) => (format!("_bırak<{}>", ty_name(t, self.c)), 1),
            Rt::MapDel(t) => (format!("_sil<{}>", ty_name(t, self.c)), 2),
            Rt::MapEq(t) => (format!("_eşit<{}>", ty_name(t, self.c)), 2),
            Rt::MapList(t, v) => (format!("_{}<{}>", if *v { "değerler" } else { "anahtarlar" }, ty_name(t, self.c)), 1),
            Rt::IndexOf(t) => (format!("_bul.dizi<{}>", ty_name(t, self.c)), 3),
            Rt::DropFunc => ("_bırak.fonksiyon".into(), 1),
            Rt::DropEnv(f) => (format!("_bırak.yakalanan.{f}"), 1),
            Rt::ReadLine => ("_oku.satır".into(), 0),
            Rt::ReadLineShared => ("_oku.satır.ortak".into(), 0),
            Rt::TaskNew => ("_görev.yeni".into(), 0),
            Rt::TaskRun(f) => (format!("_görev.koş.{f}"), 0),
            Rt::TaskWait => ("_görev.bekle".into(), 1),
            Rt::TaskClose => ("_görev.kapat".into(), 1),
            Rt::TaskOut => ("_görev.çıktı".into(), 3),
            Rt::TaskDie => ("_görev.panik".into(), 0),
            Rt::Donate => ("_depo.ver".into(), 0),
            Rt::IsoText(own) => (format!("_yalıt{}.metin", iso(*own)), 1),
            Rt::IsoBox(t, own) => (format!("_yalıt{}.kutu<{}>", iso(*own), ty_name(t, self.c)), 1),
            Rt::IsoIn(t, own) => (format!("_yalıt{}<{}>", iso(*own), ty_name(t, self.c)), 1),
            Rt::IsoItems(t, own) => (format!("_yalıt{}.dizi<{}>", iso(*own), ty_name(t, self.c)), 2),
            Rt::IsoMap(t, own) => (format!("_yalıt{}<{}>", iso(*own), ty_name(t, self.c)), 1),
            Rt::IsoPush => ("_yalıt.satır".into(), 4),
            Rt::IsoLater => ("_yalıt.sonra".into(), 2),
            Rt::Settle => ("_yalıt.bitir".into(), 0),
            Rt::RawItems(t) => (format!("_ham.dizi.{}", self.size(t)), 2),
            Rt::MapRaw(t) => (format!("_ham<{}>", ty_name(t, self.c)), 1),
            Rt::ReadFile => ("_dosya.oku".into(), 1),
            Rt::WriteFile(false) => ("_dosya.yaz".into(), 2),
            Rt::WriteFile(true) => ("_dosya.ekle".into(), 2),
            Rt::ReplaceFile => ("_dosya.yazGüvenli".into(), 2),
            Rt::ReadBytes => ("_dosya.baytOku".into(), 1),
            Rt::WriteBytes => ("_dosya.baytYaz".into(), 3),
            Rt::MapFile => ("_dosya.eşle".into(), 3),
            Rt::TextBytes => ("_metin.baytlar".into(), 1),
            Rt::FileError => ("_dosya.hata".into(), 3),
            Rt::FileExists => ("_dosya.varMı".into(), 1),
            Rt::PathInfo => ("_dosya.bilgi".into(), 2),
            Rt::ReadDir => ("_klasör.oku".into(), 1),
            Rt::OpenFile => ("_dosya.aç".into(), 2),
            Rt::FileChunk(w) => (if *w { "_dosya.parçaYaz" } else { "_dosya.parçaOku" }.into(), 4),
            Rt::FileAct => ("_dosya.iş".into(), 3),
            Rt::SockOpen => ("_uç.bağlan".into(), 4),
            Rt::SockMove(w) => (if *w { "_uç.yaz" } else { "_uç.oku" }.into(), 3),
            Rt::SockAct => ("_uç.iş".into(), 3),
            Rt::ProcOpen => ("_program.aç".into(), 1),
            Rt::ProcChild => ("_program.çocuk".into(), 0),
            Rt::ProcRead => ("_program.oku".into(), 4),
            Rt::ProcAct => ("_program.iş".into(), 2),
            Rt::Environment => ("_ortam".into(), 1),
            Rt::MakeDir => ("_klasör.aç".into(), 1),
            Rt::RemovePath => ("_yol.sil".into(), 2),
            Rt::RemoveTree => ("_ağaç.sil".into(), 2),
            Rt::RemoveAt => ("_ağaç.dalSil".into(), 3),
            Rt::RenamePath => ("_yol.taşı".into(), 3),
            Rt::Args => ("_argümanlar".into(), 0),
            Rt::Clock(false) => ("_saat".into(), 0),
            Rt::Clock(true) => ("_saat.geçen".into(), 0),
            Rt::Sleep => ("_uyu".into(), 1),
            Rt::Rand => ("_rastgele".into(), 0),
            Rt::RandRange => ("_rastgele.aralık".into(), 2),
            Rt::IntPow => ("_üs.tam".into(), 2),
            Rt::Math(s) => (format!("_matematik.{s:?}"), s.arity()),
            Rt::Utf8 => ("_utf8".into(), 2),
            Rt::NetListen => ("_ağ.dinle".into(), 1),
            Rt::NetError => ("_ağ.hata".into(), 3),
            Rt::NetWait => ("_ağ.bekle".into(), 1),
            Rt::NetAccept => ("_ağ.kabul".into(), 2),
            Rt::NetScan => ("_ağ.başlıkSonu".into(), 1),
            Rt::NetClose => ("_ağ.kapat".into(), 1),
            Rt::NetText => ("_ağ.metin".into(), 2),
            Rt::NetBody => ("_ağ.gövde".into(), 4),
            Rt::NetReply => ("_ağ.yanıtla".into(), 4),
            Rt::NetSend => ("_ağ.yolla".into(), 3),
            Rt::NetFail => ("_ağ.panik".into(), 0),
            Rt::UrlEncode => ("_url.kodla".into(), 1),
            Rt::UrlDecode => ("_url.çöz".into(), 1),
            Rt::Lossy => ("_utf8.onar".into(), 3),
            Rt::ErrorText => ("_hata.metni".into(), 1),
            Rt::Trace(_) => ("_iz.ekle".into(), 2),
            Rt::TraceText(_) => ("_iz.metin".into(), 1),
            Rt::Sum(t) => (format!("_toplam.tam.{}", self.size(t)), 2),
            Rt::Flip(t) => (format!("_ters.dizi.{}", self.size(t)), 2),
            Rt::Gap(w) => (format!("_araya.dizi.{w}"), 2),
            Rt::Iota => ("_aralık.dizi".into(), 2),
            Rt::SortNat => ("_sırala.doğal64".into(), 2),
            Rt::SortSmall(n) => (format!("_sırala.{}", n.name()), 2),
            Rt::Sort(f) => (format!("_sırala.{}", if *f { "ondalık" } else { "tam" }), 2),
            Rt::SortText => ("_sırala.metin".into(), 2),
            Rt::Grow => ("_büyüt".into(), 4),
            Rt::Copy(t) => (format!("_kopyala.dizi<{}>", ty_name(t, self.c)), 2),
            Rt::Drop(t) => (format!("_bırak.dizi<{}>", ty_name(t, self.c)), 3),
            Rt::Eq(t) => (format!("_eşit.dizi<{}>", ty_name(t, self.c)), 4),
        };
        self.f = Func { name, params, regs: params, rt: true, ..empty_func() };
        self.free = params;
        let (a, b, c, e) = (V::R(0), V::R(1), V::R(2), V::R(3));
        match k {
            Rt::Alloc => self.alloc_body(a),
            Rt::Free => self.free_body(a, b),
            Rt::FloatText => self.float_text_body(a, b),
            Rt::IntText => self.int_text_body(a, b),
            Rt::NatText => self.nat_text_body(a, b),
            Rt::NewText => self.new_text_body(a),
            Rt::DropText => self.drop_text_body(a),
            Rt::Append => self.append_body(a, b, c),
            Rt::Quote => self.quote_body(a, b),
            Rt::Show(t) => self.show_body(t, a, b, c),
            Rt::Count => self.count_body(a, b),
            Rt::Chars => self.chars_body(a),
            Rt::Skip => self.skip_body(a, b),
            Rt::Sub => self.sub_body(a, b),
            Rt::Slice => self.slice_body(a, b, c, e),
            Rt::At => self.at_body(a, b),
            Rt::Find => self.find_body(a, b, c),
            Rt::Trim => self.trim_body(a),
            Rt::Reverse => self.reverse_body(a),
            Rt::Repeat => self.repeat_body(a, b),
            Rt::Replace => self.replace_body(a, b, c),
            Rt::Split => self.split_body(a, b),
            Rt::Letters => self.letters_body(a),
            Rt::Lines => self.lines_body(a),
            Rt::Join(t) => self.join_body(t, a, b, c),
            Rt::Char => self.char_body(a),
            Rt::PutChar => self.put_char_body(a, b),
            Rt::FromCode => self.from_code_body(a),
            Rt::Case(up) => self.case_body(*up, a),
            Rt::Compare => self.compare_body(a, b),
            Rt::Fixed => self.fixed_body(a, b, c),
            Rt::Grouped => self.grouped_body(a),
            Rt::Place => self.place_body(a, b, c, e, V::R(4)),
            Rt::Parse(f) => self.parse_body(*f, a),
            Rt::ParseError(f) => self.parse_error_body(*f, a, b, c),
            Rt::Midpoint => self.midpoint_body(a, b, c, e, V::R(4)),
            Rt::CopyIn(t) => self.copy_in_body(t, a),
            Rt::DropIn(t) => self.drop_in_body(t, a),
            Rt::DropBox(t) => self.drop_box_body(t, a),
            Rt::OwnBox(t) => self.own_box_body(t, a),
            Rt::EqIn(t) => self.eq_in_body(t, a, b),
            Rt::MapFind(s, w) => self.map_find_body((*s, *w), a, b),
            Rt::MapPut(s, w) => self.map_put_body((*s, *w), a, b),
            Rt::MapRoom(s, w) => self.map_room_body((*s, *w), a),
            Rt::MapIndex(s, w) => self.map_index_body((*s, *w), a),
            Rt::MapCopy(t) => self.map_copy_body(t, a, false),
            Rt::MapDrop(t) => self.map_drop_body(t, a),
            Rt::MapDel(t) => self.map_del_body(t, a, b),
            Rt::MapEq(t) => self.map_eq_body(t, a, b),
            Rt::MapList(t, v) => self.map_list_body(t, *v, a),
            Rt::IndexOf(t) => self.index_of_body(t, a, b, c),
            Rt::DropFunc => self.drop_func_body(a),
            Rt::DropEnv(f) => self.drop_env_body(*f, a),
            Rt::ReadLine => self.read_line_body(),
            Rt::ReadLineShared => self.read_line_shared_body(),
            Rt::TaskNew => self.task_new_body(),
            Rt::TaskRun(f) => self.task_run_body(*f),
            Rt::TaskWait => self.task_wait_body(a),
            Rt::TaskClose => self.task_close_body(a),
            Rt::TaskOut => self.task_out_body(a, b, c),
            Rt::TaskDie => self.task_die_body(),
            Rt::Donate => self.donate_body(),
            Rt::IsoText(own) => self.iso_text_body(*own, a),
            Rt::IsoBox(t, own) => self.iso_box_body(t, *own, a),
            Rt::IsoIn(t, own) => self.iso_in_body(t, *own, a),
            Rt::IsoItems(t, own) => self.iso_items_body(t, *own, a, b),
            Rt::IsoMap(t, own) => self.iso_map_body(t, *own, a),
            Rt::IsoPush => self.iso_push_body(a, b, c, e),
            Rt::IsoLater => self.iso_later_body(a, b),
            Rt::Settle => self.settle_body(),
            Rt::RawItems(t) => self.raw_items_body(t, a, b),
            Rt::MapRaw(t) => self.map_copy_body(t, a, true),
            Rt::ReadFile => self.read_file_body(false, a),
            Rt::ReadBytes => self.read_file_body(true, a),
            Rt::WriteBytes => self.write_bytes_body(a, b, c),
            Rt::MapFile => self.map_file_body(a, b, c),
            Rt::TextBytes => self.text_bytes_body(a),
            Rt::WriteFile(append) => self.write_file_body(*append, a, b),
            Rt::ReplaceFile => self.replace_file_body(a, b),
            Rt::FileError => self.file_error_body(a, b, c),
            Rt::FileExists => self.file_exists_body(a),
            Rt::PathInfo => self.path_info_body(a, b),
            Rt::ReadDir => self.read_dir_body(a),
            Rt::OpenFile => self.open_file_body(a, b),
            Rt::FileChunk(w) => self.file_chunk_body(*w, a, b, c, e),
            Rt::FileAct => self.file_act_body(a, b, c),
            Rt::SockOpen => self.sock_open_body(a, b, c, e),
            Rt::SockMove(w) => self.sock_move_body(*w, a, b, c),
            Rt::SockAct => self.sock_act_body(a, b, c),
            Rt::ProcOpen => self.proc_open_body(a),
            Rt::ProcChild => self.proc_child_body(),
            Rt::ProcRead => self.proc_read_body(a, b, c, e),
            Rt::ProcAct => self.proc_act_body(a, b),
            Rt::Environment => self.environment_body(a),
            Rt::MakeDir => self.make_dir_body(a),
            Rt::RemovePath => self.remove_body(a, b),
            Rt::RemoveTree => self.remove_tree_body(a, b),
            Rt::RemoveAt => self.remove_at_body(a, b, c),
            Rt::RenamePath => self.rename_body(a, b, c),
            Rt::Args => self.args_body(),
            Rt::Clock(since) => self.clock_body(*since),
            Rt::Sleep => self.sleep_body(a),
            Rt::Rand => self.rand_body(),
            Rt::RandRange => self.rand_range_body(a, b),
            Rt::IntPow => self.int_pow_body(a, b),
            Rt::Math(s) => self.math_body(*s),
            Rt::Utf8 => self.utf8_body(a, b),
            Rt::Win(k) => self.shim_body(*k, a, b, c, e),
            Rt::NetListen => self.net_listen_body(a),
            Rt::NetError => self.net_error_body(a, b, c),
            Rt::NetWait => self.net_wait_body(a),
            Rt::NetAccept => self.net_accept_body(a, b),
            Rt::NetScan => self.net_scan_body(a),
            Rt::NetClose => self.net_close_body(a),
            Rt::NetText => self.net_text_body(a, b),
            Rt::NetBody => self.net_body_body(a, b, c, e),
            Rt::NetReply => self.net_reply_body(a, b, c, e),
            Rt::NetSend => self.net_send_body(a, b, c),
            Rt::NetFail => self.net_fail_body(),
            Rt::UrlEncode => self.url_encode_body(a),
            Rt::UrlDecode => self.url_decode_body(a),
            Rt::Lossy => self.lossy_body(a, b, c),
            Rt::ErrorText => self.error_text_body(a),
            Rt::Trace(keep) => self.trace_body(*keep, a, b),
            Rt::TraceText(full) => self.trace_text_body(*full, a),
            Rt::Sum(t) => self.sum_body(t, a, b),
            Rt::Flip(t) => self.flip_body(t, a, b),
            Rt::Gap(w) => self.gap_body(*w, a, b),
            Rt::Iota => self.iota_body(a, b),
            Rt::Sort(f) => self.sort_body(*f, a, b),
            Rt::SortNat => self.sort_nat_body(a, b),
            Rt::SortSmall(n) => self.sort_small_body(*n, a, b),
            Rt::SortText => self.sort_text_body(a, b),
            Rt::StrEq => self.str_eq_body(a, b),
            Rt::Grow => self.grow_body(a, b, c, e),
            Rt::Copy(t) => self.copy_body(t, a, b),
            Rt::Drop(t) => self.drop_body(t, a, b, c),
            Rt::Eq(t) => self.eq_body(t, a, b, c, e),
        }
        self.put(Op::Ret(V::K(0), V::K(0)));
        std::mem::replace(&mut self.f, empty_func())
    }

    /// Boyun sınıfı k (2^k ≥ boy, k ≥ 5) ve 2^k.
    pub fn class(&mut self, bytes: V) -> (V, V) {
        let (b, k, size, ok) = (self.tmp(), self.tmp(), self.tmp(), self.label());
        self.put(Op::Mov(b, bytes));
        self.put(Op::Br(Cc::Ge, bytes, V::K(32), ok));
        self.put(Op::Mov(b, V::K(32)));
        self.put(Op::Label(ok));
        self.put(Op::Class(k, V::R(b)));
        self.put(Op::Pow2(size, V::R(k)));
        (V::R(k), V::R(size))
    }

    fn list_head(&mut self, k: V) -> V {
        let (h, o) = (self.tmp(), self.tmp());
        self.put(Op::HeapAddr(h));
        self.put(Op::Wrap(Bin::Mul, o, k, V::K(8)));
        self.put(Op::Wrap(Bin::Add, h, V::R(h), V::R(o)));
        V::R(h)
    }

    /// Denetim kipi: canlı parça sayacı.
    fn live(&mut self, by: i64) {
        if super::check_mode() {
            let h = self.tmp();
            self.put(Op::HeapAddr(h));
            let at = Loc::Mem(V::R(h), 0).at(LIVE);
            let (v, n) = (self.load(at), self.tmp());
            self.put(Op::Wrap(Bin::Add, n, v, V::K(by)));
            self.store(at, V::R(n));
        }
    }

    /// Bu sınıftan büyük parçaları işletim sistemi verir; çekirdekte yoktur, hepsi boş listelerden döner.
    pub fn big(&self) -> i64 {
        if self.kernel { 62 } else { BIG }
    }

    fn alloc_body(&mut self, bytes: V) {
        self.live(1);
        let (k, size) = self.class(bytes);
        let (small, bump, room) = (self.label(), self.label(), self.label());
        let p = self.tmp();
        self.put(Op::Br(Cc::Lt, k, V::K(self.big()), small));
        self.put(Op::Mmap(p, size));
        self.put(Op::Ret(V::R(p), V::K(0)));
        self.put(Op::Label(small));
        let h = self.list_head(k);
        self.put(Op::Load(p, h, 0));
        self.put(Op::Br(Cc::E, V::R(p), V::K(0), bump));
        let next = self.load(Loc::Mem(V::R(p), 0));
        self.put(Op::Store(h, 0, next));
        self.put(Op::Ret(V::R(p), V::K(0)));
        self.put(Op::Label(bump));
        if self.has_tasks() {
            let none = self.label();
            self.from_depot(k, h, p, none);
            self.put(Op::Label(none));
        }
        let (st, new) = (self.tmp(), self.tmp());
        self.put(Op::HeapAddr(st));
        let (at, end) = (Loc::Mem(V::R(st), 64 * 8), Loc::Mem(V::R(st), 65 * 8));
        let v = self.load(at);
        self.put(Op::Mov(p, v));
        self.put(Op::Wrap(Bin::Add, new, V::R(p), size));
        let lim = self.load(end);
        self.put(Op::Br(Cc::Le, V::R(new), lim, room));
        let chunk = if self.windows && self.has_tasks() { self.win_chunk(size, CHUNK) } else { V::K(CHUNK) };
        self.put(Op::Mmap(p, chunk));
        self.put(Op::Wrap(Bin::Add, new, V::R(p), chunk));
        self.store(end, V::R(new));
        self.put(Op::Wrap(Bin::Add, new, V::R(p), size));
        self.put(Op::Label(room));
        self.store(at, V::R(new));
        self.put(Op::Ret(V::R(p), V::K(0)));
    }

    fn free_body(&mut self, p: V, bytes: V) {
        self.live(-1);
        let (k, size) = self.class(bytes);
        if super::check_mode() {
            // Bırakılan parça zehirlenir: ikinci sözcük ileri doğru yayılır (kopya kendi yazdığını okur).
            let (n, at) = (self.tmp(), Loc::Mem(p, 0));
            self.store(at.at(1), V::K(0x5a5a_5a5a));
            self.put(Op::Bin(Bin::Div, n, size, V::K(8), 0));
            self.put(Op::Wrap(Bin::Sub, n, V::R(n), V::K(2)));
            let (d, s) = (self.addr(at.at(2)), self.addr(at.at(1)));
            self.put(Op::MoveMem(d, s, V::R(n)));
        }
        let small = self.label();
        self.put(Op::Br(Cc::Lt, k, V::K(self.big()), small));
        self.put(Op::Munmap(p, size));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(small));
        let h = self.list_head(k);
        let old = self.load(Loc::Mem(h, 0));
        self.put(Op::Store(p, 0, old));
        self.put(Op::Store(h, 0, p));
    }

    /// Kapasiteyi en az ikiye katlar. Kapasite 2^k'yı doldurur, bırakırken sınıf `kapasite * öğe boyu`ndan bulunur:
    /// ⌊2^k / b⌋ · b > 2^(k-1) olduğundan aynı sınıf çıkar.
    /// Sonuç: yeni adres ve kapasite.
    fn grow_body(&mut self, old: V, len: V, cap: V, stride: V) {
        let (used, want, some) = (self.tmp(), self.tmp(), self.label());
        self.put(Op::Wrap(Bin::Mul, used, cap, stride));
        self.put(Op::Wrap(Bin::Add, want, V::R(used), V::R(used)));
        self.put(Op::Br(Cc::Ne, cap, V::K(0), some));
        self.put(Op::Mov(want, stride));
        self.put(Op::Label(some));
        let (_, size) = self.class(V::R(want));
        let (n, c, done, small) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Bin(Bin::Div, c, size, stride, 0));
        // Eski parça da doğrudan işletim sistemindense sayfaları taşınır.
        let (k, from) = self.class(V::R(used));
        self.put(Op::Br(Cc::Lt, k, V::K(self.big()), small));
        let q = self.tmp();
        self.put(Op::Mremap(q, old, from, size));
        self.put(Op::Ret(V::R(q), V::R(c)));
        self.put(Op::Label(small));
        let p = self.rt(Rt::Alloc, vec![size]);
        self.put(Op::Br(Cc::E, cap, V::K(0), done));
        self.put(Op::Wrap(Bin::Mul, n, len, stride));
        // Sıkışık öğelerde son sözcük yarım olabilir; iki parçanın boyu da 8'in katıdır.
        self.put(Op::Wrap(Bin::Add, n, V::R(n), V::K(7)));
        self.put(Op::Bin(Bin::Div, n, V::R(n), V::K(8), 0));
        self.put(Op::MoveMem(p, old, V::R(n)));
        self.rt(Rt::Free, vec![old, V::R(used)]);
        self.put(Op::Label(done));
        self.put(Op::Ret(p, V::R(c)));
    }

    /// `n` öğeyi (adım: `t`nin boyu) gezen döngü: gövde sayaç uzaklığını (bayt) alır.
    pub fn each(&mut self, t: &Ty, n: V, body: impl FnOnce(&mut Self, V)) {
        let (i, end, top, cont) = (self.tmp(), self.tmp(), self.label(), self.label());
        let w = V::K(self.size(t));
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Wrap(Bin::Mul, end, n, w));
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        body(self, V::R(i));
        self.put(Op::Wrap(Bin::Add, i, V::R(i), w));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Lt, V::R(i), V::R(end), top));
    }

    pub fn off(&mut self, base: V, off: V) -> Loc {
        let d = self.tmp();
        self.put(Op::Wrap(Bin::Add, d, base, off));
        Loc::Mem(V::R(d), 0)
    }

    /// `each` gövdesinde öğenin yeri.
    pub fn cell_at(&mut self, t: &Ty, base: V, off: V) -> Loc {
        match (self.off(base, off), self.cell(t, base, 0)) {
            (Loc::Mem(b, o), Loc::Small(.., n)) => Loc::Small(b, o, n),
            (l, _) => l,
        }
    }

    fn copy_body(&mut self, t: &Ty, from: V, len: V) {
        let (some, bytes) = (self.label(), self.tmp());
        self.put(Op::Br(Cc::Ne, len, V::K(0), some));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(some));
        self.put(Op::Wrap(Bin::Mul, bytes, len, V::K(self.size(t))));
        let p = self.rt(Rt::Alloc, vec![V::R(bytes)]);
        self.move_items(t, p, from, len);
        let hs = self.handles(t);
        if !hs.is_empty() {
            self.each(t, len, |s, o| {
                let (a, b) = (s.off(p, o), s.off(from, o));
                for (h, x) in hs {
                    s.copy_owner(&x, a.at(h), b.at(h));
                }
            });
        }
        self.put(Op::Ret(p, V::K(0)));
    }

    fn drop_body(&mut self, t: &Ty, p: V, len: V, cap: V) {
        if !self.handles(t).is_empty() {
            self.each(t, len, |s, o| {
                let x = s.off(p, o);
                s.drop(t, x);
            });
        }
        let n = self.tmp();
        self.put(Op::Wrap(Bin::Mul, n, cap, V::K(self.size(t))));
        self.rt(Rt::Free, vec![p, V::R(n)]);
    }

    /// Metin: boy + baytlar, 8'e sıfırla tamamlanmış; sözcük sözcük karşılaştırılır.
    fn str_eq_body(&mut self, a: V, b: V) {
        let (i, end, top, no) = (self.tmp(), self.tmp(), self.label(), self.label());
        let len = self.load(Loc::Mem(a, 0));
        self.put(Op::Wrap(Bin::Add, end, len, V::K(7)));
        self.put(Op::Bin(Bin::Div, end, V::R(end), V::K(8), 0));
        self.put(Op::Wrap(Bin::Mul, end, V::R(end), V::K(8)));
        self.put(Op::Mov(i, V::K(0)));
        // İlk sözcük boydur: boylar farklıysa hiç baytlara bakılmaz.
        self.put(Op::Label(top));
        let (p, q) = (self.off(a, V::R(i)), self.off(b, V::R(i)));
        let (x, y) = (self.load(p), self.load(q));
        self.put(Op::Br(Cc::Ne, x, y, no));
        self.put(Op::Wrap(Bin::Add, i, V::R(i), V::K(8)));
        self.put(Op::Br(Cc::Le, V::R(i), V::R(end), top));
        self.put(Op::Ret(V::K(1), V::K(0)));
        self.put(Op::Label(no));
    }

    fn eq_body(&mut self, t: &Ty, p: V, n: V, q: V, m: V) {
        let no = self.label();
        self.put(Op::Br(Cc::Ne, n, m, no));
        self.each(t, n, |s, o| {
            let (x, y) = (s.cell_at(t, p, o), s.cell_at(t, q, o));
            s.ne_jump(t, x, y, no);
        });
        self.put(Op::Ret(V::K(1), V::K(0)));
        self.put(Op::Label(no));
    }
}

/// Tam sayı ifadesi hiçbir zaman eksi değilse alabileceği en büyük değere bir üst sınır.
fn most(e: &E) -> Option<i64> {
    let by_type = match &e.ty {
        Ty::Num(n) if !n.signed() && n.bits() < 64 => Some((1 << n.bits()) - 1),
        _ => None,
    };
    let own = match &e.kind {
        EK::Int(v) if *v >= 0 => Some(*v),
        // Eksi olmayan maske işareti de siler.
        EK::Bin(IrBin::BitAnd, a, b) => match (most(a), most(b)) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        },
        EK::Bin(IrBin::Shr | IrBin::ShrU, a, k) => match k.kind {
            EK::Int(k @ 0..64) => most(a).map(|m| m >> k),
            _ => None,
        },
        EK::Bin(IrBin::AddInt, a, b) => most(a).zip(most(b)).and_then(|(a, b)| a.checked_add(b)),
        EK::Fit(x) => most(x),
        _ => None,
    };
    match (own, by_type) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Yalıtma yordamının ad eki: kaynağın yerinde mi, ödünç kaynaktan mı.
fn iso(own: bool) -> &'static str {
    if own { "" } else { ".kopya" }
}

/// Çağrı sonucunun yeri.
#[derive(Clone, Copy)]
pub enum Dest {
    One(u32),
    /// Çok sözcüklü: çağıranın boş bölgesi, adresi gizli son argüman.
    Many(Loc),
    /// İki kanallı çağrı: tek sözcüklü değer ve hata yazmaca, çok sözcüklüler kendi bölgelerine (başarı, hata).
    Split(u32, Option<Loc>, Option<Loc>),
}

pub enum Val {
    One(V),
    Many(Loc),
}
