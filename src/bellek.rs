//! Bellek: tutamaç tablolu yığın ve işaretle-süpür çöp toplayıcı.
//!
//! Yazmaçlar etiketsiz 64 bittir. Yığın nesnesine işaret eden değer bir
//! **tutamaçtır**: üst 32 bit kuşak (≥1), alt 32 bit tablo sırası. Kuşak sayacı
//! sayesinde serbest bırakılmış bir yuvaya işaret eden eski tutamaç asla yeni
//! nesneye erişemez; bellek güvenliği tutamaç doğrulamasıyla sağlanır.
//!
//! Toplayıcı **tutucu** (conservative) tarar: kökler ve nesne alanları içinde
//! geçerli bir tutamaca benzeyen her 64 bitlik değer canlı sayılır. Yanlış
//! pozitif yalnız bir nesnenin bir tur fazla yaşamasına yol açar; bu yöntem
//! (Boehm GC) tip haritası gerektirmez ve döngüsel başvuruları da toplar.

use std::cell::{Cell, UnsafeCell};
use std::hash::{BuildHasher, BuildHasherDefault, Hasher};
use std::rc::Rc;

pub type Val = u64;
pub const NIL: Val = 0;

#[inline(always)]
pub fn f2v(f: f64) -> Val {
    f.to_bits()
}
#[inline(always)]
pub fn v2f(v: Val) -> f64 {
    f64::from_bits(v)
}
#[inline(always)]
pub fn i2v(i: i64) -> Val {
    i as u64
}
#[inline(always)]
pub fn v2i(v: Val) -> i64 {
    v as i64
}

// ---------------------------------------------------------------------------
// FxHash (rustc'nin kullandığı hızlı özet). SipHash'ten çok daha hızlıdır.
// ---------------------------------------------------------------------------

#[derive(Default, Clone, Copy)]
pub struct FxHasher {
    hash: u64,
}

const SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;

impl FxHasher {
    #[inline]
    fn add(&mut self, w: u64) {
        self.hash = (self.hash.rotate_left(5) ^ w).wrapping_mul(SEED);
    }
}

impl Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.add(u64::from_le_bytes(c.try_into().unwrap()));
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            let mut buf = [0u8; 8];
            buf[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(buf));
        }
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add(i as u64);
    }
    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add(i as u64);
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }
    #[inline]
    fn write_i64(&mut self, i: i64) {
        self.add(i as u64);
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        // Son karıştırma: düşük bitlerin de dağılması için.
        let h = self.hash;
        h ^ (h >> 29)
    }
}

pub type FxHashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<FxHasher>>;

/// `harita` anahtarlarının özeti: her çalışmada değişen iki gizli sözcükle karılır, çakışan anahtarlar dışarıdan seçilemez
/// (FxHash'te seçilebiliyordu: ekleme karesel oluyordu). Dolaşma ekleme sırasında olduğundan tohum programdan görünmez.
#[derive(Clone, Copy, Debug)]
pub struct MapSeed(u64, u64);

impl Default for MapSeed {
    fn default() -> MapSeed {
        static SEED: std::sync::OnceLock<MapSeed> = std::sync::OnceLock::new();
        *SEED.get_or_init(|| {
            let r = std::collections::hash_map::RandomState::new();
            MapSeed(r.hash_one(1u8), r.hash_one(2u8) | 1)
        })
    }
}

impl BuildHasher for MapSeed {
    type Hasher = MapHasher;
    #[inline]
    fn build_hasher(&self) -> MapHasher {
        MapHasher { hash: self.0, key: self.1 }
    }
}

pub struct MapHasher {
    hash: u64,
    key: u64,
}

impl MapHasher {
    /// Çarpımın iki yarısının toplamı: her bit bütün bitlere dağılır.
    #[inline]
    fn add(&mut self, w: u64) {
        let p = self.hash.wrapping_add(w) as u128 * self.key as u128;
        self.hash = (p as u64).wrapping_add((p >> 64) as u64);
    }
}

impl Hasher for MapHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        self.add(bytes.len() as u64);
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.add(u64::from_le_bytes(c.try_into().unwrap()));
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            let mut buf = [0u8; 8];
            buf[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(buf));
        }
    }
    /// Metnin son imi: boy zaten katıldı.
    #[inline]
    fn write_u8(&mut self, _: u8) {}
    #[inline]
    fn write_i64(&mut self, i: i64) {
        self.add(i as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.hash
    }
}

