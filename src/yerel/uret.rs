//! Ara koddan x86-64: yazmaç ataması `yazmac.rs`te; burada komut seçimi ve küçük başlangıç/çıktı kodu.
//!
//! Çağrı kuralı: argümanlar çağıranın çerçevesinin altında (`[rsp + 8i]`, çağrılanda `[rbp + 16 + 8i]`), sonuç rax, hata kanalı
//! rdx (0/1). Çağrılan rbx, r9, r10, r12–r14 ve xmm8–xmm13'ü korur; xmm0 ve xmm1 geçicidir, r15 çağrı derinliğidir. Kırmızı bölge kullanılmaz, rbp zinciri hep kurulur.

use super::ara::{Bin, Bit, FBin, FCc, Func, Op, Piece, Prog, V};
use super::arm_uret;
use super::cekirdek;
use super::deger::{ARGS, FIX, HEAP_WORDS, IN_TASK, LIVE, SEED, SELF, START, TEXT, TID};
use super::dongu;
use super::elf::{self, Layout, Sym};
use super::kod::{Code, Label};
use super::ondalik;
use super::pe::{self, Imports};
use super::sistem::Target;
use super::windows::{self, Win};
use super::x86::{Alu, Asm, Base, Cc, O, R, Sse};
use super::yazmac::{self, Alloc};
use super::yerine::{self, SITE};
use super::yontem;
use crate::matematik::Table;
use std::ops::DerefMut;

/// Sanal makineyle aynı çağrı derinliği sınırı.
pub const MAX_FRAMES: i32 = 200_000;
/// Yardımcıların ek payı: sınırda çağrılan yardımcı (yer ayırma gibi) kendi iletisini vermesin, bir sonraki çağrı versin.
const HELPER_FRAMES: i32 = 1000;
/// Sabit fonksiyon bloğunun boyu (`Gen::build_descs`).
pub const DESC: u32 = 40;
pub const TOO_DEEP: &str = "yığın taşması: çok derin özyineleme (sonlanmayan bir özyineleme olabilir)";
pub const BUF_SIZE: i32 = 1 << 16;
// Sıfır dolu verinin düzeni.
pub const BUF: u32 = 0;
pub const POS: u32 = BUF_SIZE as u32;
/// Çıktı terminalse 1: her yazımda boşaltılır.
pub const TTY: u32 = POS + 8;
pub const DIGITS_END: u32 = TTY + 8 + 32;
/// Panik iletisi yazılırken 1: dolan tampon hata çıktısına boşalır.
pub const FAILED: u32 = DIGITS_END;
pub const HEAP: u32 = FAILED + 8;
/// Her küresel: "değer aldı" işareti (8), sonra değerin sözcükleri.
const GLOBALS: u32 = HEAP + 8 * HEAP_WORDS;
/// mmap: PRIVATE | ANONYMOUS | NORESERVE; görev yığınında ayrıca STACK (büyük sayfa kullanılmaz: dokunulan ilk sayfa 2 MB sıfırlatmasın).
pub const MAP: u32 = 0x4022;
pub const MAP_STACK: u32 = 0x2_0000;
/// clone: VM | FS | FILES | SIGHAND | THREAD | SYSVSEM | SETTLS | PARENT_SETTID | CHILD_CLEARTID.
pub const THREAD: i64 = 0x3d_0f00;
/// clone: VM | VFORK | PIDFD, bitince SIGCHLD.
pub const CHILD_PROCESS: i64 = 0x5100 | 17;

pub struct Rt {
    pub write: Label,
    pub int: Label,
    pub flush: Label,
    pub exit: Label,
    /// Panik sonu: çağrı yığınını yazar, 101 ile çıkar.
    pub trace: Label,
    pub die: Label,
    /// Yeri belli olmayan ölümcül durumlar: bellek yetmedi, çok derin iç içe değer.
    pub nomem: Label,
    pub deep: Label,
    /// Dönüş adresi → yığın satırı tablosu.
    pub table: Label,
    pub fmod: Label,
    pub powers: Label,
    /// Matematik çizelgeleri, `Table::ALL` sırasıyla.
    pub tables: Vec<Label>,
    pub chars: Label,
    /// Görevde panik sonu ve kısa yığın satırları (`table` ile aynı sırada).
    pub trace_task: Label,
    /// Windows'ta yeni iş parçacığının başladığı yer.
    pub thread: Label,
    pub short: Label,
    /// Kodun başı: çizelgelerdeki yerler ona göredir, program her açılışta başka adrese yüklenir.
    pub base: Label,
    /// Sabit fonksiyon bloklarının kurulacağı çizelge.
    pub descs: Label,
}

/// Fonksiyon sonuna konan soğuk panik kodu.
pub struct Cold {
    pub at: Label,
    pub text: Vec<Piece>,
    pub line: u32,
    /// Yerinde yapılmış işlemin geri alınması (`d = a ± b`): iletide işlenenin eski değeri yazılır.
    pub undo: Option<(Bin, u32, V, V)>,
}

pub struct Gen<'a, A = Asm> {
    pub p: &'a Prog,
    pub a: A,
    pub rt: Rt,
    pub funcs: Vec<Label>,
    pub strs: Vec<Label>,
    pub tables: Vec<Label>,
    /// Sabit fonksiyon bloklarının sıfır dolu verideki başı; içlerindeki adresler başlangıçta yazılır, görevlerin hepsi aynı blokları görür.
    pub descs: u32,
    /// Sabit metinler: program + üretilen iletiler.
    pub texts: Vec<String>,
    /// (dönüş adresi etiketi, yığın satırı metni, görevdeki kısa satır).
    pub calls: Vec<(Label, u32, Option<u32>)>,
    pub cold: Vec<Cold>,
    /// Sabit ondalıklar (bitleriyle).
    pub nums: Vec<(u64, Label)>,
    pub al: Alloc,
    pub params: u32,
    pub regs: u32,
    pub frame: i32,
    /// Küresellerin işaret konumu.
    pub globals: Vec<u32>,
    /// Yığına ayrılan ve sıfır dolu verinin tuttuğu bayt.
    pub stack: i64,
    pub bss: i64,
    /// Çağrı derinliği sınırı ve yardımcıların ek payı.
    pub max_frames: i32,
    pub helper_frames: i32,
    /// Windows programının içe aktardıkları.
    pub imports: Option<Imports>,
}

pub fn emit(p: &mut Prog, target: Target) -> Vec<u8> {
    let (inlined, mut folded) = (yerine::expand(p), 0);
    let mut fast = [0; 3];
    for f in &mut p.funcs {
        folded += yerine::fold(f);
        fast.iter_mut().zip(dongu::speed_up(f)).for_each(|(x, n)| *x += n);
        if std::env::var("ENTOBI_ARA").is_ok_and(|x| x == f.name) {
            f.code.iter().for_each(|o| eprintln!("{o:?}"));
        }
    }
    if std::env::var_os("ENTOBI_ISTATISTIK").is_some() {
        eprintln!("yerine açılan çağrı: {inlined} (yuvaya çevrilen {folded})");
        eprintln!("hızlı döngü: {} (kalan {})", fast[0], fast[1]);
        eprintln!("silinen yineleme: {}", fast[2]);
    }
    let regs = if p.win.is_some() && p.tasks.is_some() { &yazmac::X86_BASE } else { target.regs() };
    let allocs: Vec<Alloc> = p.funcs.iter_mut().map(|f| yazmac::alloc(f, regs)).collect();
    let p = &*p;
    if target == Target::Arm {
        return arm_uret::emit(p, &allocs);
    }
    let at = |to: Layout, code: usize| emit_at::<Asm>(p, &allocs, to, code).expect("iç hata: x86-64 atlaması yetişmedi");
    if p.console.is_none() {
        return at(Layout::default(), 0).0;
    }
    // Çekirdeğin başlığında ve 32 bitlik girişinde adresler durur: kodun boyu ilk geçişte öğrenilir (adresler boyu değiştirmez).
    let (_, code) = at(cekirdek::layout(0), 0);
    let (out, again) = at(cekirdek::layout(code), code);
    assert_eq!(code, again, "iç hata: çekirdeğin kod boyu değişti");
    out
}

/// Dosyanın baytları ve kodun boyu; `code`: çekirdeğin önceki geçişte ölçülen boyu.
pub fn emit_at<'a, A: DerefMut<Target = Code> + Default>(p: &'a Prog, allocs: &[Alloc], at: Layout, code: usize) -> Option<(Vec<u8>, usize)>
where
    Gen<'a, A>: Machine,
{
    let mut a = A::default();
    a.at = at;
    let rt = Rt {
        write: a.label(),
        int: a.label(),
        flush: a.label(),
        exit: a.label(),
        trace: a.label(),
        die: a.label(),
        nomem: a.label(),
        deep: a.label(),
        table: a.label(),
        fmod: a.label(),
        powers: a.label(),
        tables: Table::ALL.iter().map(|_| a.label()).collect(),
        chars: a.label(),
        trace_task: a.label(),
        thread: a.label(),
        short: a.label(),
        base: a.here(),
        descs: a.label(),
    };
    let funcs = p.funcs.iter().map(|_| a.label()).collect();
    let tables = p.tables.iter().map(|_| a.label()).collect();
    let mut g = Gen {
        p,
        a,
        rt,
        funcs,
        strs: vec![],
        tables,
        descs: 0,
        texts: vec![],
        calls: vec![],
        cold: vec![],
        nums: vec![],
        al: Alloc::default(),
        params: 0,
        regs: 0,
        frame: 0,
        globals: vec![],
        stack: 0,
        bss: 0,
        max_frames: MAX_FRAMES,
        helper_frames: HELPER_FRAMES,
        imports: p.win.map(|_| windows::imports(p)),
    };
    let mut bss = GLOBALS;
    for (_, words) in &p.globals {
        g.globals.push(bss);
        bss += 8 + 8 * words;
    }
    g.bss = (bss as i64 + 4095) & !4095;
    g.descs = bss;
    bss += DESC * p.descs.len() as u32;
    for s in &p.strs {
        g.text(s.clone());
    }
    let mut syms = Vec::new();
    // Yığın: en büyük çerçeve × derinlik sınırı kadar adres ayrılır; yalnız dokunulan sayfa bellek harcar.
    // Windows yordamları özyinelemez, hepsi dipte bir kez yer tutar; ardında sistem kütüphanesinin kendi kodu koşar.
    let (mut biggest, mut spare) = (0, if p.win.is_some() { 1 << 18 } else { 1 << 16 });
    for (f, a) in p.funcs.iter().zip(allocs) {
        let n = frame_size(f, a) as i64 + 16;
        if windows::is_shim(f) { spare += n } else { biggest = biggest.max(n) }
    }
    g.stack = (biggest * ((MAX_FRAMES + HELPER_FRAMES) as i64 + 1) + spare + 4095) & !4095;
    if p.console.is_some() {
        // Yığın gerçek bellektir: derinlik sınırı boyundan çıkar.
        g.stack = cekirdek::STACK.max(biggest * 64 + (2 << 16)) & !4095;
        let frames = ((g.stack - (1 << 16)) / biggest) as i32;
        g.helper_frames = (frames / 8).min(HELPER_FRAMES);
        g.max_frames = (frames - g.helper_frames - 1).min(MAX_FRAMES);
    }
    g.begin(bss, code);
    syms.push(Sym { name: "_başla".into(), at: 0, size: g.a.buf.len() });
    for (i, f) in p.funcs.iter().enumerate() {
        g.a.pad(16, Gen::<A>::FILL);
        let at = g.a.buf.len();
        g.al = allocs[i].clone();
        g.func(f, g.funcs[i]);
        let file = p.sources[f.source as usize].name.rsplit('/').next().unwrap_or("?").trim_end_matches(".ent").to_string();
        let name = if f.rt { f.name.clone() } else { format!("{file}.{}", f.name) };
        syms.push(Sym { name, at, size: g.a.buf.len() - at });
    }
    g.data();
    let size = g.a.buf.len();
    g.a.at = match &g.imports {
        Some(im) => pe::layout(size, im),
        None if p.console.is_some() => at,
        None => at.sized(size),
    };
    let at = g.a.at;
    if !g.finish() {
        return None;
    }
    if let Some(im) = &g.imports {
        return Some((pe::write(&g.a.buf, im, bss as u64, at, g.stack as u64), g.a.buf.len()));
    }
    let size = if p.console.is_some() { cekirdek::data_size(bss, g.stack) } else { bss as u64 };
    Some((elf::write(&g.a.buf, size, &syms, at), g.a.buf.len()))
}

