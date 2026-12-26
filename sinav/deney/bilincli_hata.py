#!/usr/bin/env python3
"""Testlerin gücü: derleyicinin bir bölümüne bilerek hata konur, kaçı yakalanıyor sayılır.

  python3 sinav/deney/bilincli_hata.py bitler 60 <tohum>     # küme, hata sayısı
  KALAN=<önceki çıktı> …                                     # yalnız o koşuda yaşayanlar (test eklendikten sonra)
  ATLA=60 … bitler 120 <aynı tohum>                           # ilk 60'ı denenmiş turun devamı

Her işçi (IS, varsayılan 2) depoyu target/mut/<n>'e kopyalar; asıl kaynağa dokunulmaz. Hatasız kopya bütün sınamaları
geçmezse durur. "YAŞADI": ya test eksik ya da değişiklik davranışı değiştirmiyor; elle bakılır.
"""

import os
import queue
import random
import re
import shutil
import signal
import subprocess
import sys
import threading
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
HIZLI = {"LTO": "off", "CODEGEN_UNITS": "64", "OPT_LEVEL": "1"}
# Küme: (dosya, işlevin ilk satırı ya da None: dosyanın tümü), test deseni, rastgele sınamalar.
KUMELER = {
    # QEMU ister; bozuk çekirdek yalnız kendi sanal makinesini durdurur.
    "cekirdek": (
        [("src/yerel/cekirdek.rs", None), ("standart/ekran.ent", None)],
        ["cekirdek*.ent"],
        ["cekirdek_sina.py --ekran {n}", "cekirdek_sina.py testler/cekirdek", "cekirdek_sina.py testler/m"],
    ),
    "bicim": ([("src/bicimleyici.rs", None)], [], ["birim bicimleyici", "bicim_bulanik.py 400 {n}"]),
    "kisa": (
        [("src/cozumleyici.rs", "fn at_short_fn("), ("src/cozumleyici.rs", "fn short_fn("), ("src/bicimleyici.rs", "ExprKind::Lambda(d) if d.short")]
        + [("src/denetci.rs", f"fn {f}(") for f in "late_short_fns bind_short short_fn short_ret mentions".split()],
        ["kisa_fonksiyon*.ent"],
        ["kisa_bulanik.py 300 {n}", "birim bicimleyici"],
    ),
    "kosul": (
        [("src/cozumleyici.rs", f"fn {f}(") for f in "choice_if choice_end skip_choice after_newlines if_give choice_next give match_give".split()]
        + [("src/denetci.rs", "fn choice("), ("src/denetci.rs", "fn gives_mut"), ("src/denetci.rs", "} else if def.is_none() && !bad_pattern && !sty")],
        ["*kosul_deger*.ent"],
        ["sira_bulanik.py 200 {n}", "tip_bulanik.py 300 {n}"],
    ),
    # Dosya silen test eklenmez: bozuk derleyici kutusuz koşar.
    "sahiplik": (
        [("src/sahiplik.rs", None), ("src/cozumleyici.rs", "fn at_unique("), ("src/cozumleyici.rs", "fn at_move(")],
        ["*kopyasiz.ent", "modul_dosya_acik_hata.ent"],
        ["sahiplik_bulanik.py 3000 {n}"],
    ),
    "bitler": (
        [
            ("src/bitler.rs", None),
            ("src/yerel/dar.rs", "pub fn fit_bits"),
            ("src/yerel/metin.rs", "Ty::Bits(s, _) => {"),
            ("src/vm.rs", "RtTy::Bits(s) => {"),
            ("src/kopya_uyarisi.rs", "fn bit_write"),
        ],
        ["bitler*.ent", "modul*bitler.ent"],
        ["bitler_bulanik.py 150 {n}"],
    ),
    "sabit_dizi": (
        [("src/sabit_dizi.rs", None), ("src/denetci.rs", "fn literal_hint"), ("src/denetci.rs", "fn wide_index")],
        ["sabit_dizi*.ent", "sira_dogal64.ent"],
        ["tip_bulanik.py 300 {n}"],
    ),
    "ozet": ([("standart/ozet.ent", None)], ["modul_ozet.ent"], ["ozet_bulanik.py 700 {n}"]),
    "sifre": ([("standart/sifre.ent", None)], ["modul_sifre*.ent"], ["sifre_bulanik.py 300 {n}"]),
    # Güvenli bağlantı (öneri 020).
    "aes": ([("standart/ic/aes.ent", None)], [], ["guvenli_bulanik.py 300 {n}"]),
    "x25519": ([("standart/ic/x25519.ent", None)], [], ["guvenli_bulanik.py 400 {n}"]),
    "imza": ([("standart/ic/imza.ent", None)], [], ["guvenli_bulanik.py 800 {n}"]),
    "sertifika": ([("standart/ic/sertifika.ent", None)], [], ["cargo tls", "oyalama.py", "sertifika_bulanik.py 200 {n}"]),
    "tls": ([("standart/ic/tls.ent", None)], [], ["cargo tls", "oyalama.py", "tls_bulanik.py 400 {n}"]),
    "sikistirma": ([("standart/sikistirma.ent", None)], ["modul_sikistirma*.ent"], ["sikistirma_bulanik.py 600 {n}"]),
    "istek": ([("standart/istek.ent", None)], ["modul_istek*.ent"], ["cargo baglanti", "istek_bulanik.py 1000 {n}"]),
    "baglanti": ([("standart/baglanti.ent", None)], ["modul_istek.ent", "modul_baglanti*.ent"], ["cargo baglanti", "oyalama.py", "baglanti_bulanik.py 600 {n}", "istek_bulanik.py 200 {n}"]),
    "soket": (
        [("src/yerel/soket.rs", None), ("src/kutuphane/soket.rs", None)],
        ["modul_istek.ent"],
        ["istek_bulanik.py 500 {n}", "baglanti_bulanik.py 200 {n}"],
    ),
    "yazmac": (
        [("src/yerel/yazmac.rs", None), ("src/yerel/dar.rs", "pub fn rotation")],
        ["dar_sayi*.ent", "bit_dondur_sabit.ent", "ozetler.ent"],
        ["birim rastgele_atamalar", "yerel_bulanik.py 200 {n}", "tip_bulanik.py 300 {n}"],
    ),
    "bul": (
        [
            ("src/arama.rs", None),
            ("src/kutuphane/uygulama.rs", "fn found"),
            ("src/yerel/dizi.rs", "fn item_index"),
            ("src/yerel/dizi.rs", "fn search_into"),
            ("src/yerel/yontem.rs", "fn found_at"),
        ],
        ["bul_*.ent", "metin.ent"],
        ["yerel_bulanik.py 100 {n}"],
    ),
    "kisit": (
        [("src/kisit.rs", None), ("src/yerel/cesit.rs", "fn coalesce_into")],
        ["kisit*.ent", "hata_genel.ent", "genel*.ent", "yoksa_zinciri.ent"],
        ["kisit_bulanik.py 60 {n}"],
    ),
    "yerlesim": (
        [
            ("src/yerlesim.rs", None),
            ("src/yerel/metin.rs", "fn skip_zero"),
            ("src/yerel/metin.rs", "Ty::Struct(st) => {"),
            ("src/vm.rs", "fn is_zero"),
        ],
        ["yerlesim*.ent", "modul*yerlesim.ent", "sayfa_tablosu.ent"],
        ["yerlesim_bulanik.py 150 {n}"],
    ),
    "dilim": (
        [
            ("src/dilim.rs", None),
            ("src/denetci.rs", "fn for_slice"),
            ("src/uretici.rs", "fn slice_cut"),
            ("src/yerel/dizi.rs", "fn slice_at"),
            ("src/yerel/dizi.rs", "fn slice_native"),
            ("src/vm.rs", "Op::SliceAt { a, b, c } => {"),
            ("src/vm.rs", "Op::SliceCut { a, b } => {"),
        ],
        ["dilim*.ent", "panik_dilim*.ent"],
        ["dilim_bulanik.py 1000 {n}"],
    ),
    "bellek": (
        [
            ("src/guvensiz.rs", None),
            ("src/cozumleyici.rs", "fn at_unsafe_fn"),
            ("src/cozumleyici.rs", "fn at_claim"),
            ("src/cozumleyici.rs", "fn claim"),
            ("src/cozumleyici.rs", "fn memory"),
            ("src/yerel/dizi.rs", "pub fn memory_let"),
            ("src/yerel/dosya.rs", "fn map_file_body"),
        ],
        ["guvensiz*.ent", "bellek/*.ent"],
        ["bellek_bulanik.py 300 {n}"],
    ),
    "aygit": (
        [("src/aygit.rs", None), ("src/yerel/aygit.rs", None)],
        ["aygit*.ent", "bellek/*aygit*.ent", "modul_gizli_yerlesim.ent"],
        ["aygit_bulanik.py 200 {n}"],
    ),
    "yabanci": ([("src/yabanci.rs", None)], ["*yabanci*.ent"], []),
    # Bozulan kod dosya siler: diskte çalışan sınaması yalnız kendi kapalı kutusunda koşar; desenlere diske dokunan .ent eklenmez.
    "veritabani": ([("standart/veritabani.ent", None)], [], ["veritabani_bulanik.py 25 {n}", "veritabani_bulanik.py 60 {n}"]),
    "dosya": (
        [("src/yerel/klasor.rs", None), ("src/kutuphane/klasor.rs", None), ("standart/dosya.ent", None)],
        ["modul_dosya*.ent"],
        ["dosya_bulanik.py 1200 {n}", "dosya_bulanik.py --tursuz 400 {n}", "dosya_bulanik.py --yaris 4 {n}"],
    ),
    "acik_dosya": (
        [
            ("src/yerel/acik_dosya.rs", None),
            ("src/kutuphane/acik_dosya.rs", None),
            ("src/tutamac.rs", None),
            ("src/denetci.rs", "fn leave_action"),
        ],
        ["modul_dosya*.ent", "gorev*.ent", "görev*.ent"],
        ["dosya_bulanik.py 1200 {n}", "dosya_bulanik.py --tursuz 400 {n}"],
    ),
    # Yapıyı veriye çevirme (öneri 022).
    "json": ([("standart/json.ent", None)], ["modul_json*.ent", "json_*.ent", "gerileme_b19_json_sayi.ent"], ["kayit_bulanik.py 60 {n}"]),
    "kayit": (
        [("src/kayit.rs", None), ("standart/ic/kayit.ent", None)],
        ["modul_json_kayit*.ent", "kayit*.ent", "kisit*.ent"],
        ["kayit_bulanik.py 60 {n}"],
    ),
    "ikili": ([("standart/ic/ikili.ent", None)], ["panik_kayit_derin.ent"], ["kayit_bulanik.py --ikili 60 {n}", "veritabani_bulanik.py 25 {n}"]),
    "csv": ([("standart/csv.ent", None)], ["modul_csv*.ent", "panik_csv*.ent", "kayit_tarih.ent"], ["csv_bulanik.py 4000 {n}", "csv_bulanik.py --tipli 25 {n}"]),
    "turkce": ([("standart/turkce.ent", None)], ["modul_turkce.ent"], ["turkce_bulanik.py 20000 {n}"]),
    "desen": ([("standart/desen.ent", None)], ["modul_desen*.ent"], ["desen_bulanik.py 2500 {n}", "desen_bulanik.py --harfler"]),
}
DEGISIM = [
    (r" < ", " <= "), (r" <= ", " < "), (r" > ", " >= "), (r" >= ", " > "), (r" == ", " != "), (r" != ", " == "),
    (r" && ", " || "), (r" \|\| ", " && "), (r" \+ ", " - "), (r" - ", " + "), (r"(?<=[(\s])!(?=[a-z(])", ""),
    (r"Cc::E\b", "Cc::Ne"), (r"Cc::A\b", "Cc::Ae"), (r"\b63\b", "64"), (r"\b64\b", "63"), (r"\b1\b", "2"), (r"\b0\b", "1"),
    (r"\btrue\b", "false"), (r"\bfalse\b", "true"), (r"IrBin::Shr\b", "IrBin::Shl"), (r"IrBin::ShlW\b", "IrBin::Shl"),
    (r"IrBin::BitOr\b", "IrBin::BitXor"), (r"Bit::Shr\b", "Bit::Shl"), (r"\.any\(", ".all("), (r"\.all\(", ".any("),
    (r"Ty::Int\b", "Ty::Bool"), (r"is_none\(\)", "is_some()"), (r"is_some\(\)", "is_none()"),
    (r"^(\s+)(self\.pin_indices|self\.mark_borrow_use|self\.args_positional|self\.ensure_struct_defaults)\(.*;$", r"\1"),
    (r" ve ", " veya "), (r" veya ", " ve "), (r"\bdeğil (?=[a-zçğıöşü])", ""), (r"\bdoğru\b", "yanlış"), (r"\byanlış\b", "doğru"),
]  # fmt: skip