type KeyMap<K> = std::collections::HashMap<K, u32, MapSeed>;

// ---------------------------------------------------------------------------
// Nesneler
// ---------------------------------------------------------------------------

/// Metin. Çoğu metin tek ayırmalıdır (`Own`). Bir metne ekleme yapıldığında
/// tampon paylaşılan biçime (`Shared`) geçer: `s2 = s1 + x` işleminde tamponun
/// sonu tam olarak s1'in sonuysa x yerinde eklenir ve s2 aynı tamponu daha uzun
/// görür; s1 kendi uzunluğunu görmeye devam eder, yani metinler değişmez kalır
/// (Go'daki dilim ekleme yöntemi). Döngüde `s += x` böylece doğrusal zamanda çalışır.
#[derive(Debug)]
pub enum StrData {
    Own(String),
    /// SAFETY: tampona yalnız `Heap::append` (`&mut Heap` ister) ekleme yapar ve
    /// okuyucular `&Heap` ödüncüne bağlı `&str` alır; ödünç denetimi ikisinin
    /// aynı anda var olmasını engeller. Tampon yalnız büyür, önek hiç değişmez.
    Shared {
        buf: Rc<UnsafeCell<String>>,
        len: usize,
    },
}

/// Metin nesnesi + harf erişimi önbellekleri. Metinler değişmez olduğu için
/// önbellekler hiç bayatlamaz:
/// - `chars`: harf sayısı (u32::MAX: henüz hesaplanmadı)
/// - `cursor`: son erişilen (harf sırası, bayt konumu); sıralı `m[i]` erişimi sabit zamanda
#[derive(Debug)]
pub struct StrObj {
    pub data: StrData,
    chars: Cell<u32>,
    cursor: Cell<(u32, u32)>,
}

impl StrObj {
    fn new(data: StrData) -> StrObj {
        StrObj { data, chars: Cell::new(u32::MAX), cursor: Cell::new((0, 0)) }
    }
    #[inline]
    fn as_str(&self) -> &str {
        match &self.data {
            StrData::Own(s) => s,
            // SAFETY: yukarıdaki açıklama; yalnız okuma.
            StrData::Shared { buf, len } => unsafe { &(&*buf.get())[..*len] },
        }
    }
    fn len(&self) -> usize {
        match &self.data {
            StrData::Own(s) => s.len(),
            StrData::Shared { len, .. } => *len,
        }
    }
    /// Harf sayısı (önbellekli).
    pub fn char_count(&self) -> usize {
        let c = self.chars.get();
        if c != u32::MAX {
            return c as usize;
        }
        let s = self.as_str();
        let n = if s.is_ascii() { s.len() } else { s.chars().count() };
        if n < u32::MAX as usize {
            self.chars.set(n as u32);
        }
        n
    }
    /// i. harfin bayt aralığı (i < harf sayısı olmalı). Sıralı erişimde imleçten devam eder.
    pub fn char_range(&self, i: usize) -> Option<(usize, usize)> {
        let s = self.as_str();
        if self.char_count() == s.len() {
            return (i < s.len()).then_some((i, i + 1));
        }
        let (ci, bi) = self.cursor.get();
        let (mut ci, mut bi) = if i >= ci as usize { (ci as usize, bi as usize) } else { (0, 0) };
        let bytes = s.as_bytes();
        while ci < i {
            bi += 1;
            while bi < bytes.len() && (bytes[bi] & 0xC0) == 0x80 {
                bi += 1;
            }
            ci += 1;
        }
        if bi >= bytes.len() {
            return None;
        }
        let mut end = bi + 1;
        while end < bytes.len() && (bytes[end] & 0xC0) == 0x80 {
            end += 1;
        }
        if bi <= u32::MAX as usize {
            self.cursor.set((ci as u32, bi as u32));
        }
        Some((bi, end))
    }
}

