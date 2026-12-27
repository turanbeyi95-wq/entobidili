#!/usr/bin/env python3
"""Öteki dillerde yaşanmış hatalar Entobi'de ne yapıyor (öneri 031)? Her satırın programı koşulur, sonucu beklenenle
karşılaştırılır; belgeler/DIL_DERSLERI.md bu listeden üretilir.

python3 sinav/deney/dil_dersleri.py            # denetler, belgeyi yazar
python3 sinav/deney/dil_dersleri.py --denetle  # denetler, belge aynı mı
python3 sinav/deney/dil_dersleri.py --yalniz   # belgeye bakmaz
"""
import os
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
ENTOBI = os.path.abspath(os.environ.get("ENTOBI", KOK / "target/release/entobi"))
BELGE = KOK / "belgeler/DIL_DERSLERI.md"
ENB = 9223372036854775807
# (bölüm, hata, nerede yaşandı, Entobi'de, program, beklenen). Beklenen: tanı kodu ("T056", "U017"), "panik: …" ya da çıktı.
D = []


def bolum(ad, *satirlar):
    D.extend((ad, *s) for s in satirlar)


bolum(
    "Sayılar",
    ("Taşan tam sayı sessizce eksiye döner", "Java, Go, C#; C'de tanımsız davranış; Rust'ın yayın derlemesi. Ariane 5 (1996) sığmayan sayının çevrilmesiyle kaybedildi", "durur, iki sayıyı ve sınırı yazar", f"değişken x = {ENB}\nx += 1", "panik: tam sayı taşması (toplama)"),
    ("Ortayı `(a + b) / 2` ile bulmak taşar", "Java'nın ikili araması dokuz yıl bu hatayla yayımlandı (2006'da bulundu)", "durur", f"sabit a = {ENB - 7}\nyaz((a + {ENB - 1}) / 2)", "panik: tam sayı taşması (toplama)"),
    ("En küçük sayının mutlak değeri eksi çıkar", "Java, C, Go", "durur", f"sabit x = -{ENB} - 1\nyaz(x.mutlak())", "panik: tam sayı taşması"),
    ("Ondalık, tama çevrilirken sessizce kesilir ya da çöp olur", "C'de sığmayan çevirme tanımsızdır", "kendiliğinden çevrilmez; sığmayan durur", "yaz(1.0e30.tam())", "panik: 1e+30 tam sayıya çevrilemez"),
    ("Büyük kimlik numarası ondalığa dönünce son haneleri değişir", "JavaScript (her sayı ondalıktır), JSON okuyucular", "karşılaştırma kesindir; saklarken kayıp varsa durur", "sabit k = 9007199254740993\nsabit x: ondalık = k", "panik: "),
    ("`0.1`i on kez toplamak 1 etmez; hata birikir", "Bütün diller. Patriot füze savunması (1991) biriken saat hatası yüzünden hedefi kaçırdı", "`toplam()` gerçek toplama en yakın sayıyı verir", "yaz([0.1; 10].toplam())", "1.0"),
    ("Aynı işlem başka makinede son basamakta farklı çıkar", "C kütüphanesine dayanan diller", "`sin`, `log`, `üs` her makinede aynı ve gerçek değere en yakın", "yaz(sin(1.0e22), 2.0 == matematik.küpkök(8.0))", "-0.8522008497671888 doğru"),
    ("`7 / 2` kesirli beklenen yerde 3 olur", "C, Java, Go, Python 2", "uyarı", "sabit a = 7\nsabit x: ondalık = a / 2\nyaz(x)", "U012"),
    ("Eksi sayının kalanı eksi çıkar, dizi sırası bozulur", "C, Java, Go, JavaScript, Rust", "kalan bölenin işaretini taşır", "yaz(-7 % 3, -7 / 2)", "2 -4"),
    ("Küçük tipe sığmayan sayı kırpılır", "C, Java, Go", "derlenmez; değişkense durur", "sabit b: bayt = 300", "T112"),
    ("İşaretsiz sayı sıfırın altına inince dev sayı olur", "C, Go", "durur", "değişken i: doğal64 = 0\ni -= 1", "panik: sayı taşması (çıkarma)"),
    ("İşaretli ile işaretsiz karşılaştırınca `-1 < 1` yanlış çıkar", "C, C++", "gerçek değerler karşılaştırılır", "sabit a = -1\nsabit b: doğal64 = 1\nyaz(a < b)", "doğru"),
    ("Başındaki sıfır sayıyı sekizlik yapar (`010` = 8)", "C, Java, eski JavaScript", "10'dur", "yaz(010)", "10"),
    ("`0.1 + 0.2 == 0.3` yanlış çıkar", "Bütün diller", "uyarı, `yakınMı` önerilir", "sabit a = 0.1\nyaz(a + 0.2 == 0.3)", "U023"),
    ("Tersi olmayan matrisin tersi sorulunca hata yerine 10^15 büyüklüğünde sayılar gelir", "NumPy ve LAPACK kullanan kütüphaneler (`1..9` matrisi)", "`Tekil` hatası", "sabit a = matris.kur([[1, 2, 3], [4, 5, 6], [7, 8, 9]])\nyaz((a.çöz([6, 15, 24]) yakala _ => []).uzunluk())", "0"),
    ("Tam sayılı matrisin belirteci `-2.0000000000000004` çıkar", "NumPy, MATLAB", "tam sayılı matriste kesin", "yaz(matris.kur([[1, 2], [3, 4]]).belirteç())", "-2.0"),
    ("Boyu uymayan iki dizi çıkarılınca sessizce tabloya dönüşür", "NumPy (`(n,)` ile `(n, 1)`)", "durur, iki boy da yazılır", "yaz(matris.sıfır(3, 1).çıkar(matris.sıfır(1, 3)).satırlar())", "panik: matrisler çıkarılamaz: boyları ayrı, 3×1 ile 1×3"),
    ("Dar tepeyi görmeyen integral 0 verir, hata tahmini de 0 çıkar", "SciPy `quad`: ortası 100'de olan çan eğrisinin -∞ … ∞ integrali", "bulur; ulaşamadığı hassasiyette hata verir", "sabit s = sayısal.sonsuz()\nyaz((dene sayısal.integral((x) => üs(2.0, -(x - 100.0) * (x - 100.0)), -s, s)).biçimle(6))", "2.128934"),
    ("Kutup kök sanılır: `1/x` 0'da sıfırmış gibi bulunur", "İşaret değişimine bakan kök bulucular", "`Kutup` hatası", "yaz(sayısal.kök((x) => 1.0 / x, -1.0, 2.0) yakala _ => -1.0)", "-1.0"),
    ("Metreyle ayak, saatle saniye karışır", "Bütün yaygın diller. Mars Climate Orbiter (1999) iki ekip ayrı birim kullandığı için kaybedildi", "birim tiptedir, karışan derlenmez", "sabit yol = 5<km> + 300<m>", "T134"),
    ("Açı derece verilir, `sin` radyan bekler", "Bütün diller", "derlenmez, çevirme önerilir", "yaz(sin(90<derece>))", "T002"),
    ("`2 ^ 10` kuvvet sanılır, 8 çıkar", "C, Java, Python, Go, Rust", "uyarı, `2.üs(10)` önerilir", "yaz(2 ^ 10)", "U021"),
    ("`-5.mutlak()` eksi 5 verir", "Rust, Kotlin, Ruby'de öncelik farkları", "uyarı", "yaz(-5.mutlak())", "U020"),
    ("Kuruş hesabı ondalıkla şaşar: 1,30 liranın %35'i", "Ondalıkla para tutan her dil", "kesin `para` tipi; yuvarlama yazılmadan derlenmez", "yaz(1.30<TL> * 0.35)", "T135"),
    ("100 lira üçe bölününce bir kuruş yiter", "Ondalıkla ya da yuvarlayarak bölen her program", "`paylaştır`: toplam hep aynı kalır", "yaz(100<TL>.paylaştır(3).toplam())", "100.00 TL"),
    ("Virgüllü yazılan ondalık iki sayı olur", "Virgül kullanan ülkelerde her dil", "uyarı ya da nokta öneren hata", "yaz(3,14)", "U022"),
)
bolum(
    "Karşılaştırma ve koşul",
    ("`if (x = 5)` atama yapar", "C, C++, JavaScript, PHP", "derlenmez", "değişken x = 1\neğer x = 5 ise\n    yaz(x)\nson", "S018"),
    ('`"1" == 1` doğru, `"1" + 1` = 11, `"5" - 2` = 3', "JavaScript, PHP", "metinle sayı karşılaştırılmaz, çıkarılmaz; `+` metne ekler", 'yaz(1 == "1")', "T056"),
    ("Boş dizi, 0 ve boş metin 'yanlış' sayılır", "Python, JavaScript, C; hangisinin sayıldığı dile göre değişir", "koşul yalnız `mantık` alır", "eğer 0 ise\n    yaz(1)\nson", "T002"),
    ("`1 < x < 3` her zaman doğru çıkar", "C, JavaScript", "derlenmez, `ve` önerilir", "sabit x = 5\nyaz(1 < x < 3)", "S019"),
    ("`x & 1 == 0` beklenmedik sırada hesaplanır", "C, Java, JavaScript", "bit işlemi karşılaştırmadan önce gelir", "yaz(6 & 1 == 0)", "doğru"),
    ("Metinler `==` ile karşılaştırılınca adresleri karşılaştırılır", "Java", "içerik karşılaştırılır", 'sabit a = "mer" + "haba"\nyaz(a == "merhaba")', "doğru"),
    ("Aynı koşul iki kez yazılır, ikinci kol ölüdür", "Kopyala yapıştır, her dil", "uyarı", "sabit x = 1\neğer x == 1 ise\n    yaz(1)\nyoksa eğer x == 1 ise\n    yaz(2)\nson", "U019"),
    ("`switch`te unutulan `break` alttaki kola düşer", "C, Java, JavaScript", "kol kendiliğinden biter", 'eşle 1\n    1 => yaz("bir")\n    2 => yaz("iki")\n    yoksa => yaz("öteki")\nson', "bir"),
    ("Yeni durum eklenir, bir `switch` unutulur", "C, Go, Java", "derlenmez, eksik durum adıyla yazılır", "çeşit R\n    K\n    M\nson\neşle K\n    K => yaz(1)\nson", "T040"),
)
bolum(
    "Değişken, dizi, harita",
    ("Boş değere erişim", "C, Java, C#, Go. Bulan kişi (Hoare, 2009) 'milyar dolarlık hata' dedi", "olmayabilen değer (`T?`) denetlenmeden kullanılamaz", "fonksiyon f() -> metin?\n    döndür yok\nson\nyaz(f().uzunluk())", "T031"),
    ("Boş olmadığı sınanan değer, araya giren çağrıda boşalır", "TypeScript denetimi geçirir, program çöker", "çağrıdan sonra yeniden sınanması istenir; hata, bilginin yitirildiği satırı gösterir", 'değişken ad: metin? = "Ece"\nfonksiyon sil()\n    ad = yok\nson\neğer ad != yok ise\n    sil()\n    yaz(ad.uzunluk())\nson', "T031"),
    ("İlk değeri verilmeyen değişken çöp taşır", "C, C++", "ilk değer zorunlu", "değişken x: tam\nyaz(x)", "S010"),
    ("Dizi sınırının dışı okunur", "C, C++. Heartbleed (2014) böyle sızdırdı", "durur", "sabit d = [1, 2, 3]\nyaz(d[3])", "panik: dizi sınırı aşıldı"),
    ("Kopya sanılan dizi aynı dizidir", "Python, JavaScript, Java, Go dilimleri", "dizi, harita, yapı değerdir", "değişken a = [1, 2]\nsabit b = a\na[0] = 9\nyaz(a, b)", "[9, 2] [1, 2]"),
    ("Varsayılan argümandaki liste çağrılar arasında birikir", "Python", "her çağrıda yenidir", "fonksiyon f(d: dizi<tam> = []) -> dizi<tam>\n    değişken k = d\n    k.ekle(1)\n    döndür k\nson\nyaz(f(), f())", "[1] [1]"),
    ("Dolaşırken silmek öğe atlatır ya da programı bozar", "Python, C++, Java", "döngü başladığı andaki diziyi dolaşır", "değişken d = [1, 2, 3]\nher x d içinde\n    d.sil(0)\nson\nyaz(d)", "[]"),
    ("Döngüde kurulan fonksiyonlar hep son değeri görür", "Python, eski JavaScript, 1.22'den önce Go", "her tur kendi değerini taşır", "değişken f: dizi<fonksiyon() -> tam> = []\nher i 0..3 içinde\n    f.ekle(fonksiyon() -> tam döndür i son)\nson\nyaz(f[0](), f[1](), f[2]())", "0 1 2"),
    ("`const` dizinin içi değişebilir", "JavaScript, Java `final`", "`sabit`in içi de sabittir", "sabit d = [1]\nd.ekle(2)", "T101"),
    ("Yanlış yazılan alan adı sessizce yeni alan açar", "Python, JavaScript, PHP", "derlenmez, yakın ad önerilir", 'yapı A\n    ad: metin\nson\ndeğişken a = A("x")\na.isim = "y"', "T030"),
    ("İçteki aynı adlı değişken dıştakini gizler, değer boşa gider", "Go `:=`, C, Java", "okunmayan değişkene uyarı", "fonksiyon f() -> tam\n    değişken x = 1\n    eğer x > 0 ise\n        değişken x = 5\n    son\n    döndür x\nson\nyaz(f())", "U017"),
    ("Haritada yinelenen anahtarın ilk değeri kaybolur", "Python, JavaScript, PHP", "derlenmez", 'yaz(["a": 1, "a": 2])', "T132"),
    ("Harita her koşuda başka sırayla dolaşılır", "Go, eski Python, C++", "ekleme sırası korunur", 'değişken h: harita<metin, tam> = [:]\nh["z"] = 1\nh["a"] = 2\nyaz(h)', '["z": 1, "a": 2]'),
    ("Sayılar metin gibi sıralanır: 1, 10, 9", "JavaScript", "sayı sayı gibi sıralanır", "değişken d = [10, 9, 1]\nd.sırala()\nyaz(d)", "[1, 9, 10]"),
)
bolum(
    "Akış ve hatalar",
    ("Hata dönüş değeri okunmaz, program bozuk sürer", "C, Go", "derlenmez; bilerek yok saymak da yazılır", 'fonksiyon f() fırlatır Hata\n    fırlat "bozuk"\nson\nf()', "T084"),
    ("Yeni değer veren yöntemin sonucu unutulur", "Python, Java, JavaScript (`s.upper()`)", "uyarı", 'değişken s = "abc"\ns.büyükHarf()\nyaz(s)', "U016"),
    ("Fazladan bir satır denetimi atlatır, altı hiç çalışmaz", "C. Apple'ın 'goto fail' açığı (2014)", "blok `son` ile kapanır; ölü satıra uyarı", "fonksiyon f() -> tam\n    döndür 1\n    yaz(2)\nson\nyaz(f())", "U018"),
    ("`else` yanlış `if`e bağlanır", "C, Java, JavaScript", "her `eğer`in `son`u vardır", "sabit a = 1\neğer a == 1 ise\n    eğer a == 2 ise\n        yaz(1)\n    son\nyoksa\n    yaz(2)\nson\nyaz(3)", "3"),
    ("`return`den sonra satır sonu değeri düşürür", "JavaScript", "derlenmez", "fonksiyon f() -> tam\n    döndür\n        5\nson\nyaz(f())", "T022"),
    ("Bir yolda değer döndürmeyen fonksiyon", "C, JavaScript, Python (`None`)", "derlenmez", "fonksiyon f(x: tam) -> tam\n    eğer x > 0 ise\n        döndür 1\n    son\nson\nyaz(f(1))", "T013"),
    ("Sonsuz özyineleme çökme ya da bellek bozulması", "C, C++", "açık iletiyle durur", "fonksiyon f(n: tam) -> tam\n    döndür f(n + 1) + 1\nson\nyaz(f(0))", "panik: yığın taşması"),
)
bolum(
    "Metin ve kaynak dosya",
    ("`I` küçülünce `i` olur, Türkçe metin bozulur", "Bütün diller; Java ve .NET'te ise bilgisayarın diline göre değişir", "Türkçe kural, her bilgisayarda aynı", 'yaz("ISPARTA".küçükHarf(), "iğdır".büyükHarf())', "ısparta İĞDIR"),
    ("Ç, Ş, İ alfabenin sonuna gider", "Bütün diller", "Türk alfabesi sırası", 'değişken d = ["Zeynep", "Çınar", "Cem", "İrem", "Işık"]\nd.sırala()\nyaz(d.birleştir(" "))', "Cem Çınar Işık İrem Zeynep"),
    ("`parseInt(\"12abc\")` 12 verir", "JavaScript, C", "hata verir", 'yaz("12abc".tam() yakala _ => -1)', "-1"),
    ("Görünmez karakter kodu başka gösterir", "Hemen her dil (CVE-2021-42574, 2021)", "derlenmez", 'yaz("a\u202eb")', "S036"),
    ("Aynı görünen yabancı harfle ikinci bir ad açılır", "JavaScript, Python, Java", "derlenmez, Latin harfi önerilir", "değişken \u0430 = 1", "S037"),
)
ACIK = """## Açık kalanlar

| Hata | Bugün | Yön |
|---|---|---|
| Bir emoji birden çok harf sayılır | `"👍🏽".uzunluk()` 2 | öneri 038: sonuç Unicode sürümüne bağlı olmasın diye böyle kalır |
"""


