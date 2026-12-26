//! Çalışma anı dışlayıcılığı (öneri 005, 4.4): `değiştir` ile verilmiş küresel yere, çağrı sürerken başka yoldan dokunmak paniktir.
//!
//! Hangi çağrıların işaretleneceğini ve hangi erişimlerin denetleneceğini `erisim::loans` söyler (sanal makineyle ortak). Ödünç verilebilen
//! her yerin sabit bir sözcüğü vardır: 0 kapalı, değilse kaçıncı açılan ödünç. Hepsi son küreselden sonraki adsız bölgededir:
//! `[açık ödünç sayısı][yer 0][yer 1]…`; ödünç vermeyen programda bölge de denetim de yoktur. Aynı yer iç içe açılabilir (`değiştir m = k.d[0]`
//! bağlaması tek başına erişim değildir). Panik programı bitirdiği için açık kalan işaret zararsızdır.

use super::ara::{Bin, Lower, Op, Piece, V};
use super::deger::Loc;
use super::x86::Cc;
use crate::erisim::{GPath, Loans, gpath_overlaps, place_name};
use crate::hata::Span;
use crate::tip::GlobalId;

/// Ödünç verilebilen yerler, değişmez sırada (derleme tekrarlanabilir kalsın).
pub fn places(l: &Loans) -> Vec<GPath> {
    let mut v: Vec<GPath> = l.sites.values().flatten().cloned().collect();
    v.sort();
    v.dedup();
    v
}

impl Lower<'_> {
    fn loan_words(&mut self) -> Loc {
        let d = self.tmp();
        self.put(Op::GlobalAddr(d, self.c.globals.len() as u32, None));
        Loc::Mem(V::R(d), 0)
    }

    /// Bu konumdaki çağrının ödünç verdiği yerler.
    fn lent(&self, sp: Span) -> Vec<u32> {
        let site = self.loans.sites.get(&(self.fid, sp.start, sp.end));
        let at = |p: &GPath| self.loan_places.iter().position(|q| q == p).expect("iç hata: sırasız ödünç") as u32;
        site.map_or(vec![], |v| v.iter().map(at).collect())
    }

    pub fn lends(&self, sp: Span) -> bool {
        self.loans.sites.contains_key(&(self.fid, sp.start, sp.end))
    }

    /// Çağrıdan hemen önce, argümanlar hazırken. Aynı yer dışarıda da açıksa ilk açılışı durur; dönen eski sözcükleri `loan_end` geri koyar.
    pub fn loan_begin(&mut self, sp: Span) -> Vec<(u32, V)> {
        let mut open = Vec::new();
        for i in self.lent(sp) {
            let (l, old, held) = (self.loan_words(), self.tmp(), self.label());
            let n = self.load(l);
            let n = self.calc(Bin::Add, n, V::K(1));
            self.store(l, n);
            let w = self.load(l.at(1 + i));
            self.put(Op::Mov(old, w));
            self.put(Op::Br(Cc::Ne, V::R(old), V::K(0), held));
            self.store(l.at(1 + i), n);
            self.put(Op::Label(held));
            open.push((i, V::R(old)));
        }
        open
    }

    pub fn loan_end(&mut self, open: &[(u32, V)]) {
        for (i, old) in open {
            let l = self.loan_words();
            let n = self.load(l);
            let n = self.calc(Bin::Sub, n, V::K(1));
            self.store(l, n);
            self.store(l.at(1 + i), *old);
        }
    }

    /// Küresele erişimden önce; `sp`: kök düğümün konumu. Ana programın kendi kodu ödünç açıkken çalışmaz.
    pub fn loan_check(&mut self, g: GlobalId, sp: Span, line: u32) {
        if self.f.is_main || !self.loan_places.iter().any(|q| q.0 == g) {
            return;
        }
        let p = self.loans.access.get(&(self.fid, sp.start, sp.end)).filter(|p| p.0 == g).cloned().unwrap_or((g, Vec::new()));
        let held: Vec<u32> = (0..self.loan_places.len() as u32).filter(|i| gpath_overlaps(&self.loan_places[*i as usize], &p)).collect();
        if held.is_empty() {
            return;
        }
        let l = self.loan_words();
        let want = place_name(self.c, &p);
        let text = |s: &mut Self, i: u32| {
            let held = place_name(s.c, &s.loan_places[i as usize]);
            vec![Piece::Lit(s.str(&crate::erisim::loan_message(&held, &want)))]
        };
        if let [i] = held[..] {
            let (w, t) = (self.load(l.at(1 + i)), text(self, i));
            return self.put(Op::PanicIf(Cc::Ne, w, V::K(0), t, line));
        }
        // Birden çok açık ödünç örtüşüyorsa (`k` okunurken `k.a` ve `k.b`) ilk açılan söylenir.
        let (first, none) = (self.tmp(), self.label());
        self.put(Op::Mov(first, V::K(i64::MAX)));
        for i in &held {
            let (w, skip) = (self.load(l.at(1 + i)), self.label());
            self.put(Op::Br(Cc::E, w, V::K(0), skip));
            self.put(Op::Br(Cc::Ge, w, V::R(first), skip));
            self.put(Op::Mov(first, w));
            self.put(Op::Label(skip));
        }
        self.put(Op::Br(Cc::E, V::R(first), V::K(i64::MAX), none));
        for i in held {
            let (w, t) = (self.load(l.at(1 + i)), text(self, i));
            self.put(Op::PanicIf(Cc::E, w, V::R(first), t, line));
        }
        self.put(Op::Label(none));
    }
}
