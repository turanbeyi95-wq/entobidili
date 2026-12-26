"""Entobi-LLM sınavının ortak parçaları: görevleri okuma, programı derleme/çalıştırma, çıktı karşılaştırma.

Yalnız Python standart kütüphanesi kullanılır. Tasarım ve kurallar: belgeler/LLM_SINAVI.md.
"""

from __future__ import annotations

import fnmatch
import json
import os
import re
import resource
import shutil
import signal
import subprocess
import tempfile
import threading
import time
from dataclasses import dataclass
from pathlib import Path

KOK = Path(__file__).resolve().parent.parent
SINAV = KOK / "sinav"
GOREVLER = SINAV / "gorevler"
VARSAYILAN_ENTOBI = KOK / "target" / "release" / "entobi"

KATEGORILER = ["temel", "metin", "koleksiyon", "yok", "tipler", "genel", "hata", "modul", "standart", "is"]
TURLER = ["program", "kutuphane"]

# bilgi.json etiket sözlükleri (belgeler/LLM_SINAVI.md §3); yeni etiket önce buraya eklenir.
OZELLIKLER = set("""dongu_her_aralik dongu_iken dur_devam fonksiyon ozyineleme varsayilan_parametre adli_arguman kapanis
fonksiyon_degeri metin_ici_ifade metin_kacis turkce_harf turkce_sira metin_yontemleri sayi_bicim yuvarlama tam_bolme ondalik
dizi harita sirala_karsilastirici suz_donustur_indirge iki_boyutlu_dizi yok_guvenligi guvenli_zincir daraltma yapi yontem
yapisal_esitlik yapi_yazdirma cesit esle esle_aralik esle_metin arayuz cesit_arayuz genel_fonksiyon genel_yapi genel_cesit
hata_firlatir hata_yapi hata_cesit dene yakala yakala_cok_kol sarar sonuc_esle genel_hata panik_kardes modul acik
gizli_yardimci gizli_alan kurulum_fonksiyonu olarak uc_modul modul_genel modul_standart desen json json_esle json_uret zaman
oku_dosya_sonu argumanlar""".split())
TUZAKLAR = set("""yuvarlama_yarim turkce_buyuk_harf turkce_sira tam_bolme metin_suslu bul_eksi_bir kapanis_kopya
dizi_sinir_panik desen_sinir tam_eslesme turkce_kucuk_harf islem_sirasi harita_sira ondalik_yazim metin_uzunluk baslangic_tipsiz_dizi sig_kopya yerinde_guncelleme""".split())
S1_ETIKETLERI = {"modul_tip_adi", "json_deger_uzun", "yabanci_durum_kalip", "modul_adi_golge", "nitelik_tekrari"}

ZAMAN_SINIRI = 10.0  # saniye, vaka başına
CIKTI_SINIRI = 1 << 20  # kayda geçen çıktı en çok 1 MiB


# ---------------------------------------------------------------- görevler


@dataclass
class Vaka:
    ad: str
    girdi: str
    beklenen: str | None
    argumanlar: list[str]
    gorunur: bool


@dataclass
class Gorev:
    kimlik: str
    dizin: Path
    bilgi: dict
    metin: str
    vakalar: list[Vaka]

    @property
    def tur(self) -> str:
        return self.bilgi.get("tur", "program")

    @property
    def kategori(self) -> str:
        return self.bilgi.get("kategori", "?")

    @property
    def gerekli_dosyalar(self) -> list[str]:
        varsayilan = ["ana.ent"] if self.tur == "program" else []
        return list(self.bilgi.get("dosyalar", varsayilan))

    @property
    def python_var(self) -> bool:
        return bool(self.bilgi.get("python", self.tur == "program"))

    @property
    def olumsuzlar(self) -> list[dict]:
        """Kütüphane sözleşmesi: derlenMEMESİ gereken sürücüler, örn. gizli alana erişim (bilgi.json 'olumsuz')."""
        return list(self.bilgi.get("olumsuz", []))

    def gorunur_vakalar(self) -> list[Vaka]:
        return [v for v in self.vakalar if v.gorunur]

    def cozum_dosyalari(self) -> dict[str, str]:
        """Modelin yazması gereken dosyaların başvuru çözümü (cozum/ altı)."""
        return dosyalari_oku(self.dizin / "cozum")

    def surucu_dosyalari(self) -> dict[str, str]:
        """Kütüphane görevinde modelin görmediği sürücü (surucu/ altı); program görevinde boş."""
        d = self.dizin / "surucu"
        return dosyalari_oku(d) if d.is_dir() else {}


