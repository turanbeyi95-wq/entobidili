//! `standart/dosya`nın açık dosyaları, sanal makine yolu (öneri 010, 5). Yerel karşılığı: `yerel/acik_dosya.rs`.

use std::fs::{File, OpenOptions};
use std::io::{Error, ErrorKind, Result};
use std::path::Path;

/// Linux'ta EIO, Windows'ta ERROR_IO_DEVICE.
const IO: i32 = if cfg!(windows) { 1117 } else { 5 };
/// Geçersiz dosya numarası: kesinleştirmesi başarısız olmuş dosyada her işlem bunu verir (iletisi `io_hata`da).
const BROKEN: i32 = 9;

/// Numara → dosya; `None`: kapanmış ya da artık güvenilmeyen. Yanında kilitli olanların numaraları.
#[derive(Default)]
pub struct Files(Vec<Option<File>>, std::collections::HashSet<i64>);

impl Files {
    /// `mode`: 0 okunur, 1 okunur ve yazılır, 2 yoksa oluşturulur da, 3 yeni oluşturulur (varsa hata) ve yalnız sahibine açıktır,
    /// 4 okunur, klasör de olabilir.
    pub fn open(&mut self, p: &Path, mode: i64) -> Result<i64> {
        let mut o = OpenOptions::new();
        o.read(true).write((1..=3).contains(&mode)).create(mode == 2).create_new(mode == 3).truncate(false);
        #[cfg(unix)]
        if mode == 3 {
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        }
        #[cfg(windows)]
        if mode == 4 {
            // FILE_FLAG_BACKUP_SEMANTICS: klasör ancak bununla açılır.
            std::os::windows::fs::OpenOptionsExt::custom_flags(&mut o, 0x0200_0000);
        }
        let f = o.open(p)?;
        if mode != 4 && f.metadata()?.is_dir() {
            return Err(ErrorKind::IsADirectory.into());
        }
        let at = self.0.iter().position(|x| x.is_none()).unwrap_or(self.0.len());
        if at == self.0.len() {
            self.0.push(None);
        }
        self.0[at] = Some(f);
        Ok(at as i64)
    }

    pub fn close(&mut self, no: i64) {
        self.1.remove(&no);
        self.0[no as usize] = None;
    }

    fn get(&self, no: i64) -> Result<&File> {
        self.0[no as usize].as_ref().ok_or_else(|| Error::from_raw_os_error(BROKEN))
    }

    /// Tamponu doldurur; az dönerse dosya bitmiştir.
    pub fn read(&self, no: i64, at: i64, buf: &mut [u8]) -> Result<usize> {
        let f = self.get(no)?;
        whole(buf.len(), |n| read_at(f, &mut buf[n..], at as u64 + n as u64))
    }

    pub fn write(&self, no: i64, at: i64, buf: &[u8]) -> Result<()> {
        let f = self.get(no)?;
        match whole(buf.len(), |n| write_at(f, &buf[n..], at as u64 + n as u64))? {
            n if n < buf.len() => Err(Error::from_raw_os_error(IO)),
            _ => Ok(()),
        }
    }

    /// `what`: 0 boy, 1 boyu `x` yap, 2 kesinleştir, 3 izinleri `x` numaralı dosyadan al, 4 kilitle (1: alındı, 0: başkasında).
    pub fn act(&mut self, no: i64, what: i64, x: i64) -> Result<i64> {
        let f = self.get(no)?;
        match what {
            0 => return Ok(f.metadata()?.len() as i64),
            1 => f.set_len(x as u64)?,
            4 => {
                // Kilidi zaten tutana Linux yine verir, Windows vermez.
                let got = self.1.contains(&no) || try_lock(f)?;
                if got {
                    self.1.insert(no);
                }
                return Ok(got as i64);
            }
            3 => f.set_permissions(plain_mode(self.get(x)?.metadata()?.permissions()))?,
            // Windows'ta klasörü kesinleştirme çağrısı yoktur; adları NTFS kendi günlüğünde tutar.
            _ if cfg!(windows) && f.metadata()?.is_dir() => {}
            _ => {
                if let Err(e) = sync(f) {
                    // Sonraki kesinleştirme, kaybolan veriye karşın başarılı dönebilir (PostgreSQL, "Fsync Errors"): dosya bırakılır.
                    self.close(no);
                    return Err(e);
                }
            }
        }
        Ok(0)
    }
}

/// `len` bayt taşınana ya da sistem 0 diyene dek sürer; boş parçada da bir kez çağırır.
fn whole(len: usize, mut step: impl FnMut(usize) -> Result<usize>) -> Result<usize> {
    let mut n = 0;
    loop {
        match step(n) {
            Ok(k) if k > 0 && n + k < len => n += k,
            Ok(k) => return Ok(n + k),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

#[cfg(windows)]
use crate::windows::{sync, try_lock};

#[cfg(not(windows))]
fn sync(f: &File) -> Result<()> {
    f.sync_all()
}

#[cfg(not(windows))]
fn try_lock(f: &File) -> Result<bool> {
    match f.try_lock() {
        Ok(()) => Ok(true),
        Err(std::fs::TryLockError::WouldBlock) => Ok(false),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// Sahibinin yetkisiyle çalıştırma gibi özel bitler kopyaya geçmez.
#[cfg(unix)]
fn plain_mode(p: std::fs::Permissions) -> std::fs::Permissions {
    use std::os::unix::fs::PermissionsExt;
    std::fs::Permissions::from_mode(p.mode() & 0o777)
}

#[cfg(not(unix))]
fn plain_mode(p: std::fs::Permissions) -> std::fs::Permissions {
    p
}

#[cfg(unix)]
fn read_at(f: &File, b: &mut [u8], at: u64) -> Result<usize> {
    std::os::unix::fs::FileExt::read_at(f, b, at)
}

#[cfg(unix)]
fn write_at(f: &File, b: &[u8], at: u64) -> Result<usize> {
    std::os::unix::fs::FileExt::write_at(f, b, at)
}

#[cfg(not(unix))]
fn read_at(mut f: &File, b: &mut [u8], at: u64) -> Result<usize> {
    use std::io::{Read, Seek, SeekFrom};
    f.seek(SeekFrom::Start(at))?;
    f.read(b)
}

#[cfg(not(unix))]
fn write_at(mut f: &File, b: &[u8], at: u64) -> Result<usize> {
    use std::io::{Seek, SeekFrom, Write};
    f.seek(SeekFrom::Start(at))?;
    f.write(b)
}
