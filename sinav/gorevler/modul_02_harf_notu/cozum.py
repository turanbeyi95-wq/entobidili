# Harf notu: ana.ent + moduller/harf-notu.ent davranışının Python karşılığı (beklenen çıktının kaynağı).
import re
import sys

GECME_NOTU = 60


def ortalama(vize: int, final: int) -> int:
    # (3v + 7f) / 10, yarım yukarı; değerler eksi olmadığı için tam sayı aritmetiği kesindir.
    return (3 * vize + 7 * final + 5) // 10


def harf_notu(puan: int) -> str:
    for esik, harf in ((90, "AA"), (85, "BA"), (80, "BB"), (75, "CB"), (70, "CC"), (65, "DC"), (60, "DD"), (50, "FD")):
        if puan >= esik:
            return harf
    return "FF"


def entobi_tam(m: str):
    # Entobi metin.tam(): kırpar, '_' atar, [+-]?rakamlar; değilse hata (burada None).
    m = m.strip().replace("_", "")
    if not re.fullmatch(r"[+-]?[0-9]+", m):
        return None
    x = int(m)
    return x if -(2**63) <= x < 2**63 else None


def puan_oku(m: str):
    p = entobi_tam(m)
    if p is None or p < 0 or p > 100:
        return None
    return p


gecerli = gecen = 0
en_iyi, en_yuksek = "", -1
for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    p = s.split(" ")
    if len(p) != 3:
        print(f"geçersiz satır: {s}")
        continue
    vize, final = puan_oku(p[1]), puan_oku(p[2])
    if vize is None or final is None:
        print(f"geçersiz satır: {s}")
        continue
    o = ortalama(vize, final)
    durum = "geçti" if o >= GECME_NOTU else "kaldı"
    gecerli += 1
    if o >= GECME_NOTU:
        gecen += 1
    if o > en_yuksek:
        en_iyi, en_yuksek = p[0], o
    print(f"{p[0]}: {o} {harf_notu(o)} {durum}")

if gecerli == 0:
    print("öğrenci yok")
else:
    print(f"geçen: {gecen} / {gecerli} (geçme notu {GECME_NOTU})")
    print(f"en yüksek: {en_iyi} ({en_yuksek})")
