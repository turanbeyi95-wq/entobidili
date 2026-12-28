#!/usr/bin/env python3
"""Entobi Kullanım Kılavuzu'nu üretir: KILAVUZ.md → örnekler gerçekten çalıştırılır → HTML → PDF.

    python3 belgeler/kilavuz/uret.py                    # belgeler/kilavuz/Entobi-Kullanim-Kilavuzu.pdf
    python3 belgeler/kilavuz/uret.py --yalniz-denetle   # örnekleri koş, kapsamı denetle; PDF üretme
    python3 belgeler/kilavuz/uret.py --kopya ~/Belgeler/Entobi-Kullanim-Kilavuzu.pdf

Doğruluk kuralları (kılavuzdaki hiçbir çıktı elle yazılmaz):
  - ```entobi bloğu çalıştırılır; 0 ile bitmeli, tanı/uyarı vermemeli. Çıktısı bloğun altına konur.
  - ```entobi-uyarı: uyarı vermeli, 0 ile bitmeli. ```entobi-hata: 1 ile bitmeli ve tanı ("hata[…]") ya da
    "hata: …" yazmalı. ```entobi-panik: 101 ile bitmeli ve "panik: …" yazmalı. `çıkış=N` beklenen kodu değiştirir.
  - ```entobi-dosya YOL / ```dosya YOL: içerik çalışma klasörüne yazılır (sonraki örnekler kullanır).
  - ```kabuk: her satır "$ komut"; komut geçici çalışma klasöründe koşulur. Satır sonundaki "  #! çıkış=N son=K"
    beklenen çıkış kodunu ve çıktının yalnız son K satırının gösterileceğini söyler (gösterilmez).
  - ```etkileşimli: satırlar etkileşimli kabuğa (bağımsız değişkensiz `entobi`) tek tek yazılır.
  - ```entobi-web istek="GET /yol" …: program sunucu olarak başlatılır, istekler gönderilir, yanıtlar gösterilir.
  - ```kalıp ve ```metin çalıştırılmaz (söz dizimi kalıbı, düz metin).
  - Kod yorumu "// → X" bir iddiadır: X bloğun çıktısında geçmeli. "<!-- çıktıda: X -->" önceki bloğun çıktısını denetler.
  - Beklenmeyen her sonuçta üretim gürültülü biçimde durur (çıkış kodu 1).
Kapsam denetimi: imzalar.rs'teki yerleşikler, sozcuk.rs'teki anahtar sözcükler, main.rs'teki komut ve bayraklar,
kaynaktaki ortam değişkenleri ve standart modüllerin dışa açık adları kılavuzun ilgili bölgesinde
(<!-- kapsam: ad --> … <!-- kapsam-son -->) geçmelidir; eksik varsa üretim durur.
Gizlilik: PDF'in metninde ev dizini yolu, geçici klasör yolu ya da e-posta adresi geçerse üretim durur.
"""

from __future__ import annotations

import argparse
import datetime
import html
import http.client
import os
import re
import shlex
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
from pathlib import Path

KLASOR = Path(__file__).resolve().parent
KOK = KLASOR.parents[1]
KAYNAK = KLASOR / "KILAVUZ.md"
STIL = KLASOR / "kilavuz.css"
PDF_ADI = "Entobi-Kullanim-Kilavuzu.pdf"
ZAMAN_SINIRI = 30
WEB_PORTU = 8080


class UretimHatasi(Exception):
    pass


KAYNAK_ADI = KAYNAK.name


def dur(satir: int, ileti: str, ek: str = "") -> None:
    raise UretimHatasi(f"{KAYNAK_ADI}:{satir}: {ileti}" + (f"\n{ek.rstrip()}" if ek else ""))


# ---------------------------------------------------------------------------
# Kaynak koddan çıkarılan listeler (kapsam denetimi ve vurgulama)
# ---------------------------------------------------------------------------


def anahtar_sozcukler() -> list[str]:
    t = (KOK / "src/sozcuk.rs").read_text(encoding="utf-8")
    m = re.search(r"pub const KEYWORDS: &\[\(&str, Kw\)\] = &\[(.*?)\];", t, re.S)
    if not m:
        raise UretimHatasi("src/sozcuk.rs: KEYWORDS tablosu bulunamadı")
    return re.findall(r'\("([^"]+)",\s*Kw::\w+\)', m.group(1))


def baglamsal_sozcukler() -> list[str]:
    """Yalnız belli yerde anlam taşıyan sözcükler (`açık`, `olarak`): çözümleyici bunları ad olarak okur."""
    t = (KOK / "src/cozumleyici.rs").read_text(encoding="utf-8")
    return sorted(set(re.findall(r'(?:Tok::Ident\(w\) if|\|\|) w == "([^"]+)"', t)))


def yerlesikler() -> tuple[list[tuple[str, str]], list[tuple[str, str]]]:
    """natives! listesi → (küme, ad) çiftleri ve dışarıda bırakılanlar (ad, gerekçe)."""
    t = (KOK / "src/kutuphane/imzalar.rs").read_text(encoding="utf-8")
    m = re.search(r"natives! \{\n(.*?)\n\}", t, re.S)
    if not m:
        raise UretimHatasi("src/kutuphane/imzalar.rs: natives! listesi bulunamadı")
    blok = "\n".join(s.split("//")[0] for s in m.group(1).splitlines())
    disi = t[: m.start()] + t[m.end() :]
    denetci = (KOK / "src/denetci.rs").read_text(encoding="utf-8")
    uretici = (KOK / "src/uretici.rs").read_text(encoding="utf-8")
    # Üreticinin sınıflandırma listeleri (`const X: &[Native] = &[...]`: taze sonuç, alıcıyı değiştirir) bir
    # yerleşiği programdan erişilebilir yapmaz; yalnız gerçek üretim yerleri sayılır.
    uretici = re.sub(r"const \w+: &\[Native\] = &\[.*?\];", "", uretici, flags=re.S)
    # Yalnız bir standart parçanın çağırabildiği yerleşikler (`owner`): programda yazılamaz.
    m = re.search(r"pub fn owner\(.*?\n}", t, re.S)
    if not m:
        raise UretimHatasi("src/kutuphane/imzalar.rs: owner bulunamadı")
    gizli = {v: re.sub('"', "", ad) for vs, ad in re.findall(r'^\s*([\w |]+?) => &\[("[^\]]+")\]', m.group(0), re.M) for v in vs.split(" | ")}
    ciftler, birakilan = [], []
    for v, ad in re.findall(r'(\w+)\s*=\s*"([^"]+)"', blok):
        if ad.startswith("<"):
            birakilan.append((f"{ad} ({v})", "derleyicinin kendi içinde kullandığı çağrı; programda yazılamaz"))
            continue
        if v in gizli:
            birakilan.append((f"{ad} ({v})", f"yalnız {gizli[v]} çağırır; modülün kendi adları ayrıca denetlenir"))
            continue
        erisim = re.search(rf"\b{v}\b", disi) or re.search(rf"Native::{v}\b", denetci) or re.search(rf"Native::{v}\b", uretici)
        if not erisim:
            birakilan.append((f"{ad} ({v})", "kaynakta tanımlı ama hiçbir yazımla çağrılamıyor; programdan erişilemez"))
            continue
        kume = "genel"
        for onek, k in (("Metin", "metin"), ("Dizi", "dizi"), ("Harita", "harita"), ("Tam", "tam"), ("Ond", "ondalık")):
            if v.startswith(onek):
                kume = k
                break
        if v == "ToStr":
            kume = "her-tip"
        elif v == "HataIzi":
            kume = "hata"
        elif v == "Kopya":
            kume = "harita"  # harita ve yapı yöntemi; tablosu harita yöntemlerinde, yapılar bölümü düzyazıyla anar
        if (kume, ad) not in ciftler:
            ciftler.append((kume, ad))
    # Tam sayı yöntemleri: çoğu yerleşik değildir, gövdeleri dar_sayi.rs ve standart/sayi.ent'tedir.
    m = re.search(r"INT_METHODS: &\[&str\] = &\[(.*?)\];", t, re.S)
    if not m:
        raise UretimHatasi("src/kutuphane/imzalar.rs: INT_METHODS listesi bulunamadı")
    for ad in re.findall(r'"([^"]+)"', m.group(1)):
        if ("tam", ad) not in ciftler:
            ciftler.append(("tam", ad))
    # Denetçinin ad olarak tanıdığı sabitler (natives! dışında).
    for sabit in re.findall(r'name == "([A-Z]+)"', denetci):
        if ("genel", sabit) not in ciftler:
            ciftler.append(("genel", sabit))
    return ciftler, birakilan


