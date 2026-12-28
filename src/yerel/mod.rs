//! Yerel derleme (TASARIM §11, `entobi derle`): tipli IR → doğrusal ara kod (`ara.rs`) → x86-64 → ELF.
//! Çıktı tek dosyadır; sanal makine, libc ve çöp toplayıcı içermez. Kapsam: `tam`, `ondalık`, `mantık`, `metin`
//! (`metin.rs`, `yontem.rs`; sayı biçimleri `bicim.rs`), `yapı` ve `dizi` (`deger.rs`, `dizi.rs`), çeşit ve `T?` (`cesit.rs`),
//! `harita` (`harita.rs`), fonksiyon ve fonksiyon değeri (`fonksiyon.rs`), iki kanallı hata, dosyalar (`dosya.rs`), saat ve rastgele sayı (`saat.rs`), matematik (`matematik.rs`), görevler (`gorev.rs`), `yaz`, panik ve çağrı yığını. Bilinen kapsam dışı yapı yok; çevrilemeyen yapı derleme hatasıdır (Y001).

mod acik_dosya;
mod ag;
mod ara;
mod arayuz;
mod arm64;
mod arm_uret;
mod atama_denetimi;
mod aygit;
mod bicim;
mod cekirdek;
mod cesit;
mod dar;
mod deger;
mod dizi;
mod dongu;
mod dosya;
mod elf;
mod esle;
mod fonksiyon;
mod girdi;
mod gorev;
mod harita;
mod klasor;
mod kod;
mod matematik;
mod metin;
mod odunc;
mod ondalik;
mod pe;
mod program;
mod saat;
mod sayi;
mod sistem;
mod soket;
mod tekrar;
mod uret;
mod windows;
mod windows_ag;
pub(crate) mod windows_dosya;
pub(crate) mod windows_program;
mod x86;
mod yazmac;
mod yerine;
mod yontem;

use crate::denetci::Checker;
use crate::hata::{Diagnostic, Source};
use crate::tip::FuncId;
pub use sistem::Target;
use std::sync::Arc;

/// Bellek denetim kipi (`ENTOBI_YEREL_DENETIM=1`, yalnız sınama): bırakılan bellek zehirlenir, sonda canlı parça kalırsa çıkış kodu 99.
fn check_mode() -> bool {
    std::env::var_os("ENTOBI_YEREL_DENETIM").is_some_and(|v| v == "1")
}

/// Çekirdeğin ekranı (`standart/ekran`): sabitlerini kuran ana programları, `bas` ve `hazırla` yordamları.
pub struct Console {
    pub mains: Vec<FuncId>,
    pub print: FuncId,
    pub ready: FuncId,
}

/// Programı çalıştırılabilir dosyanın baytlarına çevirir. Hata: kaynak sırası ve tanı.
/// `console`: yalnız çekirdekte.
pub fn compile(
    c: &Checker,
    sources: &[Arc<Source>],
    mains: &[FuncId],
    console: Option<Console>,
    target: Target,
) -> Result<Vec<u8>, Vec<(u32, Diagnostic)>> {
    let mut prog = ara::lower(c, sources, mains, console, target)?;
    Ok(uret::emit(&mut prog, target))
}
