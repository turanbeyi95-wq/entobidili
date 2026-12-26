#!/usr/bin/env python3
"""`standart/dosya` (öneri 010): rastgele klasör işlemleri, sanal makine = yerel = Python (`os`, işletim sisteminin kendisi, `posixpath`).

  python3 sinav/deney/dosya_bulanik.py 600 <tohum>          # her koşu 25 işlem; dönen değer, hata durumu, klasörün son hâli
  python3 sinav/deney/dosya_bulanik.py --tursuz 300 <tohum> # aynı, girdinin türünü söylemeyen dosya sisteminde; listelenirken silinen girdiyle
  python3 sinav/deney/dosya_bulanik.py --yaris 10 <tohum>   # saniye: silinen ağaç ve taşıma hedefi başka süreççe sürekli değiştirilirken

Türsüz dosya sistemi taklittir: program `ptrace` ile izlenir, klasör okuyan her sistem çağrısının sonucundan türler silinir ve o klasördeki
"silinecek" dosyası kaldırılır; parça okuma ve yazmalar kısa kesilir ya da "yarıda kesildi" döner, her kesinleştirme başarısız olur. Her koşunun başında ve sonunda açık dosya sayısı aynı olmalıdır.

Sınanan kod dosya siler. Bu yüzden betik kendini bwrap ile kapalı bir kutuda yeniden başlatır: bilgisayarın tamamı salt okunur, yalnız bellekteki
boş /tmp yazılabilir. Kutu kurulamazsa sınama koşulmaz. ENTOBI: derleyici ikilisi. IS: aynı anda kaç koşu (3).
GOSTER: kaç farkın ayrıntısı yazılır (4).
"""

import ctypes
import os
import posixpath
import random
import resource
import shutil
import stat
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = str(Path(os.environ.get("ENTOBI", KOK / "target/release/entobi")).resolve())
HATA = ctypes.CDLL(None, use_errno=True)

PROGRAM = r'''
kullan standart/dosya

fonksiyon hataMetni(h: DosyaHatası) -> metin
    eşle h
        Bulunamadı(y) => döndür "Bulunamadı\t{y}\t"
        İzinYok(y) => döndür "İzinYok\t{y}\t"
        Diğer(y, a) => döndür "Diğer\t{y}\t{a}"
        ZatenVar(y) => döndür "ZatenVar\t{y}\t"
        yoksa => döndür "?\t{h.mesaj()}\t"
    son
son
fonksiyon kısa(h: DosyaHatası) -> metin
    eşle h
        Diğer(_, a) =>
            eğer a.içerir("güvenilemez") ise
                döndür "!KIRIK"
            son
            döndür "!Diğer"
        İzinYok(_) => döndür "!İzinYok"
        yoksa => döndür "!başka"
    son
son
// o:konum:boy, y:konum:boy:ilk bayt, b, s:boy, k
fonksiyon adım(f: dosya.Dosya, a: dizi<metin>) -> metin fırlatır DosyaHatası
    değişken x: dizi<tam> = []
    her i 1..a.uzunluk() içinde
        x.ekle(a[i].tam() yakala _ => 0)
    son
    eşle a[0]
        "o" =>
            değişken t: dizi<bayt> = [7; x[1] + 2]
            değişken n = dene f.oku(x[0], değiştir t[1..x[1] + 1])
            değişken m = ""
            her b t içinde
                m += b.onaltılı(2)
            son
            döndür "{n}:{m}"
        "y" =>
            değişken t: dizi<bayt> = []
            her i 0..x[1] içinde
                t.ekle(((x[2] + i) % 251).bayt())
            son
            eğer x[1] > 2 ise
                dene f.yaz(x[0], t[0..2])
                dene f.yaz(x[0] + 2, t[2..x[1]])
            yoksa
                dene f.yaz(x[0], t)
            son
        "b" => döndür (dene f.boy()).metin()
        "s" => dene f.boyDeğiştir(x[0])
        yoksa => dene f.kesinleştir()
    son
    döndür "tamam"
son
fonksiyon işler(p: dizi<metin>) -> metin fırlatır DosyaHatası
    değişken m = ""
    eğer p[2] == "r" ise
        değişken f = dene dosya.aç(p[1])
        her a p[3].böl(";") içinde
            m += (adım(f, a.böl(":")) yakala h => kısa(h)) + " "
        son
        döndür m
    son
    değişken f = dene dosya.açYazılır(p[1], yoksaOluştur: p[2] == "c")
    her a p[3].böl(";") içinde
        m += (adım(f, a.böl(":")) yakala h => kısa(h)) + " "
    son
    döndür m
son
fonksiyon yap(p: dizi<metin>) -> metin fırlatır DosyaHatası
    eşle p[0]
        "bilgi" =>
            değişken b = dene dosya.bilgi(p[1])
            döndür "{b.tür} {b.boy} {b.değişme}"
        "listele" =>
            değişken m = ""
            her g dene dosya.listele(p[1]) içinde
                m += "{g.ad}/{g.tür}/"
            son
            döndür m
        "gez" => döndür (dene dosya.gez(p[1])).birleştir("|")
        "oluştur" => dene dosya.klasörOluştur(p[1])
        "taşı" => dene dosya.taşı(p[1], p[2])
        "ez" => dene dosya.taşı(p[1], p[2], üzerineYaz: doğru)
        "sil" => dene dosya.sil(p[1])
        "boş" => dene dosya.boşKlasörüSil(p[1])
        "ağaç" => dene dosya.ağacıSil(p[1])
        "işle" => döndür dene işler(p)
        "kopya" => dene dosya.kopyala(p[1], p[2])
        "kopyaEz" => dene dosya.kopyala(p[1], p[2], üzerineYaz: doğru)
        "açık" => döndür (dene dosya.listele("/proc/self/fd")).uzunluk().metin()
        yoksa => döndür "{dosya.ad(p[1])}|{dosya.üst(p[1])}|{dosya.uzantı(p[1])}|{dosya.birleştir(p[1], p[2])}"
    son
    döndür ""
son
döngü doğru iken
    değişken s = oku()
    eğer s == yok ise
        dur
    son
    yaz(yap(s.böl("\t")) yakala h => "HATA\t" + hataMetni(h))
son
'''
YARIS = r'''
kullan standart/dosya
değişken p = argümanlar()
değişken n = p[1].tam() yakala _ => 0
her i 0..n içinde
    eğer p[0] == "ağaç" ise
        dosya.ağacıSil("ağaç{i}") yakala _ => devam
        yaz(i)
    yoksa
        dosya.taşı("kaynak{i}", "hedef{i}") yakala _ => yok
    son
son
'''


