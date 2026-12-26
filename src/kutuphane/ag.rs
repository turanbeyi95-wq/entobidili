//! Yerel web sunucusunun bağlantı katmanı (dış bağımlılık yok, yalnız `std`). HTTP kuralları burada değil,
//! `standart/web.ent` içindedir; burası baytları okur, yazar, süre ve boy sınırlarını uygular.
//!
//! Düzen: bir dinleyici iş parçacığı bağlantıları kabul eder; her bağlantının başlığı ve gövdesi kendi iş parçacığında
//! okunur. Böylece veri göndermeyen bir bağlantı (tarayıcıların ön bağlantıları) ötekileri bekletmez. Tamamlanan her okuma
//! kanaldan olay olarak gelir: Entobi kodu tek iş parçacığında kalır.
//!
//! Bir bağlantının yaşamı: `BASLIK` olayı → `metin` → ya `yanitla` ya `govde` → `GOVDE` olayı → `metin` → `yanitla`.
//! Hata olayında (öteki türler) yalnız `yanitla` çağrılır. Yerel derlemedeki karşılığı `yerel/ag.rs`; olaylar, sınırlar ve
//! `PANIK_…` metinleri ortaktır.
//!
//! - Yalnız 127.0.0.1'e bağlanır; ağdaki başka makineler erişemez.
//! - Başlık 16 KiB, okuma/yazma 10 sn ile sınırlı; aynı anda en çok 64 bağlantı okunur.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Boş satır dahil başlık bölümü; sınır, verinin kaç parçada geldiğine bağlı değildir.
pub const MAX_HEAD: usize = 16 * 1024;
/// Bir okumada istenen en çok bayt.
pub const CHUNK: usize = 8192;
pub const MAX_READERS: usize = 64;
/// Okuma ve yazmada hiç ilerleme olmadan beklenen süre.
pub const TIMEOUT_MS: u64 = 10_000;
/// Yanıttan sonra istemcinin kapatmasının beklendiği süre: okunmamış veri varken kapatılan bağlantıda işletim sistemi
/// istemciye sıfırlama gönderir ve yanıt kaybolabilir (RFC 9112 §9.6).
pub const LINGER_MS: u64 = 2_000;

/// Olay türleri; `web.ent` aynı sayıları kullanır (`BAŞLIK`, `GÖVDE`, `olayReddi`).
pub const BASLIK: i64 = 0;
pub const GOVDE: i64 = 1;
pub const BASLIK_BUYUK: i64 = 2;
pub const BASLIK_GEC: i64 = 3;
pub const GOVDE_GEC: i64 = 4;
pub const BASLIK_UTF8: i64 = 5;
pub const GOVDE_UTF8: i64 = 6;
pub const MESGUL: i64 = 7;

pub const SURDUR: &str = "HTTP/1.1 100 Continue\r\n\r\n";
/// Program panikle durunca yanıt bekleyen isteğe yazılan (öneri 001, 4.8).
pub const PANIK_BASLIK: &str = "HTTP/1.1 500 Internal Server Error\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: 55\r\n\
     X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n";
pub const PANIK_GOVDE: &str = "500: sunucuda programlama hatası oluştu; sunucu durdu";

/// Yüzde kodlarını çözer; `+` boşluk olur (form kodlaması).
/// Geçersiz `%` dizileri olduğu gibi kalır (WHATWG URL ile aynı).
pub fn percent_decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => match (hex(b[i + 1]), hex(b[i + 2])) {
                (Some(h), Some(l)) => {
                    out.push(h * 16 + l);
                    i += 3;
                    continue;
                }
                _ => out.push(b'%'),
            },
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    out
}

/// RFC 3986'nın ayrılmamış karakterleri (harf, rakam, `-._~`) dışındaki her baytı `%XX` yapar.
/// Sonuç hem yolda hem sorguda güvenle kullanılır (Python `urllib.parse.quote(s, safe='')`).
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &c in s.as_bytes() {
        if c.is_ascii_alphanumeric() || b"-._~".contains(&c) {
            out.push(c as char);
        } else {
            out.push_str(&format!("%{c:02X}"));
        }
    }
    out
}

/// Başlık bölümünün bittiği yer: (boş satırın başı, gövdenin başı).
fn find_head_end(buf: &[u8]) -> Option<(usize, usize)> {
    for i in (0..buf.len()).filter(|&i| buf[i] == b'\n') {
        // "\n\n" ya da "\n\r\n"
        if buf.get(i + 1) == Some(&b'\n') {
            return Some((i + 1, i + 2));
        }
        if buf.get(i + 1) == Some(&b'\r') && buf.get(i + 2) == Some(&b'\n') {
            return Some((i + 1, i + 3));
        }
    }
    None
}

