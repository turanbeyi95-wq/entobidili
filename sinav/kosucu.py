#!/usr/bin/env python3
"""Entobi-LLM sınavı koşucusu: modele görev verir, yazdığı programı derleyip gizli vakalarla sınar, kaydeder.

    python3 sinav/kosucu.py --model claude:haiku --ornek 3 --cikti sinav/sonuclar/2026-11-01-haiku
    python3 sinav/kosucu.py --model codex:gpt-6-luna --aile K,P --gorev 'modul_*' --cikti ...
    python3 sinav/kosucu.py --model cozum --cikti /tmp/oz-sinama     # düzeneğin kendi sınaması: %100 olmalı
    python3 sinav/rapor.py sinav/sonuclar/2026-11-01-haiku           # özet rapor

Aileler (belgeler/LLM_SINAVI.md §4):
  K0  rehbersiz, tek deneme (modelin Entobi'yi önceden bilip bilmediği)
  K   rehberli: K1 ilk deneme; K2 derleyici geri bildirimiyle onarım (tam tanı); K2y aynı onarım, tanıdan
      `oneri` ve `duzeltmeler` silinmiş; K3 K2'nin devamı, örnek vakaların sonucu da geri bildirilir
  P   Python karşılaştırması: P1 ilk deneme, P3 sözdizimi + örnek vaka geri bildirimiyle onarım

Kayıt: <cikti>/kayitlar.jsonl (iş başına bir satır; yarıda kalan koşu aynı komutla kaldığı yerden sürer).
Yalnız Python standart kütüphanesi kullanılır.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import datetime
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import urllib.request
from dataclasses import dataclass, field
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ortak  # noqa: E402

REHBER = ortak.KOK / "belgeler" / "DIL_REHBERI.md"
KAYIT_SURUMU = 2
DERLEME_HATALARI = ("derleme", "yapi", "kod_yok")
ONCELIK = ["ic_hata", "cokme", "zaman_asimi", "panik", "hata", "istisna", "yanlis"]

# ---------------------------------------------------------------- istemler

YANIT_ENT = """Yanıt kuralları:
- Görevin istediği bütün dosyaları eksiksiz yaz. Her dosyayı ayrı bir ```entobi kod bloğuna koy ve bloğun ilk
  satırına dosyanın yolunu yaz: `// dosya: ana.ent`, `// dosya: moduller/stok.ent`. Ana program `ana.ent`tir.
- Program standart girdiden okur, standart çıktıya yazar; çıktı biçimine harfi harfine uy.
- Kod bloklarının dışına yazdıkların değerlendirilmez."""

SISTEM_REHBERLI = """Entobi adlı yeni bir programlama dilinde program yazacaksın. Entobi'yi yalnız aşağıdaki dil rehberinden
öğren; rehberde anlatılmayan bir özellik, yöntem ya da kütüphane kullanma.

{yanit}

<rehber>
{rehber}
</rehber>
"""

SISTEM_REHBERSIZ = """Entobi adlı yeni bir programlama dilinde program yazacaksın. Entobi Türkçe anahtar kelimeli, statik tipli
bir dildir; kaynak dosyaları `.ent` uzantılıdır. Elinde başka belge yok; bildiğin kadarıyla yaz.

{yanit}
"""

SISTEM_PYTHON = """Python 3 ile program yazacaksın; yalnız standart kütüphaneyi kullan.

Yanıt kuralları:
- Programı tek bir ```python kod bloğunda eksiksiz yaz.
- Program standart girdiden okur, standart çıktıya yazar; çıktı biçimine harfi harfine uy.
- Kod bloğunun dışına yazdıkların değerlendirilmez.
"""

ISTEK_ONARIM = "Son denemedeki sorunları düzelt ve görevin istediği bütün dosyaları eksiksiz yeniden yaz."


def kes(metin: str, satir: int = 60, harf: int = 4000) -> str:
    s = metin.split("\n")
    kisa = "\n".join(s[:satir])
    if len(kisa) > harf:
        kisa = kisa[:harf]
    if kisa != metin:
        kisa += "\n… (kesildi)"
    return kisa


def bloklari_yaz(dil: str, dosyalar: dict[str, str]) -> str:
    if not dosyalar:
        return "(kod bloğu yoktu)"
    etiket = "entobi" if dil == "entobi" else "python"
    parcalar = []
    for ad, icerik in dosyalar.items():
        govde = icerik if icerik.lstrip().startswith(("// dosya:", "# dosya:")) or dil == "python" else f"// dosya: {ad}\n{icerik}"
        parcalar.append(f"```{etiket}\n{govde.rstrip()}\n```")
    return "\n\n".join(parcalar)


# ---------------------------------------------------------------- kod ayıklama

BLOK = re.compile(r"```[ \t]*([A-Za-z0-9_+-]*)[^\n]*\n(.*?)```", re.S)
BASLIK = re.compile(r"^\s*(?://|#)\s*(?:dosya|file)\s*:\s*(\S+)\s*$", re.I)


def kod_ayikla(metin: str, dil: str, gorev: ortak.Gorev) -> tuple[dict[str, str], list[str]]:
    """Yanıttaki kod bloklarından dosyaları çıkarır. Dönüş: (dosyalar, notlar)."""
    notlar = []
    bloklar = [(m.group(1).lower(), m.group(2)) for m in BLOK.finditer(metin)]
    if dil == "python":
        uygun = [b for (e, b) in bloklar if e in ("python", "py", "python3")] or [b for (e, b) in bloklar if e == ""]
        return ({"ana.py": uygun[0]} if uygun else {}), notlar
    uygun = [b for (e, b) in bloklar if e in ("entobi", "ent", "")]
    if not uygun and bloklar:
        notlar.append("entobi etiketli blok yok; diğer bloklar denendi")
        uygun = [b for (_, b) in bloklar]
    dosyalar: dict[str, str] = {}
    adsizlar = []
    for b in uygun:
        ilk = b.split("\n", 1)[0]
        m = BASLIK.match(ilk)
        if m:
            yol = m.group(1).strip("`'\"")
            if yol.startswith("./"):
                yol = yol[2:]
            if not yol.endswith(".ent") or yol.startswith("/") or ".." in Path(yol).parts:
                notlar.append(f"geçersiz dosya yolu atlandı: {yol}")
                continue
            dosyalar[yol] = b
        else:
            adsizlar.append(b)
    hedefler = [d for d in (gorev.gerekli_dosyalar or ["ana.ent"]) if d not in dosyalar]
    for b in adsizlar:
        if hedefler:
            dosyalar[hedefler.pop(0)] = b
        else:
            notlar.append("başlıksız fazladan blok atlandı")
    return dosyalar, notlar