# Yalnız Entobi'nin kendi sınamalarında kullanılan anahtar: kılavuzda yoktur.
DENEME = {"ENTOBI_YEREL_DENETIM"}


def cli_komutlari() -> tuple[list[list[str]], list[str]]:
    """main.rs → komut kümeleri (ilk ad asıl, diğerleri takma ad) ve bayraklar."""
    t = (KOK / "src/main.rs").read_text(encoding="utf-8")
    govde = t[t.index("fn real_main") : t.index("fn build_cmd")]
    kumeler: list[list[str]] = []
    for m in re.finditer(r'Some\(((?:"[^"]+"\s*\|?\s*)+)\)', govde):
        adlar = re.findall(r'"([^"]+)"', m.group(1))
        if adlar[0].startswith("-"):
            continue
        if adlar not in kumeler and adlar[0] not in DENEME:
            kumeler.append(adlar)
    bayraklar = sorted(set(re.findall(r'"(--?[\wçğıöşüÇĞİÖŞÜ]+)"', t)))
    return kumeler, [b for b in bayraklar if b not in DENEME]


def ortam_degiskenleri() -> list[str]:
    adlar = set()
    for p in sorted((KOK / "src").rglob("*.rs")):
        adlar.update(re.findall(r'var_os\("([A-Z_]+)"\)', p.read_text(encoding="utf-8")))
    return sorted(adlar - DENEME)


def modul_adlari(yol: Path, hepsi_acik: bool = False) -> list[str]:
    """Standart modülün dışa açık adları: tanımlar, yapı alanları, yöntemler, çeşit durumları."""
    adlar: list[str] = []
    gecerli = None  # (tür, açık mı)
    for satir in yol.read_text(encoding="utf-8").splitlines():
        m = re.match(r"^(açık )?(fonksiyon|yapı|çeşit|arayüz|sabit) (\w+)", satir)
        if m:
            acik = bool(m.group(1)) or hepsi_acik
            # `_ad`: derleyicinin çağırdığı iç işlev (`_doldur`).
            if acik and m.group(3)[0] != "_" and m.group(3) not in adlar:
                adlar.append(m.group(3))
            gecerli = (m.group(2), acik) if m.group(2) in ("yapı", "çeşit", "arayüz") else None
            continue
        if satir.startswith("son"):
            gecerli = None
            continue
        if not gecerli or not gecerli[1] or not satir.startswith("    ") or satir.startswith("     "):
            continue
        ic = satir[4:]
        m = re.match(r"(açık )?fonksiyon (\w+)", ic) or re.match(r"(açık )(\w+)\s*:", ic)
        if m and (m.group(1) or hepsi_acik):
            ad = m.group(2)
        elif gecerli[0] == "çeşit":
            m = re.match(r"(?:sarar )?([A-ZÇĞİÖŞÜ]\w*)\s*(?:\(|$)", ic)
            ad = m.group(1) if m else None
        else:
            ad = None
        if ad and ad not in adlar:
            adlar.append(ad)
    return adlar


# ---------------------------------------------------------------------------
# Entobi sözcükleri (vurgulama ve anahtar sözcük kapsamı)
# ---------------------------------------------------------------------------

TIPLER = {"tam", "ondalık", "mantık", "metin", "dizi", "dilim", "harita"}


def entobi_simgeleri(kod: str, anahtar: set[str]):
    """(tür, metin) çiftleri: yorum, metin, sayı, anahtar, tip, ad, işaret, boşluk. Metin içi ifade özyinelemeli."""
    i, n = 0, len(kod)
    satir_basi = True
    satir_ilk = None
    while i < n:
        c = kod[i]
        if c == "\n":
            yield ("boşluk", c)
            i += 1
            satir_basi, satir_ilk = True, None
            continue
        if c in " \t\r":
            j = i
            while j < n and kod[j] in " \t\r":
                j += 1
            yield ("boşluk", kod[i:j])
            i = j
            continue
        if kod.startswith("//", i):
            j = kod.find("\n", i)
            j = n if j < 0 else j
            yield ("yorum", kod[i:j])
            i = j
            continue
        if kod.startswith("/*", i):
            j, derinlik = i + 2, 1
            while j < n and derinlik:
                if kod.startswith("/*", j):
                    derinlik, j = derinlik + 1, j + 2
                elif kod.startswith("*/", j):
                    derinlik, j = derinlik - 1, j + 2
                else:
                    j += 1
            yield ("yorum", kod[i:j])
            i = j
            continue
        if m := re.compile(r"'(?:\\(?:[ntr0\\\"'{}]|u\{[0-9a-fA-F]+\})|[^'\\\n])'").match(kod, i):
            yield ("sayı", m[0])
            i = m.end()
            continue
        if c == '"':
            j = i + 1
            parca = '"'
            while j < n:
                d = kod[j]
                if d == "\\" and j + 1 < n:
                    parca += kod[j : j + 2]
                    j += 2
                    continue
                if d == "{":
                    yield ("metin", parca + "{")
                    parca = ""
                    k, derinlik = j + 1, 0
                    while k < n:
                        if kod[k] == '"':
                            # iç metin: kapanışına atla
                            k += 1
                            while k < n and kod[k] != '"':
                                k += 2 if kod[k] == "\\" else 1
                            k += 1
                            continue
                        if kod[k] == "{":
                            derinlik += 1
                        elif kod[k] == "}":
                            if derinlik == 0:
                                break
                            derinlik -= 1
                        k += 1
                    yield from entobi_simgeleri(kod[j + 1 : k], anahtar)
                    j = k
                    parca = "}"
                    j += 1
                    continue
                parca += d
                j += 1
                if d == '"':
                    break
            yield ("metin", parca)
            i = j
            satir_basi = False
            continue
        if c.isdigit():
            m = re.match(r"0[xX][0-9a-fA-F_]+|0[bB][01_]+|\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?", kod[i:])
            yield ("sayı", m.group(0))
            i += len(m.group(0))
            satir_basi = False
            continue
        if c.isalpha() or c == "_":
            m = re.match(r"\w+", kod[i:])
            s = m.group(0)
            onceki_nokta = kod[:i].rstrip(" ").endswith(".")
            if s in anahtar and not onceki_nokta:
                tur = "anahtar"
            elif s == "açık" and satir_basi and re.match(r"açık\s+[\w]", kod[i:]):
                tur = "anahtar"
            elif s == "başlat" and satir_ilk == "değişken" and re.match(r"başlat[ \t]+[^\W\d]", kod[i:]):
                tur = "anahtar"
            elif s == "bitler" and satir_ilk in (None, "açık") and re.match(r"bitler[ \t]+\w+[ \t]*:", kod[i:]):
                tur = "anahtar"
            elif s == "bit" and re.search(r"\d[ \t]+$", kod[:i]):
                tur = "anahtar"
            elif s == "yerleşim" and satir_ilk in ("yapı", "açık") and re.match(r"yerleşim[ \t]+\w", kod[i:]):
                tur = "anahtar"
            elif s == "genişler" and satir_ilk in ("çeşit", "açık") and re.match(r"genişler[ \t]*(uygula\b|//|\n|$)", kod[i:]):
                tur = "anahtar"
            elif s == "kopyasız" and satir_ilk in (None, "açık") and re.match(r"kopyasız[ \t]+yapı\b", kod[i:]):
                tur = "anahtar"
            elif s == "taşı" and not kod[:i].endswith(".") and re.match(r"taşı[ \t]+\w", kod[i:]):
                tur = "anahtar"
            elif s == "büyükUçlu" and re.search(r"[:<][ \t]*$", kod[:i]):
                tur = "anahtar"
            elif s == "güvensiz" and re.match(r'güvensiz[ \t]+("|fonksiyon\b)', kod[i:]):
                tur = "anahtar"
            elif s in ("bellek", "aygıt") and re.match(r"bellek<[^>\n]+>\(|aygıt<", kod[i:]):
                tur = "anahtar"
            elif s in ("ister", "sağlar") and satir_ilk is None and re.match(r'\w+[ \t]+[\w("]', kod[i:]):
                tur = "anahtar"
            elif s == "olarak" and satir_ilk == "kullan":
                tur = "anahtar"
            elif s in TIPLER and not onceki_nokta:
                tur = "tip"
            else:
                tur = "ad"
            if satir_ilk is None:
                satir_ilk = s
            yield (tur, s)
            i += len(s)
            satir_basi = False
            continue
        m = re.match(r"\.\.=|\.\.|->|=>|==|!=|<=|>=|\+=|-=|\*=|/=|%=|\?\?|\?\.|.", kod[i:], re.S)
        yield ("işaret", m.group(0))
        i += len(m.group(0))
        satir_basi = False


