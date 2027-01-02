//! Dil sunucusu (`entobi sunucu`, öneri 040): düzenleyicilerin ortak diliyle (LSP) standart girdi ve çıktıdan konuşur.
//!
//! Gözetici (bu dosya) belgeleri tutar ve iletileri yönlendirir; çözümleme ayrı bir işçi süreçte koşar (`isci.rs`).
//! Sunucu sürekli yarım programla çalışır: derleyicide bir iç hata ya da sonsuz döngü çıkarsa yalnız işçi ölür.

mod aciklama;
mod isci;
mod json;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use json::{Json, obj};

/// Bu sürede yanıt vermeyen işçi kapatılır.
const LIMIT: Duration = Duration::from_secs(10);
/// Yanıtlanan istek bu sayıya varınca işçi yenilenir: uzun oturumda bellek birikmesin.
const REFRESH: u32 = 2000;

/// `entobi sunucu` ve (kendi açtığı) `entobi sunucu --işçi`.
pub fn main(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        None | Some("--stdio") => Server::new().run(),
        Some("--işçi") => worker(),
        Some(a) => {
            eprintln!("hata: 'sunucu' komutunun '{a}' seçeneği yok; düzenleyici onu seçeneksiz başlatır");
            2
        }
    }
}

/// Satır başına bir istek, satır başına bir yanıt.
fn worker() -> i32 {
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { return 1 };
        let r = match json::parse(&line) {
            Some(q) => isci::answer(&q),
            None => Err("istek okunamadı".into()),
        };
        let r = match r {
            Ok(v) => obj([("sonuç", v)]),
            Err(e) => obj([("hata", e.into())]),
        };
        if writeln!(out, "{}", r.text()).and_then(|_| out.flush()).is_err() {
            return 1;
        }
    }
    0
}

enum Event {
    /// Düzenleyiciden ileti.
    Client(Json),
    /// Düzenleyicinin iletisi okunamadı.
    Broken,
    ClientGone,
    /// İşçinin yanıtı ya da kapandığı; hangi işçinin olduğu.
    Worker(u32, Option<String>),
}

/// `Content-Length` başlıklı ileti akışı.
fn read_client(tx: Sender<Event>) {
    let mut inp = BufReader::new(std::io::stdin());
    loop {
        let mut len = None;
        loop {
            let mut h = Vec::new();
            match inp.read_until(b'\n', &mut h) {
                Ok(0) | Err(_) => {
                    let _ = tx.send(Event::ClientGone);
                    return;
                }
                _ => {}
            }
            let h = String::from_utf8_lossy(&h);
            let h = h.trim();
            if h.is_empty() {
                if len.is_some() {
                    break;
                }
                continue;
            }
            if let Some((k, v)) = h.split_once(':')
                && k.eq_ignore_ascii_case("content-length")
            {
                len = v.trim().parse::<usize>().ok().filter(|n| *n < 1 << 30);
            }
        }
        let mut body = vec![0; len.unwrap()];
        if inp.read_exact(&mut body).is_err() {
            let _ = tx.send(Event::ClientGone);
            return;
        }
        let m = std::str::from_utf8(&body).ok().and_then(json::parse).map_or(Event::Broken, Event::Client);
        if tx.send(m).is_err() {
            return;
        }
    }
}

/// İşçiye verilecek iş.
struct Job {
    /// Yanıtı bekleyen isteğin kimliği; tanı işinde yok.
    id: Option<Json>,
    uri: String,
    query: Vec<(String, Json)>,
    /// İstek geldiğindeki metinler: sonraki değişiklik, istekteki yerin anlamını değiştirmesin.
    docs: Docs,
}

type Docs = BTreeMap<String, Rc<str>>;

struct Process {
    child: Child,
    stdin: ChildStdin,
}

struct Server {
    rx: Receiver<Event>,
    tx: Sender<Event>,
    /// Açık belgeler.
    docs: Docs,
    jobs: VecDeque<Job>,
    /// Tanısı yenilenecek belgeler; ilki en son değişen.
    dirty: VecDeque<String>,
    process: Option<Process>,
    /// Kaçıncı işçi; eskisinin geç gelen yanıtı ayrılsın.
    turn: u32,
    served: u32,
    running: Option<(Job, Instant)>,
    /// İşçiyi çökerten metinler: aynısı yeniden denenmez.
    poison: BTreeSet<(String, Rc<str>)>,
    ready: bool,
    /// `shutdown` geldi; kimliği, yanıtı verilene dek durur (önce sıradaki istekler yanıtlanır).
    closing: bool,
    last: Option<Json>,
    leaving: bool,
}

