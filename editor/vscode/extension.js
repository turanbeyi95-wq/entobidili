// Entobi VS Code eklentisi: derleyicinin dil sunucusuyla (`entobi sunucu`) konuşur; npm bağımlılığı yoktur.
// Hatalar ve düzeltmeleri, ad tamamlama, bilgi, imza, tanıma gitme, ad değiştirme ve biçimleme sunucudan gelir.
'use strict';
const vscode = require('vscode');
const cp = require('child_process');

const yol = () => vscode.workspace.getConfiguration('entobi').get('yol') || 'entobi';

/** Sunucu süreci ve ileti akışı. */
class Sunucu {
  constructor(bildirim, koptu) {
    this.bildirim = bildirim;
    this.koptu = koptu;
    this.sira = 0;
    this.bekleyen = new Map();
    this.tampon = Buffer.alloc(0);
    this.surec = cp.spawn(yol(), ['sunucu']);
    this.surec.stdout.on('data', (d) => this.oku(d));
    this.surec.stdin.on('error', () => {});
    this.surec.on('error', (e) => this.bitti(e));
    this.surec.on('close', (kod) => this.bitti(new Error(`çıkış kodu ${kod}`)));
  }

  bitti(neden) {
    if (this.kapandi) return;
    this.kapandi = true;
    for (const { olmaz } of this.bekleyen.values()) olmaz(neden);
    this.bekleyen.clear();
    this.koptu(neden);
  }

  yolla(ileti) {
    if (this.kapandi) return;
    const b = Buffer.from(JSON.stringify({ jsonrpc: '2.0', ...ileti }), 'utf8');
    this.surec.stdin.write(`Content-Length: ${b.length}\r\n\r\n`);
    this.surec.stdin.write(b);
  }

  bildir(method, params) {
    this.yolla({ method, params });
  }

  /** `iptal`: düzenleyicinin vazgeçme işareti. */
  iste(method, params, iptal) {
    if (this.kapandi) return Promise.reject(new Error('sunucu kapalı'));
    const id = ++this.sira;
    return new Promise((olur, olmaz) => {
      this.bekleyen.set(id, { olur, olmaz });
      if (iptal) iptal.onCancellationRequested(() => this.bildir('$/cancelRequest', { id }));
      this.yolla({ id, method, params });
    });
  }

  oku(parca) {
    this.tampon = Buffer.concat([this.tampon, parca]);
    for (;;) {
      const bas = this.tampon.indexOf('\r\n\r\n');
      if (bas < 0) return;
      const boy = Number(/content-length:\s*(\d+)/i.exec(this.tampon.toString('latin1', 0, bas))[1]);
      if (this.tampon.length < bas + 4 + boy) return;
      const m = JSON.parse(this.tampon.toString('utf8', bas + 4, bas + 4 + boy));
      this.tampon = this.tampon.subarray(bas + 4 + boy);
      if (m.method) {
        this.bildirim(m.method, m.params);
      } else if (this.bekleyen.has(m.id)) {
        const { olur, olmaz } = this.bekleyen.get(m.id);
        this.bekleyen.delete(m.id);
        if (m.error) olmaz(new Error(m.error.message));
        else olur(m.result);
      }
    }
  }
}

// ---- Protokolün biçimleri ile VS Code'unkiler arasında ----

const aralik = (r) => new vscode.Range(r.start.line, r.start.character, r.end.line, r.end.character);
const yeri = (k) => new vscode.Location(vscode.Uri.parse(k.uri), aralik(k.range));
const duzen = (d) => vscode.TextEdit.replace(aralik(d.range), d.newText);
const isaretli = (m) => new vscode.MarkdownString(m.value);

function degisiklikler(sonuc) {
  const d = new vscode.WorkspaceEdit();
  for (const [uri, liste] of Object.entries((sonuc && sonuc.changes) || {})) d.set(vscode.Uri.parse(uri), liste.map(duzen));
  return d;
}

function tani(d) {
  const t = new vscode.Diagnostic(aralik(d.range), d.message, d.severity === 2 ? vscode.DiagnosticSeverity.Warning : vscode.DiagnosticSeverity.Error);
  t.code = d.code;
  t.source = d.source;
  t.relatedInformation = (d.relatedInformation || []).map((r) => new vscode.DiagnosticRelatedInformation(yeri(r.location), r.message));
  t.duzeltme = d.data;
  return t;
}

