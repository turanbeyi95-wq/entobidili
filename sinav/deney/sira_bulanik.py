#!/usr/bin/env python3
"""Değerlendirme sırası: yan etkili ifadelerde işlenenler ve argümanlar soldan sağa okunur (Python modeliyle karşılaştırma).

python3 sinav/deney/sira_bulanik.py 500 <tohum> [--yerel]     # ENTOBI=<ikili> ile başka ikili; --yerel: işlemci kodu
"""
import copy, os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

E = os.environ.get("ENTOBI", "target/release/entobi")
YEREL = "--yerel" in sys.argv
BAS = """yapı P
    a: tam
    d: dizi<tam>
son
fonksiyon art(değiştir x: tam) -> tam
    x += 1
    döndür x
son
fonksiyon artP(değiştir p: P) -> tam
    p.a += 1
    p.d[0] += 1
    p.d.ekle(p.a)
    döndür p.d.uzunluk()
son
fonksiyon artD(değiştir d: dizi<tam>) -> tam
    d[0] += 1
    d.ekle(d[0])
    döndür d[0]
son
fonksiyon iki(a: tam, b: tam) -> tam
    döndür a * 10 + b
son
fonksiyon oku(p: P, b: tam) -> tam
    döndür p.a * 100 + p.d[0] * 10 + p.d.uzunluk() + b
son
fonksiyon okuD(d: dizi<tam>, b: tam) -> tam
    döndür d[0] * 10 + d.uzunluk() + b
son
fonksiyon okuB(b: tam, d: dizi<tam>, c: tam) -> tam
    döndür b + d[0] * 10 + d.uzunluk() - c
son
"""


class Dur(Exception):
    pass


def cik():
    raise Dur


class P:
    def __init__(s, a, d):
        s.a, s.d = a, d


def art(o, k):
    o[k] += 1
    return o[k]


def artD(d):
    d[0] += 1
    d.append(d[0])
    return d[0]


def artP(p):
    p.a += 1
    p.d[0] += 1
    p.d.append(p.a)
    return len(p.d)


