//! İşletim sistemsiz program (öneri 016, `entobi derle --çekirdek`): açılış kodu, işlemci hataları, seri kapı ve ekran çıktısı.
//!
//! Bellek düzeni, 1 MB'tan başlayarak: kod, sıfır dolu veri, sayfa tabloları, yığın, boş bellek. İlk 4 GB bire bir eşlenir (2 MB'lık
//! sayfalar); ilk 2 MB 4 KB'lık sayfalardadır ve ilk sayfa eşlenmez: 0 adresine erişim panik olur. Kesmeler hep kapalıdır.

use super::ara::{Lower, Op, V};
use super::deger::{BUSY, SEED};
use super::elf::{CODE_OFF, Layout};
use super::uret::{BUF, FAILED, Gen, HEAP, POS, TTY};
use super::x86::{Alu, Asm, Cc, Label, O, R};
use crate::hata::{Diagnostic, Span};
use crate::kutuphane::imzalar::Native;
use crate::tip::{E, Num};

pub const BASE: u64 = 0x10_0000;
/// Yığının olağan boyu.
pub const STACK: i64 = 8 << 20;
/// PML4, PDPT, dört PD, ilk 2 MB'ın tablosu.
const TABLES: u32 = 7 * 4096;
const HEADER: usize = 32;
/// Kullanılan en çok bellek (KB, 1 MB'ın üstünde): 3 GB'ın ardı aygıtlarındır.
const MAX_KB: u32 = (3 << 20) - 1024;
/// Seri kapı.
const COM1: u16 = 0x3f8;
/// QEMU'nun `isa-debug-exit` aygıtı; yalnız denetim kipinde (`ENTOBI_YEREL_DENETIM=1`) yazılır, sınama çıkış kodunu görsün.
const DEBUG_EXIT: u16 = 0xf4;

/// İşlemci hatalarının adları, sıra numarasıyla.
const FAULTS: [&str; 32] = {
    let mut t = ["bilinmeyen"; 32];
    t[0] = "sıfıra bölme";
    t[1] = "adım kesmesi";
    t[2] = "donanım uyarısı";
    t[3] = "durma noktası";
    t[4] = "taşma";
    t[5] = "sınır dışı";
    t[6] = "işlemcinin tanımadığı komut";
    t[7] = "ondalık birimi kapalı";
    t[8] = "hata işlenirken ikinci hata";
    t[10] = "geçersiz görev bölütü";
    t[11] = "olmayan bölüt";
    t[12] = "yığın bölütü";
    t[13] = "koruma ihlali";
    t[14] = "eşlenmemiş ya da korunan adrese erişim";
    t[16] = "ondalık hesap";
    t[17] = "hizasız erişim";
    t[18] = "donanım arızası";
    t[19] = "ondalık hesap";
    t
};
/// Hata kodu yığına konan hatalar.
const WITH_CODE: [usize; 10] = [8, 10, 11, 12, 13, 14, 17, 21, 29, 30];

/// İşletim sistemi isteyen yerleşikler.
fn needs_os(n: Native) -> bool {
    use Native::*;
    matches!(n, Oku | Rastgele | RastgeleOndalik | GercekRastgele | Simdi | Sayac | Uyu | Argumanlar | GorevBaslat)
        || matches!(n, DosyaOku | DosyaYaz | DosyaBaytOku | DosyaBaytYaz | DosyaEkle | DosyaYazGuvenli | DosyaVarMi | DosyaEsle)
        || matches!(n, DosyaBilgisi | KlasorOku | KlasorAc | YolSil | AgacSil | YolTasi)
        || matches!(n, UcBaglan | UcOku | UcYaz | UcIsi | UcKokIste)
        || matches!(n, DosyaAc | DosyaParcaOku | DosyaParcaYaz | DosyaIsi | DosyaKapat)
        || matches!(n, AgDinle | AgPort | AgBekle | AgYanitla | AgMetin | AgGovde | AgBoy)
}

fn port_num(n: Native) -> Num {
    match n {
        Native::KapiOku8 | Native::KapiYaz8 => Num::U8,
        Native::KapiOku16 | Native::KapiYaz16 => Num::U16,
        _ => Num::U32,
    }
}

