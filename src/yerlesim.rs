//! `yapı Ad yerleşim n` (öneri 009, 5.2 ve 5.5): baytlardaki yeri belli yapı ve baytlarla alışveriş.
//!
//! Değer her yolda bugünkü yapıdır: ayrılmış alan (`_`) gizli bir alan, `dizi<T, N>` olağan dizi, `bitler` tek sayıdır. Baytlar
//! yalnız `baytlar` ve `baytlardan`da görünür; ikisi de burada ara kod olarak üretilen işlevlerdir (tip başına bir kez), sanal
//! makine ve yerel derleme yerleşimi ayrıca bilmez. Kuralın modeli: `sinav/deney/yerlesim_modeli.py`.

use crate::agac::*;
use crate::denetci::{Checker, Item};
use crate::hata::{Diagnostic, Span};
use crate::kutuphane::imzalar::Native;
use crate::tip::*;

/// En büyük boy (bayt).
const MAX_SIZE: i64 = 65_536;

/// Derleyicinin verdiği adlar: yerleşimli yapıda bu adda yöntem tanımlanamaz.
const RESERVED: &[&str] = &["yeni", "boy", "baytlar", "baytlardan"];

/// Üretilen işlevin işi (`layout_fns` anahtarı).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum LayFn {
    /// `(x: T, değiştir v: dizi<bayt>)`: `x`in baytlarını ekler.
    Pack,
    /// `(v: dizi<bayt>, s: tam) -> T`: sınırı çağıran denetler.
    Unpack,
    /// `x.baytlar()`
    Bytes,
    /// `Tip.baytlardan(v, s)`
    From,
}

const SP: Span = Span { start: 0, end: 0 };

fn bad(msg: impl Into<String>, sp: Span) -> Diagnostic {
    Diagnostic::error("T117", msg.into(), sp)
}

fn mk(kind: EK, ty: Ty) -> E {
    E { kind, ty, span: SP }
}

fn local(id: LocalId, ty: &Ty) -> E {
    mk(EK::Local(id), ty.clone())
}

fn int(n: i64) -> E {
    mk(EK::Int(n), Ty::Int)
}

fn bin(op: IrBin, a: E, b: E) -> E {
    let t = if op.is_compare() { Ty::Bool } else { Ty::Int };
    mk(EK::Bin(op, Box::new(a), Box::new(b)), t)
}

fn recast(e: E, t: Ty) -> E {
    mk(EK::Recast(Box::new(e)), t)
}

/// `s + k`
fn plus(s: E, k: u32) -> E {
    if k == 0 { s } else { bin(IrBin::AddInt, s, int(k as i64)) }
}

fn native(n: Native, args: Vec<E>, t: Ty) -> E {
    mk(EK::Native(n as u16, args), t)
}

fn bytes_ty() -> Ty {
    Ty::array(Ty::Num(Num::U8))
}

/// Alan tipindeki `büyükUçlu`yu ayırır: `dizi<büyükUçlu doğal16, 8>` → (`dizi<doğal16, 8>`, konumu).
fn split_big(t: &TypeExpr) -> (TypeExpr, Option<Span>) {
    match t {
        TypeExpr::Big(x, _) => ((**x).clone(), Some(Span { start: t.span().start, end: x.span().start })),
        TypeExpr::Generic(n, args, sp) if n.text == "dizi" && args.len() == 2 => {
            let (x, big) = split_big(&args[0]);
            (TypeExpr::Generic(n.clone(), vec![x, args[1].clone()], *sp), big)
        }
        _ => (t.clone(), None),
    }
}

/// Bayt dizisinde ortak: uç sırasına göre `i`. baytın sayıdaki kayması.
fn shift(i: u32, n: u32, big: bool) -> i64 {
    8 * if big { n - 1 - i } else { i } as i64
}

impl Checker {
    /// Baytlarda yeri belli tip mi: tam sayı, `bitler`, yerleşimli yapı ve bunların boyu yazılı dizisi.
    pub(crate) fn is_layout_ty(&self, t: &Ty) -> bool {
        match t {
            Ty::Struct(id) => {
                let s = &self.structs[*id as usize];
                s.layout.is_some() || s.param.as_ref().is_some_and(|p| p.has(crate::kisit::Need::Layout))
            }
            Ty::Array(_, n) => *n > 0, // öğesi `fixed_type`ta denetlendi
            t => t.is_integer() || matches!(t, Ty::Bits(..)),
        }
    }