impl Server {
    fn new() -> Server {
        let (tx, rx) = channel();
        Server {
            rx,
            tx,
            docs: BTreeMap::new(),
            jobs: VecDeque::new(),
            dirty: VecDeque::new(),
            process: None,
            turn: 0,
            served: 0,
            running: None,
            poison: BTreeSet::new(),
            ready: false,
            closing: false,
            last: None,
            leaving: false,
        }
    }

    fn run(&mut self) -> i32 {
        let tx = self.tx.clone();
        std::thread::spawn(move || read_client(tx));
        loop {
            let wait = match &self.running {
                Some((_, at)) => LIMIT.saturating_sub(at.elapsed()),
                None => Duration::from_secs(3600),
            };
            let code = match self.rx.recv_timeout(wait) {
                Ok(Event::Client(m)) => self.message(m),
                Ok(Event::Broken) => {
                    self.reply_error(Json::Null, -32700, "ileti okunamadı");
                    None
                }
                Ok(Event::ClientGone) if self.leaving => None,
                Ok(Event::ClientGone) | Err(RecvTimeoutError::Disconnected) => Some(1),
                Ok(Event::Worker(turn, r)) => {
                    if turn == self.turn {
                        self.finished(r);
                    }
                    None
                }
                Err(RecvTimeoutError::Timeout) => {
                    if self.running.is_some() {
                        self.stop_worker();
                        self.failed("çözümleme 10 saniyede bitmedi");
                    }
                    None
                }
            };
            if let Some(c) = code {
                self.stop_worker();
                return c;
            }
            self.start_next();
            if self.closing && self.jobs.is_empty() && self.running.as_ref().is_none_or(|(j, _)| j.id.is_none()) {
                if let Some(id) = self.last.take() {
                    self.reply(id, Json::Null);
                }
                if self.leaving {
                    self.stop_worker();
                    return 0;
                }
            }
        }
    }

    // ---- Düzenleyici ----

    fn send(&self, m: Json) {
        let t = m.text();
        let mut out = std::io::stdout().lock();
        // Yazılamıyorsa düzenleyici kapanmıştır; okuma ucu da kapanır ve sunucu çıkar.
        let _ = write!(out, "Content-Length: {}\r\n\r\n{t}", t.len()).and_then(|_| out.flush());
    }

    fn reply(&self, id: Json, result: Json) {
        self.send(obj([("jsonrpc", "2.0".into()), ("id", id), ("result", result)]));
    }

    fn reply_error(&self, id: Json, code: i32, message: &str) {
        let e = obj([("code", Json::Num(code as f64)), ("message", message.into())]);
        self.send(obj([("jsonrpc", "2.0".into()), ("id", id), ("error", e)]));
    }

    fn notify(&self, method: &str, params: Json) {
        self.send(obj([("jsonrpc", "2.0".into()), ("method", method.into()), ("params", params)]));
    }

