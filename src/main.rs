//! `entobi` komut satırı aracı.

use std::io::IsTerminal;
use std::path::Path;

use entobi::surucu::{self, RunError, Session};
use entobi::yerel::Target;
use entobi::{SURUM, cozumleyici, sozcuk};

const YARDIM: &str = "\
Entobi — Türkçe programlama dili

Kullanım:
  entobi <dosya.ent> [argümanlar]      programı çalıştırır
  entobi çalıştır <dosya.ent> [...]    programı çalıştırır
  entobi derle <dosya.ent> [-o çıktı]  tek başına çalışan program üretir
                                       (--hedef arm64 | x86-64 | windows; yoksa bu bilgisayarınki)
  entobi derle --çekirdek <dosya.ent>  işletim sistemi olmadan açılan program üretir
  entobi denetle <dosya.ent>           yalnız hataları denetler, çalıştırmaz
                                       (--güvensiz: ham bellek gerekçelerini yerleriyle listeler)
  entobi sök <dosya.ent>               üretilen bayt kodunu gösterir
  entobi sına <dosya.ent | klasör>     'sına' ile başlayan fonksiyonları test olarak çalıştırır
  entobi biçimle <dosya.ent> [--yaz]   girintiyi ve boşlukları düzenler (--yaz: dosyaya yazar,
                                       --denetle: biçimsizse hata kodu döner)
  entobi düzelt <dosya.ent>            tanıların makine düzeltmelerini dosyalara uygular
                                       (dosya ve kullandığı proje dosyaları)
  entobi sunucu                        düzenleyicilerin dil sunucusu (LSP); düzenleyici başlatır
  entobi                               etkileşimli kabuğu açar
  entobi sürüm                         sürümü gösterir
  entobi yardım                        bu metni gösterir

Belgeler: belgeler/ klasörü (Dil Rehberi, Tasarım)";

fn main() {
    // Derleyici ağaçları özyinelemeli dolaşır; derin ama geçerli programlar için geniş yığın
    // (yalnız kullanılan sayfalar ayrılır). Aşırı derin girdi çözümleyicide sınırlanır.
    // İç hata (panik) iletisi Türkçe. Sürüm derlemesi panic=abort: kancadan sonra süreç biter
    // (panic=unwind ölçümde %35-50 yavaştı); bu yüzden terminal çıktısı satır satır yazılır (run_file).
    std::panic::set_hook(Box::new(|info| {
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let at = info.location().map(|l| format!(" ({}:{})", l.file(), l.line())).unwrap_or_default();
        eprintln!("\nEntobi iç hatası: {msg}{at}");
        eprintln!("Bu bir Entobi hatasıdır, programınızın değil; lütfen programla birlikte bildirin.");
    }));
    let child =
        std::thread::Builder::new().name("entobi".into()).stack_size(256 << 20).spawn(real_main).expect("iş parçacığı başlatılamadı");
    let code = child.join().unwrap_or(101);
    std::process::exit(code);
}

