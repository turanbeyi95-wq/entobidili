//! Windows'un standart kütüphanede bulunmayan işlevleri. Yalnız Windows hedefinde derlenir; sınaması: `sinav/deney/windows_sina.py`.

use std::ffi::{CStr, c_char, c_void};
use std::io::{Error, ErrorKind, Result};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null;

#[link(name = "bcryptprimitives", kind = "raw-dylib")]
unsafe extern "system" {
    fn ProcessPrng(data: *mut u8, len: usize) -> i32;
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn MoveFileExW(old: *const u16, new: *const u16, flags: u32) -> i32;
    fn SetFileInformationByHandle(file: *mut c_void, class: i32, info: *const c_void, size: u32) -> i32;
    fn LockFileEx(h: *mut c_void, flags: u32, zero: u32, len_low: u32, len_high: u32, at: *mut Overlapped) -> i32;
    fn ReOpenFile(h: *mut c_void, access: u32, share: u32, flags: u32) -> *mut c_void;
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn GetConsoleMode(h: *mut c_void, mode: *mut u32) -> i32;
    fn SetConsoleMode(h: *mut c_void, mode: u32) -> i32;
}

#[link(name = "iphlpapi", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetNetworkParams(info: *mut u8, len: *mut u32) -> u32;
}

#[repr(C)]
struct PollFd {
    fd: u64,
    want: i16,
    got: i16,
}

#[link(name = "ws2_32", kind = "raw-dylib")]
unsafe extern "system" {
    fn WSAPoll(list: *mut PollFd, n: u32, ms: i32) -> i32;
}

/// Sokette `ms` içinde okunacak bir şey (veri, bitiş, hata) oldu mu; eksi süre sınırsızdır.
pub fn readable(socket: u64, ms: i32) -> bool {
    let mut p = PollFd { fd: socket, want: 0x100, got: 0 };
    // SAFETY: `p` çağrı boyunca yaşar (POLLRDNORM). Çağrının kendi hatasını (-1) ardından gelen okuma bildirir.
    unsafe { WSAPoll(&mut p, 1, ms) != 0 }
}

#[repr(C)]
struct Overlapped {
    internal: [usize; 2],
    offset: [u32; 2],
    event: *mut c_void,
}

/// `CERT_CONTEXT`in baş alanları.
#[repr(C)]
struct Certificate {
    encoding: u32,
    bytes: *const u8,
    len: u32,
}

#[link(name = "crypt32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CertOpenSystemStoreW(provider: usize, name: *const u16) -> *mut c_void;
    fn CertEnumCertificatesInStore(store: *mut c_void, last: *const Certificate) -> *const Certificate;
    fn CertOpenStore(kind: usize, encoding: u32, provider: usize, flags: u32, what: *const c_void) -> *mut c_void;
    fn CertAddEncodedCertificateToStore(
        store: *mut c_void,
        encoding: u32,
        der: *const u8,
        len: u32,
        how: u32,
        out: *mut *const Certificate,
    ) -> i32;
    fn CertFreeCertificateContext(c: *const Certificate) -> i32;
    fn CertGetCertificateChain(
        engine: usize,
        leaf: *const Certificate,
        time: usize,
        store: *mut c_void,
        what: *const ChainQuery,
        flags: u32,
        zero: usize,
        out: *mut *const Chain,
    ) -> i32;
    fn CertFreeCertificateChain(c: *const Chain);
    fn CertCloseStore(store: *mut c_void, flags: u32) -> i32;
}

/// `CERT_CHAIN_PARA`: istenen kullanım ve ağda bekleme sınırı; gerisi sıfır.
#[repr(C)]
struct ChainQuery {
    size: usize,
    all: usize,
    count: usize,
    usage: *const *const c_char,
    policy: [usize; 3],
    timeout: u32,
    rest: [u32; 2],
    rest2: [usize; 3],
}

/// `CERT_CHAIN_CONTEXT` ve `CERT_SIMPLE_CHAIN`in ortak başı: boy, hata bitleri, bilgi bitleri, öğe sayısı, öğeler.
#[repr(C)]
struct Chain {
    size: u32,
    error: u32,
    info: u32,
    count: u32,
    items: *const *const c_void,
}

#[repr(C)]
struct ChainElement {
    size: u32,
    cert: *const Certificate,
}

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}

