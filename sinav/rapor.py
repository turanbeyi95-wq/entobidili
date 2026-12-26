#!/usr/bin/env python3
"""Sınav kayıtlarından özet rapor (Markdown).

    python3 sinav/rapor.py sinav/sonuclar/2026-11-01-haiku [başka klasör ...] [--yaz rapor.md]

Ölçütler ve karar kuralları: belgeler/LLM_SINAVI.md §6–7. Birincil birim görevdir: bir görevin örnekleri önce
kendi içinde ortalanır, güven aralıkları görevleri yeniden örnekleyen önyüklemeyle (sabit tohum) hesaplanır.
Yalnız Python standart kütüphanesi kullanılır.
"""

from __future__ import annotations

import argparse
import gzip
import json
import math
import random
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ortak  # noqa: E402

DERLEME_HATALARI = ("derleme", "yapi", "kod_yok")
ASAMALAR = ["K0", "K1", "K2", "K2y", "K3", "P1", "P3"]
ASAMA_ADI = {
    "K0": "rehbersiz",
    "K1": "rehberli ilk deneme",
    "K2": "rejim: + derleyici geri bildirimi",
    "K2y": "rejim: + derleyici, öneri/düzeltme yok",
    "K3": "rejim: K2 + örnek vaka geri bildirimi",
    "P1": "Python ilk deneme",
    "P3": "Python + geri bildirim",
}
ONYUKLEME = 4000
TOHUM = 20261101


def kayitlari_oku(yollar: list[Path]) -> list[dict]:
    kayitlar = []
    for y in yollar:
        for satir in kayit_satirlari(y):
            if satir.strip():
                kayitlar.append(json.loads(satir))
    return kayitlar


def kayit_satirlari(y: Path) -> list[str]:
    """Klasördeki kayitlar.jsonl ya da (depoya konan) kayitlar.jsonl.gz."""
    if y.is_dir():
        y = y / "kayitlar.jsonl" if (y / "kayitlar.jsonl").exists() else y / "kayitlar.jsonl.gz"
    if y.suffix == ".gz":
        return gzip.decompress(y.read_bytes()).decode("utf-8").splitlines()
    return y.read_text(encoding="utf-8").splitlines()


# ---------------------------------------------------------------- istatistik


def gorev_ortalamasi(degerler: dict[str, list[float]]) -> float:
    gecerli = [sum(v) / len(v) for v in degerler.values() if v]
    return sum(gecerli) / len(gecerli) if gecerli else float("nan")


def onyukleme_araligi(degerler: dict[str, list[float]], b: int = ONYUKLEME) -> tuple[float, float]:
    """Görevleri yerine koyarak yeniden örnekler (kümeli önyükleme); %95 yüzdelik aralığı."""
    gorevler = [v for v in degerler.values() if v]
    if len(gorevler) < 2:
        return (float("nan"), float("nan"))
    r = random.Random(TOHUM)
    ort = []
    for _ in range(b):
        secim = [gorevler[r.randrange(len(gorevler))] for _ in gorevler]
        ort.append(sum(sum(v) / len(v) for v in secim) / len(secim))
    ort.sort()
    return (ort[int(0.025 * b)], ort[int(0.975 * b) - 1])


def isaret_cevirme_p(farklar: list[float], b: int = 20000) -> float:
    """Görev düzeyinde eşleştirilmiş farklar için işaret çevirme (permütasyon) testi, iki yönlü."""
    farklar = [f for f in farklar if f != 0]
    n = len(farklar)
    if n == 0:
        return 1.0
    gozlenen = abs(sum(farklar))
    if n <= 16:
        say = 0
        for maske in range(2**n):
            t = sum(f if (maske >> i) & 1 else -f for i, f in enumerate(farklar))
            say += abs(t) >= gozlenen - 1e-12
        return say / 2**n
    r = random.Random(TOHUM)
    say = sum(abs(sum(f if r.random() < 0.5 else -f for f in farklar)) >= gozlenen - 1e-12 for _ in range(b))
    return (say + 1) / (b + 1)


def pass_at_k(n: int, c: int, k: int) -> float:
    if n - c < k:
        return 1.0
    return 1.0 - math.comb(n - c, k) / math.comb(n, k)


def yuzde(x: float) -> str:
    return "—" if x != x else f"%{100 * x:.0f}"


