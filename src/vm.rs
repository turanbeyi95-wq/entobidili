//! Sanal makine: yazmaç tabanlı bayt kodu yorumlayıcısı.
//!
//! Tasarım (ölçüme dayalı, bkz. belgeler/TASARIM.md):
//! - Tek bitişik yazmaç yığını; çağrılan çerçeve, argümanların durduğu yazmaçta başlar
//!   (kopyalama yok). Çerçeve kaydı önceden ayrılmış bir Vec'te tutulur.
//! - Yazmaçlar etiketsiz 64 bittir; tipe özel komutlar tip sınamaz.
//! - Koşullu atlama komutları ardından gelen Jmp'yi aynı adımda uygular.
//! - Çöp toplama yalnız güvenli noktalarda (geri atlamalar, çağrılar) tetiklenir.
//!
//! Güvenlik değişmezleri (unsafe bloklarının dayanağı):
//! 1. Yazmaç yığını VM ömrü boyunca yer değiştirmez (`stack` ham işaretçisi).
//! 2. Her çerçeve için `base + 256 <= STACK_SLOTS`: u8 yazmaç sırası her zaman sınır içindedir.
//! 3. Yüklenen her parçanın atlama hedefleri `validate` ile denetlenir; pc kod dışına çıkamaz.

use std::fmt::Write as _;
use std::io::Write;
use std::sync::Arc;

use crate::bellek::*;
use crate::komut::*;
use crate::kutuphane::imzalar::Native;
use crate::tip::HATA_STRUCT;
use crate::turkce;
use crate::uretici::Program;

/// Tarayıcıda bellek 4 GB ve her görevin yığını ayrı: dörtte biri.
#[cfg(target_arch = "wasm32")]
pub const STACK_SLOTS: usize = 1 << 20;
#[cfg(not(target_arch = "wasm32"))]
pub const STACK_SLOTS: usize = 1 << 22; // 4M yazmaç (32 MB sanal; yalnız kullanılan sayfalar ayrılır)
const MAX_FRAMES: usize = 200_000;
/// İç içe geri çağrı sınırı: her düzey asıl yığında da yer tutar, tarayıcınınki küçüktür (yaklaşık 1 MB).
const MAX_CALLBACKS: u32 = if cfg!(target_arch = "wasm32") { 200 } else { 2000 };

/// Tam sayı taşması paniğinin mesajı. Sınır ve yol da söylenir (LLM sınavı R3: Python'un büyük tam sayısına alışkın
/// yazar ara sonucun taşacağını beklemiyor). Soğuk yol: yorumlayıcı döngüsüne biçimleme kodu girmesin (girince
/// olcum/dongu %16 yavaşladı).
#[cold]
#[inline(never)]
fn overflow_msg(what: &str, a: i64, b: i64) -> String {
    // `AddImm`: eksi anlık değer yalnız çıkarmadan gelir (uretici.rs `binary`).
    let (what, b) = match what {
        "toplama/çıkarma" if b < 0 => ("çıkarma", -b),
        "toplama/çıkarma" => ("toplama", b),
        w => (w, b),
    };
    let tip = if what == "çarpma" { "; önce bölün (EKOK: a / ebob * b)" } else { "" };
    format!("tam sayı taşması ({what}): {a} ve {b}; 'tam' 64 bittir (en çok 9223372036854775807), ara sonuç da sığmalı{tip}")
}

/// `tam`dan `ondalık`a saklamada değer değişecekse (öneri 025); sayıdan sonra gelir.
pub const LOSSY_MSG: &str =
    " ondalıkta aynen yok: ondalık, 2^53'ten büyük tam sayıların hepsini tutamaz; en yakını yeterliyse .ondalık() yazın";
const SHL_MSG: &str = "sonuç sığmıyor; üst bitleri atmak için sarmalıKaydır kullanın";

/// `doğal64` hesabı, saran işlemler ve karışık karşılaştırma (öneri 009). İletiler yerel derlemeninkiyle aynıdır (`yerel/dar.rs`).
#[inline(never)]
/// Gerçek değerlerin sırası: -1, 0, 1; `SayıDeğil`de 2. Yuvarlama sırayı bozmaz: çevrilmişi farklıysa sonuç odur.
fn cmp_int_float(n: i64, x: f64) -> i64 {
    match (n as f64).partial_cmp(&x) {
        None => 2,
        Some(std::cmp::Ordering::Equal) => (n as i128).cmp(&(x as i128)) as i64,
        Some(o) => o as i64,
    }
}

fn num_op(code: u16, x: i64, y: i64) -> Result<i64, String> {
    use crate::tip::IrBin::*;
    let (a, b) = (x as u64, y as u64);
    let over = |what: &str| Err(format!("sayı taşması ({what}): {a} ve {b}; 'doğal64' 0 ile 18446744073709551615 arasındadır"));
    let op = crate::tip::NUM_OPS[code as usize];
    let r = match op {
        AddU => a.checked_add(b),
        SubU => a.checked_sub(b),
        MulU => a.checked_mul(b),
        DivU if b == 0 => return Err(format!("sıfıra bölme: {a} / 0")),
        ModU if b == 0 => return Err(format!("sıfıra bölme (kalan): {a} % 0")),
        DivU => Some(a / b),
        ModU => Some(a % b),
        ShlU | ShrU | ShlW if y < 0 => return Err(format!("kaydırma sayısı eksi olamaz: {y}")),
        ShlU if a == 0 => Some(0),
        ShlU if y > 63 || a.leading_zeros() < y as u32 => return Err(format!("sayı taşması (kaydırma): {a} << {y}; {SHL_MSG}")),
        ShlU | ShlW => Some(if y > 63 { 0 } else { a << y }),
        ShrU => Some(if y > 63 { 0 } else { a >> y }),
        AddW => Some(a.wrapping_add(b)),
        SubW => Some(a.wrapping_sub(b)),
        MulW => Some(a.wrapping_mul(b)),
        CmpSU => return Ok(if x < 0 { -1 } else { a.cmp(&b) as i64 }),
        CmpUS => return Ok(if y < 0 { 1 } else { a.cmp(&b) as i64 }),
        CmpIF => return Ok(cmp_int_float(x, f64::from_bits(b))),
        CmpFI => {
            let c = cmp_int_float(y, f64::from_bits(a));
            return Ok(if c == 2 { 2 } else { -c });
        }
        _ => unreachable!("iç hata: sayı işlemi"),
    };
    match (r, op) {
        (Some(v), _) => Ok(v as i64),
        (None, AddU) => over("toplama"),
        (None, SubU) => over("çıkarma"),
        _ => over("çarpma"),
    }
}

#[cold]
#[inline(never)]
fn fit_msg(x: i64, code: u8) -> String {
    use crate::tip::Num;
    if code == crate::tip::FIT_FLOAT {
        return format!("{x}{LOSSY_MSG}");
    }
    if code & 128 != 0 {
        let (v, n) = (if code & 64 != 0 { x as u64 as i128 } else { x as i128 }, code & 63);
        return format!("sayı taşması: {v}, {n} bitlik alana sığmıyor (0 ile {} arası)", (1u64 << n) - 1);
    }
    let v = if code & 8 != 0 { x as u64 as i128 } else { x as i128 };
    let n = [Num::I8, Num::I16, Num::I32, Num::U8, Num::U16, Num::U32, Num::U64].get((code & 7) as usize);
    let (name, (lo, hi)) = n.map_or(("tam", (i64::MIN as i128, i64::MAX as i128)), |n| (n.name(), n.range()));
    format!("sayı taşması: {v}, '{name}' tipine sığmıyor ({lo} ile {hi} arası)")
}

/// Alt bitler (`tip::Num::cut` ile aynı; kod 7: `tam`).
#[inline(always)]
fn cut(x: i64, code: u8) -> i64 {
    match code & 7 {
        0 => x as i8 as i64,
        1 => x as i16 as i64,
        2 => x as i32 as i64,
        3 => x as u8 as i64,
        4 => x as u16 as i64,
        5 => x as u32 as i64,
        _ => x,
    }
}

/// `x`, `code` tipinde aynı sayı mı?
#[inline(always)]
fn fits(x: i64, code: u8) -> bool {
    if code >= 128 {
        return x as u64 >> (code & 63) == 0;
    }
    if code >= 6 {
        // doğal64 → tam, tam → doğal64: üst bit sıfır olmalı; doğal64 → dar: aşağıdaki kesme yetmez, eksi görünen büyüktür.
        return x >= 0 && (code & 7 >= 6 || cut(x, code) == x);
    }
    cut(x, code) == x
}

#[derive(Clone, Copy)]
struct Frame {
    chunk: *const Chunk,
    pc: usize,
    base: usize,
    /// Dönüş değerinin yazılacağı mutlak yığın konumu.
    ret: usize,
    /// `CallOut` ile girildi: iki kanallı dönüş sonraki komuttan sürer, hata `out_err`'e yazılır.
    out: bool,
}

/// Akışı kesen olay.
#[derive(Debug)]
pub enum Fault {
    /// çık(kod)
    Exit(i32),
    /// Programcı hatası: `panik(...)`, dizi sınırı, sıfıra bölme, taşma, `doğrula`… Hiçbir `yakala`
    /// tutmaz (öneri 001, 4.8). Değer: Hata yapısı.
    Panic(Val),
    /// Hata verebilen yerleşiğin tipli hatası (yalnız `NativeTry` karşılar; değer dönüşte taşınır,
    /// VM'de paylaşılan bayrak yok: iç içe çağrıda karışmaz).
    Fail(Val),
    /// En dış düzeye ulaşan `dene` hatası (Hata yapısı). `yakala` blokları tutmaz.
    Unhandled(Val),
}

#[derive(Debug, Clone)]
pub struct TraceEntry {
    pub func: String,
    pub source: u32,
    pub line: u32,
}

pub struct Vm {
    pub prog: Program,
    pub heap: Heap,
    stack: *mut Val,
    frames: Vec<Frame>,
    pub globals: Vec<Val>,
    global_set: Vec<bool>,
    pinned: Vec<Val>,
    pub temp_roots: Vec<Val>,
    func_vals: Vec<Val>,
    variant_singletons: Vec<Val>,
    /// Bir söz denetleniyor (öneri 008).
    pub promising: bool,
    char_strs: Vec<Val>,
    pub out: Vec<u8>,
    pub sink: Box<dyn Write>,
    pub line_flush: bool,
    pub rng: u64,
    pub args: Vec<std::ffi::OsString>,
    pub scratch: String,
    /// Yakalanmayan son hatanın çağrı izi.
    pub last_trace: Vec<TraceEntry>,
    /// Hata dönüş izleri (öneri 001, 4.7): `fırlat` başlatır, her `dene` iletimi bir satır ekler.
    /// Her iz bir hata değerine bağlıdır; en son `TRACE_KEEP` hatanınki tutulur (en yenisi sonda).
    /// Tutamaçlar kuşaklı olduğu için toplanmış bir hatanın tutamacı yeni bir nesneyle karışmaz.
    pub err_traces: Vec<(Val, Vec<TraceEntry>)>,
    /// En dış çerçeve RetErr ile döndü (iki kanallı fonksiyon doğrudan çalıştırıldığında; test koşucusu).
    top_ret_err: bool,
    /// Son `CallOut` çağrısı hata döndürdü mü (`TestOut` okur).
    out_err: bool,
    /// Sürmekte olan `değiştir` erişimleri (`prog.places` sırası; öneri 005, 4.4).
    loans: Vec<u16>,
    /// Bu çalıştırmada çağrı yığını izi alındı mı (iç içe geri çağrıda en derin yer korunur).
    trace_fresh: bool,
    pub start_time: crate::ortam::Instant,
    /// Yerleşik fonksiyonlardan iç içe geri çağrı derinliği (Rust yığını sınırlı).
    callback_depth: u32,
    watch: Option<Watch>,
    /// Açık web sunucuları ve yanıt bekleyen bağlantılar.
    pub net: crate::kutuphane::ag::Net,
    /// `standart/dosya`nın açık dosyaları.
    pub files: crate::kutuphane::acik_dosya::Files,
    pub sockets: crate::kutuphane::soket::Sockets,
    /// Çalıştırılan başka programlar (öneri 047).
    pub programs: crate::kutuphane::program::Programs,
    /// Başlatılmış görevler (öneri 007).
    pub tasks: crate::kutuphane::gorev::Tasks,
}

