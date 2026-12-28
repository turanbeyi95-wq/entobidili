//! Sürücü: kaynakları yükler, derleme hattını çalıştırır, hataları gösterir.
//! Komut satırı, etkileşimli kabuk ve testler bu katmanı kullanır.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::agac::{ImportPath, Name, Stmt};
use crate::denetci::{Checker, ModuleId, PRELUDE};
use crate::hata::{Diagnostic, Severity, Source, Span};
use crate::tip::{FuncId, HATA_STRUCT, Ty};
use crate::vm::{Fault, Vm};
use crate::yerel::Target;
use crate::{cozumleyici, sozcuk, turkce, uretici};

pub struct Session {
    pub checker: Checker,
    pub vm: Vm,
    pub color: bool,
    /// Uyarıları göster.
    pub warnings: bool,
    /// Hataları editörler için JSON satırları olarak ver (`denetle --json`).
    pub json: bool,
    /// JSON kipinde biriken uyarılar (başarılı derlemede de verilir).
    pub json_warnings: String,
    /// Yüklenmiş modüller: kimlik anahtarı (kanonik yol ya da `<standart>/ad`) → modül.
    loaded: HashMap<PathBuf, ModuleId>,
    /// `SAYI` yüklendi mi?
    parts_loaded: [bool; PARTS.len()],
    /// Yüklenmekte olan modüller (döngü tespiti, D002): (anahtar, görünen ad).
    loading: Vec<(PathBuf, String)>,
    /// Proje kökü (öneri 002, 4.1): `kullan "yol"` buna göre çözülür.
    root: PathBuf,
    /// Kökün hata iletilerinde görünen yolu: ana dosyanın yolu nasıl yazıldıysa ona göre. Derlenen programa da bu girer; tam yol,
    /// programı alan herkese yazanın kullanıcı adını gösterirdi.
    shown_root: PathBuf,
    /// Kabuk girdileri tek bir modülü paylaşır.
    repl_module: Option<ModuleId>,
    /// Ana dosyanın modülü (`sına` yalnız onun testlerini toplar).
    pub main_module: Option<ModuleId>,
    /// `entobi düzelt` için tanılardaki makine düzeltmeleri: (dosya, aralık, yeni metin).
    pub fixes: Vec<(String, Span, String)>,
    /// Dil sunucusu (öneri 040); olağan derlemede boş.
    pub service: Option<Service>,
}

/// Dil sunucusunun derlemeden istedikleri.
#[derive(Default)]
pub struct Service {
    /// Düzenleyicide açık, kaydedilmemiş olabilen metinler (gerçek yoluyla).
    pub open: HashMap<PathBuf, String>,
    /// Çizilmeden toplanan tanılar.
    pub found: std::cell::RefCell<Vec<(std::sync::Arc<Source>, Diagnostic)>>,
    /// Ana dosyada tamamlanacak yer.
    pub probe: Option<u32>,
    /// Ana dosyanın kaynağı.
    pub main: Option<u32>,
}

/// Derleme biriminin rolü.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    /// Giriş modülü (her programdan önce).
    Prelude,
    /// `çalıştır`/`sına`/`denetle` ile verilen dosya ya da kabuk girdisi.
    Main,
    /// `kullan` ile yüklenen dosya.
    Imported,
}

/// Çözülmüş bir `kullan` yolu.
struct Resolved {
    /// Yüklenmiş modüller tablosundaki anahtar.
    key: PathBuf,
    /// Kaynak adı (hata gösterimi): dosya yolu ya da `<standart>/json.ent`.
    source_name: String,
    text: String,
    /// Modül kimliği (tanılarda): `standart/json`, `moduller/para`.
    display: String,
    /// Varsayılan erişim adı (yolun son parçası).
    short: String,
    /// Dosyanın klasörü (eski kural: iç içe `kullan` bu klasöre göre de aranır).
    dir: Option<PathBuf>,
}

/// Kurtarması tam olan söz dizimi hatası: ağaç yazılması gerekenin aynısıdır.
fn recovered(d: &Diagnostic) -> bool {
    matches!(d.code, "S018" | "S024" | "S028")
}

/// Programların kullanabildiği standart modüller.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn public_modules() -> impl Iterator<Item = &'static str> {
    STANDART.iter().map(|(k, _)| *k).filter(|k| !k.starts_with(INTERNAL))
}

/// Ad bir Entobi tanımlayıcısı mı (erişim adı olabilir mi)?
pub(crate) fn is_ident(s: &str) -> bool {
    let (toks, errs) = sozcuk::lex(s);
    errs.is_empty() && matches!(toks.first().map(|t| &t.tok), Some(sozcuk::Tok::Ident(n)) if n == s)
}

/// Proje kökü: `start`tan yukarı doğru `entobi.paket` bulunan ilk klasör, yoksa `start`.
pub(crate) fn find_root(start: &Path) -> PathBuf {
    let start = if start.as_os_str().is_empty() { Path::new(".") } else { start };
    let abs = crate::ortam::real_path(start).unwrap_or_else(|_| start.to_path_buf());
    for a in abs.ancestors() {
        if a.join("entobi.paket").is_file() {
            return a.to_path_buf();
        }
    }
    abs
}

/// `root`un, `dir`in yazıldığı biçimdeki yolu (`dir` çalışılan klasörse boş): `a/b` için `a`, `.` için `..`.
fn shown_root(dir: &Path, root: &Path) -> PathBuf {
    let real = |p: &Path| crate::ortam::real_path(if p.as_os_str().is_empty() { Path::new(".") } else { p }).ok();
    let plain = |p: &Path| if p == Path::new(".") { PathBuf::new() } else { p.to_path_buf() };
    if let Some(a) = dir.ancestors().find(|a| real(a).as_deref() == Some(root)) {
        return plain(a);
    }
    // Yazılan yolda kök geçmiyor: gerçek klasörden yukarı çıkılır.
    let up = real(dir).and_then(|d| Some(d.strip_prefix(root).ok()?.components().count()));
    up.map_or_else(|| root.to_path_buf(), |n| plain(dir).join(vec![".."; n].join("/")))
}

/// Kökten yazılan modülün görünen yolu; ayırıcı, kökün yazıldığı ayırıcıdır (Windows'ta ikisi de olur).
fn shown_path(root: &Path, rel: &str) -> String {
    let root = root.display().to_string();
    let sep = if cfg!(windows) && root.contains('\\') { "\\" } else { "/" };
    let gap = if root.is_empty() || root.ends_with(['/', '\\']) { "" } else { sep };
    format!("{root}{gap}{}.ent", rel.replace('/', sep))
}

