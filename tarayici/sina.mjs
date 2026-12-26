// Tarayıcı sürümü = olağan sürüm: testler/ ve ornekler/ altındaki programlar ikisinde de koşar; çıktı, tanı ve çıkış kodu aynı olmalı.
//   node tarayici/sina.mjs <entobi.wasm> [entobi] [ad parçası]
import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const kok = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const [wasm, entobi = path.join(kok, "target/release/entobi"), desen = ""] = process.argv.slice(2);
const kos = new Function(readFileSync(path.join(kok, "tarayici/isci.js"), "utf8") + "\nreturn kos;")();
const modul = new WebAssembly.Module(readFileSync(wasm));
// Olağan sürüm de kaynağı aynı adla, boş bir klasörde görür: iletideki dosya adı tutsun, yanındaki dosya bulunmasın.
const is = mkdtempSync(path.join(tmpdir(), "entobi-tarayici-"));

// Saat ve rastgele sayı her koşuda başka; dosya, ağ ve ham bellek tarayıcıda yok.
const BASKA = /rastgele(?!Baytlar)|şimdi|sayaç|dosya|klasör|web\b|ağ[A-ZÇĞİÖŞÜ]|güvensiz|argümanlar|kullan "/;
// İç içe yüzlerce görev: her birinin yığını ayrıdır, tarayıcının 4 GB'ı yetmez. Sayfa bunu panik olarak söyler.
const SINIR = new Set(["testler/yerel/gorev_icice.ent"]);
let ayni = 0, atlanan = 0;
const farkli = [];
for (const k of ["testler", "ornekler", "sinav/gorevler"]) {
  for (const ad of readdirSync(path.join(kok, k), { recursive: true }).sort()) {
    // cekirdek/: işletim sistemsiz makinede koşar (`cekirdek_sina.py`); biri belleği bilerek bitirir.
    if (ad.startsWith("cekirdek/") || !ad.endsWith(".ent") || !ad.includes(desen)) continue;
    const kaynak = readFileSync(path.join(kok, k, ad), "utf8");
    // Açıklamalarda ve beklenen çıktıda geçen sözcük programı atlatmaz.
    if (BASKA.test(kaynak.replace(/^\s*\/\/.*$/gm, "")) || SINIR.has(`${k}/${ad}`)) {
      atlanan++;
      continue;
    }
    writeFileSync(path.join(is, "program.ent"), kaynak);
    const o = spawnSync(entobi, ["program.ent"], { cwd: is, input: "üç\n4\n", maxBuffer: 1 << 28 });
    const parca = [[], []];
    const kod = kos(modul, "calistir", kaynak, Buffer.from("üç\n4\n"), (kanal, b) => parca[kanal].push(b));
    const [cikti, tani] = parca.map((p) => Buffer.concat(p).toString());
    if (kod === o.status && cikti === o.stdout.toString() && tani === o.stderr.toString()) ayni++;
    else farkli.push([`${k}/${ad}`, o.status, kod, o.stdout + o.stderr, cikti + tani]);
  }
}
execFileSync("rm", ["-r", is]);
for (const [ad, a, b, x, y] of farkli.slice(0, 12)) {
  let i = 0;
  while (i < x.length && x[i] === y[i]) i++;
  console.log(`✗ ${ad}: çıkış ${a} ↔ ${b}\n   olağan  : ${JSON.stringify(x.slice(i, i + 160))}\n   tarayıcı: ${JSON.stringify(y.slice(i, i + 160))}`);
}
console.log(`${ayni} program aynı, ${farkli.length} farklı, ${atlanan} atlandı (dosya, ağ, saat, rastgele, bellek sınırı)`);
process.exit(farkli.length ? 1 : 0);
