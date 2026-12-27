//! Metin: değişmez baytlar, tek sözcüklük tutamaç. Tutamaç boya bakar: `[sayaç][boy][baytlar…]`, tutamaç = `boy`un adresi.
//!
//! Değişmezler:
//! 1. Sayaç sözcüğünün üst yarısı metni tutan yerlerin sayısıdır; 0 (ya da taşıp eksi): hiç bırakılmaz (sabit metinler).
//!    Alt yarısı harf sayısı + 1, 0 ise henüz sayılmamıştır (`yontem.rs`); baytlar değişince sıfırlanır.
//! 2. Baytlardan sonra en az 8 sıfır bayt vardır ve parça her zaman boy + `EXTRA` bayt istenmiş boydadır:
//!    sözcük sözcük kopyalama sonu 7 bayta kadar aşabilir, sınıf da boydan bulunur (kapasite saklanmaz).
//! 3. İfade sonucu ödünçtür (`expr`): yeni kurulan metin fonksiyonun geçici bölgesinde durur; bir yere yazmak sayacı artırır.

use super::ara::{Bin, Lower, Op, Piece, V};
use super::deger::{Loc, Rt};
use super::x86::Cc;
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

/// Sayaç + boy + sondaki sıfır sözcük.
const EXTRA: i64 = 24;
/// Bu boydan uzun baytlar `rep movsq` ile kopyalanır.
const LONG: i64 = 256;
/// Sayaç sözcüğünde bir tutan.
const ONE: i64 = 1 << 32;
/// Tam ve ondalık yazımının çerçevedeki yeri (sözcük): boy + en çok 32 bayt.
const NUM: u32 = 5;

/// Yeni metin kuran (ödünç olmayan) ifade mi?
pub fn builds(e: &E) -> bool {
    e.ty == Ty::Str
        && !matches!(
            e.kind,
            EK::Str(_)
                | EK::Local(_)
                | EK::Global(_)
                | EK::Field(..)
                | EK::Index(_, _, IndexKind::Array)
                | EK::Unwrap(_)
                | EK::VariantField(..)
                | EK::Seq(..)
                | EK::Nil
        )
        && !matches!(&e.kind, EK::ToStr(x) if x.ty == Ty::Str)
}

/// Yalnız alanlarla ulaşılan aynı yer mi?
fn same_place(a: &E, b: &E) -> bool {
    match (&a.kind, &b.kind) {
        (EK::Local(x), EK::Local(y)) => x == y,
        (EK::Global(x), EK::Global(y)) => x == y,
        (EK::Field(x, i), EK::Field(y, j)) => i == j && same_place(x, y),
        _ => false,
    }
}

/// Birleştirmenin yaprakları, soldan sağa.
fn leaves<'a>(e: &'a E, out: &mut Vec<&'a E>) {
    match &e.kind {
        EK::Interp(xs) => xs.iter().for_each(|x| leaves(x, out)),
        EK::Bin(IrBin::Concat, a, b) => {
            leaves(a, out);
            leaves(b, out);
        }
        EK::ToStr(x) if x.ty == Ty::Str => leaves(x, out),
        _ => out.push(e),
    }
}