/// Yol diskteki adlarla harfi harfine aynı mı? Değilse diskteki yazım (D006).
fn disk_spelling(root: &Path, rel: &Path) -> Option<String> {
    let mut cur = root.to_path_buf();
    let mut parts = Vec::new();
    let mut differs = false;
    for c in rel.components() {
        let want = c.as_os_str().to_string_lossy().to_string();
        let entries: Vec<String> =
            std::fs::read_dir(&cur).ok()?.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
        let got = if entries.contains(&want) {
            want.clone()
        } else {
            let low = want.to_lowercase();
            entries.into_iter().find(|e| e.to_lowercase() == low)?
        };
        differs |= got != want;
        cur.push(&got);
        parts.push(got);
    }
    differs.then(|| parts.join("/"))
}

/// Derleme sonucu: başarıda ana fonksiyonlar (yüklenme sırasıyla).
pub type CompileResult = Result<Vec<FuncId>, String>;

/// Çalıştırma sonucu hatası.
#[derive(Debug)]
pub enum RunError {
    /// Program çık(kod) ile bitti.
    Exit(i32),
    /// En dış düzeye ulaşan hata (gösterime hazır metin). Çıkış kodu 1.
    Error(String),
    /// `panik(...)`: programcı hatası (gösterime hazır metin). Çıkış kodu 101.
    Panic(String),
}

/// Panik ile biten programın çıkış kodu (beklenen hatada 1).
pub const PANIC_EXIT: i32 = 101;

impl Session {
    pub fn new(sink: Box<dyn Write>) -> Session {
        let mut s = Session {
            checker: Checker::new(),
            vm: Vm::new(sink),
            color: false,
            warnings: true,
            json: false,
            json_warnings: String::new(),
            loaded: HashMap::new(),
            loading: Vec::new(),
            parts_loaded: [false; PARTS.len()],
            root: find_root(Path::new(".")),
            shown_root: shown_root(Path::new("."), &find_root(Path::new("."))),
            repl_module: None,
            main_module: None,
            fixes: Vec::new(),
            service: None,
        };
        // Giriş modülü (Sonuç, HataTürü): her programdan önce, çalıştırılacak kodu yok.
        s.loaded.insert(PathBuf::from("<standart>/giriş"), PRELUDE);
        let mut mains = Vec::new();
        if let Err(e) =
            s.compile_unit("<standart>/giriş.ent", GIRIS, None, Role::Prelude, Some(PRELUDE), ("standart/giriş", "giriş"), &mut mains)
        {
            panic!("giriş modülü derlenemedi:\n{e}");
        }
        s
    }

    fn add_source(&mut self, name: &str, text: &str) -> (u32, std::sync::Arc<Source>) {
        let text = turkce::normalize(text).into_owned();
        let src = Source::new(name, text);
        let id = self.vm.prog.sources.len() as u32;
        self.vm.prog.sources.push(src.clone());
        (id, src)
    }

    /// Tanının çizildiği kaynak: kendi kaynağı varsa o (başka modülün genel gövdesi), yoksa birimin kaynağı.
    fn diag_source<'a>(&'a self, d: &Diagnostic, unit: &'a Source) -> &'a Source {
        d.source.and_then(|s| self.vm.prog.sources.get(s as usize)).map_or(unit, |s| &**s)
    }

    fn render(&self, diags: &[Diagnostic], src: &Source) -> String {
        let mut out = String::new();
        let mut sorted: Vec<&Diagnostic> = diags.iter().collect();
        sorted.sort_by_key(|d| (d.severity == Severity::Warning, d.source, d.span.start));
        for d in sorted {
            let src = self.diag_source(d, src);
            if let Some(v) = &self.service {
                let of = self.vm.prog.sources.iter().find(|s| std::ptr::eq(&***s, src));
                v.found.borrow_mut().extend(of.map(|s| (s.clone(), d.clone())));
            } else if self.json {
                out.push_str(&diag_json(d, src));
            } else {
                out.push_str(&d.render(src, self.color));
            }
            out.push('\n');
        }
        out
    }

    /// Kaynak metni ayrıştırır. Ağaç kesin olarak düzeltilebilen hatalarda
    /// (S018, S024) tip denetimine devam edilir; bu hatalar sonra birlikte gösterilir.
    /// Sözcük uyarıları (U013) derlemeyi durdurmaz; hata varsa hatanın nedenini söyleyebildikleri için
    /// onlarla birlikte gösterilir.
    fn parse(&mut self, src: &Source) -> Result<(Vec<Stmt>, Vec<Diagnostic>), String> {
        let (tokens, mut errs) = sozcuk::lex(&src.text);
        let (prog, perrs) = cozumleyici::parse(tokens);
        if cozumleyici::unknown_edition(&perrs) {
            errs.clear();
        }
        errs.extend(perrs);
        // Kurtarması tam olan sözdizimi hataları denetimi durdurmaz (S028: düz süslü parantez olarak okunur).
        if errs.iter().all(|e| e.severity == Severity::Warning || recovered(e)) {
            return Ok((prog, errs));
        }
        // Dil sunucusu yarım programda da tamamlama yapar.
        if self.service.is_some() {
            return Ok((prog, errs));
        }
        // Denetim burada durur; sözdizimi düzeltmeleri yine `entobi düzelt`e gider.
        for d in &errs {
            for (sp, t) in &d.fixes {
                self.fixes.push((src.name.clone(), *sp, t.clone()));
            }
        }
        if !self.warnings {
            errs.retain(|e| e.severity != Severity::Warning);
        }
        Err(self.render(&errs, src))
    }

    /// Bir dosyayı ve `kullan` ile aldığı dosyaları derler.
    pub fn compile_file(&mut self, path: &Path) -> CompileResult {
        let text = std::fs::read_to_string(path).map_err(|e| {
            let hint = match e.kind() {
                std::io::ErrorKind::InvalidData => "\n  = öneri: düzenleyicinizde \"Farklı kaydet\" deyip kodlamayı UTF-8 seçin",
                _ => "",
            };
            format!("'{}' okunamadı: {}{hint}\n", path.display(), crate::hata::io_hata(&e))
        })?;
        self.compile_main(&path.display().to_string(), path, &text)
    }

    /// Standart modülü ana program gibi derler (sözleşmelerini sınamak için).
    fn compile_standard(&mut self, name: &str) -> CompileResult {
        let mut mains = Vec::new();
        let text = standart_modul(name).expect("iç hata: standart modül yok");
        let show = (format!("<standart>/{name}.ent"), format!("standart/{name}"));
        let short = name.rsplit('/').next().unwrap_or(name);
        self.main_module = Some(self.compile_unit(&show.0, text, None, Role::Main, None, (&show.1, short), &mut mains)?);
        Ok(mains)
    }

    /// Ana dosya (yolu `path`, içeriği `text`; editörde kaydedilmemiş olabilir). `name`: kaynağın
    /// görünen adı (hata gösterimi ve hata izi).
    pub(crate) fn compile_main(&mut self, name: &str, path: &Path, text: &str) -> CompileResult {
        let mut mains = Vec::new();
        let dir = path.parent().map(|d| if d.as_os_str().is_empty() { Path::new(".") } else { d });
        self.root = find_root(dir.unwrap_or(Path::new(".")));
        self.shown_root = shown_root(dir.unwrap_or(Path::new(".")), &self.root);
        let canon = crate::ortam::real_path(path).unwrap_or_else(|_| path.to_path_buf());
        let short = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let display = path.display().to_string();
        self.loading.push((canon.clone(), display.clone()));
        let r = self.compile_unit(name, text, dir, Role::Main, None, (&display, &short), &mut mains);
        self.loading.pop();
        let mid = r?;
        self.loaded.insert(canon, mid);
        self.main_module = Some(mid);
        Ok(mains)
    }