class Regs(ctypes.Structure):
    _fields_ = [(n, ctypes.c_ulonglong) for n in "r15 r14 r13 r12 rbp rbx r11 r10 r9 r8 rax rcx rdx rsi rdi orig_rax rip cs eflags rsp ss "
                "fs_base gs_base ds es fs gs".split()]  # fmt: skip


HATA.ptrace.argtypes = [ctypes.c_long, ctypes.c_long, ctypes.c_void_p, ctypes.c_void_p]
HATA.ptrace.restype = ctypes.c_long
# İşçi süreçler ortamdan öğrenir; atanan genel değişken onlara geçmez.
TURSUZ, SILINECEK = "ENTOBI_TURSUZ" in os.environ, "silinecek"


def izle(komut, d, girdi, env):
    """Programı türsüz dosya sisteminde koşar; "takas" adlı girdi ise klasör görünür (okunduktan sonra bağlantıyla değişmiş gibi). Dönen `subprocess.run`ınki gibidir."""
    TRACEME, GETREGS, SETREGS, SYSCALL, SETOPTIONS, GETDENTS, PREAD, PWRITE, FSYNC = 0, 12, 13, 24, 0x4200, 217, 17, 18, 74
    parca, boy = 0, {}

    def once():
        sinirla()
        HATA.ptrace(TRACEME, 0, None, None)

    okuma = 0
    with tempfile.TemporaryFile() as i, tempfile.TemporaryFile() as o, tempfile.TemporaryFile() as h:
        i.write(girdi)
        i.seek(0)
        p = subprocess.Popen(komut, cwd=d, stdin=i, stdout=o, stderr=h, env=env, preexec_fn=once)
        os.waitpid(p.pid, 0)
        # Sistem çağrısı durağı ayrı işaretlenir, iş parçacıkları da izlenir, betik ölürse program da ölür.
        HATA.ptrace(SETOPTIONS, p.pid, None, 1 | 8 | 0x100000)
        iceride, kod, sira = {}, None, [(p.pid, 0)]
        while kod is None:
            for pid, sinyal in sira:
                HATA.ptrace(SYSCALL, pid, None, sinyal)
            pid, st = os.waitpid(-1, 0x40000000)
            sira = []
            if os.WIFEXITED(st) or os.WIFSIGNALED(st):
                if pid == p.pid:
                    kod = os.waitstatus_to_exitcode(st)
                continue
            sinyal = os.WSTOPSIG(st)
            sira = [(pid, 0 if sinyal in (5, 19, 0x85) else sinyal)]
            if sinyal != 0x85:
                continue
            iceride[pid] = not iceride.get(pid, False)
            r = Regs()
            HATA.ptrace(GETREGS, pid, None, ctypes.byref(r))
            if r.orig_rax in (PREAD, PWRITE):
                if iceride[pid]:
                    parca += 1
                    boy[pid] = r.rdx
                    r.rdx = min(r.rdx, 1 if parca % 3 == 0 else 1 + parca * 37 % 5000)
                else:
                    r.rdx = boy[pid]
                    if parca % 5 == 0:
                        r.rax = 2**64 - 4
                HATA.ptrace(SETREGS, pid, None, ctypes.byref(r))
                continue
            if r.orig_rax == FSYNC and not iceride[pid] and r.rax == 0:
                r.rax = 2**64 - 5
                HATA.ptrace(SETREGS, pid, None, ctypes.byref(r))
                continue
            if iceride[pid] or r.orig_rax != GETDENTS or not 0 < r.rax < 1 << 32:
                continue
            with open(f"/proc/{pid}/mem", "r+b", 0) as m:
                m.seek(r.rsi)
                b, k = bytearray(m.read(r.rax)), 0
                while k < len(b):
                    b[k + 18] = 4 if b[k + 19 :].startswith(b"takas\0") else 0
                    k += int.from_bytes(b[k + 16 : k + 18], "little")
                m.seek(r.rsi)
                m.write(b)
            okuma += 1
            try:
                os.unlink(f"/proc/{pid}/fd/{r.rdi}/{SILINECEK}")
            except OSError:
                pass
        p.returncode = kod
        if not okuma:
            raise RuntimeError("izlenen programda klasör okuması görülmedi")
        o.seek(0)
        h.seek(0)
        return subprocess.CompletedProcess(komut, kod, o.read(), h.read())