fn real_main() -> i32 {
    // Programın argümanları ham geçer: geçersiz UTF-8'i `argümanlar()` bildirir.
    let raw: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let args: Vec<String> = raw.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    let color = std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    #[cfg(windows)]
    let color = color && entobi::windows::enable_color();
    let code = match args.first().map(|s| s.as_str()) {
        None => repl(color),
        Some("sunucu") => entobi::sunucu::main(&args[1..]),
        Some("çalıştır" | "calistir") => match args.get(1) {
            Some(f) => surucu::run_file(Path::new(f), raw[2..].to_vec(), color),
            None => usage("çalıştırılacak dosyayı yazın: entobi çalıştır program.ent"),
        },
        Some("denetle") if args.get(1).map(|s| s.as_str()) == Some("--json") => check_json(&args[2..]),
        Some("denetle") if args.get(1).map(|s| s.as_str()) == Some("--güvensiz") => match args.get(2) {
            Some(f) => list_claims(Path::new(f), color),
            None => usage("dosyayı yazın: entobi denetle --güvensiz program.ent"),
        },
        Some("denetle") => match args.get(1) {
            Some(f) => check(Path::new(f), color),
            None => usage("denetlenecek dosyayı yazın: entobi denetle program.ent"),
        },
        Some("sök" | "sok") => match args.get(1) {
            Some(f) => disassemble(Path::new(f), color),
            None => usage("dosyayı yazın: entobi sök program.ent"),
        },
        Some("derle") => build_cmd(&args[1..], color),
        Some("sına" | "sina") => match args.get(1) {
            Some(f) => test_cmd(Path::new(f), color),
            None => usage("test dosyasını ya da klasörünü yazın: entobi sına testler/"),
        },
        Some("düzelt" | "duzelt") => match args.get(1) {
            Some(f) => fix_cmd(Path::new(f), color),
            None => usage("dosyayı yazın: entobi düzelt program.ent"),
        },
        Some("biçimle" | "bicimle") if args.get(1).map(|s| s.as_str()) == Some("--stdin") => format_stdin(),
        Some("biçimle" | "bicimle") => match args[1..].iter().find(|a| !a.starts_with("--")) {
            Some(f) => format_file(Path::new(f), &args[1..], color),
            None => usage("dosyayı yazın: entobi biçimle program.ent"),
        },
        Some("sürüm" | "surum" | "--sürüm" | "--version" | "-v") => {
            println!("entobi {SURUM}");
            0
        }
        Some("yardım" | "yardim" | "--yardım" | "--help" | "-h") => {
            println!("{YARDIM}");
            0
        }
        Some(f) if f.ends_with(".ent") || Path::new(f).exists() => surucu::run_file(Path::new(f), raw[1..].to_vec(), color),
        Some(other) => usage(&format!("bilinmeyen komut '{other}'")),
    };
    code
}

/// `entobi derle [--çekirdek] [--hedef işlemci] dosya.ent [-o çıktı]`; `-o` dosyadan önce de yazılabilir.
fn build_cmd(rest: &[String], color: bool) -> i32 {
    let (mut file, mut out, mut kernel, mut target) = (None, None, false, None);
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" if out.is_some() => return usage("'-o' iki kez yazıldı"),
            "-o" => match it.next() {
                Some(o) if !o.is_empty() => out = Some(Path::new(o)),
                _ => return usage("'-o' ardından çıktı adını yazın: entobi derle program.ent -o çıktı"),
            },
            "--çekirdek" => kernel = true,
            "--hedef" if target.is_some() => return usage("'--hedef' iki kez yazıldı"),
            "--hedef" => match it.next().map(String::as_str) {
                Some("x86-64") => target = Some(Target::X86),
                Some("arm64") => target = Some(Target::Arm),
                Some("windows") => target = Some(Target::Windows),
                Some(x) => return usage(&format!("bilinmeyen hedef '{x}'; hedefler: x86-64, arm64, windows")),
                None => return usage("'--hedef' ardından hedefi yazın: x86-64, arm64 ya da windows"),
            },
            x if x.starts_with('-') => return usage(&format!("bilinmeyen bayrak '{x}'")),
            _ if file.is_some() => {
                return usage(&format!("fazladan argüman '{a}': tek dosya derlenir, programın argümanları çalıştırırken verilir"));
            }
            _ => file = Some(Path::new(a)),
        }
    }
    if kernel && target.is_some_and(|t| t != Target::X86) {
        return usage("'--çekirdek' yalnız x86-64 içindir");
    }
    let host = match kernel {
        true => Target::X86,
        false if cfg!(windows) => Target::Windows,
        false if cfg!(target_arch = "aarch64") => Target::Arm,
        false => Target::X86,
    };
    let target = target.unwrap_or(host);
    match file {
        Some(f) => surucu::build_file(f, out, kernel, target, color),
        None => usage("derlenecek dosyayı yazın: entobi derle program.ent"),
    }
}