    /// Çekirdeğin çıktısını yazan modül (`standart/ekran`): ana programları ve `bas`, `hazırla` yordamları.
    fn load_screen(&mut self) -> crate::yerel::Console {
        let mut mains = Vec::new();
        let (key, text) = ("<standart>/ekran", standart_modul("ekran").expect("iç hata: ekran modülü yok"));
        let r = self.compile_unit("<standart>/ekran.ent", text, None, Role::Imported, None, ("standart/ekran", "ekran"), &mut mains);
        let mid = r.unwrap_or_else(|e| panic!("ekran modülü derlenemedi:\n{e}"));
        self.loaded.insert(PathBuf::from(key), mid);
        let find = |name: &str| self.checker.public_fn(mid, name).expect("iç hata: ekran yordamı yok");
        let (print, ready) = (find("bas"), find("hazırla"));
        crate::yerel::Console { mains, print, ready }
    }

    /// Metni derler (testler ve kabuk için). Kabukta girdiler tek modülü paylaşır.
    pub fn compile_str(&mut self, name: &str, text: &str) -> CompileResult {
        let mut mains = Vec::new();
        let reuse = if self.checker.repl { self.repl_module } else { None };
        let mid = self.compile_unit(name, text, None, Role::Main, reuse, ("<kabuk>", "kabuk"), &mut mains)?;
        if self.checker.repl {
            self.repl_module = Some(mid);
        }
        self.main_module = Some(mid);
        Ok(mains)
    }

    /// `kullan` yolunu çözer (öneri 002, 4.1–4.2). Eski yazımlar (dosyaya göreli yol, `kullan "json"` ile
    /// standart modül, `.ent` uzantısı) hatadır ve makine düzeltmesi taşır (`entobi düzelt`).
    // Hata değeri büyük ama yalnız derleme hatasında, `kullan` başına bir kez döner.
    #[allow(clippy::result_large_err)]
    fn resolve_import(&self, path: &ImportPath, path_span: Span, dir: Option<&Path>, from_std: bool) -> Result<Resolved, Diagnostic> {
        let mods: Vec<&str> = STANDART.iter().map(|(k, _)| *k).filter(|k| !k.starts_with(INTERNAL)).collect();
        let std_module = |name: &str| -> Option<Resolved> {
            standart_modul(name).map(|text| Resolved {
                key: PathBuf::from(format!("<standart>/{name}")),
                source_name: format!("<standart>/{name}.ent"),
                text: text.to_string(),
                display: format!("standart/{name}"),
                short: name.rsplit('/').next().unwrap_or(name).to_string(),
                dir: None,
            })
        };
        match path {
            ImportPath::Package(parts) => {
                let names: Vec<&str> = parts.iter().map(|n| n.text.as_str()).collect();
                if names.len() == 1 {
                    let n = names[0];
                    let mut d = Diagnostic::error("D001", format!("'{n}' bir paket adı değil; modül yolu paket adıyla başlar"), path_span);
                    if standart_modul(n).is_some() {
                        d = d.suggest(format!("standart modül için: kullan standart/{n}")).fix(path_span, format!("standart/{n}"));
                    } else {
                        d = d.note("bu projenin dosyası tırnak içinde yazılır").suggest(format!("kullan \"{n}\""));
                    }
                    return Err(d);
                }
                if names[0] != "standart" {
                    return Err(Diagnostic::error("D001", format!("'{}' paketi yok", names[0]), parts[0].span)
                        .note("bugün yalnız standart kütüphane var (standart/...); bağımlılıklar paketlerle gelecek (öneri 003)")
                        .note(format!("standart kütüphane modülleri: {}", mods.join(", ")))
                        .suggest("bu projenin dosyası için tırnak: kullan \"klasör/dosya\""));
                }
                let rest = names[1..].join("/");
                std_module(&rest).filter(|_| from_std || !rest.starts_with(INTERNAL)).ok_or_else(|| {
                    let mut d = Diagnostic::error("D001", format!("standart kütüphanede '{rest}' modülü yok"), path_span)
                        .note(format!("standart kütüphane modülleri: {}", mods.join(", ")));
                    if matches!(rest.as_str(), "küme" | "dizi" | "liste" | "harita" | "metin" | "para" | "rastgele") {
                        let ad = if rest == "liste" { "dizi" } else { &rest };
                        d = d.note(format!("'{ad}' dilin içindedir, 'kullan' istemez")).suggest("bu satırı silin");
                    } else if let Some(c) = crate::hata::closest(&rest, mods.iter().copied()) {
                        d = d.suggest(format!("standart/{c}")).fix(path_span, format!("standart/{c}"));
                    }
                    d
                })
            }
            ImportPath::File(raw) => {
                let rel = raw.replace('\\', "/");
                if let Some(r) = rel.strip_suffix(".ent") {
                    return Err(Diagnostic::error("D004", "modül yolu uzantısız yazılır", path_span)
                        .suggest(format!("\"{r}\""))
                        .fix(path_span, format!("\"{r}\"")));
                }
                if Path::new(&rel).is_absolute() || rel.split('/').any(|p| p == ".." || p == ".") {
                    return Err(Diagnostic::error("D004", "modül yolu proje kökünden yazılır; mutlak yol, '.' ve '..' olmaz", path_span)
                        .note(format!("proje kökü: {}", self.root.display())));
                }
                let file_rel = PathBuf::from(format!("{rel}.ent"));
                let p = self.root.join(&file_rel);
                if !p.is_file() {
                    let mut d = Diagnostic::error("D001", format!("'{}' dosyası bulunamadı", p.display()), path_span)
                        .note(format!("yol proje kökünden yazılır: {}", self.root.display()));
                    // Eski kural (kullanan dosyanın klasörüne göre) ile bulunuyorsa kökten yazımı öner.
                    let old = dir.map(|d| d.join(&file_rel));
                    let from_root = old.filter(|o| o.is_file()).and_then(|o| {
                        let c = crate::ortam::real_path(&o).ok()?;
                        Some(c.strip_prefix(&self.root).ok()?.with_extension("").to_string_lossy().replace('\\', "/"))
                    });
                    if let Some(rr) = from_root {
                        d = d.suggest(format!("\"{rr}\"")).fix(path_span, format!("\"{rr}\""));
                    } else if standart_modul(&rel).is_some() {
                        d = d
                            .note("tırnaklı yol bu projenin dosyasıdır; standart modül tırnaksız yazılır")
                            .suggest(format!("kullan standart/{rel}"))
                            .fix(path_span, format!("standart/{rel}"));
                    } else {
                        d = d.note(format!("standart kütüphane modülleri: {} (kullan standart/ad)", mods.join(", ")));
                    }
                    return Err(d);
                }
                let canon = crate::ortam::real_path(&p).unwrap_or_else(|_| p.clone());
                // Sembolik bağ kök dışını göstermesin.
                let Ok(inside) = canon.strip_prefix(&self.root) else {
                    return Err(Diagnostic::error("D004", "modül proje kökünün dışını gösteriyor (sembolik bağ)", path_span)
                        .note(format!("proje kökü: {}", self.root.display())));
                };
                if let Some(sp) = disk_spelling(&self.root, &file_rel) {
                    let fixed = sp.strip_suffix(".ent").unwrap_or(&sp).to_string();
                    return Err(Diagnostic::error("D006", "yol diskteki adla harfi harfine aynı değil", path_span)
                        .note("büyük/küçük harf duyarsız dosya sistemlerinde bulunan yol başka bilgisayarda bulunmaz")
                        .suggest(format!("\"{fixed}\""))
                        .fix(path_span, format!("\"{fixed}\"")));
                }
                let display = inside.with_extension("").to_string_lossy().replace('\\', "/");
                let open = self.service.as_ref().and_then(|v| v.open.get(&canon).cloned());
                let text = open.map_or_else(|| std::fs::read_to_string(&p), Ok).map_err(|e| {
                    Diagnostic::error("D001", format!("'{}' okunamadı: {}", p.display(), crate::hata::io_hata(&e)), path_span)
                })?;
                let short = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                Ok(Resolved {
                    key: canon,
                    source_name: shown_path(&self.shown_root, &rel),
                    text,
                    display,
                    short,
                    dir: p.parent().map(|d| d.to_path_buf()),
                })
            }
        }
    }