    /// Bayt sayısı (yalnız `is_layout_ty` tiplerinde). Yapıda yazılan boydur; alanlarla eşitliği tanımda denetlenir.
    pub(crate) fn byte_size(&self, t: &Ty) -> u64 {
        match t {
            Ty::Num(n) | Ty::Bits(_, n) => n.bits() as u64 / 8,
            Ty::Struct(id) => self.structs[*id as usize].layout.as_ref().map_or(0, |l| l.size as u64),
            Ty::Array(x, n) => self.byte_size(x).saturating_mul(*n as u64),
            _ => 8,
        }
    }

    pub(crate) fn layout_info(&mut self, d: &StructDecl) -> Option<LayoutInfo> {
        let (n, sp) = d.layout?;
        if !(1..=MAX_SIZE).contains(&n) {
            self.err(bad(format!("yerleşim {n} bayt olamaz"), sp).label(format!("1 ile {MAX_SIZE} arası olmalı")));
        }
        Some(LayoutInfo { size: n.clamp(0, MAX_SIZE) as u32, big: Vec::new() })
    }

    pub(crate) fn no_generic_layout(&mut self, d: &StructDecl) {
        if let (Some(_), Some(t)) = (d.layout, d.type_params.first()) {
            self.err(
                bad("yerleşimli yapı tip parametresi alamaz", t.span)
                    .note("boyu tipe göre değişirdi; yazılan boy tek bir sayıdır")
                    .suggest("her tip için ayrı yapı yazın"),
            );
        }
    }

    /// Yerleşimli yapının alanları: tipler, uç sırası, toplam boy.
    pub(crate) fn declare_layout(&mut self, id: StructId, d: &StructDecl) {
        let size = self.structs[id as usize].layout.as_ref().unwrap().size;
        let nerr = self.errors.len();
        let (mut fields, mut fpub, mut big): (Vec<(String, Ty)>, Vec<bool>, Vec<bool>) = Default::default();
        let mut shown: Vec<(&str, u64, u64, u64)> = Vec::new(); // ad, başladığı bayt, boy, C'deki hizası
        let mut off = 0u64;
        for f in &d.fields {
            let named = f.name.text != "_";
            if named && fields.iter().any(|(n, _)| *n == f.name.text) {
                self.err(Diagnostic::error("A002", format!("'{}' alanı iki kez tanımlanmış", f.name.text), f.name.span));
                continue;
            }
            let (te, swap) = split_big(&f.ty);
            let t = self.resolve_type(&te);
            if !t.is_unknown() && !self.is_layout_ty(&t) {
                self.not_layout(&t, f.ty.span());
            }
            let t = if self.is_layout_ty(&t) { t } else { Ty::Unknown };
            if let Some(sp) = swap.filter(|_| !t.is_unknown()) {
                self.check_big(&t, sp);
            }
            if let (false, Some(x)) = (named, &f.default) {
                self.err(
                    bad("ayrılmış alana varsayılan verilemez", x.span)
                        .note("'_' yeni değerde 0'dır, adı olmadığı için yazılamaz")
                        .suggest("alana ad verin: imza: doğal16 = 0xaa55"),
                );
            }
            let n = self.byte_size(&t);
            shown.push((&f.name.text, off, n, self.c_align(&t)));
            off += n;
            fields.push(match named {
                true => (f.name.text.clone(), t),
                false => (RESERVED_FIELD.into(), self.reserved_ty(t)),
            });
            fpub.push(f.public || !named);
            big.push(swap.is_some());
        }
        if self.errors.len() == nerr {
            if !fields.iter().any(|(n, _)| field_named(n)) {
                self.err(bad(format!("'{}' en az bir adlı alan ister", d.name.text), d.name.span));
            } else if off != size as u64 && (1..=MAX_SIZE).contains(&d.layout.unwrap().0) {
                self.wrong_size(d, &shown, off, size as u64);
            }
        }
        for m in d.methods.iter().filter(|m| RESERVED.contains(&m.name.text.as_str())) {
            self.err(
                Diagnostic::error(
                    "A002",
                    format!("'{}' her yerleşimli yapıda hazır gelir; yeniden tanımlanamaz", m.name.text),
                    m.name.span,
                )
                .suggest("yönteme başka bir ad verin"),
            );
        }
        let st = &mut self.structs[id as usize];
        (st.fields, st.field_public) = (fields, fpub);
        st.layout = Some(LayoutInfo { size, big });
    }