def kutuda(betik=__file__):
    """Kendini kutuda yeniden başlatır; kutunun içindeysek döner."""
    if os.environ.get("ENTOBI_KUTU") == "1" and not os.access(KOK, os.W_OK) and not os.listdir("/tmp"):
        return
    if not shutil.which("bwrap"):
        sys.exit("bwrap yok: sınanan kod dosya sildiği için kutusuz koşulmaz")
    ortam = {**os.environ, "ENTOBI_KUTU": "1", "ENTOBI": "/kutu-ikili", "PYTHONDONTWRITEBYTECODE": "1"}
    # İkili /tmp altında olabilir; açık dosya numarasından okunup kutunun içine konur.
    ikili = os.open(ENTOBI, os.O_RDONLY)
    os.set_inheritable(ikili, True)
    ortam["ENTOBI"] = "/dev/shm/entobi"
    os.execvpe("bwrap", ["bwrap", "--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--perms", "0755", "--file", str(ikili),
                         "/dev/shm/entobi", "--unshare-all", "--die-with-parent", "--chdir", "/tmp", sys.executable, str(Path(betik).resolve()), *sys.argv[1:]],
               ortam)


# ---- Python karşılığı: aynı kurallar, işletim sisteminin kendi çağrılarıyla ----
def tur(m):
    return {stat.S_IFREG: "Dosya", stat.S_IFDIR: "Klasör", stat.S_IFLNK: "Bağlantı"}.get(stat.S_IFMT(m), "Diğer")


def renameat2(a, b, bayrak):
    if HATA.renameat2(-100, a.encode(), -100, b.encode(), bayrak):
        n = ctypes.get_errno()
        raise OSError(n, os.strerror(n))


class Ozel(Exception):
    pass