#[derive(Debug, Clone)]
pub enum MapIndex {
    /// Sıkışık mod: anahtarlar 0, 1, 2... sırasıyla eklendi ve hiç silinmedi;
    /// `entries[k]` doğrudan k anahtarının öğesidir, özet tablosu gerekmez
    /// (PHP "packed array", Lua dizi bölümü). Sıra bozulunca `Int`e geçilir.
    Packed,
    Int(KeyMap<i64>),
    Str(KeyMap<Box<str>>),
}

/// Ekleme sırasını koruyan harita. Silinen öğeler boşluk bırakır; boşluklar
/// çoğalınca yeni anahtar eklenirken sıkıştırılır (silmede değil: dolaşım sürerken
/// silmek güvenli kalsın, CPython ile aynı ilke).
#[derive(Debug, Clone)]
pub struct MapObj {
    pub index: MapIndex,
    pub entries: Vec<Option<(Val, Val)>>,
    pub live: usize,
    /// Anahtarlar `doğal64` mü (yalnız iletide işaretsiz yazmak için)?
    pub nat: bool,
    /// Yeni anahtar eklendikçe ya da temizlendikçe artar. `her` döngüsü dolaşım
    /// başındaki sürümü saklar; değişirse "dolaşırken eklendi" hatası verilir.
    pub version: u32,
}

impl MapObj {
    pub fn new(str_keys: bool) -> MapObj {
        MapObj {
            index: if str_keys { MapIndex::Str(KeyMap::default()) } else { MapIndex::Packed },
            entries: Vec::new(),
            live: 0,
            nat: false,
            version: 0,
        }
    }
    pub fn str_keys(&self) -> bool {
        matches!(self.index, MapIndex::Str(_))
    }
    /// Sıkışık moddan özet tablolu moda geçiş.
    fn unpack(&mut self) {
        if let MapIndex::Packed = self.index {
            let mut m = KeyMap::with_capacity_and_hasher(self.entries.len(), Default::default());
            for (i, e) in self.entries.iter().enumerate() {
                if let Some((k, _)) = e {
                    m.insert(*k as i64, i as u32);
                }
            }
            self.index = MapIndex::Int(m);
        }
    }
    #[inline]
    pub fn get_int(&self, k: i64) -> Option<Val> {
        match &self.index {
            MapIndex::Packed => {
                if k >= 0 && (k as usize) < self.entries.len() {
                    self.entries[k as usize].map(|e| e.1)
                } else {
                    None
                }
            }
            MapIndex::Int(m) => m.get(&k).and_then(|&i| self.entries[i as usize].map(|e| e.1)),
            MapIndex::Str(_) => None,
        }
    }
    pub fn get_str(&self, k: &str) -> Option<Val> {
        match &self.index {
            MapIndex::Str(m) => m.get(k).and_then(|&i| self.entries[i as usize].map(|e| e.1)),
            _ => None,
        }
    }
    /// Tam/mantık anahtarlı ekleme. Yeni anahtarsa doğru döner.
    #[inline]
    pub fn insert_int(&mut self, k: i64, v: Val) -> bool {
        if let MapIndex::Packed = self.index {
            let n = self.entries.len();
            if k >= 0 && (k as usize) < n {
                if let Some(e) = &mut self.entries[k as usize] {
                    e.1 = v;
                    return false;
                }
            } else if k >= 0 && k as usize == n {
                self.version = self.version.wrapping_add(1);
                self.entries.push(Some((k as u64, v)));
                self.live += 1;
                return true;
            }
            self.unpack();
        }
        let MapIndex::Int(m) = &mut self.index else { return false };
        use std::collections::hash_map::Entry;
        match m.entry(k) {
            Entry::Occupied(o) => {
                let i = *o.get() as usize;
                if let Some(e) = &mut self.entries[i] {
                    e.1 = v;
                }
                false
            }
            Entry::Vacant(slot) => {
                slot.insert(self.entries.len() as u32);
                self.entries.push(Some((k as u64, v)));
                self.live += 1;
                self.after_new_entry();
                true
            }
        }
    }
    /// Metin anahtarlı ekleme; `kv` anahtar metninin tutamacı.
    pub fn insert_str(&mut self, k: &str, kv: Val, v: Val) -> bool {
        let MapIndex::Str(m) = &mut self.index else { return false };
        if let Some(&i) = m.get(k) {
            if let Some(e) = &mut self.entries[i as usize] {
                e.1 = v;
                return false;
            }
        }
        m.insert(k.into(), self.entries.len() as u32);
        self.entries.push(Some((kv, v)));
        self.live += 1;
        self.after_new_entry();
        true
    }
    pub fn remove_int(&mut self, k: i64) -> bool {
        self.unpack();
        let MapIndex::Int(m) = &mut self.index else { return false };
        match m.remove(&k) {
            Some(i) => {
                self.entries[i as usize] = None;
                self.after_remove();
                true
            }
            None => false,
        }
    }
    pub fn remove_str(&mut self, k: &str) -> bool {
        let MapIndex::Str(m) = &mut self.index else { return false };
        match m.remove(k) {
            Some(i) => {
                self.entries[i as usize] = None;
                self.after_remove();
                true
            }
            None => false,
        }
    }
    fn after_remove(&mut self) {
        self.live -= 1;
    }
    /// Yeni öğe eklendikten sonra: sürümü artır, boşluklar çoğaldıysa sıkıştır.
    #[inline]
    fn after_new_entry(&mut self) {
        self.version = self.version.wrapping_add(1);
        if self.entries.len() > 32 && self.live * 2 < self.entries.len() {
            self.compact();
        }
    }
    /// Boşlukları yerinde kapatır, özet tablosundaki sıraları yeniden yazar.
    #[cold]
    #[inline(never)]
    fn compact(&mut self) {
        let mut remap = vec![u32::MAX; self.entries.len()];
        let mut w = 0;
        for r in 0..self.entries.len() {
            if let Some(e) = self.entries[r] {
                self.entries[w] = Some(e);
                remap[r] = w as u32;
                w += 1;
            }
        }
        self.entries.truncate(w);
        match &mut self.index {
            MapIndex::Int(m) => m.values_mut().for_each(|v| *v = remap[*v as usize]),
            MapIndex::Str(m) => m.values_mut().for_each(|v| *v = remap[*v as usize]),
            MapIndex::Packed => {}
        }
    }
    pub fn clear(&mut self) {
        match &mut self.index {
            MapIndex::Int(_) | MapIndex::Packed => self.index = MapIndex::Packed,
            MapIndex::Str(m) => m.clear(),
        }
        self.entries.clear();
        self.live = 0;
        self.version = self.version.wrapping_add(1);
    }
    /// `pos` konumundan başlayan ilk canlı öğe: (konum, anahtar, değer).
    pub fn next_from(&self, pos: usize) -> Option<(usize, Val, Val)> {
        let mut p = pos;
        while p < self.entries.len() {
            if let Some((k, v)) = self.entries[p] {
                return Some((p, k, v));
            }
            p += 1;
        }
        None
    }
}

