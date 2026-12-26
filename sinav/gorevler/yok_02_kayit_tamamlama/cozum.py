import sys

alan_kodlari: dict[str, str] = {}
musteriler: dict[str, dict[str, str | None]] = {}


def alan_degeri(s: str) -> str | None:
    s = s.strip()
    return s if s else None


for satir in sys.stdin:
    satir = satir.rstrip("\r\n")
    if satir.startswith("alan "):
        _, kod, sehir = satir.split(" ")
        alan_kodlari[kod] = sehir
        continue
    p = satir.split(";")
    kod = p[0].strip()
    m = musteriler.setdefault(kod, {"ad": None, "sehir": None, "telefon": None})
    for ad, deger in zip(("ad", "sehir", "telefon"), p[1:]):
        d = alan_degeri(deger)
        if d is not None:
            m[ad] = d

eksik = 0
for kod, m in musteriler.items():
    tel = m["telefon"]
    if m["sehir"] is None and tel is not None and len(tel) >= 4:
        sehir = alan_kodlari.get(tel[:4])
        if sehir is not None:
            m["sehir"] = sehir + "*"
    if None in (m["ad"], m["sehir"], m["telefon"]):
        eksik += 1
    goster = [m[a] if m[a] is not None else "?" for a in ("ad", "sehir", "telefon")]
    print(f"{kod}: {goster[0]} | {goster[1]} | {goster[2]}")
print(f"eksik kayıt: {eksik}")
