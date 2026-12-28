//! `standart/dosya`nın alt katmanı, sanal makine yolu (öneri 010). Yerel karşılığı: `yerel/klasor.rs`.

use std::io::{ErrorKind, Result};
use std::path::Path;

/// Linux'un klasör kaydındaki tür numaraları.
const PIPE: u8 = 1;
const DIR: u8 = 4;
const FILE: u8 = 8;
const LINK: u8 = 10;

fn kind(t: std::fs::FileType) -> u8 {
    match (t.is_dir(), t.is_file(), t.is_symlink()) {
        (true, ..) => DIR,
        (_, true, _) => FILE,
        (.., true) => LINK,
        _ => PIPE,
    }
}

/// Tür, boy, değişme zamanı (saniye, nanosaniye).
pub fn info(p: &Path, follow: bool) -> Result<[i64; 4]> {
    let m = if follow { p.metadata() } else { p.symlink_metadata() }?;
    // 1970'ten önce: saniye aşağı yuvarlanır, nanosaniye artıdır.
    let (s, n) = match m.modified()?.duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => (d.as_secs() as i64, d.subsec_nanos() as i64),
        Err(e) => {
            let d = e.duration();
            let up = d.subsec_nanos() > 0;
            (-(d.as_secs() as i64) - up as i64, if up { 1_000_000_000 - d.subsec_nanos() as i64 } else { 0 })
        }
    };
    Ok([kind(m.file_type()) as i64, m.len() as i64, s, n])
}

/// Klasördeki girdiler: tür baytı, ad, 0. Sıra işletim sistemininkidir.
pub fn list(p: &Path) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    // Windows'ta sondaki nokta ve boşluk öteki işlemlerdeki gibi atılır.
    let full = if cfg!(windows) { std::path::absolute(p).ok() } else { None };
    let p = full.as_deref().unwrap_or(p);
    for e in std::fs::read_dir(p).map_err(|e| missing(p, e))? {
        let e = e?;
        // Türü sorulurken silinmiş girdi artık yoktur.
        let t = match e.file_type() {
            Err(x) if x.kind() == std::io::ErrorKind::NotFound => continue,
            t => t?,
        };
        out.push(kind(t));
        out.extend_from_slice(e.file_name().as_encoded_bytes());
        out.push(0);
    }
    Ok(out)
}

/// Hedefi olmayan bağlantıyı listelemek Windows'ta "klasör değil" der; Linux'taki gibi "bulunamadı" denir.
fn missing(p: &Path, e: std::io::Error) -> std::io::Error {
    match p.metadata() {
        Err(m) if cfg!(windows) && e.kind() == ErrorKind::NotADirectory => m,
        _ => e,
    }
}

/// Dosyayı ya da bağlantının kendisini siler. Windows klasöre giden bağlantıyı klasör silme çağrısıyla kaldırır; hedefine dokunmaz.
pub fn remove_file(p: &Path) -> Result<()> {
    match std::fs::remove_file(p) {
        Err(e) if cfg!(windows) && e.kind() == ErrorKind::PermissionDenied && p.symlink_metadata().is_ok_and(|m| m.is_symlink()) => {
            std::fs::remove_dir(p)
        }
        r => r,
    }
}

/// Klasörü içindekilerle siler. Bağlantı klasör sayılmaz; araya giren değişiklikte de izlenmez (`remove_dir_all`, CVE-2022-21658 sonrası).
/// Üst klasör baştan çözülür: yol, silinen ağacın içindeki bir bağlantıdan geçse de son adım doğru klasörü siler.
pub fn remove_tree(dir: &str, name: &str) -> Result<()> {
    let dir = std::fs::canonicalize(if dir.is_empty() { "." } else { dir })?;
    let p = dir.join(name);
    if !dir.is_dir() || !p.symlink_metadata()?.is_dir() {
        return Err(ErrorKind::NotADirectory.into());
    }
    std::fs::remove_dir_all(&p)
}

pub fn rename(old: &Path, new: &Path, replace: bool) -> Result<()> {
    if !replace {
        return rename_new(old, new);
    }
    #[cfg(windows)]
    return crate::windows::rename_over(old, new);
    #[cfg(not(windows))]
    std::fs::rename(old, new)
}

/// Hedef varsa hata. Denetim işletim sisteminindir: arada oluşturulan hedef de ezilmez.
#[cfg(target_os = "linux")]
fn rename_new(old: &Path, new: &Path) -> Result<()> {
    use std::ffi::{CString, c_char};
    use std::io::Error;
    use std::os::unix::ffi::OsStrExt;
    unsafe extern "C" {
        fn renameat2(olddir: i32, old: *const c_char, newdir: i32, new: *const c_char, flags: u32) -> i32;
    }
    const HERE: i32 = -100;
    const NO_REPLACE: u32 = 1;
    let text = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(|_| Error::from(ErrorKind::InvalidInput));
    let (old, new) = (text(old)?, text(new)?);
    // SAFETY: iki işaretçi de çağrı boyunca yaşayan, sıfırla biten metinlerdir; çağrı yalnız okur.
    if unsafe { renameat2(HERE, old.as_ptr(), HERE, new.as_ptr(), NO_REPLACE) } == 0 { Ok(()) } else { Err(Error::last_os_error()) }
}

#[cfg(windows)]
use crate::windows::rename_new;

#[cfg(not(any(target_os = "linux", windows)))]
fn rename_new(old: &Path, new: &Path) -> Result<()> {
    if new.symlink_metadata().is_ok() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    std::fs::rename(old, new)
}
