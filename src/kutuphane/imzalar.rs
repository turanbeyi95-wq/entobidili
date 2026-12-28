//! Yerleşik fonksiyon ve yöntemlerin imzaları (tip denetçisi için).
//! Uygulamalar `kutuphane::uygulama` içindedir; sıra `Native` ile aynıdır.

use crate::tip::Ty;

macro_rules! natives {
    ($($v:ident = $name:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u16)]
        pub enum Native { $($v),* }
        impl Native {
            pub const ALL: &'static [Native] = &[$(Native::$v),*];
            /// Çağrı yığını ve hata mesajlarında görünen ad.
            pub fn name(self) -> &'static str {
                match self { $(Native::$v => $name),* }
            }
        }
    };
}

natives! {
    // genel fonksiyonlar
    Yaz = "yaz",
    YazBitisik = "yazBitişik",
    Oku = "oku",
    Rastgele = "rastgele",
    RastgeleOndalik = "rastgeleOndalık",
    Simdi = "şimdi",
    Sayac = "geçenSüre",
    Karekok = "karekök",
    Us = "üs",
    Sin = "sin",
    Cos = "cos",
    Tan = "tan",
    Log = "log",
    Dogrula = "doğrula",
    Cik = "çık",
    Panik = "panik",
    // En dış düzeyde `dene` ile iletilen hata (yalnız denetçi üretir; adı kullanıcıya açık değil).
    AnaHata = "<ana hata>",
    // Hata dönüş izi (denetçi üretir): fırlat → IzBasla(h, taze), dene → IzEkle(eski, yeni).
    IzBasla = "<iz başla>",
    IzEkle = "<iz ekle>",
    // Genel Hata'nın asıl tipi (denetçi üretir): HataTipMi(asıl, tip kodu, durum ya da -1); h.iz().
    HataTipMi = "<hata tipi mi>",
    // Küresel yerin çalışma anı dışlayıcılığı (üretici koyar; öneri 005, 4.4). İşlenen `Arg`'dadır. Ayrı komut
    // değil yerleşik: ana döngüye komut eklemek, onu kullanmayan ölçümü (`dongu`) %6–18 yavaşlattı.
    OduncAc = "<ödünç aç>",
    OduncKapat = "<ödünç kapat>",
    OduncDenetle = "<ödünç denetle>",
    // Öneri 007 denemesi (denetçi üretir): GorevBaslat(sarmalayıcı) → görev sırası, GorevSonuc(sıra), GorevKapat(sıra).
    GorevBaslat = "<görev başlat>",
    GorevSonuc = "<görev sonucu>",
    GorevKapat = "<görev kapat>",
    // Öneri 008 (denetçi yalnız `entobi sına`da üretir): SozDenetimi(doğru) → denetime başlanabilir mi; SozDenetimi(yanlış): bitti.
    SozDenetimi = "<söz denetimi>",
    HataIzi = "iz",
    DosyaOku = "dosyaOku",
    DosyaYaz = "dosyaYaz",
    DosyaBaytOku = "dosyaBaytOku",
    DosyaBaytYaz = "dosyaBaytYaz",
    DosyaEkle = "dosyaEkle",
    DosyaYazGuvenli = "dosyaYazGüvenli",
    DosyaVarMi = "dosyaVarMı",
    Argumanlar = "argümanlar",
    Uyu = "uyu",
    HarfKodundan = "harfKodundan",
    EnBuyukTam = "enBüyük",
    EnKucukTam = "enKüçük",
    EnBuyukOnd = "enBüyük",
    EnKucukOnd = "enKüçük",
    // ağ (standart/web.ent bunların üstüne kurulur)
    AgDinle = "ağDinle",
    AgPort = "ağPort",
    AgBekle = "ağBekle",
    AgYanitla = "ağYanıtla",
    AgMetin = "ağMetin",
    AgGovde = "ağGövde",
    AgBoy = "ağBoy",
    UrlKodla = "urlKodla",
    UrlCoz = "urlÇöz",
    // her tip
    ToStr = "metin",
    // tam
    TamOndalik = "ondalık",
    TamMutlak = "mutlak",
    TamUs = "üs",
    // ondalık
    OndTam = "tam",
    OndYuvarla = "yuvarla",
    OndTaban = "taban",
    OndTavan = "tavan",
    OndMutlak = "mutlak",
    OndBicimle = "biçimle",
    OndYerel = "yerelBiçim",
    OndBitleri = "bitleri",
    OndBitlerden = "bitlerdenOndalık",
    TamYerel = "yerelBiçim",
    // metin
    MetinUzunluk = "uzunluk",
    MetinBuyuk = "büyükHarf",
    MetinKucuk = "küçükHarf",
    MetinKirp = "kırp",
    MetinIcerir = "içerir",
    MetinIleBaslar = "ileBaşlar",
    MetinIleBiter = "ileBiter",
    MetinBul = "bul",
    MetinBol = "böl",
    MetinDegistir = "değiştir",
    MetinHarfler = "harfler",
    MetinBaytlar = "baytlar",
    DiziMetne = "metneÇevir",
    MetinTam = "tam",
    MetinOndalik = "ondalık",
    MetinTekrarla = "tekrarla",
    MetinParca = "parça",
    MetinTers = "ters",
    MetinBosMu = "boşMu",
    MetinSatirlar = "satırlar",
    MetinKarsilastir = "karşılaştır",
    MetinHarfKodu = "harfKodu",
    // dizi
    DiziUzunluk = "uzunluk",
    DiziEkle = "ekle",
    DiziCikar = "çıkar",
    DiziSil = "sil",
    DiziAraya = "araya",
    DiziIcerir = "içerir",
    DiziBul = "bul",
    DiziSirala = "sırala",
    DiziSiralaFn = "sırala",
    DiziTers = "ters",
    DiziBirlestir = "birleştir",
    DiziDonustur = "dönüştür",
    DiziSuz = "süz",
    DiziIndirge = "indirge",
    DiziHerBiri = "herBiri",
    DiziVarMi = "varMı",
    DiziHepsiMi = "hepsiMi",
    DiziBosMu = "boşMu",
    DiziIlk = "ilk",
    DiziAl = "al",
    DiziSonuncu = "sonuncu",
    DiziDilim = "dilim",
    DiziTemizle = "temizle",
    DiziKopya = "kopya",
    DiziToplamTam = "toplam",
    DiziToplamOnd = "toplam",
    DiziOrtalama = "ortalama",
    ToplamBolu = "toplamBölü",
    // `standart/matematik`in çekirdeği (öneri 030); alan denetimi modüldedir.
    MatUstel = "matÜstel",
    MatLog2 = "matLog2",
    MatLog10 = "matLog10",
    MatArcsin = "matArcsin",
    MatArccos = "matArccos",
    // (y, x)
    MatAci = "matAçı",
    DiziEkleHepsi = "ekleHepsi",
    DiziBirlesik = "+",
    // harita
    HaritaUzunluk = "uzunluk",
    HaritaIcerir = "içerir",
    HaritaAl = "al",
    HaritaSil = "sil",
    HaritaAnahtarlar = "anahtarlar",
    HaritaDegerler = "değerler",
    HaritaBosMu = "boşMu",
    HaritaTemizle = "temizle",
    // harita ve yapı: açık kopya (öneri 005 D4; dizide DiziKopya)
    Kopya = "kopya",
    // aralık → dizi
    AralikDizi = "aralık",
    // Dilim (denetçi üretir; öneri 009, §6): DilimSira(i, baş, boy) → dizideki sıra; DilimBas(n, a, b), DilimBoy(n, a, b).
    DilimSira = "<dilim sırası>",
    DilimBas = "<dilim başı>",
    DilimBoy = "<dilim boyu>",
    // Ham bellek (öneri 009, §7): HamBellek(adres, n) → sahipsiz dizi; yalnız yerel derlemede.
    HamBellek = "<bellek>",
    // `aygıt<T>` (öneri 009, §7.3; aygit.rs). Kur(adres, boy, hiza), Yer(aygıt, uzaklık), Oge(aygıt, sıra, öğe sayısı, adım) adres verir;
    // Oku(aygıt, büyük uçlu mu), Yaz(aygıt, değer, büyük uçlu mu) tam bir erişimdir.
    AygitKur = "<aygıt>",
    AygitYer = "<aygıt alanı>",
    AygitOge = "<aygıt öğesi>",
    KayitOku = "<kayıt oku>",
    KayitYaz = "<kayıt yaz>",
    DosyaEsle = "dosyaEşle",
    // x86 giriş/çıkış kapıları (öneri 016): yalnız `entobi derle --çekirdek`, `güvensiz` ister.
    KapiOku8 = "kapıOku8",
    KapiOku16 = "kapıOku16",
    KapiOku32 = "kapıOku32",
    KapiYaz8 = "kapıYaz8",
    KapiYaz16 = "kapıYaz16",
    KapiYaz32 = "kapıYaz32",
    // Klasör ve yol (öneri 010): yalnız standart/dosya içinde. Bilgisi(yol, bağlantı izlensin mi) → [tür, boy, saniye, nanosaniye];
    // Oku(yol) → kayıtlar (tür baytı, ad, 0); Sil(yol, klasör mü); AgacSil(yol: ileti için, üst klasör, ad); Taşı(eski, yeni, üzerine yazılsın mı).
    DosyaBilgisi = "dosyaBilgisi",
    KlasorOku = "klasörOku",
    KlasorAc = "klasörAç",
    YolSil = "yolSil",
    AgacSil = "ağaçSil",
    YolTasi = "yolTaşı",
    // Yollar Windows'un mu: "\\" da ayırıcıdır, başta sürücü bulunur.
    WindowsYolu = "windowsYolu",
    // Açık dosya: Ac(yol, kip: 0 okunur, 1 yazılır, 2 yoksa oluşturulur, 3 yeni ve yalnız sahibine açık) → numara; ParcaOku(değiştir tampon, no, konum, yol) → okunan;
    // ParcaYaz(veri, no, konum, yol); Isi(yol, no, ne: 0 boy, 1 boy değiştir, 2 kesinleştir, 3 izinleri numarası `değer` olan dosyadan al, değer) → boy ya da 0. Dilimlerin başı ve boyu sondadır.
    DosyaAc = "dosyaAç",
    DosyaParcaOku = "dosyaParçaOku",
    DosyaParcaYaz = "dosyaParçaYaz",
    DosyaIsi = "dosyaİşi",
    DosyaKapat = "dosyaKapat",
    // İşletim sisteminin rastgele 64 biti (öneri 018): yalnız standart/şifre içinde. `rastgele`nin tersine tahmin edilemez.
    GercekRastgele = "gerçekRastgele",
    UcBaglan = "uçBağlan",
    UcOku = "uçOku",
    UcYaz = "uçYaz",
    UcIsi = "uçİşi",
    // Sistem(ne): 0 `hosts` dosyasının yolu; 1 ad sunucuları (`resolv.conf` yazımıyla), 2 kök sertifikalar (PEM): bunları dosyada tutan sistemde boş.
    // KokIste(zincir, ms): zincirin gereken kökü (PEM) ya da boş.
    UcSistem = "uçSistem",
    UcKokIste = "uçKökİste",
    // Başka program (öneri 047). Ortam(ne): 0 ortam değişkenleri ("AD=değer", her birinin ardında sıfır), 1 çalışılan klasör; yoksa boş.
    // Aç(paket, denenecek yol, argüman ve ortam sayısı, kip: 1 kendi grubu, 2 ekranı kullanır, girdi) → numara ya da eksi hata kodu. Paket: sıfırla
    // biten metinler, sonuncusu klasör (boş: bu programınki); klasör açılamazsa kod 1_000_000 + hata.
    // Oku(değiştir tampon, no, ms: eksi ise sınırsız) → okunan bayt (hata çıktısındansa + 2^32), 0: program bitti ve hepsi okundu, eksi: hata kodu (110 süre doldu).
    // Isi(no, ne: 0 durdur, 1 bitmesini bekle ve bırak) → bitiş kodu; sinyalle durduysa eksi sinyal.
    UcOrtam = "uçOrtam",
    UcProgramAc = "uçProgramAç",
    UcProgramOku = "uçProgramOku",
    UcProgramIsi = "uçProgramİşi",
    // Sahiplik işareti: `taşı x` (öneri 006); `sahiplik.rs` siler, koda ulaşmaz.
    Tasi = "<taşı>",
}