#[derive(Debug)]
pub enum Obj {
    Str(StrObj),
    Array(Vec<Val>),
    Map(Box<MapObj>),
    Struct {
        ty: u32,
        fields: Box<[Val]>,
    },
    Variant {
        enum_id: u32,
        tag: u32,
        fields: Box<[Val]>,
    },
    Closure {
        func: u32,
        captures: Box<[Val]>,
    },
    /// `T?` içindeki ilkel değer (tam?, ondalık?, mantık?)
    Boxed(Val),
}

impl Obj {
    fn approx_size(&self) -> usize {
        48 + match self {
            Obj::Str(s) => s.len(),
            Obj::Array(v) => v.capacity() * 8,
            Obj::Map(m) => m.entries.capacity() * 40,
            Obj::Struct { fields, .. } | Obj::Variant { fields, .. } => fields.len() * 8,
            Obj::Closure { captures, .. } => captures.len() * 8,
            Obj::Boxed(_) => 0,
        }
    }
}

struct Slot {
    kusak: u32,
    marked: bool,
    /// Değer kipi (öneri 005, 4.9): nesneye birden çok yer bakıyor olabilir; yazmadan önce kopyalanır.
    /// Yapışkandır (sayaç değil); yeni nesne her zaman tekil başlar.
    shared: bool,
    obj: Option<Obj>,
}

