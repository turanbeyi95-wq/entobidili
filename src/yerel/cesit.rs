//! Yok olabilen değer (`T?`) ve alanlı çeşit.
//!
//! Yerleşim:
//! - `T?`: [var mı][T'nin sözcükleri]. T bir metin ya da kutulu çeşitse işaret sözcüğü yoktur: ilk sözcük 0 ise `yok`tur.
//! - Çeşit: [durum][en büyük durumun alanları]; durumların alanları üst üste biner.
//! - Kendini (doğrudan ya da başka tipler üzerinden, arada dizi olmadan) içeren tip kutudadır: tek sözcük, `[sayaç][değer]` bloğunun
//!   adresi. Alansız durum ve `yok` blok istemez: 0 boş/`yok`, 1..`SMALL` durum + 1.
//!
//! Değişmezler:
//! 1. Boş yer: sahip taşıyan sözcükler 0. Yerinde duran, sahip taşıyabilen çeşidin boş yeri bütünüyle 0'dır (hangi sözcüğün sahip olduğu
//!    duruma bağlıdır). `yok`un içindeki sahipler de 0'dır.
//! 2. Çeşit kurulurken önce durum yazılır: yarıda çıkılırsa bırakma doğru alanlara bakar.
//! 3. Kutu paylaşılır; içine yalnız `opt_place` yazar ve önce tekilleştirir. Çeşidin alanları dilde yerinde değişmez.

use super::ara::{Bin, Lower, Op, Piece, V};
use super::deger::{Dest, Loc, Rt};
use super::x86::Cc;
use crate::erisim::{Root, body_writes, expr_writes, place_path};
use crate::tip::*;
use crate::uretici::is_place;

/// Bundan küçük kutu sözcükleri adres değildir.
pub(super) const SMALL: i64 = 4096;

