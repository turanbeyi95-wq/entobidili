#!/usr/bin/env python3
"""Entobi Vim/Neovim renklendirme sınaması.

`editor/vscode/syntaxes/entobi.tmLanguage.json` ile aynı söz dizimi kurallarını denetler;
Türkçe harfli adların anahtar kelime sanılmadığını da ayrıca sınar.

Kullanım:
    python3 editor/vim/test/sozdizimi-sina.py            # vim ve nvim (kurulu olanlar)
    python3 editor/vim/test/sozdizimi-sina.py nvim       # yalnız nvim
"""
import json
import os
import subprocess
import sys
import tempfile

KOK = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
EKLENTI = os.path.join(KOK, "editor", "vim")

# Her deneme: [kaynak satırı, simge metni, beklenen renklendirme grubu].
# Simge satırda birden çok geçiyorsa "metin#n" ile n. geçiş seçilir (1'den başlar).
# "!" ile başlayan grup, simgenin o grupta OLMAMASI gerektiğini söyler.
DENEMELER = [
    ["// Entobi yorumu: eğer son değişken", "eğer", "entobiComment"],
    ["/* dış /* iç */ hâlâ eğer son */", "hâlâ", "entobiBlockComment"],
    ["değişken sonuç = 0", "değişken", "entobiDeclVar"],
    ["değişken sonuç = 0", "sonuç", "entobiVarDecl"],
    ["değişken sonuç = 0", "0", "entobiNumber"],
    ["sonuç = son", "sonuç", "!keyword"],
    ["sonuç = son", "son#2", "entobiEnd"],
    ["değişkenler = 1", "değişkenler", "!entobiDecl"],
    ["eğerli = 1", "eğerli", "!entobiConditional"],
    ["değil_mi = doğru", "değil_mi", "!entobiLogical"],
    ["durum = 1", "durum", "!entobiRepeat"],
    ["özel = 1", "özel", "!entobiSelf"],
    ["x = yok", "yok", "entobiNull"],
    ["x = doğru ve değil yanlış veya y", "doğru", "entobiBool"],
    ["x = doğru ve değil yanlış veya y", "ve", "entobiLogical"],
    ["x = doğru ve değil yanlış veya y", "değil", "entobiLogical"],
    ["x = doğru ve değil yanlış veya y", "veya", "entobiLogical"],
    ["eğer a >= 85 ise", "eğer", "entobiConditional"],
    ["eğer a >= 85 ise", "ise", "entobiConditional"],
    ["eğer a >= 85 ise", ">=", "entobiOperator"],
    ["yoksa eğer a != 1 ise", "yoksa", "entobiConditional"],
    ["döngü n < 5 iken", "döngü", "entobiRepeat"],
    ["döngü n < 5 iken", "iken", "entobiRepeat"],
    ["her i, x d içinde", "her", "entobiLoop"],
    ["her i, x d içinde", "i", "entobiLoopVar"],
    ["her i, x d içinde", "x", "entobiLoopVar"],
    ["her i, x d içinde", "içinde", "entobiRepeat"],
    ["her i 0..10 içinde", "..", "entobiRange"],
    ["her i 1..=10 içinde", "..=", "entobiRange"],
    ["dur", "dur", "entobiRepeat"],
    ["devam", "devam", "entobiRepeat"],
    ["döndür a + b", "döndür", "entobiReturn"],
    ["eşle öz", "eşle", "entobiMatch"],
    ["eşle öz", "öz", "entobiSelf"],
    ["dene", "dene", "entobiException"],
    ["yakala hata", "yakala", "entobiException"],
    ["yakala hata", "hata", "entobiExceptVar"],
    ['fırlat "x"', "fırlat", "entobiException"],
    ['kullan "para"', "kullan", "entobiImport"],
    ["sabit KDV = 20", "sabit", "entobiDeclConst"],
    ["sabit KDV = 20", "KDV", "entobiConstant"],
    ["sabit KDV_ORANI = 20", "KDV_ORANI", "entobiConstant"],
    ["fonksiyon topla(a: tam, b: tam) -> tam", "fonksiyon", "entobiDeclFunc"],
    ["fonksiyon topla(a: tam, b: tam) -> tam", "topla", "entobiFuncName"],
    ["fonksiyon topla(a: tam, b: tam) -> tam", "tam", "entobiPrimitive"],
    ["değişken d: ondalık = 0.0", "ondalık", "entobiPrimitive"],
    ["değişken b: bayt = 0", "bayt", "entobiPrimitive"],
    ["değişken d: dizi<tam> = []", "dizi", "entobiBuiltinType"],
    ["yaz(PI, E)", "yaz", "entobiBuiltinFunc"],
    ["yaz(PI, E)", "PI", "entobiBuiltinConst"],
    ["yaz(PI, E)", "E", "entobiBuiltinConst"],
    ["yazBitişik(\"a\")", "yazBitişik", "entobiBuiltinFunc"],
    ["yapı Kedi uygula Konuşan", "yapı", "entobiDeclType"],
    ["yapı Kedi uygula Konuşan", "Kedi", "entobiTypeNameDecl"],
    ["yapı Kedi uygula Konuşan", "uygula", "entobiModifier"],
    ["yapı Kedi uygula Konuşan", "Konuşan", "entobiImplementsName"],
    ["çeşit Şekil", "çeşit", "entobiDeclType"],
    ["çeşit Şekil", "Şekil", "entobiTypeNameDecl"],
    ["arayüz Konuşan", "arayüz", "entobiDeclType"],
    ["bitler Bayraklar: bayt", "bitler", "entobiDeclType"],
    ["bitler Bayraklar: bayt", "Bayraklar", "entobiTypeNameDecl"],
    ["tür: 4 bit", "4", "entobiNumber"],
    ["tür: 4 bit", "bit", "entobiBitUnit"],
    ["yerleşim 1", "yerleşim", "entobiModifier"],
    ["büyükUçlu tam", "büyükUçlu", "entobiModifier"],
    ["genişler uygula", "genişler", "entobiModifier"],
    ['olarak "x"', "olarak", "entobiModifier"],
    ["ister x > 0", "ister", "entobiContract"],
    ["sağlar x > 0", "sağlar", "entobiContract"],
    ['güvensiz "x"', "güvensiz", "entobiUnsafe"],
    ["değişken x = [1_000_000, 0xff, 0b1010, 3.14, 2.5e-3, 1e9, 42]", "1_000_000", "entobiNumber"],
    ["değişken x = [1_000_000, 0xff, 0b1010, 3.14, 2.5e-3, 1e9, 42]", "0xff", "entobiNumber"],
    ["değişken x = [1_000_000, 0xff, 0b1010, 3.14, 2.5e-3, 1e9, 42]", "0b1010", "entobiNumber"],
    ["değişken x = [1_000_000, 0xff, 0b1010, 3.14, 2.5e-3, 1e9, 42]", "3.14", "entobiNumber"],
    ["değişken x = [1_000_000, 0xff, 0b1010, 3.14, 2.5e-3, 1e9, 42]", "2.5e-3", "entobiNumber"],
    ["değişken x = [1_000_000, 0xff, 0b1010, 3.14, 2.5e-3, 1e9, 42]", "1e9", "entobiNumber"],
    ["değişken c = 'ğ'", "'ğ'", "entobiChar"],
    ["değişken x = 12abc", "12abc", "entobiInvalidNumber"],
    ["liste.sonuncu()", "sonuncu", "entobiMemberFunc"],
    ["liste.son()", "son", "entobiMemberFunc"],
    ["liste.son()", "son", "!entobiEnd"],
    ["Şekil.Dikdörtgen(2.0, 3.0)", "Dikdörtgen", "entobiMemberType"],
    ["öz.ad", "ad", "entobiMember"],
    ["Daire(yarıçap: ondalık)", "Daire", "entobiCall"],
    ["_", "_", "entobiWildcard"],
    ['yaz("Merhaba {öğrenciSayısı ?? 0}")', "Merhaba", "entobiString"],
    ['yaz("Merhaba {öğrenciSayısı ?? 0}")', "öğrenciSayısı", "entobiVar"],
    ['yaz("Merhaba {öğrenciSayısı ?? 0}")', "??", "entobiOperator"],
    ['yaz("Kaçışlar: \\n \\u{00E7}")', "\\n", "entobiEscape"],
    ['yaz("Kaçışlar: \\n \\u{00E7}")', "\\u{00E7}", "entobiUnicodeEscape"],
    ['yaz("Kaçış: \\q")', "\\q", "entobiBadEscape"],
    ["sonuç += 1", "+=", "entobiOperator"],
    ["90..=100 => yaz(\"pekiyi\")", "=>", "entobiOperator"],
    ["fonksiyon böl(a: tam) -> tam fırlatır Hata", "fırlatır", "entobiException"],
]