def oran_metni(degerler: dict[str, list[float]]) -> str:
    n_gorev = sum(1 for v in degerler.values() if v)
    n_yor = sum(len(v) for v in degerler.values())
    if not n_gorev:
        return "—"
    a, u = onyukleme_araligi(degerler)
    return f"{yuzde(gorev_ortalamasi(degerler))} ({yuzde(a)}–{yuzde(u)}; {n_gorev} görev, {n_yor} yörünge)"


# ---------------------------------------------------------------- kayıt yardımcıları


def turlar(asama: dict | None) -> list[dict]:
    return asama.get("turlar", []) if asama else []


def ana_dal(k: dict) -> list[dict]:
    """K3 rejiminin (ya da P3'ün) çağrı dizisi: her öğe bir model çağrısı."""
    a = k.get("asamalar", {})
    if "K1" in a:
        return turlar(a.get("K1")) + turlar(a.get("K2")) + turlar(a.get("K3"))
    if "P1" in a:
        return turlar(a.get("P1")) + turlar(a.get("P3"))
    return turlar(a.get("K0"))


def dal_turlari(k: dict, dal: str) -> list[dict]:
    a = k.get("asamalar", {})
    t = turlar(a.get("K1"))
    if dal == "K2y":
        return t + turlar(a.get("K2y"))
    if dal == "K2":
        return t + turlar(a.get("K2"))
    return t + turlar(a.get("K2")) + turlar(a.get("K3"))


def ilk_basarisizlik(d: dict) -> str:
    """İlk gözlenen başarısızlık aşaması: derleme > çalışma anı durması > sessiz yanlış > sözleşme."""
    durum = d["durum"]
    if durum in DERLEME_HATALARI:
        return "derleme"
    if durum == "dogru":
        return "dogru"
    sonuclar = {v["sonuc"] for v in d.get("vakalar", [])}
    if sonuclar & {"panik", "hata", "istisna", "zaman_asimi", "ic_hata", "cokme"}:
        return "calisma"
    if "yanlis" in sonuclar:
        return "sessiz_yanlis"
    return "sozlesme" if durum == "sozlesme" else durum


# ---------------------------------------------------------------- rapor


