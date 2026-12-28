//! Yerleşik fonksiyonların uygulamaları.
//!
//! Argümanlar `base` konumundan başlayan yazmaçlardadır. `ty` ilk argümanın
//! çalışma anı tipidir (genel yöntemler öğe tipini buradan öğrenir).
//! Geri çağrı yapan yöntemler ara sonuçlarını `temp_roots` ile çöp toplayıcıdan korur.

use super::imzalar::Native;
use crate::bellek::*;
use crate::komut::{RtTy, TyId};
use crate::matematik;
use crate::turkce;
use crate::vm::{Fault, Vm, fmt_float};

macro_rules! err {
    ($vm:expr, $($t:tt)*) => { return Err($vm.error(format!($($t)*))) };
}

/// Sözleşme ihlali (programcı hatası): hiçbir `yakala` tutmaz (öneri 001, 4.9).
macro_rules! panik {
    ($vm:expr, $($t:tt)*) => {{
        return Err($vm.error(format!($($t)*)));
    }};
}

use crate::hata::io_hata as io_err;

/// `x.bitleri()`nin sayı olmayan değer için verdiği.
pub const NAN_BITS: u64 = 0x7ff8_0000_0000_0000;
pub const RASTGELE_YOK: &str = "işletim sistemi rastgele bayt vermedi";
pub const OKU_UTF8: &str = "oku: girdi satırı geçerli UTF-8 değil";
pub const ARGUMAN_UTF8: &str = "argümanlar: komut satırı argümanı geçerli UTF-8 değil";

/// Yarım dosya bırakmayan yazma: aynı klasörde geçici dosyaya yazar, diske kesinleştirir
/// (fsync), sonra tek adımda hedefin yerine koyar (rename POSIX'te bölünmezdir) ve klasörü
/// kesinleştirir. Kesinti olursa hedef ya eski ya yeni haliyle kalır. Var olan dosyanın
/// izinleri korunur. Hedef bir sembolik bağsa bağın kendisi yeni dosyayla değişir.
pub fn atomic_write(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
    let name = path.file_name().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "dosya adı yok"))?;
    // Sıra numarası: aynı dosyaya aynı anda yazan görevler birbirinin geçici dosyasına dokunmasın.
    static TURN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let turn = TURN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = dir.join(format!(".{}.{}-{turn}.gecici", name.to_string_lossy(), crate::ortam::pid()));
    let r = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        if let Ok(m) = std::fs::metadata(path) {
            std::fs::set_permissions(&tmp, m.permissions())?;
        }
        super::klasor::rename(&tmp, path, true)?;
        // Yeniden adlandırmanın kendisi de kalıcı olsun (klasör girdisi).
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