def eslesen(satir, simge):
    """Simgenin satırdaki başlangıç bayt konumlarını (1'den başlayan sütun) döndürür."""
    ad, _, n = simge.partition("#")
    n = int(n) if n else 1
    bulunan = []
    bas = 0
    while True:
        i = satir.find(ad, bas)
        if i < 0:
            break
        bulunan.append(len(satir[:i].encode("utf-8")) + 1)
        bas = i + len(ad)
    return bulunan[n - 1] if len(bulunan) >= n else None


# Çok satırlı kurallar (iç içe yorum, çok satırlı metin, metin içi ifade) için ek denemeler.
EK_DENEMELER = [
    ['yaz("dış {"iç {1 + 2}"}")', "dış", "entobiString"],
    ['yaz("dış {"iç {1 + 2}"}")', '"iç', "entobiString"],
    ['yaz("dış {"iç {1 + 2}"}")', "1", "entobiNumber"],
    ['yaz("dış {"iç {1 + 2}"}")', "+", "entobiOperator"],
    ["yaz(\"çok satırlı", "çok satırlı", "entobiString"],
    ['metin {öğrenciSayısı ?? 0}")', "metin", "entobiString"],
    ['metin {öğrenciSayısı ?? 0}")', "öğrenciSayısı", "entobiVar"],
    ["/* Çok satırlı yorum", "Çok satırlı yorum", "entobiBlockComment"],
    ["   /* iç içe yorum */", "iç içe yorum", "entobiBlockComment"],
    ["   hâlâ yorum: eğer son değişken", "eğer", "entobiBlockComment"],
    ["   hâlâ yorum: eğer son değişken", "son", "entobiBlockComment"],
    ["*/", "*/", "entobiBlockComment"],
]