impl Drop for Vm {
    fn drop(&mut self) {
        // SAFETY: `stack`, `new` içinde tam bu uzunluk ve kapasiteyle ayrılan Vec'ten gelir.
        unsafe { drop(Vec::from_raw_parts(self.stack, STACK_SLOTS, STACK_SLOTS)) };
    }
}

/// Denemede çalışan çağrının sınırları.
struct Watch {
    steps: u32,
    /// Yığının asıl toplama eşiği.
    threshold: usize,
}

const TRIAL_LIMIT: &str = "deneme sınırı aşıldı";

macro_rules! rt_err {
    ($vm:expr, $($t:tt)*) => { Err($vm.error(format!($($t)*))) };
}

impl Vm {
    pub fn new(sink: Box<dyn Write>) -> Vm {
        let mut v = vec![0u64; STACK_SLOTS];
        let stack = v.as_mut_ptr();
        std::mem::forget(v);
        let seed =
            crate::ortam::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0x1234_5678);
        Vm {
            prog: Program::default(),
            heap: Heap::new(),
            stack,
            frames: Vec::with_capacity(1024),
            trace_fresh: false,
            top_ret_err: false,
            out_err: false,
            loans: Vec::new(),
            globals: Vec::new(),
            global_set: Vec::new(),
            pinned: Vec::new(),
            temp_roots: Vec::new(),
            func_vals: Vec::new(),
            variant_singletons: Vec::new(),
            promising: false,
            char_strs: vec![0; 128],
            out: Vec::with_capacity(1 << 14),
            sink,
            line_flush: false,
            rng: seed | 1,
            args: Vec::new(),
            scratch: String::new(),
            last_trace: Vec::new(),
            err_traces: Vec::new(),
            start_time: crate::ortam::Instant::now(),
            callback_depth: 0,
            watch: None,
            net: Default::default(),
            files: Default::default(),
            sockets: Default::default(),
            programs: Default::default(),
            tasks: Default::default(),
        }
    }

    // ---- yığın erişimi (yalnız ham işaretçi üzerinden; bkz. değişmez 1) ----

    #[inline(always)]
    pub fn sget(&self, i: usize) -> Val {
        assert!(i < STACK_SLOTS);
        // SAFETY: i sınır içinde, bellek VM ömrü boyunca geçerli.
        unsafe { *self.stack.add(i) }
    }
    #[inline(always)]
    pub fn sset(&mut self, i: usize, v: Val) {
        assert!(i < STACK_SLOTS);
        // SAFETY: yukarıdaki gibi.
        unsafe { *self.stack.add(i) = v }
    }

    /// Bitmiş görevin makinesini yeni görev için hazırlar: program ve yüklü sabitler kalır, durum sıfırlanır (eski
    /// nesneler köksüzdür, sonraki toplamada gider).
    pub fn reset_for_task(&mut self, sink: Box<dyn Write>) {
        self.frames.clear();
        self.loans.clear();
        self.temp_roots.clear();
        self.err_traces.clear();
        self.last_trace.clear();
        self.trace_fresh = false;
        self.top_ret_err = false;
        self.out_err = false;
        self.callback_depth = 0;
        self.globals.fill(0);
        self.global_set.fill(false);
        self.out.clear();
        self.sink = sink;
        self.net = Default::default();
        self.tasks = Default::default();
        self.start_time = crate::ortam::Instant::now();
    }

    /// Küreselin değeri; henüz tanımlanmadıysa yok.
    pub fn global_value(&self, g: u32) -> Option<Val> {
        self.global_set[g as usize].then(|| self.globals[g as usize])
    }

    pub fn set_global_value(&mut self, g: u32, v: Val) {
        self.globals[g as usize] = v;
        self.global_set[g as usize] = true;
    }

    pub fn flush(&mut self) {
        if !self.out.is_empty() {
            let _ = self.sink.write_all(&self.out);
            self.out.clear();
        }
        let _ = self.sink.flush();
    }

    pub fn write_out(&mut self, s: &str, newline: bool) {
        self.out.extend_from_slice(s.as_bytes());
        if newline {
            self.out.push(b'\n');
        }
        // line_flush (terminal, kabuk): her yazım hemen görünür; iç hatada ekrandaki çıktı kaybolmaz.
        if self.out.len() > 1 << 15 || self.line_flush {
            self.flush();
        }
    }

    /// Programın yeni parçalarını yükler: metin sabitlerini yığına yerleştirir,
    /// atlama hedeflerini doğrular, küresel alanı büyütür.
    pub fn load(&mut self) {
        for i in self.prog.loaded..self.prog.chunks.len() {
            let chunk = &self.prog.chunks[i];
            validate(chunk, |f| self.prog.chunks.get(f as usize).is_some_and(|c| c.two_channel));
            if chunk.str_consts.is_empty() && chunk.tables.is_empty() {
                continue;
            }
            let mut c = (**chunk).clone_shallow();
            for (k, s) in &c.str_consts {
                let h = self.heap.new_str(s.to_string());
                self.pinned.push(h);
                c.consts[*k as usize] = h;
            }
            for (k, t) in &c.tables {
                let h = self.heap.alloc(Obj::Array(t.to_vec()));
                self.heap.share(h);
                self.pinned.push(h);
                c.consts[*k as usize] = h;
            }
            self.prog.chunks[i] = Arc::new(c);
        }
        self.prog.loaded = self.prog.chunks.len();
        self.prog.mark_floats();
        let ng = self.prog.globals.len();
        if self.globals.len() < ng {
            self.globals.resize(ng, 0);
            self.global_set.resize(ng, false);
        }
        if self.func_vals.len() < self.prog.chunks.len() {
            self.func_vals.resize(self.prog.chunks.len(), 0);
        }
        if self.variant_singletons.len() < self.prog.variants.len() {
            self.variant_singletons.resize(self.prog.variants.len(), 0);
        }
    }

    /// `fid` fonksiyonunu ana fonksiyon olarak çalıştırır.
    pub fn run_main(&mut self, fid: u32) -> Result<(), Fault> {
        self.frames.clear();
        self.loans.clear();
        self.trace_fresh = false;
        let chunk = Arc::as_ptr(&self.prog.chunks[fid as usize]);
        self.frames.push(Frame { chunk, pc: 0, base: 0, ret: 0, out: false });
        let r = self.run(0).map(|_| ());
        self.flush();
        r
    }

    /// Parametresiz bir fonksiyonu çağırır (test çalıştırıcı için). Küreseller korunur.
    /// `fırlatır Hata` fonksiyonun hata dönüşü `Unhandled(h)` olarak verilir.
    pub fn call_function(&mut self, fid: u32) -> Result<(), Fault> {
        self.frames.clear();
        self.loans.clear();
        self.trace_fresh = false;
        self.top_ret_err = false;
        self.promising = false;
        let chunk = Arc::as_ptr(&self.prog.chunks[fid as usize]);
        self.frames.push(Frame { chunk, pc: 0, base: 0, ret: 0, out: false });
        let r = self.run(0);
        self.flush();
        match r {
            Ok(h) if self.top_ret_err => Err(Fault::Unhandled(h)),
            Ok(_) => Ok(()),
            Err(f) => Err(f),
        }
    }

    // ---- hatalar ----

    /// Çalışma anı hatası: programcı hatasıdır, panik olarak biter (öneri 001, 4.9).
    pub fn error(&mut self, msg: String) -> Fault {
        let m = self.heap.new_str(msg);
        let h = self.heap.alloc(Obj::Struct { ty: HATA_STRUCT, fields: vec![m, NIL, NIL].into_boxed_slice() });
        Fault::Panic(h)
    }

    /// `p` yerine `değiştir` erişimi açılır (öneri 005, 4.4); ardından bir çağrı gelir.
    pub fn loan_begin(&mut self, p: u16) {
        self.loans.push(p);
    }

    /// Çağrı döndü: son `n` erişim kapanır.
    pub fn loan_end(&mut self, n: u16) {
        self.loans.truncate(self.loans.len().saturating_sub(n as usize));
    }

    /// `p` yerine erişilecek: örtüşen açık bir `değiştir` erişimi varsa panik.
    pub fn loan_check(&mut self, p: u16) -> Result<(), Fault> {
        let places = &self.prog.places;
        let (want, name) = &places[p as usize];
        let held = self.loans.iter().map(|q| &places[*q as usize]).find(|(q, _)| crate::erisim::gpath_overlaps(q, want));
        let Some((_, held)) = held else { return Ok(()) };
        let m = crate::erisim::loan_message(held, name);
        Err(self.error(m))
    }

    /// Hata nesnesinin mesajı.
    pub fn error_message(&self, h: Val) -> String {
        match self.heap.get(h) {
            Obj::Struct { fields, .. } if !fields.is_empty() => self.heap.str(fields[0]).to_string(),
            _ => "bilinmeyen hata".into(),
        }
    }

    /// Yakalanamayan hatayla (panik, en dış hata, çık) çalıştırmadan çıkış. Ana döngünün dışında
    /// tutulur: her `throw!` açılımında tekrarlanmasın (ölçüm: döngüye gömülünce nesne/dizi %4 yavaştı).
    #[cold]
    #[inline(never)]
    fn leave(&mut self, f: Fault, pc: usize, stop: usize) -> Fault {
        // Fail yalnız NativeTry'a döner; başka yere ulaşması derleyici hatasıdır.
        let f =
            if let Fault::Fail(_) = f { self.error("iç hata: hata verebilen yerleşik iki kanallı çağrılmadı".into()) } else { f };
        if matches!(f, Fault::Panic(_) | Fault::Unhandled(_)) && !self.trace_fresh {
            self.capture_trace(pc);
            self.trace_fresh = true;
        }
        self.frames.truncate(stop);
        f
    }

    /// Çağıran Entobi fonksiyonunun şu anki konumu (yerleşik çağrısı sırasında).
    pub fn here(&self) -> TraceEntry {
        let Some(f) = self.frames.last() else { return TraceEntry { func: String::new(), source: 0, line: 0 } };
        // SAFETY: çerçeve parçaları programdaki Rc'lerde yaşar.
        let c = unsafe { &*f.chunk };
        let line = c.lines.get(f.pc.saturating_sub(1)).copied().unwrap_or(0);
        TraceEntry { func: c.name.clone(), source: c.source, line }
    }

    /// Hata izi: `start` (fırlat) ya da `old` hatası `new` olarak iletildi (dene).
    /// Yalnız hata yolunda çalışır.
    #[cold]
    pub fn trace_error(&mut self, start: bool, old: Val, new: Val) {
        const TRACE_KEEP: usize = 16;
        let at = self.here();
        let found = if start { None } else { self.err_traces.iter().rposition(|t| t.0 == old) };
        let mut e = match found {
            Some(i) => self.err_traces.remove(i),
            None if self.err_traces.len() >= TRACE_KEEP => {
                let mut e = self.err_traces.remove(0);
                e.1.clear();
                e
            }
            None => (0, Vec::new()),
        };
        e.0 = new;
        // Aynı satırda hem doğup hem iletilen hata (yerleşik + dene) tek satır yazılır.
        let same = e.1.last().is_some_and(|l| l.line == at.line && l.source == at.source && l.func == at.func);
        if e.1.len() < 64 && !same {
            e.1.push(at);
        }
        self.err_traces.push(e);
    }

    /// Alansız çeşit durumunun paylaşılan nesnesi mi?
    pub fn is_singleton(&self, v: Val) -> bool {
        v != 0 && self.variant_singletons.contains(&v)
    }

    /// Hata verebilen yerleşik: (sonuç ya da tipli hata, başarısız mı). Ana döngünün dışında tutulur.
    #[inline(never)]
    fn native_try(&mut self, id: u16, base: usize, t: TyId) -> Result<(Val, bool), Fault> {
        match crate::kutuphane::uygulama::call(self, Native::ALL[id as usize], base, t) {
            Ok(v) => Ok((v, false)),
            Err(Fault::Fail(e)) => Ok((e, true)),
            Err(f) => Err(f),
        }
    }

    /// Giriş modülündeki bir hata çeşidinin durumu (yerleşiklerin tipli hataları; yalnız hata yolunda).
    #[cold]
    #[inline(never)]
    pub fn prelude_error(&mut self, enum_name: &str, variant: &str, fields: Vec<Val>) -> Val {
        // Denetçinin bağladığı kimlik: aynı adlı kullanıcı tipi yanlışlıkla seçilemez.
        let found = self.prog.native_errors.get(enum_name).and_then(|&i| {
            self.prog.enums.get(i as usize).and_then(|e| e.variants.iter().position(|v| v.name == variant)).map(|t| (i, t as u32))
        });
        let Some((enum_id, tag)) = found else { panic!("iç hata: yerleşik hata tipi '{enum_name}.{variant}' bağlanmamış") };
        self.heap.alloc(Obj::Variant { enum_id, tag, fields: fields.into_boxed_slice() })
    }

    /// `h` hatasının fırlatıldığı satır (iz varsa).
    pub fn trace_origin(&self, h: Val) -> Option<u32> {
        self.err_traces.iter().rev().find(|t| t.0 == h).and_then(|t| t.1.first()).map(|e| e.line)
    }

    /// `h` hatasının dönüş izi satırları ("fırlatıldı  dosya:satır  fonksiyon"); iz yoksa boş.
    #[cold]
    #[inline(never)]
    pub fn trace_lines(&self, h: Val) -> Vec<String> {
        let Some((_, et)) = self.err_traces.iter().rev().find(|t| t.0 == h) else { return Vec::new() };
        et.iter()
            .enumerate()
            .map(|(i, t)| {
                let file = self.prog.sources.get(t.source as usize).map_or("?", |s| s.name.as_str());
                let name = if t.func == "<ana>" { "ana program" } else { t.func.as_str() };
                let what = if i == 0 { "fırlatıldı" } else { "iletildi  " };
                format!("{what}  {file}:{}  {name}", t.line)
            })
            .collect()
    }

    /// Genel Hata'nın asıl değeri `kod` tipinde mi (yapı: sıra, çeşit: -(sıra+1)); `durum` < 0 her durum.
    #[cold]
    #[inline(never)]
    pub fn error_type_is(&self, v: Val, kod: i64, durum: i64) -> bool {
        if v == NIL {
            return false;
        }
        match self.heap.get(v) {
            Obj::Struct { ty, .. } => kod >= 0 && *ty as i64 == kod,
            Obj::Variant { enum_id, tag, .. } => kod < 0 && *enum_id as i64 == -kod - 1 && (durum < 0 || *tag as i64 == durum),
            _ => false,
        }
    }

    fn capture_trace(&mut self, cur_pc: usize) {
        self.last_trace.clear();
        let n = self.frames.len();
        for (i, f) in self.frames.iter().enumerate().rev() {
            // SAFETY: çerçeve parçaları programdaki Rc'lerde yaşar.
            let c = unsafe { &*f.chunk };
            let pc = if i == n - 1 { cur_pc } else { f.pc };
            let line = c.lines.get(pc.saturating_sub(1)).copied().unwrap_or(0);
            self.last_trace.push(TraceEntry { func: c.name.clone(), source: c.source, line });
            if self.last_trace.len() > 50 {
                break;
            }
        }
    }

    // ---- çöp toplama ----

    /// Doğru: denemenin sınırı aşıldı, çağrı kesilmeli.
    fn gc(&mut self, top: usize) -> bool {
        if self.watch.is_some()
            && let Some(over) = self.trial_point()
        {
            return over;
        }
        let top = top.min(STACK_SLOTS);
        // SAFETY: stack[0..top] geçerli ve şu anda başka referans yok.
        let stack = unsafe { std::slice::from_raw_parts(self.stack as *const Val, top) };
        let roots: [&[Val]; 7] =
            [stack, &self.globals, &self.pinned, &self.temp_roots, &self.func_vals, &self.variant_singletons, &self.char_strs];
        self.heap.collect(roots);
        if let Some(w) = &mut self.watch {
            w.threshold = std::mem::take(&mut self.heap.threshold);
        }
        false
    }

    /// Denemede her güvenli nokta buradan geçer. Sınır aşıldı mı; `None`: aşılmadı, toplama gerekiyor.
    #[cold]
    fn trial_point(&mut self) -> Option<bool> {
        let w = self.watch.as_mut().unwrap();
        w.steps = w.steps.saturating_sub(1);
        // Eşik canlı belleğin iki katıdır: 128 MB canlı veri.
        if w.steps == 0 || w.threshold > 256 << 20 {
            w.steps = 0;
            return Some(true);
        }
        (self.heap.allocated() <= w.threshold).then_some(false)
    }

    /// Deneme (öneri 008): eşik sıfırlanınca her güvenli nokta yukarıdaki yavaş yola girer; olağan çalışmanın hızı değişmez.
    /// `None`: süre ya da bellek sınırı aşıldı.
    pub fn trial(&mut self, fid: u32, steps: u32, args: impl FnOnce(&mut Vm) -> Vec<Val>) -> Option<Result<(), Fault>> {
        for (i, v) in args(self).into_iter().enumerate() {
            self.sset(i, v);
        }
        self.watch = Some(Watch { steps, threshold: self.heap.threshold });
        self.heap.threshold = 0;
        let r = self.call_function(fid);
        self.temp_roots.clear();
        self.callback_depth = 0;
        let w = self.watch.take().unwrap();
        self.heap.threshold = w.threshold;
        (w.steps > 0).then_some(r)
    }

    /// Çeşit değeri; alansız durum paylaşılan tek nesnedir.
    pub fn variant_value(&mut self, enum_id: u32, tag: u32, fields: Box<[Val]>) -> Val {
        let Some(v) = self.prog.variants.iter().position(|x| fields.is_empty() && (x.0, x.1) == (enum_id, tag)) else {
            return self.heap.alloc(Obj::Variant { enum_id, tag, fields });
        };
        if self.variant_singletons[v] == 0 {
            self.variant_singletons[v] = self.heap.alloc(Obj::Variant { enum_id, tag, fields });
        }
        self.variant_singletons[v]
    }

    /// Geçerli çerçevenin en üst yazmacı (geri çağrılar bunun üstünde başlar).
    fn current_top(&self) -> usize {
        match self.frames.last() {
            // SAFETY: yukarıdaki gibi.
            Some(f) => f.base + unsafe { (*f.chunk).nregs } as usize,
            None => 0,
        }
    }

    // ---- değer yardımcıları ----

    pub fn new_str(&mut self, s: String) -> Val {
        self.heap.new_str(s)
    }

    pub fn char_str(&mut self, c: char) -> Val {
        if (c as u32) < 128 {
            let i = c as usize;
            if self.char_strs[i] == 0 {
                self.char_strs[i] = self.heap.new_str(c.to_string());
            }
            return self.char_strs[i];
        }
        self.heap.new_str(c.to_string())
    }

    pub fn func_value(&mut self, f: u32) -> Val {
        if self.func_vals[f as usize] == 0 {
            self.func_vals[f as usize] = self.heap.alloc(Obj::Closure { func: f, captures: Box::new([]) });
        }
        self.func_vals[f as usize]
    }

    pub fn rand_u64(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// [lo, hi] içinde yansız tam: aralığa yetecek kadar üst bit alınır, sığmayan atılıp yeniden çekilir.
    pub fn rand_range(&mut self, lo: i64, hi: i64) -> i64 {
        let n = hi.wrapping_sub(lo) as u64;
        if n == 0 {
            return lo;
        }
        loop {
            let r = self.rand_u64() >> n.leading_zeros();
            if r <= n {
                return lo.wrapping_add(r as i64);
            }
        }
    }

    /// Değeri metne çevirir. `quote`: iç içe gösterimde metinler tırnaklı yazılır.
    pub fn fmt_value(&self, v: Val, ty: TyId, out: &mut String, quote: bool, depth: u32) {
        self.fmt_rec(v, ty, out, quote, depth, &mut Vec::new());
    }

    /// `path`: şu an yazdırılmakta olan kapsayıcı nesneler. Döngüsel yapıda aynı nesneye
    /// yeniden gelinirse içi yazılmaz (`N(...)`, `[...]`), Python'un repr'i gibi.
    fn fmt_rec(&self, v: Val, ty: TyId, out: &mut String, quote: bool, depth: u32, path: &mut Vec<Val>) {
        if depth > 48 {
            out.push_str("...");
            return;
        }
        let rt = self.prog.types[ty as usize];
        if matches!(rt, RtTy::Array(_) | RtTy::Map(..) | RtTy::Struct(_) | RtTy::Iface(_) | RtTy::Enum(_)) {
            if path.contains(&v) {
                match self.heap.get(v) {
                    Obj::Struct { ty: sid, .. } => {
                        out.push_str(&self.prog.structs[*sid as usize].name);
                        out.push_str("(...)");
                    }
                    Obj::Variant { enum_id, tag, .. } => {
                        out.push_str(&self.prog.enums[*enum_id as usize].variants[*tag as usize].name);
                        out.push_str("(...)");
                    }
                    _ => out.push_str("[...]"),
                }
                return;
            }
            path.push(v);
            self.fmt_inner(v, rt, out, quote, depth, path);
            path.pop();
            return;
        }
        self.fmt_inner(v, rt, out, quote, depth, path);
    }

    fn fmt_inner(&self, v: Val, rt: RtTy, out: &mut String, quote: bool, depth: u32, path: &mut Vec<Val>) {
        match rt {
            RtTy::Int => push_int(out, v2i(v)),
            RtTy::U64 => {
                let _ = write!(out, "{}", v2i(v) as u64);
            }
            RtTy::Money => {
                let _ = write!(out, "{} TL", crate::para::text(v2i(v)));
            }
            RtTy::Bits(s) => {
                let st = &self.prog.structs[s as usize];
                out.push_str(&st.name);
                let mut lead = "(";
                for p in st.bits.iter().flatten() {
                    let x = v2i(v) as u64 >> p.off & p.mask();
                    // Sıfır olmayan ayrılmış bitler `==`i etkiler, bu yüzden görünür.
                    if p.field.is_none() && x == 0 {
                        continue;
                    }
                    let _ = match p.ty {
                        crate::tip::Ty::Bool => write!(out, "{lead}{}: {}", p.name, if x != 0 { "doğru" } else { "yanlış" }),
                        _ => write!(out, "{lead}{}: {x}", p.name),
                    };
                    lead = ", ";
                }
                out.push(')');
            }
            RtTy::Float => fmt_float(v2f(v), out),
            RtTy::Unit(u) => {
                fmt_float(v2f(v), out);
                out.push(' ');
                out.push_str(&self.prog.units[u as usize]);
            }
            RtTy::Bool => out.push_str(if v != 0 { "doğru" } else { "yanlış" }),
            RtTy::Nil => out.push_str("yok"),
            RtTy::Str => {
                let s = self.heap.str(v);
                if quote {
                    out.push('"');
                    for c in s.chars() {
                        match c {
                            '"' => out.push_str("\\\""),
                            '\\' => out.push_str("\\\\"),
                            '\n' => out.push_str("\\n"),
                            '\t' => out.push_str("\\t"),
                            c => out.push(c),
                        }
                    }
                    out.push('"');
                } else {
                    out.push_str(&s);
                }
            }
            RtTy::Array(e) => {
                out.push('[');
                let items = self.heap.array(v);
                for (i, x) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    self.fmt_rec(*x, e, out, true, depth + 1, path);
                }
                out.push(']');
            }
            RtTy::Map(kt, vt) => {
                let m = self.heap.map(v);
                if m.live == 0 {
                    out.push_str("[:]");
                    return;
                }
                out.push('[');
                let mut first = true;
                for (k, x) in m.entries.iter().flatten() {
                    if !first {
                        out.push_str(", ");
                    }
                    first = false;
                    self.fmt_rec(*k, kt, out, true, depth + 1, path);
                    out.push_str(": ");
                    self.fmt_rec(*x, vt, out, true, depth + 1, path);
                }
                out.push(']');
            }
            // Arayüz değeri yapı da çeşit de olabilir: nesnenin kendisine bakılır.
            RtTy::Struct(_) | RtTy::Iface(_) | RtTy::Enum(_) => match self.heap.get(v) {
                Obj::Struct { ty: sid, fields } => {
                    let st = &self.prog.structs[*sid as usize];
                    if st.set {
                        let RtTy::Map(kt, _) = self.prog.types[st.fields[0].1 as usize] else { return };
                        out.push_str("küme([");
                        for (i, (k, _)) in self.heap.map(fields[0]).entries.iter().flatten().enumerate() {
                            if i > 0 {
                                out.push_str(", ");
                            }
                            self.fmt_rec(*k, kt, out, true, depth + 1, path);
                        }
                        out.push_str("])");
                        return;
                    }
                    out.push_str(&st.name);
                    out.push('(');
                    let mut first = true;
                    for (i, (name, fty)) in st.fields.iter().enumerate() {
                        // Gizli iç alanlar (Hata'nın asıl değeri vb.) yazılmaz.
                        if name.starts_with('\0') {
                            continue;
                        }
                        // Sıfır olmayan ayrılmış alan `==`i etkiler, bu yüzden görünür.
                        let reserved = name == crate::tip::RESERVED_FIELD;
                        if reserved && self.is_zero(fields[i], *fty) {
                            continue;
                        }
                        if !first {
                            out.push_str(", ");
                        }
                        first = false;
                        out.push_str(if reserved { "_" } else { name });
                        out.push_str(": ");
                        self.fmt_rec(fields[i], *fty, out, true, depth + 1, path);
                    }
                    out.push(')');
                }
                Obj::Variant { enum_id, tag, fields } => {
                    let var = &self.prog.enums[*enum_id as usize].variants[*tag as usize];
                    out.push_str(&var.name);
                    if !var.fields.is_empty() {
                        out.push('(');
                        for (i, (_, fty)) in var.fields.iter().enumerate() {
                            if i > 0 {
                                out.push_str(", ");
                            }
                            self.fmt_rec(fields[i], *fty, out, true, depth + 1, path);
                        }
                        out.push(')');
                    }
                }
                _ => out.push_str("<?>"),
            },
            RtTy::Func => {
                let name = match self.heap.get(v) {
                    Obj::Closure { func, .. } => self.prog.chunks[*func as usize].name.clone(),
                    _ => "?".into(),
                };
                let _ = write!(out, "<fonksiyon {name}>");
            }
            RtTy::Optional(inner) => {
                if v == 0 {
                    out.push_str("yok");
                } else if !self.prog.types[inner as usize].is_handle() {
                    let Obj::Boxed(x) = self.heap.get(v) else { return };
                    self.fmt_rec(*x, inner, out, quote, depth, path);
                } else {
                    self.fmt_rec(v, inner, out, quote, depth, path);
                }
            }
        }
    }

    /// Ayrılmış alan (tam sayı ya da baytlar) sıfır mı?
    fn is_zero(&self, v: Val, ty: TyId) -> bool {
        match self.prog.types[ty as usize] {
            RtTy::Array(_) => self.heap.array(v).iter().all(|x| *x == 0),
            _ => v == 0,
        }
    }

    pub fn to_string_val(&self, v: Val, ty: TyId) -> String {
        let mut s = String::new();
        self.fmt_value(v, ty, &mut s, false, 0);
        s
    }

    /// Yapısal eşitlik. Özyinelemesiz: karşılaştırılacak çiftler bir iş listesinde
    /// tutulur, bu yüzden çok uzun bağlı yapılar yığını taşırmaz. Uzun karşılaştırmada
    /// görülen çiftler kümeye alınır: döngüsel yapılar sonlanır (eşit döngüler eşit sayılır)
    /// ve paylaşılan alt yapılar bir kez karşılaştırılır. Her adım bir "ve" olduğundan
    /// tek uyuşmazlık sonucu belirler; zaten sıraya alınmış çifti atlamak güvenlidir.
    pub fn eq(&self, a: Val, b: Val, ty: TyId) -> bool {
        let mut work: Vec<(Val, Val, TyId)> = Vec::new();
        if !self.eq_step(a, b, ty, &mut work) {
            return false;
        }
        let mut seen: FxHashMap<(Val, Val, TyId), ()> = FxHashMap::default();
        let mut steps = 0usize;
        while let Some((a, b, ty)) = work.pop() {
            steps += 1;
            if steps > 256 && seen.insert((a, b, ty), ()).is_some() {
                continue;
            }
            if !self.eq_step(a, b, ty, &mut work) {
                return false;
            }
        }
        true
    }

    #[cold]
    fn key_text(&self, m: Val, k: Val) -> String {
        match self.heap.map(m) {
            m if m.str_keys() => format!("\"{}\"", self.heap.str(k)),
            m if m.nat => format!("{k}"),
            _ => format!("{}", v2i(k)),
        }
    }

    /// Basit tipleri yerinde karşılaştırır, kapsayıcıları sıraya alır (bellek ayırmadan
    /// karşılaştırılabilen yapılar için iş listesi hiç büyümez).
    #[inline]
    fn eq_or_push(&self, a: Val, b: Val, ty: TyId, work: &mut Vec<(Val, Val, TyId)>) -> bool {
        match self.prog.types[ty as usize] {
            RtTy::Int | RtTy::U64 | RtTy::Money | RtTy::Bits(_) | RtTy::Bool | RtTy::Nil | RtTy::Func => a == b,
            RtTy::Float | RtTy::Unit(_) => v2f(a) == v2f(b),
            RtTy::Str => a == b || *self.heap.str(a) == *self.heap.str(b),
            _ => {
                if a != b || self.prog.has_float[ty as usize] {
                    work.push((a, b, ty));
                }
                true
            }
        }
    }

    /// Bir çifti sığ karşılaştırır; iç öğe çiftlerini `work`e ekler.
    fn eq_step(&self, a: Val, b: Val, ty: TyId, work: &mut Vec<(Val, Val, TyId)>) -> bool {
        let t = self.prog.types[ty as usize];
        if matches!(t, RtTy::Float | RtTy::Unit(_)) {
            return v2f(a) == v2f(b);
        }
        // Aynı nesne: paylaşım programcıya görünmez, bu yüzden içinde ondalık varsa öğelere yine bakılır.
        if a == b && (a == 0 || !self.prog.has_float[ty as usize]) {
            return true;
        }
        match t {
            RtTy::Int | RtTy::U64 | RtTy::Money | RtTy::Bits(_) | RtTy::Bool | RtTy::Nil | RtTy::Func | RtTy::Float | RtTy::Unit(_) => {
                false
            }
            RtTy::Str => *self.heap.str(a) == *self.heap.str(b),
            RtTy::Array(e) => {
                let (x, y) = (self.heap.array(a), self.heap.array(b));
                if x.len() != y.len() {
                    return false;
                }
                match self.prog.types[e as usize] {
                    RtTy::Int | RtTy::U64 | RtTy::Money | RtTy::Bits(_) | RtTy::Bool | RtTy::Nil => x == y,
                    RtTy::Float | RtTy::Unit(_) => x.iter().zip(y.iter()).all(|(p, q)| v2f(*p) == v2f(*q)),
                    RtTy::Str => x.iter().zip(y.iter()).all(|(p, q)| p == q || *self.heap.str(*p) == *self.heap.str(*q)),
                    _ => {
                        let deep = self.prog.has_float[e as usize];
                        work.extend(x.iter().zip(y.iter()).filter(|(p, q)| deep || p != q).map(|(p, q)| (*p, *q, e)));
                        true
                    }
                }
            }
            RtTy::Map(_, vt) => {
                let (x, y) = (self.heap.map(a), self.heap.map(b));
                if x.live != y.live {
                    return false;
                }
                for (k, v) in x.entries.iter().flatten() {
                    let other = if x.str_keys() { y.get_str(&self.heap.str(*k)) } else { y.get_int(*k as i64) };
                    match other {
                        Some(w) if self.eq_or_push(*v, w, vt, work) => {}
                        _ => return false,
                    }
                }
                true
            }
            RtTy::Struct(_) | RtTy::Iface(_) | RtTy::Enum(_) => match (self.heap.get(a), self.heap.get(b)) {
                (Obj::Struct { ty: s1, fields: f1 }, Obj::Struct { ty: s2, fields: f2 }) if s1 == s2 => {
                    let st = &self.prog.structs[*s1 as usize];
                    // Gizli iç alanlar karşılaştırılmaz (tipleri durağan bilinmez).
                    st.fields.iter().enumerate().all(|(i, (n, ft))| n.starts_with('\0') || self.eq_or_push(f1[i], f2[i], *ft, work))
                }
                (Obj::Variant { enum_id: e1, tag: t1, fields: f1 }, Obj::Variant { enum_id: e2, tag: t2, fields: f2 })
                    if e1 == e2 && t1 == t2 =>
                {
                    let var = &self.prog.enums[*e1 as usize].variants[*t1 as usize];
                    var.fields.iter().enumerate().all(|(i, (_, ft))| self.eq_or_push(f1[i], f2[i], *ft, work))
                }
                _ => false,
            },
            RtTy::Optional(inner) => {
                if a == 0 || b == 0 {
                    return false;
                }
                if !self.prog.types[inner as usize].is_handle() {
                    match (self.heap.get(a), self.heap.get(b)) {
                        (Obj::Boxed(x), Obj::Boxed(y)) => work.push((*x, *y, inner)),
                        _ => return false,
                    }
                } else {
                    work.push((a, b, inner));
                }
                true
            }
        }
    }

    // ---- geri çağrı (yerleşik fonksiyonlardan betik fonksiyonu çağırma) ----

    /// Bir fonksiyon değerini argümanlarla çağırır ve sonucu döndürür.
    pub fn call_value(&mut self, f: Val, args: &[Val]) -> Result<Val, Fault> {
        let top = self.current_top();
        let new_base = top + 1;
        if new_base + 256 > STACK_SLOTS || self.frames.len() >= MAX_FRAMES {
            return rt_err!(self, "yığın taşması: çok derin özyineleme");
        }
        let (func, caps) = match self.heap.get(f) {
            Obj::Closure { func, captures } => (*func, captures.clone()),
            _ => return rt_err!(self, "iç hata: fonksiyon değeri bekleniyordu"),
        };
        self.sset(top, f);
        for (i, a) in args.iter().enumerate() {
            // Değer kipi: öğe geri çağrıya ödünç verilir (öneri 005, 4.9 tablosu), paylaşım biti kurulmaz.
            // Geri çağrının parametreleri okunurdur ve onlardan alınan kopya hemen alınır (üretici `borrowed`);
            // yerleşiğin alıcısına geri çağrıdan yazılabiliyorsa üretici alıcıyı paylaşır.
            self.sset(new_base + i, *a);
        }
        let chunk = Arc::as_ptr(&self.prog.chunks[func as usize]);
        // SAFETY: parça programda yaşar.
        let c = unsafe { &*chunk };
        for (i, r) in c.capture_regs.iter().enumerate() {
            self.sset(new_base + *r as usize, caps[i]);
        }
        // Güvenli nokta: fonksiyon değeri ve argümanlar artık yığında (kök).
        if self.heap.should_collect() && self.gc(new_base + c.nregs as usize) {
            return rt_err!(self, "{TRIAL_LIMIT}");
        }
        if self.callback_depth >= MAX_CALLBACKS {
            return rt_err!(self, "yığın taşması: geri çağrı (dönüştür, süz, sırala...) içinden çok derin özyineleme");
        }
        let depth = self.frames.len();
        self.frames.push(Frame { chunk, pc: 0, base: new_base, ret: top, out: false });
        self.callback_depth += 1;
        let open = self.loans.len();
        let r = self.run(depth);
        self.callback_depth -= 1;
        // Hatayla çıkışta içeride açılan erişimler kapanmadan kalır.
        self.loans.truncate(open);
        r
    }

    // ---- ana döngü ----

    /// Çerçeve sayısı `stop`a inene kadar çalıştırır; son dönüş değerini verir.
    pub fn run(&mut self, stop: usize) -> Result<Val, Fault> {
        let fr = *self.frames.last().expect("çerçeve yok");
        // SAFETY (tüm blok): bkz. modül başındaki değişmezler.
        let mut chunk: &Chunk = unsafe { &*fr.chunk };
        let mut code: *const Op = chunk.code.as_ptr();
        let mut consts: *const Val = chunk.consts.as_ptr();
        let mut pc = fr.pc;
        let mut base = fr.base;
        let mut regs: *mut Val = unsafe { self.stack.add(base) };

        macro_rules! r {
            ($i:expr) => {
                unsafe { *regs.add($i as usize) }
            };
        }
        macro_rules! w {
            ($i:expr, $v:expr) => {{
                let v: Val = $v;
                unsafe { *regs.add($i as usize) = v }
            }};
        }
        macro_rules! ri {
            ($i:expr) => {
                v2i(r!($i))
            };
        }
        macro_rules! rf {
            ($i:expr) => {
                v2f(r!($i))
            };
        }
        macro_rules! fetch_arg {
            () => {{
                let op = unsafe { *code.add(pc) };
                pc += 1;
                match op {
                    Op::Arg { v } => v,
                    _ => unreachable!("Arg bekleniyordu"),
                }
            }};
        }
        // Çerçeve durumunu yeniden yükle (çağrı/dönüş/hata sonrası).
        macro_rules! reload {
            () => {{
                let fr = *self.frames.last().unwrap();
                chunk = unsafe { &*fr.chunk };
                code = chunk.code.as_ptr();
                consts = chunk.consts.as_ptr();
                pc = fr.pc;
                base = fr.base;
                regs = unsafe { self.stack.add(base) };
            }};
        }
        macro_rules! save_pc {
            () => {
                self.frames.last_mut().unwrap().pc = pc;
            };
        }
        // Hata: çalıştırmayı bitirir (yakalayıcı yok; beklenen hatalar değer olarak döner).
        macro_rules! throw {
            ($fault:expr) => {{
                let fault: Fault = $fault;
                save_pc!();
                return Err(self.leave(fault, pc, stop));
            }};
        }
        macro_rules! tryv {
            ($e:expr) => {
                match $e {
                    Ok(v) => v,
                    Err(f) => throw!(f),
                }
            };
        }
        macro_rules! fail {
            ($($t:tt)*) => {
                throw!(self.error(format!($($t)*)))
            };
        }
        macro_rules! safepoint {
            () => {
                if self.heap.should_collect() && self.gc(base + chunk.nregs as usize) {
                    fail!("{TRIAL_LIMIT}");
                }
            };
        }
        // Koşullu atlama: koşul doğruysa sonraki Jmp'yi uygula, değilse atla.
        macro_rules! cjump {
            ($cond:expr) => {{
                if $cond {
                    let Op::Jmp { lo, hi } = (unsafe { *code.add(pc) }) else { unreachable!() };
                    let off = Op::jmp_off(lo, hi);
                    pc = (pc as isize + 1 + off) as usize;
                    if off < 0 {
                        safepoint!();
                    }
                } else {
                    pc += 1;
                }
            }};
        }
        macro_rules! int_op {
            ($a:expr, $b:expr, $c:expr, $m:ident, $what:literal) => {{
                match ri!($b).$m(ri!($c)) {
                    Some(x) => w!($a, i2v(x)),
                    None => throw!(self.error(overflow_msg($what, ri!($b), ri!($c)))),
                }
            }};
        }
        // Çağrı: yeni çerçeveyi kur ve ona geç.
        macro_rules! enter {
            ($func:expr, $new_base:expr, $ret:expr) => {{
                let nb: usize = $new_base;
                if nb + 256 > STACK_SLOTS || self.frames.len() >= MAX_FRAMES {
                    fail!("yığın taşması: çok derin özyineleme (sonlanmayan bir özyineleme olabilir)");
                }
                safepoint!();
                save_pc!();
                let ch = Arc::as_ptr(&self.prog.chunks[$func as usize]);
                self.frames.push(Frame { chunk: ch, pc: 0, base: nb, ret: $ret, out: false });
                chunk = unsafe { &*ch };
                code = chunk.code.as_ptr();
                consts = chunk.consts.as_ptr();
                pc = 0;
                base = nb;
                regs = unsafe { self.stack.add(base) };
            }};
        }

        loop {
            let op = unsafe { *code.add(pc) };
            pc += 1;
            match op {
                Op::Move { a, b } => w!(a, r!(b)),
                Op::Share { a } => self.heap.share(r!(a)),
                Op::Copy { a } => {
                    let v = r!(a);
                    w!(a, self.heap.copy(v))
                }
                Op::Own { a } => {
                    let v = r!(a);
                    let n = self.heap.own(v);
                    if n != v {
                        w!(a, n)
                    }
                }
                Op::OwnIdx { a, b, c } => {
                    let i = ri!(c);
                    let (c0, cont) = (r!(b), self.heap.own(r!(b)));
                    if cont != c0 {
                        w!(b, cont)
                    }
                    let arr = self.heap.array(cont);
                    let len = arr.len();
                    let idx = if i < 0 { i + len as i64 } else { i };
                    if idx < 0 || idx as usize >= len {
                        fail!("dizi sınırı aşıldı: indeks {i}, dizinin uzunluğu {len}");
                    }
                    let v = arr[idx as usize];
                    let n = self.heap.own(v);
                    if n != v {
                        self.heap.array_mut(cont)[idx as usize] = n;
                    }
                    w!(a, n)
                }
                Op::OwnMap { a, b, c } => {
                    let (c0, m, k) = (r!(b), self.heap.own(r!(b)), r!(c));
                    if m != c0 {
                        w!(b, m)
                    }
                    let mo = self.heap.map(m);
                    let found = if mo.str_keys() { mo.get_str(self.heap.str(k)) } else { mo.get_int(k as i64) };
                    let Some(v) = found else {
                        let kd = self.key_text(m, k);
                        fail!("haritada {kd} anahtarı yok (güvenli okuma için h.al(anahtar) ?? varsayılan)");
                    };
                    let n = self.heap.own(v);
                    if n != v {
                        // Anahtar haritada var: ekleme yeni giriş açmaz, bayt hesabı değişmez.
                        if self.heap.map(m).str_keys() {
                            self.scratch.clear();
                            self.scratch.push_str(self.heap.str(k));
                            let ks = std::mem::take(&mut self.scratch);
                            self.heap.map_mut(m).insert_str(&ks, k, n);
                            self.scratch = ks;
                        } else {
                            self.heap.map_mut(m).insert_int(k as i64, n);
                        }
                    }
                    w!(a, n)
                }
                Op::OwnField { a, b, c } => {
                    let (c0, cont) = (r!(b), self.heap.own(r!(b)));
                    if cont != c0 {
                        w!(b, cont)
                    }
                    let v = match self.heap.get(cont) {
                        Obj::Struct { fields, .. } => fields[c as usize],
                        _ => fail!("iç hata: yapı bekleniyordu"),
                    };
                    let n = self.heap.own(v);
                    if n != v
                        && let Obj::Struct { fields, .. } = self.heap.get_mut(cont)
                    {
                        fields[c as usize] = n;
                    }
                    w!(a, n)
                }
                Op::OwnGlobal { a, g } => {
                    let v = r!(a);
                    let n = self.heap.own(v);
                    if n != v {
                        w!(a, n);
                        self.globals[g as usize] = n;
                    }
                }
                Op::LoadK { a, k } => w!(a, unsafe { *consts.add(k as usize) }),
                Op::LoadInt { a, v } => w!(a, i2v(v as i64)),
                Op::LoadNil { a } => w!(a, 0),
                Op::LoadTrue { a } => w!(a, 1),
                Op::GetGlobal { a, g } => w!(a, self.globals[g as usize]),
                Op::GetGlobalChk { a, g } => {
                    if !self.global_set[g as usize] {
                        let name = self.prog.globals[g as usize].clone();
                        fail!("'{name}' küresel değişkeni henüz değer almadı (tanımlandığı satır henüz çalışmadı)");
                    }
                    w!(a, self.globals[g as usize])
                }
                Op::SetGlobal { a, g } => {
                    self.globals[g as usize] = r!(a);
                    self.global_set[g as usize] = true;
                }

                Op::AddI { a, b, c } => int_op!(a, b, c, checked_add, "toplama"),
                Op::SubI { a, b, c } => int_op!(a, b, c, checked_sub, "çıkarma"),
                Op::MulI { a, b, c } => int_op!(a, b, c, checked_mul, "çarpma"),
                Op::DivI { a, b, c } => {
                    let (x, y) = (ri!(b), ri!(c));
                    if y == 0 {
                        fail!("sıfıra bölme: {x} / 0");
                    }
                    let Some(mut q) = x.checked_div(y) else { fail!("tam sayı taşması (bölme): {x} / {y}") };
                    if x % y != 0 && ((x < 0) != (y < 0)) {
                        q -= 1;
                    }
                    w!(a, i2v(q))
                }
                Op::ModI { a, b, c } => {
                    let (x, y) = (ri!(b), ri!(c));
                    if y == 0 {
                        fail!("sıfıra bölme (kalan): {x} % 0");
                    }
                    let mut m = x.wrapping_rem(y);
                    if m != 0 && ((m < 0) != (y < 0)) {
                        m += y;
                    }
                    w!(a, i2v(m))
                }
                Op::AddImm { a, b, imm } => match ri!(b).checked_add(imm as i64) {
                    Some(x) => w!(a, i2v(x)),
                    None => throw!(self.error(overflow_msg("toplama/çıkarma", ri!(b), imm as i64))),
                },
                Op::NegI { a, b } => match ri!(b).checked_neg() {
                    Some(x) => w!(a, i2v(x)),
                    None => fail!("tam sayı taşması: {} sayısının eksisi alınamaz", ri!(b)),
                },

                Op::AndI { a, b, c } => w!(a, r!(b) & r!(c)),
                Op::OrI { a, b, c } => w!(a, r!(b) | r!(c)),
                Op::XorI { a, b, c } => w!(a, r!(b) ^ r!(c)),
                Op::ShlI { a, b, c } => {
                    let (x, n) = (ri!(b), ri!(c));
                    let y = if (0..64).contains(&n) { x << n } else { 0 };
                    if n < 0 {
                        fail!("kaydırma sayısı eksi olamaz: {n}");
                    }
                    if y >> n.min(63) != x {
                        fail!("tam sayı taşması (kaydırma): {x} << {n}; {SHL_MSG}");
                    }
                    w!(a, i2v(y))
                }
                Op::ShrI { a, b, c } => {
                    let n = ri!(c);
                    if n < 0 {
                        fail!("kaydırma sayısı eksi olamaz: {n}");
                    }
                    w!(a, i2v(ri!(b) >> n.min(63)))
                }
                Op::Num { a, b, c } => {
                    let k = fetch_arg!();
                    match num_op(k, ri!(b), ri!(c)) {
                        Ok(x) => w!(a, i2v(x)),
                        Err(m) => throw!(self.error(m)),
                    }
                }
                Op::Fit { a, b, t: crate::tip::FIT_FLOAT } => {
                    let x = ri!(b);
                    if !crate::tip::exact_float(x) {
                        throw!(self.error(fit_msg(x, crate::tip::FIT_FLOAT)));
                    }
                    w!(a, f2v(x as f64))
                }
                Op::Fit { a, b, t } => {
                    let x = ri!(b);
                    if !fits(x, t) {
                        throw!(self.error(fit_msg(x, t)));
                    }
                    w!(a, i2v(x))
                }
                Op::Cut { a, b, t } => w!(a, i2v(cut(ri!(b), t))),
                Op::Inv { a, b, t } => w!(a, i2v(cut(!ri!(b), t))),

                Op::AddF { a, b, c } => w!(a, f2v(rf!(b) + rf!(c))),
                Op::SubF { a, b, c } => w!(a, f2v(rf!(b) - rf!(c))),
                Op::MulF { a, b, c } => w!(a, f2v(rf!(b) * rf!(c))),
                Op::DivF { a, b, c } => w!(a, f2v(rf!(b) / rf!(c))),
                Op::ModF { a, b, c } => {
                    let (x, y) = (rf!(b), rf!(c));
                    let mut m = x % y;
                    if m != 0.0 && ((m < 0.0) != (y < 0.0)) {
                        m += y;
                    } else if m == 0.0 {
                        // Kalan bölenin işaretini alır, sıfır da dahil (Python: -0.0 % 1.0 → 0.0).
                        m = 0.0f64.copysign(y);
                    }
                    w!(a, f2v(m))
                }
                Op::NegF { a, b } => w!(a, f2v(-rf!(b))),
                Op::IntToFloat { a, b } => w!(a, f2v(ri!(b) as f64)),

                Op::Not { a, b } => w!(a, (r!(b) == 0) as Val),
                Op::EqI { a, b, c } => w!(a, (r!(b) == r!(c)) as Val),
                Op::LtI { a, b, c } => w!(a, (ri!(b) < ri!(c)) as Val),
                Op::LeI { a, b, c } => w!(a, (ri!(b) <= ri!(c)) as Val),
                Op::EqF { a, b, c } => w!(a, (rf!(b) == rf!(c)) as Val),
                Op::LtF { a, b, c } => w!(a, (rf!(b) < rf!(c)) as Val),
                Op::LeF { a, b, c } => w!(a, (rf!(b) <= rf!(c)) as Val),
                Op::LtS { a, b, c } => {
                    let o = turkce::compare(&self.heap.str(r!(b)), &self.heap.str(r!(c)));
                    w!(a, o.is_lt() as Val)
                }
                Op::LeS { a, b, c } => {
                    let o = turkce::compare(&self.heap.str(r!(b)), &self.heap.str(r!(c)));
                    w!(a, o.is_le() as Val)
                }
                Op::EqDeep { a, b, c } => {
                    let t = fetch_arg!();
                    let e = self.eq(r!(b), r!(c), t);
                    w!(a, e as Val)
                }
                Op::IsNil { a, b } => w!(a, (r!(b) == 0) as Val),

                Op::JEqI { a, b, k } => cjump!((r!(a) == r!(b)) == k),
                Op::JLtI { a, b, k } => cjump!((ri!(a) < ri!(b)) == k),
                Op::JLeI { a, b, k } => cjump!((ri!(a) <= ri!(b)) == k),
                Op::JEqIK { a, imm, k } => cjump!((ri!(a) == imm as i64) == k),
                Op::JLtIK { a, imm, k } => cjump!((ri!(a) < imm as i64) == k),
                Op::JLeIK { a, imm, k } => cjump!((ri!(a) <= imm as i64) == k),
                Op::JGtIK { a, imm, k } => cjump!((ri!(a) > imm as i64) == k),
                Op::JGeIK { a, imm, k } => cjump!((ri!(a) >= imm as i64) == k),
                Op::JEqF { a, b, k } => cjump!((rf!(a) == rf!(b)) == k),
                Op::JLtF { a, b, k } => cjump!((rf!(a) < rf!(b)) == k),
                Op::JLeF { a, b, k } => cjump!((rf!(a) <= rf!(b)) == k),
                Op::JLtS { a, b, k } => {
                    let o = turkce::compare(&self.heap.str(r!(a)), &self.heap.str(r!(b)));
                    cjump!(o.is_lt() == k)
                }
                Op::JLeS { a, b, k } => {
                    let o = turkce::compare(&self.heap.str(r!(a)), &self.heap.str(r!(b)));
                    cjump!(o.is_le() == k)
                }
                Op::Test { a, k } => cjump!((r!(a) != 0) == k),
                Op::Jmp { lo, hi } => {
                    let off = Op::jmp_off(lo, hi);
                    pc = (pc as isize + off) as usize;
                    if off < 0 {
                        safepoint!();
                    }
                }

                Op::ToStr { a, b } => {
                    let t = fetch_arg!();
                    let s = self.to_string_val(r!(b), t);
                    w!(a, self.heap.new_str(s))
                }
                Op::Concat { a, b, c } => {
                    let v = self.heap.append(r!(b), r!(c));
                    w!(a, v)
                }
                Op::ConcatN { a, b, n } => {
                    let mut len = 0;
                    for i in 0..n {
                        len += self.heap.str_len(r!(b + i));
                    }
                    let mut s = String::with_capacity(len);
                    for i in 0..n {
                        s.push_str(&self.heap.str(r!(b + i)));
                    }
                    w!(a, self.heap.new_str(s))
                }

                Op::Fmt { a, b, n } => {
                    let mut s = String::with_capacity(16 * n as usize);
                    for i in 0..n {
                        let t = fetch_arg!();
                        let v = r!(b + i);
                        match self.prog.types[t as usize] {
                            RtTy::Str => s.push_str(self.heap.str(v)),
                            RtTy::Int => push_int(&mut s, v2i(v)),
                            _ => self.fmt_value(v, t, &mut s, false, 0),
                        }
                    }
                    w!(a, self.heap.new_str(s))
                }
                Op::NewArray { a, b, n } => {
                    let mut v = Vec::with_capacity(n as usize);
                    for i in 0..n {
                        v.push(r!(b + i));
                    }
                    w!(a, self.heap.alloc(Obj::Array(v)))
                }
                Op::NewMap { a, b, n } => {
                    let kind = fetch_arg!();
                    let str_keys = kind == 1;
                    let mut m = MapObj::new(str_keys);
                    m.nat = kind == 2;
                    for i in 0..n {
                        let (k, v) = (r!(b + 2 * i), r!(b + 2 * i + 1));
                        if str_keys {
                            let ks = self.heap.str(k).to_string();
                            m.insert_str(&ks, k, v);
                        } else {
                            m.insert_int(k as i64, v);
                        }
                    }
                    w!(a, self.heap.alloc(Obj::Map(Box::new(m))))
                }
                Op::GetIdx { a, b, c } => {
                    let arr = self.heap.array(r!(b));
                    let i = ri!(c);
                    let len = arr.len();
                    let idx = if i < 0 { i + len as i64 } else { i };
                    if idx < 0 || idx as usize >= len {
                        fail!("dizi sınırı aşıldı: indeks {i}, dizinin uzunluğu {len}");
                    }
                    let v = arr[idx as usize];
                    w!(a, v)
                }
                Op::SetIdx { a, b, c } => {
                    let v = r!(c);
                    let i = ri!(b);
                    let arr = self.heap.array_mut(r!(a));
                    let len = arr.len();
                    let idx = if i < 0 { i + len as i64 } else { i };
                    if idx < 0 || idx as usize >= len {
                        fail!("dizi sınırı aşıldı: indeks {i}, dizinin uzunluğu {len}");
                    }
                    arr[idx as usize] = v;
                }
                Op::GetMap { a, b, c } => {
                    let (m, k) = (r!(b), r!(c));
                    let mo = self.heap.map(m);
                    let found = if mo.str_keys() { mo.get_str(self.heap.str(k)) } else { mo.get_int(k as i64) };
                    match found {
                        Some(v) => w!(a, v),
                        None => {
                            let kd = self.key_text(m, k);
                            fail!("haritada {kd} anahtarı yok (güvenli okuma için h.al(anahtar) ?? varsayılan)");
                        }
                    }
                }
                Op::SetMap { a, b, c } => {
                    let (m, k, v) = (r!(a), r!(b), r!(c));
                    let mo = self.heap.map_mut(m);
                    if !mo.str_keys() {
                        if mo.insert_int(k as i64, v) {
                            self.heap.allocated += 40;
                        }
                    } else {
                        self.scratch.clear();
                        self.scratch.push_str(self.heap.str(k));
                        let ks = std::mem::take(&mut self.scratch);
                        if self.heap.map_mut(m).insert_str(&ks, k, v) {
                            self.heap.allocated += 48 + ks.len();
                        }
                        self.scratch = ks;
                    }
                }
                Op::GetStrIdx { a, b, c } => {
                    let i = ri!(c);
                    let so = self.heap.str_obj(r!(b));
                    let n = so.char_count() as i64;
                    let idx = if i < 0 { i + n } else { i };
                    let ch = if idx < 0 || idx >= n {
                        None
                    } else {
                        so.char_range(idx as usize).and_then(|(x, _)| so_char(self.heap.str(r!(b)), x))
                    };
                    match ch {
                        Some(ch) => {
                            let v = self.char_str(ch);
                            w!(a, v)
                        }
                        None => fail!("metin sınırı aşıldı: indeks {i}, metnin uzunluğu {n}"),
                    }
                }
                Op::Len { a, b } => w!(a, self.heap.array(r!(b)).len() as Val),
                Op::SliceAt { a, b, c } => {
                    let (i, ln) = (ri!(b), ri!(c + 1));
                    let k = if i < 0 { i + ln } else { i };
                    if k < 0 || k >= ln {
                        fail!("dilim sınırı aşıldı: indeks {i}, dilimin uzunluğu {ln}");
                    }
                    w!(a, i2v(ri!(c) + k))
                }
                Op::SliceCut { a, b } => {
                    let (len, x, y) = (ri!(b + 1), ri!(b + 2), ri!(b + 3));
                    let (lo, hi) = (if x < 0 { x + len } else { x }, if y < 0 { y + len } else { y });
                    if lo < 0 || hi > len || lo > hi {
                        fail!("[{x}..{y}]: geçersiz parça, uzunluk {len}");
                    }
                    let st = ri!(b) + lo;
                    w!(a, i2v(st));
                    w!(a + 1, i2v(hi - lo))
                }
                Op::Push { a, b } => {
                    let v = r!(b);
                    self.heap.array_mut(r!(a)).push(v);
                    self.heap.allocated += 8;
                }
                Op::PushOwn { a, b } => {
                    let (d, v) = (r!(a), r!(b));
                    let d2 = self.heap.own(d);
                    if d2 != d {
                        w!(a, d2)
                    }
                    self.heap.array_mut(d2).push(v);
                    self.heap.allocated += 8;
                }
                Op::Range { a, b, c } | Op::RangeIncl { a, b, c } => {
                    let (lo, hi) = (ri!(b), ri!(c));
                    let incl = matches!(op, Op::RangeIncl { .. });
                    // i128: sınır en büyük/en küçük tam sayı olsa da taşmaz.
                    let n = (hi as i128 - lo as i128 + incl as i128).max(0);
                    if n > 100_000_000 {
                        fail!("aralık çok büyük: {n} öğe (dizi yerine 'her i a..b içinde' döngüsü kullanın)");
                    }
                    let v: Vec<Val> = if incl { (lo..=hi).map(i2v).collect() } else { (lo..hi).map(i2v).collect() };
                    w!(a, self.heap.alloc(Obj::Array(v)))
                }

                Op::ForPrep { a, off } => {
                    if ri!(a) >= ri!(a + 1) {
                        pc = (pc as isize + off as isize) as usize;
                    }
                }
                Op::ForLoop { a, off } => {
                    let x = ri!(a) + 1;
                    w!(a, i2v(x));
                    if x < ri!(a + 1) {
                        pc = (pc as isize + off as isize) as usize;
                        safepoint!();
                    }
                }
                Op::ForPrepIncl { a, off } => {
                    if ri!(a) > ri!(a + 1) {
                        pc = (pc as isize + off as isize) as usize;
                    }
                }
                Op::ForLoopIncl { a, off } => {
                    let x = ri!(a);
                    if x < ri!(a + 1) {
                        w!(a, i2v(x + 1));
                        pc = (pc as isize + off as isize) as usize;
                        safepoint!();
                    }
                }
                Op::IterArr { a, off } => {
                    let i = r!(a + 1) as usize;
                    let arr = self.heap.array(r!(a));
                    if i < arr.len() {
                        let v = arr[i];
                        w!(a + 2, v);
                        w!(a + 1, (i + 1) as Val);
                    } else {
                        pc = (pc as isize + off as isize) as usize;
                    }
                }
                Op::IterMap { a, off } => {
                    // R[a+1]: 0 = başlamadı; sonra (sürüm << 32) | sonraki konum (≥ 1).
                    let st = r!(a + 1);
                    let m = self.heap.map(r!(a));
                    if st != 0 && (st >> 32) as u32 != m.version {
                        fail!("{}", map_changed_msg());
                    }
                    match m.next_from((st & 0xffff_ffff) as usize) {
                        Some((p, k, v)) => {
                            let ver = m.version;
                            w!(a + 2, k);
                            w!(a + 3, v);
                            w!(a + 1, ((ver as Val) << 32) | (p + 1) as Val);
                        }
                        None => pc = (pc as isize + off as isize) as usize,
                    }
                }
                Op::IterStr { a, off } => {
                    let pos = r!(a + 1) as usize;
                    let ch = self.heap.str(r!(a))[pos..].chars().next();
                    match ch {
                        Some(ch) => {
                            let v = self.char_str(ch);
                            w!(a + 2, v);
                            w!(a + 1, (pos + ch.len_utf8()) as Val);
                        }
                        None => pc = (pc as isize + off as isize) as usize,
                    }
                }

                Op::Call { a, f } => {
                    let nb = base + a as usize;
                    enter!(f, nb, nb);
                }
                Op::CallOut { a, f } => {
                    let nb = base + a as usize + 1;
                    enter!(f, nb, nb - 1);
                    self.frames.last_mut().unwrap().out = true;
                }
                Op::TestOut => cjump!(self.out_err),
                Op::CallV { a, n: _ } => {
                    let fv = r!(a);
                    let (func, ncap) = match self.heap.get(fv) {
                        Obj::Closure { func, captures } => (*func, captures.len()),
                        _ => fail!("iç hata: fonksiyon değeri bekleniyordu"),
                    };
                    let nb = base + a as usize + 1;
                    let ret = base + a as usize;
                    enter!(func, nb, ret);
                    if ncap > 0 {
                        let Obj::Closure { captures, .. } = self.heap.get(fv) else { unreachable!() };
                        for (i, cr) in chunk.capture_regs.iter().enumerate() {
                            let v = captures[i];
                            w!(*cr, v);
                        }
                    }
                }
                Op::CallIface { a, slot } => {
                    let out = (slot & crate::komut::IFACE_OUT != 0) as usize;
                    let slot = slot & !crate::komut::IFACE_OUT;
                    let nb = base + a as usize + out;
                    let obj = r!(a as usize + out);
                    // Tablo satırı: yapılar, ardından çeşitler (uretici::build_vtables).
                    let sid = match self.heap.get(obj) {
                        Obj::Struct { ty, .. } => *ty,
                        Obj::Variant { enum_id, .. } => self.prog.structs.len() as u32 + *enum_id,
                        _ => fail!("iç hata: arayüz değeri bir yapı değil"),
                    };
                    let func = self.prog.vtables[slot as usize].get(sid as usize).copied().unwrap_or(u32::MAX);
                    if func == u32::MAX {
                        let name = self.prog.iface_slots[slot as usize].name.clone();
                        fail!("iç hata: '{name}' yöntemi bulunamadı");
                    }
                    enter!(func, nb, base + a as usize);
                }
                Op::Native { a, id } => {
                    let t = fetch_arg!();
                    save_pc!();
                    let native = Native::ALL[id as usize];
                    let v = tryv!(crate::kutuphane::uygulama::call(self, native, base + a as usize, t));
                    w!(a, v);
                }
                Op::NativeTry { a, id } => {
                    let t = fetch_arg!();
                    save_pc!();
                    let (v, failed) = tryv!(self.native_try(id, base + a as usize, t));
                    w!(a, v);
                    if !failed {
                        // Hata yoluna giden Jmp atlanır (validate: Arg'dan sonra Jmp var).
                        pc += 1;
                    }
                }
                Op::Ret { a } => {
                    let v = r!(a);
                    let done = self.frames.pop().unwrap();
                    self.sset(done.ret, v);
                    if self.frames.len() <= stop || self.frames.is_empty() {
                        return Ok(v);
                    }
                    reload!();
                }
                Op::RetOk { a } => {
                    let v = r!(a);
                    let done = self.frames.pop().unwrap();
                    self.sset(done.ret, v);
                    if self.frames.len() <= stop || self.frames.is_empty() {
                        self.top_ret_err = false;
                        return Ok(v);
                    }
                    if done.out {
                        self.out_err = false;
                    } else {
                        // Çağıranın Call'ından sonraki Jmp (hata yolu) atlanır.
                        self.frames.last_mut().unwrap().pc += 1;
                    }
                    reload!();
                }
                Op::RetErr { a } => {
                    let v = r!(a);
                    let done = self.frames.pop().unwrap();
                    self.sset(done.ret, v);
                    if self.frames.len() <= stop || self.frames.is_empty() {
                        self.top_ret_err = true;
                        return Ok(v);
                    }
                    self.out_err = done.out;
                    reload!();
                }
                Op::RetNil => {
                    let done = self.frames.pop().unwrap();
                    self.sset(done.ret, 0);
                    if self.frames.len() <= stop || self.frames.is_empty() {
                        return Ok(0);
                    }
                    reload!();
                }
                Op::Closure { a, f } => {
                    let ncap = self.prog.chunks[f as usize].ncaptures as usize;
                    if ncap == 0 {
                        let v = self.func_value(f as u32);
                        w!(a, v);
                    } else {
                        let caps: Vec<Val> = (0..ncap).map(|i| r!(a as usize + i)).collect();
                        w!(a, self.heap.alloc(Obj::Closure { func: f as u32, captures: caps.into_boxed_slice() }));
                    }
                }

                Op::NewStruct { a, s } => {
                    let n = self.prog.structs[s as usize].fields.len();
                    let fields: Vec<Val> = (0..n).map(|i| r!(a as usize + i)).collect();
                    w!(a, self.heap.alloc(Obj::Struct { ty: s as u32, fields: fields.into_boxed_slice() }));
                }
                Op::GetField { a, b, c } => {
                    let v = match self.heap.get(r!(b)) {
                        Obj::Struct { fields, .. } => fields[c as usize],
                        _ => fail!("iç hata: yapı bekleniyordu"),
                    };
                    w!(a, v)
                }
                Op::SetField { a, b, c } => {
                    let v = r!(c);
                    match self.heap.get_mut(r!(a)) {
                        Obj::Struct { fields, .. } => fields[b as usize] = v,
                        _ => fail!("iç hata: yapı bekleniyordu"),
                    }
                }
                Op::NewVariant { a, v } => {
                    let (eid, tag, n) = self.prog.variants[v as usize];
                    if n == 0 {
                        if self.variant_singletons[v as usize] == 0 {
                            self.variant_singletons[v as usize] = self.heap.alloc(Obj::Variant { enum_id: eid, tag, fields: Box::new([]) });
                        }
                        w!(a, self.variant_singletons[v as usize]);
                    } else {
                        let fields: Vec<Val> = (0..n as usize).map(|i| r!(a as usize + i)).collect();
                        w!(a, self.heap.alloc(Obj::Variant { enum_id: eid, tag, fields: fields.into_boxed_slice() }));
                    }
                }
                Op::GetTag { a, b } => {
                    let t = match self.heap.get(r!(b)) {
                        Obj::Variant { tag, .. } => *tag,
                        _ => fail!("iç hata: çeşit değeri bekleniyordu"),
                    };
                    w!(a, t as Val)
                }
                Op::VariantField { a, b, c } => {
                    let v = match self.heap.get(r!(b)) {
                        Obj::Variant { fields, .. } => fields[c as usize],
                        _ => fail!("iç hata: çeşit değeri bekleniyordu"),
                    };
                    w!(a, v)
                }
                Op::Wrap { a, b } => {
                    let v = r!(b);
                    w!(a, self.heap.alloc(Obj::Boxed(v)))
                }
                Op::Unwrap { a, b } => {
                    let v = match self.heap.get(r!(b)) {
                        Obj::Boxed(v) => *v,
                        _ => fail!("iç hata: kutulu değer bekleniyordu"),
                    };
                    w!(a, v)
                }

                Op::Arg { .. } => unreachable!("Arg tek başına çalıştırılamaz"),
            }
        }
    }
}