    /// Bir derleme birimini (ve `kullan` ile aldıklarını) derler; modülünü döndürür.
    #[allow(clippy::too_many_arguments)]
    fn compile_unit(
        &mut self,
        name: &str,
        text: &str,
        dir: Option<&Path>,
        role: Role,
        reuse: Option<ModuleId>,
        (display, short): (&str, &str),
        mains: &mut Vec<FuncId>,
    ) -> Result<ModuleId, String> {
        let (sid, src) = self.add_source(name, text);
        if let (Some(v), Role::Main) = (&mut self.service, role) {
            v.main = Some(sid);
            self.checker.notes = Some(Default::default());
            // Giriş modülü notlardan önce derlendi: tanımlarının yeri şimdi alınır.
            for (i, s) in self.vm.prog.sources[..sid as usize].iter().enumerate() {
                self.checker.note_program(&cozumleyici::parse(sozcuk::lex(&s.text).0).0, i as u32, PRELUDE);
            }
            self.checker.notes.as_mut().unwrap().probe = v.probe.map(|p| (sid, p));
        }
        for (i, (path, part, wanted)) in PARTS.iter().enumerate() {
            if !matches!(role, Role::Prelude) && !self.parts_loaded[i] && wanted(&src.text) {
                self.parts_loaded[i] = true;
                self.compile_unit(path, part, None, Role::Prelude, Some(PRELUDE), ("standart/giriş", "giriş"), mains)?;
            }
        }
        let (mut prog, syntax_errs) = self.parse(&src)?;
        crate::sozlesme::fill(&mut prog, &src.text);
        // Rolü yazar işaretler: en dış düzeyde en az bir `açık` bildirim kütüphane yapar (4.5).
        let library = prog.iter().any(|s| match s {
            Stmt::Fn(d) => d.public,
            Stmt::Struct(d) => d.public,
            Stmt::Enum(d) => d.public,
            Stmt::Interface(d) => d.public,
            Stmt::Let { public, .. } => *public,
            _ => false,
        });
        let mid = match reuse {
            Some(m) => m,
            None => self.checker.add_module(display, short, library),
        };
        let nerr = self.checker.errors.len();
        let nwarn = self.checker.warnings.len();
        // Dil sunucusu alınamayan modülü (tanısı verildi) atlayıp ana dosyayı yine denetler: tamamlama sürer.
        let lenient = self.service.is_some() && role == Role::Main;
        let mut skipped = false;
        // Önce kullanılan modüller (her biri bir kez yüklenir; döngü D002).
        for s in &prog {
            let Stmt::Import { path, path_span, alias, span } = s else { continue };
            let r = match self.resolve_import(path, *path_span, dir, name.starts_with("<standart>/")) {
                Ok(r) => r,
                Err(d) => {
                    // Yol hatasının düzeltmesi de `entobi düzelt`e gider (ör. `kullan "json"`).
                    for (sp, t) in &d.fixes {
                        self.fixes.push((src.name.clone(), *sp, t.clone()));
                    }
                    let e = self.render(&[d], &src);
                    if lenient {
                        skipped = true;
                        continue;
                    }
                    return Err(e);
                }
            };
            if let Some(i) = self.loading.iter().position(|(k, _)| *k == r.key) {
                let mut chain: Vec<String> = self.loading[i..].iter().map(|(_, n)| n.clone()).collect();
                chain.push(self.loading[i].1.clone());
                let d = Diagnostic::error("D002", format!("modüller birbirini kullanıyor: {}", chain.join(" → ")), *path_span)
                    .note("modül çizgesi döngüsüz olmalı (öneri 002, 4.7)")
                    .suggest("ikisinin de kullandığı parçayı üçüncü bir modüle taşıyın");
                return Err(self.render(&[d], &src));
            }
            let target = match self.loaded.get(&r.key) {
                Some(m) => *m,
                None => {
                    self.loading.push((r.key.clone(), r.display.clone()));
                    let res =
                        self.compile_unit(&r.source_name, &r.text, r.dir.as_deref(), Role::Imported, None, (&r.display, &r.short), mains);
                    self.loading.pop();
                    let m = match res {
                        Err(_) if lenient => {
                            skipped = true;
                            continue;
                        }
                        r => r?,
                    };
                    self.loaded.insert(r.key.clone(), m);
                    m
                }
            };
            // Hiç `açık` adı olmayan dosya bir programdır; kullanılamaz (öneri 002, 4.5).
            if !self.checker.modules[target as usize].library {
                let d = Diagnostic::error("D007", format!("{} hiçbir adı dışa açmıyor", r.display), *span)
                    .note("kullanılan dosyada dışa açılacak adlar 'açık' ile işaretlenir; 'açık' adı olmayan dosya programdır")
                    .suggest(format!("{} içinde kullanılacak tanımların başına 'açık' yazın", r.display));
                return Err(self.render(&[d], &src));
            }
            let alias_name = match alias {
                Some(a) => Some(a.clone()),
                // Tırnaklı yolda ad kapanan tırnaktan önce biter.
                None if is_ident(&r.short) => {
                    let quote = u32::from(!matches!(path, ImportPath::Package(_)));
                    Some(Name { text: r.short.clone(), span: Span { start: path_span.start, end: path_span.end - quote } })
                }
                None => {
                    let d = Diagnostic::error("D005", format!("'{}' bir ad olamaz; modüle erişim adı verin", r.short), *path_span)
                        .suggest(format!("kullan {} olarak uygunAd", path.display()));
                    return Err(self.render(&[d], &src));
                }
            };
            if let Some(a) = alias_name {
                self.checker.source = sid;
                self.checker.add_import(mid, &a, target, *span);
            }
        }
        let from = self.checker.funcs.len();
        self.checker.trying = self.checker.test_mode && role == Role::Main;
        self.checker.unit = Some(crate::soru::Unit::new(sid, src.clone()));
        let main = self.checker.check_program(&prog, sid, mid, role == Role::Imported);
        if self.checker.test_mode && role == Role::Main && self.checker.errors.len() == nerr {
            self.checker.add_trials(mid, &src.text);
        }
        crate::sahiplik::check(&mut self.checker, from);
        let mut errs: Vec<Diagnostic> = self.checker.errors.drain(nerr..).collect();
        let (syntax_warns, syntax_errs): (Vec<_>, Vec<_>) = syntax_errs.into_iter().partition(|d| d.severity == Severity::Warning);
        // Kurtarılamayan söz dizimi hatasında ağaç eksiktir: denetçinin söyledikleri onun sonucudur.
        if skipped || self.service.is_some() && !syntax_errs.iter().all(recovered) {
            errs.clear();
        }
        errs.extend(syntax_errs);
        let mut warns: Vec<Diagnostic> = self.checker.warnings.drain(nwarn..).collect();
        warns.extend(syntax_warns);
        // Şüpheli kod (öneri 031). Kabukta tanımlar sonraki girdide kullanılabilir.
        if errs.is_empty() && self.warnings && !self.checker.repl {
            warns.extend(crate::supheli::check(&prog, &src.text, &self.checker.owner_lets));
        }
        self.checker.owner_lets.clear();
        // "Değiştirilen kopya" uyarısı (U014, öneri 005 D1).
        if errs.is_empty() && crate::bellek::value_mode() {
            warns.extend(crate::kopya_uyarisi::check(&self.checker, from));
        }
        if errs.is_empty() && !self.checker.task_starts.is_empty() {
            errs.extend(crate::gorev_denetimi::check(&mut self.checker));
        }
        for d in errs.iter().chain(warns.iter()) {
            // Düzeltme, konumların ait olduğu dosyaya (başka modülün genel gövdesi o modülün dosyasına).
            let file = self.diag_source(d, &src).name.clone();
            for (sp, t) in &d.fixes {
                self.fixes.push((file.clone(), *sp, t.clone()));
            }
        }
        if !errs.is_empty() || skipped {
            let mut all = errs;
            if self.warnings {
                all.extend(warns);
            }
            return Err(self.render(&all, &src));
        }
        if self.warnings && !warns.is_empty() {
            let r = self.render(&warns, &src);
            if self.json {
                self.json_warnings.push_str(&r);
            } else {
                crate::ortam::diagnose(&r);
            }
        }
        let gerrs = uretici::generate(&mut self.vm.prog, &self.checker, from);
        // Üretici tanıları da düzeltme taşıyabilir (`çekirdek` profilinde `.kopya()`, öneri 005 D4).
        for d in &gerrs {
            let file = self.diag_source(d, &src).name.clone();
            for (sp, t) in &d.fixes {
                self.fixes.push((file.clone(), *sp, t.clone()));
            }
        }
        if !gerrs.is_empty() {
            return Err(self.render(&gerrs, &src));
        }
        self.vm.load();
        mains.push(main);
        Ok(mid)
    }