class Uret:
    def __init__(s, r):
        s.r = r

    # Her ifade: (Entobi metni, durum sözlüğünden değer üreten fonksiyon).
    def yaprak(s):
        r = s.r
        k = r.choice(["x", "y", "p.a", "p.d[0]", "d[0]", "m[1].a", "m[0].d[0]", "len", "sabit"])
        if k in "xy":
            return k, lambda e, k=k: e[k]
        n = r.randint(0, 9)
        return {
            "p.a": ("p.a", lambda e: e["p"].a),
            "p.d[0]": ("p.d[0]", lambda e: e["p"].d[0]),
            "d[0]": ("d[0]", lambda e: e["d"][0]),
            "m[1].a": ("m[1].a", lambda e: e["m"][1].a),
            "m[0].d[0]": ("m[0].d[0]", lambda e: e["m"][0].d[0]),
            "len": ("d.uzunluk()", lambda e: len(e["d"])),
            "sabit": (str(n), lambda e: n),
        }[k]

    def yan(s):
        return s.r.choice([
            ("art(değiştir x)", lambda e: art(e, "x")),
            ("art(değiştir y)", lambda e: art(e, "y")),
            ("art(değiştir p.a)", lambda e: art(e["p"].__dict__, "a")),
            ("art(değiştir d[0])", lambda e: art(e["d"], 0)),
            ("artP(değiştir p)", lambda e: artP(e["p"])),
            ("artD(değiştir d)", lambda e: artD(e["d"])),
            ("artD(değiştir p.d)", lambda e: artD(e["p"].d)),
            ("artP(değiştir m[1])", lambda e: artP(e["m"][1])),
            ("artD(değiştir m[0].d)", lambda e: artD(e["m"][0].d)),
            ('artD(değiştir h["a"])', lambda e: artD(e["h"]["a"])),
            ("artD(değiştir l[1])", lambda e: artD(e["l"][1])),
        ])

    def pvar(s):
        return s.r.choice([("p", lambda e: e["p"]), ("m[1]", lambda e: e["m"][1]), ("m[0]", lambda e: e["m"][0])])

    def dvar(s):
        return s.r.choice([("d", lambda e: e["d"]), ("p.d", lambda e: e["p"].d), ("m[0].d", lambda e: e["m"][0].d), ('h["a"]', lambda e: e["h"]["a"]), ("l[1]", lambda e: e["l"][1])])

    def okunan(s, tek, yok, dizi):
        """Bileşik değerin yalnız okunduğu yer: yerin kendisi ya da onu olduğu gibi veren ifade (`??`, `eğer`, kabın öğesini döndüren yerleşik)."""
        r = s.r
        v, k = tek()
        x = r.random()
        if x < 0.45:
            return v, k
        if x < 0.6:
            return f"({yok} ?? {v})", k
        if x < 0.75:
            w, q = tek()
            return f"(eğer x > 2 ise {v} yoksa {w} son)", lambda e: k(e) if e["x"] > 2 else q(e)
        if x < 0.8:
            i, w, q = r.randint(0, 3), *tek()
            return f"({'l' if dizi else 'm'}.al({i}) ?? {w})", lambda e: (lambda c: c[i] if i < len(c) else q(e))(e["l" if dizi else "m"])
        if dizi and x < 0.9:
            i, w, q = r.choice("abc"), *tek()
            return f'(h.al("{i}") ?? {w})', lambda e: e["h"][i] if i in e["h"] else q(e)
        ad, i = r.choice([("ilk", 0), ("sonuncu", -1)])
        return f"{'l' if dizi else 'm'}.{ad}()", lambda e: e["l" if dizi else "m"][i]

    def poku(s):
        return s.okunan(s.pvar, "yp", False)

    def doku(s):
        return s.okunan(s.dvar, "yd", True)

    def kol(s, d):
        """Değer veren `eğer`/`eşle` kolu: değer ya da ifadenin ortasından döngüden çıkış."""
        return ("dur", lambda e: cik()) if s.r.random() < 0.08 else s.ifade(d - 1)

    def kosul(s, t, f, d):
        r = s.r
        (a, fa), (b, fb), (c, fc) = s.kol(d), s.kol(d), s.kol(d)
        if a == b == c == "dur":
            a, fa = "1", lambda e: 1
        n, m = r.randint(-5, 40), r.randint(0, 2)
        if r.random() < 0.6:
            u, g = s.ifade(d - 1)
            return (f"(eğer {t} > {n} ise {a} yoksa eğer {u} % 2 == 0 ise {b} yoksa {c} son)",
                    lambda e: fa(e) if f(e) > n else fb(e) if g(e) % 2 == 0 else fc(e))
        return (f"(eşle ({t} % 3 + 3) % 3\n            {m} => {a}\n            {(m + 1) % 3} => {b}\n            yoksa => {c}\n        son)",
                lambda e: (lambda k: fa(e) if k == m else fb(e) if k == (m + 1) % 3 else fc(e))(f(e) % 3))

    def ifade(s, d):
        r = s.r
        if d == 0:
            return s.yan() if r.random() < 0.45 else s.yaprak()
        t, f = s.ifade(d - 1)
        x = r.random()
        if r.random() < 0.25:
            return s.kosul(t, f, d)
        if x < 0.45:
            u, g = s.ifade(d - 1)
            op = r.choice("+-*")
            h = {"+": lambda a, b: a + b, "-": lambda a, b: a - b, "*": lambda a, b: a * b}[op]
            return f"({t} {op} {u})", lambda e: h(f(e), g(e))
        if x < 0.6:
            u, g = s.ifade(d - 1)
            return f"iki({t}, {u})", lambda e: (lambda a, b: a * 10 + b)(f(e), g(e))
        if x < 0.75:
            v, k = s.poku()
            return f"oku({v}, {t})", lambda e: (lambda p, b: p.a * 100 + p.d[0] * 10 + len(p.d) + b)(copy.deepcopy(k(e)), f(e))
        if x < 0.8:
            v, k = s.dvar()
            return f"{v}[{t} % 2 - 1]", lambda e: (lambda q, b: q[b % 2 - 1])(list(k(e)), f(e))
        if x < 0.9:
            v, k = s.doku()
            return f"okuD({v}, {t})", lambda e: (lambda q, b: q[0] * 10 + len(q) + b)(list(k(e)), f(e))
        v, k = s.doku()
        u, g = s.ifade(d - 1)
        return f"okuB({t}, {v}, {u})", lambda e: (lambda b, q, c: b + q[0] * 10 + len(q) - c)(f(e), list(k(e)), g(e))