def vurgula(kod: str, anahtar: set[str]) -> str:
    """Renkli HTML. Çok satırlı simgeler (metin, yorum) her satırda ayrı kapatılır ki çıktı satırlara bölünebilsin."""
    sinif = {"yorum": "y", "metin": "m", "sayı": "s", "anahtar": "a", "tip": "t"}
    out = []
    for tur, s in entobi_simgeleri(kod, anahtar):
        e = html.escape(s, quote=False)
        if tur in sinif:
            e = "\n".join(f'<span class="{sinif[tur]}">{p}</span>' if p else "" for p in e.split("\n"))
        out.append(e)
    return "".join(out)


# ---------------------------------------------------------------------------
# KILAVUZ.md ayrıştırma
# ---------------------------------------------------------------------------


class Dugum:
    def __init__(self, tur: str, satir: int, **ozellik):
        self.tur = tur
        self.satir = satir
        self.__dict__.update(ozellik)


def ayristir(metin: str) -> list[Dugum]:
    satirlar = metin.splitlines()
    dugumler: list[Dugum] = []
    i = 0
    while i < len(satirlar):
        s = satirlar[i]
        no = i + 1
        if not s.strip():
            i += 1
            continue
        if s.startswith("```"):
            bilgi = s[3:].strip()
            j = i + 1
            icerik = []
            while j < len(satirlar) and satirlar[j].strip() != "```":
                icerik.append(satirlar[j])
                j += 1
            if j >= len(satirlar):
                dur(no, "kod bloğu kapatılmadı")
            parcalar = shlex.split(bilgi) if bilgi else ["metin"]
            tur, secenek, konumsal = parcalar[0], {}, []
            for p in parcalar[1:]:
                if "=" in p:
                    a, d = p.split("=", 1)
                    secenek.setdefault(a, []).append(d)
                else:
                    konumsal.append(p)
            dugumler.append(Dugum("kod", no, dil=tur, secenek=secenek, konumsal=konumsal, icerik="\n".join(icerik) + "\n"))
            i = j + 1
            continue
        m = re.match(r"^<!--\s*(.*?)\s*-->$", s)
        if m:
            dugumler.append(Dugum("yönerge", no, metin=m.group(1)))
            i += 1
            continue
        m = re.match(r"^(#{1,3}) (.+)$", s)
        if m:
            dugumler.append(Dugum("başlık", no, duzey=len(m.group(1)), metin=m.group(2).strip()))
            i += 1
            continue
        if s.startswith("|"):
            satirlar_t = []
            while i < len(satirlar) and satirlar[i].startswith("|"):
                satirlar_t.append(satirlar[i])
                i += 1
            dugumler.append(Dugum("tablo", no, satirlar=satirlar_t))
            continue
        if re.match(r"^(- |\d+\. )", s):
            sirali = bool(re.match(r"^\d+\. ", s))
            ogeler = []
            while i < len(satirlar):
                t = satirlar[i]
                if re.match(r"^(- |\d+\. )", t):
                    ogeler.append(re.sub(r"^(- |\d+\. )", "", t))
                elif t.startswith("  ") and t.strip() and ogeler:
                    ogeler[-1] += " " + t.strip()
                else:
                    break
                i += 1
            dugumler.append(Dugum("liste", no, sirali=sirali, ogeler=ogeler))
            continue
        if s.startswith("> "):
            parca = []
            while i < len(satirlar) and satirlar[i].startswith(">"):
                parca.append(satirlar[i][1:].strip())
                i += 1
            dugumler.append(Dugum("not", no, metin=" ".join(parca)))
            continue
        parca = []
        while i < len(satirlar):
            t = satirlar[i]
            if not t.strip() or t.startswith(("```", "#", "|", "> ", "<!--")) or re.match(r"^(- |\d+\. )", t):
                break
            parca.append(t.strip())
            i += 1
        dugumler.append(Dugum("paragraf", no, metin=" ".join(parca)))
    return dugumler


# ---------------------------------------------------------------------------
# Örnekleri çalıştırma
# ---------------------------------------------------------------------------