/// Değer anlamı (öneri 005): 22.12.2026'dan beri varsayılan. `ENTOBI_DEGER=0` eski başvuru anlamını verir; yalnız
/// geçiş içindir (eski-yeni karşılaştırması), 1.0'dan önce kalkar. Üretici paylaşım ve yazmadan önce
/// tekilleştirme komutlarını yalnız değer anlamında üretir; yerleşikler geri çağrı argümanlarını paylaşır.
pub fn value_mode() -> bool {
    deger_kipi() >= 1 || kernel_profile()
}

/// Deneysel `çekirdek` profili (öneri 005 D4, 4.8): `ENTOBI_PROFIL=çekirdek`. Değer anlamındadır; bellek
/// ayırabilecek örtük kopya (sabit boyutlu olmayan bileşik değerin ikinci bir sahibe geçmesi) derleme hatasıdır.
/// Yalnız denetim: çalışma anı aynıdır (çöp toplayıcı, yığın). Profilin kalıcı yazımı öneri 006'nın işi.
pub fn kernel_profile() -> bool {
    static P: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *P.get_or_init(|| matches!(std::env::var("ENTOBI_PROFIL").as_deref(), Ok("çekirdek" | "cekirdek")))
}

fn deger_kipi() -> u8 {
    static MODE: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("ENTOBI_DEGER").as_deref() {
        Ok("0") => 0,
        _ => 1,
    })
}

pub struct Heap {
    slots: Vec<Slot>,
    free: Vec<u32>,
    /// Son toplamadan beri ayrılan yaklaşık bayt.
    pub allocated: usize,
    /// Toplama eşiği.
    pub threshold: usize,
    gray: Vec<u32>,
    pub collections: usize,
    /// Toplam ayırma sayısı ve yazınca-kopyala kopyaları (sayı, yaklaşık bayt); `ENTOBI_ISTATISTIK` için.
    pub allocs: u64,
    pub copies: u64,
    pub copied_bytes: u64,
    /// Sınama kipi: her güvenli noktada topla.
    stress: bool,
    /// Toplamada geçen toplam süre (tanılama için).
    pub gc_time: std::time::Duration,
}

const MIN_THRESHOLD: usize = 32 << 20;

impl Default for Heap {
    fn default() -> Self {
        Self::new()
    }
}

impl Heap {
    pub fn new() -> Heap {
        // ENTOBI_GC_STRES=1: toplayıcıyı çok sık çalıştır (kök hatalarını yakalamak için).
        let stress = std::env::var_os("ENTOBI_GC_STRES").is_some();
        Heap {
            slots: Vec::new(),
            free: Vec::new(),
            allocated: 0,
            threshold: if stress { 0 } else { MIN_THRESHOLD },
            stress,
            gray: Vec::new(),
            collections: 0,
            allocs: 0,
            copies: 0,
            copied_bytes: 0,
            gc_time: std::time::Duration::ZERO,
        }
    }

    #[inline]
    pub fn allocated(&self) -> usize {
        self.allocated
    }

    pub fn alloc(&mut self, obj: Obj) -> Val {
        let size = obj.approx_size();
        self.alloc_sized(obj, size)
    }

    /// Ayrılan bayt sayısı bilinen nesne (paylaşılan metin tamponu gibi).
    #[inline]
    pub fn alloc_sized(&mut self, obj: Obj, size: usize) -> Val {
        self.allocated += size;
        self.allocs += 1;
        if let Some(i) = self.free.pop() {
            let s = &mut self.slots[i as usize];
            s.obj = Some(obj);
            s.shared = false;
            return ((s.kusak as u64) << 32) | i as u64;
        }
        let i = self.slots.len() as u32;
        self.slots.push(Slot { kusak: 1, marked: false, shared: false, obj: Some(obj) });
        (1u64 << 32) | i as u64
    }

    /// Bu değer geçerli, canlı bir nesnenin tutamacı mı?
    #[inline]
    fn slot_of(&self, v: Val) -> Option<usize> {
        let kusak = (v >> 32) as u32;
        let idx = v as u32 as usize;
        if kusak == 0 || idx >= self.slots.len() {
            return None;
        }
        let s = &self.slots[idx];
        (s.kusak == kusak && s.obj.is_some()).then_some(idx)
    }

