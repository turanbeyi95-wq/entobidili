//! İki kodlayıcının ortak yanı: baytlar, etiketler ve kodun yeri.

use super::elf::Layout;

pub type Label = usize;

/// Komutun gösterdiği yer. Verinin yeri kodun boyu bilinince belli olur (`uret.rs`, `emit_at`): hepsi `finish`te yazılır.
#[derive(Clone, Copy)]
pub enum To {
    Label(Label),
    /// Sıfır dolu verideki uzaklık.
    Bss(u32),
    /// İçe aktarma bölümündeki uzaklık (Windows).
    Iat(u32),
}

#[derive(Default)]
pub struct Code {
    pub buf: Vec<u8>,
    labels: Vec<Option<usize>>,
    pub at: Layout,
}

impl Code {
    pub fn label(&mut self) -> Label {
        self.labels.push(None);
        self.labels.len() - 1
    }

    pub fn bind(&mut self, l: Label) {
        debug_assert!(self.labels[l].is_none());
        self.labels[l] = Some(self.buf.len());
    }

    pub fn here(&mut self) -> Label {
        let l = self.label();
        self.bind(l);
        l
    }

    pub fn addr(&self, l: Label) -> usize {
        self.labels[l].expect("iç hata: yeri belirsiz etiket")
    }

    /// Kodun başına uzaklık.
    pub fn place(&self, to: To) -> i64 {
        match to {
            To::Label(l) => self.addr(l) as i64,
            To::Bss(off) => self.at.bss as i64 + off as i64 - self.at.code as i64,
            To::Iat(off) => self.at.iat as i64 + off as i64 - self.at.code as i64,
        }
    }

    /// Uzunluk `n`nin katı olana dek `fill` ekler.
    pub fn pad(&mut self, n: usize, fill: u8) {
        self.buf.resize(self.buf.len().next_multiple_of(n), fill);
    }

    pub fn b(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }
}

/// Kodlayıcı, ortak yanına kendisiymiş gibi erişir.
macro_rules! has_code {
    ($asm:ty) => {
        impl std::ops::Deref for $asm {
            type Target = $crate::yerel::kod::Code;

            fn deref(&self) -> &Self::Target {
                &self.code
            }
        }

        impl std::ops::DerefMut for $asm {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.code
            }
        }
    };
}
pub(super) use has_code;