impl Chunk {
    fn clone_shallow(&self) -> Chunk {
        Chunk {
            name: self.name.clone(),
            code: self.code.clone(),
            lines: self.lines.clone(),
            consts: self.consts.clone(),
            nregs: self.nregs,
            nparams: self.nparams,
            ncaptures: self.ncaptures,
            capture_regs: self.capture_regs.clone(),
            source: self.source,
            str_consts: self.str_consts.clone(),
            tables: self.tables.clone(),
            two_channel: self.two_channel,
        }
    }
}

/// Parçayı yüklemeden önce doğrular: kod RetNil ile biter, atlamalar kod içindedir,
/// Arg gerektiren komutların ardından Arg gelir, koşullu atlamaların ardından Jmp gelir.
fn validate(c: &Chunk, two_channel: impl Fn(u16) -> bool) {
    let n = c.code.len();
    assert!(n > 0 && matches!(c.code[n - 1], Op::RetNil), "iç hata: '{}' parçası düzgün bitmiyor", c.name);
    assert!(c.nregs <= 255, "iç hata: yazmaç sınırı");
    for (i, op) in c.code.iter().enumerate() {
        let target = |off: isize| {
            let t = i as isize + 1 + off;
            assert!(t >= 0 && (t as usize) < n, "iç hata: '{}' içinde {i}. komutun atlama hedefi geçersiz", c.name);
        };
        match op {
            Op::Jmp { lo, hi } => target(Op::jmp_off(*lo, *hi)),
            Op::ForPrep { off, .. }
            | Op::ForLoop { off, .. }
            | Op::ForPrepIncl { off, .. }
            | Op::ForLoopIncl { off, .. }
            | Op::IterArr { off, .. }
            | Op::IterMap { off, .. }
            | Op::IterStr { off, .. } => target(*off as isize),
            Op::Num { .. } | Op::EqDeep { .. } | Op::ToStr { .. } | Op::NewMap { .. } | Op::Native { .. } => {
                assert!(matches!(c.code.get(i + 1), Some(Op::Arg { .. })), "iç hata: Arg eksik");
            }
            Op::Fmt { n, .. } => {
                for j in 1..=*n as usize {
                    assert!(matches!(c.code.get(i + j), Some(Op::Arg { .. })), "iç hata: Fmt Arg eksik");
                }
            }
            Op::JEqI { .. }
            | Op::JLtI { .. }
            | Op::JLeI { .. }
            | Op::JEqIK { .. }
            | Op::JLtIK { .. }
            | Op::JLeIK { .. }
            | Op::JGtIK { .. }
            | Op::JGeIK { .. }
            | Op::JEqF { .. }
            | Op::JLtF { .. }
            | Op::JLeF { .. }
            | Op::JLtS { .. }
            | Op::JLeS { .. }
            | Op::Test { .. }
            | Op::TestOut => {
                assert!(matches!(c.code.get(i + 1), Some(Op::Jmp { .. })), "iç hata: koşullu atlamadan sonra Jmp yok");
            }
            Op::LoadK { k, .. } => assert!((*k as usize) < c.consts.len(), "iç hata: sabit sırası"),
            // İki kanallı dönüşün değişmezi (RetOk Jmp'yi atlar, RetErr Jmp'ye döner).
            Op::Call { f, .. } if two_channel(*f) => {
                assert!(matches!(c.code.get(i + 1), Some(Op::Jmp { .. })), "iç hata: '{}' hatalı çağrıdan sonra Jmp yok", c.name);
            }
            Op::NativeTry { .. } => {
                assert!(matches!(c.code.get(i + 1), Some(Op::Arg { .. })), "iç hata: Arg eksik");
                assert!(matches!(c.code.get(i + 2), Some(Op::Jmp { .. })), "iç hata: '{}' hatalı yerleşikten sonra Jmp yok", c.name);
            }
            Op::RetOk { .. } | Op::RetErr { .. } => assert!(c.two_channel, "iç hata: '{}' iki kanallı değil", c.name),
            _ => {}
        }
    }
}