class Calistirici:
    def __init__(self, entobi: Path, calisma: Path):
        self.entobi = entobi
        self.calisma = calisma
        self.proje = calisma / "proje"
        if self.proje.exists():
            shutil.rmtree(self.proje)
        self.proje.mkdir(parents=True)
        bin_klasoru = calisma / "bin"
        bin_klasoru.mkdir(exist_ok=True)
        bag = bin_klasoru / "entobi"
        if bag.exists() or bag.is_symlink():
            bag.unlink()
        bag.symlink_to(entobi)
        ev = calisma / "ev"
        ev.mkdir(exist_ok=True)
        self.ortam = dict(os.environ)
        self.ortam.update({"PATH": f"{bin_klasoru}:{os.environ.get('PATH', '/usr/bin:/bin')}", "HOME": str(ev), "NO_COLOR": "1"})
        for ad in ("ENTOBI_ISTATISTIK", "ENTOBI_GC_STRES"):
            self.ortam.pop(ad, None)
        self.sayac = {"entobi": 0, "kabuk": 0, "etkileşimli": 0, "web": 0, "dosya": 0}
        self.kabuk_komutlari: list[str] = []

    def temizle(self, metin: str) -> str:
        """Makineye özgü mutlak yolları okurun anlayacağı '~/proje' ile değiştirir."""
        for yol in sorted({str(self.proje.resolve()), str(self.proje)}, key=len, reverse=True):
            metin = metin.replace(yol, "~/proje")
        return metin

    def entobi_blogu(self, d: Dugum) -> None:
        dosya = d.secenek.get("dosya", ["ornek.ent"])[0]
        yol = self.proje / dosya
        yol.parent.mkdir(parents=True, exist_ok=True)
        yol.write_text(d.icerik, encoding="utf-8")
        varsayilan = {"entobi": 0, "entobi-uyarı": 0, "entobi-hata": 1, "entobi-panik": 101}[d.dil]
        beklenen = int(d.secenek.get("çıkış", [varsayilan])[0])
        try:
            r = subprocess.run(
                [str(self.entobi), dosya], cwd=self.proje, stdin=subprocess.DEVNULL, capture_output=True, text=True,
                timeout=ZAMAN_SINIRI, env=self.ortam,
            )
        except subprocess.TimeoutExpired:
            dur(d.satir, f"{d.dil} bloğu {ZAMAN_SINIRI} sn içinde bitmedi")
        out, err = self.temizle(r.stdout), self.temizle(r.stderr)
        rapor = f"--- çıktı ---\n{out}--- hata akışı ---\n{err}"
        if r.returncode != beklenen:
            dur(d.satir, f"{d.dil} bloğu {r.returncode} ile bitti, beklenen {beklenen}", rapor)
        if d.dil == "entobi" and err:
            dur(d.satir, "entobi bloğu tanı ya da uyarı verdi (bilerek ise ```entobi-uyarı / -hata / -panik yazın)", rapor)
        if d.dil == "entobi-uyarı" and not re.search(r"^uyarı\[", err, re.M):
            dur(d.satir, "entobi-uyarı bloğu uyarı vermedi", rapor)
        if d.dil == "entobi-hata" and not re.search(r"^hata(\[|: )", err, re.M):
            dur(d.satir, "entobi-hata bloğu tanı vermedi (bilerek hata gösteren örnek derlendi ya da çalıştı)", rapor)
        if d.dil == "entobi-panik" and not re.search(r"^panik: ", err, re.M):
            dur(d.satir, "entobi-panik bloğu panik vermedi", rapor)
        d.cikti = err + out if d.dil == "entobi-uyarı" else out + err
        d.derleme_hatasi = d.dil == "entobi-hata" and bool(re.search(r"^hata\[", err, re.M))
        self.sayac["entobi"] += 1

    def kabuk_blogu(self, d: Dugum) -> None:
        d.komutlar = []
        for k, s in enumerate(d.icerik.splitlines()):
            if not s.strip():
                continue
            if not s.startswith("$ "):
                dur(d.satir + k + 1, "kabuk bloğunda her satır '$ komut' olmalı; çıktı elle yazılmaz")
            komut, _, ek = s[2:].partition("  #!")
            komut = komut.rstrip()
            secenek = dict(x.split("=", 1) for x in ek.split())
            beklenen = int(secenek.get("çıkış", "0"))
            try:
                r = subprocess.run(
                    ["bash", "-c", komut], cwd=self.proje, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                    stderr=subprocess.STDOUT, text=True, timeout=ZAMAN_SINIRI, env=self.ortam,
                )
            except subprocess.TimeoutExpired:
                dur(d.satir + k + 1, f"komut {ZAMAN_SINIRI} sn içinde bitmedi: {komut}")
            cikti = self.temizle(r.stdout)
            if r.returncode != beklenen:
                dur(d.satir + k + 1, f"komut {r.returncode} ile bitti, beklenen {beklenen}: {komut}", cikti)
            satirlar = cikti.rstrip("\n").splitlines() if cikti.strip() else []
            atlanan = 0
            if "son" in secenek and len(satirlar) > int(secenek["son"]):
                atlanan = len(satirlar) - int(secenek["son"])
                satirlar = satirlar[atlanan:]
            if "baş" in secenek and len(satirlar) > int(secenek["baş"]):
                atlanan = len(satirlar) - int(secenek["baş"])
                satirlar = satirlar[: int(secenek["baş"])]
            d.komutlar.append({"komut": komut, "cikti": "\n".join(satirlar), "kod": r.returncode, "atlanan": atlanan,
                               "son": "son" in secenek})
            self.kabuk_komutlari.append(komut)
        self.sayac["kabuk"] += len(d.komutlar)

    def etkilesimli_blogu(self, d: Dugum) -> None:
        girdiler = d.icerik.splitlines()
        try:
            r = subprocess.run(
                [str(self.entobi)], cwd=self.proje, input="\n".join(girdiler) + "\n", stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT, text=True, timeout=ZAMAN_SINIRI, env=self.ortam,
            )
        except subprocess.TimeoutExpired:
            dur(d.satir, "etkileşimli kabuk bitmedi")
        if r.returncode != 0:
            dur(d.satir, f"etkileşimli kabuk {r.returncode} ile bitti", r.stdout)
        cikti = self.temizle(r.stdout)
        parcalar = re.split(r"(entobi> |   \.\.\.> )", cikti)
        dokum = [parcalar[0]]
        k = 0
        for j in range(1, len(parcalar), 2):
            istem, sonra = parcalar[j], parcalar[j + 1]
            if k < len(girdiler):
                dokum.append(("girdi", istem, girdiler[k]))
                k += 1
            else:
                dokum.append(("son", istem, ""))
            dokum.append(sonra)
        if k != len(girdiler):
            dur(d.satir, f"etkileşimli kabuk {len(girdiler)} girdinin yalnız {k} tanesini okudu", cikti)
        d.dokum = dokum
        d.cikti = cikti
        self.sayac["etkileşimli"] += 1

    def web_blogu(self, d: Dugum) -> None:
        dosya = d.secenek.get("dosya", ["sunucu.ent"])[0]
        (self.proje / dosya).write_text(d.icerik, encoding="utf-8")
        if f"sunucuBaşlat({WEB_PORTU}" not in d.icerik:
            dur(d.satir, f"entobi-web örneği {WEB_PORTU} portunu kullanmalı")
        with socket.socket() as s:
            s.settimeout(1)
            if s.connect_ex(("127.0.0.1", WEB_PORTU)) == 0:
                dur(d.satir, f"{WEB_PORTU} portu başka bir program tarafından kullanılıyor; onu kapatıp yeniden deneyin")
        p = subprocess.Popen(
            [str(self.entobi), dosya], cwd=self.proje, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True, env=self.ortam,
        )
        gunluk: list[str] = []
        ilk = p.stdout.readline()
        gunluk.append(ilk)
        if "localhost:" not in ilk:
            p.kill()
            dur(d.satir, "sunucu başlamadı", ilk + p.stdout.read())
        okuyucu = threading.Thread(target=lambda: gunluk.extend(p.stdout), daemon=True)
        okuyucu.start()
        yanitlar = []
        try:
            for istek in d.secenek.get("istek", []):
                yontem, _, kalan = istek.partition(" ")
                yol, _, govde = kalan.partition(" ")
                basliklar = {"Host": f"localhost:{WEB_PORTU}"}
                if govde:
                    basliklar["Content-Type"] = "application/x-www-form-urlencoded"
                # Tarayıcı gibi: adresteki Türkçe harfler yüzde kodlarıyla gönderilir.
                kodlu = urllib.parse.quote(yol, safe="/?&=%+:")
                c = http.client.HTTPConnection("127.0.0.1", WEB_PORTU, timeout=10)
                try:
                    c.request(yontem, kodlu, body=govde.encode() if govde else None, headers=basliklar)
                    y = c.getresponse()
                    yanit_govde = y.read().decode("utf-8")
                except OSError as e:
                    dur(d.satir, f"web isteği başarısız: {istek}: {e}", "".join(gunluk))
                finally:
                    c.close()
                konum = y.getheader("Location")
                yanitlar.append({"istek": istek, "durum": f"{y.status} {y.reason}", "konum": konum, "govde": yanit_govde,
                                 "tur": y.getheader("Content-Type")})
        finally:
            time.sleep(0.3)
            p.terminate()
            p.wait(timeout=10)
            okuyucu.join(timeout=5)
        beklenen = [int(x) for x in d.secenek.get("durumlar", [""])[0].split(",") if x]
        if beklenen and [int(y["durum"].split()[0]) for y in yanitlar] != beklenen:
            dur(d.satir, f"web yanıt kodları beklenenden farklı: {[y['durum'] for y in yanitlar]}")
        d.gunluk = self.temizle("".join(gunluk))
        d.yanitlar = yanitlar
        d.cikti = d.gunluk + "".join(y["govde"] for y in yanitlar)
        self.sayac["web"] += 1

    def dosya_blogu(self, d: Dugum) -> None:
        if not d.konumsal:
            dur(d.satir, f"{d.dil} bloğu dosya yolu ister: ```{d.dil} klasör/ad.ent")
        yol = self.proje / d.konumsal[0]
        yol.parent.mkdir(parents=True, exist_ok=True)
        yol.write_text(d.icerik, encoding="utf-8")
        self.sayac["dosya"] += 1