def model_raporu(model: str, kayitlar: list[dict], gorevler: dict) -> list[str]:
    s: list[str] = [f"## {model}", ""]
    gecerli = [k for k in kayitlar if "asamalar" in k]
    eksik = Counter(next((x for x in ("model_hatasi", "yalitim_ihlali") if x in k), "duzenek_hatasi") for k in kayitlar if "asamalar" not in k)
    if eksik:
        s.append("Oranlara katılmayan iş: " + ", ".join(f"{a} {n}" for a, n in eksik.items()) + ".")
    if not gecerli:
        return s + [""]
    deneyler = Counter(k.get("deney") for k in gecerli)
    if len(deneyler) > 1:
        s.append(f"**Uyarı:** bu modelin kayıtları {len(deneyler)} farklı deney ayarından geliyor ({dict(deneyler)}); "
                 "rehber, derleyici ya da düzenek değişmiş olabilir. Karşılaştırmadan önce ayırın.")
    ilk = gecerli[0]
    git = ilk.get("git", {})
    s.append(f"Entobi `{ilk.get('entobi_surumu')}` (`{ilk.get('entobi_sha')}`), commit `{git.get('commit')}`"
             f"{' (kirli)' if git.get('kirli') else ''}, rehber {ilk.get('rehber_harf')} harf (`{ilk.get('rehber_sha')}`), "
             f"düzenek `{ilk.get('duzenek_sha')}`, yalıtım `{ilk.get('yalitim')}`, efor `{ilk.get('efor')}`, tur sınırı "
             f"derleme {ilk.get('tur_derleme')} / sınama {ilk.get('tur_sinama')}.")
    kimlikler = Counter(n for k in gecerli for t in ana_dal(k) for n in t.get("model_notlari", []) if str(n).startswith("claude-"))
    if kimlikler:
        s.append("Yanıtlayan model kimlikleri: " + ", ".join(f"`{m}` ×{n}" for m, n in kimlikler.most_common()) + ".")
    s.append("")

    # 1. aşama başına doğru oranı (görev düzeyinde)
    basari: dict[str, dict[str, list[float]]] = {a: defaultdict(list) for a in ASAMALAR}
    for k in gecerli:
        for a, v in k["asamalar"].items():
            if a in basari:
                basari[a][k["gorev"]].append(1.0 if v["sonuc"] == "dogru" else 0.0)
    s += ["### Doğru program oranı", "",
          "Görev başına ortalama, sonra görevler üzerinden ortalama; parantezde görevleri yeniden örnekleyen %95 aralığı.", "",
          "| Aşama | Koşul | Oran |", "|---|---|---|"]
    for a in ASAMALAR:
        if basari[a]:
            s.append(f"| {a} | {ASAMA_ADI[a]} | {oran_metni(basari[a])} |")
    s.append("")

    # 2. eşit bütçe: bağımsız örnekleme ↔ onarım
    k1 = {g: v for g, v in basari["K1"].items() if v}
    if k1:
        nmin = min(len(v) for v in k1.values())
        onarim: dict[str, list[list[float]]] = defaultdict(list)
        enuzun = 1
        for k in gecerli:
            if "K1" not in k["asamalar"]:
                continue
            dizi = ana_dal(k)
            enuzun = max(enuzun, len(dizi))
            onarim[k["gorev"]].append([1.0 if t["degerlendirme"]["durum"] == "dogru" else 0.0 for t in dizi])
        s += ["### Eşit çağrı bütçesi: bağımsız yeniden örnekleme ↔ onarım (K3 rejimi)", "",
              f"c çağrıda doğru programa ulaşma oranı. Yeniden örnekleme: K1 örneklerinden tarafsız pass@c (yalnız c ≤ {nmin}). "
              "Onarım: c. çağrıya kadar doğru programa ulaşan yörüngeler. Onarım istemleri daha uzundur (jeton bütçesi eşit değil).", "",
              "| c | yeniden örnekleme | onarım |", "|---|---|---|"]
        for c in range(1, min(enuzun, 8) + 1):
            orn = {g: [pass_at_k(len(v), int(sum(v)), c)] for g, v in k1.items()} if c <= nmin else {}
            onr = {g: [1.0 if any(x[:c]) else 0.0 for x in diziler] for g, diziler in onarim.items()}
            s.append(f"| {c} | {yuzde(gorev_ortalamasi(orn)) if orn else '—'} | {yuzde(gorev_ortalamasi(onr))} |")
        s += ["", "(pass@c keşif amaçlıdır: örnekleme sıcaklığı denetlenemiyor, görev başına az örnek var.)", ""]

    # 3. ilk gözlenen başarısızlık aşaması; Python ile ortak görev × örnek kesitinde
    kesit: dict[tuple, dict] = defaultdict(dict)
    for k in gecerli:
        for a in ("K1", "P1"):
            if a in k["asamalar"]:
                kesit[(k["gorev"], k["ornek"])][a] = k["asamalar"][a]["turlar"][0]["degerlendirme"]
    ciftler = [v for v in kesit.values() if "K1" in v and "P1" in v]
    tum_k1 = [v["K1"] for v in kesit.values() if "K1" in v]
    s += ["### İlk denemede ilk gözlenen başarısızlık aşaması", "",
          "`derleme`: derleyici yakaladı (Python'da yalnız sözdizimi); `calisma`: en az bir vakada program durdu (panik, hata, "
          "istisna, zaman aşımı); `sessiz_yanlis`: bütün vakalar bitti ama çıktı yanlış; `sozlesme`: kütüphane sözleşmesi tutmadı. "
          "Python karşılaştırması yalnız iki dilde de koşulan görev × örnek kesitindedir.", "",
          "| Aşama | Entobi K1, bütün görevler | Entobi K1, ortak kesit | Python P1, ortak kesit |", "|---|---|---|---|"]
    t_hepsi = Counter(ilk_basarisizlik(d) for d in tum_k1)
    t_ent = Counter(ilk_basarisizlik(v["K1"]) for v in ciftler)
    t_py = Counter(ilk_basarisizlik(v["P1"]) for v in ciftler)
    for d in ["dogru", "derleme", "calisma", "sozlesme", "sessiz_yanlis"]:
        if t_hepsi[d] or t_py[d]:
            s.append(f"| {d} | {t_hepsi[d]} | {t_ent[d]} | {t_py[d]} |")
    s.append(f"| toplam | {len(tum_k1)} | {len(ciftler)} | {len(ciftler)} |")
    vaka = {"Entobi": Counter(), "Python": Counter()}
    for v in ciftler:
        for dil, a in (("Entobi", "K1"), ("Python", "P1")):
            for r in v[a].get("vakalar", []):
                vaka[dil][r["sonuc"]] += 1
    if any(vaka.values()):
        s += ["", "Ortak kesitte çalışan ilk denemelerin vaka sonuçları: "
              + "; ".join(f"{dil}: " + ", ".join(f"{d} {n}" for d, n in c.most_common()) for dil, c in vaka.items() if c) + "."]
    s.append("")

    # 4. öneri/düzeltme alanlarının etkisi
    bolumler = [k for k in gecerli if "K2y" in k["asamalar"] and k["asamalar"]["K1"]["sonuc"] in DERLEME_HATALARI]
    if bolumler:
        sinir = ilk.get("tur_derleme", 4)
        s += ["### Tanıdaki `oneri`/`duzeltmeler` alanlarının etkisi (K2 tam ↔ K2y yalın, aynı ilk denemeden)", ""]

        def derlendi(a):
            return 1.0 if a["sonuc"] not in DERLEME_HATALARI else 0.0

        def dogru(a):
            return 1.0 if a["sonuc"] == "dogru" else 0.0

        def tur_sayisi(a):
            return float(a["derlendigi_tur"] if a.get("derlendigi_tur") is not None else sinir + 1)

        for ad, olcut, birim in (("derlendi (birincil ölçüt)", derlendi, "yüzde puan"), ("doğru program", dogru, "yüzde puan"),
                                 (f"derlenene kadar tur (derlenmeyen = {sinir + 1})", tur_sayisi, "tur")):
            fark: dict[str, list[float]] = defaultdict(list)
            for k in bolumler:
                fark[k["gorev"]].append(olcut(k["asamalar"]["K2"]) - olcut(k["asamalar"]["K2y"]))
            gorev_fark = [sum(v) / len(v) for v in fark.values()]
            ort = sum(gorev_fark) / len(gorev_fark)
            a_, u_ = onyukleme_araligi(fark)
            carpan = 100 if birim == "yüzde puan" else 1
            s.append(f"- {ad}: tam − yalın = {carpan * ort:+.1f} {birim} (%95 {carpan * a_:+.1f} … {carpan * u_:+.1f}); "
                     f"{len(fark)} görev, {len(bolumler)} bölüm; işaret çevirme p={isaret_cevirme_p(gorev_fark):.3f}")
        for sira_adi, once in (("önce tam koşulan", 1), ("önce yalın koşulan", 2)):
            alt = [k for k in bolumler if k["asamalar"]["K2"].get("sira") == once]
            if alt:
                f = sum(derlendi(k["asamalar"]["K2"]) - derlendi(k["asamalar"]["K2y"]) for k in alt) / len(alt)
                s.append(f"- sıra etkisi denetimi, {sira_adi} {len(alt)} bölüm: derlendi farkı {100 * f:+.1f} yüzde puan")
        b = sum(1 for k in bolumler if derlendi(k["asamalar"]["K2"]) > derlendi(k["asamalar"]["K2y"]))
        c = sum(1 for k in bolumler if derlendi(k["asamalar"]["K2"]) < derlendi(k["asamalar"]["K2y"]))
        s.append(f"- uyuşmayan bölüm (derlendi): yalnız tam {b}, yalnız yalın {c}.")
        tanilar = [t for k in bolumler for t in k["asamalar"]["K1"]["turlar"][0]["degerlendirme"]["tanilar"] if t.get("duzey") == "hata"]
        oneri = sum(1 for t in tanilar if t.get("oneri"))
        duz = sum(1 for t in tanilar if t.get("duzeltmeler"))
        s.append(f"- ilk denemelerdeki {len(tanilar)} hata tanısının {oneri} tanesi `oneri`, {duz} tanesi `duzeltmeler` taşıyordu "
                 "(yalın kipte silinen yalnız bunlar; `mesaj` ve `notlar` iki kipte de aynı).")
        s.append("")

    # 5. tanı kodları ve takılma
    gorulen = Counter()
    takilma = Counter()
    ornek_mesaj: dict[str, dict] = {}
    for k in gecerli:
        if "K1" not in k["asamalar"]:
            continue
        kodlar_yorunge = set()
        for dal in ("K2", "K2y", "K3"):
            onceki: set[str] = set()
            for t in dal_turlari(k, dal):
                kodlar = set(t["degerlendirme"]["hata_kodlari"])
                for tani in t["degerlendirme"]["tanilar"]:
                    if tani.get("duzey") == "hata":
                        ornek_mesaj.setdefault(tani.get("kod"), tani)
                for kod in kodlar & onceki:
                    takilma[(kod, k["gorev"], k["ornek"])] += 1
                kodlar_yorunge |= kodlar
                onceki = kodlar
        for kod in kodlar_yorunge:
            gorulen[kod] += 1
    if gorulen:
        takilan = Counter(anahtar[0] for anahtar in takilma)
        s += ["### Tanı kodları", "", "Yörünge: kodun görüldüğü yörünge sayısı. Takılma: aynı kodun aynı yörüngede art arda iki turda "
              "kalması (model düzeltemedi; yörünge başına bir kez sayılır).", "",
              "| Kod | Yörünge | Takılma | Öneri/düzeltme | Örnek mesaj |", "|---|---|---|---|---|"]
        for kod, n in gorulen.most_common(30):
            t = ornek_mesaj.get(kod, {})
            var = "+".join(x for x, y in (("öneri", t.get("oneri")), ("düzeltme", t.get("duzeltmeler"))) if y) or "yok"
            mesaj = str(t.get("mesaj", "")).replace("|", "\\|").replace("\n", " ")[:110]
            s.append(f"| {kod} | {n} | {takilan[kod]} | {var} | {mesaj} |")
        iki_kez = sorted(kod for kod, n in takilan.items() if n >= 2)
        s += ["", f"En az iki yörüngede takılınan kodlar (K10 iş listesine aday, §7): {', '.join(iki_kez) or 'yok'}.", ""]

    # 6. modelin denediği ama olmayan adlar (rehberli koşullar)
    adlar = Counter()
    for k in gecerli:
        for a in ("K1", "K2", "K2y", "K3"):
            for t in turlar(k["asamalar"].get(a)):
                for tani in t["degerlendirme"]["tanilar"]:
                    mesaj = str(tani.get("mesaj", ""))
                    m = re.search(r"'([^']+)' tipinin '([^']+)' (?:yöntemi|alanı) yok", mesaj)
                    if m:
                        adlar[f"{m.group(1)}.{m.group(2)}"] += 1
                        continue
                    m = re.search(r"'([^']+)' tanımlı değil", mesaj)
                    if m:
                        adlar[m.group(1)] += 1
    if adlar:
        s += ["### Rehberli koşullarda denenen ama olmayan adlar (en sık 30)", "",
              ", ".join(f"`{ad}` ({n})" for ad, n in adlar.most_common(30)), ""]

    # 7. modül ve S-1
    modul = [k for k in gecerli if "K1" in k["asamalar"]
             and (gorevler.get(k["gorev"], {}).get("kategori") == "modul" or gorevler.get(k["gorev"], {}).get("s1"))]
    if modul:
        kodlar = Counter()
        a008 = set()
        for k in modul:
            for t in dal_turlari(k, "K3"):
                for kod in t["degerlendirme"]["hata_kodlari"]:
                    if kod[:1] in ("A", "D") or kod in ("T091", "T095", "T078"):
                        kodlar[kod] += 1
                    if kod == "A008":
                        a008.add((k["gorev"], k["ornek"]))
        b1: dict[str, list[float]] = defaultdict(list)
        b3: dict[str, list[float]] = defaultdict(list)
        for k in modul:
            b1[k["gorev"]].append(1.0 if k["asamalar"]["K1"]["sonuc"] == "dogru" else 0.0)
            b3[k["gorev"]].append(1.0 if k["asamalar"]["K3"]["sonuc"] == "dogru" else 0.0)
        s += ["### Modül ve S-1 görevleri", "", f"- K1 {oran_metni(b1)}; K3 {oran_metni(b3)}",
              f"- ad/modül tanıları (tur başına): {', '.join(f'{x} ×{y}' for x, y in kodlar.most_common()) or 'yok'}",
              f"- A008 (modül adını gölgeleyen yerel ad) görülen yörünge: {len(a008)}", ""]

    # 8. kategori ve görev tabloları
    gtab = defaultdict(lambda: defaultdict(lambda: [0, 0]))
    ilk_hata = defaultdict(Counter)
    for k in gecerli:
        for a, v in k["asamalar"].items():
            gtab[k["gorev"]][a][1] += 1
            gtab[k["gorev"]][a][0] += v["sonuc"] == "dogru"
        if "K1" in k["asamalar"] and k["asamalar"]["K1"]["sonuc"] != "dogru":
            d = k["asamalar"]["K1"]["turlar"][0]["degerlendirme"]
            ilk_hata[k["gorev"]][(d["hata_kodlari"] or [d["durum"]])[0]] += 1

    def h(x):
        return f"{x[0]}/{x[1]}" if x[1] else "—"

    kat = defaultdict(lambda: defaultdict(lambda: [0, 0]))
    for g, aa in gtab.items():
        for a, x in aa.items():
            kk = gorevler.get(g, {}).get("kategori", "?")
            kat[kk][a][0] += x[0]
            kat[kk][a][1] += x[1]
    s += ["### Kategoriler (doğru / yörünge)", "", "| Kategori | " + " | ".join(ASAMALAR) + " |", "|---" * (len(ASAMALAR) + 1) + "|"]
    for kk in ortak.KATEGORILER:
        if kk in kat:
            s.append(f"| {kk} | " + " | ".join(h(kat[kk][a]) for a in ASAMALAR) + " |")
    s += ["", "### Görevler (K3'e göre zordan kolaya)", "",
          "| Görev | " + " | ".join(ASAMALAR) + " | K1'de ilk sorun |", "|---" * (len(ASAMALAR) + 2) + "|"]

    def zorluk(g):
        x = gtab[g]["K3"]
        return (x[0] / x[1] if x[1] else 1.0, g)

    for g in sorted(gtab, key=zorluk):
        sorun = ", ".join(f"{kod}×{n}" for kod, n in ilk_hata[g].most_common(3))
        s.append(f"| {g} | " + " | ".join(h(gtab[g][a]) for a in ASAMALAR) + f" | {sorun} |")
    s.append("")

    # 9. çağrı ve jeton
    cagri = 0
    sure = 0.0
    jeton: dict[str, float] = {}
    maliyet = 0.0
    for k in gecerli:
        for v in k["asamalar"].values():
            for t in v["turlar"]:
                cagri += 1
                sure += t.get("model_suresi", 0)
                for a, b in (t.get("jeton") or {}).items():
                    if isinstance(b, (int, float)):
                        jeton[a] = jeton.get(a, 0) + b
                maliyet += t.get("maliyet") or 0
    s += ["### Çağrı ve jeton", "", f"{cagri} model çağrısı, ortalama {sure / max(cagri, 1):.1f} sn; jeton: "
          + ", ".join(f"{a} {int(b):,}" for a, b in jeton.items()) + (f"; liste fiyatıyla ≈ {maliyet:.2f} $" if maliyet else "") + ".", ""]
    return s


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("yollar", nargs="+", type=Path)
    ap.add_argument("--yaz", type=Path)
    a = ap.parse_args()
    kayitlar = kayitlari_oku(a.yollar)
    tum = ortak.gorevleri_oku()
    gorevler = {g.kimlik: g.bilgi for g in tum}
    # Görev sonradan değiştiyse eski sürümle alınmış kayıt sayılmaz (koşucu yeni sürümü yeniden koşar).
    import kosucu  # noqa: E402 - görev özeti koşucudakiyle aynı hesaplanmalı

    guncel = {g.kimlik: kosucu.gorev_ozeti(g) for g in tum}
    bayat = [k for k in kayitlar if k.get("gorev_sha") and guncel.get(k["gorev"]) not in (None, k["gorev_sha"])]
    yok = [k for k in kayitlar if k.get("gorev") not in guncel]
    kayitlar = [k for k in kayitlar if k not in bayat and k not in yok]
    modeller = defaultdict(list)
    for k in kayitlar:
        # Farklı deney ayarları (rehber, derleyici, düzenek, efor, tur sınırı) birlikte hesaplanmaz.
        modeller[(k["model"], k.get("deney"))].append(k)
    adlar = Counter(m for m, _ in modeller)
    s = ["# Entobi-LLM sınavı — sonuç özeti", "", f"Kayıt: {', '.join(str(y) for y in a.yollar)}; {len(kayitlar)} iş.", ""]
    if bayat or yok:
        s += [f"Sayılmayan kayıt: görevi sonradan değişmiş {len(bayat)}, görevi artık olmayan {len(yok)}.", ""]
    for (m, deney), kk in modeller.items():
        s += model_raporu(m if adlar[m] == 1 else f"{m} — deney {deney}", kk, gorevler)
    metin = "\n".join(s) + "\n"
    if a.yaz:
        a.yaz.write_text(metin, encoding="utf-8")
    else:
        print(metin)
    return 0


if __name__ == "__main__":
    sys.exit(main())