# ---------------------------------------------------------------- değerlendirme


@dataclass
class Degerlendirme:
    durum: str
    tanilar: list = field(default_factory=list)
    vakalar: list = field(default_factory=list)
    yapi_sorunu: str = ""
    gorunur_gecti: bool = False
    sozlesme: list = field(default_factory=list)  # kütüphane sözleşmesi ihlalleri (olumsuz derleme denetimi)

    @property
    def hata_kodlari(self) -> list[str]:
        return [t.get("kod", "?") for t in self.tanilar if t.get("duzey") == "hata"]

    @property
    def uyari_kodlari(self) -> list[str]:
        return [t.get("kod", "?") for t in self.tanilar if t.get("duzey") != "hata"]

    def kayit(self) -> dict:
        return {
            "durum": self.durum,
            "hata_kodlari": self.hata_kodlari,
            "uyari_kodlari": self.uyari_kodlari,
            "tanilar": self.tanilar,
            "yapi_sorunu": self.yapi_sorunu,
            "gorunur_gecti": self.gorunur_gecti,
            "sozlesme": self.sozlesme,
            "vakalar": self.vakalar,
        }


def _vaka_kaydi(v: ortak.Vaka, sonuc: str, c: ortak.Calisma) -> dict:
    return {
        "ad": v.ad,
        "gorunur": v.gorunur,
        "sonuc": sonuc,
        "cikis": c.cikis_kodu,
        "sure": round(c.sure, 3),
        # Doğru vakanın çıktısı beklenenle aynıdır; saklanmaz (kayıt küçük kalır).
        "stdout": "" if sonuc == "dogru" else kes(c.stdout, 200, 20000),
        "stderr": kes(c.stderr, 60, 4000),
    }


def _ozet_durum(vakalar: list[dict]) -> str:
    if all(v["sonuc"] == "dogru" for v in vakalar):
        return "dogru"
    for d in ONCELIK:
        if any(v["sonuc"] == d for v in vakalar):
            return d
    return "yanlis"


def degerlendir_entobi(entobi: Path, gorev: ortak.Gorev, dosyalar: dict[str, str]) -> Degerlendirme:
    if not dosyalar:
        return Degerlendirme("kod_yok", yapi_sorunu="Yanıtında kod bloğu bulunamadı.")
    eksik = [d for d in gorev.gerekli_dosyalar if d not in dosyalar]
    proje = {**dosyalar, **gorev.surucu_dosyalari()}  # kütüphane görevinde sürücü modelin ana.ent'ini ezer
    if "ana.ent" not in proje:
        eksik = eksik or ["ana.ent"]
    if eksik:
        return Degerlendirme("yapi", yapi_sorunu="Görevin istediği şu dosyalar yanıtında yok: " + ", ".join(eksik) + ".")
    for yol in gorev.bilgi.get("kullanmali", []):
        if not re.search(r'^\s*kullan\s+(?:"' + re.escape(yol) + r'"|' + re.escape(yol) + r")(\s|$)", proje["ana.ent"], re.M):
            return Degerlendirme("yapi", yapi_sorunu=f"ana.ent, görevin istediği modülü kullanmıyor: kullan {yol}")
    with tempfile.TemporaryDirectory(prefix="entobi-sinav-") as t:
        tdir = Path(t)
        try:
            ortak.proje_yaz(tdir, proje)
        except ValueError as e:
            return Degerlendirme("yapi", yapi_sorunu=str(e))
        tanilar, _, _ = ortak.entobi_denetle(entobi, tdir)
        if ortak.hatalar(tanilar):
            return Degerlendirme("derleme", tanilar=tanilar)
        vakalar = []
        for v in gorev.vakalar:
            sonuc, c = ortak.entobi_vaka(entobi, tdir, v)
            vakalar.append(_vaka_kaydi(v, sonuc, c))
    gorunur = [v for v in vakalar if v["gorunur"]]
    durum = _ozet_durum(vakalar)
    ihlaller = ortak.olumsuz_denetle(entobi, gorev, dosyalar) if gorev.olumsuzlar else []
    if ihlaller and durum == "dogru":
        durum = "sozlesme"
    return Degerlendirme(durum, tanilar=tanilar, vakalar=vakalar, sozlesme=ihlaller,
                         gorunur_gecti=all(v["sonuc"] == "dogru" for v in gorunur) and not ihlaller)


def degerlendir_python(gorev: ortak.Gorev, dosyalar: dict[str, str]) -> Degerlendirme:
    if not dosyalar:
        return Degerlendirme("kod_yok", yapi_sorunu="Yanıtında kod bloğu bulunamadı.")
    with tempfile.TemporaryDirectory(prefix="entobi-sinav-py-") as t:
        tdir = Path(t)
        (tdir / "ana.py").write_text(dosyalar["ana.py"], encoding="utf-8")
        c = ortak.calistir(["python3", "-s", "-m", "py_compile", "ana.py"], tdir, "", zaman_siniri=30)
        if c.cikis_kodu != 0:
            msg = ortak.yollari_sadelestir(c.stderr.strip(), tdir)
            return Degerlendirme("derleme", tanilar=[{"duzey": "hata", "kod": "PY", "mesaj": msg}])
        vakalar = []
        for v in gorev.vakalar:
            sonuc, cc = ortak.python_vaka(tdir, v)
            vakalar.append(_vaka_kaydi(v, sonuc, cc))
    gorunur = [v for v in vakalar if v["gorunur"]]
    return Degerlendirme(_ozet_durum(vakalar), vakalar=vakalar, gorunur_gecti=all(v["sonuc"] == "dogru" for v in gorunur))


