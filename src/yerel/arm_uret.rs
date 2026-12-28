//! Ara koddan arm64'e (öneri 041): komut seçimi ve küçük başlangıç/çıktı kodu. Ara kod, yazmaç ataması ve veri `uret.rs` ile ortaktır.
//!
//! Çağrı kuralı x86-64'tekinin aynısıdır: argümanlar çağıranın çerçevesinin altında (`[sp + 8i]`, çağrılanda `[x29 + 16 + 8i]`), sonuç
//! x0, hata kanalı x1; x29 zinciri hep kurulur, `[x29 + 8]` dönüş adresidir. Değer taşıyan yazmaçlar `yazmac::ARM`dedir.
//! x0–x5, x8, x16 ve x17 komutun içinde geçicidir; x17 yalnız uzak adreslerindir. x18'e dokunulmaz (Android'in gölge yığını).
//! x27 verinin yerini tutar (`STATE`): görevde kendi bloğunu gösterir, ayrı bir iş parçacığı tabanı gerekmez.
//! x28 kalan çağrı payıdır (`DEPTH`): derinlik sınırdan geriye sayılır, eksiye düşünce yığın taşmıştır.

use super::ara::{Bin, Bit, FBin, FCc, Func, Op, Piece, Prog, V};
use super::arm64::{A, Asm, FP, LR, Op2, Op3, SP, W, ZR};
use super::deger::{ARGS, IN_TASK, LIVE, SEED, START, TEXT, TID};
use super::elf::Layout;
use super::kod::Label;
use super::uret::{
    BUF_SIZE, CHILD_PROCESS, Cold, DIGITS_END, FAILED, Gen, HEAP, MAP, MAP_STACK, MAX_FRAMES, Machine, POS, THREAD, TOO_DEEP, TTY, emit_at,
    frame_size,
};
use super::x86::Cc;
use super::yazmac::Alloc;
use crate::tip::Num;

/// Geçiciler.
const T: [A; 6] = [A(0), A(1), A(2), A(3), A(4), A(5)];
const NR: A = A(8);
const T6: A = A(16);
/// Uzak bellek adresinin uzaklığı; `mem` kullanır.
const FAR: A = A(17);
const D0: A = A::d(0);
const D1: A = A::d(1);
const STATE: A = A(27);
const DEPTH: A = A(28);
/// Çıkış kodunu ve panikteki satır sayacını taşır.
const KEEP: A = A(19);

/// `STATE` verinin bu uzaklığını gösterir: çıktı tamponundan sonrakiler artı, kısa uzaklıktadır.
const MID: u32 = POS;

#[repr(i64)]
enum Nr {
    Ioctl = 29,
    Exit = 93,
    ExitGroup = 94,
    ClockGettime = 113,
    Munmap = 215,
    Mremap = 216,
    Clone = 220,
    Mmap = 222,
    Getrandom = 278,
    Write = 64,
}

/// `clone`un bayrakları: `THREAD`, SETTLS'siz (taban x27'dir).
const SPAWN: i64 = THREAD & !0x8_0000;

/// Yer: yazmaç ya da [taban + uzaklık].
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum P {
    R(A),
    M(A, i32),
}

type G<'a> = Gen<'a, Asm>;

pub fn emit(p: &Prog, allocs: &[Alloc]) -> Vec<u8> {
    let at = Layout { arm: true, ..Default::default() };
    // Koşullu atlamaların 1 MB'lık menzili aşılırsa bütün kod uzun atlamalarla yeniden yazılır.
    let out = emit_at::<Asm>(p, allocs, at, 0).or_else(|| emit_at::<Asm>(p, allocs, Layout { far: true, ..at }, 0));
    out.expect("iç hata: uzun atlama da sığmadı").0
}

impl Machine for G<'_> {
    const FILL: u8 = 0;

    fn begin(&mut self, _: u32, _: usize) {
        self.start();
        self.runtime();
    }

    fn func(&mut self, f: &Func, entry: Label) {
        self.function(f, entry);
    }

    fn finish(&mut self) -> bool {
        self.a.finish()
    }
}

fn width(n: Num) -> W {
    match n {
        Num::I8 => W::SB,
        Num::I16 => W::SH,
        Num::I32 => W::SW,
        Num::U8 => W::B,
        Num::U16 => W::H,
        Num::U32 => W::W,
        Num::U64 => W::X,
    }
}