    /// Derlenmiş ana fonksiyonları sırayla çalıştırır.
    pub fn run(&mut self, mains: &[FuncId]) -> Result<(), RunError> {
        // Dizinin sanal makinedeki yerleşimi baytlarınki değildir: farklı sonuç yerine ret (K17).
        if std::mem::take(&mut self.checker.raw_memory) {
            let d = crate::guvensiz::YALNIZ_DERLENIR;
            return Err(RunError::Error(format!(
                "hata: {d}\n  = not: sanal makinede dizi öğeleri bellekteki baytlar gibi dizilmez\n  = öneri: entobi derle program.ent -o program && ./program\n  = not: giriş/çıkış kapısı ya da standart/ekran kullanan program için: entobi derle --çekirdek program.ent\n"
            )));
        }
        for &m in mains {
            let r = self.vm.run_main(m);
            // Program hatayla bitiyor: yanıt bekleyen web bağlantılarına en iyi çabayla 500 (öneri 001, 4.8).
            if matches!(r, Err(Fault::Unhandled(_) | Fault::Panic(_))) {
                self.vm.net.fail_pending();
            }
            match r {
                Ok(()) => {}
                Err(Fault::Exit(code)) => return Err(RunError::Exit(code)),
                Err(Fault::Unhandled(h)) => return Err(RunError::Error(self.render_runtime(h, "hata"))),
                // Fail çalıştırmanın dışına çıkmaz (leave panike çevirir); burada yalnız eksiksizlik için.
                Err(Fault::Panic(h) | Fault::Fail(h)) => return Err(RunError::Panic(self.render_runtime(h, "panik"))),
            }
        }
        Ok(())
    }

    /// `kind`: başlık ("hata", "panik").
    pub fn render_runtime(&self, h: u64, kind: &str) -> String {
        let (red, blue, bold, reset) = if self.color { ("\x1b[31;1m", "\x1b[34;1m", "\x1b[1m", "\x1b[0m") } else { ("", "", "", "") };
        let msg = self.vm.error_message(h);
        let mut out = String::new();
        let _ = writeln!(out, "{red}{kind}{reset}{bold}: {msg}{reset}");
        let trace = &self.vm.last_trace;
        if let Some(t) = trace.first() {
            if let Some(src) = self.vm.prog.sources.get(t.source as usize) {
                let line = t.line as usize;
                if line >= 1 && line <= src.line_count() {
                    let g = line.to_string().len();
                    let pad = " ".repeat(g);
                    let _ = writeln!(out, "{pad}{blue}-->{reset} {}:{line}", src.name);
                    let _ = writeln!(out, "{pad} {blue}|{reset}");
                    let _ = writeln!(out, "{blue}{line} |{reset} {}", src.line_text(line));
                    let _ = writeln!(out, "{pad} {blue}|{reset}");
                }
            }
        }
        // Hata dönüş izi: hatanın doğduğu yerden en dış düzeye kadar geçtiği 'dene' satırları.
        let et = if kind == "hata" { self.vm.trace_lines(h) } else { Vec::new() };
        if et.len() > 1 {
            let _ = writeln!(out, "{bold}hata izi{reset} (hatanın doğduğu yerden başlayarak):");
            for l in et {
                let _ = writeln!(out, "  {l}");
            }
            return out;
        }
        if trace.len() > 1 {
            let _ = writeln!(out, "{bold}çağrı yığını{reset} (en son çağrı en üstte):");
            // Satırı olmayan, derleyicinin kurduğu ara fonksiyondur (`denetci.rs`, `value_adapter`).
            for t in trace.iter().filter(|t| t.line != 0) {
                let file = self.vm.prog.sources.get(t.source as usize).map_or("?", |s| s.name.as_str());
                let name = if t.func == "<ana>" { "ana program" } else { t.func.as_str() };
                let _ = writeln!(out, "  {name}  ({file}:{})", t.line);
            }
        }
        out
    }
}

