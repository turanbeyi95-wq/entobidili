#!/usr/bin/env python3
"""Dil sunucusunun (`entobi sunucu`, öneri 040) sınaması. Ölçüt derleyicinin kendisidir; hiçbir program çalıştırılmaz.

  ad        rastgele bir ad değiştirilir: bayt kodu (adlar dışında) aynı kalmalı. Hiç kullanılmamış yeni ad reddediliyorsa
            bir kullanım kaçırılmıştır.
  tamamla   `x.ad`daki `ad` (ya da yalın bir ad) silinir, satırın gerisi bazen kesilir: `ad` önerilmeli; önerilen adlar
            yazılınca "böyle bir ad yok" denmemeli.
  bilgi     tipi yazılmamış değişkene sunucunun söylediği tip yazılır: program derlenmeli, bayt kodu aynı kalmalı.
  protokol  gerçek düzenleyici gibi konuşulur: çok dosyalı ad değiştirme, kaydedilmemiş metin, ölen ve takılan işçi.
  bozuk     programlar rastgele kesilir, karıştırılır: işçi çökmemeli, 10 saniyeyi aşmamalı.

Kullanım: sunucu_sina.py <deneme sayısı> <tohum> [ad|tamamla|bilgi|bozuk|protokol …]     (IS=<süreç sayısı>)"""
import glob, json, os, random, re, subprocess, sys, tempfile, time, urllib.parse
from collections import Counter
from multiprocessing import Pool

KOK = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ENTOBI = os.environ.get("ENTOBI", os.path.join(KOK, "target/release/entobi"))
KELIME = re.compile(r"[^\W\d]\w*")


class Coktu(Exception):
    pass


def uri(p):
    return "file://" + urllib.parse.quote(p, safe="/-._~")


def u16(t):
    return len(t.encode("utf-16-le", "surrogatepass")) // 2


def yer(m, i):
    b = m[:i]
    return {"line": b.count("\n"), "character": u16(b[b.rfind("\n") + 1:])}


def geri(m, k):
    satirlar = m.split("\n")
    s, n, i = satirlar[k["line"]], 0, 0
    while i < len(s) and n < k["character"]:
        n += u16(s[i])
        i += 1
    return sum(len(x) + 1 for x in satirlar[: k["line"]]) + i