/// Bir yerleşik çağrının imzası. `params` alıcıyı (yöntemlerde) içermez.
pub struct Sig {
    pub native: Native,
    pub params: Vec<Ty>,
    pub ret: Ty,
}

/// Hata verebilen yerleşikler ve hata tipleri (giriş modülünde tanımlı; öneri 001, 4.9).
/// Böyle bir yerleşiğin çağrısı `Sonuç<ret, H>` verir ve `NativeTry` ile üretilir.
pub fn throws(n: Native) -> Option<&'static str> {
    use Native::*;
    match n {
        DosyaOku | DosyaYaz | DosyaEkle | DosyaYazGuvenli | DosyaBaytOku | DosyaBaytYaz | DosyaEsle => Some("DosyaHatası"),
        DosyaBilgisi | KlasorOku | KlasorAc | YolSil | AgacSil | YolTasi => Some("DosyaHatası"),
        DosyaAc | DosyaParcaOku | DosyaParcaYaz | DosyaIsi => Some("DosyaHatası"),
        DiziMetne => Some("MetinHatası"),
        MetinTam | MetinOndalik => Some("SayıHatası"),
        AgDinle => Some("AğHatası"),
        _ => None,
    }
}

/// Yerleşiğin ait olduğu modüller (boş: herkesin): yalnız onların içinde görünür (öneri 002, 4.8). Ağ katmanı `web`'in
/// gizli yerleşikleridir; kullanıcı onları `web` modülü üzerinden kullanır.
pub fn owner(n: Native) -> &'static [&'static str] {
    use Native::*;
    match n {
        AgDinle | AgPort | AgBekle | AgYanitla | AgMetin | AgGovde | AgBoy => &["standart/web"],
        DosyaBilgisi | KlasorOku | KlasorAc | YolSil | AgacSil | YolTasi => &["standart/dosya"],
        WindowsYolu => &["standart/dosya", "standart/program"],
        UcOrtam | UcProgramAc | UcProgramOku | UcProgramIsi => &["standart/program"],
        DosyaAc | DosyaParcaOku | DosyaParcaYaz | DosyaIsi | DosyaKapat => &["standart/dosya"],
        GercekRastgele => &["standart/şifre"],
        ToplamBolu => &["standart/giriş"],
        MatUstel | MatLog2 | MatLog10 | MatArcsin | MatArccos | MatAci => &["standart/matematik"],
        UcBaglan | UcOku | UcYaz | UcIsi | UcSistem | UcKokIste => &["standart/bağlantı"],
        _ => &[],
    }
}