def adlar(k):
    """(ad, tür) bayt sırasıyla; UTF-8 olmayan ilk ad hatadır."""
    out = []
    if TURSUZ:
        os.scandir(k).close()
        try:
            os.unlink(os.path.join(k, SILINECEK))
        except OSError:
            pass
        # Tür tek tek sorulur: girilemeyen klasörde öğrenilemez, girdi atlanmaz.
        if os.listdir(k) and not os.access(k, os.X_OK):
            raise PermissionError(13, "")
    for g in sorted(os.scandir(os.fsencode(k)), key=lambda g: g.name):
        a = g.name
        try:
            ad = a.decode()
        except UnicodeDecodeError:
            kacis = "".join(chr(c) if 32 <= c < 127 and c != 92 else f"\\x{c:02x}" for c in a)
            raise Ozel("Diğer", k, f"içindeki '{kacis}' adı geçerli UTF-8 değil")
        t = "Bağlantı" if g.is_symlink() else "Klasör" if g.is_dir(follow_symlinks=False) else "Dosya" if g.is_file(follow_symlinks=False) else "Diğer"
        out.append((ad, t))
    return out


def gez(k, on):
    out = []
    for ad, t in adlar(k):
        out += gez(posixpath.join(k, ad), on + ad + "/") if t == "Klasör" else [on + ad]
    return out


def isle(y, kip, adimlar):
    f = os.open(y, os.O_RDONLY if kip == "r" else os.O_RDWR | (os.O_CREAT if kip == "c" else 0), 0o666)
    try:
        if stat.S_ISDIR(os.fstat(f).st_mode):
            raise IsADirectoryError(21, "")
        out, kirik = "", False
        for a in adimlar.split(";"):
            ne, *x = a.split(":")
            x = [int(k) for k in x]
            try:
                if kirik:
                    out += "!KIRIK "
                    continue
                if ne == "o":
                    b = os.pread(f, x[1], x[0])
                    out += f"{len(b)}:{(b'%c' % 7 + b + b'%c' % 7 * (x[1] + 1 - len(b))).hex()} "
                    continue
                if ne == "b":
                    out += f"{os.fstat(f).st_size} "
                    continue
                if ne == "y":
                    os.pwrite(f, bytes((x[2] + i) % 251 for i in range(x[1])), x[0])
                elif ne == "s":
                    os.ftruncate(f, x[0])
                elif ne == "k":
                    kirik = True
                    if TURSUZ:
                        raise OSError(5, "")
                    os.fsync(f)
                    kirik = False
                out += "tamam "
            except PermissionError:
                out += "!İzinYok "
            except OSError:
                out += "!Diğer "
        return out
    finally:
        os.close(f)


def kopyala(a, b, ez):
    if posixpath.basename(b) in ("", ".", ".."):
        raise Ozel("Diğer", b, None)
    try:
        if not stat.S_ISREG(os.stat(a).st_mode):
            raise Ozel("Diğer", a, None)
        with open(a, "rb") as f:
            veri = f.read()
    except PermissionError:
        raise Ozel("İzinYok", a, None)
    except FileNotFoundError:
        raise Ozel("Bulunamadı", a, None)
    except OSError:
        raise Ozel("Diğer", a, None)
    izin = os.stat(a).st_mode & 0o777
    if not ez and os.path.lexists(b):
        raise Ozel("ZatenVar", b, None)
    g = posixpath.join(posixpath.dirname(b), ".model-kopya")
    try:
        with open(g, "xb") as f:
            f.write(veri)
        try:
            if TURSUZ:
                raise OSError(5, "")
            os.chmod(g, izin)
            os.rename(g, b)
        except OSError:
            os.unlink(g)
            raise
    except PermissionError:
        raise Ozel("İzinYok", b, None)
    except FileNotFoundError:
        raise Ozel("Bulunamadı", b, None)
    except OSError:
        raise Ozel("Diğer", b, None)
    return ""


