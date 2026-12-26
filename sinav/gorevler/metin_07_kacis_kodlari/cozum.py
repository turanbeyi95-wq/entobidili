import sys

HEX = "0123456789abcdef"


def kodla(m: str) -> str:
    out = []
    for c in m:
        k = ord(c)
        if c == "\\":
            out.append("\\\\")
        elif 32 <= k <= 126:
            out.append(c)
        elif k <= 0xFFFF:
            out.append(f"\\u{k:04x}")
        else:
            out.append(f"\\U{k:08x}")
    return "".join(out)


class KacisHatasi(Exception):
    def __init__(self, konum: int):
        self.konum = konum


def onaltilik(m: str) -> int:
    d = 0
    for c in m:
        i = HEX.find(c.lower())
        if i < 0 or len(c.lower()) != 1:
            return -1
        d = d * 16 + i
    return d


def coz(m: str) -> str:
    out = []
    i = 0
    while i < len(m):
        if m[i] != "\\":
            out.append(m[i])
            i += 1
            continue
        tur = m[i + 1] if i + 1 < len(m) else ""
        if tur == "\\":
            out.append("\\")
            i += 2
            continue
        n = {"u": 4, "U": 8}.get(tur, 0)
        kod = onaltilik(m[i + 2 : i + 2 + n]) if n and i + 2 + n <= len(m) else -1
        if kod < 0 or kod > 0x10FFFF or 0xD800 <= kod <= 0xDFFF:
            raise KacisHatasi(i + 1)
        out.append(chr(kod))
        i += 2 + n
    return "".join(out)


for satir in sys.stdin:
    satir = satir.rstrip("\r\n")
    if not satir:
        continue
    komut, _, metin = satir.partition(" ")
    if komut == "kodla":
        print(kodla(metin))
    elif komut == "çöz":
        try:
            print(coz(metin))
        except KacisHatasi as h:
            print(f"hata: {h.konum}. karakterde geçersiz kaçış")
    else:
        print(f"bilinmeyen komut: {komut}")
