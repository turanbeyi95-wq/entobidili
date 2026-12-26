// Entobi'yi sayfadan ayrı bir iş parçacığında koşturur: uzun ya da sonsuz program sayfayı dondurmaz, işçi kapatılınca durur.
// `sina.mjs` aynı dosyayı Node'da koşar.

/** Programı bir kez koşar. `yaz(kanal, baytlar)`; `is`: "calistir" ya da "denetle". Dönen: çıkış kodu. */
function kos(modul, is, kaynak, girdi, yaz) {
  let i = 0;
  let bozuk = false;
  const e = new WebAssembly.Instance(modul, {
    ortam: {
      saat: () => Date.now(),
      rastgele: () => crypto.getRandomValues(new Int32Array(1))[0],
      uyu: (ms) => {
        const son = Date.now() + ms;
        while (Date.now() < son);
      },
      oku: () => (i < girdi.length ? girdi[i++] : -1),
      yaz: (kanal, p, n) => {
        const b = new Uint8Array(e.memory.buffer, p, n).slice();
        bozuk ||= kanal === 1 && new TextDecoder().decode(b.subarray(0, 9)) === "iç hata";
        yaz(kanal, b);
      },
    },
  }).exports;
  const b = new TextEncoder().encode(kaynak);
  const p = e.ayir(b.length);
  new Uint8Array(e.memory.buffer, p, b.length).set(b);
  try {
    return e[is](p, b.length) ?? 0;
  } catch (h) {
    // Tarayıcının kendi yığını doldu ya da bellek bitti; Entobi'nin iletisi yazıldıysa o yeter.
    if (bozuk) return 101;
    const yigin = h instanceof RangeError;
    yaz(1, new TextEncoder().encode(yigin ? "panik: program tarayıcıya fazla derin iç içe\n" : "panik: tarayıcıda bellek yetmedi\n"));
    return 101;
  }
}

/** Sayfaya gönderilen en uzun çıktı (harf). */
const EN_COK = 400_000;

if (typeof importScripts === "function") {
  let modul;
  self.onmessage = async ({ data: m }) => {
    if (m.modul) {
      modul = await WebAssembly.compile(m.modul);
      postMessage({ hazir: true });
      return;
    }
    // Çıktı birleşip en çok 40 ms'de bir gider ve bir yerde kesilir: durmadan yazan program sayfayı boğmasın.
    const coz = [new TextDecoder(), new TextDecoder()];
    let bekleyen = [], son = Date.now(), boy = 0;
    const gonder = () => {
      if (bekleyen.length) postMessage({ no: m.no, cikti: bekleyen });
      bekleyen = [];
      son = Date.now();
    };
    const t = performance.now();
    const kod = kos(modul, m.is, m.kaynak, new TextEncoder().encode(m.girdi ?? ""), (kanal, b) => {
      // Panik iletisi kesilen çıktının ardından da gelir.
      if (kanal === 0 && boy > EN_COK) return;
      let x = coz[kanal].decode(b, { stream: true });
      boy += x.length;
      if (kanal === 0 && boy > EN_COK) x += "\n… çıktı çok uzun, gerisi gösterilmiyor\n";
      if (bekleyen.at(-1)?.[0] === kanal) bekleyen.at(-1)[1] += x;
      else bekleyen.push([kanal, x]);
      if (Date.now() - son > 40) gonder();
    });
    gonder();
    postMessage({ no: m.no, bitti: true, kod, sure: performance.now() - t });
  };
}