def yap(p):
    ne, y = p[0], p[1]
    if ne == "açık":
        return ""
    if ne == "işle":
        return isle(y, p[2], p[3])
    if ne in ("kopya", "kopyaEz"):
        return kopyala(y, p[2], ne == "kopyaEz")
    if ne == "bilgi":
        s = os.stat(y)
        return tur(s.st_mode), s.st_size, s.st_mtime_ns // 10**9 + s.st_mtime_ns % 10**9 / 1e9
    if ne == "listele":
        return "".join(f"{a}/{t}/" for a, t in adlar(y))
    if ne == "gez":
        return "|".join(gez(y, ""))
    if ne == "oluştur":
        os.makedirs(y, exist_ok=True)
        # Python "dosya/." için sessizce döner.
        if not os.path.isdir(y):
            os.mkdir(y)
    elif ne in ("taşı", "ez"):
        try:
            renameat2(y, p[2], ne == "taşı")
        except FileNotFoundError:
            raise Ozel("Bulunamadı", p[2] if os.path.lexists(y) else y, "")
        except FileExistsError:
            raise Ozel("ZatenVar", p[2], "")
    elif ne == "sil":
        os.unlink(y)
    elif ne == "boş":
        os.rmdir(y)
    elif ne == "ağaç":
        s = y.rstrip("/")
        if posixpath.basename(s) in ("", ".", ".."):
            raise Ozel("Diğer", y, None)
        if not stat.S_ISDIR(os.lstat(s).st_mode):
            raise Ozel("Diğer", s, None)
        # Üst klasör baştan çözülür: yol, silinen ağacın içinden geçebilir.
        shutil.rmtree(os.path.join(os.path.realpath(posixpath.dirname(s) or ".", strict=True), posixpath.basename(s)))
    else:
        return "|".join([posixpath.basename(y), posixpath.dirname(y), posixpath.splitext(y)[1], posixpath.join(y, p[2])])
    return ""


def model(p):
    try:
        return yap(p)
    except Ozel as e:
        return ("HATA", *e.args)
    except FileNotFoundError:
        return "HATA", "Bulunamadı", None, None
    except PermissionError as e:
        return "HATA", "İzinYok" if e.errno in (1, 13) else "Diğer", None, None
    except FileExistsError:
        return "HATA", "ZatenVar", None, None
    except OSError:
        return "HATA", "Diğer", None, None


# ---- başlangıç klasörü ve işlemler ----
PARCA = ["a", "b", "ç", "Z", "uzun ad", ".gizli", "d.txt", "e.tar.gz", ".a", "..x", "..."]


def kur(d, r):
    """Aynı tohumla üç klasörde aynı ağaç."""
    klasorler, hepsi, r = [""], [], random.Random(r)
    for _ in range(r.randrange(3, 14)):
        k = r.choice(klasorler)
        y = posixpath.join(k, r.choice(PARCA)) if k else r.choice(PARCA)
        t = d / y
        if os.path.lexists(t):
            continue
        hepsi.append(y)
        z = r.random()
        if z < 0.4:
            t.mkdir()
            klasorler.append(y)
        elif z < 0.8:
            t.write_bytes(r.randbytes(r.choice([0, 1, 40, 5000, 70000])))
            t.chmod(r.choice([0o644, 0o644, 0o640, 0o755, 0o4755, 0o444, 0o600, 0o000]))
            ns = r.choice([0, 1, 999_999_999, r.randrange(2**61), -r.randrange(2**60), -(10**9), -(5 * 10**9), -1, -999_999_999, 10**18])
            os.utime(t, ns=(ns, ns))
        elif z < 0.95:
            os.symlink(r.choice(["a", "b", "../a", ".", "..", "hiç", "/etc/hostname", "ç/Z"]), t)
        else:
            os.mkfifo(t)
    if r.random() < 0.08:
        k = d / r.choice(klasorler)
        (Path(os.fsdecode(os.fsencode(k) + b"/" + r.choice([b"\xff\xfe.txt", b"a\\\xc3", b"\xe7 ~\x7f\x1f"])))).write_bytes(b"")
    for k in klasorler if TURSUZ else []:
        if r.random() < 0.4:
            (d / k / SILINECEK).write_bytes(b"")
    if r.random() < 0.2 and len(klasorler) > 1:
        (d / r.choice(klasorler[1:])).chmod(r.choice([0o555, 0o000, 0o600]))
    return hepsi


def yol(r, var):
    z = r.random()
    if z > 0.55:
        return r.choice(var) + "/" * (r.random() < 0.05)
    if z < 0.03:
        return r.choice(["", ".", "..", "/", "a/..", "a/.", "a//b", "./a"])
    s = "/".join(r.choice(PARCA[:4] if r.random() < 0.8 else PARCA) for _ in range(r.choice([1, 1, 1, 2, 2, 3])))
    return s + "/" * (r.random() < 0.08)


