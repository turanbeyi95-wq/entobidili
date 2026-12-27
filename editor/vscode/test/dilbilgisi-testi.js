#!/usr/bin/env node
// Entobi TextMate dilbilgisi testi.
//
// VS Code'un kendi renklendirme motorunu (vscode-textmate + vscode-oniguruma) kullanır; ağdan bir şey
// indirmez. Modüller, kurulu bir VS Code türevinin içinden (ya da ENTOBI_TM_MODULLER ile verilen
// node_modules klasöründen) alınır.
//
// Çalıştırma:  node editor/vscode/test/dilbilgisi-testi.js
//              ENTOBI_TM_MODULLER=/yol/node_modules node editor/vscode/test/dilbilgisi-testi.js
'use strict';
const fs = require('fs');
const path = require('path');
const os = require('os');

const KOK = path.resolve(__dirname, '..');
const DILBILGISI = path.join(KOK, 'syntaxes', 'entobi.tmLanguage.json');

function modulKlasoru() {
  const adaylar = [
    process.env.ENTOBI_TM_MODULLER,
    path.join(KOK, 'node_modules'),
    path.join(os.homedir(), '.local/share/antigravity-ide/resources/app/node_modules'),
    '/usr/lib/code/node_modules.asar.unpacked',
    '/usr/share/code/resources/app/node_modules',
    '/opt/visual-studio-code/resources/app/node_modules',
    '/usr/share/codium/resources/app/node_modules',
  ].filter(Boolean);
  for (const d of adaylar) {
    if (fs.existsSync(path.join(d, 'vscode-textmate')) && fs.existsSync(path.join(d, 'vscode-oniguruma'))) return d;
  }
  console.error('vscode-textmate ve vscode-oniguruma bulunamadı. ENTOBI_TM_MODULLER ile klasörü verin.');
  console.error('Denenen yerler:\n  ' + adaylar.join('\n  '));
  process.exit(2);
}