/// Okunan metin ya da hata olayı; `None`: bağlantı yanıtsız kapatılır.
type Got = Result<String, Option<i64>>;

/// Başlığı okur; `buf`ta gövdenin gelmiş kısmı kalır. Baştaki boş satırlar başlık sonu
/// sayılmaz (RFC 9112 §2.2).
fn read_head<S: Read>(s: &mut S, buf: &mut Vec<u8>) -> Got {
    let mut chunk = [0u8; CHUNK];
    loop {
        let lead = buf.iter().take_while(|&&c| c == b'\r' || c == b'\n').count();
        if let Some((h, b)) = find_head_end(&buf[lead..]) {
            if lead + b > MAX_HEAD {
                return Err(Some(BASLIK_BUYUK));
            }
            let head = buf[..lead + h].to_vec();
            buf.drain(..lead + b);
            return String::from_utf8(head).map_err(|_| Some(BASLIK_UTF8));
        }
        if buf.len() >= MAX_HEAD {
            return Err(Some(BASLIK_BUYUK));
        }
        match s.read(&mut chunk) {
            Ok(0) => return Err(None),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            // Hiç veri gelmeden zaman aşımı: tarayıcı ön bağlantısı; sessizce kapat.
            Err(_) if buf.is_empty() => return Err(None),
            Err(_) => return Err(Some(BASLIK_GEC)),
        }
    }
}

fn read_body<S: Read>(s: &mut S, mut buf: Vec<u8>, need: usize) -> Got {
    let mut chunk = [0u8; CHUNK];
    while buf.len() < need {
        match s.read(&mut chunk) {
            Ok(0) => return Err(None),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(_) => return Err(Some(GOVDE_GEC)),
        }
    }
    buf.truncate(need);
    String::from_utf8(buf).map_err(|_| Some(GOVDE_UTF8))
}

struct Conn {
    stream: TcpStream,
    /// Başlıktan sonra okunmuş baytlar.
    rest: Vec<u8>,
    text: String,
    head_only: bool,
}

/// Bağlantı yeri: `Reading`, gövdesi bir iş parçacığında okunuyor.
enum Slot {
    Empty,
    Reading,
    Held(Conn),
}

/// Gövde olayında bağlantının yeri bellidir (`slot`); bağlantı yoksa yer yalnız boşaltılır.
struct Event {
    slot: Option<usize>,
    kind: i64,
    conn: Option<Conn>,
}

struct Server {
    tx: mpsc::SyncSender<Event>,
    rx: mpsc::Receiver<Event>,
    readers: Arc<AtomicUsize>,
    port: u16,
    slots: Vec<Slot>,
    /// Dinleyen iş parçacığı ve durma işareti.
    listener: JoinHandle<()>,
    stop: Arc<AtomicBool>,
}

/// Sanal makinenin ağ durumu: açık sunucular ve bağlantıları.
#[derive(Default)]
pub struct Net {
    servers: Vec<Server>,
}

const BAD: &str = "geçersiz sunucu ya da bağlantı numarası";

/// `job` okuma iş parçacığında koşar; okuyucu sayısı bitene dek bir fazladır.
fn reader(readers: &Arc<AtomicUsize>, job: impl FnOnce() + Send + 'static) {
    readers.fetch_add(1, Ordering::Relaxed);
    let r = readers.clone();
    let spawned = std::thread::Builder::new().stack_size(128 * 1024).spawn(move || {
        job();
        r.fetch_sub(1, Ordering::Relaxed);
    });
    if spawned.is_err() {
        readers.fetch_sub(1, Ordering::Relaxed);
    }
}

fn accept(l: TcpListener, tx: mpsc::SyncSender<Event>, readers: Arc<AtomicUsize>, stop: Arc<AtomicBool>) {
    for s in l.incoming() {
        if stop.load(Ordering::Acquire) {
            return;
        }
        let Ok(stream) = s else { continue };
        let time = Some(Duration::from_millis(TIMEOUT_MS));
        let _ = stream.set_read_timeout(time);
        let _ = stream.set_write_timeout(time);
        let _ = stream.set_nodelay(true);
        let mut conn = Conn { stream, rest: Vec::new(), text: String::new(), head_only: false };
        if readers.load(Ordering::Relaxed) >= MAX_READERS {
            if tx.send(Event { slot: None, kind: MESGUL, conn: Some(conn) }).is_err() {
                return;
            }
            continue;
        }
        let tx = tx.clone();
        reader(&readers, move || {
            let kind = match read_head(&mut conn.stream, &mut conn.rest) {
                Ok(t) => {
                    conn.head_only = t.trim_start_matches(['\r', '\n']).starts_with("HEAD ");
                    conn.text = t;
                    BASLIK
                }
                Err(Some(kind)) => kind,
                Err(None) => return,
            };
            let _ = tx.send(Event { slot: None, kind, conn: Some(conn) });
        });
    }
}

