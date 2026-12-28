//! Yalıtılmış görevler (`başlat`, öneri 007).
//!
//! Her görev kendi sanal makinesinde ve yığınında, ayrı iş parçacığında çalışır. Argümanlar, dokunulan
//! sabitler ve sonuç tipe göre derin kopyalanır (değerler tip taşımaz: `tam` ile tutamaç ayırt edilemez).

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

use crate::bellek::*;
use crate::komut::{RtTy, TyId};
use crate::ortam::Thread;
use crate::uretici::Program;
use crate::vm::{Fault, Vm};

/// Bir `başlat` yerinin çalışma anı bilgisi (anahtar: üretilen sarmalayıcı fonksiyon).
#[derive(Clone, Debug, Default)]
pub struct TaskInfo {
    pub name: String,
    pub caps: Vec<TyId>,
    pub ret: TyId,
    /// Görevin dokunduğu `sabit` küreseller.
    pub consts: Vec<(u32, TyId)>,
}

/// İş parçacığına taşınan sanal makine.
struct Moved(Box<Vm>);
// SAFETY: Vm bütünüyle taşınır, iki iş parçacığı aynı anda göremez. Yığınındaki atomik olmayan sayaçlar (`StrData`)
// yalnız kendi nesnelerini gösterir: görev VM'ine değer yalnız `transfer` ile (yeni nesne olarak) girer. Programın
// paylaşılan parçaları `Arc`tır; çıktı hedefi `Shared` da öyle.
unsafe impl Send for Moved {}

impl Moved {
    fn run(mut self, f: Val) -> (Moved, Result<Val, String>) {
        let r = self.0.call_value(f, &[]);
        let r = r.map_err(|e| match e {
            Fault::Panic(h) | Fault::Fail(h) | Fault::Unhandled(h) => {
                // Görevin kendi çağrı yığını (en son çağrı önce); üretilen sarmalayıcılar gösterilmez.
                let own = self.0.last_trace.iter().take(8).filter(|t| t.func != "<görev>" && t.line != 0);
                let at: Vec<String> = own.map(|t| format!("{}, satır {}", t.func, t.line)).collect();
                format!("{} ({})", self.0.error_message(h), at.join(" ← "))
            }
            Fault::Exit(_) => "görev içinde 'çık' kullanılamaz".into(),
        });
        if r.is_err() {
            self.0.net.fail_pending();
        }
        join_all(&mut self.0);
        self.0.flush();
        (self, r)
    }
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

enum State {
    Running(Thread<(Moved, Result<Val, String>)>),
    /// Bitti; sonuç görevin kendi yığınında durur, her okumada kopyalanır.
    Done(Box<Vm>, Val),
    Failed,
}

struct Task {
    state: State,
    out: Shared,
    info: TaskInfo,
}

#[derive(Default)]
pub struct Tasks {
    slots: Vec<Option<Task>>,
    free: Vec<usize>,
    /// Bitmiş görevlerin yeniden kullanılacak makineleri.
    pool: Vec<Box<Vm>>,
}

/// Havuzda en çok bu kadar makine, her birinde en çok bu kadar nesne tutulur.
const POOL: usize = 16;
const POOL_OBJECTS: usize = 10_000;

/// `v` değerini `from` yığınından `to` yığınına kopyalar. Özyinelemesizdir: milyon halkalı liste de geçer.
fn transfer(p: &Program, from: &Heap, to: &mut Heap, v: Val, t: TyId, seen: &mut HashMap<Val, Val>) -> Val {
    let mut todo = Vec::new();
    let r = shell(p, from, to, v, t, seen, &mut todo);
    while let Some((old, new, t)) = todo.pop() {
        let mut go = |to: &mut Heap, x: Val, t: TyId| shell(p, from, to, x, t, seen, &mut todo);
        match (from.get(old), p.types[t as usize]) {
            (Obj::Array(a), RtTy::Array(e)) => {
                let b = a.iter().map(|x| go(to, *x, e)).collect();
                *to.get_mut(new) = Obj::Array(b);
            }
            (Obj::Map(m), RtTy::Map(_, vt)) => {
                let xs: Vec<Val> = m.entries.iter().flatten().map(|(_, x)| go(to, *x, vt)).collect();
                let Obj::Map(n) = to.get_mut(new) else { unreachable!() };
                n.entries.iter_mut().flatten().zip(xs).for_each(|(e, x)| e.1 = x);
            }
            (o, _) => {
                let (old, ts) = parts(p, o).expect("iç hata: içi doldurulmayan değer");
                let xs: Box<[Val]> = old.iter().zip(ts).map(|(x, (_, t))| go(to, *x, *t)).collect();
                let (Obj::Struct { fields, .. } | Obj::Variant { fields, .. }) = to.get_mut(new) else { unreachable!() };
                *fields = xs;
            }
        }
    }
    r
}

/// Yapının ya da çeşidin alanları ve tipleri.
fn parts<'a>(p: &'a Program, o: &'a Obj) -> Option<(&'a [Val], &'a [(String, TyId)])> {
    match o {
        Obj::Struct { ty, fields } => Some((fields, &p.structs[*ty as usize].fields)),
        Obj::Variant { enum_id, tag, fields } => Some((fields, &p.enums[*enum_id as usize].variants[*tag as usize].fields)),
        _ => None,
    }
}