/// Yalnız değer verir: sonucu kullanılmayan çağrısının etkisi yoktur (öneri 031, U016). Geri çağrı alanlardan yalnız yeni dizi verenler.
pub fn only_value(n: Native) -> bool {
    use Native::*;
    matches!(
        n,
        Karekok
            | Us
            | Sin
            | Cos
            | Tan
            | Log
            | HarfKodundan
            | EnBuyukTam
            | EnKucukTam
            | EnBuyukOnd
            | EnKucukOnd
            | UrlKodla
            | UrlCoz
            | ToStr
            | TamOndalik
            | TamMutlak
            | TamUs
            | OndTam
            | OndYuvarla
            | OndTaban
            | OndTavan
            | OndMutlak
            | OndBicimle
            | OndYerel
            | OndBitleri
            | OndBitlerden
            | TamYerel
            | MetinUzunluk
            | MetinBuyuk
            | MetinKucuk
            | MetinKirp
            | MetinIcerir
            | MetinIleBaslar
            | MetinIleBiter
            | MetinBul
            | MetinBol
            | MetinDegistir
            | MetinHarfler
            | MetinBaytlar
            | DiziMetne
            | MetinTekrarla
            | MetinParca
            | MetinTers
            | MetinBosMu
            | MetinSatirlar
            | MetinKarsilastir
            | MetinHarfKodu
            | DiziUzunluk
            | DiziIcerir
            | DiziBul
            | DiziBirlestir
            | DiziDonustur
            | DiziSuz
            | DiziBosMu
            | DiziIlk
            | DiziAl
            | DiziSonuncu
            | DiziDilim
            | DiziKopya
            | DiziToplamTam
            | DiziToplamOnd
            | DiziOrtalama
            | HaritaUzunluk
            | HaritaIcerir
            | HaritaAl
            | HaritaAnahtarlar
            | HaritaDegerler
            | HaritaBosMu
            | Kopya
    )
}

