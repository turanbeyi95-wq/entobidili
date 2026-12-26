# Stok hareketleri: Python başvuru çözümü (beklenen çıktının kaynağı).
# Hareket türü ve ürün kodu Türkçe kurallarla büyük harfe çevrilir (Entobi büyükHarf: i → İ, ı → I).
import sys


def buyuk_harf(m: str) -> str:
    return "".join("İ" if c == "i" else "I" if c == "ı" else c.upper() for c in m)


def tam(m: str):
    """Entobi metin.tam(): kırpılır, '_' atılır, 64 bitlik tam sayı; olmazsa None."""
    s = m.strip().replace("_", "")
    try:
        n = int(s)
    except ValueError:
        return None
    if s[:1] not in "+-0123456789" or not s.lstrip("+-").isascii():
        return None
    if not -(2**63) <= n < 2**63:
        return None
    return n


def sayi(m: str, en_az: int):
    n = tam(m)
    if n is None or n < en_az or n > 1_000_000:
        return None
    return n


urunler: dict[str, dict] = {}
hatali = 0


def isle(p: list[str]):
    tur = buyuk_harf(p[0])
    if tur not in ("ÜRÜN", "GİRİŞ", "ÇIKIŞ"):
        return f"bilinmeyen hareket '{p[0]}'"
    if tur == "ÜRÜN":
        if len(p) != 4:
            return "alan sayısı yanlış"
        kritik = sayi(p[3], 0)
        if kritik is None:
            return f"geçersiz kritik seviye '{p[3]}'"
        kod = buyuk_harf(p[1])
        if kod in urunler:
            return f"{kod} zaten tanımlı"
        urunler[kod] = {"ad": p[2], "kritik": kritik, "stok": 0}
        return None
    if len(p) != 3:
        return "alan sayısı yanlış"
    adet = sayi(p[2], 1)
    if adet is None:
        return f"geçersiz adet '{p[2]}'"
    kod = buyuk_harf(p[1])
    u = urunler.get(kod)
    if u is None:
        return f"{kod} tanımlı değil"
    if tur == "GİRİŞ":
        u["stok"] += adet
        return None
    if adet > u["stok"]:
        return f"{kod} için yetersiz stok (istenen {adet}, mevcut {u['stok']})"
    onceki = u["stok"]
    u["stok"] -= adet
    if onceki > u["kritik"] and u["stok"] <= u["kritik"]:
        print(f"uyarı: {kod} kritik seviyede (kalan {u['stok']}, kritik {u['kritik']})")
    return None


for no, satir in enumerate(sys.stdin.read().split("\n"), start=1):
    if not satir.strip():
        continue
    hata = isle([x.strip() for x in satir.split(";")])
    if hata is not None:
        hatali += 1
        print(f"satır {no}: {hata}")

print("stok durumu:")
for kod, u in urunler.items():
    ek = " (kritik)" if u["stok"] <= u["kritik"] else ""
    print(f"{kod} {u['ad']}: {u['stok']}{ek}")
print(f"hatalı satır: {hatali}")
