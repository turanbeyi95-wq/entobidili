//! `güvensiz "gerekçe" ifade` ve `bellek<T>(adres, n)` (öneri 009, §7).
//!
//! İddia, yazıldığı fonksiyonun bağlamına bağlıdır: isimsiz fonksiyonun gövdesi, varsayılan değer ve genel örnek kendi bağlamında
//! denetlendiği için dıştaki `güvensiz`i görmez. `bellek` sahipsiz bir dizidir; yalnız `dilim<T>` argümanında, gizli bir yerelde yaşar.

use crate::agac::*;
use crate::denetci::Checker;
use crate::hata::{Diagnostic, Span};
use crate::kutuphane::imzalar::Native;
use crate::sozcuk::Tok;
use crate::tip::{E, EK, Num, Ty};

/// Sanal makinenin reddi.
pub const YALNIZ_DERLENIR: &str = "bu program ham bellek kullanıyor; yalnız derlenerek çalışır";

/// Süren `güvensiz`: hangi bağlamda yazıldı, onu isteyen bir işlem görüldü mü?
#[derive(Clone)]
pub(crate) struct Claim {
    depth: usize,
    used: bool,
}

/// `bellek<T>(…)`in kendisi mi? Sahibi olmayan dizidir: kopyalanmaz, bırakılmaz.
pub(crate) fn is_memory(e: &E) -> bool {
    matches!(e.kind, EK::Native(n, _) if n == Native::HamBellek as u16)
}

/// Kaynaktaki gerekçeler: (yer, metin). Kaynak hatasız derlenmiş olmalı; o zaman `güvensiz` adının ardındaki metin yalnız gerekçe
/// olabilir. Simgelerden okunur: çağrılmayan genel fonksiyonun gövdesi ve metin içi ifade de listelenir.
pub fn claims(text: &str) -> Vec<(u32, String)> {
    let toks = crate::sozcuk::lex(text).0;
    let pairs = toks.iter().zip(toks.iter().skip(1));
    let found = pairs.filter_map(|(a, b)| match (&a.tok, &b.tok) {
        (Tok::Ident(w), Tok::Str(s)) if w == "güvensiz" => Some((a.span.start, s.replace('\n', " "))),
        _ => None,
    });
    found.collect()
}

/// x86 giriş/çıkış kapısı mı (öneri 016)?
pub fn is_port(n: Native) -> bool {
    use Native::*;
    matches!(n, KapiOku8 | KapiOku16 | KapiOku32 | KapiYaz8 | KapiYaz16 | KapiYaz32)
}

impl Checker {
    /// `f` içindeki ham işlemlere izin verir; `head` gerekçenin yeridir.
    pub(crate) fn claimed<R>(&mut self, head: Span, f: impl FnOnce(&mut Self) -> R) -> R {
        let errors = self.errors.len();
        let outer = self.claim.replace(Claim { depth: self.ctx_depth(), used: false });
        let r = f(self);
        let used = self.claim.take().is_some_and(|c| c.used);
        self.claim = outer;
        if !used && self.errors.len() == errors {
            self.err(
                Diagnostic::error("T119", "burada 'güvensiz' gerekmiyor", head)
                    .note("yalnız bellek<T>(…), aygıt<T>(…), kapıOku/kapıYaz ve 'güvensiz fonksiyon' çağrısı ister; boşa yazılan gerekçe okuyanı yanıltır")
                    .note("isimsiz fonksiyonun gövdesi kapsanmaz; o gövde sonra çalışır, kendi gerekçesini yazar")
                    .suggest("'güvensiz' ve gerekçesini silin"),
            );
        }
        r
    }

    /// `what` bir iddia ister; yoksa hata.
    pub(crate) fn need_claim(&mut self, what: &str, sp: Span) {
        let depth = self.ctx_depth();
        let near = self.claim.is_some();
        if let Some(c) = self.claim.as_mut().filter(|c| c.depth == depth) {
            c.used = true;
            return;
        }
        let mut d = Diagnostic::error("T119", format!("{what} 'güvensiz' ister"), sp)
            .note("doğruluğunu derleyici denetleyemez; neden doğru olduğunu yazan üstlenir")
            .suggest("başına yazın: güvensiz \"neden doğru olduğu\" ...");
        if near {
            d = d.note("dıştaki 'güvensiz' isimsiz fonksiyonun gövdesini kapsamaz; gövde sonra çalışır");
        }
        self.err(d);
    }

    /// `bellek<T>(adres, n)`; yalnız `slice_source` çağırır.
    pub(crate) fn memory(&mut self, t: &TypeExpr, args: &[Arg], sp: Span) -> E {
        self.need_claim("'bellek<T>(…)'", sp);
        self.raw_memory = true;
        let names = ["adres", "n"].map(String::from);
        let a = self.check_args("bellek", &names, &[Ty::Num(Num::U64), Ty::Int], args, sp);
        let bad = |what: String| {
            Diagnostic::error("T120", what, t.span())
                .note("her bit dizilimi geçerli olan tipler: tam sayılar, ondalık ve bitler")
                .suggest("yerleşimli yapı için: bellek<bayt>(…) ve dilimi alan fonksiyonda Tip.baytlardan(d, sıra)")
        };
        let ty = match t {
            TypeExpr::Named(n) if self.is_type_param(&n.text) => {
                self.err(bad(format!("'bellek<{}>' tip parametresiyle yazılamaz", n.text)));
                Ty::Unknown
            }
            _ => self.resolve_type(t),
        };
        match ty {
            Ty::Int | Ty::Float | Ty::Num(_) | Ty::Bits(..) => {
                E { kind: EK::Native(Native::HamBellek as u16, a), ty: Ty::array(ty), span: sp }
            }
            Ty::Unknown => E { kind: EK::Nil, ty: Ty::Unknown, span: sp },
            _ => {
                let tn = self.tn(&ty);
                self.err(bad(format!("'bellek<{tn}>' olamaz: baytlardan geçersiz bir '{tn}' kurulabilirdi")));
                E { kind: EK::Nil, ty: Ty::Unknown, span: sp }
            }
        }
    }

    /// `dilim<T>` argümanı dışında yazılan `bellek<T>(…)`.
    pub(crate) fn memory_as_value(&mut self, t: &TypeExpr, args: &[Arg], sp: Span) -> E {
        let _ = self.memory(t, args, sp);
        self.err(
            Diagnostic::error("T120", "'bellek' yalnız 'dilim<T>' bekleyen argümanda yazılır", sp)
                .note("saklanabilseydi, geri verilmiş belleği gösteren bir değer kalırdı")
                .suggest("belleği dilim alan bir fonksiyona verin; saklamak için orada kopyalayın: d.dizi()"),
        );
        E { kind: EK::Nil, ty: Ty::Unknown, span: sp }
    }
}