def bolge(dosya, bas):
    satir = (KOK / dosya).read_text().split("\n")
    if bas is None:
        return dosya, 0, len(satir)
    i = next(k for k, s in enumerate(satir) if bas in s)
    girinti = re.match(r" *", satir[i])[0]
    return dosya, i, next(k for k in range(i + 1, len(satir)) if satir[k].startswith(girinti + "}")) + 1


def adaylar(bolgeler):
    for dosya, bas, son in (bolge(*b) for b in bolgeler):
        for i, s in list(enumerate((KOK / dosya).read_text().split("\n")))[bas:son]:
            if s.strip().startswith(("//", "use ", "#")):
                continue
            for desen, yeni in DEGISIM:
                for m in re.finditer(desen, s):
                    if s[: m.start()].count('"') % 2 == 0:
                        yield dosya, i, s, s[: m.start()] + m.expand(yeni) + s[m.end() :]


def kos(komut, d, sure, **env):
    # Kendi öbeğinde koşar: bozuk program sonsuz döngüye girince yalnız onu başlatan betik değil, kendisi de durdurulur.
    with subprocess.Popen(
        komut, cwd=d, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, errors="replace", env={**os.environ, **env}, start_new_session=True
    ) as p:
        try:
            cikti, hata = p.communicate(timeout=sure)
            return p.returncode, cikti, hata
        except subprocess.TimeoutExpired:
            return 124, "", "süre doldu"
        finally:
            try:
                os.killpg(p.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass


def derle(d):
    env = {f"CARGO_PROFILE_RELEASE_{k}": v for k, v in HIZLI.items()}
    return kos(["nice", "cargo", "build", "--release", "-j", "2"], d, 400, CARGO_INCREMENTAL="1", CARGO_TARGET_DIR=str(d / "target"), **env)


def ham(d, e, t):
    """testler/bellek: yalnız yerelde koşan program, tests/bellek.rs'in yaptığı gibi. Dönen: beklenen sonuç mu."""
    al = lambda im: [s.split(im, 1)[1] for s in (d / t).read_text().split("\n") if s.startswith(im)]
    is_, panik = d / "target/bellek", al("//! panik: ")
    is_.mkdir(exist_ok=True)
    (is_ / "veri.bin").write_bytes(bytes(i % 251 for i in range(8192)))
    if kos([e, str(d / t)], is_, 60)[0] != 1 or kos([e, "derle", str(d / t), "-o", "x"], is_, 60, ENTOBI_YEREL_DENETIM="1")[0]:
        return False
    c, o, er = kos(["./x"], is_, 60)
    veri = (is_ / "veri.bin").read_bytes()
    baytlar = all(veri[int(a) :].hex().startswith(b) for a, b in (x.split() for x in al("//! dosya: ")))
    return c == (101 if panik else 0) and o.splitlines() == al("//> ") and all("panik: " + p in er for p in panik) and baytlar


def sina(d, testler, bulanik, n):
    """Yakalayan sınamanın adı ya da None."""
    e = str(d / "target/release/entobi")
    for t in testler:
        if t.startswith("testler/bellek/"):
            if not ham(d, e, t):
                return t
            continue
        satir = (d / t).read_text().split("\n")
        # Uyarı ve hata satırları kaynağın yanında da durur: ayrı ayrı aranır.
        al = lambda im: [s.split(im, 1)[1].strip() for s in satir if s.strip().startswith(im)]
        bek, hata, uyari = al("//>"), al("//! hata:"), al("//! uyarı:")
        _, o, er = kos([e, t], d, 60)
        if hata:
            adet = [int(x) for x in al("//! hata sayısı:")]
            if any((o + er).count(x) < hata.count(x) for x in hata) or adet and adet[0] != len(re.findall(r"^hata\[", o + er, re.M)):
                return t
            continue
        if uyari and any(x not in kos([e, "denetle", "--json", t], d, 60)[1] for x in uyari):
            return t
        if [s.strip() for s in o.strip("\n").split("\n")] != bek:
            return t
        c, _, _ = kos([e, "derle", t, "-o", "target/x"], d, 60, ENTOBI_YEREL_DENETIM="1")
        c2, o2, _ = kos([str(d / "target/x")], d, 60, ENTOBI_YEREL_DENETIM="1") if c == 0 else (0, "", "")
        if c or c2 or o2 != o:
            return t + " (yerel)"
    for b in bulanik:
        if b.startswith("birim "):
            # Kütüphanenin kendi birim sınaması.
            komut = ["nice", "cargo", "test", "-j", "2", "--lib", b.split()[1]]
            if kos(komut, d, 400, CARGO_INCREMENTAL="1", CARGO_TARGET_DIR=str(d / "target"))[0]:
                return b
            continue
        if b.startswith("cargo "):
            env = {f"CARGO_PROFILE_RELEASE_{k}": v for k, v in HIZLI.items()}
            komut = ["nice", "cargo", "test", "--release", "-j", "2", "--test", b.split()[1]]
            if kos(komut, d, 400, CARGO_INCREMENTAL="1", CARGO_TARGET_DIR=str(d / "target"), **env)[0]:
                return b
            continue
        c, o, er = kos(["python3", *f"sinav/deney/{b.format(n=n)}".split()], d, 120, ENTOBI=e)
        if c:
            return b.split()[0] + (f": {(o + er)[-600:]}" if n == 0 else "")
    return None


def isci(k, is_, bulanik, desenler, sonuc):
    d = KOK / "target/mut" / str(k)
    for x in ("src", "standart", "testler", "tests", "ornekler", "sinav/deney", "Cargo.toml", "Cargo.lock", "belgeler/DIL_REHBERI.md"):
        hedef = d / x
        hedef.parent.mkdir(parents=True, exist_ok=True)
        if (KOK / x).is_dir():
            # copyfile: dosya tarihi yeni olsun, yoksa cargo önceki koşunun bozuk derlemesini güncel sanır.
            gec = shutil.ignore_patterns("__pycache__")
            shutil.copytree(KOK / x, hedef, dirs_exist_ok=True, ignore=gec, copy_function=shutil.copyfile)
        else:
            shutil.copyfile(KOK / x, hedef)
    testler = sorted(str(p.relative_to(d)) for x in desenler for p in (d / "testler").glob(x))
    c, _, er = derle(d)
    if c or (v := sina(d, testler, bulanik, 0)):
        sonuc.append(("TEMEL BOZUK", er[-500:] if c else v, 0, "", ""))
        return
    while True:
        try:
            n, (dosya, i, eski, yeni) = is_.get_nowait()
        except queue.Empty:
            return
        # Kopyadan: tur sürerken depo değişebilir.
        asil = (d / dosya).read_text()
        satir = asil.split("\n")
        satir[i] = yeni
        (d / dosya).write_text("\n".join(satir))
        v = "derlenmedi" if derle(d)[0] else sina(d, testler, bulanik, n) or "YAŞADI"
        (d / dosya).write_text(asil)
        sonuc.append((v, dosya, i + 1, eski.strip(), yeni.strip()))


def main():
    bolgeler, desenler, bulanik = KUMELER[sys.argv[1]]
    adet, tohum = int(sys.argv[2]), int(sys.argv[3])
    hepsi = list(adaylar(bolgeler))
    if k := os.environ.get("KALAN"):
        # Satır numarası kaymış olabilir: eski ve yeni metinle eşlenir.
        kalan = {(s[1], *s[3:]) for s in (x.rstrip("\n").split(" | ") for x in open(k)) if s[0] == "YAŞADI"}
        hepsi = [x for x in hepsi if (x[0], *f"{x[2].strip()} | {x[3].strip()}".split(" | ")) in kalan]
    is_, sonuc = queue.Queue(), []
    for x in enumerate(random.Random(tohum).sample(hepsi, min(adet, len(hepsi)))[int(os.environ.get("ATLA", "0")) :]):
        is_.put(x)
    t = [threading.Thread(target=isci, args=(k, is_, bulanik, desenler, sonuc)) for k in range(int(os.environ.get("IS", "2")))]
    [x.start() for x in t]
    [x.join() for x in t]
    gecerli = [s for s in sonuc if s[0] != "derlenmedi"]
    yasayan = [s for s in gecerli if s[0] in ("YAŞADI", "TEMEL BOZUK")]
    for s in yasayan:
        print(*s, sep=" | ")
    print(f"{len(hepsi)} aday, {len(sonuc)} denendi, {len(gecerli)} derlendi, {len(gecerli) - len(yasayan)} yakalandı")


if __name__ == "__main__":
    main()