// Her satır: [kaynak satırı, simge metni, beklenen kapsam (scope) ya da '!' ile başlıyorsa olmaması gereken]
// Simge metni satırda birden çok geçiyorsa "metin#n" ile n. geçiş seçilir (1'den başlar).
const DENEMELER = [
  ['değişken sonuç = 0', 'değişken', 'storage.type.variable'],
  ['değişken sonuç = 0', 'sonuç', 'variable.other.declaration'],
  ['sonuç = son', 'sonuç', '!keyword'],
  ['sonuç = son', 'son#2', 'keyword.control.end'],
  ['değişkenler = 1', 'değişkenler', '!storage'],
  ['eğerli = 1', 'eğerli', '!keyword'],
  ['değil_mi = doğru', 'değil_mi', '!keyword'],
  ['x = yok', 'yok', 'constant.language.null'],
  ['x = doğru ve değil yanlış veya y', 'doğru', 'constant.language.boolean'],
  ['x = doğru ve değil yanlış veya y', 've', 'keyword.operator.logical'],
  ['x = doğru ve değil yanlış veya y', 'değil', 'keyword.operator.logical'],
  ['x = doğru ve değil yanlış veya y', 'veya', 'keyword.operator.logical'],
  ['eğer a >= 85 ise', 'eğer', 'keyword.control.conditional'],
  ['eğer a >= 85 ise', 'ise', 'keyword.control.conditional'],
  ['eğer a >= 85 ise', '>=', 'keyword.operator.comparison'],
  ['yoksa eğer a != 1 ise', 'yoksa', 'keyword.control.conditional'],
  ['döngü n < 5 iken', 'döngü', 'keyword.control.loop'],
  ['döngü n < 5 iken', 'iken', 'keyword.control.loop'],
  ['her i, x d içinde', 'her', 'keyword.control.loop'],
  ['her i, x d içinde', 'i', 'variable.other.loop'],
  ['her i, x d içinde', 'x', 'variable.other.loop'],
  ['her i, x d içinde', 'içinde', 'keyword.control.loop'],
  ['her i 0..10 içinde', '..', 'keyword.operator.range'],
  ['her i 1..=10 içinde', '..=', 'keyword.operator.range.inclusive'],
  ['her i 1..=10 içinde', '10', 'constant.numeric.integer'],
  ['dur', 'dur', 'keyword.control.loop'],
  ['durum = 1', 'durum', '!keyword'],
  ['devam', 'devam', 'keyword.control.loop'],
  ['döndür a + b', 'döndür', 'keyword.control.flow.return'],
  ['eşle öz', 'eşle', 'keyword.control.match'],
  ['eşle öz', 'öz', 'variable.language.self'],
  ['özel = 1', 'özel', '!variable.language'],
  ['dene', 'dene', 'keyword.control.exception'],
  ['yakala hata', 'yakala', 'keyword.control.exception'],
  ['yakala hata', 'hata', 'variable.parameter.exception'],
  ['fırlat "x"', 'fırlat', 'keyword.control.exception'],
  ['kullan "para"', 'kullan', 'keyword.control.import'],
  ['sabit KDV = 20', 'sabit', 'storage.type.constant'],
  ['sabit KDV = 20', 'KDV', 'variable.other.constant'],
  ['fonksiyon topla(a: tam, b: tam) -> tam', 'fonksiyon', 'storage.type.function'],
  ['fonksiyon topla(a: tam, b: tam) -> tam', 'topla', 'entity.name.function'],
  ['fonksiyon topla(a: tam, b: tam) -> tam', 'tam', 'support.type.primitive'],
  ['fonksiyon topla(a: tam, b: tam) -> tam', '->', 'keyword.operator.arrow'],
  ['fonksiyon uzunluğu(m: metin?) -> tam', 'uzunluğu', 'entity.name.function'],
  ['fonksiyon uzunluğu(m: metin?) -> tam', '?', 'keyword.operator.optional'],
  ['f = fonksiyon(x: tam) -> tam', 'fonksiyon', 'storage.type'],
  ['yapı Kedi uygula Konuşan', 'yapı', 'storage.type'],
  ['yapı Kedi uygula Konuşan', 'Kedi', 'entity.name.type'],
  ['yapı Kedi uygula Konuşan', 'uygula', 'storage.modifier.implements'],
  ['yapı Kedi uygula Konuşan', 'Konuşan', 'entity.other.inherited-class'],
  ['bitler Bayraklar: bayt', 'bitler', 'storage.type'],
  ['bitler Bayraklar: bayt', 'Bayraklar', 'entity.name.type'],
  ['    tür: 4 bit', 'bit', 'storage.type'],
  ['yapı Paket yerleşim 8', 'yerleşim', 'storage.modifier.layout'],
  ['yapı Paket yerleşim 8', 'Paket', 'entity.name.type'],
  ['açık çeşit AğHatası genişler uygula HataTürü', 'genişler', 'storage.modifier.layout'],
  ['yapı Paket yerleşim 8 uygula Konuşan', 'uygula', 'storage.modifier.implements'],
  ['    boy: büyükUçlu doğal16', 'büyükUçlu', 'storage.modifier.layout'],
  ['    boy: büyükUçlu doğal16', 'doğal16', 'support.type.primitive'],
  ['    adres: dizi<büyükUçlu doğal16, 8>', 'büyükUçlu', 'storage.modifier.layout'],
  ['çeşit Şekil', 'çeşit', 'storage.type'],
  ['çeşit Şekil', 'Şekil', 'entity.name.type'],
  ['arayüz Konuşan', 'arayüz', 'storage.type'],
  ['x: dizi<Ürün> = []', 'dizi', 'support.type.builtin'],
  ['x: dizi<Ürün> = []', 'Ürün', 'entity.name.type'],
  ['x: harita<metin, tam> = [:]', 'harita', 'support.type.builtin'],
  ['fonksiyon topla(d: dilim<tam>) -> tam', 'dilim', 'support.type.builtin'],
  ['fırlat Hata("x")', 'Hata', 'support.type.builtin'],
  ['f(güvensiz "eşlendi" bellek<doğal32>(a, 4))', 'bellek', 'support.type.builtin'],
  ['f(güvensiz "eşlendi" bellek<doğal32>(a, 4))', 'güvensiz', 'keyword.other.unsafe'],
  ['fonksiyon kur(k: aygıt<SeriKapı>)', 'aygıt', 'support.type.builtin'],
  ['güvensiz fonksiyon ham(a: doğal64)', 'güvensiz', 'keyword.other.unsafe'],
  ['durum = İptal("x")', 'İptal', 'entity.name.type'],
  ['d = Ölçü.Çok', 'Ölçü', 'entity.name.type'],
  ['d = Ölçü.Çok', 'Çok', 'entity.name.type'],
  ['Daire(r) => döndür PI * r * r', '=>', 'keyword.operator.arrow.fat'],
  ['Daire(r) => döndür PI * r * r', 'PI', 'support.constant.math'],
  ['Daire(r) => döndür PI * r * r', '*', 'keyword.operator.arithmetic'],
  ['Teslim(_) => 0', '_', 'variable.language.wildcard'],
  ['yaz(x)', 'yaz', 'support.function.builtin'],
  ['yazBitişik(x)', 'yazBitişik', 'support.function.builtin'],
  ['dosyaVarMı("a")', 'dosyaVarMı', 'support.function.builtin'],
  ['geçenSüre()', 'geçenSüre', 'support.function.builtin'],
  ['yazıcı(x)', 'yazıcı', '!support.function'],
  ['yazıcı(x)', 'yazıcı', 'entity.name.function.call'],
  ['liste.son()', 'son', 'entity.name.function.member'],
  ['liste.son()', 'son', '!keyword'],
  ['liste.her', 'her', 'variable.other.property'],
  ['m.büyükHarf()', 'büyükHarf', 'entity.name.function.member'],
  ['x.metin()', 'metin', 'entity.name.function.member'],
  ['öz.bakiye += t', 'bakiye', 'variable.other.property'],
  ['öz.bakiye += t', '+=', 'keyword.operator.assignment.compound'],
  ['x %= 2', '%=', 'keyword.operator.assignment.compound'],
  ['x = a ?? 0', '??', 'keyword.operator.null-coalescing'],
  ['x = a == b', '==', 'keyword.operator.comparison'],
  ['x = 1', '=', 'keyword.operator.assignment'],
  ['x = 1_000_000', '1_000_000', 'constant.numeric.integer'],
  ['x = 0xff', '0xff', 'constant.numeric.hex'],
  ["c >= '0' ve", "'0'", 'constant.numeric.character'],
  ["c == '\\n'", "'\\n'", 'constant.numeric.character'],
  ["c == '\"'", "'\"'", 'constant.numeric.character'],
  ['x = 0b1010', '0b1010', 'constant.numeric.binary'],
  ['x = 3.14', '3.14', 'constant.numeric.float'],
  ['x = 2.5e-3', '2.5e-3', 'constant.numeric.float'],
  ['x = 1e9', '1e9', 'constant.numeric.float'],
  ['x = x2', 'x2', 'variable.other.readwrite'],
  ['x = 12abc', '12abc', 'invalid.illegal'],
  ['// yorum eğer son', 'eğer', 'comment.line.double-slash'],
  ['a /* b /* c */ son */ d', 'son', 'comment.block'],
  ['a /* b /* c */ son */ d', 'd', '!comment'],
  ['yaz("a {x} b")', 'a ', 'string.quoted.double'],
  ['yaz("a {x} b")', '{', 'punctuation.section.interpolation.begin'],
  ['yaz("a {x} b")', 'x', 'meta.interpolation'],
  ['yaz("a {x} b")', 'x', 'variable.other.readwrite'],
  ['yaz("a {x} b")', ' b', 'string.quoted.double'],
  ['yaz("a {x} b")', ' b', '!meta.interpolation'],
  ['yaz("{"iç {3 * 3}"} son")', '3#2', 'constant.numeric'],
  ['yaz("{"iç {3 * 3}"} son")', ' son', 'string.quoted.double'],
  ['yaz("{"iç {3 * 3}"} son")', ' son', '!keyword'],
  ['yaz("{["a": 1]["a"]} z")', ' z', '!meta.interpolation'],
  ['yaz("{f({1})} z")', ' z', '!meta.interpolation'],
  ['yaz("{eğer}")', 'eğer', 'keyword.control.conditional'],
  ['yaz("\\n \\t \\r \\0 \\\\ \\" \\{ \\}")', '\\n', 'constant.character.escape'],
  ['yaz("\\n \\t \\r \\0 \\\\ \\" \\{ \\}")', '\\"', 'constant.character.escape'],
  ['yaz("\\n \\t \\r \\0 \\\\ \\" \\{ \\}")', '\\{', 'constant.character.escape'],
  ['yaz("\\{ x \\}")', ' x ', '!meta.interpolation'],
  ['yaz("\\u{00E7}")', '\\u{00E7}', 'constant.character.escape.unicode'],
  ['yaz("\\q")', '\\q', 'invalid.illegal.escape'],
  ['a; b', ';', 'punctuation.terminator.statement'],
];