    /// Ayrılmış alan yalnız saklanır: tam sayı ya da baytlar olarak tutulur.
    fn reserved_ty(&self, t: Ty) -> Ty {
        match t {
            Ty::Bits(_, n) => Ty::Num(n),
            Ty::Struct(_) | Ty::Array(..) => Ty::fixed(Ty::Num(Num::U8), self.byte_size(&t).min(MAX_SIZE as u64) as u32),
            t => t,
        }
    }

    fn wrong_size(&mut self, d: &StructDecl, shown: &[(&str, u64, u64, u64)], sum: u64, size: u64) {
        let list: Vec<String> = shown.iter().map(|(n, o, ..)| format!("{n}: {o}")).collect();
        let mut e = bad(format!("'{}' alanları {sum} bayt tutuyor, {size} yazıldı", d.name.text), d.layout.unwrap().1)
            .note(format!("alanların başladığı bayt: {}", list.join(", ")));
        // C derleyicisi alanı kendi boyuna hizalar; yazılan boy o düzeninkiyse eksik olan bu boşluklardır.
        let (mut at, mut widest, mut gaps) = (0u64, 1u64, Vec::new());
        let mut prev = "";
        for (n, _, b, a) in shown {
            let next = at.div_ceil(*a) * a;
            if next > at {
                gaps.push((prev, next - at));
            }
            (at, widest, prev) = (next + b, widest.max(*a), n);
        }
        let total = at.div_ceil(widest) * widest;
        if total > at {
            gaps.push((prev, total - at));
        }
        if total == size && sum < size {
            let fill = |n: u64| match n {
                1 => "_: bayt".to_string(),
                2 => "_: doğal16".to_string(),
                4 => "_: doğal32".to_string(),
                n => format!("_: dizi<bayt, {n}>"),
            };
            let list: Vec<String> = gaps.iter().map(|(n, k)| format!("'{n}' alanından sonra {}", fill(*k))).collect();
            e = e.note("C'nin hizalamak için bıraktığı boşluk burada alan olarak yazılır").suggest(list.join("; "));
        } else if sum < size {
            e = e.suggest(format!("eksik alanı ekleyin; yer ayrılmışsa: _: dizi<bayt, {}>", size - sum));
        } else {
            e = e.suggest(format!("{} bayt fazla: bir alan geniş yazılmış ya da boy yanlış", sum - size));
        }
        self.err(e);
    }

    /// Alanın C'deki hizası (yalnız öneri için).
    fn c_align(&self, t: &Ty) -> u64 {
        match t {
            Ty::Array(x, _) => self.c_align(x),
            Ty::Struct(_) | Ty::Unknown => 1,
            t => self.byte_size(t),
        }
    }

    fn not_layout(&mut self, t: &Ty, sp: Span) {
        let tn = self.tn(t);
        let d = bad(format!("'{tn}' yerleşimli yapının alanı olamaz"), sp).note(
            "alan tam sayı, 'bitler', yerleşimli yapı ya da bunların boyu yazılı dizisidir: her bayt dizilimi geçerli bir değer olmalı",
        );
        let d = match t {
            Ty::Bool => d.suggest("bir baytsa: bayt (0: yanlış); bir bitse 'bitler' tipinde mantık alanı"),
            Ty::Str => d.suggest("metnin baytlarını yazın: dizi<bayt, 16>"),
            Ty::Array(x, 0) => {
                let x = self.tn(x);
                d.suggest(format!("öğe sayısını yazın: dizi<{x}, 16>"))
            }
            Ty::Struct(id) => {
                let n = self.structs[*id as usize].name.clone();
                d.suggest(format!("'{n}' yapısının da yerleşimini yazın: yapı {n} yerleşim 16"))
            }
            Ty::Float => d.suggest("bitlerini tutan sayıyı yazın: doğal64"),
            _ => d,
        };
        self.err(d);
    }