impl Lower<'_> {
    /// Yerleşik bu hedefte var mı? Yoksa Y002.
    pub fn check_target(&mut self, n: Native, sp: Span) -> bool {
        let ports = crate::guvensiz::is_port(n);
        let name = if n == Native::GorevBaslat { "başlat" } else { n.name() };
        let d = if self.kernel && needs_os(n) {
            Diagnostic::error("Y002", format!("'{name}' çekirdekte yok: işletim sistemi ister"), sp).note(
                "'--çekirdek' ile derlenen programın altında işletim sistemi yoktur; dosya, ağ, saat, görev ve klavye girişi de yoktur",
            )
        } else if ports && !self.kernel {
            Diagnostic::error("Y002", format!("'{name}' yalnız çekirdekte çalışır"), sp)
                .note("işletim sistemi, programların giriş/çıkış kapılarına erişmesine izin vermez")
                .suggest("entobi derle --çekirdek program.ent")
        } else {
            return true;
        };
        self.errors.push((self.f.source, d));
        false
    }

    pub fn port_native(&mut self, n: Native, args: &[E]) -> V {
        let w = port_num(n);
        if args.len() == 1 {
            let (p, d) = (self.expr(&args[0]), self.tmp());
            self.put(Op::PortIn(d, p, w));
            return V::R(d);
        }
        let (p, v) = (self.operand(&args[0], &[&args[1]]), self.expr(&args[1]));
        self.put(Op::PortOut(p, v, w));
        V::K(0)
    }
}

/// Kod boyu bilinince yerleşim: veri kodun hemen ardındaki sayfada başlar.
pub fn layout(code: usize) -> Layout {
    Layout { base: BASE, bss: (BASE + CODE_OFF + code as u64).next_multiple_of(4096), entry: HEADER as u64 }
}

/// Verinin toplam boyu: program verisi, sayfa tabloları, yığın.
pub fn data_size(bss: u32, stack: i64) -> u64 {
    (bss.next_multiple_of(4096) + TABLES) as u64 + stack as u64
}

