import sys


def sayi(m: str):
    try:
        return float(m)
    except ValueError:
        return None


def tam_sayi(m: str):
    try:
        return int(m)
    except ValueError:
        return None


class Ust:
    def __init__(self, s):
        self.s = s

    def ad(self):
        return f"üst {self.s!r}"

    def denetle(self, v):
        return v > self.s


class Alt:
    def __init__(self, s):
        self.s = s

    def ad(self):
        return f"alt {self.s!r}"

    def denetle(self, v):
        return v < self.s


class Sicrama:
    def __init__(self, e):
        self.e, self.onceki = e, None

    def ad(self):
        return f"sıçrama {self.e!r}"

    def denetle(self, v):
        o, self.onceki = self.onceki, v
        return o is not None and abs(v - o) > self.e


class Ortalama:
    def __init__(self, n, s):
        self.n, self.s, self.pencere = n, s, []

    def ad(self):
        return f"ortalama {self.n}/{self.s!r}"

    def denetle(self, v):
        self.pencere.append(v)
        if len(self.pencere) > self.n:
            self.pencere.pop(0)
        if len(self.pencere) < self.n:
            return False
        t = 0.0
        for x in self.pencere:
            t += x
        return t / self.n > self.s


def kural_coz(p):
    if len(p) < 3:
        return None
    s = sayi(p[2])
    if s is None:
        return None
    if p[1] == "üst" and len(p) == 3:
        return Ust(s)
    if p[1] == "alt" and len(p) == 3:
        return Alt(s)
    if p[1] == "sıçrama" and len(p) == 3:
        return Sicrama(s)
    if p[1] == "ortalama" and len(p) == 4:
        n, sinir = tam_sayi(p[2]), sayi(p[3])
        if n is not None and sinir is not None and n >= 1:
            return Ortalama(n, sinir)
    return None


kurallar, alarm_sayisi = [], []
olcum = alarmli = 0
for satir in sys.stdin:
    s = satir.strip()
    if not s:
        continue
    p = s.split(" ")
    if p[0] == "kural":
        k = kural_coz(p)
        if k is None:
            print(f"hata: geçersiz kural: {s}")
        else:
            kurallar.append(k)
            alarm_sayisi.append(0)
        continue
    v = sayi(s)
    if v is None:
        print(f"hata: geçersiz ölçüm '{s}'")
        continue
    olcum += 1
    calanlar = []
    for i, k in enumerate(kurallar):
        if k.denetle(v):
            calanlar.append(k.ad())
            alarm_sayisi[i] += 1
    if calanlar:
        alarmli += 1
    print(f"#{olcum} {v!r}: " + (", ".join(calanlar) if calanlar else "normal"))

if not kurallar:
    print("kural yok")
for k, n in zip(kurallar, alarm_sayisi):
    print(f"{k.ad()}: {n} alarm")
print(f"ölçüm: {olcum}, alarmlı: {alarmli}")