    fn check_big(&mut self, t: &Ty, sp: Span) {
        let mut x = t;
        while let Ty::Array(y, _) = x {
            x = y;
        }
        let n = self.tn(x);
        let d = bad(format!("'büyükUçlu' '{n}' önüne yazılamaz"), sp);
        let d = match x {
            Ty::Struct(_) => d.note("uç sırası sayının özelliğidir").suggest(format!("'{n}' içindeki alanlara yazın")),
            _ if self.byte_size(x) > 1 => return,
            _ => d.note("tek baytın uç sırası olmaz").fix(sp, ""),
        };
        self.err(d);
    }

    /// Bu dosyanın göremediği alanı olan ilk tip (iç tipler dahil).
    fn closed_part(&self, t: &Ty, seen: &mut Vec<StructId>) -> Option<StructId> {
        match t {
            Ty::Array(x, _) => self.closed_part(x, seen),
            Ty::Struct(id) | Ty::Bits(id, _) if !seen.contains(id) => {
                seen.push(*id);
                let st = &self.structs[*id as usize];
                if st.field_public.iter().any(|p| !p) && self.member_hidden(st.module, false) {
                    return Some(*id);
                }
                st.fields.iter().find_map(|(_, f)| self.closed_part(f, seen))
            }
            _ => None,
        }
    }

    /// Gizli alan baytlarla (ya da sayıyla) okunur ya da kurulurdu: göremeyen modülde alışveriş kapalıdır (5.5).
    pub(crate) fn data_open(&mut self, t: &Ty, what: &str, sp: Span) -> bool {
        let Some(id) = self.closed_part(t, &mut Vec::new()) else { return true };
        let st = &self.structs[id as usize];
        let (n, mn, bits) = (st.name.clone(), self.modules[st.module as usize].name.clone(), st.bits.is_some());
        self.err(
            Diagnostic::error(
                "A006",
                format!("'{n}' {} gizli alanları var; '{what}' başka dosyada kullanılamaz", if bits { "tipinin" } else { "yapısının" }),
                sp,
            )
            .note("gizli alan sayının bitleriyle ya da baytlarla okunur ya da değiştirilirdi")
            .suggest(format!("{mn} içinde açık bir işlev tanımlayın ya da her alanı 'açık' yapın")),
        );
        false
    }

    /// Ad (yerel değişkenle gölgelenmemiş) `bitler` ya da yerleşimli yapı mı?
    pub(crate) fn data_type_name(&mut self, e: &Expr) -> Option<StructId> {
        match self.type_path_item(e) {
            Some(Item::Struct(id)) if self.structs[id as usize].bits.is_some() || self.structs[id as usize].layout.is_some() => Some(id),
            _ => None,
        }
    }

    /// `Tip.boy`; başka ad tanıdır.
    pub(crate) fn data_member(&mut self, id: StructId, name: &Name, sp: Span) -> E {
        let t = self.struct_ty(id);
        if name.text == "boy" {
            return E { kind: EK::Int(self.byte_size(&t) as i64), ty: Ty::Int, span: sp };
        }
        let st = &self.structs[id as usize];
        let (tn, bits) = (st.name.clone(), st.bits.is_some());
        let method = st.methods.iter().any(|(n, _)| *n == name.text);
        let own = method || st.fields.iter().any(|(n, _)| *n == name.text);
        let d = Diagnostic::error("T030", format!("'{tn}' tipinin '{}' üyesi yok", name.text), name.span);
        let d = match name.text.as_str() {
            _ if own => {
                let call = if method { "()" } else { "" };
                d.note("alan ve yöntem tipten değil değerden okunur").suggest(format!("değişken b = {tn}.yeni(); b.{}{call}", name.text))
            }
            "yeni" => d.note("'yeni' çağrılır").suggest(format!("{tn}.yeni()")),
            "baytlardan" => d.note("'baytlardan' çağrılır").suggest(format!("{tn}.baytlardan(veri)")),
            "sayıdan" if bits => d.note("'sayıdan' çağrılır").suggest(format!("{tn}.sayıdan(n)")),
            _ if bits => d.note(format!("tipte bulunanlar: {tn}.yeni(), {tn}.sayıdan(n), {tn}.baytlardan(veri), {tn}.boy")),
            _ => d.note(format!("tipte bulunanlar: {tn}.yeni(), {tn}.baytlardan(veri, sıra), {tn}.boy")),
        };
        self.err(d);
        E { kind: EK::Nil, ty: Ty::Unknown, span: sp }
    }