impl Gen<'_> {
    /// Multiboot 1 başlığı, 32 bit giriş, 64 bit kipe geçiş, işlemci hataları; sonra ana programlar.
    pub fn kernel_start(&mut self, bss: u32, code: usize) {
        let at = self.a.at;
        let head = (at.base + CODE_OFF) as u32;
        let tables = at.bss as u32 + bss.next_multiple_of(4096);
        let stack = tables + TABLES;
        let free = (at.bss + data_size(bss, self.stack)) as u32;
        let flags = 0x1_0002u32; // bellek bilgisi istenir; yükleme adresleri başlıktadır
        let magic = 0x1bad_b002u32;
        for w in [magic, flags, 0u32.wrapping_sub(magic).wrapping_sub(flags), head, at.base as u32, head + code as u32, free, head + 32] {
            self.a.b(&w.to_le_bytes());
        }
        let long = self.a.label();
        self.enter_long_mode(at, tables, stack, free, long);
        self.a.bind(long);
        self.a.b(&[0x66, 0xb8, 0x10, 0x00]); // mov ax, 16
        self.a.b(&[0x8e, 0xd8, 0x8e, 0xc0, 0x8e, 0xd0, 0x8e, 0xe0, 0x8e, 0xe8]); // mov ds/es/ss/fs/gs, ax
        self.a.imm(R::Sp, free as i64);
        self.a.b(&[0xdb, 0xe3]); // fninit
        let idt = self.a.label();
        self.a.lea(R::Ax, idt);
        self.a.b(&[0x0f, 0x01, 0x18]); // lidt [rax]
        self.a.b(&[0x31, 0xed]); // xor ebp, ebp: rbp zincirinin sonu
        self.a.store_bss_i(TTY, 1);
        if self.p.seed {
            // Harita özetinin tohumu: saldırgana karşı değil, yalnız her açılışta farklı olsun diye.
            self.a.b(&[0x0f, 0x31, 0x48, 0xc1, 0xe2, 0x20, 0x48, 0x09, 0xd0]); // rdtsc ; shl rdx, 32 ; or rax, rdx
            for i in 0..3 {
                self.a.store_bss(HEAP + 8 * (SEED + i), R::Ax);
                self.a.b(&[0x48, 0x69, 0xc0, 0x6d, 0x4e, 0xc6, 0x41]); // imul rax, rax, 0x41c64e6d
                self.a.b(&[0x48, 0xff, 0xc0]); // inc rax
            }
        }
        for f in self.p.console.iter().flat_map(|c| &c.1) {
            self.a.b(&[0x41, 0xbf, 1, 0, 0, 0]); // mov r15d, 1
            self.a.call(self.funcs[*f]);
        }
        self.mains();
        self.faults(idt);
    }

    /// 32 bit kipte koşar: veriyi sıfırlar, belleğin sonunu öğrenir, sayfa tablolarını kurar, `long`a 64 bit kipte atlar.
    fn enter_long_mode(&mut self, at: Layout, tables: u32, stack: u32, free: u32, long: Label) {
        let a = &mut self.a;
        let put = |a: &mut Asm, code: &[u8], v: u32| {
            a.b(code);
            a.b(&v.to_le_bytes());
        };
        // mov dword [adres], değer
        let set = |a: &mut Asm, to: u32, v: u32| {
            a.b(&[0xc7, 0x05]);
            a.b(&to.to_le_bytes());
            a.b(&v.to_le_bytes());
        };
        let bss = at.bss as u32;
        a.b(&[0xfa, 0xfc]); // cli ; cld
        put(a, &[0x3d], 0x2bad_b002); // cmp eax, Multiboot imzası
        let stop = a.here();
        a.jcc(Cc::Ne, stop);
        put(a, &[0xbf], bss); // mov edi, veri
        put(a, &[0xb9], (stack - bss) / 4); // mov ecx, sözcük sayısı
        a.b(&[0x31, 0xc0, 0xf3, 0xab]); // xor eax, eax ; rep stosd
        put(a, &[0xbc], free); // mov esp, yığının üstü
        put(a, &[0xb8], 0x8000_0001); // mov eax, genişletilmiş özellikler
        a.b(&[0x53, 0x0f, 0xa2, 0x5b]); // push ebx ; cpuid ; pop ebx
        put(a, &[0xf7, 0xc2], 1 << 29); // test edx, 64 bit kip
        let (ok, text) = (a.label(), a.label());
        a.jcc(Cc::Ne, ok);
        // İşlemci 64 bit değil: ekrana yazıp durur (harf tablosu henüz yok, yalnız ASCII).
        a.b(&[0xbe]); // mov esi, metin
        a.abs(text);
        put(a, &[0xbf], 0xb_8000); // mov edi, ekran
        a.b(&[0xb4, 0x4f]); // mov ah, beyaz üstüne kırmızı
        let next = a.here();
        a.b(&[0xac, 0x84, 0xc0]); // lodsb ; test al, al
        let halt = a.here();
        a.jcc(Cc::E, halt);
        a.b(&[0x66, 0xab]); // stosw
        a.jmp(next);
        a.bind(text);
        a.b(b"Entobi: bu bilgisayar 64 bit program calistiramaz\0");
        a.bind(ok);
        // Boş belleğin başı ve sonu, ayırıcının sıradaki parçasıdır (`deger.rs`). Bilgi yoksa son 0 kalır: ilk ayırma "bellek yetmedi".
        set(a, bss + HEAP + 64 * 8, free);
        a.b(&[0xf6, 0x03, 0x01]); // test byte [ebx], 1
        let (no_info, fits) = (a.label(), a.label());
        a.jcc(Cc::E, no_info);
        a.b(&[0x8b, 0x43, 0x08]); // mov eax, [ebx+8]: 1 MB'ın üstündeki bitişik bellek (KB)
        put(a, &[0x3d], MAX_KB); // cmp eax, en çok
        a.jcc(Cc::Be, fits);
        put(a, &[0xb8], MAX_KB); // mov eax, en çok
        a.bind(fits);
        a.b(&[0xc1, 0xe0, 0x0a]); // shl eax, 10
        put(a, &[0x05], 0x10_0000); // add eax, 1 MB
        put(a, &[0xa3], bss + HEAP + 65 * 8); // mov [son], eax
        a.bind(no_info);
        // Dört PD: 2 MB'lık 2048 sayfa. Sonra ilk 2 MB'ın 4 KB'lık sayfaları, 1'den başlayarak.
        for (to, first, count, step) in [(tables + 0x2000, 0x83, 2048, 0x20_0000), (tables + 0x6008, 0x1003, 511, 0x1000)] {
            put(a, &[0xbf], to); // mov edi, tablo
            put(a, &[0xb8], first); // mov eax, ilk girdi
            put(a, &[0xb9], count); // mov ecx, sayı
            let top = a.here();
            a.b(&[0x89, 0x07, 0x83, 0xc7, 0x08]); // mov [edi], eax ; add edi, 8
            put(a, &[0x05], step); // add eax, adım
            a.b(&[0x49]); // dec ecx
            a.jcc(Cc::Ne, top);
        }
        set(a, tables + 0x2000, tables + 0x6003);
        for i in 0..4 {
            set(a, tables + 0x1000 + 8 * i, tables + 0x2003 + 0x1000 * i);
        }
        set(a, tables, tables + 0x1003);
        a.b(&[0x0f, 0x20, 0xe0]); // mov eax, cr4
        put(a, &[0x0d], 0x620); // or eax, PAE | OSFXSR | OSXMMEXCPT
        a.b(&[0x0f, 0x22, 0xe0]); // mov cr4, eax
        put(a, &[0xb8], tables); // mov eax, tablolar
        a.b(&[0x0f, 0x22, 0xd8]); // mov cr3, eax
        put(a, &[0xb9], 0xc000_0080); // mov ecx, EFER
        a.b(&[0x0f, 0x32]); // rdmsr
        put(a, &[0x0d], 0x100); // or eax, LME
        a.b(&[0x0f, 0x30]); // wrmsr
        a.b(&[0x0f, 0x20, 0xc0]); // mov eax, cr0
        put(a, &[0x25], !0xc); // and eax, ~(EM | TS)
        put(a, &[0x0d], 0x8001_0002); // or eax, PG | WP | MP
        a.b(&[0x0f, 0x22, 0xc0]); // mov cr0, eax
        let (gdt, gdtr) = (a.label(), a.label());
        a.b(&[0x0f, 0x01, 0x15]); // lgdt [gdtr]
        a.abs(gdtr);
        a.b(&[0xea]); // jmp 8:long
        a.abs(long);
        a.b(&[8, 0]);
        a.b(&vec![0; a.buf.len().next_multiple_of(8) - a.buf.len()]);
        a.bind(gdt);
        for d in [0u64, 0x00af_9a00_0000_ffff, 0x00cf_9200_0000_ffff] {
            a.b(&d.to_le_bytes());
        }
        a.bind(gdtr);
        a.b(&23u16.to_le_bytes());
        a.abs(gdt);
        a.b(&[0; 4]);
    }

    /// Kesme tablosu ve işlemci hatalarının ortak sonu: adıyla panik.
    fn faults(&mut self, idt: Label) {
        let (common, names) = (self.a.label(), self.a.label());
        let mut stubs = Vec::new();
        for i in 0..FAULTS.len() {
            stubs.push(self.a.here());
            if !WITH_CODE.contains(&i) {
                self.a.b(&[0x6a, 0]); // push 0
            }
            self.a.b(&[0x6a, i as u8]); // push sıra
            self.a.jmp(common);
        }
        self.a.bind(common);
        self.a.b(&[0xfc]); // cld
        self.a.b(&[0x0f, 0x20, 0xd0]); // mov rax, cr2
        self.a.push(R::Ax);
        self.a.imm(R::Di, 1);
        self.a.call(self.rt.flush);
        self.a.store_bss_i(FAILED, 1);
        let head = self.lit("panik: işlemci hatası: ");
        self.write(&[head], &[]);
        self.a.load(R::Cx, R::Sp, 8);
        self.a.lea(R::Si, names);
        self.a.b(&[0x8b, 0x34, 0x8e]); // mov esi, [rsi+4*rcx]
        self.a.b(&[0x48, 0x8b, 0x16, 0x48, 0x83, 0xc6, 0x08]); // mov rdx, [rsi] ; add rsi, 8
        self.a.call(self.rt.write);
        let plain = self.a.label();
        self.a.load(R::Cx, R::Sp, 8);
        self.a.alu_i(Alu::Cmp, O::R(R::Cx), 14);
        self.a.jcc(Cc::Ne, plain);
        let text = self.lit(" (adres ");
        self.write(&[text], &[]);
        self.a.load(R::Ax, R::Sp, 0);
        self.a.call(self.rt.int);
        let text = self.lit(")");
        self.write(&[text], &[]);
        self.a.bind(plain);
        let text = self.lit("\nçağrı yığını (en son çağrı en üstte):\n");
        self.write(&[text], &[]);
        self.a.jmp(self.rt.trace);
        self.a.bind(names);
        for n in FAULTS {
            let k = self.text(n.into());
            self.a.abs(self.strs[k as usize]);
        }
        // Tablo: sınır ve adres, sonra girdiler (kod bölütü 8, kesme kapısı).
        self.a.b(&vec![0; self.a.buf.len().next_multiple_of(8) - self.a.buf.len()]);
        self.a.bind(idt);
        self.a.b(&(16 * FAULTS.len() as u16 - 1).to_le_bytes());
        let table = self.a.label();
        self.a.abs(table);
        self.a.b(&[0; 4]);
        self.a.bind(table);
        for s in stubs {
            let to = (self.a.at.base + CODE_OFF) as u32 + self.a.addr(s) as u32;
            self.a.b(&(to as u16).to_le_bytes());
            self.a.b(&[8, 0, 0, 0x8e]);
            self.a.b(&(to >> 16).to_le_bytes());
            self.a.b(&[0; 6]);
        }
    }

    /// Tamponu ekrana ve seri kapıya verir (`standart/ekran.ent`, `bas(dilim<bayt>)`).
    pub fn kernel_flush(&mut self) {
        let (done, again) = (self.a.label(), self.a.label());
        self.a.load_bss(R::Ax, POS);
        self.a.test(R::Ax);
        self.a.jcc(Cc::E, done);
        self.a.store_bss_i(POS, 0);
        self.a.lea_bss(R::Si, BUF);
        self.a.cmp_bss_0(HEAP + 8 * BUSY);
        self.a.jcc(Cc::Ne, again);
        self.a.store_bss_i(HEAP + 8 * BUSY, 1);
        // Çağrı derinliği yalnız ekran koduna sayılır: yığın taşması iletisi de yazılabilsin (yığında payı vardır).
        self.a.b(&[0x41, 0x57]); // push r15
        self.a.b(&[0x41, 0xbf, 1, 0, 0, 0]); // mov r15d, 1
        // Dizi üç sözcüktür: adres, uzunluk, kapasite. Argümanlar: dizinin adresi, dilimin başı ve boyu.
        self.a.push(R::Ax);
        self.a.push(R::Ax);
        self.a.push(R::Si);
        self.a.mov(R::Cx, R::Sp);
        self.a.push(R::Ax);
        self.a.b(&[0x6a, 0]); // push 0
        self.a.push(R::Cx);
        let print = self.p.console.as_ref().expect("iç hata: ekran yok").0;
        self.a.call(self.funcs[print]);
        self.a.alu_i(Alu::Add, O::R(R::Sp), 48);
        self.a.b(&[0x41, 0x5f]); // pop r15
        self.a.store_bss_i(HEAP + 8 * BUSY, 0);
        self.a.ret();
        // Ekran kodunun kendisi panikledi: ileti yalnız seri kapıya.
        self.a.bind(again);
        self.a.mov(R::Cx, R::Ax);
        self.a.b(&[0x66, 0xba]); // mov dx, COM1
        self.a.b(&COM1.to_le_bytes());
        self.a.b(&[0xf3, 0x6e]); // rep outsb
        self.a.bind(done);
        self.a.ret();
    }

    /// Programın sonu; çıkış kodu rdi. Kesmeler kapalı olduğu için makine burada durur.
    pub fn kernel_stop(&mut self) {
        if super::check_mode() {
            self.a.b(&[0x66, 0xba]); // mov dx, kapı
            self.a.b(&DEBUG_EXIT.to_le_bytes());
            self.a.b(&[0x89, 0xf8, 0xef]); // mov eax, edi ; out dx, eax
        }
        self.a.b(&[0xfa, 0xf4, 0xeb, 0xfd]); // cli ; hlt ; jmp $-1
    }

    /// `in` ve `out`: kapı rdx'te, değer rax'ta.
    pub fn port_in(&mut self, n: Num) {
        let code: &[u8] = match n {
            Num::U8 => &[0xec, 0x0f, 0xb6, 0xc0], // in al, dx ; movzx eax, al
            Num::U16 => &[0x66, 0xed, 0x0f, 0xb7, 0xc0],
            _ => &[0xed], // üst yarı sıfırlanır
        };
        self.a.b(code);
    }

    pub fn port_out(&mut self, n: Num) {
        let code: &[u8] = match n {
            Num::U8 => &[0xee],
            Num::U16 => &[0x66, 0xef],
            _ => &[0xef],
        };
        self.a.b(code);
    }
}
