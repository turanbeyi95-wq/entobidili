//! Windows program dosyası (PE32+, x86-64): kod, içe aktarma tablosu, sıfır dolu veri (öneri 045).
//!
//! Alanların kuralları: Microsoft "PE Format". Programın adresini Windows seçer (ASLR): kodda ve veride mutlak adres yoktur, `.reloc`
//! bölümü düzeltilecek yer olmadığını söyler. Yığını Windows ayırır (B39): boyu başlığa yazılır, yalnız ilk sayfası baştan açılır,
//! gerisini dokunuldukça koruma sayfası açar.

use super::elf::Layout;

/// Yeğlenen adres; 4 GB'ın üstü, yükleyicinin geniş aralıktan seçmesini sağlar (`HIGH_ENTROPY_VA`).
const BASE: u64 = 0x1_4000_0000;
/// Bölümlerin bellekteki ve dosyadaki hizası.
const PAGE: u64 = 4096;
const SECTOR: u64 = 512;
/// Başlıklar bir sayfaya sığar; kod ondan sonra başlar.
const CODE: u64 = BASE + PAGE;

/// Windows işlevleri, kütüphane kütüphane. `Func` sırası tablodaki sıradır.
macro_rules! imports {
    ($($dll:literal: $($name:ident)*;)*) => {
        // Adlar Windows'taki gibidir.
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Func { $($($name),*),* }

        impl Func {
            /// (kütüphane, işlev)
            pub fn name(self) -> (&'static str, &'static str) {
                match self { $($(Func::$name => ($dll, stringify!($name))),*),* }
            }
        }
    };
}

imports! {
    "api-ms-win-core-synch-l1-2-0.dll": WaitOnAddress WakeByAddressSingle;
    "bcryptprimitives.dll": ProcessPrng;
    "crypt32.dll": CertAddEncodedCertificateToStore CertCloseStore CertEnumCertificatesInStore CertFreeCertificateChain
        CertFreeCertificateContext CertGetCertificateChain CertOpenStore CertOpenSystemStoreW CryptBinaryToStringA;
    "iphlpapi.dll": GetNetworkParams;
    "kernel32.dll": CancelIoEx CloseHandle CreateDirectoryW CreateEventW CreateFileMappingW CreateFileW CreateJobObjectW CreateNamedPipeW
        CreateProcessW CreateThread CreateWaitableTimerExW DeleteFileW DuplicateHandle ExitProcess ExitThread FindClose FindFirstFileW
        FlushConsoleInputBuffer FlushFileBuffers FreeEnvironmentStringsW GetCommandLineW GetConsoleMode GetConsoleProcessList
        GetCurrentThreadId GetEnvironmentStringsW GetExitCodeProcess GetFileAttributesW GetFileInformationByHandle
        GetFileInformationByHandleEx GetFullPathNameW GetHandleInformation GetLastError GetOverlappedResult GetStdHandle
        GetSystemTimePreciseAsFileTime InitializeProcThreadAttributeList LockFileEx MapViewOfFile MoveFileExW PeekNamedPipe
        QueryPerformanceCounter QueryPerformanceFrequency ReOpenFile ReadConsoleW ReadFile RemoveDirectoryW ResetEvent SetFileAttributesW
        SetFileInformationByHandle SetHandleInformation SetInformationJobObject SetWaitableTimer Sleep TerminateJobObject UnlockFileEx
        UpdateProcThreadAttribute VirtualAlloc VirtualFree WaitForMultipleObjects WaitForSingleObject WriteConsoleW WriteFile;
    "ntdll.dll": NtCreateFile RtlNtStatusToDosError;
    "ws2_32.dll": WSAGetLastError WSAPoll WSASocketW WSAStartup accept bind closesocket connect getsockname getsockopt ioctlsocket listen recv
        select send setsockopt shutdown;
}

/// İçe aktarma bölümü. Bellekteki düzeni yerinden bağımsızdır: önce adres tablosu (IAT), böylece işlevin yeri yalnız sırasına bağlıdır.
pub struct Imports {
    /// Kütüphane kütüphane, her grubun ardında boş bir sözcük.
    funcs: Vec<Func>,
}

