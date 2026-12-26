import sys


def tirnakla(m: str) -> str:
    # Entobi'nin iç içe metin yazımı: çift tırnak, \" \\ \n \t kaçışlı.
    return '"' + m.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t") + '"'


# Durum: (ad, değer) — değer yok, metin ya da tam.
def durum_yazimi(d) -> str:
    ad, deger = d
    if deger is None:
        return ad
    return f"{ad}({tirnakla(deger) if isinstance(deger, str) else deger})"


def aciklama(d) -> str:
    ad, deger = d
    return {
        "Bekliyor": "onay bekliyor",
        "Hazırlanıyor": "hazırlanıyor",
        "Kargoda": f"kargoda, takip no {deger}",
        "Teslim": f"{deger} günde teslim edildi",
        "İptal": f"iptal edildi: {deger}",
    }[ad]


def kapali(d) -> bool:
    return d[0] in ("Teslim", "İptal")


def gecis(d, komut, p):
    ad = d[0]
    neden = " ".join(p[2:]) if len(p) > 2 else "belirtilmedi"
    if ad == "Bekliyor" and komut == "hazırla":
        return ("Hazırlanıyor", None)
    if ad in ("Bekliyor", "Hazırlanıyor") and komut == "iptal":
        return ("İptal", neden)
    if ad == "Hazırlanıyor" and komut == "kargola":
        return ("Kargoda", p[2])
    if ad == "Kargoda" and komut == "teslim":
        return ("Teslim", int(p[2]))
    return None


siparisler: dict[str, dict] = {}


def bul(no):
    sp = siparisler.get(no)
    if sp is None:
        print(f"hata: {no} bulunamadı")
    return sp


for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    p = s.split(" ")
    k = p[0]
    if k == "yeni":
        if p[1] in siparisler:
            print(f"hata: {p[1]} zaten var")
        else:
            siparisler[p[1]] = {"no": p[1], "durum": ("Bekliyor", None), "degisiklik": 0}
    elif k == "durum":
        sp = bul(p[1])
        if sp is not None:
            print(f"{sp['no']}: {aciklama(sp['durum'])}")
    elif k in ("hazırla", "kargola", "teslim", "iptal"):
        sp = bul(p[1])
        if sp is None:
            continue
        if kapali(sp["durum"]):
            print(f"hata: {sp['no']} kapalı sipariş")
            continue
        yeni = gecis(sp["durum"], k, p)
        if yeni is None:
            print(f"hata: {sp['no']} {sp['durum'][0]} durumunda, '{k}' yapılamaz")
            continue
        sp["durum"] = yeni
        sp["degisiklik"] += 1
    else:
        print(f"hata: bilinmeyen komut '{k}'")

kapali_sayisi = 0
for sp in siparisler.values():
    print(f"Sipariş(no: {tirnakla(sp['no'])}, durum: {durum_yazimi(sp['durum'])}, değişiklik: {sp['degisiklik']})")
    kapali_sayisi += kapali(sp["durum"])
print(f"açık: {len(siparisler) - kapali_sayisi}, kapalı: {kapali_sayisi}")
