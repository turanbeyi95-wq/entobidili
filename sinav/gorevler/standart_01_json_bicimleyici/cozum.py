# Başvuru çözümü: beklenen çıktının kaynağı. Entobi json modülünün anlamını taklit eder:
# sayılar 64 bit ondalık okunur, NaN/Infinity geçersizdir, yazımda Türkçe harfler kaçışlanmaz.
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


def yaz(j, girinti=0, duzey=0):
    ara, ic, dis = "", "", ""
    if girinti > 0:
        ara = " "
        ic = "\n" + " " * (girinti * (duzey + 1))
        dis = "\n" + " " * (girinti * duzey)
    if j is None:
        return "null"
    if j is True:
        return "true"
    if j is False:
        return "false"
    if isinstance(j, float):
        return sayi_yaz(j)
    if isinstance(j, str):
        return metin_yaz(j)
    if isinstance(j, list):
        if not j:
            return "[]"
        return "[" + ",".join(ic + yaz(x, girinti, duzey + 1) for x in j) + dis + "]"
    if not j:
        return "{}"
    return "{" + ",".join(ic + metin_yaz(k) + ":" + ara + yaz(v, girinti, duzey + 1) for k, v in j.items()) + dis + "}"


def tur(j):
    if isinstance(j, dict):
        return f"nesne, {len(j)} alan"
    if isinstance(j, list):
        return f"dizi, {len(j)} öğe"
    if isinstance(j, str):
        return f"metin, {len(j)} harf"
    if isinstance(j, bool):
        return "mantık"
    if isinstance(j, float):
        return "sayı"
    return "boş"


try:
    belge = cozumle(sys.stdin.read())
except ValueError:
    print("geçersiz JSON")
else:
    print(tur(belge))
    print(yaz(belge))
    print(yaz(belge, 2))