#[inline]
fn so_char(s: &str, byte: usize) -> Option<char> {
    s[byte..].chars().next()
}

/// Hızlı tam sayı yazımı (biçimlendirici altyapısı olmadan).
#[inline]
pub fn push_int(out: &mut String, x: i64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    let neg = x < 0;
    let mut n = x.unsigned_abs();
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if neg {
        out.push('-');
    }
    // SAFETY: yalnız ASCII rakamlar yazıldı.
    out.push_str(unsafe { std::str::from_utf8_unchecked(&buf[i..]) });
}

/// İki en kısa yazımın tam ortasındaki değerin çift basamaklı yazımı; yalnız geri okununca aynı sayı çıkıyorsa
/// (2'nin kuvvetinin altındaki komşusu iki kat yakındır, `2^-24` gibi).
fn even_tie(f: f64, start: usize, even: String, out: &mut String) {
    if even.parse() == Ok(f) {
        out.truncate(start);
        out.push_str(&even);
    }
}

/// Ondalık sayı yazımı: tam değerliler "3.0", diğerleri en kısa doğru gösterim.
pub fn fmt_float(f: f64, out: &mut String) {
    if f.is_nan() {
        out.push_str("SayıDeğil");
    } else if f.is_infinite() {
        out.push_str(if f > 0.0 { "sonsuz" } else { "-sonsuz" });
    } else {
        // Python repr kuralı: en kısa geri dönüşlü basamaklar; ondalık üs -4..16 aralığında
        // düz yazım (tam değerse ".0" eklenir), dışında "1.5e+16", "5e-324", "1e-05".
        // Düz/bilimsel kararı değerden: en kısa gösterim sınırı aşamaz (aşsaydı geri
        // dönüşte başka sayı olurdu), bu yüzden üs aralığı ile değer aralığı denktir.
        let a = f.abs();
        let start = out.len();
        if a == 0.0 || (1e-4..1e16).contains(&a) {
            let _ = write!(out, "{f}");
            match out[start..].find('.') {
                None => out.push_str(".0"),
                Some(dot) => {
                    let q = (out.len() - start - dot - 1) as i32;
                    if is_tie(f, q) {
                        even_tie(f, start, format!("{f:.prec$}", prec = q as usize), out);
                    }
                }
            }
        } else {
            let _ = write!(out, "{f:e}");
            let epos = start + out[start..].find('e').unwrap_or(out.len() - start);
            let exp: i32 = out.get(epos + 1..).and_then(|e| e.parse().ok()).unwrap_or(0);
            let k = out[start..epos].find('.').map_or(0, |d| (epos - start - d - 1) as i32);
            if is_tie(f, k - exp) {
                even_tie(f, start, format!("{f:.prec$e}", prec = k as usize), out);
            }
            let epos = start + out[start..].find('e').unwrap_or(out.len() - start);
            let exp: i32 = out.get(epos + 1..).and_then(|e| e.parse().ok()).unwrap_or(0);
            out.truncate(epos);
            let _ = write!(out, "e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.unsigned_abs());
        }
    }
}

/// En kısa gösterimin son basamağı 10^-q basamağındaysa, sayı tam olarak iki aday
/// arasında mı (kesin açılımı q+1 kesir basamaklı, sonu 5)? Rust en kısa gösterimde
/// eşitliği yukarı, Python çifte yuvarlar; o durumda kesin (çifte yuvarlayan) biçim kullanılır.
pub(crate) fn is_tie(f: f64, q: i32) -> bool {
    let bits = f.to_bits();
    let (eb, frac) = ((bits >> 52) & 0x7ff, bits & ((1u64 << 52) - 1));
    let (m, e) = if eb == 0 { (frac, -1074i32) } else { (frac | (1u64 << 52), eb as i32 - 1075) };
    m != 0 && -(e + m.trailing_zeros() as i32) == q + 1
}

/// Dolaşılan haritaya ekleme hatası (sıcak döngüyü küçük tutmak için ayrı).
#[cold]
#[inline(never)]
fn map_changed_msg() -> &'static str {
    "harita dolaşılırken yeni anahtar eklendi ya da harita temizlendi; eklenecekleri ayrı bir haritada toplayıp döngüden sonra ekleyin"
}
