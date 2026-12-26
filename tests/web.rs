//! `web` modülünün uçtan uca testi: gerçek sunucu başlatılır, ham TCP ile istek gönderilir.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

struct Sunucu {
    child: Child,
    port: u16,
}

impl Drop for Sunucu {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const SUNUCU: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/veri/web_sunucu.ent");

/// Programı koşacak komut: sanal makine ya da yerel derlenmiş ikili.
fn komut(prog: &str, yerel: bool) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_entobi"));
    if !yerel {
        c.arg(prog);
        return c;
    }
    static SIRA: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SIRA.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let cikti = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("web-{}-{n}", std::process::id()));
    let o = c.args(["derle", prog, "-o"]).arg(&cikti).env("ENTOBI_YEREL_DENETIM", "1").output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    Command::new(cikti)
}

/// Yerel derleme yalnız Linux x86-64'te.
fn yollar() -> &'static [bool] {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) { &[false, true] } else { &[false] }
}

/// Programı başlatır, "localhost:PORT" satırını görene dek çıktıyı okur.
fn baslat(prog: &str, args: &[&str], yerel: bool) -> Sunucu {
    let mut child = komut(prog, yerel).args(args).stdout(Stdio::piped()).spawn().expect("program başlatılamadı");
    let mut r = BufReader::new(child.stdout.take().unwrap());
    let mut seen = String::new();
    let port = loop {
        let mut line = String::new();
        if r.read_line(&mut line).unwrap() == 0 {
            panic!("sunucu başlamadı, çıktı: {seen:?}");
        }
        seen.push_str(&line);
        if let Some(p) = line.split("localhost:").nth(1).and_then(|r| r.split_whitespace().next()).and_then(|p| p.parse().ok()) {
            break p;
        }
    };
    // Kalan çıktı (istek günlüğü) boru dolmasın diye arka planda okunur.
    std::thread::spawn(move || std::io::copy(&mut r, &mut std::io::sink()));
    Sunucu { child, port }
}

/// Ham isteği gönderir, yanıtı (durum kodu, başlıklar, gövde) döndürür.
fn iste(port: u16, raw: &str) -> (u16, String, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(raw.as_bytes()).unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap_or((&out, ""));
    let code = head.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    (code, head.to_string(), body.to_string())
}

fn get(port: u16, path: &str) -> (u16, String, String) {
    iste(port, &format!("GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"))
}

fn post(port: u16, path: &str, body: &str, extra: &str) -> (u16, String, String) {
    let n = body.len();
    iste(
        port,
        &format!(
            "POST {path} HTTP/1.1\r\nHost: localhost:{port}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {n}\r\n{extra}\r\n{body}"
        ),
    )
}

/// Her test iki yolda da koşar.
fn iki_yolda(f: impl Fn(bool)) {
    yollar().iter().for_each(|y| f(*y));
}

#[test]
fn web_sunucusu() {
    iki_yolda(sunucu_dene);
}

