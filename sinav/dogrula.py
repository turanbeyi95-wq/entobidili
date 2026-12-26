#!/usr/bin/env python3
"""Sınav görevlerini doğrular; `--uret` ile beklenen çıktıları Python başvuru çözümünden üretir.

    python3 sinav/dogrula.py                 # bütün görevler
    python3 sinav/dogrula.py temel_*         # desene uyanlar
    python3 sinav/dogrula.py --uret metin_03 # .beklenen dosyalarını cozum.py'den yeniden yaz

Bir görev ancak şunların hepsi tutarsa geçer (belgeler/LLM_SINAVI.md §3):
  - bilgi.json alanları geçerli, en az 1 görünür ve 3 gizli vaka var;
  - cozum.py her vakada 0 ile biter ve çıktısı .beklenen ile aynıdır (beklenenin kaynağı Python'dur);
  - Entobi başvuru çözümü (cozum/ + kütüphane görevinde surucu/) uyarısız derlenir, her vakada aynı çıktıyı verir;
  - görünür vakaların girdisi ve beklenen çıktısı gorev.md içinde harfi harfine geçer.
"""

from __future__ import annotations

import argparse
import re
import shutil
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ortak  # noqa: E402

GEREKLI_ALANLAR = {"kimlik": str, "kategori": str, "baslik": str, "zorluk": int, "tur": str, "ozellikler": list, "gorunur": list}


def bilgi_denetle(g: ortak.Gorev) -> list[str]:
    s = []
    for ad, tip in GEREKLI_ALANLAR.items():
        if not isinstance(g.bilgi.get(ad), tip):
            s.append(f"bilgi.json: '{ad}' alanı eksik ya da tipi yanlış ({tip.__name__} olmalı)")
    if g.bilgi.get("kimlik") != g.kimlik:
        s.append(f"bilgi.json: kimlik '{g.bilgi.get('kimlik')}' klasör adıyla aynı değil")
    if g.bilgi.get("kategori") not in ortak.KATEGORILER:
        s.append(f"bilgi.json: kategori {ortak.KATEGORILER} içinden olmalı")
    if not g.kimlik.startswith(str(g.bilgi.get("kategori")) + "_"):
        s.append("klasör adı kategoriyle başlamalı (örnek: temel_01_ad)")
    if not re.fullmatch(r"[a-z]+_\d\d_[a-z0-9_]+", g.kimlik):
        s.append("klasör adı ASCII küçük harf: <kategori>_<iki basamak>_<ad>")
    if g.tur not in ortak.TURLER:
        s.append(f"bilgi.json: tur {ortak.TURLER} içinden olmalı")
    if g.bilgi.get("zorluk") not in (1, 2, 3):
        s.append("bilgi.json: zorluk 1, 2 ya da 3")
    adlar = {v.ad for v in g.vakalar}
    for ad in g.bilgi.get("gorunur", []):
        if ad not in adlar:
            s.append(f"bilgi.json: görünür vaka '{ad}' yok")
    gorunur = sum(v.gorunur for v in g.vakalar)
    gizli = len(g.vakalar) - gorunur
    if gorunur < 1 or gizli < 3:
        s.append(f"en az 1 görünür ve 3 gizli vaka gerekir (görünür {gorunur}, gizli {gizli})")
    if g.tur == "kutuphane":
        if not g.surucu_dosyalari().get("ana.ent"):
            s.append("kütüphane görevinde surucu/ana.ent gerekir")
        if g.bilgi.get("python", False):
            s.append("kütüphane görevinde python: false olmalı (Python karşılaştırması yalnız program görevlerinde)")
        if not g.gerekli_dosyalar:
            s.append("kütüphane görevinde bilgi.json 'dosyalar' modelin yazacağı dosyaları listelemeli")
    for alan, sozluk in (("ozellikler", ortak.OZELLIKLER), ("tuzak", ortak.TUZAKLAR), ("s1", ortak.S1_ETIKETLERI)):
        bilinmeyen = sorted(set(g.bilgi.get(alan, [])) - sozluk)
        if bilinmeyen:
            s.append(f"bilgi.json: '{alan}' sözlükte olmayan etiket içeriyor: {bilinmeyen} (sözlük: sinav/ortak.py)")
    if g.tur == "kutuphane":
        surucu = g.surucu_dosyalari().get("ana.ent")
        if surucu and ortak.normalize(surucu) not in ortak.normalize(g.metin):
            s.append("kütüphane görevinde gorev.md'deki ana program surucu/ana.ent ile harfi harfine aynı olmalı")
    if not g.metin.strip():
        s.append("gorev.md boş")
    if len(g.metin) > 4000:
        s.append(f"gorev.md çok uzun ({len(g.metin)} harf; en çok 4000)")
    return s