pub fn throws_id(id: u16) -> bool {
    Native::ALL.get(id as usize).is_some_and(|n| throws(*n).is_some())
}

/// `dilim<bayt>` parametresi; başı ve boyu imzanın sonundaki iki `tam`dır.
fn bytes_slice() -> Ty {
    Ty::Array(std::rc::Rc::new(Ty::Num(crate::tip::Num::U8)), crate::dilim::SLICE)
}

fn sig(native: Native, params: Vec<Ty>, ret: Ty) -> Option<Sig> {
    Some(Sig { native, params, ret })
}

/// Genel yerleşik fonksiyonlar (yaz, enBüyük gibi özel kurallılar denetçide ele alınır).
pub fn global(name: &str) -> Option<Sig> {
    use crate::tip::Num::{U8, U16, U32};
    use Native::*;
    use Ty::*;
    match name {
        "oku" => sig(Oku, vec![], Ty::optional(Str)),
        "rastgele" => sig(Rastgele, vec![Int, Int], Int),
        "rastgeleOndalık" => sig(RastgeleOndalik, vec![], Float),
        "şimdi" => sig(Simdi, vec![], Float),
        "geçenSüre" => sig(Sayac, vec![], Float),
        "karekök" => sig(Karekok, vec![Float], Float),
        "üs" => sig(Us, vec![Float, Float], Float),
        "sin" => sig(Sin, vec![Float], Float),
        "cos" => sig(Cos, vec![Float], Float),
        "tan" => sig(Tan, vec![Float], Float),
        "log" => sig(Log, vec![Float], Float),
        "doğrula" => sig(Dogrula, vec![Bool, Str], Nil),
        "çık" => sig(Cik, vec![Int], Never),
        "panik" => sig(Panik, vec![Str], Never),
        "dosyaOku" => sig(DosyaOku, vec![Str], Str),
        "dosyaYaz" => sig(DosyaYaz, vec![Str, Str], Nil),
        "dosyaBaytOku" => sig(DosyaBaytOku, vec![Str], Ty::array(Num(crate::tip::Num::U8))),
        "dosyaBaytYaz" => sig(DosyaBaytYaz, vec![Str, Ty::array(Num(crate::tip::Num::U8))], Nil),
        "dosyaEşle" => sig(DosyaEsle, vec![Str, Int, Int], Num(crate::tip::Num::U64)),
        "kapıOku8" => sig(KapiOku8, vec![Num(U16)], Num(U8)),
        "kapıOku16" => sig(KapiOku16, vec![Num(U16)], Num(U16)),
        "kapıOku32" => sig(KapiOku32, vec![Num(U16)], Num(U32)),
        "kapıYaz8" => sig(KapiYaz8, vec![Num(U16), Num(U8)], Nil),
        "kapıYaz16" => sig(KapiYaz16, vec![Num(U16), Num(U16)], Nil),
        "kapıYaz32" => sig(KapiYaz32, vec![Num(U16), Num(U32)], Nil),
        "dosyaBilgisi" => sig(DosyaBilgisi, vec![Str, Bool], Ty::array(Int)),
        "klasörOku" => sig(KlasorOku, vec![Str], Ty::array(Num(crate::tip::Num::U8))),
        "klasörAç" => sig(KlasorAc, vec![Str], Nil),
        "yolSil" => sig(YolSil, vec![Str, Bool], Nil),
        "ağaçSil" => sig(AgacSil, vec![Str, Str, Str], Nil),
        "yolTaşı" => sig(YolTasi, vec![Str, Str, Bool], Nil),
        "windowsYolu" => sig(WindowsYolu, vec![], Bool),
        "dosyaAç" => sig(DosyaAc, vec![Str, Int], Int),
        "dosyaParçaOku" => sig(DosyaParcaOku, vec![bytes_slice(), Int, Int, Str, Int, Int], Int),
        "dosyaParçaYaz" => sig(DosyaParcaYaz, vec![bytes_slice(), Int, Int, Str, Int, Int], Nil),
        "dosyaİşi" => sig(DosyaIsi, vec![Str, Int, Int, Int], Int),
        "dosyaKapat" => sig(DosyaKapat, vec![Int], Nil),
        "uçBağlan" => sig(UcBaglan, vec![Ty::array(Num(crate::tip::Num::U8)), Int, Int, Int], Int),
        "uçOku" => sig(UcOku, vec![bytes_slice(), Int, Int, Int], Int),
        "uçYaz" => sig(UcYaz, vec![bytes_slice(), Int, Int, Int], Int),
        "uçİşi" => sig(UcIsi, vec![Int, Int, Int], Int),
        "uçSistem" => sig(UcSistem, vec![Int], Str),
        "uçKökİste" => sig(UcKokIste, vec![Ty::array(Num(crate::tip::Num::U8)), Int], Str),
        "uçOrtam" => sig(UcOrtam, vec![Int], Ty::array(Num(U8))),
        "uçProgramAç" => sig(UcProgramAc, vec![Ty::array(Num(U8)), Int, Int, Int, Int, Ty::array(Num(U8))], Int),
        "uçProgramOku" => sig(UcProgramOku, vec![bytes_slice(), Int, Int, Int, Int], Int),
        "uçProgramİşi" => sig(UcProgramIsi, vec![Int, Int], Int),
        "toplamBölü" => sig(ToplamBolu, vec![Ty::array(Float), Int], Float),
        "matÜstel" => sig(MatUstel, vec![Float], Float),
        "matLog2" => sig(MatLog2, vec![Float], Float),
        "matLog10" => sig(MatLog10, vec![Float], Float),
        "matArcsin" => sig(MatArcsin, vec![Float], Float),
        "matArccos" => sig(MatArccos, vec![Float], Float),
        "matAçı" => sig(MatAci, vec![Float, Float], Float),
        "gerçekRastgele" => sig(GercekRastgele, vec![], Num(crate::tip::Num::U64)),
        "dosyaEkle" => sig(DosyaEkle, vec![Str, Str], Nil),
        "dosyaYazGüvenli" => sig(DosyaYazGuvenli, vec![Str, Str], Nil),
        "dosyaVarMı" => sig(DosyaVarMi, vec![Str], Bool),
        "argümanlar" => sig(Argumanlar, vec![], Ty::array(Str)),
        "uyu" => sig(Uyu, vec![Int], Nil),
        "harfKodundan" => sig(HarfKodundan, vec![Int], Str),
        "ağDinle" => sig(AgDinle, vec![Int], Int),
        "ağPort" => sig(AgPort, vec![Int], Int),
        "ağBekle" => sig(AgBekle, vec![Int], Int),
        "ağMetin" => sig(AgMetin, vec![Int, Int], Str),
        "ağGövde" => sig(AgGovde, vec![Int, Int, Int, Bool], Nil),
        "ağYanıtla" => sig(AgYanitla, vec![Int, Int, Str, Str], Nil),
        "ağBoy" => sig(AgBoy, vec![Str], Int),
        "urlKodla" => sig(UrlKodla, vec![Str], Str),
        "urlÇöz" => sig(UrlCoz, vec![Str], Str),
        _ => None,
    }
}

