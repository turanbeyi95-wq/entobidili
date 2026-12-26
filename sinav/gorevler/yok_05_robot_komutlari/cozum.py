import sys

YONLER = ["kuzey", "doğu", "güney", "batı"]
DX = [0, 1, 0, -1]
DY = [1, 0, -1, 0]
x = y = yon = yol = 0


def adim_sayisi(m: str | None) -> int | None:
    if m is None:
        return 1
    try:
        n = int(m)
    except ValueError:
        return None
    return n if n >= 0 else None


for no, satir in enumerate(sys.stdin, start=1):
    p = satir.rstrip("\r\n").split(" ")
    arg = p[1] if len(p) > 1 else None
    if p[0] == "ileri":
        n = adim_sayisi(arg)
        if n is None:
            print(f"satır {no}: geçersiz sayı '{arg}'")
        else:
            x += DX[yon] * n
            y += DY[yon] * n
            yol += n
    elif p[0] == "dön":
        a = arg if arg is not None else "sağ"
        if a == "sağ":
            yon = (yon + 1) % 4
        elif a == "sol":
            yon = (yon - 1) % 4
        else:
            print(f"satır {no}: geçersiz yön '{arg}'")
    elif p[0] == "konum":
        print(f"({x}, {y}) {YONLER[yon]}")
    else:
        print(f"satır {no}: bilinmeyen komut '{p[0]}'")
print(f"son: ({x}, {y}) {YONLER[yon]}, toplam yol {yol}")
