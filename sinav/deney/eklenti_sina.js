// VS Code eklentisinin sınaması: `vscode` modülünün taklidiyle eklenti gerçek `entobi sunucu`ya bağlanır.
// Kullanım: ENTOBI=<ikili> node sinav/deney/eklenti_sina.js
'use strict';
const assert = require('assert');
const Module = require('module');
const path = require('path');

const kok = path.resolve(__dirname, '../..');
const olaylar = {};
const saglayan = {};
const uyari = [];
const kayit = (ad) => (secici, p) => ((saglayan[ad] = p), { dispose() {} });
const olay = (ad) => (f) => ((olaylar[ad] = f), { dispose() {} });
class Konum { constructor(l, c) { this.line = l; this.character = c; } }
class Aralik { constructor(a, b, c, d) { this.start = new Konum(a, b); this.end = new Konum(c, d); } }
class Adres { constructor(s) { this.s = s; this.scheme = s.split(':')[0]; } toString() { return this.s; } static parse(s) { return new Adres(s); } }
const yalin = (...alan) => class { constructor(...a) { alan.forEach((n, i) => (this[n] = a[i])); } };
const tanilar = new Map();
let bekle = [];
const ayar = { yol: process.env.ENTOBI || path.join(kok, 'target/release/entobi'), anlıkDenetim: true };
const taklit = {
  Range: Aralik,
  Location: yalin('uri', 'range'),
  Uri: Adres,
  TextEdit: { replace: (range, newText) => ({ range, newText }) },
  MarkdownString: yalin('value'),
  WorkspaceEdit: class { constructor() { this.m = new Map(); } set(u, d) { this.m.set(u.toString(), d); } },
  Diagnostic: yalin('range', 'message', 'severity'),
  DiagnosticSeverity: { Error: 0, Warning: 1 },
  DiagnosticRelatedInformation: yalin('location', 'message'),
  CompletionItem: yalin('label', 'kind'),
  DocumentSymbol: yalin('name', 'detail', 'kind', 'range', 'selectionRange'),
  Hover: yalin('contents', 'range'),
  SignatureHelp: class {},
  SignatureInformation: yalin('label', 'documentation'),
  ParameterInformation: yalin('label'),
  CodeAction: yalin('title', 'kind'),
  CodeActionKind: { QuickFix: 'quickfix' },
  window: { showWarningMessage: (m) => uyari.push(m), createTerminal() {} },
  commands: { registerCommand: () => ({ dispose() {} }) },
  workspace: {
    textDocuments: [],
    getConfiguration: () => ({ get: (k) => ayar[k] }),
    onDidOpenTextDocument: olay('ac'),
    onDidCloseTextDocument: olay('kapat'),
    onDidChangeTextDocument: olay('degis'),
    onDidSaveTextDocument: olay('kaydet'),
  },
  languages: {
    createDiagnosticCollection: () => ({
      set(u, d) { tanilar.set(u.toString(), d); bekle.splice(0).forEach((f) => f(d)); },
      clear() { tanilar.clear(); },
      dispose() {},
    }),
    registerCompletionItemProvider: kayit('tamamla'),
    registerHoverProvider: kayit('bilgi'),
    registerSignatureHelpProvider: kayit('imza'),
    registerDefinitionProvider: kayit('tanim'),
    registerReferenceProvider: kayit('kullanim'),
    registerRenameProvider: kayit('ad'),
    registerDocumentSymbolProvider: kayit('liste'),
    registerDocumentFormattingEditProvider: kayit('bicim'),
    registerCodeActionsProvider: kayit('duzelt'),
  },
};
const asil = Module._load;
Module._load = (ad, ...a) => (ad === 'vscode' ? taklit : asil(ad, ...a));

const belge = (metin) => ({ languageId: 'entobi', uri: new Adres('file:///yok/ana.ent'), version: 1, metin, getText() { return this.metin; } });
const tani = () => new Promise((f) => bekle.push(f));

(async () => {
  const cp = require('child_process');
  const surecler = [];
  const spawn = cp.spawn;
  cp.spawn = (...a) => { const p = spawn(...a); surecler.push(p); return p; };
  const eklenti = require(path.join(kok, 'editor/vscode/extension.js'));
  const b = belge('// Toplar.\nfonksiyon topla(a: tam, b: tam) -> tam\n    döndür a + b\nson\nyaz(topla(1, 2))\n');
  taklit.workspace.textDocuments = [b];
  const baglam = { subscriptions: [] };
  let t = tani();
  eklenti.activate(baglam);
  assert.deepStrictEqual(await t, []);
  const k = new Konum(4, 6);
  assert.match((await saglayan.bilgi.provideHover(b, k)).contents.value, /topla\(a: tam, b: tam\) -> tam[^]*Toplar\./);
  assert.strictEqual((await saglayan.tanim.provideDefinition(b, k)).range.start.line, 1);
  assert.strictEqual((await saglayan.kullanim.provideReferences(b, k, { includeDeclaration: false })).length, 1);
  assert.strictEqual((await saglayan.liste.provideDocumentSymbols(b))[0].name, 'topla');
  assert.strictEqual((await saglayan.ad.prepareRename(b, k)).end.character, 9);
  assert.strictEqual([...(await saglayan.ad.provideRenameEdits(b, k, 'ekle')).m.values()][0].length, 2);
  await assert.rejects(saglayan.ad.provideRenameEdits(b, new Konum(4, 1), 'ekle'), /Entobi'nin kendisinin/);
  assert.strictEqual((await saglayan.imza.provideSignatureHelp(b, new Konum(4, 13))).activeParameter, 1);
  // Değişiklik zamanlayıcıda beklerken gelen istek yeni metni görür.
  b.metin += 'değişken m = "a"\nyaz(m.b';
  olaylar.degis({ document: b });
  const o = await saglayan.tamamla.provideCompletionItems(b, new Konum(6, 7));
  const buyuk = o.find((x) => x.label === 'büyükHarf');
  assert.ok(buyuk.kind === 1 && buyuk.insertText === 'büyükHarf' && /Türkçe/.test(buyuk.documentation.value));
  // Tanı ve tek tıkla düzeltme.
  t = tani();
  b.metin = 'yaz( 1 )\nkullan "json"\n';
  olaylar.degis({ document: b });
  let d = await t;
  while (!d.some((x) => x.duzeltme)) d = await tani();
  const f = saglayan.duzelt.provideCodeActions(b, null, { diagnostics: d })[0];
  assert.strictEqual(f.title, 'Düzelt: standart/json');
  assert.strictEqual((await saglayan.bicim.provideDocumentFormattingEdits(b))[0].newText.split('\n')[0], 'yaz(1)');
  // Ölen sunucu yeniden açılır, belge yeniden bildirilir.
  t = tani();
  surecler[0].kill('SIGKILL');
  assert.ok((await t).length > 0 && surecler.length === 2 && uyari.length === 0);
  baglam.subscriptions.forEach((x) => x.dispose());
  // Derleyici yoksa neden söylenir.
  ayar.yol = '/yok/entobi';
  eklenti.activate({ subscriptions: [] });
  assert.strictEqual(await saglayan.bilgi.provideHover(b, k), null);
  assert.match(uyari[0], /çalıştırılamadı/);
  console.log('eklenti: geçti');
  process.exit(0);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
setTimeout(() => { console.error('eklenti: 20 saniyede bitmedi'); process.exit(1); }, 20000).unref();