/// İşlemciye özgü üretici.
pub trait Machine {
    /// Fonksiyonlar arasındaki dolgu; koşulursa kesme olur.
    const FILL: u8;
    /// Başlangıç kodu ve çalışma anı yordamları.
    fn begin(&mut self, bss: u32, code: usize);
    fn func(&mut self, f: &Func, entry: Label);
    /// Etiketlerin yerleri yazılır. Yanlış: kısa atlama yetmedi, yerleşim `far` ile yinelenmeli.
    fn finish(&mut self) -> bool;
}

impl Machine for Gen<'_> {
    const FILL: u8 = 0xcc;

    fn begin(&mut self, bss: u32, code: usize) {
        self.a.base = match (self.p.tasks, self.p.win) {
            (None, _) => Base::Fixed,
            (_, None) => Base::Fs(HEAP + 8 * SELF),
            _ => Base::R14,
        };
        if self.p.console.is_some() {
            self.kernel_start(bss, code);
        } else if let Some(w) = self.p.win {
            self.win_start(w);
        } else {
            self.start(self.stack);
        }
        self.runtime();
    }

    fn func(&mut self, f: &Func, entry: Label) {
        self.func(f, entry);
    }

    fn finish(&mut self) -> bool {
        self.a.finish();
        true
    }
}

fn max_args(f: &Func) -> usize {
    f.code
        .iter()
        .map(|o| if let Op::Call { args, .. } | Op::CallPtr { args, .. } | Op::Rt { args, .. } = o { args.len() } else { 0 })
        .max()
        .unwrap_or(0)
}

pub fn frame_size(f: &Func, a: &Alloc) -> i32 {
    let n = a.slots as usize + a.saved.len() + max_args(f);
    (n.next_multiple_of(2) * 8) as i32
}

/// İşlemciden bağımsız parçalar.
impl<A: DerefMut<Target = Code>> Gen<'_, A> {
    pub fn text(&mut self, s: String) -> u32 {
        if let Some(i) = self.texts.iter().position(|t| *t == s) {
            return i as u32;
        }
        self.texts.push(s);
        self.strs.push(self.a.label());
        self.texts.len() as u32 - 1
    }

    pub fn lit(&mut self, s: impl Into<String>) -> Piece {
        Piece::Lit(self.text(s.into()))
    }

    /// Sabit metinler (boy + baytlar) ve dönüş adresi tablosu.
    pub fn data(&mut self) {
        for (s, l) in self.texts.iter().zip(&self.strs) {
            self.a.pad(8, 0);
            // Tutan sayısı 0: sabit metin hiç bırakılmaz; harf sayısı hazırdır (`metin.rs`).
            self.a.b(&(s.chars().count() as u64 + 1).to_le_bytes());
            self.a.bind(*l);
            self.a.b(&(s.len() as u64).to_le_bytes());
            self.a.b(s.as_bytes());
            self.a.b(&[0; 8]);
        }
        self.a.pad(8, 0);
        for (t, l) in self.p.tables.iter().zip(&self.tables) {
            self.a.pad(8, 0);
            self.a.bind(*l);
            self.a.b(t);
        }
        self.a.pad(8, 0);
        // Kodun başına uzaklık (`Rt::base`); 0 "yok" demektir, orada başlangıç kodu durur.
        let rel = |a: &Code, l: Label| (a.addr(l) as u32).to_le_bytes();
        self.a.bind(self.rt.descs);
        for d in &self.p.descs {
            for w in [Some(self.funcs[d.func]), d.drop.map(|f| self.funcs[f]), Some(self.strs[d.name as usize])] {
                let w = w.map_or([0; 4], |l| rel(&self.a, l));
                self.a.b(&w);
            }
        }
        self.a.pad(8, 0);
        let calls = std::mem::take(&mut self.calls);
        self.a.bind(self.rt.table);
        for (ret, text, _) in &calls {
            let (r, t) = (rel(&self.a, *ret), rel(&self.a, self.strs[*text as usize]));
            self.a.b(&r);
            self.a.b(&t);
        }
        self.a.b(&[0; 8]);
        self.a.bind(self.rt.short);
        if self.p.tasks.is_some() {
            for (.., short) in &calls {
                let t = short.map_or(0, |k| self.a.addr(self.strs[k as usize]) as u64);
                self.a.b(&t.to_le_bytes());
            }
        }
        for (v, l) in std::mem::take(&mut self.nums) {
            self.a.bind(l);
            self.a.b(&v.to_le_bytes());
        }
        let uses = |g: &Self, is: fn(&Op) -> bool| g.p.funcs.iter().any(|f| f.code.iter().any(is));
        self.a.bind(self.rt.powers);
        if uses(self, |o| matches!(o, Op::Powers(_))) {
            ondalik::powers().into_iter().for_each(|w| self.a.b(&w.to_le_bytes()));
        }
        for t in Table::ALL {
            self.a.bind(self.rt.tables[t as usize]);
            if self.p.funcs.iter().any(|f| f.code.iter().any(|o| matches!(o, Op::Table(_, u) if *u == t))) {
                t.words().iter().for_each(|w| self.a.b(&w.to_le_bytes()));
            }
        }
        let table = if uses(self, |o| matches!(o, Op::Chars(_))) { yontem::chars() } else { vec![0] };
        // Tutamaç sayacın ardını gösterir.
        self.a.b(&table[0].to_le_bytes());
        self.a.bind(self.rt.chars);
        table[1..].iter().for_each(|w| self.a.b(&w.to_le_bytes()));
    }

    pub fn index(&self, r: u32) -> usize {
        if r >= FIX { (self.regs + r - FIX) as usize } else { r as usize }
    }

    pub fn stack_entry(&mut self, ret: Label, f: &Func, line: u32) {
        let k = self.text(self.stack_line(f, line));
        let short = (self.p.tasks.is_some() && f.name != "<görev>").then(|| self.text(self.short_line(f, line)));
        self.calls.push((ret, k, short));
    }

    /// Çağrı yığınının satırları: yerine açılmışsa önce açılan fonksiyonunki, sonra onu çağıranlarınki.
    pub fn stack_line(&self, f: &Func, line: u32) -> String {
        let row = |name: &str, source: u32, line: u32| match line {
            0 => String::new(),
            _ => format!("  {name}  ({}:{line})\n", self.p.sources[source as usize].name),
        };
        if line & SITE != 0 {
            let s = &f.sites[(line & !SITE) as usize];
            return row(&s.name, s.source, s.line) + &self.stack_line(f, s.outer);
        }
        row(if f.is_main { "ana program" } else { &f.name }, f.source, line)
    }

    /// Aynısı, görevin tek satırlık izinde.
    pub fn short_line(&self, f: &Func, line: u32) -> String {
        let row = |name: &str, line: u32| if line == 0 { String::new() } else { format!(" ← {name}, satır {line}") };
        if line & SITE != 0 {
            let s = &f.sites[(line & !SITE) as usize];
            return row(&s.name, s.line) + &self.short_line(f, s.outer);
        }
        row(&f.name, line)
    }

    /// Panik iletisinin kaynak satırını ve çağrı yığınının başını gösteren sonu.
    pub fn panic_tail(&self, c: &Cold, f: &Func) -> String {
        let inner = (c.line & SITE != 0).then(|| &f.sites[(c.line & !SITE) as usize]);
        let (source, line) = inner.map_or((f.source, c.line), |s| (s.source, s.line));
        let src = &self.p.sources[source as usize];
        let pad = " ".repeat(line.to_string().len());
        let mut tail = match line {
            0 => "\n".to_string(),
            _ => format!("\n{pad}--> {}:{line}\n{pad} |\n{line} | {}\n{pad} |\n", src.name, src.line_text(line as usize)),
        };
        if !f.is_main || inner.is_some() {
            tail += "çağrı yığını (en son çağrı en üstte):\n";
            tail += &self.stack_line(f, c.line);
        }
        tail
    }

    /// Çarpma taşmasında öneri de yazılır.
    pub fn overflow_text(&mut self, what: &str, a: V, b: V) -> Vec<Piece> {
        let tip = if what == "çarpma" { "; önce bölün (EKOK: a / ebob * b)" } else { "" };
        vec![
            self.lit(format!("tam sayı taşması ({what}): ")),
            Piece::Int(a),
            self.lit(" ve "),
            Piece::Int(b),
            self.lit(format!("; 'tam' 64 bittir (en çok 9223372036854775807), ara sonuç da sığmalı{tip}")),
        ]
    }
}

