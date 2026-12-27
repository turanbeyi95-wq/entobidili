# Öneri 035 — `standart/sayısal`: kök, integral, diferansiyel denklem

Durum: **uygulandı** (27.12.2026) · Dayanak: fizik ve mühendislikte formülle çözülemeyen her hesabın üç temel işi

```entobi
kullan standart/sayısal

yaz(dene sayısal.kök((x) => x * x - 2.0, 0.0, 2.0))                  // karekök 2
yaz(dene sayısal.integral((x) => sin(x), 0.0, PI))                   // 2
sabit y = dene sayısal.difDenklem((t, y) => [y[1], -y[0]], [1.0, 0.0], [0.0, 1.0, 2.0])   // yay: konum, hız
```

## Başka araçların hataları ve buradaki karşılığı

| Yanlış | Orada | Burada |
|---|---|---|
| Dar tepe kaçar; sonuç 0, hata tahmini de 0 | SciPy `quad`: ortası 100'de olan çan eğrisinin -∞ … ∞ integrali 0 (2017 kullanıcı bildirimi) | Baştan sık ve katlanan aralıklarla bakılır; görülebilen en dar tepe belgede yazılı |
| Yakınsamayan integrale sayı verilir | Uyarı yazılır, sayı yine döner | `Yakınsamadı` hatası |
| Kutup kök sanılır | İşaret değişimine bakan yöntemler `1/x`te 0'a gider | `Kutup` hatası |
| Diferansiyel denklemde hassasiyet 3 basamak | SciPy `solve_ivp`: `rtol` 1e-3; sınır her adım içindir, sonuç için değil | Hassasiyet sonuç içindir, 1e-8; iki ayrı incelikte çözülüp karşılaştırılır |
| Düzensiz (kaotik) sistemde uzun süre sonrası rastgeledir ama sayı verilir | Bütün araçlar | İki çözüm ayrılınca `Güvenilmez(t)` hatası |

Kaynak: SciPy belgeleri (`quad`, `solve_ivp`), scipy-user listesi Ekim 2017; Chandrupatla 1997; Piessens ve ark. 1983 (QUADPACK); Dormand ve Prince 1980; Hairer, Nørsett, Wanner 1993.

## Sözler

1. **`kök(f, a, b)`:** `f(a)` ile `f(b)`nin işareti ayrıysa verilen `x` için ya `f(x) = 0`dır ya `f`, `x` ile bitişiğindeki ondalık arasında işaret değiştirir. Daha doğrusu ondalık sayıyla yazılamaz. İşaret değişimine götüren
   aralık her üç adımda en az yarılanır (sayıların sırasına göre), bu yüzden en çok 200 adımdır (ölçülen en çok 83). İki uçta da değer başlangıçtakinden büyükse kök değil `Kutup`.
2. **`integral(f, a, b)`:** hata en çok `hassasiyet × ∫|f|` (olağan 1e-10). Uçlar `±sayısal.sonsuz()` olabilir. 15 noktalı Gauss-Kronrod, hatası büyük parçalar bölünerek; hata üç ayrı ölçünün büyüğünün on katı sayılır: iki kuralın farkı; bütünün, yarılarının toplamından farkı; iç sınırda fonksiyonun değeri ile parçanın eğrisinin oraya uzatılmışının farkı.
   Hiçbir yöntem yalnız noktalara bakarak her tepeyi göremez: sonlu aralıkta genişliği aralığın 2000'de birinden, sonsuz aralıkta başlangıca uzaklığının 500'de birinden dar tepe kaçabilir. Yeri biliniyorsa aralık orada bölünür.
3. **`difDenklem(f, y0, zamanlar)`:** her istenen anda çözüm. Hassasiyet (olağan 1e-8), her bileşenin yol boyunca en büyük değerine göredir. Aynı denklem iki incelikte çözülür; fark hassasiyeti aşıyorsa ikisi de inceltilir, yine
   aşıyorsa hata. Dormand-Prince 5(4), adım boyu kendiliğinden.

## Denetim

`sinav/deney/sayisal_bulanik.py`: kapalı biçimi bilinen aileler, 9 bin vakada 0 fark. İlk iki sürümde kusur buldu: yalnız iki kuralın farkına bakan sürüm sıçrayan fonksiyonda 1e-5 hatayı "0" sandı (iki kural rastlantıyla aynı sayıyı
verdi); yarıların toplamı da eklenince sıçrama bir sınıra çok yakınken yine kaçtı (%3); üçüncü ölçü bunu kapattı. `sayisal_katsayi.py` noktaları, ağırlıkları tanımından 60 basamakla hesaplar, Dormand-Prince'in 5. ve 4. derece
koşullarını kesin kesirlerle denetler. En dar tepe ölçüldü (1500'er rastgele yer): sonlu aralıkta 1/8000, sonsuz aralıkta 1/4000 genişliğe kadar kaçan yok; söz bunun gerisinde tutuldu.
Sınır: asıl uçlara aralığın 30 binde birinden yakın bir sıçrama görülmez (fonksiyon uçta tanımsız olabildiği için oraya bakılmaz).

Testlerin gücü (`bilincli_hata.py sayisal`, 60 bilinçli hata): ilk ölçümde 37, eklenen testlerle 41 yakalandı. Kalan 19'u okundu: yalnız adım sayısını etkileyen ya da eşiği kıpırdatan değişiklikler; sonucun hassasiyeti sözün içinde kalıyor.

## Yapılmadı

- Sonuçla birlikte hata tahmini döndürmek: okunmaz. Hata sınırı sözdür, tutmazsa fırlatılır.
- Katı denklemler için örtük yöntem: açık yöntem doğru ama yavaş çözer; adım sınırı aşılırsa hata.
- Çok değişkenli kök, en küçükleme: ayrı öneri.
