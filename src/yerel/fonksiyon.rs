//! Fonksiyon değerleri ve geri çağrı alan dizi yöntemleri.
//!
//! Fonksiyon değeri tek sözcüktür: `[sayaç][kod adresi][tanım][yakalanan değerler]` bloğunun adresi. Yakalanan değer değişmez, bu yüzden
//! blok paylaşılır (metin gibi); sayaç 0 programın içindeki sabit bloktur (yakalamayan fonksiyon). Tanım: `[bırakma yordamı][ad]`.
//! Çağrı kuralı olağan fonksiyonunki; bloğun adresi en son (gizli) argümandır, yakalamayan fonksiyon ona bakmaz.

use super::ara::{Bin, Cc, Desc, Lower, Op, Piece, V};
use super::deger::{Loc, Rt};
use crate::erisim::{Root, place_path};
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

/// Yakalanan değerlerin bloktaki başlangıcı (sözcük).
const HEAD: u32 = 3;

/// Çağrılacak fonksiyon değeri: kodu derlerken biliniyorsa kendisi, bloğunun adresi, sonucunun tipi.
pub struct Callee {
    known: Option<FuncId>,
    at: V,
    ret: Ty,
}

impl Lower<'_> {
    fn fn_ty(t: &Ty) -> (&[Ty], &Ty) {
        let Ty::Func(f) = t else { unreachable!("iç hata: fonksiyon değeri değil") };
        (&f.params, &f.ret)
    }

    /// Yakalananların tipleri ve bloktaki yerleri; sonda bloğun boyu (sözcük).
    fn captures(&self, f: FuncId) -> (Vec<(u32, LocalId, Ty)>, u32) {
        let (mut at, mut out) = (HEAD, Vec::new());
        for (id, t) in self.c.funcs[f as usize].as_ref().unwrap().captures.iter().zip(&self.caps[&f]) {
            out.push((at, *id, t.clone()));
            at += self.words(t);
        }
        (out, at)
    }

    pub fn capture_parts(&self, f: FuncId) -> Vec<(u32, Ty)> {
        self.captures(f).0.into_iter().map(|(at, _, t)| (at, t)).collect()
    }

    /// Fonksiyon girişinde yakalanan yerellerin yerleri: tek sözcüklüler yazmaca okunur, ötekiler blokta durur.
    pub fn bind_captures(&mut self) {
        let f = self.fid;
        if self.c.funcs[f as usize].as_ref().unwrap().captures.is_empty() {
            return;
        }
        let env = self.tmp();
        // Çok sözcüklü sonucun adresi bloktan önce gelir; `indirge`nin `değiştir` biriktiricilisi sonuç adresi almaz.
        let many = !self.scalar(&self.c.sigs[f as usize].ret) && !self.c.acc_lambdas.contains(&f);
        self.put(Op::Param(env, self.f.params + many as u32));
        for (at, id, t) in self.captures(f).0 {
            let l = Loc::Mem(V::R(env), 0).at(at);
            if !self.scalar(&t) {
                self.places.insert(id, l);
                continue;
            }
            if t == Ty::Float {
                self.f.floats.insert(id);
            }
            self.put(Op::Load(id, V::R(env), 8 * at as i32));
        }
    }

    pub fn func_into(&mut self, f: FuncId, caps: &[E], dst: Loc) {
        self.caps.insert(f, caps.iter().map(|x| x.ty.clone()).collect());
        if caps.iter().any(|x| !self.check_ty(&x.ty, x.span)) {
            return;
        }
        let drop = (!caps.is_empty()).then(|| self.helper(Rt::DropEnv(f)));
        let name = self.c.funcs[f as usize].as_ref().unwrap().name.clone();
        let d = Desc { func: self.func(f), drop, name: self.str(&name) };
        let k = self.descs.iter().position(|x| *x == d).unwrap_or_else(|| {
            self.descs.push(d);
            self.descs.len() - 1
        });
        let s = self.tmp();
        self.put(Op::Desc(s, k as u32));
        if caps.is_empty() {
            return self.store(dst, V::R(s));
        }
        let (parts, words) = self.captures(f);
        let p = self.rt(Rt::Alloc, vec![V::K(8 * words as i64)]);
        let b = Loc::Mem(p, 0);
        self.store(b, V::K(1));
        for i in [1, 2] {
            let v = self.load(Loc::Mem(V::R(s), 0).at(i));
            self.store(b.at(i), v);
        }
        for ((at, _, t), x) in parts.iter().zip(caps) {
            self.zero(t, b.at(*at));
            self.into_any(x, b.at(*at));
        }
        self.store(dst, p);
    }

    /// Sayacı artırır (sabit blokta dokunmaz).
    pub fn retain_func(&mut self, p: V) {
        let (at, skip) = (Loc::Mem(p, 0), self.label());
        let c = self.load(at);
        self.put(Op::Br(Cc::E, c, V::K(0), skip));
        let n = self.calc(Bin::Add, c, V::K(1));
        self.store(at, n);
        self.put(Op::Label(skip));
    }

    pub fn drop_func_body(&mut self, p: V) {
        let (at, end) = (Loc::Mem(p, 0), self.label());
        let c = self.load(at);
        self.put(Op::Br(Cc::E, c, V::K(0), end));
        let n = self.calc(Bin::Sub, c, V::K(1));
        self.store(at, n);
        self.put(Op::Br(Cc::Ne, n, V::K(0), end));
        let desc = self.load(at.at(2));
        let (code, d) = (self.load(Loc::Mem(desc, 0)), self.tmp());
        self.put(Op::CallPtr { code, args: vec![p], d, line: None });
        self.put(Op::Label(end));
    }

    pub fn drop_env_body(&mut self, f: FuncId, p: V) {
        let (parts, words) = self.captures(f);
        for (at, _, t) in parts {
            self.drop(&t, Loc::Mem(p, 0).at(at));
        }
        self.rt(Rt::Free, vec![p, V::K(8 * words as i64)]);
    }

    pub fn show_func(&mut self, cur: u32, l: Loc) {
        let p = self.load(l);
        let desc = self.load(Loc::Mem(p, 16));
        let name = self.load(Loc::Mem(desc, 8));
        let (a, b) = (self.str("<fonksiyon "), self.str(">"));
        self.add(cur, &[Piece::Lit(a), Piece::Str(name), Piece::Lit(b)]);
    }

    // ---- çağrı ----

    /// Bilinmeyen kod çalışırken değişebilen yer mi (sabit olmayan küresel)?
    fn exposed(&self, e: &E) -> bool {
        matches!(place_path(e), Some((Root::Global(g), _)) if !self.c.globals[g as usize].constant)
    }

    /// Ödünç okunur; çağrı sürerken değişebiliyorsa kopyası.
    pub fn held(&mut self, e: &E, later: &[&E]) -> Loc {
        if !self.exposed(e) {
            return self.read_operand(e, later);
        }
        let t = self.temp(&e.ty);
        self.into(e, t);
        t
    }

    fn callee(&mut self, f: &E, later: &[&E]) -> Callee {
        let ret = Self::fn_ty(&f.ty).1.clone();
        if let EK::Closure(id, xs) = &f.kind
            && xs.is_empty()
        {
            return Callee { known: Some(*id), at: V::K(0), ret };
        }
        let l = self.held(f, later);
        let at = self.load(l);
        let known = match f.kind {
            EK::Closure(id, _) | EK::FuncRef(id) => Some(id),
            _ => None,
        };
        Callee { known, at, ret }
    }

    /// `dst`: çok sözcüklü sonucun boş yeri. Tek sözcüklü sonuç dönen yazmaçtadır (metinse çağıranındır).
    fn invoke(&mut self, f: &Callee, mut args: Vec<V>, dst: Option<Loc>, line: u32) -> V {
        if let Some(l) = dst {
            let p = self.addr(l);
            args.push(p);
        }
        args.push(f.at);
        let d = self.tmp_of(&f.ret);
        if let Some(id) = f.known {
            let f = self.func(id);
            self.put(Op::Call { f, args, d, err: None, line });
        } else {
            let code = self.load(Loc::Mem(f.at, 8));
            self.put(Op::CallPtr { code, args, d, line: Some(line) });
        }
        V::R(d)
    }

    /// Öğe ya da değerin argüman hâli: tek sözcüklü değeriyle, ötekiler adresiyle.
    pub fn as_arg(&mut self, t: &Ty, l: Loc) -> V {
        if self.scalar(t) { self.load_ty(l, t) } else { self.addr(l) }
    }

    pub fn call_value(&mut self, f: &E, args: &[E], dst: Option<Loc>, e: &E) -> V {
        if args.iter().any(|a| !self.check_ty(&a.ty, a.span)) {
            return V::K(0);
        }
        let all: Vec<&E> = args.iter().collect();
        let c = self.callee(f, &all);
        let vs = self.free_args(args);
        let line = self.line(e.span);
        let open = self.loan_begin(e.span);
        let r = self.invoke(&c, vs, dst, line);
        self.loan_end(&open);
        r
    }

    /// Çağrılanın ne değiştirdiği bilinmeyen çağrının argümanları.
    pub fn free_args(&mut self, args: &[E]) -> Vec<V> {
        let mut vs = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let later: Vec<&E> = args[i + 1..].iter().collect();
            let v = if self.scalar(&a.ty) && !(a.ty == Ty::Str && self.exposed(a)) {
                self.operand(a, &later)
            } else {
                let l = self.held(a, &later);
                self.as_arg(&a.ty, l)
            };
            vs.push(v);
        }
        vs
    }

    // ---- geri çağrı alan dizi yöntemleri ----

    /// Gezilecek dizi: geri çağrı ona yazabiliyorsa giriş anındaki kopyası.
    fn source(&mut self, args: &[E], e: &E) -> Loc {
        let later: Vec<&E> = args[1..].iter().collect();
        if place_path(&args[0]).is_some_and(|(r, _)| crate::erisim::expr_writes(self.c, e, r, &self.gwrites)) {
            let t = self.temp(&args[0].ty);
            self.into(&args[0], t);
            return t;
        }
        self.read_operand(&args[0], &later)
    }

    /// Desteklenmeyen durumlar; sorun yoksa öğe tipi.
    fn callback_item(&mut self, args: &[E]) -> Option<Ty> {
        let f = args.last().unwrap();
        let (x, (ps, ret)) = (Self::item_of(&args[0].ty), Self::fn_ty(&f.ty));
        if !self.check_ty(&args[0].ty, args[0].span) || !self.check_ty(ret, f.span) {
            return None;
        }
        debug_assert_eq!(ps.last(), Some(&x), "iç hata: geri çağrı öğeden başka tip alıyor");
        Some(x)
    }

    /// `dönüştür`, `süz` (hedef boş).
    pub fn callback_into(&mut self, n: Native, args: &[E], e: &E, dst: Loc) {
        let Some(x) = self.callback_item(args) else { return };
        if n == Native::DiziIndirge {
            return self.fold(&x, args, e, dst);
        }
        let l = self.source(args, e);
        let c = self.callee(&args[1], &[]);
        let (p, n_items, line) = (self.load(l), self.load(l.at(1)), self.line(e.span));
        self.zero(&e.ty, dst);
        let open = self.loan_begin(e.span);
        if n == Native::DiziSuz {
            let size = self.size(&x);
            self.each(&x, n_items, |g, o| {
                let (at, skip) = (g.cell_at(&x, p, o), g.label());
                let a = g.as_arg(&x, at);
                let r = g.invoke(&c, vec![a], None, line);
                g.put(Op::Br(Cc::E, r, V::K(0), skip));
                let len = g.load(dst.at(1));
                let more = g.calc(Bin::Add, len, V::K(1));
                g.reserve(dst, len, more, size);
                let q = g.load(dst);
                let to = g.nth_cell(&x, q, len);
                g.copy(&x, to, at);
                g.store(dst.at(1), more);
                g.put(Op::Label(skip));
            });
            return self.loan_end(&open);
        }
        let (u, end) = (c.ret.clone(), self.label());
        let size = V::K(self.size(&u));
        self.put(Op::Br(Cc::E, n_items, V::K(0), end));
        let bytes = self.calc(Bin::Mul, n_items, size);
        let (q, to) = (self.rt(Rt::Alloc, vec![bytes]), self.tmp());
        self.put(Op::Mov(to, q));
        self.each(&x, n_items, |g, o| {
            let at = g.cell_at(&x, p, o);
            let (a, to_l) = (g.as_arg(&x, at), g.cell(&u, V::R(to), 0));
            if g.scalar(&u) {
                let r = g.invoke(&c, vec![a], None, line);
                g.store(to_l, r);
            } else {
                g.zero(&u, to_l);
                g.invoke(&c, vec![a], Some(to_l), line);
            }
            g.step(to, size);
        });
        [q, n_items, n_items].into_iter().enumerate().for_each(|(i, v)| self.store(dst.at(i as u32), v));
        self.put(Op::Label(end));
        self.loan_end(&open);
    }

    /// `indirge`: biriktirici `dst`de (hedef boş; tek sözcüklüyse de çerçevede bir yer).
    fn fold(&mut self, x: &Ty, args: &[E], e: &E, dst: Loc) {
        let l = self.source(args, e);
        self.into_any(&args[1], dst);
        let c = self.callee(&args[2], &[]);
        let (p, n, line) = (self.load(l), self.load(l.at(1)), self.line(e.span));
        let open = self.loan_begin(e.span);
        // `değiştir` biriktirici yerinde büyür: fonksiyon adresini alır, sonucuna bakılmaz.
        if c.known.is_some_and(|f| self.c.acc_lambdas.contains(&f)) {
            let acc = self.addr(dst);
            let c = Callee { ret: Ty::Nil, ..c };
            self.each(x, n, |g, o| {
                let at = g.cell_at(x, p, o);
                let a = g.as_arg(x, at);
                g.invoke(&c, vec![acc, a], None, line);
            });
            return self.loan_end(&open);
        }
        let next = (!self.plain(&e.ty)).then(|| self.temp(&e.ty));
        self.each(x, n, |g, o| {
            let at = g.cell_at(x, p, o);
            let (acc, a) = (g.as_arg(&e.ty, dst), g.as_arg(x, at));
            let many = next.filter(|_| !g.scalar(&e.ty));
            let r = g.invoke(&c, vec![acc, a], many, line);
            match next {
                None => g.store(dst, r),
                Some(t) => {
                    if many.is_none() {
                        g.store(t, r);
                    }
                    g.replace(&e.ty, dst, t);
                }
            }
        });
        self.loan_end(&open);
    }

    /// Sonucu tek sözcüklü ve sahipliksiz olanlar: `herBiri`, `varMı`, `hepsiMi`, ölçütlü `sırala`, `indirge`.
    pub fn callback_value(&mut self, n: Native, args: &[E], e: &E) -> V {
        let Some(x) = self.callback_item(args) else { return V::K(0) };
        match n {
            Native::DiziIndirge => {
                let acc = self.temp(&e.ty);
                self.fold(&x, args, e, acc);
                return self.load_ty(acc, &e.ty);
            }
            Native::DiziHerBiri => {
                let l = self.source(args, e);
                let c = self.callee(&args[1], &[]);
                let (p, len, line) = (self.load(l), self.load(l.at(1)), self.line(e.span));
                let t = (!self.plain(&c.ret)).then(|| self.temp(&c.ret));
                let open = self.loan_begin(e.span);
                self.each(&x, len, |g, o| {
                    let at = g.cell_at(&x, p, o);
                    let a = g.as_arg(&x, at);
                    let many = t.filter(|_| !g.scalar(&c.ret));
                    let r = g.invoke(&c, vec![a], many, line);
                    if let Some(t) = t {
                        if many.is_none() {
                            g.store(t, r);
                        }
                        g.drop(&c.ret, t);
                    }
                });
                self.loan_end(&open);
            }
            Native::DiziVarMi | Native::DiziHepsiMi => {
                let l = self.source(args, e);
                let c = self.callee(&args[1], &[]);
                let (p, len, line) = (self.load(l), self.load(l.at(1)), self.line(e.span));
                let (any, out, end) = (n == Native::DiziVarMi, self.tmp(), self.label());
                self.put(Op::Mov(out, V::K(!any as i64)));
                let open = self.loan_begin(e.span);
                self.each(&x, len, |g, o| {
                    let at = g.cell_at(&x, p, o);
                    let a = g.as_arg(&x, at);
                    let (r, next) = (g.invoke(&c, vec![a], None, line), g.label());
                    g.put(Op::Br(if any { Cc::E } else { Cc::Ne }, r, V::K(0), next));
                    g.put(Op::Mov(out, V::K(any as i64)));
                    g.put(Op::Jmp(end));
                    g.put(Op::Label(next));
                });
                self.put(Op::Label(end));
                self.loan_end(&open);
                return V::R(out);
            }
            _ => self.sort_by(&x, args, e),
        }
        V::K(0)
    }

    /// Alttan yukarı kararlı birleştirme. Geri çağrının sırası görünür olduğu için karşılaştırmalar sanal makinedekiyle birebir aynıdır.
    fn sort_by(&mut self, x: &Ty, args: &[E], e: &E) {
        let (h, c) = self.target(&args[0], &[&args[1]], |g| g.callee(&args[1], &[]));
        let w = self.words(x);
        let (size, line, done) = (V::K(self.size(x)), self.line(e.span), self.label());
        let (p, n) = (self.load(h), self.load(h.at(1)));
        let open = self.loan_begin(e.span);
        self.put(Op::Br(Cc::Le, n, V::K(1), done));
        let bytes = self.calc(Bin::Mul, n, size);
        let buf = self.rt(Rt::Alloc, vec![bytes]);
        let [src, dst, run, l, r, q] = [0; 6].map(|_| self.tmp());
        self.put(Op::Mov(src, p));
        self.put(Op::Mov(dst, buf));
        self.put(Op::Mov(run, size));
        let (level, pair) = (self.label(), self.label());
        self.put(Op::Label(level));
        self.put(Op::Mov(l, V::R(src)));
        self.put(Op::Mov(q, V::R(dst)));
        let end = self.calc(Bin::Add, V::R(src), bytes);
        self.put(Op::Label(pair));
        let ahead = |g: &mut Self, from: V| {
            let (d, ok) = (g.tmp(), g.label());
            g.put(Op::Wrap(Bin::Add, d, from, V::R(run)));
            g.put(Op::Br(Cc::Le, V::R(d), end, ok));
            g.put(Op::Mov(d, end));
            g.put(Op::Label(ok));
            V::R(d)
        };
        let mid = ahead(self, V::R(l));
        let stop = ahead(self, mid);
        self.put(Op::Mov(r, mid));
        let (take, right, rest) = (self.label(), self.label(), self.label());
        let one = |g: &mut Self, from: u32| {
            let (to, from_l) = (g.cell(x, V::R(q), 0), g.cell(x, V::R(from), 0));
            g.words_copy(w, to, from_l);
            g.step(q, size);
            g.step(from, size);
        };
        self.put(Op::Label(take));
        self.put(Op::Br(Cc::E, V::R(l), mid, rest));
        self.put(Op::Br(Cc::E, V::R(r), stop, rest));
        let (b, a) = (self.cell(x, V::R(r), 0), self.cell(x, V::R(l), 0));
        let (b, a) = (self.as_arg(x, b), self.as_arg(x, a));
        let less = self.invoke(&c, vec![b, a], None, line);
        self.put(Op::Br(Cc::Ne, less, V::K(0), right));
        one(self, l);
        self.put(Op::Jmp(take));
        self.put(Op::Label(right));
        one(self, r);
        self.put(Op::Jmp(take));
        self.put(Op::Label(rest));
        for (from, to) in [(l, mid), (r, stop)] {
            let b = self.calc(Bin::Sub, to, V::R(from));
            self.move_span(x, V::R(q), V::R(from), b);
            self.step(q, b);
        }
        self.put(Op::Mov(l, stop));
        self.put(Op::Br(Cc::Ne, V::R(l), end, pair));
        self.swap(src, dst);
        self.put(Op::Wrap(Bin::Add, run, V::R(run), V::R(run)));
        self.put(Op::Br(Cc::Lt, V::R(run), bytes, level));
        let same = self.label();
        self.put(Op::Br(Cc::E, V::R(src), p, same));
        self.move_span(x, p, V::R(src), bytes);
        self.put(Op::Label(same));
        self.rt(Rt::Free, vec![buf, bytes]);
        self.put(Op::Label(done));
        self.loan_end(&open);
    }
}
