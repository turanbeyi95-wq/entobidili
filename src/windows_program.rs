//! `standart/program`ın başlattığı programlar, Windows'ta sanal makine yolu (öneri 047). Yerel karşılığı `yerel/windows_program.rs`: aynı
//! işlevler, aynı sıra; değişmezleri ve gerekçeleri orada yazılıdır. Ölçünlü kütüphanenin `Command`ı kullanılmaz: kendi arama ve tırnak
//! kuralları vardır, çocuğa geçen uçları sınırlamaz.

use std::ffi::{OsStr, c_void};
use std::io::{Error, Result};
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

use crate::yerel::windows_dosya::linux_code;
use crate::yerel::windows_program::{
    BATCH, DENIED, FOLDER, KILL, LIMIT_CLASS, LIMITS, LONG_FOLDER, NOT_FOLDER, NOT_FOUND, ROOM as ROOM_BYTES, SCREEN, STOP as STOP_CODE,
    TIMED_OUT,
};

type Handle = *mut c_void;

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CancelIoEx(h: Handle, at: *mut Overlapped) -> i32;
    fn CloseHandle(h: Handle) -> i32;
    fn CreateEventW(security: *const c_void, manual: i32, on: i32, name: *const u16) -> Handle;
    fn CreateFileW(name: *const u16, access: u32, share: u32, security: *const Security, how: u32, flags: u32, like: Handle) -> Handle;
    fn CreateJobObjectW(security: *const c_void, name: *const u16) -> Handle;
    fn CreateNamedPipeW(name: *const u16, open: u32, mode: u32, most: u32, out: u32, in_: u32, ms: u32, security: *const c_void) -> Handle;
    fn CreateProcessW(
        path: *const u16,
        line: *mut u16,
        process: *const c_void,
        thread: *const c_void,
        inherit: i32,
        flags: u32,
        env: *const u16,
        folder: *const u16,
        start: *const Start,
        out: *mut Started,
    ) -> i32;
    fn DuplicateHandle(from: Handle, h: Handle, to: Handle, out: *mut Handle, access: u32, inherit: i32, options: u32) -> i32;
    fn GetExitCodeProcess(h: Handle, code: *mut u32) -> i32;
    fn GetFileAttributesW(path: *const u16) -> u32;
    fn GetOverlappedResult(h: Handle, at: *mut Overlapped, n: *mut u32, wait: i32) -> i32;
    fn GetStdHandle(which: u32) -> Handle;
    fn InitializeProcThreadAttributeList(list: *mut u64, n: u32, flags: u32, size: *mut usize) -> i32;
    fn PeekNamedPipe(h: Handle, to: *mut u8, len: u32, read: *mut u32, all: *mut u32, left: *mut u32) -> i32;
    fn ReadFile(h: Handle, to: *mut u8, len: u32, n: *mut u32, at: *mut Overlapped) -> i32;
    fn ResetEvent(h: Handle) -> i32;
    fn SetInformationJobObject(job: Handle, class: i32, info: *const c_void, size: u32) -> i32;
    fn TerminateJobObject(job: Handle, code: u32) -> i32;
    fn UpdateProcThreadAttribute(
        list: *mut u64,
        flags: u32,
        what: usize,
        value: *const c_void,
        size: usize,
        old: *mut c_void,
        old_size: *mut usize,
    ) -> i32;
    fn WaitForMultipleObjects(n: u32, list: *const Handle, all: i32, ms: u32) -> u32;
    fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn WriteFile(h: Handle, from: *const u8, len: u32, n: *mut u32, at: *mut Overlapped) -> i32;
}

#[repr(C)]
struct Security {
    size: u32,
    descriptor: *const c_void,
    inherit: i32,
}

#[repr(C)]
struct Overlapped {
    internal: [usize; 2],
    offset: u64,
    event: Handle,
}

/// `STARTUPINFOEXW`.
#[repr(C)]
struct Start {
    size: u32,
    texts: [usize; 3],
    window: [u32; 7],
    flags: u32,
    show: [u16; 2],
    more: usize,
    streams: [Handle; 3],
    list: *mut u64,
}