def inceleme_denetle(g: ortak.Gorev) -> list[str]:
    """Kör inceleme kaydı: incelemeyi yapan, kör Python/Entobi sonucu ve incelenen görev sürümü (bilgi.json 'inceleme')."""
    i = g.bilgi.get("inceleme")
    if not isinstance(i, dict):
        return ["bilgi.json: 'inceleme' kaydı yok (kör inceleme yapılmadan görev sınavda kullanılmaz)"]
    eksik = [a for a in ("inceleyen", "kor_python", "kor_entobi", "tarih") if a not in i]
    s = [f"bilgi.json: 'inceleme' kaydında eksik alan: {eksik}"] if eksik else []
    if i.get("kor_python") not in ("dogru", "uyusmazlik_giderildi"):
        s.append(f"kör Python çözümü beklenenle uyuşmuyor ve giderildiği yazılmamış: {i.get('kor_python')}")
    if i.get("icerik_sha") and i["icerik_sha"] != ortak.inceleme_ozeti(g):
        s.append("görev incelemeden sonra değişmiş (bilgi.json dışındaki dosyalar): yeniden kör inceleme gerekir")
    elif not i.get("icerik_sha"):
        s.append("bilgi.json: 'inceleme' kaydında incelenen içeriğin özeti (icerik_sha) yok")
    return s


def sure_uyarisi(g: ortak.Gorev) -> list[str]:
    """Metindeki süre şartı, koşucunun sınadığı 10 saniyelik sınırla aynı olmalı (sınanmayan şart yazılmaz)."""
    if re.search(r"saniye", g.metin, re.I) and not re.search(r"10 saniye", g.metin):
        return ["gorev.md'de süre şartı var ama sınanan sınır 10 saniye; 'Her vaka 10 saniye sınırıyla çalıştırılır' yazın"]
    return []


def gorunur_denetle(g: ortak.Gorev) -> list[str]:
    s = []
    md = ortak.normalize(g.metin)
    for v in g.gorunur_vakalar():
        girdi = ortak.normalize(v.girdi)
        if girdi and girdi not in md:
            s.append(f"görünür vaka {v.ad}: girdisi gorev.md içinde harfi harfine yok")
        if v.beklenen is not None and ortak.normalize(v.beklenen) not in md:
            s.append(f"görünür vaka {v.ad}: beklenen çıktısı gorev.md içinde harfi harfine yok")
    return s


def python_denetle(g: ortak.Gorev, uret: bool) -> list[str]:
    s = []
    cozum = g.dizin / "cozum.py"
    if not cozum.exists():
        return ["cozum.py yok (beklenen çıktının kaynağı)"]
    with tempfile.TemporaryDirectory(prefix="sinav-py-") as t:
        tdir = Path(t)
        shutil.copy(cozum, tdir / "ana.py")
        for v in g.vakalar:
            durum, c = ortak.python_vaka(tdir, v)
            if c.cikis_kodu != 0:
                s.append(f"cozum.py vaka {v.ad}: {durum} (çıkış {c.cikis_kodu})\n{c.stderr[-800:]}")
                continue
            if uret:
                (g.dizin / "vakalar" / f"{v.ad}.beklenen").write_text(ortak.normalize(c.stdout) + "\n", encoding="utf-8")
                v.beklenen = ortak.normalize(c.stdout) + "\n"
            elif v.beklenen is None:
                s.append(f"vaka {v.ad}: .beklenen yok (--uret ile üretin)")
            elif ortak.normalize(c.stdout) != ortak.normalize(v.beklenen):
                s.append(f"vaka {v.ad}: cozum.py çıktısı .beklenen ile aynı değil (--uret ile yeniden üretin)")
    return s