/// JSON metin kaçışı.
fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Bir hatayı editörler için tek satırlık JSON nesnesi olarak yazar.
fn diag_json(d: &Diagnostic, src: &Source) -> String {
    let (l1, c1) = src.line_col(d.span.start);
    let (l2, c2) = src.line_col(d.span.end.max(d.span.start + 1).min(src.text.len() as u32));
    let notes: Vec<String> = d.notes.iter().map(|n| json_str(n)).collect();
    // Makine düzeltmeleri (K10): aralık (satır/sütun, 1'den) ve yeni metin; editör doğrudan uygular.
    let fixes: Vec<String> = d
        .fixes
        .iter()
        .map(|(sp, t)| {
            let (a1, b1) = src.line_col(sp.start);
            let (a2, b2) = src.line_col(sp.end.min(src.text.len() as u32));
            format!("{{\"satir\":{a1},\"sutun\":{b1},\"bitis_satir\":{a2},\"bitis_sutun\":{b2},\"metin\":{}}}", json_str(t))
        })
        .collect();
    format!(
        "{{\"dosya\":{},\"satir\":{l1},\"sutun\":{c1},\"bitis_satir\":{l2},\"bitis_sutun\":{c2},\"duzey\":\"{}\",\"kod\":{},\"mesaj\":{},\"etiket\":{},\"notlar\":[{}],\"oneri\":{},\"duzeltmeler\":[{}]}}",
        json_str(&src.name),
        if d.severity == Severity::Warning { "uyari" } else { "hata" },
        json_str(d.code),
        json_str(&d.message),
        d.label.as_deref().map_or("null".to_string(), json_str),
        notes.join(","),
        d.suggestion.as_deref().map_or("null".to_string(), json_str),
        fixes.join(","),
    )
}

/// Editörler için: kaydedilmemiş metni `path` adıyla denetler (`kullan` yolları
/// dosyanın klasörüne göre). Çıktı JSON satırlarıdır; hata varsa `Err`.
pub fn check_json(path: &Path, text: &str) -> Result<String, String> {
    let mut s = Session::new(Box::new(std::io::sink()));
    s.json = true;
    s.compile_main(&path.display().to_string(), path, text)?;
    Ok(s.json_warnings)
}

/// Test sonucu.
pub struct TestReport {
    pub passed: usize,
    pub failed: usize,
}

/// `sına` ile başlayan parametresiz fonksiyonları çalıştırır (`entobi sına`).
pub fn run_tests(path: &Path, color: bool) -> Result<TestReport, String> {
    let (green, red, reset) = if color { ("\x1b[32;1m", "\x1b[31;1m", "\x1b[0m") } else { ("", "", "") };
    let mut s = Session::new(Box::new(std::io::stdout()));
    s.color = color;
    s.checker.test_mode = true;
    let mains = match standard_name(path) {
        Some(name) => s.compile_standard(&name)?,
        None => s.compile_file(path)?,
    };
    // Yalnız verilen dosyanın testleri (kullanılan modüllerinki değil; öneri 002, 4.9).
    let own = s.main_module;
    let tests: Vec<(u32, String)> = s
        .checker
        .sigs
        .iter()
        .enumerate()
        .filter(|(i, sig)| {
            Some(sig.module) == own
                && sig.name.starts_with("sına")
                && sig.params.is_empty()
                && !sig.unsafe_
                && (!sig.two_channel || sig.throws == Some(Ty::Struct(HATA_STRUCT)))
                && s.checker.funcs.get(*i).is_some_and(|f| f.is_some())
        })
        .map(|(i, sig)| (i as u32, sig.name.clone()))
        .collect();
    // Önce en dış düzey (küresel değişkenler ve hazırlık).
    if let Err(e) = s.run(&mains) {
        return Err(match e {
            RunError::Exit(c) => format!("program çık({c}) ile bitti, testler çalışmadı\n"),
            RunError::Error(m) | RunError::Panic(m) => m,
        });
    }
    let skipped: Vec<String> = s
        .checker
        .sigs
        .iter()
        .filter(|sig| Some(sig.module) == own && sig.name.starts_with("sına") && !sig.params.is_empty())
        .map(|sig| sig.name.clone())
        .collect();
    // Test hatası genel Hata olmalı (mesajı okunur); tipli hata `dene` ile kendiliğinden Hata'ya çevrilir.
    let fallible: Vec<String> = s
        .checker
        .sigs
        .iter()
        .filter(|sig| {
            Some(sig.module) == own && sig.name.starts_with("sına") && sig.two_channel && sig.throws != Some(Ty::Struct(HATA_STRUCT))
        })
        .map(|sig| sig.name.clone())
        .collect();
    let mut rep = TestReport { passed: 0, failed: 0 };
    let contracts = std::mem::take(&mut s.checker.contracts);
    let extra = if contracts.is_empty() { String::new() } else { format!(", {} sözleşme", contracts.len()) };
    println!("{}: {} test{extra}", path.display(), tests.len());
    for name in skipped {
        println!("  ! {name}: parametre aldığı için test sayılmadı (testler parametresiz olmalı)");
    }
    for name in &fallible {
        println!("  ! {name}: test sayılmadı; testler yalnız 'fırlatır Hata' ile bildirilebilir");
    }
    for (fid, name) in tests {
        let t0 = crate::ortam::Instant::now();
        let r = s.vm.call_function(fid);
        crate::kutuphane::gorev::join_all(&mut s.vm);
        if r.is_err() {
            // Panik `kapanırken` koşmaz (öneri 006): kalan testlere açık dosya bırakılmaz.
            s.vm.files = Default::default();
            s.vm.sockets = Default::default();
            s.vm.programs = Default::default();
        }
        match r {
            Ok(()) => {
                rep.passed += 1;
                println!("  {green}✓{reset} {name} ({:.1} ms)", t0.elapsed().as_secs_f64() * 1000.0);
            }
            Err(Fault::Exit(_)) => {
                rep.failed += 1;
                println!("  {red}✗{reset} {name}: test çık() çağırdı");
            }
            Err(f @ (Fault::Panic(h) | Fault::Unhandled(h) | Fault::Fail(h))) => {
                rep.failed += 1;
                let msg = s.vm.error_message(h);
                let line = match f {
                    Fault::Unhandled(_) => s.vm.trace_origin(h),
                    _ => s.vm.last_trace.first().map(|t| t.line),
                };
                let at = line.map(|l| format!(" (satır {l})")).unwrap_or_default();
                println!("  {red}✗{reset} {name}: {msg}{at}");
            }
        }
    }
    for c in &contracts {
        let t0 = crate::ortam::Instant::now();
        let r = crate::deneme::trial(&mut s.vm, &s.checker, c);
        match r.ok {
            Some(true) => {
                rep.passed += 1;
                println!("  {green}✓{reset} {} ({:.1} ms)", r.text, t0.elapsed().as_secs_f64() * 1000.0);
            }
            Some(false) => {
                rep.failed += 1;
                println!("  {red}✗{reset} {}", r.text);
            }
            None => println!("  ! {}", r.text),
        }
        r.notes.iter().for_each(|n| println!("      {n}"));
    }
    Ok(rep)
}

