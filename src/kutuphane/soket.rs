//! `standart/bağlantı`nın soketleri, sanal makine yolu (öneri 020). Yerel karşılığı: `yerel/soket.rs`.
//! Sonuçlar tek sayıdır: eksi ise işletim sisteminin hata kodu (Linux numaralarıyla); çeviriyi `standart/baglanti.ent` yapar.

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpStream, UdpSocket};
use std::time::Duration;

const IO: i64 = 5;
const BAD_NUMBER: i32 = 9;
const NO_NETWORK: i64 = 38;
const TIMED_OUT: i64 = 110;

enum Socket {
    Tcp(TcpStream),
    Udp(UdpSocket),
}

/// Numara → soket; `None`: kapanmış.
#[derive(Default)]
pub struct Sockets(Vec<Option<Socket>>);

/// Windows'un soket hataları, Linux numaralarıyla.
pub const WINDOWS_CODES: [(i32, i64); 11] = [
    (10013, 13),
    (10035, 11),
    (10048, 98),
    (10050, 100),
    (10051, 101),
    (10053, 104),
    (10054, 104),
    (10060, TIMED_OUT),
    (10061, 111),
    (10065, 113),
    (10058, 32),
];

fn code(r: Result<i64>) -> i64 {
    r.unwrap_or_else(|e| match e.raw_os_error() {
        Some(c) if cfg!(windows) => -WINDOWS_CODES.iter().find(|x| x.0 == c).map_or(c as i64, |x| x.1),
        Some(c) => -(c as i64),
        None if e.kind() == ErrorKind::TimedOut => -TIMED_OUT,
        None if e.kind() == ErrorKind::Unsupported => -NO_NETWORK,
        None => -IO,
    })
}

#[cfg(not(windows))]
fn readable<S>(_: &S, _: Option<Duration>) -> Result<()> {
    Ok(())
}

/// Windows'ta süresi dolan `recv` soketi belirsiz bırakır; süre burada beklenir (`yerel/windows_ag.rs`).
#[cfg(windows)]
fn readable<S: std::os::windows::io::AsRawSocket>(s: &S, wait: Option<Duration>) -> Result<()> {
    match crate::windows::readable(s.as_raw_socket(), wait.map_or(-1, |d| d.as_millis() as i32)) {
        true => Ok(()),
        false => Err(ErrorKind::TimedOut.into()),
    }
}

impl Sockets {
    /// `ip`: 4 ya da 16 bayt.
    pub fn connect(&mut self, ip: &[u8], port: i64, udp: bool, ms: i64) -> i64 {
        let ip = match <[u8; 4]>::try_from(ip) {
            Ok(b) => IpAddr::from(b),
            Err(_) => IpAddr::from(<[u8; 16]>::try_from(ip).expect("iç hata: adresin boyu")),
        };
        let (to, wait) = (SocketAddr::new(ip, port as u16), Duration::from_millis(ms as u64));
        let open = || {
            Ok(if udp {
                let s = UdpSocket::bind(if to.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" })?;
                s.connect(to)?;
                Socket::Udp(s)
            } else {
                Socket::Tcp(TcpStream::connect_timeout(&to, wait)?)
            })
        };
        code(open().and_then(|s| {
            let at = self.0.iter().position(|x| x.is_none()).unwrap_or(self.0.len());
            if at == self.0.len() {
                self.0.push(None);
            }
            self.0[at] = Some(s);
            self.wait(at as i64, wait).inspect_err(|_| self.0[at] = None)?;
            Ok(at as i64)
        }))
    }

    fn get(&mut self, no: i64) -> Result<&mut Socket> {
        self.0[no as usize].as_mut().ok_or_else(|| Error::from_raw_os_error(BAD_NUMBER))
    }

    fn wait(&mut self, no: i64, d: Duration) -> Result<i64> {
        match self.get(no)? {
            Socket::Tcp(s) => s.set_read_timeout(Some(d)).and_then(|_| s.set_write_timeout(Some(d)))?,
            Socket::Udp(s) => s.set_read_timeout(Some(d)).and_then(|_| s.set_write_timeout(Some(d)))?,
        }
        Ok(0)
    }

    /// Gelmiş olan kadarını okur; 0: karşı taraf bitirdi.
    pub fn read(&mut self, no: i64, buf: &mut [u8]) -> i64 {
        loop {
            let r = self.get(no).and_then(|s| match s {
                Socket::Tcp(s) => readable(s, s.read_timeout()?).and_then(|_| s.read(buf)),
                Socket::Udp(s) => readable(s, s.read_timeout()?).and_then(|_| s.recv(buf)),
            });
            match r {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                r => return code(r.map(|n| n as i64)),
            }
        }
    }

    /// Sığan kadarını yazar, sayısını verir.
    pub fn write(&mut self, no: i64, buf: &[u8]) -> i64 {
        loop {
            let r = self.get(no).and_then(|s| match s {
                Socket::Tcp(s) => s.write(buf),
                Socket::Udp(s) => s.send(buf),
            });
            match r {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                r => return code(r.map(|n| n as i64)),
            }
        }
    }

    /// `what`: 0 bekleme süresini `x` ms yap, 1 yazmayı bitir, 2 kapat.
    pub fn act(&mut self, no: i64, what: i64, x: i64) -> i64 {
        code(match what {
            0 => self.wait(no, Duration::from_millis(x as u64)),
            1 => self.get(no).and_then(|s| match s {
                Socket::Tcp(s) => s.shutdown(Shutdown::Write).map(|_| 0),
                Socket::Udp(_) => Ok(0),
            }),
            _ => {
                self.0[no as usize] = None;
                Ok(0)
            }
        })
    }
}