    /// Dönen değer çıkış kodudur.
    fn message(&mut self, m: Json) -> Option<i32> {
        let method = m.get("method").str()?.to_string();
        let id = Some(m.get("id").clone()).filter(|i| !i.is_null());
        let p = m.get("params");
        let doc = p.get("textDocument");
        let uri = doc.get("uri").str().unwrap_or("").to_string();
        if let Some(id) = &id {
            if self.closing {
                self.reply_error(id.clone(), -32600, "sunucu kapanıyor");
                return None;
            }
            if !self.ready && method != "initialize" {
                self.reply_error(id.clone(), -32002, "önce 'initialize' gelmeli");
                return None;
            }
        }
        match method.as_str() {
            "initialize" => {
                self.ready = true;
                self.reply(id?, capabilities());
            }
            "shutdown" => {
                self.closing = true;
                self.last = id;
                self.dirty.clear();
            }
            "exit" if self.closing => self.leaving = true,
            "exit" => return Some(1),
            "textDocument/didOpen" => {
                self.docs.insert(uri.clone(), doc.get("text").str().unwrap_or("").into());
                self.changed(&uri);
            }
            "textDocument/didChange" => {
                // Metnin tamamı gelir (`change: 1`).
                if let Some(t) = p.get("contentChanges").arr().last().and_then(|c| c.get("text").str()) {
                    self.docs.insert(uri.clone(), t.into());
                    self.changed(&uri);
                }
            }
            "textDocument/didSave" => self.changed(&uri),
            "textDocument/didClose" => {
                self.docs.remove(&uri);
                self.dirty.retain(|u| *u != uri);
                self.publish(&uri, Json::Arr(Vec::new()));
            }
            "$/cancelRequest" => {
                let target = p.get("id");
                if let Some(i) = self.jobs.iter().position(|j| j.id.as_ref() == Some(target)) {
                    let j = self.jobs.remove(i).unwrap();
                    self.reply_error(j.id.unwrap(), -32800, "istek geri alındı");
                }
            }
            "textDocument/codeAction" => self.reply(id?, fixes(p, &uri)),
            _ => {
                let mut query = vec![("konum".to_string(), p.get("position").clone())];
                let what = match method.as_str() {
                    "textDocument/completion" => "tamamla",
                    "textDocument/hover" => "bilgi",
                    "textDocument/signatureHelp" => "imza",
                    "textDocument/definition" => "tanım",
                    "textDocument/references" => {
                        query.push(("tanımla".into(), p.get("context").get("includeDeclaration").clone()));
                        "kullanımlar"
                    }
                    "textDocument/prepareRename" => "adlanır",
                    "textDocument/rename" => {
                        query.push(("ad".into(), p.get("newName").clone()));
                        "adDeğiştir"
                    }
                    "textDocument/documentSymbol" => "liste",
                    "textDocument/formatting" => "biçimle",
                    // Bilinmeyen bildirim sessizce geçilir, istek yanıtlanır.
                    _ => {
                        if let Some(id) = id {
                            self.reply_error(id, -32601, &format!("'{method}' desteklenmiyor"));
                        }
                        return None;
                    }
                };
                query.push(("iş".into(), what.into()));
                self.jobs.push_back(Job { id: Some(id?), uri, query, docs: self.docs.clone() });
            }
        }
        None
    }

    /// Belge değişti: onun, sonra (onu kullanıyor olabilecek) öteki açık belgelerin tanısı yenilenir.
    fn changed(&mut self, uri: &str) {
        self.dirty.clear();
        self.dirty.push_back(uri.into());
        self.dirty.extend(self.docs.keys().filter(|u| *u != uri).cloned());
    }

    fn publish(&self, uri: &str, diags: Json) {
        self.notify("textDocument/publishDiagnostics", obj([("uri", uri.into()), ("diagnostics", diags)]));
    }

    // ---- İşçi ----

    fn start_next(&mut self) {
        while self.running.is_none() {
            // Bekleyen istek önce: insan yazarken yanıt bekler.
            let job = match self.jobs.pop_front() {
                Some(j) => j,
                None => match self.dirty.pop_front() {
                    Some(uri) => Job { id: None, uri, query: vec![("iş".into(), "tanı".into())], docs: self.docs.clone() },
                    None => return,
                },
            };
            if job.id.is_none() && self.poison.contains(&(job.uri.clone(), text_of(&job))) {
                continue;
            }
            let open = Json::Obj(job.docs.iter().map(|(u, t)| (u.clone(), (&**t).into())).collect());
            let mut q = job.query.clone();
            q.push(("uri".into(), job.uri.as_str().into()));
            q.push(("açık".into(), open));
            let line = Json::Obj(q).text() + "\n";
            self.running = Some((job, Instant::now()));
            if let Err(e) = self.give(&line) {
                self.stop_worker();
                self.failed(&format!("işçi başlatılamadı: {}", crate::hata::io_hata(&e)));
            }
        }
    }

