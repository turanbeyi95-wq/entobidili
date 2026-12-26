//! `standart/dosya` diskte (öneri 010). Sınanan kod dosya siler: programlar yalnız deneme klasörü yazılabilen kapalı bir kutuda (bwrap) koşulur;
//! kutu yoksa sınama atlanır. Rastgele sınama: `sinav/deney/dosya_bulanik.py`.
#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};

const ENTOBI: &str = env!("CARGO_BIN_EXE_entobi");

const PROGRAM: &str = r#"
kullan standart/dosya

fonksiyon söyle(h: DosyaHatası)
    yaz("hata:", h.mesaj())
son
dene dosya.klasörOluştur("k/a/b/c/")
dene dosya.klasörOluştur("k/a/b")
dene dosyaYaz("k/ç", "abc")
dene dosyaYaz("k/Z", "")
dene dosyaYaz("k/a/b/y", "22")
her i 0..2000 içinde
    dene dosyaYaz("k/a/b/uzunca-bir-dosya-adı-{i}", "")
son
her g dene dosya.listele("k") içinde
    yaz(g.ad, g.tür)
son
yaz((dene dosya.gez("k")).uzunluk(), (dene dosya.gez("k")).dilim(0, 2))
değişken b = dene dosya.bilgi("k/ç")
yaz(b.tür, b.boy, (şimdi() - b.değişme).mutlak() < 60.0)
yaz((dene dosya.bilgi("bağ")).tür)
dosya.taşı("k/ç", "k/Z") yakala h => söyle(h)
dosya.taşı("k/yok", "k/x") yakala h => söyle(h)
dosya.taşı("k/Z", "yok/Z") yakala h => söyle(h)
yaz(dene dosyaOku("k/Z"), dosyaVarMı("k/ç"))
dene dosya.taşı("k/ç", "k/Z", üzerineYaz: doğru)
yaz(dene dosyaOku("k/Z"), dosyaVarMı("k/ç"))
dosya.klasörOluştur("k/Z") yakala h => söyle(h)
dosya.sil("k/a") yakala h => söyle(h)
dosya.boşKlasörüSil("k/a") yakala h => söyle(h)
dosya.ağacıSil("k/Z") yakala h => söyle(h)
dosya.ağacıSil("bağ/") yakala h => söyle(h)
dosya.ağacıSil("k/a/..") yakala h => söyle(h)
dosya.ağacıSil("yok") yakala h => söyle(h)
dosya.listele("bozuk") yakala h => dur2(h)
fonksiyon dur2(h: DosyaHatası) -> dizi<dosya.Girdi>
    söyle(h)
    döndür []
son
dene dosya.taşı("bağ", "k/a/bağ")
dene dosya.ağacıSil("k/")
yaz(dosyaVarMı("k"), dene dosya.gez("dış"))
"#;