impl G<'_> {
    // ---- başlangıç ve çıktı ----

    fn syscall(&mut self, n: Nr) {
        self.a.imm(NR, n as i64);
        self.a.svc();
    }

    /// mmap(0, x1, okunur|yazılır, bayraklar, -1, 0)
    fn mmap(&mut self, flags: u32) {
        for (r, v) in [(0, 0), (2, 3), (3, flags as i64), (4, -1), (5, 0)] {
            self.a.imm(T[r], v);
        }
        self.syscall(Nr::Mmap);
    }

    fn load_bss(&mut self, r: A, at: u32) {
        self.a.load(r, STATE, at as i32 - MID as i32, FAR);
    }

    fn store_bss(&mut self, at: u32, r: A) {
        self.a.store(STATE, at as i32 - MID as i32, r, FAR);
    }

    /// x16'yı bozar.
    fn store_bss_i(&mut self, at: u32, v: i64) {
        let r = if v == 0 { ZR } else { T6 };
        if v != 0 {
            self.a.imm(r, v);
        }
        self.store_bss(at, r);
    }

    fn lea_bss(&mut self, d: A, at: u32) {
        self.add_k(d, STATE, at as i64 - MID as i64);
    }

    /// `d = a + k`, taşma denetimsiz; `a` ve `d` `sp` olabilir. `d` ya da x17 ara değer taşır.
    fn add_k(&mut self, d: A, a: A, k: i64) {
        let (op, m) = if k < 0 { (Op3::Sub, k.unsigned_abs()) } else { (Op3::Add, k as u64) };
        match u32::try_from(m) {
            Ok(m) if m < 1 << 12 || m & 0xfff == 0 && m < 1 << 24 => {
                if m != 0 || d != a {
                    self.a.add_i(op, d, a, m);
                }
            }
            Ok(m) if m < 1 << 24 => {
                self.a.add_i(op, d, a, m & !0xfff);
                self.a.add_i(op, d, d, m & 0xfff);
            }
            _ => {
                debug_assert!(d != SP && a != SP, "iç hata: çerçeve çok büyük");
                self.a.imm(FAR, k);
                self.a.op3(Op3::Add, d, a, FAR);
            }
        }
    }

    fn start(&mut self) {
        self.a.imm(FP, 0); // çerçeve zincirinin sonu
        self.a.lea_bss(STATE, MID);
        self.a.mov_sp(T[0], SP);
        self.store_bss(HEAP + 8 * ARGS, T[0]);
        // ioctl(1, TCGETS, BUF): başarılıysa çıktı terminal.
        self.a.imm(T[0], 1);
        self.a.imm(T[1], 0x5401);
        self.lea_bss(T[2], super::uret::BUF);
        self.syscall(Nr::Ioctl);
        let (not_tty, ok) = (self.a.label(), self.a.label());
        self.a.cbz(T[0], true, not_tty);
        self.store_bss_i(TTY, 1);
        self.a.bind(not_tty);
        let stack = self.stack;
        self.a.imm(T[1], stack);
        self.mmap(MAP);
        self.cmp_k(T[0], 0);
        self.a.jcc(Cc::Ge, ok);
        self.a.imm(T[0], 101);
        self.syscall(Nr::ExitGroup);
        self.a.bind(ok);
        self.a.imm(T[1], stack);
        self.a.op3(Op3::Add, T[0], T[0], T[1]);
        self.a.mov_sp(SP, T[0]);
        if self.p.clock {
            // clock_gettime(CLOCK_MONOTONIC, başlangıç)
            self.a.imm(T[0], 1);
            self.lea_bss(T[1], HEAP + 8 * START);
            self.syscall(Nr::ClockGettime);
        }
        if self.p.seed {
            // getrandom(tohum, 24, 0): özetin iki sözcüğü ve `RNG`
            self.lea_bss(T[0], HEAP + 8 * SEED);
            self.a.imm(T[1], 24);
            self.a.imm(T[2], 0);
            self.syscall(Nr::Getrandom);
        }
        self.build_descs();
        for m in &self.p.mains {
            self.a.imm(DEPTH, MAX_FRAMES as i64 - 1);
            self.a.call(self.funcs[*m]);
        }
        self.a.imm(KEEP, 0);
        if super::check_mode() {
            self.load_bss(T[0], HEAP + 8 * LIVE);
            self.a.cbz(T[0], false, self.rt.exit);
            self.a.imm(KEEP, 99);
        }
        // Çıkış kodu x19: tamponu boşalt, bit.
        self.a.bind(self.rt.exit);
        self.a.imm(T[0], 1);
        self.a.call(self.rt.flush);
        self.a.mov(T[0], KEEP);
        self.syscall(Nr::ExitGroup);
    }

    /// x86-64'teki `build_descs`in aynısı.
    fn build_descs(&mut self) {
        if self.p.descs.is_empty() {
            return;
        }
        let [from, to, base, n, v, _] = T;
        self.a.lea(from, self.rt.descs);
        self.a.lea_bss(to, self.descs);
        self.a.lea(base, self.rt.base);
        self.a.imm(n, self.p.descs.len() as i64);
        let (next, none) = (self.a.here(), self.a.label());
        self.a.mem_post(W::W, false, v, from, 4);
        self.a.op3(Op3::Add, v, v, base);
        self.a.store(to, 8, v, FAR);
        self.a.add_i(Op3::Add, v, to, 24);
        self.a.store(to, 16, v, FAR);
        self.a.mem_post(W::W, false, v, from, 4);
        self.a.cbz(v, false, none);
        self.a.op3(Op3::Add, v, v, base);
        self.a.bind(none);
        self.a.store(to, 24, v, FAR);
        self.a.mem_post(W::W, false, v, from, 4);
        self.a.op3(Op3::Add, v, v, base);
        self.a.store(to, 32, v, FAR);
        self.a.add_i(Op3::Add, to, to, super::uret::DESC);
        self.a.add_i(Op3::Subs, n, n, 1);
        self.a.jcc(Cc::Ne, next);
    }

    fn runtime(&mut self) {
        // flush(x0 = dosya): tamponu yazar. Yazılamayan çıktı atılır (kapalı boru).
        self.a.bind(self.rt.flush);
        if let Some((out, _)) = self.p.tasks {
            let main = self.a.label();
            self.in_task(false, main);
            // Görevin çıktısı bellekte birikir: _görev.çıktı(tampon, boy, panik iletisi mi).
            self.a.add_i(Op3::Sub, SP, SP, 32);
            self.lea_bss(T[0], super::uret::BUF);
            self.load_bss(T[1], POS);
            self.load_bss(T[2], FAILED);
            self.a.pair(true, T[0], T[1], SP, 0);
            self.a.pair(true, T[2], LR, SP, 16);
            self.a.call(self.funcs[out]);
            self.a.pair(false, T[2], LR, SP, 16);
            self.a.add_i(Op3::Add, SP, SP, 32);
            self.store_bss_i(POS, 0);
            self.a.ret();
            self.a.bind(main);
        }
        self.a.mov(T[3], T[0]);
        self.lea_bss(T[1], super::uret::BUF);
        self.load_bss(T[2], POS);
        let (again, done) = (self.a.here(), self.a.label());
        self.a.cbz(T[2], false, done);
        self.a.mov(T[0], T[3]);
        self.syscall(Nr::Write);
        self.cmp_k(T[0], 0);
        self.a.jcc(Cc::Le, done);
        self.a.op3(Op3::Add, T[1], T[1], T[0]);
        self.a.op3(Op3::Sub, T[2], T[2], T[0]);
        self.a.jmp(again);
        self.a.bind(done);
        self.store_bss_i(POS, 0);
        self.a.ret();
        self.numbers();
        self.fmod();
        self.traces();
    }

    fn numbers(&mut self) {
        // int(x0): tam sayıyı ondalık yazar.
        self.a.bind(self.rt.int);
        let out = self.a.label();
        let [x, at, ten, sign, q, r] = T;
        self.a.mov(sign, x);
        self.a.op3(Op3::Sub, q, ZR, x);
        self.cmp_k(x, 0);
        // En küçük tamın eksisi kendisidir: işaretsiz okunur.
        self.a.csel(x, q, x, Cc::Lt);
        self.lea_bss(at, DIGITS_END);
        self.a.imm(ten, 10);
        let digit = self.a.here();
        self.a.op3(Op3::Udiv, q, x, ten);
        self.a.madd(true, r, q, ten, x);
        self.a.add_i(Op3::Add, r, r, b'0' as u32);
        self.a.add_i(Op3::Sub, at, at, 1);
        self.a.mem(W::B, true, r, at, 0, FAR);
        self.a.mov(x, q);
        self.a.cbz(x, true, digit);
        self.cmp_k(sign, 0);
        self.a.jcc(Cc::Ge, out);
        self.a.imm(r, b'-' as i64);
        self.a.add_i(Op3::Sub, at, at, 1);
        self.a.mem(W::B, true, r, at, 0, FAR);
        self.a.bind(out);
        self.lea_bss(T[2], DIGITS_END);
        self.a.op3(Op3::Sub, T[2], T[2], at);
        // write(x1, x2): tampona ekler (int buraya düşer).
        self.a.bind(self.rt.write);
        let (fits, small) = (self.a.label(), self.a.label());
        self.load_bss(T[3], POS);
        self.a.op3(Op3::Add, T[0], T[3], T[2]);
        self.cmp_k(T[0], BUF_SIZE as i64);
        self.a.jcc(Cc::Le, fits);
        let save = |g: &mut Self| {
            g.a.push2(LR, ZR);
            g.a.push2(T[1], T[2]);
        };
        let restore = |g: &mut Self| {
            g.a.pop2(T[1], T[2]);
            g.a.pop2(LR, T[3]);
        };
        save(self);
        self.load_bss(T[0], FAILED);
        self.a.add_i(Op3::Add, T[0], T[0], 1);
        self.a.call(self.rt.flush);
        restore(self);
        self.cmp_k(T[2], BUF_SIZE as i64);
        self.a.jcc(Cc::Le, small);
        // Tampondan büyük metin parça parça.
        save(self);
        self.a.imm(T[2], BUF_SIZE as i64);
        self.a.call(self.rt.write);
        restore(self);
        self.add_k(T[1], T[1], BUF_SIZE as i64);
        self.add_k(T[2], T[2], -(BUF_SIZE as i64));
        self.a.jmp(self.rt.write);
        self.a.bind(small);
        self.a.imm(T[3], 0);
        self.a.mov(T[0], T[2]);
        self.a.bind(fits);
        self.store_bss(POS, T[0]);
        self.lea_bss(T[0], super::uret::BUF);
        self.a.op3(Op3::Add, T[0], T[0], T[3]);
        self.copy_bytes();
        self.a.ret();
    }

    /// fmod: d0 = d0 % d1, kesin; sonra kalan bölenin işaretini alır (sanal makinedeki `ModF`). Bu işlemcinin kalan komutu yoktur: kalan,
    /// 53 bitlik anlamlı kısımlarla tam sayı bölmesiyle bulunur; üs farkı her turda 11 azalır (53 + 11 = 64 bit).
    fn fmod(&mut self) {
        self.a.bind(self.rt.fmod);
        let [mx, my, ex, ey, t, s] = T;
        let (x, y) = (T6, NR);
        let inf = 0x7ff0_0000_0000_0000u64;
        let [nan, small, done, zero, same] = [(); 5].map(|_| self.a.label());
        self.a.mov(x, D0);
        self.a.mov(y, D1);
        self.a.bit_i(Op3::And, mx, x, i64::MAX as u64);
        self.a.bit_i(Op3::And, my, y, i64::MAX as u64);
        self.a.cbz(my, false, nan);
        self.a.imm(t, inf as i64);
        self.a.op3(Op3::Subs, ZR, mx, t);
        self.a.jcc(Cc::Ge, nan);
        self.a.op3(Op3::Subs, ZR, my, t);
        self.a.jcc(Cc::Gt, nan);
        self.a.op3(Op3::Subs, ZR, mx, my);
        self.a.jcc(Cc::Lt, small);
        // Üs ve anlamlı kısım; sıfıra yakın (üssü 0) sayının en üst biti 52'ye kaydırılır.
        for (m, e) in [(mx, ex), (my, ey)] {
            let (low, got) = (self.a.label(), self.a.label());
            self.a.shift_i(Bit::Shr, e, m, 52);
            self.a.cbz(e, false, low);
            self.a.bit_i(Op3::And, m, m, (1 << 52) - 1);
            self.a.bit_i(Op3::Orr, m, m, 1 << 52);
            self.a.jmp(got);
            self.a.bind(low);
            self.a.op2(Op2::Clz, s, m);
            self.a.add_i(Op3::Sub, s, s, 11);
            self.a.op3(Op3::Lsl, m, m, s);
            self.a.imm(t, 1);
            self.a.op3(Op3::Sub, e, t, s);
            self.a.bind(got);
        }
        self.a.op3(Op3::Sub, ex, ex, ey);
        let (turn, end) = (self.a.label(), self.a.label());
        self.a.op3(Op3::Udiv, t, mx, my);
        self.a.madd(true, mx, t, my, mx);
        self.a.bind(turn);
        self.a.cbz(ex, false, end);
        self.a.imm(s, 11);
        self.a.op3(Op3::Subs, ZR, ex, s);
        self.a.csel(s, ex, s, Cc::Lt);
        self.a.op3(Op3::Sub, ex, ex, s);
        self.a.op3(Op3::Lsl, mx, mx, s);
        self.a.op3(Op3::Udiv, t, mx, my);
        self.a.madd(true, mx, t, my, mx);
        self.a.jmp(turn);
        self.a.bind(end);
        self.a.cbz(mx, false, zero);
        // En üst bit 52'ye; üs 1'in altına düşerse sıfıra yakın biçimde (kalan, bölenin son basamağının katıdır: bit yitmez).
        let low = self.a.label();
        self.a.op2(Op2::Clz, s, mx);
        self.a.add_i(Op3::Sub, s, s, 11);
        self.a.op3(Op3::Lsl, mx, mx, s);
        self.a.op3(Op3::Subs, ey, ey, s);
        self.a.jcc(Cc::Le, low);
        self.a.add_i(Op3::Sub, ey, ey, 1);
        self.a.op3_shift(Op3::Add, mx, mx, ey, Bit::Shl, 52);
        self.a.jmp(small);
        self.a.bind(low);
        self.a.imm(t, 1);
        self.a.op3(Op3::Sub, t, t, ey);
        self.a.op3(Op3::Lsr, mx, mx, t);
        self.a.bind(small);
        // Büyüklük mx'te; işaret bölünenindir.
        self.a.cbz(mx, false, zero);
        self.a.bit_i(Op3::And, t, x, 1 << 63);
        self.a.op3(Op3::Orr, mx, mx, t);
        self.a.mov(D0, mx);
        self.a.op3(Op3::Eor, t, x, y);
        self.cmp_k(t, 0);
        self.a.jcc(Cc::Ge, same);
        self.a.op3(Op3::FAdd, D0, D0, D1);
        self.a.bind(same);
        self.a.ret();
        self.a.bind(zero);
        self.a.bit_i(Op3::And, t, y, 1 << 63);
        self.a.mov(D0, t);
        self.a.jmp(done);
        self.a.bind(nan);
        self.a.op3(Op3::FMul, D0, D0, D1);
        self.a.op3(Op3::FDiv, D0, D0, D0);
        self.a.bind(done);
        self.a.ret();
    }

    /// Çerçevenin dönüş adresinin çizelgedeki satırı x3'e, metninin adresi x1'e, kodun başı x4'e; yoksa `end`.
    fn find_row(&mut self, end: Label) {
        let (find, hit) = (self.a.label(), self.a.label());
        self.a.load(T[0], FP, 8, FAR);
        self.a.lea(T[4], self.rt.base);
        self.a.op3(Op3::Sub, T[0], T[0], T[4]);
        self.a.lea(T[3], self.rt.table);
        self.a.bind(find);
        self.a.mem(W::W, false, T[1], T[3], 4, FAR);
        self.a.cbz(T[1], false, end);
        self.a.mem(W::W, false, T[2], T[3], 0, FAR);
        self.a.op3(Op3::Subs, ZR, T[2], T[0]);
        self.a.jcc(Cc::E, hit);
        self.a.add_i(Op3::Add, T[3], T[3], 8);
        self.a.jmp(find);
        self.a.bind(hit);
        self.a.op3(Op3::Add, T[1], T[1], T[4]);
    }

    /// x1'deki metni yazar.
    fn write_text(&mut self) {
        self.a.mem_post(W::X, false, T[2], T[1], 8);
        self.a.call(self.rt.write);
    }

    fn traces(&mut self) {
        // trace: x29 zincirini izler, her dönüş adresinin satırını yazar (sanal makine gibi en çok 51 satır).
        self.a.bind(self.rt.trace);
        self.a.imm(KEEP, 50);
        let frame = self.a.here();
        self.find_row(self.rt.die);
        self.write_text();
        self.a.load(FP, FP, 0, FAR);
        self.a.add_i(Op3::Subs, KEEP, KEEP, 1);
        self.a.jcc(Cc::Ne, frame);
        self.a.jmp(self.rt.die);
        for (l, msg) in [(self.rt.nomem, "bellek yetmedi"), (self.rt.deep, "iç içe geçmiş değer çok derin")] {
            self.a.bind(l);
            if self.p.tasks.is_some() {
                // Süreç bitiyor: görevin yarım çıktısı atılır, ileti doğrudan yazılır.
                let main = self.a.label();
                self.in_task(false, main);
                self.store_bss_i(POS, 0);
                self.store_bss_i(HEAP + 8 * IN_TASK, 0);
                self.a.bind(main);
            }
            self.a.imm(T[0], 1);
            self.a.call(self.rt.flush);
            let t = self.lit(format!("panik: {msg}\n"));
            self.write(&[t], &[]);
            self.a.jmp(self.rt.die);
        }
        self.a.bind(self.rt.die);
        self.a.imm(T[0], 2);
        self.a.call(self.rt.flush);
        if let Some(net) = self.p.net {
            self.a.call(self.funcs[net]);
        }
        self.a.imm(T[0], 101);
        self.syscall(Nr::ExitGroup);
        if let Some((_, die)) = self.p.tasks {
            self.task_panic_end(die);
        }
    }

    /// Görevde panik: ileti " (f, satır 3 ← g, satır 9)" ile biter, görevin görevleri beklenir, iş parçacığı kapanır.
    fn task_panic_end(&mut self, die: usize) {
        self.a.bind(self.rt.trace_task);
        self.a.imm(KEEP, 7);
        let (frame, end) = (self.a.here(), self.a.label());
        self.find_row(end);
        self.a.lea(T[1], self.rt.table);
        self.a.op3(Op3::Sub, T[3], T[3], T[1]);
        self.a.lea(T[1], self.rt.short);
        self.a.mem_x(W::X, false, T[1], T[1], T[3], false);
        // Sarmalayıcının satırı yoktur: yığının sonu.
        self.a.cbz(T[1], false, end);
        self.a.op3(Op3::Add, T[1], T[1], T[4]);
        self.write_text();
        self.a.load(FP, FP, 0, FAR);
        self.a.add_i(Op3::Subs, KEEP, KEEP, 1);
        self.a.jcc(Cc::Ne, frame);
        self.a.bind(end);
        let t = self.lit(")");
        self.write(&[t], &[]);
        self.a.call(self.rt.flush);
        if let Some(net) = self.p.net {
            self.a.call(self.funcs[net]);
        }
        self.a.call(self.funcs[die]);
        self.a.imm(T[0], 0);
        self.syscall(Nr::Exit);
    }

    /// Görevdeyse (`yes`) ya da değilse `l`ye atlar.
    fn in_task(&mut self, yes: bool, l: Label) {
        self.load_bss(T6, HEAP + 8 * IN_TASK);
        self.a.cbz(T6, yes, l);
    }

    // ---- işlenenler ----

    /// Sanal yazmacın yeri. Çerçeve x86-64'teki gibidir; x29'dan uzak yuvaya `sp`den ulaşılır (artı uzaklık tek komuta sığar).
    fn place(&self, r: u32) -> P {
        let v = self.index(r);
        match self.al.reg[v] {
            Some(r) => P::R(A(r.0)),
            None if r < self.params => P::M(FP, 16 + 8 * r as i32),
            None => {
                let off = 8 * (self.al.slot[v] as i32 - self.al.slots as i32 - self.al.saved.len() as i32);
                if off >= -256 { P::M(FP, off) } else { P::M(SP, off + self.frame) }
            }
        }
    }

    fn fetch(&mut self, r: A, p: P) {
        match p {
            P::R(q) => self.a.mov(r, q),
            P::M(b, o) => self.a.load(r, b, o, FAR),
        }
    }

    fn get(&mut self, r: A, v: V) {
        match v {
            V::R(x) => {
                let p = self.place(x);
                self.fetch(r, p);
            }
            V::K(k) if r.is_d() => self.fimm(r, k as u64),
            V::K(k) => self.a.imm(r, k),
        }
    }

    fn set(&mut self, d: u32, r: A) {
        match self.place(d) {
            P::R(q) => self.a.mov(q, r),
            P::M(b, o) => self.a.store(b, o, r, FAR),
        }
    }

    /// Değeri tutan yazmaç (genel ya da ondalık); bellekte ya da sabitse `r`ye alınır.
    fn reg_any(&mut self, r: A, v: V) -> A {
        if let V::R(x) = v
            && let P::R(q) = self.place(x)
        {
            return q;
        }
        self.get(r, v);
        r
    }

    /// Değeri tutan genel yazmaç; değilse `r`ye alınır.
    fn reg(&mut self, r: A, v: V) -> A {
        let q = self.reg_any(r, v);
        if q.is_d() {
            self.a.mov(r, q);
            return r;
        }
        q
    }

    /// Üç yazmaçlı komutun işleneni: sıfır için yazmaç gerekmez.
    fn src(&mut self, r: A, v: V) -> A {
        if v == V::K(0) { ZR } else { self.reg(r, v) }
    }

    fn freg(&mut self, r: A, v: V) -> A {
        let q = self.reg_any(r, v);
        if q.is_d() {
            return q;
        }
        self.a.mov(r, q);
        r
    }

    fn dst_any(&self, d: u32, r: A) -> A {
        if let P::R(q) = self.place(d) { q } else { r }
    }

    /// Sonucun kurulacağı genel yazmaç: hedefin kendisi ya da `r`.
    fn dst(&self, d: u32, r: A) -> A {
        let q = self.dst_any(d, r);
        if q.is_d() { r } else { q }
    }

    fn fdst(&self, d: u32, r: A) -> A {
        let q = self.dst_any(d, r);
        if q.is_d() { q } else { r }
    }

    /// `v` yazmaç `r`de mi duruyor?
    fn holds(&self, v: V, r: A) -> bool {
        matches!(v, V::R(q) if self.place(q) == P::R(r))
    }

    fn fimm(&mut self, r: A, bits: u64) {
        if bits == 0 {
            return self.a.fzero(r);
        }
        if self.a.fmov_i(r, bits) {
            return;
        }
        // Yalnız üst 16 biti dolu sabit iki kısa komuttur; ötekiler bellekten.
        if bits << 16 == 0 {
            self.a.imm(T6, bits as i64);
            return self.a.mov(r, T6);
        }
        let l = match self.nums.iter().find(|(v, _)| *v == bits) {
            Some((_, l)) => *l,
            None => {
                let l = self.a.label();
                self.nums.push((bits, l));
                l
            }
        };
        self.a.load_l(r, l, FAR);
    }

    // ---- karşılaştırma ----

    fn cmp_k(&mut self, r: A, k: i64) {
        let (op, m) = if k < 0 { (Op3::Adds, k.unsigned_abs()) } else { (Op3::Subs, k as u64) };
        if !u32::try_from(m).is_ok_and(|m| self.a.add_i(op, ZR, r, m)) {
            debug_assert!(r != T6);
            self.a.imm(T6, k);
            self.a.op3(Op3::Subs, ZR, r, T6);
        }
    }

    /// Karşılaştırır; geçerli koşulu döndürür (işlenen sırası değişmiş olabilir).
    fn cmp(&mut self, cc: Cc, x: V, y: V) -> Cc {
        let (cc, x, y) = if matches!((x, y), (V::K(_), V::R(_))) { (cc.swap(), y, x) } else { (cc, x, y) };
        let a = self.reg(T[0], x);
        match y {
            V::K(k) => self.cmp_k(a, k),
            y => {
                let b = self.reg(T[1], y);
                self.a.op3(Op3::Subs, ZR, a, b);
            }
        }
        cc
    }

    /// Koşul doğruysa atlar.
    fn branch(&mut self, cc: Cc, x: V, y: V, l: Label) {
        let (x, y) = if matches!(x, V::K(_)) && matches!(cc, Cc::E | Cc::Ne) { (y, x) } else { (x, y) };
        if y == V::K(0) && matches!(cc, Cc::E | Cc::Ne) {
            let r = self.reg(T[0], x);
            return self.a.cbz(r, cc == Cc::Ne, l);
        }
        let cc = self.cmp(cc, x, y);
        self.a.jcc(cc, l);
    }

    /// `fcmp`ten sonraki koşul; SayıDeğil'de yalnız `Ne` doğrudur. Hepsinin tersi de `Cc::not` ile doğrudur.
    fn fcmp(&mut self, cc: FCc, x: V, y: V) -> Cc {
        let (x, y) = (self.freg(D0, x), self.freg(D1, y));
        self.a.fcmp(x, y);
        match cc {
            FCc::Lt => Cc::S,
            FCc::Le => Cc::Be,
            FCc::Eq => Cc::E,
            FCc::Ne => Cc::Ne,
        }
    }

    // ---- fonksiyonlar ----

    /// Soğuk panik kodunun yeri.
    fn fail(&mut self, text: Vec<Piece>, line: u32) -> Label {
        let at = self.a.label();
        self.cold.push(Cold { at, text, line, undo: None });
        at
    }

    fn overflow(&mut self, cc: Cc, what: &str, a: V, b: V, line: u32) {
        let text = self.overflow_text(what, a, b);
        let at = self.fail(text, line);
        self.a.jcc(cc, at);
    }

    fn function(&mut self, f: &Func, entry: Label) {
        (self.params, self.regs, self.frame) = (f.params, f.regs, frame_size(f, &self.al));
        let labels: Vec<Label> = (0..f.labels).map(|_| self.a.label()).collect();
        self.a.bind(entry);
        self.a.push2(FP, LR);
        self.a.mov_sp(FP, SP);
        self.add_k(SP, SP, -(self.frame as i64));
        self.saved(true);
        for (p, r) in self.al.load.clone() {
            self.a.load(A(r.0), FP, 16 + 8 * p as i32, FAR);
        }
        for (i, op) in f.code.iter().enumerate() {
            match (op, f.code.get(i + 1)) {
                (Op::Jmp(l), Some(Op::Label(m))) if l == m => {}
                _ => self.op(op, f, &labels),
            }
        }
        for c in std::mem::take(&mut self.cold) {
            self.a.bind(c.at);
            // Yardımcının bölmesi hiç başarısız olmaz (öğe boyu > 0); kaynak satırı da yoktur.
            if f.rt {
                self.a.jmp(self.rt.die);
            } else {
                self.panic(&c, f);
            }
        }
    }

    /// Korunan yazmaçları x29'un hemen altına saklar ya da geri yükler; aynı türden komşular çift gider.
    fn saved(&mut self, store: bool) {
        let regs: Vec<A> = self.al.saved.iter().map(|r| A(r.0)).collect();
        let mut i = 0;
        while i < regs.len() {
            let off = -8 * (i as i32 + 1);
            match regs.get(i + 1) {
                Some(next) if next.is_d() == regs[i].is_d() => {
                    self.a.pair(store, *next, regs[i], FP, off - 8);
                    i += 2;
                }
                _ => {
                    if store {
                        self.a.store(FP, off, regs[i], FAR);
                    } else {
                        self.a.load(regs[i], FP, off, FAR);
                    }
                    i += 1;
                }
            }
        }
    }

    /// Çağrı argümanları: çerçevenin altına, ikişer.
    fn args(&mut self, args: &[V]) {
        for (i, two) in args.chunks(2).enumerate() {
            let at = 16 * i as i32;
            let (a, b) = (self.arg(T[0], two[0]), two.get(1).map(|v| self.arg(T[1], *v)));
            match b {
                Some(b) if a.is_d() == b.is_d() && at < 512 => self.a.pair(true, a, b, SP, at),
                _ => {
                    self.a.store(SP, at, a, FAR);
                    b.iter().for_each(|b| self.a.store(SP, at + 8, *b, FAR));
                }
            }
        }
    }

    fn arg(&mut self, r: A, v: V) -> A {
        if v == V::K(0) { ZR } else { self.reg_any(r, v) }
    }

    /// Çağrıdan önce: argümanlar ve pay. `line` yoksa yardımcıdır: ek payı da kullanır.
    fn enter(&mut self, args: &[V], line: Option<u32>) {
        self.args(args);
        self.a.add_i(Op3::Subs, DEPTH, DEPTH, 1);
        match line {
            Some(line) => {
                let text = vec![self.lit(TOO_DEEP)];
                let at = self.fail(text, line);
                self.a.jcc(Cc::Lt, at);
            }
            None => {
                let more = self.helper_frames as i64;
                self.cmp_k(DEPTH, -more);
                self.a.jcc(Cc::Lt, self.rt.deep);
            }
        }
    }

    fn leave_call(&mut self) {
        self.a.add_i(Op3::Add, DEPTH, DEPTH, 1);
    }

    /// Küresel değer almış mı?
    fn ready(&mut self, g: u32, chk: Option<u32>) {
        let Some(line) = chk else { return };
        let name = &self.p.globals[g as usize].0;
        let msg = format!("'{name}' küresel değişkeni henüz değer almadı (tanımlandığı satır henüz çalışmadı)");
        let text = vec![self.lit(msg)];
        let at = self.fail(text, line);
        self.load_bss(T6, self.globals[g as usize]);
        self.a.cbz(T6, false, at);
    }

    /// `d = x ± y`, bayraklarla ya da bayraksız. Sabit tek komuta sığmazsa x1 kullanılır.
    fn add(&mut self, sub: bool, flags: bool, d: A, x: V, y: V) {
        let (x, y) = if !sub && matches!(x, V::K(_)) { (y, x) } else { (x, y) };
        let op = |sub: bool| match (sub, flags) {
            (false, false) => Op3::Add,
            (true, false) => Op3::Sub,
            (false, true) => Op3::Adds,
            (true, true) => Op3::Subs,
        };
        let a = self.reg(T[0], x);
        if let V::K(k) = y
            && k != i64::MIN
            && let Ok(m) = u32::try_from(k.unsigned_abs())
            && self.a.add_i(op(sub != (k < 0)), d, a, m)
        {
            return;
        }
        let b = self.src(T[1], y);
        self.a.op3(op(sub), d, a, b);
    }

    fn mul(&mut self, d: A, x: V, y: V) {
        let (x, y) = if matches!(x, V::K(_)) { (y, x) } else { (x, y) };
        if let V::K(k) = y
            && k > 0
        {
            let (n, a) = ((k as u64).trailing_zeros(), self.reg(T[0], x));
            if k as u64 == 1 << n {
                return self.a.shift_i(Bit::Shl, d, a, n);
            }
            // 2ⁿ + 1
            if (k as u64 - 1).is_power_of_two() {
                return self.a.op3_shift(Op3::Add, d, a, a, Bit::Shl, (k as u64 - 1).trailing_zeros());
            }
        }
        let (a, b) = (self.reg(T[0], x), self.src(T[1], y));
        self.a.op3(Op3::Mul, d, a, b);
    }

    /// Taşma denetimli toplama, çıkarma, çarpma; sonucun yazmacı ve taşmanın koşulu.
    fn checked(&mut self, b: Bin, r: A, x: V, y: V) -> Cc {
        if b == Bin::Mul {
            // Üst yarı, alt yarının işaretiyle dolu değilse sığmamıştır.
            let (p, q) = (self.reg(T[0], x), self.src(T[1], y));
            self.a.op3(Op3::Smulh, T[2], p, q);
            self.a.op3(Op3::Mul, r, p, q);
            self.a.op3_shift(Op3::Subs, ZR, T[2], r, Bit::Sar, 63);
            return Cc::Ne;
        }
        self.add(b == Bin::Sub, true, r, x, y);
        Cc::O
    }

    fn op(&mut self, op: &Op, f: &Func, labels: &[Label]) {
        match op {
            Op::Mov(d, V::K(0)) if matches!(self.place(*d), P::M(..)) => self.set(*d, ZR),
            Op::Mov(d, v) => {
                let r = self.dst_any(*d, T[0]);
                let r = self.reg_any(r, *v);
                self.set(*d, r);
            }
            Op::Str(d, k) => self.lea(*d, self.strs[*k as usize]),
            Op::Items(d, k) => self.lea(*d, self.tables[*k as usize]),
            Op::Desc(d, k) => {
                let r = self.dst(*d, T[0]);
                self.a.lea_bss(r, self.descs + super::uret::DESC * k);
                self.set(*d, r);
            }
            Op::FuncAddr(d, f) => self.lea(*d, self.funcs[*f]),
            Op::Chars(d) => self.lea(*d, self.rt.chars),
            Op::Powers(d) => self.lea(*d, self.rt.powers),
            Op::Table(d, t) => self.lea(*d, self.rt.tables[*t as usize]),
            Op::Bin(b @ (Bin::Div | Bin::Mod), d, x, y, line) => self.div(*b == Bin::Div, *d, *x, *y, *line),
            Op::Bin(b, d, x, y, line) => {
                let r = self.dst(*d, T[0]);
                let (at_x, at_y) = (self.holds(*x, r), self.holds(*y, r));
                // İletide işlenenler yazılır. Hedef bir işlenenin yazmacıysa toplama ve çıkarma yerinde yapılır, soğuk yol geri alır.
                let undo = match (b, at_x, at_y) {
                    (_, false, false) => None,
                    (Bin::Add, true, false) => Some((Bin::Sub, *d, V::R(*d), *y)),
                    (Bin::Add, false, true) => Some((Bin::Sub, *d, V::R(*d), *x)),
                    (Bin::Sub, true, false) => Some((Bin::Add, *d, V::R(*d), *y)),
                    (Bin::Sub, false, true) => Some((Bin::Sub, *d, *x, V::R(*d))),
                    _ => None,
                };
                let r = if (at_x || at_y) && undo.is_none() { T[0] } else { r };
                let cc = self.checked(*b, r, *x, *y);
                let what = match b {
                    Bin::Add => "toplama",
                    Bin::Sub => "çıkarma",
                    _ => "çarpma",
                };
                self.overflow(cc, what, *x, *y, *line);
                self.cold.last_mut().unwrap().undo = undo;
                self.set(*d, r);
            }
            Op::Try(b, d, x, y, l) => {
                let cc = self.checked(*b, T[0], *x, *y);
                self.a.jcc(cc, labels[*l as usize]);
                self.set(*d, T[0]);
            }
            Op::Neg(d, x, line) => {
                let a = self.reg(T[0], *x);
                self.a.op3(Op3::Subs, T[0], ZR, a);
                let text = vec![self.lit("tam sayı taşması: "), Piece::Int(*x), self.lit(" sayısının eksisi alınamaz")];
                let at = self.fail(text, *line);
                self.a.jcc(Cc::O, at);
                self.set(*d, T[0]);
            }
            Op::Not(d, x) => {
                let (a, r) = (self.reg(T[0], *x), self.dst(*d, T[0]));
                self.a.bit_i(Op3::Eor, r, a, 1);
                self.set(*d, r);
            }
            Op::Set(cc, d, x, y) => {
                let (cc, r) = (self.cmp(*cc, *x, *y), self.dst(*d, T[0]));
                self.a.cset(r, cc);
                self.set(*d, r);
            }
            Op::Label(l) => self.a.bind(labels[*l as usize]),
            Op::Jmp(l) => self.a.jmp(labels[*l as usize]),
            Op::Br(cc, x, y, l) => self.branch(*cc, *x, *y, labels[*l as usize]),
            Op::Call { f: to, args, d, err, line } => {
                self.enter(args, Some(*line));
                self.a.call(self.funcs[*to]);
                let ret = self.a.here();
                self.leave_call();
                self.stack_entry(ret, f, *line);
                self.set(*d, T[0]);
                if let Some(l) = err {
                    self.a.cbz(T[1], true, labels[*l as usize]);
                }
            }
            Op::CallPtr { code, args, d, line } => {
                self.enter(args, *line);
                let r = self.reg(T[0], *code);
                self.a.call_r(r);
                let ret = self.a.here();
                self.leave_call();
                if let Some(line) = line {
                    self.stack_entry(ret, f, *line);
                }
                self.set(*d, T[0]);
            }
            Op::Rt { f: to, args, d, d2 } => {
                self.enter(args, None);
                self.a.call(self.funcs[*to]);
                self.leave_call();
                self.set(*d, T[0]);
                if let Some(d) = d2 {
                    self.set(*d, T[1]);
                }
            }
            Op::Ret(v, ch) => {
                self.get(T[0], *v);
                self.get(T[1], *ch);
                self.saved(false);
                self.a.mov_sp(SP, FP);
                self.a.pop2(FP, LR);
                self.a.ret();
            }
            Op::GetGlobal(d, g, chk) => {
                self.ready(*g, *chk);
                let r = self.dst_any(*d, T[0]);
                self.load_bss(r, self.globals[*g as usize] + 8);
                self.set(*d, r);
            }
            Op::SetGlobal(g, v) => {
                let (r, at) = (self.arg(T[0], *v), self.globals[*g as usize]);
                self.store_bss(at + 8, r);
                self.store_bss_i(at, 1);
            }
            Op::GlobalAddr(d, g, chk) => {
                self.ready(*g, *chk);
                self.bss_to(*d, self.globals[*g as usize] + 8);
            }
            Op::GlobalReady(g) => self.store_bss_i(self.globals[*g as usize], 1),
            Op::HeapAddr(d) => self.bss_to(*d, HEAP),
            Op::SharedAddr(d) => {
                self.a.lea_bss(T[0], HEAP);
                self.set(*d, T[0]);
            }
            Op::Write(ps) => {
                self.write(ps, &[]);
                let skip = self.a.label();
                self.load_bss(T6, TTY);
                self.a.cbz(T6, false, skip);
                self.a.imm(T[0], 1);
                self.a.call(self.rt.flush);
                self.a.bind(skip);
            }
            Op::Panic(ps, line) => {
                let at = self.fail(ps.clone(), *line);
                self.a.jmp(at);
            }
            Op::PanicIf(cc, x, y, ps, line) => {
                let at = self.fail(ps.clone(), *line);
                self.branch(*cc, *x, *y, at);
            }
            Op::Addr(d, r) => {
                let P::M(b, o) = self.place(*r) else { unreachable!("iç hata: adresi alınan değer yazmaçta") };
                let r = self.dst(*d, T[0]);
                self.add_k(r, b, o as i64);
                self.set(*d, r);
            }
            Op::Param(d, i) => {
                let r = self.dst_any(*d, T[0]);
                self.a.load(r, FP, 16 + 8 * *i as i32, FAR);
                self.set(*d, r);
            }
            Op::Load(d, b, o) => {
                let (b, r) = (self.reg(T[1], *b), self.dst_any(*d, T[0]));
                self.a.load(r, b, *o, FAR);
                self.set(*d, r);
            }
            Op::LoadAcquire(d, a) => {
                let (a, r) = (self.reg(T[1], *a), self.dst(*d, T[0]));
                self.a.op2(Op2::Ldar, r, a);
                self.set(*d, r);
            }
            Op::Store(b, o, v) => {
                let (b, r) = (self.reg(T[1], *b), self.arg(T[0], *v));
                self.a.store(b, *o, r, FAR);
            }
            Op::Lea(d, b, i) => {
                let (b, i, r) = (self.reg(T[1], *b), self.reg(T[0], *i), self.dst(*d, T[0]));
                self.a.op3_shift(Op3::Add, r, b, i, Bit::Shl, 3);
                self.set(*d, r);
            }
            Op::LoadX(d, b, i) => {
                let (b, i, r) = (self.reg(T[1], *b), self.reg(T[0], *i), self.dst_any(*d, T[0]));
                self.a.mem_x(if r.is_d() { W::D } else { W::X }, false, r, b, i, true);
                self.set(*d, r);
            }
            Op::StoreX(b, i, v) => {
                let (b, i, r) = (self.reg(T[1], *b), self.reg(T[0], *i), self.arg(T[2], *v));
                self.a.mem_x(if r.is_d() { W::D } else { W::X }, true, r, b, i, true);
            }
            Op::Wrap(b, d, x, y) => {
                let r = self.dst(*d, T[0]);
                match b {
                    Bin::Mul => self.mul(r, *x, *y),
                    _ => self.add(*b == Bin::Sub, false, r, *x, *y),
                }
                self.set(*d, r);
            }
            Op::MoveMem(d, s, V::K(n @ 0..=8)) => {
                let (d, s) = (self.reg(T[0], *d), self.reg(T[1], *s));
                for i in (0..*n as i32).step_by(2) {
                    if i + 1 < *n as i32 {
                        self.a.pair(false, T[2], T[3], s, 8 * i);
                        self.a.pair(true, T[2], T[3], d, 8 * i);
                    } else {
                        self.a.load(T[2], s, 8 * i, FAR);
                        self.a.store(d, 8 * i, T[2], FAR);
                    }
                }
            }
            Op::MoveMem(d, s, n) => {
                self.get(T[0], *d);
                self.get(T[1], *s);
                self.get(T[2], *n);
                self.a.shift_i(Bit::Shl, T[2], T[2], 3);
                self.copy_words();
            }
            Op::MoveBytes(d, s, n) => {
                self.get(T[0], *d);
                self.get(T[1], *s);
                self.get(T[2], *n);
                self.copy_bytes();
            }
            // ⌈log2 x⌉, 1 için 1.
            Op::Class(d, x) => {
                let a = self.reg(T[0], *x);
                self.a.add_i(Op3::Sub, T[0], a, 1);
                self.a.bit_i(Op3::Orr, T[0], T[0], 1);
                self.a.op2(Op2::Clz, T[0], T[0]);
                self.a.imm(T[1], 64);
                self.a.op3(Op3::Sub, T[0], T[1], T[0]);
                self.set(*d, T[0]);
            }
            Op::Pow2(d, x) => {
                let (n, r) = (self.reg(T[1], *x), self.dst(*d, T[0]));
                self.a.imm(T[0], 1);
                self.a.op3(Op3::Lsl, r, T[0], n);
                self.set(*d, r);
            }
            Op::Mmap(d, n) => {
                self.get(T[1], *n);
                self.mmap(MAP);
                self.mapped(*d);
            }
            Op::Mremap(d, p, old, new) => {
                self.get(T[0], *p);
                self.get(T[1], *old);
                self.get(T[2], *new);
                self.a.imm(T[3], 1); // MREMAP_MAYMOVE
                self.syscall(Nr::Mremap);
                self.mapped(*d);
            }
            Op::Munmap(p, n) => {
                self.get(T[0], *p);
                self.get(T[1], *n);
                self.syscall(Nr::Munmap);
            }
            // Değerler x0–x5'te durmaz: sırayla yüklemek hiçbirini ezmez.
            Op::Syscall(d, n, args) => {
                args.iter().enumerate().for_each(|(i, v)| self.get(T[i], *v));
                self.a.imm(NR, n.arm());
                self.a.svc();
                self.set(*d, T[0]);
            }
            Op::Win(..) | Op::NoMem => unreachable!("iç hata: Windows işlemi"),
            Op::Flush => {
                self.a.imm(T[0], 1);
                self.a.call(self.rt.flush);
            }
            Op::TaskBlock(d) => {
                let size = self.stack + self.bss;
                self.a.imm(T[1], size);
                self.mmap(MAP | MAP_STACK);
                self.cmp_k(T[0], 0);
                self.a.jcc(Cc::Lt, self.rt.nomem);
                let at = self.stack + HEAP as i64;
                self.add_k(T[0], T[0], at);
                self.set(*d, T[0]);
            }
            Op::Spawn(d, to, at) => {
                // Yığın durumun hemen altındadır; yeni iş parçacığı yazmaçları devralır, yalnız `sp` ve x0 değişir.
                let at = self.reg(T[0], *at);
                self.add_k(T[1], at, -(HEAP as i64));
                self.add_k(T[2], at, 8 * TID as i64);
                self.a.mov(T[4], T[2]);
                self.a.imm(T[3], 0);
                self.a.imm(T[0], SPAWN);
                self.syscall(Nr::Clone);
                let parent = self.a.label();
                self.a.cbz(T[0], true, parent);
                self.a.add_i(Op3::Add, STATE, SP, MID);
                self.a.imm(FP, 0);
                self.a.imm(DEPTH, MAX_FRAMES as i64);
                self.a.call(self.funcs[*to]);
                self.a.imm(T[0], 0);
                self.syscall(Nr::Exit);
                self.a.bind(parent);
                self.set(*d, T[0]);
            }
            Op::Child(d, to, top, handle) => {
                self.get(T[1], *top);
                self.get(T[2], *handle);
                self.a.imm(T[3], 0);
                self.a.imm(T[4], 0);
                self.a.imm(T[0], CHILD_PROCESS);
                self.syscall(Nr::Clone);
                let parent = self.a.label();
                self.a.cbz(T[0], true, parent);
                self.a.imm(FP, 0);
                self.a.imm(DEPTH, MAX_FRAMES as i64);
                self.a.call(self.funcs[*to]);
                self.a.imm(T[0], 127);
                self.syscall(Nr::Exit);
                self.a.bind(parent);
                self.set(*d, T[0]);
            }
            Op::Xchg(d, a, v) => {
                let (a, v) = (self.reg(T[1], *a), self.src(T[2], *v));
                let again = self.a.here();
                self.a.op2(Op2::Ldaxr, T[0], a);
                self.a.stlxr(T[3], v, a);
                self.a.cbz(T[3], true, again);
                self.set(*d, T[0]);
            }
            Op::Cas(d, a, old, new) => {
                let (a, new, old) = (self.reg(T[1], *a), self.src(T[2], *new), self.src(T[4], *old));
                let (again, out) = (self.a.here(), self.a.label());
                self.a.op2(Op2::Ldaxr, T[0], a);
                self.a.op3(Op3::Subs, ZR, T[0], old);
                self.a.jcc(Cc::Ne, out);
                self.a.stlxr(T[3], new, a);
                self.a.cbz(T[3], true, again);
                self.a.bind(out);
                self.a.cset(T[0], Cc::E);
                self.set(*d, T[0]);
            }
            Op::FBin(FBin::Mod, d, x, y) => {
                self.get(D0, *x);
                self.get(D1, *y);
                self.a.call(self.rt.fmod);
                self.set(*d, D0);
            }
            Op::FBin(b, d, x, y) => {
                let op = match b {
                    FBin::Add => Op3::FAdd,
                    FBin::Sub => Op3::FSub,
                    FBin::Mul => Op3::FMul,
                    _ => Op3::FDiv,
                };
                let (x, y, r) = (self.freg(D0, *x), self.freg(D1, *y), self.fdst(*d, D0));
                self.a.op3(op, r, x, y);
                self.set(*d, r);
            }
            Op::FBr(cc, x, y, want, l) => {
                let c = self.fcmp(*cc, *x, *y);
                self.a.jcc(if *want { c } else { c.not() }, labels[*l as usize]);
            }
            Op::FSet(cc, d, x, y) => {
                let (c, r) = (self.fcmp(*cc, *x, *y), self.dst(*d, T[0]));
                self.a.cset(r, c);
                self.set(*d, r);
            }
            Op::FNeg(d, x) => self.fone(Op2::FNeg, *d, *x),
            Op::FAbs(d, x) => self.fone(Op2::FAbs, *d, *x),
            Op::FSqrt(d, x) => self.fone(Op2::FSqrt, *d, *x),
            Op::I2F(d, x) => {
                let (q, r) = (self.src(T[0], *x), self.fdst(*d, D0));
                self.a.op2(Op2::Scvtf, r, q);
                self.set(*d, r);
            }
            // Sığmayan değer ve SayıDeğil en küçük tamı verir (x86-64 komutunun kuralı); bu işlemci en yakın sınırı ve 0'ı verirdi.
            Op::F2I(d, x) => {
                let x = self.freg(D0, *x);
                self.fimm(D1, 2f64.powi(63).to_bits());
                self.a.op2(Op2::Fcvtzs, T[0], x);
                self.a.fcmp(x, D1);
                self.a.imm(T[1], i64::MIN);
                self.a.csel(T[0], T[1], T[0], Cc::Ae);
                self.set(*d, T[0]);
            }
            Op::Bit(b @ (Bit::And | Bit::Or | Bit::Xor), d, x, y) => {
                let op = match b {
                    Bit::And => Op3::And,
                    Bit::Or => Op3::Orr,
                    _ => Op3::Eor,
                };
                let (x, y) = if matches!(x, V::K(_)) { (*y, *x) } else { (*x, *y) };
                let (a, r) = (self.reg(T[0], x), self.dst(*d, T[0]));
                if !matches!(y, V::K(k) if self.a.bit_i(op, r, a, k as u64)) {
                    let q = self.src(T[1], y);
                    self.a.op3(op, r, a, q);
                }
                self.set(*d, r);
            }
            Op::Bit(b, d, x, V::K(n)) => {
                let (a, r) = (self.reg(T[0], *x), self.dst(*d, T[0]));
                self.a.shift_i(*b, r, a, *n as u32 & if *b == Bit::Ror32 { 31 } else { 63 });
                self.set(*d, r);
            }
            Op::Bit(b, d, x, n) => {
                let op = match b {
                    Bit::Shl => Op3::Lsl,
                    Bit::Shr => Op3::Lsr,
                    Bit::Sar => Op3::Asr,
                    Bit::Ror => Op3::Ror,
                    _ => Op3::RorW,
                };
                let (a, n, r) = (self.src(T[0], *x), self.reg(T[1], *n), self.dst(*d, T[0]));
                self.a.op3(op, r, a, n);
                self.set(*d, r);
            }
            Op::DivU(quot, d, x, y) => {
                let (a, b) = (self.src(T[0], *x), self.reg(T[1], *y));
                self.a.op3(Op3::Udiv, T[2], a, b);
                if !*quot {
                    self.a.madd(true, T[2], T[2], b, a);
                }
                self.set(*d, T[2]);
            }
            Op::MulHi(d, x, y) => {
                let (a, b, r) = (self.src(T[0], *x), self.src(T[1], *y), self.dst(*d, T[0]));
                self.a.op3(Op3::Umulh, r, a, b);
                self.set(*d, r);
            }
            Op::StoreB(b, o, v) => {
                let (b, r) = (self.reg(T[1], *b), self.src(T[0], *v));
                self.a.mem(W::B, true, r, b, *o, FAR);
            }
            Op::LoadB(d, b, o) => self.load_n(*d, *b, *o, Num::U8),
            Op::LoadN(d, b, o, n) => self.load_n(*d, *b, *o, *n),
            Op::StoreN(b, o, v, n) => {
                let (b, r) = (self.reg(T[1], *b), self.src(T[0], *v));
                self.a.mem(width(*n), true, r, b, *o, FAR);
            }
            // Donanım erişimleri yazıldığı sırada olur: sıralı komutlar.
            Op::DevLoad(d, b, n) => {
                let (b, r) = (self.reg(T[1], *b), self.dst(*d, T[0]));
                let (op, bits) = match n.bits() {
                    8 => (Op2::LdarB, 8),
                    16 => (Op2::LdarH, 16),
                    32 => (Op2::LdarW, 32),
                    _ => (Op2::Ldar, 64),
                };
                self.a.op2(op, r, b);
                if matches!(n, Num::I8 | Num::I16 | Num::I32) {
                    self.a.extend(r, r, bits, true);
                }
                self.set(*d, r);
            }
            Op::DevStore(b, v, n) => {
                let (b, r) = (self.reg(T[1], *b), self.src(T[0], *v));
                self.a.stlr(width(*n), r, b);
            }
            Op::PortIn(..) | Op::PortOut(..) => unreachable!("iç hata: giriş/çıkış kapısı yalnız x86-64 çekirdeğinde"),
            Op::Bswap(d, v) => {
                let (a, r) = (self.src(T[0], *v), self.dst(*d, T[0]));
                self.a.op2(Op2::Rev, r, a);
                self.set(*d, r);
            }
            Op::Exit(v) => {
                self.get(KEEP, *v);
                self.a.jmp(self.rt.exit);
            }
        }
    }

    fn lea(&mut self, d: u32, l: Label) {
        let r = self.dst(d, T[0]);
        self.a.lea(r, l);
        self.set(d, r);
    }

    fn bss_to(&mut self, d: u32, at: u32) {
        let r = self.dst(d, T[0]);
        self.lea_bss(r, at);
        self.set(d, r);
    }

    fn fone(&mut self, op: Op2, d: u32, x: V) {
        let (q, r) = (self.freg(D0, x), self.fdst(d, D0));
        self.a.op2(op, r, q);
        self.set(d, r);
    }

    fn load_n(&mut self, d: u32, b: V, o: i32, n: Num) {
        let (b, r) = (self.reg(T[1], b), self.dst(d, T[0]));
        self.a.mem(width(n), false, r, b, o, FAR);
        self.set(d, r);
    }

    /// Yeni eşlenen bellek x0'da; eksiyse bellek yetmemiştir.
    fn mapped(&mut self, d: u32) {
        self.cmp_k(T[0], 0);
        self.a.jcc(Cc::Lt, self.rt.nomem);
        self.set(d, T[0]);
    }

    /// x1 → x0, x2 bayt; ileri doğru, on altışar. Aralıklar ayrıktır ya da hedef kaynağın gerisindedir: okunmamış bayt ezilmez.
    fn copy_words(&mut self) {
        let (top, tail, done) = (self.a.label(), self.a.label(), self.a.label());
        self.a.bind(top);
        self.a.add_i(Op3::Subs, T[2], T[2], 16);
        self.a.jcc(Cc::Lt, tail);
        self.a.pair(false, T[3], T[4], T[1], 0);
        self.a.add_i(Op3::Add, T[1], T[1], 16);
        self.a.pair(true, T[3], T[4], T[0], 0);
        self.a.add_i(Op3::Add, T[0], T[0], 16);
        self.a.jmp(top);
        self.a.bind(tail);
        self.a.add_i(Op3::Adds, T[2], T[2], 8);
        self.a.jcc(Cc::Lt, done);
        self.a.mem_post(W::X, false, T[3], T[1], 8);
        self.a.mem_post(W::X, true, T[3], T[0], 8);
        self.a.add_i(Op3::Sub, T[2], T[2], 8);
        self.a.bind(done);
    }

    /// Aynısı, boy sekizin katı olmayabilir. `copy_words` sonunda x2, kalan bayt − 8'dir.
    fn copy_bytes(&mut self) {
        self.copy_words();
        let (top, done) = (self.a.label(), self.a.label());
        self.a.bind(top);
        self.a.add_i(Op3::Subs, T[2], T[2], 1);
        self.cmp_k(T[2], -8);
        self.a.jcc(Cc::Lt, done);
        self.a.mem_post(W::B, false, T[3], T[1], 1);
        self.a.mem_post(W::B, true, T[3], T[0], 1);
        self.a.jmp(top);
        self.a.bind(done);
    }

    /// Artı sabite taban bölme: x86-64 üreticisindeki `div_const` ile aynı hesap.
    fn div_const(&mut self, quot: bool, d: u32, x: V, k: i64) {
        let a = self.reg(T[0], x);
        let l = 64 - (k as u64 - 1).leading_zeros();
        let r = self.dst(d, T[0]);
        if k & (k - 1) == 0 {
            if quot {
                self.a.shift_i(Bit::Sar, r, a, l);
            } else if k == 1 {
                self.a.imm(r, 0);
            } else {
                self.a.bit_i(Op3::And, r, a, k as u64 - 1);
            }
            return self.set(d, r);
        }
        let m = (1u128 << (63 + l)).div_ceil(k as u128) as u64;
        let (s, q) = (T[1], T[2]);
        self.a.shift_i(Bit::Sar, s, a, 63);
        self.a.op3(Op3::Eor, q, a, s);
        self.a.imm(T[3], m as i64);
        self.a.op3(Op3::Umulh, q, q, T[3]);
        // q = (q >> l−1) ^ s
        self.a.op3_shift(Op3::Eor, q, s, q, Bit::Shr, l - 1);
        if quot {
            return self.set(d, q);
        }
        self.a.imm(T[3], k);
        self.a.madd(true, r, q, T[3], a);
        self.set(d, r);
    }

    /// Taban bölme ve bölenin işaretini alan kalan (sanal makinedeki `DivI`, `ModI`). Bölme komutu burada kesme üretmez.
    fn div(&mut self, quot: bool, d: u32, x: V, y: V, line: u32) {
        if let V::K(k @ 1..) = y {
            return self.div_const(quot, d, x, k);
        }
        let (a, b) = (self.reg(T[0], x), self.reg(T[1], y));
        if !matches!(y, V::K(k) if k != 0) {
            let text = if quot {
                vec![self.lit("sıfıra bölme: "), Piece::Int(x), self.lit(" / 0")]
            } else {
                vec![self.lit("sıfıra bölme (kalan): "), Piece::Int(x), self.lit(" % 0")]
            };
            let at = self.fail(text, line);
            self.a.cbz(b, false, at);
        }
        let (q, r, t) = (T[2], T[3], T[4]);
        self.a.op3(Op3::Sdiv, q, a, b);
        self.a.madd(true, r, q, b, a);
        // Kalan sıfır değilse ve bölenle işareti farklıysa düzeltilir: t < 0 ⇔ işaretler farklı.
        self.a.op3(Op3::Eor, t, r, b);
        let skip = self.a.label();
        if quot {
            // Tek taşma: en küçük tam / −1; bölüm en küçük tam çıkar.
            if !matches!(y, V::K(k) if k != -1) {
                let (ok, text) =
                    (self.a.label(), vec![self.lit("tam sayı taşması (bölme): "), Piece::Int(x), self.lit(" / "), Piece::Int(y)]);
                self.cmp_k(b, -1);
                self.a.jcc(Cc::Ne, ok);
                self.a.op3(Op3::Subs, ZR, ZR, a);
                let at = self.fail(text, line);
                self.a.jcc(Cc::O, at);
                self.a.bind(ok);
            }
            self.a.cbz(r, false, skip);
            // t'nin işaret biti çıkarılır.
            self.a.op3_shift(Op3::Sub, q, q, t, Bit::Shr, 63);
            self.a.bind(skip);
            return self.set(d, q);
        }
        self.a.cbz(r, false, skip);
        self.a.op3(Op3::Add, q, r, b);
        self.cmp_k(t, 0);
        self.a.csel(r, q, r, Cc::Lt);
        self.a.bind(skip);
        self.set(d, r);
    }

    /// `at`: parçaların değerleri (varsa) bu yerlerden okunur; soğuk yolda yazmaçlar çıktı kodunca bozulmadan saklanmıştır.
    fn write(&mut self, ps: &[Piece], at: &[Option<P>]) {
        for (i, p) in ps.iter().enumerate() {
            let at = at.get(i).copied().flatten();
            let fetch = |g: &mut Self, r: A, v: V| match at {
                Some(p) => g.fetch(r, p),
                None => g.get(r, v),
            };
            match p {
                Piece::Lit(k) => {
                    self.a.lea(T[1], self.strs[*k as usize]);
                    self.write_text();
                }
                Piece::Int(v) => {
                    fetch(self, T[0], *v);
                    self.a.call(self.rt.int);
                }
                Piece::Float(v, f) | Piece::Nat(v, f) => {
                    fetch(self, T[0], *v);
                    self.lea_bss(T[1], HEAP + 8 * TEXT);
                    self.a.push2(T[0], T[1]);
                    self.a.call(self.funcs[*f]);
                    self.a.add_i(Op3::Add, SP, SP, 16);
                    self.a.mov(T[1], T[0]);
                    self.write_text();
                }
                Piece::Str(v) => {
                    fetch(self, T[1], *v);
                    self.write_text();
                }
                Piece::Bool(v) => {
                    fetch(self, T[0], *v);
                    let (t, y) = (self.text("doğru".into()), self.text("yanlış".into()));
                    self.a.lea(T[1], self.strs[t as usize]);
                    self.a.lea(T[2], self.strs[y as usize]);
                    self.cmp_k(T[0], 0);
                    self.a.csel(T[1], T[1], T[2], Cc::Ne);
                    self.write_text();
                }
            }
        }
    }

    /// Sanal makineninkiyle aynı ileti: başlık, kaynak satırı, çağrı yığını.
    fn panic(&mut self, c: &Cold, f: &Func) {
        let tail = self.panic_tail(c, f);
        if let Some((op, d, x, y)) = c.undo {
            let r = self.dst(d, T[0]);
            let (a, b) = (self.src(T[0], x), self.src(T[1], y));
            self.a.op3(if op == Bin::Add { Op3::Add } else { Op3::Sub }, r, a, b);
        }
        // Çıktı kodu yazmaçları bozar: iletideki değerler (yuvadakiler de: `sp` kayacak) önce yığına alınır.
        let vals: Vec<Option<V>> = c
            .text
            .iter()
            .map(|p| match p {
                Piece::Int(v) | Piece::Str(v) | Piece::Bool(v) | Piece::Float(v, _) | Piece::Nat(v, _) => Some(*v),
                Piece::Lit(_) => None,
            })
            .collect();
        let size = (8 * vals.iter().flatten().count() as i32 + 15) & !15;
        let mut at = Vec::new();
        let mut off = -size;
        // `sp` en son kayar: yuvaların `sp`ye göre yeri değişmesin. Bu arada kesme (sinyal) yoktur; program hiç sinyal yakalamaz.
        for v in &vals {
            at.push(v.map(|v| {
                let r = self.arg(T[0], v);
                self.a.store(SP, off, r, FAR);
                off += 8;
                P::M(SP, off - 8 + size)
            }));
        }
        if size > 0 {
            self.a.add_i(Op3::Sub, SP, SP, size as u32);
        }
        self.a.imm(T[0], 1);
        self.a.call(self.rt.flush);
        self.store_bss_i(FAILED, 1);
        // Ana program görevde çalışmaz.
        let task = self.p.tasks.is_some() && !f.is_main;
        let head = self.lit("panik: ");
        let (silent, inside) = (self.a.label(), self.a.label());
        if task {
            self.in_task(true, silent);
        }
        self.write(&[head], &[]);
        self.a.bind(silent);
        self.write(&c.text, &at);
        if task {
            self.in_task(true, inside);
        }
        let tail = self.lit(tail);
        self.write(&[tail], &[]);
        self.a.jmp(if f.is_main { self.rt.die } else { self.rt.trace });
        self.a.bind(inside);
        if task {
            let own = self.lit(format!(" ({}", self.short_line(f, c.line).trim_start_matches(" ← ")));
            self.write(&[own], &[]);
            self.a.jmp(self.rt.trace_task);
        }
    }
}
