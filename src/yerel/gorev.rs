//! Görevler (öneri 007): `başlat` ayrı iş parçacığı açar (`clone`), ortak bellek yoktur, sayaçlar atomik değildir.
//!
//! Durum: programın sıfır dolu verisinin tamamı (çıktı tamponu, ayırıcı, izler, küreseller) iş parçacığı başınadır. Görevli programda bu
//! veriye `fs` tabanıyla erişilir; taban durumun başıdır, her görevin kendi bloğu vardır (`x86.rs`, `Base::Fs`). Görev kullanmayan
//! programda ne ön ek ne ek denetim vardır. Blok: `[yığın][durum]`; kapanan görevinki başlatanın havuzuna girer.
//! Windows'ta tabanın yerine r14 vardır (`Base::R14`), yığını işletim sistemi ayırır, `TID` tutamaçtır.
//!
//! Değişmezler:
//! 1. Bir metin ya da kutu aynı anda en çok bir iş parçacığından ulaşılır. Başlatan, argümanları ve dokunulan sabitleri göreve vermeden
//!    yalıtır (aşağıda); sonuç, görev bittikten sonra başlatanındır (görev kendi tuttuklarını bitmeden bırakır).
//! 2. Parçanın sahibi yoktur: alan ile bırakan iş parçacığı farklı olabilir. Boş listeler görev sınırlarında ortak depoya (`DEPOT`) verilir,
//!    yer ayıran önce oraya bakar: "görev kurar, başlatan bırakır" döngüsünde bellek büyümez.
//! 3. Elden çıkan metnin adresi başka metne verilebilir: harf imleci (`CURSOR`) görev başlatılırken iki tarafta da sıfırlanır.
//!
//! Yalıtma: `own` kipinde değerin tek sahipli parçaları (dizi, harita, sayacı 1 olan metin ve kutu) yerinde kalır, paylaşılanın yerine
//! kopyası konur. Öteki kipte kaynak ödünçtür, her şey kopyalanır. Paylaşılan parça bir kez kopyalanır: sayaç sözcüğüne geçici olarak
//! satır numarası yazılır (eksi değer), sonda geri konur. Kutuların içi kuyrukla gezilir; uzun bağlı liste yığını derinleştirmez.

use super::ara::{Bin, Bit, Lower, Op, Piece, V};
use super::deger::*;
use super::pe::Func;
use super::sistem::Sys;
use super::uret::HEAP;
use super::x86::Cc;
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

/// Sayaç sözcüğündeki satır numarası işareti.
const MARK: i64 = i64::MIN;
/// Metnin sayaç sözcüğünde bir tutan (`metin.rs`).
const ONE: i64 = 1 << 32;
/// Bundan küçük kutu sözcükleri adres değildir (`cesit.rs`).
const SMALL: i64 = 4096;
/// Yalıtma satırı: [özgün sayaç sözcüğünün adresi ya da 0][özgün sözcük][yeni parça][içini yalıtan yordam ya da 0].
const ROW: i64 = 32;
/// Sonra bırakılacak: [tutamaç][bırakma yordamı].
const LATER: i64 = 16;

/// Bu fonksiyonda başlatılmış görevin sonucunun tipi ve adı (`Lower::tasks`).
#[derive(Clone)]
pub struct TaskLocal {
    ret: Ty,
    name: String,
}