#[repr(C)]
struct Started {
    process: Handle,
    thread: Handle,
    ids: [u32; 2],
}

const INVALID: Handle = -1isize as Handle;
const NONE: u32 = u32::MAX;
const ROOM: usize = ROOM_BYTES as usize;
const STOP: u32 = STOP_CODE as u32;
const BAD_NUMBER: i64 = 9;
const IO_PENDING: i32 = 997;

/// Bölge bırakılınca kapanan tutamaç.
struct Owned(Handle);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: tutamaç yalnız buradadır.
        unsafe { CloseHandle(self.0) };
    }
}

fn owned(h: Handle) -> Result<Owned> {
    if h.is_null() || h == INVALID { Err(Error::last_os_error()) } else { Ok(Owned(h)) }
}

fn done(ok: i32) -> Result<()> {
    if ok == 0 { Err(Error::last_os_error()) } else { Ok(()) }
}

const SHARED: Security = Security { size: size_of::<Security>() as u32, descriptor: null(), inherit: 1 };

struct Pipe {
    h: Option<Owned>,
    event: Owned,
    over: Box<Overlapped>,
    pending: bool,
    buffer: Vec<u8>,
    /// Program bittiğinde boruda kalan; girdide kullanılmaz.
    left: usize,
    /// Tampondaki okunmuş baytlar; girdide yazılmış olanlar.
    ready: usize,
}

impl Pipe {
    fn over(&mut self) -> *mut Overlapped {
        &mut *self.over
    }

    fn raw(&self) -> Handle {
        self.h.as_ref().map_or(null_mut(), |h| h.0)
    }

    /// Bitmiş (ya da `wait` ise bitecek) işin aktardığı bayt; hatada `None`.
    fn result(&mut self, wait: bool) -> Option<usize> {
        let (h, over, mut n) = (self.raw(), self.over(), 0);
        // SAFETY: `over` kutudadır, yeri değişmez; iş bu tutamaçla başlatılmıştır.
        (unsafe { GetOverlappedResult(h, over, &mut n, wait as i32) } != 0).then_some(n as usize)
    }

    /// Süren işi iptal eder, sonucunu bekler: tampona artık yazılmaz.
    fn settle(&mut self) -> usize {
        let (h, over) = (self.raw(), self.over());
        // SAFETY: yukarıdaki gibi.
        unsafe { CancelIoEx(h, over) };
        self.pending = false;
        self.result(true).unwrap_or(0)
    }

    fn close(&mut self) {
        if self.h.take().is_some() {
            // SAFETY: olay bölgenindir. Sönen olay beklemede bir daha görünmez.
            unsafe { ResetEvent(self.event.0) };
        }
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        if self.h.is_some() && self.pending {
            self.settle();
        }
    }
}

struct Running {
    process: Owned,
    job: Owned,
    stopped: bool,
    ended: bool,
    /// Çıktı, hata çıktısı, girdi.
    pipes: [Pipe; 3],
}

/// Numara → program; `None`: bırakılmış.
#[derive(Default)]
pub struct Programs(Vec<Option<Running>>);

fn code(e: Error) -> i64 {
    -linux_code(e.raw_os_error().unwrap_or(0) as i64)
}

/// Bitiminde kapanan işin sınırlarını koyar ya da kaldırır (`JOBOBJECT_EXTENDED_LIMIT_INFORMATION`).
fn limit(job: &Owned, flags: i64) {
    let mut info = [0u64; 18];
    info[2] = flags as u64;
    // SAFETY: yapı 144 bayttır, çağrı boyunca yaşar.
    unsafe { SetInformationJobObject(job.0, LIMIT_CLASS as i32, info.as_ptr().cast(), 144) };
}