def iddialari_denetle(d: Dugum, anahtar: set[str]) -> None:
    """'// → X' yorumları: X bloğun çıktısında geçmeli."""
    if not d.dil.startswith("entobi") or d.dil == "entobi-dosya":
        return
    for tur, s in entobi_simgeleri(d.icerik, anahtar):
        if tur != "yorum":
            continue
        m = re.match(r"//\s*→\s*(.+)$", s)
        if m and m.group(1).strip() not in d.cikti:
            dur(d.satir, f"yorumdaki iddia çıktıda yok: '→ {m.group(1).strip()}'", d.cikti)


# ---------------------------------------------------------------------------
# Kapsam denetimi
# ---------------------------------------------------------------------------


def bolgeler(metin: str) -> dict[str, str]:
    """<!-- kapsam: ad --> … sonraki kapsam işaretine kadar olan metinler (aynı ad birden çok kez olabilir)."""
    sonuc: dict[str, str] = {}
    isaretler = list(re.finditer(r"<!--\s*kapsam(?::\s*([\w-]+))?(-son)?\s*-->", metin))
    for k, m in enumerate(isaretler):
        if not m.group(1):
            continue
        son = isaretler[k + 1].start() if k + 1 < len(isaretler) else len(metin)
        sonuc[m.group(1)] = sonuc.get(m.group(1), "") + metin[m.end() : son]
    return sonuc


def kod_parcalari(metin: str) -> str:
    """Bir bölgedeki satır içi kodlar ve kod blokları (adlar yalnız bunlarda aranır)."""
    bloklar = re.findall(r"```[^\n]*\n(.*?)\n```", metin, re.S)
    temiz = re.sub(r"```[^\n]*\n.*?\n```", "", metin, flags=re.S)
    satir_ici = re.findall(r"`([^`]+)`", temiz)
    return "\n".join(bloklar + satir_ici)


def gecer_mi(ad: str, metin: str) -> bool:
    if re.match(r"^\w+$", ad):
        return re.search(rf"(?<!\w){re.escape(ad)}(?!\w)", metin) is not None
    return ad in metin


def kapsam_denetle(kaynak: str, dugumler: list[Dugum], cal: Calistirici, anahtar: list[str]) -> dict:
    bolge = bolgeler(kaynak)
    eksik: list[str] = []
    rapor: dict[str, tuple[int, int]] = {}

    def bolge_kodu(ad: str) -> str:
        if ad not in bolge:
            if f"kapsam bölgesi yok: <!-- kapsam: {ad} -->" not in eksik:
                eksik.append(f"kapsam bölgesi yok: <!-- kapsam: {ad} -->")
            return ""
        return kod_parcalari(bolge[ad])

    # Yerleşikler
    ciftler, birakilan = yerlesikler()
    bulunan = 0
    for kume, ad in ciftler:
        if gecer_mi(ad, bolge_kodu(f"yerleşik-{kume}")):
            bulunan += 1
        else:
            eksik.append(f"yerleşik '{ad}' ({kume}) kılavuzun 'yerleşik-{kume}' bölgesinde yok")
    rapor["yerleşik"] = (bulunan, len(ciftler))

    # Anahtar sözcükler: hem tabloda hem çalışan bir örnekte
    anahtar_kume = set(anahtar)
    ornek_anahtar: set[str] = set()
    for d in dugumler:
        if d.tur == "kod" and d.dil in ("entobi", "entobi-uyarı", "entobi-panik", "entobi-dosya", "entobi-web", "etkileşimli"):
            for tur, s in entobi_simgeleri(d.icerik, anahtar_kume):
                if tur == "anahtar":
                    ornek_anahtar.add(s)
    sozcukler = anahtar + baglamsal_sozcukler()
    tablo = bolge_kodu("anahtar")
    bulunan = 0
    for s in sozcukler:
        ok = True
        if not gecer_mi(s, tablo):
            eksik.append(f"anahtar sözcük '{s}' anahtar sözcük tablosunda yok")
            ok = False
        if s not in ornek_anahtar:
            eksik.append(f"anahtar sözcük '{s}' çalışan hiçbir örnekte geçmiyor")
            ok = False
        bulunan += ok
    rapor["anahtar sözcük"] = (bulunan, len(sozcukler))

    # Komutlar ve bayraklar
    kumeler, bayraklar = cli_komutlari()
    kosulan = [shlex.split(k) for k in cal.kabuk_komutlari]
    kosulan_entobi = [a[a.index("entobi") :] for a in kosulan if "entobi" in a]
    tum_metin = kod_parcalari(kaynak)
    bulunan, toplam = 0, 0
    for adlar in kumeler:
        toplam += 1
        # Dil sunucusuyla düzenleyici konuşur, okur elle koşmaz: adının geçmesi yeter.
        elle_degil = adlar[0] == "sunucu" and "entobi sunucu" in tum_metin
        if elle_degil or any(len(a) > 1 and a[1] == adlar[0] for a in kosulan_entobi):
            bulunan += 1
        else:
            eksik.append(f"komut 'entobi {adlar[0]}' hiçbir kabuk örneğinde koşulmadı")
        for takma in adlar[1:]:
            toplam += 1
            if gecer_mi(takma, tum_metin) or takma in tum_metin:
                bulunan += 1
            else:
                eksik.append(f"komutun takma adı '{takma}' kılavuzda geçmiyor")
    toplam += 2
    if any(len(a) > 1 and a[1].endswith(".ent") for a in kosulan_entobi):
        bulunan += 1
    else:
        eksik.append("'entobi dosya.ent' biçimi hiçbir kabuk örneğinde koşulmadı")
    if any(d.tur == "kod" and d.dil == "etkileşimli" for d in dugumler):
        bulunan += 1
    else:
        eksik.append("etkileşimli kabuk (bağımsız değişkensiz 'entobi') örneği yok")
    takma_bayrak = {t for adlar in kumeler for t in adlar[1:]}
    for b in bayraklar:
        if b in takma_bayrak:
            continue  # sürüm/yardım takma adı: yukarıda takma ad olarak sayıldı
        toplam += 1
        if any(b in a for a in kosulan_entobi):
            bulunan += 1
        else:
            eksik.append(f"bayrak '{b}' hiçbir kabuk örneğinde koşulmadı")
    rapor["komut, takma ad ve bayrak"] = (bulunan, toplam)

    # Ortam değişkenleri
    ortam = bolge_kodu("ortam")
    adlar = ortam_degiskenleri()
    bulunan = sum(gecer_mi(a, ortam) for a in adlar)
    eksik += [f"ortam değişkeni '{a}' kılavuzun 'ortam' bölgesinde yok" for a in adlar if not gecer_mi(a, ortam)]
    rapor["ortam değişkeni"] = (bulunan, len(adlar))

    # Standart modüller
    bulunan, toplam = 0, 0
    giris_adlari = modul_adlari(KOK / "standart/giris.ent", hepsi_acik=True) + ["Hata", "neden", "iz"]
    for modul, adlar in [("giriş", giris_adlari)] + [
        (p.stem, modul_adlari(p, hepsi_acik=p.stem == "kume")) for p in sorted((KOK / "standart").glob("*.ent")) if p.stem not in ("giris", "sayi", "uclar", "para")
    ]:
        kod = bolge_kodu(f"modül-{modul}")
        for a in adlar:
            toplam += 1
            if gecer_mi(a, kod):
                bulunan += 1
            else:
                eksik.append(f"standart/{modul}: '{a}' kılavuzun 'modül-{modul}' bölgesinde yok")
    rapor["standart modül adı"] = (bulunan, toplam)

    return {"rapor": rapor, "eksik": eksik, "birakilan": birakilan}


# ---------------------------------------------------------------------------
# HTML
# ---------------------------------------------------------------------------