impl Gen<'_> {
    // ---- başlangıç ve çıktı ----

    fn syscall(&mut self, n: i64) {
        self.a.imm(R::Ax, n);
        self.a.syscall();
    }

    /// mmap(0, rsi, okunur|yazılır, bayraklar, -1, 0)
    fn mmap(&mut self, flags: u32) {
        self.a.push(R::R9);
        self.a.push(R::R10);
        self.a.imm(R::Di, 0);
        self.a.imm(R::Dx, 3);
        self.a.b(&[0x41, 0xba]); // mov r10d, bayraklar
        self.a.b(&flags.to_le_bytes());
        self.a.b(&[0x49, 0xc7, 0xc0, 0xff, 0xff, 0xff, 0xff]); // mov r8, -1
        self.a.b(&[0x45, 0x31, 0xc9]); // xor r9d, r9d
        self.syscall(9);
        self.a.pop(R::R10);
        self.a.pop(R::R9);
    }

    fn start(&mut self, stack: i64) {
        self.a.b(&[0x31, 0xed]); // xor ebp, ebp: rbp zincirinin sonu
        if let Base::Fs(own) = self.a.base {
            // arch_prctl(ARCH_SET_FS, durumun başı)
            self.a.lea_main(R::Si, 0);
            self.a.imm(R::Di, 0x1002);
            self.syscall(158);
            self.a.store_bss(own, R::Si);
        }
        self.a.store_bss(HEAP + 8 * ARGS, R::Sp);
        // ioctl(1, TCGETS, BUF): başarılıysa çıktı terminal.
        self.a.imm(R::Di, 1);
        self.a.imm(R::Si, 0x5401);
        self.a.lea_bss(R::Dx, BUF);
        self.syscall(16);
        let (not_tty, ok) = (self.a.label(), self.a.label());
        self.a.test(R::Ax);
        self.a.jcc(Cc::Ne, not_tty);
        self.a.store_bss_i(TTY, 1);
        self.a.bind(not_tty);
        self.a.imm(R::Si, stack);
        self.mmap(MAP);
        self.a.test(R::Ax);
        self.a.jcc(Cc::Ns, ok);
        self.a.imm(R::Di, 101);
        self.syscall(231);
        self.a.bind(ok);
        self.a.imm(R::Cx, stack);
        self.a.b(&[0x48, 0x8d, 0x24, 0x08]); // lea rsp, [rax+rcx]
        if self.p.clock {
            // clock_gettime(CLOCK_MONOTONIC, başlangıç)
            self.a.imm(R::Di, 1);
            self.a.lea_bss(R::Si, HEAP + 8 * START);
            self.syscall(228);
        }
        if self.p.seed {
            // getrandom(tohum, 24, 0): özetin iki sözcüğü ve `RNG`
            self.a.lea_bss(R::Di, HEAP + 8 * SEED);
            self.a.imm(R::Si, 24);
            self.a.imm(R::Dx, 0);
            self.syscall(318);
        }
        self.mains();
    }

    /// Ana programlar, sonra çıkış.
    pub fn mains(&mut self) {
        self.build_descs();
        for m in &self.p.mains {
            self.a.b(&[0x41, 0xbf, 1, 0, 0, 0]); // mov r15d, 1
            self.a.call(self.funcs[*m]);
        }
        self.a.imm(R::Bx, 0);
        if super::check_mode() {
            self.a.cmp_bss_0(HEAP + 8 * LIVE);
            self.a.jcc(Cc::E, self.rt.exit);
            self.a.imm(R::Bx, 99);
        }
        // Çıkış kodu rbx: tamponu boşalt, bit.
        self.a.bind(self.rt.exit);
        self.a.imm(R::Di, 1);
        self.a.call(self.rt.flush);
        self.a.mov(R::Di, R::Bx);
        self.leave();
    }

    /// Sabit fonksiyon blokları: `[sayaç 0][kod][tanım]`, hemen ardından tanım `[bırakma yordamı][ad]` (`fonksiyon.rs`).
    fn build_descs(&mut self) {
        if self.p.descs.is_empty() {
            return;
        }
        self.a.lea(R::Si, self.rt.descs);
        self.a.lea_main(R::Di, self.descs);
        self.a.lea(R::Dx, self.rt.base);
        self.a.imm(R::Cx, self.p.descs.len() as i64);
        let (next, none) = (self.a.here(), self.a.label());
        self.a.get32(R::Ax, O::M(R::Si, 0));
        self.a.alu(Alu::Add, R::Ax, O::R(R::Dx));
        self.a.store(R::Di, 8, R::Ax);
        self.a.lea_m(R::Ax, R::Di, 24);
        self.a.store(R::Di, 16, R::Ax);
        self.a.get32(R::Ax, O::M(R::Si, 4));
        self.a.test(R::Ax);
        self.a.jcc(Cc::E, none);
        self.a.alu(Alu::Add, R::Ax, O::R(R::Dx));
        self.a.bind(none);
        self.a.store(R::Di, 24, R::Ax);
        self.a.get32(R::Ax, O::M(R::Si, 8));
        self.a.alu(Alu::Add, R::Ax, O::R(R::Dx));
        self.a.store(R::Di, 32, R::Ax);
        self.a.alu_i(Alu::Add, O::R(R::Si), 12);
        self.a.alu_i(Alu::Add, O::R(R::Di), DESC as i32);
        self.a.alu_i(Alu::Sub, O::R(R::Cx), 1);
        self.a.jcc(Cc::Ne, next);
    }

    /// Program biter; çıkış kodu rdi.
    fn leave(&mut self) {
        if self.p.console.is_some() {
            return self.kernel_stop();
        }
        if let Some(w) = self.p.win {
            self.a.mov(R::Bx, R::Di);
            self.a.call(self.funcs[w.pause]);
            self.a.mov(R::Cx, R::Bx);
            self.a.b(&[0x48, 0x83, 0xe4, 0xf0, 0x48, 0x83, 0xec, 0x20]); // and rsp, -16 ; sub rsp, 32
            return self.import(pe::Func::ExitProcess);
        }
        self.syscall(231); // exit_group: süren görevler de biter
    }

    fn runtime(&mut self) {
        // flush(rdi = dosya): tamponu yazar. Yazılamayan çıktı atılır (kapalı boru).
        self.a.bind(self.rt.flush);
        if let Some((out, _)) = self.p.tasks {
            let main = self.a.label();
            self.in_task();
            self.a.jcc(Cc::E, main);
            // Görevin çıktısı bellekte birikir: _görev.çıktı(tampon, boy, panik iletisi mi).
            self.a.load_bss(R::Ax, FAILED);
            self.a.push(R::Ax);
            self.a.load_bss(R::Ax, POS);
            self.a.push(R::Ax);
            self.a.lea_bss(R::Ax, BUF);
            self.a.push(R::Ax);
            self.a.call(self.funcs[out]);
            self.a.alu_i(Alu::Add, O::R(R::Sp), 24);
            self.a.store_bss_i(POS, 0);
            self.a.ret();
            self.a.bind(main);
        }
        if self.p.console.is_some() {
            self.kernel_flush();
        } else if let Some(w) = self.p.win {
            self.win_out(w);
            if self.p.tasks.is_some() {
                self.win_thread();
            }
        } else {
            self.write_out();
        }
        self.numbers();
    }

    fn write_out(&mut self) {
        self.a.lea_bss(R::Si, BUF);
        self.a.load_bss(R::Dx, POS);
        let (again, done) = (self.a.here(), self.a.label());
        self.a.test(R::Dx);
        self.a.jcc(Cc::E, done);
        self.syscall(1);
        self.a.test(R::Ax);
        self.a.jcc(Cc::Le, done);
        self.a.b(&[0x48, 0x01, 0xc6, 0x48, 0x29, 0xc2]); // add rsi, rax ; sub rdx, rax
        self.a.jmp(again);
        self.a.bind(done);
        self.a.store_bss_i(POS, 0);
        self.a.ret();
    }

    fn import(&mut self, f: pe::Func) {
        let slot = self.imports.as_ref().expect("iç hata: Windows programı değil").slot(f);
        self.a.call_import(slot);
    }

    /// Yığın Windows'undur, boyu başlıktadır (B39).
    fn win_start(&mut self, w: Win) {
        self.a.b(&[0x31, 0xed, 0x48, 0x83, 0xe4, 0xf0, 0x48, 0x83, 0xec, 0x20]); // xor ebp, ebp ; and rsp, -16 ; sub rsp, 32
        self.a.b(&[0x41, 0xbf, 1, 0, 0, 0]); // mov r15d, 1
        if self.a.base == Base::R14 {
            self.a.lea_main(R::R14, 0);
        }
        self.a.store_i(R::Sp, 0, 1);
        self.a.call(self.funcs[w.console]);
        self.a.store_bss(TTY, R::Ax);
        if let Some(f) = w.clock {
            self.a.store_i(R::Sp, 0, 1);
            self.a.lea_bss(R::Ax, HEAP + 8 * START);
            self.a.store(R::Sp, 8, R::Ax);
            self.a.call(self.funcs[f]);
        }
        if let Some(f) = w.random {
            self.a.lea_bss(R::Ax, HEAP + 8 * SEED);
            self.a.store(R::Sp, 0, R::Ax);
            self.a.store_i(R::Sp, 8, 24);
            self.a.call(self.funcs[f]);
        }
        self.mains();
    }

    /// Yeni iş parçacığının ilk komutları: rcx durumunun başıdır, koşacağı yordam `SELF` sözcüğündedir. Yığını Windows ayırır; boyu ana
    /// akışınkidir (dosyanın başlığından).
    fn win_thread(&mut self) {
        self.a.bind(self.rt.thread);
        self.a.mov(R::R14, R::Cx);
        self.a.b(&[0x31, 0xed, 0x45, 0x31, 0xff]); // xor ebp, ebp ; xor r15d, r15d
        self.a.b(&[0x48, 0x83, 0xe4, 0xf0]); // and rsp, -16
        self.a.load_bss(R::Ax, HEAP + 8 * SELF);
        self.a.b(&[0xff, 0xd0]); // call rax
        self.win_thread_end();
    }

    fn win_thread_end(&mut self) {
        self.a.b(&[0x48, 0x83, 0xe4, 0xf0, 0x48, 0x83, 0xec, 0x20, 0x31, 0xc9]); // and rsp, -16 ; sub rsp, 32 ; xor ecx, ecx
        self.import(pe::Func::ExitThread);
    }

    /// Görevin iş parçacığı: tutamaç ya da eksi hata kodu.
    fn win_spawn(&mut self, d: u32, to: usize, at: V) {
        self.get(R::Ax, at);
        self.a.lea(R::Cx, self.funcs[to]);
        self.a.store(R::Ax, 8 * SELF as i32, R::Cx);
        [R::R9, R::R10, R::Bx].into_iter().for_each(|r| self.a.push(r));
        self.a.mov(R::Bx, R::Sp);
        self.a.b(&[0x48, 0x83, 0xe4, 0xf0, 0x48, 0x83, 0xec, 0x30]); // and rsp, -16 ; sub rsp, 48
        self.a.lea_m(R::R9, R::Ax, -(HEAP as i32));
        self.a.lea(R::R8, self.rt.thread);
        self.a.imm(R::Cx, 0);
        self.a.imm(R::Dx, 0);
        self.a.store_i(R::Sp, 32, 0);
        self.a.store_i(R::Sp, 40, 0);
        self.import(pe::Func::CreateThread);
        let ok = self.a.label();
        self.a.test(R::Ax);
        self.a.jcc(Cc::Ne, ok);
        self.import(pe::Func::GetLastError);
        self.a.b(&[0x48, 0xf7, 0xd8]); // neg rax
        self.a.bind(ok);
        self.a.mov(R::Sp, R::Bx);
        [R::Bx, R::R10, R::R9].into_iter().for_each(|r| self.a.pop(r));
        self.set(d, R::Ax);
    }

    /// `write_out`un Windows'taki karşılığı.
    fn win_out(&mut self, w: Win) {
        [R::Bx, R::R12, R::R13].into_iter().for_each(|r| self.a.push(r));
        self.a.alu_i(Alu::Sub, O::R(R::Sp), 24);
        self.a.mov(R::R13, R::Di);
        self.a.lea_bss(R::Bx, BUF);
        self.a.load_bss(R::Ax, POS);
        self.a.mov(R::R12, R::Ax);
        let (again, done) = (self.a.here(), self.a.label());
        self.a.test(R::R12);
        self.a.jcc(Cc::Le, done);
        [R::R13, R::Bx, R::R12].into_iter().enumerate().for_each(|(i, r)| self.a.store(R::Sp, 8 * i as i32, r));
        self.a.call(self.funcs[w.write]);
        self.a.test(R::Ax);
        self.a.jcc(Cc::Le, done);
        self.a.alu(Alu::Add, R::Bx, O::R(R::Ax));
        self.a.alu(Alu::Sub, R::R12, O::R(R::Ax));
        self.a.jmp(again);
        self.a.bind(done);
        self.a.alu_i(Alu::Add, O::R(R::Sp), 24);
        [R::R13, R::R12, R::Bx].into_iter().for_each(|r| self.a.pop(r));
        self.a.store_bss_i(POS, 0);
        self.a.ret();
    }

    /// Windows işlevi. r9 ve r10 orada bozulur, bizde korunur; yığın 16'ya hizalanır, çağrılana 32 bayt bırakılır.
    fn win_call(&mut self, d: u32, f: pe::Func, args: &[V]) {
        [R::R9, R::R10].into_iter().for_each(|r| self.a.push(r));
        for v in args {
            let r = self.reg(R::Ax, *v);
            self.a.push(r);
        }
        let n = args.len();
        self.a.push(R::Bx);
        self.a.mov(R::Bx, R::Sp);
        self.a.alu_i(Alu::And, O::R(R::Sp), -16);
        self.a.alu_i(Alu::Sub, O::R(R::Sp), 32 + 8 * n.saturating_sub(4).next_multiple_of(2) as i32);
        for i in 0..n {
            let from = 8 * (n - i) as i32;
            match [R::Cx, R::Dx, R::R8, R::R9].get(i) {
                Some(r) => self.a.load(*r, R::Bx, from),
                None => {
                    self.a.load(R::Ax, R::Bx, from);
                    self.a.store(R::Sp, 8 * i as i32, R::Ax);
                }
            }
        }
        self.import(f);
        self.a.mov(R::Sp, R::Bx);
        self.a.pop(R::Bx);
        self.a.alu_i(Alu::Add, O::R(R::Sp), 8 * n as i32);
        [R::R10, R::R9].into_iter().for_each(|r| self.a.pop(r));
        self.set(d, R::Ax);
    }

    fn numbers(&mut self) {
        // int(rax): tam sayıyı ondalık yazar.
        self.a.bind(self.rt.int);
        let (pos, digit, out) = (self.a.label(), self.a.label(), self.a.label());
        self.a.mov(R::R8, R::Ax);
        self.a.lea_bss(R::Si, DIGITS_END);
        self.a.imm(R::Cx, 10);
        self.a.test(R::Ax);
        self.a.jcc(Cc::Ns, pos);
        self.a.b(&[0x48, 0xf7, 0xd8]); // neg rax (en küçük tam: işaretsiz okunur)
        self.a.bind(pos);
        self.a.bind(digit);
        self.a.b(&[0x31, 0xd2, 0x48, 0xf7, 0xf1]); // xor edx, edx ; div rcx
        self.a.b(&[0x80, 0xc2, 0x30, 0x48, 0xff, 0xce, 0x88, 0x16]); // add dl, '0' ; dec rsi ; mov [rsi], dl
        self.a.test(R::Ax);
        self.a.jcc(Cc::Ne, digit);
        self.a.test(R::R8);
        self.a.jcc(Cc::Ns, out);
        self.a.b(&[0x48, 0xff, 0xce, 0xc6, 0x06, b'-']); // dec rsi ; mov byte [rsi], '-'
        self.a.bind(out);
        self.a.lea_bss(R::Dx, DIGITS_END);
        self.a.b(&[0x48, 0x29, 0xf2]); // sub rdx, rsi
        // write(rsi, rdx): tampona ekler (int buraya düşer).
        self.a.bind(self.rt.write);
        let (fits, small) = (self.a.label(), self.a.label());
        self.a.load_bss(R::Cx, POS);
        self.a.b(&[0x48, 0x8d, 0x04, 0x11]); // lea rax, [rcx+rdx]
        self.a.alu_i(Alu::Cmp, O::R(R::Ax), BUF_SIZE);
        self.a.jcc(Cc::Le, fits);
        self.a.push(R::Si);
        self.a.push(R::Dx);
        self.a.load_bss(R::Di, FAILED);
        self.a.alu_i(Alu::Add, O::R(R::Di), 1);
        self.a.call(self.rt.flush);
        self.a.pop(R::Dx);
        self.a.pop(R::Si);
        self.a.alu_i(Alu::Cmp, O::R(R::Dx), BUF_SIZE);
        self.a.jcc(Cc::Le, small);
        // Tampondan büyük metin parça parça.
        self.a.push(R::Si);
        self.a.push(R::Dx);
        self.a.imm(R::Dx, BUF_SIZE as i64);
        self.a.call(self.rt.write);
        self.a.pop(R::Dx);
        self.a.pop(R::Si);
        self.a.alu_i(Alu::Add, O::R(R::Si), BUF_SIZE);
        self.a.alu_i(Alu::Sub, O::R(R::Dx), BUF_SIZE);
        self.a.jmp(self.rt.write);
        self.a.bind(small);
        self.a.imm(R::Cx, 0);
        self.a.mov(R::Ax, R::Dx);
        self.a.bind(fits);
        self.a.store_bss(POS, R::Ax);
        self.a.lea_bss(R::Di, BUF);
        self.a.b(&[0x48, 0x01, 0xcf]); // add rdi, rcx
        self.a.mov(R::Cx, R::Dx);
        self.a.b(&[0xf3, 0xa4]); // rep movsb
        self.a.ret();

        // fmod: xmm0 = xmm0 % xmm1. `fprem` kesindir; sonra kalan bölenin işaretini alır (sanal makinedeki `ModF`).
        self.a.bind(self.rt.fmod);
        self.a.alu_i(Alu::Sub, O::R(R::Sp), 16);
        self.a.store(R::Sp, 0, R::X0);
        self.a.store(R::Sp, 8, R::X1);
        self.a.b(&[0xdd, 0x44, 0x24, 0x08, 0xdd, 0x04, 0x24]); // fld qword [rsp+8] ; fld qword [rsp]
        let (again, zero, same) = (self.a.here(), self.a.label(), self.a.label());
        self.a.b(&[0xd9, 0xf8, 0xdf, 0xe0, 0xf6, 0xc4, 0x04]); // fprem ; fnstsw ax ; test ah, 4
        self.a.jcc(Cc::Ne, again);
        self.a.b(&[0xdd, 0xd9, 0xdd, 0x1c, 0x24]); // fstp st(1) ; fstp qword [rsp]
        self.a.load(R::Ax, R::Sp, 0);
        self.a.get(R::X0, O::R(R::Ax));
        self.a.get(R::Cx, O::R(R::X1));
        self.a.alu_i(Alu::Add, O::R(R::Sp), 16);
        self.a.b(&[0x48, 0x8d, 0x14, 0x00]); // lea rdx, [rax+rax]
        self.a.test(R::Dx);
        self.a.jcc(Cc::E, zero);
        self.a.b(&[0x48, 0x31, 0xc8]); // xor rax, rcx
        self.a.jcc(Cc::Ns, same);
        self.a.sse(Sse::Add, R::X0, O::R(R::X1));
        self.a.bind(same);
        self.a.ret();
        self.a.bind(zero);
        self.a.b(&[0x48, 0xc1, 0xe9, 63, 0x48, 0xc1, 0xe1, 63]); // shr rcx, 63 ; shl rcx, 63
        self.a.get(R::X0, O::R(R::Cx));
        self.a.ret();

        // trace: rbp zincirini izler, her dönüş adresinin satırını yazar (sanal makine gibi en çok 51 satır).
        self.a.bind(self.rt.trace);
        self.a.imm(R::Bx, 50);
        let (frame, find, hit) = (self.a.here(), self.a.label(), self.a.label());
        self.a.load(R::Ax, R::Bp, 8);
        self.a.lea(R::Cx, self.rt.base);
        self.a.alu(Alu::Sub, R::Ax, O::R(R::Cx));
        self.a.lea(R::Di, self.rt.table);
        self.a.bind(find);
        self.a.b(&[0x8b, 0x77, 0x04, 0x48, 0x85, 0xf6]); // mov esi, [rdi+4] ; test rsi, rsi
        self.a.jcc(Cc::E, self.rt.die);
        self.a.b(&[0x39, 0x07]); // cmp [rdi], eax
        self.a.jcc(Cc::E, hit);
        self.a.alu_i(Alu::Add, O::R(R::Di), 8);
        self.a.jmp(find);
        self.a.bind(hit);
        self.a.alu(Alu::Add, R::Si, O::R(R::Cx));
        self.a.b(&[0x48, 0x8b, 0x16, 0x48, 0x83, 0xc6, 0x08]); // mov rdx, [rsi] ; add rsi, 8
        self.a.call(self.rt.write);
        self.a.load(R::Bp, R::Bp, 0);
        self.a.b(&[0x48, 0xff, 0xcb]); // dec rbx
        self.a.jcc(Cc::Ne, frame);
        for (l, msg) in [(self.rt.nomem, "bellek yetmedi"), (self.rt.deep, "iç içe geçmiş değer çok derin")] {
            let over = self.a.label();
            self.a.jmp(over);
            self.a.bind(l);
            if self.p.tasks.is_some() {
                // Süreç bitiyor: görevin yarım çıktısı atılır, ileti doğrudan yazılır.
                let main = self.a.label();
                self.in_task();
                self.a.jcc(Cc::E, main);
                self.a.store_bss_i(POS, 0);
                self.a.store_bss_i(HEAP + 8 * IN_TASK, 0);
                self.a.bind(main);
            }
            self.a.imm(R::Di, 1);
            self.a.call(self.rt.flush);
            let t = self.lit(format!("panik: {msg}\n"));
            self.write(&[t], &[]);
            self.a.jmp(self.rt.die);
            self.a.bind(over);
        }
        self.a.bind(self.rt.die);
        self.a.imm(R::Di, 2);
        self.a.call(self.rt.flush);
        if let Some(net) = self.p.net {
            self.a.call(self.funcs[net]);
        }
        self.a.imm(R::Di, 101);
        self.leave();
        if let Some((_, die)) = self.p.tasks {
            self.task_panic_end(die);
        }
    }

    /// Görevde panik: ileti " (f, satır 3 ← g, satır 9)" ile biter, görevin görevleri beklenir, iş parçacığı kapanır.
    fn task_panic_end(&mut self, die: usize) {
        self.a.bind(self.rt.trace_task);
        self.a.imm(R::Bx, 7);
        let (frame, find, hit, end) = (self.a.here(), self.a.label(), self.a.label(), self.a.label());
        self.a.load(R::Ax, R::Bp, 8);
        self.a.lea(R::Cx, self.rt.base);
        self.a.alu(Alu::Sub, R::Ax, O::R(R::Cx));
        self.a.lea(R::Di, self.rt.table);
        self.a.bind(find);
        self.a.b(&[0x8b, 0x77, 0x04, 0x48, 0x85, 0xf6]); // mov esi, [rdi+4] ; test rsi, rsi
        self.a.jcc(Cc::E, end);
        self.a.b(&[0x39, 0x07]); // cmp [rdi], eax
        self.a.jcc(Cc::E, hit);
        self.a.alu_i(Alu::Add, O::R(R::Di), 8);
        self.a.jmp(find);
        self.a.bind(hit);
        self.a.lea(R::Cx, self.rt.table);
        self.a.alu(Alu::Sub, R::Di, O::R(R::Cx));
        self.a.lea(R::Cx, self.rt.short);
        self.a.alu(Alu::Add, R::Di, O::R(R::Cx));
        self.a.load(R::Si, R::Di, 0);
        // Sarmalayıcının satırı yoktur: yığının sonu.
        self.a.test(R::Si);
        self.a.jcc(Cc::E, end);
        self.a.lea(R::Cx, self.rt.base);
        self.a.alu(Alu::Add, R::Si, O::R(R::Cx));
        self.a.b(&[0x48, 0x8b, 0x16, 0x48, 0x83, 0xc6, 0x08]); // mov rdx, [rsi] ; add rsi, 8
        self.a.call(self.rt.write);
        self.a.load(R::Bp, R::Bp, 0);
        self.a.b(&[0x48, 0xff, 0xcb]); // dec rbx
        self.a.jcc(Cc::Ne, frame);
        self.a.bind(end);
        let t = self.lit(")");
        self.write(&[t], &[]);
        self.a.call(self.rt.flush);
        if let Some(net) = self.p.net {
            self.a.call(self.funcs[net]);
        }
        self.a.call(self.funcs[die]);
        if self.p.win.is_some() {
            return self.win_thread_end();
        }
        self.a.imm(R::Di, 0);
        self.syscall(60);
    }

    /// `[görev mi]` sözcüğünü sınar: görevde `Ne`.
    fn in_task(&mut self) {
        self.a.cmp_bss_0(HEAP + 8 * IN_TASK);
    }

    // ---- fonksiyonlar ----

    /// Sanal yazmacın yeri. Çerçeve: korunan yazmaçlar rbp'nin hemen altında, sonra yuvalar (artan sıra artan adres).
    fn place(&self, r: u32) -> O {
        let v = self.index(r);
        match self.al.reg[v] {
            Some(r) => O::R(r.into()),
            None if r < self.params => O::M(R::Bp, 16 + 8 * r as i32),
            None => O::M(R::Bp, 8 * (self.al.slot[v] as i32 - self.al.slots as i32 - self.al.saved.len() as i32)),
        }
    }

    fn get(&mut self, r: R, v: V) {
        match v {
            V::R(x) => {
                let o = self.place(x);
                self.a.get(r, o);
            }
            V::K(k) => self.a.imm(r, k),
        }
    }

    fn set(&mut self, d: u32, r: R) {
        let o = self.place(d);
        self.a.put(o, r);
    }

    /// Değeri tutan yazmaç (genel ya da ondalık); bellekte ya da sabitse `r`ye alınır.
    fn reg_any(&mut self, r: R, v: V) -> R {
        if let V::R(x) = v
            && let O::R(q) = self.place(x)
        {
            return q;
        }
        self.get(r, v);
        r
    }

    /// Değeri tutan genel yazmaç; değilse `r`ye alınır.
    fn reg(&mut self, r: R, v: V) -> R {
        let q = self.reg_any(r, v);
        self.a.get(if q.is_x() { r } else { q }, O::R(q));
        if q.is_x() { r } else { q }
    }

    fn dst_any(&self, d: u32, r: R) -> R {
        if let O::R(q) = self.place(d) { q } else { r }
    }

    /// Sonucun kurulacağı genel yazmaç: hedefin kendisi ya da `r`.
    fn dst(&self, d: u32, r: R) -> R {
        let q = self.dst_any(d, r);
        if q.is_x() { r } else { q }
    }

    /// `v` zaten `d`de ya da onun yazmacı `r`de mi duruyor?
    fn sits(&self, v: V, d: u32, r: R) -> bool {
        v == V::R(d) || matches!(v, V::R(q) if self.place(q) == O::R(r))
    }

    /// Tam işlem işleneni: ondalık yazmaçtaysa `r`ye alınır.
    fn int_place(&mut self, r: R, x: u32) -> O {
        match self.place(x) {
            O::R(q) if q.is_x() => {
                self.a.get(r, O::R(q));
                O::R(r)
            }
            o => o,
        }
    }

    // ---- ondalık işlenenler ----

    fn fimm(&mut self, r: R, bits: i64) {
        if bits == 0 {
            return self.a.xorps(r, r);
        }
        let l = match self.nums.iter().find(|(v, _)| *v == bits as u64) {
            Some((_, l)) => *l,
            None => {
                let l = self.a.label();
                self.nums.push((bits as u64, l));
                l
            }
        };
        self.a.load_l(r, l);
    }

    fn fget(&mut self, r: R, v: V) {
        match v {
            V::K(k) => self.fimm(r, k),
            v => self.get(r, v),
        }
    }

    /// Ondalık yazmaç ya da bellek; değilse `r`ye alınır.
    fn fplace(&mut self, r: R, v: V) -> O {
        if let V::R(x) = v {
            let o = self.place(x);
            if matches!(o, O::M(..)) || matches!(o, O::R(q) if q.is_x()) {
                return o;
            }
        }
        self.fget(r, v);
        O::R(r)
    }

    fn freg(&mut self, r: R, v: V) -> R {
        let o = self.fplace(r, v);
        if let O::R(q) = o {
            return q;
        }
        self.a.get(r, o);
        r
    }

    fn fdst(&self, d: u32, r: R) -> R {
        let q = self.dst_any(d, r);
        if q.is_x() { q } else { r }
    }

    fn fbin(&mut self, b: FBin, d: u32, x: V, y: V) {
        let op = match b {
            FBin::Add => Sse::Add,
            FBin::Sub => Sse::Sub,
            FBin::Mul => Sse::Mul,
            FBin::Div => Sse::Div,
            FBin::Mod => {
                self.fget(R::X0, x);
                self.fget(R::X1, y);
                self.a.call(self.rt.fmod);
                return self.set(d, R::X0);
            }
        };
        let r = self.fdst(d, R::X0);
        let holds = |s: &Self, v: V| matches!(v, V::R(q) if s.place(q) == O::R(r));
        let (x, y) = if matches!(b, FBin::Add | FBin::Mul) && holds(self, y) { (y, x) } else { (x, y) };
        // Hedefin yazmacı ikinci işlenenin de yazmacıysa araya xmm0 girer.
        let r = if holds(self, y) && !holds(self, x) { R::X0 } else { r };
        self.fget(r, x);
        let o = self.fplace(R::X1, y);
        self.a.sse(op, r, o);
        self.set(d, r);
    }

    /// Küçük / küçük-eşit: ters sırada karşılaştırılır ki SayıDeğil yanlış versin. Doğru koşulu döndürür.
    fn fless(&mut self, cc: FCc, x: V, y: V) -> Cc {
        let y = self.freg(R::X1, y);
        let x = self.fplace(R::X0, x);
        self.a.ucomisd(y, x);
        if cc == FCc::Lt { Cc::A } else { Cc::Ae }
    }

    fn fbr(&mut self, cc: FCc, x: V, y: V, want: bool, l: Label) {
        let (cc, want) = if cc == FCc::Ne { (FCc::Eq, !want) } else { (cc, want) };
        if cc != FCc::Eq {
            let c = self.fless(cc, x, y);
            return self.a.jcc(if want { c } else { c.not() }, l);
        }
        let x = self.freg(R::X0, x);
        let y = self.fplace(R::X1, y);
        self.a.ucomisd(x, y);
        if want {
            let skip = self.a.label();
            self.a.jp(skip);
            self.a.jcc(Cc::E, l);
            self.a.bind(skip);
        } else {
            self.a.jp(l);
            self.a.jcc(Cc::Ne, l);
        }
    }

    /// `op r, v`
    fn alu(&mut self, op: Alu, r: R, v: V) {
        match v {
            V::R(x) => {
                let o = self.int_place(R::Cx, x);
                self.a.alu(op, r, o);
            }
            V::K(k) => match i32::try_from(k) {
                Ok(k) => self.a.alu_i(op, O::R(r), k),
                Err(_) => {
                    debug_assert!(r != R::Cx);
                    self.a.imm(R::Cx, k);
                    self.a.alu(op, r, O::R(R::Cx));
                }
            },
        }
    }

    /// Karşılaştırır; geçerli koşulu döndürür (işlenen sırası değişmiş olabilir).
    fn cmp(&mut self, cc: Cc, x: V, y: V) -> Cc {
        let (cc, x, y) = if matches!((x, y), (V::K(_), V::R(_))) { (cc.swap(), y, x) } else { (cc, x, y) };
        if let (V::R(r), V::K(k)) = (x, y)
            && let Ok(k) = i32::try_from(k)
        {
            match self.int_place(R::Ax, r) {
                O::R(q) if k == 0 && !matches!(cc, Cc::B | Cc::Ae | Cc::Be | Cc::A) => self.a.test(q),
                o => self.a.alu_i(Alu::Cmp, o, k),
            }
        } else {
            let r = self.reg(R::Ax, x);
            self.alu(Alu::Cmp, r, y);
        }
        cc
    }

    fn fail(&mut self, cc: Option<Cc>, text: Vec<Piece>, line: u32) {
        let at = self.a.label();
        match cc {
            Some(c) => self.a.jcc(c, at),
            None => self.a.jmp(at),
        }
        self.cold.push(Cold { at, text, line, undo: None });
    }

    fn overflow(&mut self, what: &str, a: V, b: V, line: u32) {
        let text = self.overflow_text(what, a, b);
        self.fail(Some(Cc::O), text, line);
    }

    fn func(&mut self, f: &Func, entry: Label) {
        (self.params, self.regs, self.frame) = (f.params, f.regs, frame_size(f, &self.al));
        let labels: Vec<Label> = (0..f.labels).map(|_| self.a.label()).collect();
        self.a.bind(entry);
        self.a.push(R::Bp);
        self.a.mov(R::Bp, R::Sp);
        if self.p.win.is_some() {
            // Yığını koruma sayfası büyütür: bir sayfa ya da daha büyük çerçevede sayfalara sırayla dokunulur (B39).
            for k in 1..=self.frame / 4096 {
                self.a.b(&[0x85, 0x84, 0x24]); // test [rsp - 4096k], eax
                self.a.b(&(-4096 * k).to_le_bytes());
            }
        }
        if self.frame > 0 {
            self.a.alu_i(Alu::Sub, O::R(R::Sp), self.frame);
        }
        for (i, r) in self.al.saved.clone().into_iter().enumerate() {
            self.a.store(R::Bp, -8 * (i as i32 + 1), r.into());
        }
        for (p, r) in self.al.load.clone() {
            self.a.load(r.into(), R::Bp, 16 + 8 * p as i32);
        }
        for (i, op) in f.code.iter().enumerate() {
            match (op, f.code.get(i + 1)) {
                (Op::Jmp(l), Some(Op::Label(m))) if l == m => {}
                _ => self.op(op, f, &labels),
            }
        }
        for c in std::mem::take(&mut self.cold) {
            self.a.bind(c.at);
            // Yardımcının bölmesi hiç başarısız olmaz (öğe boyu > 0); kaynak satırı da yoktur.
            if f.rt {
                self.a.jmp(self.rt.die);
            } else {
                self.panic(&c, f);
            }
        }
    }

    /// rsi → rdi, rcx tane sekiz bayt (`words`) ya da bayt; ileri doğru. `rep movs` her seferinde 25-30 çevrim başlangıç bedeli alır:
    /// kısa kopya döngüyle yapılır.
    fn copy(&mut self, n: V, words: bool) {
        let rep: &[u8] = if words { &[0xf3, 0x48, 0xa5] } else { &[0xf3, 0xa4] };
        if matches!(n, V::K(33..)) {
            return self.a.b(rep);
        }
        let (long, done) = (self.a.label(), self.a.label());
        self.a.alu_i(Alu::Cmp, O::R(R::Cx), 32);
        self.a.jcc(Cc::A, long);
        // rsi ve rdi sona, rcx eksiye: sayaç aynı zamanda sıradır.
        let (end, load, store): (&[u8], &[u8], &[u8]) = match words {
            // lea rsi, [rsi+rcx*8] ; lea rdi, [rdi+rcx*8] — mov rax, [rsi+rcx*8] — mov [rdi+rcx*8], rax
            true => (&[0x48, 0x8d, 0x34, 0xce, 0x48, 0x8d, 0x3c, 0xcf], &[0x48, 0x8b, 0x04, 0xce], &[0x48, 0x89, 0x04, 0xcf]),
            // add rsi, rcx ; add rdi, rcx — movzx eax, byte [rsi+rcx] — mov [rdi+rcx], al
            false => (&[0x48, 0x01, 0xce, 0x48, 0x01, 0xcf], &[0x0f, 0xb6, 0x04, 0x0e], &[0x88, 0x04, 0x0f]),
        };
        self.a.b(end);
        self.a.b(&[0x48, 0xf7, 0xd9]); // neg rcx
        self.a.jcc(Cc::E, done);
        let top = self.a.here();
        self.a.b(load);
        self.a.b(store);
        self.a.b(&[0x48, 0xff, 0xc1]); // inc rcx
        self.a.jcc(Cc::Ne, top);
        self.a.jmp(done);
        self.a.bind(long);
        self.a.b(rep);
        self.a.bind(done);
    }

    /// Çağrı argümanları: çerçevenin altına.
    fn args(&mut self, args: &[V]) {
        for (i, v) in args.iter().enumerate() {
            match v {
                V::K(k) if i32::try_from(*k).is_ok() => self.a.store_i(R::Sp, 8 * i as i32, *k as i32),
                _ => {
                    let r = self.reg_any(R::Ax, *v);
                    self.a.store(R::Sp, 8 * i as i32, r);
                }
            }
        }
    }

    /// Küresel değer almış mı?
    fn ready(&mut self, g: u32, chk: Option<u32>) {
        let Some(line) = chk else { return };
        self.a.cmp_bss_0(self.globals[g as usize]);
        let name = &self.p.globals[g as usize].0;
        let msg = format!("'{name}' küresel değişkeni henüz değer almadı (tanımlandığı satır henüz çalışmadı)");
        let text = vec![self.lit(msg)];
        self.fail(Some(Cc::E), text, line);
    }

    fn op(&mut self, op: &Op, f: &Func, labels: &[Label]) {
        match op {
            Op::Mov(d, V::K(k)) => match (self.place(*d), i32::try_from(*k)) {
                (O::M(b, o), Ok(k)) => self.a.store_i(b, o, k),
                (O::R(r), _) if r.is_x() => self.fimm(r, *k),
                _ => {
                    let r = self.dst(*d, R::Ax);
                    self.a.imm(r, *k);
                    self.set(*d, r);
                }
            },
            Op::Mov(d, v) => {
                let r = self.dst_any(*d, R::Ax);
                let r = self.reg_any(r, *v);
                self.set(*d, r);
            }
            Op::Str(d, k) => {
                let r = self.dst(*d, R::Ax);
                self.a.lea(r, self.strs[*k as usize]);
                self.set(*d, r);
            }
            Op::Items(d, k) => {
                let r = self.dst(*d, R::Ax);
                self.a.lea(r, self.tables[*k as usize]);
                self.set(*d, r);
            }
            Op::Desc(d, k) => {
                let r = self.dst(*d, R::Ax);
                self.a.lea_main(r, self.descs + DESC * k);
                self.set(*d, r);
            }
            // `i += 1`: yerinde; taşarsa soğuk yol önce geri alır.
            Op::Bin(b @ (Bin::Add | Bin::Sub), d, V::R(x), V::K(k), line)
                if d == x && *k != i32::MIN as i64 && i32::try_from(*k).is_ok() && matches!(self.place(*d), O::R(r) if !r.is_x()) =>
            {
                let (O::R(r), k) = (self.place(*d), *k as i32) else { unreachable!() };
                let (op, what, back) = if *b == Bin::Add { (Alu::Add, "toplama", k) } else { (Alu::Sub, "çıkarma", -k) };
                self.a.alu_i(op, O::R(r), k);
                self.overflow(what, V::R(*x), V::K(k as i64), *line);
                self.cold.last_mut().unwrap().undo = Some((Bin::Sub, *d, V::R(*x), V::K(back as i64)));
            }
            Op::Bin(b @ (Bin::Div | Bin::Mod), d, x, y, line) => self.div(*b == Bin::Div, *d, *x, *y, *line),
            Op::Bin(b, d, x, y, line) => {
                // İletide işlenenler yazılır: sonuç, işlenenin yazmacına denetimden önce konmaz.
                let r = self.dst(*d, R::Ax);
                let r = if [x, y].into_iter().any(|v| matches!(v, V::R(q) if self.place(*q) == O::R(r))) { R::Ax } else { r };
                self.get(r, *x);
                let what = match b {
                    Bin::Add => {
                        self.alu(Alu::Add, r, *y);
                        "toplama"
                    }
                    Bin::Sub => {
                        self.alu(Alu::Sub, r, *y);
                        "çıkarma"
                    }
                    _ => {
                        match *y {
                            V::R(q) => {
                                let o = self.int_place(R::Cx, q);
                                self.a.imul(r, o);
                            }
                            V::K(k) => match i32::try_from(k) {
                                Ok(k) => self.a.imul_i(r, O::R(r), k),
                                Err(_) => {
                                    self.a.imm(R::Cx, k);
                                    self.a.imul(r, O::R(R::Cx));
                                }
                            },
                        }
                        "çarpma"
                    }
                };
                self.overflow(what, *x, *y, *line);
                self.set(*d, r);
            }
            Op::Try(b, d, x, y, l) => {
                self.get(R::Ax, *x);
                match b {
                    Bin::Add => self.alu(Alu::Add, R::Ax, *y),
                    Bin::Sub => self.alu(Alu::Sub, R::Ax, *y),
                    _ => {
                        let o = match *y {
                            V::R(q) => self.int_place(R::Cx, q),
                            V::K(k) => {
                                self.a.imm(R::Cx, k);
                                O::R(R::Cx)
                            }
                        };
                        self.a.imul(R::Ax, o);
                    }
                }
                self.a.jcc(Cc::O, labels[*l as usize]);
                self.set(*d, R::Ax);
            }
            Op::Neg(d, x, line) => {
                self.get(R::Ax, *x);
                self.a.b(&[0x48, 0xf7, 0xd8]); // neg rax
                let text = vec![self.lit("tam sayı taşması: "), Piece::Int(*x), self.lit(" sayısının eksisi alınamaz")];
                self.fail(Some(Cc::O), text, *line);
                self.set(*d, R::Ax);
            }
            Op::Not(d, x) => {
                self.get(R::Ax, *x);
                self.a.b(&[0x48, 0x83, 0xf0, 0x01]); // xor rax, 1
                self.set(*d, R::Ax);
            }
            Op::Set(cc, d, x, y) => {
                let cc = self.cmp(*cc, *x, *y);
                self.a.setcc(cc);
                self.set(*d, R::Ax);
            }
            Op::Label(l) => self.a.bind(labels[*l as usize]),
            Op::Jmp(l) => self.a.jmp(labels[*l as usize]),
            Op::Br(cc, x, y, l) => {
                let cc = self.cmp(*cc, *x, *y);
                self.a.jcc(cc, labels[*l as usize]);
            }
            Op::Call { f: to, args, d, err, line } => {
                self.args(args);
                self.a.b(&[0x49, 0x81, 0xff]); // cmp r15, sınır
                self.a.b(&self.max_frames.to_le_bytes());
                let text = vec![self.lit(TOO_DEEP)];
                self.fail(Some(Cc::Ae), text, *line);
                self.a.b(&[0x49, 0xff, 0xc7]); // inc r15
                self.a.call(self.funcs[*to]);
                let ret = self.a.here();
                self.a.b(&[0x49, 0xff, 0xcf]); // dec r15
                self.stack_entry(ret, f, *line);
                self.set(*d, R::Ax);
                if let Some(l) = err {
                    self.a.test(R::Dx);
                    self.a.jcc(Cc::Ne, labels[*l as usize]);
                }
            }
            Op::CallPtr { code, args, d, line } => {
                self.args(args);
                let max = if line.is_some() { self.max_frames } else { self.max_frames + self.helper_frames };
                self.a.b(&[0x49, 0x81, 0xff]); // cmp r15, sınır
                self.a.b(&max.to_le_bytes());
                match line {
                    Some(line) => {
                        let text = vec![self.lit(TOO_DEEP)];
                        self.fail(Some(Cc::Ae), text, *line);
                    }
                    None => self.a.jcc(Cc::Ae, self.rt.deep),
                }
                self.get(R::Ax, *code);
                self.a.b(&[0x49, 0xff, 0xc7, 0xff, 0xd0]); // inc r15 ; call rax
                let ret = self.a.here();
                self.a.b(&[0x49, 0xff, 0xcf]); // dec r15
                if let Some(line) = line {
                    self.stack_entry(ret, f, *line);
                }
                self.set(*d, R::Ax);
            }
            Op::Ret(v, ch) => {
                self.get(R::Ax, *v);
                self.get(R::Dx, *ch);
                for (i, r) in self.al.saved.clone().into_iter().enumerate() {
                    self.a.load(r.into(), R::Bp, -8 * (i as i32 + 1));
                }
                self.a.b(&[0xc9]); // leave
                self.a.ret();
            }
            Op::GetGlobal(d, g, chk) => {
                let at = self.globals[*g as usize];
                self.ready(*g, *chk);
                self.a.load_bss(R::Ax, at + 8);
                self.set(*d, R::Ax);
            }
            Op::SetGlobal(g, v) => {
                self.get(R::Ax, *v);
                let at = self.globals[*g as usize];
                self.a.store_bss(at + 8, R::Ax);
                self.a.store_bss_i(at, 1);
            }
            Op::Write(ps) => {
                self.write(ps, &[]);
                let skip = self.a.label();
                self.a.cmp_bss_0(TTY);
                self.a.jcc(Cc::E, skip);
                self.a.imm(R::Di, 1);
                self.a.call(self.rt.flush);
                self.a.bind(skip);
            }
            Op::Panic(ps, line) => self.fail(None, ps.clone(), *line),
            Op::PanicIf(cc, x, y, ps, line) => {
                let cc = self.cmp(*cc, *x, *y);
                self.fail(Some(cc), ps.clone(), *line);
            }
            Op::Addr(d, r) => {
                let O::M(b, o) = self.place(*r) else { unreachable!("iç hata: adresi alınan değer yazmaçta") };
                let r = self.dst(*d, R::Ax);
                self.a.lea_m(r, b, o);
                self.set(*d, r);
            }
            Op::Param(d, i) => {
                self.a.load(R::Ax, R::Bp, 16 + 8 * *i as i32);
                self.set(*d, R::Ax);
            }
            Op::GlobalAddr(d, g, chk) => {
                self.ready(*g, *chk);
                self.a.lea_bss(R::Ax, self.globals[*g as usize] + 8);
                self.set(*d, R::Ax);
            }
            Op::GlobalReady(g) => self.a.store_bss_i(self.globals[*g as usize], 1),
            Op::Load(d, b, o) => {
                let (b, r) = (self.reg(R::Cx, *b), self.dst_any(*d, R::Ax));
                self.a.load(r, b, *o);
                self.set(*d, r);
            }
            // Bu işlemcide olağan okuma yeter (güçlü bellek sırası).
            Op::LoadAcquire(d, a) => {
                let (a, r) = (self.reg(R::Cx, *a), self.dst_any(*d, R::Ax));
                self.a.load(r, a, 0);
                self.set(*d, r);
            }
            Op::Store(b, o, v) => {
                let b = self.reg(R::Cx, *b);
                match v {
                    V::K(k) if i32::try_from(*k).is_ok() => self.a.store_i(b, *o, *k as i32),
                    _ => {
                        let r = self.reg_any(R::Ax, *v);
                        self.a.store(b, *o, r);
                    }
                }
            }
            Op::Lea(d, b, i) => {
                let (b, i, r) = (self.reg(R::Cx, *b), self.reg(R::Ax, *i), self.dst(*d, R::Ax));
                self.a.lea8(r, b, i);
                self.set(*d, r);
            }
            Op::LoadX(d, b, i) => {
                let (b, i, r) = (self.reg(R::Cx, *b), self.reg(R::Ax, *i), self.dst_any(*d, R::Ax));
                self.a.move8(r, b, i, false);
                self.set(*d, r);
            }
            Op::StoreX(b, i, v) => {
                let (b, i, r) = (self.reg(R::Cx, *b), self.reg(R::Ax, *i), self.reg_any(R::Dx, *v));
                self.a.move8(r, b, i, true);
            }
            Op::Wrap(b, d, x, y) => {
                // Toplama ve çarpmada sıra önemsiz: hedefte duran işlenen öne alınır.
                let r = self.dst(*d, R::Ax);
                let (x, y) = if *b != Bin::Sub && self.sits(*y, *d, r) { (*y, *x) } else { (*x, *y) };
                // Hedefin yazmacı ikinci işlenenin de yazmacıysa araya rax girer.
                let r = if matches!(y, V::R(q) if self.place(q) == O::R(r)) && x != y { R::Ax } else { r };
                if let (Bin::Mul, V::K(k)) = (b, y)
                    && let Ok(k) = i32::try_from(k)
                {
                    let o = match x {
                        V::R(q) => self.int_place(R::Cx, q),
                        V::K(_) => O::R(self.reg(r, x)),
                    };
                    self.a.imul_i(r, o, k);
                } else {
                    self.get(r, x);
                    match (b, y) {
                        (Bin::Mul, y) => {
                            let q = self.reg(R::Cx, y);
                            self.a.imul(r, O::R(q));
                        }
                        (Bin::Sub, y) => self.alu(Alu::Sub, r, y),
                        (_, y) => self.alu(Alu::Add, r, y),
                    }
                }
                self.set(*d, r);
            }
            Op::MoveMem(d, s, n) => {
                self.get(R::Di, *d);
                self.get(R::Si, *s);
                self.get(R::Cx, *n);
                self.copy(*n, true);
            }
            Op::Class(d, x) => {
                self.get(R::Ax, *x);
                self.a.b(&[0x48, 0xff, 0xc8, 0x48, 0x0f, 0xbd, 0xc0, 0x48, 0xff, 0xc0]); // dec rax ; bsr rax, rax ; inc rax
                self.set(*d, R::Ax);
            }
            Op::Pow2(d, x) => {
                self.get(R::Cx, *x);
                self.a.imm(R::Ax, 1);
                self.a.b(&[0x48, 0xd3, 0xe0]); // shl rax, cl
                self.set(*d, R::Ax);
            }
            // Boş belleğin tamamı baştan ayırıcınındır; parça istenmişse bitmiştir.
            Op::Mmap(..) if self.p.console.is_some() => self.a.jmp(self.rt.nomem),
            Op::Mmap(d, n) => {
                self.get(R::Si, *n);
                self.mmap(MAP);
                self.a.test(R::Ax);
                self.a.jcc(Cc::S, self.rt.nomem);
                self.set(*d, R::Ax);
            }
            Op::Mremap(d, p, old, new) => {
                self.get(R::Di, *p);
                self.get(R::Si, *old);
                self.get(R::Dx, *new);
                self.a.push(R::R10);
                self.a.imm(R::R10, 1); // MREMAP_MAYMOVE
                self.syscall(25);
                self.a.pop(R::R10);
                self.a.test(R::Ax);
                self.a.jcc(Cc::S, self.rt.nomem);
                self.set(*d, R::Ax);
            }
            Op::Munmap(p, n) => {
                self.get(R::Di, *p);
                self.get(R::Si, *n);
                self.syscall(11);
            }
            Op::Syscall(d, n, args) => {
                assert!(self.p.win.is_none(), "iç hata: Windows karşılığı olmayan çağrı: {n:?}");
                // r9 ve r10 değer taşıyor olabilir.
                let keep = [(3, R::R10), (5, R::R9)].map(|(n, r)| (args.len() > n).then_some(r));
                keep.iter().flatten().for_each(|r| self.a.push(*r));
                for v in args {
                    let r = self.reg(R::Ax, *v);
                    self.a.push(r);
                }
                for i in (0..args.len()).rev() {
                    self.a.pop([R::Di, R::Si, R::Dx, R::R10, R::R8, R::R9][i]);
                }
                self.syscall(n.x86());
                keep.iter().rev().flatten().for_each(|r| self.a.pop(*r));
                self.set(*d, R::Ax);
            }
            Op::Win(d, f, args) => self.win_call(*d, *f, args),
            Op::NoMem => self.a.jmp(self.rt.nomem),
            Op::Flush => {
                self.a.imm(R::Di, 1);
                self.a.call(self.rt.flush);
            }
            Op::HeapAddr(d) => {
                self.a.lea_bss(R::Ax, HEAP);
                self.set(*d, R::Ax);
            }
            Op::SharedAddr(d) => {
                self.a.lea_main(R::Ax, HEAP);
                self.set(*d, R::Ax);
            }
            Op::FuncAddr(d, f) => {
                self.a.lea(R::Ax, self.funcs[*f]);
                self.set(*d, R::Ax);
            }
            // Yığınını Windows ayırır: yalnız durumun boyu (`gorev.rs`).
            Op::TaskBlock(d) if self.p.win.is_some() => {
                self.a.imm(R::Ax, self.bss);
                self.set(*d, R::Ax);
            }
            Op::TaskBlock(d) => {
                self.a.imm(R::Si, self.stack + self.bss);
                self.mmap(MAP | MAP_STACK);
                self.a.test(R::Ax);
                self.a.jcc(Cc::S, self.rt.nomem);
                self.a.imm(R::Cx, self.stack + HEAP as i64);
                self.a.alu(Alu::Add, R::Ax, O::R(R::Cx));
                self.set(*d, R::Ax);
            }
            Op::Spawn(d, to, at) if self.p.win.is_some() => self.win_spawn(*d, *to, *at),
            Op::Spawn(d, to, at) => {
                // Yığın durumun hemen altındadır; `fs` tabanı durumun başıdır.
                self.get(R::Ax, *at);
                self.a.lea_m(R::Si, R::Ax, -(HEAP as i32));
                self.a.mov(R::R8, R::Si);
                self.a.store(R::Ax, 8 * SELF as i32, R::R8);
                self.a.lea_m(R::Dx, R::Ax, 8 * TID as i32);
                self.a.push(R::R10);
                self.a.mov(R::R10, R::Dx);
                self.a.imm(R::Di, THREAD);
                self.syscall(56);
                let parent = self.a.label();
                self.a.test(R::Ax);
                self.a.jcc(Cc::Ne, parent);
                self.a.b(&[0x31, 0xed, 0x45, 0x31, 0xff]); // xor ebp, ebp ; xor r15d, r15d
                self.a.call(self.funcs[*to]);
                self.a.imm(R::Di, 0);
                self.syscall(60);
                self.a.bind(parent);
                self.a.pop(R::R10);
                self.set(*d, R::Ax);
            }
            Op::Child(d, to, top, handle) => {
                // rsi ve rdi değer taşıyor olabilir; ikisi de okunmadan yazılmaz.
                self.get(R::Ax, *top);
                self.get(R::Dx, *handle);
                self.a.mov(R::Si, R::Ax);
                self.a.push(R::R10);
                self.a.imm(R::R10, 0);
                self.a.imm(R::R8, 0);
                self.a.imm(R::Di, CHILD_PROCESS);
                self.syscall(56);
                let parent = self.a.label();
                self.a.test(R::Ax);
                self.a.jcc(Cc::Ne, parent);
                self.a.b(&[0x31, 0xed, 0x45, 0x31, 0xff]); // xor ebp, ebp ; xor r15d, r15d
                self.a.call(self.funcs[*to]);
                self.a.imm(R::Di, 127);
                self.syscall(60);
                self.a.bind(parent);
                self.a.pop(R::R10);
                self.set(*d, R::Ax);
            }
            Op::Xchg(d, a, v) => {
                self.get(R::Cx, *a);
                self.get(R::Ax, *v);
                self.a.b(&[0x48, 0x87, 0x01]); // xchg [rcx], rax
                self.set(*d, R::Ax);
            }
            Op::Cas(d, a, old, new) => {
                self.get(R::Cx, *a);
                self.get(R::Dx, *new);
                self.get(R::Ax, *old);
                self.a.b(&[0xf0, 0x48, 0x0f, 0xb1, 0x11]); // lock cmpxchg [rcx], rdx
                self.a.setcc(Cc::E);
                self.set(*d, R::Ax);
            }
            Op::Rt { f: to, args, d, d2 } => {
                self.args(args);
                self.a.b(&[0x49, 0x81, 0xff]); // cmp r15, sınır
                self.a.b(&(self.max_frames + self.helper_frames).to_le_bytes());
                self.a.jcc(Cc::Ae, self.rt.deep);
                self.a.b(&[0x49, 0xff, 0xc7]); // inc r15
                self.a.call(self.funcs[*to]);
                self.a.b(&[0x49, 0xff, 0xcf]); // dec r15
                self.set(*d, R::Ax);
                if let Some(d) = d2 {
                    self.set(*d, R::Dx);
                }
            }
            Op::FBin(b, d, x, y) => self.fbin(*b, *d, *x, *y),
            Op::FBr(cc, x, y, want, l) => self.fbr(*cc, *x, *y, *want, labels[*l as usize]),
            Op::FSet(cc @ (FCc::Lt | FCc::Le), d, x, y) => {
                let c = self.fless(*cc, *x, *y);
                self.a.setcc(c);
                self.set(*d, R::Ax);
            }
            Op::FSet(cc, d, x, y) => {
                self.fget(R::X0, *x);
                let y = self.fplace(R::X1, *y);
                self.a.cmpsd(R::X0, y, if *cc == FCc::Eq { 0 } else { 4 });
                self.a.get(R::Ax, O::R(R::X0));
                self.a.alu_i(Alu::And, O::R(R::Ax), 1);
                self.set(*d, R::Ax);
            }
            Op::FNeg(d, x) | Op::FAbs(d, x) => {
                let r = self.fdst(*d, R::X0);
                self.fget(r, *x);
                if matches!(op, Op::FNeg(..)) {
                    self.fimm(R::X1, i64::MIN);
                    self.a.xorps(r, R::X1);
                } else {
                    self.fimm(R::X1, i64::MAX);
                    self.a.andps(r, R::X1);
                }
                self.set(*d, r);
            }
            Op::FSqrt(d, x) => {
                let (o, r) = (self.fplace(R::X0, *x), self.fdst(*d, R::X0));
                self.a.sse(Sse::Sqrt, r, o);
                self.set(*d, r);
            }
            Op::I2F(d, x) => {
                // Önce sıfırlanır: komut üst yarıyı korur, yanlış bağımlılık kurar.
                let (q, r) = (self.reg(R::Ax, *x), self.fdst(*d, R::X0));
                self.a.xorps(r, r);
                self.a.cvtsi2sd(r, O::R(q));
                self.set(*d, r);
            }
            Op::F2I(d, x) => {
                let (o, r) = (self.fplace(R::X0, *x), self.dst(*d, R::Ax));
                self.a.cvttsd2si(r, o);
                self.set(*d, r);
            }
            Op::Bit(b @ (Bit::And | Bit::Or | Bit::Xor), d, x, y) => {
                let r = self.dst(*d, R::Ax);
                let (x, y) = if self.sits(*y, *d, r) { (*y, *x) } else { (*x, *y) };
                let r = if matches!(y, V::R(q) if self.place(q) == O::R(r)) && x != y { R::Ax } else { r };
                match (b, x, y) {
                    (Bit::And, V::R(x), V::K(0xffff_ffff)) => {
                        let o = self.int_place(R::Cx, x);
                        self.a.get32(r, o);
                    }
                    _ => {
                        self.get(r, x);
                        let op = match b {
                            Bit::And => Alu::And,
                            Bit::Or => Alu::Or,
                            _ => Alu::Xor,
                        };
                        self.alu(op, r, y);
                    }
                }
                self.set(*d, r);
            }
            Op::Bit(b, d, x, n) => {
                let r = self.dst(*d, R::Ax);
                let by = if let V::K(n) = n { Some(*n as u8) } else { None };
                if by.is_none() {
                    self.get(R::Cx, *n);
                }
                self.get(r, *x);
                self.a.shift(*b, r, by);
                self.set(*d, r);
            }
            Op::DivU(quot, d, x, y) => {
                self.get(R::Ax, *x);
                self.get(R::Cx, *y);
                self.a.imm(R::Dx, 0);
                self.a.b(&[0x48, 0xf7, 0xf1]); // div rcx
                self.set(*d, if *quot { R::Ax } else { R::Dx });
            }
            Op::MulHi(d, x, y) => {
                self.get(R::Ax, *x);
                self.get(R::Cx, *y);
                self.a.b(&[0x48, 0xf7, 0xe1]); // mul rcx
                self.set(*d, R::Dx);
            }
            Op::StoreB(b, o, v) => {
                let (b, r) = (self.reg(R::Cx, *b), self.reg(R::Ax, *v));
                self.a.store_b(b, *o, r);
            }
            Op::LoadB(d, b, o) => {
                let (b, r) = (self.reg(R::Cx, *b), self.dst(*d, R::Ax));
                self.a.load_b(r, b, *o);
                self.set(*d, r);
            }
            Op::DevLoad(d, b, n) => {
                let (b, r) = (self.reg(R::Cx, *b), self.dst(*d, R::Ax));
                self.a.load_n(r, b, 0, *n);
                self.set(*d, r);
            }
            Op::DevStore(b, v, n) => {
                let (b, r) = (self.reg(R::Cx, *b), self.reg(R::Ax, *v));
                self.a.store_n(b, 0, r, n.bits() / 8);
            }
            Op::PortIn(d, p, n) => {
                self.get(R::Dx, *p);
                self.port_in(*n);
                self.set(*d, R::Ax);
            }
            Op::PortOut(p, v, n) => {
                self.get(R::Ax, *v);
                self.get(R::Dx, *p);
                self.port_out(*n);
            }
            Op::Bswap(d, v) => {
                self.get(R::Ax, *v);
                self.a.b(&[0x48, 0x0f, 0xc8]); // bswap rax
                self.set(*d, R::Ax);
            }
            Op::StoreN(b, o, v, n) => {
                let (b, r) = (self.reg(R::Cx, *b), self.reg(R::Ax, *v));
                self.a.store_n(b, *o, r, n.bits() / 8);
            }
            Op::LoadN(d, b, o, n) => {
                let (b, r) = (self.reg(R::Cx, *b), self.dst(*d, R::Ax));
                self.a.load_n(r, b, *o, *n);
                self.set(*d, r);
            }
            Op::MoveBytes(d, s, n) => {
                self.get(R::Di, *d);
                self.get(R::Si, *s);
                self.get(R::Cx, *n);
                self.copy(*n, false);
            }
            Op::Chars(d) => {
                self.a.lea(R::Ax, self.rt.chars);
                self.set(*d, R::Ax);
            }
            Op::Powers(d) => {
                self.a.lea(R::Ax, self.rt.powers);
                self.set(*d, R::Ax);
            }
            Op::Table(d, t) => {
                self.a.lea(R::Ax, self.rt.tables[*t as usize]);
                self.set(*d, R::Ax);
            }
            Op::Exit(v) => {
                self.get(R::Bx, *v);
                self.a.jmp(self.rt.exit);
            }
        }
    }

    /// Artı sabite taban bölme, `idiv`siz. 2'nin kuvveti: kaydırma ve maske. Öteki: s = x >> 63 ile n = x ^ s ∈ [0, 2^63) ve
    /// ⌊x/k⌋ = ⌊n/k⌋ ^ s. l = ⌈log2 k⌉, M = ⌈2^(63+l) / k⌉ < 2^64 için 0 ≤ M·k − 2^(63+l) < 2^l olduğundan bütün n'lerde
    /// ⌊n/k⌋ = ⌊n·M / 2^(63+l)⌋ (Granlund–Montgomery).
    fn div_const(&mut self, quot: bool, d: u32, x: V, k: i64) {
        self.get(R::Ax, x);
        let l = 64 - (k as u64 - 1).leading_zeros();
        if k & (k - 1) == 0 {
            if quot {
                self.a.b(&[0x48, 0xc1, 0xf8, l as u8]); // sar rax, l
            } else if let Ok(m) = i32::try_from(k - 1) {
                self.a.b(&[0x48, 0x25]); // and rax, m
                self.a.b(&m.to_le_bytes());
            } else {
                self.a.imm(R::Cx, k - 1);
                self.a.b(&[0x48, 0x21, 0xc8]); // and rax, rcx
            }
            return self.set(d, R::Ax);
        }
        let m = (1u128 << (63 + l)).div_ceil(k as u128) as u64;
        self.a.b(&[0x48, 0x89, 0xc1, 0x48, 0xc1, 0xf9, 63]); // mov rcx, rax ; sar rcx, 63
        self.a.b(&[0x48, 0x31, 0xc8]); // xor rax, rcx
        self.a.b(&[0x48, 0xba]); // mov rdx, M
        self.a.b(&m.to_le_bytes());
        self.a.b(&[0x48, 0xf7, 0xe2]); // mul rdx
        self.a.b(&[0x48, 0xc1, 0xea, l as u8 - 1]); // shr rdx, l-1
        self.a.b(&[0x48, 0x31, 0xca]); // xor rdx, rcx
        if quot {
            return self.set(d, R::Dx);
        }
        match i32::try_from(k) {
            Ok(k) => self.a.imul_i(R::Cx, O::R(R::Dx), k),
            Err(_) => {
                self.a.imm(R::Cx, k);
                self.a.imul(R::Cx, O::R(R::Dx));
            }
        }
        self.get(R::Ax, x);
        self.a.alu(Alu::Sub, R::Ax, O::R(R::Cx));
        self.set(d, R::Ax);
    }

    /// Taban bölme ve bölenin işaretini alan kalan (sanal makinedeki `DivI`, `ModI`).
    fn div(&mut self, quot: bool, d: u32, x: V, y: V, line: u32) {
        if let V::K(k @ 1..) = y {
            return self.div_const(quot, d, x, k);
        }
        let (minus, done, exact) = (self.a.label(), self.a.label(), self.a.label());
        self.get(R::Ax, x);
        self.get(R::Cx, y);
        if !matches!(y, V::K(k) if k != 0) {
            self.a.test(R::Cx);
            let text = if quot {
                vec![self.lit("sıfıra bölme: "), Piece::Int(x), self.lit(" / 0")]
            } else {
                vec![self.lit("sıfıra bölme (kalan): "), Piece::Int(x), self.lit(" % 0")]
            };
            self.fail(Some(Cc::E), text, line);
        }
        // -1'e bölme ayrı: en küçük tam / -1 işlemcide kesme üretir.
        if !matches!(y, V::K(k) if k != -1) {
            self.a.alu_i(Alu::Cmp, O::R(R::Cx), -1);
            self.a.jcc(Cc::E, minus);
        }
        self.a.b(&[0x48, 0x99, 0x48, 0xf7, 0xf9]); // cqo ; idiv rcx
        self.a.test(R::Dx);
        self.a.jcc(Cc::E, exact);
        self.a.b(&[0x48, 0x31, 0xca]); // xor rdx, rcx (işaretler farklı mı)
        if quot {
            self.a.jcc(Cc::Ns, exact);
            self.a.b(&[0x48, 0xff, 0xc8]); // dec rax
        } else {
            let same = self.a.label();
            self.a.jcc(Cc::Ns, same);
            self.a.b(&[0x48, 0x31, 0xca, 0x48, 0x01, 0xca]); // xor rdx, rcx ; add rdx, rcx
            self.a.jmp(exact);
            self.a.bind(same);
            self.a.b(&[0x48, 0x31, 0xca]); // xor rdx, rcx (kalanı geri al)
        }
        self.a.bind(exact);
        self.a.jmp(done);
        self.a.bind(minus);
        if quot {
            self.a.b(&[0x48, 0xf7, 0xd8]); // neg rax
            let text = vec![self.lit("tam sayı taşması (bölme): "), Piece::Int(x), self.lit(" / "), Piece::Int(y)];
            self.fail(Some(Cc::O), text, line);
        } else {
            self.a.imm(R::Dx, 0);
        }
        self.a.bind(done);
        self.set(d, if quot { R::Ax } else { R::Dx });
    }

    /// `at`: parçaların değerleri (varsa) bu yerlerden okunur; soğuk yolda yazmaçlar çıktı kodunca bozulmadan saklanmıştır.
    pub fn write(&mut self, ps: &[Piece], at: &[Option<O>]) {
        for (i, p) in ps.iter().enumerate() {
            let at = at.get(i).copied().flatten();
            let mut fetch = |r: R, v: V| match at {
                Some(o) => self.a.get(r, o),
                None => self.get(r, v),
            };
            match p {
                Piece::Lit(k) => {
                    let n = self.texts[*k as usize].len();
                    self.a.lea(R::Si, self.strs[*k as usize]);
                    self.a.alu_i(Alu::Add, O::R(R::Si), 8);
                    self.a.imm(R::Dx, n as i64);
                    self.a.call(self.rt.write);
                }
                Piece::Int(v) => {
                    fetch(R::Ax, *v);
                    self.a.call(self.rt.int);
                }
                Piece::Float(v, f) | Piece::Nat(v, f) => {
                    fetch(R::Ax, *v);
                    self.a.lea_bss(R::Cx, HEAP + 8 * TEXT);
                    self.a.push(R::Cx);
                    self.a.push(R::Ax);
                    self.a.call(self.funcs[*f]);
                    self.a.alu_i(Alu::Add, O::R(R::Sp), 16);
                    self.a.mov(R::Si, R::Ax);
                    self.a.b(&[0x48, 0x8b, 0x16, 0x48, 0x83, 0xc6, 0x08]); // mov rdx, [rsi] ; add rsi, 8
                    self.a.call(self.rt.write);
                }
                Piece::Str(v) => {
                    fetch(R::Si, *v);
                    self.a.b(&[0x48, 0x8b, 0x16, 0x48, 0x83, 0xc6, 0x08]); // mov rdx, [rsi] ; add rsi, 8
                    self.a.call(self.rt.write);
                }
                Piece::Bool(v) => {
                    fetch(R::Ax, *v);
                    let (t, y) = (self.text("doğru".into()), self.text("yanlış".into()));
                    let no = self.a.label();
                    self.a.lea(R::Si, self.strs[t as usize]);
                    self.a.test(R::Ax);
                    self.a.jcc(Cc::Ne, no);
                    self.a.lea(R::Si, self.strs[y as usize]);
                    self.a.bind(no);
                    self.a.b(&[0x48, 0x8b, 0x16, 0x48, 0x83, 0xc6, 0x08]);
                    self.a.call(self.rt.write);
                }
            }
        }
    }

    /// Sanal makineninkiyle aynı ileti: başlık, kaynak satırı, çağrı yığını.
    fn panic(&mut self, c: &Cold, f: &Func) {
        let tail = self.panic_tail(c, f);
        if let Some((_, d, _, V::K(k))) = c.undo {
            let o = self.place(d);
            self.a.alu_i(Alu::Sub, o, k as i32);
        }
        // Yazmaçtaki değerler yığına: çıktı kodu yazmaçları bozar.
        let (mut at, mut depth) = (vec![None], self.frame);
        for p in &c.text {
            at.push(match p {
                Piece::Int(V::R(v)) | Piece::Str(V::R(v)) | Piece::Bool(V::R(v)) | Piece::Float(V::R(v), _) | Piece::Nat(V::R(v), _)
                    if matches!(self.place(*v), O::R(_)) =>
                {
                    let r = self.reg(R::Ax, V::R(*v));
                    self.a.push(r);
                    depth += 8;
                    Some(O::M(R::Bp, -depth))
                }
                _ => None,
            });
        }
        self.a.imm(R::Di, 1);
        self.a.call(self.rt.flush);
        self.a.store_bss_i(FAILED, 1);
        // Ana program görevde çalışmaz.
        let task = self.p.tasks.is_some() && !f.is_main;
        let head = self.lit("panik: ");
        let (silent, inside) = (self.a.label(), self.a.label());
        if task {
            self.in_task();
            self.a.jcc(Cc::Ne, silent);
        }
        self.write(&[head], &[]);
        self.a.bind(silent);
        self.write(&c.text, &at[1..]);
        if task {
            self.in_task();
            self.a.jcc(Cc::Ne, inside);
        }
        let tail = self.lit(tail);
        self.write(&[tail], &[]);
        self.a.jmp(if f.is_main { self.rt.die } else { self.rt.trace });
        self.a.bind(inside);
        if task {
            let own = self.lit(format!(" ({}", self.short_line(f, c.line).trim_start_matches(" ← ")));
            self.write(&[own], &[]);
            self.a.jmp(self.rt.trace_task);
        }
    }
}