# ---------------------------------------------------------------- geri bildirim


def tani_satirlari(tanilar: list, yalin: bool) -> str:
    return "\n".join(json.dumps({k: v for k, v in t.items() if not (yalin and k in ("oneri", "duzeltmeler"))},
                                ensure_ascii=False, separators=(",", ":")) for t in tanilar)


def derleme_geri_bildirimi(d: Degerlendirme, dil: str, yalin: bool) -> str:
    if d.durum in ("kod_yok", "yapi"):
        return d.yapi_sorunu
    if dil == "python":
        return "Program derlenmedi (Python sözdizimi hatası):\n```\n" + kes(d.tanilar[0]["mesaj"]) + "\n```"
    return "Program derlenmedi. `entobi denetle --json ana.ent` çıktısı (her satır bir tanı):\n```json\n" + tani_satirlari(d.tanilar, yalin) + "\n```"


def sinama_geri_bildirimi(d: Degerlendirme, gorev: ortak.Gorev, yalin: bool) -> str:
    girdiler = {v.ad: v for v in gorev.vakalar}
    yanlis_gorunur = any(r["gorunur"] and r["sonuc"] != "dogru" for r in d.vakalar)
    parcalar = ["Program çalıştı, ama örnek vakalarda beklenen sonucu vermedi." if yanlis_gorunur else "Program örnek vakaları geçti."]
    for r in d.vakalar:
        if not r["gorunur"] or r["sonuc"] == "dogru":
            continue
        v = girdiler[r["ad"]]
        p = [f"### Örnek vaka {r['ad']}"]
        if v.argumanlar:
            p.append("Komut satırı argümanları: " + " ".join(v.argumanlar))
        p.append("Girdi:\n```\n" + kes(v.girdi.rstrip("\n")) + "\n```")
        p.append("Beklenen çıktı:\n```\n" + kes(ortak.normalize(v.beklenen or "")) + "\n```")
        if r["sonuc"] == "zaman_asimi":
            p.append(f"Program {ortak.ZAMAN_SINIRI:g} saniyede bitmedi; durduruldu. O ana kadarki çıktı:\n```\n{kes(r['stdout'])}\n```")
        else:
            p.append("Programın çıktısı:\n```\n" + kes(ortak.normalize(r["stdout"])) + "\n```")
            if r["cikis"] != 0:
                p.append(f"Çıkış kodu {r['cikis']}. Hata çıktısı:\n```\n{kes(r['stderr'].rstrip())}\n```")
        parcalar.append("\n".join(p))
    if d.sozlesme:
        parcalar.append("Kütüphane görevdeki sözleşmeye uymuyor:\n" + "\n".join(f"- {x}" for x in d.sozlesme))
    # Program çalışınca derleyici uyarılarını da basar; kullanıcı gibi model de onları görür (öneri 005 D3: U014).
    uyarilar = [t for t in d.tanilar if t.get("duzey") != "hata"]
    if uyarilar:
        parcalar.append("Derleyici uyarıları (`entobi denetle --json ana.ent`):\n```json\n" + tani_satirlari(uyarilar, yalin) + "\n```")
    return "\n\n".join(parcalar)


def geri_bildirim(d: Degerlendirme, dil: str, gorev: ortak.Gorev, yalin: bool) -> str:
    if d.durum in DERLEME_HATALARI:
        return derleme_geri_bildirimi(d, dil, yalin)
    return sinama_geri_bildirimi(d, gorev, yalin)


def gorev_istemi(gorev: ortak.Gorev, dil: str, gecmis: list[tuple[dict, Degerlendirme]], yalin: bool) -> str:
    parcalar = ["## Görev\n\n" + gorev.metin.strip()]
    if gecmis:
        parcalar.append("## Önceki denemelerin")
        for i, (dosyalar, d) in enumerate(gecmis, 1):
            parcalar.append(f"### {i}. deneme\n\n{bloklari_yaz(dil, dosyalar)}\n\nSonuç:\n{geri_bildirim(d, dil, gorev, yalin)}")
        parcalar.append("## İstek\n\n" + ISTEK_ONARIM)
    return "\n\n".join(parcalar) + "\n"


# ---------------------------------------------------------------- modeller


@dataclass
class Yanit:
    metin: str
    sure: float
    jeton: dict = field(default_factory=dict)
    maliyet: float = 0.0
    hata: str = ""
    notlar: list = field(default_factory=list)


class ModelHatasi(Exception):
    pass


class YalitimIhlali(Exception):
    """Model araç kullandı (dosya okuma, komut): yalnız verilen metni görmüş sayılmaz, iş geçersizdir."""


class Model:
    ad = "?"

    def __init__(self, ayar):
        self.ayar = ayar
        self.gecici = Path(tempfile.mkdtemp(prefix="llm-sinav-", dir="/tmp" if Path("/tmp").is_dir() else None))
        self.bos_dizin = self.gecici / "bos"  # modelin çalıştığı boş klasör (proje dosyası, CLAUDE.md yok)
        self.bos_dizin.mkdir()

    def cagir(self, sistem: str, istem: str, baglam: dict) -> Yanit:  # pragma: no cover - alt sınıflar
        raise NotImplementedError

    def tekrarla(self, sistem: str, istem: str, baglam: dict) -> Yanit:
        """Geçici hatada üstel bekleyip yeniden dener; kullanım sınırında 15 dakikalık aralarla bekler."""
        bekleme, toplam_bekleme, deneme = 30.0, 0.0, 0
        while True:
            try:
                return self.cagir(sistem, istem, baglam)
            except ModelHatasi as e:
                metin = str(e)
                sinir = bool(re.search(r"limit|kota|quota", metin, re.I))
                if not sinir:
                    deneme += 1
                    if deneme > self.ayar.yeniden_deneme:
                        raise
                bekle = 900.0 if sinir else bekleme
                bekleme = min(bekleme * 2, 900)
                if toplam_bekleme + bekle > self.ayar.en_uzun_bekleme:
                    raise
                toplam_bekleme += bekle
                log(f"model hatası ({metin[:160]}); {bekle:.0f} sn sonra yeniden denenecek")
                time.sleep(bekle)


