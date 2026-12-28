#!/usr/bin/env python3
"""Testlerin gücü: derleyicinin bir bölümüne bilerek hata konur, kaçı yakalanıyor sayılır.

  python3 sinav/deney/bilincli_hata.py bitler 60 <tohum>     # küme, hata sayısı
  KALAN=<önceki çıktı> …                                     # yalnız o koşuda yaşayanlar (test eklendikten sonra)
  ATLA=60 … bitler 120 <aynı tohum>                           # ilk 60'ı denenmiş turun devamı

Her işçi (IS, varsayılan 2) depoyu target/mut/<n>'e kopyalar; asıl kaynağa dokunulmaz. Hatasız kopya bütün sınamaları
geçmezse durur. "YAŞADI": ya test eksik ya da değişiklik davranışı değiştirmiyor; elle bakılır.
"""

import os
import resource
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
    # arm64 çıktısı (öneri 041): öykünücüde. Bozuk program diske dokunmasın diye ölçüm bütünüyle kapalı kutuda koşulur (bwrap).
    "arm64": (
        [("src/yerel/arm_uret.rs", None)],
        [],
        ["arm64_sina.py testler/yerel/", "arm64 yerel_bulanik.py 150 {n}", "arm64 sayi_bulanik.py 300 {n} --yerel", "arm64 karma_bulanik.py 3000 {n}",
         "arm64 gorev_bulanik.py 40 {n} --yerel", "arm64 aygit_bulanik.py 30 {n}", "arm64 dongu_bulanik.py 40 {n}", "arm64 matematik_bulanik.py 1000 {n} --yerel"],
    ),
    # `eşle`nin kol seçimi ve kolların paylaştığı geçici yerler.
    "esle": (
        [("src/yerel/esle.rs", None), ("src/yerel/ara.rs", "pub fn block(")]
        + [("src/yerel/cesit.rs", f"{f}(") for f in ("fn skip_plain", "pub fn match_case")]
        + [("src/yerel/deger.rs", f"{f}(") for f in ("pub fn temp", "fn bare_value", "pub fn finish_owned")],
        ["esle_arama.ent", "cesit*.ent"],
        ["esle_bulanik.py 300 {n}"],
    ),
    # Başka modülün durumu, tip belliyken yalın (öneri 046).
    "durum": (
        [("src/denetci.rs", f"fn {f}(") for f in ("expected_case", "expected_foreign", "unknown_case", "qualified_names", "with_qualified", "pick_variant")],
        ["modul_durum*.ent", "modul_kalip_nitelik.ent", "gerileme_b21*.ent"],
        ["durum_bulanik.py 400 {n}"],
    ),
    # Başka program çalıştırma (öneri 047). Bozuk kod yanlış süreci durdurabilir: ölçüm ayrı süreç alanında koşar (`main` denetler).
    "program": (
        [("src/yerel/program.rs", None), ("standart/program.ent", None), ("src/yerel/uret.rs", "Op::Child(")],
        ["modul_program*.ent"],
        ["program_bulanik.py 400 {n}"],
    ),
    "bicim": ([("src/bicimleyici.rs", None)], [], ["birim bicimleyici", "bicim_bulanik.py 400 {n}"]),
    # Yalnız okunan yerelin kaynağından okunması.
    "okuma": (
        [("src/erisim.rs", "impl Lends {"), ("src/erisim.rs", "fn writes_in_calls("), ("src/yerel/deger.rs", "pub fn lend("), ("src/yerel/deger.rs", "fn steady("), ("src/yerel/harita.rs", "fn get_by(")],
        ["okunan_yerel*.ent", "kopyasiz.ent"],
        ["okuma_bulanik.py 150 {n}", "sahiplik_bulanik.py 800 {n}"],
    ),
    # `tam` ile `ondalık` bir arada (öneri 025).
    "karma": (
        [("src/vm.rs", "fn cmp_int_float("), ("src/tip.rs", "pub fn exact_float("), ("src/denetci.rs", "fn compare_mixed("), ("src/denetci.rs", "fn widen(")]
        + [("src/yerel/dar.rs", f"fn {f}(") for f in ("cmp_int_float", "fit_float")],
        ["karma_sayi.ent", "hata_karma_sayi.ent"],
        ["karma_bulanik.py 6000 {n}"],
    ),
    # `toplam()` (öneri 026).
    "toplam": (
        [("src/matematik/toplam.rs", f"fn {f}<") for f in ("sum", "carry", "slow_sum", "divide", "rounded")]
        + [("src/yerel/dizi.rs", "fn sum_body("), ("src/yerel/dizi.rs", "fn long_sum("), ("src/yerel/dizi.rs", "Native::DiziOrtalama =>")],
        ["toplam.ent", "dizi_ortalama.ent"],
        ["toplam_bulanik.py 20000 {n}"],
    ),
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
    "matmodul": ([("standart/matematik.ent", None)], ["modul_matematik*.ent"], ["matmodul_bulanik.py 6000 {n}", "matematik_bulanik.py 20000 {n} küpkök arctan log2"]),
    # Kesin para (öneri 036).
    "para": (
        [("src/para.rs", None), ("standart/para.ent", None), ("src/yerel/metin.rs", "fn money_pieces(")],
        ["para*.ent", "modul_para*.ent"],
        ["para_bulanik.py 8000 {n}"],
    ),
    "birim": (
        [("src/birim.rs", None), ("src/cozumleyici.rs", "fn units_end("), ("src/cozumleyici.rs", "fn units("), ("src/yerel/metin.rs", "Ty::Unit(u) => {"), ("src/vm.rs", "RtTy::Unit(u) => {")],
        ["birimler*.ent"],
        ["birim_bulanik.py 4000 {n}"],
    ),
    "yakin": (
        [("src/denetci.rs", "fn warn_float_equality"), ("src/denetci.rs", "fn is_near"), ("standart/uclar.ent", "fonksiyon _yakınMı")],
        ["yakin_mi*.ent"],
        ["matmodul_bulanik.py 6000 {n}"],
    ),
    # Yalnız kütüphanedeki sözler: `entobi sına` elle test olmadan kaçını buluyor?
    # Döngünün hızlı kopyası (`src/yerel/dongu.rs`): kaçanların çoğu yalnız hızı bozar (kopya çıkmaz, denetim fazladan yapılır).
    "dongu": ([("src/yerel/dongu.rs", None)], ["dongu*.ent"], ["cargo dongu", "dongu_bulanik.py 400 {n}"]),
    # Yinelenen hesap ve denetimin silinmesi: unutması gerekeni unutmazsa yanlış program çıkar; fazla unutan kaçar.
    "tekrar": ([("src/yerel/tekrar.rs", None)], ["dongu*.ent", "tekrar*.ent"], ["cargo tekrar", "dongu_bulanik.py 400 {n}", "tekrar_bulanik.py 150 {n}"]),
    # Küçük fonksiyonun yerine yazılması: kaçanların çoğu yalnız hızı bozar (çağrı açılmaz, yuva bellekte kalır).
    # Yazılı dilbilgisi çözümleyicideki bozulmayı görüyor mu? Kaçanların çoğu yalnız iletiyi ya da konumu bozar.
    "cozumleyici": ([("src/cozumleyici.rs", None)], ["*_hata.ent"], ["dilbilgisi.py 3000 {n}"]),
    "yerine": ([("src/yerel/yerine.rs", None)], ["dongu*.ent"], ["cargo yerine", "yerel_bulanik.py 400 {n}"]),
    "matris": ([("standart/matris.ent", None)], ["modul_matris*.ent"], ["matris_bulanik.py 1200 {n}"]),
    "sayisal": ([("standart/sayisal.ent", None)], ["modul_sayisal*.ent"], ["sayisal_katsayi.py --denetle", "sayisal_bulanik.py 600 {n}"]),
    "matematik_soz": ([("standart/matematik.ent", None)], [], ["sına standart/matematik"]),
    "zaman_soz": ([("standart/zaman.ent", "fonksiyon günSayısı"), ("standart/zaman.ent", "fonksiyon artıkYılMı"), ("standart/zaman.ent", "fonksiyon aydakiGünSayısı"), ("standart/zaman.ent", "fonksiyon tarihten")], [], ["sına standart/zaman"]),
    "sozlesme": (
        [("src/sozlesme.rs", None), ("src/deneme.rs", None), ("src/cozumleyici.rs", "fn at_contract"), ("src/vm.rs", "fn trial("), ("src/vm.rs", "fn trial_point"), ("src/vm.rs", "fn variant_value")],
        ["sozlesme*.ent"],
        ["cargo sozlesme", "sozlesme_bulanik.py 300 {n}", "sozlesme_bulanik.py --boz"],
    ),
    # `yok` bilgisinin akışı (öneri 039): fazla unutan bozma gereksiz hata, az unutan yanlış program demektir; ikisi de yakalanmalı.
    "yok": (
        [("src/yok_bilgisi.rs", None), ("src/denetci.rs", "fn assigned("), ("src/denetci.rs", "fn hata_match("), ("src/denetci.rs", "fn opt_chain("), ("src/denetci.rs", "fn chain_receiver(")],
        ["yok_*.ent", "daralt*.ent", "erken_cikis_daraltma.ent", "kuresel_daraltma.ent", "gerileme_*.ent", "deger_icinde_cikis_hata.ent", "yakala*.ent", "esle_*.ent", "hata_sonuc_*.ent", "hata_yakala*.ent", "genel_yok_ortak.ent"],
        ["yok_bulanik.py 700 {n}"],
    ),
    # Dil sunucusu (öneri 040).
    "sunucu": (
        [("src/notlar.rs", None), ("src/sunucu/isci.rs", None), ("src/sunucu/aciklama.rs", None), ("src/sunucu/json.rs", None), ("src/sunucu/mod.rs", "fn message(")],
        [],
        ["cargo sunucu", "birim sunucu", "sunucu_sina.py 700 {n} ad tamamla bilgi bozuk", "sunucu_sina.py 0 {n} protokol"],
    ),
    # Şüpheli kod uyarıları (öneri 031).
    "supheli": (
        [("src/supheli.rs", None), ("src/sozcuk.rs", "fn bidi("), ("src/sozcuk.rs", "fn twin(")],
        ["uyari_*.ent", "harita_ayni_anahtar_hata.ent", "kaynak_*_hata.ent", "virgullu_*_hata.ent"],
        ["dil_dersleri.py --yalniz"],
    ),
    # Temel işlevler (öneri 030): hakem MPFR.
    "temel": (
        [("src/matematik/temel.rs", f"fn {f}<") for f in "exp exp_finite slow_exp log_base dd_add angle_dd angle_error slow_angle angle angle_finite tiny_ratio other_leg arc".split()],
        ["modul_matematik*.ent"],
        ["matematik_bulanik.py 5000 {n} üstel log2 log10 açı arcsin arccos", "matematik_bulanik.py 3000 {n} açı arccos üstel --yerel", "birim hata_payi"],
    ),
    "turkce": ([("standart/turkce.ent", None)], ["modul_turkce.ent"], ["turkce_bulanik.py 20000 {n}"]),
    "desen": ([("standart/desen.ent", None)], ["modul_desen*.ent"], ["desen_bulanik.py 2500 {n}", "desen_bulanik.py --harfler"]),
}
DEGISIM = [
    (r" < ", " <= "), (r" <= ", " < "), (r" > ", " >= "), (r" >= ", " > "), (r" == ", " != "), (r" != ", " == "),
    (r" && ", " || "), (r" \|\| ", " && "), (r" \+ ", " - "), (r" - ", " + "), (r"(?<=[(\s])!(?=[a-z(])", ""),
    (r"Cc::E\b", "Cc::Ne"), (r"Cc::A\b", "Cc::Ae"), (r"Cc::Ne\b", "Cc::E"), (r"Cc::Lt\b", "Cc::Le"), (r"Cc::Ge\b", "Cc::Gt"), (r"\b63\b", "64"), (r"\b64\b", "63"), (r"\b1\b", "2"), (r"\b0\b", "1"),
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
    return dosya, i, next(k for k in range(i + 1, len(satir)) if satir[k].startswith(girinti + ("son" if dosya.endswith(".ent") else "}"))) + 1


def adaylar(bolgeler):
    for dosya, bas, son in (bolge(*b) for b in bolgeler):
        for i, s in list(enumerate((KOK / dosya).read_text().split("\n")))[bas:son]:
            if s.strip().startswith(("//", "use ", "#")):
                continue
            for desen, yeni in DEGISIM:
                for m in re.finditer(desen, s):
                    if s[: m.start()].count('"') % 2 == 0:
                        yield dosya, i, s, s[: m.start()] + m.expand(yeni) + s[m.end() :]


def sinirla():
    """Bozuk program belleği doldurup bilgisayarı sıkıştırmasın."""
    resource.setrlimit(resource.RLIMIT_AS, (2 << 30, 2 << 30))


def kos(komut, d, sure, **env):
    # Kendi öbeğinde koşar: bozuk program sonsuz döngüye girince yalnız onu başlatan betik değil, kendisi de durdurulur.
    with subprocess.Popen(
        komut, cwd=d, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, errors="replace", env={**os.environ, **env}, start_new_session=True, preexec_fn=None if "cargo" in komut else sinirla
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
        # Hata izi dosyanın yolunu yazar; beklentilerde yalnız adı vardır.
        o, er = o.replace("testler/", ""), er.replace("testler/", "")
        if hata:
            adet = [int(x) for x in al("//! hata sayısı:")]
            if any((o + er).count(x) < hata.count(x) for x in hata) or adet and adet[0] != len(re.findall(r"^hata\[", o + er, re.M)):
                return t
            # Hatadan önceki çıktı da beklenenle aynı olmalı (tests/ornekler.rs gibi).
            if bek and [s.strip() for s in o.split("\n")][: len(bek)] != bek:
                return t
            continue
        if uyari:
            # Fazladan uyarı da farktır (tests/ornekler.rs gibi).
            j = kos([e, "denetle", "--json", t], d, 60)[1]
            if any(x not in j for x in uyari) or len(j.splitlines()) != len(uyari):
                return t
        if [s.strip() for s in o.strip("\n").split("\n")] != bek:
            return t
        c, _, _ = kos([e, "derle", t, "-o", "target/x"], d, 60, ENTOBI_YEREL_DENETIM="1")
        c2, o2, _ = kos([str(d / "target/x")], d, 60, ENTOBI_YEREL_DENETIM="1") if c == 0 else (0, "", "")
        if c or c2 or o2.replace("testler/", "") != o:
            return t + " (yerel)"
    for b in bulanik:
        if b.startswith("sına "):
            if kos([e, "sına", b.split()[1]], d, 120)[0]:
                return b
            continue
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
        ikili = e
        if b.startswith("arm64 "):
            b, ikili = b[6:], str(d / "target/entobi-arm64")
            if kos(["sh", "sinav/deney/arm64_sarmal.sh", e, ikili], d, 60)[0]:
                return "sarmal"
        c, o, er = kos(["python3", *f"sinav/deney/{b.format(n=n)}".split()], d, 120, ENTOBI=ikili)
        if c:
            return b.split()[0] + (f": {(o + er)[-600:]}" if n == 0 else "")
    return None


def isci(k, is_, bulanik, desenler, sonuc):
    d = KOK / "target/mut" / str(k)
    for x in ("src", "standart", "testler", "tests", "ornekler", "sinav/deney", "Cargo.toml", "Cargo.lock", "belgeler/DIL_REHBERI.md", "belgeler/DILBILGISI.md"):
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
        # Ölçüm yarıda kalırsa eldekiler yitmesin.
        print(f"{n}: {v.splitlines()[0][:80]}", file=sys.stderr, flush=True)
        if v == "YAŞADI":
            print("  ", *sonuc[-1], sep=" | ", file=sys.stderr, flush=True)


def main():
    bolgeler, desenler, bulanik = KUMELER[sys.argv[1]]
    if sys.argv[1] == "program" and Path("/proc/1/comm").read_text().strip() not in ("bwrap", "python3"):
        sys.exit("bu küme süreç durduran kodu bozar: bwrap --unshare-pid --proc /proc içinde koşulur")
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