/// Derleyiciye gömülü standart kütüphane modülleri (Entobi ile yazılmıştır).
/// Her programdan önce yüklenen giriş modülü.
const GIRIS: &str = include_str!("../standart/giris.ent");
type Part = (&'static str, &'static str, fn(&str) -> bool);
/// Giriş modülünün parçaları: açılışı uzatmasın diye yalnız adları anılınca yüklenir.
const PARTS: [Part; 4] = [
    ("<standart>/sayı.ent", include_str!("../standart/sayi.ent"), |t| NUMBER_WORDS.iter().any(|w| t.contains(w)) || reads_in_base(t)),
    ("<standart>/uçlar.ent", include_str!("../standart/uclar.ent"), |t| {
        ["enBüyük", "enKüçük", "ortalama", "yakınMı"].iter().any(|w| t.match_indices(w).any(|(i, _)| t[..i].trim_end().ends_with('.')))
    }),
    ("<standart>/para.ent", include_str!("../standart/para.ent"), |t| t.contains("TL") || has_word(t, "para")),
    ("<standart>/küme.ent", include_str!("../standart/kume.ent"), |t| has_word(t, "küme") || has_word(t, "Küme")),
];
fn has_word(t: &str, w: &str) -> bool {
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    t.match_indices(w).any(|(i, _)| !letter(t[..i].chars().next_back()) && !letter(t[i + w.len()..].chars().next()))
}

const NUMBER_WORDS: [&str; 10] =
    ["oğal64", "doyumlu", "birSayısı", "baştakiSıfır", "sondakiSıfır", "baytlarıÇevir", "bitDöndür", "onaltılı", "ikili", "_tabanda"];

/// `m.tam(16)`: `tam` adından sonra boş olmayan ayraç.
fn reads_in_base(text: &str) -> bool {
    let inside = |r: &str| r.trim_start().strip_prefix('(').is_some_and(|r| !r.trim_start().starts_with(')'));
    text.match_indices("tam").any(|(i, w)| inside(&text[i + w.len()..]))
}

/// Standart kütüphanenin kendi parçaları: yalnız standart modüller kullanır, programa yok sayılır.
const INTERNAL: &str = "iç/";

pub const STANDART: &[(&str, &str)] = &[
    ("iç/aes", include_str!("../standart/ic/aes.ent")),
    ("iç/ikili", include_str!("../standart/ic/ikili.ent")),
    ("iç/imza", include_str!("../standart/ic/imza.ent")),
    ("iç/kayıt", include_str!("../standart/ic/kayit.ent")),
    ("iç/kilit", include_str!("../standart/ic/kilit.ent")),
    ("iç/sertifika", include_str!("../standart/ic/sertifika.ent")),
    ("iç/tls", include_str!("../standart/ic/tls.ent")),
    ("iç/x25519", include_str!("../standart/ic/x25519.ent")),
    ("bağlantı", include_str!("../standart/baglanti.ent")),
    ("csv", include_str!("../standart/csv.ent")),
    ("desen", include_str!("../standart/desen.ent")),
    ("dosya", include_str!("../standart/dosya.ent")),
    ("ekran", include_str!("../standart/ekran.ent")),
    ("istek", include_str!("../standart/istek.ent")),
    ("json", include_str!("../standart/json.ent")),
    ("özet", include_str!("../standart/ozet.ent")),
    ("program", include_str!("../standart/program.ent")),
    ("sıkıştırma", include_str!("../standart/sikistirma.ent")),
    ("matematik", include_str!("../standart/matematik.ent")),
    ("matris", include_str!("../standart/matris.ent")),
    ("sayısal", include_str!("../standart/sayisal.ent")),
    ("türkçe", include_str!("../standart/turkce.ent")),
    ("veritabanı", include_str!("../standart/veritabani.ent")),
    ("şifre", include_str!("../standart/sifre.ent")),
    ("zaman", include_str!("../standart/zaman.ent")),
    ("web", include_str!("../standart/web.ent")),
];

/// `entobi sına standart/matematik`: diskte böyle bir dosya yoksa derleyicinin içindeki modül.
pub fn standard_name(path: &Path) -> Option<String> {
    let name = path.to_str()?.strip_prefix("standart/")?;
    (!path.exists() && standart_modul(name).is_some()).then(|| name.to_string())
}

fn standart_modul(name: &str) -> Option<&'static str> {
    let n = name.strip_suffix(".ent").unwrap_or(name);
    STANDART.iter().find(|(k, _)| *k == n).map(|(_, t)| *t)
}

/// `entobi derle`: programı çalıştırılabilir dosyaya çevirir. `out` verilmezse çıktı, çalışılan klasörde kaynağın `.ent`siz adıdır.
/// `kernel`: işletim sistemsiz program (öneri 016).
pub fn build_file(path: &Path, out: Option<&Path>, kernel: bool, target: Target, color: bool) -> i32 {
    let fail = |m: String| {
        eprintln!("hata: {m}");
        1
    };
    let windows = target == Target::Windows;
    let exe = |n: &std::ffi::OsStr| {
        let mut n = n.to_os_string();
        n.push(".exe");
        PathBuf::from(n)
    };
    let out = match out {
        // Windows yalnız `.exe` ile biten dosyayı program sayar.
        Some(o) if windows && !o.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) => exe(o.as_os_str()),
        Some(o) => o.to_path_buf(),
        None if path.extension().is_some_and(|x| x == "ent") => {
            let name = path.file_stem().unwrap();
            if windows { exe(name) } else { name.into() }
        }
        None => return fail(format!("'{}' adı '.ent' ile bitmiyor; çıktı adını yazın: -o program", path.display())),
    };
    if let Err(m) = check_output(&out) {
        return fail(m);
    }
    let mut s = Session::new(Box::new(std::io::stdout()));
    s.color = color;
    let console = if kernel { Some(s.load_screen()) } else { None };
    let mains = match s.compile_file(path) {
        Ok(m) => m,
        Err(e) => {
            eprint!("{e}");
            return 1;
        }
    };
    let bytes = match crate::yerel::compile(&s.checker, &s.vm.prog.sources, &mains, console, target) {
        Ok(b) => b,
        Err(errs) => {
            for (src, d) in errs {
                eprintln!("{}", d.render(&s.vm.prog.sources[src as usize], color));
            }
            return 1;
        }
    };
    if let Err(e) = write_program(&out, &bytes) {
        let open = if cfg!(windows) && out.is_file() { "; program hâlâ açıksa penceresini kapatıp yeniden deneyin" } else { "" };
        return fail(format!("'{}' yazılamadı: {}{open}", out.display(), crate::hata::io_hata(&e)));
    }
    // Yalın ad kabukta komut olarak aranır; olduğu gibi çalıştırılabilecek yol gösterilir.
    let shown = if out.components().count() == 1 { Path::new(".").join(&out) } else { out };
    eprintln!("derlendi: {} ({} KB)", shown.display(), bytes.len().div_ceil(1024));
    if kernel {
        eprintln!("denemek için: qemu-system-x86_64 -cpu max -serial stdio -kernel {}", shown.display());
        return 0;
    }
    let (name, here) = match target {
        Target::X86 => ("x86-64 Linux", cfg!(target_arch = "x86_64")),
        Target::Arm => ("arm64 Linux", cfg!(target_arch = "aarch64")),
        Target::Windows => ("64 bit Windows", true),
    };
    if !here || cfg!(windows) != windows {
        eprintln!("not: program {name} içindir, bu bilgisayarda çalışmaz");
    }
    0
}

