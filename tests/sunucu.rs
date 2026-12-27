//! Dil sunucusu (öneri 040): gerçek sürece düzenleyici gibi bağlanır. Geniş sınama: `sinav/deney/sunucu_sina.py`.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Editor {
    child: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
}

impl Editor {
    fn new() -> Editor {
        let mut child = Command::new(env!("CARGO_BIN_EXE_entobi"))
            .arg("sunucu")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("sunucu açılmadı");
        let (to, from) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        let mut e = Editor { child, to, from };
        assert!(e.ask("initialize", "{}").contains("\"renameProvider\""));
        e
    }

    fn send(&mut self, m: &str) {
        write!(self.to, "Content-Length: {}\r\n\r\n{m}", m.len()).and_then(|_| self.to.flush()).unwrap();
    }

    fn tell(&mut self, method: &str, params: &str) {
        self.send(&format!("{{\"jsonrpc\":\"2.0\",\"method\":\"{method}\",\"params\":{params}}}"));
    }

    fn receive(&mut self) -> String {
        let mut len = 0;
        loop {
            let mut h = String::new();
            assert!(self.from.read_line(&mut h).unwrap() > 0, "sunucu kapandı");
            match h.trim().strip_prefix("Content-Length: ") {
                Some(n) => len = n.parse().unwrap(),
                None if len > 0 => break,
                None => {}
            }
        }
        let mut b = vec![0; len];
        self.from.read_exact(&mut b).unwrap();
        String::from_utf8(b).unwrap()
    }

    /// Yanıtı (aradaki bildirimleri atlayarak) verir.
    fn ask(&mut self, method: &str, params: &str) -> String {
        self.send(&format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"{method}\",\"params\":{params}}}"));
        loop {
            let m = self.receive();
            if m.contains("\"id\":1") {
                return m;
            }
        }
    }

    fn at(&mut self, method: &str, line: u32, col: u32, more: &str) -> String {
        self.ask(method, &format!("{{\"textDocument\":{{\"uri\":\"{URI}\"}},\"position\":{{\"line\":{line},\"character\":{col}}}{more}}}"))
    }
}

const URI: &str = "file:///yok/ana.ent";

fn has(s: &str, parts: &[&str]) {
    for p in parts {
        assert!(s.contains(p), "{p} yok: {s}");
    }
}