    #[inline]
    pub fn get(&self, v: Val) -> &Obj {
        let idx = v as u32 as usize;
        match self.slots.get(idx) {
            Some(s) if s.kusak == (v >> 32) as u32 => match &s.obj {
                Some(o) => o,
                None => invalid_handle(v),
            },
            _ => invalid_handle(v),
        }
    }

    #[inline]
    pub fn get_mut(&mut self, v: Val) -> &mut Obj {
        let idx = v as u32 as usize;
        match self.slots.get_mut(idx) {
            Some(s) if s.kusak == (v >> 32) as u32 => match &mut s.obj {
                Some(o) => o,
                None => invalid_handle(v),
            },
            _ => invalid_handle(v),
        }
    }

    // ---- değer kipi (öneri 005, 4.9) ----

    /// `v` bir nesne tutamacıysa paylaşıldı bitini kurar. Tutamaca benzeyen başka bir değer (büyük
    /// tam sayı) yanlışlıkla bir nesneyi işaretlerse bedeli yalnız bir fazla kopyadır.
    #[inline]
    pub fn share(&mut self, v: Val) {
        if let Some(i) = self.slot_of(v) {
            self.slots[i].shared = true;
        }
    }

    pub fn is_shared(&self, v: Val) -> bool {
        self.slot_of(v).is_some_and(|i| self.slots[i].shared)
    }

    /// Bir kabın öğelerini paylaşılmış işaretler (öğeleri başka bir kaba da konan yerleşikler için).
    pub fn share_elems(&mut self, v: Val) {
        let items: Vec<Val> = match self.slot_of(v).and_then(|i| self.slots[i].obj.as_ref()) {
            Some(Obj::Array(a)) => a.clone(),
            Some(Obj::Map(m)) => m.entries.iter().flatten().flat_map(|(k, x)| [*k, *x]).collect(),
            _ => return,
        };
        for x in items {
            self.share(x);
        }
    }

    /// Yazmadan önce tekilleştir: paylaşılmış bir yapı, dizi ya da harita sığ kopyalanır, kopyanın
    /// alt değerleri paylaşılmış işaretlenir ve yeni (tekil) tutamaç döner. Aksi hâlde `v` döner.
    /// Değişmez nesneler (metin, kapanış, kutu, çeşit) kopyalanmaz.
    #[inline]
    pub fn own(&mut self, v: Val) -> Val {
        // Sık yol: bit kurulu değil. Bit yalnız yaşayan nesnede kurulur, ama boşalan yuvada kalabilir:
        // kuşak ve nesne denetimi (slot_of) yalnız bit kuruluyken yapılır.
        let shared = self.slots.get(v as u32 as usize).is_some_and(|s| s.shared);
        if shared && self.slot_of(v).is_some() { self.copy(v) } else { v }
    }

    /// Kaynağı işaretlemeden sığ kopya (alt değerler paylaşılmış işaretlenir). Ödünç alınmış bir
    /// yerden (yöntemde `öz`) alınan kopya için: kaynak tekil kalmalı ki yazmalar yerine ulaşsın.
    pub fn copy(&mut self, v: Val) -> Val {
        let Some(i) = self.slot_of(v) else { return v };
        let copy = match self.slots[i].obj.as_ref() {
            Some(Obj::Array(a)) => Obj::Array(a.clone()),
            Some(Obj::Map(m)) => Obj::Map(m.clone()),
            Some(Obj::Struct { ty, fields }) => Obj::Struct { ty: *ty, fields: fields.clone() },
            _ => return v,
        };
        let size = copy.approx_size();
        self.copies += 1;
        self.copied_bytes += size as u64;
        let n = self.alloc_sized(copy, size);
        self.share_elems(n);
        if let Obj::Struct { fields, .. } = self.get(n) {
            for x in fields.clone().iter() {
                self.share(*x);
            }
        }
        n
    }

    // ---- metin yardımcıları ----

    pub fn new_str(&mut self, s: String) -> Val {
        let size = 40 + s.len();
        self.alloc_sized(Obj::Str(StrObj::new(StrData::Own(s))), size)
    }

    #[inline]
    pub fn str(&self, v: Val) -> &str {
        match self.get(v) {
            Obj::Str(s) => s.as_str(),
            _ => wrong_kind(v, "metin"),
        }
    }