    /// `Tip.yeni()`, `Tip.baytlardan(veri, sıra)`, `Tip.sayıdan(n)`; tanınmayan adda `None`.
    pub(crate) fn data_static(&mut self, id: StructId, name: &Name, args: &[Arg], sp: Span) -> Option<E> {
        let t = self.struct_ty(id);
        let nil = E { kind: EK::Nil, ty: Ty::Unknown, span: sp };
        match name.text.as_str() {
            "yeni" => {
                self.check_args("yeni", &[], &[], args, sp);
                if !self.data_open(&t, "yeni", name.span) {
                    return Some(nil);
                }
                Some(self.fresh(&t, sp, &mut Vec::new()).unwrap_or(nil))
            }
            "baytlardan" => Some(self.from_bytes(&t, name, args, sp).unwrap_or(nil)),
            "sayıdan" if matches!(t, Ty::Bits(..)) => Some(self.bits_from_number(id, name, args, sp)),
            _ => None,
        }
    }

    /// Yerleşimi yazılmamış yapıda baytlarla ilgili ad: `T.yeni()`, `T.boy`, `x.baytlar()`.
    pub(crate) fn needs_layout(&mut self, id: StructId, name: &Name, sp: Span) -> Option<E> {
        let st = &self.structs[id as usize];
        if !RESERVED.contains(&name.text.as_str()) || st.bits.is_some() || st.layout.is_some() || id == HATA_STRUCT {
            return None;
        }
        // `küme([1]).boy()`: sorulan bayt sayısı değil, uzunluktur.
        if name.text == "boy" && st.methods.iter().any(|m| m.0 == "uzunluk") {
            return None;
        }
        let n = st.name.clone();
        self.err(
            Diagnostic::error("T067", format!("'{n}' yapısında '{}' yok", name.text), name.span)
                .note("yalnız yerleşimi yazılmış yapının baytlardaki yeri bellidir")
                .suggest(format!("bütün alanları baytlara yazılabiliyorsa boyunu yazın: yapı {n} yerleşim 16")),
        );
        Some(E { kind: EK::Nil, ty: Ty::Unknown, span: sp })
    }

    /// `Nokta.yeni()`: tip yolu, yerleşimi yazılmamış yapı.
    pub(crate) fn plain_struct_member(&mut self, obj: &Expr, name: &Name, sp: Span) -> Option<E> {
        if !RESERVED.contains(&name.text.as_str()) {
            return None;
        }
        match self.type_path_item(obj) {
            Some(Item::Struct(id)) => self.needs_layout(id, name, sp),
            _ => None,
        }
    }

    /// Varsayılanı olan alan onu, ötekiler ve ayrılmışlar 0'ı alır. `None`: tip kendini içeriyor (T111).
    fn fresh(&mut self, t: &Ty, sp: Span, path: &mut Vec<StructId>) -> Option<E> {
        Some(match t {
            Ty::Struct(id) | Ty::Bits(id, _) => {
                if path.contains(id) {
                    return None;
                }
                path.push(*id);
                self.ensure_struct_defaults(*id, sp);
                let st = self.structs[*id as usize].clone();
                let mut vals = Vec::new();
                for (i, (_, ft)) in st.fields.iter().enumerate() {
                    vals.push(match st.defaults.get(i).cloned().flatten() {
                        Some(d) => self.adopt_locals(d),
                        None => self.fresh(ft, sp, path)?,
                    });
                }
                path.pop();
                match t {
                    Ty::Bits(..) => self.bits_new(*id, vals, sp),
                    _ => E { kind: EK::NewStruct(*id, vals), ty: t.clone(), span: sp },
                }
            }
            Ty::Array(x, n) => {
                let v = self.fresh(x, sp, path)?;
                let f = self.prelude_generic("_doldur", vec![(**x).clone()], sp)?;
                E { kind: EK::Call(f, vec![v, E { span: sp, ..int(*n as i64) }]), ty: t.clone(), span: sp }
            }
            Ty::Bool => E { kind: EK::Bool(false), ty: Ty::Bool, span: sp },
            Ty::Unknown => return None,
            t => E { kind: EK::Int(0), ty: t.clone(), span: sp },
        })
    }

