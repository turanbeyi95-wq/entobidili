//! `bul`un eski anlamıyla (-1: bulunamadı) yazılmış sınamalar (öneri 013).
//!
//! `bul` artık `tam?` verir. `i == -1` tip denetiminden geçer ve hep yanlış olur; bu yüzden `bul` sonucunun
//! -1 ile sınanması hatadır ve makine düzeltmesi taşır.

use crate::agac::{BinOp, Expr, ExprKind, UnOp};
use crate::denetci::Checker;
use crate::hata::{Diagnostic, Span};
use crate::kutuphane::imzalar::Native;
use crate::tip::{E, EK, Ty};

impl Checker {
    /// `bul` çağrısı ya da ondan ilk değer almış değişken mi?
    pub(crate) fn is_search(&mut self, e: &E) -> bool {
        match &e.kind {
            EK::Native(n, _) => matches!(Native::ALL[*n as usize], Native::MetinBul | Native::DiziBul),
            EK::Local(id) => self.cx().searches.contains(id),
            EK::Global(id) => self.global_searches.contains(id),
            _ => false,
        }
    }

    /// `i < 0`, `i == -1`, `i >= 0`… : `yok` sınaması olarak yazılması gerekenler. Hata verildiyse doğru.
    pub(crate) fn old_search_test(&mut self, op: BinOp, l: &Expr, r: &Expr, le: &E, re: &E, sp: Span) -> bool {
        // `0 > i` biçimi ters çevrilir.
        let (op, x, n, swapped) = match (literal(l), literal(r)) {
            (_, Some(n)) if self.is_search(le) => (op, l, n, false),
            (Some(n), _) if self.is_search(re) => (flip(op), r, n, true),
            _ => return false,
        };
        let missing = match (op, n) {
            (BinOp::Lt, 0) | (BinOp::Le | BinOp::Eq, -1) => true,
            (BinOp::Ge, 0) | (BinOp::Gt | BinOp::Ne, -1) => false,
            _ => return false,
        };
        let to = if missing { "== yok" } else { "!= yok" };
        let d = Diagnostic::error("T123", "'bul' bulamayınca -1 değil yok verir", sp)
            .note("sonucu 'tam?' tipindedir (öneri 013)")
            .suggest(format!("{}: ... {to}", if missing { "bulunamadı mı" } else { "bulundu mu" }));
        let d = if swapped {
            d.fix(Span { start: sp.start, end: x.span.start }, "").fix(Span { start: x.span.end, end: x.span.end }, format!(" {to}"))
        } else {
            d.fix(Span { start: x.span.end, end: r.span.end }, format!(" {to}"))
        };
        self.err(d);
        // Düzeltilen sınama değişkeni daraltır; daralmadığı için çıkacak yan hatalar gösterilmez.
        match (if swapped { re } else { le }).kind {
            EK::Local(id) => self.cx().forget_type(id),
            EK::Global(id) => self.globals[id as usize].ty = Ty::Unknown,
            _ => {}
        }
        true
    }
}

fn literal(e: &Expr) -> Option<i64> {
    match &e.kind {
        ExprKind::Int(n) => Some(*n),
        ExprKind::Char(c) => Some(*c as i64),
        ExprKind::Paren(x) => literal(x),
        ExprKind::Unary(UnOp::Neg, x) => literal(x).map(|n| -n),
        _ => None,
    }
}

fn flip(op: BinOp) -> BinOp {
    match op {
        BinOp::Lt => BinOp::Gt,
        BinOp::Le => BinOp::Ge,
        BinOp::Gt => BinOp::Lt,
        BinOp::Ge => BinOp::Le,
        o => o,
    }
}
