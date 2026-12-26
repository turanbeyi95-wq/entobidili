#!/usr/bin/env python3
"""Sınav kayıtlarındaki yörüngeleri okunur biçimde gösterir (her turda kod, tanılar, vaka sonuçları).

    python3 sinav/goster.py sinav/sonuclar/2026-11-01-haiku --gorev metin_03 [--aile K] [--basarisiz] [--ornek 0]
    python3 sinav/goster.py sinav/sonuclar/* --basarisiz --ozet        # yalnız başarısız yörüngelerin tek satırlık listesi

Yalnız Python standart kütüphanesi kullanılır.
"""

from __future__ import annotations

import argparse
import gzip
import fnmatch
import json
import sys
from pathlib import Path

SIRA = ["K0", "K1", "K2y", "K2", "K3", "P1", "P3"]


def kayitlar(yollar: list[Path]):
    for y in yollar:
        if y.is_dir():
            y = y / "kayitlar.jsonl" if (y / "kayitlar.jsonl").exists() else y / "kayitlar.jsonl.gz"
        if not y.exists():
            continue
        metin = gzip.decompress(y.read_bytes()).decode("utf-8") if y.suffix == ".gz" else y.read_text(encoding="utf-8")
        for satir in metin.splitlines():
            if satir.strip():
                yield json.loads(satir)


def kisa(m: str, n: int) -> str:
    m = m.rstrip("\n")
    satirlar = m.split("\n")
    if len(satirlar) > n:
        return "\n".join(satirlar[:n]) + f"\n… ({len(satirlar) - n} satır daha)"
    return m


def tur_yaz(t: dict, kod_satiri: int) -> list[str]:
    d = t["degerlendirme"]
    s = [f"  [{t['istem']}] durum={d['durum']} hata={d['hata_kodlari']} uyarı={d['uyari_kodlari']} süre={t.get('model_suresi')}sn"]
    for ad, icerik in (t.get("dosyalar") or {}).items():
        s.append(f"  --- {ad}")
        s += ["    " + x for x in kisa(icerik, kod_satiri).split("\n")]
    for tani in d.get("tanilar", []):
        if tani.get("duzey") == "hata":
            s.append(f"  ! {tani.get('kod')} {tani.get('dosya', '')}:{tani.get('satir', '')}:{tani.get('sutun', '')} {tani.get('mesaj')}"
                     + (f" | etiket: {tani['etiket']}" if tani.get("etiket") else "")
                     + (f" | öneri: {tani['oneri']}" if tani.get("oneri") else "")
                     + (f" | not: {'; '.join(tani['notlar'])}" if tani.get("notlar") else ""))
    if d.get("yapi_sorunu"):
        s.append(f"  ! yapı: {d['yapi_sorunu']}")
    for x in d.get("sozlesme", []):
        s.append(f"  ! sözleşme: {x}")
    for v in d.get("vakalar", []):
        if v["sonuc"] != "dogru":
            s.append(f"  vaka {v['ad']}{' (görünür)' if v['gorunur'] else ''}: {v['sonuc']} çıkış={v['cikis']}")
            if v.get("stderr"):
                s += ["    stderr: " + x for x in kisa(v["stderr"], 6).split("\n")]
            if v["sonuc"] == "yanlis":
                s += ["    çıktı: " + x for x in kisa(v.get("stdout", ""), 6).split("\n")]
    return s


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("yollar", nargs="+", type=Path)
    ap.add_argument("--gorev", default="*", help="görev adı ya da deseni")
    ap.add_argument("--aile", help="K0, K ya da P")
    ap.add_argument("--ornek", type=int)
    ap.add_argument("--basarisiz", action="store_true", help="yalnız son aşaması doğru olmayan yörüngeler")
    ap.add_argument("--ozet", action="store_true", help="yörünge başına tek satır")
    ap.add_argument("--kod-satiri", type=int, default=80)
    a = ap.parse_args()
    for k in kayitlar(a.yollar):
        if not fnmatch.fnmatch(k.get("gorev", ""), a.gorev) and k.get("gorev") != a.gorev:
            continue
        if a.aile and k.get("aile") != a.aile:
            continue
        if a.ornek is not None and k.get("ornek") != a.ornek:
            continue
        asamalar = k.get("asamalar")
        if not asamalar:
            print(f"# {k.get('model')} {k.get('aile')} {k.get('gorev')} #{k.get('ornek')}: "
                  f"{k.get('model_hatasi') or k.get('yalitim_ihlali') or 'düzenek hatası'}")
            continue
        son = asamalar.get("K3") or asamalar.get("P3") or asamalar.get("K0")
        if a.basarisiz and son and son["sonuc"] == "dogru":
            continue
        durumlar = " ".join(f"{ad}={asamalar[ad]['sonuc']}" for ad in SIRA if ad in asamalar)
        print(f"# {k['model']} {k['aile']} {k['gorev']} #{k['ornek']}: {durumlar}")
        if a.ozet:
            continue
        for ad in SIRA:
            if ad in asamalar and asamalar[ad]["turlar"]:
                print(f"## {ad} ({asamalar[ad]['tur']} tur)")
                for t in asamalar[ad]["turlar"]:
                    print("\n".join(tur_yaz(t, a.kod_satiri)))
        print()
    return 0


if __name__ == "__main__":
    sys.exit(main())