/// Çıktının yeri uygun mu? Program olmayan dosyanın (kaynak, belge) üzerine yazılmaz: `-o` yanındaki yanlış ad ya da
/// kaynakla aynı addaki `.ent`siz dosya sessizce kaybolmasın.
fn check_output(out: &Path) -> Result<(), String> {
    use std::io::Read;
    let Ok(m) = std::fs::metadata(out) else { return Ok(()) };
    if m.is_dir() {
        return Err(format!("'{}' bir klasör; çıktı için başka bir ad yazın: -o program", out.display()));
    }
    if !m.is_file() {
        return Ok(());
    }
    let mut head = Vec::new();
    std::fs::File::open(out)
        .and_then(|f| f.take(4).read_to_end(&mut head))
        .map_err(|e| format!("'{}' okunamadı: {}", out.display(), crate::hata::io_hata(&e)))?;
    if head.is_empty() || head == *b"\x7fELF" || head.starts_with(b"MZ") {
        return Ok(());
    }
    Err(format!("'{}' var ve bir program değil; üzerine yazılmadı. Çıktı için başka bir ad yazın: -o program", out.display()))
}

/// Yanındaki geçici dosyaya yazıp yerine taşır: çalışmakta olan program da yeniden derlenebilir, yarım dosya kalmaz.
fn write_program(out: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if std::fs::metadata(out).is_ok_and(|m| !m.is_file()) {
        return std::fs::write(out, bytes);
    }
    let mut name = std::ffi::OsString::from(".");
    name.push(out.file_name().ok_or(std::io::ErrorKind::InvalidInput)?);
    name.push(format!(".{}.tmp", crate::ortam::pid()));
    let tmp = out.with_file_name(name);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o755);
    let mut f = o.open(&tmp)?;
    let r = f.write_all(bytes);
    // Windows açık dosyanın adını değiştirmez.
    drop(f);
    let r = r.and_then(|_| replace(&tmp, out));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

#[cfg(not(windows))]
fn replace(tmp: &Path, out: &Path) -> std::io::Result<()> {
    std::fs::rename(tmp, out)
}

/// Virüs denetimi yeni yazılan programı kısa süre açık tutabilir; o sırada ad değiştirmek "erişim engellendi" (5) ya da
/// "kullanımda" (32) verir.
#[cfg(windows)]
fn replace(tmp: &Path, out: &Path) -> std::io::Result<()> {
    let mut left = 10;
    loop {
        match std::fs::rename(tmp, out) {
            Err(e) if left > 0 && matches!(e.raw_os_error(), Some(5 | 32)) => left -= 1,
            r => return r,
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Bir dosyayı derleyip çalıştırır; çıkış kodunu döndürür.
pub fn run_file(path: &Path, args: Vec<std::ffi::OsString>, color: bool) -> i32 {
    let mut s = Session::new(Box::new(std::io::stdout()));
    s.color = color;
    s.vm.args = args;
    let mains = match s.compile_file(path) {
        Ok(m) => m,
        Err(e) => {
            eprint!("{e}");
            return 1;
        }
    };
    // Çıktı terminaldeyse satır satır yazılır (C stdio gibi): iç hatada (sürüm derlemesi panik=abort,
    // tampon boşaltılamaz) ekrandaki çıktı kaybolmaz (#20). Dosya/boru tamponlu kalır (hız).
    s.vm.line_flush = std::io::stdout().is_terminal();
    let r = s.run(&mains);
    if std::env::var_os("ENTOBI_ISTATISTIK").is_some() {
        let h = &s.vm.heap;
        eprintln!(
            "[istatistik] süre: {:.3} sn, çöp toplama: {} kez, {:.3} sn, canlı nesne: {}, ayırma: {}, kopya: {} ({} KB)",
            s.vm.start_time.elapsed().as_secs_f64(),
            h.collections,
            h.gc_time.as_secs_f64(),
            h.live_objects(),
            h.allocs,
            h.copies,
            h.copied_bytes / 1024
        );
    }
    match r {
        Ok(()) => 0,
        Err(RunError::Exit(code)) => code,
        Err(RunError::Error(e)) => {
            s.vm.flush();
            eprint!("{e}");
            1
        }
        Err(RunError::Panic(e)) => {
            s.vm.flush();
            eprint!("{e}");
            PANIC_EXIT
        }
    }
}

/// Testler için: kaynağı çalıştırıp çıktıyı (ya da hatayı) metin olarak döndürür.
pub fn run_capture(name: &str, text: &str) -> Result<String, String> {
    run_capture_impl(name, text, None)
}

/// Testler için: dosyayı (`kullan` yolları dosyanın klasörüne göre) çalıştırır.
pub fn run_capture_file(path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    run_capture_impl(&path.file_name().unwrap_or_default().to_string_lossy(), &text, Some(path))
}

fn run_capture_impl(name: &str, text: &str, path: Option<&Path>) -> Result<String, String> {
    #[derive(Clone, Default)]
    struct Buf(Rc<std::cell::RefCell<Vec<u8>>>);
    impl Write for Buf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let buf = Buf::default();
    let mut s = Session::new(Box::new(buf.clone()));
    s.warnings = false;
    let mains = match path {
        Some(p) => s.compile_main(name, p, text)?,
        None => s.compile_str(name, text)?,
    };
    let r = s.run(&mains);
    s.vm.flush();
    let out = String::from_utf8_lossy(&buf.0.borrow()).to_string();
    match r {
        Ok(()) | Err(RunError::Exit(_)) => Ok(out),
        Err(RunError::Error(e) | RunError::Panic(e)) => Err(format!("{out}{e}")),
    }
}