    /// Ayrılmış alanın kurucudaki değeri.
    pub(crate) fn reserved_value(&mut self, t: &Ty, sp: Span) -> E {
        self.fresh(t, sp, &mut Vec::new()).unwrap_or(E { kind: EK::Nil, ty: Ty::Unknown, span: sp })
    }

    /// `x.baytlar()`; alıcı baytlarda yeri belli bir tip değilse geri verilir.
    pub(crate) fn to_bytes(&mut self, o: E, name: &Name, args: &[Arg], sp: Span) -> Result<E, E> {
        let known = match &o.ty {
            Ty::Struct(id) => self.structs[*id as usize].layout.is_some(),
            t => matches!(t, Ty::Bits(..)),
        };
        if name.text != "baytlar" || !known {
            return Err(o);
        }
        self.check_args("baytlar", &[], &[], args, sp);
        if !self.data_open(&o.ty, "baytlar", name.span) {
            return Ok(E { kind: EK::Nil, ty: Ty::Unknown, span: sp });
        }
        let f = self.layout_fn(LayFn::Bytes, &o.ty, false);
        Ok(E { kind: EK::Call(f, vec![o]), ty: bytes_ty(), span: sp })
    }

    fn from_bytes(&mut self, t: &Ty, name: &Name, args: &[Arg], sp: Span) -> Option<E> {
        let open = self.data_open(t, "baytlardan", name.span);
        if !(1..=2).contains(&args.len()) || args.iter().any(|x| x.name.is_some() || x.inout.is_some()) {
            // Yanlış çağrı: tanıyı ortak yol verir.
            let params = [bytes_ty(), Ty::Int];
            self.check_args("baytlardan", &[], &params[..args.len().clamp(1, 2)], args, sp);
            return None;
        }
        let mut a = Vec::new();
        self.slice_ok = true;
        let v = self.expr(&args[0].value, Some(&bytes_ty()));
        let slice = (crate::dilim::is_slice(&v.ty) && v.ty != Ty::Unknown).then(|| v.clone());
        a.push(self.byte_source(v, args[0].value.span));
        a.push(match args.get(1) {
            None => E { span: sp, ..int(0) },
            Some(x) => {
                let s = self.expr(&x.value, None);
                match s.ty {
                    // Dosyadan okunan `doğal64` uzaklık da olur; 2⁶³ ve üstü eksi görünür: `yok`.
                    Ty::Num(Num::U64) => E { span: s.span, ..recast(s, Ty::Int) },
                    _ => self.coerce(s, &Ty::Int, x.value.span),
                }
            }
        });
        if !open || a.iter().any(|x| x.ty.is_unknown()) {
            return None;
        }
        if let Some(d) = slice {
            let size = self.byte_size(t);
            let s = a.pop().unwrap();
            let (arr, at) = self.slice_bytes_at(d, s, size);
            a = vec![arr, at];
        }
        let f = self.layout_fn(LayFn::From, t, false);
        Some(E { kind: EK::Call(f, a), ty: Ty::optional(t.clone()), span: sp })
    }

    /// Yalnız okunan bayt dizisi: boyu yazılı olan da olur.
    fn byte_source(&mut self, v: E, sp: Span) -> E {
        match &v.ty {
            Ty::Array(t, n) if *n > 0 && **t == Ty::Num(Num::U8) => E { ty: bytes_ty(), ..v },
            _ => self.coerce(v, &bytes_ty(), sp),
        }
    }

    // ---- üretilen işlevler ----