impl Lower<'_> {
    // ---- deyimler ----

    /// `değişken g = başlat f(...)`: g, görevin durum bölgesinin adresidir.
    pub fn start_task(&mut self, id: LocalId, call: &E, sp: crate::hata::Span) {
        let EK::Closure(thunk, _) = &call.kind else { unreachable!("iç hata: görev sarmalayıcısı değil") };
        let start = self.c.task_starts.iter().find(|t| t.thunk == *thunk).expect("iç hata: kayıtsız görev").clone();
        let name = self.c.sigs[start.func as usize].name.clone();
        self.tasks.insert(id, TaskLocal { ret: start.ret.clone(), name: name.clone() });
        if !self.check_ty(&start.ret, sp) {
            return;
        }
        let env = self.temp(&call.ty);
        self.into(call, env);
        let line = self.line(sp);
        let mut consts = Vec::new();
        for g in &start.consts {
            let info = &self.c.globals[*g as usize];
            let (n, t) = (info.name.clone(), info.ty.clone());
            if !self.check_ty(&t, sp) {
                return;
            }
            let at = self.tmp();
            self.put(Op::GlobalAddr(at, *g, None));
            let ready = self.load(Loc::Mem(V::R(at), -8));
            let k = self.str(&format!("görev '{name}' henüz tanımlanmamış '{n}' sabitini kullanıyor"));
            self.put(Op::PanicIf(Cc::E, ready, V::K(0), vec![Piece::Lit(k)], line));
            consts.push((at, t));
        }
        let (own, task) = (self.tmp(), self.rt(Rt::TaskNew, vec![]));
        self.put(Op::HeapAddr(own));
        let at = Loc::Mem(task, 0);
        for (g, t) in consts {
            let o = self.calc(Bin::Sub, V::R(g), V::R(own));
            let to = self.off(task, o);
            let Loc::Mem(p, _) = to else { unreachable!() };
            self.store(Loc::Mem(p, -8), V::K(1));
            self.words_copy(self.words(&t), to, Loc::Mem(V::R(g), 0));
            self.isolate(&t, to, false);
        }
        let e = self.load(env);
        for (o, t) in self.capture_parts(*thunk) {
            self.isolate(&t, Loc::Mem(e, 0).at(o), true);
        }
        self.rt(Rt::Settle, vec![]);
        self.store(at.at(ENV), e);
        self.store(env, V::K(0));
        let r = self.rt(Rt::Alloc, vec![V::K(8 * self.words(&start.ret) as i64)]);
        self.zero(&start.ret, Loc::Mem(r, 0));
        self.store(at.at(RESULT), r);
        self.rt(Rt::Donate, vec![]);
        let (run, d) = (self.helper(Rt::TaskRun(*thunk)), self.tmp());
        self.put(Op::Spawn(d, run, task));
        let no = self.calc(Bin::Sub, V::K(0), V::R(d));
        // Kodu olan her hata aynı biçimdedir (`hata.rs`, `io_hata`).
        let k = ["görev başlatılamadı: işletim sistemi hatası (kod ", ")"].map(|s| self.str(s));
        self.put(Op::PanicIf(Cc::Lt, V::R(d), V::K(0), vec![Piece::Lit(k[0]), Piece::Int(no), Piece::Lit(k[1])], line));
        if self.windows {
            self.store(at.at(TID), V::R(d));
        }
        self.store(Loc::Frame(id), task);
    }

    /// Görevi bekler; paniği burada panik olur. Sonucunun yeri.
    pub fn task_result(&mut self, g: &E, sp: crate::hata::Span) -> Loc {
        let EK::Local(id) = g.kind else { unreachable!("iç hata: görev adı değil") };
        let msg = self.rt(Rt::TaskWait, vec![V::R(id)]);
        let k = [format!("görev '{}': ", self.tasks[&id].name)].map(|s| self.str(&s));
        let line = self.line(sp);
        self.put(Op::PanicIf(Cc::Ne, msg, V::K(0), vec![Piece::Lit(k[0]), Piece::Str(msg)], line));
        let r = self.load(Loc::Mem(V::R(id), 0).at(RESULT));
        Loc::Mem(r, 0)
    }

    pub fn close_task(&mut self, g: &E, sp: crate::hata::Span) {
        let l = self.task_result(g, sp);
        let (EK::Local(id), Loc::Mem(p, _)) = (&g.kind, l) else { unreachable!() };
        let t = self.tasks[id].ret.clone();
        self.drop(&t, l);
        self.rt(Rt::Free, vec![p, V::K(8 * self.words(&t) as i64)]);
        self.rt(Rt::TaskClose, vec![V::R(*id)]);
    }

    /// Görevin sonucu; metin ödünçtür.
    pub fn task_scalar(&mut self, args: &[E], e: &E) -> V {
        let l = self.task_result(&args[0], e.span);
        if e.ty == Ty::Nil { V::K(0) } else { self.load_ty(l, &e.ty) }
    }

    // ---- yardımcılar ----

    fn heap(&mut self) -> Loc {
        let h = self.tmp();
        self.put(Op::HeapAddr(h));
        Loc::Mem(V::R(h), 0)
    }

    /// Yeni ya da havuzdan bir görev bölgesi; açık görevlere eklenir.
    pub fn task_new_body(&mut self) {
        let (own, t, some, got) = (self.heap(), self.tmp(), self.label(), self.label());
        let p = self.load(own.at(POOL));
        self.put(Op::Mov(t, p));
        self.put(Op::Br(Cc::Ne, p, V::K(0), some));
        self.put(Op::TaskBlock(t));
        if self.windows {
            // Burada yalnız durumun boyudur; yığını Windows ayırır.
            let p = self.rt(Rt::Win(super::windows::Shim::Alloc), vec![V::R(t)]);
            self.put(Op::Wrap(Bin::Add, t, p, V::K(HEAP as i64)));
        }
        self.put(Op::Jmp(got));
        self.put(Op::Label(some));
        let at = Loc::Mem(V::R(t), 0);
        let next = self.load(at.at(NEXT));
        self.store(own.at(POOL), next);
        self.put(Op::Label(got));
        self.store(at.at(IN_TASK), V::K(1));
        for w in [CURSOR, OPEN, TID, OUT, MSG] {
            self.store(at.at(w), V::K(0));
        }
        self.store(own.at(CURSOR), V::K(0));
        // Harita özetinin tohumu aynı olmalı: haritalar tablolarıyla taşınır.
        for w in [SEED, SEED + 1, START, START + 1, ARGS] {
            let v = self.load(own.at(w));
            self.store(at.at(w), v);
        }
        // Üreteç başlatma sırasından türer (`kutuphane/gorev.rs`).
        let r = self.load(own.at(RNG));
        let r = self.calc(Bin::Mul, r, V::K(6364136223846793005));
        let r = self.calc(Bin::Add, r, V::K(1442695040888963407));
        self.store(own.at(RNG), r);
        let x = self.bit(Bit::Shr, r, V::K(31));
        let x = self.bit(Bit::Xor, r, x);
        let x = self.bit(Bit::Or, x, V::K(1));
        self.store(at.at(RNG), x);
        let open = self.load(own.at(OPEN));
        self.store(at.at(NEXT), open);
        self.store(own.at(OPEN), V::R(t));
        self.put(Op::Ret(V::R(t), V::K(0)));
    }

    /// Yeni iş parçacığının gövdesi.
    pub fn task_run_body(&mut self, thunk: FuncId) {
        let start = self.c.task_starts.iter().find(|t| t.thunk == thunk).unwrap().clone();
        let own = self.heap();
        let (env, r) = (self.load(own.at(ENV)), self.load(own.at(RESULT)));
        let (dst, code) = (Loc::Mem(r, 0), self.load(Loc::Mem(env, 8)));
        let many = !self.scalar(&start.ret);
        let d = self.tmp_of(&start.ret);
        self.put(Op::CallPtr { code, args: if many { vec![r, env] } else { vec![env] }, d, line: None });
        if !many {
            self.store(dst, V::R(d));
        }
        self.rt(Rt::DropFunc, vec![env]);
        for g in &start.consts {
            let (t, at) = (self.c.globals[*g as usize].ty.clone(), self.tmp());
            self.put(Op::GlobalAddr(at, *g, None));
            self.drop(&t, Loc::Mem(V::R(at), 0));
        }
        // Hata izi görev sınırını aşmaz: numaralar bu görevin tablosunu gösterir.
        if self.any_trace(&start.ret, &mut vec![]) {
            self.isolate(&start.ret, dst, true);
            self.rt(Rt::Settle, vec![]);
        }
        self.put(Op::Flush);
        self.rt(Rt::Donate, vec![]);
    }

    /// Sözcük `v` olduğu sürece uyur; boşuna uyanabilir, çağıran yine bakar.
    fn sleep_while(&mut self, at: V, v: V) {
        if self.windows {
            let same = self.scratch(1);
            self.store(same, v);
            let same = self.addr(same);
            self.win(Func::WaitOnAddress, vec![at, same, V::K(8), V::K(0xffff_ffff)]);
            return;
        }
        let d = self.tmp();
        self.put(Op::Syscall(d, Sys::Futex, vec![at, V::K(0), v, V::K(0)]));
    }

    /// Sözcükte uyuyanlardan birini uyandırır.
    fn wake(&mut self, at: V) {
        if self.windows {
            self.win(Func::WakeByAddressSingle, vec![at]);
            return;
        }
        let d = self.tmp();
        self.put(Op::Syscall(d, Sys::Futex, vec![at, V::K(1), V::K(1), V::K(0)]));
    }

    /// İş parçacığının bitmesi: çekirdek `TID`yi sıfırlayıp bekleyeni uyandırır.
    fn join(&mut self, t: V) {
        if self.windows {
            // Windows'ta `TID` tutamaçtır.
            let (at, end) = (Loc::Mem(t, 0).at(TID), self.label());
            let h = self.load(at);
            self.put(Op::Br(Cc::E, h, V::K(0), end));
            self.win(Func::WaitForSingleObject, vec![h, V::K(0xffff_ffff)]);
            self.win(Func::CloseHandle, vec![h]);
            self.store(at, V::K(0));
            return self.put(Op::Label(end));
        }
        let (top, end) = (self.label(), self.label());
        self.put(Op::Label(top));
        let (at, tid) = (self.addr(Loc::Mem(t, 0).at(TID)), self.tmp());
        self.put(Op::LoadAcquire(tid, at));
        let tid = V::R(tid);
        self.put(Op::Br(Cc::E, tid, V::K(0), end));
        self.sleep_while(at, tid);
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
    }

    /// Görevi bekler, çıktısını bir kez aktarır; sonuç panik iletisi ya da 0.
    pub fn task_wait_body(&mut self, t: V) {
        let (at, quiet) = (Loc::Mem(t, 0), self.label());
        self.join(t);
        if super::check_mode() {
            let own = self.heap();
            let (a, b) = (self.load(own.at(LIVE)), self.load(at.at(LIVE)));
            let n = self.calc(Bin::Add, a, b);
            self.store(own.at(LIVE), n);
            self.store(at.at(LIVE), V::K(0));
        }
        let out = self.load(at.at(OUT));
        self.put(Op::Br(Cc::E, out, V::K(0), quiet));
        self.put(Op::Write(vec![Piece::Str(out)]));
        self.rt(Rt::DropText, vec![out]);
        self.store(at.at(OUT), V::K(0));
        self.put(Op::Label(quiet));
        let m = self.load(at.at(MSG));
        self.put(Op::Ret(m, V::K(0)));
    }

    /// Açık görevlerden çıkarır, bölgeyi havuza koyar.
    pub fn task_close_body(&mut self, t: V) {
        let (own, p, top, hit) = (self.heap(), self.tmp(), self.label(), self.label());
        // p: `t`yi gösteren sözcüğün adresi (`NEXT`in kendisi ya da `OPEN`).
        let a = self.addr(own.at(OPEN));
        self.put(Op::Mov(p, a));
        self.put(Op::Label(top));
        let x = self.load(Loc::Mem(V::R(p), 0));
        self.put(Op::Br(Cc::E, x, t, hit));
        let a = self.addr(Loc::Mem(x, 0).at(NEXT));
        self.put(Op::Mov(p, a));
        self.put(Op::Jmp(top));
        self.put(Op::Label(hit));
        let at = Loc::Mem(t, 0);
        let next = self.load(at.at(NEXT));
        self.store(Loc::Mem(V::R(p), 0), next);
        let pool = self.load(own.at(POOL));
        self.store(at.at(NEXT), pool);
        self.store(own.at(POOL), t);
    }

    /// Dolan ya da boşaltılan tampon (görevde): çıktı ya da panik iletisi metnine eklenir.
    pub fn task_out_body(&mut self, p: V, n: V, failed: V) {
        let (some, own, at, msg) = (self.label(), self.heap(), self.tmp(), self.label());
        self.put(Op::Br(Cc::Ne, n, V::K(0), some));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(some));
        // Tampon harfin ortasında bölünmüş olabilir: baytlar olduğu gibi eklenir.
        let part = self.rt(Rt::NewText, vec![n]);
        let to = self.calc(Bin::Add, part, V::K(8));
        self.copy_bytes(to, p, n);
        let end = self.off(to, n);
        self.store(end, V::K(0));
        let (out, m) = (self.addr(own.at(OUT)), self.addr(own.at(MSG)));
        self.put(Op::Mov(at, m));
        self.put(Op::Br(Cc::Ne, failed, V::K(0), msg));
        self.put(Op::Mov(at, out));
        self.put(Op::Label(msg));
        let l = Loc::Mem(V::R(at), 0);
        let s = self.load(l);
        let s = self.append(s, &[Piece::Str(part)]);
        self.store(l, s);
        self.rt(Rt::DropText, vec![part]);
    }

    /// Panikleyen görev kendi görevlerini bekler: hiçbir görev başlatanından uzun yaşamaz. Sonuçları ve çıktıları atılır.
    pub fn task_die_body(&mut self) {
        let (own, t, top, end) = (self.heap(), self.tmp(), self.label(), self.label());
        let v = self.load(own.at(OPEN));
        self.put(Op::Mov(t, v));
        self.put(Op::Label(top));
        self.put(Op::Br(Cc::E, V::R(t), V::K(0), end));
        self.join(V::R(t));
        self.put(Op::Load(t, V::R(t), 8 * NEXT as i32));
        self.put(Op::Jmp(top));
        self.put(Op::Label(end));
    }

    // ---- ortak depo ve kilit ----

    /// Boş listeleri ortak depoya verir. Her bırakılan parça en çok bir kez gezilir.
    pub fn donate_body(&mut self) {
        let (own, all) = (self.heap(), self.tmp());
        self.put(Op::SharedAddr(all));
        for k in 5..BIG as u32 {
            let save = self.free;
            let (skip, last, top, push) = (self.label(), self.tmp(), self.label(), self.label());
            let head = self.load(own.at(k));
            self.put(Op::Br(Cc::E, head, V::K(0), skip));
            self.store(own.at(k), V::K(0));
            self.put(Op::Mov(last, head));
            self.put(Op::Label(top));
            let next = self.load(Loc::Mem(V::R(last), 0));
            self.put(Op::Br(Cc::E, next, V::K(0), push));
            self.put(Op::Mov(last, next));
            self.put(Op::Jmp(top));
            // Yalnız ekleme ve hepsini alma var: araya giren değişiklik zararsızdır.
            self.put(Op::Label(push));
            let at = Loc::Mem(V::R(all), 0).at(DEPOT + k);
            let (old, a, d) = (self.load(at), self.addr(at), self.tmp());
            self.store(Loc::Mem(V::R(last), 0), old);
            self.put(Op::Cas(d, a, old, head));
            self.put(Op::Br(Cc::E, V::R(d), V::K(0), push));
            self.put(Op::Label(skip));
            self.free = save;
        }
    }

    /// Kendi listesi boş olan ayırıcı: depodaki listenin tamamı alınır; ilk parça `p`ye, boşsa `none`a.
    pub fn from_depot(&mut self, k: V, head: V, p: u32, none: u32) {
        let all = self.tmp();
        self.put(Op::SharedAddr(all));
        let o = self.calc(Bin::Mul, k, V::K(8));
        let a = self.calc(Bin::Add, V::R(all), o);
        let a = self.calc(Bin::Add, a, V::K(8 * DEPOT as i64));
        self.put(Op::Load(p, a, 0));
        self.put(Op::Br(Cc::E, V::R(p), V::K(0), none));
        self.put(Op::Xchg(p, a, V::K(0)));
        self.put(Op::Br(Cc::E, V::R(p), V::K(0), none));
        let next = self.load(Loc::Mem(V::R(p), 0));
        self.put(Op::Store(head, 0, next));
        self.put(Op::Ret(V::R(p), V::K(0)));
    }

    /// Görevli programda standart girdinin tamponu ortaktır: satır kilit altında okunur (0 açık, 1 kapalı, 2 bekleyen var).
    pub fn read_line_shared_body(&mut self) {
        let (all, d) = (self.tmp(), self.tmp());
        self.put(Op::SharedAddr(all));
        let (at, wait, mine) = (self.addr(Loc::Mem(V::R(all), 0).at(INPUT_LOCK)), self.label(), self.label());
        self.put(Op::Cas(d, at, V::K(0), V::K(1)));
        self.put(Op::Br(Cc::Ne, V::R(d), V::K(0), mine));
        self.put(Op::Label(wait));
        self.put(Op::Xchg(d, at, V::K(2)));
        self.put(Op::Br(Cc::E, V::R(d), V::K(0), mine));
        self.sleep_while(at, V::K(2));
        self.put(Op::Jmp(wait));
        self.put(Op::Label(mine));
        let (v, bad) = self.rt2(Rt::ReadLine, vec![]);
        let free = self.label();
        self.put(Op::Xchg(d, at, V::K(0)));
        self.put(Op::Br(Cc::Ne, V::R(d), V::K(2), free));
        self.wake(at);
        self.put(Op::Label(free));
        self.put(Op::Ret(v, bad));
    }

    // ---- yalıtma ----

    /// Değerde iz numarası taşıyan parça var mı?
    fn any_trace(&self, t: &Ty, seen: &mut Vec<Ty>) -> bool {
        if self.traced(t) {
            return true;
        }
        if seen.contains(t) {
            return false;
        }
        seen.push(t.clone());
        match t {
            Ty::Array(x, _) => self.any_trace(x, seen),
            Ty::Map(k, v) => self.any_trace(k, seen) || self.any_trace(v, seen),
            _ => self.parts(t).iter().any(|x| self.any_trace(x, seen)),
        }
    }

    fn needs(&self, t: &Ty) -> bool {
        !self.handles(t).is_empty() || self.any_trace(t, &mut vec![])
    }

    /// Yerindeki değeri yalıtır. `own` değilse sözcükler ödünç kaynaktan ham kopyalanmıştır.
    fn isolate(&mut self, t: &Ty, l: Loc, own: bool) {
        if !self.needs(t) {
            return;
        }
        let save = self.free;
        match t {
            Ty::Struct(s) => {
                let mut at = 0;
                for f in self.c.structs[*s as usize].fields.iter().map(|f| f.1.clone()).collect::<Vec<_>>() {
                    self.isolate(&f, l.at(at), own);
                    at += self.words(&f);
                }
                self.no_trace(t, l);
            }
            Ty::Array(x, _) => {
                let (p, n) = (self.load(l), self.load(l.at(1)));
                if !own {
                    let q = self.rt(Rt::RawItems((**x).clone()), vec![p, n]);
                    self.store(l, q);
                    self.store(l.at(2), n);
                }
                if self.needs(x) {
                    let p = self.load(l);
                    self.rt(Rt::IsoItems((**x).clone(), own), vec![p, n]);
                }
            }
            Ty::Str | Ty::Map(..) => {
                let (p, skip) = (self.load(l), self.label());
                self.put(Op::Br(Cc::E, p, V::K(0), skip));
                let q = self.rt(if *t == Ty::Str { Rt::IsoText(own) } else { Rt::IsoMap(t.clone(), own) }, vec![p]);
                self.store(l, q);
                self.put(Op::Label(skip));
            }
            _ if self.on_heap(t) => {
                let (p, skip) = (self.load(l), self.label());
                self.put(Op::Br(Cc::B, p, V::K(SMALL), skip));
                let q = self.rt(Rt::IsoBox(t.clone(), own), vec![p]);
                self.store(l, q);
                self.put(Op::Label(skip));
            }
            Ty::Optional(x) => self.isolate(x, l.at(self.opt_off(x)), own),
            _ => {
                let p = self.addr(l);
                self.rt(Rt::IsoIn(t.clone(), own), vec![p]);
            }
        }
        self.free = save;
    }

    /// Çeşidin durum sözcüğünden ya da kutulu `T?`nin içinden başlayarak alanlar.
    pub fn iso_in_body(&mut self, t: &Ty, own: bool, at: V) {
        let l = Loc::Mem(at, 0);
        if let Ty::Optional(x) = t {
            return self.isolate(x, l, own);
        }
        if let (true, Ty::Enum(e)) = (self.traced(t), t) {
            self.store(l.at(1 + self.payload_words(*e)), V::K(0));
        }
        let (tag, end) = (self.load(l), self.label());
        for (k, fs) in self.cases(t) {
            if !fs.iter().any(|f| self.needs(f)) {
                continue;
            }
            let (next, mut at) = (self.label(), 1);
            self.put(Op::Br(Cc::Ne, tag, V::K(k), next));
            for f in fs {
                self.isolate(&f, l.at(at), own);
                at += self.words(&f);
            }
            self.put(Op::Jmp(end));
            self.put(Op::Label(next));
        }
        self.put(Op::Label(end));
    }

    pub fn raw_items_body(&mut self, t: &Ty, from: V, n: V) {
        let some = self.label();
        self.put(Op::Br(Cc::Ne, n, V::K(0), some));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(some));
        let bytes = self.calc(Bin::Mul, n, V::K(self.size(t)));
        let p = self.rt(Rt::Alloc, vec![bytes]);
        self.move_items(t, p, from, n);
        self.put(Op::Ret(p, V::K(0)));
    }

    pub fn iso_items_body(&mut self, t: &Ty, own: bool, p: V, n: V) {
        self.each(t, n, |g, o| {
            let l = g.off(p, o);
            g.isolate(t, l, own);
        });
    }

    pub fn iso_map_body(&mut self, t: &Ty, own: bool, m: V) {
        let (k, v) = super::harita::sides(t);
        let (q, some) = (if own { m } else { self.rt(Rt::MapRaw(t.clone()), vec![m]) }, self.label());
        self.put(Op::Br(Cc::Ne, q, V::K(0), some));
        self.put(Op::Ret(V::K(0), V::K(0)));
        self.put(Op::Label(some));
        if self.needs(&k) || self.needs(&v) {
            self.each_entry(q, 2 + self.words(&v), |g, e| {
                g.isolate(&k, Loc::Mem(e, 8), own);
                g.isolate(&v, Loc::Mem(e, 16), own);
            });
        }
        self.put(Op::Ret(q, V::K(0)));
    }

    /// Paylaşılan parçanın önceki kopyası varsa onu verir (`count`: sayaç sözcüğünün adresi, `one`: bir tutan).
    fn forwarded(&mut self, p: V, count: V, back: i32, one: i64, later: Option<Rt>) -> V {
        let (w, fresh) = (self.load(Loc::Mem(count, 0)), self.label());
        self.put(Op::Br(Cc::Ge, w, V::K(0), fresh));
        let rows = self.heap();
        let rows = self.load(rows.at(ROWS));
        let row = self.bit(Bit::And, w, V::K(!MARK));
        let o = self.calc(Bin::Mul, row, V::K(ROW));
        let row = self.off(rows, o);
        let c = self.load(row.at(2));
        let n = self.load(Loc::Mem(c, back));
        let n = self.calc(Bin::Add, n, V::K(one));
        self.store(Loc::Mem(c, back), n);
        self.drop_later(p, later);
        self.put(Op::Ret(c, V::K(0)));
        self.put(Op::Label(fresh));
        w
    }

    /// Yerine kopyası konan sahibin bir tutanı, işaretler kalkınca bırakılır.
    fn drop_later(&mut self, p: V, later: Option<Rt>) {
        if let Some(k) = later {
            let (f, d) = (self.helper(k), self.tmp());
            self.put(Op::FuncAddr(d, f));
            self.rt(Rt::IsoLater, vec![p, V::R(d)]);
        }
    }

    pub fn iso_text_body(&mut self, own: bool, p: V) {
        let (count, fixed, copy) = (self.calc(Bin::Sub, p, V::K(8)), self.label(), self.label());
        let w = self.forwarded(p, count, -8, ONE, own.then_some(Rt::DropText));
        // Sabit metin yazılmaz, paylaşılır.
        self.put(Op::Br(Cc::Lt, w, V::K(ONE), fixed));
        if own {
            self.put(Op::Br(Cc::Lt, w, V::K(2 * ONE), fixed));
        }
        let (from, len) = (self.calc(Bin::Add, p, V::K(8)), self.load(Loc::Mem(p, 0)));
        let c = self.rt(Rt::Sub, vec![from, len]);
        self.drop_later(p, own.then_some(Rt::DropText));
        // Tek tutanlıya bir daha gelinmez; tek harflinin kopyası sabit metindir: işaret gerekmez.
        self.put(Op::Br(Cc::Lt, w, V::K(2 * ONE), copy));
        let n = self.load(Loc::Mem(c, -8));
        self.put(Op::Br(Cc::Lt, n, V::K(ONE), copy));
        self.rt(Rt::IsoPush, vec![count, w, c, V::K(0)]);
        self.put(Op::Label(copy));
        self.put(Op::Ret(c, V::K(0)));
        self.put(Op::Label(fixed));
        self.put(Op::Ret(p, V::K(0)));
    }

    pub fn iso_box_body(&mut self, t: &Ty, own: bool, p: V) {
        let w = self.forwarded(p, p, 0, 1, own.then(|| Rt::DropBox(t.clone())));
        let (shared, f, count) = (self.label(), self.tmp(), self.tmp());
        if own {
            let inside = self.helper(Rt::IsoIn(t.clone(), true));
            self.put(Op::Br(Cc::Gt, w, V::K(1), shared));
            self.put(Op::FuncAddr(f, inside));
            self.rt(Rt::IsoPush, vec![V::K(0), w, p, V::R(f)]);
            self.put(Op::Ret(p, V::K(0)));
            self.put(Op::Label(shared));
        }
        let c = self.new_box(t);
        let (to, from) = (self.calc(Bin::Add, c, V::K(8)), self.calc(Bin::Add, p, V::K(8)));
        self.put(Op::MoveMem(to, from, V::K(self.box_words(t) as i64 - 1)));
        let inside = self.helper(Rt::IsoIn(t.clone(), false));
        self.put(Op::FuncAddr(f, inside));
        // Tek tutanlıya bir daha gelinmez: işaret gerekmez.
        let one = self.label();
        self.put(Op::Mov(count, V::K(0)));
        self.put(Op::Br(Cc::Le, w, V::K(1), one));
        self.put(Op::Mov(count, p));
        self.put(Op::Label(one));
        self.rt(Rt::IsoPush, vec![V::R(count), w, c, V::R(f)]);
        self.drop_later(p, own.then(|| Rt::DropBox(t.clone())));
        self.put(Op::Ret(c, V::K(0)));
    }

    /// Çizelgeye satır; paylaşılan parçanın sayacına satır numarası yazılır.
    pub fn iso_push_body(&mut self, count: V, word: V, new: V, inside: V) {
        let (own, skip) = (self.heap(), self.label());
        let n = self.load(own.at(ROWS + 1));
        let l = self.table_row(ROWS, ROW);
        for (i, v) in [count, word, new, inside].into_iter().enumerate() {
            self.store(l.at(i as u32), v);
        }
        self.put(Op::Br(Cc::E, count, V::K(0), skip));
        let m = self.bit(Bit::Or, n, V::K(MARK));
        self.store(Loc::Mem(count, 0), m);
        self.put(Op::Label(skip));
    }

    pub fn iso_later_body(&mut self, p: V, f: V) {
        let l = self.table_row(LATERS, LATER);
        self.store(l, p);
        self.store(l.at(1), f);
    }

    /// Durumdaki (adres, uzunluk, kapasite) çizelgesine boş satır.
    fn table_row(&mut self, at: u32, size: i64) -> Loc {
        let h = self.heap().at(at);
        let n = self.load(h.at(1));
        let more = self.calc(Bin::Add, n, V::K(1));
        self.reserve(h, n, more, size);
        self.store(h.at(1), more);
        let (p, o) = (self.load(h), self.calc(Bin::Mul, n, V::K(size)));
        self.off(p, o)
    }

    /// Yalıtmanın sonu: kutuların içi (kuyruk), sayaçların geri konması, yerine kopya konan tutanların bırakılması.
    pub fn settle_body(&mut self) {
        let own = self.heap();
        let none = self.label();
        let some = self.load(own.at(ROWS + 1));
        self.put(Op::Br(Cc::E, some, V::K(0), none));
        let walk = |g: &mut Self, table: u32, size: i64, body: &dyn Fn(&mut Self, Loc)| {
            let (i, top, end) = (g.tmp(), g.label(), g.label());
            g.put(Op::Mov(i, V::K(0)));
            g.put(Op::Label(top));
            // Uzunluk ve adres her turda okunur: gövde çizelgeyi büyütebilir.
            let n = g.load(own.at(table + 1));
            g.put(Op::Br(Cc::Ge, V::R(i), n, end));
            let (p, o) = (g.load(own.at(table)), g.calc(Bin::Mul, V::R(i), V::K(size)));
            let l = g.off(p, o);
            body(g, l);
            g.step(i, V::K(1));
            g.put(Op::Jmp(top));
            g.put(Op::Label(end));
        };
        walk(self, ROWS, ROW, &|g, l| {
            let (code, skip, d) = (g.load(l.at(3)), g.label(), g.tmp());
            g.put(Op::Br(Cc::E, code, V::K(0), skip));
            let c = g.load(l.at(2));
            let at = g.calc(Bin::Add, c, V::K(8));
            g.put(Op::CallPtr { code, args: vec![at], d, line: None });
            g.put(Op::Label(skip));
        });
        walk(self, ROWS, ROW, &|g, l| {
            let (at, skip) = (g.load(l), g.label());
            g.put(Op::Br(Cc::E, at, V::K(0), skip));
            let w = g.load(l.at(1));
            g.store(Loc::Mem(at, 0), w);
            g.put(Op::Label(skip));
        });
        walk(self, LATERS, LATER, &|g, l| {
            let (p, code, d) = (g.load(l), g.load(l.at(1)), g.tmp());
            g.put(Op::CallPtr { code, args: vec![p], d, line: None });
        });
        for (table, size) in [(ROWS, ROW), (LATERS, LATER)] {
            let (p, cap, skip) = (self.load(own.at(table)), self.load(own.at(table + 2)), self.label());
            self.put(Op::Br(Cc::E, cap, V::K(0), skip));
            let bytes = self.calc(Bin::Mul, cap, V::K(size));
            self.rt(Rt::Free, vec![p, bytes]);
            (0..3).for_each(|i| self.store(own.at(table + i), V::K(0)));
            self.put(Op::Label(skip));
        }
        self.put(Op::Label(none));
    }

    /// Görev yerleşiği mi (`native` için)?
    pub fn task_native(&mut self, n: Native, args: &[E], e: &E) -> Option<V> {
        match n {
            Native::GorevSonuc => Some(self.task_scalar(args, e)),
            Native::GorevKapat => {
                self.close_task(&args[0], e.span);
                Some(V::K(0))
            }
            _ => None,
        }
    }
}
