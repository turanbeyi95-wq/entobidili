# Sürücü (surucu/ana.ent) + kütüphane davranışının Python karşılığı: beklenen çıktının kaynağı.
import re
import sys

# Cevap: ("oldu", değer) ya da ("olmadı", neden)


def tam_oku(m: str) -> int | None:
    # Entobi metin.tam(): baştaki/sondaki boşluk atılır, '_' yok sayılır, 64 bit işaretli tam sayı.
    g = m.strip().replace("_", "")
    if not re.fullmatch(r"[+-]?[0-9]+", g):
        return None
    n = int(g)
    return n if -(2**63) <= n < 2**63 else None


def metin_al(m):
    if m is None or not m.strip():
        return ("olmadı", "eksik")
    return ("oldu", m.strip())


def tam_al(m, alt, ust):
    if m is None:
        return ("olmadı", "eksik")
    n = tam_oku(m)
    if n is None:
        return ("olmadı", f"sayı değil: '{m}'")
    if n < alt or n > ust:
        return ("olmadı", f"{alt} ile {ust} arasında değil: {n}")
    return ("oldu", n)


def secim_al(m, secenekler):
    if m is None:
        return ("olmadı", "eksik")
    if m not in secenekler:
        return ("olmadı", f"geçersiz seçim: '{m}' ({', '.join(secenekler)})")
    return ("oldu", m)


def hepsi(d):
    degerler = []
    for durum, x in d:
        if durum == "olmadı":
            return ("olmadı", x)
        degerler.append(x)
    return ("oldu", degerler)


def alanlar(satir):
    h = {}
    for parca in satir.split(";"):
        i = parca.find("=")
        if i >= 0:
            h[parca[:i]] = parca[i + 1:]
    return h


def puanlar(m):
    if m is None:
        return ("oldu", [])
    return hepsi([tam_al(p, 1, 5) for p in m.split(",")])


SEHIRLER = ["Ankara", "İstanbul", "İzmir", "Bursa"]
ALAN_ADLARI = ["ad", "yaş", "şehir", "üyelik", "puanlar"]
no = gecerli = 0
for satir in sys.stdin:
    satir = satir.rstrip("\r\n")
    no += 1
    h = alanlar(satir)
    cevaplar = [
        metin_al(h.get("ad")),
        tam_al(h.get("yaş"), 18, 120),
        secim_al(h.get("şehir"), SEHIRLER),
        secim_al(h.get("üyelik", "standart"), ["standart", "altın"]),
        puanlar(h.get("puanlar")),
    ]
    sorunlar = [f"{a}: {c[1]}" for a, c in zip(ALAN_ADLARI, cevaplar) if c[0] == "olmadı"]
    if sorunlar:
        print(f"{no}: hata: {'; '.join(sorunlar)}")
        continue
    gecerli += 1
    ad, yas, sehir, uyelik, puan = (c[1] for c in cevaplar)
    print(f"{no}: {ad}, {yas} yaş, {sehir}, {uyelik}, {len(puan)} puan, toplam {sum(puan)}")
print(f"geçerli: {gecerli}/{no}")