    /// `big`: öğeler büyük uçlu (yalnız sayı, `bitler` ve onların dizisinde).
    fn layout_fn(&mut self, what: LayFn, t: &Ty, big: bool) -> FuncId {
        let key = (what, t.clone(), big);
        if let Some(&f) = self.layout_fns.get(&key) {
            return f;
        }
        let (bytes, tn) = (bytes_ty(), self.tn(t));
        let (name, params, inout, ret) = match what {
            LayFn::Pack => ("baytlar", vec![t.clone(), bytes], vec![false, true], Ty::Nil),
            LayFn::Unpack => ("baytlardan", vec![bytes, Ty::Int], vec![false, false], t.clone()),
            LayFn::Bytes => ("baytlar", vec![t.clone()], vec![false], bytes),
            LayFn::From => ("baytlardan", vec![bytes, Ty::Int], vec![false, false], Ty::optional(t.clone())),
        };
        let name = format!("{tn}.{name}");
        let fid = self.add_layout_sig(name.clone(), params.clone(), inout, ret.clone());
        self.layout_fns.insert(key, fid);
        // Yereller: parametreler, sonra gövdenin üç geçicisi.
        let n = params.len() as u32;
        let (x, y) = (n, n + 1);
        let body = match what {
            LayFn::Pack => self.pack_body(t, big, x),
            LayFn::Unpack => self.unpack_body(t, big, x, y),
            LayFn::Bytes => {
                let b = bytes_ty();
                let mut out = vec![S::Let(x, mk(EK::Array(vec![]), b.clone()))];
                self.pack(local(0, t), t, big, local(x, &b), &mut out);
                out.push(S::Return(Some(local(x, &b))));
                out
            }
            LayFn::From => {
                let (v, s) = (local(0, &bytes_ty()), local(1, &Ty::Int));
                let len = native(Native::DiziUzunluk, vec![v.clone()], Ty::Int);
                let last = bin(IrBin::SubInt, len, int(self.byte_size(t) as i64));
                let out =
                    mk(EK::Or(Box::new(bin(IrBin::LtInt, s.clone(), int(0))), Box::new(bin(IrBin::GtInt, s.clone(), last))), Ty::Bool);
                let val = self.unpack(t, big, v, s);
                let val = self.coerce(val, &ret, SP);
                vec![S::If(vec![(out, vec![S::Return(Some(mk(EK::Nil, ret.clone())))])], None), S::Return(Some(val))]
            }
        };
        self.set_layout_fn(fid, name, n, n + 3, body, ret);
        fid
    }

    /// `x`in baytlarını `v`ye ekleyen deyimler. `x` yan etkisiz okunabilir.
    fn pack(&mut self, x: E, t: &Ty, big: bool, v: E, out: &mut Vec<S>) {
        let add = |b: E| S::Expr(native(Native::DiziEkle, vec![v.clone(), b], Ty::Nil));
        match t {
            Ty::Struct(_) | Ty::Array(..) => {
                if matches!(t, Ty::Array(x, _) if **x == Ty::Num(Num::U8)) {
                    let x = E { ty: bytes_ty(), ..x };
                    out.push(S::Expr(native(Native::DiziEkleHepsi, vec![v, x], Ty::Nil)));
                } else {
                    let f = self.layout_fn(LayFn::Pack, t, big);
                    out.push(S::Expr(mk(EK::Call(f, vec![x, v]), Ty::Nil)));
                }
            }
            _ => {
                let n = self.byte_size(t) as u32;
                for i in 0..n {
                    let e = if *t == Ty::Int { x.clone() } else { recast(x.clone(), Ty::Int) };
                    let e = match shift(i, n, big) {
                        0 => e,
                        k => bin(IrBin::Shr, e, int(k)),
                    };
                    out.push(add(if n == 1 && *t == Ty::Num(Num::U8) { x.clone() } else { mk(EK::Cut(Box::new(e)), Ty::Num(Num::U8)) }));
                }
            }
        }
    }

