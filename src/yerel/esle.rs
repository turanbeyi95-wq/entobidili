//! `eşle`nin hangi kola gideceği. Az kalıpta kollar sırayla denenir. Çok kalıpta sıralanan değerler ikiye bölünerek aranır: 57 durumlu
//! çeşitte 28 yerine 6 karşılaştırma. Metnin anahtarı ilk 8 baytıdır; arkasında en az 8 sıfır bayt durduğu için (`metin.rs`, değişmez 2)
//! okumak her boyda geçerlidir ve 8 bayta sığan sözcük, boyu da tutuyorsa odur: işlev çağrılmaz.

use super::ara::{FCc, Lower, Op, V};
use super::deger::{Loc, Rt};
use super::ondalik::num;
use super::x86::Cc;
use crate::tip::*;

type Arm = (Vec<IrPat>, Vec<S>);

/// Bu sayıdan az kalıp sırayla denenir.
const MANY: usize = 5;
/// Aramanın sonunda sırayla denenen aralık sayısı.
const FEW: usize = 3;

/// Kalıbın tuttuğu tam sayı aralığı.
fn span(p: &IrPat) -> Option<(i64, i64)> {
    match p {
        IrPat::Int(n) => Some((*n, *n)),
        IrPat::Bool(b) => Some((*b as i64, *b as i64)),
        IrPat::Variant(t, _) => Some((*t as i64, *t as i64)),
        IrPat::Range(a, b) => Some((*a, *b)),
        IrPat::Str(_) | IrPat::Float(_) => None,
    }
}

/// Metnin ilk 8 baytı; kısaysa sonu sıfır.
fn head(s: &str) -> i64 {
    let mut b = [0; 8];
    let n = s.len().min(8);
    b[..n].copy_from_slice(&s.as_bytes()[..n]);
    i64::from_le_bytes(b)
}

impl Lower<'_> {
    /// Kollar çoksa: hepsinin seçimi burada yapılır. Kolların etiketleri ve hiçbiri uymazsa gidilecek yer.
    pub fn dispatch(&mut self, x: V, arms: &[Arm]) -> Option<(Vec<u32>, u32)> {
        let all: Vec<(usize, &IrPat)> = arms.iter().enumerate().flat_map(|(k, a)| a.0.iter().map(move |p| (k, p))).collect();
        if all.len() < MANY {
            return None;
        }
        if all.iter().all(|(_, p)| matches!(p, IrPat::Str(_))) {
            return Some(self.dispatch_text(x, arms.len(), &all));
        }
        let mut ks: Vec<(i64, i64, usize)> = all.iter().map(|(k, p)| span(p).map(|(a, b)| (a, b, *k))).collect::<Option<_>>()?;
        ks.retain(|k| k.0 <= k.1);
        ks.sort_unstable();
        // Üst üste binen aralıklarda ilk yazılan kol kazanır: sırayla denenir.
        if ks.windows(2).any(|w| w[1].0 <= w[0].1) {
            return None;
        }
        let (hits, miss): (Vec<u32>, u32) = (arms.iter().map(|_| self.label()).collect(), self.label());
        let ks: Vec<(i64, i64, u32)> = ks.into_iter().map(|(a, b, k)| (a, b, hits[k])).collect();
        self.search(x, &ks, miss);
        Some((hits, miss))
    }

    fn dispatch_text(&mut self, x: V, arms: usize, all: &[(usize, &IrPat)]) -> (Vec<u32>, u32) {
        let (hits, miss): (Vec<u32>, u32) = ((0..arms).map(|_| self.label()).collect(), self.label());
        // Başları aynı olanlar bir arada, yazıldıkları sırayla.
        let mut same: Vec<(i64, Vec<(&str, u32)>)> = Vec::new();
        for (k, p) in all {
            let IrPat::Str(s) = p else { unreachable!("iç hata: metin kalıbı değil") };
            match same.iter_mut().find(|g| g.0 == head(s)) {
                Some(g) => g.1.push((s, hits[*k])),
                None => same.push((head(s), vec![(s, hits[*k])])),
            }
        }
        same.sort_unstable_by_key(|g| g.0);
        let groups: Vec<(i64, i64, u32)> = same.iter().map(|g| (g.0, g.0, self.label())).collect();
        let (len, w) = (self.load(Loc::Mem(x, 0)), self.load(Loc::Mem(x, 8)));
        self.search(w, &groups, miss);
        for ((_, words), (_, _, l)) in same.iter().zip(groups) {
            self.put(Op::Label(l));
            for (s, hit) in words {
                if s.len() <= 8 {
                    self.put(Op::Br(Cc::E, len, V::K(s.len() as i64), *hit));
                } else {
                    self.text_eq(x, s, *hit);
                }
            }
            self.put(Op::Jmp(miss));
        }
        (hits, miss)
    }

    fn text_eq(&mut self, x: V, s: &str, hit: u32) {
        let (t, k) = (self.tmp(), self.str(s));
        self.put(Op::Str(t, k));
        let r = self.rt(Rt::StrEq, vec![x, V::R(t)]);
        self.put(Op::Br(Cc::Ne, r, V::K(0), hit));
    }

    /// Artan sıradaki ayrık aralıklarda ikiye bölerek arama.
    fn search(&mut self, x: V, ks: &[(i64, i64, u32)], miss: u32) {
        if ks.len() <= FEW {
            for (a, b, hit) in ks {
                self.in_span(x, *a, *b, *hit);
            }
            return self.put(Op::Jmp(miss));
        }
        let (low, high) = ks.split_at(ks.len() / 2);
        let left = self.label();
        self.put(Op::Br(Cc::Lt, x, V::K(high[0].0), left));
        self.search(x, high, miss);
        self.put(Op::Label(left));
        self.search(x, low, miss);
    }

    fn in_span(&mut self, x: V, a: i64, b: i64, hit: u32) {
        if a == b {
            return self.put(Op::Br(Cc::E, x, V::K(a), hit));
        }
        let skip = self.label();
        self.put(Op::Br(Cc::Lt, x, V::K(a), skip));
        self.put(Op::Br(Cc::Le, x, V::K(b), hit));
        self.put(Op::Label(skip));
    }

    /// Kolun başı: seçim önceden yapıldıysa (`far`) yalnız etiketi, değilse kalıpları sırayla dener. Uymayınca gidilecek etiket.
    pub fn enter_arm(&mut self, x: V, pats: &[IrPat], far: Option<u32>) -> u32 {
        let (hit, next) = (far.unwrap_or_else(|| self.label()), self.label());
        if far.is_none() {
            for p in pats {
                match (span(p), p) {
                    (Some((a, b)), _) => self.in_span(x, a, b, hit),
                    (_, IrPat::Str(s)) => self.text_eq(x, s, hit),
                    (_, IrPat::Float(f)) => self.put(Op::FBr(FCc::Eq, x, num(*f), true, hit)),
                    _ => unreachable!("iç hata: kalıp"),
                }
            }
            self.put(Op::Jmp(next));
        }
        self.put(Op::Label(hit));
        next
    }
}