def deyim(r, u, e, kod, bek, t, f, z):
    """Bir deyim yazar, sonra modelde yürütür; `Dur` deyimin ortasında çıkıştır."""
    if z < 0.15:
        # Yazılan parçalar da soldan sağa okunur: kap, sonraki parçada değişmeden önceki hâliyle görünür.
        v, k = u.dvar()
        if r.random() < 0.6 and len(k(e)) > 2:
            t, f = f"{v}.{r.choice(['sil(0)', 'çıkar()'])}", None
        elif r.random() < 0.5:
            v, k = u.doku()
        kod.append(f"    yaz({v}, {t}, {v}.uzunluk())" if r.random() < 0.5 or "\n" in t or '"' in v + t else f'    yaz("{{{v}}} {{{t}}} {{{v}.uzunluk()}}")')
        q = k(e)
        once = str(q)
        w = f(e) if f else q.pop(0 if "sil" in t else -1)
        bek.append(f"{once} {w} {len(k(e))}")
    elif z < 0.45:
        kod.append(f"    yaz({t})")
        bek.append(str(f(e)))
    elif z < 0.6:
        t2, f2 = u.ifade(1)
        op = r.choice(["<", "==", ">="])
        kod += [f"    eğer {t} {op} {t2} ise", "        yaz(1)", "    yoksa", "        yaz(0)", "    son"]
        a, b = f(e), f2(e)
        bek.append(str(int({"<": a < b, "==": a == b, ">=": a >= b}[op])))
    elif z < 0.75:
        # İndis, sağ taraftan önce okunur.
        kod.append(f"    d[x % 2] = {t}")
        i = e["x"] % 2
        v = f(e)
        e["d"][i] = v
    elif z < 0.9:
        kod.append(f"    m[x % 2].d[y % 1] = {t}")
        i = e["x"] % 2
        v = f(e)
        e["m"][i].d[0] = v
    else:
        v, k = u.dvar()
        kod.append(f"    {v}.ekle({t})")
        w = f(e)
        k(e).append(w)


def bir(a):
    tohum, kl = a
    r = random.Random(tohum)
    u = Uret(r)
    e = {"x": 1, "y": 2, "p": P(3, [4]), "d": [0, 6], "m": [P(7, [8]), P(9, [1])], "h": {"a": [5], "b": [6, 2]}, "l": [[3], [2, 4]]}
    kod, bek = ["fonksiyon ana()"], []
    kod += ["    değişken x = 1", "    değişken y = 2", "    değişken p = P(3, [4])", "    değişken d = [0, 6]"]
    kod += ["    değişken m = [P(7, [8]), P(9, [1])]", '    değişken h = ["a": [5], "b": [6, 2]]', "    değişken l = [[3], [2, 4]]"]
    kod += ["    sabit yp: P? = yok", "    sabit yd: dizi<tam>? = yok"]
    for _ in range(r.randint(2, 6)):
        t, f = u.ifade(r.randint(1, 3))
        z = r.random()
        n = len(kod)
        kod.append("    her _ 0..1 içinde")
        try:
            deyim(r, u, e, kod, bek, t, f, z)
        except Dur:
            pass
        kod[n + 1 :] = ["    " + x for x in kod[n + 1 :]]
        kod.append("    son")
        # Tam sayı taşmasın: değerleri küçült.
        for y, d in (("d", e["d"]), ("p.d", e["p"].d), ("m[0].d", e["m"][0].d), ("m[1].d", e["m"][1].d), ('h["a"]', e["h"]["a"]), ("l[1]", e["l"][1])):
            kod.append(f"    {y}[0] = {y}[0] % 10")
            d[0] %= 10
    kod += ["    yaz(x, y, p, d, m, h, l)", "son", "ana()"]
    g = lambda p: f"P(a: {p.a}, d: {p.d})"
    hm = ", ".join(f'"{k}": {v}' for k, v in e["h"].items())
    bek.append(f"{e['x']} {e['y']} {g(e['p'])} {e['d']} [{', '.join(map(g, e['m']))}] [{hm}] {e['l']}")
    if any(abs(int(t)) >= 2**62 for s in bek for t in s.replace("[", " ").replace("]", " ").split() if t.lstrip("-").isdigit()):
        return None
    yol = f"{kl}/{tohum}.ent"
    open(yol, "w").write(BAS + "\n".join(kod) + "\n")
    komut = [E, yol]
    if YEREL:
        d = subprocess.run([E, "derle", yol, "-o", yol[:-4]], capture_output=True, text=True, timeout=20)
        if d.returncode:
            return "\n".join(kod) + "\n" + d.stderr[:600]
        komut = [yol[:-4]]
    s = subprocess.run(komut, capture_output=True, text=True, timeout=20, env={**os.environ, "ENTOBI_YEREL_DENETIM": "1"})
    if "taşma" in s.stderr:
        return None
    if s.stdout != "\n".join(bek) + "\n":
        return "\n".join(kod) + f"\nbeklenen: {bek}\nçıkan: {s.stdout.splitlines()}\n{s.stderr[:600]}"
    return ""


if __name__ == "__main__":
    n, tohum = int(sys.argv[1]), int(sys.argv[2])
    with tempfile.TemporaryDirectory() as kl, ThreadPoolExecutor(4) as h:
        son = list(h.map(bir, [(tohum * 100000 + i, kl) for i in range(n)]))
    kotu = sorted((s for s in son if s), key=len)
    print(f"{n} program, {son.count(None)} taştı, fark {len(kotu)}")
    for k in kotu[:2]:
        print("---\n" + k)
    sys.exit(bool(kotu))