fn sunucu_dene(yerel: bool) {
    let s = baslat(SUNUCU, &[], yerel);
    let p = s.port;

    let (c, h, b) = get(p, "/?ad=%3Cb%3E%C5%9Eule");
    assert_eq!(c, 200);
    assert!(h.contains("Content-Type: text/html; charset=utf-8"), "{h}");
    assert!(h.contains("X-Frame-Options: DENY") && h.contains("X-Content-Type-Options: nosniff"), "{h}");
    assert_eq!(b, "<p>&lt;b&gt;Şule</p>");

    let (c, _, b) = post(p, "/form", "ad=%C3%87elik+Ay&bos=&yalniz", &format!("Origin: http://localhost:{p}\r\nX-Deneme: 1\r\n"));
    assert_eq!((c, b.as_str()), (200, r#"POST ["ad": "Çelik Ay", "bos": "", "yalniz": ""] 1"#));

    let (c, h, _) = get(p, "/git");
    assert_eq!(c, 303);
    assert!(h.contains("Location: /?ad=%C3%A7%26%C5%9F"), "{h}");

    assert_eq!(get(p, "/%C3%BCr%C3%BCn/42").2, "ürün 42");
    assert_eq!(get(p, "/json").1.contains("application/json"), true);
    assert_eq!(get(p, "/yok").0, 404);

    // İşleyicide hata: 500 döner, sunucu çalışmaya devam eder.
    assert_eq!(get(p, "/hata").0, 500);
    // Başlık enjeksiyonu denemesi yanıta sızmaz.
    let (c, h, _) = get(p, "/kötü");
    assert_eq!(c, 500);
    assert!(!h.contains("Set-Cookie"), "{h}");
    let (c, h, _) = get(p, "/kötü-tür");
    assert!(c == 500 && !h.contains("Set-Cookie"), "{h}");

    // Güvenlik: yabancı Host, başka siteden POST.
    assert_eq!(iste(p, "GET / HTTP/1.1\r\nHost: evil.com\r\n\r\n").0, 403);
    assert_eq!(post(p, "/form", "a=1", "Origin: http://evil.com\r\n").0, 403);
    assert_eq!(post(p, "/form", "a=1", "Sec-Fetch-Site: cross-site\r\n").0, 403);
    assert_eq!(iste(p, "GET / HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n").0, 501);
    assert_eq!(iste(p, "BOZUK\r\n\r\n").0, 400);

    // HEAD: başlıklar var, gövde yok.
    let (c, h, b) = iste(p, &format!("HEAD /?ad=x HTTP/1.1\r\nHost: localhost:{p}\r\n\r\n"));
    assert_eq!(c, 200);
    assert!(h.contains("Content-Length: 8") && b.is_empty(), "{h} | {b:?}");

    // Hiç veri göndermeyen bağlantı (tarayıcı ön bağlantısı) diğer istekleri bekletmez.
    let _bos = TcpStream::connect(("127.0.0.1", p)).unwrap();
    let t = std::time::Instant::now();
    assert_eq!(get(p, "/").0, 200);
    assert!(t.elapsed() < Duration::from_secs(2));

    // Reddedilen istekler işleyiciye hiç ulaşmaz: işleyici şu ana dek 11 kez çağrıldı.
    assert_eq!(get(p, "/sayaç").2, "12");

    // Panik (programcı hatası): açık bağlantıya 500 yazılır, sunucu 101 ile biter (öneri 001, 4.8).
    let mut s = s;
    let (c, _, b) = get(p, "/panik");
    assert_eq!(c, 500, "{b}");
    assert_eq!(s.child.wait().unwrap().code(), Some(101));
}

/// Kullanımdaki port: `web.sunucuBaşlat` `web.AğHatası.PortKullanımda` ile döner (ağ yerleşiklerinin
/// hata tipi web modülündedir, öneri 002 4.8); kalıpla ele alınır.
#[test]
fn port_kullanimda() {
    iki_yolda(port_dene);
}

fn port_dene(yerel: bool) {
    let s = baslat(SUNUCU, &[], yerel);
    let dir = std::env::temp_dir().join(format!("entobi-port-{}-{yerel}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let prog = dir.join("ikinci.ent");
    std::fs::write(
        &prog,
        format!(
            "kullan standart/web\n\nfonksiyon f(i: web.İstek) -> web.Yanıt fırlatır Hata\n    döndür web.bulunamadı()\nson\n\nweb.sunucuBaşlat({}, f) yakala h\n    web.AğHatası.PortKullanımda(p) => yaz(\"kullanımda\", p)\n    yoksa => yaz(\"beklenmedik: \" + h.mesaj())\nson\n",
            s.port
        ),
    )
    .unwrap();
    let out = komut(prog.to_str().unwrap(), yerel).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), format!("kullanımda {}\n", s.port), "{}", String::from_utf8_lossy(&out.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Örnek sipariş paneli: veriler dosyaya yazılır, yeniden açılışta aynen gelir; bozuk dosyaya dokunulmaz.
#[test]
fn siparis_paneli_kalici() {
    iki_yolda(panel_dene);
}

fn panel_dene(yerel: bool) {
    let dir = std::env::temp_dir().join(format!("entobi-panel-{}-{yerel}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let veri = dir.join("dukkan.json");
    let veri_s = veri.to_str().unwrap();
    let prog = concat!(env!("CARGO_MANIFEST_DIR"), "/ornekler/siparis_web.ent");
    let o = |p: u16| format!("Origin: http://localhost:{p}\r\n");

    let ozet;
    {
        let s = baslat(prog, &["0", veri_s], yerel);
        let p = s.port;
        let (c, h, _) = post(p, "/yeni", "m%C3%BC%C5%9Fteri=Ay%C5%9Fe&adet_K-01=10&adet_D-02=3", &o(p));
        assert_eq!(c, 303, "{h}");
        assert!(h.contains("Location: /siparis/1001?yeni=1"), "{h}");
        assert_eq!(post(p, "/yeni", "m%C3%BC%C5%9Fteri=%C5%9Eule&adet_%C3%87-03=2", &o(p)).0, 303);
        assert_eq!(post(p, "/siparis/1001/durum", "i%C5%9Flem=kargo", &o(p)).0, 303);
        assert_eq!(post(p, "/siparis/1002/durum", "i%C5%9Flem=iptal&sebep=vazge%C3%A7ti", &o(p)).0, 303);
        // Stok yetmezse sipariş kaydedilmez.
        assert_eq!(post(p, "/yeni", "m%C3%BC%C5%9Fteri=X&adet_%C3%87-03=99", &o(p)).0, 422);
        ozet = get(p, "/").2;
        assert!(ozet.contains("Kargoda · TR-55821") && ozet.contains("İptal · vazgeçti"), "{ozet}");
    }
    // Yeniden açılış: aynı sayfa, numaralar kaldığı yerden.
    {
        let s = baslat(prog, &["0", veri_s], yerel);
        let p = s.port;
        let sonra = get(p, "/").2;
        let tarihsiz = |t: &str| t.lines().filter(|l| !l.contains("<td>#") && !l.contains("Sipariş #")).collect::<Vec<_>>().join("\n");
        assert_eq!(tarihsiz(&ozet), tarihsiz(&sonra));
        assert!(sonra.contains("#1001") && sonra.contains("#1002"));
        let (_, h, _) = post(p, "/yeni", "m%C3%BC%C5%9Fteri=Ali&adet_S-04=1", &o(p));
        assert!(h.contains("Location: /siparis/1003?yeni=1"), "{h}");
    }
    let dosyalar: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(dosyalar.len(), 1, "geçici dosya kalmamalı: {dosyalar:?}");

    // Bozuk dosya: panel açılmaz, dosya değişmez.
    let yarim: String = std::fs::read_to_string(&veri).unwrap().chars().take(150).collect();
    std::fs::write(&veri, &yarim).unwrap();
    let out = komut(prog, yerel).args(["0", veri_s]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("Dosyaya dokunulmadı"));
    assert_eq!(std::fs::read_to_string(&veri).unwrap(), yarim);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Bozuk ve şüpheli istekler: durum kodu ve yanıttaki açıklama (RFC 9112 kuralları, yerel ad, başka siteden istek, sınırlar).
#[test]
fn hatali_istekler() {
    iki_yolda(|yerel| {
        let s = baslat(SUNUCU, &[], yerel);
        let l = "Host: localhost\r\n";
        let post = |x: &str| format!("POST /form HTTP/1.1\r\nHost: localhost:8080\r\n{x}\r\n");
        let cok = "X: 1\r\n".repeat(100);
        let uzun = "a".repeat(17000);
        let tablo = [
            ("GET / HTTP/1.1\r\n\r\n".to_string(), 400, "tek bir Host"),
            ("GET / HTTP/1.0\r\n\r\n".into(), 200, ""),
            (format!("\r\n\nGET / HTTP/1.1\r\n{l}\r\n"), 200, ""),
            (format!("\n\rGET / HTTP/1.1\r\n{l}\r\n"), 400, "yöntem adı"),
            (format!("GET  / HTTP/1.1\r\n{l}\r\n"), 400, "biçiminde değil"),
            (format!("G@T / HTTP/1.1\r\n{l}\r\n"), 400, "yöntem adı"),
            (format!("GET / HTTP/2.0\r\n{l}\r\n"), 505, "HTTP/1.1 destekleniyor"),
            (format!("GET / XTTP/1.1\r\n{l}\r\n"), 400, "HTTP sürümü"),
            (format!("GET http://x/ HTTP/1.1\r\n{l}\r\n"), 400, "istek yolu"),
            (format!("GET /a\x01 HTTP/1.1\r\n{l}\r\n"), 400, "istek yolu"),
            (format!("GET /%FF HTTP/1.1\r\n{l}\r\n"), 400, "yol geçerli UTF-8 değil"),
            (format!("GET /?ad=ş HTTP/1.1\n{l}\n"), 200, "<p>ş</p>"),
            ("GET / HTTP/1.1\r\nHost : localhost\r\n\r\n".into(), 400, "başlık adı"),
            (format!("GET / HTTP/1.1\r\n{l} x: y\r\n\r\n"), 400, "katlanmış"),
            (format!("GET / HTTP/1.1\r\n{l}yalnız\r\n\r\n"), 400, "':' yok"),
            (format!("GET / HTTP/1.1\r\n{l}X: a\x01\r\n\r\n"), 400, "denetim karakteri"),
            (format!("GET / HTTP/1.1\r\n{l}{l}\r\n"), 400, "tek bir Host"),
            (format!("GET / HTTP/1.1\r\n{l}{cok}\r\n"), 431, "çok fazla başlık"),
            (format!("GET / HTTP/1.1\r\n{l}X: {uzun}\r\n\r\n"), 431, "en çok 16 KiB"),
            (format!("GET / HTTP/1.1\r\n{l}Expect: x\r\n\r\n"), 417, "Expect"),
            (post("Transfer-Encoding: chunked\r\n"), 501, "Transfer-Encoding"),
            (post("Content-Length: 3\r\nContent-Length: 4\r\n"), 400, "çelişen"),
            (post("Content-Length: 0, 3\r\n") + "a=1", 400, "çelişen"),
            (post("Content-Length: -1\r\n"), 400, "geçersiz Content-Length"),
            (post("Content-Length: 1048577\r\n"), 413, "en çok 1 MiB"),
            (post("Content-Length: 99999999999999999999\r\n"), 413, "en çok 1 MiB"),
            (post("Content-Length: 3, 3\r\n") + "a=1", 200, "POST [:]"),
            (post("Origin: http://LOCALHOST:8080\r\n"), 200, "POST"),
            (post("Origin: http://evil.com\r\n"), 403, "başka bir siteden"),
            (post("Origin: null\r\n"), 403, "başka bir siteden"),
            (post("Origin: http://localhost:3000\r\n"), 403, "başka bir siteden"),
            (post("Sec-Fetch-Site: Cross-Site\r\n"), 403, "başka bir siteden"),
            (format!("GET / HTTP/1.1\r\n{l}Sec-Fetch-Site: cross-site\r\n\r\n"), 200, ""),
        ];
        for (istek, kod, metin) in &tablo {
            let (c, _, b) = iste(s.port, istek);
            assert!(c == *kod && b.contains(metin), "yerel {yerel}: {:?} → {c} {b}", istek.chars().take(90).collect::<String>());
        }
        // Başlık bölümünün sınırı baytına kadar kesindir.
        for (n, kod) in [(16384, 200), (16385, 431)] {
            let bas = format!("GET / HTTP/1.1\r\n{l}X: ");
            assert_eq!(iste(s.port, &format!("{bas}{}\r\n\r\n", "a".repeat(n - bas.len() - 4))).0, kod, "yerel {yerel}: {n}");
        }
        for h in ["localhost", "localhost:80", "127.0.0.1:9000", "[::1]:8080", "app.localhost", "LOCALHOST"] {
            assert_eq!(iste(s.port, &format!("GET / HTTP/1.1\r\nHost: {h}\r\n\r\n")).0, 200, "{h}");
        }
        for h in ["evil.com", "evil.com:8080", "localhost.evil.com", "evillocalhost", "127.0.0.2", "[::2]:80", "[::1", "192.168.1.8", ""] {
            assert_eq!(iste(s.port, &format!("GET / HTTP/1.1\r\nHost: {h}\r\n\r\n")).0, 403, "{h}");
        }
    });
}

/// Kapanan sunucu aynı portta hemen yeniden açılır (eski bağlantılar TIME_WAIT'te olsa da).
#[test]
fn yeniden_baslatma() {
    iki_yolda(|yerel| {
        let port = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
        let prog = concat!(env!("CARGO_MANIFEST_DIR"), "/ornekler/siparis_web.ent");
        let veri = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("yeniden-{yerel}.json"));
        for _ in 0..2 {
            let s = baslat(prog, &[&port.to_string(), veri.to_str().unwrap()], yerel);
            assert_eq!(s.port, port);
            assert_eq!(get(port, "/").0, 200);
        }
    });
}

/// Görevdeki sunucunun paniği: istemciye 500 (HEAD ise gövdesiz), port kapanır; öteki görevin sunucusu çalışmayı sürdürür.
#[test]
fn gorevde_sunucu() {
    iki_yolda(|yerel| {
        let bos = |_| std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
        let [a, b] = [0, 1].map(bos);
        let prog = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("gorev-{yerel}.ent"));
        std::fs::write(
            &prog,
            format!(
                "kullan standart/web\nfonksiyon f(i: web.İstek) -> web.Yanıt fırlatır Hata\n    eğer i.yol == \"/panik\" ise\n        panik(\"görev paniği\")\n    son\n    döndür web.metinYanıt(i.yol)\nson\nfonksiyon sun(p: tam) -> metin\n    web.sunucuBaşlat(p, f) yakala h => döndür h.mesaj()\n    döndür \"\"\nson\ndeğişken a = başlat sun({a})\ndeğişken b = başlat sun({b})\nyaz(a.sonuç(), b.sonuç())\n"
            ),
        )
        .unwrap();
        let mut c = komut(prog.to_str().unwrap(), yerel).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        let dinliyor = |p: u16| {
            (0..200).any(|_| TcpStream::connect(("127.0.0.1", p)).is_ok() || (std::thread::sleep(Duration::from_millis(10)), false).1)
        };
        assert!(dinliyor(a) && dinliyor(b));
        assert_eq!(get(b, "/x").2, "/x");
        let (kod, _, govde) = iste(b, "HEAD /panik HTTP/1.1\r\nHost: localhost\r\n\r\n");
        assert_eq!((kod, govde.as_str()), (500, ""));
        let kapandi =
            (0..200).any(|_| TcpStream::connect(("127.0.0.1", b)).is_err() || (std::thread::sleep(Duration::from_millis(10)), false).1);
        assert!(kapandi, "yerel {yerel}: port açık kaldı");
        assert_eq!(get(a, "/y").2, "/y");
        assert_eq!(get(a, "/panik").2, "500: sunucuda programlama hatası oluştu; sunucu durdu");
        assert_eq!(c.wait().unwrap().code(), Some(101));
    });
}
