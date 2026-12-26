//! Etkileşimli kabuk için satır düzenleyici (dış bağımlılık yok).
//!
//! Linux'ta terminal `termios` ile ham kipe alınır (C kütüphanesinin `tcgetattr` /
//! `tcsetattr` çağrıları; libc zaten bağlıdır). Desteklenen tuşlar: ←/→, ↑/↓ (geçmiş),
//! Home/End, Delete, Backspace, Ctrl+A/E (satır başı/sonu), Ctrl+U (sil), Ctrl+C (satırı
//! iptal), Ctrl+D (boş satırda çıkış). Terminal değilse ya da başka bir işletim
//! sisteminde düz satır okumaya düşülür.

#[cfg(target_os = "linux")]
use std::io::Read;
use std::io::{BufRead, Write};

pub enum Line {
    Text(String),
    /// Ctrl+C: satır iptal edildi.
    Cancelled,
    /// Ctrl+D ya da girdi sonu.
    Eof,
}

pub struct Editor {
    history: Vec<String>,
    history_path: Option<std::path::PathBuf>,
}

impl Editor {
    pub fn new() -> Editor {
        let history_path = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(|h| std::path::PathBuf::from(h).join(".entobi_gecmisi"));
        let history = history_path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| t.lines().map(|l| l.replace("\\n", "\n")).collect())
            .unwrap_or_default();
        Editor { history, history_path }
    }

    /// Girdiyi geçmişe ekler (çok satırlı girdi tek kayıt olur) ve dosyaya yazar.
    pub fn add_history(&mut self, entry: &str) {
        let e = entry.trim_end().to_string();
        if e.is_empty() || self.history.last() == Some(&e) {
            return;
        }
        self.history.push(e);
        if self.history.len() > 1000 {
            self.history.remove(0);
        }
        use std::io::IsTerminal;
        if !std::io::stdin().is_terminal() {
            return;
        }
        if let Some(p) = &self.history_path {
            let text: Vec<String> = self.history.iter().map(|h| h.replace('\n', "\\n")).collect();
            let _ = std::fs::write(p, text.join("\n") + "\n");
        }
    }

    pub fn read_line(&mut self, prompt: &str) -> Line {
        #[cfg(target_os = "linux")]
        {
            use std::io::IsTerminal;
            if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
                if let Some(guard) = raw::RawMode::enable() {
                    let r = self.edit(prompt);
                    drop(guard);
                    return r;
                }
            }
        }
        plain_read(prompt)
    }

    #[cfg(target_os = "linux")]
    fn edit(&mut self, prompt: &str) -> Line {
        let mut out = std::io::stdout();
        let mut stdin = std::io::stdin().lock();
        let mut buf: Vec<char> = Vec::new();
        let mut cur = 0usize;
        let mut hist_pos = self.history.len();
        let mut saved = String::new();
        let prompt_w = prompt.chars().count();
        let redraw = |out: &mut std::io::Stdout, buf: &[char], cur: usize| {
            let line: String = buf.iter().collect();
            // Çok satırlı geçmiş kaydı tek satırda ⏎ ile gösterilir.
            let shown = line.replace('\n', "⏎");
            let _ = write!(out, "\r{prompt}{shown}\x1b[K\r");
            let col = prompt_w + cur;
            if col > 0 {
                let _ = write!(out, "\x1b[{col}C");
            }
            let _ = out.flush();
        };
        redraw(&mut out, &buf, cur);
        let mut byte = [0u8; 1];
        loop {
            if stdin.read(&mut byte).unwrap_or(0) == 0 {
                return Line::Eof;
            }
            match byte[0] {
                b'\r' | b'\n' => {
                    let _ = write!(out, "\r\n");
                    let _ = out.flush();
                    return Line::Text(buf.iter().collect::<String>() + "\n");
                }
                3 => {
                    let _ = write!(out, "^C\r\n");
                    let _ = out.flush();
                    return Line::Cancelled;
                }
                4 => {
                    if buf.is_empty() {
                        let _ = write!(out, "\r\n");
                        return Line::Eof;
                    }
                    if cur < buf.len() {
                        buf.remove(cur);
                    }
                }
                1 => cur = 0,
                5 => cur = buf.len(),
                21 => {
                    buf.drain(..cur);
                    cur = 0;
                }
                127 | 8 => {
                    if cur > 0 {
                        cur -= 1;
                        buf.remove(cur);
                    }
                }
                27 => {
                    let mut seq = [0u8; 1];
                    if stdin.read(&mut seq).unwrap_or(0) == 0 || (seq[0] != b'[' && seq[0] != b'O') {
                        continue;
                    }
                    let mut code = Vec::new();
                    loop {
                        if stdin.read(&mut seq).unwrap_or(0) == 0 {
                            break;
                        }
                        code.push(seq[0]);
                        if seq[0].is_ascii_alphabetic() || seq[0] == b'~' {
                            break;
                        }
                    }
                    match code.as_slice() {
                        b"D" => cur = cur.saturating_sub(1),
                        b"C" => cur = (cur + 1).min(buf.len()),
                        b"H" | b"1~" => cur = 0,
                        b"F" | b"4~" => cur = buf.len(),
                        b"3~" => {
                            if cur < buf.len() {
                                buf.remove(cur);
                            }
                        }
                        b"A" => {
                            if hist_pos > 0 {
                                if hist_pos == self.history.len() {
                                    saved = buf.iter().collect();
                                }
                                hist_pos -= 1;
                                buf = self.history[hist_pos].chars().collect();
                                cur = buf.len();
                            }
                        }
                        b"B" => {
                            if hist_pos < self.history.len() {
                                hist_pos += 1;
                                buf = if hist_pos == self.history.len() {
                                    saved.chars().collect()
                                } else {
                                    self.history[hist_pos].chars().collect()
                                };
                                cur = buf.len();
                            }
                        }
                        _ => {}
                    }
                }
                b if b < 32 => {}
                b => {
                    // UTF-8: ilk bayttan harfin bayt sayısı.
                    let n = if b >= 0xF0 {
                        4
                    } else if b >= 0xE0 {
                        3
                    } else if b >= 0xC0 {
                        2
                    } else {
                        1
                    };
                    let mut bytes = vec![b];
                    for _ in 1..n {
                        let mut c = [0u8; 1];
                        if stdin.read(&mut c).unwrap_or(0) == 0 {
                            break;
                        }
                        bytes.push(c[0]);
                    }
                    if let Ok(s) = std::str::from_utf8(&bytes) {
                        for ch in s.chars() {
                            buf.insert(cur, ch);
                            cur += 1;
                        }
                    }
                }
            }
            redraw(&mut out, &buf, cur);
        }
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

fn plain_read(prompt: &str) -> Line {
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    match std::io::stdin().lock().read_line(&mut line) {
        Ok(0) | Err(_) => Line::Eof,
        Ok(_) => Line::Text(line),
    }
}

#[cfg(target_os = "linux")]
mod raw {
    //! Linux termios (x86_64 / aarch64 düzeni aynıdır).
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Termios {
        c_iflag: u32,
        c_oflag: u32,
        c_cflag: u32,
        c_lflag: u32,
        c_line: u8,
        c_cc: [u8; 32],
        c_ispeed: u32,
        c_ospeed: u32,
    }

    unsafe extern "C" {
        fn tcgetattr(fd: i32, t: *mut Termios) -> i32;
        fn tcsetattr(fd: i32, act: i32, t: *const Termios) -> i32;
    }

    const ICANON: u32 = 0o2;
    const ECHO: u32 = 0o10;
    const ISIG: u32 = 0o1;
    const IEXTEN: u32 = 0o100000;
    const IXON: u32 = 0o2000;
    const ICRNL: u32 = 0o400;
    const VMIN: usize = 6;
    const VTIME: usize = 5;
    const TCSANOW: i32 = 0;

    /// Ham kip; düşürülünce (hata ya da çıkış dahil) eski ayarlar geri yüklenir.
    pub struct RawMode {
        old: Termios,
    }

    impl RawMode {
        pub fn enable() -> Option<RawMode> {
            // SAFETY: Termios düz veri; tcgetattr yalnız verilen yapıya yazar.
            let mut t: Termios = unsafe { std::mem::zeroed() };
            if unsafe { tcgetattr(0, &mut t) } != 0 {
                return None;
            }
            let old = t;
            t.c_lflag &= !(ICANON | ECHO | ISIG | IEXTEN);
            t.c_iflag &= !(IXON | ICRNL);
            t.c_cc[VMIN] = 1;
            t.c_cc[VTIME] = 0;
            // SAFETY: geçerli bir Termios işaretçisi.
            if unsafe { tcsetattr(0, TCSANOW, &t) } != 0 {
                return None;
            }
            Some(RawMode { old })
        }
    }

    impl Drop for RawMode {
        fn drop(&mut self) {
            // SAFETY: enable() içinde okunan geçerli ayarlar.
            unsafe { tcsetattr(0, TCSANOW, &self.old) };
        }
    }
}
