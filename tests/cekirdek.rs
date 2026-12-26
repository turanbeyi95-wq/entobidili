//! İşletim sistemsiz program (öneri 016): QEMU'da açılır, seri kapıdaki yazı ve ekrandaki harfler denetlenir.
//! QEMU yoksa test atlanır. Geniş sınama: `sinav/deney/cekirdek_sina.py`.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const ENTOBI: &str = env!("CARGO_BIN_EXE_entobi");
const QEMU: &str = "qemu-system-x86_64";

fn have_qemu() -> bool {
    let ok = Command::new(QEMU).arg("--version").output().is_ok_and(|o| o.status.success());
    if !ok {
        eprintln!("atlandı: {QEMU} kurulu değil");
    }
    ok
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("entobi-cekirdek-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn build(src: &Path, out: &Path) {
    let mut b = Command::new(ENTOBI);
    b.env("ENTOBI_YEREL_DENETIM", "1").args(["derle", "--çekirdek"]).arg(src).arg("-o").arg(out);
    let b = b.output().unwrap();
    assert!(b.status.success(), "{}: {}", src.display(), String::from_utf8_lossy(&b.stderr));
}

fn machine(kernel: &Path) -> Command {
    let mut c = Command::new(QEMU);
    c.args(["-machine", "accel=kvm:tcg", "-cpu", "max", "-m", "64", "-display", "none", "-no-reboot", "-kernel"]).arg(kernel);
    c
}

/// Kaynaktaki `//>` satırları ve `//! çıkış:` kodu tutar; olağan programın çıktısı Linux'takiyle aynıdır.
#[test]
fn acilir_ve_yazar() {
    if !have_qemu() {
        return;
    }
    let d = dir("seri");
    let mut files: Vec<_> = std::fs::read_dir("testler/cekirdek").unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    assert!(files.len() >= 9);
    let same = ["testler/yerel/panik_icice.ent", "testler/genisler.ent", "testler/bul_yok.ent"].map(PathBuf::from);
    for f in files.iter().chain(same.iter().filter(|f| f.exists())) {
        let out = d.join("k");
        build(f, &out);
        let r = machine(&out)
            .args(["-serial", "stdio", "-monitor", "none", "-device", "isa-debug-exit,iobase=0xf4,iosize=4"])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = std::fs::read_to_string(f).unwrap();
        let code: i32 = text.lines().find_map(|l| l.strip_prefix("//! çıkış: ")).map_or(0, |n| n.parse().unwrap());
        let want: String = text.lines().filter_map(|l| l.trim_start().strip_prefix("//> ")).map(|l| format!("{l}\n")).collect();
        let got = String::from_utf8_lossy(&r.stdout);
        assert_eq!(r.status.code(), Some(code << 1 | 1), "{}: {got}\n{}", f.display(), String::from_utf8_lossy(&r.stderr));
        assert!(got.starts_with(&want), "{}: {got}", f.display());
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// İşletim sistemi isteyen yerleşik çekirdekte, kapı yerleşiği dışında Y002'dir; çağrılmayan kod sorulmaz.
#[test]
fn hedefte_olmayan_yerlesik() {
    let d = dir("hedef");
    let cases = [
        ("yaz(oku() ?? \"\")", true, "'oku' çekirdekte yok"),
        ("yaz(rastgele(1, 6))", true, "'rastgele' çekirdekte yok"),
        ("yaz(dosyaVarMı(\"a\"))", true, "'dosyaVarMı' çekirdekte yok"),
        ("fonksiyon f() -> tam\n    döndür 1\nson\ndeğişken g = başlat f()\nyaz(g.sonuç())", true, "'başlat' çekirdekte yok"),
        (
            "kullan standart/web\ndene web.sunucuBaşlat(0, fonksiyon(i: web.İstek) -> web.Yanıt fırlatır Hata döndür web.metinYanıt(\"a\") son)",
            true,
            "'ağDinle' çekirdekte yok",
        ),
        ("yaz(güvensiz \"saat\" kapıOku8(0x71))", false, "'kapıOku8' yalnız çekirdekte çalışır"),
        ("güvensiz \"saat\" kapıYaz8(0x70, 0)", false, "'kapıYaz8' yalnız çekirdekte çalışır"),
        ("yaz(kapıOku8(0x71))", true, "güvensiz"),
        ("fonksiyon f() -> metin?\n    döndür oku()\nson\nyaz(1)", true, ""),
        ("kullan standart/zaman\nyaz(zaman.Tarih(2026, 12, 26).iso())", true, ""),
    ];
    for (i, (src, kernel, want)) in cases.into_iter().enumerate() {
        let (f, out) = (d.join(format!("p{i}.ent")), d.join(format!("p{i}")));
        std::fs::write(&f, src).unwrap();
        let mut b = Command::new(ENTOBI);
        b.arg("derle").args(kernel.then_some("--çekirdek")).arg(&f).arg("-o").arg(&out);
        let b = b.output().unwrap();
        let text = String::from_utf8_lossy(&b.stderr);
        assert_eq!((b.status.success(), out.exists()), (want.is_empty(), want.is_empty()), "{src}: {text}");
        assert!(text.contains(want), "{src}: {text}");
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// Ekranın bir hücresi: 16 satır, satır başına 9 nokta (ön plan mı).
type Cell = Vec<Vec<bool>>;

struct Screen {
    pixels: Vec<u8>,
    width: usize,
}

impl Screen {
    fn color(&self, x: usize, y: usize) -> &[u8] {
        let i = 3 * (y * self.width + x);
        &self.pixels[i..i + 3]
    }

    /// Zemin, hücrenin son sütunudur (çizgiler dışında hep boştur).
    fn cell(&self, row: usize, col: usize) -> Cell {
        let back = self.color(col * 9 + 8, row * 16);
        (0..16).map(|y| (0..9).map(|x| self.color(col * 9 + x, row * 16 + y) != back).collect()).collect()
    }
}

#[test]
fn ekranda_turkce_harfler() {
    if !have_qemu() {
        return;
    }
    let d = dir("ekran");
    let (out, serial, image) = (d.join("k"), d.join("seri"), d.join("ekran.ppm"));
    build(Path::new("testler/cekirdek/ekran.ent"), &out);
    let mut q = machine(&out)
        .args(["-monitor", "stdio", "-serial"])
        .arg(format!("file:{}", serial.display()))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(60);
    while !std::fs::read_to_string(&serial).is_ok_and(|s| s.ends_with("bitti")) {
        assert!(Instant::now() < until, "ekran örneği bitmedi");
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(300));
    writeln!(q.stdin.take().unwrap(), "screendump {}\nquit", image.display()).unwrap();
    q.wait().unwrap();
    let raw = std::fs::read(&image).unwrap();
    let head: Vec<&[u8]> = raw.splitn(4, |b| *b == b'\n').collect();
    assert_eq!((head[0], head[1]), (&b"P6"[..], &b"720 400"[..]));
    let s = Screen { pixels: head[3].to_vec(), width: 720 };

    // Son `yaz` ekranı bir satır kaydırdı: 1. satır artık en üstte.
    let text = "abcçdefgğhıijklmnoöprsştuüvyz âîûABCÇDEFGĞHIİJKLMNOÖPRSŞTUÜVYZ ÂÎÛ";
    let letters: Vec<(char, Cell)> = text.chars().enumerate().map(|(i, c)| (c, s.cell(i / 33, i % 33))).collect();
    let at = |c: char| letters.iter().find(|x| x.0 == c).unwrap().1.clone();
    for (i, (a, x)) in letters.iter().enumerate() {
        for (b, y) in letters[i + 1..].iter().filter(|(b, _)| *b != ' ') {
            assert_ne!(x, y, "{a} ile {b} aynı çizilmiş");
        }
    }
    // ğ = g + üstünde işaret; ı = i'nin noktasızı.
    let (plain, soft) = (at('g'), at('ğ'));
    assert_eq!(plain[5..], soft[5..]);
    assert!(soft[2].contains(&true) && soft[3].contains(&true) && !plain[2].contains(&true) && !plain[3].contains(&true));
    assert_eq!(at('i')[5..], at('ı')[5..]);
    // Ş = S + kuyruk; İ ve Ğ'nin işareti ile gövdesi arasında boş satır var.
    let (plain, tail) = (at('S'), at('Ş'));
    assert_eq!(plain[..12], tail[..12]);
    assert!(tail[12..15].iter().all(|r| r.contains(&true)));
    for c in ['İ', 'Ğ', 'Â', 'Î', 'Û'] {
        let g = at(c);
        assert!(g[0].contains(&true) && g[1].contains(&true) && !g[2].contains(&true) && g[3].contains(&true), "{c}");
    }
    let empty: Cell = vec![vec![false; 9]; 16];
    let row = |r: usize| (0..80).filter(|c| s.cell(r, *c) != empty).count();
    // "a⇥b: 3 × 4 ┌─┐ ?": sekme 8'in katına, kartta olmayan harf soru işaretine gider.
    assert_ne!(s.cell(2, 8), empty);
    assert!((1..8).all(|c| s.cell(2, c) == empty));
    // Kartta karşılığı olmayan üç harf de tek `?` çizer.
    let tail: Vec<Cell> = (0..80).map(|c| s.cell(2, c)).filter(|c| *c != empty).collect();
    let [.., x, y, z] = &tail[..] else { panic!("satır boş") };
    assert!(x == y && y == z, "karşılıksız harfler");
    // 9. satır (kaymadan önce 10): 70. sütundan başlayıp alta taşan yazı.
    assert_eq!((row(8), row(9), row(10)), (0, 7, 5));
    // Son satırda imleç de görünebilir (yanıp söner).
    assert_eq!((row(22), row(23)), (0, 8));
    assert!((5..=6).contains(&row(24)));
    // Yazının ve zeminin rengi.
    assert_eq!(s.color(70 * 9 + 8, 9 * 16), [0, 0, 0]);
    let back = s.color(8, 0);
    assert!(back[..2] == [0, 0] && back[2] > 100, "{back:?}");
    std::fs::remove_dir_all(&d).unwrap();
}