class Isci:
    def __init__(s):
        s.hata = tempfile.TemporaryFile()
        s.p = subprocess.Popen([ENTOBI, "sunucu", "--işçi"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=s.hata)

    def sor(s, is_, yol, metin, konum=None, **k):
        q = {"iş": is_, "uri": uri(yol), "açık": {uri(yol): metin}, **k}
        if konum is not None:
            q["konum"] = yer(metin, konum)
        t = time.time()
        try:
            s.p.stdin.write((json.dumps(q, ensure_ascii=False) + "\n").encode())
            s.p.stdin.flush()
        except BrokenPipeError:
            pass
        l = s.p.stdout.readline()
        if not l or time.time() - t > 10:
            s.hata.seek(0)
            iz = s.hata.read().decode(errors="replace")[-300:]
            s.p.kill()
            s.__init__()
            raise Coktu(iz or "yavaş")
        return json.loads(l)


ISCI = None


def isci():
    global ISCI
    ISCI = ISCI or Isci()
    return ISCI


def uygula(m, duzenler):
    for d in sorted(duzenler, key=lambda d: (-d["range"]["start"]["line"], -d["range"]["start"]["character"])):
        a, b = geri(m, d["range"]["start"]), geri(m, d["range"]["end"])
        m = m[:a] + d["newText"] + m[b:]
    return m


def sok(yol, metin):
    """Bayt kodu; kaynak `yol`un yanında geçici dosyadan okunur (`kullan` yolları tutsun)."""
    with tempfile.TemporaryDirectory(dir=os.path.join(KOK, "target")) as d:
        g = os.path.join(d, os.path.basename(yol))
        open(g, "w").write(metin)
        r = subprocess.run([ENTOBI, "sök", g], capture_output=True)
    return r.returncode, r.stdout.decode(errors="replace")


def programlar():
    out = []
    for p in sorted(glob.glob(KOK + "/testler/*.ent") + glob.glob(KOK + "/ornekler/*.ent") + glob.glob(KOK + "/olcum/*.ent")):
        m = open(p, encoding="utf-8", errors="replace").read()
        # Projenin başka dosyasını kullananlar geçici yerde derlenmez; onları tests/sunucu.rs sınar.
        if "//! hata" in m or 'kullan "' in m or "\r" in m or len(m) > 60000:
            continue
        out.append((p, m))
    return out


PROGRAM = programlar()


def adlar(m):
    """Yorum ve düz metin dışındaki sözcükler (metin içi ifadeler dahil)."""
    out, i, yigin = [], 0, []
    while i < len(m):
        c = m[i]
        if yigin and yigin[-1] == '"':
            if c == "\\":
                i += 3 if m.startswith("u{", i + 1) else 2
                continue
            if c == '"' or c == "\n":
                yigin.pop()
            elif c == "{":
                yigin.append("{")
            i += 1
            continue
        if m.startswith("//", i):
            i = m.find("\n", i)
            if i < 0:
                break
            continue
        if c == "'":  # harfin sayısı (öneri 042)
            i = m.find("'", i + (3 if m[i + 1] == "\\" else 2)) + 1
            continue
        if c == '"':
            yigin.append('"')
        elif c == "{" and yigin:
            yigin.append("(")
        elif c == "}" and yigin:
            yigin.pop()
        k = KELIME.match(m, i)
        if k and not (i and (m[i - 1].isalnum() or m[i - 1] == "_")):
            out.append((i, k.group()))
            i = k.end()
        else:
            i += 1
    return out


# Yalnız yerine göre özel olan sözcükler: ad değillerse sunucuya sorulmaz.
YERINE_GORE = {"değiştir", "taşı", "entobi", "olarak", "çekirdek", "güvensiz", "genişler", "kopyasız", "bitler", "açık", "sıkışık", "büyükUçlu", "standart", "uygula", "bit", "önce", "başlat", "yerleşim", "çevir", "pay"}
BIRIM = re.compile(r"(?:[\w)]|çevir|para)<[\w*/ ]*$")
ANAHTAR = set(re.findall(r'^    \("(\w+)", Kw::', open(KOK + "/src/sozcuk.rs").read(), re.M)) | {"doğru", "yanlış", "yok", "öz"}


def sorulur(m):
    """Sınanacak adlar: anahtar sözcük ve ölçü birimi değil."""
    out = []
    for i, w in adlar(m):
        if w in ANAHTAR or w in YERINE_GORE or w == "_":
            continue
        if BIRIM.search(m[max(0, i - 30): i]) and re.match(r"[\w*/ ]*>", m[i:]) and not re.search(r"\b(dizi|harita|dilim|Sonuç|[A-ZÇĞİÖŞÜ]\w*)<[\w ]*$", m[max(0, i - 30): i]):
            continue
        out.append((i, w))
    return out


def ad(r):
    yol, m = r.choice(PROGRAM)
    a = sorulur(m)
    if not a:
        return "boş", None
    i, w = r.choice(a)
    # `Ad<A, B>(…)` yazımı büyük harfle tanınır.
    yeni_ad = "YepyeniAd7" if w[0].isupper() else "yepyeniAd7"
    y = isci().sor("adDeğiştir", yol, m, i + r.randint(0, len(w)), ad=yeni_ad)
    if "hata" in y:
        h = y["hata"]
        if "kendisinin" in h or "standart kütüphanenin" in h or "dosyasının adıdır" in h:
            return "Entobi'nin adı", None
        return "KUSUR", f"{w}: {h}"
    (d,) = y["sonuç"]["changes"].values()
    if any(m[geri(m, x["range"]["start"]): geri(m, x["range"]["end"])] != w for x in d):
        return "KUSUR", f"{w}: başka yer değişti"
    yeni = uygula(m, d)
    once, sonra = sok(yol, m), sok(yol, yeni)
    if once[0] != 0:
        return "derlenmez", None
    es = lambda t: re.sub(r"\s+", " ", re.sub(rf"\b{re.escape(w)}\b|[yY]epyeniAd7", "@", t))
    # Bu adlar metinde geçince giriş modülünün bir parçası yüklenir: sıra numaraları kayar, yalnız derlenmesine bakılır.
    if sonra[0] == 0 and w in {"para", "ikili", "onaltılı", "toplam", "ortalama", "enBüyük", "enKüçük"}:
        return "değişti", None
    if sonra[0] != 0 or es(once[1]) != es(sonra[1]):
        return "KUSUR", f"{w}: bayt kodu değişti"
    return "değişti", None


def tamamla(r):
    yol, m = r.choice(PROGRAM)
    a = sorulur(m)
    noktali = [(i, w) for i, w in a if m[i - 1: i] == "."]
    if noktali and r.random() < 0.7:
        a = noktali
    if not a:
        return "boş", None
    i, w = r.choice(a)
    satir = m[m.rfind("\n", 0, i) + 1: i]
    # Yeni bir ad verilen yerde öneri beklenmez.
    onceki = re.search(r"(\w+)\s*$", satir)
    if not satir.endswith(".") and (
        (onceki and onceki.group(1) in {"değişken", "sabit", "fonksiyon", "yapı", "çeşit", "arayüz", "her", "yakala", "olarak", "bitler", "birim"})
        or "kullan " in satir or re.search(r"bitler \w+: $", satir) or w == "mantık" and "\nbitler " in m or re.match(r"\s*:(?!:)|\s*=>", m[i + len(w):])
    ):
        return "boş", None
    b = r.choice([0, 0, 1, len(w)])
    kes = r.random() < 0.4
    son = m[i + len(w):]
    if kes:
        son = son[son.find("\n"):] if "\n" in son else ""
    metin = m[:i] + w[:b] + son
    y = isci().sor("tamamla", yol, metin, i + b)
    one = {x["label"]: x for x in y["sonuç"]["items"]}
    if w not in one:
        # Bu ad yalnız burada tanımlanıyor (kalıp, parametre, alan tanımı): öneri beklenmez.
        t = isci().sor("tanım", yol, m, i)
        t = t.get("sonuç")
        if t and geri(m, t["range"]["start"]) == i and t["uri"] == uri(yol):
            return "tanım", None
        return ("KUSUR" if not kes else "KESİK"), f"{w!r} önerilmedi ({len(one)} öneri): {(satir + w[:b] + '|' + son[:30])!r}"
    # Tersi: önerilen başka bir ad yazılınca "böyle bir ad yok" denmez.
    if not kes and one:
        o = r.choice(list(one.values()))
        if o["kind"] != 14:
            t = m[:i] + w[:b] + son
            e = dict(o["textEdit"])
            if o["kind"] in (2, 3) and not son.startswith("("):
                e["newText"] += "()"
            t = uygula(t, [e] + o.get("additionalTextEdits", []))
            for d in isci().sor("tanı", yol, t)["sonuç"]:
                # Başka satırdaki hata, değişkenin tipinin değişmesindendir.
                if d["range"]["start"]["line"] == e["range"]["start"]["line"] and d["code"] in ("A001", "T030", "T031", "T060") and re.search(rf"'{o['label']}' (alanı|yöntemi|durumu|adında|adlı)", d["message"]):
                    return "KUSUR", f"önerilen {o['label']!r} geçersiz: {d['message']!r} {(satir + '|')!r}"
    return "önerildi", None


def bilgi(r):
    yol, m = r.choice(PROGRAM)
    # Yalın sayılı sabitin tipi kullanıldığı yere uyar (`sabit SAYFA = 4096`): `: tam` yazmak onu değiştirir.
    a = [k for k in re.finditer(r"^\s*(?:değişken|sabit) (\w+)(?= = (?!başlat |-?[\d(]))", m, re.M)]
    if not a:
        return "boş", None
    k = r.choice(a)
    y = isci().sor("bilgi", yol, m, k.start(1)).get("sonuç")
    if not y:
        return "KUSUR", f"{k.group(1)}: bilgi yok"
    b = y["contents"]["value"].split("\n")[1]
    ad_, _, tip = b.partition(": ")
    if ad_ != k.group(1) or not tip:
        return "KUSUR", f"{k.group(1)}: {b!r}"
    once = sok(yol, m)
    if once[0] != 0:
        return "derlenmez", None
    yeni = m[: k.end(1)] + ": " + tip + m[k.end(1):]
    sonra = sok(yol, yeni)
    if sonra[0] != 0:
        return "KUSUR", f"{k.group().strip()}: {tip}"
    return "derlendi", None


def bozuk(r):
    yol, m = r.choice(PROGRAM)
    for _ in range(r.randint(1, 4)):
        i = r.randrange(len(m) + 1)
        j = min(len(m), i + r.choice([1, 3, 20, 200]))
        m = r.choice([m[:i], m[:i] + m[j:], m[:i] + r.choice("()[]{}\"'.,:<>=\n\\?ıİ😀") + m[i:], m[:i] + m[j:] + m[i:j], m[:i] + m[i:j] * 2 + m[j:]])
        m = m or " "
    i = r.randrange(len(m) + 1)
    is_ = r.choice(["tanı", "tamamla", "bilgi", "imza", "tanım", "kullanımlar", "adDeğiştir", "liste", "biçimle"])
    y = isci().sor(is_, yol, m, i, ad="yeni")
    if is_ == "tanı":
        for d in y["sonuç"]:
            a, b = d["range"]["start"], d["range"]["end"]
            if (a["line"], a["character"]) > (b["line"], b["character"]) or b["line"] > m.count("\n"):
                return "KUSUR", f"aralık: {d}"
    return is_, None


PROJE = {
    "entobi.paket": "",
    "ortak/para.ent": """// Tutar işleri.
açık arayüz Yazılır
    fonksiyon yazı(öz) -> metin
son
// Kuruş olarak tutar.
açık yapı Tutar uygula Yazılır
    açık kuruş: tam
    açık fonksiyon yazı(öz) -> metin
        döndür "{öz.kuruş} kr"
    son
son
açık fonksiyon topla(a: Tutar, b: Tutar) -> Tutar
    döndür Tutar(kuruş: a.kuruş + b.kuruş)
son
""",
    "ana.ent": """kullan "ortak/para"
yapı Not uygula para.Yazılır
    m: metin
    fonksiyon yazı(öz) -> metin
        döndür öz.m
    son
son
değişken t = para.topla(para.Tutar(1), para.Tutar(kuruş: 2))
yaz(t.kuruş, t.yazı(), Not("n").yazı())
""",
    "başka.ent": """kullan "ortak/para" olarak p
yaz(p.topla(p.Tutar(5), p.Tutar(kuruş: 6)).yazı())
""",
}


class Duzenleyici:
    """Gerçek düzenleyici gibi, gözeticiyle konuşur."""

    def __init__(s, kok):
        s.kok, s.no, s.bildirim = kok, 0, []
        s.p = subprocess.Popen([ENTOBI, "sunucu"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)

    def yolla(s, **k):
        b = json.dumps({"jsonrpc": "2.0", **k}, ensure_ascii=False).encode()
        s.p.stdin.write(b"Content-Length: %d\r\n\r\n" % len(b) + b)
        s.p.stdin.flush()

    def al(s):
        n = 0
        while (h := s.p.stdout.readline().strip()) or not n:
            if h.lower().startswith(b"content-length:"):
                n = int(h.split(b":")[1])
        return json.loads(s.p.stdout.read(n))

    def istek(s, method, **params):
        s.no += 1
        s.yolla(id=s.no, method=method, params=params)
        while True:
            m = s.al()
            if m.get("id") == s.no:
                return m
            s.bildirim.append(m)

    def tani(s, u):
        while True:
            m = s.bildirim.pop(0) if s.bildirim else s.al()
            if m.get("method") == "textDocument/publishDiagnostics" and m["params"]["uri"] == u:
                return m["params"]["diagnostics"]

    def belge(s, yol):
        return {"textDocument": {"uri": uri(os.path.join(s.kok, yol))}}

    def isci_no(s):
        r = subprocess.run(["pgrep", "-P", str(s.p.pid)], capture_output=True, text=True).stdout.split()
        return int(r[0])


def protokol():
    """Bir düzenleyici oturumu: çok dosyalı ad değiştirme, kaydedilmemiş metin, ölen ve takılan işçi."""
    with tempfile.TemporaryDirectory(dir=os.path.join(KOK, "target")) as kok:
        kok = os.path.realpath(kok)
        for y, m in PROJE.items():
            os.makedirs(os.path.dirname(os.path.join(kok, y)), exist_ok=True)
            open(os.path.join(kok, y), "w").write(m)
        d = Duzenleyici(kok)
        ana, para = PROJE["ana.ent"], PROJE["ortak/para.ent"]
        assert d.istek("textDocument/hover", **d.belge("ana.ent"))["error"]["code"] == -32002
        assert d.istek("initialize", capabilities={})["result"]["capabilities"]["renameProvider"]
        d.yolla(method="initialized", params={})
        ac = lambda y, m: d.yolla(method="textDocument/didOpen", params={"textDocument": {**d.belge(y)["textDocument"], "languageId": "entobi", "version": 1, "text": m}})
        degis = lambda y, m: d.yolla(method="textDocument/didChange", params={**d.belge(y), "contentChanges": [{"text": m}]})
        u = lambda y: d.belge(y)["textDocument"]["uri"]
        ac("ana.ent", ana)
        assert d.tani(u("ana.ent")) == []
        # Üç dosyada birden; arayüz yöntemi, onu uygulayan iki yöntem ve çağrıları birlikte değişir.
        kod = re.sub(r"//.*", "", "\n".join(PROJE.values()))
        for ad_ in ["yazı", "kuruş", "Tutar", "topla", "Yazılır"]:
            sayi = len(re.findall(rf"\b{ad_}\b", kod))
            i = re.search(rf"\b{ad_}\b(?! işleri)", para).start()
            y = d.istek("textDocument/rename", **d.belge("ortak/para.ent"), position=yer(para, i), newName="Yeni" + ad_.capitalize())
            # Kullanılan dosyadan bakınca onu kullananlar da bulunur.
            c = y["result"]["changes"]
            assert sum(map(len, c.values())) == sayi, (ad_, {k: len(v) for k, v in c.items()})
            r = d.istek("textDocument/references", **d.belge("ortak/para.ent"), position=yer(para, i), context={"includeDeclaration": True})
            assert len(r["result"]) == sayi
        # Kaydedilmemiş metin: kullanılan dosyadaki hata, onu kullanan açık belgede de görünür.
        ac("ortak/para.ent", para)
        d.tani(u("ortak/para.ent")), d.tani(u("ana.ent"))
        degis("ortak/para.ent", para.replace("b.kuruş)", "yokBöyle)"))
        assert d.tani(u("ortak/para.ent")) and "para.ent" in d.tani(u("ana.ent"))[0]["message"]
        degis("ortak/para.ent", para)
        assert not d.tani(u("ortak/para.ent")) and not d.tani(u("ana.ent"))
        # Tek tıkla düzeltme.
        yanlis = ana + 'kullan "json"\n'
        degis("ana.ent", yanlis)
        t = d.tani(u("ana.ent"))
        f = d.istek("textDocument/codeAction", **d.belge("ana.ent"), range=t[0]["range"], context={"diagnostics": t})["result"]
        assert f[0]["edit"]["changes"][u("ana.ent")][0]["newText"] == "standart/json", f
        degis("ana.ent", ana)
        tanim = d.istek("textDocument/definition", **d.belge("ana.ent"), position=yer(ana, ana.index("topla") + 2))["result"]
        assert tanim["uri"] == u("ortak/para.ent")
        # İşçi ölürse yenisi açılır.
        bilgi_ = lambda: d.istek("textDocument/hover", **d.belge("ana.ent"), position=yer(ana, ana.index("topla") + 1))
        once = bilgi_()["result"]
        assert "Tutar" in once["contents"]["value"]
        os.kill(d.isci_no(), 9)
        time.sleep(0.2)
        assert bilgi_()["result"] == once
        # Takılan işçi 10 saniyede kapatılır; o istek hata alır, sonraki yanıtlanır.
        os.kill(d.isci_no(), 19)
        t0 = time.time()
        assert "10 saniye" in bilgi_()["error"]["message"] and 9 < time.time() - t0 < 13
        assert bilgi_()["result"] == once
        assert d.istek("bilinmeyen/istek")["error"]["code"] == -32601
        assert d.istek("shutdown")["result"] is None
        d.yolla(method="exit")
        assert d.p.wait(5) == 0
    print("protokol: geçti")


ISLER = {"ad": ad, "tamamla": tamamla, "bilgi": bilgi, "bozuk": bozuk}


def bir(a):
    is_, tohum = a
    r = random.Random(f"{is_} {tohum}")
    try:
        return is_, tohum, *ISLER[is_](r)
    except Coktu as e:
        return is_, tohum, "KUSUR", f"işçi çöktü: {e}"


def main():
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    isler = sys.argv[3:] or list(ISLER)
    if "protokol" in isler or not sys.argv[3:]:
        protokol()
    isler = [i for i in isler if i != "protokol"]
    say, kusur = Counter(), []
    with Pool(int(os.environ.get("IS", "6"))) as p:
        for is_, t, sonuc, ek in p.imap_unordered(bir, [(i, f"{tohum}-{k}") for i in isler for k in range(n)], chunksize=20):
            say[is_, sonuc] += 1
            if sonuc == "KUSUR" or (sonuc == "KESİK" and os.environ.get("KESIK")):
                kusur.append(f"{is_} {t}: {ek}")
    for i in isler:
        print(f"{i:8}", ", ".join(f"{s}: {k}" for (j, s), k in sorted(say.items()) if j == i))
        kesik = say[i, "KESİK"]
        # Yarım satır her zaman onarılamaz; oran sınanır.
        if kesik and kesik > 0.1 * (kesik + say[i, "önerildi"]):
            kusur.append(f"{i}: yarım satırların çoğunda öneri yok ({kesik})")
    print(f"kusur: {len(kusur)}")
    for k in kusur[: int(os.environ.get("GOSTER", "25"))]:
        print("  " + k[:420])
    sys.exit(bool(kusur))


if __name__ == "__main__":
    main()