fn send(s: &mut TcpStream, head: &str, body: &str) {
    let _ = s.write_all(&[head.as_bytes(), body.as_bytes()].concat());
    let _ = s.shutdown(Shutdown::Write);
}

impl Net {
    /// 127.0.0.1 üzerinde dinlemeye başlar; sunucu numarasını döndürür. Port 0 ise işletim sistemi seçer.
    pub fn listen(&mut self, port: u16) -> std::io::Result<usize> {
        let l = TcpListener::bind(("127.0.0.1", port))?;
        let port = l.local_addr()?.port();
        let (tx, rx) = mpsc::sync_channel(MAX_READERS);
        let readers = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (t, r, st) = (tx.clone(), readers.clone(), stop.clone());
        let listener = std::thread::Builder::new().name("entobi-ag".into()).spawn(move || accept(l, t, r, st))?;
        self.servers.push(Server { tx, rx, readers, port, slots: Vec::new(), listener, stop });
        Ok(self.servers.len() - 1)
    }

    fn server(&mut self, s: i64) -> Result<&mut Server, &'static str> {
        usize::try_from(s).ok().and_then(|i| self.servers.get_mut(i)).ok_or(BAD)
    }

    fn held(&mut self, s: i64, conn: i64) -> Result<&mut Slot, &'static str> {
        let slot = usize::try_from(conn).ok().and_then(|i| self.server(s).ok()?.slots.get_mut(i));
        slot.filter(|s| matches!(s, Slot::Held(_))).ok_or(BAD)
    }

    pub fn port(&mut self, s: i64) -> Result<u16, &'static str> {
        Ok(self.server(s)?.port)
    }

    /// Sıradaki olayı bekler: bağlantı * 8 + tür.
    pub fn wait(&mut self, s: i64) -> Result<i64, &'static str> {
        let s = self.server(s)?;
        loop {
            let e = s.rx.recv().map_err(|_| "sunucu durdu")?;
            let i = e.slot.or_else(|| s.slots.iter().position(|x| matches!(x, Slot::Empty))).unwrap_or(s.slots.len());
            if i == s.slots.len() {
                s.slots.push(Slot::Empty);
            }
            s.slots[i] = e.conn.map_or(Slot::Empty, Slot::Held);
            if matches!(s.slots[i], Slot::Held(_)) {
                return Ok(i as i64 * 8 + e.kind);
            }
        }
    }

    /// Son olayın metni: başlık ya da gövde.
    pub fn text(&mut self, s: i64, conn: i64) -> Result<String, &'static str> {
        let Slot::Held(c) = self.held(s, conn)? else { return Err(BAD) };
        Ok(std::mem::take(&mut c.text))
    }

    /// Gövdeyi okutmaya başlar. İstemci bekliyorsa (`Expect`) ve gövde daha gelmediyse sürdürmesi söylenir.
    pub fn body(&mut self, s: i64, conn: i64, need: i64, go: bool) -> Result<(), &'static str> {
        let Slot::Held(mut c) = std::mem::replace(self.held(s, conn)?, Slot::Reading) else { return Err(BAD) };
        let need = usize::try_from(need).map_err(|_| BAD)?;
        let (slot, s) = (Some(conn as usize), self.server(s)?);
        let tx = s.tx.clone();
        reader(&s.readers, move || {
            if go && c.rest.len() < need {
                let _ = c.stream.write_all(SURDUR.as_bytes());
            }
            let (kind, conn) = match read_body(&mut c.stream, std::mem::take(&mut c.rest), need) {
                Ok(t) => {
                    c.text = t;
                    (GOVDE, Some(c))
                }
                Err(Some(kind)) => (kind, Some(c)),
                Err(None) => (GOVDE, None),
            };
            let _ = tx.send(Event { slot, kind, conn });
        });
        Ok(())
    }

    /// Yanıtı yazar ve bağlantıyı kapatır. İstemci gitmişse yazma hatası sessizce yok sayılır.
    pub fn respond(&mut self, s: i64, conn: i64, head: &str, body: &str) -> Result<(), &'static str> {
        let Slot::Held(mut c) = std::mem::replace(self.held(s, conn)?, Slot::Empty) else { return Err(BAD) };
        send(&mut c.stream, head, body);
        let _ = std::thread::Builder::new().stack_size(64 * 1024).spawn(move || {
            let (end, mut chunk) = (Instant::now() + Duration::from_millis(LINGER_MS), [0u8; CHUNK]);
            loop {
                let left = end.saturating_duration_since(Instant::now());
                if left.is_zero() || c.stream.set_read_timeout(Some(left)).is_err() || !matches!(c.stream.read(&mut chunk), Ok(1..)) {
                    return;
                }
            }
        });
        Ok(())
    }

    /// Panikte: yanıt bekleyen bağlantıya en iyi çabayla 500 yazılır (öneri 001, 4.8) ve sunucular kapatılır. Panikleyen bir
    /// görevse süreç sürer; açık kalan port istemcileri yanıtsız bekletirdi.
    pub fn fail_pending(&mut self) {
        for s in std::mem::take(&mut self.servers) {
            for slot in s.slots {
                if let Slot::Held(mut c) = slot {
                    send(&mut c.stream, PANIK_BASLIK, if c.head_only { "" } else { PANIK_GOVDE });
                }
            }
            s.stop.store(true, Ordering::Release);
            drop(s.rx);
            // Kabul bekleyen iş parçacığı bir bağlantıyla uyanır.
            let _ = TcpStream::connect(("127.0.0.1", s.port));
            let _ = s.listener.join();
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn yuzde_kodu() {
        assert_eq!(percent_decode("a+b%20c%zz%4"), b"a b c%zz%4");
        assert_eq!(percent_decode("%"), b"%");
        assert_eq!(percent_decode("%C3%A7%c3%a7"), "çç".as_bytes());
        assert_eq!(percent_encode("Şule Çelik & a=b/c~d_e.f-g"), "%C5%9Eule%20%C3%87elik%20%26%20a%3Db%2Fc~d_e.f-g");
    }

    /// En çok `step` bayt veren sahte bağlantı.
    struct Fake<'a>(&'a [u8], usize);
    impl Read for Fake<'_> {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            let n = self.1.min(b.len()).min(self.0.len());
            b[..n].copy_from_slice(&self.0[..n]);
            self.0 = &self.0[n..];
            Ok(n)
        }
    }

    #[test]
    fn parca_parca_okuma() {
        let raw = "\r\nPOST /ç HTTP/1.1\r\nHost: localhost\r\n\r\nad=ç&xfazla";
        for step in [1, 3, 7, 4096] {
            let (mut f, mut buf) = (Fake(raw.as_bytes(), step), Vec::new());
            assert_eq!(read_head(&mut f, &mut buf).unwrap(), "\r\nPOST /ç HTTP/1.1\r\nHost: localhost\r\n");
            assert_eq!(read_body(&mut f, buf, 7).unwrap(), "ad=ç&x");
        }
        // Gövde eksik gelip bağlantı kapanırsa yanıt yazılmaz.
        assert_eq!(read_body(&mut Fake(b"ab", 64), vec![], 10), Err(None));
        // Sadece LF ile biten satırlar da kabul edilir (RFC 9112 §2.2).
        assert_eq!(read_head(&mut Fake(b"GET /a HTTP/1.1\nHost: x\n\n", 5), &mut vec![]).unwrap(), "GET /a HTTP/1.1\nHost: x\n");
        assert_eq!(read_head(&mut Fake(&[b'a'; 20000], 9000), &mut vec![]), Err(Some(BASLIK_BUYUK)));
        for (n, step) in [(MAX_HEAD, 1000), (MAX_HEAD, CHUNK), (MAX_HEAD + 1, 1000), (MAX_HEAD + 1, CHUNK)] {
            let raw = [&vec![b'a'; n - 2][..], b"\n\n"].concat();
            let r = read_head(&mut Fake(&raw, step), &mut vec![]);
            assert_eq!(r.is_ok(), n == MAX_HEAD, "{n} {step}: {r:?}");
        }
        assert_eq!(read_head(&mut Fake(b"\xff\n\n", 9), &mut vec![]), Err(Some(BASLIK_UTF8)));
    }

    #[test]
    fn panik_yanitinin_boyu() {
        assert!(PANIK_BASLIK.contains(&format!("Content-Length: {}\r\n", PANIK_GOVDE.len())));
    }
}