impl Imports {
    pub fn new(mut funcs: Vec<Func>) -> Self {
        funcs.sort_by_key(|f| f.name());
        funcs.dedup();
        Imports { funcs }
    }

    /// Kütüphaneler ve her birinin işlevleri.
    fn groups(&self) -> impl Iterator<Item = &[Func]> {
        self.funcs.chunk_by(|a, b| a.name().0 == b.name().0)
    }

    /// İşlevin adresinin tutulduğu sözcüğün bölüm içindeki yeri.
    pub fn slot(&self, f: Func) -> u32 {
        let i = self.funcs.iter().position(|x| *x == f).expect("iç hata: içe aktarılmamış işlev");
        let before = self.groups().take_while(|g| g[0].name().0 != f.name().0).count();
        8 * (i + before) as u32
    }

    /// Bölümün baytları; `rva`: bölümün tabana uzaklığı. Sonuç: baytlar, tanım tablosunun yeri ve boyu, adres tablosunun boyu.
    fn bytes(&self, rva: u64) -> (Vec<u8>, u64, u64, u64) {
        let groups: Vec<&[Func]> = self.groups().collect();
        let iat = 8 * (self.funcs.len() + groups.len()) as u64;
        // IAT, aynı içerikli ILT, tanımlar, adlar.
        let (ilt, dirs) = (iat, 2 * iat);
        let names = dirs + 20 * (groups.len() as u64 + 1);
        let mut text: Vec<u8> = Vec::new();
        let (mut table, mut dir) = (Vec::new(), Vec::new());
        for g in &groups {
            let at = table.len() as u64;
            for f in *g {
                table.extend((rva + names + text.len() as u64).to_le_bytes());
                // İpucu (sıra tahmini) sıfır, ad, sıfır; çift adrese yuvarlı.
                text.extend([0, 0]);
                text.extend(f.name().1.bytes().chain([0]));
                text.resize(text.len().next_multiple_of(2), 0);
            }
            table.extend([0; 8]);
            for v in [rva + ilt + at, 0, 0, rva + names + text.len() as u64, rva + at] {
                dir.extend((v as u32).to_le_bytes());
            }
            text.extend(g[0].name().0.bytes().chain([0]));
            text.resize(text.len().next_multiple_of(2), 0);
        }
        dir.extend([0; 20]);
        let size = dir.len() as u64;
        ([table.clone(), table, dir, text].concat(), dirs, size, iat)
    }

    fn len(&self) -> u64 {
        self.bytes(0).0.len() as u64
    }
}

/// Bölümlerin adresleri, kodun boyuna göre: kod, içe aktarma, sıfır dolu veri.
pub fn layout(code: usize, imports: &Imports) -> Layout {
    let iat = (CODE + code as u64).next_multiple_of(PAGE);
    Layout { code: CODE, bss: (iat + imports.len()).next_multiple_of(PAGE), iat, ..Layout::default() }
}