def _dogal_anahtar(ad: str):
    return [int(p) if p.isdigit() else p for p in re.split(r"(\d+)", ad)]


def dosyalari_oku(dizin: Path) -> dict[str, str]:
    sonuc: dict[str, str] = {}
    if not dizin.is_dir():
        return sonuc
    for yol in sorted(dizin.rglob("*")):
        if yol.is_file() and "__pycache__" not in yol.parts:
            sonuc[yol.relative_to(dizin).as_posix()] = yol.read_text(encoding="utf-8")
    return sonuc


def gorev_oku(dizin: Path) -> Gorev:
    bilgi = json.loads((dizin / "bilgi.json").read_text(encoding="utf-8"))
    metin = (dizin / "gorev.md").read_text(encoding="utf-8")
    gorunur = set(bilgi.get("gorunur", []))
    vakalar = []
    vdizin = dizin / "vakalar"
    adlar = sorted({p.name.split(".")[0] for p in vdizin.glob("*.girdi")}, key=_dogal_anahtar) if vdizin.is_dir() else []
    for ad in adlar:
        beklenen_yol = vdizin / f"{ad}.beklenen"
        arg_yol = vdizin / f"{ad}.argumanlar"
        vakalar.append(
            Vaka(
                ad=ad,
                girdi=(vdizin / f"{ad}.girdi").read_text(encoding="utf-8"),
                beklenen=beklenen_yol.read_text(encoding="utf-8") if beklenen_yol.exists() else None,
                argumanlar=[s for s in arg_yol.read_text(encoding="utf-8").splitlines()] if arg_yol.exists() else [],
                gorunur=ad in gorunur,
            )
        )
    return Gorev(kimlik=dizin.name, dizin=dizin, bilgi=bilgi, metin=metin, vakalar=vakalar)


def gorevleri_oku(desenler: list[str] | None = None) -> list[Gorev]:
    """`desenler` boşsa hepsi; değilse adı desenlerden birine uyanlar (`temel_*`, `modul_01*`)."""
    dizinler = sorted((p for p in GOREVLER.iterdir() if p.is_dir()), key=lambda p: _dogal_anahtar(p.name))
    if desenler:
        dizinler = [p for p in dizinler if any(fnmatch.fnmatch(p.name, d) or p.name == d for d in desenler)]
    eksik = [p.name for p in dizinler if not (p / "bilgi.json").exists()]
    if eksik:
        raise SystemExit(f"bilgi.json'u olmayan görev klasörü: {', '.join(eksik)} (yarım görev sessizce atlanmaz)")
    return [gorev_oku(p) for p in dizinler]


# ---------------------------------------------------------------- çalıştırma


def normalize(metin: str) -> str:
    """Karşılaştırma için: satır sonları \\n, satır sonu boşlukları ve sondaki boş satırlar atılır."""
    satirlar = [s.rstrip() for s in metin.replace("\r\n", "\n").replace("\r", "\n").split("\n")]
    while satirlar and satirlar[-1] == "":
        satirlar.pop()
    return "\n".join(satirlar)


@dataclass
class Calisma:
    cikis_kodu: int | None
    stdout: str
    stderr: str
    sure: float
    zaman_asimi: bool
    cikti_asimi: bool = False  # çıktı CIKTI_SINIRI'nı aştı, program durduruldu


def _sinirla(cpu: int):
    def uygula():
        # Kaçak programlara karşı: 4 GiB adres alanı, 64 MiB dosya, işlemci süresi, çekirdek dökümü yok.
        resource.setrlimit(resource.RLIMIT_AS, (4 << 30, 4 << 30))
        resource.setrlimit(resource.RLIMIT_FSIZE, (64 << 20, 64 << 20))
        resource.setrlimit(resource.RLIMIT_CPU, (cpu, cpu + 1))
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))

    return uygula