/// Bizim uç beklemesiz, çocuğunki olağan.
fn pipe(input: bool) -> Result<(Owned, Owned)> {
    let r = crate::windows::random().unwrap_or(0);
    let name: String = (0..16).map(|i| (b'a' + (r >> (4 * i) & 15) as u8) as char).collect();
    let name = wide(OsStr::new(&format!(r"\\.\pipe\entobi-{name}")));
    // SAFETY: ad sıfırla biter; `SHARED` program boyunca durur.
    unsafe {
        let how = 0x4008_0000 | if input { 2 } else { 1 };
        let ours = owned(CreateNamedPipeW(name.as_ptr(), how, 8, 1, ROOM as u32, ROOM as u32, 0, null()))?;
        let access = if input { 0x8000_0100 } else { 0x4000_0080 };
        let theirs = owned(CreateFileW(name.as_ptr(), access, 0, &SHARED, 3, 0, null_mut()))?;
        Ok((ours, theirs))
    }
}

/// Bu programın ölçünlü akışının (0: hiçbiri) çocuğa geçebilen eşi; akış yoksa `NUL`.
fn lend(which: i32) -> Result<Owned> {
    // SAFETY: çağrılar yalnız tutamaç alır ve verir; `out` çağrı boyunca yaşar.
    unsafe {
        let h = if which == 0 { null_mut() } else { GetStdHandle(which as u32) };
        let mut out = null_mut();
        if !h.is_null() && h != INVALID && DuplicateHandle(INVALID, h, INVALID, &mut out, 0, 1, 2) != 0 {
            return Ok(Owned(out));
        }
        owned(CreateFileW(wide(OsStr::new("NUL")).as_ptr(), 0xc000_0000, 3, &SHARED, 3, 0, null_mut()))
    }
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}

fn is_batch(path: &[u16]) -> bool {
    let tail: String =
        path.iter().rev().skip(1).take(4).rev().map(|u| char::from_u32(*u as u32).unwrap_or('?').to_ascii_lowercase()).collect();
    path.len() > 4 && (tail == ".bat" || tail == ".cmd")
}

impl Programs {
    pub fn open(&mut self, packet: &[u8], counts: [usize; 3], mode: i64, input: &[u8]) -> i64 {
        start(packet, counts, mode, input).map_or_else(
            |c| -c,
            |r| {
                self.0.push(Some(r));
                self.0.len() as i64 - 1
            },
        )
    }

    pub fn read(&mut self, no: i64, ms: i64, to: &mut [u8]) -> i64 {
        match self.0.get_mut(no as usize) {
            Some(Some(r)) => r.read(ms, to),
            _ => -BAD_NUMBER,
        }
    }

    pub fn act(&mut self, no: i64, what: i64) -> i64 {
        let Some(slot @ Some(_)) = self.0.get_mut(no as usize) else { return -BAD_NUMBER };
        let r = slot.as_mut().unwrap();
        if what == 0 {
            r.stopped = true;
            // SAFETY: yalnız tutamaç ve sayı alan çağrı.
            unsafe { TerminateJobObject(r.job.0, STOP) };
            return 0;
        }
        let mut c = 0;
        // SAFETY: `c` çağrı boyunca yaşar.
        unsafe {
            WaitForSingleObject(r.process.0, NONE);
            GetExitCodeProcess(r.process.0, &mut c);
        }
        if !r.stopped {
            limit(&r.job, 0);
        }
        let value = if r.stopped && c == STOP { -KILL } else { c as i64 };
        *slot = None;
        value
    }
}