fn usage(msg: &str) -> i32 {
    eprintln!("hata: {msg}\n\n{YARDIM}");
    2
}

/// `entobi denetle --json [--stdin] dosya.ent`: editör tümleştirmesi için JSON satırları.
fn check_json(rest: &[String]) -> i32 {
    use std::io::Read;
    let stdin = rest.first().map(|s| s.as_str()) == Some("--stdin");
    let Some(path) = rest.get(if stdin { 1 } else { 0 }) else {
        return usage("biçim: entobi denetle --json [--stdin] dosya.ent");
    };
    let text = if stdin {
        let mut t = String::new();
        if std::io::stdin().read_to_string(&mut t).is_err() {
            return 2;
        }
        t
    } else {
        match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("hata: '{path}' okunamadı: {}", entobi::hata::io_hata(&e));
                return 2;
            }
        }
    };
    match surucu::check_json(Path::new(path), &text) {
        Ok(warnings) => {
            print!("{warnings}");
            0
        }
        Err(errors) => {
            print!("{errors}");
            1
        }
    }
}

fn check(path: &Path, color: bool) -> i32 {
    let mut s = Session::new(Box::new(std::io::sink()));
    s.color = color;
    match s.compile_file(path) {
        Ok(_) => {
            eprintln!("{}: hata yok", path.display());
            0
        }
        Err(e) => {
            eprint!("{e}");
            1
        }
    }
}

/// Programın ve kullandığı modüllerin bütün `güvensiz "gerekçe"`leri (öneri 009, §7.2/7).
fn list_claims(path: &Path, color: bool) -> i32 {
    let mut s = Session::new(Box::new(std::io::sink()));
    s.color = color;
    if let Err(e) = s.compile_file(path) {
        eprint!("{e}");
        return 1;
    }
    let mut n = 0;
    for src in &s.vm.prog.sources {
        for (at, why) in entobi::guvensiz::claims(&src.text) {
            let (line, col) = src.line_col(at);
            println!("{}:{line}:{col}: {why}", src.name);
            n += 1;
        }
    }
    eprintln!("{}: {n} gerekçe", path.display());
    0
}

fn disassemble(path: &Path, color: bool) -> i32 {
    let mut s = Session::new(Box::new(std::io::sink()));
    s.color = color;
    if let Err(e) = s.compile_file(path) {
        eprint!("{e}");
        return 1;
    }
    for c in &s.vm.prog.chunks {
        if !c.code.is_empty() {
            println!("{}", c.disassemble());
        }
    }
    0
}

fn test_cmd(path: &Path, color: bool) -> i32 {
    if !path.exists() && surucu::standard_name(path).is_none() {
        eprintln!("hata: '{}' bulunamadı", path.display());
        return 2;
    }
    let mut files = Vec::new();
    if path.is_dir() {
        if let Ok(rd) = std::fs::read_dir(path) {
            files = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ent")).collect();
        }
        files.sort();
    } else {
        files.push(path.to_path_buf());
    }
    let (mut passed, mut failed, mut broken) = (0, 0, 0);
    for f in &files {
        match surucu::run_tests(f, color) {
            Ok(r) => {
                passed += r.passed;
                failed += r.failed;
            }
            Err(e) => {
                broken += 1;
                eprint!("{}: derlenemedi ya da hazırlık başarısız\n{e}", f.display());
            }
        }
    }
    println!(
        "\ntoplam: {passed} geçti, {failed} başarısız{}",
        if broken > 0 { format!(", {broken} dosya çalışmadı") } else { String::new() }
    );
    if failed > 0 || broken > 0 { 1 } else { 0 }
}