/// Değerin kendisi; içinde tutamaç varsa öğeleri şimdilik eskidir ve (eski, yeni, tip) `todo`ya girer.
fn shell(
    p: &Program,
    from: &Heap,
    to: &mut Heap,
    v: Val,
    mut t: TyId,
    seen: &mut HashMap<Val, Val>,
    todo: &mut Vec<(Val, Val, TyId)>,
) -> Val {
    if !p.types[t as usize].is_handle() || v == NIL {
        return v;
    }
    let obj = from.get(v);
    if let (Obj::Array(_) | Obj::Map(_), RtTy::Optional(x)) = (obj, p.types[t as usize]) {
        t = x;
    }
    let handle = |t: TyId| p.types[t as usize].is_handle();
    let nested = match p.types[t as usize] {
        RtTy::Array(e) => handle(e),
        RtTy::Map(_, x) => handle(x),
        _ => parts(p, obj).is_some_and(|(_, ts)| ts.iter().any(|(_, t)| handle(*t))),
    };
    // Paylaşılan alt değer (ör. aynı satırın iki yerde durması) bir kez kopyalanır; yoksa boy üstel büyüyebilir.
    // Çeşit değeri değişmez, bu yüzden paylaşılsa da işaretlenmez: içinde tutamaç taşıyanın hepsi kaydedilir.
    let shared = from.is_shared(v);
    let keep = shared || nested && matches!(obj, Obj::Variant { .. });
    if keep && let Some(n) = seen.get(&v) {
        return *n;
    }
    let new = match obj {
        Obj::Str(_) => to.new_str(from.str(v).to_string()),
        Obj::Array(a) => to.alloc(Obj::Array(a.clone())),
        Obj::Map(m) => {
            let mut n = MapObj::new(m.str_keys());
            n.nat = m.nat;
            for (k, x) in m.entries.iter().flatten() {
                if m.str_keys() {
                    let k = from.str(*k);
                    n.insert_str(k, to.new_str(k.to_string()), *x);
                } else {
                    n.insert_int(*k as i64, *x);
                }
            }
            to.alloc(Obj::Map(Box::new(n)))
        }
        Obj::Struct { ty, fields } => to.alloc(Obj::Struct { ty: *ty, fields: fields.clone() }),
        Obj::Variant { enum_id, tag, fields } => to.alloc(Obj::Variant { enum_id: *enum_id, tag: *tag, fields: fields.clone() }),
        Obj::Boxed(x) => to.alloc(Obj::Boxed(*x)),
        o => panic!("iç hata: görev sınırından geçemeyen değer ({o:?})"),
    };
    if nested {
        todo.push((v, new, t));
    }
    if shared {
        to.share(new);
    }
    if keep {
        seen.insert(v, new);
    }
    new
}