/// Hata, eksisi alınmamış koddur.
fn start(packet: &[u8], [paths, args, env]: [usize; 3], mode: i64, input: &[u8]) -> std::result::Result<Running, i64> {
    let os = |e: Error| -code(e);
    let mut texts = packet.split_inclusive(|b| *b == 0).map(|t| {
        // SAFETY: parçalar ya geçerli UTF-8'dir ya da `environment`ın verdiği bütün satırlardır.
        unsafe { OsStr::from_encoded_bytes_unchecked(&t[..t.len() - 1]) }
    });
    let paths: Vec<&OsStr> = texts.by_ref().take(paths).collect();
    let mut line: Vec<u16> = texts.by_ref().take(args).flat_map(wide).collect();
    let mut block: Vec<u16> = texts.by_ref().take(env).flat_map(wide).collect();
    block.extend([0, 0]);
    let folder = texts.next().expect("iç hata: klasörsüz paket");
    let dir = match folder.is_empty() {
        true => None,
        false => {
            let w = crate::windows::wide_path(folder.as_ref());
            // SAFETY: yol sıfırla biter.
            match unsafe { GetFileAttributesW(w.as_ptr()) } {
                NONE => return Err(FOLDER + os(Error::last_os_error())),
                a if a & 0x10 == 0 => return Err(FOLDER + NOT_FOLDER),
                _ => Some(w),
            }
        }
    };

    // SAFETY: yalnız sabit argümanlar.
    let job = owned(unsafe { CreateJobObjectW(null(), null()) }).map_err(os)?;
    limit(&job, LIMITS);
    let screen = mode & SCREEN != 0;
    let mut ends = Vec::new();
    let mut make = |i: usize| -> Result<Pipe> {
        // SAFETY: yalnız sabit argümanlar.
        let event = owned(unsafe { CreateEventW(null(), 1, 0, null()) })?;
        let over = Box::new(Overlapped { internal: [0; 2], offset: 0, event: event.0 });
        let mut p = Pipe { h: None, event, over, pending: false, buffer: vec![], left: 0, ready: 0 };
        if if i == 2 { input.is_empty() } else { screen } {
            ends.push(lend(if !screen { 0 } else { [-11, -12, -10][i] })?);
        } else {
            let (ours, theirs) = pipe(i == 2)?;
            p.h = Some(ours);
            p.buffer = if i == 2 { input.to_vec() } else { vec![0; ROOM] };
            ends.push(theirs);
        }
        Ok(p)
    };
    let pipes = [make(0).map_err(os)?, make(1).map_err(os)?, make(2).map_err(os)?];

    let streams: [Handle; 3] = [ends[2].0, ends[0].0, ends[1].0];
    let (mut list, mut size) = ([0u64; 16], 128);
    // SAFETY: liste ve gösterdikleri (`streams`, `job`) programın başlatılmasına dek yaşar; boylar doğrudur.
    unsafe {
        done(InitializeProcThreadAttributeList(list.as_mut_ptr(), 2, 0, &mut size)).map_err(os)?;
        for (what, from, bytes) in [(0x2_0002, streams.as_ptr().cast(), 24), (0x2_000d, (&raw const job.0).cast(), 8)] {
            done(UpdateProcThreadAttribute(list.as_mut_ptr(), 0, what, from, bytes, null_mut(), null_mut())).map_err(os)?;
        }
    }
    let info = Start {
        size: size_of::<Start>() as u32,
        texts: [0; 3],
        window: [0; 7],
        flags: 0x100,
        show: [0; 2],
        more: 0,
        streams,
        list: list.as_mut_ptr(),
    };
    let mut out = Started { process: null_mut(), thread: null_mut(), ids: [0; 2] };
    let mut seen = NOT_FOUND;
    for p in paths {
        let p = crate::windows::wide_path(p.as_ref());
        // SAFETY: metinler sıfırla, ortam iki sıfırla biter; hepsi çağrı boyunca yaşar.
        let ok = unsafe {
            if is_batch(&p) {
                if GetFileAttributesW(p.as_ptr()) != NONE {
                    return Err(BATCH);
                }
                continue;
            }
            let dir = dir.as_ref().map_or(null(), |d| d.as_ptr());
            CreateProcessW(p.as_ptr(), line.as_mut_ptr(), null(), null(), 1, 0x8_0400, block.as_ptr(), dir, &info, &mut out)
        };
        if ok != 0 {
            drop(Owned(out.thread));
            return Ok(Running { process: Owned(out.process), job, stopped: false, ended: false, pipes });
        }
        match os(Error::last_os_error()) {
            NOT_FOUND => {}
            DENIED => seen = DENIED,
            NOT_FOLDER => return Err(FOLDER + LONG_FOLDER),
            c => return Err(c),
        }
    }
    Err(seen)
}

