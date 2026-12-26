import sys


def kucuk_harf(m: str) -> str:
    # Entobi küçükHarf: I → ı, İ → i, gerisi Unicode küçük harf.
    return m.replace("I", "ı").replace("İ", "i").lower()


def grup(yas: int):
    if 0 <= yas <= 6:
        return "bebek"
    if 7 <= yas <= 17:
        return "çocuk"
    if 18 <= yas <= 64:
        return "tam"
    if 65 <= yas <= 120:
        return "emekli"
    return None


TAM_FIYAT = {"bebek": 0, "çocuk": 60, "tam": 100, "emekli": 50}


def fiyat(g: str, gun: str):
    f = TAM_FIYAT[g]
    if gun in ("pazartesi", "çarşamba", "perşembe", "cuma"):
        return f
    if gun == "salı":
        return f // 2
    if gun in ("cumartesi", "pazar"):
        return 0 if f == 0 else f + 20
    return None


sayilar = {"bebek": 0, "çocuk": 0, "tam": 0, "emekli": 0}
toplam = 0
bilet = 0
for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    ad, yas_m, gun_m = s.split(" ")
    g = grup(int(yas_m))
    if g is None:
        print(f"{ad}: geçersiz yaş")
        continue
    gun = kucuk_harf(gun_m)
    f = fiyat(g, gun)
    if f is None:
        print(f"{ad}: geçersiz gün")
        continue
    print(f"{ad}: {g}, {gun}, {f} TL")
    sayilar[g] += 1
    toplam += f
    bilet += 1
print(f"toplam: {toplam} TL, {bilet} bilet")
print(", ".join(f"{k}: {v}" for k, v in sayilar.items()))