def islem(r, var, boru):
    ne = r.choice(["bilgi", "listele", "listele", "gez", "oluştur", "oluştur", "taşı", "taşı", "ez", "sil", "boş", "ağaç", "yol", "işle", "işle", "işle", "kopya", "kopyaEz"])
    if ne == "yol":
        m = lambda: "".join(r.choice(["/", "/", ".", ".", "a", "ğ", "txt"]) for _ in range(r.randrange(8)))
        return [ne, m(), m()]
    y = yol(r, var)
    if ne == "işle":
        # Okumak için açılan boru, yazan gelene dek bekletir.
        kip = r.choice("wcc" if boru else "rwcc")
        n = lambda: r.choice([0, 1, 2, 3, 17, 39, 40, 41, 4999, 5000, 69990])
        adim = {"o": lambda: f"o:{r.choice([n(), n(), 2**62, 2**63 - 1])}:{r.choice([0, 1, 5, 60])}", "b": lambda: "b", "k": lambda: "k",
                "y": lambda: f"y:{n()}:{r.choice([0, 1, 2, 3, 50, 700])}:{r.randrange(256)}", "s": lambda: f"s:{n()}"}  # fmt: skip
        return [ne, y, kip, ";".join(adim[r.choice("oob" if kip == "r" else "oobysyk")]() for _ in range(r.randrange(1, 7)))]
    if ne in ("kopya", "kopyaEz"):
        return [ne, y, yol(r, ["yeni", "a/yeni", *var])]
    if ne == "gez" and y in ("..", "/", ""):
        y = "."
    if ne in ("sil", "boş", "ağaç", "taşı", "ez") and y in ("/", ".."):
        y = "a"
    return [ne, y, yol(r, ["yeni", "a/yeni", *var])] if ne in ("taşı", "ez") else [ne, y]


def icerik(y, s):
    try:
        return hash(open(y, "rb").read()) if stat.S_ISREG(s.st_mode) else 0
    except OSError:
        return "okunamadı"


def hal(d):
    out = []
    for k, ks, fs in os.walk(os.fsencode(d), onerror=lambda e: out.append(("okunamadı", os.path.relpath(e.filename, os.fsencode(d))))):
        for a in ks + fs:
            y = os.path.join(k, a)
            try:
                s = os.lstat(y)
            except PermissionError:
                out.append(("bakılamadı", os.path.relpath(y, os.fsencode(d))))
                continue
            out.append((os.path.relpath(y, os.fsencode(d)), s.st_mode, s.st_size, os.readlink(y) if stat.S_ISLNK(s.st_mode) else b"", icerik(y, s)))
    return sorted(out, key=repr)


def yeni(t):
    return abs(t - time.time()) < 600


def esit(p, bek, bul):
    if isinstance(bek, tuple) and bek[0] == "HATA":
        q = bul.split("\t")
        if q[0] != "HATA" or q[1] != bek[1]:
            return False
        # Modelin söylemediği yol: istenen yol ya da (klasör oluşturmada) onun başı, (gezmede) altındaki.
        if bek[2] is None:
            return p[1].startswith(q[2]) or q[2].startswith(p[1].rstrip("/")) if p[0] in ("oluştur", "gez", "ağaç") else q[2] == p[1]
        return q[2] == bek[2] and (bek[3] is None or q[3] == bek[3])
    if p[0] == "bilgi":
        q = bul.split(" ")
        # Koşu sırasında değişen klasörün zamanı üç kopyada ayrıdır.
        return len(q) == 3 and (q[0], int(q[1])) == bek[:2] and (float(q[2]) == bek[2] or yeni(float(q[2])) and yeni(bek[2]))
    return bul == bek or p[0] == "açık"


def sinirla():
    """Bilerek bozulmuş derleyicinin programı bilgisayarı yormasın."""
    resource.setrlimit(resource.RLIMIT_AS, (3 << 30, 3 << 30))
    resource.setrlimit(resource.RLIMIT_CPU, (10, 10))
    resource.setrlimit(resource.RLIMIT_FSIZE, (1 << 26, 1 << 26))