def satir_ici(metin: str, anahtar: set[str]) -> str:
    """Satır içi biçim: `kod`, **kalın**, *eğik*, [bağ](#kimlik). Kod parçaları önce yer tutucuya alınır ki
    kalın yazı bir kod parçasını da kapsayabilsin (**`hata: …`**)."""
    kodlar: list[str] = []

    def tut(m: re.Match) -> str:
        kodlar.append(f"<code>{html.escape(m.group(1), quote=False)}</code>")
        return f"\x00{len(kodlar) - 1}\x00"

    e = html.escape(re.sub(r"`([^`]+)`", tut, metin), quote=False)
    e = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", e)
    e = re.sub(r"(?<![\w*])\*(?!\s)(.+?)(?<!\s)\*(?![\w*])", r"<em>\1</em>", e)
    e = re.sub(r"\[([^\]]+)\]\((#[\w-]+)\)", r'<a href="\2">\1</a>', e)
    return re.sub(r"\x00(\d+)\x00", lambda m: kodlar[int(m.group(1))], e)


def tablo_html(satirlar: list[str], anahtar: set[str]) -> str:
    def hucreler(s: str) -> list[str]:
        s = s.strip()
        if s.startswith("|"):
            s = s[1:]
        if s.endswith("|") and not s.endswith("\\|"):
            s = s[:-1]
        return [h.strip().replace("\\|", "|") for h in re.split(r"(?<!\\)\|", s)]

    bas = hucreler(satirlar[0])
    govde = [hucreler(s) for s in satirlar[2:]]
    sinif = " genis" if len(bas) >= 4 else ""
    out = [f'<table class="tablo{sinif}"><thead><tr>']
    out += [f"<th>{satir_ici(h, anahtar)}</th>" for h in bas]
    out.append("</tr></thead><tbody>")
    for r in govde:
        out.append("<tr>" + "".join(f"<td>{satir_ici(h, anahtar)}</td>" for h in r) + "</tr>")
    out.append("</tbody></table>")
    return "".join(out)


def kutu(etiket: str, sinif: str, icerik_html: str) -> str:
    """Her satır ayrı bir blok: uzun satır sarılınca devamı içeriden başlar (asılı girinti)."""
    satirlar = "".join(f'<span class="sat">{s}</span>' for s in icerik_html.split("\n"))
    return f'<div class="kutu {sinif}"><div class="etiket">{etiket}</div><pre>{satirlar}</pre></div>'


def ornek(parcalar: list[str]) -> str:
    """Örnek kutularını bir arada tutar; uzun örnekler (yaklaşık yarım sayfadan uzun) sayfa arasında bölünebilir."""
    icerik = "".join(parcalar)
    satir = len(re.findall(r"\n", icerik)) + 2 * len(parcalar)
    sinif = "ornek uzun" if satir > 34 else "ornek"
    return f'<div class="{sinif}">{icerik}</div>'


def kod_html(d: Dugum, anahtar: set[str]) -> str:
    esc = lambda s: html.escape(s, quote=False)  # noqa: E731
    govde = d.icerik.rstrip("\n")
    if d.dil in ("entobi", "entobi-uyarı", "entobi-hata", "entobi-panik"):
        dosya = d.secenek.get("dosya", [None])[0]
        etiket = f"Program: {dosya}" if dosya else "Program"
        parca = [kutu(etiket, "kod", vurgula(govde, anahtar))]
        cikti = d.cikti.rstrip("\n")
        if d.dil == "entobi-hata" and d.derleme_hatasi:
            parca.append(kutu("Derleyicinin yanıtı (program çalışmadı)", "tani", esc(cikti)))
        elif d.dil == "entobi-panik":
            parca.append(kutu("Çıktı (program panikle durdu)", "tani", esc(cikti)))
        elif d.dil == "entobi-hata":
            parca.append(kutu("Çıktı (program hatayla bitti)", "tani", esc(cikti)))
        elif d.dil == "entobi-uyarı":
            parca.append(kutu("Uyarı ve çıktı", "uyari", esc(cikti)))
        elif cikti:
            parca.append(kutu("Çıktı", "cikti", esc(cikti)))
        else:
            parca.append(kutu("Çıktı", "cikti bos", "<span class=\"soluk\">(bu program bir şey yazmaz)</span>"))
        return ornek(parca)
    if d.dil == "entobi-dosya":
        return ornek([kutu("Dosya: " + esc(d.konumsal[0]), "kod", vurgula(govde, anahtar))])
    if d.dil == "dosya":
        return ornek([kutu("Dosya: " + esc(d.konumsal[0]), "kod duz", esc(govde))])
    if d.dil == "kalıp":
        return f'<div class="ornek">{kutu("Yazım kalıbı", "kalip", vurgula(govde, anahtar))}</div>'
    if d.dil == "metin":
        return f'<div class="ornek">{kutu("", "kod duz", esc(govde))}</div>'
    if d.dil == "kabuk":
        satirlar = []
        for k in d.komutlar:
            satirlar.append(f'<span class="istem">$ </span><span class="komut">{esc(k["komut"])}</span>')
            if k["atlanan"] and k["son"]:
                satirlar.append(f'<span class="soluk">… (ilk {k["atlanan"]} satır gösterilmedi)</span>')
            if k["cikti"]:
                satirlar.append(esc(k["cikti"]))
            elif k["kod"] == 0:
                satirlar.append('<span class="soluk">(çıktı yok)</span>')
            if k["atlanan"] and not k["son"]:
                satirlar.append(f'<span class="soluk">… (son {k["atlanan"]} satır gösterilmedi)</span>')
            if k["kod"] != 0:
                satirlar.append(f'<span class="soluk">(çıkış kodu: {k["kod"]})</span>')
        return ornek([kutu("Terminal", "terminal", chr(10).join(satirlar))])
    if d.dil == "etkileşimli":
        out = []
        for p in d.dokum:
            if isinstance(p, tuple):
                tur, istem, girdi = p
                if tur == "girdi":
                    out.append(f'<span class="istem">{esc(istem)}</span><span class="komut">{vurgula(girdi, anahtar)}</span>\n')
                else:
                    out.append(f'<span class="istem">{esc(istem)}</span><span class="soluk">(Ctrl+D)</span>')
            else:
                out.append(esc(p))
        return ornek([kutu("Etkileşimli kabuk", "terminal", "".join(out).rstrip())])
    if d.dil == "entobi-web":
        dosya = d.secenek.get("dosya", ["sunucu.ent"])[0]
        parca = [kutu(f"Program: {esc(dosya)}", "kod", vurgula(govde, anahtar))]
        parca.append(kutu(f"Terminal: entobi {esc(dosya)} (sunucunun yazdıkları)", "terminal", esc(d.gunluk.rstrip())))
        for y in d.yanitlar:
            yontem, _, kalan = y["istek"].partition(" ")
            yol, _, govde_i = kalan.partition(" ")
            istek = f"{yontem} {yol}" + (f"  (form: {urllib.parse.unquote_plus(govde_i)})" if govde_i else "")
            ust = f'<span class="komut">{esc(istek)}</span>  →  {esc(y["durum"])}'
            if y["konum"]:
                ust += f"  (Location: {esc(y['konum'])})"
            govde_y = esc(y["govde"]) if y["govde"] else '<span class="soluk">(boş gövde)</span>'
            parca.append(kutu("Tarayıcının aldığı yanıt", "cikti", ust + "\n" + govde_y))
        return ornek(parca)
    raise UretimHatasi(f"KILAVUZ.md:{d.satir}: bilinmeyen kod bloğu türü '{d.dil}'")


def numarala(dugumler: list[Dugum]) -> list[dict]:
    """Başlıklara numara ve kimlik verir; içindekiler girdilerini döndürür."""
    bolum, kesim, ek = 0, 0, False
    girdiler = []
    for d in dugumler:
        if d.tur != "başlık":
            continue
        if d.duzey == 1:
            m = re.match(r"^Ek ([A-Z])\. (.+)$", d.metin)
            if m:
                ek = True
                d.no, d.ad, d.kimlik = f"Ek {m.group(1)}", m.group(2), f"ek-{m.group(1).lower()}"
            else:
                bolum += 1
                d.no, d.ad, d.kimlik = str(bolum), d.metin, f"b{bolum}"
            kesim = 0
            girdiler.append({"duzey": 1, "no": d.no, "ad": d.ad, "kimlik": d.kimlik, "sayfa": None})
        elif d.duzey == 2:
            kesim += 1
            if ek:
                d.no, d.ad, d.kimlik = "", d.metin, f"e{d.satir}"
            else:
                d.no, d.ad, d.kimlik = f"{bolum}.{kesim}", d.metin, f"b{bolum}-{kesim}"
            girdiler.append({"duzey": 2, "no": d.no, "ad": d.ad, "kimlik": d.kimlik, "sayfa": None})
        else:
            d.no, d.ad, d.kimlik = "", d.metin, f"s{d.satir}"
    return girdiler


