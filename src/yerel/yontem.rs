//! Metin yöntemleri: harf sayma, arama, dilimleme, bölme, büyük/küçük harf, Türk alfabesiyle karşılaştırma, metin dolaşma.
//! Metin geçerli UTF-8'dir ve sonunda en az bir sıfır sözcük vardır (`metin.rs`, değişmez 2): sözcük sözcük okuma güvenlidir.
//! Harf çizelgeleri derleme anında `turkce.rs`ten üretilir ve yalnız kullanan programa sabit metin olarak girer.

use super::ara::{Bin, Bit, Lower, Op, Piece, V};
use super::deger::{CURSOR, Loc, Rt};
use super::x86::Cc;
use crate::kutuphane::imzalar::Native;
use crate::tip::*;
use crate::turkce;

/// Her baytın en alt biti.
const ONES: i64 = 0x0101_0101_0101_0101;
/// Sayaç sözcüğünün alt yarısı: harf sayısı + 1 (0: henüz sayılmadı).
const LOW: i64 = 0xffff_ffff;
/// Sıra anahtarı çizelgesinin boyu; üstündeki harfler tek tek sınanır.
const KEYS: u32 = 0x180;

/// Harfin sıra anahtarı: 2 · alfabe sırası + büyük mü + 1; harf değilse 0.
fn key(c: char) -> i64 {
    turkce::letter_key(c).map_or(0, |(p, u)| 2 * p as i64 + u as i64 + 1)
}

fn key_table() -> (String, Vec<(i64, i64)>) {
    let small = (0..KEYS).map(|c| key(char::from_u32(c).unwrap()) as u8 as char).collect();
    let rest = (KEYS..0x11_0000).filter_map(char::from_u32).map(|c| (c as i64, key(c))).filter(|x| x.1 != 0).collect();
    (small, rest)
}

/// Çevirme çizelgesinin satırı: [ilk, son] aralığında `adım` atlayan harfler `a + (harf − ilk)` olur; `b`, `c` ek harfler.
const ROW: i64 = 16;

/// ASCII dışındaki harflerin çevrimi. Sayılar 7 bitlik üç bayttır: çizelge geçerli bir metin olarak saklanır.
fn case_table(upper: bool) -> String {
    let mut rows: Vec<[u32; 6]> = Vec::new();
    for c in (0x80..0x11_0000).filter_map(char::from_u32) {
        let s = c.to_string();
        let to: Vec<u32> = if upper { turkce::to_upper(&s) } else { turkce::to_lower(&s) }.chars().map(|x| x as u32).collect();
        let c = c as u32;
        if to == [c] {
            continue;
        }
        if let ([t], Some(r)) = (&to[..], rows.last_mut()) {
            let gap = c - r[1];
            if gap <= 2 && r[4] == 0 && r[3] + (c - r[0]) == *t && (r[0] == r[1] || r[2] == gap) {
                (r[1], r[2]) = (c, gap);
                continue;
            }
        }
        rows.push([c, c, 1, to[0], to.get(1).copied().unwrap_or(0), to.get(2).copied().unwrap_or(0)]);
    }
    let mut out = String::new();
    for r in rows {
        for (i, x) in r.into_iter().enumerate() {
            (0..if i == 2 { 1 } else { 3 }).for_each(|k| out.push((x >> (7 * k) & 127) as u8 as char));
        }
    }
    out
}

/// Boşluk harflerinin aralıkları (Unicode White_Space).
fn spaces() -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    for c in (0..0x1_0000).filter_map(char::from_u32).filter(|c| c.is_whitespace()).map(|c| c as i64) {
        match out.last_mut() {
            Some(r) if r.1 + 1 == c => r.1 = c,
            _ => out.push((c, c)),
        }
    }
    out
}