    fn give(&mut self, line: &str) -> std::io::Result<()> {
        if self.served >= REFRESH {
            self.stop_worker();
        }
        if self.process.is_none() {
            self.turn += 1;
            self.served = 0;
            let mut child =
                Command::new(std::env::current_exe()?).args(["sunucu", "--işçi"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
            let (stdin, stdout) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
            let (tx, turn) = (self.tx.clone(), self.turn);
            std::thread::spawn(move || {
                for l in BufReader::new(stdout).lines() {
                    let Ok(l) = l else { break };
                    if tx.send(Event::Worker(turn, Some(l))).is_err() {
                        return;
                    }
                }
                let _ = tx.send(Event::Worker(turn, None));
            });
            self.process = Some(Process { child, stdin });
        }
        self.served += 1;
        let p = self.process.as_mut().unwrap();
        // Yarım kalan yazma işçinin öldüğünü gösterir; bunu okuma ucu bildirir.
        let _ = p.stdin.write_all(line.as_bytes()).and_then(|_| p.stdin.flush());
        Ok(())
    }

    fn stop_worker(&mut self) {
        if let Some(mut p) = self.process.take() {
            let _ = p.child.kill();
            let _ = p.child.wait();
        }
        // Eskisinin yolda olan yanıtı sayılmasın.
        self.turn += 1;
    }

    fn finished(&mut self, line: Option<String>) {
        let Some(r) = line.as_deref().and_then(json::parse) else {
            self.stop_worker();
            self.failed("derleyicide iç hata oldu; bu bir Entobi hatasıdır, programınızın değil");
            return;
        };
        let Some((job, _)) = self.running.take() else { return };
        let error = r.get("hata").str();
        match (job.id, error) {
            (Some(id), None) => self.reply(id, r.get("sonuç").clone()),
            (Some(id), Some(e)) => self.reply_error(id, -32803, e),
            // Bu arada kapanan belgenin tanısı geri gelmesin.
            (None, None) if self.docs.contains_key(&job.uri) => self.publish(&job.uri, r.get("sonuç").clone()),
            (None, _) => {}
        }
    }

    /// Süren iş yanıtsız kaldı.
    fn failed(&mut self, why: &str) {
        let Some((job, _)) = self.running.take() else { return };
        self.notify("window/logMessage", obj([("type", 1.into()), ("message", format!("Entobi: {why} ({})", job.uri).into())]));
        match job.id {
            Some(id) => self.reply_error(id, -32803, why),
            None => {
                let text = text_of(&job);
                self.poison.insert((job.uri, text));
                if self.poison.len() > 64 {
                    self.poison.pop_first();
                }
            }
        }
    }
}

fn text_of(job: &Job) -> Rc<str> {
    job.docs.get(&job.uri).cloned().unwrap_or_else(|| "".into())
}

fn capabilities() -> Json {
    let list = |v: &[&str]| Json::Arr(v.iter().map(|s| (*s).into()).collect());
    let sync = obj([("openClose", true.into()), ("change", 1.into()), ("save", true.into())]);
    let c = obj([
        ("textDocumentSync", sync),
        ("completionProvider", obj([("triggerCharacters", list(&[".", "/"]))])),
        ("hoverProvider", true.into()),
        ("signatureHelpProvider", obj([("triggerCharacters", list(&["(", ","]))])),
        ("definitionProvider", true.into()),
        ("referencesProvider", true.into()),
        ("renameProvider", obj([("prepareProvider", true.into())])),
        ("documentSymbolProvider", true.into()),
        ("documentFormattingProvider", true.into()),
        ("codeActionProvider", obj([("codeActionKinds", list(&["quickfix"]))])),
    ]);
    obj([("capabilities", c), ("serverInfo", obj([("name", "entobi".into()), ("version", crate::SURUM.into())]))])
}

/// Tanıların taşıdığı otomatik ve kullanıcı seçimine bağlı düzeltmeler.
fn fixes(p: &Json, uri: &str) -> Json {
    let mut out = Vec::new();

    for d in p.get("context").get("diagnostics").arr() {
        // Mevcut otomatik düzeltmeler korunur.
        let edits = d.get("data").arr();

        if !edits.is_empty() {
            let title = match edits {
                [e] if e.get("newText").str() == Some("") => "Sil".to_string(),
                [e] => format!(
                    "Düzelt: {}",
                    e.get("newText").str().unwrap_or("").trim()
                ),
                _ => "Düzelt".into(),
            };

            out.push(obj([
                ("title", title.into()),
                ("kind", "quickfix".into()),
                ("diagnostics", vec![d.clone()].into()),
                ("isPreferred", true.into()),
                ("edit", obj([
                    ("changes", obj([(uri, edits.to_vec().into())]))
                ])),
            ]));
        }

        // Düzenleyiciye özel, kullanıcının seçtiği düzeltmeler.
        for action in d.get("editorActions").arr() {
            let Some(title) = action.get("title").str() else {
                continue;
            };

            let edit = action.get("edit");

            out.push(obj([
                ("title", title.into()),
                ("kind", "quickfix".into()),
                ("diagnostics", vec![d.clone()].into()),
                ("edit", obj([
                    ("changes", obj([(uri, vec![edit.clone()].into())]))
                ])),
            ]));
        }
    }

    out.into()
}