#[cfg(test)]
mod testler {
    #[test]
    fn guvenli_yazma() {
        let dir = std::env::temp_dir().join(format!("entobi-guvenli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("veri.json");
        super::atomic_write(&p, "ilk".as_bytes()).unwrap();
        super::atomic_write(&p, "ikinci çğ".as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "ikinci çğ");
        // Geçici dosya kalmaz.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        // Klasör yoksa hata; hedef etkilenmez.
        assert!(super::atomic_write(&dir.join("yok/x.json"), b"x").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// `bul`un sonucu: `tam?` (yok = 0, değer kutuda).
fn found(vm: &mut Vm, at: Option<usize>) -> Val {
    at.map_or(0, |p| vm.heap.alloc(Obj::Boxed(p as Val)))
}

/// Dizinin öğe tipi.
fn elem_ty(vm: &Vm, ty: TyId) -> TyId {
    match vm.prog.types[ty as usize] {
        RtTy::Array(e) => e,
        _ => ty,
    }
}

fn norm_index(i: i64, len: usize) -> Option<usize> {
    let idx = if i < 0 { i + len as i64 } else { i };
    (idx >= 0 && (idx as usize) < len).then_some(idx as usize)
}

/// Hata verebilen yerleşiğin (`imzalar::throws`) tipli hatası: değer çağıranın hata yoluna gider.
/// Hata izi burada (yerleşiğin çağrıldığı satırda) başlar.
fn fail(vm: &mut Vm, enum_name: &str, variant: &str, fields: Vec<Val>) -> Result<Val, Fault> {
    let v = vm.prelude_error(enum_name, variant, fields);
    vm.trace_error(true, v, v);
    Err(Fault::Fail(v))
}

/// `dizi<bayt>` değerinin baytları.
fn bytes_of(vm: &Vm, a: Val) -> Vec<u8> {
    vm.heap.array(a).iter().map(|&x| v2i(x) as u8).collect()
}

/// Dosya bekleyen işin hatası: yolda klasör varsa öyle söylenir.
fn file_error(vm: &mut Vm, path: &str, e: &std::io::Error) -> Result<Val, Fault> {
    #[cfg(windows)]
    let e = &crate::windows::clearer(std::path::Path::new(path), e);
    path_error(vm, path, e)
}

fn path_error(vm: &mut Vm, path: &str, e: &std::io::Error) -> Result<Val, Fault> {
    let y = vm.new_str(path.to_string());
    match e.kind() {
        std::io::ErrorKind::NotFound => fail(vm, "DosyaHatası", "Bulunamadı", vec![y]),
        std::io::ErrorKind::PermissionDenied => fail(vm, "DosyaHatası", "İzinYok", vec![y]),
        std::io::ErrorKind::AlreadyExists => fail(vm, "DosyaHatası", "ZatenVar", vec![y]),
        _ => {
            let a = vm.new_str(io_err(e));
            fail(vm, "DosyaHatası", "Diğer", vec![y, a])
        }
    }
}

/// Metindeki sayı, Rust'ın okuyacağı yazımla; sayı değilse `None`. Kural: [+-] basamaklar, ondalıkta [. ya da , basamaklar] [e [+-] basamaklar];
/// iki basamağın arasında tek '_' olabilir. Yerel derlemenin karşılığı: `yerel/sayi.rs`.
fn clean_number(s: &str, float: bool) -> Option<String> {
    let b = s.as_bytes();
    let (mut i, mut out) = (0, String::with_capacity(b.len()));
    let sign = |i: &mut usize, out: &mut String| {
        if let Some(c @ (b'+' | b'-')) = b.get(*i) {
            out.push(*c as char);
            *i += 1;
        }
    };
    let run = |i: &mut usize, out: &mut String| {
        let from = out.len();
        let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
        while digit(*i) || out.len() > from && b.get(*i) == Some(&b'_') && digit(*i + 1) {
            if b[*i] != b'_' {
                out.push(b[*i] as char);
            }
            *i += 1;
        }
        out.len() - from
    };
    sign(&mut i, &mut out);
    let mut count = run(&mut i, &mut out);
    if float {
        if matches!(b.get(i), Some(b'.' | b',')) {
            i += 1;
            out.push('.');
            count += run(&mut i, &mut out);
        }
        if matches!(b.get(i), Some(b'e' | b'E')) {
            i += 1;
            out.push('e');
            sign(&mut i, &mut out);
            if run(&mut i, &mut out) == 0 {
                return None;
            }
        }
    }
    (count > 0 && i == b.len()).then_some(out)
}

pub fn call(vm: &mut Vm, n: Native, base: usize, ty: TyId) -> Result<Val, Fault> {
    if !crate::bellek::value_mode() {
        return call_inner(vm, n, base, ty);
    }
    // Değer kipi (öneri 005, 4.9 tablosu): öğeleri başka bir kaba da koyan yerleşikler o öğeleri
    // paylaşılmış işaretler; yeni kap ya da alıcı yazılırken öğe kopyalanır.
    use Native::*;
    if n == DiziEkleHepsi {
        let src = vm.sget(base + 1);
        vm.heap.share_elems(src);
    }
    let r = call_inner(vm, n, base, ty)?;
    if matches!(n, DiziDilim | DiziKopya | DiziSuz | DiziDonustur | DiziBirlesik | HaritaAnahtarlar | HaritaDegerler) {
        vm.heap.share_elems(r);
    }
    Ok(r)
}

fn call_inner(vm: &mut Vm, n: Native, base: usize, ty: TyId) -> Result<Val, Fault> {
    let arg = |vm: &Vm, i: usize| vm.sget(base + i);
    use Native::*;
    Ok(match n {
        // ---------------- genel ----------------
        Yaz | YazBitisik => {
            let s = vm.heap.str(arg(vm, 0)).to_string();
            vm.write_out(&s, n == Yaz);
            0
        }
        Oku => {
            vm.flush();
            let mut line = Vec::new();
            crate::ortam::read_line(&mut line);
            match line.len() {
                0 => 0,
                _ => {
                    while matches!(line.last(), Some(b'\n' | b'\r')) {
                        line.pop();
                    }
                    match String::from_utf8(line) {
                        Ok(s) => vm.new_str(s),
                        // `yok` girdinin bittiği anlamına gelir; bozuk satırda dönmesi kalan girdiyi sessizce yutardı.
                        Err(_) => err!(vm, "{OKU_UTF8}"),
                    }
                }
            }
        }
        Rastgele => {
            let (lo, hi) = (v2i(arg(vm, 0)), v2i(arg(vm, 1)));
            if lo > hi {
                err!(vm, "rastgele: alt sınır ({lo}) üst sınırdan ({hi}) büyük olamaz");
            }
            i2v(vm.rand_range(lo, hi))
        }
        GercekRastgele => match crate::ortam::random() {
            Some(x) => x,
            None => err!(vm, "{RASTGELE_YOK}"),
        },
        RastgeleOndalik => f2v((vm.rand_u64() >> 11) as f64 / (1u64 << 53) as f64),
        Simdi => f2v(crate::ortam::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)),
        Sayac => f2v(vm.start_time.elapsed().as_secs_f64()),
        Karekok => {
            let x = v2f(arg(vm, 0));
            if x < 0.0 {
                err!(vm, "karekök: negatif sayının ({}) gerçel karekökü yoktur", fstr(x));
            }
            f2v(x.sqrt())
        }
        Us => f2v(matematik::power(v2f(arg(vm, 0)), v2f(arg(vm, 1)))),
        Sin => f2v(matematik::unary(matematik::Sub::Sin, v2f(arg(vm, 0)))),
        Cos => f2v(matematik::unary(matematik::Sub::Cos, v2f(arg(vm, 0)))),
        Tan => f2v(matematik::unary(matematik::Sub::Tan, v2f(arg(vm, 0)))),
        MatUstel => f2v(matematik::unary(matematik::Sub::Expo, v2f(arg(vm, 0)))),
        MatLog2 => f2v(matematik::unary(matematik::Sub::Log2, v2f(arg(vm, 0)))),
        MatLog10 => f2v(matematik::unary(matematik::Sub::Log10, v2f(arg(vm, 0)))),
        MatArcsin => f2v(matematik::unary(matematik::Sub::Asin, v2f(arg(vm, 0)))),
        MatArccos => f2v(matematik::unary(matematik::Sub::Acos, v2f(arg(vm, 0)))),
        MatAci => f2v(matematik::binary(matematik::Sub::Angle, v2f(arg(vm, 0)), v2f(arg(vm, 1)))),
        Log => {
            let x = v2f(arg(vm, 0));
            if x <= 0.0 {
                err!(vm, "log: sıfır ya da negatif sayının ({}) logaritması alınamaz", fstr(x));
            }
            f2v(matematik::unary(matematik::Sub::Log, x))
        }
        Dogrula => {
            if arg(vm, 0) == 0 {
                let m = vm.heap.str(arg(vm, 1)).to_string();
                err!(vm, "doğrulama başarısız: {m}");
            }
            0
        }
        Cik => {
            vm.flush();
            return Err(Fault::Exit(v2i(arg(vm, 0)) as i32));
        }
        Panik => {
            let m = vm.heap.str(arg(vm, 0)).to_string();
            return Err(vm.error(m));
        }
        // `Session::run` böyle programı baştan reddeder; burası kabukta önceki girdinin fonksiyonu çağrılınca.
        HamBellek | DosyaEsle | KapiOku8 | KapiOku16 | KapiOku32 | KapiYaz8 | KapiYaz16 | KapiYaz32 | AygitKur | AygitYer | AygitOge
        | KayitOku | KayitYaz => {
            return Err(vm.error(crate::guvensiz::YALNIZ_DERLENIR.into()));
        }
        AnaHata => return Err(Fault::Unhandled(arg(vm, 0))),
        IzBasla => {
            // Her fırlatış ayrı bir oluşumdur: iz değerin kimliğine bağlı olduğu için değer kopyalanır. Yoksa aynı değerin (alansız
            // durum, küresel hata) ikinci fırlatılışı, saklanmış ilk hatanın izini değiştirirdi. Eşitlik yapısal: kopya görünmez.
            // Taze kurulan değeri başka gören yoktur, kopya gerekmez.
            let mut h = arg(vm, 0);
            if arg(vm, 1) != 0 {
            } else if let Obj::Variant { enum_id, tag, fields } = vm.heap.get(h) {
                let (enum_id, tag, fields) = (*enum_id, *tag, fields.clone());
                fields.iter().for_each(|x| vm.heap.share(*x));
                h = vm.heap.alloc(Obj::Variant { enum_id, tag, fields });
            } else {
                h = vm.heap.copy(h);
            }
            vm.trace_error(true, h, h);
            h
        }
        IzEkle => {
            let (old, mut new) = (arg(vm, 0), arg(vm, 1));
            // Elle kurulan alansız durum paylaşılan tekil nesnedir: iz ona değil bu oluşuma bağlanır.
            if let Obj::Variant { enum_id, tag, fields } = vm.heap.get(new)
                && fields.is_empty()
                && vm.is_singleton(new)
            {
                let (enum_id, tag) = (*enum_id, *tag);
                new = vm.heap.alloc(Obj::Variant { enum_id, tag, fields: Box::new([]) });
            }
            vm.trace_error(false, old, new);
            new
        }
        OduncAc => {
            vm.loan_begin(ty);
            0
        }
        OduncKapat => {
            vm.loan_end(ty);
            0
        }
        OduncDenetle => {
            vm.loan_check(ty)?;
            0
        }
        GorevBaslat => super::gorev::start(vm, arg(vm, 0))?,
        GorevSonuc => super::gorev::result(vm, arg(vm, 0) as usize)?,
        GorevKapat => super::gorev::close(vm, arg(vm, 0) as usize)?,
        // Söz denetlenirken çağrılanların sözleri denetlenmez: birbirini kullanan iki söz sonsuza dek çağrışmaz.
        SozDenetimi => {
            let start = v2i(arg(vm, 0)) != 0;
            !(std::mem::replace(&mut vm.promising, start) && start) as Val
        }
        HataTipMi => vm.error_type_is(arg(vm, 0), v2i(arg(vm, 1)), v2i(arg(vm, 2))) as Val,
        HataIzi => {
            let s = vm.trace_lines(arg(vm, 0)).join("\n");
            vm.new_str(s)
        }
        DosyaOku => {
            let p = vm.heap.str(arg(vm, 0)).to_string();
            match crate::ortam::read_file(&p).and_then(|b| String::from_utf8(b).map_err(|_| std::io::ErrorKind::InvalidData.into())) {
                Ok(s) => vm.new_str(s),
                Err(e) => return file_error(vm, &p, &e),
            }
        }
        DosyaBaytOku => {
            let p = vm.heap.str(arg(vm, 0)).to_string();
            match crate::ortam::read_file(&p) {
                Ok(b) => vm.heap.alloc(Obj::Array(b.into_iter().map(|x| i2v(x as i64)).collect())),
                Err(e) => return file_error(vm, &p, &e),
            }
        }
        DosyaBaytYaz => {
            let p = vm.heap.str(arg(vm, 0)).to_string();
            let b = bytes_of(vm, arg(vm, 1));
            if let Err(e) = std::fs::write(&p, b) {
                return file_error(vm, &p, &e);
            }
            0
        }
        DosyaYaz | DosyaEkle => {
            let p = vm.heap.str(arg(vm, 0)).to_string();
            let s = vm.heap.str(arg(vm, 1)).to_string();
            let r = if n == DosyaYaz {
                std::fs::write(&p, s)
            } else {
                use std::io::Write;
                std::fs::OpenOptions::new().create(true).append(true).open(&p).and_then(|mut f| f.write_all(s.as_bytes()))
            };
            if let Err(e) = r {
                return file_error(vm, &p, &e);
            }
            0
        }
        DosyaYazGuvenli => {
            let p = vm.heap.str(arg(vm, 0)).to_string();
            let s = vm.heap.str(arg(vm, 1)).to_string();
            if let Err(e) = atomic_write(std::path::Path::new(&p), s.as_bytes()) {
                return file_error(vm, &p, &e);
            }
            0
        }
        WindowsYolu => cfg!(windows) as Val,
        DosyaBilgisi | KlasorOku | KlasorAc | YolSil | AgacSil | YolTasi => {
            use super::klasor::*;
            let text = vm.heap.str(arg(vm, 0)).to_string();
            let p = std::path::Path::new(&text);
            let flag = |vm: &Vm, i| arg(vm, i) != 0;
            let done = |r: std::io::Result<()>| r.map(|_| None);
            let r = match n {
                DosyaBilgisi => info(p, flag(vm, 1)).map(|x| Some(x.to_vec())),
                KlasorOku => list(p).map(|b| Some(b.into_iter().map(i64::from).collect())),
                KlasorAc => done(std::fs::create_dir(p)),
                YolSil if flag(vm, 1) => done(std::fs::remove_dir(p)),
                YolSil => done(remove_file(p)),
                AgacSil => {
                    let [dir, name] = [1, 2].map(|i| vm.heap.str(arg(vm, i)).to_string());
                    done(remove_tree(&dir, &name))
                }
                _ => {
                    let new = vm.heap.str(arg(vm, 1)).to_string();
                    done(rename(p, std::path::Path::new(&new), flag(vm, 2)))
                }
            };
            match r {
                Ok(None) => 0,
                Ok(Some(v)) => vm.heap.alloc(Obj::Array(v.into_iter().map(i2v).collect())),
                Err(e) if n == YolSil && !flag(vm, 1) => return file_error(vm, &text, &e),
                Err(e) => return path_error(vm, &text, &e),
            }
        }
        DosyaAc => {
            let p = vm.heap.str(arg(vm, 0)).to_string();
            match vm.files.open(std::path::Path::new(&p), v2i(arg(vm, 1))) {
                Ok(no) => i2v(no),
                Err(e) => return file_error(vm, &p, &e),
            }
        }
        // Argümanlar: dizi, no, konum, yol, dilimin başı ve boyu.
        DosyaParcaOku | DosyaParcaYaz => {
            let [no, at, start, len] = [1, 2, 4, 5].map(|i| v2i(arg(vm, i)));
            let h = arg(vm, 0);
            let range = start as usize..(start + len) as usize;
            let r = if n == DosyaParcaOku {
                let mut b = vec![0; range.len()];
                vm.files.read(no, at, &mut b).map(|k| {
                    let to = &mut vm.heap.array_mut(h)[range];
                    to.iter_mut().zip(&b[..k]).for_each(|(x, y)| *x = i2v(*y as i64));
                    k as i64
                })
            } else {
                let b: Vec<u8> = vm.heap.array(h)[range].iter().map(|x| v2i(*x) as u8).collect();
                vm.files.write(no, at, &b).map(|_| 0)
            };
            match r {
                Ok(k) if n == DosyaParcaOku => i2v(k),
                Ok(_) => 0,
                Err(e) => {
                    let p = vm.heap.str(arg(vm, 3)).to_string();
                    return file_error(vm, &p, &e);
                }
            }
        }
        DosyaIsi => match vm.files.act(v2i(arg(vm, 1)), v2i(arg(vm, 2)), v2i(arg(vm, 3))) {
            Ok(k) => i2v(k),
            Err(e) => {
                let p = vm.heap.str(arg(vm, 0)).to_string();
                return file_error(vm, &p, &e);
            }
        },
        UcBaglan => {
            vm.flush();
            let ip: Vec<u8> = vm.heap.array(arg(vm, 0)).iter().map(|x| v2i(*x) as u8).collect();
            let [port, udp, ms] = [1, 2, 3].map(|i| v2i(arg(vm, i)));
            i2v(vm.sockets.connect(&ip, port, udp == 1, ms))
        }
        // Argümanlar: dizi, no, dilimin başı ve boyu.
        UcOku | UcYaz => {
            vm.flush();
            let [no, start, len] = [1, 2, 3].map(|i| v2i(arg(vm, i)));
            let (h, range) = (arg(vm, 0), start as usize..(start + len) as usize);
            if n == UcOku {
                let mut b = vec![0; range.len()];
                let k = vm.sockets.read(no, &mut b);
                let to = &mut vm.heap.array_mut(h)[range];
                to.iter_mut().zip(&b[..k.max(0) as usize]).for_each(|(x, y)| *x = i2v(*y as i64));
                i2v(k)
            } else {
                let b: Vec<u8> = vm.heap.array(h)[range].iter().map(|x| v2i(*x) as u8).collect();
                i2v(vm.sockets.write(no, &b))
            }
        }
        UcIsi => {
            let [no, what, x] = [0, 1, 2].map(|i| v2i(arg(vm, i)));
            i2v(vm.sockets.act(no, what, x))
        }
        UcOrtam => {
            let b = super::program::environment(v2i(arg(vm, 0)));
            vm.heap.alloc(Obj::Array(b.into_iter().map(|x| i2v(x as i64)).collect()))
        }
        UcProgramAc => {
            vm.flush();
            let (packet, input) = (bytes_of(vm, arg(vm, 0)), bytes_of(vm, arg(vm, 5)));
            let [paths, args, env, mode] = [1, 2, 3, 4].map(|i| v2i(arg(vm, i)));
            i2v(vm.programs.open(&packet, [paths as usize, args as usize, env as usize], mode, &input))
        }
        // Argümanlar: dizi, no, süre, dilimin başı ve boyu.
        UcProgramOku => {
            let [no, ms, start, len] = [1, 2, 3, 4].map(|i| v2i(arg(vm, i)));
            let mut b = vec![0; len as usize];
            let k = vm.programs.read(no, ms, &mut b);
            let n = if k < 0 { 0 } else { k as u32 as usize };
            let to = &mut vm.heap.array_mut(arg(vm, 0))[start as usize..(start + len) as usize];
            to.iter_mut().zip(&b[..n]).for_each(|(x, y)| *x = i2v(*y as i64));
            i2v(k)
        }
        UcProgramIsi => {
            let [no, what] = [0, 1].map(|i| v2i(arg(vm, i)));
            i2v(vm.programs.act(no, what))
        }
        UcKokIste => {
            vm.flush();
            let chain: Vec<u8> = vm.heap.array(arg(vm, 0)).iter().map(|x| v2i(*x) as u8).collect();
            let s = crate::ortam::ask_root(&chain, v2i(arg(vm, 1)));
            vm.new_str(s)
        }
        UcSistem => {
            let s = crate::ortam::network(v2i(arg(vm, 0)));
            vm.new_str(s)
        }
        Tasi => unreachable!("sahiplik işareti koda ulaşmaz"),
        DosyaKapat => {
            let no = v2i(arg(vm, 0));
            vm.files.close(no);
            0
        }
        DosyaVarMi => {
            let p = vm.heap.str(arg(vm, 0)).to_string();
            std::path::Path::new(&p).exists() as Val
        }
        Argumanlar => {
            let args: Result<Vec<String>, _> = vm.args.iter().map(|a| a.clone().into_string()).collect();
            let Ok(args) = args else { panik!(vm, "{ARGUMAN_UTF8}") };
            let v: Vec<Val> = args.into_iter().map(|a| vm.new_str(a)).collect();
            vm.heap.alloc(Obj::Array(v))
        }
        AgDinle => {
            let port = v2i(arg(vm, 0));
            let Ok(p) = u16::try_from(port) else { panik!(vm, "ağDinle: port 0 ile 65535 arasında olmalı, {port} verildi") };
            match vm.net.listen(p) {
                Ok(h) => i2v(h as i64),
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => return fail(vm, "AğHatası", "PortKullanımda", vec![i2v(port)]),
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return fail(vm, "AğHatası", "PortİzniYok", vec![i2v(port)]),
                Err(e) => {
                    let a = vm.new_str(io_err(&e));
                    return fail(vm, "AğHatası", "Açılamadı", vec![i2v(port), a]);
                }
            }
        }
        AgPort => match vm.net.port(v2i(arg(vm, 0))) {
            Ok(p) => i2v(p as i64),
            Err(m) => panik!(vm, "ağPort: {m}"),
        },
        AgBekle => {
            vm.flush();
            match vm.net.wait(v2i(arg(vm, 0))) {
                Ok(e) => i2v(e),
                Err(m) => panik!(vm, "ağBekle: {m}"),
            }
        }
        AgMetin => match vm.net.text(v2i(arg(vm, 0)), v2i(arg(vm, 1))) {
            Ok(t) => vm.new_str(t),
            Err(m) => panik!(vm, "ağMetin: {m}"),
        },
        AgGovde => {
            if let Err(m) = vm.net.body(v2i(arg(vm, 0)), v2i(arg(vm, 1)), v2i(arg(vm, 2)), arg(vm, 3) != 0) {
                panik!(vm, "ağGövde: {m}");
            }
            0
        }
        AgYanitla => {
            let (h, b) = (vm.heap.str(arg(vm, 2)), vm.heap.str(arg(vm, 3)));
            if let Err(m) = vm.net.respond(v2i(arg(vm, 0)), v2i(arg(vm, 1)), h, b) {
                panik!(vm, "ağYanıtla: {m}");
            }
            0
        }
        AgBoy => i2v(vm.heap.str(arg(vm, 0)).len() as i64),
        UrlKodla => {
            let s = super::ag::percent_encode(vm.heap.str(arg(vm, 0)));
            vm.new_str(s)
        }
        UrlCoz => {
            let b = super::ag::percent_decode(vm.heap.str(arg(vm, 0)));
            let s = String::from_utf8_lossy(&b).into_owned();
            vm.new_str(s)
        }
        Uyu => {
            vm.flush();
            let ms = v2i(arg(vm, 0)).max(0) as u64;
            crate::ortam::sleep(std::time::Duration::from_millis(ms));
            0
        }
        HarfKodundan => {
            let k = v2i(arg(vm, 0));
            match u32::try_from(k).ok().and_then(char::from_u32) {
                Some(c) => vm.char_str(c),
                None => err!(vm, "harfKodundan: {k} geçerli bir Unicode harf kodu değil"),
            }
        }
        EnBuyukTam => i2v(v2i(arg(vm, 0)).max(v2i(arg(vm, 1)))),
        EnKucukTam => i2v(v2i(arg(vm, 0)).min(v2i(arg(vm, 1)))),
        EnBuyukOnd => pick(arg(vm, 0), arg(vm, 1), |x, y| x < y, |a, b| a & b),
        EnKucukOnd => pick(arg(vm, 0), arg(vm, 1), |x, y| y < x, |a, b| a | b),

        // ---------------- her tip ----------------
        ToStr => {
            let s = vm.to_string_val(arg(vm, 0), ty);
            vm.new_str(s)
        }

        // ---------------- tam ----------------
        TamOndalik => f2v(v2i(arg(vm, 0)) as f64),
        TamMutlak => match v2i(arg(vm, 0)).checked_abs() {
            Some(x) => i2v(x),
            None => err!(vm, "tam sayı taşması: {} sayısının mutlak değeri 'tam' sınırını aşıyor", v2i(arg(vm, 0))),
        },
        TamUs => {
            let (b, e) = (v2i(arg(vm, 0)), v2i(arg(vm, 1)));
            if e < 0 {
                err!(vm, "üs: tam sayı üssü negatif olamaz ({e}); ondalık için üs({b}.0, {e}.0) kullanın");
            }
            // 0, 1 ve -1 tabanında üs ne kadar büyük olursa olsun sonuç sınırlıdır.
            let r = match b {
                0 => Some((e == 0) as i64),
                1 => Some(1),
                -1 => Some(if e % 2 == 0 { 1 } else { -1 }),
                _ => u32::try_from(e).ok().and_then(|e| b.checked_pow(e)),
            };
            match r {
                Some(x) => i2v(x),
                None => err!(vm, "tam sayı taşması: {b} üssü {e} 'tam' sınırını aşıyor"),
            }
        }

        // ---------------- ondalık ----------------
        OndTam | OndYuvarla | OndTaban | OndTavan => {
            let x = v2f(arg(vm, 0));
            let y = match n {
                OndTam => x.trunc(),
                OndYuvarla => x.round(),
                OndTaban => x.floor(),
                _ => x.ceil(),
            };
            if !y.is_finite() {
                err!(vm, "{} tam sayıya çevrilemez (sayı değil ya da sonsuz)", fstr(x));
            }
            if y < -9.223_372_036_854_776e18 || y >= 9.223_372_036_854_776e18 {
                // R3: `x == x.taban()` Python'da büyük sayıda da çalışır; Entobi'de güvenli yazım `%`.
                err!(
                    vm,
                    "{} tam sayıya çevrilemez: 'tam' 64 bittir (en çok 9223372036854775807); \
                     tam değerli mi diye bakmak için: x % 1.0 == 0.0",
                    fstr(x)
                );
            }
            i2v(y as i64)
        }
        OndMutlak => f2v(v2f(arg(vm, 0)).abs()),
        // NaN'ın bitleri işlemciye göre değişir: hepsi tek biçimde verilir.
        OndBitleri => {
            let x = v2f(arg(vm, 0));
            if x.is_nan() { NAN_BITS } else { x.to_bits() }
        }
        OndBitlerden => f2v(f64::from_bits(arg(vm, 0))),
        TamYerel => {
            let s = yerel_bicim(&v2i(arg(vm, 0)).to_string(), "");
            vm.new_str(s)
        }
        OndYerel => {
            let x = v2f(arg(vm, 0));
            let d = v2i(arg(vm, 1)).clamp(0, 20) as usize;
            if !x.is_finite() {
                err!(vm, "yerelBiçim: {} biçimlenemez", fstr(x));
            }
            let t = fmt_fixed(x, d);
            let (int_part, frac) = match t.split_once('.') {
                Some((a, b)) => (a.to_string(), b.to_string()),
                None => (t.clone(), String::new()),
            };
            let s = yerel_bicim(&int_part, &frac);
            vm.new_str(s)
        }
        OndBicimle => {
            let x = v2f(arg(vm, 0));
            let d = v2i(arg(vm, 1)).clamp(0, 20) as usize;
            vm.new_str(fmt_fixed(x, d))
        }

        // ---------------- metin ----------------
        MetinUzunluk => vm.heap.str_obj(arg(vm, 0)).char_count() as Val,
        MetinBuyuk | MetinKucuk | MetinKirp | MetinTers => {
            let r = {
                let s = vm.heap.str(arg(vm, 0));
                match n {
                    MetinBuyuk => turkce::to_upper(&s),
                    MetinKucuk => turkce::to_lower(&s),
                    MetinKirp => s.trim().to_string(),
                    _ => s.chars().rev().collect(),
                }
            };
            vm.new_str(r)
        }
        MetinIcerir | MetinIleBaslar | MetinIleBiter => {
            let s = vm.heap.str(arg(vm, 0));
            let t = vm.heap.str(arg(vm, 1));
            (match n {
                MetinIcerir => s.contains(&*t),
                MetinIleBaslar => s.starts_with(&*t),
                _ => s.ends_with(&*t),
            }) as Val
        }
        MetinBul => {
            let s = vm.heap.str(arg(vm, 0));
            let t = vm.heap.str(arg(vm, 1));
            let at = s.find(&*t).map(|b| s[..b].chars().count());
            found(vm, at)
        }
        MetinBol => {
            let parts: Vec<String> = {
                let s = vm.heap.str(arg(vm, 0));
                let sep = vm.heap.str(arg(vm, 1));
                if sep.is_empty() { s.chars().map(|c| c.to_string()).collect() } else { s.split(&*sep).map(|p| p.to_string()).collect() }
            };
            let v: Vec<Val> = parts.into_iter().map(|p| vm.new_str(p)).collect();
            vm.heap.alloc(Obj::Array(v))
        }
        MetinDegistir => {
            let r = {
                let s = vm.heap.str(arg(vm, 0));
                let a = vm.heap.str(arg(vm, 1));
                let b = vm.heap.str(arg(vm, 2));
                if a.is_empty() { None } else { Some(s.replace(&*a, &b)) }
            };
            match r {
                Some(r) => vm.new_str(r),
                None => err!(vm, "değiştir: aranan metin boş olamaz"),
            }
        }
        MetinHarfler | MetinSatirlar => {
            let parts: Vec<String> = {
                let s = vm.heap.str(arg(vm, 0));
                if n == MetinHarfler { s.chars().map(|c| c.to_string()).collect() } else { s.lines().map(|l| l.to_string()).collect() }
            };
            let v: Vec<Val> = parts
                .into_iter()
                .map(|p| {
                    let mut it = p.chars();
                    match (it.next(), it.next()) {
                        (Some(c), None) => vm.char_str(c),
                        _ => vm.new_str(p),
                    }
                })
                .collect();
            vm.heap.alloc(Obj::Array(v))
        }
        MetinBaytlar => {
            let v = vm.heap.str(arg(vm, 0)).bytes().map(|b| i2v(b as i64)).collect();
            vm.heap.alloc(Obj::Array(v))
        }
        DiziMetne => match String::from_utf8(bytes_of(vm, arg(vm, 0))) {
            Ok(s) => vm.new_str(s),
            Err(e) => return fail(vm, "MetinHatası", "GeçersizBayt", vec![i2v(e.utf8_error().valid_up_to() as i64)]),
        },
        MetinTam | MetinOndalik => {
            let girdi = vm.heap.str(arg(vm, 0)).trim().to_string();
            if girdi.is_empty() {
                return fail(vm, "SayıHatası", "Boş", vec![]);
            }
            let float = n == MetinOndalik;
            let Some(s) = clean_number(&girdi, float) else {
                let g = vm.new_str(girdi);
                let t = vm.new_str(if float { "ondalık" } else { "tam" }.to_string());
                return fail(vm, "SayıHatası", "Geçersiz", vec![g, t]);
            };
            // Yazım geçerli: çevrilemeyen ya da sonsuza yuvarlanan sayı sınırın dışındadır.
            let v = if float { s.parse().ok().filter(|x: &f64| x.is_finite()).map(f2v) } else { s.parse().ok().map(i2v) };
            let Some(v) = v else {
                let g = vm.new_str(girdi);
                return fail(vm, "SayıHatası", "Taşma", vec![g]);
            };
            v
        }
        MetinTekrarla => {
            let k = v2i(arg(vm, 1));
            if k < 0 {
                err!(vm, "tekrarla: tekrar sayısı negatif olamaz ({k})");
            }
            let n = vm.heap.str_len(arg(vm, 0));
            if (n as u128) * (k as u128) > 1 << 30 {
                err!(vm, "tekrarla: sonuç çok büyük ({n} bayt × {k}; sınır 1 GB)");
            }
            let r = vm.heap.str(arg(vm, 0)).repeat(k as usize);
            vm.new_str(r)
        }
        MetinParca => {
            let (a, b) = (v2i(arg(vm, 1)), v2i(arg(vm, 2)));
            let r = {
                let s = vm.heap.str(arg(vm, 0));
                let len = s.chars().count() as i64;
                let a2 = if a < 0 { a + len } else { a };
                let b2 = if b < 0 { b + len } else { b };
                if a2 < 0 || b2 > len || a2 > b2 {
                    Err(len)
                } else {
                    Ok(s.chars().skip(a2 as usize).take((b2 - a2) as usize).collect::<String>())
                }
            };
            match r {
                Ok(r) => vm.new_str(r),
                Err(len) => err!(vm, "parça({a}, {b}): geçersiz aralık, metnin uzunluğu {len}"),
            }
        }
        MetinBosMu => (vm.heap.str_len(arg(vm, 0)) == 0) as Val,
        MetinHarfKodu => match vm.heap.str(arg(vm, 0)).chars().next() {
            Some(c) => c as u64,
            None => err!(vm, "harfKodu: boş metnin harf kodu yok"),
        },
        MetinKarsilastir => {
            let o = turkce::compare(&vm.heap.str(arg(vm, 0)), &vm.heap.str(arg(vm, 1)));
            i2v(o as i64)
        }

        // ---------------- dizi ----------------
        DiziUzunluk => vm.heap.array(arg(vm, 0)).len() as Val,
        DiziEkle => {
            let x = arg(vm, 1);
            vm.heap.array_mut(arg(vm, 0)).push(x);
            vm.heap.allocated += 8;
            0
        }
        DiziCikar => match vm.heap.array_mut(arg(vm, 0)).pop() {
            Some(x) => x,
            None => err!(vm, "boş diziden öğe çıkarılamaz"),
        },
        DiziSil => {
            let i = v2i(arg(vm, 1));
            let a = vm.heap.array_mut(arg(vm, 0));
            let len = a.len();
            match norm_index(i, len) {
                Some(idx) => a.remove(idx),
                None => err!(vm, "sil: indeks {i} dizi sınırı dışında (uzunluk {len})"),
            }
        }
        DiziAraya => {
            let (i, x) = (v2i(arg(vm, 1)), arg(vm, 2));
            let a = vm.heap.array_mut(arg(vm, 0));
            let len = a.len() as i64;
            // Eksi sıra sondan sayar (dizinlemeyle tutarlı; Python list.insert gibi: -1 sonuncudan önce).
            let at = if i < 0 { i + len } else { i };
            if at < 0 || at > len {
                err!(vm, "araya: indeks {i} geçersiz (-{len} ile {len} arasında olmalı)");
            }
            a.insert(at as usize, x);
            0
        }
        DiziIcerir | DiziBul => {
            let e = elem_ty(vm, ty);
            let x = arg(vm, 1);
            let a = vm.heap.array(arg(vm, 0)).clone();
            let pos = a.iter().position(|y| vm.eq(*y, x, e));
            if n == DiziIcerir { pos.is_some() as Val } else { found(vm, pos) }
        }
        DiziSirala => {
            let e = elem_ty(vm, ty);
            let h = arg(vm, 0);
            let mut a = std::mem::take(vm.heap.array_mut(h));
            match vm.prog.types[e as usize] {
                RtTy::Int => a.sort_unstable_by_key(|x| v2i(*x)),
                RtTy::U64 => a.sort_unstable(),
                // `SayıDeğil`in işareti işlemciye göre değişir: sıraya karışmaz, hepsi en sondadır.
                RtTy::Float | RtTy::Unit(_) => {
                    let key = |x: &u64| if v2f(*x).is_nan() { f64::INFINITY.to_bits() + 1 } else { *x };
                    a.sort_by(|x, y| v2f(key(x)).total_cmp(&v2f(key(y))))
                }
                RtTy::Str => a.sort_by(|x, y| turkce::compare(&vm.heap.str(*x), &vm.heap.str(*y))),
                _ => {}
            }
            *vm.heap.array_mut(h) = a;
            0
        }
        DiziSiralaFn => {
            let (h, f) = (arg(vm, 0), arg(vm, 1));
            let items = vm.heap.array(h).clone();
            let roots = vm.temp_roots.len();
            let keep = vm.heap.alloc(Obj::Array(items.clone()));
            vm.temp_roots.push(keep);
            let r = merge_sort(vm, items, f);
            vm.temp_roots.truncate(roots);
            *vm.heap.array_mut(h) = r?;
            0
        }
        DiziTers => {
            vm.heap.array_mut(arg(vm, 0)).reverse();
            0
        }
        DiziBirlestir => {
            let e = elem_ty(vm, ty);
            let sep = vm.heap.str(arg(vm, 1)).to_string();
            let mut out = String::new();
            let a = vm.heap.array(arg(vm, 0));
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push_str(&sep);
                }
                vm.fmt_value(*x, e, &mut out, false, 0);
            }
            vm.new_str(out)
        }
        DiziDonustur | DiziSuz | DiziHerBiri => {
            let (h, f) = (arg(vm, 0), arg(vm, 1));
            let roots = vm.temp_roots.len();
            let out = vm.heap.alloc(Obj::Array(Vec::new()));
            vm.temp_roots.push(out);
            let mut i = 0;
            let res = loop {
                let x = match vm.heap.array(h).get(i) {
                    Some(x) => *x,
                    None => break Ok(()),
                };
                // Geri çağrı diziyi değiştirse bile öğe çağrı boyunca canlı kalmalı.
                vm.temp_roots.truncate(roots + 1);
                vm.temp_roots.push(x);
                match vm.call_value(f, &[x]) {
                    Ok(r) => match n {
                        DiziDonustur => vm.heap.array_mut(out).push(r),
                        DiziSuz if r != 0 => vm.heap.array_mut(out).push(x),
                        _ => {}
                    },
                    Err(e) => break Err(e),
                }
                i += 1;
            };
            vm.temp_roots.truncate(roots);
            res?;
            if n == DiziHerBiri { 0 } else { out }
        }
        // Sonuç belli olunca durur: kalan öğeler için fonksiyon çağrılmaz.
        DiziVarMi | DiziHepsiMi => {
            let (h, f) = (arg(vm, 0), arg(vm, 1));
            let roots = vm.temp_roots.len();
            let mut i = 0;
            let res = loop {
                let Some(x) = vm.heap.array(h).get(i).copied() else { break Ok(n == DiziHepsiMi) };
                vm.temp_roots.push(x);
                let r = vm.call_value(f, &[x]);
                vm.temp_roots.truncate(roots);
                match r {
                    Ok(r) if (r != 0) == (n == DiziVarMi) => break Ok(r != 0),
                    Ok(_) => i += 1,
                    Err(e) => break Err(e),
                }
            };
            res? as Val
        }
        DiziIndirge => {
            let (h, mut acc, f) = (arg(vm, 0), arg(vm, 1), arg(vm, 2));
            let roots = vm.temp_roots.len();
            let mut i = 0;
            let res = loop {
                let x = match vm.heap.array(h).get(i) {
                    Some(x) => *x,
                    None => break Ok(acc),
                };
                vm.temp_roots.truncate(roots);
                vm.temp_roots.push(acc);
                vm.temp_roots.push(x);
                match vm.call_value(f, &[acc, x]) {
                    Ok(r) => acc = r,
                    Err(e) => break Err(e),
                }
                i += 1;
            };
            vm.temp_roots.truncate(roots);
            res?
        }
        DiziBosMu => vm.heap.array(arg(vm, 0)).is_empty() as Val,
        DiziAl => {
            // Sınır dışı indeks panik değil `yok` (öneri 001, 4.9: d[i]'nin panik etmeyen kardeşi).
            let i = v2i(arg(vm, 1));
            let a = vm.heap.array(arg(vm, 0));
            match usize::try_from(i).ok().and_then(|i| a.get(i)).copied() {
                None => 0,
                Some(v) => {
                    let et = match vm.prog.types[ty as usize] {
                        RtTy::Array(e) => e,
                        _ => ty,
                    };
                    if vm.prog.types[et as usize].is_handle() { v } else { vm.heap.alloc(Obj::Boxed(v)) }
                }
            }
        }
        DiziIlk | DiziSonuncu => {
            let a = vm.heap.array(arg(vm, 0));
            let x = if n == DiziIlk { a.first() } else { a.last() };
            match x {
                Some(x) => *x,
                None => err!(vm, "boş dizinin {} öğesi yok", if n == DiziIlk { "ilk" } else { "son" }),
            }
        }
        DiziDilim => {
            let (a, b) = (v2i(arg(vm, 1)), v2i(arg(vm, 2)));
            let v = vm.heap.array(arg(vm, 0));
            let len = v.len() as i64;
            let a2 = if a < 0 { a + len } else { a };
            let b2 = if b < 0 { b + len } else { b };
            if a2 < 0 || b2 > len || a2 > b2 {
                err!(vm, "dilim({a}, {b}): geçersiz aralık, dizinin uzunluğu {len}");
            }
            let s = v[a2 as usize..b2 as usize].to_vec();
            vm.heap.alloc(Obj::Array(s))
        }
        // Sanal makinede kendi komutları var: SliceAt, SliceCut.
        DilimSira | DilimBas | DilimBoy => unreachable!("iç hata: dilim yerleşiği"),
        DiziTemizle => {
            vm.heap.array_mut(arg(vm, 0)).clear();
            0
        }
        DiziKopya => {
            let v = vm.heap.array(arg(vm, 0)).clone();
            vm.heap.alloc(Obj::Array(v))
        }
        DiziToplamTam => {
            let s: i128 = vm.heap.array(arg(vm, 0)).iter().map(|x| v2i(*x) as i128).sum();
            match i64::try_from(s) {
                Ok(s) => i2v(s),
                Err(_) => err!(vm, "tam sayı taşması: toplam 'tam' sınırını aşıyor"),
            }
        }
        DiziToplamOnd => f2v(matematik::sum(vm.heap.array(arg(vm, 0)), 1)),
        DiziOrtalama => {
            let (a, float) = (vm.heap.array(arg(vm, 0)), arg(vm, 1) != 0);
            let n = a.len() as i64;
            if n == 0 {
                err!(vm, "boş dizinin ortalaması yok");
            }
            if float {
                f2v(matematik::sum(a, n))
            } else {
                // Kesin toplam ondalığa aynen sığan üç parçada.
                let s: i128 = a.iter().map(|x| v2i(*x) as i128).sum();
                let part = |k: u32| (((s >> k) & 0xffff_ffff) as f64 * 2f64.powi(k as i32)).to_bits();
                f2v(matematik::sum(&[((s >> 64) as f64 * 2f64.powi(64)).to_bits(), part(32), part(0)], n))
            }
        }
        ToplamBolu => f2v(matematik::sum(vm.heap.array(arg(vm, 0)), v2i(arg(vm, 1)))),
        DiziEkleHepsi => {
            let other = vm.heap.array(arg(vm, 1)).clone();
            vm.heap.allocated += other.len() * 8;
            vm.heap.array_mut(arg(vm, 0)).extend(other);
            0
        }
        DiziBirlesik => {
            let mut v = vm.heap.array(arg(vm, 0)).clone();
            v.extend_from_slice(vm.heap.array(arg(vm, 1)));
            vm.heap.alloc(Obj::Array(v))
        }

        // ---------------- harita ----------------
        HaritaUzunluk => vm.heap.map(arg(vm, 0)).live as Val,
        HaritaBosMu => (vm.heap.map(arg(vm, 0)).live == 0) as Val,
        HaritaTemizle => {
            vm.heap.map_mut(arg(vm, 0)).clear();
            0
        }
        // Sığ kopya; değer kipinde alt değerler paylaşılır (yazınca kopyalanır), olağan kipte paylaşılan başvurudur.
        Kopya => vm.heap.copy(arg(vm, 0)),
        HaritaIcerir | HaritaAl | HaritaSil => {
            let (m, k) = (arg(vm, 0), arg(vm, 1));
            let str_keys = vm.heap.map(m).str_keys();
            let key_s = if str_keys { Some(vm.heap.str(k).to_string()) } else { None };
            match n {
                HaritaSil => {
                    let mm = vm.heap.map_mut(m);
                    (match &key_s {
                        Some(s) => mm.remove_str(s),
                        None => mm.remove_int(k as i64),
                    }) as Val
                }
                _ => {
                    let found = match &key_s {
                        Some(s) => vm.heap.map(m).get_str(s),
                        None => vm.heap.map(m).get_int(k as i64),
                    };
                    if n == HaritaIcerir {
                        found.is_some() as Val
                    } else {
                        match found {
                            None => 0,
                            Some(v) => {
                                let vt = match vm.prog.types[ty as usize] {
                                    RtTy::Map(_, v) => v,
                                    _ => ty,
                                };
                                if vm.prog.types[vt as usize].is_handle() { v } else { vm.heap.alloc(Obj::Boxed(v)) }
                            }
                        }
                    }
                }
            }
        }
        HaritaAnahtarlar | HaritaDegerler => {
            let m = vm.heap.map(arg(vm, 0));
            let v: Vec<Val> = m.entries.iter().flatten().map(|(k, v)| if n == HaritaAnahtarlar { *k } else { *v }).collect();
            vm.heap.alloc(Obj::Array(v))
        }
        AralikDizi => 0,
    })
}

/// `enBüyük` / `enKüçük`: SayıDeğil yok sayılır, -0.0 < 0.0 (sonuç işlenen sırasına ve işlemciye bağlı değildir).
/// `other`: ikinci seçilir mi; eşitlerde işaret biti `tie` ile birleşir (bitler zaten aynı ya da ikisi sıfır).
fn pick(a: Val, b: Val, other: impl Fn(f64, f64) -> bool, tie: impl Fn(Val, Val) -> Val) -> Val {
    let (x, y) = (v2f(a), v2f(b));
    if x == y {
        tie(a, b)
    } else if x.is_nan() || other(x, y) {
        b
    } else {
        a
    }
}

/// Türkçe sayı biçimi: binlik ayracı nokta, ondalık ayracı virgül ("-1.234.567,89").
fn yerel_bicim(int_part: &str, frac: &str) -> String {
    let (sign, digits) = match int_part.strip_prefix('-') {
        Some(d) => ("-", d),
        None => ("", int_part),
    };
    let mut out = String::from(sign);
    let n = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    if !frac.is_empty() {
        out.push(',');
        out.push_str(frac);
    }
    out
}

/// `d` basamaklı sabit gösterim; yarım, `yuvarla()` gibi sıfırdan uzağa yuvarlanır
/// (2.5 → "3", 0.125 → "0.13"). Rust'ın biçimi tam yarımda çifte yuvarlar; yalnız o durumda düzeltilir.
fn fmt_fixed(x: f64, d: usize) -> String {
    if !x.is_finite() {
        return fstr(x);
    }
    if !crate::vm::is_tie(x, d as i32) {
        return format!("{x:.d$}");
    }
    // Kesin açılım d+1 basamak ve sonu 5: son 5'i at, mutlak değeri bir birim artır.
    let mut digits: Vec<u8> = format!("{:.p$}", x.abs(), p = d + 1).into_bytes();
    digits.pop();
    if digits.last() == Some(&b'.') {
        digits.pop();
    }
    let mut i = digits.len();
    loop {
        if i == 0 {
            digits.insert(0, b'1');
            break;
        }
        i -= 1;
        match digits[i] {
            b'.' => continue,
            b'9' => digits[i] = b'0',
            c => {
                digits[i] = c + 1;
                break;
            }
        }
    }
    let s = String::from_utf8(digits).unwrap_or_default();
    if x < 0.0 { format!("-{s}") } else { s }
}

pub fn fstr(x: f64) -> String {
    let mut s = String::new();
    fmt_float(x, &mut s);
    s
}

/// Geri çağrılı birleştirerek sıralama (kararlı). `less(a, b)` doğruysa a önce gelir.
fn merge_sort(vm: &mut Vm, mut v: Vec<Val>, f: Val) -> Result<Vec<Val>, Fault> {
    let n = v.len();
    let mut buf = v.clone();
    let mut width = 1;
    while width < n {
        let mut i = 0;
        while i < n {
            let mid = (i + width).min(n);
            let hi = (i + 2 * width).min(n);
            let (mut l, mut r, mut k) = (i, mid, i);
            while l < mid && r < hi {
                // b < a ise b önce (kararlılık için eşitlikte soldaki kalır)
                let take_right = vm.call_value(f, &[v[r], v[l]])? != 0;
                if take_right {
                    buf[k] = v[r];
                    r += 1;
                } else {
                    buf[k] = v[l];
                    l += 1;
                }
                k += 1;
            }
            while l < mid {
                buf[k] = v[l];
                l += 1;
                k += 1;
            }
            while r < hi {
                buf[k] = v[r];
                r += 1;
                k += 1;
            }
            i += 2 * width;
        }
        std::mem::swap(&mut v, &mut buf);
        width *= 2;
    }
    Ok(v)
}
