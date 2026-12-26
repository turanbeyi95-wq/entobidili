import sys


class Bolum:
    def __init__(self, ad: str, sehir: str | None):
        self.ad = ad
        self.sehir = sehir
        self.mudur: "Calisan | None" = None


class Calisan:
    def __init__(self, ad: str, bolum: Bolum | None, yonetici: "Calisan | None"):
        self.ad = ad
        self.bolum = bolum
        self.yonetici = yonetici


bolumler: dict[str, Bolum] = {}
calisanlar: dict[str, Calisan] = {}

for satir in sys.stdin:
    p = satir.rstrip("\r\n").split(" ")
    k = p[0]
    if k == "bölüm":
        bolumler[p[1]] = Bolum(p[1], p[2] if len(p) > 2 else None)
    elif k == "çalışan":
        calisanlar[p[1]] = Calisan(p[1], bolumler.get(p[2]), calisanlar.get(p[3]))
    elif k == "ata":
        b = bolumler.get(p[1])
        if b is not None:
            b.mudur = calisanlar.get(p[2])
    else:
        c = calisanlar.get(p[1])
        if k == "şehir":
            s = c.bolum.sehir if c is not None and c.bolum is not None else None
            print(f"şehir {p[1]}: {s if s is not None else 'bilinmiyor'}")
        elif k == "üst":
            u = c.yonetici.yonetici if c is not None and c.yonetici is not None else None
            print(f"üst {p[1]}: {u.ad if u is not None else 'yok'}")
        elif k == "müdür":
            m = c.bolum.mudur if c is not None and c.bolum is not None else None
            print(f"müdür {p[1]}: {m.ad if m is not None else 'yok'}")
        elif k == "zincir":
            if c is None:
                print(f"zincir {p[1]}: kayıt yok")
            else:
                adlar = []
                while c is not None:
                    adlar.append(c.ad)
                    c = c.yonetici
                print(f"zincir {p[1]}: {' > '.join(adlar)}")