class ClaudeModel(Model):
    """Claude Code komut satırı: araçsız, CLAUDE.md ve eklentiler kapalı (--safe-mode), boş klasörde."""

    def __init__(self, ayar, model: str):
        super().__init__(ayar)
        self.model = model
        self.ad = f"claude:{model}"
        self._sistem_dosyalari: dict[str, Path] = {}
        self._kilit = threading.Lock()

    def _sistem_dosyasi(self, sistem: str) -> Path:
        anahtar = hashlib.sha256(sistem.encode()).hexdigest()[:16]
        with self._kilit:
            if anahtar not in self._sistem_dosyalari:
                yol = self.gecici / f"sistem-{anahtar}.txt"
                yol.write_text(sistem, encoding="utf-8")
                self._sistem_dosyalari[anahtar] = yol
            return self._sistem_dosyalari[anahtar]

    def cagir(self, sistem, istem, baglam):
        komut = ["claude", "-p", "--safe-mode", "--tools", "", "--no-session-persistence", "--output-format", "json",
                 "--model", self.model, "--system-prompt-file", str(self._sistem_dosyasi(sistem))]
        if self.ayar.efor:
            komut += ["--effort", self.ayar.efor]
        bas = time.monotonic()
        try:
            p = subprocess.run(komut, input=istem, capture_output=True, text=True, cwd=self.bos_dizin, timeout=self.ayar.model_zaman_siniri)
        except subprocess.TimeoutExpired:
            raise ModelHatasi("zaman aşımı")
        sure = time.monotonic() - bas
        try:
            d = json.loads(p.stdout)
        except json.JSONDecodeError:
            raise ModelHatasi(f"JSON değil (çıkış {p.returncode}): {p.stdout[-300:]} {p.stderr[-300:]}")
        if d.get("is_error") or d.get("subtype") != "success":
            raise ModelHatasi(f"{d.get('api_error_status')} {str(d.get('result'))[:300]}")
        u = d.get("usage") or {}
        jeton = {k: u.get(k, 0) for k in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens")}
        jeton["thinking_tokens"] = (u.get("output_tokens_details") or {}).get("thinking_tokens", 0)
        modeller = list((d.get("modelUsage") or {}).keys())
        return Yanit(metin=d.get("result") or "", sure=sure, jeton=jeton, maliyet=float(d.get("total_cost_usd") or 0), notlar=modeller)


class CodexModel(Model):
    """Codex komut satırı: kabuk aracı kapalı, salt okunur, kalıcı oturum yok, boş klasörde."""

    KAPALI = ["shell_tool", "code_mode_host", "apps", "plugins", "browser_use", "computer_use", "image_generation", "in_app_browser"]

    def __init__(self, ayar, model: str):
        super().__init__(ayar)
        self.model = model
        self.ad = f"codex:{model}"

    def cagir(self, sistem, istem, baglam):
        cikti = Path(tempfile.mkstemp(prefix="codex-", suffix=".md", dir=self.gecici)[1])
        # --ignore-user-config: kullanıcı ayarındaki MCP sunucuları (Node REPL gibi) ve kurallar yüklenmez.
        komut = ["codex", "exec", "--skip-git-repo-check", "--ephemeral", "--ignore-user-config", "--ignore-rules", "-s", "read-only",
                 "-C", str(self.bos_dizin), "--json",
                 "-o", str(cikti), "-m", self.model]
        for k in self.KAPALI:
            komut += ["--disable", k]
        if self.ayar.efor:
            komut += ["-c", f'model_reasoning_effort="{self.ayar.efor}"']
        komut.append("-")
        bas = time.monotonic()
        try:
            p = subprocess.run(komut, input=sistem + "\n\n" + istem, capture_output=True, text=True, cwd=self.bos_dizin,
                               timeout=self.ayar.model_zaman_siniri)
        except subprocess.TimeoutExpired:
            raise ModelHatasi("zaman aşımı")
        sure = time.monotonic() - bas
        metin = cikti.read_text(encoding="utf-8") if cikti.exists() else ""
        cikti.unlink(missing_ok=True)
        jeton, araclar, hata = {}, [], ""
        for satir in p.stdout.splitlines():
            try:
                o = json.loads(satir)
            except json.JSONDecodeError:
                continue
            if o.get("type") == "turn.completed":
                jeton = o.get("usage") or {}
            elif o.get("type") in ("turn.failed", "error"):
                hata = json.dumps(o, ensure_ascii=False)[:300]
            elif o.get("type") == "item.completed":
                tur = (o.get("item") or {}).get("type")
                # "error" öğesi kapatılan özelliğin bildirimidir ("code-mode host is disabled"), araç kullanımı değil.
                if tur not in ("agent_message", "reasoning", "error", "todo_list"):
                    araclar.append(tur)
        if p.returncode != 0 or (hata and not metin):
            raise ModelHatasi(f"codex çıkış {p.returncode}: {hata or p.stderr[-300:]}")
        if araclar:
            raise YalitimIhlali(f"codex araç kullandı: {sorted(set(araclar))}")
        return Yanit(metin=metin, sure=sure, jeton=jeton)


class AgyModel(Model):
    """Antigravity komut satırı (`agy`, Google hesabıyla Gemini). Başsız kipte bile kabuk ve dosya araçlarını izinsiz
    çalıştırabildiği için (12.12 denendi: `ls -la`, `/etc/hostname` okundu) bwrap kutusunda koşar: yalnız boş klasör,
    kendi durum klasörleri (~/.gemini, ~/.config/antigravity) ve ağ görünür. Araç kullanan tur YalitimIhlali olur."""

    ARG_SINIRI = 128 * 1024 - 1024  # Linux'ta tek argümanın sınırı (MAX_ARG_STRLEN); istem argümanla gider

    def __init__(self, ayar, model: str):
        super().__init__(ayar)
        self.model = model
        self.ad = f"agy:{model}"
        self.exe = shutil.which("agy") or str(Path.home() / ".local/bin/agy")

    def _kutu(self, komut: list[str]) -> list[str]:
        ev = str(Path.home())
        a = ["bwrap", "--unshare-all", "--share-net", "--die-with-parent", "--new-session",
             "--ro-bind", "/usr", "/usr", "--ro-bind", "/etc", "/etc"]
        for yol in ("/lib", "/lib64", "/bin", "/sbin"):
            if os.path.islink(yol):
                a += ["--symlink", os.readlink(yol), yol]
            elif os.path.isdir(yol):
                a += ["--ro-bind", yol, yol]
        a += ["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--tmpfs", ev]
        # Durum: ~/.gemini (giriş, sohbetler) ve ~/.config/antigravity (model listesi; yoksa "model tanınmıyor").
        for durum in (Path(ev) / ".gemini", Path(ev) / ".config/antigravity"):
            if durum.is_dir():
                a += ["--bind", str(durum), str(durum)]
        a += [
              "--ro-bind", os.path.realpath(self.exe), "/tmp/agy", "--bind", str(self.bos_dizin), str(self.bos_dizin),
              "--chdir", str(self.bos_dizin), "--setenv", "HOME", ev]
        return a + ["/tmp/agy"] + komut[1:]

    def cagir(self, sistem, istem, baglam):
        metin = sistem + "\n\n" + istem
        if len(metin.encode()) > self.ARG_SINIRI:
            raise ModelHatasi(f"istem argüman sınırını aşıyor ({len(metin.encode())} bayt)")
        sure_siniri = int(self.ayar.model_zaman_siniri)
        komut = [self.exe, "-p", metin, "--output-format", "stream-json", "--model", self.model, "--disable-slash-commands",
                 "--print-timeout", f"{sure_siniri}s", "--settings", json.dumps({"allowNonWorkspaceAccess": False})]
        if self.ayar.efor:
            komut += ["--effort", self.ayar.efor]
        bas = time.monotonic()
        try:
            p = subprocess.run(self._kutu(komut), stdin=subprocess.DEVNULL, capture_output=True, text=True, cwd=self.bos_dizin,
                               timeout=sure_siniri + 60)
        except subprocess.TimeoutExpired:
            raise ModelHatasi("zaman aşımı")
        sure = time.monotonic() - bas
        sonuc, araclar = None, []
        for satir in p.stdout.splitlines():
            try:
                o = json.loads(satir)
            except json.JSONDecodeError:
                continue
            if o.get("event") == "result":
                sonuc = o.get("result") or {}
            elif o.get("event") == "step_update":
                adim = o.get("step_update") or {}
                if adim.get("step_type") == "tool":
                    araclar.append(adim.get("tool_name") or "?")
        if araclar:
            raise YalitimIhlali(f"agy araç kullandı: {sorted(set(araclar))}")
        if not sonuc or sonuc.get("status") != "SUCCESS":
            hata = (sonuc or {}).get("error") or p.stderr[-300:] or p.stdout[-300:]
            raise ModelHatasi(f"agy çıkış {p.returncode}: {hata}")
        u = sonuc.get("usage") or {}
        jeton = {k: u.get(k, 0) for k in ("input_tokens", "output_tokens", "thinking_tokens", "cache_read_tokens")}
        return Yanit(metin=sonuc.get("response") or "", sure=sure, jeton=jeton, notlar=[self.model])


class OllamaModel(Model):
    """Yerel ollama sunucusu (http://localhost:11434); bağlam penceresi rehberi alacak kadar büyütülür."""

    def __init__(self, ayar, model: str):
        super().__init__(ayar)
        self.model = model
        self.ad = f"ollama:{model}"
        self.adres = os.environ.get("OLLAMA_HOST", "http://localhost:11434").rstrip("/")

    def cagir(self, sistem, istem, baglam):
        govde = json.dumps({
            "model": self.model, "stream": False,
            "messages": [{"role": "system", "content": sistem}, {"role": "user", "content": istem}],
            "options": {"num_ctx": 32768},
        }).encode()
        bas = time.monotonic()
        try:
            with urllib.request.urlopen(urllib.request.Request(self.adres + "/api/chat", data=govde, headers={"Content-Type": "application/json"}),
                                        timeout=self.ayar.model_zaman_siniri) as y:
                d = json.loads(y.read())
        except Exception as e:  # noqa: BLE001 - ağ hatasının türü önemli değil, yeniden denenir
            raise ModelHatasi(f"ollama: {e}")
        jeton = {"input_tokens": d.get("prompt_eval_count", 0), "output_tokens": d.get("eval_count", 0)}
        return Yanit(metin=(d.get("message") or {}).get("content", ""), sure=time.monotonic() - bas, jeton=jeton)


class CozumModel(Model):
    """Düzeneğin kendi sınaması: başvuru çözümünü döndürür (K0 dahil her koşulda %100 doğru beklenir)."""

    ad = "cozum"

    def cagir(self, sistem, istem, baglam):
        g: ortak.Gorev = baglam["gorev"]
        if baglam["dil"] == "python":
            return Yanit(metin="```python\n" + (g.dizin / "cozum.py").read_text(encoding="utf-8") + "```\n", sure=0)
        return Yanit(metin=bloklari_yaz("entobi", g.cozum_dosyalari()), sure=0)


class BozukModel(CozumModel):
    """Onarım döngüsünün sınaması: ilk denemede çözümü bozar ('eğer' → 'eger'), sonra doğrusunu verir."""

    ad = "bozuk"

    def cagir(self, sistem, istem, baglam):
        y = super().cagir(sistem, istem, baglam)
        if "## Önceki denemelerin" not in istem and baglam["dil"] == "entobi":
            y.metin = y.metin.replace("eğer ", "eger ", 1)
        return y


def model_kur(ad: str, ayar) -> Model:
    tur, _, ayrinti = ad.partition(":")
    if tur == "claude":
        return ClaudeModel(ayar, ayrinti or "sonnet")
    if tur == "codex":
        return CodexModel(ayar, ayrinti or "gpt-6-luna")
    if tur == "ollama":
        return OllamaModel(ayar, ayrinti)
    if tur == "agy":
        return AgyModel(ayar, ayrinti or "gemini-4-carbon-medium")
    if tur == "cozum":
        return CozumModel(ayar)
    if tur == "bozuk":
        return BozukModel(ayar)
    raise SystemExit(f"bilinmeyen model: {ad} (claude:<ad>, codex:<ad>, agy:<ad>, ollama:<ad>, cozum, bozuk)")


# ---------------------------------------------------------------- yörüngeler

_yaz_kilidi = threading.Lock()


def log(m: str) -> None:
    with _yaz_kilidi:
        print(f"[{datetime.datetime.now():%H:%M:%S}] {m}", file=sys.stderr, flush=True)


@dataclass
class Baglam:
    ayar: argparse.Namespace
    model: Model
    entobi: Path
    rehber: str


def sistem_istemi(dil: str, rehberli: bool, rehber: str) -> str:
    if dil == "python":
        return SISTEM_PYTHON
    if rehberli:
        return SISTEM_REHBERLI.format(yanit=YANIT_ENT, rehber=rehber.strip())
    return SISTEM_REHBERSIZ.format(yanit=YANIT_ENT)


def tur_kaydi(istem_turu: str, y: Yanit, dosyalar: dict, notlar: list, d: Degerlendirme, istem_boyu: int) -> dict:
    return {
        "istem": istem_turu,
        "istem_boyu": istem_boyu,
        "yanit": y.metin,
        "dosyalar": dosyalar,
        "ayiklama_notlari": notlar,
        "degerlendirme": d.kayit(),
        "model_suresi": round(y.sure, 2),
        "jeton": y.jeton,
        "maliyet": y.maliyet,
        "model_notlari": y.notlar,
    }


class Yorunge:
    """Bir görevin bir örneğindeki deneme dizisi (konuşma geçmişi + değerlendirmeler)."""

    def __init__(self, b: Baglam, gorev: ortak.Gorev, dil: str, rehberli: bool):
        self.b, self.gorev, self.dil = b, gorev, dil
        self.sistem = sistem_istemi(dil, rehberli, b.rehber)
        self.gecmis: list[tuple[dict, Degerlendirme]] = []

    def degerlendir(self, dosyalar):
        if self.dil == "python":
            return degerlendir_python(self.gorev, dosyalar)
        return degerlendir_entobi(self.b.entobi, self.gorev, dosyalar)

    def adim(self, istem_turu: str, yalin: bool = False) -> dict:
        istem = gorev_istemi(self.gorev, self.dil, self.gecmis, yalin)
        y = self.b.model.tekrarla(self.sistem, istem, {"gorev": self.gorev, "dil": self.dil})
        dosyalar, notlar = kod_ayikla(y.metin, self.dil, self.gorev)
        if self.gecmis and self.dil == "entobi" and dosyalar:
            # Onarımda yeniden yazılmayan dosya eski haliyle kalır (düzenleyicide olduğu gibi).
            dosyalar = {**self.gecmis[-1][0], **dosyalar}
        d = self.degerlendir(dosyalar)
        self.gecmis.append((dosyalar, d))
        return tur_kaydi(istem_turu, y, dosyalar, notlar, d, len(self.sistem) + len(istem))

    @property
    def son(self) -> Degerlendirme:
        return self.gecmis[-1][1]

    def kopya(self) -> "Yorunge":
        y = Yorunge.__new__(Yorunge)
        y.b, y.gorev, y.dil, y.sistem = self.b, self.gorev, self.dil, self.sistem
        y.gecmis = list(self.gecmis)
        return y


def asama(turlar: list, son: Degerlendirme, ilk_derlenen: int | None = None) -> dict:
    return {"turlar": turlar, "sonuc": son.durum, "tur": len(turlar), "derlendigi_tur": ilk_derlenen}


def derleme_onarimi(yo: Yorunge, yalin: bool, tur_siniri: int) -> dict:
    turlar = []
    for _ in range(tur_siniri):
        if yo.son.durum not in DERLEME_HATALARI:
            break
        turlar.append(yo.adim("derleme_yalin" if yalin else "derleme", yalin))
    derlendi = len(turlar) if yo.son.durum not in DERLEME_HATALARI else None
    return asama(turlar, yo.son, derlendi)


def tam_onarim(yo: Yorunge, tur_siniri: int) -> dict:
    """Derleme ve örnek vaka geri bildirimiyle onarım (görünür vakalar geçince durur)."""
    turlar = []
    for _ in range(tur_siniri):
        d = yo.son
        if d.durum not in DERLEME_HATALARI and d.gorunur_gecti:
            break
        turlar.append(yo.adim("derleme" if d.durum in DERLEME_HATALARI else "sinama"))
    return asama(turlar, yo.son)


def k_ailesi(b: Baglam, gorev: ortak.Gorev, ornek: int) -> dict:
    yo = Yorunge(b, gorev, "entobi", rehberli=True)
    k1 = yo.adim("ilk")
    asamalar = {"K1": asama([k1], yo.son, 0 if yo.son.durum not in DERLEME_HATALARI else None)}
    if yo.son.durum in DERLEME_HATALARI:
        # Dal sırası dengeli: görev içinde örnekler sırayla değişir (0, 2, 4 bir yana; 1, 3 öbür yana), görevin hangi
        # sırayla başladığı görev adından belirlenir. Sıra kayda geçer, rapor sıra etkisini ayrıca gösterir.
        yalin_once = (int(hashlib.sha256(gorev.kimlik.encode()).hexdigest(), 16) + ornek) % 2 == 1
        y2 = yo.kopya()
        if yalin_once:
            asamalar["K2y"] = derleme_onarimi(y2, yalin=True, tur_siniri=b.ayar.tur_derleme)
        asamalar["K2"] = derleme_onarimi(yo, yalin=False, tur_siniri=b.ayar.tur_derleme)
        if not yalin_once:
            asamalar["K2y"] = derleme_onarimi(y2, yalin=True, tur_siniri=b.ayar.tur_derleme)
        asamalar["K2y"]["sira"], asamalar["K2"]["sira"] = (1, 2) if yalin_once else (2, 1)
    else:
        asamalar["K2y"] = asama([], yo.son, 0)
        asamalar["K2"] = asama([], yo.son, 0)
    if yo.son.durum in DERLEME_HATALARI:
        asamalar["K3"] = asama([], yo.son)
    else:
        asamalar["K3"] = tam_onarim(yo, b.ayar.tur_sinama)
    return asamalar


def k0_ailesi(b: Baglam, gorev: ortak.Gorev, ornek: int) -> dict:
    yo = Yorunge(b, gorev, "entobi", rehberli=False)
    t = yo.adim("ilk")
    return {"K0": asama([t], yo.son, 0 if yo.son.durum not in DERLEME_HATALARI else None)}


def p_ailesi(b: Baglam, gorev: ortak.Gorev, ornek: int) -> dict:
    yo = Yorunge(b, gorev, "python", rehberli=False)
    t = yo.adim("ilk")
    asamalar = {"P1": asama([t], yo.son)}
    asamalar["P3"] = tam_onarim(yo, b.ayar.tur_derleme + b.ayar.tur_sinama)
    return asamalar


AILELER = {"K0": k0_ailesi, "K": k_ailesi, "P": p_ailesi}


# ---------------------------------------------------------------- koşu


def git_bilgisi() -> dict:
    def g(*a):
        r = subprocess.run(["git", *a], cwd=ortak.KOK, capture_output=True, text=True)
        return r.stdout.strip()

    kirli = g("status", "--porcelain", "--", "src", "standart", "belgeler/DIL_REHBERI.md", "sinav", "tests/sinav.rs", ":(exclude)sinav/sonuclar")
    return {"commit": g("rev-parse", "--short", "HEAD"), "kirli": bool(kirli), "kirli_dosyalar": kirli.splitlines()[:50]}


def ozet(*parcalar: bytes | str) -> str:
    h = hashlib.sha256()
    for x in parcalar:
        h.update(x.encode() if isinstance(x, str) else x)
        h.update(b"\0")
    return h.hexdigest()[:12]


def gorev_ozeti(g: ortak.Gorev) -> str:
    return ozet(*(f"{y.relative_to(g.dizin)}:{y.read_bytes().hex()}" for y in sorted(g.dizin.rglob("*")) if y.is_file()))


def isleri_kur(gorevler, aileler, ornek, ornek_k0, ornek_p, yapilmis):
    isler = []
    sinir = {"K": ornek, "K0": ornek_k0, "P": ornek_p}
    for o in range(max(sinir.values())):
        for g in gorevler:
            for a in aileler:
                if a == "P" and not g.python_var:
                    continue
                if o >= sinir[a]:
                    continue
                if (a, g.kimlik, o, gorev_ozeti(g)) not in yapilmis:
                    isler.append((a, g, o))
    return isler


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--model", required=True, help="claude:haiku | claude:sonnet | codex:<ad> | agy:<ad> (Gemini) | ollama:<ad> | cozum | bozuk")
    ap.add_argument("--aile", default="K0,K,P", help="virgülle: K0, K, P (varsayılan hepsi)")
    ap.add_argument("--gorev", nargs="*", help="görev adı/deseni (varsayılan hepsi)")
    ap.add_argument("--ornek", type=int, default=3, help="K için (ve --ornek-p yoksa P için) görev başına örnek sayısı")
    ap.add_argument("--ornek-k0", type=int, default=1, help="K0 için görev başına örnek sayısı")
    ap.add_argument("--ornek-p", type=int, help="P için görev başına örnek sayısı (varsayılan --ornek)")
    ap.add_argument("--tur-derleme", type=int, default=4, help="derleme onarımı tur sınırı (K2, K2y)")
    ap.add_argument("--tur-sinama", type=int, default=3, help="örnek vaka onarımı tur sınırı (K3; P3'te ikisinin toplamı)")
    ap.add_argument("--paralel", type=int, default=4)
    ap.add_argument("--efor", default="medium", help="claude --effort / codex model_reasoning_effort ('' = modelin varsayılanı)")
    ap.add_argument("--model-zaman-siniri", type=float, default=900)
    ap.add_argument("--yeniden-deneme", type=int, default=8)
    ap.add_argument("--en-uzun-bekleme", type=float, default=6 * 3600, help="kullanım sınırında en çok bekleme (sn)")
    ap.add_argument("--cikti", type=Path, required=True)
    ap.add_argument("--entobi", type=Path, default=ortak.VARSAYILAN_ENTOBI)
    ap.add_argument("--rehber", type=Path, default=REHBER, help="sistem istemindeki dil rehberi")
    ap.add_argument("--kuru", action="store_true", help="ilk görevin istemlerini yaz, modeli çağırma")
    ap.add_argument("--kirli-izin", action="store_true", help="derleyici, rehber ya da sınav dosyaları commit edilmemişken de koş")
    a = ap.parse_args()

    if not a.entobi.exists():
        raise SystemExit(f"entobi ikilisi yok: {a.entobi} (cargo build --release)")
    rehber = a.rehber.read_text(encoding="utf-8")
    gorevler = ortak.gorevleri_oku(a.gorev or None)
    if not gorevler:
        raise SystemExit("görev bulunamadı")
    aileler = [x.strip() for x in a.aile.split(",") if x.strip()]
    for x in aileler:
        if x not in AILELER:
            raise SystemExit(f"bilinmeyen aile: {x}")

    if a.kuru:
        g = gorevler[0]
        s = sistem_istemi("entobi", True, rehber)
        print(f"sistem istemi: {len(s)} harf\n{'=' * 60}\n{gorev_istemi(g, 'entobi', [], False)}")
        return 0

    yalitim = ortak.yalitim_denetle()
    incelenmemis = [g.kimlik for g in gorevler if not g.bilgi.get("inceleme")]
    if incelenmemis and not a.kirli_izin:
        raise SystemExit(f"kör incelemesi kayıtlı olmayan görev var ({len(incelenmemis)}): {', '.join(incelenmemis[:10])} … "
                         "(bilgi.json 'inceleme'; yalnız deneme için --kirli-izin)")
    git = git_bilgisi()
    if git["kirli"] and not a.kirli_izin:
        raise SystemExit("derleyici/rehber/sınav dosyalarında commit edilmemiş değişiklik var; sonuç yeniden üretilemez.\n  "
                         + "\n  ".join(git["kirli_dosyalar"]) + "\nÖnce commit edin ya da --kirli-izin verin.")
    model = model_kur(a.model, a)
    b = Baglam(ayar=a, model=model, entobi=a.entobi.resolve(), rehber=rehber)
    duzenek_sha = ozet(*(Path(ortak.SINAV / ad).read_bytes() for ad in ("kosucu.py", "ortak.py")))
    entobi_sha = ozet(a.entobi.read_bytes())
    rehber_sha = ozet(rehber)
    deney = ozet(model.ad, a.efor or "", str(a.tur_derleme), str(a.tur_sinama), rehber_sha, duzenek_sha, entobi_sha, ortak.YALITIM)
    a.cikti.mkdir(parents=True, exist_ok=True)
    kayit_yolu = a.cikti / "kayitlar.jsonl"
    yapilmis = set()
    if kayit_yolu.exists():
        for satir in kayit_yolu.read_text(encoding="utf-8").splitlines():
            try:
                k = json.loads(satir)
            except json.JSONDecodeError:
                continue
            if k.get("deney") == deney and not k.get("model_hatasi") and not k.get("duzenek_hatasi"):
                yapilmis.add((k["aile"], k["gorev"], k["ornek"], k.get("gorev_sha")))
    surum = subprocess.run([str(a.entobi), "sürüm"], capture_output=True, text=True).stdout.strip()
    ortak_alanlar = {
        "kayit_surumu": KAYIT_SURUMU,
        "model": model.ad,
        "efor": a.efor,
        "entobi_surumu": surum,
        "git": git,
        "deney": deney,
        "rehber_sha": rehber_sha,
        "duzenek_sha": duzenek_sha,
        "entobi_sha": entobi_sha,
        "yalitim": ortak.YALITIM,
        "yalitim_denetimi": yalitim,
        "rehber_harf": len(rehber),
        "rehber_yolu": str(a.rehber),
        "deger_kipi": True,
        "tur_derleme": a.tur_derleme,
        "tur_sinama": a.tur_sinama,
    }
    with (a.cikti / "kosular.jsonl").open("a", encoding="utf-8") as f:
        f.write(json.dumps({**ortak_alanlar, "argumanlar": sys.argv[1:], "baslangic": datetime.datetime.now().isoformat(timespec="seconds")},
                           ensure_ascii=False) + "\n")
    isler = isleri_kur(gorevler, aileler, a.ornek, a.ornek_k0, a.ornek_p if a.ornek_p is not None else a.ornek, yapilmis)
    log(f"{model.ad}: {len(isler)} iş ({len(yapilmis)} iş önceden yapılmış), {a.paralel} paralel")

    def is_yap(is_):
        aile, g, o = is_
        bas = time.monotonic()
        k = {**ortak_alanlar, "aile": aile, "gorev": g.kimlik, "gorev_sha": gorev_ozeti(g), "kategori": g.kategori, "tur_gorev": g.tur,
             "ornek": o, "zaman": datetime.datetime.now().isoformat(timespec="seconds")}
        try:
            k["asamalar"] = AILELER[aile](b, g, o)
        except ModelHatasi as e:
            k["model_hatasi"] = str(e)
        except YalitimIhlali as e:
            k["yalitim_ihlali"] = str(e)
        except Exception:  # noqa: BLE001 - düzenek hatası kayda geçer, koşu sürer
            k["duzenek_hatasi"] = traceback.format_exc()
        k["sure"] = round(time.monotonic() - bas, 1)
        durumlar = {ad: s["sonuc"] for ad, s in k.get("asamalar", {}).items()}
        with _yaz_kilidi:
            with kayit_yolu.open("a", encoding="utf-8") as f:
                f.write(json.dumps(k, ensure_ascii=False) + "\n")
        log(f"{aile} {g.kimlik} #{o}: {durumlar or k.get('model_hatasi') or k.get('yalitim_ihlali') or 'düzenek hatası'} ({k['sure']} sn)")
        return k

    sayac = {"tamam": 0, "model_hatasi": 0, "yalitim_ihlali": 0, "duzenek_hatasi": 0}
    with concurrent.futures.ThreadPoolExecutor(max_workers=a.paralel) as ex:
        for k in ex.map(is_yap, isler):
            sayac[next((x for x in ("model_hatasi", "yalitim_ihlali", "duzenek_hatasi") if x in k), "tamam")] += 1
    shutil.rmtree(model.gecici, ignore_errors=True)
    log(f"bitti: {sayac}. Rapor: python3 sinav/rapor.py {a.cikti}")
    return 0 if sayac["duzenek_hatasi"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
