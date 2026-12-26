//! `standart/bağlantı` ve `standart/istek`: gerçek soketler üzerinden, sanal makine ve yerel derleme aynı çıktıyı vermeli.
//! Rastgele sınamalar: `sinav/deney/istek_bulanik.py`, `sinav/deney/baglanti_bulanik.py`.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const PROGRAM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/veri/ag_istemcisi.ent");

fn yanit(yol: &str, istek: &str, kapi: u16) -> Vec<u8> {
    let d = |s: &str| s.replace('\n', "\r\n").into_bytes();
    match yol {
        "/boy" => d("HTTP/1.1 200 OK\nContent-Length: 7\n\nmerhabaFAZLA"),
        "/parca" => d("HTTP/1.1 200 OK\nTransfer-Encoding: chunked\n\n3;a=b\nmer\n4\nhaba\n0\nX-Son: 1\n\n"),
        "/kapan" => d("HTTP/1.0 200\n\nmerhaba"),
        "/turkce" => [
            d("HTTP/1.1 200 OK\nContent-Type: text/plain; charset=\"windows-1254\"\n\n"),
            vec![0xd0, 0xdd, 0xde, 0xf0, 0xfd, 0xfe, 0xe7, 0x80],
        ]
        .concat(),
        "/404" => d("HTTP/1.1 404 Yok\nContent-Length: 3\n\nyok"),
        "/bos" => d("HTTP/1.1 204 Bos\n\n"),
        "/iki-boy" => d("HTTP/1.1 200 OK\nContent-Length: 3\nTransfer-Encoding: chunked\n\n0\n\n"),
        "/yarim" => d("HTTP/1.1 200 OK\nContent-Length: 30\n\nmerhaba"),
        "/yarim-parca" => d("HTTP/1.1 200 OK\nTransfer-Encoding: chunked\n\n3\nmer\n"),
        "/ara" => d("HTTP/1.1 100 Continue\n\nHTTP/1.1 103 Early\nLink: a\n\nHTTP/1.1 200 OK\nContent-Length: 2\n\nok"),
        // Başka konağa: giriş bilgisi gitmemeli.
        "/gizli" => d(&format!("HTTP/1.1 302 Git\nLocation: http://localhost:{kapi}/a/../kim?x=ş y#z\nContent-Length: 0\n\n")),
        "/kim?x=%C5%9F%20y" => d(&format!("HTTP/1.1 200 OK\n\n{}", if istek.contains("authorization") { "sızdı" } else { "temiz" })),
        "/dongu" => d("HTTP/1.1 301 Git\nLocation: dongu\n\n"),
        "/boy-harfli" => d("HTTP/1.1 200 OK\nContent-Length: 1a\n\nmerhaba"),
        "/copuk" => d("merhaba dünya, ben web değilim\n"),
        "/yanki" => d(&format!("HTTP/1.1 201 OK\n\n{}", istek.replace("\r\n", "|").replace(&kapi.to_string(), "K"))),
        "/cerez" => d("HTTP/1.1 200 OK\nSet-Cookie: a=1, b\nVary: x\nset-cookie: c=2\nvary: y\n\n"),
        _ => match yol.strip_prefix("/durum/") {
            Some(n) => d(&format!("HTTP/1.1 {n} A\nContent-Length: 0\n\n")),
            None => Vec::new(),
        },
    }
}

fn karsila(mut s: TcpStream, kapi: u16) {
    let mut v = Vec::new();
    let mut b = [0; 4096];
    let bas = loop {
        if let Some(i) = v.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        match s.read(&mut b) {
            // HTTP olmayan bağlantı: gelen geri yazılır.
            Ok(0) => return s.write_all(&v).unwrap_or(()),
            Ok(n) => v.extend(&b[..n]),
            Err(_) => return,
        }
    };
    let baslik = String::from_utf8(v[..bas].to_vec()).unwrap();
    let boy = baslik.lines().find_map(|l| l.strip_prefix("content-length: ")).map_or(0, |n| n.parse::<usize>().unwrap());
    while v.len() < bas + boy {
        let n = s.read(&mut b).unwrap();
        v.extend(&b[..n]);
    }
    let istek = String::from_utf8(v).unwrap();
    let yol = istek.split(' ').nth(1).unwrap().to_string();
    match yol.as_str() {
        "/sus" => {
            let _ = s.read(&mut b);
        }
        // Hiç bitmeyen, hep ilerleyen yanıt: süre yine de dolmalı.
        "/damla" => {
            while s.write_all(b"H").is_ok() && s.flush().is_ok() {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        _ => {
            let _ = s.write_all(&yanit(&yol, &istek, kapi));
            let _ = s.shutdown(Shutdown::Write);
            let _ = s.read(&mut b);
        }
    }
}

fn kos(yerel: bool) -> String {
    let dinleyen = TcpListener::bind("127.0.0.1:0").unwrap();
    let kapi = dinleyen.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in dinleyen.incoming().flatten() {
            std::thread::spawn(move || karsila(s, kapi));
        }
    });
    let mut c = Command::new(env!("CARGO_BIN_EXE_entobi"));
    if yerel {
        let cikti = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("baglanti-{}", std::process::id()));
        let o = c.args(["derle", PROGRAM, "-o"]).arg(&cikti).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        c = Command::new(cikti);
        c.env("ENTOBI_YEREL_DENETIM", "1");
    } else {
        c.arg(PROGRAM);
    }
    let o = c.arg(kapi.to_string()).output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

const BEKLENEN: &str = include_str!("veri/ag_istemcisi.beklenen");

#[test]
fn sanal_makine() {
    assert_eq!(kos(false), BEKLENEN);
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn yerel() {
    assert_eq!(kos(true), BEKLENEN);
}
