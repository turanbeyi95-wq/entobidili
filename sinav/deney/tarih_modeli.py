"""`zaman.Tarih`in kayıttaki yazımı (öneri 022, adım 6): kayit_bulanik.py ile csv_bulanik.py'nin ortak modeli.

Değer (yıl, ay, gün, saat, dakika, saniye) demetidir; 0 yılı da olur, o yüzden `datetime` kullanılmaz.
"""

import calendar
import re

GUN = re.compile(r"(\d{4})-(\d{1,2})-(\d{1,2})\Z|(\d{1,2})\.(\d{1,2})\.(\d{4})\Z", re.A)
SAAT = re.compile(r"(\d{1,2}):(\d{1,2})(?::(\d{1,2}))?\Z", re.A)


def gun_sayisi(y, a):
    return 29 if a == 2 and calendar.isleap(y) else calendar.mdays[a]


def oku(m):
    """(değer, None) ya da (None, ileti)."""
    s = m.strip()
    gun, ayrac, saat = s.partition(" ")
    if not ayrac and "-" in s:
        gun, ayrac, saat = s.partition("T")
        fazla = "T" in saat
    else:
        fazla = " " in saat
    g = GUN.match(gun)
    if not g or fazla:
        return None, f'tarih çözümlenemedi: "{m}" (beklenen: yyyy-aa-gg ya da gg.aa.yyyy)'
    y, a, d = (int(x) for x in (g.group(1, 2, 3) if g[1] else g.group(6, 5, 4)))
    if not 1 <= a <= 12 or not 1 <= d <= gun_sayisi(y, a):
        return None, f'geçersiz tarih: "{m}"'
    if not ayrac:
        return (y, a, d, 0, 0, 0), None
    z = SAAT.match(saat)
    if not z:
        return None, f'saat çözümlenemedi: "{m}" (beklenen: ss:dd ya da ss:dd:sn)'
    t = int(z[1]), int(z[2]), int(z[3] or 0)
    if t[0] > 23 or t[1] > 59 or t[2] > 59:
        return None, f'geçersiz saat: "{m}"'
    return (y, a, d, *t), None


def iso(x, ayrac="T"):
    return "{:04}-{:02}-{:02}".format(*x[:3]) + ("" if ayrac is None else ayrac + "{:02}:{:02}:{:02}".format(*x[3:]))


def rastgele(r, saatli=0.5):
    y, a = r.choice([0, 26, 1600, 1900, 2000, 2024, 2025, 2026, 9999]), r.randint(1, 12)
    d = r.choice([1, gun_sayisi(y, a), r.randint(1, gun_sayisi(y, a))])
    return (y, a, d, *(r.choice([(0, 0, 1), (23, 59, 59), (r.randrange(24), r.randrange(60), r.randrange(60))]) if r.random() < saatli else (0, 0, 0)))


def yazim(r, x):
    """Aynı değerin başka bir yazımı; arada bir bozuk."""
    iki = r.choice(["{}", "{:02}"])
    y, a, d = "{:04}".format(x[0]), iki.format(x[1]), iki.format(x[2])
    tireli = r.random() < 0.5
    m = f"{y}-{a}-{d}" if tireli else f"{d}.{a}.{y}"
    if any(x[3:]) or r.random() < 0.3:
        m += r.choice(" T" if tireli else " ") + ":".join(iki.format(k) for k in x[3 : 5 if x[5] == 0 and r.random() < 0.5 else 6])
    if r.random() < 0.3:
        i = r.randrange(len(m) + 1)
        m = m[:i] + r.choice(["", "0", "3", "9", "-", ".", ":", " ", "T", "+", "ğ"]) + m[i + r.randint(0, 1) :]
    return r.choice(["", "", "", " "]) + m


def sabit(x):
    return f"zaman.Tarih({', '.join(map(str, x))})"