/// Yolun tam ve sıfırla biten hâli; uzunsa başına 260 harflik sınırı kaldıran `\\?\` konur (ölçünlü kütüphanenin kendi çağrılarındaki gibi).
pub fn wide_path(p: &Path) -> Vec<u16> {
    let full = std::path::absolute(p).map_or_else(|_| wide(p.as_os_str()), |f| wide(f.as_os_str()));
    let on = |head: &str, skip: usize| head.encode_utf16().chain(full[skip..].iter().copied()).collect();
    let is = |i: usize, c: char| full.get(i) == Some(&(c as u16));
    match () {
        _ if full.len() < 248 => full,
        _ if is(1, ':') && is(2, '\\') => on(r"\\?\", 0),
        _ if is(0, '\\') && is(1, '\\') && !is(3, '\\') => on(r"\\?\UNC\", 2),
        _ => full,
    }
}

/// İşletim sisteminin rastgele 64 biti.
pub fn random() -> Option<u64> {
    let mut b = [0; 8];
    // SAFETY: 8 baytlık yerel dizi, boyuyla verilir.
    (unsafe { ProcessPrng(b.as_mut_ptr(), b.len()) } != 0).then(|| u64::from_le_bytes(b))
}

/// Hedef varsa hata. Denetim işletim sisteminindir.
pub fn rename_new(old: &Path, new: &Path) -> Result<()> {
    if [old, new].iter().any(|p| p.as_os_str().encode_wide().any(|c| c == 0)) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let (old, new) = (wide_path(old), wide_path(new));
    // SAFETY: iki işaretçi de çağrı boyunca yaşayan, sıfırla biten metinlerdir; çağrı yalnız okur.
    if unsafe { MoveFileExW(old.as_ptr(), new.as_ptr(), 0) } != 0 { Ok(()) } else { Err(Error::last_os_error()) }
}

/// Hedefi ezerek taşır. Hedef açıksa olağan taşıma "izin yok" der: o zaman POSIX anlamıyla yinelenir, ad değişir, açık tutamaç eski içeriği
/// görür. Yerel karşılığı: `yerel/windows_dosya.rs`, `win_rename_body`.
pub fn rename_over(old: &Path, new: &Path) -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    if [old, new].iter().any(|p| p.as_os_str().encode_wide().any(|c| c == 0)) {
        return Err(ErrorKind::InvalidInput.into());
    }
    let (from, to) = (wide_path(old), wide_path(new));
    // SAFETY: iki işaretçi de çağrı boyunca yaşayan, sıfırla biten metinlerdir; çağrı yalnız okur.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 1) } != 0 {
        return Ok(());
    }
    let mut e = Error::last_os_error();
    if e.raw_os_error() != Some(5) {
        return Err(e);
    }
    // DELETE; klasörü ve bağlantının kendisini de açar.
    if let Ok(f) = std::fs::OpenOptions::new().access_mode(0x1_0000).custom_flags(0x0220_0000).open(old) {
        // FILE_RENAME_INFO: bayraklar (üzerine yaz, POSIX), klasör, ad boyu (16), ad (20).
        let bytes = (to.len() - 1) * 2;
        let mut info = vec![0u64; (bytes + 24).div_ceil(8)];
        info[0] = 3;
        info[2] = bytes as u64;
        let h = std::os::windows::io::AsRawHandle::as_raw_handle(&f);
        // SAFETY: ad, 20. bayttan sonra `bytes + 2` bayt tutar ve tamponda ona yer ayrılmıştır; tutamaç yaşayan dosyanındır.
        let ok = unsafe {
            std::ptr::copy_nonoverlapping(to.as_ptr().cast::<u8>(), info.as_mut_ptr().cast::<u8>().add(20), bytes + 2);
            SetFileInformationByHandle(h, 22, info.as_ptr().cast(), (bytes + 24) as u32)
        };
        if ok != 0 {
            return Ok(());
        }
        e = Error::last_os_error();
    }
    // Klasörün üzerine dosya: asıl neden söylenir.
    Err(if is_dir(old) { e } else { clearer(new, &e) })
}

/// Kilit alındı mı? Windows kilitlenen baytları başkasına okutmaz; Linux'taki gibi yalnız ikinci kilidi durdursun diye dosyanın
/// ulaşamayacağı tek bir bayt kilitlenir (SQLite'ın yöntemi). Dosya kapanınca kilit kalkar.
pub fn try_lock(f: &std::fs::File) -> Result<bool> {
    const EXCLUSIVE_NOW: u32 = 3;
    const LOCK_VIOLATION: i32 = 33;
    let mut at = Overlapped { internal: [0; 2], offset: [0, 0x4000_0000], event: std::ptr::null_mut() };
    let h = std::os::windows::io::AsRawHandle::as_raw_handle(f);
    // SAFETY: tutamaç yaşayan dosyanındır; eşzamanlı (olağan) açıldığı için `at` çağrıdan sonra kullanılmaz.
    if unsafe { LockFileEx(h, EXCLUSIVE_NOW, 0, 1, 0, &mut at) } != 0 {
        return Ok(true);
    }
    match Error::last_os_error() {
        e if e.raw_os_error() == Some(LOCK_VIOLATION) => Ok(false),
        e => Err(e),
    }
}