const EXPECTED: &str = "\
Z Dosya
a Klasör
ç Dosya
2003 [\"Z\", \"a/b/uzunca-bir-dosya-adı-0\"]
Dosya 3 doğru
Klasör
hata: 'k/Z' zaten var
hata: 'k/yok' bulunamadı
hata: 'yok/Z' bulunamadı
 doğru
abc yanlış
hata: 'k/Z' zaten var
hata: 'k/a': bu bir klasör, dosya değil
hata: 'k/a': klasör boş değil
hata: 'k/Z': yolun bir parçası klasör değil
hata: 'bağ': yolun bir parçası klasör değil
hata: 'k/a/..': bu yol topluca silinmez; klasörün adını yazın
hata: 'yok' bulunamadı
hata: 'bozuk': içindeki 'a\\x5c\\xff' adı geçerli UTF-8 değil
yanlış [\"x/önemli\"]
";

/// Açık dosya (öneri 010, 5): bloktan her çıkışta kapanır; kopyalama; görevde açma.
const OPEN_PROGRAM: &str = r#"
kullan standart/dosya

fonksiyon açık_() -> tam
    değişken g = dosya.listele("/proc/self/fd") yakala _ => panik("okunamadı")
    döndür g.uzunluk()
son
fonksiyon çıkış(yol: tam) -> tam fırlatır DosyaHatası
    değişken f = dene dosya.aç("d.txt")
    değişken toplam = 0
    her i 0..3 içinde
        değişken g = dene dosya.açYazılır("yaz{i}", yoksaOluştur: doğru)
        eğer yol == 0 ise
            döndür dene f.boy()
        yoksa eğer yol == 1 ise
            fırlat DosyaHatası.Bulunamadı("kasten")
        yoksa eğer yol == 2 ise
            değişken h = dene dosya.aç("yok")
            yaz(dene h.boy())
        yoksa eğer yol == 3 ise
            dur
        yoksa eğer yol == 4 ve i < 2 ise
            devam
        son
        dene g.yaz(0, [1, 2, 3])
        toplam += dene g.boy()
        eğer yol == 6 ise
            değişken k = dosya.aç("yok") yakala _ => döndür -6
            yaz(dene k.boy())
        son
    son
    döndür toplam
son
fonksiyon söyle(y: tam, h: DosyaHatası) -> tam
    yaz(y, h.mesaj())
    döndür -1
son
fonksiyon sayılı(yol: metin) -> tam fırlatır DosyaHatası
    değişken f = dene dosya.aç(yol)
    değişken t: dizi<bayt> = [0; 10]
    döndür (dene f.oku(2, değiştir t)) * 1000 + t[0].tam()
son
dene dosyaYaz("d.txt", "merhaba")
değişken önce = açık_()
her y 0..7 içinde
    değişken r = çıkış(y) yakala h => söyle(y, h)
    yaz(y, r, açık_() - önce)
son
değişken a = başlat sayılı("d.txt")
değişken b = başlat sayılı("yaz2")
yaz(dene a.sonuç(), dene b.sonuç(), açık_() - önce)
dene dosya.kopyala("d.txt", "k.txt")
dosya.kopyala("yaz2", "k.txt") yakala h => yaz(h.mesaj())
yaz(dene dosyaOku("k.txt"))
dene dosya.kopyala("yaz2", "k.txt", üzerineYaz: doğru)
yaz(dene dosyaBaytOku("k.txt"), açık_() - önce)
her g dene dosya.listele(".") içinde
    yaz(g.ad)
son
"#;

const OPEN_EXPECTED: &str = "\
0 7 0
1 'kasten' bulunamadı
1 -1 0
2 'yok' bulunamadı
2 -1 0
3 0 0
4 3 0
5 9 0
6 -6 0
5114 1003 0
'k.txt' zaten var
merhaba
[1, 2, 3] 0
d.txt
k.txt
yaz0
yaz1
yaz2
";

/// Programcı hatası panik verir: (program, ileti).
const PANICS: [(&str, &str); 4] = [
    ("değişken f = dene dosya.aç(\"d\")\ndene f.yaz(0, [1])", "'d' yalnız okumak için açıldı; yazmak için dosya.açYazılır kullanın"),
    ("değişken f = dene dosya.aç(\"d\")\ndene f.boyDeğiştir(0)", "'d' yalnız okumak için açıldı"),
    ("değişken f = dene dosya.açYazılır(\"d\")\ndene f.yaz(-1, [1])", "konum eksi olamaz: -1"),
    ("değişken f = dene dosya.açYazılır(\"d\")\ndene f.boyDeğiştir(-2)", "boy eksi olamaz: -2"),
];

/// Programı iki yolda, her seferinde yeni bir klasörde koşar.
fn both(base: &Path, name: &str, program: &str, check: impl Fn(&str, &Path, &Output)) {
    let (src, bin) = (base.join(format!("{name}.ent")), base.join(name));
    std::fs::write(&src, program).unwrap();
    let o = Command::new(ENTOBI).args(["derle".as_ref(), src.as_path(), "-o".as_ref(), bin.as_path()]).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    for (path, prog, args) in [("makine", Path::new(ENTOBI), vec![src.as_path()]), ("yerel", bin.as_path(), vec![])] {
        let d = base.join(format!("{name}-{path}"));
        std::fs::create_dir(&d).unwrap();
        std::fs::write(d.join("d"), "x").unwrap();
        if name == "acik" {
            std::fs::remove_file(d.join("d")).unwrap();
        }
        check(path, &d, &boxed(&d, prog, &args));
    }
}

#[test]
fn acik_dosya() {
    let base = std::env::temp_dir().join(format!("entobi-acik-{}", std::process::id()));
    if !have_box() {
        return;
    }
    std::fs::create_dir_all(&base).unwrap();
    both(&base, "acik", OPEN_PROGRAM, |path, _, o| {
        assert_eq!(String::from_utf8_lossy(&o.stdout), OPEN_EXPECTED, "{path}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(o.status.success(), "{path}");
    });
    for (i, (p, want)) in PANICS.iter().enumerate() {
        both(&base, &format!("panik{i}"), &format!("kullan standart/dosya\n{p}\n"), |path, d, o| {
            let err = String::from_utf8_lossy(&o.stderr);
            assert!(err.contains(want) && !o.status.success(), "{path} {i}: {err}");
            assert_eq!(std::fs::read(d.join("d")).unwrap(), b"x");
        });
    }
    std::fs::remove_dir_all(&base).unwrap();
}

/// Dosyayı alanında tutan tek sahipli yapı (öneri 006, kabul 4): örnek depo iki yolda da aynı sonucu ve dosyayı verir.
#[test]
fn ornek_depo() {
    let base = std::env::temp_dir().join(format!("entobi-depo-{}", std::process::id()));
    if !have_box() {
        return;
    }
    std::fs::create_dir_all(&base).unwrap();
    both(&base, "depo", include_str!("../ornekler/depo.ent"), |path, d, o| {
        let want = "Türkçe turuncu yok 87\nturuncu 40\n[\"dil\", \"renk\"] 40\n";
        assert_eq!(String::from_utf8_lossy(&o.stdout), want, "{path}: {}", String::from_utf8_lossy(&o.stderr));
        let head = |k: u8, v: u8| [0, k, 0, 0, 0, v, 0, 0, 0];
        let data = [&head(3, 8), "dilTürkçe".as_bytes(), &head(4, 7), b"renkturuncu"].concat();
        assert_eq!(std::fs::read(d.join("ayarlar.depo")).unwrap(), data, "{path}");
    });
    std::fs::remove_dir_all(&base).unwrap();
}

fn have_box() -> bool {
    let ok = Command::new("bwrap").args(["--ro-bind", "/", "/", "--unshare-all", "true"]).output().is_ok_and(|o| o.status.success());
    if !ok {
        eprintln!("atlandı: bwrap yok ya da kutu kurulamıyor");
    }
    ok
}

/// Kutuda koşar: bilgisayarın tamamı salt okunur, yalnız `dir` yazılabilir.
fn boxed(dir: &Path, prog: &Path, args: &[&Path]) -> Output {
    let mut c = Command::new("bwrap");
    c.args(["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--unshare-all", "--die-with-parent", "--bind"]);
    c.args([dir, dir]).arg("--chdir").arg(dir).arg(prog).args(args);
    c.output().unwrap()
}

#[test]
fn klasor_islemleri() {
    use std::os::unix::ffi::OsStrExt;
    let base = std::env::temp_dir().join(format!("entobi-dosya-{}", std::process::id()));
    if !have_box() {
        return;
    }
    std::fs::create_dir_all(&base).unwrap();
    let (src, bin) = (base.join("p.ent"), base.join("p"));
    std::fs::write(&src, PROGRAM).unwrap();
    let o = Command::new(ENTOBI).args(["derle".as_ref(), src.as_path(), "-o".as_ref(), bin.as_path()]).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    for (name, prog, args) in [("makine", Path::new(ENTOBI), vec![src.as_path()]), ("yerel", bin.as_path(), vec![])] {
        let d = base.join(name);
        std::fs::create_dir_all(d.join("dış/x")).unwrap();
        std::fs::create_dir(d.join("bozuk")).unwrap();
        std::fs::write(d.join("bozuk").join(std::ffi::OsStr::from_bytes(b"a\\\xff")), "").unwrap();
        std::fs::write(d.join("dış/x/önemli"), "x").unwrap();
        std::os::unix::fs::symlink("dış", d.join("bağ")).unwrap();
        let o = boxed(&d, prog, &args);
        assert_eq!(String::from_utf8_lossy(&o.stdout), EXPECTED, "{name}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(o.status.success(), "{name}");
        assert_eq!(std::fs::read(d.join("dış/x/önemli")).unwrap(), b"x");
    }
    std::fs::remove_dir_all(&base).unwrap();
}
