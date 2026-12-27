//! Arayüz değeri, genel `Hata`nın asıl değeri ve hata dönüş izi.
//!
//! Arayüz değeri kutudadır: tek sözcük, `[sayaç][tip kodu][değer]` bloğunun adresi; bırakma, kopya, eşitlik ve gösterim, durumları
//! uygulayan tipler olan bir çeşit gibi `cesit.rs`tedir. `Hata`nın gizli asıl alanının tipi `Unknown`dır: `Hata`ya çevrilen tiplerden biri ya da 0 (yok).
//!
//! Hata olabilen tiplerin (`traced`) değeri sonunda bir iz numarası taşır: kurulurken 0, `fırlat` yeni numara verir, kopya numarayı da
//! kopyalar. Böylece saklanıp sonra iletilen hata da kendi izini bulur. İz numaradan aranır; en çok `KEEP` iz durur, en uzun süredir
//! dokunulmayan atılır (`vm.rs` `trace_error` ile aynı).

use super::ara::{Bin, Lower, Op, Piece, V};
use super::deger::{Loc, Rt, TRACES};
use super::sistem::Sys;
use super::x86::Cc;
use crate::hata::Span;
use crate::tip::*;

const KEEP: u32 = 16;
const LINES: u32 = 64;
/// İz: [numara][son dokunuş][satır sayısı][satır metinleri].
const TRACE: u32 = 3 + LINES;
/// Son numara, son dokunuş, izler.
pub const TRACE_WORDS: u32 = 2 + KEEP * TRACE;

/// Tip kodu (`<hata tipi mi>` ile aynı): yapı sırası ya da -(çeşit sırası + 1).
pub fn code(t: &Ty) -> i64 {
    match t {
        Ty::Struct(s) => *s as i64,
        Ty::Enum(e) => -(*e as i64) - 1,
        _ => unreachable!("iç hata: arayüz uygulayamayan tip"),
    }
}

