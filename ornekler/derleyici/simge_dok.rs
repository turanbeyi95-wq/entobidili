//! `src/sozcuk.rs`in çıktısını düz metne döker. `simge_dok.ent` aynı metni yazar; ikisini
//! `sinav/deney/sozcuk_bulanik.py` karşılaştırır. Dağıtılan programa girmez.
//!
//!     simge_dok dosya          simgeler ve tanılar; dosyada 0xFF baytıyla ayrılmış birden çok kaynak olabilir
//!     simge_dok --süre dosya   yalnız sözcükleme: beş turun en kısası (µs), simge ve tanı sayısı
//!     simge_dok --harfler      harf ve rakam sayılan aralıklar (`sozcuk.ent`teki iki tablo)

use entobi::hata::Severity;
use entobi::sozcuk::{Tok, lex};
use std::fmt::Write;

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r")
}

fn ranges(is: impl Fn(char) -> bool) -> String {
    let (mut out, mut last, mut c) = (String::new(), 0u32, 0u32);
    let at = |c: u32| char::from_u32(c).is_some_and(&is);
    while c < 0x11_0000 {
        if at(c) {
            let start = c;
            while at(c) {
                c += 1;
            }
            let _ = write!(out, "{},{},", start - last, c - start);
            last = c;
        } else {
            c += 1;
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--harfler"] => println!("{}\n{}", ranges(char::is_alphabetic), ranges(|c| c.is_numeric() && !c.is_alphabetic())),
        ["--süre", path] => {
            let text = std::fs::read_to_string(path).unwrap();
            let mut best = u128::MAX;
            let mut n = (0, 0);
            for _ in 0..5 {
                let t = std::time::Instant::now();
                let (toks, errs) = lex(&text);
                best = best.min(t.elapsed().as_micros());
                n = (toks.len(), errs.len());
            }
            println!("{best} {} {}", n.0, n.1);
        }
        [path] => {
            let all = std::fs::read(path).unwrap();
            let mut o = String::new();
            for (i, part) in all.split(|b| *b == 0xff).enumerate() {
                let _ = writeln!(o, "== {i}");
                dump(std::str::from_utf8(part).unwrap(), &mut o);
            }
            print!("{o}");
        }
        _ => std::process::exit(2),
    }
}

fn dump(src: &str, o: &mut String) {
    let (toks, errs) = lex(src);
    for t in &toks {
        let what = match &t.tok {
            Tok::Int(n) => format!("tam {n}"),
            Tok::Big(n) => format!("büyük {n}"),
            Tok::Char(c) => format!("harf {}", *c as u32),
            Tok::Float(f) => format!("ondalık {:016x}", f.to_bits()),
            Tok::Str(s) => format!("metin {}", esc(s)),
            Tok::StrBegin(s) => format!("metinBaşı {}", esc(s)),
            Tok::StrMid(s) => format!("metinOrtası {}", esc(s)),
            Tok::StrEnd(s) => format!("metinSonu {}", esc(s)),
            Tok::Ident(s) => format!("ad {s}"),
            Tok::Kw(k) => format!("anahtar {}", k.text()),
            Tok::Newline => "satırSonu".into(),
            Tok::Eof => "dosyaSonu".into(),
            t => t.symbol().into(),
        };
        let indent = t.indent.map_or("-".into(), |i| i.to_string());
        let _ = writeln!(o, "{} {} {indent} {what}", t.span.start, t.span.end);
    }
    for d in &errs {
        let kind = if d.severity == Severity::Error { "hata" } else { "uyarı" };
        let _ = writeln!(o, "{kind} {} {} {} {}", d.code, d.span.start, d.span.end, esc(&d.message));
        assert!(d.secondary.is_empty() && d.source.is_none());
        for (name, text) in
            d.label.iter().map(|x| ("etiket", x)).chain(d.notes.iter().map(|x| ("not", x))).chain(d.suggestion.iter().map(|x| ("öneri", x)))
        {
            let _ = writeln!(o, "  {name} {}", esc(text));
        }
        for (s, x) in &d.fixes {
            let _ = writeln!(o, "  düzeltme {} {} {}", s.start, s.end, esc(x));
        }
    }
}