pub fn start(vm: &mut Vm, f: Val) -> Result<Val, Fault> {
    let Obj::Closure { func, captures } = vm.heap.get(f) else { return Err(vm.error("iç hata: görev fonksiyonu bekleniyordu".into())) };
    let (func, captures) = (*func, captures.clone());
    let info = vm.prog.tasks[&func].clone();
    let out = Shared::default();
    let sink = Box::new(out.clone());
    // Etkileşimli kabukta program büyür: eski programla kurulmuş makine kullanılamaz.
    let same = |t: &Box<Vm>| t.prog.chunks.len() == vm.prog.chunks.len();
    let mut t = match vm.tasks.pool.pop().filter(same) {
        Some(mut t) => {
            t.reset_for_task(sink);
            t
        }
        None => {
            let mut t = Box::new(Vm::new(sink));
            t.prog = vm.prog.clone();
            t.prog.loaded = 0;
            t.load();
            t
        }
    };
    t.start_time = vm.start_time;
    t.args = vm.args.clone();
    // Üreteç ana akıştan ayrılır: başlatma sırası aynıysa sayılar da aynıdır.
    vm.rng = vm.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    t.rng = (vm.rng ^ (vm.rng >> 31)) | 1;
    let mut seen = HashMap::new();
    for (g, ty) in &info.consts {
        let Some(v) = vm.global_value(*g) else {
            let n = vm.prog.globals[*g as usize].clone();
            return Err(vm.error(format!("görev '{}' henüz tanımlanmamış '{n}' sabitini kullanıyor", info.name)));
        };
        let v = transfer(&vm.prog, &vm.heap, &mut t.heap, v, *ty, &mut seen);
        t.set_global_value(*g, v);
    }
    let caps = captures.iter().zip(&info.caps).map(|(v, ty)| transfer(&vm.prog, &vm.heap, &mut t.heap, *v, *ty, &mut seen)).collect();
    let nf = t.heap.alloc(Obj::Closure { func, captures: caps });
    let moved = Moved(t);
    let h = Thread::spawn(move || moved.run(nf));
    let h = match h {
        Ok(h) => h,
        Err(e) => return Err(vm.error(format!("görev başlatılamadı: {}", crate::hata::io_hata(&e)))),
    };
    let task = Some(Task { state: State::Running(h), out, info });
    let id = match vm.tasks.free.pop() {
        Some(i) => {
            vm.tasks.slots[i] = task;
            i
        }
        None => {
            vm.tasks.slots.push(task);
            vm.tasks.slots.len() - 1
        }
    };
    Ok(id as Val)
}

/// Görevi bekler; çıktısı başlatanın çıktısına bu anda eklenir. Görev paniği başlatana panik olarak geçer.
fn wait(vm: &mut Vm, id: usize) -> Result<(), Fault> {
    let Some(t) = vm.tasks.slots[id].as_mut() else { return Err(vm.error("iç hata: görev kapanmış".into())) };
    if !matches!(t.state, State::Running(_)) {
        return Ok(());
    }
    let State::Running(h) = std::mem::replace(&mut t.state, State::Failed) else { unreachable!() };
    let r = h.join();
    let text = std::mem::take(&mut *t.out.0.lock().unwrap());
    let name = t.info.name.clone();
    let err = match r {
        Some((Moved(tv), Ok(v))) => {
            t.state = State::Done(tv, v);
            None
        }
        Some((_, Err(m))) => Some(m),
        None => Some("iç hata".into()),
    };
    vm.write_out(&String::from_utf8_lossy(&text), false);
    match err {
        None => Ok(()),
        Some(m) => Err(vm.error(format!("görev '{name}': {m}"))),
    }
}

pub fn result(vm: &mut Vm, id: usize) -> Result<Val, Fault> {
    wait(vm, id)?;
    let Some(Task { state: State::Done(tv, v), info, .. }) = &vm.tasks.slots[id] else {
        return Err(vm.error("iç hata: görev sonucu yok".into()));
    };
    Ok(transfer(&vm.prog, &tv.heap, &mut vm.heap, *v, info.ret, &mut HashMap::new()))
}

/// Başlatanı panikle biten görevler: süreç sürüyorsa (görev içi panik, test) bitmeleri beklenir, hiçbir görev başlatanından
/// uzun yaşamaz. Sonuçları ve çıktıları atılır.
pub fn join_all(vm: &mut Vm) {
    for t in std::mem::take(&mut vm.tasks.slots).into_iter().flatten() {
        if let State::Running(h) = t.state {
            let _ = h.join();
        }
    }
    vm.tasks.free.clear();
}

/// Blok sonu: görev beklenir ve kapatılır.
pub fn close(vm: &mut Vm, id: usize) -> Result<Val, Fault> {
    let r = wait(vm, id);
    if let Some(Task { state: State::Done(t, _), .. }) = vm.tasks.slots[id].take()
        && vm.tasks.pool.len() < POOL
        && t.heap.live_objects() < POOL_OBJECTS
    {
        vm.tasks.pool.push(t);
    }
    vm.tasks.free.push(id);
    r.map(|_| 0)
}
