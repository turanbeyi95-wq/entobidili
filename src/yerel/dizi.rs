//! Dizi yöntemleri (geri çağrı almayanlar), `a + b`, `ekleHepsi`, aralıktan dizi. Yerleşim ve sahiplik kuralları `deger.rs`te.
//!
//! Sıralama: `tam` ve `ondalık` bayt bayt dağıtmayla (LSD; yalnız öğeler arasında değişen baytlar gezilir, süre girdinin sırasından
//! bağımsız), kısa diziler ekleyerek; `metin` kararlı birleştirmeyle, zaten sıralı parçalar karşılaştırılmadan geçer.

use super::ara::{Bin, Bit, Cc, FBin, Lower, Op, Piece, V};
use super::deger::{FIX, Loc, Rt, Val};
use super::ondalik::num;
use crate::kutuphane::imzalar::Native;
use crate::matematik::Sub;
use crate::tip::*;

/// Bu boya kadar ekleyerek sıralama.
const SHORT: i64 = 48;
/// Aralıktan kurulan dizinin sınırı (sanal makineyle aynı).
const RANGE: i64 = 100_000_000;
/// Bu kadar öğenin 32 bitlik yarıları 64 bitte taşmadan toplanır.
const SUM_SPLIT: i64 = 1 << 31;