impl Running {
    fn read(&mut self, ms: i64, to: &mut [u8]) -> i64 {
        let give = |n: usize, i: usize| (i as i64) << 32 | n as i64;
        loop {
            if self.ended {
                for (i, p) in self.pipes[..2].iter_mut().enumerate() {
                    if p.ready > 0 {
                        let n = std::mem::take(&mut p.ready);
                        to[..n].copy_from_slice(&p.buffer[..n]);
                        return give(n, i);
                    }
                    while p.left > 0 {
                        let n = p.left.min(to.len());
                        let (h, over) = (p.raw(), p.over());
                        // SAFETY: `to` sonuç beklenene dek yaşar.
                        unsafe { ReadFile(h, to.as_mut_ptr(), n as u32, null_mut(), over) };
                        match p.result(true) {
                            None => p.left = 0,
                            Some(0) => {}
                            Some(n) => {
                                p.left -= n;
                                return give(n, i);
                            }
                        }
                    }
                }
                return 0;
            }
            for (i, p) in self.pipes.iter_mut().enumerate() {
                if p.h.is_none() || p.pending {
                    continue;
                }
                if i == 2 && p.ready >= p.buffer.len() {
                    p.close();
                    continue;
                }
                let (h, over) = (p.raw(), p.over());
                // SAFETY: tampon ve `over` bölgenindir, iş bitmeden bırakılmaz (`Pipe::drop`), yerleri değişmez.
                let ok = unsafe {
                    match i {
                        2 => WriteFile(h, p.buffer[p.ready..].as_ptr(), (p.buffer.len() - p.ready).min(ROOM) as u32, null_mut(), over),
                        _ => ReadFile(h, p.buffer.as_mut_ptr(), ROOM as u32, null_mut(), over),
                    }
                };
                if ok != 0 || Error::last_os_error().raw_os_error() == Some(IO_PENDING) { p.pending = true } else { p.close() }
            }
            let list = [self.process.0, self.pipes[0].event.0, self.pipes[1].event.0, self.pipes[2].event.0];
            // SAFETY: dört tutamaç da açıktır.
            let r = unsafe { WaitForMultipleObjects(4, list.as_ptr(), 0, ms as u32) };
            match r {
                0 => {
                    for p in &mut self.pipes[..2] {
                        if p.h.is_none() {
                            continue;
                        }
                        if p.pending {
                            p.ready = p.settle();
                        }
                        let mut n = 0;
                        // SAFETY: `n` çağrı boyunca yaşar.
                        unsafe { PeekNamedPipe(p.raw(), null_mut(), 0, null_mut(), &mut n, null_mut()) };
                        p.left = n as usize;
                    }
                    self.ended = true;
                }
                1..=3 => {
                    let i = r as usize - 1;
                    let p = &mut self.pipes[i];
                    p.pending = false;
                    match p.result(false) {
                        None => p.close(),
                        Some(n) if i == 2 => p.ready += n,
                        Some(0) => {}
                        Some(n) => {
                            to[..n].copy_from_slice(&p.buffer[..n]);
                            return give(n, i);
                        }
                    }
                }
                258 => return -TIMED_OUT,
                _ => return code(Error::last_os_error()),
            }
        }
    }
}

/// 0: ortam değişkenleri, her biri "AD=değer" ve ardında sıfır; 1: çalışılan klasör, yoksa boş.
pub fn environment(what: i64) -> Vec<u8> {
    if what == 1 {
        return std::env::current_dir().map_or(vec![], |d| d.into_os_string().into_encoded_bytes());
    }
    let line = |(k, v): (std::ffi::OsString, std::ffi::OsString)| [k.as_encoded_bytes(), b"=", v.as_encoded_bytes(), b"\0"].concat();
    std::env::vars_os().flat_map(line).collect()
}