impl Lower<'_> {
    // ---- sahiplik ----

    /// Ödünç metni tutan bir yer daha.
    pub fn retain(&mut self, v: V) {
        let save = self.free;
        let (at, skip, n) = (Loc::Mem(v, -8), self.label(), self.tmp());
        let c = self.load(at);
        self.put(Op::Br(Cc::Lt, c, V::K(ONE), skip));
        self.put(Op::Wrap(Bin::Add, n, c, V::K(ONE)));
        self.store(at, V::R(n));
        self.put(Op::Label(skip));
        self.free = save;
    }

    /// Çağırana geçecek metin.
    pub fn own_text(&mut self, e: &E) -> V {
        let l = match e.kind {
            EK::Local(id) if matches!(self.places.get(&id), Some(Loc::Frame(_))) && !self.lends.is_lent(id) => self.places[&id],
            _ => {
                let t = self.temp(&Ty::Str);
                self.into(e, t);
                t
            }
        };
        let (r, v) = (self.tmp(), self.load(l));
        self.put(Op::Mov(r, v));
        self.store(l, V::K(0));
        V::R(r)
    }

    // ---- kurma ----

    /// Çerçevede ham çalışma alanı.
    pub fn scratch(&mut self, words: u32) -> Loc {
        let l = Loc::Frame(super::deger::FIX + self.f.fixed);
        self.f.regions.push((self.f.fixed, words));
        self.f.fixed += words;
        l
    }

    /// Yazılacak parçaların metin tutamaçları.
    fn texts(&mut self, ps: &[Piece]) -> Vec<V> {
        let mut out = Vec::new();
        for p in ps {
            out.push(match *p {
                Piece::Str(v) => v,
                Piece::Lit(k) => {
                    let d = self.tmp();
                    self.put(Op::Str(d, k));
                    V::R(d)
                }
                Piece::Int(v) | Piece::Float(v, _) | Piece::Nat(v, _) => {
                    let b = self.scratch(NUM);
                    let b = self.addr(b);
                    let f = match p {
                        Piece::Int(_) => Rt::IntText,
                        Piece::Nat(..) => Rt::NatText,
                        _ => Rt::FloatText,
                    };
                    self.rt(f, vec![v, b])
                }
                Piece::Bool(v) => {
                    let (d, yes, no, end) = (self.tmp(), self.str("doğru"), self.str("yanlış"), self.label());
                    self.put(Op::Str(d, yes));
                    self.put(Op::Br(Cc::Ne, v, V::K(0), end));
                    self.put(Op::Str(d, no));
                    self.put(Op::Label(end));
                    V::R(d)
                }
            });
        }
        out
    }

    /// `s` (sahip olunan ya da 0) ile parçaların birleşimi; `s` tüketilir.
    pub fn append(&mut self, s: V, ps: &[Piece]) -> V {
        let vs = self.texts(ps);
        let list = self.scratch(vs.len().max(1) as u32);
        for (i, v) in vs.iter().enumerate() {
            self.store(list.at(i as u32), *v);
        }
        let p = self.addr(list);
        self.rt(Rt::Append, vec![s, p, V::K(vs.len() as i64)])
    }

    /// Metin kuran ifadeyi boş bir yere yazar; başka türse `false`.
    pub fn text_into(&mut self, e: &E, dst: Loc) -> bool {
        if e.ty != Ty::Str {
            return false;
        }
        let v = match &e.kind {
            EK::Interp(_) | EK::Bin(IrBin::Concat, ..) | EK::ToStr(_) => {
                let mut ps = Vec::new();
                self.pieces(e, &mut ps, &[]);
                self.append(V::K(0), &ps)
            }
            EK::Str(s) => {
                let (d, k) = (self.tmp(), self.str(s));
                self.put(Op::Str(d, k));
                V::R(d)
            }
            EK::Call(f, args) => {
                let d = self.tmp();
                self.call(*f, args, super::deger::Dest::One(d), None, e.span);
                V::R(d)
            }
            EK::CallValue(f, args) => self.call_value(f, args, None, e),
            EK::CallIface(o, i, m, args) => self.call_iface(o, *i, *m, args, None, e),
            EK::Native(n, _) if !self.check_target(Native::ALL[*n as usize], e.span) => return true,
            EK::Native(n, args) if Native::ALL[*n as usize] == Native::ToStr => {
                let mut ps = Vec::new();
                self.show_piece(&args[0], &mut ps, &[]);
                self.append(V::K(0), &ps)
            }
            EK::Native(n, args) if Native::ALL[*n as usize] == Native::GorevSonuc => {
                let v = self.task_scalar(args, e);
                self.retain(v);
                v
            }
            EK::Native(n, args) if Native::ALL[*n as usize] == Native::HataIzi => self.trace_text(&args[0], false),
            EK::Native(n, args) => {
                match self.text_native(Native::ALL[*n as usize], args, e).or_else(|| self.format_native(Native::ALL[*n as usize], args, e))
                {
                    Some(v) => v,
                    None => return false,
                }
            }
            EK::Index(s, i, IndexKind::Str) => self.text_index(s, i, e),
            _ => return false,
        };
        self.store(dst, v);
        true
    }

    /// `yer = yer + …`: metin yerinde büyür. Uygun değilse `false`.
    pub fn grow_text(&mut self, place: &E, v: &E) -> bool {
        let mut xs = Vec::new();
        leaves(v, &mut xs);
        if v.ty != Ty::Str || xs.len() < 2 || !same_place(place, xs[0]) || self.later_writes(xs[0], &xs[1..]) {
            return false;
        }
        // Yerin kendisi yan etkiyle taşınamaz (yalnız alanlar); hazır olma denetimi öteki parçalardan önce.
        let (l, mut ps) = (self.read(place), Vec::new());
        for (i, x) in xs.iter().enumerate().skip(1) {
            self.pieces(x, &mut ps, &xs[i + 1..]);
        }
        let s = self.load(l);
        let r = self.append(s, &ps);
        self.store(l, r);
        true
    }

    /// Değerin yazılacak parçası (yapı ve dizinin gösterimi önce metin olarak kurulur).
    pub fn show_piece(&mut self, x: &E, out: &mut Vec<Piece>, later: &[&E]) {
        if !self.check_ty(&x.ty, x.span) {
            return;
        }
        match &x.ty {
            Ty::Str => self.pieces(x, out, later),
            Ty::Int | Ty::Num(_) | Ty::Bool | Ty::Float => {
                let v = self.operand(x, later);
                out.push(match x.ty {
                    Ty::Bool => Piece::Bool(v),
                    Ty::Float => self.float_piece(v),
                    _ => self.int_piece(&x.ty, v),
                });
            }
            Ty::Money => {
                let v = self.operand(x, later);
                out.extend(self.money_pieces(v));
            }
            Ty::Unit(u) => {
                let v = self.operand(x, later);
                let p = self.float_piece(v);
                out.push(p);
                let k = self.str(&format!(" {}", crate::birim::name(u)));
                out.push(Piece::Lit(k));
            }
            t => {
                let (l, r) = (if self.scalar(t) { self.boxed(x) } else { self.read(x) }, self.temp(&Ty::Str));
                let p = self.addr(l);
                let v = self.rt(Rt::Show(t.clone()), vec![V::K(0), p, V::K(0)]);
                self.store(r, v);
                let v = self.load(r);
                out.push(Piece::Str(v));
            }
        }
    }

    /// `-1249.90 TL`: işaret, lira, kuruşun iki basamağı.
    fn money_pieces(&mut self, v: V) -> [Piece; 6] {
        let (a, sign, plus) = (self.tmp(), self.tmp(), self.label());
        let (none, minus) = (self.str(""), self.str("-"));
        self.put(Op::Mov(a, v));
        self.put(Op::Str(sign, none));
        self.put(Op::Br(Cc::Ge, v, V::K(0), plus));
        // Sararak: en küçük tam da işaretsiz büyüklüğüne döner.
        let n = self.calc(Bin::Sub, V::K(0), v);
        self.put(Op::Mov(a, n));
        self.put(Op::Str(sign, minus));
        self.put(Op::Label(plus));
        let mut div = |q: bool, x: V, k: i64| {
            let d = self.tmp();
            self.put(Op::DivU(q, d, x, V::K(k)));
            V::R(d)
        };
        let (lira, k) = (div(true, V::R(a), 100), div(false, V::R(a), 100));
        let (tens, ones) = (div(true, k, 10), div(false, k, 10));
        [Piece::Str(V::R(sign)), Piece::Int(lira), self.lit("."), Piece::Int(tens), Piece::Int(ones), self.lit(" TL")]
    }

    fn boxed(&mut self, x: &E) -> Loc {
        let v = self.expr(x);
        let l = self.scratch(1);
        self.store(l, v);
        l
    }

    // ---- yardımcı gövdeler ----

    pub fn copy_bytes(&mut self, dst: V, src: V, len: V) {
        let (o, top, cont, end, long) = (self.tmp(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Mov(o, V::K(0)));
        self.put(Op::Br(Cc::Gt, len, V::K(LONG), long));
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        let (d, s) = (self.off(dst, V::R(o)), self.off(src, V::R(o)));
        let w = self.load(s);
        self.store(d, w);
        self.step(o, V::K(8));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Lt, V::R(o), len, top));
        self.put(Op::Jmp(end));
        self.put(Op::Label(long));
        let n = self.calc(Bin::Add, len, V::K(7));
        let n = self.calc(Bin::Div, n, V::K(8));
        self.put(Op::MoveMem(dst, src, n));
        self.put(Op::Label(end));
    }

    /// Boyu verilen, baytları yazılmamış yeni metin.
    pub fn new_text_body(&mut self, len: V) {
        let bytes = self.calc(Bin::Add, len, V::K(EXTRA));
        let p = self.rt(Rt::Alloc, vec![bytes]);
        self.store(Loc::Mem(p, 0), V::K(ONE));
        self.store(Loc::Mem(p, 8), len);
        let end = self.off(p, len);
        self.store(end.at(2), V::K(0));
        let s = self.calc(Bin::Add, p, V::K(8));
        self.put(Op::Ret(s, V::K(0)));
    }

    pub fn drop_text_body(&mut self, s: V) {
        let (at, end, last) = (Loc::Mem(s, -8), self.label(), self.label());
        let c = self.load(at);
        self.put(Op::Br(Cc::Lt, c, V::K(ONE), end));
        self.put(Op::Br(Cc::Lt, c, V::K(2 * ONE), last));
        let n = self.calc(Bin::Sub, c, V::K(ONE));
        self.store(at, n);
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(last));
        // Aynı adreste kurulacak yeni metin eskisinin imlecini kullanmasın.
        let (cursor, keep) = (self.cursor(), self.label());
        let of = self.load(cursor);
        self.put(Op::Br(Cc::Ne, of, s, keep));
        self.store(cursor, V::K(0));
        self.put(Op::Label(keep));
        let (p, len) = (self.addr(at), self.load(Loc::Mem(s, 0)));
        let bytes = self.calc(Bin::Add, len, V::K(EXTRA));
        self.rt(Rt::Free, vec![p, bytes]);
        self.put(Op::Label(end));
    }

    /// s + parçalar. Tek sahipli `s` aynı boy sınıfında kalıyorsa yerinde uzar; bu yüzden parça parça büyütme doğrusaldır.
    /// Boy en son yazılır: parçalardan biri `s`nin kendisi olabilir.
    pub fn append_body(&mut self, s: V, list: V, n: V) {
        let (old, total, i) = (self.tmp(), self.tmp(), self.tmp());
        let (none, top, cont) = (self.label(), self.label(), self.label());
        self.put(Op::Mov(old, V::K(0)));
        self.put(Op::Br(Cc::E, s, V::K(0), none));
        self.put(Op::Load(old, s, 0));
        self.put(Op::Label(none));
        let old = V::R(old);
        self.put(Op::Mov(total, old));
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        let at = self.tmp();
        self.put(Op::Lea(at, list, V::R(i)));
        let q = self.load(Loc::Mem(V::R(at), 0));
        let l = self.load(Loc::Mem(q, 0));
        self.step(total, l);
        self.step(i, V::K(1));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Lt, V::R(i), n, top));

        let (d, p) = (self.tmp(), self.tmp());
        let (fresh, fill) = (self.label(), self.label());
        self.put(Op::Br(Cc::E, s, V::K(0), fresh));
        let c = self.load(Loc::Mem(s, -8));
        self.put(Op::Br(Cc::Lt, c, V::K(ONE), fresh));
        self.put(Op::Br(Cc::Ge, c, V::K(2 * ONE), fresh));
        let (a, b) = (self.calc(Bin::Add, old, V::K(EXTRA)), self.calc(Bin::Add, V::R(total), V::K(EXTRA)));
        let (ka, kb) = (self.class(a).0, self.class(b).0);
        self.put(Op::Br(Cc::Ne, ka, kb, fresh));
        self.store(Loc::Mem(s, -8), V::K(ONE));
        self.put(Op::Mov(d, s));
        self.put(Op::Wrap(Bin::Add, p, s, V::K(8)));
        self.step(p, old);
        self.put(Op::Jmp(fill));
        self.put(Op::Label(fresh));
        let new = self.rt(Rt::NewText, vec![V::R(total)]);
        self.put(Op::Mov(d, new));
        self.put(Op::Wrap(Bin::Add, p, new, V::K(8)));
        self.put(Op::Br(Cc::E, s, V::K(0), fill));
        let from = self.calc(Bin::Add, s, V::K(8));
        self.copy_bytes(V::R(p), from, old);
        self.step(p, old);
        self.put(Op::Label(fill));

        let (top, cont, done) = (self.label(), self.label(), self.label());
        self.put(Op::Mov(i, V::K(0)));
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        self.put(Op::Lea(at, list, V::R(i)));
        let q = self.load(Loc::Mem(V::R(at), 0));
        let (l, from) = (self.load(Loc::Mem(q, 0)), self.calc(Bin::Add, q, V::K(8)));
        self.copy_bytes(V::R(p), from, l);
        self.step(p, l);
        self.step(i, V::K(1));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Lt, V::R(i), n, top));
        self.store(Loc::Mem(V::R(p), 0), V::K(0));
        self.store(Loc::Mem(V::R(d), 0), V::R(total));
        self.put(Op::Br(Cc::E, s, V::K(0), done));
        self.put(Op::Br(Cc::E, s, V::R(d), done));
        self.rt(Rt::DropText, vec![s]);
        self.put(Op::Label(done));
        self.put(Op::Ret(V::R(d), V::K(0)));
    }

    /// Tam sayının yazımı, verilen tampona.
    pub fn int_text_body(&mut self, v: V, buf: V) {
        let (p, x, n, lim) = (self.tmp(), self.tmp(), self.tmp(), self.tmp());
        let (min, plus, top, end) = (self.label(), self.label(), self.label(), self.label());
        self.put(Op::Wrap(Bin::Add, p, buf, V::K(8)));
        self.put(Op::Br(Cc::E, v, V::K(i64::MIN), min));
        self.put(Op::Mov(x, v));
        self.put(Op::Br(Cc::Ge, v, V::K(0), plus));
        self.bytes(p, "-");
        self.put(Op::Wrap(Bin::Sub, x, V::K(0), v));
        self.put(Op::Label(plus));
        self.put(Op::Mov(n, V::K(1)));
        self.put(Op::Mov(lim, V::K(10)));
        // 10^18 sığar, 10^19 sığmaz.
        let count = self.label();
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Lt, V::R(x), V::R(lim), count));
        self.step(n, V::K(1));
        self.put(Op::Br(Cc::E, V::R(n), V::K(19), count));
        self.put(Op::Wrap(Bin::Mul, lim, V::R(lim), V::K(10)));
        self.put(Op::Jmp(top));
        self.put(Op::Label(count));
        self.digits(p, V::R(x), V::R(n), V::R(n));
        self.step(p, V::R(n));
        self.put(Op::Jmp(end));
        self.put(Op::Label(min));
        self.bytes(p, "-9223372036854775808");
        self.put(Op::Label(end));
        let len = self.calc(Bin::Sub, V::R(p), buf);
        let len = self.calc(Bin::Sub, len, V::K(8));
        self.put(Op::Store(buf, 0, len));
        self.put(Op::Ret(buf, V::K(0)));
    }

    /// s + değerin iç içe gösterimi (sanal makinedeki `fmt_rec`).
    pub fn show_body(&mut self, t: &Ty, s: V, at: V, depth: V) {
        // Aygıt adresiyle yazılır; kayıtları okunmaz.
        let t = if matches!(t, Ty::Device(_)) { &Ty::Num(Num::U64) } else { t };
        let (cur, deep, end) = (self.tmp(), self.label(), self.label());
        self.put(Op::Mov(cur, s));
        self.put(Op::Br(Cc::Gt, depth, V::K(48), deep));
        let l = Loc::Mem(at, 0);
        match t {
            Ty::Str => {
                let v = self.load(l);
                let r = self.rt(Rt::Quote, vec![V::R(cur), v]);
                self.put(Op::Mov(cur, r));
            }
            Ty::Int | Ty::Num(_) | Ty::Bool | Ty::Float => {
                let v = self.load_ty(l, t);
                let p = match t {
                    Ty::Bool => Piece::Bool(v),
                    Ty::Float => self.float_piece(v),
                    _ => self.int_piece(t, v),
                };
                self.add(cur, &[p]);
            }
            Ty::Money => {
                let v = self.load_ty(l, t);
                let ps = self.money_pieces(v);
                self.add(cur, &ps);
            }
            Ty::Unit(u) => {
                let v = self.load_ty(l, t);
                let (p, k) = (self.float_piece(v), self.str(&format!(" {}", crate::birim::name(u))));
                self.add(cur, &[p, Piece::Lit(k)]);
            }
            Ty::Optional(_) | Ty::Enum(_) | Ty::Iface(_) if !self.scalar(t) => self.show_case(t, cur, l, depth),
            Ty::Enum(e) => {
                let v = self.load(l);
                let names: Vec<String> = self.c.enums[*e as usize].variants.iter().map(|v| v.name.clone()).collect();
                for (i, n) in names.iter().enumerate() {
                    let next = self.label();
                    self.put(Op::Br(Cc::Ne, v, V::K(i as i64), next));
                    self.add_lit(cur, n);
                    self.put(Op::Jmp(end));
                    self.put(Op::Label(next));
                }
            }
            Ty::Bits(s, _) => {
                let (v, info) = (self.load(l), &self.c.structs[*s as usize]);
                let (name, parts) = (info.name.clone(), info.bits.as_ref().unwrap().parts.clone());
                self.add_lit(cur, &format!("{name}("));
                // Yazılmış olabilecek ayrılmış bitler; adlı alan yazıldıysa `None`: virgül kesin.
                let mut unsure = Some(0u64);
                for p in &parts {
                    let save = self.free;
                    let x = if p.off > 0 { self.bit(super::ara::Bit::Shr, v, V::K(p.off as i64)) } else { v };
                    let x = if p.width < 64 { self.bit(super::ara::Bit::And, x, V::K(p.mask() as i64)) } else { x };
                    let y = if p.ty == Ty::Bool { Piece::Bool(x) } else { self.int_piece(&p.ty, x) };
                    let skip = self.label();
                    // Ayrılmış alan yalnız sıfır değilse yazılır.
                    if p.field.is_none() {
                        self.put(Op::Br(Cc::E, x, V::K(0), skip));
                    }
                    let comma = self.label();
                    if let Some(m) = unsure {
                        let any = self.bit(super::ara::Bit::And, v, V::K(m as i64));
                        self.put(Op::Br(Cc::E, any, V::K(0), comma));
                    }
                    self.add_lit(cur, ", ");
                    self.put(Op::Label(comma));
                    let k = self.str(&format!("{}: ", p.name));
                    self.add(cur, &[Piece::Lit(k), y]);
                    self.put(Op::Label(skip));
                    self.free = save;
                    unsure = unsure.filter(|_| p.field.is_none()).map(|m| m | p.mask() << p.off);
                }
                self.add_lit(cur, ")");
            }
            Ty::Array(x, _) => {
                self.add_lit(cur, "[");
                let (p, n) = (self.load(l), self.load(l.at(1)));
                self.each(x, n, |g, o| {
                    let first = g.label();
                    g.put(Op::Br(Cc::E, o, V::K(0), first));
                    g.add_lit(cur, ", ");
                    g.put(Op::Label(first));
                    let y = g.cell_at(x, p, o);
                    g.show_at(x, cur, y, depth);
                });
                self.add_lit(cur, "]");
            }
            Ty::Func(_) => self.show_func(cur, l),
            Ty::Map(..) => self.show_map(t, cur, l, depth, true),
            Ty::Struct(st) if self.c.structs[*st as usize].is_set() => {
                let t = self.c.structs[*st as usize].fields[0].1.clone();
                self.add_lit(cur, "küme(");
                self.show_map(&t, cur, l, depth, false);
                self.add_lit(cur, ")");
            }
            Ty::Struct(st) => {
                let info = &self.c.structs[*st as usize];
                let (name, fields) = (info.name.clone(), info.fields.clone());
                // Genel yapı tip argümansız yazılır.
                let name = name.split('<').next().unwrap();
                let (mut off, mut lead) = (0, format!("{name}("));
                // Başta ayrılmış alan varsa virgül çalışırken belli olur: `some`, bir alan yazıldı mı.
                let some = fields.first().is_some_and(|(f, _)| f == RESERVED_FIELD).then(|| self.tmp());
                if let Some(n) = some {
                    self.add_lit(cur, &lead);
                    self.put(Op::Mov(n, V::K(0)));
                    lead = String::new();
                }
                for (f, ty) in &fields {
                    let skip = self.label();
                    let reserved = f == RESERVED_FIELD;
                    // Gizli iç alanlar yazılmaz; ayrılmış alan yalnız sıfır değilse yazılır.
                    if reserved || field_named(f) {
                        if reserved {
                            self.skip_zero(ty, l.at(off), skip);
                        }
                        if let Some(n) = some.filter(|_| lead.is_empty()) {
                            let first = self.label();
                            self.put(Op::Br(Cc::E, V::R(n), V::K(0), first));
                            self.add_lit(cur, ", ");
                            self.put(Op::Label(first));
                            self.put(Op::Mov(n, V::K(1)));
                        }
                        self.add_lit(cur, &format!("{lead}{}: ", if reserved { "_" } else { f }));
                        self.show_at(ty, cur, l.at(off), depth);
                        if !reserved {
                            lead = ", ".into();
                        }
                    }
                    self.put(Op::Label(skip));
                    off += self.words(ty);
                }
                self.add_lit(cur, &if lead == ", " { ")".into() } else { format!("{lead})") });
            }
            _ => self.add_lit(cur, "yok"),
        }
        self.put(Op::Jmp(end));
        self.put(Op::Label(deep));
        self.add_lit(cur, "...");
        self.put(Op::Label(end));
        self.put(Op::Ret(V::R(cur), V::K(0)));
    }

    /// Ayrılmış alan (tam sayı ya da baytlar) sıfırsa `to`ya atlar.
    fn skip_zero(&mut self, t: &Ty, l: Loc, to: u32) {
        let save = self.free;
        match t {
            Ty::Array(x, _) => {
                let (p, n, found) = (self.load(l), self.load(l.at(1)), self.label());
                self.each(x, n, |g, o| {
                    let at = g.cell_at(x, p, o);
                    let v = g.load_ty(at, x);
                    g.put(Op::Br(Cc::Ne, v, V::K(0), found));
                });
                self.put(Op::Jmp(to));
                self.put(Op::Label(found));
            }
            t => {
                let v = self.load_ty(l, t);
                self.put(Op::Br(Cc::E, v, V::K(0), to));
            }
        }
        self.free = save;
    }

    pub fn show_at(&mut self, t: &Ty, cur: u32, l: Loc, depth: V) {
        let save = self.free;
        let (p, d) = (self.addr(l), self.calc(Bin::Add, depth, V::K(1)));
        let r = self.rt(Rt::Show(t.clone()), vec![V::R(cur), p, d]);
        self.put(Op::Mov(cur, r));
        self.free = save;
    }

    pub fn add(&mut self, cur: u32, ps: &[Piece]) {
        let save = self.free;
        let r = self.append(V::R(cur), ps);
        self.put(Op::Mov(cur, r));
        self.free = save;
    }

    pub fn add_lit(&mut self, cur: u32, s: &str) {
        let k = self.str(s);
        self.add(cur, &[Piece::Lit(k)]);
    }

    /// Metnin baytlarında gezer; gövde bayt değerini alır.
    pub fn each_byte(&mut self, s: V, body: impl FnOnce(&mut Self, V)) {
        let (p, end, top, cont) = (self.tmp(), self.tmp(), self.label(), self.label());
        let n = self.load(Loc::Mem(s, 0));
        self.put(Op::Wrap(Bin::Add, p, s, V::K(8)));
        self.put(Op::Wrap(Bin::Add, end, V::R(p), n));
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        let b = self.tmp();
        self.put(Op::LoadB(b, V::R(p), 0));
        body(self, V::R(b));
        self.step(p, V::K(1));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Ne, V::R(p), V::R(end), top));
    }

    /// s + tırnaklı ve kaçışlı metin.
    pub fn quote_body(&mut self, s: V, x: V) {
        const ESC: [(u8, u8); 4] = [(b'"', b'"'), (b'\\', b'\\'), (b'\n', b'n'), (b'\t', b't')];
        let (n, p) = (self.tmp(), self.tmp());
        let (len, q) = (self.load(Loc::Mem(x, 0)), self.str("\""));
        self.put(Op::Wrap(Bin::Add, n, len, V::K(2)));
        self.each_byte(x, |g, b| {
            for (from, _) in ESC {
                let y = g.set(Cc::E, b, V::K(from as i64));
                g.step(n, y);
            }
        });
        let slow = self.label();
        let extra = self.calc(Bin::Sub, V::R(n), len);
        self.put(Op::Br(Cc::Ne, extra, V::K(2), slow));
        let r = self.append(s, &[Piece::Lit(q), Piece::Str(x), Piece::Lit(q)]);
        self.put(Op::Ret(r, V::K(0)));
        self.put(Op::Label(slow));
        let t = self.rt(Rt::NewText, vec![V::R(n)]);
        self.put(Op::Wrap(Bin::Add, p, t, V::K(8)));
        self.bytes(p, "\"");
        self.each_byte(x, |g, b| {
            let (c, plain) = (g.tmp(), g.label());
            g.put(Op::Mov(c, b));
            for (from, to) in ESC {
                let next = g.label();
                g.put(Op::Br(Cc::Ne, b, V::K(from as i64), next));
                g.bytes(p, "\\");
                g.put(Op::Mov(c, V::K(to as i64)));
                g.put(Op::Jmp(plain));
                g.put(Op::Label(next));
            }
            g.put(Op::Label(plain));
            g.put(Op::StoreB(V::R(p), 0, V::R(c)));
            g.step(p, V::K(1));
        });
        self.bytes(p, "\"");
        let r = self.append(s, &[Piece::Str(t)]);
        self.rt(Rt::DropText, vec![t]);
        self.put(Op::Ret(r, V::K(0)));
    }
}
