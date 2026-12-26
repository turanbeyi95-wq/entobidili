//! VS Code eklentisinin kalıpları (`editor/vscode/snippets/entobi.json`): her kalıp, yer tutucuları dolunca hatasız derlenir.
//! Dilin yazımı değişince eklenti sessizce eskimesin diye. Yeni kalıp `ORTAM`a yazılır.

use std::process::{Command, Stdio};

/// Kalıbın adı, önüne konacak satırlar, boş duraklara (`$0`, `${2}`) sırayla yazılacak kod.
const ORTAM: &[(&str, &str, &[&str])] = &[
    ("eğer", "değişken koşul = doğru\n", &["yaz(1)"]),
    ("eğer-yoksa", "değişken koşul = doğru\n", &["yaz(1)", "yaz(2)"]),
    ("eğer-yoksa-eğer", "değişken koşul = doğru\ndeğişken başka_koşul = doğru\n", &["yaz(1)", "yaz(2)", "yaz(3)"]),
    ("her", "değişken liste = [1, 2]\n", &["yaz(öğe)"]),
    ("her-aralık", "", &["yaz(i)"]),
    ("her-sıra", "değişken liste = [1, 2]\n", &["yaz(sıra, öğe)"]),
    ("döngü-iken", "değişken koşul = doğru\n", &["koşul = yanlış"]),
    ("döngü", "değişken koşul = doğru\n", &["yaz(1)"]),
    ("fonksiyon", "", &["döndür parametre"]),
    ("fonksiyon-isimsiz", "sabit f = ", &[]),
    ("yapı", "", &["yaz(öz.alan)"]),
    ("çeşit", "", &[]),
    ("eşle", "değişken değer = 1\n", &["yaz(1)", "yaz(2)"]),
    ("yakala", "fonksiyon işlem() -> tam fırlatır Hata\n    fırlat Hata(\"x\")\nson\nsabit yedek = 0\n", &[]),
    ("dene", "fonksiyon işlem() -> tam fırlatır Hata\n    fırlat Hata(\"x\")\nson\n", &[]),
    ("arayüz", "", &[]),
    ("uygula", "arayüz Arayüz\n    fonksiyon yöntem(öz) -> metin\nson\n", &["döndür \"\""]),
    ("değişken", "sabit değer = 1\n", &[]),
    ("yaz", "", &[]),
];

/// `"…"` dizgelerini kaçışlarını açarak verir.
fn dizgeler(s: &str) -> Vec<String> {
    let (mut hepsi, mut simdi, mut c) = (Vec::new(), None::<String>, s.chars());
    while let Some(k) = c.next() {
        match (&mut simdi, k) {
            (None, '"') => simdi = Some(String::new()),
            (None, _) => {}
            (Some(_), '"') => hepsi.push(simdi.take().unwrap()),
            (Some(m), '\\') => m.push(match c.next().unwrap() {
                't' => '\t',
                x => x,
            }),
            (Some(m), _) => m.push(k),
        }
    }
    hepsi
}

/// Durakları doldurur: `${2:tam}` → `tam`, `$0` ve `${2}` → sıradaki `bos`.
fn doldur(s: &str, bos: &mut dyn Iterator<Item = &&str>) -> String {
    let (mut c, mut out) = (s.char_indices(), String::new());
    while let Some((i, k)) = c.next() {
        if k != '$' {
            out.push(k);
            continue;
        }
        let kalan = &s[i + 1..];
        let uzunluk = if kalan.starts_with('{') {
            let mut derinlik = 0;
            let son = kalan.find(|h| {
                derinlik += (h == '{') as i32 - (h == '}') as i32;
                derinlik == 0
            });
            son.unwrap() + 1
        } else {
            1
        };
        match kalan[..uzunluk].split_once(':') {
            Some((_, ic)) => out.push_str(&doldur(&ic[..ic.len() - 1], bos)),
            None => out.push_str(bos.next().copied().unwrap_or("")),
        }
        c = s.char_indices();
        while c.as_str().len() > kalan.len() - uzunluk {
            c.next();
        }
    }
    out
}

#[test]
fn kaliplar_derlenir() {
    let kok = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let metin = std::fs::read_to_string(kok.join("editor/vscode/snippets/entobi.json")).unwrap();
    let kaliplar: Vec<(String, String)> = metin
        .split("\"prefix\": ")
        .skip(1)
        .map(|p| {
            (
                dizgeler(p.lines().next().unwrap()).remove(0),
                dizgeler(p.split_once("\"body\": ").unwrap().1.lines().next().unwrap()).join("\n"),
            )
        })
        .collect();
    assert_eq!(kaliplar.iter().map(|k| k.0.as_str()).collect::<Vec<_>>(), ORTAM.iter().map(|o| o.0).collect::<Vec<_>>());
    let mut bozuk = String::new();
    for ((ad, govde), (_, once, bos)) in kaliplar.iter().zip(ORTAM) {
        let mut bos = bos.iter();
        let kod = format!("{once}{}\n", doldur(govde, &mut bos));
        assert!(bos.next().is_none(), "{ad}: fazla doldurma\n{kod}");
        let yol = std::env::temp_dir().join(format!("entobi-kalip-{}.ent", std::process::id()));
        std::fs::write(&yol, &kod).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_entobi")).arg("denetle").arg(&yol).stdin(Stdio::null()).output().unwrap();
        let _ = std::fs::remove_file(&yol);
        if !o.status.success() {
            bozuk += &format!("== {ad}\n{kod}{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        }
    }
    assert!(bozuk.is_empty(), "{bozuk}");
}