    /// Metin nesnesinin kendisi (harf önbellekleri için).
    pub fn str_obj(&self, v: Val) -> &StrObj {
        match self.get(v) {
            Obj::Str(s) => s,
            _ => wrong_kind(v, "metin"),
        }
    }

    pub fn str_len(&self, v: Val) -> usize {
        match self.get(v) {
            Obj::Str(s) => s.len(),
            _ => wrong_kind(v, "metin"),
        }
    }

    /// a ++ b. a'nın tamponu a'nın sonunda bitiyorsa yerinde ekler.
    pub fn append(&mut self, a: Val, b: Val) -> Val {
        // b, a ile aynı tamponu paylaşıyor olabilir (s += s): önce kopyala.
        let bs: String = self.str(b).to_string();
        // a tek ayırmalıysa paylaşılan tampona çevir (içerik aynı kalır).
        if let Obj::Str(StrObj { data: d @ StrData::Own(_), .. }) = self.get_mut(a) {
            let StrData::Own(owned) = std::mem::replace(d, StrData::Own(String::new())) else { unreachable!() };
            let len = owned.len();
            *d = StrData::Shared { buf: Rc::new(UnsafeCell::new(owned)), len };
        }
        let (buf, alen) = match self.get(a) {
            Obj::Str(StrObj { data: StrData::Shared { buf, len }, .. }) => (buf.clone(), *len),
            _ => wrong_kind(a, "metin"),
        };
        // SAFETY: `&mut self` alındı; bu tampona işaret eden canlı `&str` yok.
        let bb = unsafe { &mut *buf.get() };
        if bb.len() == alen {
            if bb.capacity() - bb.len() < bs.len() {
                bb.reserve((alen + bs.len()).max(16));
            }
            bb.push_str(&bs);
            let len = bb.len();
            // Tampon paylaşılıyor: yalnız eklenen bayt ve nesne başlığı sayılır.
            return self.alloc_sized(Obj::Str(StrObj::new(StrData::Shared { buf, len })), 48 + bs.len());
        }
        let mut s = String::with_capacity(alen + bs.len());
        s.push_str(&bb[..alen]);
        s.push_str(&bs);
        self.new_str(s)
    }

    pub fn array(&self, v: Val) -> &Vec<Val> {
        match self.get(v) {
            Obj::Array(a) => a,
            _ => wrong_kind(v, "dizi"),
        }
    }
    pub fn array_mut(&mut self, v: Val) -> &mut Vec<Val> {
        match self.get_mut(v) {
            Obj::Array(a) => a,
            _ => wrong_kind(v, "dizi"),
        }
    }
    pub fn map(&self, v: Val) -> &MapObj {
        match self.get(v) {
            Obj::Map(m) => m,
            _ => wrong_kind(v, "harita"),
        }
    }
    pub fn map_mut(&mut self, v: Val) -> &mut MapObj {
        match self.get_mut(v) {
            Obj::Map(m) => m,
            _ => wrong_kind(v, "harita"),
        }
    }

    pub fn should_collect(&self) -> bool {
        self.allocated > self.threshold
    }

    pub fn live_objects(&self) -> usize {
        self.slots.len() - self.free.len()
    }

    #[inline]
    fn mark(&mut self, v: Val) {
        if let Some(i) = self.slot_of(v) {
            let s = &mut self.slots[i];
            if !s.marked {
                s.marked = true;
                self.gray.push(i as u32);
            }
        }
    }