impl Lower<'_> {
    // ---- yerleşim ----

    /// Birden çok sözcüklü çeşit: alanlı durumu var ya da iz numarası taşıyor.
    pub fn wide(&self, t: &Ty) -> bool {
        matches!(t, Ty::Enum(e) if self.traced(t) || self.c.enums[*e as usize].variants.iter().any(|v| !v.fields.is_empty()))
    }

    /// `T?` ya da çeşit kutuda mı? Döngü çeşitte kesilir; `T?` yalnız çeşitten geçmeyen döngüde (`yapı D { sonraki: D? }`) kutulanır.
    pub fn on_heap(&self, t: &Ty) -> bool {
        if !matches!(t, Ty::Optional(_) | Ty::Enum(_)) {
            return matches!(t, Ty::Iface(_) | Ty::Unknown);
        }
        if let Some(b) = self.heap_types.borrow().get(t) {
            return *b;
        }
        let mut seen = Vec::new();
        let r = self.parts(t).iter().any(|x| self.reaches(x, t, &mut seen));
        self.heap_types.borrow_mut().insert(t.clone(), r);
        r
    }

    /// Yerinde duran parçaların tipleri.
    pub fn parts(&self, t: &Ty) -> Vec<Ty> {
        match t {
            Ty::Optional(x) => vec![(**x).clone()],
            Ty::Struct(s) => self.c.structs[*s as usize].fields.iter().map(|f| f.1.clone()).collect(),
            Ty::Enum(e) => self.c.enums[*e as usize].variants.iter().flat_map(|v| &v.fields).map(|f| f.1.clone()).collect(),
            _ => vec![],
        }
    }

    fn reaches(&self, from: &Ty, to: &Ty, seen: &mut Vec<Ty>) -> bool {
        if from == to {
            return true;
        }
        if seen.contains(from) {
            return false;
        }
        seen.push(from.clone());
        if matches!((from, to), (Ty::Enum(_), Ty::Optional(_))) && self.on_heap(from) {
            return false;
        }
        self.parts(from).iter().any(|x| self.reaches(x, to, seen))
    }

    /// `T?` içinde T'nin uzaklığı (kutusuz).
    pub fn opt_off(&self, inner: &Ty) -> u32 {
        !(*inner == Ty::Str || matches!(inner, Ty::Enum(_) | Ty::Iface(_)) && self.on_heap(inner)) as u32
    }

    pub fn payload_words(&self, e: EnumId) -> u32 {
        self.c.enums[e as usize].variants.iter().map(|v| v.fields.iter().map(|f| self.words(&f.1)).sum()).max().unwrap_or(0)
    }

    /// Kutunun sözcük sayısı, sayaç içinde.
    pub fn box_words(&self, t: &Ty) -> u32 {
        1 + match t {
            Ty::Optional(x) => self.words(x),
            Ty::Enum(e) => 1 + self.payload_words(*e) + self.traced(t) as u32,
            _ => 1 + self.holders(t).iter().map(|x| self.words(x)).max().unwrap_or(0),
        }
    }

    /// Kutudaki ya da yerinde duran değerin olabileceği hâller: (durum sözcüğü, alanların tipleri).
    pub fn cases(&self, t: &Ty) -> Vec<(i64, Vec<Ty>)> {
        match t {
            Ty::Enum(e) => (0..self.c.enums[*e as usize].variants.len() as u32).map(|k| (k as i64, self.fields(t, k))).collect(),
            _ => self.holders(t).into_iter().map(|x| (super::arayuz::code(&x), vec![x])).collect(),
        }
    }

    fn fields(&self, t: &Ty, tag: u32) -> Vec<Ty> {
        let Ty::Enum(e) = t else { unreachable!("iç hata: çeşit değil") };
        self.c.enums[*e as usize].variants[tag as usize].fields.iter().map(|f| f.1.clone()).collect()
    }

    /// Her durumun sahipleri (çeşidin değerinin başına göre uzaklık); sahipsiz durumlar yok.
    fn case_handles(&self, t: &Ty) -> Vec<(i64, Vec<(u32, Ty)>)> {
        let one = |(tag, fields): (i64, Vec<Ty>)| {
            let (mut out, mut at) = (Vec::new(), 1);
            for f in fields {
                out.extend(self.handles(&f).into_iter().map(|(o, x)| (at + o, x)));
                at += self.words(&f);
            }
            (tag, out)
        };
        self.cases(t).into_iter().map(one).filter(|c| !c.1.is_empty()).collect()
    }

    fn has_float(&self, t: &Ty, seen: &mut Vec<Ty>) -> bool {
        if seen.contains(t) {
            return false;
        }
        seen.push(t.clone());
        match t {
            Ty::Float | Ty::Unit(_) => true,
            Ty::Array(x, _) | Ty::Map(_, x) => self.has_float(x, seen),
            Ty::Iface(_) => self.holders(t).iter().any(|x| self.has_float(x, seen)),
            _ => self.parts(t).iter().any(|x| self.has_float(x, seen)),
        }
    }

    // ---- okuma ----

    /// Çeşidin durum sözcüğünün yeri (kutuluysa kutunun içinde: önce alanlı durum olduğu bilinmeli).
    fn case_loc(&mut self, t: &Ty, l: Loc) -> Loc {
        if self.on_heap(t) {
            let p = self.load(l);
            return Loc::Mem(p, 8);
        }
        l
    }

    pub fn tag(&mut self, t: &Ty, l: Loc) -> V {
        let w = self.load(l);
        if !self.on_heap(t) {
            return w;
        }
        let (d, end) = (self.tmp(), self.label());
        self.put(Op::Wrap(Bin::Sub, d, w, V::K(1)));
        self.put(Op::Br(Cc::B, w, V::K(SMALL), end));
        self.put(Op::Load(d, w, 8));
        self.put(Op::Label(end));
        V::R(d)
    }

    /// Durumun i. alanı.
    pub fn variant_field(&mut self, t: &Ty, l: Loc, tag: u32, i: u32) -> Loc {
        let off = self.field_at(t, tag, i);
        self.case_loc(t, l).at(off)
    }

    fn field_at(&self, t: &Ty, tag: u32, i: u32) -> u32 {
        1 + self.fields(t, tag)[..i as usize].iter().map(|f| self.words(f)).sum::<u32>()
    }

    /// Dolu `T?`nin içi (okumak için).
    pub fn opt_payload(&mut self, t: &Ty, l: Loc) -> Loc {
        let Ty::Optional(x) = t else { unreachable!("iç hata: yok olamayan değer açılıyor") };
        if self.on_heap(t) {
            let p = self.load(l);
            return Loc::Mem(p, 8);
        }
        l.at(self.opt_off(x))
    }

    /// Dolu `T?`nin içi (yazmak için): paylaşılan kutu önce ayrılır.
    pub fn opt_place(&mut self, t: &Ty, l: Loc) -> Loc {
        if self.on_heap(t) {
            let p = self.load(l);
            let q = self.rt(Rt::OwnBox(t.clone()), vec![p]);
            self.store(l, q);
            return Loc::Mem(q, 8);
        }
        self.opt_payload(t, l)
    }

    // ---- kurma (hedef boş) ----

    pub fn wrap_into(&mut self, x: &E, t: &Ty, dst: Loc) {
        let Ty::Optional(inner) = t else { unreachable!("iç hata: sarılan değerin tipi T? değil") };
        if self.on_heap(t) {
            let p = self.new_box(t);
            self.zero(inner, Loc::Mem(p, 8));
            self.store(dst, p);
            return self.into_any(x, Loc::Mem(p, 8));
        }
        let off = self.opt_off(inner);
        self.into_any(x, dst.at(off));
        if off == 1 {
            self.store(dst, V::K(1));
        }
    }

    /// İki kanallı çağrının `Sonuç` değeri olarak alınması: kanallar doğrudan durumun alanına yazar (hedef boş, yalnız biri yazılır).
    pub fn result_into(&mut self, e: &E, dst: Loc) {
        let t = &e.ty;
        let (d, bad, end) = (self.tmp(), self.label(), self.label());
        let l = dst.at(1);
        let [ok, err] = [0, 1].map(|k| !self.scalar(&self.fields(t, k)[0]));
        self.split_call(e, Dest::Split(d, ok.then_some(l), err.then_some(l)), bad);
        for (k, many) in [(0, ok), (1, err)] {
            if k == 1 {
                self.put(Op::Jmp(end));
                self.put(Op::Label(bad));
            }
            self.store(dst, V::K(k));
            if !many {
                self.store(l, V::R(d));
            }
        }
        self.put(Op::Label(end));
    }

    pub fn new_box(&mut self, t: &Ty) -> V {
        let n = self.box_words(t);
        let p = self.rt(Rt::Alloc, vec![V::K(8 * n as i64)]);
        self.store(Loc::Mem(p, 0), V::K(1));
        p
    }

    pub fn variant_into(&mut self, t: &Ty, tag: u32, xs: &[E], dst: Loc) {
        let mut base = dst;
        if self.on_heap(t) {
            if xs.is_empty() && !self.traced(t) {
                return self.store(dst, V::K(tag as i64 + 1));
            }
            let p = self.new_box(t);
            base = Loc::Mem(p, 8);
            (0..self.box_words(t) - 1).for_each(|i| self.store(base.at(i), V::K(0)));
            self.store(base, V::K(tag as i64));
            self.store(dst, p);
        } else {
            self.store(dst, V::K(tag as i64));
            self.no_trace(t, dst);
        }
        let mut at = 1;
        for x in xs {
            self.into_any(x, base.at(at));
            at += self.words(&x.ty);
        }
    }

    // ---- `??` ve `?.` ----

    /// Dolu `a`nın içi; boşsa `other`.
    fn some_or(&mut self, a: &E, other: u32) -> Loc {
        if let Some(l) = self.get_or(a, other) {
            return l;
        }
        let l = self.read(a);
        let w = self.load(l);
        self.put(Op::Br(Cc::E, w, V::K(0), other));
        self.opt_payload(&a.ty, l)
    }

    /// `a ?? b` sonucunun tipi. Sağ taraf `panik(…)` ise onun tipi yoktur: sonucunki soldan okunur.
    fn coalesce_ty(a: &E, b: &E) -> Ty {
        match (&a.ty, &b.ty) {
            (Ty::Optional(t), Ty::Never) => (**t).clone(),
            (_, t) => t.clone(),
        }
    }

    /// Tek sözcüklü, sahipliksiz sonuç.
    pub fn coalesce(&mut self, a: &E, b: &E) -> V {
        if !self.check_ty(&a.ty, a.span) {
            return V::K(0);
        }
        let t = Self::coalesce_ty(a, b);
        let (d, other, end) = (self.tmp_of(&t), self.label(), self.label());
        let l = self.some_or(a, other);
        let v = self.load_ty(l, &t);
        self.put(Op::Mov(d, v));
        self.put(Op::Jmp(end));
        self.put(Op::Label(other));
        let v = self.expr(b);
        self.put(Op::Mov(d, v));
        self.put(Op::Label(end));
        V::R(d)
    }

    pub fn coalesce_into(&mut self, a: &E, b: &E, dst: Loc) {
        if !self.check_ty(&a.ty, a.span) {
            return;
        }
        let (other, end) = (self.label(), self.label());
        if a.ty == b.ty {
            // İki yan da `T?`: dolu sol olduğu gibi kalır.
            let l = self.read(a);
            let w = self.load(l);
            self.put(Op::Br(Cc::E, w, V::K(0), other));
            self.copy(&a.ty, dst, l);
        } else {
            let p = self.some_or(a, other);
            self.copy(&Self::coalesce_ty(a, b), dst, p);
        }
        self.put(Op::Jmp(end));
        self.put(Op::Label(other));
        self.into_any(b, dst);
        self.put(Op::Label(end));
    }

    /// `a?.erişim`: `t` yereli a'nın değeridir. Sonuç `T?` ya da (hedefsiz) yok.
    pub fn chain(&mut self, t: LocalId, a: &E, access: &E, dst: Option<Loc>) {
        if !self.check_ty(&a.ty, a.span) {
            return;
        }
        // Alıcısını değiştiren çağrı değerin kendi yerine yazar, görünümü kullanmaz: yalnız varlığına bakılır.
        let mut used = false;
        crate::denetci::map_locals_e(&mut access.clone(), &mut |id| used |= *id == t);
        let l = if used { self.view(t, a, |s, r| expr_writes(s.c, access, r, &s.gwrites)) } else { self.read(a) };
        let (nil, end) = (self.label(), self.label());
        let w = self.load(l);
        self.put(Op::Br(Cc::E, w, V::K(0), nil));
        match dst {
            Some(d) => self.into_any(access, d),
            None => {
                self.expr(access);
            }
        }
        self.put(Op::Jmp(end));
        self.put(Op::Label(nil));
        if let Some(d) = dst {
            self.store(d, V::K(0));
        }
        self.put(Op::Label(end));
    }

    /// `t` yerelinin değeri olacak `e`: kullanıldığı sürece ne kaynağı ne kendisi değişiyorsa kopyasız, kaynağın yeridir.
    fn view(&mut self, t: LocalId, e: &E, writes: impl Fn(&Self, Root) -> bool) -> Loc {
        let still = is_place(e) && place_path(e).is_some_and(|(r, _)| !writes(self, r)) && !writes(self, Root::Local(t));
        if still {
            let l = self.read(e);
            self.places.insert(t, l);
            return l;
        }
        let l = self.local(t, &e.ty);
        self.drop(&e.ty, l);
        self.into(e, l);
        l
    }

    // ---- eşle ----

    pub fn match_case(&mut self, subject: &E, tmp: LocalId, arms: &[(Vec<IrPat>, Vec<S>)], default: Option<&[S]>) {
        if !self.check_ty(&subject.ty, subject.span) {
            return;
        }
        let writes = |s: &Self, r| arms.iter().any(|(_, b)| body_writes(s.c, b, r, &s.gwrites));
        let (t, l) = (&subject.ty, self.view(tmp, subject, writes));
        let (x, end) = (self.tag(t, l), self.label());
        let far = self.dispatch(x, arms);
        for (k, (pats, body)) in arms.iter().enumerate() {
            let next = self.enter_arm(x, pats, far.as_ref().map(|f| f.0[k]));
            let save = self.free;
            for p in pats {
                let IrPat::Variant(tag, binds) = p else { continue };
                for (i, id) in binds {
                    let f = self.fields(t, *tag)[*i as usize].clone();
                    let at = self.variant_field(t, l, *tag, *i);
                    self.bind(*id, &f, at);
                }
            }
            self.block(body);
            self.free = save;
            self.put(Op::Jmp(end));
            self.put(Op::Label(next));
        }
        if let Some((_, miss)) = far {
            self.put(Op::Label(miss));
        }
        if let Some(b) = default {
            self.block(b);
        }
        self.put(Op::Label(end));
    }

    /// Kolun adı alanın kendisidir: dilde bağlanan ada yazılamaz (T101), kaynak da kol boyunca değişmez (`view`).
    fn bind(&mut self, id: LocalId, t: &Ty, at: Loc) {
        if !self.plain(t) {
            self.places.insert(id, at);
            return;
        }
        if t.is_float() {
            self.f.floats.insert(id);
        }
        let v = self.load_ty(at, t);
        self.put(Op::Mov(id, v));
    }

    // ---- sahiplik ----

    /// Sözcükleri kopyalanmış çeşidin ya da kutunun yeni sahibi.
    pub fn copy_case(&mut self, t: &Ty, at: Loc) {
        if !self.on_heap(t) {
            let skip = self.skip_plain(t, at);
            let p = self.addr(at);
            self.rt(Rt::CopyIn(t.clone()), vec![p]);
            return self.put(Op::Label(skip));
        }
        let (p, skip) = (self.load(at), self.label());
        self.put(Op::Br(Cc::B, p, V::K(SMALL), skip));
        let c = self.load(Loc::Mem(p, 0));
        let n = self.calc(Bin::Add, c, V::K(1));
        self.store(Loc::Mem(p, 0), n);
        self.put(Op::Label(skip));
    }

    /// Durumu, sahip taşıyan durumların aralığı dışındaysa verdiği etikete atlar: `Artı`, `yok` için işlev çağrılmaz.
    fn skip_plain(&mut self, t: &Ty, at: Loc) -> u32 {
        let skip = self.label();
        let (lo, hi) = match t {
            Ty::Optional(_) => (1, 1),
            _ => {
                let ks: Vec<i64> = self.case_handles(t).into_iter().map(|(k, _)| k).collect();
                (ks.iter().copied().min().unwrap_or(0), ks.iter().copied().max().unwrap_or(0))
            }
        };
        let k = self.load(at);
        if lo == hi {
            self.put(Op::Br(Cc::Ne, k, V::K(lo), skip));
        } else {
            // Tek işaretsiz karşılaştırma iki sınırı da tanır.
            let k = if lo == 0 { k } else { self.calc(Bin::Sub, k, V::K(lo)) };
            self.put(Op::Br(Cc::A, k, V::K(hi - lo), skip));
        }
        skip
    }

    /// Değeri bırakır; sözcükleri çağıran sıfırlar.
    pub fn drop_case(&mut self, t: &Ty, at: Loc) {
        if !self.on_heap(t) {
            let skip = self.skip_plain(t, at);
            let p = self.addr(at);
            self.rt(Rt::DropIn(t.clone()), vec![p]);
            return self.put(Op::Label(skip));
        }
        let (p, skip) = (self.load(at), self.label());
        self.put(Op::Br(Cc::B, p, V::K(SMALL), skip));
        self.rt(Rt::DropBox(t.clone()), vec![p]);
        self.put(Op::Label(skip));
    }

    /// `at`: durum sözcüğü. Gövde, o durumun her sahibinin yerini alır.
    fn each_handle(&mut self, t: &Ty, at: Loc, mut body: impl FnMut(&mut Self, &Ty, Loc)) {
        if let Ty::Optional(x) = t {
            for (o, y) in self.handles(x) {
                body(self, &y, at.at(o));
            }
            return;
        }
        let (tag, end) = (self.load(at), self.label());
        for (k, hs) in self.case_handles(t) {
            let next = self.label();
            self.put(Op::Br(Cc::Ne, tag, V::K(k), next));
            for (o, y) in hs {
                let save = self.free;
                body(self, &y, at.at(o));
                self.free = save;
            }
            self.put(Op::Jmp(end));
            self.put(Op::Label(next));
        }
        self.put(Op::Label(end));
    }

    pub fn copy_in_body(&mut self, t: &Ty, at: V) {
        self.each_handle(t, Loc::Mem(at, 0), |s, y, l| s.copy_owner(y, l, l));
    }

    pub fn drop_in_body(&mut self, t: &Ty, at: V) {
        self.each_handle(t, Loc::Mem(at, 0), |s, y, l| s.drop(y, l));
    }

    /// Bir tutan eksilir; sonuncusuysa içi ve kutu bırakılır. Aynı tipten iç kutular özyinelemesiz, sayaç sözcüğünden zincirlenerek
    /// bırakılır: uzun bağlı liste yığını derinleştirmez.
    pub fn drop_box_body(&mut self, t: &Ty, p: V) {
        let (last, top, end) = (self.label(), self.label(), self.label());
        let (todo, b) = (self.tmp(), self.tmp());
        let c = self.load(Loc::Mem(p, 0));
        self.put(Op::Br(Cc::Le, c, V::K(1), last));
        let n = self.calc(Bin::Sub, c, V::K(1));
        self.store(Loc::Mem(p, 0), n);
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(last));
        self.store(Loc::Mem(p, 0), V::K(0));
        self.put(Op::Mov(todo, p));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(todo), V::K(0), end));
        self.put(Op::Mov(b, V::R(todo)));
        self.put(Op::Load(todo, V::R(b), 0));
        self.unlink(t, t, Loc::Mem(V::R(b), 8), todo);
        let n = self.box_words(t);
        self.rt(Rt::Free, vec![V::R(b), V::K(8 * n as i64)]);
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
    }

    /// Kutunun içindeki sahipleri bırakır; son tutanı giden aynı tipten kutular `todo`ya eklenir. Yerinde duran çeşidin içine girilir:
    /// arayüz kutusu → çeşit → arayüz kutusu zinciri de özyinelemesiz kalır.
    fn unlink(&mut self, t: &Ty, part: &Ty, at: Loc, todo: u32) {
        self.each_handle(part, at, |s, y, l| {
            if y != t && matches!(y, Ty::Enum(_)) && !s.on_heap(y) {
                return s.unlink(t, y, l, todo);
            }
            if y != t {
                return s.drop(y, l);
            }
            let (q, skip, free) = (s.load(l), s.label(), s.label());
            s.put(Op::Br(Cc::B, q, V::K(SMALL), skip));
            let c = s.load(Loc::Mem(q, 0));
            s.put(Op::Br(Cc::Le, c, V::K(1), free));
            let n = s.calc(Bin::Sub, c, V::K(1));
            s.store(Loc::Mem(q, 0), n);
            s.put(Op::Jmp(skip));
            s.put(Op::Label(free));
            s.store(Loc::Mem(q, 0), V::R(todo));
            s.put(Op::Mov(todo, q));
            s.put(Op::Label(skip));
        });
    }

    /// Yazılacak kutu: paylaşılıyorsa kopyası.
    pub fn own_box_body(&mut self, t: &Ty, p: V) {
        let shared = self.label();
        let c = self.load(Loc::Mem(p, 0));
        self.put(Op::Br(Cc::Gt, c, V::K(1), shared));
        self.put(Op::Ret(p, V::K(0)));
        self.put(Op::Label(shared));
        let n = self.calc(Bin::Sub, c, V::K(1));
        self.store(Loc::Mem(p, 0), n);
        let q = self.new_box(t);
        let (d, s) = (self.calc(Bin::Add, q, V::K(8)), self.calc(Bin::Add, p, V::K(8)));
        let n = self.box_words(t) - 1;
        self.put(Op::MoveMem(d, s, V::K(n as i64)));
        self.each_handle(t, Loc::Mem(q, 8), |s, y, l| s.copy_owner(y, l, l));
        self.put(Op::Ret(q, V::K(0)));
    }

    // ---- eşitlik ----

    pub fn ne_case(&mut self, t: &Ty, a: Loc, b: Loc, no: u32) {
        let inline = matches!(t, Ty::Optional(_)) && !self.on_heap(t);
        if !inline {
            let args = vec![self.addr(a), self.addr(b)];
            let r = self.rt(Rt::EqIn(t.clone()), args);
            return self.put(Op::Br(Cc::E, r, V::K(0), no));
        }
        self.ne_opt(t, a, b, no);
    }

    fn ne_opt(&mut self, t: &Ty, a: Loc, b: Loc, no: u32) {
        let Ty::Optional(x) = t else { unreachable!("iç hata: T? değil") };
        let (nil, end) = (self.label(), self.label());
        let (v, w) = (self.load(a), self.load(b));
        self.put(Op::Br(Cc::E, v, V::K(0), nil));
        self.put(Op::Br(Cc::E, w, V::K(0), no));
        let (p, q) = (self.opt_payload(t, a), self.opt_payload(t, b));
        self.ne_jump(x, p, q, no);
        self.put(Op::Jmp(end));
        self.put(Op::Label(nil));
        self.put(Op::Br(Cc::Ne, w, V::K(0), no));
        self.put(Op::Label(end));
    }

    /// Yapılar açılmış parçalar: (uzaklık, tip).
    fn leaves(&self, t: &Ty, at: u32, out: &mut Vec<(u32, Ty)>) {
        if let Ty::Struct(s) = t {
            let mut at = at;
            for (n, f) in &self.c.structs[*s as usize].fields {
                if !n.starts_with('\0') {
                    self.leaves(f, at, out);
                }
                at += self.words(f);
            }
        } else {
            out.push((at, t.clone()));
        }
    }

    /// Verilen parçalar eşit değilse `no`. Kendi tipinden bir parça varsa sona kalır ve `top`a dönülerek karşılaştırılır: uzun bağlı liste
    /// yığını derinleştirmez.
    fn eq_parts(&mut self, t: &Ty, ps: Vec<(u32, Ty)>, x: Loc, y: Loc, next: (u32, u32, u32), no: u32) -> bool {
        let tail = ps.iter().rposition(|p| p.1 == *t);
        for (i, (o, f)) in ps.iter().enumerate() {
            if Some(i) != tail {
                self.ne_jump(f, x.at(*o), y.at(*o), no);
            }
        }
        let Some(i) = tail else { return false };
        let (a, b) = (self.addr(x.at(ps[i].0)), self.addr(y.at(ps[i].0)));
        self.put(Op::Mov(next.0, a));
        self.put(Op::Mov(next.1, b));
        self.put(Op::Jmp(next.2));
        true
    }

    pub fn eq_in_body(&mut self, t: &Ty, a: V, b: V) {
        let (ra, rb, top, no, yes) = (self.tmp(), self.tmp(), self.label(), self.label(), self.label());
        self.put(Op::Mov(ra, a));
        self.put(Op::Mov(rb, b));
        self.put(Op::Label(top));
        let (a, b, next) = (Loc::Mem(V::R(ra), 0), Loc::Mem(V::R(rb), 0), (ra, rb, top));
        let (v, w) = (self.load(a), self.load(b));
        if self.on_heap(t) && !self.has_float(t, &mut Vec::new()) {
            // Paylaşılan alt yapıya bir kez bakılır (ondalık varsa bakılır: SayıDeğil kendine eşit değildir).
            self.put(Op::Br(Cc::E, v, w, yes));
        }
        match t {
            Ty::Enum(_) | Ty::Iface(_) => {
                let (x, y) = (self.tag(t, a), self.tag(t, b));
                self.put(Op::Br(Cc::Ne, x, y, no));
                for (k, fields) in self.cases(t) {
                    let (mut ps, mut at) = (Vec::new(), 1);
                    for f in fields {
                        self.leaves(&f, at, &mut ps);
                        at += self.words(&f);
                    }
                    if ps.is_empty() {
                        continue;
                    }
                    let other = self.label();
                    self.put(Op::Br(Cc::Ne, x, V::K(k), other));
                    let (p, q) = (self.case_loc(t, a), self.case_loc(t, b));
                    if !self.eq_parts(t, ps, p, q, next, no) {
                        self.put(Op::Jmp(yes));
                    }
                    self.put(Op::Label(other));
                }
            }
            // Yalnız kutulu `T?` buraya gelir.
            Ty::Optional(x) => {
                let some = self.label();
                self.put(Op::Br(Cc::Ne, v, V::K(0), some));
                self.put(Op::Br(Cc::E, w, V::K(0), yes));
                self.put(Op::Jmp(no));
                self.put(Op::Label(some));
                self.put(Op::Br(Cc::E, w, V::K(0), no));
                let mut ps = Vec::new();
                self.leaves(x, 0, &mut ps);
                let (p, q) = (self.opt_payload(t, a), self.opt_payload(t, b));
                self.eq_parts(t, ps, p, q, next, no);
            }
            _ => unreachable!("iç hata: kutulanamaz tip"),
        }
        self.put(Op::Label(yes));
        self.put(Op::Ret(V::K(1), V::K(0)));
        self.put(Op::Label(no));
    }

    // ---- gösterim ----

    pub fn show_case(&mut self, t: &Ty, cur: u32, l: Loc, depth: V) {
        if let Ty::Optional(x) = t {
            let (nil, end) = (self.label(), self.label());
            let w = self.load(l);
            self.put(Op::Br(Cc::E, w, V::K(0), nil));
            let p = self.opt_payload(t, l);
            if **x == Ty::Str {
                // En dıştaki metin tırnaksız yazılır.
                let quoted = self.label();
                self.put(Op::Br(Cc::Ne, depth, V::K(0), quoted));
                let v = self.load(p);
                self.add(cur, &[Piece::Str(v)]);
                self.put(Op::Jmp(end));
                self.put(Op::Label(quoted));
            }
            let p = self.addr(p);
            let r = self.rt(Rt::Show((**x).clone()), vec![V::R(cur), p, depth]);
            self.put(Op::Mov(cur, r));
            self.put(Op::Jmp(end));
            self.put(Op::Label(nil));
            self.add_lit(cur, "yok");
            return self.put(Op::Label(end));
        }
        let (tag, end) = (self.tag(t, l), self.label());
        let Ty::Enum(e) = t else {
            // Arayüz değeri içindekinin kendisi gibi yazılır.
            for (k, fields) in self.cases(t) {
                let (next, p) = (self.label(), self.case_loc(t, l).at(1));
                self.put(Op::Br(Cc::Ne, tag, V::K(k), next));
                let p = self.addr(p);
                let r = self.rt(Rt::Show(fields[0].clone()), vec![V::R(cur), p, depth]);
                self.put(Op::Mov(cur, r));
                self.put(Op::Jmp(end));
                self.put(Op::Label(next));
            }
            return self.put(Op::Label(end));
        };
        for (k, v) in self.c.enums[*e as usize].variants.iter().enumerate() {
            let next = self.label();
            self.put(Op::Br(Cc::Ne, tag, V::K(k as i64), next));
            if v.fields.is_empty() {
                self.add_lit(cur, &v.name);
            } else {
                let base = self.case_loc(t, l);
                let (mut at, mut lead) = (1, format!("{}(", v.name));
                for (_, f) in &v.fields {
                    self.add_lit(cur, &lead);
                    self.show_at(f, cur, base.at(at), depth);
                    at += self.words(f);
                    lead = ", ".into();
                }
                self.add_lit(cur, ")");
            }
            self.put(Op::Jmp(end));
            self.put(Op::Label(next));
        }
        self.put(Op::Label(end));
    }
}