def kos(tohum):
    r = random.Random(tohum)
    ust = Path(f"/tmp/k{tohum}")
    # Derin: yukarı çıkan bağlantı ("a" → "..", "a/..") yolların ortak klasörüne varmasın.
    ds = [ust / x / "1/2/3/4/5/iş" for x in ("model", "makine", "yerel")]
    kt = r.randrange(2**60)
    for d in ds:
        d.mkdir(parents=True)
        var = kur(d, kt)
    boru = any(stat.S_ISFIFO(s[1]) for s in hal(ds[0]) if len(s) > 2)
    ps = [["açık", ""], *(islem(r, var, boru) for _ in range(25)), ["açık", ""]]
    girdi = "".join("\t".join(p) + "\n" for p in ps).encode()
    env = {**os.environ, "ENTOBI_YEREL_DENETIM": "1"}
    calistir = lambda c, d: subprocess.run(c, cwd=d, input=girdi, capture_output=True, env=env, timeout=30, preexec_fn=sinirla)
    cikan = [izle(c, d, girdi, env) if TURSUZ else calistir(c, d) for c, d in zip((["/tmp/d.ent"], ["/tmp/d"]), ds[1:])
             for c in [[ENTOBI, *c] if c[0].endswith(".ent") else c]]
    os.chdir(ds[0])
    beklenen, yarim = [], False
    for p in ps:
        beklenen.append(model(p))
        # Yarıda kalan ağaç silmede hangi dosyaların kaldığı sıraya bağlıdır: gerisi karşılaştırılmaz.
        if p[0] == "ağaç" and beklenen[-1][:2] == ("HATA", "İzinYok"):
            yarim = True
            break
    fark, hatali = None, sum(b[:1] == ("HATA",) for b in beklenen)
    satir = [o.stdout.decode(errors="replace").split("\n") for o in cikan]
    for k, (p, b) in enumerate(zip(ps, beklenen)):
        for ad, s in zip(("makine", "yerel"), satir):
            if k >= len(s) or not esit(p, b, s[k]):
                fark = f"{k}. işlem {p}\nbeklenen {b}\n{ad}: {s[k] if k < len(s) else 'satır yok'}"
                break
        if not fark and p[0] not in ("bilgi", "açık") and satir[0][k] != satir[1][k]:
            fark = f"{k}. işlem {p}\nmakine: {satir[0][k]}\nyerel: {satir[1][k]}"
        if fark:
            break
    for ad, s in zip(("makine", "yerel"), satir):
        if not fark and s[0] != s[len(ps) - 1]:
            fark = f"{ad}: başta {s[0]} açık dosya vardı, sonda {s[len(ps) - 1]}"
    if not fark and not yarim:
        h = [hal(d.parents[4]) for d in ds]
        for ad, x, o in zip(("makine", "yerel"), h[1:], cikan):
            if x != h[0]:
                fark = f"{ad}: son hâl farklı\n{[y for y in h[0] if y not in x]}\n{[y for y in x if y not in h[0]]}"
            elif o.returncode or o.stderr:
                fark = f"{ad}: çıkış {o.returncode} {o.stderr.decode()[:300]}"
    for k, ks, _ in os.walk(ust):
        for a in ks:
            if not os.path.islink(os.path.join(k, a)):
                os.chmod(os.path.join(k, a), 0o755)
    os.chdir("/tmp")
    shutil.rmtree(ust)
    return tohum, len(beklenen), hatali, fark