def sina(ed):
    satirlar = list(dict.fromkeys(d[0] for d in DENEMELER + EK_DENEMELER))
    dava = DENEMELER + EK_DENEMELER

    with tempfile.TemporaryDirectory() as d:
        dosya = os.path.join(d, "deneme.ent")
        with open(dosya, "w", encoding="utf-8") as f:
            f.write("\n".join(satirlar) + "\n")
        soru = []
        for satir, simge, grup in dava:
            sutun = eslesen(satir, simge)
            if sutun is None:
                raise AssertionError(f"simge bulunamadı: {simge!r} içinde {satir!r}")
            soru.append({"satir": satirlar.index(satir) + 1, "sutun": sutun, "simge": simge, "grup": grup})
        betik = os.path.join(d, "sina.vim")
        with open(betik, "w", encoding="utf-8") as f:
            f.write("set runtimepath+=" + EKLENTI.replace(" ", "\\ ") + "\n")
            f.write("syntax on\n")
            f.write("call writefile([&filetype, &syntax], '" + os.path.join(d, "ft.txt") + "')\n")
            f.write("call writefile([json_encode(" + json.dumps(soru, ensure_ascii=False) + ")], '" + os.path.join(d, "soru.json") + "')\n")
            f.write("let sonuc = []\n")
            f.write('for q in json_decode(join(readfile("' + os.path.join(d, "soru.json") + '"), "\\n"))\n')
            f.write("  call add(sonuc, synIDattr(synID(q.satir, q.sutun, 1), 'name'))\n")
            f.write("endfor\n")
            f.write("call writefile(sonuc, '" + os.path.join(d, "sonuc.txt") + "')\n")
            f.write("qall!\n")
        cmd = [ed, "-Nu", "NONE", "--cmd", "set runtimepath+=" + EKLENTI, "-es", "-S", betik, dosya]
        r = subprocess.run(cmd, capture_output=True, text=True)
        ft = open(os.path.join(d, "ft.txt"), encoding="utf-8").read().splitlines() if os.path.exists(os.path.join(d, "ft.txt")) else []
        if ft[:2] != ["entobi", "entobi"]:
            return [f"dosya türü/kapsamı yanlış: {ft} (beklenen ['entobi', 'entobi'])"]
        if r.returncode != 0 or not os.path.exists(os.path.join(d, "sonuc.txt")):
            return [f"{ed} çalıştırılamadı: {r.stderr.strip()}"]
        sonuc = open(os.path.join(d, "sonuc.txt"), encoding="utf-8").read().splitlines()
        hatalar = []
        for (satir, simge, beklenen), alan in zip(dava, sonuc):
            if beklenen.startswith("!"):
                if alan.startswith(beklenen[1:]) or (beklenen == "!keyword" and "entobi" in alan and any(x in alan for x in ["Conditional", "Repeat", "End", "Decl", "Return", "Match", "Exception", "Import"])):
                    hatalar.append(f"{satir!r} → {simge!r}: {alan!r} (beklenen: {beklenen})")
            elif alan != beklenen:
                hatalar.append(f"{satir!r} → {simge!r}: {alan!r} (beklenen: {beklenen})")
        return hatalar


def main():
    edler = sys.argv[1:] or ["vim", "nvim"]
    toplam = 0
    for ed in edler:
        hatalar = sina(ed)
        toplam += len(hatalar)
        if hatalar:
            print(f"{ed}: {len(hatalar)} hata")
            for h in hatalar[:40]:
                print("  " + h)
            if len(hatalar) > 40:
                print(f"  … ve {len(hatalar) - 40} hata daha")
        else:
            print(f"{ed}: geçti ({len(DENEMELER)} deneme)")
    sys.exit(1 if toplam else 0)


if __name__ == "__main__":
    main()