# Model yazımı programlar kutuda çalışır (bwrap): ağ yok, sistem klasörleri salt okunur, ev klasörü ve depo
# görünmez, yalnız proje klasörü yazılabilir. ENTOBI_SINAV_YALITIM=yok kutuyu bilerek kapatır (yalnız sınama için);
# kutu kurulamıyorsa koşu başlamaz (yalitim_denetle).
YALITIM = os.environ.get("ENTOBI_SINAV_YALITIM", "bwrap")


def yalitim_denetle() -> str:
    """Kutunun gerçekten çalıştığını sınar; çalışmıyorsa SystemExit. Dönüş: kayda geçecek açıklama."""
    if YALITIM == "yok":
        return "yok (ENTOBI_SINAV_YALITIM=yok)"
    if YALITIM != "bwrap":
        raise SystemExit(f"bilinmeyen ENTOBI_SINAV_YALITIM değeri: {YALITIM!r} (bwrap ya da yok)")
    if not shutil.which("bwrap"):
        raise SystemExit("bwrap kurulu değil: model yazımı programlar kutusuz çalışamaz. bubblewrap paketini kurun "
                         "(ya da yalnız deneme için ENTOBI_SINAV_YALITIM=yok verin).")
    ev = os.path.realpath(os.path.expanduser("~"))
    deneme = ("import os, socket\n"
              f"print(os.path.exists({ev!r}))\n"
              "try:\n    socket.create_connection(('1.1.1.1', 53), timeout=2); print('ag')\n"
              "except OSError:\n    print('agsiz')\n")
    with tempfile.TemporaryDirectory(prefix="llm-sinav-kutu-") as t:
        c = calistir(["/usr/bin/python3", "-c", deneme], Path(t), "", zaman_siniri=20)
    if c.cikis_kodu != 0 or c.stdout.split() != ["False", "agsiz"]:
        raise SystemExit(f"bwrap kutusu beklendiği gibi çalışmıyor (çıkış {c.cikis_kodu}): {c.stdout!r} {c.stderr[-400:]!r}")
    return "bwrap (ağsız, ev klasörü görünmez; sınandı)"


def _kutu(komut: list[str], cwd: Path) -> list[str]:
    if YALITIM != "bwrap":
        return komut
    proje = str(Path(cwd).resolve())
    a = ["bwrap", "--unshare-all", "--die-with-parent", "--new-session", "--ro-bind", "/usr", "/usr", "--ro-bind", "/etc", "/etc"]
    for yol in ("/lib", "/lib64", "/bin", "/sbin"):
        if os.path.islink(yol):
            a += ["--symlink", os.readlink(yol), yol]
        elif os.path.isdir(yol):
            a += ["--ro-bind", yol, yol]
    a += ["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--bind", proje, proje, "--chdir", proje, "--setenv", "HOME", proje]
    exe = komut[0]
    if os.path.isabs(exe) and not exe.startswith("/usr/"):
        a += ["--ro-bind", exe, exe]
    return a + komut


# Derleyiciye ve sınanan programa geçen ek ortam (deney betikleri doldurur).
EK_ORTAM: dict = {}


def ortam(ek: dict | None = None) -> dict:
    e = {
        "PATH": "/usr/bin:/bin" if YALITIM == "bwrap" else os.environ.get("PATH", "/usr/bin:/bin"),
        "HOME": os.environ.get("HOME", "/tmp"),
        "LANG": "C.UTF-8",
        "LC_ALL": "C.UTF-8",
        "NO_COLOR": "1",
        "PYTHONIOENCODING": "utf-8",
        "PYTHONHASHSEED": "0",
        "PYTHONDONTWRITEBYTECODE": "1",
        **EK_ORTAM,
    }
    if ek:
        e.update(ek)
    return e