function oneri(o) {
  // Protokolde türler birden, VS Code'da sıfırdan başlar.
  const x = new vscode.CompletionItem(o.label, o.kind - 1);
  x.detail = o.detail;
  if (o.documentation) x.documentation = isaretli(o.documentation);
  x.sortText = o.sortText;
  x.range = aralik(o.textEdit.range);
  x.insertText = o.textEdit.newText;
  // `yok` olabilen değerde nokta `?.` olur; süzgeç yazılan ada bakar.
  x.additionalTextEdits = (o.additionalTextEdits || []).map(duzen);
  return x;
}

function simge(s) {
  const x = new vscode.DocumentSymbol(s.name, '', s.kind - 1, aralik(s.range), aralik(s.selectionRange));
  x.children = s.children.map(simge);
  return x;
}

function activate(baglam) {
  const koleksiyon = vscode.languages.createDiagnosticCollection('entobi');
  let sunucu = null;
  let acilis = Promise.resolve(false);
  const cokme = [];
  const zamanlayici = new Map();

  const bizim = (b) => b.languageId === 'entobi' && b.uri.scheme === 'file';
  const kimlik = (b) => ({ textDocument: { uri: b.uri.toString() } });
  const ac = (b) => bizim(b) && sunucu.bildir('textDocument/didOpen', { textDocument: { ...kimlik(b).textDocument, languageId: 'entobi', version: b.version, text: b.getText() } });

  function baslat() {
    const bu = new Sunucu(
      (method, p) => {
        if (method === 'textDocument/publishDiagnostics') koleksiyon.set(vscode.Uri.parse(p.uri), p.diagnostics.map(tani));
      },
      (neden) => {
        if (sunucu !== bu) return;
        sunucu = null;
        koleksiyon.clear();
        // Bir kez kapanan sunucu yeniden açılır; üst üste kapanıyorsa neden söylenir.
        cokme.push(Date.now());
        if (bu.hazir && cokme.filter((t) => Date.now() - t < 60000).length < 4) return baslat();
        const eski = /çıkış kodu/.test(neden.message) && !bu.hazir;
        vscode.window.showWarningMessage(
          eski
            ? `Entobi derleyiciniz bu eklentiden eski görünüyor ('entobi sunucu' başlamadı). Derleyiciyi güncelleyin.`
            : `Entobi derleyicisi çalıştırılamadı (${neden.message}). Ayarlardan 'entobi.yol' değerini derleyicinin tam yoluna ayarlayın.`
        );
      }
    );
    sunucu = bu;
    acilis = bu.iste('initialize', { processId: process.pid, rootUri: null, capabilities: {} }).then(
      () => {
        bu.hazir = true;
        bu.bildir('initialized', {});
        vscode.workspace.textDocuments.forEach(ac);
        return true;
      },
      () => false
    );
  }

  /** Bekleyen değişiklik sunucuya gitmeden istek yollanmaz: yer, sunucunun metnine göre anlamlıdır. */
  function guncelle(b) {
    const k = b.uri.toString();
    if (!zamanlayici.has(k)) return;
    clearTimeout(zamanlayici.get(k));
    zamanlayici.delete(k);
    if (sunucu) sunucu.bildir('textDocument/didChange', { textDocument: { uri: k, version: b.version }, contentChanges: [{ text: b.getText() }] });
  }

  async function sor(method, belge, ek, iptal) {
    if (!(await acilis) || !sunucu) return null;
    guncelle(belge);
    return sunucu.iste(method, { ...kimlik(belge), ...ek }, iptal);
  }
  /** Yanıt gelmezse (vazgeçildi, sunucu yenileniyor) düzenleyiciye sessizce boş döner. */
  const sessiz = (method, belge, ek, iptal) => sor(method, belge, ek, iptal).catch(() => null);
  const yer = (k) => ({ position: { line: k.line, character: k.character } });

  baslat();
  const dil = { language: 'entobi', scheme: 'file' };
  const v = vscode.languages;
  baglam.subscriptions.push(
    koleksiyon,
    { dispose: () => { const s = sunucu; sunucu = null; if (s) s.surec.kill(); } },
    vscode.workspace.onDidOpenTextDocument((b) => acilis.then((t) => t && sunucu && ac(b))),
    vscode.workspace.onDidCloseTextDocument((b) => {
      zamanlayici.delete(b.uri.toString());
      if (bizim(b) && sunucu) sunucu.bildir('textDocument/didClose', kimlik(b));
    }),
    vscode.workspace.onDidChangeTextDocument(({ document: b }) => {
      if (!bizim(b)) return;
      const k = b.uri.toString();
      clearTimeout(zamanlayici.get(k));
      // Kapalıysa değişiklik kaydedince (ya da bir istekten önce) gider.
      const anlik = vscode.workspace.getConfiguration('entobi').get('anlıkDenetim');
      zamanlayici.set(k, anlik ? setTimeout(() => guncelle(b), 200) : undefined);
    }),
    vscode.workspace.onDidSaveTextDocument((b) => {
      if (!bizim(b)) return;
      guncelle(b);
      if (sunucu) sunucu.bildir('textDocument/didSave', kimlik(b));
    }),
    v.registerCompletionItemProvider(
      dil,
      { provideCompletionItems: async (b, k, iptal) => ((await sessiz('textDocument/completion', b, yer(k), iptal)) || { items: [] }).items.map(oneri) },
      '.',
      '/'
    ),
    v.registerHoverProvider(dil, {
      async provideHover(b, k, iptal) {
        const s = await sessiz('textDocument/hover', b, yer(k), iptal);
        return s && new vscode.Hover(isaretli(s.contents), aralik(s.range));
      },
    }),
    v.registerSignatureHelpProvider(
      dil,
      {
        async provideSignatureHelp(b, k, iptal) {
          const s = await sessiz('textDocument/signatureHelp', b, yer(k), iptal);
          if (!s) return null;
          const h = new vscode.SignatureHelp();
          h.signatures = s.signatures.map((i) => {
            const x = new vscode.SignatureInformation(i.label, isaretli(i.documentation));
            x.parameters = i.parameters.map((p) => new vscode.ParameterInformation(p.label));
            return x;
          });
          h.activeSignature = s.activeSignature;
          h.activeParameter = s.activeParameter;
          return h;
        },
      },
      '(',
      ','
    ),
    v.registerDefinitionProvider(dil, {
      async provideDefinition(b, k, iptal) {
        const s = await sessiz('textDocument/definition', b, yer(k), iptal);
        return s && yeri(s);
      },
    }),
    v.registerReferenceProvider(dil, {
      provideReferences: async (b, k, c, iptal) =>
        ((await sessiz('textDocument/references', b, { ...yer(k), context: { includeDeclaration: c.includeDeclaration } }, iptal)) || []).map(yeri),
    }),
    // Reddin nedeni kullanıcıya gösterilir; bu yüzden sessiz değil.
    v.registerRenameProvider(dil, {
      prepareRename: async (b, k, iptal) => aralik(await sor('textDocument/prepareRename', b, yer(k), iptal)),
      provideRenameEdits: async (b, k, ad, iptal) => degisiklikler(await sor('textDocument/rename', b, { ...yer(k), newName: ad }, iptal)),
    }),
    v.registerDocumentSymbolProvider(dil, {
      provideDocumentSymbols: async (b, iptal) => ((await sessiz('textDocument/documentSymbol', b, {}, iptal)) || []).map(simge),
    }),
    v.registerDocumentFormattingEditProvider(dil, {
      provideDocumentFormattingEdits: async (b, _, iptal) => ((await sessiz('textDocument/formatting', b, {}, iptal)) || []).map(duzen),
    }),
    v.registerCodeActionsProvider(
      dil,
      {
        provideCodeActions(b, _, c) {
          const out = [];
          for (const t of c.diagnostics) {
            if (!t.duzeltme) continue;
            const metin = t.duzeltme.length === 1 ? t.duzeltme[0].newText.trim() : null;
            const x = new vscode.CodeAction(metin === null ? 'Düzelt' : metin ? `Düzelt: ${metin}` : 'Sil', vscode.CodeActionKind.QuickFix);
            x.edit = new vscode.WorkspaceEdit();
            x.edit.set(b.uri, t.duzeltme.map(duzen));
            x.diagnostics = [t];
            x.isPreferred = true;
            out.push(x);
          }
          return out;
        },
      },
      { providedCodeActionKinds: [vscode.CodeActionKind.QuickFix] }
    ),
    vscode.commands.registerCommand('entobi.calistir', async () => {
      const ed = vscode.window.activeTextEditor;
      if (!ed || ed.document.languageId !== 'entobi') return;
      await ed.document.save();
      const t = vscode.window.createTerminal('Entobi');
      t.show();
      t.sendText(`"${yol()}" "${ed.document.fileName}"`);
    })
  );
}

function deactivate() {}

module.exports = { activate, deactivate };