#[test]
fn oturum() {
    let mut e = Editor::new();
    let text = [
        "// Bir müşteri.",
        "yapı Müşteri",
        "    ad: metin",
        "    // Yaşını büyütür.",
        "    fonksiyon büyüt(değiştir öz, n: tam) -> tam",
        "        döndür n",
        "    son",
        "son",
        "değişken 😀 = 1",
        "değişken m = Müşteri(ad: \\\"Ali\\\")",
        "yaz(m.ad, m.büyüt(2))",
        "",
    ];
    let source = text.join("\\n").replace("😀", "x");
    let open = |t: &str| format!("{{\"textDocument\":{{\"uri\":\"{URI}\",\"languageId\":\"entobi\",\"version\":1,\"text\":\"{t}\"}}}}");
    let change = |t: &str| format!("{{\"textDocument\":{{\"uri\":\"{URI}\"}},\"contentChanges\":[{{\"text\":\"{t}\"}}]}}");
    e.tell("textDocument/didOpen", &open(&source));
    has(&e.receive(), &["publishDiagnostics", "\"diagnostics\":[]"]);
    has(&e.at("textDocument/hover", 10, 12, ""), &["fonksiyon büyüt(değiştir öz, n: tam) -> tam", "Yaşını büyütür."]);
    has(&e.at("textDocument/hover", 9, 9, ""), &["m: Müşteri"]);
    has(&e.at("textDocument/definition", 10, 6, ""), &["\"start\":{\"line\":2,\"character\":4}"]);
    has(&e.at("textDocument/signatureHelp", 10, 18, ""), &["büyüt(n: tam) -> tam", "\"activeParameter\":0"]);
    let r = e.at("textDocument/rename", 10, 6, ",\"newName\":\"isim\"");
    assert_eq!(r.matches("\"newText\":\"isim\"").count(), 3, "{r}");
    // Alan ve yöntem aynı adı taşıyamaz; yerleşik ad ve olmayan ad değiştirilemez.
    has(&e.at("textDocument/rename", 10, 6, ",\"newName\":\"yapı\""), &["bir ad olamaz"]);
    has(&e.at("textDocument/rename", 10, 1, ",\"newName\":\"b\""), &["Entobi'nin kendisinin"]);
    has(&e.at("textDocument/rename", 9, 9, ",\"newName\":\"x\""), &["\"error\"", "derlenmiyor"]);
    // Gölgeleme: program yine derlenirdi ama `a` artık küreseli değil parametreyi gösterirdi.
    e.tell("textDocument/didChange", &change("değişken a = 1\\nfonksiyon f(b: tam) -> tam\\n    döndür a + b\\nson\\nyaz(f(2), a)\\n"));
    has(&e.at("textDocument/rename", 1, 12, ",\"newName\":\"a\""), &["anlamı değişirdi"]);
    has(&e.at("textDocument/rename", 1, 12, ",\"newName\":\"c\""), &["\"newText\":\"c\""]);
    // Yarım satır: `m.` ve emojili sütun (UTF-16'da iki birim).
    e.tell("textDocument/didChange", &change(&(source.clone() + "yaz(\\\"😀\\\", m.")));
    has(&e.at("textDocument/completion", 11, 12, ""), &["\"label\":\"büyüt\"", "\"label\":\"ad\"", "Yaşını büyütür."]);
    // Hata ve düzeltmesi.
    e.tell("textDocument/didChange", &change("degisken a = 1\\nyaz(a)\\n"));
    has(&e.receive(), &["\"code\":\"S0", "\"source\":\"entobi\""]);
    has(&e.at("bilinmeyen", 0, 0, ""), &["-32601"]);
    has(&e.ask("shutdown", "{}"), &["\"result\":null"]);
    e.tell("exit", "{}");
    assert_eq!(e.child.wait().unwrap().code(), Some(0));
}

/// Metni (`|` imlecin yeri) açar, isteği orada yollar.
fn asked(dir: &std::path::Path, text: &str, method: &str, more: &str) -> String {
    let mut e = Editor::new();
    let cut = text.find('|').expect("imleç yok");
    let line = text[..cut].matches('\n').count();
    let col = text[text[..cut].rfind('\n').map_or(0, |i| i + 1)..cut].encode_utf16().count();
    let uri = format!("file://{}/ana.ent", dir.display());
    let body = text.replacen('|', "", 1).replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    e.tell("textDocument/didOpen", &format!("{{\"textDocument\":{{\"uri\":\"{uri}\",\"version\":1,\"text\":\"{body}\"}}}}"));
    let at = format!("\"position\":{{\"line\":{line},\"character\":{col}}}");
    let r = e.ask(method, &format!("{{\"textDocument\":{{\"uri\":\"{uri}\"}},{at}{more}}}"));
    e.ask("shutdown", "{}");
    e.tell("exit", "{}");
    e.child.wait().unwrap();
    r
}

fn labels(answer: &str) -> Vec<&str> {
    answer.split("\"label\":\"").skip(1).map(|x| x.split('"').next().unwrap()).collect()
}

