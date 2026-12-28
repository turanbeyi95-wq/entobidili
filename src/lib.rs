//! Entobi: tamamen Türkçe, statik tipli, hızlı bir programlama dili.
//!
//! Derleme hattı:
//! kaynak → [sozcuk] simgeler → [cozumleyici] AST → [denetci] tipli IR
//!        → [uretici] bayt kodu → [vm] çalıştırma
//!
//! Dış bağımlılık yoktur; her katman bu depodadır.

pub mod agac;
mod arama;
pub mod aygit;
pub mod bellek;
pub mod bicimleyici;
pub mod birim;
pub mod bitler;
pub mod cozumleyici;
pub mod dar_sayi;
pub mod deneme;
pub mod denetci;
pub mod dilim;
pub mod erisim;
pub mod gorev_denetimi;
pub mod guvensiz;
pub mod harf_sayisi;
pub mod hata;
mod kayit;
pub mod kisit;
pub mod komut;
pub mod kopya_uyarisi;
pub mod kutuphane;
pub mod matematik;
pub mod notlar;
pub mod ortam;
pub mod para;
pub mod sabit_dizi;
pub mod sahiplik;
#[cfg(not(target_arch = "wasm32"))]
pub mod satir;
pub mod soru;
pub mod sozcuk;
pub mod sozlesme;
#[cfg(not(target_arch = "wasm32"))]
pub mod sunucu;
pub mod supheli;
pub mod surucu;
#[cfg(target_arch = "wasm32")]
mod tarayici;
pub mod tip;
pub mod turkce;
pub mod uretici;
pub mod vm;

pub const SURUM: &str = env!("CARGO_PKG_VERSION");
#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
mod windows_program;
pub mod yabanci;
pub mod yerel;
pub mod yerlesim;
mod yok_bilgisi;