impl Lower<'_> {
    /// Değiştirilen dizinin yeri: indisler, sonra `later` ifadeler, en son yer çözülür (`f` ötekileri hesaplar).
    pub fn target<T>(&mut self, d: &E, later: &[&E], f: impl FnOnce(&mut Self) -> T) -> (Loc, T) {
        let mut steps = Vec::new();
        self.prepare(d, &mut steps, later);
        let x = f(self);
        (self.resolve(&steps), x)
    }

    /// Dizinin öğe tipi.
    pub fn item_of(t: &Ty) -> Ty {
        let Ty::Array(x, _) = t else { unreachable!("iç hata: dizi değil") };
        (**x).clone()
    }

    /// Değerin dizideki ilk sırası; yoksa eksi.
    pub fn item_index(&mut self, args: &[E]) -> V {
        let x = Self::item_of(&args[0].ty);
        let l = self.read_operand(&args[0], &[&args[1]]);
        let v = if self.scalar(&x) {
            self.expr(&args[1])
        } else {
            let at = self.read(&args[1]);
            self.addr(at)
        };
        let (p, len) = (self.load(l), self.load(l.at(1)));
        self.rt(Rt::IndexOf(x), vec![p, len, v])
    }

    /// `bul`: `tam?`.
    pub fn search_into(&mut self, n: Native, args: &[E], dst: Loc) {
        if !self.check_ty(&args[0].ty, args[0].span) {
            return;
        }
        let r = if n == Native::DiziBul { self.item_index(args) } else { self.found_at(args) };
        let end = self.label();
        self.store(dst, V::K(0));
        self.put(Op::Br(Cc::Lt, r, V::K(0), end));
        self.store(dst.at(1), r);
        self.store(dst, V::K(1));
        self.put(Op::Label(end));
    }

    /// Tek sözcüklü, sahipliksiz sonuç veren ya da sonuçsuz yöntemler.
    pub fn list_value(&mut self, n: Native, args: &[E], e: &E) -> Option<V> {
        let x = Self::item_of(&args[0].ty);
        Some(match n {
            Native::DiziIcerir => {
                let r = self.item_index(args);
                self.set(Cc::Ge, r, V::K(0))
            }
            Native::DiziToplamTam => {
                let l = self.read(&args[0]);
                let (p, len) = (self.load(l), self.load(l.at(1)));
                let (s, bad) = self.rt2(Rt::Sum(x), vec![p, len]);
                let (k, line) = (self.str("tam sayı taşması: toplam 'tam' sınırını aşıyor"), self.line(e.span));
                self.put(Op::PanicIf(Cc::Ne, bad, V::K(0), vec![Piece::Lit(k)], line));
                s
            }
            Native::DiziToplamOnd => {
                let l = self.read(&args[0]);
                let (p, len) = (self.load(l), self.load(l.at(1)));
                self.rt(Rt::Math(Sub::Sum), vec![p, len, V::K(1)])
            }
            Native::DiziOrtalama => {
                let l = self.read(&args[0]);
                let (p, len) = (self.load(l), self.load(l.at(1)));
                let (k, line) = (self.str("boş dizinin ortalaması yok"), self.line(e.span));
                self.put(Op::PanicIf(Cc::E, len, V::K(0), vec![Piece::Lit(k)], line));
                if x.is_float() {
                    return Some(self.rt(Rt::Math(Sub::Sum), vec![p, len, len]));
                }
                // Kesin toplam (s + w · 2^64) ondalığa aynen sığan üç parçada.
                let (s, w) = self.rt2(Rt::Sum(x), vec![p, len]);
                let (r, at) = (self.f.fixed, self.tmp());
                self.f.regions.push((r, 3));
                self.f.fixed += 3;
                self.put(Op::Addr(at, FIX + r));
                let (hi, lo) = (self.bit(Bit::Sar, s, V::K(32)), self.bit(Bit::And, s, V::K(0xffff_ffff)));
                for (i, (v, k)) in [(w, 64), (hi, 32), (lo, 0)].into_iter().enumerate() {
                    let f = self.int_to_float(v);
                    let d = self.tmp_of(&Ty::Float);
                    self.put(Op::FBin(FBin::Mul, d, f, num(2f64.powi(k))));
                    self.put(Op::Store(V::R(at), 8 * i as i32, V::R(d)));
                }
                self.rt(Rt::Math(Sub::Sum), vec![V::R(at), V::K(3), len])
            }
            Native::ToplamBolu => {
                let (l, d) = (self.read(&args[0]), self.expr(&args[1]));
                let (p, len) = (self.load(l), self.load(l.at(1)));
                self.rt(Rt::Math(Sub::Sum), vec![p, len, d])
            }
            Native::DiziSirala => {
                let (l, _) = self.target(&args[0], &[], |_| ());
                let (p, len) = (self.load(l), self.load(l.at(1)));
                let k = match x {
                    Ty::Str => Rt::SortText,
                    Ty::Num(Num::U64) => Rt::SortNat,
                    Ty::Num(n) => Rt::SortSmall(n),
                    _ => Rt::Sort(x.is_float()),
                };
                self.rt(k, vec![p, len]);
                V::K(0)
            }
            Native::DiziTers => {
                let (l, _) = self.target(&args[0], &[], |_| ());
                let (p, len) = (self.load(l), self.load(l.at(1)));
                self.rt(Rt::Flip(x), vec![p, len]);
                V::K(0)
            }
            Native::DiziEkleHepsi => {
                let t = self.temp(&args[1].ty);
                let (l, _) = self.target(&args[0], &[&args[1]], |g| g.into(&args[1], t));
                self.extend(&args[0].ty, l, t);
                V::K(0)
            }
            Native::DiziAraya => {
                self.insert(&x, args, e);
                V::K(0)
            }
            Native::DiziHerBiri | Native::DiziVarMi | Native::DiziHepsiMi | Native::DiziSiralaFn => self.callback_value(n, args, e),
            Native::DiziIndirge if self.plain(&e.ty) => self.callback_value(n, args, e),
            Native::DiziSil if self.plain(&e.ty) => {
                let (h, at) = self.removed(args, e);
                let v = self.load_ty(at, &e.ty);
                self.close_gap(&x, h, at);
                v
            }
            Native::DiziIlk | Native::DiziSonuncu if self.plain(&e.ty) => {
                let l = self.end_item(n, args, e);
                self.load_ty(l, &e.ty)
            }
            _ => return None,
        })
    }

    /// Çok sözcüklü ya da sahipli sonuç (hedef boş).
    pub fn list_into(&mut self, n: Native, args: &[E], e: &E, dst: Loc) -> bool {
        match n {
            Native::DiziIlk | Native::DiziSonuncu => {
                let l = self.end_item(n, args, e);
                self.copy(&e.ty, dst, l);
            }
            Native::DiziSil => {
                let (h, at) = self.removed(args, e);
                self.words_copy(self.words(&e.ty), dst, at);
                self.close_gap(&e.ty, h, at);
            }
            Native::DiziBirlesik => {
                self.into(&args[0], dst);
                let t = self.temp(&e.ty);
                self.into(&args[1], t);
                self.extend(&e.ty, dst, t);
            }
            Native::DiziDonustur | Native::DiziSuz | Native::DiziIndirge => self.callback_into(n, args, e, dst),
            Native::DiziDilim => self.slice_into(args, e, dst),
            _ => return false,
        }
        true
    }

    fn end_item(&mut self, n: Native, args: &[E], e: &E) -> Loc {
        let first = n == Native::DiziIlk;
        let l = self.read(&args[0]);
        let (p, len) = (self.load(l), self.load(l.at(1)));
        let k = self.str(if first { "boş dizinin ilk öğesi yok" } else { "boş dizinin son öğesi yok" });
        let line = self.line(e.span);
        self.put(Op::PanicIf(Cc::E, len, V::K(0), vec![Piece::Lit(k)], line));
        if first {
            return self.cell(&e.ty, p, 0);
        }
        let i = self.calc(Bin::Sub, len, V::K(1));
        self.nth_cell(&e.ty, p, i)
    }

    /// `p` tamponundaki i. sözcük.
    pub fn nth_item(&mut self, p: V, i: V) -> Loc {
        let d = self.tmp();
        self.at_index(d, p, i, 8);
        Loc::Mem(V::R(d), 0)
    }

    /// `p` tamponundaki i. `x` öğesi.
    pub fn nth_cell(&mut self, x: &Ty, p: V, i: V) -> Loc {
        let d = self.tmp();
        self.at_index(d, p, i, self.size(x));
        self.cell(x, V::R(d), 0)
    }

    /// `sil`: dizinin ve silinecek öğenin yeri (öğe önce okunmalı, sonra `close_gap`).
    fn removed(&mut self, args: &[E], e: &E) -> (Loc, Loc) {
        let (h, i) = self.target(&args[0], &[&args[1]], |g| g.expr(&args[1]));
        let (p, len) = (self.load(h), self.load(h.at(1)));
        let k = self.from_end(i, len);
        let lits = ["sil: indeks ", " dizi sınırı dışında (uzunluk ", ")"].map(|x| Piece::Lit(self.str(x)));
        let line = self.line(e.span);
        self.put(Op::PanicIf(Cc::Ae, k, len, vec![lits[0], Piece::Int(i), lits[1], Piece::Int(len), lits[2]], line));
        (h, self.nth_cell(&e.ty, p, k))
    }

    /// Boşalan öğenin sağındakileri bir öğe sola çeker, uzunluğu azaltır.
    fn close_gap(&mut self, x: &Ty, h: Loc, at: Loc) {
        let (p, len, to) = (self.load(h), self.load(h.at(1)), self.raw_addr(at));
        let from = self.calc(Bin::Add, to, V::K(self.size(x)));
        let n = self.calc(Bin::Sub, len, V::K(1));
        let end = self.nth_cell(x, p, n);
        let end = self.raw_addr(end);
        let bytes = self.calc(Bin::Sub, end, to);
        self.move_span(x, to, from, bytes);
        self.store(h.at(1), n);
    }

    fn insert(&mut self, x: &Ty, args: &[E], e: &E) {
        let (h, (i, v)) = self.target(&args[0], &[&args[1], &args[2]], |g| (g.operand(&args[1], &[&args[2]]), g.val(&args[2])));
        let len = self.load(h.at(1));
        let k = self.from_end(i, len);
        let lits = ["araya: indeks ", " geçersiz (-", " ile ", " arasında olmalı)"].map(|x| Piece::Lit(self.str(x)));
        let line = self.line(e.span);
        let text = vec![lits[0], Piece::Int(i), lits[1], Piece::Int(len), lits[2], Piece::Int(len), lits[3]];
        self.put(Op::PanicIf(Cc::A, k, len, text, line));
        let n = self.calc(Bin::Add, len, V::K(1));
        let size = self.size(x);
        self.reserve(h, len, n, size);
        let p = self.load(h);
        let at = self.nth_cell(x, p, k);
        let (from, end) = (self.raw_addr(at), self.nth_cell(x, p, len));
        let end = self.raw_addr(end);
        self.rt(Rt::Gap(size as u32), vec![from, end]);
        match v {
            Val::One(v) => self.store(at, v),
            Val::Many(s) => self.shift(x, at, s),
        }
        self.store(h.at(1), n);
    }

    /// Kapasite en az `need` olana kadar büyütür (`size`: öğe boyu, bayt).
    pub fn reserve(&mut self, h: Loc, len: V, need: V, size: i64) {
        let (top, ok) = (self.label(), self.label());
        self.put(Op::Label(top));
        let (p, cap) = (self.load(h), self.load(h.at(2)));
        self.put(Op::Br(Cc::Ge, cap, need, ok));
        let (q, c) = self.rt2(Rt::Grow, vec![p, len, cap, V::K(size)]);
        self.store(h, q);
        self.store(h.at(2), c);
        self.put(Op::Jmp(top));
        self.put(Op::Label(ok));
    }

    /// `t` bölgesindeki dizinin öğelerini `h`nin sonuna taşır; `t` boşalır.
    fn extend(&mut self, ty: &Ty, h: Loc, t: Loc) {
        let x = Self::item_of(ty);
        let (len, more, take, end) = (self.load(h.at(1)), self.load(t.at(1)), self.label(), self.label());
        // `len`, `h` çerçevedeyse onun yazmacıdır: sonradan değişeceği için kopyası.
        let (len, more) = (self.calc(Bin::Add, len, V::K(0)), self.calc(Bin::Add, more, V::K(0)));
        self.put(Op::Br(Cc::E, more, V::K(0), end));
        self.put(Op::Br(Cc::E, len, V::K(0), take));
        let n = self.calc(Bin::Add, len, more);
        self.reserve(h, len, n, self.size(&x));
        let (p, q) = (self.load(h), self.load(t));
        let at = self.nth_cell(&x, p, len);
        let at = self.raw_addr(at);
        self.move_items(&x, at, q, more);
        self.store(h.at(1), n);
        // Öğeler taşındı: geçicide yalnız tampon bırakılır.
        self.store(t.at(1), V::K(0));
        self.drop(ty, t);
        self.put(Op::Jmp(end));
        self.put(Op::Label(take));
        self.drop(ty, h);
        self.shift(ty, h, t);
        self.put(Op::Label(end));
    }

    fn slice_into(&mut self, args: &[E], e: &E, dst: Loc) {
        let x = Self::item_of(&e.ty);
        let l = self.read_operand(&args[0], &[&args[1], &args[2]]);
        let (a, b) = (self.operand(&args[1], &[&args[2]]), self.expr(&args[2]));
        let (p, n) = (self.load(l), self.load(l.at(1)));
        let (lo, hi) = (self.from_end(a, n), self.from_end(b, n));
        let (bad, ok, line) = (self.label(), self.label(), self.line(e.span));
        self.put(Op::Br(Cc::Lt, lo, V::K(0), bad));
        self.put(Op::Br(Cc::Gt, hi, n, bad));
        self.put(Op::Br(Cc::Le, lo, hi, ok));
        self.put(Op::Label(bad));
        let lits = ["dilim(", ", ", "): geçersiz aralık, dizinin uzunluğu "].map(|x| Piece::Lit(self.str(x)));
        self.put(Op::Panic(vec![lits[0], Piece::Int(a), lits[1], Piece::Int(b), lits[2], Piece::Int(n)], line));
        self.put(Op::Label(ok));
        let at = self.nth_cell(&x, p, lo);
        let (at, n) = (self.raw_addr(at), self.calc(Bin::Sub, hi, lo));
        let q = self.rt(Rt::Copy(x), vec![at, n]);
        [q, n, n].into_iter().enumerate().for_each(|(i, v)| self.store(dst.at(i as u32), v));
    }

    /// Dilimin i. öğesinin dizideki sırası (sınır denetimli).
    pub fn slice_at(&mut self, i: V, (st, ln): (V, V), line: u32) -> V {
        let lits = ["dilim sınırı aşıldı: indeks ", ", dilimin uzunluğu "].map(|t| Piece::Lit(self.str(t)));
        let text = vec![lits[0], Piece::Int(i), lits[1], Piece::Int(ln)];
        // Hızlı yol bir toplama ve tek işaretsiz karşılaştırmadır; eksi sıra yavaş kolda düzeltilir.
        let (at, ok) = (self.tmp(), self.label());
        self.put(Op::Wrap(Bin::Add, at, st, i));
        self.put(Op::Br(Cc::B, i, ln, ok));
        self.put(Op::Wrap(Bin::Add, at, i, ln));
        self.put(Op::PanicIf(Cc::Ae, V::R(at), ln, text, line));
        self.put(Op::Wrap(Bin::Add, at, st, V::R(at)));
        self.put(Op::Label(ok));
        self.nonneg.insert(at);
        V::R(at)
    }

    /// Dilimin sıra ve sınır denetimleri (öneri 009, §6).
    pub fn slice_native(&mut self, n: Native, args: &[E], e: &E) -> V {
        let (x, y) = (self.operand(&args[0], &[&args[1], &args[2]]), self.operand(&args[1], &[&args[2]]));
        let (z, line) = (self.expr(&args[2]), self.line(e.span));
        if n == Native::DilimSira {
            return self.slice_at(x, (y, z), line);
        }
        let (lo, hi) = (self.from_end(y, x), self.from_end(z, x));
        // Başlangıç 0 değilse aynı denetim az önce `DilimBas`ta yapıldı.
        if n == Native::DilimBoy && !matches!(args[1].kind, EK::Int(0)) {
            return self.calc(Bin::Sub, hi, lo);
        }
        let lits = ["[", "..", "]: geçersiz parça, uzunluk "].map(|t| Piece::Lit(self.str(t)));
        let text = vec![lits[0], Piece::Int(y), lits[1], Piece::Int(z), lits[2], Piece::Int(x)];
        self.put(Op::PanicIf(Cc::Lt, lo, V::K(0), text.clone(), line));
        self.put(Op::PanicIf(Cc::Gt, hi, x, text.clone(), line));
        self.put(Op::PanicIf(Cc::Gt, lo, hi, text, line));
        if n == Native::DilimBas { lo } else { self.calc(Bin::Sub, hi, lo) }
    }

    /// `bellek<T>(adres, n)`: kapasitesi 0 olan dizi. Yerelin bölgesi sahipli sayılmaz, tampon hiç bırakılmaz (öneri 009, §7.4).
    pub fn memory_let(&mut self, id: LocalId, args: &[E], ty: &Ty, sp: crate::hata::Span) {
        let Ty::Array(t, _) = ty else { unreachable!("iç hata: bellek dizi değil") };
        if !self.check_ty(ty, sp) {
            return;
        }
        let Loc::Frame(l) = self.local(id, ty) else { unreachable!("iç hata: yerelin yeri çerçevede değil") };
        self.owned.retain(|(x, _)| !matches!(x, Loc::Frame(f) if *f == l));
        let (at, n, line) = (self.operand(&args[0], &[&args[1]]), self.expr(&args[1]), self.line(sp));
        let size = self.size(t);
        let lit = |s: &mut Self, x: &str| Piece::Lit(s.str(x));
        let text = vec![lit(self, "bellek: öğe sayısı eksi olamaz: "), Piece::Int(n)];
        self.put(Op::PanicIf(Cc::Lt, n, V::K(0), text, line));
        let shown = self.nat_piece(at);
        if size > 1 {
            let low = self.bit(Bit::And, at, V::K(size - 1));
            let text = vec![lit(self, "bellek: adres "), shown, lit(self, &format!(", {size} baytın katı değil"))];
            self.put(Op::PanicIf(Cc::Ne, low, V::K(0), text, line));
        }
        // Son öğenin ardındaki adres de 64 bite sığar: n <= (2^64 - 1 - adres) / boy.
        let room = self.bit(Bit::Xor, at, V::K(-1));
        let room = self.bit(Bit::Shr, room, V::K(size.trailing_zeros() as i64));
        let text = vec![lit(self, "bellek: adres "), shown, lit(self, "; "), Piece::Int(n), lit(self, " öğe 64 bitlik adrese sığmıyor")];
        self.put(Op::PanicIf(Cc::A, n, room, text, line));
        [at, n, V::K(0)].into_iter().enumerate().for_each(|(i, v)| self.store(Loc::Frame(l + i as u32), v));
    }

    /// `[a..b]` değeri: aralıktaki tam sayılar.
    pub fn range_into(&mut self, lo: &E, hi: &E, incl: bool, e: &E, dst: Loc) {
        let (a, b) = (self.operand(lo, &[hi]), self.expr(hi));
        let (none, ok, wide, end, line) = (self.label(), self.label(), self.label(), self.label(), self.line(e.span));
        self.put(Op::Br(if incl { Cc::Gt } else { Cc::Ge }, a, b, none));
        // Öğe sayısı işaretsiz 64 bittir; 2^64 olan tek aralık (bütün tam sayılar) 0'a sarar.
        let n = self.calc(Bin::Sub, b, a);
        let n = self.calc(Bin::Add, n, V::K(incl as i64));
        let (head, tail) = (Piece::Lit(self.str("aralık çok büyük: ")), " öğe (dizi yerine 'her i a..b içinde' döngüsü kullanın)");
        let rest = Piece::Lit(self.str(tail));
        if incl {
            let (some, all) = (self.label(), Piece::Lit(self.str("18446744073709551616")));
            self.put(Op::Br(Cc::Ne, n, V::K(0), some));
            self.put(Op::Panic(vec![head, all, rest], line));
            self.put(Op::Label(some));
        }
        self.put(Op::Br(Cc::Lt, n, V::K(0), wide));
        self.put(Op::PanicIf(Cc::Gt, n, V::K(RANGE), vec![head, Piece::Int(n), rest], line));
        self.put(Op::Jmp(ok));
        self.put(Op::Label(wide));
        // İşaretli yazıma sığmayan sayı: son basamak ayrı yazılır.
        let half = self.bit(Bit::Shr, n, V::K(1));
        let q = self.tmp();
        self.put(Op::Bin(Bin::Div, q, half, V::K(5), line));
        let ten = self.calc(Bin::Mul, V::R(q), V::K(10));
        let last = self.calc(Bin::Sub, n, ten);
        self.put(Op::Panic(vec![head, Piece::Int(V::R(q)), Piece::Int(last), rest], line));
        self.put(Op::Label(ok));
        let p = self.rt(Rt::Iota, vec![a, n]);
        [p, n, n].into_iter().enumerate().for_each(|(i, v)| self.store(dst.at(i as u32), v));
        self.put(Op::Jmp(end));
        self.put(Op::Label(none));
        self.zero(&e.ty, dst);
        self.put(Op::Label(end));
    }

    // ---- yardımcı gövdeler ----

    /// `n` sözcüğü gezen döngü: gövde adresi alır.
    pub fn each_word(&mut self, p: V, n: V, body: impl FnOnce(&mut Self, V)) {
        let (at, end, top, cont) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(at, p));
        self.put(Op::Lea(end, p, n));
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        body(self, V::R(at));
        self.step(at, V::K(8));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::B, V::R(at), V::R(end), top));
    }

    /// `n` öğeyi gezen döngü: gövde öğenin yerini alır.
    fn each_cell(&mut self, t: &Ty, p: V, n: V, body: impl FnOnce(&mut Self, Loc)) {
        let (at, end, top, cont) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(at, p));
        self.at_index(end, p, n, self.size(t));
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        let l = self.cell(t, V::R(at), 0);
        body(self, l);
        self.step(at, V::K(self.size(t)));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::B, V::R(at), V::R(end), top));
    }

    /// Dar öğeler: tek baytlıkta her değer sayılır; ötekiler (ve kısa diziler) 8 baytlık tamponda sıralanır.
    pub fn sort_small_body(&mut self, k: Num, p: V, n: V) {
        let (t, many) = (Ty::Num(k), self.label());
        self.put(Op::Br(Cc::Gt, n, V::K(1), many));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(many));
        let wide = self.label();
        if k.bits() == 8 {
            self.put(Op::Br(Cc::Lt, n, V::K(256), wide));
            let counts = self.rt(Rt::Alloc, vec![V::K(8 * 256)]);
            self.each_word(counts, V::K(256), |g, at| g.store(Loc::Mem(at, 0), V::K(0)));
            // İşaretlilerde sıra −128'den başlar.
            let low = k.range().0 as i64;
            self.each_cell(&t, p, n, |g, at| {
                let x = g.load(at);
                let i = g.calc(Bin::Sub, x, V::K(low));
                let c = g.nth_item(counts, i);
                let m = g.load(c);
                let m = g.calc(Bin::Add, m, V::K(1));
                g.store(c, m);
            });
            let (q, x) = (self.tmp(), self.tmp());
            self.put(Op::Mov(q, p));
            self.put(Op::Mov(x, V::K(low)));
            self.each_word(counts, V::K(256), |g, at| {
                let m = g.load(Loc::Mem(at, 0));
                g.each_cell(&t, V::R(q), m, |g, at| g.store(at, V::R(x)));
                g.step(q, m);
                g.step(x, V::K(1));
            });
            self.rt(Rt::Free, vec![counts, V::K(8 * 256)]);
            self.put(Op::Ret(V::K(0), V::K(0)));
        }
        self.put(Op::Label(wide));
        let bytes = self.calc(Bin::Mul, n, V::K(8));
        let (buf, q) = (self.rt(Rt::Alloc, vec![bytes]), self.tmp());
        self.put(Op::Mov(q, buf));
        self.each_cell(&t, p, n, |g, at| {
            let x = g.load(at);
            g.store(Loc::Mem(V::R(q), 0), x);
            g.step(q, V::K(8));
        });
        self.rt(Rt::Sort(false), vec![buf, n]);
        self.put(Op::Mov(q, buf));
        self.each_cell(&t, p, n, |g, at| {
            let x = g.load(Loc::Mem(V::R(q), 0));
            g.store(at, x);
            g.step(q, V::K(8));
        });
        self.rt(Rt::Free, vec![buf, bytes]);
        self.put(Op::Ret(V::K(0), V::K(0)));
    }

    /// İlk eşit öğenin sırası ya da −1. `x`: tek sözcüklü değer ya da değerin adresi.
    pub fn index_of_body(&mut self, t: &Ty, p: V, n: V, x: V) {
        let V::R(r) = x else { unreachable!("iç hata: parametre yazmaç değil") };
        let want = if self.scalar(t) { Loc::Frame(r) } else { Loc::Mem(x, 0) };
        let i = self.tmp();
        self.put(Op::Mov(i, V::K(0)));
        self.each(t, n, |g, o| {
            let (at, no) = (g.cell_at(t, p, o), g.label());
            g.ne_jump(t, at, want, no);
            g.put(Op::Ret(V::R(i), V::K(0)));
            g.put(Op::Label(no));
            g.step(i, V::K(1));
        });
        self.put(Op::Ret(V::K(-1), V::K(0)));
    }

    /// Toplam ve taşma işareti: gerçek toplam s + w · 2^64, sonuç ancak w = 0 ise sığar.
    pub fn sum_body(&mut self, ty: &Ty, p: V, n: V) {
        let slow = self.label();
        // Alt ve üst 32 bit ayrı toplanır: 2^31 öğeye dek ikisi de taşmaz, öğe başına denetim ve atlama gerekmez.
        // Sınama kipinde uzun dizi yolu altıncı öğede başlar: yoksa 16 GB'lık dizi isterdi.
        let split = if super::check_mode() { 5 } else { SUM_SPLIT };
        self.put(Op::Br(Cc::Gt, n, V::K(split), slow));
        let (lo, hi) = (self.tmp(), self.tmp());
        self.put(Op::Mov(lo, V::K(0)));
        self.put(Op::Mov(hi, V::K(0)));
        let (narrow, size) = (Self::dense(ty).is_some(), self.size(ty));
        // Dar öğe bölünmez: tekler ve çiftler iki toplamda birikir, biri ötekini beklemez.
        let add = |g: &mut Self, at: Loc, k: i64| match at {
            Loc::Mem(b, o) => {
                let (l, h) = (g.load(Loc::Small(b, o, Num::U32)), g.load(Loc::Small(b, o + 4, Num::I32)));
                g.step(lo, l);
                g.step(hi, h);
            }
            _ => {
                let x = g.load(at);
                g.step(if k % 2 == 0 { lo } else { hi }, x);
            }
        };
        // Dörder dörder, sonra kalanlar.
        let (at, end, top, cont) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(at, p));
        let fours = self.bit(Bit::And, n, V::K(!3));
        self.at_index(end, p, fours, size);
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        for k in 0..4 {
            let l = self.cell(ty, V::R(at), (k * size) as i32);
            add(self, l, k);
        }
        self.step(at, V::K(4 * size));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::B, V::R(at), V::R(end), top));
        let rest = self.bit(Bit::And, n, V::K(3));
        self.each_cell(ty, V::R(end), rest, |g, l| add(g, l, 0));
        if narrow {
            self.step(lo, V::R(hi));
            self.put(Op::Ret(V::R(lo), V::K(0)));
        } else {
            // H = hi + lo / 2^32, toplam = H · 2^32 + lo mod 2^32; H'nin 32 biti aşan yanı w'dir.
            let up = self.bit(Bit::Shr, V::R(lo), V::K(32));
            self.step(hi, up);
            let low = self.bit(Bit::And, V::R(lo), V::K(0xffff_ffff));
            let high = self.bit(Bit::Shl, V::R(hi), V::K(32));
            let s = self.bit(Bit::Or, high, low);
            self.step(hi, V::K(1 << 31));
            let w = self.bit(Bit::Sar, V::R(hi), V::K(32));
            self.put(Op::Ret(s, w));
        }
        self.put(Op::Label(slow));
        self.long_sum(ty, p, n);
    }

    /// Kaç öğe olursa olsun: her toplamada taşma w'yi bir artırır ya da azaltır.
    fn long_sum(&mut self, ty: &Ty, p: V, n: V) {
        let (s, w, t) = (self.tmp(), self.tmp(), self.tmp());
        let (over, under, ok) = (self.label(), self.label(), self.label());
        self.put(Op::Mov(s, V::K(0)));
        self.put(Op::Mov(w, V::K(0)));
        self.each_cell(ty, p, n, |g, at| {
            let (x, neg) = (g.load(at), g.label());
            g.put(Op::Wrap(Bin::Add, t, V::R(s), x));
            g.put(Op::Br(Cc::Lt, x, V::K(0), neg));
            g.put(Op::Br(Cc::Lt, V::R(t), V::R(s), over));
            g.put(Op::Jmp(ok));
            g.put(Op::Label(neg));
            g.put(Op::Br(Cc::Gt, V::R(t), V::R(s), under));
            g.put(Op::Label(ok));
            g.put(Op::Mov(s, V::R(t)));
        });
        self.put(Op::Ret(V::R(s), V::R(w)));
        for (l, b) in [(over, Bin::Add), (under, Bin::Sub)] {
            self.put(Op::Label(l));
            self.put(Op::Wrap(b, w, V::R(w), V::K(1)));
            self.put(Op::Jmp(ok));
        }
    }

    /// Öğeleri ters çevirir.
    pub fn flip_body(&mut self, t: &Ty, p: V, n: V) {
        let (i, j, top, end) = (self.tmp(), self.tmp(), self.label(), self.label());
        let size = V::K(self.size(t));
        self.put(Op::Mov(i, p));
        let bytes = self.calc(Bin::Mul, n, size);
        self.put(Op::Wrap(Bin::Add, j, p, bytes));
        self.put(Op::Wrap(Bin::Sub, j, V::R(j), size));
        self.put(Op::Label(top));
        // Boş dizide j, i'nin solundadır.
        self.put(Op::Br(Cc::Ge, V::R(i), V::R(j), end));
        for k in 0..self.words(t) {
            let (a, b) = (self.cell(t, V::R(i), 0).at(k), self.cell(t, V::R(j), 0).at(k));
            let (x, y) = (self.load(a), self.load(b));
            self.store(a, y);
            self.store(b, x);
        }
        self.step(i, size);
        self.put(Op::Wrap(Bin::Sub, j, V::R(j), size));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
    }

    /// [from, end) alanını bir öğe (`size` bayt) sağa kaydırır (sondan başa: alanlar örtüşür).
    pub fn gap_body(&mut self, size: u32, from: V, end: V) {
        if size < 8 {
            return self.small_gap(size, from, end);
        }
        let w = size / 8;
        let (q, four, one, out) = (self.tmp(), self.label(), self.label(), self.label());
        self.put(Op::Mov(q, end));
        self.put(Op::Label(four));
        let left = self.calc(Bin::Sub, V::R(q), from);
        self.put(Op::Br(Cc::Lt, left, V::K(32), one));
        self.put(Op::Wrap(Bin::Sub, q, V::R(q), V::K(32)));
        let at = Loc::Mem(V::R(q), 0);
        // Dördü önce okunur: kayma dörtten kısa olabilir.
        let xs = [0, 1, 2, 3].map(|k| self.load(at.at(k)));
        for (k, x) in xs.into_iter().enumerate() {
            self.store(at.at(w + k as u32), x);
        }
        self.put(Op::Jmp(four));
        self.put(Op::Label(one));
        self.put(Op::Br(Cc::E, V::R(q), from, out));
        self.put(Op::Wrap(Bin::Sub, q, V::R(q), V::K(8)));
        let x = self.load(at);
        self.store(at.at(w), x);
        self.put(Op::Jmp(one));
        self.put(Op::Label(out));
    }

    /// `n` ardışık tam sayı (n > 0).
    pub fn iota_body(&mut self, a: V, n: V) {
        let bytes = self.calc(Bin::Mul, n, V::K(8));
        let (p, x) = (self.rt(Rt::Alloc, vec![bytes]), self.tmp());
        self.put(Op::Mov(x, a));
        self.each_word(p, n, |g, at| {
            g.store(Loc::Mem(at, 0), V::R(x));
            g.step(x, V::K(1));
        });
        self.put(Op::Ret(p, V::K(0)));
    }

    /// Ondalığın bitleri ile sırası aynı olan tam sayı arasında çevirir (`back`: geri); −0 < 0, `SayıDeğil` en sonda. `SayıDeğil`in işareti
    /// işlemciye göre değişir (0/0: x86'da eksi, arm64'te artı); sıraya karışmasın diye silinir.
    fn float_keys(&mut self, p: V, n: V, back: bool) {
        self.each_word(p, n, |g, at| {
            let (x, y, nan, ok) = (g.load(Loc::Mem(at, 0)), g.tmp(), g.label(), g.label());
            g.put(Op::Br(Cc::Ge, x, V::K(0), ok));
            if !back {
                g.put(Op::Mov(y, V::K(i64::MAX)));
                g.put(Op::Br(Cc::Gt, x, V::K(f64::NEG_INFINITY.to_bits() as i64), nan));
            }
            g.put(Op::Wrap(Bin::Sub, y, V::K(i64::MAX), x));
            g.put(Op::Label(nan));
            g.store(Loc::Mem(at, 0), V::R(y));
            g.put(Op::Label(ok));
        });
    }

    /// Sıkışık öğeler: sekizer bayt, kalanı birer bayt.
    fn small_gap(&mut self, size: u32, from: V, end: V) {
        let (q, eight, one, out) = (self.tmp(), self.label(), self.label(), self.label());
        self.put(Op::Mov(q, end));
        self.put(Op::Label(eight));
        let left = self.calc(Bin::Sub, V::R(q), from);
        self.put(Op::Br(Cc::Lt, left, V::K(8), one));
        self.put(Op::Wrap(Bin::Sub, q, V::R(q), V::K(8)));
        let x = self.load(Loc::Mem(V::R(q), 0));
        self.store(Loc::Mem(V::R(q), size as i32), x);
        self.put(Op::Jmp(eight));
        self.put(Op::Label(one));
        self.put(Op::Br(Cc::E, V::R(q), from, out));
        self.put(Op::Wrap(Bin::Sub, q, V::R(q), V::K(1)));
        let x = self.load(Loc::Small(V::R(q), 0, Num::U8));
        self.store(Loc::Small(V::R(q), size as i32, Num::U8), x);
        self.put(Op::Jmp(one));
        self.put(Op::Label(out));
        self.put(Op::Ret(V::K(0), V::K(0)));
    }

    pub fn sort_body(&mut self, float: bool, p: V, n: V) {
        let (small, many) = (self.label(), self.label());
        self.put(Op::Br(Cc::Gt, n, V::K(1), many));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(many));
        if float {
            self.float_keys(p, n, false);
            self.rt(Rt::Sort(false), vec![p, n]);
            self.float_keys(p, n, true);
            return;
        }
        self.put(Op::Br(Cc::Le, n, V::K(SHORT), small));

        // Bir geçişte: zaten sıralı mı, hangi bitler değişiyor?
        let (ors, ands, last, down) = (self.tmp(), self.tmp(), self.tmp(), self.tmp());
        let first = self.load(Loc::Mem(p, 0));
        [ors, ands, last].into_iter().for_each(|r| self.put(Op::Mov(r, first)));
        self.put(Op::Mov(down, V::K(0)));
        self.each_word(p, n, |g, at| {
            let x = g.load(Loc::Mem(at, 0));
            let d = g.set(Cc::Lt, x, V::R(last));
            g.put(Op::Bit(Bit::Or, down, V::R(down), d));
            g.put(Op::Bit(Bit::Or, ors, V::R(ors), x));
            g.put(Op::Bit(Bit::And, ands, V::R(ands), x));
            g.put(Op::Mov(last, x));
        });
        let work = self.label();
        self.put(Op::Br(Cc::Ne, V::R(down), V::K(0), work));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(work));
        let diff = self.calc(Bin::Sub, V::R(ors), V::R(ands));

        // Tampon: n sözcük, ardından 256 sayaç.
        let all = self.calc(Bin::Add, n, V::K(256));
        let bytes = self.calc(Bin::Mul, all, V::K(8));
        let buf = self.rt(Rt::Alloc, vec![bytes]);
        let count = self.nth_item(buf, n);
        let count = self.addr(count);
        let (src, dst, shift, bias) = (self.tmp(), self.tmp(), self.tmp(), self.tmp());
        self.put(Op::Mov(src, p));
        self.put(Op::Mov(dst, buf));
        self.put(Op::Mov(shift, V::K(0)));
        // İşaret biti ters çevrilince işaretli sıra işaretsiz sıraya döner.
        self.put(Op::Mov(bias, V::K(i64::MIN)));
        let digit = |g: &mut Self, x: V| {
            let x = g.calc(Bin::Add, x, V::R(bias));
            let x = g.bit(Bit::Shr, x, V::R(shift));
            let x = g.bit(Bit::And, x, V::K(255));
            g.nth_item(count, x)
        };
        let (top, next, done) = (self.label(), self.label(), self.label());
        self.put(Op::Label(top));
        let b = self.bit(Bit::Shr, diff, V::R(shift));
        let b = self.bit(Bit::And, b, V::K(255));
        self.put(Op::Br(Cc::E, b, V::K(0), next));
        self.each_word(count, V::K(256), |g, at| g.store(Loc::Mem(at, 0), V::K(0)));
        self.each_word(V::R(src), n, |g, at| {
            let x = g.load(Loc::Mem(at, 0));
            let c = digit(g, x);
            let k = g.load(c);
            let k = g.calc(Bin::Add, k, V::K(1));
            g.store(c, k);
        });
        // Sayaçlar kovaların başlangıç adresine döner.
        let start = self.tmp();
        self.put(Op::Mov(start, V::R(dst)));
        self.each_word(count, V::K(256), |g, at| {
            let k = g.load(Loc::Mem(at, 0));
            g.store(Loc::Mem(at, 0), V::R(start));
            g.put(Op::Lea(start, V::R(start), k));
        });
        self.each_word(V::R(src), n, |g, at| {
            let x = g.load(Loc::Mem(at, 0));
            let c = digit(g, x);
            let to = g.load(c);
            g.store(Loc::Mem(to, 0), x);
            let to = g.calc(Bin::Add, to, V::K(8));
            g.store(c, to);
        });
        self.swap(src, dst);
        self.put(Op::Label(next));
        self.step(shift, V::K(8));
        self.put(Op::Br(Cc::Lt, V::R(shift), V::K(64), top));
        self.put(Op::Br(Cc::E, V::R(src), p, done));
        self.put(Op::MoveMem(p, V::R(src), n));
        self.put(Op::Label(done));
        self.rt(Rt::Free, vec![buf, bytes]);
        self.put(Op::Ret(V::K(0), V::K(0)));

        self.put(Op::Label(small));
        let rest = self.calc(Bin::Sub, n, V::K(1));
        let second = self.calc(Bin::Add, p, V::K(8));
        self.each_word(second, rest, |g, at| {
            let (x, q, top, put) = (g.load(Loc::Mem(at, 0)), g.tmp(), g.label(), g.label());
            g.put(Op::Mov(q, at));
            g.put(Op::Label(top));
            let y = g.load(Loc::Mem(V::R(q), -8));
            g.put(Op::Br(Cc::Le, y, x, put));
            g.store(Loc::Mem(V::R(q), 0), y);
            g.step(q, V::K(-8));
            g.put(Op::Br(Cc::Ne, V::R(q), p, top));
            g.put(Op::Label(put));
            g.store(Loc::Mem(V::R(q), 0), x);
        });
    }

    pub fn swap(&mut self, a: u32, b: u32) {
        let t = self.tmp();
        self.put(Op::Mov(t, V::R(a)));
        self.put(Op::Mov(a, V::R(b)));
        self.put(Op::Mov(b, V::R(t)));
    }

    /// Alttan yukarı kararlı birleştirme; tutamaçlar taşınır, sayaçlara dokunulmaz.
    pub fn sort_text_body(&mut self, p: V, n: V) {
        let (many, done) = (self.label(), self.label());
        self.put(Op::Br(Cc::Gt, n, V::K(1), many));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(many));
        let bytes = self.calc(Bin::Mul, n, V::K(8));
        let buf = self.rt(Rt::Alloc, vec![bytes]);
        let (src, dst, run) = (self.tmp(), self.tmp(), self.tmp());
        self.put(Op::Mov(src, p));
        self.put(Op::Mov(dst, buf));
        self.put(Op::Mov(run, V::K(8)));
        let (level, pair) = (self.label(), self.label());
        self.put(Op::Label(level));
        // i, j: iki sıralı parçanın imleçleri; q: hedef.
        let (i, q) = (self.tmp(), self.tmp());
        self.put(Op::Mov(i, V::R(src)));
        self.put(Op::Mov(q, V::R(dst)));
        let end = self.calc(Bin::Add, V::R(src), bytes);
        self.put(Op::Label(pair));
        let least = |g: &mut Self, x: V| {
            let (d, ok) = (g.tmp(), g.label());
            g.put(Op::Mov(d, x));
            g.put(Op::Br(Cc::Le, x, end, ok));
            g.put(Op::Mov(d, end));
            g.put(Op::Label(ok));
            V::R(d)
        };
        let mid = self.calc(Bin::Add, V::R(i), V::R(run));
        let mid = least(self, mid);
        let stop = self.calc(Bin::Add, mid, V::R(run));
        let stop = least(self, stop);
        let (j, take, right, rest_i, rest_j, next) = (self.tmp(), self.label(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Mov(j, mid));
        let words = |g: &mut Self, from: V, to: V| {
            let b = g.calc(Bin::Sub, to, from);
            let k = g.bit(Bit::Shr, b, V::K(3));
            g.put(Op::MoveMem(V::R(q), from, k));
            g.step(q, b);
        };
        self.put(Op::Br(Cc::E, mid, stop, rest_i));
        // İki parça zaten sıralıysa olduğu gibi geçer.
        let (a, b) = (self.load(Loc::Mem(mid, -8)), self.load(Loc::Mem(mid, 0)));
        let c = self.rt(Rt::Compare, vec![a, b]);
        self.put(Op::Br(Cc::Le, c, V::K(0), rest_i));
        self.put(Op::Label(take));
        let (a, b) = (self.load(Loc::Mem(V::R(i), 0)), self.load(Loc::Mem(V::R(j), 0)));
        let c = self.rt(Rt::Compare, vec![a, b]);
        self.put(Op::Br(Cc::Gt, c, V::K(0), right));
        self.store(Loc::Mem(V::R(q), 0), a);
        self.step(q, V::K(8));
        self.step(i, V::K(8));
        self.put(Op::Br(Cc::Ne, V::R(i), mid, take));
        self.put(Op::Jmp(rest_j));
        self.put(Op::Label(right));
        self.store(Loc::Mem(V::R(q), 0), b);
        self.step(q, V::K(8));
        self.step(j, V::K(8));
        self.put(Op::Br(Cc::Ne, V::R(j), stop, take));
        self.put(Op::Label(rest_i));
        words(self, V::R(i), mid);
        self.put(Op::Label(rest_j));
        words(self, V::R(j), stop);
        self.put(Op::Label(next));
        self.put(Op::Mov(i, stop));
        self.put(Op::Br(Cc::Ne, V::R(i), end, pair));
        self.swap(src, dst);
        self.put(Op::Wrap(Bin::Add, run, V::R(run), V::R(run)));
        self.put(Op::Br(Cc::Lt, V::R(run), bytes, level));
        self.put(Op::Br(Cc::E, V::R(src), p, done));
        self.put(Op::MoveMem(p, V::R(src), n));
        self.put(Op::Label(done));
        self.rt(Rt::Free, vec![buf, bytes]);
    }
}
