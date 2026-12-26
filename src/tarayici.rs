//! Tarayıcı girişi (wasm32): sayfa kaynağı verir, çıktı parça parça geri gider. Sayfa: `tarayici/`.

use std::io::Write;
use std::path::Path;

use crate::ortam::{diagnose, output};
use crate::surucu::{self, RunError, Session};

struct Page;

impl Write for Page {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        output(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Sayfanın kaynağı yazacağı yer; sonraki çağrı onu geri alır.
#[unsafe(no_mangle)]
extern "C" fn ayir(n: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; n].into_boxed_slice()) as *mut u8
}

/// # Safety
/// `p`, `ayir(n)`nin verdiği ve daha geri alınmamış yer olmalı.
unsafe fn text(p: *mut u8, n: usize) -> String {
    let b = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(p, n)) };
    String::from_utf8_lossy(&b).into_owned()
}

fn hook() {
    std::panic::set_hook(Box::new(|i| diagnose(&format!("iç hata: {i}\n"))));
}

/// Derler ve çalıştırır; çıkış kodunu verir. `ayir` ile alınan yer geri verilmiş olur.
#[unsafe(no_mangle)]
unsafe extern "C" fn calistir(p: *mut u8, n: usize) -> i32 {
    hook();
    // SAFETY: çağıran sayfa `ayir`dan aldığı yeri verir.
    let src = unsafe { text(p, n) };
    let mut s = Session::new(Box::new(Page));
    s.vm.line_flush = true;
    let fail = |e: &str, code| {
        diagnose(e);
        code
    };
    let mains = match s.compile_str("program.ent", &src) {
        Ok(m) => m,
        Err(e) => return fail(&e, 1),
    };
    let r = s.run(&mains);
    s.vm.flush();
    match r {
        Ok(()) => 0,
        Err(RunError::Exit(code)) => code,
        Err(RunError::Error(e)) => fail(&e, 1),
        Err(RunError::Panic(e)) => fail(&e, surucu::PANIC_EXIT),
    }
}

/// `denetle --json` satırları.
#[unsafe(no_mangle)]
unsafe extern "C" fn denetle(p: *mut u8, n: usize) {
    hook();
    // SAFETY: çağıran sayfa `ayir`dan aldığı yeri verir.
    let src = unsafe { text(p, n) };
    match surucu::check_json(Path::new("program.ent"), &src) {
        Ok(j) => output(j.as_bytes()),
        Err(e) => output(e.as_bytes()),
    }
}
