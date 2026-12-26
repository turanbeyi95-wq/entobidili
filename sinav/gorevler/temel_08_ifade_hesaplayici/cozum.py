# Tam sayı ifadesi hesaplayıcı: beklenen çıktının kaynağı.
# Önce bütün satır ayrıştırılır (söz dizimi hatası önceliklidir), sonra ağaç soldan sağa hesaplanır.
# Python // ve % Entobi / ve % ile aynıdır (tabana yuvarlar, kalan bölenin işaretini alır).
import sys

SINIR = 10**18
sys.setrecursionlimit(20000)


class GecersizIfade(Exception):
    pass


class HesapHatasi(Exception):
    pass


def simgeler(s: str) -> list:
    i, cikti = 0, []
    while i < len(s):
        c = s[i]
        if c == " ":
            i += 1
        elif "0" <= c <= "9":  # yalnız ASCII rakam (str.isdigit '²', '٣' için de doğru verir)
            j = i
            while j < len(s) and "0" <= s[j] <= "9":
                j += 1
            cikti.append(("sayı", int(s[i:j])))
            i = j
        elif c in "+-*/%^()":
            cikti.append((c, None))
            i += 1
        else:
            raise GecersizIfade()
    return cikti


class Ayristirici:
    def __init__(self, sim: list):
        self.sim, self.i = sim, 0

    def bak(self):
        return self.sim[self.i][0] if self.i < len(self.sim) else None

    def al(self):
        t = self.sim[self.i]
        self.i += 1
        return t

    def ifade(self):
        sol = self.terim()
        while self.bak() in ("+", "-"):
            op = self.al()[0]
            sol = (op, sol, self.terim())
        return sol

    def terim(self):
        sol = self.tekli()
        while self.bak() in ("*", "/", "%"):
            op = self.al()[0]
            sol = (op, sol, self.tekli())
        return sol

    def tekli(self):
        if self.bak() == "-":
            self.al()
            return ("eksi", self.tekli())
        return self.uslu()

    def uslu(self):
        taban = self.oge()
        if self.bak() == "^":
            self.al()
            return ("^", taban, self.tekli())
        return taban

    def oge(self):
        t = self.bak()
        if t == "sayı":
            return ("sayı", self.al()[1])
        if t == "(":
            self.al()
            x = self.ifade()
            if self.bak() != ")":
                raise GecersizIfade()
            self.al()
            return x
        raise GecersizIfade()


def hesapla(d) -> int:
    tur = d[0]
    if tur == "sayı":
        v = d[1]
    elif tur == "eksi":
        v = -hesapla(d[1])
    else:
        a = hesapla(d[1])
        b = hesapla(d[2])
        if tur == "+":
            v = a + b
        elif tur == "-":
            v = a - b
        elif tur == "*":
            v = a * b
        elif tur in ("/", "%"):
            if b == 0:
                raise HesapHatasi("sıfıra bölme")
            v = a // b if tur == "/" else a % b
        else:
            if b < 0:
                raise HesapHatasi("eksi üs")
            v = a**b
    assert abs(v) <= SINIR, (d, v)  # görev metnindeki güvence
    return v


for satir in sys.stdin:
    s = satir.rstrip("\n")
    if not s.strip():
        continue
    try:
        sim = simgeler(s)
        a = Ayristirici(sim)
        agac = a.ifade()
        if a.i != len(sim):
            raise GecersizIfade()
    except GecersizIfade:
        print("hata: geçersiz ifade")
        continue
    try:
        print(hesapla(agac))
    except HesapHatasi as h:
        print(f"hata: {h}")
