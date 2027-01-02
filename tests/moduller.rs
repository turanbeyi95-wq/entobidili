//! Öneri 002 (modüller): birden çok dosya gerektiren sürücü davranışları.

use std::path::PathBuf;
use std::process::Command;

fn tmp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("entobi_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// `entobi sına` yalnız verilen dosyanın testlerini koşar; kullanılan modülünkileri değil (4.9).
#[test]
fn sina_yalniz_verilen_dosya() {
    let d = tmp_dir("sina");
    std::fs::write(
        d.join("para.ent"),
        "açık fonksiyon kdv(x: ondalık) -> ondalık\n    döndür x * 0.2\nson\n\nfonksiyon sınaModülİçi()\n    doğrula(yanlış, \"modülün kendi testi\")\nson\n",
    )
    .unwrap();
    std::fs::write(d.join("ana.ent"), "kullan \"para\"\n\nfonksiyon sınaAna()\n    doğrula(para.kdv(100.0) == 20.0, \"kdv\")\nson\n")
        .unwrap();
    let r = entobi::surucu::run_tests(&d.join("ana.ent"), false).unwrap();
    assert_eq!((r.passed, r.failed), (1, 0));
    // Kütüphanenin kendi testi kendi dosyasında koşar.
    let r = entobi::surucu::run_tests(&d.join("para.ent"), false).unwrap();
    assert_eq!((r.passed, r.failed), (0, 1));
    let _ = std::fs::remove_dir_all(&d);
}

/// `entobi düzelt` eski yazımı (tanıların makine düzeltmeleri) yeni yazıma çevirir: tırnaklı standart
/// modül, `.ent` uzantısı, modül adı olmadan kullanılan ad. Düzeltmeler birkaç turda uygulanır.
#[test]
fn duzelt_eski_yazimi_cevirir() {
    let d = tmp_dir("duzelt");
    std::fs::create_dir_all(d.join("moduller")).unwrap();
    std::fs::write(d.join("moduller/araç.ent"), "açık fonksiyon iki(x: tam) -> tam\n    döndür x * 2\nson\n").unwrap();
    std::fs::write(d.join("ana.ent"), "kullan \"json\"\nkullan \"moduller/araç.ent\"\nyaz(iki(4), json.metni(json.Değer.Sayı(2.0)))\n")
        .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(d.join("ana.ent")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let got = std::fs::read_to_string(d.join("ana.ent")).unwrap();
    assert_eq!(got, "kullan standart/json\nkullan \"moduller/araç\"\nyaz(araç.iki(4), json.metni(json.Değer.Sayı(2.0)))\n");
    let run = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(d.join("ana.ent")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "8 2\n");
    let _ = std::fs::remove_dir_all(&d);
}

/// B3: başka modülün genel gövdesindeki ve varsayılanındaki `tam / tam` (U012) o modülün dosyasında onarılır;
/// kullanan dosya değişmez. Eskiden düzeltme kullanan dosyaya öbür dosyanın konumlarıyla yazılıp onu bozuyordu.
#[test]
fn duzelt_modul_bolmesini_kendi_dosyasinda_onarir() {
    let d = tmp_dir("duzelt_bolme");
    let hesap = "// hesap modülü\naçık fonksiyon ort<T>(x: T, a: tam, b: tam) -> ondalık\n    döndür a / b\nson\naçık fonksiyon pay(x: ondalık = 7 / 2) -> ondalık\n    döndür x\nson\n";
    std::fs::write(d.join("hesap.ent"), hesap).unwrap();
    let ana = "kullan \"hesap\"\ndeğişken birinci = 1\ndeğişken ikinci = 2\ndeğişken üçüncü = 3\nyaz(hesap.ort(1, 7, 2), hesap.ort(\"a\", 7, 2), hesap.pay())\n";
    std::fs::write(d.join("ana.ent"), ana).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(d.join("ana.ent")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read_to_string(d.join("ana.ent")).unwrap(), ana);
    let fixed = hesap.replace("a / b", "a.ondalık() / b").replace("7 / 2", "7.ondalık() / 2");
    assert_eq!(std::fs::read_to_string(d.join("hesap.ent")).unwrap(), fixed);
    // Python: 7 / 2 = 3.5
    let run = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(d.join("ana.ent")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "3.5 3.5 3.5\n");
    let _ = std::fs::remove_dir_all(&d);
}

/// Başka modülün genel gövdesindeki her tanı (yalnız U012 değil) o modülün dosyasına bağlanır. Eskiden A001
/// kullanan dosyaya, öbür dosyanın bayt konumlarıyla çiziliyordu; `düzelt` 'json.metni'yi ana.ent'teki sayının
/// içine yazıp onu bozuyordu (5555555json.metni5555, S005).
#[test]
fn duzelt_modul_genel_govde_tanisini_kendi_dosyasinda_onarir() {
    let d = tmp_dir("duzelt_genel_govde");
    let m = "kullan standart/json\naçık fonksiyon oku<T>(x: T) -> metin\n    döndür metni(json.Değer.Yok)\nson\n";
    std::fs::write(d.join("m.ent"), m).unwrap();
    let ana = "kullan \"m\"\ndeğişken a = 1\ndeğişken b = 2\ndeğişken büyük = 5555555555555555\nyaz(büyük, a + b, m.oku(1))\n";
    std::fs::write(d.join("ana.ent"), ana).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(d.join("ana.ent")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read_to_string(d.join("ana.ent")).unwrap(), ana);
    assert_eq!(std::fs::read_to_string(d.join("m.ent")).unwrap(), m.replace("metni(", "json.metni("));
    // Python: json.dumps(None) == "null"
    let run = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(d.join("ana.ent")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "5555555555555555 3 null\n");
    let _ = std::fs::remove_dir_all(&d);
}

/// S031: `düzelt` başka dilin deyim sözcüklerini çevirir; ikinci koşu eksik kalan 'iken'i ekler ve program çalışır.
#[test]
fn duzelt_yabanci_sozcukleri_cevirir() {
    let d = std::env::temp_dir().join(format!("entobi-yabanci-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("ana.ent");
    std::fs::write(
        &p,
        "let x = 5\nint y = 2\nx++\nif x > 3 and y > 1\n    print(x)\nelse if y > 5\n    print(y)\nelse\n    print(1)\nend\nwhile x < 9\n    x++\nend\nprint(x)\n",
    )
    .unwrap();
    for _ in 0..2 {
        Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(&p).output().unwrap();
    }
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(&p).output().unwrap();
    let text = std::fs::read_to_string(&p).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "6\n9\n", "{text}\n{}", String::from_utf8_lossy(&out.stderr));
    std::fs::remove_dir_all(&d).unwrap();
}

/// R4 (S028): `düzelt` metindeki düz süslü parantezleri kaçışlar; program Python'un aynı metinleriyle aynı çıktıyı verir.
/// Eskiden `"{" + x + "}"` sessizce " + x + " yazıyordu, öbürleri dosyanın uzağında hata veriyordu.
#[test]
fn duzelt_metindeki_suslu_parantezi_kacislar() {
    let d = tmp_dir("duzelt_suslu");
    let src = "değişken x = \"a\"\nyaz(\"{\" + x + \"}\", \"{}\", \"{{b}}\")\nyaz(\"{\\\"ad\\\": 1}\")\neğer x != \"{\" ise\n    yaz(\"{\")\nson\n";
    std::fs::write(d.join("ana.ent"), src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(d.join("ana.ent")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let got = std::fs::read_to_string(d.join("ana.ent")).unwrap();
    assert_eq!(got, src.replace("{{", "\\{\\{").replace("\"{", "\"\\{"));
    // Python: print("{" + x + "}", "{}", "{{b}}"); print("{\"ad\": 1}"); print("{")
    let run = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(d.join("ana.ent")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "{a} {} {{b}}\n{\"ad\": 1}\n{\n");
    let _ = std::fs::remove_dir_all(&d);
}

/// Öneri 006: `düzelt` eksik `kopyasız`ı ve `taşı`yı ekler, yersiz `taşı`yı siler; program tek koşuda düzelir.
#[test]
fn sahiplik_duzeltmeleri() {
    let d = std::env::temp_dir().join(format!("entobi-sahip-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let ust = "kopyasız yapı K\n    no: tam\n    fonksiyon bitir(taşı öz)\n        yaz(öz.no)\n    son\nson\n";
    let alt = |yapı: &str, k: [&str; 4]| {
        format!(
            "{ust}{yapı}yapı Kutu\n    k: K\n    n: tam\nson\nfonksiyon f()\n    değişken a = {}K(1)\n    değişken b = {}a\n    \
             değişken c = Kutu({}b, {}2)\n    yaz(c.k.no)\nson\nf()\n",
            k[0], k[1], k[2], k[3]
        )
    };
    let p = d.join("a.ent");
    let entobi = |a: &[&str]| Command::new(env!("CARGO_BIN_EXE_entobi")).args(a).arg(&p).output().unwrap();
    // Çağrının önündeki `taşı` yazım hatasıdır: ötekiler o düzelince görünür.
    std::fs::write(&p, alt("", ["taşı ", "", "", ""])).unwrap();
    entobi(&["düzelt"]);
    entobi(&["düzelt"]);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), alt("kopyasız ", ["", "taşı ", "taşı ", ""]));
    assert_eq!(String::from_utf8_lossy(&entobi(&[]).stdout), "1\n");
    std::fs::write(&p, format!("{ust}değişken a = K(5)\ntaşı a.bitir()\n")).unwrap();
    entobi(&["düzelt"]);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), format!("{ust}değişken a = K(5)\na.bitir()\n"));
    std::fs::remove_dir_all(&d).unwrap();
}

/// B3: zincirleme bölmede düzeltme ilk bölmeyi çevirir, kesir kurtulur; işlenenin içinde başka tam bölme olan
/// satıra düzeltme yazılmaz. Eskiden `t / n / c.ondalık()` ve `t.ondalık() / (n / c)` yazıp 1.0 ve 7.0 veriyordu.
#[test]
fn duzelt_zincirleme_bolmeyi_onarir() {
    let d = tmp_dir("duzelt_zincir");
    let src = "değişken t = 7\ndeğişken n = 3\ndeğişken c = 2\ndeğişken o1: ondalık = t / n / c\ndeğişken o2: ondalık = t / (n / c)\ndeğişken o3: ondalık = (t + 1) / n / c\nyaz(o1, o2, o3)\n";
    std::fs::write(d.join("ana.ent"), src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(d.join("ana.ent")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let got = std::fs::read_to_string(d.join("ana.ent")).unwrap();
    assert_eq!(got, src.replace("= t / n / c", "= t.ondalık() / n / c").replace("(t + 1) / n / c", "(t + 1) / n.ondalık() / c"));
    // Python: 7 / 3 / 2, 7 // (3 // 2) (düzeltme yok), (7 + 1) / 3 / 2
    let run = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(d.join("ana.ent")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "1.1666666666666667 7.0 1.3333333333333333\n");
    let _ = std::fs::remove_dir_all(&d);
}

/// D3: yalnız `Tamam` (ya da yalnız `Hatalı`) kolu varken `dene`/`yakala` silinmez: silmek T040 veren kod
/// üretirdi; tek Tamam kolunda kullanıcı büyük olasılıkla hatayı iletmek istiyordu. Öneri eksik kolu söyler.
/// `yoksa` kolu varsa silinir (eşle kapsayıcı kalır). Eskiden üçünde de silip ilk ikisini T040'a götürüyordu.
#[test]
fn duzelt_tek_sonuc_kolunda_deneyi_silmez() {
    let d = tmp_dir("duzelt_tek_kol");
    let src = "kullan standart/json\neşle dene json.çözümle(\"1\")\n    Tamam(d) => yaz(d)\nson\neşle json.çözümle(\"2\") yakala _ => json.Değer.Yok\n    Tamam(d) => yaz(d)\nson\neşle dene json.çözümle(\"[\")\n    Tamam(d) => yaz(d)\n    yoksa => yaz(\"hata\")\nson\n";
    std::fs::write(d.join("ana.ent"), src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(d.join("ana.ent")).output().unwrap();
    let got = std::fs::read_to_string(d.join("ana.ent")).unwrap();
    assert_eq!(got, src.replace("eşle dene json.çözümle(\"[\")", "eşle json.çözümle(\"[\")"));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("'dene' kelimesini silin ve 'Hatalı(h) => …' kolunu da yazın"), "{err}");
    assert!(err.contains("'yakala …' kısmını silin ve 'Hatalı(h) => …' kolunu da yazın"), "{err}");
    assert!(!err.contains("T040"), "{err}");
    let _ = std::fs::remove_dir_all(&d);
}

/// D3: `eşle dene f()` / `eşle f() yakala …` sonrası `Tamam`/`Hatalı` kolu: düzeltme açanı siler, Sonuç eşlenir.
/// Eskiden A007 olmayan `json.Değer.Tamam`'ı yazıyordu. Satırın ortasından sonuna silme satır sonunu götürmez.
#[test]
fn duzelt_acilmis_sonuc_eslemesini_onarir() {
    let d = tmp_dir("duzelt_sonuc");
    let src = "kullan standart/json\n\nfonksiyon oku(m: metin) -> json.Değer fırlatır json.ÇözümlemeHatası\n    eşle dene json.çözümle(m)\n        Tamam(d) => döndür d\n        Hatalı(h) => döndür json.Değer.Yok\n    son\n    döndür json.Değer.Yok\nson\neşle json.çözümle(\"[1\") yakala _ => json.Değer.Yok\n    Tamam(d) => yaz(d)\n    Hatalı(h) => yaz(\"hata\")\nson\nyaz(dene oku(\"2\"))\n";
    std::fs::write(d.join("ana.ent"), src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(d.join("ana.ent")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let got = std::fs::read_to_string(d.join("ana.ent")).unwrap();
    assert_eq!(got, src.replace("eşle dene json", "eşle json").replace(" yakala _ => json.Değer.Yok", ""));
    let run = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(d.join("ana.ent")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "hata\nSayı(2.0)\n");
    let _ = std::fs::remove_dir_all(&d);
}

/// B2: `yaz(a // 5)` gibi kapanışı yutan yorumda sözdizimi hatası dosya sonunu gösterir; U013 nedeni söyler ve hatayla
/// birlikte görünür. Sözcük uyarısı derlemeyi durdurmaz: aynı satır atamada yalnız uyarıdır, program çalışır.
#[test]
fn taban_bolmesi_soz_dizimi_hatasinda_uyarir() {
    let d = tmp_dir("taban_bolme");
    std::fs::write(d.join("ana.ent"), "değişken a = 17\nyaz(a // 5)\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("denetle").arg(d.join("ana.ent")).output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{err}");
    assert!(err.contains("hata[S010]: çağrıyı kapatmak için ')' bekleniyordu"), "{err}");
    assert!(err.contains("uyarı[U013]: '//' yorum başlatır; Python'un '//' taban bölmesi Entobi'de '/' ile yazılır"), "{err}");
    assert!(err.contains("öneri: yaz(a / 5) — yorum amaçlandıysa ayrı satıra yazın"), "{err}");
    // Aynı parantezde ikinci '//' (Python'da yine bölme): uyarı ve öneri ikisini de kapsar.
    std::fs::write(d.join("ana.ent"), "değişken a = 17\ndeğişken b = 5\nyaz(a // 2, b // 2)\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("denetle").arg(d.join("ana.ent")).output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("hata[S010]: çağrıyı kapatmak için ')' bekleniyordu"), "{err}");
    assert!(err.contains("uyarı[U013]") && err.contains("öneri: yaz(a / 2, b / 2) — yorum amaçlandıysa"), "{err}");
    std::fs::write(d.join("ana.ent"), "değişken a = 17\ndeğişken q = a // 5\nyaz(q)\n").unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(d.join("ana.ent")).output().unwrap();
    assert!(run.status.success());
    assert!(String::from_utf8_lossy(&run.stderr).contains("uyarı[U013]"));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "17\n");
    let _ = std::fs::remove_dir_all(&d);
}

/// T4: S010 alt türlerinin makine düzeltmeleri (eksik 'iken'/'ise', ':' yerine 'ise', 'döngü doğru', sondaki 'değil',
/// 'her … içinde' sırası, değersiz tanım) birlikte uygulanınca program derlenir ve Python'la aynı çıktıyı verir.
#[test]
fn duzelt_s010_alt_turlerini_onarir() {
    let d = tmp_dir("duzelt_s010");
    let src = "değişken a: metin\ndeğişken s: dizi<tam>\ndeğişken k = 0\ndöngü k < 3\n    k = k + 1\nson\n\
               döngü doğru\n    k = k + 1\n    eğer k < 6 değil ise\n        dur\n    son\nson\n\
               her i, v içinde [10, 20]\n    s.ekle(i + v)\nson\neğer k > 1:\n    a = \"b\"\nson\nyaz(a, k, s)\n";
    std::fs::write(d.join("ana.ent"), src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(d.join("ana.ent")).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let got = std::fs::read_to_string(d.join("ana.ent")).unwrap();
    for line in [
        "değişken a: metin = \"\"",
        "dizi<tam> = []",
        "döngü k < 3 iken",
        "\ndöngü\n",
        "eğer değil k < 6 ise",
        "her i, v [10, 20] içinde",
        "eğer k > 1 ise",
    ] {
        assert!(got.contains(line), "{line:?} yok:\n{got}");
    }
    // Python: a = ""; s = []; k = 0; while k < 3: k += 1; while True: k += 1; if not k < 6: break
    // for i, v in enumerate([10, 20]): s.append(i + v); if k > 1: a = "b"; print(a, k, s)
    let run = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(d.join("ana.ent")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "b 6 [10, 21]\n");
    let _ = std::fs::remove_dir_all(&d);
}

/// Öneri 013 (T123): `bul`un -1 ile sınanan sonucu `yok` sınamasına çevrilir; iki yazılış yönü, parantez ve değişken.
#[test]
fn duzelt_bul_sinamasini_cevirir() {
    let d = tmp_dir("duzelt_bul");
    // (eski, yeni): `yok` bulunamadı, `!= yok` bulundu demektir.
    let cases = [
        ("i < 0", "i == yok"),
        ("i <= -1", "i == yok"),
        ("i == -1", "i == yok"),
        ("i >= 0", "i != yok"),
        ("i > -1", "i != yok"),
        ("i != -1", "i != yok"),
        ("0 > i", "i == yok"),
        ("-1 >= i", "i == yok"),
        ("-1 == i", "i == yok"),
        ("0 <= i", "i != yok"),
        ("-1 < i", "i != yok"),
        ("(-1) != (i)", "(i) != yok"),
        ("(s.bul(\"b\")) == (-1)", "(s.bul(\"b\")) == yok"),
        ("[1, 2].bul(2) >= 0", "[1, 2].bul(2) != yok"),
    ];
    let program = |new: bool| -> String {
        // Her sınama ayrı fonksiyonda: tanı, değişkenin kalan kullanımlarını susturur.
        let f = |(k, c): (usize, &(&str, &str))| {
            let test = if new { c.1 } else { c.0 };
            format!(
                "fonksiyon f{k}(s: metin) -> mantık\n    değişken i = s.bul(\"b\")\n    döndür {test}\nson\nyaz(f{k}(\"ab\"), f{k}(\"xy\"))\n"
            )
        };
        cases.iter().enumerate().map(f).collect()
    };
    let p = d.join("ana.ent");
    std::fs::write(&p, program(false)).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(&p).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), program(true));
    let run = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(&p).output().unwrap();
    // Dizi örneği metne bakmaz: iki çağrıda da bulur.
    let want: String = cases
        .iter()
        .map(|(_, new)| match (new.contains("[1, 2]"), new.contains("!=")) {
            (true, _) => "doğru doğru\n",
            (_, true) => "doğru yanlış\n",
            _ => "yanlış doğru\n",
        })
        .collect();
    assert_eq!(String::from_utf8_lossy(&run.stdout), want, "{}", String::from_utf8_lossy(&run.stderr));
    let _ = std::fs::remove_dir_all(&d);
}

/// Öneri 014 (T125): `düzelt` eksik kısıtların hepsini bir kerede yazar; çağrılan şablonun istediği de yayılır,
/// başka kısıtın zaten verdiği yazılmaz.
#[test]
fn duzelt_eksik_kisiti_yazar() {
    let d = tmp_dir("duzelt_kisit");
    let program = |a: &str, b: &str, c: &str, s: &str| {
        format!(
            "arayüz Konuşan\n    fonksiyon ses(öz) -> metin\nson\n\
             fonksiyon ilk<T{a}>(x: T, y: T) -> mantık\n    döndür x == y ve x < y\nson\n\
             fonksiyon iki<T{b}, U>(x: T, u: U) -> metin\n    değişken h: harita<T, tam> = [x: 1]\n    döndür \"{{ilk(x, x)}} {{h}} {{u}}\"\nson\n\
             fonksiyon üç<T{c}>(x: T) -> metin\n    döndür \"{{x == x}}\" + x.ses()\nson\n\
             yapı Kutu<T{s}>\n    d: dizi<T> = []\n    fonksiyon var(öz, x: T) -> mantık\n        döndür öz.d.içerir(x)\n    son\nson\n\
             yaz(ilk(1, 2), iki(\"a\", yanlış))\n"
        )
    };
    let p = d.join("ana.ent");
    std::fs::write(&p, program("", "", ": Eşitlenebilir", "")).unwrap();
    // Düzenleyici tek turun düzeltmesini kullanır: parametre başına bir düzeltme, eksiklerin hepsiyle.
    let json = Command::new(env!("CARGO_BIN_EXE_entobi")).args(["denetle", "--json"]).arg(&p).output().unwrap();
    let json = String::from_utf8_lossy(&json.stdout).into_owned() + &String::from_utf8_lossy(&json.stderr);
    for (text, n) in
        [(": Sıralanabilir\"", 1), (": Anahtar ve Sıralanabilir\"", 1), (" ve Konuşan\"", 1), (": Eşitlenebilir\"", 1), (": Anahtar\"", 0)]
    {
        assert_eq!(json.matches(text).count(), n, "{text}\n{json}");
    }
    let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(&p).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let got = std::fs::read_to_string(&p).unwrap();
    assert_eq!(got, program(": Sıralanabilir", ": Anahtar ve Sıralanabilir", ": Eşitlenebilir ve Konuşan", ": Eşitlenebilir"));
    let run = Command::new(env!("CARGO_BIN_EXE_entobi")).arg(&p).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout), "yanlış yanlış [\"a\": 1] yanlış\n");
    let _ = std::fs::remove_dir_all(&d);
}

/// Modülün yolu, ana dosyanın yazıldığı yola göre gösterilir; tam yol ne iletiye ne derlenen programa girer: programı alan, yazanın kullanıcı
/// adını ve klasörlerini görmesin, aynı kaynak her klasörde aynı dosyayı versin.
#[test]
fn modul_yolu_yazildigi_gibi() {
    let d = tmp_dir("modul_yolu");
    let ana = "kullan \"ortak/bol\"\nyaz(bol.bol(1, 0))\n";
    for k in ["bir", "iki"] {
        std::fs::create_dir_all(d.join(k).join("ortak")).unwrap();
        std::fs::create_dir_all(d.join(k).join("uygulama")).unwrap();
        std::fs::write(d.join(k).join("ortak/bol.ent"), "açık fonksiyon bol(a: tam, b: tam) -> tam\n    döndür a / b\nson\n").unwrap();
        std::fs::write(d.join(k).join("entobi.paket"), "").unwrap();
        std::fs::write(d.join(k).join("uygulama/ana.ent"), ana).unwrap();
        std::fs::write(d.join(k).join("kok.ent"), ana).unwrap();
    }
    let run = |dir: &str, args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_entobi")).args(args).current_dir(d.join(dir)).output().unwrap();
        String::from_utf8(o.stderr).unwrap()
    };
    let full = d.join("bir/uygulama/ana.ent");
    for (dir, path, module) in [
        ("bir", "kok.ent", "ortak/bol.ent:2"),
        ("bir", "./kok.ent", "ortak/bol.ent:2"),
        ("bir", "uygulama/ana.ent", "ortak/bol.ent:2"),
        ("bir/uygulama", "ana.ent", "../ortak/bol.ent:2"),
        ("bir/ortak", "../uygulama/ana.ent", "../ortak/bol.ent:2"),
        ("iki", "../bir/uygulama/ana.ent", "../bir/ortak/bol.ent:2"),
        ("iki", full.to_str().unwrap(), d.join("bir/ortak/bol.ent:2").to_str().unwrap()),
    ] {
        let e = run(dir, &[path]);
        assert!(e.contains(&format!(" {module}\n")) || e.contains(&format!("({module})")), "{dir} {path}: {e}");
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        let build = |dir: &str| {
            run(dir, &["derle", "uygulama/ana.ent", "-o", "p"]);
            std::fs::read(d.join(dir).join("p")).unwrap()
        };
        let (a, b) = (build("bir"), build("iki"));
        assert!(a == b, "aynı kaynak, başka klasörde başka program");
        let whole = d.to_str().unwrap().as_bytes();
        assert!(!a.windows(whole.len()).any(|w| w == whole), "programda yazanın klasörü var");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// T064: `oku("soru")` iki satıra ayrılır, program çalışır; sırası değişecek olana (döngü koşulu, `??` ardı, çok satırlı çağrı) dokunulmaz.
#[test]
fn duzelt_soruyu_ayirir() {
    let d = std::env::temp_dir().join(format!("entobi-soru-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("a.ent");
    let run = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_entobi"));
        let mut c = c
            .args(args)
            .arg(&f)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        std::io::Write::write_all(&mut c.stdin.take().unwrap(), "Ayşe\n7\n".as_bytes()).unwrap();
        let o = c.wait_with_output().unwrap();
        (o.status.success(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap())
    };
    std::fs::write(&f, "oku(\"isminiz nedir?\")\neğer doğru ise\n    değişken y = oku(\"Yaşın: \") ?? \"\"\n    yaz(y)\nson\n").unwrap();
    assert!(run(&[]).2.contains("yazBitişik(\"isminiz nedir? \")\n           sabit cevap = oku()"), "{}", run(&[]).2);
    assert!(run(&["düzelt"]).0);
    let fixed = std::fs::read_to_string(&f).unwrap();
    assert_eq!(
        fixed,
        "yazBitişik(\"isminiz nedir? \")\nsabit cevap = oku()\neğer doğru ise\n    yazBitişik(\"Yaşın: \")\n    değişken y = oku() ?? \"\"\n    yaz(y)\nson\n"
    );
    assert_eq!(run(&[]).1, "isminiz nedir? Yaşın: 7\n");
    // Programda geçen ad seçilmez.
    std::fs::write(&f, "sabit cevap = 1\nyaz(cevap)\noku(\"a \")\n").unwrap();
    run(&["düzelt"]);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "sabit cevap = 1\nyaz(cevap)\nyazBitişik(\"a \")\nsabit cevap2 = oku()\n");
    let kept = "döngü oku(\"a\") != \"ç\" iken\nson\nyaz(1,\n    oku(\"b\"))\nyaz(oku() ?? oku(\"c\"))\n";
    std::fs::write(&f, kept).unwrap();
    run(&["düzelt"]);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), kept);
    std::fs::remove_dir_all(&d).unwrap();
}

/// Seçimli tip dönüşümleri `entobi düzelt`le kendiliğinden uygulanmaz: dar sayıya çevirme
/// çalışırken panik verebilir, metinden sayıya eklenen `dene` ise `fırlatır` yazmayan
/// fonksiyonda T082 hatası verir. Bunlar yalnızca düzenleyicide kullanıcı seçer.
#[test]
fn duzelt_seçimli_tip_dönüşümlerini_uygulamaz() {
    let d = tmp_dir("duzelt_secimli");
    let dar = "değişken t: tam = 300\ndeğişken b: bayt = t\n";
    let metin = "fonksiyon f(s: metin) -> tam\ndöndür s\nson\n";
    std::fs::write(d.join("dar.ent"), dar).unwrap();
    std::fs::write(d.join("metin.ent"), metin).unwrap();
    for ad in ["dar.ent", "metin.ent"] {
        let out = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("düzelt").arg(d.join(ad)).output().unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("uygulanacak düzeltme yok"));
    }
    assert_eq!(std::fs::read_to_string(d.join("dar.ent")).unwrap(), dar);
    assert_eq!(std::fs::read_to_string(d.join("metin.ent")).unwrap(), metin);
    let _ = std::fs::remove_dir_all(&d);
}
