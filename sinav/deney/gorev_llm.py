#!/usr/bin/env python3
"""Öneri 007 LLM deneyi: model, rehbere eklenen kısa bölümden görev yazmayı öğrenip doğru kullanıyor mu?

  python3 sinav/deney/gorev_llm.py --model sonnet --ornek 3 --cikti <klasör>

Her yörünge: ilk deneme + en çok 3 onarım (derleyici tanısı ya da yalnız görünür vakanın farkı). Gizli vakalar yalnız ölçülür.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import kosucu  # noqa: E402
import ortak  # noqa: E402

IKILI = ortak.KOK / "target/release/entobi"

BOLUM = '''

## Görevler (aynı anda çalışma)

```entobi
fonksiyon topla(d: dizi<tam>) -> tam
    döndür d.toplam()
son

fonksiyon ikiyeBöl(d: dizi<tam>) -> tam
    değişken orta = d.uzunluk() / 2
    değişken a = başlat topla(d.dilim(0, orta))
    değişken b = başlat topla(d.dilim(orta, d.uzunluk()))
    döndür a.sonuç() + b.sonuç()
son
```

- `değişken g = başlat f(x)`: adlandırılmış bir fonksiyonun çağrısını ayrı görevde başlatır; program beklemeden sürer.
  `başlat` yalnız bu biçimde, bir değişken tanımında yazılır.
- `g.sonuç()`: görevi bekler, değerini verir; yinelenebilir. `g` başka hiçbir yerde kullanılamaz: diziye konamaz, argüman olamaz,
  isimsiz fonksiyonun içinden okunamaz. Gerçekten aynı anda çalışmaları için önce hepsini başlatın, sonra sonuçları alın.
- Görev bulunduğu bloktan uzun yaşamaz: bloğun sonunda beklenir.
- Her görevin kendi belleği vardır: argümanlar başlatma anındaki değerleriyle kopyalanır, sonradan yapılan değişiklik göreve ulaşmaz.
  Görevde çalışan kod (çağırdığı fonksiyonlar dahil) değişebilen küresel değişkeni okuyamaz ve değiştiremez; `sabit` okuyabilir.
  Değer argümanla girer, `döndür` ile çıkar. `değiştir` parametresi, fonksiyon ve arayüz değeri göreve verilemez.
- Hata verebilen (`fırlatır H`) fonksiyonun görevinde hata `g.sonuç()`ta çıkar: `dene g.sonuç()`, `g.sonuç() yakala h => …` ya da
  `eşle g.sonuç()`. Böyle bir görevin sonucu okunmalıdır. `H` tipli bir hata olmalıdır (genel `Hata` göreve verilemez).
'''


def c_parca(s):
    d = [int(x) for x in s.split()]
    return f"{sum(x * x % 1000003 for x in d)}\n"


def c_analiz(s):
    ls = s.splitlines()
    return f"kelime: {sum(len(x.split()) for x in ls)}\nen uzun: {max(len(x) for x in ls)}\nboş: {sum(x == '' for x in ls)}\n"


def c_hata(s):
    out = []
    for x in s.splitlines():
        ad, _, y = x.partition("=")
        if not re.fullmatch(r"-?\d+", y):
            out.append(f"{ad}: sayı değil ({y})")
        elif int(y) < 0:
            out.append(f"{ad}: negatif ({y})")
        else:
            out.append(f"{ad}: {int(y) * 2}")
    return "\n".join(out) + "\n"


def c_ilet(s):
    a, b = (int(x) for x in s.splitlines())
    for x in (a, b):
        if x == 0:
            return "başarısız: sıfırın tersi yok\n"
        if x > 1000:
            return f"başarısız: {x} çok büyük\n"
    return f"toplam: {1000 // a + 1000 // b}\n"


def c_sayac(s):
    ls = s.splitlines()
    o = len(ls) // 2
    t = [sum(int(x.split()[1]) for x in p if int(x.split()[1]) > 0) for p in (ls[:o], ls[o:])]
    return f"birinci: {t[0]}\nikinci: {t[1]}\ngeçersiz: {sum(int(x.split()[1]) <= 0 for x in ls)}\n"


def c_anlik(s):
    d = [int(x) for x in s.split()]
    return f"eski: {sum(d)} ({len(d)} öğe)\nyeni: {sum(d) + 100} ({len(d) + 1} öğe)\n"


def c_sirala(s):
    d = sorted(int(x) for x in s.split())
    return " ".join(map(str, d)) + "\n"


def c_kelime(s):
    c = Counter(s.split())
    return "".join(f"{k} {v}\n" for k, v in sorted(c.items(), key=lambda t: (-t[1], t[0])))


GOREVLER = {
    "parca_toplam": ("Standart girdide tek satırda boşlukla ayrılmış en az 4 tam sayı var. Diziyi 4 parçaya bölün (uzunluk 4'e bölünmeyebilir); her parçanın "
                     "`x * x % 1000003` toplamını **ayrı bir görevde, dördü aynı anda** hesaplayın. Dört sonucun toplamını yazın.", c_parca,
                     ["1 2 3 4 5 6 7 8 9", "5 5 5 5", " ".join(str(i * 7919) for i in range(1, 203))]),
    "analiz": ("Standart girdideki satırları girdi bitene dek okuyun (en az bir satır; satırlar boş olabilir). Aynı satırlar üzerinde **üç görevi aynı anda** çalıştırın: "
               "boşlukla ayrılmış kelime sayısı, en uzun satırın harf sayısı, boş satır sayısı. Çıktı üç satır: `kelime: K`, `en uzun: U`, `boş: B`.", c_analiz,
               ["ali veli\n\nküçük bir satır", "tek", "\n\n  iki  boşluk \nşğüıöç ab"]),
    "hatali_satirlar": ("Standart girdide tam 3 satır var, her biri `ad=değer`. Her satırı **ayrı bir görevde, üçü aynı anda** işleyin: değer `-?[0-9]+` biçiminde bir tam sayı "
                        "değilse ya da negatifse görevin fonksiyonu tipli bir hata fırlatsın, yoksa değerin 2 katını döndürsün. Girdi sırasıyla her satır için `ad: iki katı`, "
                        "`ad: sayı değil (değer)` ya da `ad: negatif (değer)` yazın.", c_hata, ["a=5\nb=x1\nc=-3", "ş=0\nu=12\nv=7", "p=\nq=-1\nr=4.5"]),
    "hata_iletimi": ("Standart girdide iki satırda birer tam sayı a ve b var (0 ya da daha büyük). `ters(x)`: x 0 ise 'sıfırın tersi yok', x > 1000 ise '<x> çok büyük' mesajlı tipli hata "
                     "fırlatır, yoksa 1000 / x (tam bölme) döndürür. `ikiTers(a, b)` iki tersi **iki görevde aynı anda** hesaplayıp toplamını döndürür; görevlerden birinin hatasını kendisi ele "
                     "almaz, çağırana iletir (ikisi de hatalıysa a'nınkini). Ana program `toplam: T` ya da `başarısız: <mesaj>` yazar.", c_ilet, ["10\n4", "0\n5000", "8\n2000"]),
    "sayac": ("Standart girdide girdi bitene dek `ad miktar` satırları var (en az 2; miktar tam sayı). Satırları ilk yarı (n / 2, tam bölme) ve kalan olarak ikiye bölün; her yarıyı **ayrı bir görevde, "
              "ikisi aynı anda** işleyin: 0'dan büyük miktarları toplayın. Bütün programda karşılaşılan geçersiz (0 ya da negatif) satırların sayısını da tutun. Çıktı: `birinci: T1`, `ikinci: T2`, "
              "`geçersiz: G`.", c_sayac, ["a 5\nb 0\nc 7\nd -2\ne 1", "x 1\ny 2", "k -1\nl -1\nm -1"]),
    "anlik": ("Standart girdide tek satırda boşlukla ayrılmış tam sayılar var. Diziyi okuyun, toplamını ve uzunluğunu hesaplayan bir görev başlatın; görev sürerken (sonucunu almadan önce) aynı diziye 100 "
              "ekleyin ve yeni hâli için ikinci bir görev başlatın. Çıktı: `eski: T (N öğe)` (100 eklenmeden önceki dizi), `yeni: T (N öğe)`.", c_anlik, ["1 2 3", "42", "-5 5 10 0"]),
    "sirala": ("Standart girdide tek satırda boşlukla ayrılmış en az 1 tam sayı var. Birleştirmeli sıralamayı (merge sort) kendiniz yazın; hazır sıralama yöntemi kullanmayın. Özyinelemenin **ilk iki "
               "düzeyinde** sol ve sağ yarı ayrı görevlerde aynı anda sıralansın, daha derinde görevsiz sürsün. Sıralı diziyi boşlukla ayrılmış tek satırda yazın.", c_sirala,
               ["5 3 9 1 1 7", "4", " ".join(str(i * 7919 % 1009 - 300) for i in range(150))]),
    "kelime_sayimi": ("Standart girdideki metni girdi bitene dek satır satır okuyun (en az 2 satır). Satırları ikiye bölün (n / 2), her yarının kelime sayımını (boşlukla ayrılmış kelime → adet haritası) "
                      "**ayrı bir görevde, ikisi aynı anda** yapın, iki haritayı birleştirin. Her kelime için `kelime adet` yazın; adede göre büyükten küçüğe, eşitlikte kelimenin alfabetik "
                      "sırasıyla (yalnız a-z harfleri var).", c_kelime, ["el elma el\narmut elma el", "a\nb", "z y x\n\nx y\nx k k"]),
}


def kos(dizin: Path, girdi: str):
    try:
        p = subprocess.run([str(IKILI), str(dizin / "ana.ent")], input=girdi, capture_output=True, text=True, timeout=10)
        return p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired:
        return -1, "", "zaman aşımı"


def yorunge(model, sistem, ad, no):
    metin, cozum, vakalar = GOREVLER[ad]
    istem0 = f"# {ad}\n\n{metin}\n\nÖrnek girdi:\n```\n{vakalar[0]}\n```\nBeklenen çıktı:\n```\n{cozum(vakalar[0])}```\n"
    istem, turlar = istem0, []
    for tur in range(4):
        y = model.tekrarla(sistem, istem, {})
        bloklar = [m.group(2) for m in kosucu.BLOK.finditer(y.metin)]
        kod = bloklar[0] if bloklar else ""
        with tempfile.TemporaryDirectory() as t:
            d = Path(t)
            (d / "ana.ent").write_text(kod, encoding="utf-8")
            r = subprocess.run([str(IKILI), "denetle", str(d / "ana.ent")], capture_output=True, text=True, timeout=20)
            tani = (r.stdout + r.stderr).replace(str(d) + "/", "")
            derlendi = r.returncode == 0 and bool(kod)
            sonuc = [kos(d, v + "\n") for v in vakalar] if derlendi else []
        dogru = [s[0] == 0 and s[1].rstrip("\n") == cozum(v).rstrip("\n") for s, v in zip(sonuc, vakalar)]
        gorevli = "başlat " in kod
        # Sessiz yanlış: program hatasız bitti ama çıktı yanlış.
        sessiz = any(s[0] == 0 and not x for s, x in zip(sonuc, dogru))
        turlar.append(dict(kod=kod, derlendi=derlendi, dogru=dogru, gorevli=gorevli, sessiz=sessiz, tani=tani[:3000], cikti=[list(s) for s in sonuc], jeton=y.jeton))
        if derlendi and dogru[0] and gorevli:
            break
        if not kod:
            geri = "Yanıtta kod bloğu yok."
        elif not derlendi:
            geri = f"Derleyici:\n```\n{kosucu.kes(tani)}\n```"
        elif not gorevli:
            geri = "Program görev kullanmıyor; görev metni işin görevlerle aynı anda yapılmasını istiyor."
        else:
            geri = f"Örnek girdide çıktı yanlış. Programın çıktısı:\n```\n{kosucu.kes(sonuc[0][1] + sonuc[0][2])}\n```"
        istem = f"{istem0}\nSon denemen:\n```entobi\n{kod}\n```\n\n{geri}\n\n{kosucu.ISTEK_ONARIM}"
    son = turlar[-1]
    return dict(gorev=ad, no=no, turlar=turlar, k1=bool(turlar[0]["derlendi"] and all(turlar[0]["dogru"]) and turlar[0]["gorevli"]),
                son=bool(son["derlendi"] and all(son["dogru"]) and son["gorevli"]), sessiz=son["sessiz"])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", default="sonnet")
    ap.add_argument("--ornek", type=int, default=3)
    ap.add_argument("--paralel", type=int, default=6)
    ap.add_argument("--cikti", type=Path, required=True)
    a = ap.parse_args()
    ayar = SimpleNamespace(efor="medium", model_zaman_siniri=600, yeniden_deneme=3, en_uzun_bekleme=600, cikti=a.cikti)
    a.cikti.mkdir(parents=True, exist_ok=True)
    model = kosucu.ClaudeModel(ayar, a.model)
    rehber = kosucu.REHBER.read_text(encoding="utf-8") + BOLUM
    sistem = kosucu.sistem_istemi("entobi", True, rehber)
    isler = [(g, n) for n in range(a.ornek) for g in GOREVLER]
    kayitlar = []
    with ThreadPoolExecutor(a.paralel) as ex, open(a.cikti / "gorev_llm.jsonl", "w", encoding="utf-8") as f:
        for k in ex.map(lambda i: yorunge(model, sistem, *i), isler):
            kayitlar.append(k)
            f.write(json.dumps(k, ensure_ascii=False) + "\n")
            f.flush()
            print(k["gorev"], k["no"], "ilk", k["k1"], "son", k["son"], "tur", len(k["turlar"]), "sessiz" if k["sessiz"] else "", flush=True)
    n = len(kayitlar)
    print(f"{n} yörünge: ilk denemede {sum(k['k1'] for k in kayitlar)}, geri bildirimle {sum(k['son'] for k in kayitlar)}, sessiz yanlış {sum(k['sessiz'] for k in kayitlar)}")


if __name__ == "__main__":
    main()