/// `entry`: başlangıcın kod içindeki yeri `at.entry`; `stack`: yığının ayrılacak boyu.
pub fn write(code: &[u8], imports: &Imports, bss_size: u64, at: Layout, stack: u64) -> Vec<u8> {
    let rva = |a: u64| a - BASE;
    let (table, dirs, dirs_size, iat_size) = imports.bytes(rva(at.iat));
    let file = |n: u64| n.next_multiple_of(SECTOR);
    let (head, code_file, table_file) = (2 * SECTOR, file(code.len() as u64), file(table.len() as u64));
    // Tek blok: sayfası kodun başı, boyu 12, iki dolgu satırı (IMAGE_REL_BASED_ABSOLUTE: yükleyici atlar).
    let fixes: Vec<u8> = [rva(at.code) as u32, 12, 0].iter().flat_map(|w| w.to_le_bytes()).collect();
    let fixes_at = (at.bss + bss_size).next_multiple_of(PAGE);
    let mut o: Vec<u8> = Vec::new();
    let mut n = |v: u64, bytes: usize| o.extend(&v.to_le_bytes()[..bytes]);

    // DOS başlığı: yalnız imzası ve yeni başlığın yeri okunur; ardında eski sistemde ileti yazıp çıkan küçük program.
    const DOS: &[u8] = b"\x0e\x1f\xba\x0e\x00\xb4\x09\xcd\x21\xb8\x01\x4c\xcd\x21Bu program 64 bit Windows ister.\r\n$";
    let pe = (64 + DOS.len() as u64).next_multiple_of(8);
    let words = [0x5a4d, 0x90, 3, 0, 4, 0, 0xffff, 0, 0xb8, 0, 0, 0, 0x40, 0];
    words.iter().for_each(|w| n(*w, 2));
    (0..16).for_each(|_| n(0, 2));
    n(pe, 4);
    DOS.iter().for_each(|b| n(*b as u64, 1));
    (64 + DOS.len() as u64..pe).for_each(|_| n(0, 1));

    // COFF başlığı. Özellikler: EXECUTABLE_IMAGE, LARGE_ADDRESS_AWARE. Tarih sıfır: aynı kaynak aynı baytlar.
    n(0x4550, 4);
    n(0x8664, 2);
    n(4, 2);
    (0..3).for_each(|_| n(0, 4));
    n(112 + 16 * 8, 2);
    n(0x0002 | 0x0020, 2);

    // Seçmeli başlık (PE32+).
    n(0x20b, 2);
    n(0, 2);
    n(code_file, 4);
    n(table_file + SECTOR, 4);
    n(bss_size, 4);
    n(rva(at.code) + at.entry, 4);
    n(rva(at.code), 4);
    n(BASE, 8);
    n(PAGE, 4);
    n(SECTOR, 4);
    // İşletim sistemi, program, altsistem sürümü. Program Windows 10 ister ama 10.0 yazılmaz: yükleyici o dosyayı 0xC000007B ile
    // geri çevirdi (ölçüldü: Windows 10 22H2); bağlayıcılar da 6.0 yazar.
    for v in [6, 0, 0, 0, 6, 0] {
        n(v, 2);
    }
    n(0, 4);
    n(rva(fixes_at) + PAGE, 4);
    n(head, 4);
    n(0, 4);
    n(3, 2); // konsol programı
    n(0x0020 | 0x0040 | 0x0100 | 0x8000, 2); // HIGH_ENTROPY_VA, DYNAMIC_BASE, NX_COMPAT, TERMINAL_SERVER_AWARE
    n(stack, 8);
    n(PAGE, 8);
    n(1 << 20, 8);
    n(PAGE, 8);
    n(0, 4);
    n(16, 4);
    for i in 0..16 {
        let (a, size) = match i {
            1 => (rva(at.iat) + dirs, dirs_size),
            5 => (rva(fixes_at), fixes.len() as u64),
            12 => (rva(at.iat), iat_size),
            _ => (0, 0),
        };
        n(a, 4);
        n(size, 4);
    }

    // Bölümler: (ad, bellekteki boy, adres, dosyadaki boy, dosyadaki yer, özellikler).
    let sections: [(&[u8; 8], u64, u64, u64, u64, u64); 4] = [
        (b".text\0\0\0", code.len() as u64, at.code, code_file, head, 0x6000_0020),
        (b".rdata\0\0", table.len() as u64, at.iat, table_file, head + code_file, 0x4000_0040),
        (b".bss\0\0\0\0", bss_size, at.bss, 0, 0, 0xc000_0080),
        (b".reloc\0\0", fixes.len() as u64, fixes_at, SECTOR, head + code_file + table_file, 0x4200_0040),
    ];
    for (name, size, addr, raw, off, flags) in sections {
        name.iter().for_each(|b| n(*b as u64, 1));
        for v in [size, rva(addr), raw, off, 0, 0] {
            n(v, 4);
        }
        n(0, 4);
        n(flags, 4);
    }
    assert!(o.len() as u64 <= head, "iç hata: PE başlığı taştı");
    o.resize(head as usize, 0);
    o.extend(code);
    o.resize((head + code_file) as usize, 0);
    o.extend(table);
    o.resize((head + code_file + table_file) as usize, 0);
    o.extend(fixes);
    o.resize((head + code_file + table_file + SECTOR) as usize, 0);
    o
}