/// `entobi düzelt`: tanılardaki makine düzeltmelerini (K10) dosyaya ve kullandığı proje dosyalarına
/// uygular; düzeltmeler yenilerini doğurabildiği için birkaç tur sürer. Standart kütüphaneye dokunmaz.
fn fix_cmd(path: &Path, color: bool) -> i32 {
    let mut total = 0usize;
    let mut touched: std::collections::BTreeMap<String, usize> = Default::default();
    for _ in 0..6 {
        let mut s = Session::new(Box::new(std::io::sink()));
        s.warnings = false;
        let _ = s.compile_file(path);
        let mut by_file: std::collections::BTreeMap<String, Vec<(u32, u32, String)>> = Default::default();
        for (file, sp, text) in &s.fixes {
            if file.starts_with('<') {
                continue;
            }
            by_file.entry(file.clone()).or_default().push((sp.start, sp.end, text.clone()));
        }
        if by_file.is_empty() {
            break;
        }
        let mut applied_round = 0;
        for (file, mut fixes) in by_file {
            let Ok(raw) = std::fs::read_to_string(&file) else { continue };
            // Konumlar normalleştirilmiş metne göredir (Türkçe harfler birleşik biçimde).
            let mut text = entobi::turkce::normalize(&raw).into_owned();
            fixes.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
            fixes.dedup();
            let mut last_start = u32::MAX;
            let mut n = 0;
            for (a, b, t) in fixes {
                // Çakışan düzeltmelerden yalnız biri; kalanı sonraki turda.
                // Konumu bu metne uymayan düzeltme (harf ortası, dosya dışı) uygulanmaz: dosyayı bozmasın, çökmesin.
                if b > last_start || (b as usize) > text.len() || a > b {
                    continue;
                }
                if !text.is_char_boundary(a as usize) || !text.is_char_boundary(b as usize) {
                    continue;
                }
                let (a, mut b) = (a as usize, b as usize);
                // Silinen satırın satır sonu da gider; satırın ortasından sonuna silmede (`dene`, `yakala …`) kalır.
                let line_start = text[..a].rfind('\n').map_or(0, |i| i + 1);
                if t.is_empty() && text[b..].starts_with('\n') && text[line_start..a].trim().is_empty() {
                    b += 1;
                }
                text.replace_range(a..b, &t);
                last_start = a as u32;
                n += 1;
            }
            if n == 0 {
                continue;
            }
            let tmp = format!("{file}.duzelt.tmp");
            if std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(&tmp, &file)).is_err() {
                eprintln!("hata: '{file}' yazılamadı");
                let _ = std::fs::remove_file(&tmp);
                return 1;
            }
            *touched.entry(file).or_default() += n;
            applied_round += n;
        }
        if applied_round == 0 {
            break;
        }
        total += applied_round;
    }
    for (f, n) in &touched {
        println!("{f}: {n} düzeltme");
    }
    if total == 0 {
        println!("uygulanacak düzeltme yok");
    }
    // Kalanları göster (düzeltmesi olmayan uyarı ve hatalar).
    check(path, color)
}

/// Editörler için: standart girdiyi biçimleyip standart çıktıya yazar.
fn format_stdin() -> i32 {
    use std::io::Read;
    let mut text = String::new();
    if std::io::stdin().read_to_string(&mut text).is_err() {
        return 2;
    }
    match entobi::bicimleyici::format(&text) {
        Ok(out) => {
            print!("{out}");
            0
        }
        Err(_) => 1,
    }
}

fn format_file(path: &Path, flags: &[String], color: bool) -> i32 {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("hata: '{}' okunamadı: {}", path.display(), entobi::hata::io_hata(&e));
            return 1;
        }
    };
    match entobi::bicimleyici::format(&text) {
        Ok(out) => {
            if flags.iter().any(|f| f == "--denetle") {
                if out != text {
                    eprintln!("{}: biçimlenmemiş (düzeltmek için: entobi biçimle {} --yaz)", path.display(), path.display());
                    return 1;
                }
                return 0;
            }
            if flags.iter().any(|f| f == "--yaz") {
                if out != text {
                    if let Err(e) = std::fs::write(path, &out) {
                        eprintln!("hata: '{}' yazılamadı: {}", path.display(), entobi::hata::io_hata(&e));
                        return 1;
                    }
                    eprintln!("{}: biçimlendi", path.display());
                }
                return 0;
            }
            print!("{out}");
            0
        }
        Err(errs) => {
            let src = entobi::hata::Source::new(path.display().to_string(), text);
            for d in errs {
                eprint!("{}", d.render(&src, color));
            }
            eprintln!("sözdizimi hataları olduğu için biçimlenmedi");
            1
        }
    }
}