/// Yalnız okunur açılmış dosyayı Windows kesinleştirmez; aynı dosya yazılır tutamaçla bir kez daha açılıp kesinleştirilir.
pub fn sync(f: &std::fs::File) -> Result<()> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const SHARE_ALL: u32 = 7;
    match f.sync_all() {
        Err(e) if e.kind() == ErrorKind::PermissionDenied => {}
        r => return r,
    }
    // SAFETY: tutamaç yaşayan dosyanındır; dönen yeni tutamacın tek sahibi `File`dır.
    unsafe {
        let h = ReOpenFile(f.as_raw_handle(), GENERIC_WRITE, SHARE_ALL, 0);
        if h as isize == -1 { Err(Error::last_os_error()) } else { std::fs::File::from_raw_handle(h).sync_all() }
    }
}

/// Komut penceresi renk komutlarını anlasın (Windows 10 öncesinde anlamaz: `false`).
pub fn enable_color() -> bool {
    const STDERR: u32 = -12i32 as u32;
    const STDOUT: u32 = -11i32 as u32;
    const TERMINAL: u32 = 4;
    let set = |which| {
        let mut mode = 0;
        // SAFETY: tutamaç sürecin kendisinindir; `mode` yerel değişkendir.
        unsafe {
            let h = GetStdHandle(which);
            GetConsoleMode(h, &mut mode) != 0 && SetConsoleMode(h, mode | TERMINAL) != 0
        }
    };
    set(STDOUT);
    set(STDERR)
}

