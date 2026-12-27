# Öneri 030 — Temel işlevler: e^x, logaritmalar, küpkök, ters açılar

Durum: **uygulandı** (27.12.2026) · Dayanak: fizik ve mühendislikte `sin`, `cos`, `tan`, `log` tek başına yetmez; açıyı geri bulmak (yön, eğim, faz) `açı`/`arctan` ister

| Fonksiyon | Değer |
|---|---|
| `matematik.üstel(x)` | e^x |
| `matematik.log2(x)`, `matematik.log10(x)` | x ≤ 0 panik (`log` gibi) |
| `matematik.küpkök(x)` | eksi sayıda da |
| `matematik.arcsin(x)`, `arccos(x)` | \|x\| > 1 panik |
| `matematik.arctan(x)` | -π/2 … π/2 |
| `matematik.açı(x, y)` | (x, y) noktasının yönü, -π … π |
| `matematik.radyan(derece)`, `derece(radyan)` | iki parçalı çarpanla: son basamağa kadar doğru |

**Söz: gerçek değere en yakın ondalık**, her makinede aynı bit (`sin` ve ötekiler gibi). IEEE 754 bunu yalnız dört işlem ve karekökte zorunlu tutar, temel işlevlerde önerir; bu yüzden çoğu dilde sonuç, altındaki C kütüphanesinin sürümüne göre değişir.
Bu bilgisayarın C kütüphanesinde 2'nin küpkökü ve 21.441 derece çevriminin 4.769'u son basamakta yanlıştı. `küpkök`, `radyan`, `derece` için söz kanıtlı değil, sınanmıştır (600 bin ve 80 bin girdide fark yok).

**`açı(x, y)`, `atan2(y, x)` değil.** C'den miras kalan sıra terstir, hesap tablolarında ise `(x, y)`dir; karıştıran program 90 dereceden ayna görüntüsü alır ve derlenir. Nokta her yerde (x, y) yazılır; burada da öyle.
Sıfır noktasının açısı 0'dır (IEEE 754); eksi sıfır ve sonsuzlar da oradaki gibidir.

**Neden modülde.** `sin`, `cos`, `tan`, `log`, `üs`, `karekök` modülsüz kalır (öneri 026 öncesinden); yeni adlar genel ad alanını doldurmaz. `ln` eklenmedi: `log` doğal logaritmadır, ikinci ad açılmadı (K4).

**Yöntem** (`src/matematik/temel.rs`). İki aşama, `sin`deki gibi: çift ondalıkla hızlı hesap; hata payı iki komşu ondalığı ayıramıyorsa (~1/1000) 288 kesir bitli kesin karşılaştırma.
Üç ters açı tek çekirdektir: nokta en yakın π/128 adımına hazır sinüs çizelgesiyle döndürülür, kalan küçük açının serisi alınır. Kesin aşama arktanjant hesaplamaz, ortadaki m için `y cos m - x sin m > 0` mı diye sorar.

**Yapılmadı.** Hiperbolik işlevler (`üstel`den yazılabilir), gama, hata işlevi: istek gelirse.

Sınama: `matematik_bulanik.py` (MPFR'a karşı, sanal makine ve yerel), `cargo test hata_payi` (hızlı aşamanın gerçek hatası payının yarısını geçmiyor).