/// Yalnız o yerde yazılabilecek adlar önerilir: gereken var, yazılamayan yok.
#[test]
fn oneriler() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sunucu_oneriler");
    std::fs::create_dir_all(dir.join("node_modules")).unwrap();
    std::fs::write(dir.join("entobi.paket"), "").unwrap();
    std::fs::write(dir.join("kasa.ent"), "açık yapı Kasa\n    açık ad: metin\n    gizli: tam = 0\nson\naçık fonksiyon aç(ad: metin) -> Kasa\n    döndür Kasa(ad: ad)\nson\nfonksiyon içeride()\nson\n").unwrap();
    // Bozuk ve başkasına ait dosya: ad değiştirme buraya hiç bakmamalı.
    std::fs::write(dir.join("node_modules/baska.ent"), "kullan \"kasa\"\nyaz(kasa.aç(\"a\").ad)\n").unwrap();
    let complete = |t: &str| asked(&dir, t, "textDocument/completion", "");
    for (text, yes, no) in [
        ("kullan \"kasa\"\nyaz(kasa.aç(\"a\").|)\n", vec!["ad"], vec!["gizli"]),
        ("kullan \"kasa\"\nyaz(kasa.|)\n", vec!["aç", "Kasa"], vec!["içeride"]),
        ("yapı A<T>\n    x: |\nson\nyapı B\n    y: tam\nson\n", vec!["T", "B", "tam"], vec![]),
        ("yapı A<T>\n    x: T\nson\nyapı B\n    y: |\nson\n", vec!["A"], vec!["T"]),
        (
            "arayüz Sesli\n    fonksiyon ses(öz) -> metin\nson\nfonksiyon f<T: Sesli>(x: T)\n    yaz(x.|)\nson\n",
            vec!["ses"],
            vec!["büyükHarf"],
        ),
        ("yaz(\"x\".tam() yakala h => h.|)\n", vec!["mesaj", "iz"], vec![]),
        ("yapı B yerleşim 8\n    a: tam\nson\nyaz(B.|)\n", vec!["yeni", "boy", "baytlardan"], vec!["a"]),
        ("// yorumda |\nyaz(1)\n", vec![], vec!["yaz"]),
    ] {
        let r = complete(text);
        let l = labels(&r);
        yes.iter().for_each(|n| assert!(l.contains(n), "{n} önerilmedi: {text}\n{l:?}"));
        no.iter().for_each(|n| assert!(!l.contains(n), "{n} önerildi: {text}"));
        let mut once = l.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), l.len(), "iki kez önerilen ad: {text}\n{l:?}");
    }
    // Yöntemin ayrıntısında `öz` yazılmaz, öteki parametreler yazılır.
    let r = complete("yapı A\n    x: tam\n    fonksiyon ekle(öz, n: tam) -> tam\n        döndür öz.x + n\n    son\nson\nyaz(A(1).|)\n");
    has(&r, &["\"detail\":\"(n: tam) -> tam\""]);
    // Bilgi: parametrenin üstünde fonksiyon değil, kendi tipi; genel gövdede `T`.
    let hover = |t: &str| asked(&dir, t, "textDocument/hover", "");
    has(&hover("fonksiyon f(sayı: tam)\n    yaz(say|ı)\nson\nf(1)\n"), &["sayı: tam"]);
    has(&hover("fonksiyon f<T>(x: T) -> T\n    sabit y = x\n    döndür |y\nson\nyaz(f(1), f(\"a\"))\n"), &["y: T"]);
    has(&hover("fonksiyon f(sayı: tam)\n    yaz(sayı)\nson\n|f(1)\n"), &["fonksiyon f(sayı: tam)"]);
    has(
        &asked(&dir, "fonksiyon f(a: tam, b: tam)\nson\nf(1, |2)\n", "textDocument/signatureHelp", ""),
        &["\"activeSignature\":0", "\"activeParameter\":1"],
    );
    // Modül adıyla yazılan tipte modülün adı modülü gösterir; değişkenin açıklaması öneride de görünür; sabit ile yöntem ayrıdır.
    has(&hover("kullan \"kasa\"\nfonksiyon f(k: kas|a.Kasa)\n    yaz(k.ad)\nson\nf(kasa.aç(\"a\"))\n"), &["kullan kasa"]);
    has(&complete("// Kapıdaki sayaç.\ndeğişken sayaç = 1\nyaz(say|)\n"), &["Kapıdaki sayaç."]);
    has(&complete("fonksiyon f()\n    // İçerideki sayaç.\n    değişken sayaç = 1\n    yaz(say|)\nson\nf()\n"), &["İçerideki sayaç."]);
    has(&complete("yapı B yerleşim 8\n    a: tam\nson\nyaz(B.|)\n"), &["\"label\":\"boy\",\"kind\":21", "\"label\":\"yeni\",\"kind\":2"]);
    // Ad değiştirme: yasak adlar, ve yalnız projenin dosyaları.
    for bad in ["öz", "_", "son", "1a", ""] {
        let r = asked(&dir, "değişken |a = 1\nyaz(a)\n", "textDocument/rename", &format!(",\"newName\":\"{bad}\""));
        has(&r, &["\"error\"", "bir ad olamaz"]);
    }
    std::fs::write(dir.join("ana.ent"), "kullan \"kasa\"\nyaz(kasa.aç(\"a\").ad)\n").unwrap();
    let r = asked(&dir, "kullan \"kasa\"\nyaz(kasa.a|ç(\"a\").ad)\n", "textDocument/rename", ",\"newName\":\"yarat\"");
    assert_eq!(r.matches("\"newText\":\"yarat\"").count(), 2, "{r}");
    assert!(!r.contains("node_modules"), "{r}");
}