def sonuc(x):
    i, (_, _, _, _, kod, bek) = x
    with tempfile.TemporaryDirectory() as t:
        p = Path(t, "d.ent")
        p.write_text("".join(f"kullan standart/{m}\n" for m in ("matematik", "matris", "sayısal") if m + "." in kod) + kod + "\n")
        r = subprocess.run([ENTOBI, str(p)], capture_output=True, text=True, timeout=60, stdin=subprocess.DEVNULL)
    hepsi = r.stdout + r.stderr
    if bek.startswith("panik: "):
        ok = r.returncode == 101 and bek in hepsi
    elif len(bek) == 4 and bek[0] in "STDAU" and bek[1:].isdigit():
        ok = f"[{bek}]" in hepsi and (r.returncode == 0) == (bek[0] == "U")
    else:
        ok = r.returncode == 0 and r.stdout == bek + "\n" and not r.stderr
    return ok, f"{D[i][1]}\n  beklenen {bek}\n  çıkan ({r.returncode}) {hepsi[:300]}"


def belge():
    s = "# Öteki dillerin hatalarından dersler\n\n<!-- sinav/deney/dil_dersleri.py üretir; elle değiştirilmez. -->\n\n"
    s += f"Yaygın dillerde yaşanmış {len(D)} hata ve aynı kodun Entobi'de yaptığı. Her satırın programı koşularak denetlenir.\n"
    son = None
    for b, hata, nerede, bizde, *_ in D:
        if b != son:
            s += f"\n## {b}\n\n| Hata | Nerede | Entobi'de |\n|---|---|---|\n"
            son = b
        s += f"| {hata} | {nerede} | {bizde} |\n"
    return s + "\n" + ACIK


def main():
    with ThreadPoolExecutor(int(os.environ.get("IS", "4"))) as h:
        kotu = [m for ok, m in h.map(sonuc, enumerate(D)) if not ok]
    print("\n".join(kotu))
    print(f"{len(D)} ders, uymayan {len(kotu)}")
    if "--yalniz" in sys.argv:
        return bool(kotu)
    m = belge()
    if "--denetle" in sys.argv:
        ayni = BELGE.exists() and BELGE.read_text() == m
        print("belge aynı" if ayni else "belge FARKLI")
        return bool(kotu) or not ayni
    BELGE.write_text(m)
    return bool(kotu)


if __name__ == "__main__":
    sys.exit(main())