function kapsamBul(satirTokenlari, satir, metin) {
  let [aranan, kac] = metin.includes('#') && /#\d+$/.test(metin) ? metin.split(/#(?=\d+$)/) : [metin, '1'];
  kac = Number(kac);
  let konum = -1;
  for (let i = 0; i < kac; i++) {
    konum = satir.indexOf(aranan, konum + 1);
    if (konum < 0) return null;
  }
  // Aranan metnin başladığı simge (token) ve kapladığı simgeler.
  const kapsananlar = satirTokenlari.filter((t) => t.startIndex < konum + aranan.length && t.endIndex > konum);
  return kapsananlar;
}

async function main() {
  const D = modulKlasoru();
  const vsctm = require(path.join(D, 'vscode-textmate'));
  const onig = require(path.join(D, 'vscode-oniguruma'));
  const wasm = fs.readFileSync(path.join(D, 'vscode-oniguruma', 'release', 'onig.wasm'));
  await onig.loadWASM(wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength));

  const ham = fs.readFileSync(DILBILGISI, 'utf8');
  const dilbilgisi = JSON.parse(ham);
  let hata = 0;

  // 1) Her düzenli ifade Oniguruma'da derlenmeli.
  let ifadeSayisi = 0;
  (function gez(o, yol) {
    if (Array.isArray(o)) return o.forEach((x, i) => gez(x, `${yol}[${i}]`));
    if (o && typeof o === 'object') {
      for (const [k, v] of Object.entries(o)) {
        if ((k === 'match' || k === 'begin' || k === 'end') && typeof v === 'string') {
          ifadeSayisi++;
          try {
            const s = new onig.OnigScanner([v]);
            s.dispose && s.dispose();
          } catch (e) {
            hata++;
            console.error(`DERLENMEDİ ${yol}.${k}: ${v}\n  ${e.message}`);
          }
        } else gez(v, `${yol}.${k}`);
      }
    }
  })(dilbilgisi, '$');

  const kayit = new vsctm.Registry({
    onigLib: Promise.resolve({ createOnigScanner: (p) => new onig.OnigScanner(p), createOnigString: (s) => new onig.OnigString(s) }),
    loadGrammar: async (scope) => (scope === 'source.entobi' ? vsctm.parseRawGrammar(ham, DILBILGISI) : null),
  });
  const g = await kayit.loadGrammar('source.entobi');

  // 2) Tek satırlık denemeler.
  let gecen = 0;
  for (const [satir, metin, beklenen] of DENEMELER) {
    const { tokens } = g.tokenizeLine(satir, vsctm.INITIAL);
    const ts = kapsamBul(tokens, satir, metin);
    const olumsuz = beklenen.startsWith('!');
    const kapsam = olumsuz ? beklenen.slice(1) : beklenen;
    let tamam;
    let gorulen = '';
    if (!ts || ts.length === 0) {
      tamam = false;
      gorulen = '(metin satırda yok)';
    } else {
      const var_mi = ts.map((t) => t.scopes.some((s) => s.startsWith(kapsam)));
      tamam = olumsuz ? var_mi.every((x) => !x) : var_mi.every((x) => x);
      gorulen = ts.map((t) => `[${satir.slice(t.startIndex, t.endIndex)}] ${t.scopes.slice(1).join(' ')}`).join(' | ');
    }
    if (tamam) gecen++;
    else {
      hata++;
      console.error(`BAŞARISIZ: ${JSON.stringify(satir)}  '${metin}'  beklenen: ${beklenen}\n   görülen: ${gorulen}`);
    }
  }

  // 3) Örnek dosya: çok satırlı durumlar (iç içe yorum, çok satırlı metin) ve geçersiz simge olmaması.
  const ornek = fs.readFileSync(path.join(KOK, 'ornek.ent'), 'utf8').split('\n');
  let durum = vsctm.INITIAL;
  const satirKapsami = [];
  ornek.forEach((satir, i) => {
    const r = g.tokenizeLine(satir, durum);
    durum = r.ruleStack;
    satirKapsami.push(r.tokens);
    for (const t of r.tokens) {
      if (t.scopes.some((s) => s.startsWith('invalid'))) {
        hata++;
        console.error(`ornek.ent:${i + 1}: beklenmeyen geçersiz simge '${satir.slice(t.startIndex, t.endIndex)}'`);
      }
    }
  });
  const satirSonKapsam = (no) => satirKapsami[no - 1].at(-1).scopes; // 1 tabanlı
  const coklu = [
    [4, 'comment.block', 'iç içe yorumdan sonra 4. satır hâlâ yorum olmalı'],
    [ornek.findIndex((s) => s.startsWith('yazBitişik(')) + 1, 'string.quoted.double', 'çok satırlı metin sürmeli'],
  ];
  for (const [no, kapsam, aciklama] of coklu) {
    if (satirSonKapsam(no).some((s) => s.startsWith(kapsam))) gecen++;
    else {
      hata++;
      console.error(`BAŞARISIZ (ornek.ent:${no}): ${aciklama}; görülen ${satirSonKapsam(no).join(' ')}`);
    }
  }
  // Yorum kapandıktan sonraki ilk kod satırı yorum olmamalı.
  const ilkKod = ornek.findIndex((s) => s.startsWith('sabit')) + 1;
  if (satirKapsami[ilkKod - 1].some((t) => t.scopes.some((s) => s.startsWith('comment')))) {
    hata++;
    console.error(`BAŞARISIZ (ornek.ent:${ilkKod}): iç içe yorum erken ya da geç kapandı`);
  } else gecen++;

  const toplam = DENEMELER.length + coklu.length + 1;
  console.log(`${ifadeSayisi} düzenli ifade Oniguruma ile derlendi; ${gecen}/${toplam} deneme geçti; ${ornek.length} satırlık ornek.ent işlendi.`);
  if (hata) {
    console.error(`${hata} hata`);
    process.exit(1);
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