/// `\\?\C:\a` → `C:\a`: iletilerde görünen ve başka programlara verilebilen yazım.
pub fn plain_path(p: PathBuf) -> PathBuf {
    let Some(s) = p.to_str() else { return p };
    match s.strip_prefix(r"\\?\") {
        Some(r) if r.as_bytes().get(1) == Some(&b':') && s.len() < 260 => r.into(),
        Some(r) if s.len() < 260 && r.starts_with(r"UNC\") => format!(r"\\{}", &r[4..]).into(),
        _ => p,
    }
}

/// Klasör ya da klasöre giden bağlantı mı; hedefine bakılmaz.
pub fn is_dir(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    p.symlink_metadata().is_ok_and(|m| m.file_attributes() & 0x10 != 0)
}

/// Klasörü dosya gibi açma isteğini Windows "izin yok", yol "/" ile bitiyorsa "bulunamadı" diye reddeder; asıl neden söylenir.
pub fn clearer(p: &Path, e: &Error) -> Error {
    match e.raw_os_error() {
        // Klasöre giden bağlantının hedefi yoksa neden odur.
        _ if matches!(e.kind(), ErrorKind::PermissionDenied | ErrorKind::NotFound) && is_dir(p) => {
            p.metadata().err().unwrap_or(ErrorKind::IsADirectory.into())
        }
        Some(n) => Error::from_raw_os_error(n),
        None => e.kind().into(),
    }
}

/// `ortam::network`. Okunamayan ayar boştur.
pub fn network(what: i64) -> String {
    match what {
        0 => crate::ortam::WINDOWS_HOSTS.into(),
        1 => name_servers().unwrap_or_default(),
        _ => roots(),
    }
}

fn name_servers() -> Result<String> {
    // FIXED_INFO: ad (132), etki alanı (132), işaretçi, sonra adres listesi: sonraki (8), adres (16), maske (16), bağlam (4).
    const FIRST: usize = 272;
    const NODE: usize = 48;
    let mut len = 0;
    // SAFETY: boş işaretçiyle yalnız gereken boyu yazar.
    unsafe { GetNetworkParams(std::ptr::null_mut(), &mut len) };
    let mut info = vec![0u64; (len as usize).max(FIRST + NODE).div_ceil(8)];
    len = (info.len() * 8) as u32;
    // SAFETY: tampon 8'e hizalıdır, boyuyla verilir.
    let r = unsafe { GetNetworkParams(info.as_mut_ptr().cast(), &mut len) };
    if r != 0 {
        return Err(Error::from_raw_os_error(r as i32));
    }
    let mut out = String::new();
    // SAFETY: ilk düğüm tamponun içindedir; sonrakileri işletim sistemi aynı tampona kurar, liste boş işaretçiyle biter.
    unsafe {
        let mut node = info.as_ptr().cast::<u8>().add(FIRST);
        while !node.is_null() {
            if let Ok(a) = CStr::from_ptr(node.add(8).cast()).to_str()
                && !a.is_empty()
            {
                out += &format!("nameserver {a}\n");
            }
            node = node.cast::<*const u8>().read();
        }
    }
    Ok(out)
}

/// Windows kök listesini baştan tutmaz: bir zincir sorulunca gereken kökü Microsoft'tan indirir. Zincir burada yalnız kökünü bulmak için
/// sorulur; bağlantının sertifikasını yine `standart/iç/sertifika` denetler. Sonuç kökün kendisidir (PEM), bulunmazsa boş.
pub fn ask_root(chain: &[u8], ms: u32) -> String {
    const X509: u32 = 1;
    const MEMORY: usize = 2;
    const ALWAYS: u32 = 4;
    // Eksik ara sertifika, sunucunun yazdığı adresten indirilmesin.
    const NO_AIA: u32 = 0x2000;
    let mut certs = Vec::new();
    let mut rest = chain;
    while let [a, b, c, r @ ..] = rest {
        let n = u32::from_be_bytes([0, *a, *b, *c]) as usize;
        let Some((x, r)) = r.split_at_checked(n) else { return String::new() };
        certs.push(x);
        rest = r;
    }
    if certs.is_empty() || ms == 0 {
        return String::new();
    }
    let server = [c"1.3.6.1.5.5.7.3.1".as_ptr()];
    let query = ChainQuery {
        size: size_of::<ChainQuery>(),
        all: 0,
        count: 1,
        usage: server.as_ptr(),
        policy: [0; 3],
        timeout: ms,
        rest: [0; 2],
        rest2: [0; 3],
    };
    let mut root = String::new();
    // SAFETY: bütün işaretçiler çağrı boyunca yaşar; Windows'un verdiği zincir bırakılana dek okunur, sayıları kendi içindedir.
    unsafe {
        let store = CertOpenStore(MEMORY, 0, 0, 0, null());
        if store.is_null() {
            return root;
        }
        let mut leaf: *const Certificate = null();
        for (i, c) in certs.iter().enumerate() {
            let out = if i == 0 { &mut leaf as *mut _ } else { std::ptr::null_mut() };
            CertAddEncodedCertificateToStore(store, X509, c.as_ptr(), c.len() as u32, ALWAYS, out);
        }
        let mut found: *const Chain = null();
        if !leaf.is_null() && CertGetCertificateChain(0, leaf, 0, store, &query, NO_AIA, 0, &mut found) != 0 {
            let c = &*found;
            if c.error == 0 && c.count > 0 {
                let last = &**c.items.add(c.count as usize - 1).cast::<*const Chain>();
                if last.count > 0 {
                    let e = &**last.items.add(last.count as usize - 1).cast::<*const ChainElement>();
                    pem(std::slice::from_raw_parts((*e.cert).bytes, (*e.cert).len as usize), &mut root);
                }
            }
            CertFreeCertificateChain(found);
        }
        if !leaf.is_null() {
            CertFreeCertificateContext(leaf);
        }
        CertCloseStore(store, 0);
    }
    root
}

/// Windows'un güvendiği kök sertifikalar, PEM yazımıyla.
fn roots() -> String {
    let mut out = String::new();
    // SAFETY: depo açılıp kapanır; `CertEnumCertificatesInStore` öncekini bırakıp sonrakini verir, baytları o ana dek geçerlidir.
    unsafe {
        let store = CertOpenSystemStoreW(0, wide("ROOT".as_ref()).as_ptr());
        if store.is_null() {
            return out;
        }
        let mut c: *const Certificate = null();
        loop {
            c = CertEnumCertificatesInStore(store, c);
            if c.is_null() {
                break;
            }
            pem(std::slice::from_raw_parts((*c).bytes, (*c).len as usize), &mut out);
        }
        CertCloseStore(store, 0);
    }
    out
}

fn pem(der: &[u8], out: &mut String) {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    out.push_str("-----BEGIN CERTIFICATE-----\n");
    for line in der.chunks(48) {
        for t in line.chunks(3) {
            let x = u32::from_be_bytes([0, t[0], *t.get(1).unwrap_or(&0), *t.get(2).unwrap_or(&0)]);
            for i in 0..4 {
                out.push(if i > t.len() { '=' } else { LETTERS[(x >> (18 - 6 * i)) as usize & 63] as char });
            }
        }
        out.push('\n');
    }
    out.push_str("-----END CERTIFICATE-----\n");
}
