//! Harita: tek sözcük, 0 = boş harita (bellek ayrılmamış), değilse gövdenin adresi. Gövdenin tek sahibi vardır, kopya derindir.
//!
//! Gövde: [giriş sayısı, silinmişler dahil][canlı][kapasite][özet tablosu][tablo maskesi (bayt)][gövdenin boyu (bayt)], sonra girişler,
//! ekleme sırasında. Giriş: [damga][anahtar][değer sözcükleri]; damga 0 = silinmiş (sahipleri bırakılmış, sözcükleri 0).
//!
//! Tablo yoksa (0; yalnız tam/mantık anahtar) k. giriş k anahtarınındır. Tablonun gözü: [özetin üst 32 biti][giriş sırası + 1], 0 = boş;
//! doğrusal yoklama. Göz sayısı kapasitenin en az iki katıdır, bu yüzden boş göz hep vardır; silinen girişin gözü yerinde kalır, tablo
//! yalnız büyürken ya da sıkıştırılırken yeniden kurulur.
//!
//! Özet, program başında işletim sisteminden alınan iki gizli sözcükle karılır: çakışan anahtarlar dışarıdan seçilemez.

use super::ara::{Bin, Bit, Lower, Op, Piece, V};
use super::deger::{Loc, Rt, SEED};
use super::x86::Cc;
use crate::erisim::place_path;
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

/// Gövde başlığının sözcükleri.
const HEAD: u32 = 6;
const LEN: u32 = 0;
const LIVE: u32 = 1;
const CAP: u32 = 2;
const INDEX: u32 = 3;
const MASK: u32 = 4;
const BYTES: u32 = 5;

/// Haritanın anahtar ve değer tipi.
pub fn sides(t: &Ty) -> (Ty, Ty) {
    let Ty::Map(k, v) = t else { unreachable!("iç hata: harita değil") };
    ((**k).clone(), (**v).clone())
}

/// Kabın tuttuğu değerin tipi.
fn held(t: &Ty) -> Ty {
    match t {
        Ty::Array(x, _) => (**x).clone(),
        _ => sides(t).1,
    }
}