impl Lower<'_> {
    // ---- ifadeler ----

    /// İki metin işleneni.
    pub fn two(&mut self, args: &[E]) -> (V, V) {
        (self.operand(&args[0], &[&args[1]]), self.expr(&args[1]))
    }

    pub fn compare_text(&mut self, a: &E, b: &E) -> V {
        let (x, y) = (self.operand(a, &[b]), self.expr(b));
        self.rt(Rt::Compare, vec![x, y])
    }

    /// Tek sözcüklü, sahipliksiz sonuç veren metin yöntemleri.
    pub fn text_value(&mut self, n: Native, args: &[E], e: &E) -> Option<V> {
        use Native::*;
        Some(match n {
            MetinUzunluk => {
                let s = self.expr(&args[0]);
                self.rt(Rt::Chars, vec![s])
            }
            MetinBosMu => {
                let s = self.expr(&args[0]);
                let n = self.load(Loc::Mem(s, 0));
                self.set(Cc::E, n, V::K(0))
            }
            MetinIcerir => {
                let (s, t) = self.two(args);
                let r = self.rt(Rt::Find, vec![s, t, V::K(0)]);
                self.set(Cc::Ge, r, V::K(0))
            }
            MetinIleBaslar | MetinIleBiter => {
                let back = n == MetinIleBiter;
                let (s, t) = self.two(args);
                let (n, m) = (self.load(Loc::Mem(s, 0)), self.load(Loc::Mem(t, 0)));
                let (d, end) = (self.tmp(), self.label());
                self.put(Op::Mov(d, V::K(0)));
                self.put(Op::Br(Cc::Gt, m, n, end));
                let mut p = self.calc(Bin::Add, s, V::K(8));
                if back {
                    let skip = self.calc(Bin::Sub, n, m);
                    p = self.calc(Bin::Add, p, skip);
                }
                let r = self.rt(Rt::At, vec![p, t]);
                self.put(Op::Mov(d, r));
                self.put(Op::Label(end));
                V::R(d)
            }
            MetinKarsilastir => self.compare_text(&args[0], &args[1]),
            MetinHarfKodu => {
                let s = self.expr(&args[0]);
                let (n, k, line) = (self.load(Loc::Mem(s, 0)), self.str("harfKodu: boş metnin harf kodu yok"), self.line(e.span));
                self.put(Op::PanicIf(Cc::E, n, V::K(0), vec![Piece::Lit(k)], line));
                let p = self.calc(Bin::Add, s, V::K(8));
                self.char_at(p).0
            }
            _ => return None,
        })
    }

    /// Parçanın metindeki ilk harf sırası; yoksa eksi.
    pub fn found_at(&mut self, args: &[E]) -> V {
        let (s, t) = self.two(args);
        let r = self.rt(Rt::Find, vec![s, t, V::K(0)]);
        let (d, end) = (self.tmp(), self.label());
        self.put(Op::Mov(d, r));
        self.put(Op::Br(Cc::Le, r, V::K(0), end));
        let p = self.calc(Bin::Add, s, V::K(8));
        let k = self.rt(Rt::Count, vec![p, r]);
        self.put(Op::Mov(d, k));
        self.put(Op::Label(end));
        V::R(d)
    }

    /// Yeni metin (sahipli) veren yerleşikler.
    pub fn text_native(&mut self, n: Native, args: &[E], e: &E) -> Option<V> {
        use Native::*;
        let line = self.line(e.span);
        Some(match n {
            MetinBuyuk | MetinKucuk | MetinKirp | MetinTers => {
                let s = self.expr(&args[0]);
                let k = match n {
                    MetinBuyuk => Rt::Case(true),
                    MetinKucuk => Rt::Case(false),
                    MetinKirp => Rt::Trim,
                    _ => Rt::Reverse,
                };
                self.rt(k, vec![s])
            }
            MetinDegistir => {
                let s = self.operand(&args[0], &[&args[1], &args[2]]);
                let (a, b) = (self.operand(&args[1], &[&args[2]]), self.expr(&args[2]));
                let (n, k) = (self.load(Loc::Mem(a, 0)), self.str("değiştir: aranan metin boş olamaz"));
                self.put(Op::PanicIf(Cc::E, n, V::K(0), vec![Piece::Lit(k)], line));
                self.rt(Rt::Replace, vec![s, a, b])
            }
            MetinTekrarla => {
                let (s, k) = self.two(args);
                let (a, b) = (self.str("tekrarla: tekrar sayısı negatif olamaz ("), self.str(")"));
                self.put(Op::PanicIf(Cc::Lt, k, V::K(0), vec![Piece::Lit(a), Piece::Int(k), Piece::Lit(b)], line));
                let (n, ok) = (self.load(Loc::Mem(s, 0)), self.label());
                self.put(Op::Br(Cc::E, n, V::K(0), ok));
                let most = self.tmp();
                self.put(Op::Bin(Bin::Div, most, V::K(1 << 30), n, line));
                let (a, b, c) = (self.str("tekrarla: sonuç çok büyük ("), self.str(" bayt × "), self.str("; sınır 1 GB)"));
                let text = vec![Piece::Lit(a), Piece::Int(n), Piece::Lit(b), Piece::Int(k), Piece::Lit(c)];
                self.put(Op::PanicIf(Cc::Gt, k, V::R(most), text, line));
                self.put(Op::Label(ok));
                self.rt(Rt::Repeat, vec![s, k])
            }
            MetinParca => {
                let s = self.operand(&args[0], &[&args[1], &args[2]]);
                let (a, b) = (self.operand(&args[1], &[&args[2]]), self.expr(&args[2]));
                let n = self.rt(Rt::Chars, vec![s]);
                let (lo, hi) = (self.from_end(a, n), self.from_end(b, n));
                let (bad, ok) = (self.label(), self.label());
                self.put(Op::Br(Cc::Lt, lo, V::K(0), bad));
                self.put(Op::Br(Cc::Gt, hi, n, bad));
                self.put(Op::Br(Cc::Le, lo, hi, ok));
                self.put(Op::Label(bad));
                let lits = ["parça(", ", ", "): geçersiz aralık, metnin uzunluğu "].map(|x| Piece::Lit(self.str(x)));
                self.put(Op::Panic(vec![lits[0], Piece::Int(a), lits[1], Piece::Int(b), lits[2], Piece::Int(n)], line));
                self.put(Op::Label(ok));
                self.rt(Rt::Slice, vec![s, lo, hi, n])
            }
            HarfKodundan => {
                let k = self.expr(&args[0]);
                let (bad, ok) = (self.label(), self.label());
                self.put(Op::Br(Cc::Ae, k, V::K(0x11_0000), bad));
                self.put(Op::Br(Cc::Lt, k, V::K(0xd800), ok));
                self.put(Op::Br(Cc::Gt, k, V::K(0xdfff), ok));
                self.put(Op::Label(bad));
                let (a, b) = (self.str("harfKodundan: "), self.str(" geçerli bir Unicode harf kodu değil"));
                self.put(Op::Panic(vec![Piece::Lit(a), Piece::Int(k), Piece::Lit(b)], line));
                self.put(Op::Label(ok));
                self.rt(Rt::FromCode, vec![k])
            }
            DiziBirlestir => {
                if !self.check_ty(&args[0].ty, args[0].span) {
                    return Some(V::K(0));
                }
                let Ty::Array(x, _) = &args[0].ty else { unreachable!("iç hata: dizi değil") };
                let l = self.read_operand(&args[0], &[&args[1]]);
                let sep = self.expr(&args[1]);
                let (p, n) = (self.load(l), self.load(l.at(1)));
                self.rt(Rt::Join((**x).clone()), vec![p, n, sep])
            }
            _ => return self.net_text(n, args),
        })
    }

    /// Metinden dizi veren yerleşikler: tampon ve öğe sayısı.
    pub fn text_array(&mut self, n: Native, args: &[E]) -> Option<(V, V)> {
        let (k, vs) = match n {
            Native::MetinBol => {
                let (s, t) = self.two(args);
                (Rt::Split, vec![s, t])
            }
            Native::MetinHarfler => (Rt::Letters, vec![self.expr(&args[0])]),
            Native::MetinSatirlar => (Rt::Lines, vec![self.expr(&args[0])]),
            Native::MetinBaytlar => (Rt::TextBytes, vec![self.expr(&args[0])]),
            _ => return None,
        };
        Some(self.rt2(k, vs))
    }

    /// Metnin i. harfi.
    pub fn text_index(&mut self, s: &E, i: &E, e: &E) -> V {
        let (s, i) = (self.operand(s, &[i]), self.expr(i));
        let n = self.rt(Rt::Chars, vec![s]);
        let k = self.from_end(i, n);
        let (a, b) = (self.str("metin sınırı aşıldı: indeks "), self.str(", metnin uzunluğu "));
        let line = self.line(e.span);
        self.put(Op::PanicIf(Cc::Ae, k, n, vec![Piece::Lit(a), Piece::Int(i), Piece::Lit(b), Piece::Int(n)], line));
        let to = self.calc(Bin::Add, k, V::K(1));
        self.rt(Rt::Slice, vec![s, k, to, n])
    }

    /// Eksi sıra sondan sayılır.
    pub fn from_end(&mut self, i: V, n: V) -> V {
        let (d, ok) = (self.tmp(), self.label());
        self.put(Op::Mov(d, i));
        self.put(Op::Br(Cc::Ge, i, V::K(0), ok));
        self.step(d, n);
        self.put(Op::Label(ok));
        V::R(d)
    }

    pub fn for_text(&mut self, var: LocalId, index: Option<LocalId>, s: &E, body: &[S]) {
        // Gövde kaynağı değiştirebilir: döngü kendi tuttuğu metinde gezer.
        let held = self.temp(&Ty::Str);
        self.into(s, held);
        let h = self.load(held);
        let (p, end) = self.span(h);
        if let Some(i) = index {
            self.put(Op::Mov(i, V::K(-1)));
        }
        let item = self.local(var, &Ty::Str);
        let (top, cont, out) = (self.label(), self.label(), self.label());
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        self.drop(&Ty::Str, item);
        let w = self.width(V::R(p));
        let c = self.rt(Rt::Sub, vec![V::R(p), w]);
        self.store(item, c);
        self.step(p, w);
        if let Some(i) = index {
            self.step(i, V::K(1));
        }
        self.looped(body, cont, out);
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Ne, V::R(p), end, top));
        self.put(Op::Label(out));
    }

    // ---- küçük parçalar ----

    pub fn rt2(&mut self, k: Rt, args: Vec<V>) -> (V, V) {
        let (f, d, d2) = (self.helper(k), self.tmp(), self.tmp());
        self.put(Op::Rt { f, args, d, d2: Some(d2) });
        (V::R(d), V::R(d2))
    }

    /// Harf imlecinin yeri: metin (0: yok), harf sırası, adres. Yerinde uzayan metnin başı değişmediği için geçerli kalır.
    pub fn cursor(&mut self) -> Loc {
        let h = self.tmp();
        self.put(Op::HeapAddr(h));
        Loc::Mem(V::R(h), 0).at(CURSOR)
    }

    pub fn byte(&mut self, p: V) -> V {
        let d = self.tmp();
        self.put(Op::LoadB(d, p, 0));
        V::R(d)
    }

    /// Metnin baytları: ilerleyen imleç ve son.
    pub fn span(&mut self, s: V) -> (u32, V) {
        let (p, n) = (self.tmp(), self.load(Loc::Mem(s, 0)));
        self.put(Op::Wrap(Bin::Add, p, s, V::K(8)));
        (p, self.calc(Bin::Add, V::R(p), n))
    }

    /// p'deki harfin bayt sayısı (ilk bayttan).
    fn width(&mut self, p: V) -> V {
        let (b, d, end) = (self.byte(p), self.tmp(), self.label());
        self.put(Op::Mov(d, V::K(1)));
        self.put(Op::Br(Cc::Lt, b, V::K(0x80), end));
        for (k, from) in [(2, 0xe0), (3, 0xf0)] {
            self.put(Op::Mov(d, V::K(k)));
            self.put(Op::Br(Cc::Lt, b, V::K(from), end));
        }
        self.put(Op::Mov(d, V::K(4)));
        self.put(Op::Label(end));
        V::R(d)
    }

    /// p'deki harfin kodu ve bayt sayısı.
    fn char_at(&mut self, p: V) -> (V, V) {
        self.rt2(Rt::Char, vec![p])
    }

    /// Sözcükteki devam baytlarının (10xxxxxx) sayısı.
    fn tails(&mut self, w: V) -> V {
        let a = self.bit(Bit::Shr, w, V::K(7));
        let a = self.bit(Bit::And, a, V::K(ONES));
        let b = self.bit(Bit::Shr, w, V::K(6));
        let b = self.bit(Bit::And, b, a);
        let s = self.calc(Bin::Sub, a, b);
        let s = self.calc(Bin::Mul, s, V::K(ONES));
        self.bit(Bit::Shr, s, V::K(56))
    }

    /// İlk n baytı (n < 8) tutan maske.
    fn mask(&mut self, n: V) -> V {
        let k = self.calc(Bin::Mul, n, V::K(8));
        let m = self.bit(Bit::Shl, V::K(1), k);
        self.calc(Bin::Sub, m, V::K(1))
    }

    /// Öğe sayısı kadar yeri olan metin dizisi; imleç ilk öğede.
    pub fn text_items(&mut self, n: V) -> (V, u32) {
        let bytes = self.calc(Bin::Mul, n, V::K(8));
        let (a, at) = (self.rt(Rt::Alloc, vec![bytes]), self.tmp());
        self.put(Op::Mov(at, a));
        (a, at)
    }

    pub fn push_item(&mut self, at: u32, p: V, n: V) {
        let t = self.rt(Rt::Sub, vec![p, n]);
        self.put(Op::Store(V::R(at), 0, t));
        self.step(at, V::K(8));
    }

    /// `n` baytı imlece kopyalar ve ilerletir.
    fn push_bytes(&mut self, q: u32, p: V, n: V) {
        self.copy_bytes(V::R(q), p, n);
        self.step(q, n);
    }

    // ---- yardımcı gövdeler ----

    /// p'den başlayan n bayttaki harf sayısı.
    pub fn count_body(&mut self, p: V, n: V) {
        let (q, t, top, cont, end) = (self.tmp(), self.tmp(), self.label(), self.label(), self.label());
        self.put(Op::Mov(q, p));
        self.put(Op::Mov(t, V::K(0)));
        let whole = self.bit(Bit::And, n, V::K(-8));
        let stop = self.calc(Bin::Add, p, whole);
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        let w = self.load(Loc::Mem(V::R(q), 0));
        let k = self.tails(w);
        self.step(t, k);
        self.step(q, V::K(8));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Ne, V::R(q), stop, top));
        let r = self.bit(Bit::And, n, V::K(7));
        self.put(Op::Br(Cc::E, r, V::K(0), end));
        let (w, m) = (self.load(Loc::Mem(V::R(q), 0)), self.mask(r));
        let w = self.bit(Bit::And, w, m);
        let k = self.tails(w);
        self.step(t, k);
        self.put(Op::Label(end));
        let r = self.calc(Bin::Sub, n, V::R(t));
        self.put(Op::Ret(r, V::K(0)));
    }

    /// Metnin harf sayısı; ilk soruluşta sayaç sözcüğüne yazılır.
    pub fn chars_body(&mut self, s: V) {
        let (c, count, end) = (self.load(Loc::Mem(s, -8)), self.label(), self.label());
        let low = self.bit(Bit::And, c, V::K(LOW));
        self.put(Op::Br(Cc::E, low, V::K(0), count));
        let r = self.calc(Bin::Sub, low, V::K(1));
        self.put(Op::Ret(r, V::K(0)));
        self.put(Op::Label(count));
        let (p, n) = (self.calc(Bin::Add, s, V::K(8)), self.load(Loc::Mem(s, 0)));
        let k = self.rt(Rt::Count, vec![p, n]);
        self.put(Op::Br(Cc::Ge, k, V::K(LOW), end));
        let c = self.calc(Bin::Add, c, k);
        let c = self.calc(Bin::Add, c, V::K(1));
        self.store(Loc::Mem(s, -8), c);
        self.put(Op::Label(end));
        self.put(Op::Ret(k, V::K(0)));
    }

    /// p'den n harf ötesi (n ≤ kalan harf). Sondaki sıfır bayt da harf başı sayılır: n = kalan ise son döner.
    pub fn skip_body(&mut self, p: V, n: V) {
        let (q, left, top, slow) = (self.tmp(), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(q, p));
        self.put(Op::Mov(left, n));
        self.put(Op::Label(top));
        let w = self.load(Loc::Mem(V::R(q), 0));
        let k = self.tails(w);
        let k = self.calc(Bin::Sub, V::K(8), k);
        self.put(Op::Br(Cc::Lt, V::R(left), k, slow));
        self.put(Op::Wrap(Bin::Sub, left, V::R(left), k));
        self.step(q, V::K(8));
        self.put(Op::Jmp(top));
        self.put(Op::Label(slow));
        let (next, more) = (self.label(), self.label());
        let b = self.byte(V::R(q));
        let b = self.bit(Bit::And, b, V::K(0xc0));
        self.put(Op::Br(Cc::E, b, V::K(0x80), next));
        self.put(Op::Br(Cc::Ne, V::R(left), V::K(0), more));
        self.put(Op::Ret(V::R(q), V::K(0)));
        self.put(Op::Label(more));
        self.step(left, V::K(-1));
        self.put(Op::Label(next));
        self.step(q, V::K(1));
        self.put(Op::Jmp(slow));
    }

    /// Ham baytlardan metin. Boş metin ve tek baytlık harf bellek almaz.
    pub fn sub_body(&mut self, p: V, n: V) {
        let (some, more) = (self.label(), self.label());
        self.put(Op::Br(Cc::Ne, n, V::K(0), some));
        let (d, k) = (self.tmp(), self.str(""));
        self.put(Op::Str(d, k));
        self.put(Op::Ret(V::R(d), V::K(0)));
        self.put(Op::Label(some));
        self.put(Op::Br(Cc::Ne, n, V::K(1), more));
        let (b, t) = (self.byte(p), self.tmp());
        self.put(Op::Chars(t));
        let o = self.calc(Bin::Mul, b, V::K(CHAR_BYTES));
        let r = self.calc(Bin::Add, V::R(t), o);
        self.put(Op::Ret(r, V::K(0)));
        self.put(Op::Label(more));
        let t = self.rt(Rt::NewText, vec![n]);
        let to = self.calc(Bin::Add, t, V::K(8));
        self.copy_bytes(to, p, n);
        let end = self.off(to, n);
        self.store(end, V::K(0));
        self.put(Op::Ret(t, V::K(0)));
    }

    /// Metnin a..b harfleri; n harf sayısıdır (boya eşitse her harf bir bayt).
    pub fn slice_body(&mut self, s: V, a: V, b: V, n: V) {
        let (len, p, wide) = (self.load(Loc::Mem(s, 0)), self.calc(Bin::Add, s, V::K(8)), self.label());
        let count = self.calc(Bin::Sub, b, a);
        self.put(Op::Br(Cc::Ne, n, len, wide));
        let q = self.calc(Bin::Add, p, a);
        let r = self.rt(Rt::Sub, vec![q, count]);
        self.put(Op::Ret(r, V::K(0)));
        self.put(Op::Label(wide));
        // Aynı metinde ileri gidiş son okunan harften sürer: harf harf gezmek doğrusaldır.
        let (cursor, from, left, go) = (self.cursor(), self.tmp(), self.tmp(), self.label());
        self.put(Op::Mov(from, p));
        self.put(Op::Mov(left, a));
        let (of, i) = (self.load(cursor), self.load(cursor.at(1)));
        self.put(Op::Br(Cc::Ne, of, s, go));
        self.put(Op::Br(Cc::Lt, a, i, go));
        let at = self.load(cursor.at(2));
        self.put(Op::Mov(from, at));
        self.put(Op::Wrap(Bin::Sub, left, a, i));
        self.put(Op::Label(go));
        let q = self.rt(Rt::Skip, vec![V::R(from), V::R(left)]);
        [s, a, q].into_iter().enumerate().for_each(|(k, v)| self.store(cursor.at(k as u32), v));
        let end = self.rt(Rt::Skip, vec![q, count]);
        let k = self.calc(Bin::Sub, end, q);
        let r = self.rt(Rt::Sub, vec![q, k]);
        self.put(Op::Ret(r, V::K(0)));
    }

    /// t metni p'de duruyor mu? (Orada en az t kadar bayt olmalı.)
    pub fn at_body(&mut self, p: V, t: V) {
        let (n, q, long, no) = (self.load(Loc::Mem(t, 0)), self.calc(Bin::Add, t, V::K(8)), self.label(), self.label());
        self.put(Op::Br(Cc::Ge, n, V::K(8), long));
        let (w, m) = (self.load(Loc::Mem(p, 0)), self.mask(n));
        let (w, x) = (self.bit(Bit::And, w, m), self.load(Loc::Mem(q, 0)));
        let r = self.set(Cc::E, w, x);
        self.put(Op::Ret(r, V::K(0)));
        self.put(Op::Label(long));
        // Son sözcük öncekiyle örtüşebilir.
        let (last, o, top, tail) = (self.calc(Bin::Sub, n, V::K(8)), self.tmp(), self.label(), self.label());
        self.put(Op::Mov(o, V::K(0)));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Ge, V::R(o), last, tail));
        for end in [false, true] {
            let at = if end { last } else { V::R(o) };
            let (a, b) = (self.off(p, at), self.off(q, at));
            let (x, y) = (self.load(a), self.load(b));
            self.put(Op::Br(Cc::Ne, x, y, no));
            if !end {
                self.step(o, V::K(8));
                self.put(Op::Jmp(top));
                self.put(Op::Label(tail));
            }
        }
        self.put(Op::Ret(V::K(1), V::K(0)));
        self.put(Op::Label(no));
    }

    /// t'nin s içinde `from` baytından sonraki ilk yeri (bayt) ya da −1.
    pub fn find_body(&mut self, s: V, t: V, from: V) {
        let (n, m) = (self.load(Loc::Mem(s, 0)), self.load(Loc::Mem(t, 0)));
        let (some, top, next, none, hit) = (self.label(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Br(Cc::Ne, m, V::K(0), some));
        self.put(Op::Ret(from, V::K(0)));
        self.put(Op::Label(some));
        let (mask, long) = (self.tmp(), self.label());
        self.put(Op::Mov(mask, V::K(-1)));
        self.put(Op::Br(Cc::Ge, m, V::K(8), long));
        let k = self.mask(m);
        self.put(Op::Mov(mask, k));
        self.put(Op::Label(long));
        let (first, base) = (self.load(Loc::Mem(t, 8)), self.calc(Bin::Add, s, V::K(8)));
        let room = self.calc(Bin::Sub, n, m);
        let (p, last) = (self.tmp(), self.calc(Bin::Add, base, room));
        self.put(Op::Wrap(Bin::Add, p, base, from));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::Gt, V::R(p), last, none));
        let w = self.load(Loc::Mem(V::R(p), 0));
        let w = self.bit(Bit::And, w, V::R(mask));
        self.put(Op::Br(Cc::Ne, w, first, next));
        self.put(Op::Br(Cc::Le, m, V::K(8), hit));
        let r = self.rt(Rt::At, vec![V::R(p), t]);
        self.put(Op::Br(Cc::Ne, r, V::K(0), hit));
        self.put(Op::Label(next));
        self.step(p, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(hit));
        let r = self.calc(Bin::Sub, V::R(p), base);
        self.put(Op::Ret(r, V::K(0)));
        self.put(Op::Label(none));
        self.put(Op::Ret(V::K(-1), V::K(0)));
    }

    fn if_space(&mut self, c: V, yes: u32) {
        for (lo, hi) in spaces() {
            let next = self.label();
            self.put(Op::Br(Cc::Lt, c, V::K(lo), next));
            self.put(Op::Br(Cc::Le, c, V::K(hi), yes));
            self.put(Op::Label(next));
        }
    }

    pub fn trim_body(&mut self, s: V) {
        let (p, stop) = self.span(s);
        let (end, w) = (self.tmp(), self.tmp());
        let (left, go, right, back, tail, done) = (self.label(), self.label(), self.label(), self.label(), self.label(), self.label());
        self.put(Op::Mov(end, stop));
        self.put(Op::Mov(w, V::K(0)));
        self.put(Op::Label(go));
        self.step(p, V::R(w));
        self.put(Op::Br(Cc::E, V::R(p), V::R(end), done));
        let (c, k) = self.char_at(V::R(p));
        self.put(Op::Mov(w, k));
        self.if_space(c, go);
        // Baştaki ilk boşluk olmayan harf sondan gelişi de durdurur.
        let q = self.tmp();
        self.put(Op::Jmp(left));
        self.put(Op::Label(right));
        self.put(Op::Mov(end, V::R(q)));
        self.put(Op::Label(left));
        self.put(Op::Mov(q, V::R(end)));
        self.put(Op::Label(back));
        self.step(q, V::K(-1));
        let b = self.byte(V::R(q));
        let b = self.bit(Bit::And, b, V::K(0xc0));
        self.put(Op::Br(Cc::E, b, V::K(0x80), back));
        let c = self.char_at(V::R(q)).0;
        self.if_space(c, right);
        self.put(Op::Label(done));
        let (n, old) = (self.calc(Bin::Sub, V::R(end), V::R(p)), self.load(Loc::Mem(s, 0)));
        self.put(Op::Br(Cc::E, n, old, tail));
        let r = self.rt(Rt::Sub, vec![V::R(p), n]);
        self.put(Op::Ret(r, V::K(0)));
        self.put(Op::Label(tail));
        self.retain(s);
        self.put(Op::Ret(s, V::K(0)));
    }

    pub fn reverse_body(&mut self, s: V) {
        let n = self.load(Loc::Mem(s, 0));
        let t = self.rt(Rt::NewText, vec![n]);
        let (p, end) = self.span(s);
        let (q, top, cont) = (self.tmp(), self.label(), self.label());
        self.put(Op::Wrap(Bin::Add, q, t, V::K(8)));
        self.step(q, n);
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        let (w, next) = (self.width(V::R(p)), self.label());
        self.put(Op::Wrap(Bin::Sub, q, V::R(q), w));
        for i in 0..4 {
            let b = self.tmp();
            self.put(Op::LoadB(b, V::R(p), i));
            self.put(Op::StoreB(V::R(q), i, V::R(b)));
            if i < 3 {
                self.put(Op::Br(Cc::E, w, V::K(i as i64 + 1), next));
            }
        }
        self.put(Op::Label(next));
        self.step(p, w);
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Ne, V::R(p), end, top));
        self.put(Op::Ret(t, V::K(0)));
    }

    pub fn repeat_body(&mut self, s: V, k: V) {
        let (n, left, ok) = (self.load(Loc::Mem(s, 0)), self.tmp(), self.label());
        self.put(Op::Mov(left, k));
        self.put(Op::Br(Cc::Ne, n, V::K(0), ok));
        self.put(Op::Mov(left, V::K(0)));
        self.put(Op::Label(ok));
        let total = self.calc(Bin::Mul, n, V::R(left));
        let t = self.rt(Rt::NewText, vec![total]);
        let (q, from, top, cont) = (self.tmp(), self.calc(Bin::Add, s, V::K(8)), self.label(), self.label());
        self.put(Op::Wrap(Bin::Add, q, t, V::K(8)));
        self.put(Op::Jmp(cont));
        self.put(Op::Label(top));
        self.push_bytes(q, from, n);
        self.step(left, V::K(-1));
        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Ne, V::R(left), V::K(0), top));
        self.put(Op::Store(V::R(q), 0, V::K(0)));
        self.put(Op::Ret(t, V::K(0)));
    }

    /// t'nin s içindeki örtüşmeyen yerleri: gövde bulunan yerin baytını alır; sonda `from` son yerin bitişidir.
    fn each_match(&mut self, s: V, t: V, from: u32, body: impl FnOnce(&mut Self, V)) {
        let (top, end) = (self.label(), self.label());
        self.put(Op::Mov(from, V::K(0)));
        self.put(Op::Label(top));
        let at = self.rt(Rt::Find, vec![s, t, V::R(from)]);
        self.put(Op::Br(Cc::Lt, at, V::K(0), end));
        body(self, at);
        let m = self.load(Loc::Mem(t, 0));
        self.put(Op::Wrap(Bin::Add, from, at, m));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
    }

    pub fn replace_body(&mut self, s: V, a: V, b: V) {
        let (hits, from, some) = (self.tmp(), self.tmp(), self.label());
        self.put(Op::Mov(hits, V::K(0)));
        self.each_match(s, a, from, |g, _| g.step(hits, V::K(1)));
        self.put(Op::Br(Cc::Ne, V::R(hits), V::K(0), some));
        self.retain(s);
        self.put(Op::Ret(s, V::K(0)));
        self.put(Op::Label(some));
        let (n, la, lb) = (self.load(Loc::Mem(s, 0)), self.load(Loc::Mem(a, 0)), self.load(Loc::Mem(b, 0)));
        let d = self.calc(Bin::Sub, lb, la);
        let d = self.calc(Bin::Mul, d, V::R(hits));
        let total = self.calc(Bin::Add, n, d);
        let (t, q) = (self.rt(Rt::NewText, vec![total]), self.tmp());
        let (base, with) = (self.calc(Bin::Add, s, V::K(8)), self.calc(Bin::Add, b, V::K(8)));
        self.put(Op::Wrap(Bin::Add, q, t, V::K(8)));
        self.each_match(s, a, from, |g, at| {
            g.push_range(q, base, V::R(from), at);
            g.push_bytes(q, with, lb);
        });
        self.push_range(q, base, V::R(from), n);
        self.put(Op::Store(V::R(q), 0, V::K(0)));
        self.put(Op::Ret(t, V::K(0)));
    }

    fn push_range(&mut self, q: u32, base: V, from: V, to: V) {
        let (p, k) = (self.calc(Bin::Add, base, from), self.calc(Bin::Sub, to, from));
        self.push_bytes(q, p, k);
    }

    pub fn split_body(&mut self, s: V, t: V) {
        let (m, some) = (self.load(Loc::Mem(t, 0)), self.label());
        self.put(Op::Br(Cc::Ne, m, V::K(0), some));
        let (a, n) = self.rt2(Rt::Letters, vec![s]);
        self.put(Op::Ret(a, n));
        self.put(Op::Label(some));
        let (hits, from) = (self.tmp(), self.tmp());
        self.put(Op::Mov(hits, V::K(1)));
        self.each_match(s, t, from, |g, _| g.step(hits, V::K(1)));
        let (a, at) = self.text_items(V::R(hits));
        let (base, n) = (self.calc(Bin::Add, s, V::K(8)), self.load(Loc::Mem(s, 0)));
        self.each_match(s, t, from, |g, x| {
            let (p, k) = (g.calc(Bin::Add, base, V::R(from)), g.calc(Bin::Sub, x, V::R(from)));
            g.push_item(at, p, k);
        });
        let (p, k) = (self.calc(Bin::Add, base, V::R(from)), self.calc(Bin::Sub, n, V::R(from)));
        self.push_item(at, p, k);
        self.put(Op::Ret(a, V::R(hits)));
    }

    pub fn letters_body(&mut self, s: V) {
        let (n, some, top) = (self.rt(Rt::Chars, vec![s]), self.label(), self.label());
        self.put(Op::Br(Cc::Ne, n, V::K(0), some));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(some));
        let (a, at) = self.text_items(n);
        let (p, end) = self.span(s);
        self.put(Op::Label(top));
        let w = self.width(V::R(p));
        self.push_item(at, V::R(p), w);
        self.step(p, w);
        self.put(Op::Br(Cc::Ne, V::R(p), end, top));
        self.put(Op::Ret(a, n));
    }

    /// Satırlar: "\n" ve "\r\n" ayırır; sondaki satır sonu boş satır doğurmaz.
    pub fn lines_body(&mut self, s: V) {
        let (n, len, some) = (self.tmp(), self.load(Loc::Mem(s, 0)), self.label());
        self.put(Op::Br(Cc::Ne, len, V::K(0), some));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(some));
        self.put(Op::Mov(n, V::K(0)));
        self.each_byte(s, |g, b| {
            let y = g.set(Cc::E, b, V::K(b'\n' as i64));
            g.step(n, y);
        });
        let (p, end) = self.span(s);
        let last = self.calc(Bin::Sub, end, V::K(1));
        let b = self.byte(last);
        let open = self.set(Cc::Ne, b, V::K(b'\n' as i64));
        self.step(n, open);
        let (a, at) = self.text_items(V::R(n));
        let (start, top, scan, found, cut) = (self.tmp(), self.label(), self.label(), self.label(), self.label());
        let stop = self.tmp();
        self.put(Op::Label(top));
        self.put(Op::Mov(start, V::R(p)));
        self.put(Op::Label(scan));
        self.put(Op::Mov(stop, V::R(p)));
        self.put(Op::Br(Cc::E, V::R(p), end, cut));
        let b = self.byte(V::R(p));
        self.put(Op::Br(Cc::E, b, V::K(b'\n' as i64), found));
        self.step(p, V::K(1));
        self.put(Op::Jmp(scan));
        self.put(Op::Label(found));
        self.put(Op::Br(Cc::E, V::R(p), V::R(start), cut));
        let prev = self.calc(Bin::Sub, V::R(p), V::K(1));
        let b = self.byte(prev);
        self.put(Op::Br(Cc::Ne, b, V::K(b'\r' as i64), cut));
        self.put(Op::Mov(stop, prev));
        self.put(Op::Label(cut));
        let k = self.calc(Bin::Sub, V::R(stop), V::R(start));
        self.push_item(at, V::R(start), k);
        self.step(p, V::K(1));
        self.put(Op::Br(Cc::B, V::R(p), end, top));
        self.put(Op::Ret(a, V::R(n)));
    }

    /// Dizinin öğeleri, aralarında `sep`.
    pub fn join_body(&mut self, t: &Ty, p: V, n: V, sep: V) {
        let (cur, some) = (self.tmp(), self.label());
        self.put(Op::Br(Cc::Ne, n, V::K(0), some));
        let k = self.str("");
        self.put(Op::Str(cur, k));
        self.put(Op::Ret(V::R(cur), V::K(0)));
        self.put(Op::Label(some));
        self.put(Op::Mov(cur, V::K(0)));
        self.each(t, n, |g, o| {
            let first = g.label();
            g.put(Op::Br(Cc::E, o, V::K(0), first));
            g.add(cur, &[Piece::Str(sep)]);
            g.put(Op::Label(first));
            let x = g.cell_at(t, p, o);
            if *t == Ty::Str {
                let v = g.load(x);
                return g.add(cur, &[Piece::Str(v)]);
            }
            let x = g.addr(x);
            let r = g.rt(Rt::Show(t.clone()), vec![V::R(cur), x, V::K(0)]);
            g.put(Op::Mov(cur, r));
        });
        self.put(Op::Ret(V::R(cur), V::K(0)));
    }

    /// Harf kodu ve bayt sayısı.
    pub fn char_body(&mut self, p: V) {
        let (b, n) = (self.byte(p), self.width(p));
        let c = self.tmp();
        self.put(Op::Mov(c, b));
        // Öncü ve devam bitleri toplamdan çıkarılır.
        for (k, off) in [(1, 0), (2, 0x3080), (3, 0xe_2080), (4, 0x3c8_2080)] {
            let next = self.label();
            if k > 1 {
                let x = self.tmp();
                self.put(Op::LoadB(x, p, k - 1));
                self.put(Op::Wrap(Bin::Mul, c, V::R(c), V::K(64)));
                self.step(c, V::R(x));
            }
            self.put(Op::Br(Cc::Ne, n, V::K(k as i64), next));
            let r = self.calc(Bin::Sub, V::R(c), V::K(off));
            self.put(Op::Ret(r, n));
            self.put(Op::Label(next));
        }
    }

    /// Harfi q'ya yazar; sonuç yeni imleçtir.
    pub fn put_char_body(&mut self, q: V, c: V) {
        for (k, below, lead) in [(1, 0x80, 0), (2, 0x800, 0xc0), (3, 0x1_0000, 0xe0), (4, 0x11_0000, 0xf0)] {
            let next = self.label();
            self.put(Op::Br(Cc::Ge, c, V::K(below), next));
            for i in 0..k {
                let x = self.bit(Bit::Shr, c, V::K(6 * (k - 1 - i)));
                let x = if i == 0 { x } else { self.bit(Bit::And, x, V::K(63)) };
                let x = self.calc(Bin::Add, x, V::K(if i == 0 { lead } else { 0x80 }));
                self.put(Op::StoreB(q, i as i32, x));
            }
            let r = self.calc(Bin::Add, q, V::K(k));
            self.put(Op::Ret(r, V::K(0)));
            self.put(Op::Label(next));
        }
    }

    pub fn from_code_body(&mut self, c: V) {
        let l = self.scratch(1);
        let b = self.addr(l);
        self.store(l, V::K(0));
        let end = self.rt(Rt::PutChar, vec![b, c]);
        let n = self.calc(Bin::Sub, end, b);
        let r = self.rt(Rt::Sub, vec![b, n]);
        self.put(Op::Ret(r, V::K(0)));
    }

    /// Çizelgeden 21 bitlik sayı.
    fn num21(&mut self, p: V, o: i32) -> V {
        let r = self.tmp();
        self.put(Op::LoadB(r, p, o + 2));
        for i in [1, 0] {
            let x = self.tmp();
            self.put(Op::LoadB(x, p, o + i));
            self.put(Op::Wrap(Bin::Mul, r, V::R(r), V::K(128)));
            self.step(r, V::R(x));
        }
        V::R(r)
    }

    /// Türkçe büyük/küçük harf (`turkce::to_upper`, `to_lower`).
    pub fn case_body(&mut self, upper: bool, s: V) {
        let table = case_table(upper);
        let (rows, tab, k) = (table.len() as i64 / ROW, self.tmp(), self.str(&table));
        self.put(Op::Str(tab, k));
        let tab = self.calc(Bin::Add, V::R(tab), V::K(8));
        // Tek harf en çok üç kat uzar (`ΐ`: 2 → 6 bayt); taslak sonra tam boyuna kopyalanır.
        let n = self.load(Loc::Mem(s, 0));
        let room = self.calc(Bin::Mul, n, V::K(3));
        let room = self.calc(Bin::Add, room, V::K(8));
        let (out, q) = (self.rt(Rt::Alloc, vec![room]), self.tmp());
        self.put(Op::Mov(q, out));
        let (p, end) = self.span(s);
        let (top, cont, wide) = (self.label(), self.label(), self.label());
        self.put(Op::Jmp(cont));

        self.put(Op::Label(top));
        let (c, plain) = (self.byte(V::R(p)), self.label());
        self.put(Op::Br(Cc::Ge, c, V::K(0x80), wide));
        self.step(p, V::K(1));
        let (odd, odd_to, lo, hi, by) = if upper { ('i', "İ", 'a', 'z', -32) } else { ('I', "ı", 'A', 'Z', 32) };
        let (x, same) = (self.tmp(), self.label());
        self.put(Op::Br(Cc::Ne, c, V::K(odd as i64), same));
        self.bytes(q, odd_to);
        self.put(Op::Jmp(cont));
        self.put(Op::Label(same));
        self.put(Op::Mov(x, c));
        self.put(Op::Br(Cc::Lt, c, V::K(lo as i64), plain));
        self.put(Op::Br(Cc::Gt, c, V::K(hi as i64), plain));
        self.step(x, V::K(by));
        self.put(Op::Label(plain));
        self.put(Op::StoreB(V::R(q), 0, V::R(x)));
        self.step(q, V::K(1));
        if !upper {
            // "i" + U+0307: ayrışık yazılmış İ'nin küçüğü "i"dir.
            self.put(Op::Br(Cc::Ne, c, V::K('i' as i64), cont));
            for (i, b) in "\u{307}".bytes().enumerate() {
                let x = self.tmp();
                self.put(Op::LoadB(x, V::R(p), i as i32));
                self.put(Op::Br(Cc::Ne, V::R(x), V::K(b as i64), cont));
            }
            self.step(p, V::K(2));
        }
        self.put(Op::Jmp(cont));

        self.put(Op::Label(wide));
        let (c, w) = self.char_at(V::R(p));
        self.step(p, w);
        // İlk harfi c'yi aşmayan son satır: [a, b) aralığı yarılanır.
        let (a, b, half, seek, up) = (self.tmp(), self.tmp(), self.label(), self.label(), self.label());
        self.put(Op::Mov(a, V::K(0)));
        self.put(Op::Mov(b, V::K(rows)));
        self.put(Op::Jmp(seek));
        self.put(Op::Label(half));
        let m = self.calc(Bin::Add, V::R(a), V::R(b));
        let m = self.bit(Bit::Shr, m, V::K(1));
        let r = self.calc(Bin::Mul, m, V::K(ROW));
        let r = self.calc(Bin::Add, tab, r);
        let first = self.num21(r, 0);
        self.put(Op::Br(Cc::Le, first, c, up));
        self.put(Op::Mov(b, m));
        self.put(Op::Jmp(seek));
        self.put(Op::Label(up));
        self.put(Op::Mov(a, m));
        self.put(Op::Label(seek));
        let gap = self.calc(Bin::Sub, V::R(b), V::R(a));
        self.put(Op::Br(Cc::Gt, gap, V::K(1), half));
        let r = self.calc(Bin::Mul, V::R(a), V::K(ROW));
        let r = self.calc(Bin::Add, tab, r);
        let (keep, last) = (self.label(), self.num21(r, 3));
        let (first, step) = (self.num21(r, 0), self.tmp());
        self.put(Op::Br(Cc::Lt, c, first, keep));
        self.put(Op::Br(Cc::Gt, c, last, keep));
        self.put(Op::LoadB(step, r, 6));
        let d = self.calc(Bin::Sub, c, first);
        let rest = self.calc(Bin::Sub, V::R(step), V::K(1));
        let rest = self.bit(Bit::And, d, rest);
        self.put(Op::Br(Cc::Ne, rest, V::K(0), keep));
        let to = self.num21(r, 7);
        let to = self.calc(Bin::Add, to, d);
        let e = self.rt(Rt::PutChar, vec![V::R(q), to]);
        self.put(Op::Mov(q, e));
        for o in [10, 13] {
            let x = self.num21(r, o);
            self.put(Op::Br(Cc::E, x, V::K(0), cont));
            let e = self.rt(Rt::PutChar, vec![V::R(q), x]);
            self.put(Op::Mov(q, e));
        }
        self.put(Op::Jmp(cont));
        self.put(Op::Label(keep));
        let e = self.rt(Rt::PutChar, vec![V::R(q), c]);
        self.put(Op::Mov(q, e));

        self.put(Op::Label(cont));
        self.put(Op::Br(Cc::Ne, V::R(p), end, top));
        let n = self.calc(Bin::Sub, V::R(q), out);
        let t = self.rt(Rt::Sub, vec![out, n]);
        self.rt(Rt::Free, vec![out, room]);
        self.put(Op::Ret(t, V::K(0)));
    }

    /// x − y'nin işareti.
    fn sign(&mut self, x: V, y: V) -> V {
        let (a, b) = (self.set(Cc::Gt, x, y), self.set(Cc::Lt, x, y));
        self.calc(Bin::Sub, a, b)
    }

    /// Türk alfabesine göre sıra: −1, 0, 1 (`turkce::compare`).
    pub fn compare_body(&mut self, s: V, t: V) {
        let (small, rest) = key_table();
        let (tab, k, tie) = (self.tmp(), self.str(&small), self.tmp());
        self.put(Op::Str(tab, k));
        let tab = self.calc(Bin::Add, V::R(tab), V::K(8));
        self.put(Op::Mov(tie, V::K(0)));
        let ((p, pe), (q, qe)) = (self.span(s), self.span(t));
        let (top, slow, a_end, b_end) = (self.label(), self.label(), self.label(), self.label());
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(p), pe, a_end));
        self.put(Op::Br(Cc::E, V::R(q), qe, b_end));
        let (x, y) = (self.byte(V::R(p)), self.byte(V::R(q)));
        self.put(Op::Br(Cc::Ne, x, y, slow));
        self.put(Op::Br(Cc::Ge, x, V::K(0x80), slow));
        self.step(p, V::K(1));
        self.step(q, V::K(1));
        self.put(Op::Jmp(top));
        self.put(Op::Label(slow));
        let ((x, n), (y, m)) = (self.char_at(V::R(p)), self.char_at(V::R(q)));
        self.step(p, n);
        self.step(q, m);
        self.put(Op::Br(Cc::E, x, y, top));
        let keys = [x, y].map(|c| {
            let (k, big, end) = (self.tmp(), self.label(), self.label());
            self.put(Op::Br(Cc::Ge, c, V::K(KEYS as i64), big));
            let at = self.calc(Bin::Add, tab, c);
            self.put(Op::LoadB(k, at, 0));
            self.put(Op::Jmp(end));
            self.put(Op::Label(big));
            self.put(Op::Mov(k, V::K(0)));
            for (code, key) in &rest {
                let next = self.label();
                self.put(Op::Br(Cc::Ne, c, V::K(*code), next));
                self.put(Op::Mov(k, V::K(*key)));
                self.put(Op::Label(next));
            }
            self.put(Op::Label(end));
            V::R(k)
        });
        let (letter, both, same, less) = (self.label(), self.label(), self.label(), self.label());
        let (i, j) = (keys[0], keys[1]);
        self.put(Op::Br(Cc::Ne, i, V::K(0), letter));
        self.put(Op::Br(Cc::Ne, j, V::K(0), less));
        let r = self.sign(x, y);
        self.put(Op::Ret(r, V::K(0)));
        self.put(Op::Label(letter));
        self.put(Op::Br(Cc::Ne, j, V::K(0), both));
        self.put(Op::Ret(V::K(1), V::K(0)));
        self.put(Op::Label(both));
        let order = [i, j].map(|k| {
            let k = self.calc(Bin::Sub, k, V::K(1));
            self.bit(Bit::Shr, k, V::K(1))
        });
        self.put(Op::Br(Cc::E, order[0], order[1], same));
        let r = self.sign(order[0], order[1]);
        self.put(Op::Ret(r, V::K(0)));
        self.put(Op::Label(same));
        self.put(Op::Br(Cc::Ne, V::R(tie), V::K(0), top));
        let r = self.sign(i, j);
        self.put(Op::Mov(tie, r));
        self.put(Op::Jmp(top));
        self.put(Op::Label(a_end));
        self.put(Op::Br(Cc::Ne, V::R(q), qe, less));
        self.put(Op::Ret(V::R(tie), V::K(0)));
        self.put(Op::Label(less));
        self.put(Op::Ret(V::K(-1), V::K(0)));
        self.put(Op::Label(b_end));
        self.put(Op::Ret(V::K(1), V::K(0)));
    }
}

/// Tek baytlık harflerin hazır metinleri: [sayaç 0 | harf sayısı][boy][bayt ve sıfırlar].
pub const CHAR_BYTES: i64 = 24;

pub fn chars() -> Vec<u64> {
    (0..128).flat_map(|c| [2, 1, c]).collect()
}