def yaris(sure, tohum):
    """Silme sürerken ağacın içindeki klasör, dışarıyı gösteren bağlantıyla durmadan yer değiştirir; taşımada rakip aynı hedefi oluşturur."""
    r, son = random.Random(tohum), time.time() + sure
    tur_, bozuk, ezilen, degisen, ikisi, kalan, silinen = 0, 0, 0, 0, 0, 0, 0
    while time.time() < son:
        for c in ([ENTOBI, "/tmp/y.ent"], ["/tmp/y"]):
            tur_ += 1
            d = Path(f"/tmp/y{tur_}")
            (d / "dış/alt").mkdir(parents=True)
            for i in range(20):
                (d / f"dış/alt/önemli{i}").write_text("x")
            n = 12
            for i in range(n):
                (d / f"ağaç{i}/kurban/alt").mkdir(parents=True)
                for j in range(r.randrange(1, 60)):
                    (d / f"ağaç{i}/kurban/alt/f{j}").write_text("")
                os.symlink("../dış", d / f"ağaç{i}/bağ")
            p = subprocess.Popen([*c, "ağaç", str(n)], cwd=d, stdout=subprocess.PIPE, text=True)
            while p.poll() is None:
                for i in range(n):
                    try:
                        renameat2(f"{d}/ağaç{i}/kurban", f"{d}/ağaç{i}/bağ", 2)
                        degisen += 1
                    except OSError:
                        pass
            # Klasörün adı son anda bağlantıya geçerse silme hata verebilir; ama sildim dediği ağaç durmamalı.
            sildim = p.communicate()[0].split()
            silinen += len(sildim)
            kalan += sum((d / f"ağaç{i}").exists() for i in sildim)
            bozuk += not (d / "dış/alt").is_dir() or len(os.listdir(d / "dış/alt")) != 20
            m = 400
            for i in range(m):
                (d / f"kaynak{i}").write_text("k")
            p = subprocess.Popen([*c, "taşı", str(m)], cwd=d, stdout=subprocess.PIPE, text=True)
            benim = []
            for i in range(m) if tur_ % 4 < 2 else reversed(range(m)):
                try:
                    os.close(os.open(f"{d}/hedef{i}", os.O_CREAT | os.O_EXCL | os.O_WRONLY))
                    benim.append(i)
                except FileExistsError:
                    pass
            p.communicate()
            # Rakibin oluşturduğu hedef yerinde ve boş durmalı; kaynak da kaybolmamalı.
            ezilen += sum((d / f"hedef{i}").read_text() != "" or not (d / f"kaynak{i}").exists() for i in benim)
            ikisi += 0 < len(benim) < m
            shutil.rmtree(d)
    print(f"{tur_} tur: {degisen} yer değiştirme, dışarısı bozulan {bozuk}, {silinen} ağaç silindi, sildim denip duran {kalan}; {ikisi} turda iki süreç de hedef oluşturdu, ezilen {ezilen}")
    sys.exit(bool(bozuk or ezilen or kalan or not degisen or not ikisi or not silinen))


def main():
    if sys.argv[1] == "--tursuz":
        os.environ["ENTOBI_TURSUZ"] = "1"
    kutuda()
    for ad, src in (("d", PROGRAM), ("y", YARIS)):
        Path(f"/tmp/{ad}.ent").write_text(src)
        o = subprocess.run([ENTOBI, "derle", f"/tmp/{ad}.ent", "-o", f"/tmp/{ad}"], capture_output=True, text=True)
        if o.returncode:
            sys.exit(o.stderr)
    if sys.argv[1] == "--yaris":
        yaris(float(sys.argv[2]), int(sys.argv[3]))
    if sys.argv[1] == "--tursuz":
        del sys.argv[1]
        # Girişi kapalı başlatılan programda açılan ilk klasörün numarası 0'dır; o da geçerlidir.
        g = Path("/tmp/g/iş")
        (g / "ağaç0/a").mkdir(parents=True)
        subprocess.run(["/tmp/y", "ağaç", "1"], cwd=g, preexec_fn=lambda: os.close(0))
        if (g / "ağaç0").exists():
            sys.exit("girişi kapalı programda ağaç silinmedi")
        (g / "dış/alt").mkdir(parents=True)
        for c in [["/tmp/y"], [ENTOBI, "/tmp/y.ent"]]:
            (g / "ağaç0").mkdir()
            os.symlink("../dış", g / "ağaç0/takas")
            izle([*c, "ağaç", "1"], g, b"", dict(os.environ))
            if (g / "ağaç0").exists() or not (g / "dış/alt").exists():
                sys.exit(f"{c[0]}: klasörken bağlantıya dönüşen girdi yanlış silindi")
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    islem_, hatali, fark = 0, 0, 0
    with ProcessPoolExecutor(int(os.environ.get("IS", "3"))) as h:
        for t, i, e, f in h.map(kos, (tohum * 1_000_003 + i for i in range(n)), chunksize=4):
            islem_, hatali = islem_ + i, hatali + e
            if f:
                fark += 1
                if fark <= int(os.environ.get("GOSTER", "4")):
                    print(f"=== {t} ===\n{f[:900]}\n")
    print(f"{n} koşu, {islem_} işlem ({hatali} hata beklenen): {fark} fark")
    sys.exit(fark > 0)


if __name__ == "__main__":
    main()