impl Lower<'_> {
    /// (anahtar metin mi, girişin sözcük sayısı): tipe bağlı olmayan yardımcıların parametresi.
    fn shape(&self, t: &Ty) -> (bool, u32) {
        let (k, v) = sides(t);
        (k == Ty::Str, 2 + self.words(&v))
    }

    // ---- ifadeler ----

    /// Anahtarın girişi; yoksa 0.
    fn entry(&mut self, map: &E, key: &E) -> V {
        let l = self.read_operand(map, &[key]);
        let k = self.expr(key);
        let (m, (s, w)) = (self.load(l), self.shape(&map.ty));
        self.rt(Rt::MapFind(s, w), vec![m, k])
    }

    /// `h[k]`nin yeri (okumak ya da içine yazmak için); anahtar yoksa panik.
    pub fn at_key(&mut self, l: Loc, k: V, t: &Ty, line: u32) -> Loc {
        let (s, w) = self.shape(t);
        let m = self.load(l);
        let e = self.rt(Rt::MapFind(s, w), vec![m, k]);
        let q = if s { "\"" } else { "" };
        let (a, b) =
            (self.str(&format!("haritada {q}")), self.str(&format!("{q} anahtarı yok (güvenli okuma için h.al(anahtar) ?? varsayılan)")));
        let shown = if s { Piece::Str(k) } else { self.int_piece(&sides(t).0, k) };
        self.put(Op::PanicIf(Cc::E, e, V::K(0), vec![Piece::Lit(a), shown, Piece::Lit(b)], line));
        Loc::Mem(e, 16)
    }

    pub fn read_key(&mut self, map: &E, key: &E, line: u32) -> Loc {
        let l = self.read_operand(map, &[key]);
        let k = self.expr(key);
        self.at_key(l, k, &map.ty, line)
    }

    /// Anahtarın değerinin yazılacağı yer: yoksa sıfırlanmış yeni giriş (anahtar metnin yeni tutanı harita).
    pub fn put_key(&mut self, t: &Ty, l: Loc, k: V) -> Loc {
        let (m, (s, w)) = (self.load(l), self.shape(t));
        let (m, at) = self.rt2(Rt::MapPut(s, w), vec![m, k]);
        self.store(l, m);
        Loc::Mem(at, 0)
    }

    pub fn map_native(&mut self, n: Native, args: &[E], e: &E) -> V {
        if !self.check_ty(&args[0].ty, args[0].span) {
            return V::K(0);
        }
        match n {
            Native::HaritaUzunluk | Native::HaritaBosMu => {
                let l = self.read(&args[0]);
                let m = self.load(l);
                let c = self.count(m);
                if n == Native::HaritaUzunluk { c } else { self.set(Cc::E, c, V::K(0)) }
            }
            Native::HaritaIcerir => {
                let x = self.entry(&args[0], &args[1]);
                self.set(Cc::Ne, x, V::K(0))
            }
            Native::HaritaSil => {
                let mut steps = Vec::new();
                self.prepare(&args[0], &mut steps, &[&args[1]]);
                let k = self.expr(&args[1]);
                let l = self.resolve(&steps);
                let m = self.load(l);
                self.rt(Rt::MapDel(args[0].ty.clone()), vec![m, k])
            }
            Native::HaritaTemizle => {
                let mut steps = Vec::new();
                self.prepare(&args[0], &mut steps, &[]);
                let l = self.resolve(&steps);
                self.drop(&args[0].ty, l);
                V::K(0)
            }
            _ => {
                self.no(&format!("haritanın '{}' yöntemi", n.name()), e.span);
                V::K(0)
            }
        }
    }

    /// `h.al(k)`, `d.al(i)`: kapta duran değerin `T?` kopyası (hedef boş). Değer zaten `T?` ise kendisi.
    pub fn get_into(&mut self, map: &E, key: &E, t: &Ty, dst: Loc) {
        self.get_by(map, key, t, dst, Self::copy);
    }

    /// `al`ın sahipsiz görünümü: kaptaki değerin yalnız kendi sözcükleri alınır, gösterdikleri (metin, dizi, harita) kabın kalır.
    /// Bölgesi bırakılmaz; kap değişmediği sürece ve yalnız okunarak kullanılır (`lend`). `T?` kutulu olmamalı.
    pub fn view_into(&mut self, map: &E, key: &E, t: &Ty, dst: Loc) {
        self.get_by(map, key, t, dst, |l, v, dst, src| l.words_copy(l.words(v), dst, src));
    }

    fn get_by(&mut self, map: &E, key: &E, t: &Ty, dst: Loc, copy: fn(&mut Self, &Ty, Loc, Loc)) {
        if !self.check_ty(&map.ty, map.span) {
            return;
        }
        let v = held(&map.ty);
        let (nil, end) = (self.label(), self.label());
        let src = self.find_or(map, key, nil);
        if v == *t {
            copy(self, t, dst, src);
        } else if self.on_heap(t) {
            let p = self.new_box(t);
            copy(self, &v, Loc::Mem(p, 8), src);
            self.store(dst, p);
        } else {
            let off = self.opt_off(&v);
            copy(self, &v, dst.at(off), src);
            if off == 1 {
                self.store(dst, V::K(1));
            }
        }
        self.put(Op::Jmp(end));
        self.put(Op::Label(nil));
        // Görünümün bölgesi önceden sıfır değildir; `yok`un kopyası da tutamaçlarını okur.
        self.zero(t, dst);
        self.store(dst, V::K(0));
        self.put(Op::Label(end));
    }

    /// `h.al(k) ?? b`nin sol tarafı: `T?` kurulmadan değerin haritadaki yeri; yoksa `other`.
    pub fn get_or(&mut self, a: &E, other: u32) -> Option<Loc> {
        let EK::Native(n, args) = &a.kind else { return None };
        if !matches!(Native::ALL[*n as usize], Native::HaritaAl | Native::DiziAl) {
            return None;
        }
        if !self.check_ty(&args[0].ty, args[0].span) || held(&args[0].ty) == a.ty {
            return None;
        }
        Some(self.find_or(&args[0], &args[1], other))
    }

    /// `al`ın bulduğu değerin kaptaki yeri; yoksa `other`.
    fn find_or(&mut self, from: &E, key: &E, other: u32) -> Loc {
        if matches!(from.ty, Ty::Map(..)) {
            let e = self.entry(from, key);
            self.put(Op::Br(Cc::E, e, V::K(0), other));
            return Loc::Mem(e, 16);
        }
        let l = self.read_operand(from, &[key]);
        let i = self.expr(key);
        let (p, n) = (self.load(l), self.load(l.at(1)));
        // İşaretsiz karşılaştırma: eksi sıra da `yok`tur.
        self.put(Op::Br(Cc::Ae, i, n, other));
        self.nth_cell(&held(&from.ty), p, i)
    }

    pub fn map_into(&mut self, t: &Ty, pairs: &[(E, E)], dst: Loc) {
        self.store(dst, V::K(0));
        for (k, v) in pairs {
            let save = self.free;
            let rk = self.operand(k, &[v]);
            let x = self.val(v);
            let at = self.put_key(t, dst, rk);
            self.put_val(&v.ty, at, x);
            self.free = save;
        }
    }

    /// Anahtarlar ya da değerler dizisi: tampon ve öğe sayısı.
    pub fn map_list(&mut self, n: Native, args: &[E]) -> Option<(V, V)> {
        let values = match n {
            Native::HaritaAnahtarlar => false,
            Native::HaritaDegerler => true,
            _ => return None,
        };
        let l = self.read(&args[0]);
        let m = self.load(l);
        Some(self.rt2(Rt::MapList(args[0].ty.clone(), values), vec![m]))
    }

    pub fn for_map(&mut self, key: LocalId, value: Option<LocalId>, map: &E, body: &[S]) {
        if !self.check_ty(&map.ty, map.span) {
            return;
        }
        let ((_, vt), (_, w)) = (sides(&map.ty), self.shape(&map.ty));
        // Gövde haritanın köküne yazabiliyorsa döngü giriş anındaki kopyada gezer.
        let writes = place_path(map).is_some_and(|(r, _)| crate::erisim::body_writes(self.c, body, r, &self.gwrites));
        let h = if writes {
            let t = self.temp(&map.ty);
            self.into(map, t);
            t
        } else {
            self.read(map)
        };
        let (top, cont, check, out) = (self.label(), self.label(), self.label(), self.label());
        let m = self.load(h);
        self.put(Op::Br(Cc::E, m, V::K(0), out));
        let (p, end) = self.entries(m, w);
        self.put(Op::Jmp(check));
        self.put(Op::Label(top));
        let stamp = self.load(Loc::Mem(V::R(p), 0));
        self.put(Op::Br(Cc::E, stamp, V::K(0), cont));
        self.put(Op::Load(key, V::R(p), 8));
        if let Some(v) = value {
            if self.scalar(&vt) {
                if vt.is_float() {
                    self.f.floats.insert(v);
                }
                self.put(Op::Load(v, V::R(p), 16));
            } else {
                self.places.insert(v, Loc::Mem(V::R(p), 16));
            }
        }
        self.looped(body, cont, out);
        self.put(Op::Label(cont));
        self.step(p, V::K(8 * w as i64));
        self.put(Op::Label(check));
        self.put(Op::Br(Cc::Ne, V::R(p), end, top));
        self.put(Op::Label(out));
    }

    // ---- küçük parçalar ----

    /// Canlı giriş sayısı (0 adresinde 0).
    fn count(&mut self, m: V) -> V {
        let (d, end) = (self.tmp(), self.label());
        self.put(Op::Mov(d, V::K(0)));
        self.put(Op::Br(Cc::E, m, V::K(0), end));
        self.put(Op::Load(d, m, 8 * LIVE as i32));
        self.put(Op::Label(end));
        V::R(d)
    }

    fn head(&mut self, m: V, i: u32) -> V {
        self.load(Loc::Mem(m, 0).at(i))
    }

    fn set_head(&mut self, m: V, i: u32, v: V) {
        self.store(Loc::Mem(m, 0).at(i), v);
    }

    /// İlk girişin adresi (ilerletilebilir) ve sonu.
    fn entries(&mut self, m: V, w: u32) -> (u32, V) {
        let (p, n) = (self.tmp(), self.head(m, LEN));
        self.put(Op::Wrap(Bin::Add, p, m, V::K(8 * HEAD as i64)));
        let b = self.calc(Bin::Mul, n, V::K(8 * w as i64));
        let end = self.calc(Bin::Add, V::R(p), b);
        (p, end)
    }

    /// Canlı girişlerde gezer; gövde girişin adresini alır.
    pub fn each_entry(&mut self, m: V, w: u32, body: impl FnOnce(&mut Self, V)) {
        let (top, cont, check) = (self.label(), self.label(), self.label());
        let (p, end) = self.entries(m, w);
        self.put(Op::Jmp(check));
        self.put(Op::Label(top));
        let stamp = self.load(Loc::Mem(V::R(p), 0));
        self.put(Op::Br(Cc::E, stamp, V::K(0), cont));
        body(self, V::R(p));
        self.put(Op::Label(cont));
        self.step(p, V::K(8 * w as i64));
        self.put(Op::Label(check));
        self.put(Op::Br(Cc::Ne, V::R(p), end, top));
    }

    /// n. girişin adresi.
    fn nth(&mut self, m: V, n: V, w: u32) -> V {
        let o = self.calc(Bin::Mul, n, V::K(8 * w as i64));
        let o = self.calc(Bin::Add, o, V::K(8 * HEAD as i64));
        self.calc(Bin::Add, m, o)
    }

    /// Anahtarın özeti (en alt bit 1: damga 0 olamaz). Metinde boy sözcüğü de katılır; baytlar 8'e sıfırla tamamlanmıştır.
    fn hash(&mut self, text: bool, k: V) -> V {
        let st = self.tmp();
        self.put(Op::HeapAddr(st));
        let at = Loc::Mem(V::R(st), 0).at(SEED);
        let (a, b) = (self.load(at), self.load(at.at(1)));
        let b = self.bit(Bit::Or, b, V::K(1));
        // Çarpımın iki yarısının toplamı: her bit bütün bitlere dağılır.
        let fold = |s: &mut Self, x: V| {
            let (lo, hi) = (s.calc(Bin::Mul, x, b), s.mul_hi(x, b));
            s.calc(Bin::Add, lo, hi)
        };
        if !text {
            let x = self.calc(Bin::Add, k, a);
            let h = fold(self, x);
            return self.bit(Bit::Or, h, V::K(1));
        }
        let (h, p, top) = (self.tmp(), self.tmp(), self.label());
        let n = self.load(Loc::Mem(k, 0));
        let n = self.calc(Bin::Add, n, V::K(15));
        let n = self.bit(Bit::And, n, V::K(-8));
        let end = self.calc(Bin::Add, k, n);
        self.put(Op::Mov(h, a));
        self.put(Op::Mov(p, k));
        self.put(Op::Label(top));
        let x = self.load(Loc::Mem(V::R(p), 0));
        let x = self.calc(Bin::Add, x, V::R(h));
        let x = fold(self, x);
        self.put(Op::Mov(h, x));
        self.step(p, V::K(8));
        self.put(Op::Br(Cc::Ne, V::R(p), end, top));
        self.bit(Bit::Or, V::R(h), V::K(1))
    }

    /// Özetin tablodaki ilk gözü (bayt uzaklığı).
    fn first_slot(&mut self, h: V, mask: V) -> u32 {
        let o = self.bit(Bit::Shl, h, V::K(2));
        let d = self.tmp();
        self.put(Op::Bit(Bit::And, d, o, mask));
        d
    }

    fn next_slot(&mut self, o: u32, mask: V) {
        self.step(o, V::K(8));
        self.put(Op::Bit(Bit::And, o, V::R(o), mask));
    }

    /// Boş olmayan haritada anahtarın girişi; yoksa `miss`. `h`: metin anahtarın önceden hesaplanmış özeti.
    fn lookup(&mut self, (s, w): (bool, u32), m: V, k: V, h: Option<V>, miss: u32) -> V {
        let (e, hit) = (self.tmp(), self.label());
        let index = self.head(m, INDEX);
        if !s {
            let indexed = self.label();
            self.put(Op::Br(Cc::Ne, index, V::K(0), indexed));
            let n = self.head(m, LEN);
            self.put(Op::Br(Cc::Ae, k, n, miss));
            let x = self.nth(m, k, w);
            self.put(Op::Mov(e, x));
            let stamp = self.load(Loc::Mem(x, 0));
            self.put(Op::Br(Cc::E, stamp, V::K(0), miss));
            self.put(Op::Jmp(hit));
            self.put(Op::Label(indexed));
        }
        let h = h.unwrap_or_else(|| self.hash(s, k));
        let (hi, mask) = (self.bit(Bit::Shr, h, V::K(32)), self.head(m, MASK));
        let base = self.calc(Bin::Add, m, V::K(8 * HEAD as i64 - 8 * w as i64));
        let (o, top, next) = (self.first_slot(h, mask), self.label(), self.label());
        self.put(Op::Label(top));
        let at = self.off(index, V::R(o));
        let slot = self.load(at);
        self.put(Op::Br(Cc::E, slot, V::K(0), miss));
        let t = self.bit(Bit::Shr, slot, V::K(32));
        self.put(Op::Br(Cc::Ne, t, hi, next));
        let i = self.bit(Bit::And, slot, V::K(0xffff_ffff));
        let i = self.calc(Bin::Mul, i, V::K(8 * w as i64));
        self.put(Op::Wrap(Bin::Add, e, base, i));
        let stamp = self.load(Loc::Mem(V::R(e), 0));
        self.put(Op::Br(Cc::E, stamp, V::K(0), next));
        let x = self.load(Loc::Mem(V::R(e), 8));
        self.put(Op::Br(Cc::E, x, k, hit));
        if s {
            let r = self.rt(Rt::StrEq, vec![x, k]);
            self.put(Op::Br(Cc::Ne, r, V::K(0), hit));
        }
        self.put(Op::Label(next));
        self.next_slot(o, mask);
        self.put(Op::Jmp(top));
        self.put(Op::Label(hit));
        V::R(e)
    }

    /// n. girişi tabloya yazar (anahtar tabloda yok).
    fn add_slot(&mut self, index: V, mask: V, h: V, n: V) {
        let (o, top, free) = (self.first_slot(h, mask), self.label(), self.label());
        self.put(Op::Label(top));
        let at = self.off(index, V::R(o));
        let x = self.load(at);
        self.put(Op::Br(Cc::E, x, V::K(0), free));
        self.next_slot(o, mask);
        self.put(Op::Jmp(top));
        self.put(Op::Label(free));
        let hi = self.bit(Bit::Shr, h, V::K(32));
        let hi = self.bit(Bit::Shl, hi, V::K(32));
        let x = self.calc(Bin::Add, hi, n);
        let x = self.calc(Bin::Add, x, V::K(1));
        self.store(at, x);
    }

    // ---- yardımcı gövdeler ----

    pub fn map_find_body(&mut self, sh: (bool, u32), m: V, k: V) {
        let miss = self.label();
        self.put(Op::Br(Cc::E, m, V::K(0), miss));
        let e = self.lookup(sh, m, k, None, miss);
        self.put(Op::Ret(e, V::K(0)));
        self.put(Op::Label(miss));
    }

    /// Sonuç: haritanın (taşınmış olabilecek) adresi ve değerin yeri.
    pub fn map_put_body(&mut self, sh: (bool, u32), m0: V, k: V) {
        let (s, w) = sh;
        let (m, have, miss, room, push) = (self.tmp(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Mov(m, m0));
        let h = s.then(|| self.hash(s, k));
        self.put(Op::Br(Cc::Ne, m0, V::K(0), have));
        let words = (HEAD + 4 * w).next_power_of_two();
        let p = self.rt(Rt::Alloc, vec![V::K(8 * words as i64)]);
        for (i, v) in [(LEN, 0), (LIVE, 0), (CAP, (words - HEAD) / w), (INDEX, 0), (MASK, 0), (BYTES, 8 * words)] {
            self.set_head(p, i, V::K(v as i64));
        }
        self.put(Op::Mov(m, p));
        if s {
            self.rt(Rt::MapIndex(s, w), vec![V::R(m)]);
        }
        self.put(Op::Jmp(miss));
        self.put(Op::Label(have));
        let e = self.lookup(sh, V::R(m), k, h, miss);
        let at = self.calc(Bin::Add, e, V::K(16));
        self.put(Op::Ret(V::R(m), at));

        self.put(Op::Label(miss));
        let (n, cap) = (self.head(V::R(m), LEN), self.head(V::R(m), CAP));
        self.put(Op::Br(Cc::Ne, n, cap, room));
        let q = self.rt(Rt::MapRoom(s, w), vec![V::R(m)]);
        self.put(Op::Mov(m, q));
        self.put(Op::Label(room));
        let m = V::R(m);
        let n = self.head(m, LEN);
        if !s {
            let (x, slot) = (self.head(m, INDEX), self.label());
            self.put(Op::Br(Cc::Ne, x, V::K(0), slot));
            self.put(Op::Br(Cc::E, k, n, push));
            self.rt(Rt::MapIndex(s, w), vec![m]);
            self.put(Op::Label(slot));
        }
        let hk = h.unwrap_or_else(|| self.hash(s, k));
        let (x, mask) = (self.head(m, INDEX), self.head(m, MASK));
        self.add_slot(x, mask, hk, n);
        self.put(Op::Label(push));
        let e = self.nth(m, n, w);
        let l = Loc::Mem(e, 0);
        self.store(l, h.unwrap_or(V::K(1)));
        self.store(l.at(1), k);
        (2..w).for_each(|i| self.store(l.at(i), V::K(0)));
        if s {
            self.retain(k);
        }
        let n = self.calc(Bin::Add, n, V::K(1));
        self.set_head(m, LEN, n);
        let c = self.head(m, LIVE);
        let c = self.calc(Bin::Add, c, V::K(1));
        self.set_head(m, LIVE, c);
        let at = self.calc(Bin::Add, e, V::K(16));
        self.put(Op::Ret(m, at));
    }

    /// Dolu gövdede yer açar: yarısı silinmişse sıkıştırır, değilse iki katına büyütür. Sonuç: yeni adres.
    pub fn map_room_body(&mut self, (s, w): (bool, u32), m: V) {
        let (grow, small, moved, done) = (self.label(), self.label(), self.label(), self.label());
        let (n, c) = (self.head(m, LEN), self.head(m, LIVE));
        let twice = self.calc(Bin::Add, c, c);
        self.put(Op::Br(Cc::Gt, twice, n, grow));
        let to = self.tmp();
        self.put(Op::Wrap(Bin::Add, to, m, V::K(8 * HEAD as i64)));
        self.each_entry(m, w, |g, e| {
            let same = g.label();
            g.put(Op::Br(Cc::E, e, V::R(to), same));
            g.words_copy(w, Loc::Mem(V::R(to), 0), Loc::Mem(e, 0));
            g.put(Op::Label(same));
            g.step(to, V::K(8 * w as i64));
        });
        self.set_head(m, LEN, c);
        self.rt(Rt::MapIndex(s, w), vec![m]);
        self.put(Op::Ret(m, V::K(0)));

        self.put(Op::Label(grow));
        let (q, from) = (self.tmp(), self.head(m, BYTES));
        let size = self.calc(Bin::Add, from, from);
        self.put(Op::Br(Cc::Lt, from, V::K(1 << self.big()), small));
        self.put(Op::Mremap(q, m, from, size));
        self.put(Op::Jmp(moved));
        self.put(Op::Label(small));
        let p = self.rt(Rt::Alloc, vec![size]);
        self.put(Op::Mov(q, p));
        let words = self.bit(Bit::Shr, from, V::K(3));
        self.put(Op::MoveMem(p, m, words));
        self.rt(Rt::Free, vec![m, from]);
        self.put(Op::Label(moved));
        let q = V::R(q);
        self.set_head(q, BYTES, size);
        let words = self.bit(Bit::Shr, size, V::K(3));
        let words = self.calc(Bin::Sub, words, V::K(HEAD as i64));
        let cap = self.calc(Bin::Div, words, V::K(w as i64));
        self.set_head(q, CAP, cap);
        let x = self.head(q, INDEX);
        self.put(Op::Br(Cc::E, x, V::K(0), done));
        self.rt(Rt::MapIndex(s, w), vec![q]);
        self.put(Op::Label(done));
        self.put(Op::Ret(q, V::K(0)));
    }

    /// Özet tablosunu kapasiteye göre baştan kurar.
    pub fn map_index_body(&mut self, (s, w): (bool, u32), m: V) {
        self.free_index(m);
        let cap = self.head(m, CAP);
        let want = self.calc(Bin::Mul, cap, V::K(16));
        let (k, size) = self.class(want);
        let (x, clean) = (self.rt(Rt::Alloc, vec![size]), self.label());
        // Büyük parça işletim sisteminden sıfır gelir.
        self.put(Op::Br(Cc::Ge, k, V::K(self.big()), clean));
        let (o, top) = (self.tmp(), self.label());
        self.put(Op::Mov(o, V::K(0)));
        self.put(Op::Label(top));
        let at = self.off(x, V::R(o));
        self.store(at, V::K(0));
        self.step(o, V::K(8));
        self.put(Op::Br(Cc::Ne, V::R(o), size, top));
        self.put(Op::Label(clean));
        let mask = self.calc(Bin::Sub, size, V::K(8));
        self.set_head(m, INDEX, x);
        self.set_head(m, MASK, mask);
        let (i, last) = (self.tmp(), self.tmp());
        self.put(Op::Wrap(Bin::Add, last, m, V::K(8 * HEAD as i64)));
        self.put(Op::Mov(i, V::K(0)));
        self.each_entry(m, w, |g, e| {
            // Sıra, girişler arasındaki uzaklıktan sayılır (silinmişler atlanır).
            let (more, here) = (g.label(), g.label());
            g.put(Op::Label(more));
            g.put(Op::Br(Cc::E, V::R(last), e, here));
            g.step(last, V::K(8 * w as i64));
            g.step(i, V::K(1));
            g.put(Op::Jmp(more));
            g.put(Op::Label(here));
            let h = if s {
                g.load(Loc::Mem(e, 0))
            } else {
                let key = g.load(Loc::Mem(e, 8));
                g.hash(s, key)
            };
            g.add_slot(x, mask, h, V::R(i));
        });
    }

    fn free_index(&mut self, m: V) {
        let (x, none) = (self.head(m, INDEX), self.label());
        self.put(Op::Br(Cc::E, x, V::K(0), none));
        let mask = self.head(m, MASK);
        let size = self.calc(Bin::Add, mask, V::K(8));
        self.rt(Rt::Free, vec![x, size]);
        self.put(Op::Label(none));
    }

    /// Boş olmayan haritanın kopyası; `raw`: girişlerin sahipleri ödünç kalır (`gorev.rs`).
    pub fn map_copy_body(&mut self, t: &Ty, m: V, raw: bool) {
        let ((s, w), (_, vt)) = (self.shape(t), sides(t));
        let (some, bare) = (self.label(), self.label());
        let c = self.head(m, LIVE);
        self.put(Op::Br(Cc::Ne, c, V::K(0), some));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(some));
        let (bytes, n) = (self.head(m, BYTES), self.head(m, LEN));
        let q = self.rt(Rt::Alloc, vec![bytes]);
        let words = self.calc(Bin::Mul, n, V::K(w as i64));
        let words = self.calc(Bin::Add, words, V::K(HEAD as i64));
        self.put(Op::MoveMem(q, m, words));
        let (x, mask) = (self.head(m, INDEX), self.head(m, MASK));
        self.put(Op::Br(Cc::E, x, V::K(0), bare));
        let size = self.calc(Bin::Add, mask, V::K(8));
        let y = self.rt(Rt::Alloc, vec![size]);
        let words = self.bit(Bit::Shr, size, V::K(3));
        self.put(Op::MoveMem(y, x, words));
        self.set_head(q, INDEX, y);
        self.put(Op::Label(bare));
        let hs = self.handles(&vt);
        if !raw && (s || !hs.is_empty()) {
            self.each_entry(q, w, |g, e| {
                let l = Loc::Mem(e, 0);
                if s {
                    let k = g.load(l.at(1));
                    g.retain(k);
                }
                for (o, y) in hs {
                    g.copy_owner(&y, l.at(2 + o), l.at(2 + o));
                }
            });
        }
        self.put(Op::Ret(q, V::K(0)));
    }

    pub fn map_drop_body(&mut self, t: &Ty, m: V) {
        let ((s, w), (kt, vt)) = (self.shape(t), sides(t));
        if s || !self.handles(&vt).is_empty() {
            self.each_entry(m, w, |g, e| {
                g.drop(&kt, Loc::Mem(e, 8));
                g.drop(&vt, Loc::Mem(e, 16));
            });
        }
        self.free_index(m);
        let bytes = self.head(m, BYTES);
        self.rt(Rt::Free, vec![m, bytes]);
    }

    /// Sildiyse 1.
    pub fn map_del_body(&mut self, t: &Ty, m: V, k: V) {
        let (sh, (kt, vt), miss) = (self.shape(t), sides(t), self.label());
        self.put(Op::Br(Cc::E, m, V::K(0), miss));
        let e = self.lookup(sh, m, k, None, miss);
        self.drop(&kt, Loc::Mem(e, 8));
        self.drop(&vt, Loc::Mem(e, 16));
        self.store(Loc::Mem(e, 0), V::K(0));
        let c = self.head(m, LIVE);
        let c = self.calc(Bin::Sub, c, V::K(1));
        self.set_head(m, LIVE, c);
        self.put(Op::Ret(V::K(1), V::K(0)));
        self.put(Op::Label(miss));
    }

    /// Sıra önemsiz: aynı anahtarlar, eşit değerler.
    pub fn map_eq_body(&mut self, t: &Ty, a: V, b: V) {
        let ((s, w), (_, vt)) = (self.shape(t), sides(t));
        let (no, yes) = (self.label(), self.label());
        let (x, y) = (self.count(a), self.count(b));
        self.put(Op::Br(Cc::Ne, x, y, no));
        self.put(Op::Br(Cc::E, x, V::K(0), yes));
        self.each_entry(a, w, |g, e| {
            let k = g.load(Loc::Mem(e, 8));
            let f = g.rt(Rt::MapFind(s, w), vec![b, k]);
            g.put(Op::Br(Cc::E, f, V::K(0), no));
            g.ne_jump(&vt, Loc::Mem(e, 16), Loc::Mem(f, 16), no);
        });
        self.put(Op::Label(yes));
        self.put(Op::Ret(V::K(1), V::K(0)));
        self.put(Op::Label(no));
    }

    pub fn map_list_body(&mut self, t: &Ty, values: bool, m: V) {
        let ((_, w), (kt, vt)) = (self.shape(t), sides(t));
        let (x, at) = if values { (vt, 16) } else { (kt, 8) };
        let (n, some, q) = (self.count(m), self.label(), self.tmp());
        self.put(Op::Br(Cc::Ne, n, V::K(0), some));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(some));
        let b = V::K(self.size(&x));
        let bytes = self.calc(Bin::Mul, n, b);
        let p = self.rt(Rt::Alloc, vec![bytes]);
        self.put(Op::Mov(q, p));
        self.each_entry(m, w, |g, e| {
            let to = g.cell(&x, V::R(q), 0);
            g.copy(&x, to, Loc::Mem(e, at));
            g.step(q, b);
        });
        self.put(Op::Ret(p, n));
    }

    /// `values` yanlışsa yalnız anahtarlar yazılır (küme).
    pub fn show_map(&mut self, t: &Ty, cur: u32, l: Loc, depth: V, values: bool) {
        let ((_, w), (kt, vt)) = (self.shape(t), sides(t));
        let m = self.load(l);
        let (c, some, end, seen) = (self.count(m), self.label(), self.label(), self.tmp());
        self.put(Op::Br(Cc::Ne, c, V::K(0), some));
        self.add_lit(cur, if values { "[:]" } else { "[]" });
        self.put(Op::Jmp(end));
        self.put(Op::Label(some));
        self.put(Op::Mov(seen, V::K(0)));
        self.add_lit(cur, "[");
        self.each_entry(m, w, |g, e| {
            let first = g.label();
            g.put(Op::Br(Cc::E, V::R(seen), V::K(0), first));
            g.add_lit(cur, ", ");
            g.put(Op::Label(first));
            g.put(Op::Mov(seen, V::K(1)));
            g.show_at(&kt, cur, Loc::Mem(e, 8), depth);
            if values {
                g.add_lit(cur, ": ");
                g.show_at(&vt, cur, Loc::Mem(e, 16), depth);
            }
        });
        self.add_lit(cur, "]");
        self.put(Op::Label(end));
    }
}