/// Bağlı klasörden açılan belge, düzenleyicinin yazdığı adresle anılır.
#[cfg(unix)]
#[test]
fn bagli_klasor() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let (real, link) = (dir.join("sunucu_gercek"), dir.join("sunucu_bag"));
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("entobi.paket"), "").unwrap();
    std::fs::write(real.join("ek.ent"), "açık fonksiyon f(a: tam) -> tam\n    döndür a\nson\n").unwrap();
    let _ = std::os::unix::fs::symlink(&real, &link);
    let r = asked(&link, "kullan \"ek\"\nyaz(ek.|f(1))\n", "textDocument/rename", ",\"newName\":\"g\"");
    has(&r, &["/sunucu_bag/ana.ent\":", "/sunucu_gercek/ek.ent\":"]);
    let r = asked(&link, "değişken a = 1\nyaz(|a)\n", "textDocument/definition", "");
    has(&r, &["/sunucu_bag/ana.ent\""]);
}

/// Uyarı ile hata düzenleyicide ayrı renktedir.
#[test]
fn onem() {
    for (text, severity) in [("x = 1\\n", 1), ("fonksiyon f()\\n    değişken a = 1\\nson\\nf()\\n", 2)] {
        let mut e = Editor::new();
        e.tell("textDocument/didOpen", &format!("{{\"textDocument\":{{\"uri\":\"{URI}\",\"version\":1,\"text\":\"{text}\"}}}}"));
        has(&e.receive(), &[&format!("\"severity\":{severity}")]);
        e.child.kill().unwrap();
        e.child.wait().unwrap();
    }
}

/// Yanıtları beklemeden art arda yollanan iletiler: her istek kendi anının metniyle çözülür, kapanış sıradakileri bekler.
#[test]
fn beklemeden() {
    let mut e = Editor::new();
    let doc = format!("\"textDocument\":{{\"uri\":\"{URI}\"}}");
    e.tell(
        "textDocument/didOpen",
        &format!("{{\"textDocument\":{{\"uri\":\"{URI}\",\"version\":1,\"text\":\"değişken a = 1\\nyaz(a)\\n\"}}}}"),
    );
    for id in 2..12 {
        e.send(&format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"textDocument/definition\",\"params\":{{{doc},\"position\":{{\"line\":{id},\"character\":4}}}}}}"
        ));
        // Bir boş satır eklenince `yaz(a)` bir aşağı iner; sıradaki isteğin satırı da.
        let text = format!("değişken a = 1\\n{}yaz(a)\\n", "\\n".repeat(id));
        e.tell("textDocument/didChange", &format!("{{{doc},\"contentChanges\":[{{\"text\":\"{text}\"}}]}}"));
    }
    e.tell("textDocument/didClose", &format!("{{{doc}}}"));
    e.send("{\"jsonrpc\":\"2.0\",\"id\":99,\"method\":\"shutdown\"}");
    e.tell("exit", "{}");
    let (mut next, mut closed) = (2, false);
    loop {
        let m = e.receive();
        if m.contains("publishDiagnostics") {
            closed |= m.contains("\"diagnostics\":[]");
            continue;
        }
        if m.contains("\"id\":99") {
            break;
        }
        // İlk istek metnin sonrasını gösterir: orada ad yoktur.
        has(&m, &[&format!("\"id\":{next}"), if next == 2 { "\"result\":null" } else { "\"start\":{\"line\":0,\"character\":9}" }]);
        next += 1;
    }
    assert!(next == 12 && closed, "{next}");
    assert_eq!(e.child.wait().unwrap().code(), Some(0));
}