/// Girdi henüz tamamlanmamış mı? (Açık blok, kapanmamış metin ya da parantez.)
fn incomplete(text: &str) -> bool {
    let (tokens, lex_errs) = sozcuk::lex(text);
    if lex_errs.iter().any(|e| matches!(e.code, "S002" | "S003" | "S004")) {
        return true;
    }
    let mut depth = 0i32;
    for t in &tokens {
        match t.tok {
            sozcuk::Tok::LParen | sozcuk::Tok::LBracket => depth += 1,
            sozcuk::Tok::RParen | sozcuk::Tok::RBracket => depth -= 1,
            _ => {}
        }
    }
    if depth > 0 {
        return true;
    }
    // `1 +` ya da `a ve` ile biten satır: dosyada olduğu gibi sonraki satırda sürer.
    let last = tokens.iter().rev().find(|t| !matches!(t.tok, sozcuk::Tok::Newline | sozcuk::Tok::Eof));
    if last.is_some_and(|t| t.tok.continues_line()) {
        return true;
    }
    let (_, errs) = cozumleyici::parse(tokens);
    let end = text.len() as u32;
    errs.iter().any(|e| matches!(e.code, "S013" | "S014") && e.span.start >= end.saturating_sub(1))
}

fn repl(color: bool) -> i32 {
    println!("Entobi {SURUM} — etkileşimli kabuk. Çıkmak için 'çık(0)' ya da Ctrl+D.");
    let mut s = Session::new(Box::new(std::io::stdout()));
    s.color = color;
    s.checker.repl = true;
    s.vm.line_flush = true;
    let mut ed = entobi::satir::Editor::new();
    let mut buf = String::new();
    let mut n = 0;
    loop {
        let prompt = if buf.is_empty() { "entobi> " } else { "   ...> " };
        let line = match ed.read_line(prompt) {
            entobi::satir::Line::Text(t) => t,
            entobi::satir::Line::Cancelled => {
                buf.clear();
                continue;
            }
            entobi::satir::Line::Eof => {
                println!();
                // Tamamlanmamış girdi (kapanmamış metin, açık blok) sessizce yutulmasın: hatası gösterilir.
                if !buf.trim().is_empty() {
                    if let Err(e) = s.compile_str(&format!("<girdi {}>", n + 1), &buf) {
                        eprint!("{e}");
                        return 1;
                    }
                }
                return 0;
            }
        };
        buf.push_str(&line);
        if buf.trim().is_empty() {
            buf.clear();
            continue;
        }
        if incomplete(&buf) {
            continue;
        }
        n += 1;
        let text = std::mem::take(&mut buf);
        ed.add_history(&text);
        match s.compile_str(&format!("<girdi {n}>"), &text) {
            Ok(mains) => match s.run(&mains) {
                Ok(()) => {}
                Err(RunError::Exit(code)) => return code,
                Err(RunError::Error(e) | RunError::Panic(e)) => {
                    // Kabuk sürüyor: girdinin başlattığı görev, açtığı dosya sonraki girdiye sarkmaz.
                    entobi::kutuphane::gorev::join_all(&mut s.vm);
                    s.vm.files = Default::default();
                    s.vm.sockets = Default::default();
                    s.vm.programs = Default::default();
                    eprint!("{e}")
                }
            },
            Err(e) => eprint!("{e}"),
        }
    }
}