def _oldur(p: subprocess.Popen) -> None:
    try:
        os.killpg(p.pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        pass


def calistir(komut: list[str], cwd: Path, girdi: str = "", zaman_siniri: float = ZAMAN_SINIRI) -> Calisma:
    """Komutu kutuda çalıştırır; çıktı akarken okunur, CIKTI_SINIRI aşılırsa program hemen durdurulur."""
    bas = time.monotonic()
    p = subprocess.Popen(
        _kutu(komut, cwd),
        cwd=cwd,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=ortam(),
        preexec_fn=_sinirla(int(zaman_siniri) + 5),
        start_new_session=True,
    )
    tampon = {"out": bytearray(), "err": bytearray()}
    asim = threading.Event()

    def oku(akim, ad):
        b = tampon[ad]
        while True:
            parca = akim.read1(65536)
            if not parca:
                break
            if len(b) < CIKTI_SINIRI:
                b.extend(parca[: CIKTI_SINIRI - len(b)])
            elif not asim.is_set():
                asim.set()
                _oldur(p)
        akim.close()

    def yaz():
        try:
            p.stdin.write(girdi.encode("utf-8"))
        except (BrokenPipeError, OSError):
            pass
        try:
            p.stdin.close()
        except (BrokenPipeError, OSError):
            pass

    okuyucular = [threading.Thread(target=oku, args=(p.stdout, "out"), daemon=True),
                  threading.Thread(target=oku, args=(p.stderr, "err"), daemon=True)]
    yazici = threading.Thread(target=yaz, daemon=True)
    for t in (*okuyucular, yazici):
        t.start()
    zaman_asimi = False
    try:
        p.wait(timeout=zaman_siniri)
    except subprocess.TimeoutExpired:
        zaman_asimi = True
        _oldur(p)
        p.wait()
    for t in okuyucular:
        t.join(timeout=5)
    yazici.join(timeout=1)
    kod = None if zaman_asimi else p.returncode
    if kod is not None and kod < 0 and -kod == signal.SIGXCPU:
        zaman_asimi, kod = True, None  # işlemci süresi sınırı da zaman aşımıdır
    if asim.is_set():
        kod = None
    return Calisma(
        cikis_kodu=kod,
        stdout=bytes(tampon["out"]).decode("utf-8", errors="replace"),
        stderr=bytes(tampon["err"]).decode("utf-8", errors="replace"),
        sure=time.monotonic() - bas,
        zaman_asimi=zaman_asimi and not asim.is_set(),
        cikti_asimi=asim.is_set(),
    )


def proje_yaz(hedef: Path, dosyalar: dict[str, str]) -> None:
    for ad, icerik in dosyalar.items():
        yol = (hedef / ad).resolve()
        if hedef.resolve() not in yol.parents:
            raise ValueError(f"proje dışına dosya yolu: {ad}")
        yol.parent.mkdir(parents=True, exist_ok=True)
        yol.write_text(icerik, encoding="utf-8")


def yollari_sadelestir(metin: str, proje: Path) -> str:
    """Tanılardaki geçici klasör yolunu kaldırır (model yalnız proje içi göreli yolları görür)."""
    p = str(proje.resolve())
    return metin.replace(p + "/", "").replace(p, ".")


def entobi_denetle(entobi: Path, proje: Path, ana: str = "ana.ent") -> tuple[list[dict], str, Calisma]:
    """`entobi denetle --json` tanıları (JSON satırları), sadeleşmiş ham metin ve çalışma kaydı."""
    c = calistir([str(entobi), "denetle", "--json", ana], proje, "", zaman_siniri=30)
    ham = yollari_sadelestir(c.stdout, proje)
    tanilar = []
    for satir in ham.splitlines():
        satir = satir.strip()
        if not satir:
            continue
        try:
            tanilar.append(json.loads(satir))
        except json.JSONDecodeError:
            tanilar.append({"duzey": "hata", "kod": "?", "mesaj": satir})
    if c.zaman_asimi or (c.cikis_kodu not in (0, 1)):
        tanilar.append({"duzey": "hata", "kod": "IC", "mesaj": f"denetleyici beklenmedik biçimde bitti: {c.cikis_kodu} {c.stderr[-500:]}"})
    elif c.cikis_kodu == 1 and not any(t.get("duzey") == "hata" for t in tanilar):
        tanilar.append({"duzey": "hata", "kod": "?", "mesaj": yollari_sadelestir(c.stderr.strip()[-2000:], proje)})
    return tanilar, ham, c


def hatalar(tanilar: list[dict]) -> list[dict]:
    return [t for t in tanilar if t.get("duzey") == "hata"]


def entobi_durumu(c: Calisma) -> str:
    """Çıktı karşılaştırması dışındaki sonuç: tamam / panik / hata / zaman_asimi / cikti_asimi / ic_hata / cokme."""
    if c.cikti_asimi:
        return "cikti_asimi"
    if c.zaman_asimi:
        return "zaman_asimi"
    if c.cikis_kodu == 0:
        return "tamam"
    if c.cikis_kodu == 101:
        return "panik"
    if c.cikis_kodu == 1:
        return "hata"
    if c.cikis_kodu is not None and c.cikis_kodu < 0:
        return "ic_hata"  # sinyal (panic=abort derlemede iç hata SIGABRT verir)
    if "iç hata" in c.stderr:
        return "ic_hata"
    return "cokme"


def python_durumu(c: Calisma) -> str:
    if c.cikti_asimi:
        return "cikti_asimi"
    if c.zaman_asimi:
        return "zaman_asimi"
    if c.cikis_kodu == 0:
        return "tamam"
    return "istisna"


def vaka_sonucu(durum: str, c: Calisma, beklenen: str | None) -> str:
    """Vakanın son durumu: dogru / yanlis / (çalışma durumu)."""
    if durum != "tamam":
        return durum
    if beklenen is None:
        return "beklenen_yok"
    return "dogru" if normalize(c.stdout) == normalize(beklenen) else "yanlis"


def entobi_vaka(entobi: Path, proje: Path, vaka: Vaka, ana: str = "ana.ent") -> tuple[str, Calisma]:
    c = calistir([str(entobi), ana, *vaka.argumanlar], proje, vaka.girdi)
    c.stderr = yollari_sadelestir(c.stderr, proje)
    return vaka_sonucu(entobi_durumu(c), c, vaka.beklenen), c


def python_vaka(proje: Path, vaka: Vaka, ana: str = "ana.py") -> tuple[str, Calisma]:
    # -s: kullanıcı paketleri yok; ortam sıfırdan kurulduğu için PYTHONHASHSEED=0 geçerli kalır (küme sırası sabit).
    c = calistir(["python3", "-s", ana, *vaka.argumanlar], proje, vaka.girdi)
    c.stderr = yollari_sadelestir(c.stderr, proje)
    return vaka_sonucu(python_durumu(c), c, vaka.beklenen), c


def olumsuz_denetle(entobi: Path, gorev: Gorev, model_dosyalari: dict[str, str]) -> list[str]:
    """Kütüphane sözleşmesi: her olumsuz sürücü modelin dosyalarıyla derlenMEMELİ ve beklenen kodu vermeli.

    Dönüş: ihlal açıklamaları (boşsa sözleşme tutuyor)."""
    ihlaller = []
    for o in gorev.olumsuzlar:
        surucu = (gorev.dizin / o["dosya"]).read_text(encoding="utf-8")
        dosyalar = {ad: ic for ad, ic in model_dosyalari.items() if ad != "ana.ent"}
        with tempfile.TemporaryDirectory(prefix="entobi-sinav-olumsuz-") as t:
            tdir = Path(t)
            proje_yaz(tdir, {**dosyalar, "ana.ent": surucu})
            tanilar, _, _ = entobi_denetle(entobi, tdir)
        if o.get("kod") not in {d.get("kod") for d in hatalar(tanilar)}:
            ihlaller.append(o.get("aciklama") or f"{o['dosya']} derlenmemeliydi ({o.get('kod')})")
    return ihlaller


def inceleme_ozeti(g: Gorev) -> str:
    """Kör incelemenin gördüğü içerik: bilgi.json dışındaki bütün görev dosyaları (sonradan değişirse yeniden incelenir)."""
    import hashlib

    h = hashlib.sha256()
    for y in sorted(g.dizin.rglob("*")):
        if y.is_file() and y.name != "bilgi.json" and "__pycache__" not in y.parts:
            h.update(str(y.relative_to(g.dizin)).encode() + b"\0" + y.read_bytes() + b"\0")
    return h.hexdigest()[:12]
