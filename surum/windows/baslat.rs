//! Windows programının ilk komutu ve Rust standart kütüphanesinin C çalışma ortamından beklediği birkaç ad.
//! Entobi paniklerde geri sarma yapmaz (`panic = "abort"`): `_Unwind_*` adlarına yalnız hazır kütüphanenin içinden değinilir, çağrılmazlar.
#![no_std]
#![allow(non_snake_case)]

unsafe extern "C" {
    fn main(sayı: i32, argümanlar: *const *const u8) -> i32;
}
unsafe extern "system" {
    fn ExitProcess(kod: u32) -> !;
}

#[unsafe(no_mangle)]
extern "C" fn mainCRTStartup() -> ! {
    // Rust argümanları işletim sisteminden kendisi okur (`GetCommandLineW`).
    // SAFETY: `main`i rustc üretir; argüman dizisine bakmaz.
    unsafe { ExitProcess(main(0, core::ptr::null()) as u32) }
}

/// GCC'nin kurucu işlevleri çalıştırdığı yer; Rust'ta kurucu yok.
#[unsafe(no_mangle)]
extern "C" fn __main() {}

/// Kayıtlı işler süreç biterken çalışmaz; standart kütüphane çıktı tamponunu kendisi boşaltır.
#[unsafe(no_mangle)]
extern "C" fn atexit(_: usize) -> i32 {
    0
}

/// İşlemci hatasında Windows'un sorduğu yer: 1, "ben ilgilenmiyorum, aramayı sürdür".
#[unsafe(no_mangle)]
extern "C" fn _GCC_specific_handler() -> i32 {
    1
}

macro_rules! çağrılmaz {
    ($($ad:ident)*) => {$(
        #[unsafe(no_mangle)]
        extern "C" fn $ad() -> ! {
            unsafe { ExitProcess(101) }
        }
    )*};
}
çağrılmaz! {
    _Unwind_SetIP _Unwind_SetGR _Unwind_Resume _Unwind_GetTextRelBase _Unwind_GetRegionStart _Unwind_GetLanguageSpecificData
    _Unwind_GetIPInfo _Unwind_GetDataRelBase
}