def entobi_denetle(g: ortak.Gorev, entobi: Path) -> tuple[list[str], list[str]]:
    s, uyarilar = [], []
    cozum = g.cozum_dosyalari()
    if not cozum:
        return ["cozum/ klasörü boş ya da yok"], uyarilar
    for ad in g.gerekli_dosyalar:
        if ad not in cozum:
            s.append(f"cozum/{ad} yok (bilgi.json 'dosyalar' listesinde)")
    surucu = g.surucu_dosyalari()
    cakisan = set(cozum) & set(surucu)
    if cakisan:
        s.append(f"cozum/ ile surucu/ aynı dosyayı içeriyor: {sorted(cakisan)}")
    dosyalar = {**cozum, **surucu}
    if "ana.ent" not in dosyalar:
        return s + ["ana.ent yok (program görevinde cozum/ana.ent, kütüphane görevinde surucu/ana.ent)"], uyarilar
    for yol in g.bilgi.get("kullanmali", []):
        if not re.search(r'^\s*kullan\s+(?:"' + re.escape(yol) + r'"|' + re.escape(yol) + r")(\s|$)", dosyalar["ana.ent"], re.M):
            s.append(f"ana.ent 'kullan {yol}' içermiyor (bilgi.json 'kullanmali')")
    with tempfile.TemporaryDirectory(prefix="sinav-ent-") as t:
        tdir = Path(t)
        ortak.proje_yaz(tdir, dosyalar)
        tanilar, _, _ = ortak.entobi_denetle(entobi, tdir)
        for d in tanilar:
            s.append(f"Entobi başvurusu tanı veriyor: {d.get('kod')} {d.get('dosya', '')}:{d.get('satir', '')} {d.get('mesaj')}")
        if tanilar:
            return s, uyarilar
        for v in g.vakalar:
            sonuc, c = ortak.entobi_vaka(entobi, tdir, v)
            if sonuc != "dogru":
                ayrinti = c.stderr[-600:] if sonuc != "yanlis" else _fark(v.beklenen or "", c.stdout)
                s.append(f"Entobi başvurusu vaka {v.ad}: {sonuc}\n{ayrinti}")
            elif c.sure > 3:
                uyarilar.append(f"vaka {v.ad} yavaş ({c.sure:.1f} sn)")
        for ihlal in ortak.olumsuz_denetle(entobi, g, cozum):
            s.append(f"Entobi başvurusu olumsuz denetimi geçmiyor: {ihlal}")
        for o in g.olumsuzlar:
            if not (g.dizin / o.get("dosya", "")).is_file() or not o.get("kod"):
                s.append(f"bilgi.json 'olumsuz' girdisi eksik: {o}")
        for ad in dosyalar:
            if ad.endswith(".ent"):
                b = ortak.calistir([str(entobi), "biçimle", ad, "--denetle"], tdir)
                if b.cikis_kodu != 0:
                    uyarilar.append(f"{ad} biçimsiz (entobi biçimle --yaz)")
    return s, uyarilar


def _fark(beklenen: str, bulunan: str) -> str:
    b, f = ortak.normalize(beklenen).split("\n"), ortak.normalize(bulunan).split("\n")
    for i in range(max(len(b), len(f))):
        x = b[i] if i < len(b) else "<yok>"
        y = f[i] if i < len(f) else "<yok>"
        if x != y:
            return f"  ilk fark {i + 1}. satır: beklenen {x!r}, bulunan {y!r}"
    return ""


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("desen", nargs="*", help="görev adı ya da deseni (temel_*)")
    ap.add_argument("--uret", action="store_true", help=".beklenen dosyalarını cozum.py'den üret")
    ap.add_argument("--entobi", type=Path, default=ortak.VARSAYILAN_ENTOBI)
    ap.add_argument("--incelenmis", action="store_true", help="kör inceleme kaydı (bilgi.json 'inceleme') da zorunlu")
    a = ap.parse_args()
    ortak.yalitim_denetle()
    if not a.entobi.exists():
        print(f"entobi ikilisi yok: {a.entobi} (cargo build --release)", file=sys.stderr)
        return 2
    gorevler = ortak.gorevleri_oku(a.desen or None)
    if not gorevler:
        print("görev bulunamadı", file=sys.stderr)
        return 2
    kotu = 0
    for g in gorevler:
        sorunlar = bilgi_denetle(g)
        if a.incelenmis:
            sorunlar += inceleme_denetle(g)
        if not sorunlar:
            sorunlar += python_denetle(g, a.uret)
            sorunlar += gorunur_denetle(g)
            es, uyarilar = entobi_denetle(g, a.entobi)
            sorunlar += es
            uyarilar += sure_uyarisi(g)
        else:
            uyarilar = []
        if sorunlar:
            kotu += 1
            print(f"✗ {g.kimlik}")
            for x in sorunlar:
                print("    " + x.replace("\n", "\n    "))
        else:
            print(f"✓ {g.kimlik} ({len(g.vakalar)} vaka)")
        for u in uyarilar:
            print(f"    uyarı: {u}")
    print(f"\n{len(gorevler) - kotu}/{len(gorevler)} görev geçerli")
    return 1 if kotu else 0


if __name__ == "__main__":
    sys.exit(main())