/// Denetçinin "bilinmeyen ad" önerilerinde kullandığı yerleşik adlar.
pub const GLOBAL_NAMES: &[&str] = &[
    "yaz",
    "yazBitişik",
    "oku",
    "rastgele",
    "rastgeleOndalık",
    "şimdi",
    "geçenSüre",
    "karekök",
    "üs",
    "sin",
    "cos",
    "tan",
    "log",
    "doğrula",
    "çık",
    "panik",
    "dosyaOku",
    "dosyaYaz",
    "dosyaBaytOku",
    "dosyaBaytYaz",
    "dosyaEşle",
    "kapıOku8",
    "kapıOku16",
    "kapıOku32",
    "kapıYaz8",
    "kapıYaz16",
    "kapıYaz32",
    "dosyaEkle",
    "dosyaYazGüvenli",
    "dosyaVarMı",
    "argümanlar",
    "uyu",
    "enBüyük",
    "enKüçük",
    "PI",
    "harfKodundan",
    "ağDinle",
    "ağPort",
    "ağBekle",
    "ağYanıtla",
    "ağMetin",
    "ağGövde",
    "ağBoy",
    "urlKodla",
    "urlÇöz",
];

/// Geri çağrı (fonksiyon parametresi) alan yöntemler denetçide özel ele alınır;
/// burada yalnız sabit imzalılar bulunur.
pub fn method(recv: &Ty, name: &str) -> Option<Sig> {
    use Native::*;
    use Ty::*;
    if name == "metin" {
        return sig(ToStr, vec![], Str);
    }
    match recv {
        Int => match name {
            "ondalık" => sig(TamOndalik, vec![], Float),
            "mutlak" => sig(TamMutlak, vec![], Int),
            "üs" => sig(TamUs, vec![Int], Int),
            "yerelBiçim" => sig(TamYerel, vec![], Str),
            _ => None,
        },
        Float => match name {
            "tam" => sig(OndTam, vec![], Int),
            "yuvarla" => sig(OndYuvarla, vec![], Int),
            "taban" => sig(OndTaban, vec![], Int),
            "tavan" => sig(OndTavan, vec![], Int),
            "mutlak" => sig(OndMutlak, vec![], Float),
            "biçimle" => sig(OndBicimle, vec![Int], Str),
            "yerelBiçim" => sig(OndYerel, vec![Int], Str),
            "bitleri" => sig(OndBitleri, vec![], Num(crate::tip::Num::U64)),
            _ => None,
        },
        Num(crate::tip::Num::U64) if name == "bitlerdenOndalık" => sig(OndBitlerden, vec![], Float),
        Str => match name {
            "uzunluk" => sig(MetinUzunluk, vec![], Int),
            "büyükHarf" => sig(MetinBuyuk, vec![], Str),
            "küçükHarf" => sig(MetinKucuk, vec![], Str),
            "kırp" => sig(MetinKirp, vec![], Str),
            "içerir" => sig(MetinIcerir, vec![Str], Bool),
            "ileBaşlar" => sig(MetinIleBaslar, vec![Str], Bool),
            "ileBiter" => sig(MetinIleBiter, vec![Str], Bool),
            "bul" => sig(MetinBul, vec![Str], Ty::optional(Int)),
            "böl" => sig(MetinBol, vec![Str], Ty::array(Str)),
            "değiştir" => sig(MetinDegistir, vec![Str, Str], Str),
            "harfler" => sig(MetinHarfler, vec![], Ty::array(Str)),
            "baytlar" => sig(MetinBaytlar, vec![], Ty::array(Num(crate::tip::Num::U8))),
            "tam" => sig(MetinTam, vec![], Int),
            "ondalık" => sig(MetinOndalik, vec![], Float),
            "tekrarla" => sig(MetinTekrarla, vec![Int], Str),
            "parça" => sig(MetinParca, vec![Int, Int], Str),
            "ters" => sig(MetinTers, vec![], Str),
            "boşMu" => sig(MetinBosMu, vec![], Bool),
            "satırlar" => sig(MetinSatirlar, vec![], Ty::array(Str)),
            "karşılaştır" => sig(MetinKarsilastir, vec![Str], Int),
            "harfKodu" => sig(MetinHarfKodu, vec![], Int),
            _ => None,
        },
        Array(t, _) => {
            let t = (**t).clone();
            match name {
                "uzunluk" => sig(DiziUzunluk, vec![], Int),
                "ekle" => sig(DiziEkle, vec![t], Nil),
                "çıkar" => sig(DiziCikar, vec![], t),
                "sil" => sig(DiziSil, vec![Int], t),
                "araya" => sig(DiziAraya, vec![Int, t], Nil),
                "içerir" => sig(DiziIcerir, vec![t], Bool),
                "bul" => sig(DiziBul, vec![t], Ty::optional(Int)),
                "metneÇevir" if t == Num(crate::tip::Num::U8) => sig(DiziMetne, vec![], Str),
                "ters" => sig(DiziTers, vec![], Nil),
                "birleştir" => sig(DiziBirlestir, vec![Str], Str),
                "boşMu" => sig(DiziBosMu, vec![], Bool),
                "ilk" => sig(DiziIlk, vec![], t),
                "al" => sig(DiziAl, vec![Int], Ty::optional(t)),
                "sonuncu" => sig(DiziSonuncu, vec![], t),
                "dilim" => sig(DiziDilim, vec![Int, Int], Ty::array(t)),
                "temizle" => sig(DiziTemizle, vec![], Nil),
                "kopya" => sig(DiziKopya, vec![], recv.clone()),
                "ekleHepsi" => sig(DiziEkleHepsi, vec![Ty::array(t)], Nil),
                "toplam" if t.is_integer() && t != Ty::Num(crate::tip::Num::U64) => sig(DiziToplamTam, vec![], Int),
                "ortalama" if t == Float || t.is_integer() && t != Ty::Num(crate::tip::Num::U64) => sig(DiziOrtalama, vec![], Float),
                "toplam" if t == Float => sig(DiziToplamOnd, vec![], Float),
                "sırala" if matches!(t, Int | Num(_) | Float | Str) => sig(DiziSirala, vec![], Nil),
                _ => None,
            }
        }
        Map(k, v) => {
            let (k, v) = ((**k).clone(), (**v).clone());
            match name {
                "uzunluk" => sig(HaritaUzunluk, vec![], Int),
                "içerir" => sig(HaritaIcerir, vec![k], Bool),
                "al" => sig(HaritaAl, vec![k], Ty::optional(v)),
                "sil" => sig(HaritaSil, vec![k], Bool),
                "anahtarlar" => sig(HaritaAnahtarlar, vec![], Ty::array(k)),
                "değerler" => sig(HaritaDegerler, vec![], Ty::array(v)),
                "boşMu" => sig(HaritaBosMu, vec![], Bool),
                "temizle" => sig(HaritaTemizle, vec![], Nil),
                "kopya" => sig(Kopya, vec![], recv.clone()),
                _ => None,
            }
        }
        // Yapının kendi `kopya` yöntemi varsa denetçi onu önce bulur.
        Struct(_) => match name {
            "kopya" => sig(Kopya, vec![], recv.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// Tam sayı yöntemleri (öneri 009; gövdeleri `dar_sayi.rs` ve giriş modülünde). İlki yalnız `doğal64`te var, son üçü orada yok.
pub const INT_METHODS: &[&str] = &[
    "bitlerdenOndalık",
    "metin",
    "ondalık",
    "tam",
    "tam8",
    "tam16",
    "tam32",
    "bayt",
    "doğal16",
    "doğal32",
    "doğal64",
    "sarmalıTam",
    "sarmalıTam8",
    "sarmalıTam16",
    "sarmalıTam32",
    "sarmalıBayt",
    "sarmalıDoğal16",
    "sarmalıDoğal32",
    "sarmalıDoğal64",
    "sarmalıTopla",
    "sarmalıÇıkar",
    "sarmalıÇarp",
    "sarmalıKaydır",
    "doyumluTopla",
    "doyumluÇıkar",
    "bitDöndürSola",
    "bitDöndürSağa",
    "birSayısı",
    "baştakiSıfır",
    "sondakiSıfır",
    "baytlarıÇevir",
    "onaltılı",
    "ikili",
    "mutlak",
    "üs",
    "yerelBiçim",
];

/// Dizi yöntemleri; sonuncusu yalnız `dizi<bayt>`ta var.
const ARRAY_METHODS: &[&str] = &[
    "metin",
    "uzunluk",
    "ekle",
    "çıkar",
    "sil",
    "araya",
    "içerir",
    "bul",
    "sırala",
    "ters",
    "birleştir",
    "dönüştür",
    "süz",
    "indirge",
    "herBiri",
    "varMı",
    "hepsiMi",
    "boşMu",
    "ilk",
    "al",
    "sonuncu",
    "dilim",
    "temizle",
    "kopya",
    "toplam",
    "ortalama",
    "enBüyük",
    "enKüçük",
    "ekleHepsi",
    "metneÇevir",
];

/// Bir tipin yerleşik yöntem adları (öneri için).
pub fn method_names(recv: &Ty) -> &'static [&'static str] {
    match recv {
        Ty::Int => &INT_METHODS[1..],
        Ty::Num(crate::tip::Num::U64) => &INT_METHODS[..INT_METHODS.len() - 3],
        Ty::Num(_) => &INT_METHODS[1..],
        Ty::Float => &["metin", "tam", "yuvarla", "taban", "tavan", "mutlak", "yakınMı", "biçimle", "yerelBiçim", "bitleri", "ondalık"],
        Ty::Str => &[
            "metin",
            "uzunluk",
            "büyükHarf",
            "küçükHarf",
            "kırp",
            "içerir",
            "ileBaşlar",
            "ileBiter",
            "bul",
            "böl",
            "değiştir",
            "harfler",
            "baytlar",
            "tam",
            "ondalık",
            "para",
            "tekrarla",
            "parça",
            "ters",
            "boşMu",
            "satırlar",
            "karşılaştır",
            "harfKodu",
        ],
        Ty::Money => &["metin", "kopya", "kuruş", "mutlak", "çarp", "böl", "paylaştır", "yerelBiçim"],
        Ty::Unit(_) => &["metin", "kopya", "çevir", "mutlak", "yakınMı", "biçimle", "yerelBiçim"],
        t if crate::dilim::is_slice(t) => &["uzunluk", "boşMu", "dizi"],
        Ty::Array(_, n) if *n > 0 => crate::sabit_dizi::FIXED_METHODS,
        Ty::Array(t, _) if **t == Ty::Num(crate::tip::Num::U8) => ARRAY_METHODS,
        Ty::Array(..) => &ARRAY_METHODS[..ARRAY_METHODS.len() - 1],
        Ty::Map(..) => &["metin", "uzunluk", "içerir", "al", "sil", "anahtarlar", "değerler", "boşMu", "temizle", "kopya"],
        Ty::Struct(_) | Ty::Bits(..) => &["metin", "kopya"],
        _ => &["metin"],
    }
}

/// İşletim sistemi isteyen yerleşikler.
pub fn needs_os(n: Native) -> bool {
    use Native::*;
    matches!(n, Oku | Rastgele | RastgeleOndalik | GercekRastgele | Simdi | Sayac | Uyu | Argumanlar | GorevBaslat)
        || matches!(n, DosyaOku | DosyaYaz | DosyaBaytOku | DosyaBaytYaz | DosyaEkle | DosyaYazGuvenli | DosyaVarMi | DosyaEsle)
        || matches!(n, DosyaBilgisi | KlasorOku | KlasorAc | YolSil | AgacSil | YolTasi)
        || matches!(n, UcOrtam | UcProgramAc | UcProgramOku | UcProgramIsi)
        || matches!(n, UcBaglan | UcOku | UcYaz | UcIsi | UcSistem | UcKokIste)
        || matches!(n, DosyaAc | DosyaParcaOku | DosyaParcaYaz | DosyaIsi | DosyaKapat)
        || matches!(n, AgDinle | AgPort | AgBekle | AgYanitla | AgMetin | AgGovde | AgBoy)
}

/// Sonucu yalnız argümanlarına bağlı olmayan ya da iz bırakan yerleşikler.
pub fn outside(n: Native) -> bool {
    needs_os(n) || crate::guvensiz::is_port(n) || matches!(n, Native::Yaz | Native::YazBitisik)
}
