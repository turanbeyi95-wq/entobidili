//! ELF64 yazıcı: bir kod bölümü, bir sıfır dolu veri bölümü. Linux programı `ET_DYN`dir: adresi her açılışta işletim sistemi seçer (ASLR),
//! kodda ve veride mutlak adres yoktur. Çekirdek (`--çekirdek`) sabit adrese yüklenir (`ET_EXEC`). Bölüm başlıkları yalnız sembol
//! tablosu için yazılır (gdb, objdump ve perf fonksiyon adını görsün); yükleme onlara bakmaz.

/// Kod dosyada ve bellekte bu uzaklıktan başlar (ELF başlığı + üç program başlığı, 16'ya yuvarlı).
pub const CODE_OFF: u64 = 240;
/// Kodun ve sıfır dolu verinin yeri.
#[derive(Clone, Copy)]
pub struct Layout {
    pub base: u64,
    /// İlk komutun adresi.
    pub code: u64,
    pub bss: u64,
    /// İçe aktarma bölümünün adresi (Windows, `pe.rs`).
    pub iat: u64,
    /// Başlangıç noktasının kod içindeki yeri.
    pub entry: u64,
    /// arm64 mü? Oranın çekirdeğinde sayfa 64 KB olabilir.
    pub arm: bool,
    /// Koşullu atlamalar uzun menzilli yazılır (arm64).
    pub far: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Layout { base: 0, code: CODE_OFF, bss: 0, iat: 0, entry: 0, arm: false, far: false }
    }
}

impl Layout {
    /// Dosyadaki bölüm hizası.
    fn page(&self) -> u64 {
        if self.arm { 1 << 16 } else { 4096 }
    }

    /// Kodun boyu belli oldu: veri ardındaki sayfada başlar. Uzağa konsa Linux programın tamamını 2 MB'a hizalar, adresin rastgele
    /// seçilen bitlerinden dokuzu gider (ölçüldü: öneri 045, §7).
    pub fn sized(self, code: usize) -> Layout {
        Layout { bss: (self.code + code as u64).next_multiple_of(self.page()), ..self }
    }
}

pub struct Sym {
    pub name: String,
    /// Kod içindeki konum ve boy.
    pub at: usize,
    pub size: usize,
}

struct Out(Vec<u8>);

impl Out {
    fn n(&mut self, v: u64, bytes: usize) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes()[..bytes]);
        self
    }
}

pub fn write(code: &[u8], bss_size: u64, syms: &[Sym], at: Layout) -> Vec<u8> {
    let (base, bss) = (at.base, at.bss);
    let code_end = CODE_OFF + code.len() as u64;
    let mut strtab = vec![0u8];
    let mut symtab = Out(vec![0; 24]);
    for s in syms {
        symtab.n(strtab.len() as u64, 4).n(2, 1).n(0, 1).n(1, 2); // STB_LOCAL, STT_FUNC, .text
        symtab.n(base + CODE_OFF + s.at as u64, 8).n(s.size as u64, 8);
        strtab.extend_from_slice(s.name.as_bytes());
        strtab.push(0);
    }
    let shstr = b"\0.text\0.symtab\0.strtab\0.shstrtab\0";
    let sym_off = code_end.next_multiple_of(8);
    let str_off = sym_off + symtab.0.len() as u64;
    let shstr_off = str_off + strtab.len() as u64;
    let sh_off = (shstr_off + shstr.len() as u64).next_multiple_of(8);

    let mut o = Out(Vec::new());
    o.0.extend_from_slice(b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0");
    let (machine, align) = (if at.arm { 183 } else { 62 }, at.page());
    o.n(if base == 0 { 3 } else { 2 }, 2).n(machine, 2).n(1, 4).n(base + CODE_OFF + at.entry, 8).n(64, 8).n(sh_off, 8);
    o.n(0, 4).n(64, 2).n(56, 2).n(3, 2).n(64, 2).n(5, 2).n(4, 2);
    // PT_LOAD: başlık + kod, okunur ve çalışır.
    o.n(1, 4).n(5, 4).n(0, 8).n(base, 8).n(base, 8).n(code_end, 8).n(code_end, 8).n(align, 8);
    // PT_LOAD: sıfır dolu veri, okunur ve yazılır.
    o.n(1, 4).n(6, 4).n(0, 8).n(bss, 8).n(bss, 8).n(0, 8).n(bss_size, 8).n(align, 8);
    // PT_GNU_STACK: yığın çalıştırılamaz.
    o.n(0x6474_e551, 4).n(6, 4).n(0, 8).n(0, 8).n(0, 8).n(0, 8).n(0, 8).n(16, 8);
    o.0.resize(CODE_OFF as usize, 0);
    o.0.extend_from_slice(code);
    o.0.resize(sym_off as usize, 0);
    o.0.extend_from_slice(&symtab.0);
    o.0.extend_from_slice(&strtab);
    o.0.extend_from_slice(shstr);
    o.0.resize(sh_off as usize, 0);
    o.0.resize(sh_off as usize + 64, 0);
    let mut sh = |name, ty, flags, addr, off, size, link, info, align, ent| {
        o.n(name, 4).n(ty, 4).n(flags, 8).n(addr, 8).n(off, 8).n(size, 8).n(link, 4).n(info, 4).n(align, 8).n(ent, 8);
    };
    sh(1, 1, 6, base + CODE_OFF, CODE_OFF, code.len() as u64, 0, 0, 16, 0);
    sh(7, 2, 0, 0, sym_off, symtab.0.len() as u64, 3, syms.len() as u64 + 1, 8, 24);
    sh(15, 3, 0, 0, str_off, strtab.len() as u64, 0, 0, 1, 0);
    sh(23, 3, 0, 0, shstr_off, shstr.len() as u64, 0, 0, 1, 0);
    o.0
}