def html_uret(dugumler: list[Dugum], girdiler: list[dict], degerler: dict, anahtar: set[str]) -> str:
    def yerlestir(s: str) -> str:
        return re.sub(r"\{\{(\w+)\}\}", lambda m: str(degerler[m.group(1)]), s)

    govde: list[str] = []
    for d in dugumler:
        if d.tur == "başlık":
            ad = satir_ici(yerlestir(d.ad), anahtar)
            if d.duzey == 1:
                no = d.no if d.no.startswith("Ek") else f"Bölüm {d.no}"
                govde.append(f'<h1 id="{d.kimlik}"><span class="bolum-no">{no}</span><span class="bolum-ad">{ad}</span></h1>')
            elif d.duzey == 2:
                no = f'<span class="no">{d.no}</span> ' if d.no else ""
                govde.append(f'<h2 id="{d.kimlik}">{no}{ad}</h2>')
            else:
                govde.append(f'<h3 id="{d.kimlik}">{ad}</h3>')
        elif d.tur == "paragraf":
            govde.append(f"<p>{satir_ici(yerlestir(d.metin), anahtar)}</p>")
        elif d.tur == "liste":
            et = "ol" if d.sirali else "ul"
            govde.append(f"<{et}>" + "".join(f"<li>{satir_ici(yerlestir(o), anahtar)}</li>" for o in d.ogeler) + f"</{et}>")
        elif d.tur == "tablo":
            govde.append(tablo_html([yerlestir(s) for s in d.satirlar], anahtar))
        elif d.tur == "not":
            govde.append(f'<div class="not">{satir_ici(yerlestir(d.metin), anahtar)}</div>')
        elif d.tur == "kod":
            govde.append(kod_html(d, anahtar))
        elif d.tur == "yönerge" and d.metin == "sayfa":
            govde.append('<div class="sayfa-sonu"></div>')
    # Başlığı kendinden sonraki ilk öğeyle bir arada tut (sayfa sonunda yalnız kalmasın).
    birlesik: list[str] = []
    k = 0
    while k < len(govde):
        g = govde[k]
        if re.match(r"<h[23] ", g) and k + 1 < len(govde) and not govde[k + 1].startswith("<h"):
            birlesik.append(f'<div class="tutucu">{g}{govde[k + 1]}</div>')
            k += 2
            continue
        birlesik.append(g)
        k += 1

    icindekiler = []
    for g in girdiler:
        sayfa = g["sayfa"] if g["sayfa"] is not None else "00"
        no = f'<span class="no">{g["no"]}</span>' if g["no"] else '<span class="no"></span>'
        icindekiler.append(
            f'<li class="d{g["duzey"]}"><a href="#{g["kimlik"]}">{no}<span class="ad">{satir_ici(g["ad"], anahtar)}</span>'
            f'<span class="nokta"></span><span class="sayfa">{sayfa}</span></a></li>'
        )
    stil = STIL.read_text(encoding="utf-8")
    return f"""<!DOCTYPE html>
<html lang="tr">
<head>
<meta charset="utf-8">
<title>Entobi Kullanım Kılavuzu</title>
<style>
{stil}
</style>
</head>
<body>
<section class="kapak">
  <div class="kapak-ust">Entobi {degerler['surum']}</div>
  <div class="kapak-baslik">Entobi<br>Kullanım Kılavuzu</div>
  <p class="kapak-alt">Türkçe programlama dili: terminal komutları, dilin sözcükleri,<br>yerleşik fonksiyonlar ve standart modüller</p>
  <div class="kapak-alt-blok">
    <p>Sürüm {degerler['surum']} · {degerler['tarih']}</p>
    <p class="kapak-not">Bu kılavuzdaki {degerler['ornek_sayisi']} örneğin tamamı kılavuz üretilirken Entobi {degerler['surum']} ile
    çalıştırıldı; gösterilen çıktılar ve hata mesajları o çalıştırmanın gerçek çıktısıdır.</p>
  </div>
</section>
<section class="icindekiler">
<div class="ic-baslik">İçindekiler</div>
<ul>
{"".join(icindekiler)}
</ul>
</section>
<main>
{"".join(birlesik)}
</main>
</body>
</html>
"""


# ---------------------------------------------------------------------------
# PDF
# ---------------------------------------------------------------------------


def chrome_bul() -> str:
    for ad in ("google-chrome-stable", "google-chrome", "chromium", "chromium-browser"):
        p = shutil.which(ad)
        if p:
            return p
    raise UretimHatasi("Chrome bulunamadı (google-chrome-stable ya da chromium gerekir)")


def pdf_bas(html_yolu: Path, pdf_yolu: Path, profil: Path) -> None:
    profil.mkdir(parents=True, exist_ok=True)
    komut = [
        "nice", "-n", "10", chrome_bul(), "--headless=new", "--disable-gpu", "--no-first-run", "--no-default-browser-check",
        "--disable-extensions", f"--user-data-dir={profil}", "--no-pdf-header-footer", "--generate-pdf-document-outline",
        f"--print-to-pdf={pdf_yolu}", html_yolu.as_uri(),
    ]
    if pdf_yolu.exists():
        pdf_yolu.unlink()
    r = subprocess.run(komut, capture_output=True, text=True, timeout=300)
    if r.returncode != 0 or not pdf_yolu.exists() or pdf_yolu.stat().st_size == 0:
        raise UretimHatasi(f"Chrome PDF üretemedi (çıkış {r.returncode})\n{r.stderr[-2000:]}")


def pdf_sayfalari(pdf_yolu: Path) -> list[str]:
    r = subprocess.run(["pdftotext", "-enc", "UTF-8", str(pdf_yolu), "-"], capture_output=True, text=True, check=True)
    return r.stdout.split("\f")


def sayfa_numaralari(pdf_yolu: Path, girdiler: list[dict]) -> list[int]:
    sayfalar = [re.sub(r"\s+", "", s) for s in pdf_sayfalari(pdf_yolu)]

    def anahtar(g: dict) -> str:
        on = (g["no"] if g["no"].startswith("Ek") else f"Bölüm{g['no']}") if g["duzey"] == 1 else g["no"]
        return re.sub(r"\s+", "", on + re.sub(r"`", "", g["ad"]))

    son = anahtar(girdiler[-1])
    ic_son = next((k for k, s in enumerate(sayfalar) if son in s), None)
    if ic_son is None:
        raise UretimHatasi("içindekilerin son girdisi PDF metninde bulunamadı")
    nolar, bas = [], ic_son + 1
    for g in girdiler:
        a = anahtar(g)
        k = next((k for k in range(bas, len(sayfalar)) if a in sayfalar[k]), None)
        if k is None:
            raise UretimHatasi(f"başlık PDF metninde bulunamadı: {g['no']} {g['ad']}")
        nolar.append(k + 1)
        bas = k
    return nolar


def gizlilik_denetle(pdf_yolu: Path, calisma: Path) -> None:
    """PDF metninde ev dizini, geçici klasör, kullanıcı adı ya da e-posta geçmemeli; ham baytlarda da yol geçmemeli
    (ham baytlar sıkıştırılmış veri içerdiği için orada yalnız düz yol ve ad aranır)."""
    metin = "\n".join(pdf_sayfalari(pdf_yolu))
    ham = pdf_yolu.read_bytes().decode("latin-1")
    kullanici = os.environ.get("USER") or Path.home().name
    ortak = [r"/home/", re.escape(str(calisma)), re.escape(str(Path.home())), r"claude-\d+", r"/tmp/"]
    if kullanici:
        ortak.append(re.escape(kullanici))
    denetim = [(metin, "metninde", ortak + [r"home-", r"[\w.+-]+@[\w-]+\.[a-z]{2,}"]), (ham, "ham baytlarında", ortak)]
    for kaynak, ad, desenler in denetim:
        for d in desenler:
            m = re.search(d, kaynak, re.I)
            if m:
                bas = max(0, m.start() - 60)
                raise UretimHatasi(f"gizlilik: PDF {ad} '{d}' deseni geçiyor: …{kaynak[bas:m.end() + 60]!r}…")