    /// Çöp toplama. `roots`: yazmaç yığını, küreseller, sabitler, geçici kökler.
    pub fn collect<'a>(&mut self, roots: impl IntoIterator<Item = &'a [Val]>) {
        let t0 = crate::ortam::Instant::now();
        for r in roots {
            for &v in r {
                self.mark(v);
            }
        }
        let mut live_bytes = 0usize;
        let mut children: Vec<Val> = Vec::new();
        while let Some(i) = self.gray.pop() {
            let obj = self.slots[i as usize].obj.as_ref().unwrap();
            live_bytes += obj.approx_size();
            children.clear();
            match obj {
                Obj::Str(_) => {}
                Obj::Array(a) => children.extend_from_slice(a),
                Obj::Map(m) => {
                    for (k, v) in m.entries.iter().flatten() {
                        children.push(*k);
                        children.push(*v);
                    }
                }
                Obj::Struct { fields, .. } | Obj::Variant { fields, .. } => children.extend_from_slice(fields),
                Obj::Closure { captures, .. } => children.extend_from_slice(captures),
                Obj::Boxed(v) => children.push(*v),
            }
            for j in 0..children.len() {
                let c = children[j];
                self.mark(c);
            }
        }
        for (i, s) in self.slots.iter_mut().enumerate() {
            if s.obj.is_none() {
                continue;
            }
            if s.marked {
                s.marked = false;
            } else {
                s.obj = None;
                s.kusak = s.kusak.wrapping_add(1).max(1);
                self.free.push(i as u32);
            }
        }
        self.allocated = 0;
        self.threshold = if self.stress { 0 } else { (live_bytes * 2).max(MIN_THRESHOLD) };
        self.collections += 1;
        self.gc_time += t0.elapsed();
    }
}

#[cold]
#[inline(never)]
fn invalid_handle(v: Val) -> ! {
    panic!("iç hata: geçersiz bellek tutamacı {v:#x} (bu bir Entobi hatasıdır, lütfen bildirin)")
}

#[cold]
#[inline(never)]
fn wrong_kind(v: Val, want: &str) -> ! {
    panic!("iç hata: {v:#x} tutamacı '{want}' değil (bu bir Entobi hatasıdır, lütfen bildirin)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metin_ekleme_degismezlik() {
        let mut h = Heap::new();
        let a = h.new_str("ab".into());
        let c = h.new_str("c".into());
        let d = h.new_str("d".into());
        let ac = h.append(a, c);
        let ad = h.append(a, d);
        assert_eq!(&*h.str(a), "ab");
        assert_eq!(&*h.str(ac), "abc");
        assert_eq!(&*h.str(ad), "abd");
        let aa = h.append(a, a);
        assert_eq!(&*h.str(aa), "abab");
    }

    #[test]
    fn harf_onbellegi() {
        let mut h = Heap::new();
        let metin = "aç ğİ ışöü€😀z";
        let v = h.new_str(metin.to_string());
        let chars: Vec<char> = metin.chars().collect();
        let so = h.str_obj(v);
        assert_eq!(so.char_count(), chars.len());
        // İleri, geri ve atlamalı erişim imleçle aynı sonucu vermeli.
        let mut order: Vec<usize> = (0..chars.len()).collect();
        order.extend((0..chars.len()).rev());
        order.extend([5, 1, 9, 0, 12, 3]);
        for i in order {
            let (a, b) = so.char_range(i).unwrap();
            assert_eq!(&metin[a..b], chars[i].to_string(), "harf {i}");
        }
        assert!(so.char_range(chars.len()).is_none());
    }

    #[test]
    fn cop_toplama() {
        let mut h = Heap::new();
        let keep = h.alloc(Obj::Array(vec![]));
        let child = h.new_str("x".into());
        h.array_mut(keep).push(child);
        // Döngüsel çöp: iki dizi birbirini gösteriyor.
        let x = h.alloc(Obj::Array(vec![]));
        let y = h.alloc(Obj::Array(vec![x]));
        h.array_mut(x).push(y);
        assert_eq!(h.live_objects(), 4);
        h.collect([&[keep][..]]);
        assert_eq!(h.live_objects(), 2);
        assert_eq!(&*h.str(child), "x");
        // Eski tutamaç yeni nesneye erişemez.
        let z = h.alloc(Obj::Boxed(5));
        assert_ne!(z, x);
        assert_ne!(z, y);
    }

    #[test]
    fn harita_sira_ve_sikistirma() {
        let mut m = MapObj::new(false);
        for i in 0..100 {
            m.insert_int(i, (i * 2) as u64);
        }
        for i in 0..80 {
            assert!(m.remove_int(i));
        }
        let mut keys = Vec::new();
        let mut p = 0;
        while let Some((pos, k, _)) = m.next_from(p) {
            keys.push(k as i64);
            p = pos + 1;
        }
        assert_eq!(keys, (80..100).collect::<Vec<_>>());
        assert_eq!(m.get_int(90), Some(180));
    }
}
