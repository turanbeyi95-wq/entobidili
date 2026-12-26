class Vektor:
    __slots__ = ("x", "y")
    def __init__(self, x, y):
        self.x = x; self.y = y
    def ekle(self, d):
        self.x += d.x
        self.y += d.y
    def uzunluk_kare(self):
        return self.x * self.x + self.y * self.y
def main():
    konum = Vektor(0.0, 0.0)
    hiz = Vektor(0.5, 0.25)
    t = 0.0
    for i in range(3000000):
        konum.ekle(hiz)
        t += konum.uzunluk_kare() * 0.000001
    print(f"{t:.3f}")
main()