impl Lower<'_> {
    /// Arayüz (ya da asıl hata) kutusunda durabilen tipler.
    pub fn holders(&self, t: &Ty) -> Vec<Ty> {
        let Ty::Iface(i) = t else {
            let mut ts: Vec<Ty> = self.c.hata_wrappers.keys().cloned().collect();
            ts.sort_by_key(code);
            return ts;
        };
        let structs = self.c.structs.iter().enumerate().filter(|x| x.1.ifaces.contains(i)).map(|x| Ty::Struct(x.0 as StructId));
        let enums = self.c.enums.iter().enumerate().filter(|x| x.1.ifaces.contains(i)).map(|x| Ty::Enum(x.0 as EnumId));
        structs.chain(enums).collect()
    }

    /// Kutudaki değerin yeri.
    pub fn held_value(&mut self, l: Loc) -> Loc {
        let p = self.load(l);
        Loc::Mem(p, 16)
    }

    pub fn upcast_into(&mut self, x: &E, t: &Ty, dst: Loc) {
        if !self.check_ty(&x.ty, x.span) {
            return;
        }
        let p = self.new_box(t);
        self.store(Loc::Mem(p, 8), V::K(code(&x.ty)));
        self.zero(&x.ty, Loc::Mem(p, 16));
        self.store(dst, p);
        self.into_any(x, Loc::Mem(p, 16));
    }

    /// Arayüz yöntemi: tip koduna göre uygulayanın yöntemine doğrudan çağrı.
    pub fn call_iface(&mut self, o: &E, i: IfaceId, m: u32, args: &[E], dst: Option<Loc>, e: &E) -> V {
        if !self.check_ty(&o.ty, o.span) || args.iter().any(|a| !self.check_ty(&a.ty, a.span)) {
            return V::K(0);
        }
        let all: Vec<&E> = args.iter().collect();
        let writes = self.c.ifaces[i as usize].mutating.get(m as usize) == Some(&true);
        let mut steps = Vec::new();
        let mut at = Loc::Frame(0);
        if writes {
            self.prepare(o, &mut steps, &all);
        } else {
            at = self.held(o, &all);
        }
        let mut vs = self.free_args(args);
        if writes {
            // Paylaşılan kutu yazılmadan ayrılır.
            at = self.resolve(&steps);
            let p = self.load(at);
            let q = self.rt(Rt::OwnBox(o.ty.clone()), vec![p]);
            self.store(at, q);
        }
        let at = self.held_value(at);
        let Loc::Mem(p, _) = at else { unreachable!("iç hata: kutu bellekte değil") };
        let (tag, d, end, line) = (self.load(Loc::Mem(p, 8)), self.tmp_of(&e.ty), self.label(), self.line(e.span));
        if let Some(l) = dst {
            let p = self.addr(l);
            vs.push(p);
        }
        let name = self.c.ifaces[i as usize].methods[m as usize].0.clone();
        let open = self.loan_begin(e.span);
        for t in self.holders(&o.ty) {
            let methods = match &t {
                Ty::Struct(s) => &self.c.structs[*s as usize].methods,
                Ty::Enum(e) => &self.c.enums[*e as usize].methods,
                _ => unreachable!("iç hata: arayüz uygulayamayan tip"),
            };
            let f = methods.iter().find(|x| x.0 == name).expect("iç hata: arayüz yöntemi eksik").1;
            let next = self.label();
            self.put(Op::Br(Cc::Ne, tag, V::K(code(&t)), next));
            let own = if writes { self.addr(at) } else { self.as_arg(&t, at) };
            let args = std::iter::once(own).chain(vs.iter().copied()).collect();
            let f = self.func(f);
            self.put(Op::Call { f, args, d, err: None, line });
            self.put(Op::Jmp(end));
            self.put(Op::Label(next));
        }
        self.put(Op::Label(end));
        self.loan_end(&open);
        V::R(d)
    }

    /// `<hata tipi mi>`(asıl, tip kodu, durum ya da -1)
    pub fn holds_type(&mut self, args: &[E]) -> V {
        if !self.check_ty(&args[0].ty, args[0].span) {
            return V::K(0);
        }
        let (EK::Int(want), EK::Int(case)) = (&args[1].kind, &args[2].kind) else { unreachable!("iç hata: tip kodu sabit değil") };
        let l = self.read(&args[0]);
        let (p, d, no) = (self.load(l), self.tmp(), self.label());
        self.put(Op::Mov(d, V::K(0)));
        self.put(Op::Br(Cc::E, p, V::K(0), no));
        let tag = self.load(Loc::Mem(p, 8));
        self.put(Op::Br(Cc::Ne, tag, V::K(*want), no));
        if *case >= 0 {
            let x = self.tag(&Ty::Enum((-want - 1) as EnumId), Loc::Mem(p, 16));
            self.put(Op::Br(Cc::Ne, x, V::K(*case), no));
        }
        self.put(Op::Mov(d, V::K(1)));
        self.put(Op::Label(no));
        V::R(d)
    }

    // ---- hata izi ----

    /// Değeri iz numarası taşıyan tip mi?
    pub fn traced(&self, t: &Ty) -> bool {
        *t == Ty::Struct(HATA_STRUCT) || self.c.is_error_type(t)
    }

    /// Numaranın yeri; `own`: yazılacak.
    fn trace_loc(&mut self, t: &Ty, l: Loc, own: bool) -> Loc {
        if !self.on_heap(t) {
            return l.at(self.words(t) - 1);
        }
        let mut p = self.load(l);
        if own {
            p = self.rt(Rt::OwnBox(t.clone()), vec![p]);
            self.store(l, p);
        }
        Loc::Mem(p, 0).at(self.box_words(t) - 1)
    }

    /// Yerinde yeni kurulan değerin izi yoktur.
    pub fn no_trace(&mut self, t: &Ty, l: Loc) {
        if self.traced(t) && !self.on_heap(t) {
            self.store(l.at(self.words(t) - 1), V::K(0));
        }
    }

    /// İz satırı: "dosya:satır  fonksiyon".
    fn trace_line(&mut self, sp: Span) -> V {
        let name = if self.f.is_main { "ana program" } else { &self.f.name };
        let text = format!("{}:{}  {name}", self.sources[self.f.source as usize].name, self.line(sp));
        let (d, k) = (self.tmp(), self.str(&text));
        self.put(Op::Str(d, k));
        V::R(d)
    }

    pub fn start_trace(&mut self, t: &Ty, l: Loc, sp: Span) {
        let s = self.trace_line(sp);
        let id = self.rt(Rt::Trace(false), vec![V::K(0), s]);
        let at = self.trace_loc(t, l, true);
        self.store(at, id);
    }

    /// `old` hatası `new` olarak iletildi. Tip değiştiyse yeni bir değerdir: iz ona geçer, eskisi izsiz kalır.
    pub fn add_trace(&mut self, old: &E, new: &E, sp: Span) {
        if !self.check_ty(&old.ty, old.span) || !self.check_ty(&new.ty, new.span) {
            return;
        }
        let id = if self.traced(&old.ty) {
            let l = self.read(old);
            let at = self.trace_loc(&old.ty, l, false);
            self.load(at)
        } else {
            V::K(0)
        };
        let s = self.trace_line(sp);
        let id = self.rt(Rt::Trace(old.ty == new.ty), vec![id, s]);
        let l = self.read(new);
        let at = self.trace_loc(&new.ty, l, true);
        self.store(at, id);
    }

    /// (önceki numara ya da 0, satır) → numara. Bulunan iz `keep` ise numarasını korur.
    pub fn trace_body(&mut self, keep: bool, old: V, text: V) {
        let (base, at, best, i) = (self.tmp(), self.tmp(), self.tmp(), self.tmp());
        let (top, next, fresh, add, done) = (self.label(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::HeapAddr(base));
        self.put(Op::Wrap(Bin::Add, base, V::R(base), V::K(8 * TRACES as i64)));
        self.put(Op::Wrap(Bin::Add, at, V::R(base), V::K(16)));
        self.put(Op::Mov(best, V::R(at)));
        self.put(Op::Mov(i, V::K(KEEP as i64)));
        // Numarası `old` olan iz; yoksa en eski dokunulan (boş yerin dokunuşu 0'dır).
        self.put(Op::Label(top));
        let id = self.load(Loc::Mem(V::R(at), 0));
        let other = self.label();
        self.put(Op::Br(Cc::Ne, id, old, other));
        self.put(Op::Br(Cc::Ne, id, V::K(0), add));
        self.put(Op::Label(other));
        let (x, y) = (self.load(Loc::Mem(V::R(at), 8)), self.load(Loc::Mem(V::R(best), 8)));
        self.put(Op::Br(Cc::Ge, x, y, next));
        self.put(Op::Mov(best, V::R(at)));
        self.put(Op::Label(next));
        self.step(at, V::K(8 * TRACE as i64));
        self.step(i, V::K(-1));
        self.put(Op::Br(Cc::Ne, V::R(i), V::K(0), top));
        self.put(Op::Mov(at, V::R(best)));
        self.store(Loc::Mem(V::R(at), 16), V::K(0));
        self.put(Op::Jmp(fresh));
        self.put(Op::Label(add));
        if keep {
            self.put(Op::Jmp(done));
        }
        self.put(Op::Label(fresh));
        let last = self.load(Loc::Mem(V::R(base), 0));
        let id = self.calc(Bin::Add, last, V::K(1));
        self.store(Loc::Mem(V::R(base), 0), id);
        self.store(Loc::Mem(V::R(at), 0), id);
        self.put(Op::Label(done));
        let last = self.load(Loc::Mem(V::R(base), 8));
        let now = self.calc(Bin::Add, last, V::K(1));
        self.store(Loc::Mem(V::R(base), 8), now);
        self.store(Loc::Mem(V::R(at), 8), now);
        // Aynı satırda hem doğup hem iletilen hata tek satırdır (metinler sabit: aynı satır aynı adres).
        let (n, end) = (self.load(Loc::Mem(V::R(at), 16)), self.label());
        self.put(Op::Br(Cc::Ge, n, V::K(LINES as i64), end));
        let l = self.nth_item(V::R(at), n);
        let (first, Loc::Mem(p, _)) = (self.label(), l) else { unreachable!("iç hata: iz bellekte değil") };
        self.put(Op::Br(Cc::E, n, V::K(0), first));
        let prev = self.load(Loc::Mem(p, 16));
        self.put(Op::Br(Cc::E, prev, text, end));
        self.put(Op::Label(first));
        self.store(Loc::Mem(p, 24), text);
        let n = self.calc(Bin::Add, n, V::K(1));
        self.store(Loc::Mem(V::R(at), 16), n);
        self.put(Op::Label(end));
        let id = self.load(Loc::Mem(V::R(at), 0));
        self.put(Op::Ret(id, V::K(0)));
    }

    /// Numaranın izi. `full`: programı bitiren iletideki bölüm (başlıklı, girintili; tek satırlık iz yazılmaz).
    pub fn trace_text_body(&mut self, full: bool, id: V) {
        let (cur, at, i) = (self.tmp(), self.tmp(), self.tmp());
        let (top, found, none) = (self.label(), self.label(), self.label());
        let k = self.str(if full { "hata izi (hatanın doğduğu yerden başlayarak):\n" } else { "" });
        self.put(Op::HeapAddr(at));
        self.step(at, V::K(8 * (TRACES as i64 + 2)));
        self.put(Op::Mov(i, V::K(KEEP as i64)));
        self.put(Op::Br(Cc::E, id, V::K(0), none));
        self.put(Op::Label(top));
        let x = self.load(Loc::Mem(V::R(at), 0));
        self.put(Op::Br(Cc::E, x, id, found));
        self.step(at, V::K(8 * TRACE as i64));
        self.step(i, V::K(-1));
        self.put(Op::Br(Cc::Ne, V::R(i), V::K(0), top));
        self.put(Op::Label(none));
        let e = self.str("");
        self.put(Op::Str(cur, e));
        self.put(Op::Ret(V::R(cur), V::K(0)));
        self.put(Op::Label(found));
        let n = self.load(Loc::Mem(V::R(at), 16));
        if full {
            self.put(Op::Br(Cc::Le, n, V::K(1), none));
        }
        let r = self.append(V::K(0), &[Piece::Lit(k)]);
        self.put(Op::Mov(cur, r));
        self.put(Op::Mov(i, V::K(0)));
        let (each, rest, line, end) = (self.label(), self.label(), self.label(), self.label());
        let (first, later) = if full { ("  fırlatıldı  ", "  iletildi    ") } else { ("fırlatıldı  ", "\niletildi    ") };
        self.put(Op::Label(each));
        self.put(Op::Br(Cc::Ge, V::R(i), n, end));
        self.put(Op::Br(Cc::Ne, V::R(i), V::K(0), rest));
        self.add_lit(cur, first);
        self.put(Op::Jmp(line));
        self.put(Op::Label(rest));
        self.add_lit(cur, later);
        self.put(Op::Label(line));
        let l = self.nth_item(V::R(at), V::R(i));
        let s = self.load(l.at(3));
        self.add(cur, &[Piece::Str(s)]);
        if full {
            self.add_lit(cur, "\n");
        }
        self.step(i, V::K(1));
        self.put(Op::Jmp(each));
        self.put(Op::Label(end));
        self.put(Op::Ret(V::R(cur), V::K(0)));
    }

    /// `h.iz()`: yeni metin.
    pub fn trace_text(&mut self, h: &E, full: bool) -> V {
        if !self.check_ty(&h.ty, h.span) {
            return V::K(0);
        }
        let l = self.read(h);
        let at = self.trace_loc(&h.ty, l, false);
        let id = self.load(at);
        self.rt(Rt::TraceText(full), vec![id])
    }

    /// En dış düzeye ulaşan hata: ileti ve iz hata çıktısına, çıkış kodu 1.
    pub fn die_with(&mut self, h: &E, sp: Span) {
        let trace = self.trace_text(h, true);
        let l = self.read(h);
        let (msg, line, src) = (self.load(l), self.line(sp), &self.sources[self.f.source as usize]);
        let pad = " ".repeat(line.to_string().len());
        let at = format!("\n{pad}--> {}:{line}\n{pad} |\n{line} | {}\n{pad} |\n", src.name, src.line_text(line as usize));
        let (head, at) = (self.str("hata: "), self.str(&at));
        let s = self.append(V::K(0), &[Piece::Lit(head), Piece::Str(msg), Piece::Lit(at), Piece::Str(trace)]);
        self.put(Op::Flush);
        if self.kernel {
            self.put(Op::Write(vec![Piece::Str(s)]));
            self.put(Op::Exit(V::K(1)));
            return;
        }
        let (n, p, top, end) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Load(n, s, 0));
        self.put(Op::Wrap(Bin::Add, p, s, V::K(8)));
        self.put(Op::Label(top));
        let got = self.tmp();
        self.put(Op::Syscall(got, Sys::Write, vec![V::K(2), V::R(p), V::R(n)]));
        self.put(Op::Br(Cc::Le, V::R(got), V::K(0), end));
        self.step(p, V::R(got));
        self.put(Op::Wrap(Bin::Sub, n, V::R(n), V::R(got)));
        self.put(Op::Br(Cc::Gt, V::R(n), V::K(0), top));
        self.put(Op::Label(end));
        self.put(Op::Exit(V::K(1)));
    }
}