    fn pack_body(&mut self, t: &Ty, big: bool, i: LocalId) -> Vec<S> {
        let (x, v) = (local(0, t), local(1, &bytes_ty()));
        let mut out = Vec::new();
        match t {
            Ty::Struct(id) => {
                let st = &self.structs[*id as usize];
                let (fields, bigs) = (st.fields.clone(), st.layout.as_ref().unwrap().big.clone());
                for (k, ((_, ft), b)) in fields.iter().zip(bigs).enumerate() {
                    let f = mk(EK::Field(Box::new(x.clone()), k as u32), ft.clone());
                    self.pack(f, ft, b, v.clone(), &mut out);
                }
            }
            Ty::Array(e, n) => {
                let at = mk(EK::Index(Box::new(x), Box::new(local(i, &Ty::Int)), IndexKind::Array), (**e).clone());
                let mut body = Vec::new();
                self.pack(at, e, big, v, &mut body);
                out.push(S::ForRange { var: i, lo: int(0), hi: int(*n as i64), inclusive: false, body });
            }
            _ => unreachable!("iç hata: yerleşim işlevinin tipi"),
        }
        out
    }

    /// `v[s]`den başlayan değer; `v` ve `s` yan etkisiz okunabilir.
    fn unpack(&mut self, t: &Ty, big: bool, v: E, s: E) -> E {
        match t {
            Ty::Struct(_) => mk(EK::Call(self.layout_fn(LayFn::Unpack, t, big), vec![v, s]), t.clone()),
            Ty::Array(x, n) if **x == Ty::Num(Num::U8) => {
                let end = plus(s.clone(), *n);
                E { ty: t.clone(), ..native(Native::DiziDilim, vec![v, s, end], bytes_ty()) }
            }
            Ty::Array(..) => mk(EK::Call(self.layout_fn(LayFn::Unpack, t, big), vec![v, s]), t.clone()),
            _ => {
                let n = self.byte_size(t) as u32;
                let mut all: Option<E> = None;
                for i in 0..n {
                    let b = mk(EK::Index(Box::new(v.clone()), Box::new(plus(s.clone(), i)), IndexKind::Array), Ty::Num(Num::U8));
                    let b = recast(b, Ty::Int);
                    let b = match shift(i, n, big) {
                        0 => b,
                        k => bin(IrBin::ShlW, b, int(k)),
                    };
                    all = Some(match all {
                        Some(a) => bin(IrBin::BitOr, a, b),
                        None => b,
                    });
                }
                let e = all.unwrap();
                match t {
                    Ty::Int => e,
                    Ty::Num(k) if k.signed() => mk(EK::Cut(Box::new(e)), t.clone()),
                    t => recast(e, t.clone()),
                }
            }
        }
    }

    fn unpack_body(&mut self, t: &Ty, big: bool, i: LocalId, d: LocalId) -> Vec<S> {
        let (v, s) = (local(0, &bytes_ty()), local(1, &Ty::Int));
        match t {
            Ty::Struct(id) => {
                let st = &self.structs[*id as usize];
                let (fields, bigs) = (st.fields.clone(), st.layout.as_ref().unwrap().big.clone());
                let (mut vals, mut off) = (Vec::new(), 0u32);
                for ((_, ft), b) in fields.iter().zip(bigs) {
                    vals.push(self.unpack(ft, b, v.clone(), plus(s.clone(), off)));
                    off += self.byte_size(ft) as u32;
                }
                vec![S::Return(Some(mk(EK::NewStruct(*id, vals), t.clone())))]
            }
            Ty::Array(x, n) => {
                // Olağan dizi olarak kurulur; boyu yazılı tipte `ekle` yoktur.
                let at = Ty::array((**x).clone());
                let step = bin(IrBin::MulInt, local(i, &Ty::Int), int(self.byte_size(x) as i64));
                let item = self.unpack(x, big, v, local(d + 1, &Ty::Int));
                let body =
                    vec![S::Let(d + 1, bin(IrBin::AddInt, s, step)), S::Expr(native(Native::DiziEkle, vec![local(d, &at), item], Ty::Nil))];
                vec![
                    S::Let(d, mk(EK::Array(vec![]), at.clone())),
                    S::ForRange { var: i, lo: int(0), hi: int(*n as i64), inclusive: false, body },
                    S::Return(Some(E { ty: t.clone(), ..local(d, &at) })),
                ]
            }
            _ => unreachable!("iç hata: yerleşim işlevinin tipi"),
        }
    }
}
