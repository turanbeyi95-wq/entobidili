# Başvuru çözümü: beklenen çıktının kaynağı. RFC 7386 birleştirme yaması; JSON okuma/yazma Entobi json
# modülünün anlamıyla (sayılar 64 bit ondalık, NaN geçersiz, sıkışık yazımda Türkçe harfler kaçışsız).
import json
import math
import sys


def _sabit_yok(ad):
    raise ValueError(f"JSON dışı sabit: {ad}")


def cozumle(metin):
    return json.loads(metin, parse_int=float, parse_constant=_sabit_yok)


def sayi_yaz(x):
    if math.isnan(x) or math.isinf(x):
        return "null"
    if abs(x) < 1e16 and x == math.floor(x):
        return str(int(x))
    return repr(x)


def metin_yaz(m):
    s = '"'
    for c in m:
        if c == '"':
            s += '\\"'
        elif c == "\\":
            s += "\\\\"
        elif c == "\n":
            s += "\\n"
        elif c == "\r":
            s += "\\r"
        elif c == "\t":
            s += "\\t"
        elif ord(c) < 32:
            s += "\\u%04x" % ord(c)
        else:
            s += c
    return s + '"'


def yaz(j):
    if j is None:
        return "null"
    if isinstance(j, bool):
        return "true" if j else "false"
    if isinstance(j, float):
        return sayi_yaz(j)
    if isinstance(j, str):
        return metin_yaz(j)
    if isinstance(j, list):
        return "[" + ",".join(yaz(x) for x in j) + "]"
    return "{" + ",".join(metin_yaz(k) + ":" + yaz(v) for k, v in j.items()) + "}"


def yamala(hedef, yama):
    if not isinstance(yama, dict):
        return yama
    if not isinstance(hedef, dict):
        hedef = {}
    for ad, deger in yama.items():
        if deger is None:
            hedef.pop(ad, None)
        else:
            hedef[ad] = yamala(hedef.get(ad), deger)
    return hedef


def belge_oku(satirlar):
    try:
        return True, cozumle("\n".join(satirlar))
    except ValueError:
        return False, None


belgeler = [[]]
for satir in sys.stdin.read().split("\n"):
    if satir == "---":
        belgeler.append([])
    else:
        belgeler[-1].append(satir)

tamam, belge = belge_oku(belgeler[0])
if not tamam:
    print("hedef geçersiz")
else:
    print(yaz(belge))
    for i in range(1, len(belgeler)):
        tamam, yama = belge_oku(belgeler[i])
        if not tamam:
            print(f"yama {i} geçersiz")
        else:
            belge = yamala(belge, yama)
            print(yaz(belge))
