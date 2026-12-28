//! Yerel derleme denemesi: işlemci kodu ile sanal makine aynı çıktıyı, hata iletisini ve çıkış kodunu verir.
//! Geniş sınama: `sinav/deney/yerel_bulanik.py`.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};

const ENTOBI: &str = env!("CARGO_BIN_EXE_entobi");

fn build(src: &Path, out: &Path) -> Output {
    Command::new(ENTOBI).env("ENTOBI_YEREL_DENETIM", "1").arg("derle").arg(src).arg("-o").arg(out).output().unwrap()
}

#[test]
fn yerel_ile_makine_ayni() {
    let dir = std::env::temp_dir().join(format!("entobi-yerel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut files: Vec<_> = std::fs::read_dir("testler/yerel").unwrap().map(|e| e.unwrap().path()).collect();
    files.extend(["olcum/fib.ent".into(), "olcum/dizi.ent".into(), "olcum/nesne.ent".into()]);
    let tasks = ["ana_dene", "arayuz", "deger", "erken_cikis", "iletim", "panik", "paylasilan_dal", "yol_dogru"];
    files.extend(tasks.map(|x| format!("testler/deger/gorev_{x}.ent").into()));
    // Çalışma anı dışlayıcılığı.
    let loans = ["arayuz", "deger_cagri", "dongu", "geri_cagri", "param", "serbest", "yontem"];
    files.extend(loans.map(|x| format!("testler/deger/dislayici_{x}.ent").into()));
    files.push("testler/deger/odunc_bagla.ent".into());
    // `sinav/deney/tip_bulanik.py` bulguları; beklenen çıktıları `ornekler` testi de karşılaştırır.
    let types = ["bos_kap_tipi", "daraltilmis_degistir", "hata_kalibi_alan_yeri", "oz_butun_degisir"];
    files.extend(types.map(|x| format!("testler/{x}.ent").into()));
    files.sort();
    assert!(files.len() >= 7);
    for f in files {
        let out = dir.join(f.file_stem().unwrap());
        let b = build(&f, &out);
        assert!(b.status.success(), "{}: {}", f.display(), String::from_utf8_lossy(&b.stderr));
        let (n, v) = (Command::new(&out).output().unwrap(), Command::new(ENTOBI).arg(&f).output().unwrap());
        let show = |o: &Output| {
            // Derleme uyarıları yalnız sanal makine koşusunda görünür.
            let err = String::from_utf8_lossy(&o.stderr).into_owned();
            let at = |k: &str| if err.starts_with(k) { Some(0) } else { err.find(&format!("\n{k}")).map(|i| i + 1) };
            let err = at("panik: ").or(at("hata: ")).map_or(String::new(), |i| err[i..].to_string());
            (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), err)
        };
        assert_eq!(show(&n), show(&v), "{}", f.display());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Programın adresini işletim sistemi seçer (ASLR): üç dosya biçiminde de sabit adres yoktur. Üretilen kodda mutlak adres kalsaydı öteki
/// sınamalar çökerdi; burada yalnız dosyanın söylediği denetlenir.
#[test]
fn adres_her_aciliste_baska() {
    let dir = std::env::temp_dir().join(format!("entobi-adres-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("a.ent");
    std::fs::write(&src, "değişken m = dosyaOku(\"/proc/self/maps\") yakala _ => \"\"\nyaz(m.böl(\"-\")[0])\n").unwrap();
    let u16_at = |b: &[u8], i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    for target in ["x86-64", "arm64", "windows"] {
        let out = dir.join(if target == "windows" { "w.exe" } else { target });
        let r = Command::new(ENTOBI).args(["derle", "--hedef", target]).arg(&src).arg("-o").arg(&out).output().unwrap();
        assert!(r.status.success(), "{target}: {}", String::from_utf8_lossy(&r.stderr));
        let b = std::fs::read(&out).unwrap();
        if target == "windows" {
            let pe = u16_at(&b, 60) as usize;
            // RELOCS_STRIPPED yok; HIGH_ENTROPY_VA, DYNAMIC_BASE, NX_COMPAT var; yer düzeltme bölümü boş değil.
            assert_eq!(u16_at(&b, pe + 22) & 1, 0);
            assert_eq!(u16_at(&b, pe + 24 + 70) & 0x160, 0x160);
            assert_eq!(u16_at(&b, pe + 24 + 112 + 5 * 8 + 4), 12);
        } else {
            assert_eq!((u16_at(&b, 16), &b[64 + 16..64 + 24]), (3, &[0; 8][..]), "{target}: ET_DYN, adresi 0");
        }
    }
    if std::fs::read_to_string("/proc/sys/kernel/randomize_va_space").is_ok_and(|v| v.trim() == "2") {
        let run = || Command::new(dir.join("x86-64")).output().unwrap().stdout;
        let seen: std::collections::HashSet<_> = (0..8).map(|_| run()).collect();
        assert_eq!(seen.len(), 8);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Windows programı (öneri 045): dosyanın biçimi, aynı kaynağa aynı baytlar. Gerçek Windows'ta koşusu
/// `sinav/deney/windows_sina.py --derle`dedir.
#[test]
fn windows_programi() {
    let dir = std::env::temp_dir().join(format!("entobi-pe-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let compile = |name: &str, code: &str| {
        let (src, out) = (dir.join(format!("{name}.ent")), dir.join(name));
        std::fs::write(&src, code).unwrap();
        let r = Command::new(env!("CARGO_BIN_EXE_entobi"))
            .args(["derle", "--hedef", "windows"])
            .arg(&src)
            .arg("-o")
            .arg(&out)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        std::fs::read(out.with_extension("exe")).unwrap()
    };
    let code = "yaz(\"selam\", argümanlar())\nyaz(oku() ?? \"\", geçenSüre() < 1.0)\n";
    let (a, b) = (compile("bir", code), compile("iki", code));
    assert_eq!(a.len(), b.len());
    assert!(a.starts_with(b"MZ"));
    let pe = u32::from_le_bytes(a[60..64].try_into().unwrap()) as usize;
    assert_eq!(&a[pe..pe + 6], b"PE\0\0\x64\x86");
    for name in ["WriteConsoleW", "ReadConsoleW", "GetCommandLineW", "ExitProcess", "kernel32.dll"] {
        assert!(a.windows(name.len()).any(|w| w == name.as_bytes()), "{name} içe aktarılmamış");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Hata iletisi, ondan önce yazılan çıktının ardından görünür; aynı kaynak her derlemede aynı dosyayı verir.
#[test]
fn hata_ciktidan_sonra_ve_derleme_tekrarlanir() {
    let base = std::env::temp_dir().join(format!("entobi-yerel-sira-{}", std::process::id()));
    let [a, b, log] = ["a", "b", "log"].map(|x| base.with_extension(x));
    assert!(build(Path::new("testler/yerel/hata_tek.ent"), &a).status.success());
    let f = std::fs::File::create(&log).unwrap();
    Command::new(&a).stdout(f.try_clone().unwrap()).stderr(f).status().unwrap();
    let text = std::fs::read_to_string(&log).unwrap();
    assert!(text.starts_with("öncehata: olmadı 3\n"), "{text}");
    for out in [&a, &b] {
        assert!(build(Path::new("testler/yerel/hata_izi.ent"), out).status.success());
    }
    assert!(std::fs::read(&a).unwrap() == std::fs::read(&b).unwrap(), "iki derleme farklı");
    [a, b, log].iter().for_each(|p| std::fs::remove_file(p).unwrap());
}

/// `oku`: girdi borudan verilen parçalarla gelir; sanal makine ile yerel aynı satırları görür.
#[test]
fn girdi_satirlari() {
    let bin = std::env::temp_dir().join(format!("entobi-yerel-girdi-{}", std::process::id()));
    let src = Path::new("testler/yerel_girdi/satir.ent");
    let b = build(src, &bin);
    assert!(b.status.success(), "{}", String::from_utf8_lossy(&b.stderr));
    let run = |cmd: &mut Command, parts: &[&[u8]]| {
        let mut c = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let mut w = c.stdin.take().unwrap();
        std::thread::scope(|s| {
            s.spawn(move || {
                for p in parts {
                    // Panikle erken biten program borusunu kapatır.
                    let _ = w.write_all(p).and_then(|_| w.flush());
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            });
            c.wait_with_output().unwrap()
        })
    };
    // Beklenen satırlar; `bad`: ardından UTF-8 paniği gelir.
    let check_bad = |parts: &[&[u8]], lines: &[&str], bad: bool| {
        let mut want = "adın? \n".to_string();
        for (i, l) in lines.iter().enumerate() {
            want += &format!("{}: {} [{l}]\n", i + 1, l.chars().count());
        }
        if !bad {
            let (chars, ali) = (lines.iter().map(|l| l.chars().count()).sum::<usize>(), lines.iter().filter(|l| **l == "ali").count());
            want += &format!("satır {}, harf {chars}, ali {ali}\nbitti\n", lines.len());
        }
        for mut cmd in [Command::new(&bin), Command::new(ENTOBI)] {
            if cmd.get_program() == ENTOBI {
                cmd.arg(src);
            }
            let o = run(&mut cmd, parts);
            let name = format!("{cmd:?} {:?}", parts.iter().map(|p| &p[..p.len().min(30)]).collect::<Vec<_>>());
            assert!(String::from_utf8_lossy(&o.stdout) == want, "{name}: çıktı farklı");
            assert_eq!(o.status.code(), Some(if bad { 101 } else { 0 }), "{name}");
            assert_eq!(String::from_utf8_lossy(&o.stderr).contains("panik: oku: girdi satırı geçerli UTF-8 değil"), bad, "{name}");
        }
    };
    let check = |parts: &[&[u8]], lines: &[&str]| check_bad(parts, lines, false);
    check(&[b""], &[]);
    check(&[b"\n"], &[""]);
    check(&[b"ali\n\nveli"], &["ali", "", "veli"]);
    check(&[b"a\r\n\r\nb\rc\r\r\n"], &["a", "", "b\rc"]);
    // Satır ve harf okuma parçalarının ortasından bölünür; kısa ikinci parçanın ardında ilkinin eski baytları kalır.
    check(&["uzun ilk satır ğ".as_bytes(), &"ş".as_bytes()[..1], &"ş".as_bytes()[1..], b"\nx\ny"], &["uzun ilk satır ğş", "x", "y"]);
    for n in [65526, 65527, 65528, 65529, 200_000] {
        let (long, tail) = ("b".repeat(n), "ç".repeat(40_000));
        let text = format!("{long}\nkısa\n{tail}\n{long}");
        check(&[text.as_bytes()], &[&long, "kısa", &tail, &long]);
    }
    // Her aralıktan harfler ve kod uzunluklarının sınırları (RFC 3629), sonra hemen dışları.
    let all: String = (32..0x110000).step_by(61).filter_map(char::from_u32).collect();
    let edges =
        "\0\u{7f}\u{80}\u{7ff}\u{800}\u{fff}\u{1000}\u{d7ff}\u{e000}\u{ffff}\u{10000}\u{3ffff}\u{40000}\u{fffff}\u{100000}\u{10ffff}";
    check(&[format!("{edges}\n{all}").as_bytes()], &[edges, &all]);
    let bad: [&[u8]; 17] = [
        b"\x80",
        b"\xbf",
        b"\xc0\xaf",
        b"\xc1\xbf",
        b"\xc3\x28",
        b"\xc3\xc3",
        b"\xe0\x9f\xbf",
        b"\xe2\x28\xa1",
        b"\xe2\x82\x28",
        b"\xed\xa0\x80",
        b"\xf0\x8f\xbf\xbf",
        b"\xf1\x80\x28\x80",
        b"\xf1\x80\x80\xc0",
        b"\xf4\x90\x80\x80",
        b"\xf5\x80\x80\x80",
        b"\xff",
        b"\xe2\x82",
    ];
    for b in bad {
        check_bad(&[&[b, b"\nsonraki"].concat()], &[], true);
        check_bad(&[&[b, b"abcdefgh"].concat()], &[], true);
    }
    // Tampon (65528) tam dolunca kalan başa kayar, ardında eski baytlar durur: eski satır sonu ve eski harf yarısı sayılmaz.
    let fill = |head: &str, tail: &[u8]| {
        let mid = "b".repeat(65528 - head.len() - 1 - tail.len());
        ([format!("{head}{mid}\n").as_bytes(), tail].concat(), mid)
    };
    let (text, mid) = fill("\n\n\n\n\n\n\n\n\n", b"abc");
    check(&[&text, b"d", b"e\nson"], &["", "", "", "", "", "", "", "", "", &mid, "abcde", "son"]);
    let (text, mid) = fill("ğğğğğğ\n", b"\xc4");
    check_bad(&[&text], &["ğğğğğğ", &mid], true);
    // Yazılan soru, yanıt beklenmeden önce görünür.
    for args in [vec![bin.to_str().unwrap()], vec![ENTOBI, src.to_str().unwrap()]] {
        let mut c = Command::new(args[0]).args(&args[1..]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let (mut out, (tx, rx)) = (c.stdout.take().unwrap(), std::sync::mpsc::channel());
        std::thread::spawn(move || {
            let mut b = [0; 8];
            let _ = tx.send(out.read_exact(&mut b).map(|_| b));
        });
        let seen = rx.recv_timeout(std::time::Duration::from_secs(20));
        c.kill().unwrap();
        c.wait().unwrap();
        assert_eq!(seen.expect("soru okumadan önce yazılmadı").unwrap(), *"adın? \n".as_bytes(), "{args:?}");
    }
    std::fs::remove_file(&bin).unwrap();
}

/// Dosyalar ve `argümanlar`: iki yol, eş iki klasörde aynı işlemleri yapar; çıktı, ileti ve klasörün son hali (içerik, izin, artık dosya) aynıdır.
#[test]
fn dosyalar() {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::os::unix::fs::{PermissionsExt, symlink};
    let base = std::env::temp_dir().join(format!("entobi-yerel-dosya-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let (bin, src) = (base.join("program"), Path::new("testler/yerel_dosya/islem.ent").canonicalize().unwrap());
    let b = build(&src, &bin);
    assert!(b.status.success(), "{}", String::from_utf8_lossy(&b.stderr));
    let mode = |p: &Path, m: u32| std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap();
    let state = |d: &Path| {
        let (mut all, mut dirs) = (Vec::new(), vec![d.to_path_buf()]);
        while let Some(x) = dirs.pop() {
            for e in std::fs::read_dir(&x).unwrap().map(|e| e.unwrap()) {
                let (p, m) = (e.path(), e.metadata().unwrap());
                if m.is_dir() {
                    dirs.push(p.clone());
                }
                let body = if m.is_file() { std::fs::read(&p).ok() } else { None };
                all.push((p.strip_prefix(d).unwrap().to_path_buf(), m.permissions().mode(), m.is_symlink(), body));
            }
        }
        all.sort();
        all
    };
    let mut turn = 0;
    let mut check = |args: &[&[u8]], code: i32, seen: &[&str]| {
        turn += 1;
        let runs = ["yerel", "makine"].map(|name| {
            let d = base.join(format!("{turn}-{name}"));
            std::fs::create_dir_all(d.join("alt")).unwrap();
            std::fs::create_dir(d.join("kapalı")).unwrap();
            for (f, body) in
                [("v", "çok\nsatır ğ".as_bytes()), ("boş", b""), ("bozuk", b"ab\xc3"), ("gizli", b"x"), ("sr", b"eski"), ("alt/k", b"k")]
            {
                std::fs::write(d.join(f), body).unwrap();
            }
            // Okuma tamponunun (64 KB, son 8 baytı boş) ve iki katının iki yanı.
            for n in [65527, 65528, 65529, 131063, 131064, 131065, 300_000] {
                std::fs::write(d.join(format!("b{n}")), "ab\nç".repeat(n / 5) + &"z".repeat(n % 5)).unwrap();
            }
            symlink("v", d.join("bağ")).unwrap();
            symlink("döngü", d.join("döngü")).unwrap();
            symlink("hedefsiz", d.join("kırık")).unwrap();
            mode(&d.join("gizli"), 0o000);
            mode(&d.join("sr"), 0o440);
            mode(&d.join("v"), 0o751);
            mode(&d.join("kapalı"), 0o555);
            let mut c = Command::new(if name == "yerel" { bin.as_path() } else { Path::new(ENTOBI) });
            if name == "makine" {
                c.arg(&src);
            }
            let o = c.args(args.iter().map(|a| std::ffi::OsStr::from_bytes(a))).current_dir(&d).output().unwrap();
            let s = state(&d);
            mode(&d.join("kapalı"), 0o755);
            let text = |b: Vec<u8>| std::ffi::OsString::from_vec(b).into_string().unwrap();
            (o.status.code(), text(o.stdout), text(o.stderr), s)
        });
        let name = args.iter().map(|a| String::from_utf8_lossy(&a[..a.len().min(40)]).into_owned()).collect::<Vec<_>>().join(" ");
        let [n, v] = runs;
        assert!(n.1 == v.1, "{name}: çıktı farklı\n{:.2000}\n--- makine\n{:.2000}", n.1, v.1);
        assert_eq!((n.0, &n.2), (v.0, &v.2), "{name}");
        assert!(n.3 == v.3, "{name}: klasörün son hali farklı\n{:?}\n{:?}", names(&n.3), names(&v.3));
        assert_eq!(n.0, Some(code), "{name}: {}", n.2);
        for s in seen {
            assert!(n.1.contains(s) || n.2.contains(s), "{name}: '{s}' yok\n{:.2000}\n{:.2000}", n.1, n.2);
        }
        assert!(!n.3.iter().any(|f| f.0.to_string_lossy().ends_with(".gecici")), "{name}: geçici dosya kaldı");
    };
    fn names(s: &[(std::path::PathBuf, u32, bool, Option<Vec<u8>>)]) -> Vec<String> {
        s.iter().map(|f| format!("{} {:o} {:?}", f.0.display(), f.1, f.3.as_ref().map(|b| b.len()))).collect()
    }
    check(&[], 0, &["[]\n"]);
    check(&[b"oku", b"v", b"oku", "boş".as_bytes(), b"oku", "bağ".as_bytes()], 0, &["oku: çok\nsatır ğ\noku: \n"]);
    for n in [65527, 65528, 65529, 131063, 131064, 131065, 300_000] {
        let f = format!("b{n}");
        check(&[b"oku", f.as_bytes(), b"boy", f.as_bytes()], 0, &[]);
    }
    let long = "u".repeat(300);
    let deep = "k/".repeat(3000);
    let paths: [&[u8]; 27] = [
        b"yok",
        b"yok/x",
        b"v",
        b"v/x",
        b"v/",
        b"v/.",
        b"",
        b".",
        b"..",
        b"/",
        b"alt",
        b"alt/",
        b"alt/k",
        b"alt//k",
        b"./alt/./k",
        b"alt/..",
        b"alt/../sr",
        "alt/yeni ğ".as_bytes(),
        b"bozuk",
        b"gizli",
        b"sr",
        "kapalı/x".as_bytes(),
        "döngü".as_bytes(),
        "kırık".as_bytes(),
        b"a%0b",
        long.as_bytes(),
        deep.as_bytes(),
    ];
    for p in paths {
        check(&[b"oku", p, b"var", p], 0, &[]);
        for op in [&b"yaz"[..], b"ekle", "güvenli".as_bytes()] {
            check(&[op, p, "içerik\n".as_bytes(), b"var", p, b"oku", p, op, p, b""], 0, &[]);
        }
    }
    check(&["güvenli".as_bytes(), "bağ".as_bytes(), b"yeni", b"oku", b"v", b"oku", "bağ".as_bytes()], 0, &["oku: çok\n", "oku: yeni"]);
    check(&[b"yaz", b"/dev/full", b"x", b"ekle", b"/dev/full", b"x"], 0, &["diskte yer kalmadı"]);
    check(&[b"oku", b"/proc/self/mem", b"oku", b"/proc/sys/kernel/ostype"], 0, &["Linux"]);
    let big = "ğ1".repeat(40_000);
    check(
        &[
            b"yaz",
            b"y",
            big.as_bytes(),
            b"ekle",
            b"y",
            big.as_bytes(),
            b"boy",
            b"y",
            "güvenli".as_bytes(),
            b"y",
            big.as_bytes(),
            b"boy",
            b"y",
        ],
        0,
        &["boy: 160001", "boy: 80000"],
    );
    // Programı bitiren hata: ileti ve iz; tampondan uzun ileti de hata çıktısına gider.
    check(&[b"son", b"yok"], 1, &["hata: "]);
    let wide = "u".repeat(100_000);
    check(&[b"son", wide.as_bytes()], 1, &["uuu"]);
    // Geçersiz UTF-8 argüman paniktir.
    check(&[b"var", b"v", b"\xff"], 101, &["komut satırı argümanı geçerli UTF-8 değil"]);
    std::fs::remove_dir_all(&base).unwrap();
}

/// Görevlerin ortak kaynakları: aynı girdiden okuyanlar hiçbir satırı yitirmez, aynı dosyaya güvenli yazanlar birbirini bozmaz.
#[test]
fn gorevler_ortak_kaynak() {
    let base = std::env::temp_dir().join(format!("entobi-yerel-gorev-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    let input: String = (1..=100_000).map(|i| format!("{i}\n")).collect();
    std::fs::write(base.join("girdi"), input).unwrap();
    for (src, arg, want) in [
        ("testler/yerel_girdi/gorev_oku.ent", None, "5000050000\n"),
        ("testler/yerel_dosya/gorev_yaris.ent", Some(base.join("hedef")), "a 1\nb 1\nc 1\ndoğru\n"),
    ] {
        let bin = base.join("program");
        let b = build(Path::new(src), &bin);
        assert!(b.status.success(), "{src}: {}", String::from_utf8_lossy(&b.stderr));
        let mut vm = Command::new(ENTOBI);
        vm.arg(src);
        for (name, mut cmd) in [("yerel", Command::new(&bin)), ("makine", vm)] {
            cmd.args(&arg);
            for _ in 0..3 {
                let o = cmd.stdin(std::fs::File::open(base.join("girdi")).unwrap()).output().unwrap();
                assert_eq!(String::from_utf8_lossy(&o.stdout), want, "{src} {name}: {}", String::from_utf8_lossy(&o.stderr));
                assert_eq!(o.status.code(), Some(0), "{src} {name}");
            }
        }
    }
    let (src, bin, out) = (Path::new("testler/yerel_dosya/gorev_panik_bekler.ent"), base.join("program"), base.join("hedef"));
    assert!(build(src, &bin).status.success());
    for (name, mut cmd) in [("yerel", Command::new(&bin)), ("makine", Command::new(ENTOBI))] {
        std::fs::remove_file(&out).unwrap();
        if name == "makine" {
            cmd.arg(src);
        }
        let o = cmd.arg(&out).output().unwrap();
        assert_eq!(o.status.code(), Some(101), "{name}: {}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(std::fs::read_to_string(&out).unwrap_or_default(), "bitti", "{name}: alt görev beklenmedi");
    }
    let left: Vec<_> = std::fs::read_dir(&base).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left.len(), 3, "geçici dosya kaldı: {left:?}");
    std::fs::remove_dir_all(&base).unwrap();
}

/// Örnek programların hepsi yerelde derlenir.
#[test]
fn ornekler_derlenir() {
    let out = std::env::temp_dir().join(format!("entobi-yerel-ornek-{}", std::process::id()));
    for e in std::fs::read_dir("ornekler").unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "ent") {
            let b = build(&p, &out);
            assert!(b.status.success(), "{}: {}", p.display(), String::from_utf8_lossy(&b.stderr));
        }
    }
    std::fs::remove_file(&out).unwrap();
}
