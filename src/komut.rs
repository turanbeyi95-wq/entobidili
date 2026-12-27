//! Bayt kodu: yazmaç tabanlı komut seti (Lua 5.4 çizgisinde).
//!
//! Her komut 4 bayttır (1 bayt komut + 3 bayt işlenen). Yazmaçlar etiketsiz
//! 64 bittir; tip denetçisi hangi komutun kullanılacağını seçtiği için sanal
//! makine çalışma anında tip sınamaz. `R[x]` = çerçevenin x. yazmacı.

use std::fmt::Write as _;

pub type Reg = u8;
/// Çalışma anı tip tablosundaki sıra.
pub type TyId = u16;

/// `CallIface` sırasındaki geri yazma biti.
pub const IFACE_OUT: u16 = 0x8000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    // ---- yükleme ----
    /// R[a] = R[b]
    Move {
        a: Reg,
        b: Reg,
    },
    /// Değer kipi (öneri 005): R[a] nesnesinin paylaşıldı bitini kur (kopya noktası).
    Share {
        a: Reg,
    },
    /// Değer kipi: R[a] paylaşılmışsa sığ kopyala ve R[a]'yı kopyaya çevir (yazmadan önce).
    Own {
        a: Reg,
    },
    /// Değer kipi: R[a] = R[a]'nın sığ kopyası, kaynak işaretlenmez (ödünç `öz`dan kopya).
    Copy {
        a: Reg,
    },
    /// R[a] = K[k]
    LoadK {
        a: Reg,
        k: u16,
    },
    /// R[a] = v (küçük tam sayı)
    LoadInt {
        a: Reg,
        v: i16,
    },
    /// R[a] = 0 (yok / yanlış / 0)
    LoadNil {
        a: Reg,
    },
    /// R[a] = doğru
    LoadTrue {
        a: Reg,
    },
    /// R[a] = G[g] (ana gövdede: sıra garantili)
    GetGlobal {
        a: Reg,
        g: u16,
    },
    /// R[a] = G[g], değer atanmamışsa hata (fonksiyonlarda)
    GetGlobalChk {
        a: Reg,
        g: u16,
    },
    /// G[g] = R[a]
    SetGlobal {
        a: Reg,
        g: u16,
    },

    // ---- tam sayı (taşma denetimli) ----
    AddI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    SubI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    MulI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// Tabana yuvarlayan bölme (−7 / 2 = −4)
    DivI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// Bölenin işaretini alan kalan (−7 % 3 = 2)
    ModI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// R[a] = R[b] + imm
    AddImm {
        a: Reg,
        b: Reg,
        imm: i8,
    },
    NegI {
        a: Reg,
        b: Reg,
    },

    // ---- dar sayılar ve bitler (öneri 009) ----
    AndI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    OrI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    XorI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// R[b] × 2^R[c], `tam`a sığmazsa panik.
    ShlI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// Tabana yuvarlanan R[b] / 2^R[c].
    ShrI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// `doğal64` hesabı, saran işlemler, karışık karşılaştırma; ardından Arg (`NUM_OPS` sırası).
    Num {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// R[a] = R[b]; `t` tipine (`tip::fit_code`) sığmazsa panik.
    Fit {
        a: Reg,
        b: Reg,
        t: u8,
    },
    /// R[a] = R[b]'nin `t` genişliğindeki alt bitleri.
    Cut {
        a: Reg,
        b: Reg,
        t: u8,
    },
    /// R[a] = ~R[b], `t` genişliğinde.
    Inv {
        a: Reg,
        b: Reg,
        t: u8,
    },

    // ---- ondalık ----
    AddF {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    SubF {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    MulF {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    DivF {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    ModF {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    NegF {
        a: Reg,
        b: Reg,
    },
    IntToFloat {
        a: Reg,
        b: Reg,
    },

    // ---- mantık ve karşılaştırma (sonuç mantık değeri) ----
    Not {
        a: Reg,
        b: Reg,
    },
    EqI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    LtI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    LeI {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    EqF {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    LtF {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    LeF {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// Metinler: Türk alfabesine göre
    LtS {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    LeS {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// Yapısal eşitlik; ardından `Arg { v: tip }`
    EqDeep {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// R[a] = (R[b] == yok)
    IsNil {
        a: Reg,
        b: Reg,
    },

    // ---- koşullu atlama: ardından her zaman `Jmp` gelir ----
    // Koşul `k` ile aynıysa sonraki Jmp uygulanır, değilse atlanır.
    JEqI {
        a: Reg,
        b: Reg,
        k: bool,
    },
    JLtI {
        a: Reg,
        b: Reg,
        k: bool,
    },
    JLeI {
        a: Reg,
        b: Reg,
        k: bool,
    },
    /// R[a] ile anlık değer karşılaştırması
    JEqIK {
        a: Reg,
        imm: i8,
        k: bool,
    },
    JLtIK {
        a: Reg,
        imm: i8,
        k: bool,
    },
    JLeIK {
        a: Reg,
        imm: i8,
        k: bool,
    },
    JGtIK {
        a: Reg,
        imm: i8,
        k: bool,
    },
    JGeIK {
        a: Reg,
        imm: i8,
        k: bool,
    },
    JEqF {
        a: Reg,
        b: Reg,
        k: bool,
    },
    JLtF {
        a: Reg,
        b: Reg,
        k: bool,
    },
    JLeF {
        a: Reg,
        b: Reg,
        k: bool,
    },
    JLtS {
        a: Reg,
        b: Reg,
        k: bool,
    },
    JLeS {
        a: Reg,
        b: Reg,
        k: bool,
    },
    /// (R[a] != 0) == k ise sonraki Jmp uygulanır
    Test {
        a: Reg,
        k: bool,
    },
    /// pc += off (off = hi·256 + lo, ±8 milyon komut)
    Jmp {
        lo: u8,
        hi: i16,
    },

    // ---- metin ----
    /// R[a] = metin(R[b]); ardından `Arg { v: tip }`
    ToStr {
        a: Reg,
        b: Reg,
    },
    /// R[a] = R[b] ++ R[c]. R[b]'nin tamponu R[b]'nin sonunda bitiyorsa yerinde
    /// büyür; böylece döngüde `s = s + x` doğrusal zamanda çalışır.
    Concat {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// R[a] = R[b] ++ R[b+1] ++ ... ++ R[b+n-1]
    ConcatN {
        a: Reg,
        b: Reg,
        n: u8,
    },
    /// Metin içi ifade: R[b..b+n] parçaları tek tampona yazılır; ardından her
    /// parça için bir `Arg { v: tip }` gelir (ara metin nesnesi oluşmaz).
    Fmt {
        a: Reg,
        b: Reg,
        n: u8,
    },

    // ---- dizi, harita ----
    /// R[a] = [R[b], ..., R[b+n-1]]
    NewArray {
        a: Reg,
        b: Reg,
        n: u8,
    },
    /// R[a] = [R[b]: R[b+1], ...] n çift; ardından `Arg { v: anahtar türü }`
    NewMap {
        a: Reg,
        b: Reg,
        n: u8,
    },
    /// R[a] = R[b][R[c]]
    GetIdx {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// R[a][R[b]] = R[c]
    SetIdx {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    GetMap {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    SetMap {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// R[a] = R[b] metninin R[c]. harfi
    GetStrIdx {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// R[a] = uzunluk(R[b] dizisi)
    Len {
        a: Reg,
        b: Reg,
    },
    /// R[a] = dilimin R[b]. sırasının dizideki yeri; başlangıç R[c], uzunluk R[c+1]
    SliceAt {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// Parça: R[a], R[a+1] = başlangıç ve uzunluk; kaynağınki R[b], R[b+1], sınırlar R[b+2]..R[b+3]
    SliceCut {
        a: Reg,
        b: Reg,
    },
    /// R[a].ekle(R[b])
    Push {
        a: Reg,
        b: Reg,
    },
    /// Değer kipi: Own R[a]; R[a].ekle(R[b]) (alıcı yalın yerel değişken)
    PushOwn {
        a: Reg,
        b: Reg,
    },
    /// R[a] = R[b]..R[c] (c hariç)
    Range {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// R[a] = R[b]..=R[c]
    RangeIncl {
        a: Reg,
        b: Reg,
        c: Reg,
    },

    // ---- döngüler ----
    /// R[a] sayaç, R[a+1] sınır: R[a] < R[a+1] değilse döngüden çık (pc += off)
    ForPrep {
        a: Reg,
        off: i16,
    },
    /// R[a] += 1; R[a] < R[a+1] ise başa dön (pc += off)
    ForLoop {
        a: Reg,
        off: i16,
    },
    /// `..=` için: R[a] <= R[a+1] değilse döngüden çık (pc += off)
    ForPrepIncl {
        a: Reg,
        off: i16,
    },
    /// `..=` için: R[a] < R[a+1] ise R[a] += 1 ve başa dön. Önce karşılaştırır, böylece
    /// sınır en büyük tam sayı olsa da taşmaz.
    ForLoopIncl {
        a: Reg,
        off: i16,
    },
    /// R[a] dizi, R[a+1] sıra, R[a+2] öğe: bittiyse pc += off
    IterArr {
        a: Reg,
        off: i16,
    },
    /// R[a] harita, R[a+1] konum, R[a+2] anahtar, R[a+3] değer
    IterMap {
        a: Reg,
        off: i16,
    },
    /// R[a] metin, R[a+1] bayt konumu, R[a+2] harf
    IterStr {
        a: Reg,
        off: i16,
    },

    // ---- fonksiyonlar ----
    /// F[f](R[a], ...) ; sonuç R[a]
    Call {
        a: Reg,
        f: u16,
    },
    /// F[f](R[a+1], ...) ; sonuç R[a]. Parametrelerin dönüşteki değerleri R[a+1..]'de kalır: `değiştir`
    /// argümanları buradan geri yazılır (öneri 005, 4.3). İki kanallıda dönüş her zaman sonraki komuttan
    /// sürer; hata `TestOut` ile sınanır.
    CallOut {
        a: Reg,
        f: u16,
    },
    /// Son `CallOut` hata döndürdüyse sonraki Jmp uygulanır, değilse atlanır.
    TestOut,
    /// R[a](R[a+1], ..., R[a+n]) ; sonuç R[a]
    CallV {
        a: Reg,
        n: u8,
    },
    /// R[a].yöntem(R[a+1], ...) arayüz üzerinden; slot arayüz yöntem tablosundadır
    /// `IFACE_OUT` biti kuruluysa pencere `CallOut`'taki gibidir (sonuç R[a], alıcı R[a+1]) ve alıcının dönüşteki değeri geri
    /// yazılır: uygulayan yöntemlerden biri `öz`ü bütünüyle değiştirebiliyor. Ayrı komut değil, bit: ana döngüye komut eklemek
    /// onu kullanmayan programı yavaşlatıyor (24.12 ölçümü: `dongu` %4–5).
    CallIface {
        a: Reg,
        slot: u16,
    },
    /// Yerleşik fonksiyon; argümanlar R[a..], sonuç R[a]; ardından `Arg { v: tip }`
    Native {
        a: Reg,
        id: u16,
    },
    /// Hata verebilen yerleşik (öneri 001): `Native` gibi; ardından `Arg`, sonra hata yoluna giden Jmp.
    /// Başarıda Jmp atlanır; hatada R[a] = tipli hata değeri ve Jmp'ye düşülür (RetOk/RetErr ile aynı düzen).
    NativeTry {
        a: Reg,
        id: u16,
    },
    Ret {
        a: Reg,
    },
    /// İki kanallı dönüş (öneri 001, 4.10). Hatalı fonksiyonun her çağrısından hemen sonra hata yoluna
    /// giden bir Jmp durur. RetErr çağırana o Jmp'den, RetOk bir sonraki komuttan devam ettirir:
    /// başarı yolunda ek komut çalışmaz, hata bayrağı yoktur. R[a]: başarı değeri ya da hata değeri.
    RetOk {
        a: Reg,
    },
    RetErr {
        a: Reg,
    },
    RetNil,
    /// R[a] = kapanış(F[f], yakalananlar R[a..])
    Closure {
        a: Reg,
        f: u16,
    },

    // ---- yapılar ve çeşitler ----
    /// R[a] = yapı s (alanlar R[a..])
    NewStruct {
        a: Reg,
        s: u16,
    },
    /// R[a] = R[b].alan[c]
    GetField {
        a: Reg,
        b: Reg,
        c: u8,
    },
    /// R[a].alan[b] = R[c]
    SetField {
        a: Reg,
        b: u8,
        c: Reg,
    },
    /// R[a] = çeşit durumu v (alanlar R[a..])
    NewVariant {
        a: Reg,
        v: u16,
    },
    /// R[a] = durum numarası(R[b])
    GetTag {
        a: Reg,
        b: Reg,
    },
    /// R[a] = R[b].alan[c] (çeşit)
    VariantField {
        a: Reg,
        b: Reg,
        c: u8,
    },
    /// R[a] = kutu(R[b]) (ilkel → T?)
    Wrap {
        a: Reg,
        b: Reg,
    },
    /// R[a] = kutudan çıkar(R[b])
    Unwrap {
        a: Reg,
        b: Reg,
    },

    /// Önceki komutun ek işleneni
    Arg {
        v: u16,
    },
    // ---- değer kipi (öneri 005) yer zinciri; sona eklendi: mevcut komutların sırası değişmesin ----
    /// Değer kipi, yer zinciri basamağı: önce Own R[b] (kap), sonra R[a] = R[b][R[c]] (dizi); öğe
    /// paylaşılmışsa sığ kopyalanır ve kaba geri yazılır. Geri yazma yalnız tutamaç değişince
    /// (`Own` + `Get` + `Own` + `Set` yerine tek komut).
    OwnIdx {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// Değer kipi: `OwnIdx`'in harita karşılığı (R[c] anahtar).
    OwnMap {
        a: Reg,
        b: Reg,
        c: Reg,
    },
    /// Değer kipi: `OwnIdx`'in yapı alanı karşılığı (c alan sırası).
    OwnField {
        a: Reg,
        b: Reg,
        c: u8,
    },
    /// Değer kipi: Own R[a]; tutamaç değiştiyse küresel g'ye de yazılır.
    OwnGlobal {
        a: Reg,
        g: u16,
    },
}

impl Op {
    pub fn jmp(off: i32) -> Op {
        Op::Jmp { lo: (off & 0xff) as u8, hi: (off >> 8) as i16 }
    }
    #[inline(always)]
    pub fn jmp_off(lo: u8, hi: i16) -> isize {
        ((hi as isize) << 8) | lo as isize
    }
}

/// Çalışma anı tip tanımı (yazdırma, eşitlik, harita anahtarı için).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RtTy {
    Int,
    /// `doğal64` (öteki dar tipler `Int`tir: değer 64 bitte aynıdır).
    U64,
    /// `para`: kuruş sayısı, `1249.90 TL` yazılır.
    Money,
    /// `bitler` (`structs` kaydı): değer taban sayıdır, yalnız gösterimi farklı.
    Bits(u32),
    Float,
    /// Birimli ondalık: adı `Program::units`te, yalnız yazdırmada kullanılır.
    Unit(u32),
    Bool,
    Str,
    Nil,
    Array(TyId),
    Map(TyId, TyId),
    Struct(u32),
    Enum(u32),
    Iface(u32),
    Func,
    /// İlkel tiplerde kutulu, başvuru tiplerinde doğrudan tutamaç.
    Optional(TyId),
}

impl RtTy {
    /// Bu tipin değerleri yığın tutamacı mı?
    pub fn is_handle(&self) -> bool {
        !matches!(self, RtTy::Int | RtTy::U64 | RtTy::Money | RtTy::Bits(_) | RtTy::Float | RtTy::Unit(_) | RtTy::Bool | RtTy::Nil)
    }
}

/// Derlenmiş fonksiyon.
#[derive(Debug, Default)]
pub struct Chunk {
    pub name: String,
    pub code: Vec<Op>,
    /// Her komutun kaynak satırı.
    pub lines: Vec<u32>,
    pub consts: Vec<u64>,
    pub nregs: u32,
    pub nparams: u32,
    pub ncaptures: u32,
    /// Yakalanan değerlerin yazılacağı yazmaçlar.
    pub capture_regs: Vec<Reg>,
    pub source: u32,
    /// Yükleme anında yığına yerleştirilecek metin sabitleri: (sabit sırası, metin).
    pub str_consts: Vec<(u16, std::sync::Arc<str>)>,
    /// Yükleme anında yığına yerleştirilecek sabit tablolar: paylaşılmış işaretli dizi, yazan kopyasını alır.
    pub tables: Vec<(u16, std::sync::Arc<[u64]>)>,
    /// İki kanallı döner mi (RetOk/RetErr)? Çağıranın Call'ından sonra Jmp olmalı (vm::validate denetler).
    pub two_channel: bool,
}

impl Chunk {
    /// İnsan okunur bayt kodu dökümü (`entobi sök`).
    pub fn disassemble(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "== {} (parametre: {}, yazmaç: {}) ==", self.name, self.nparams, self.nregs);
        for (i, op) in self.code.iter().enumerate() {
            let line = self.lines.get(i).copied().unwrap_or(0);
            let extra = match op {
                Op::Jmp { lo, hi } => format!("  → {}", i as isize + 1 + Op::jmp_off(*lo, *hi)),
                Op::ForPrep { off, .. }
                | Op::ForLoop { off, .. }
                | Op::ForPrepIncl { off, .. }
                | Op::ForLoopIncl { off, .. }
                | Op::IterArr { off, .. }
                | Op::IterMap { off, .. }
                | Op::IterStr { off, .. } => format!("  → {}", i as isize + 1 + *off as isize),
                Op::LoadK { k, .. } => format!("  ; K[{k}]"),
                _ => String::new(),
            };
            let _ = writeln!(out, "{i:5}  satır {line:<4} {op:?}{extra}");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn komut_boyutu() {
        assert_eq!(std::mem::size_of::<Op>(), 4);
    }
    #[test]
    fn atlama_kodlamasi() {
        for off in [-8_000_000, -300, -1, 0, 1, 255, 256, 70_000, 8_000_000] {
            let Op::Jmp { lo, hi } = Op::jmp(off) else { unreachable!() };
            assert_eq!(Op::jmp_off(lo, hi), off as isize);
        }
    }
}