# ---------------------------------------------------------------------------


def main() -> int:
    ap = argparse.ArgumentParser(description="Entobi Kullanım Kılavuzu'nu üretir (örnekler gerçekten çalıştırılır).")
    ap.add_argument("--entobi", type=Path, default=KOK / "target/release/entobi", help="entobi ikilisi")
    ap.add_argument("--kaynak", type=Path, default=KAYNAK, help="kılavuz kaynağı (varsayılan: KILAVUZ.md)")
    ap.add_argument("--cikti", type=Path, default=KLASOR / PDF_ADI, help="üretilecek PDF")
    ap.add_argument("--kopya", type=Path, action="append", default=[], help="PDF'in kopyalanacağı ek yol (birden çok olabilir)")
    ap.add_argument("--calisma", type=Path, help="geçici çalışma klasörü (varsayılan: yeni geçici klasör)")
    ap.add_argument("--chrome-profil", type=Path, help="Chrome için geçici kullanıcı klasörü (varsayılan: çalışma klasöründe)")
    ap.add_argument("--tarih", default=datetime.date.today().strftime("%d.%m.%Y"), help="kapaktaki tarih (gg.aa.yyyy)")
    ap.add_argument("--yalniz-denetle", action="store_true", help="örnekleri koş ve kapsamı denetle; PDF üretme")
    ap.add_argument("--dokum", type=Path, help="bütün örneklerin çıktısını gözden geçirmek için bu dosyaya yaz")
    a = ap.parse_args()

    entobi = a.entobi.resolve()
    if not entobi.is_file():
        raise UretimHatasi(f"entobi ikilisi yok: {entobi} (önce: cargo build --release)")
    if not a.yalniz_denetle:
        for arac in ("pdftotext",):
            if not shutil.which(arac):
                raise UretimHatasi(f"'{arac}' bulunamadı (poppler araçları gerekir)")
        chrome_bul()
    global KAYNAK_ADI
    KAYNAK_ADI = a.kaynak.name
    if a.calisma is None:
        # Geçici klasör her durumda silinir; incelemek için --calisma ile kalıcı bir klasör verin.
        with tempfile.TemporaryDirectory(prefix="entobi-kilavuz-") as gecici:
            return uret(a, entobi, Path(gecici).resolve())
    a.calisma.mkdir(parents=True, exist_ok=True)
    return uret(a, entobi, a.calisma.resolve())


def uret(a: argparse.Namespace, entobi: Path, calisma: Path) -> int:
    surum = subprocess.run([str(entobi), "sürüm"], capture_output=True, text=True, check=True).stdout.split()[-1]

    kaynak = a.kaynak.read_text(encoding="utf-8")
    dugumler = ayristir(kaynak)
    anahtar = anahtar_sozcukler()
    anahtar_kume = set(anahtar)
    cal = Calistirici(entobi, calisma)
    onceki: Dugum | None = None
    for d in dugumler:
        if d.tur == "kod":
            if d.dil in ("entobi", "entobi-uyarı", "entobi-hata", "entobi-panik"):
                cal.entobi_blogu(d)
            elif d.dil == "kabuk":
                cal.kabuk_blogu(d)
                d.cikti = "\n".join(k["cikti"] for k in d.komutlar)
            elif d.dil == "etkileşimli":
                cal.etkilesimli_blogu(d)
            elif d.dil == "entobi-web":
                cal.web_blogu(d)
            elif d.dil in ("entobi-dosya", "dosya"):
                cal.dosya_blogu(d)
                d.cikti = ""
            elif d.dil in ("kalıp", "metin"):
                d.cikti = ""
            else:
                dur(d.satir, f"bilinmeyen kod bloğu türü '{d.dil}'")
            iddialari_denetle(d, anahtar_kume)
            onceki = d
        elif d.tur == "yönerge" and d.metin.startswith("çıktıda:"):
            beklenen = d.metin.split(":", 1)[1].strip()
            if onceki is None or beklenen not in onceki.cikti:
                dur(d.satir, f"önceki örneğin çıktısında '{beklenen}' yok", onceki.cikti if onceki else "")

    if a.dokum:
        parca = []
        for d in dugumler:
            if d.tur == "kod" and d.dil not in ("kalıp", "metin", "dosya", "entobi-dosya"):
                if d.dil == "kabuk":
                    govde = "\n".join(f"$ {k['komut']}  [çıkış {k['kod']}]\n{k['cikti']}" for k in d.komutlar)
                else:
                    govde = d.cikti
                parca.append(f"===== KILAVUZ.md:{d.satir} ({d.dil}) =====\n{govde.rstrip()}\n")
        a.dokum.write_text("\n".join(parca), encoding="utf-8")
    k = kapsam_denetle(kaynak, dugumler, cal, anahtar)
    print("Örnekler: " + ", ".join(f"{ad} {n}" for ad, n in cal.sayac.items()))
    print("Kapsam:")
    for ad, (b, t) in k["rapor"].items():
        print(f"  {ad}: {b}/{t}")
    print("Bilerek dışarıda bırakılan yerleşikler:")
    for ad, neden in k["birakilan"]:
        print(f"  {ad}: {neden}")
    if k["eksik"]:
        print("EKSİKLER:", file=sys.stderr)
        for e in k["eksik"]:
            print(f"  - {e}", file=sys.stderr)
        raise UretimHatasi(f"kapsam denetimi: {len(k['eksik'])} eksik")
    if a.yalniz_denetle:
        return 0

    ornek_sayisi = cal.sayac["entobi"] + cal.sayac["kabuk"] + cal.sayac["etkileşimli"] + cal.sayac["web"]
    kapsam_metni = "; ".join(f"{ad} {b}/{t}" for ad, (b, t) in k["rapor"].items())
    degerler = {
        "surum": surum, "tarih": a.tarih, "ornek_sayisi": ornek_sayisi, "kapsam": kapsam_metni,
        "entobi_ornek": cal.sayac["entobi"], "kabuk_ornek": cal.sayac["kabuk"],
        "birakilan": "; ".join(f"`{ad.split(' (')[0]}` ({neden})" for ad, neden in k["birakilan"]),
    }
    girdiler = numarala(dugumler)
    html_yolu = calisma / "kilavuz.html"
    gecici_pdf = calisma / "kilavuz.pdf"
    profil = (a.chrome_profil or calisma / "chrome-profil").resolve()
    nolar: list[int] = []
    for tur in range(4):
        html_yolu.write_text(html_uret(dugumler, girdiler, degerler, anahtar_kume), encoding="utf-8")
        pdf_bas(html_yolu, gecici_pdf, profil)
        yeni = sayfa_numaralari(gecici_pdf, girdiler)
        if yeni == nolar:
            break
        nolar = yeni
        for g, n in zip(girdiler, nolar):
            g["sayfa"] = n
    else:
        raise UretimHatasi("içindekiler sayfa numaraları dört turda oturmadı")
    gizlilik_denetle(gecici_pdf, calisma)
    sayfa = len(pdf_sayfalari(gecici_pdf)) - 1
    a.cikti.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(gecici_pdf, a.cikti)
    print(f"PDF: {a.cikti} ({sayfa} sayfa)")
    for hedef in a.kopya:
        hedef.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(gecici_pdf, hedef)
        print(f"kopya: {hedef}")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except UretimHatasi as e:
        print(f"\nÜRETİM DURDU: {e}", file=sys.stderr)
        sys.exit(1)
