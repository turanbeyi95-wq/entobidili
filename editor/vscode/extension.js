// Entobi VS Code eklentisi: anlık Türkçe hata gösterimi ve biçimlendirme.
// Derleyici `entobi denetle --json --stdin <dosya>` ile çağrılır; npm bağımlılığı yoktur.
'use strict';
const vscode = require('vscode');
const cp = require('child_process');

let uyarildi = false;

function yol() {
  return vscode.workspace.getConfiguration('entobi').get('yol') || 'entobi';
}

function calistir(args, girdi, bitti) {
  let cikti = '';
  let p;
  try {
    p = cp.spawn(yol(), args);
  } catch (e) {
    return bitti(null, e);
  }
  p.stdout.on('data', (d) => (cikti += d));
  p.on('error', (e) => bitti(null, e));
  p.on('close', (kod) => bitti(cikti, null, kod));
  if (girdi !== undefined) p.stdin.end(girdi);
}

function derleyiciBulunamadi(e) {
  if (uyarildi) return;
  uyarildi = true;
  vscode.window.showWarningMessage(
    `Entobi derleyicisi çalıştırılamadı (${e.message}). Ayarlardan 'entobi.yol' değerini derleyicinin tam yoluna ayarlayın.`
  );
}

function denetle(belge, koleksiyon) {
  if (belge.languageId !== 'entobi' || belge.uri.scheme !== 'file') return;
  calistir(['denetle', '--json', '--stdin', belge.fileName], belge.getText(), (cikti, hata) => {
    if (hata) return derleyiciBulunamadi(hata);
    const tani = [];
    for (const satir of (cikti || '').split('\n')) {
      if (!satir.trim()) continue;
      let j;
      try {
        j = JSON.parse(satir);
      } catch (_) {
        continue;
      }
      let mesaj = j.mesaj;
      if (j.etiket) mesaj += ' — ' + j.etiket;
      for (const n of j.notlar || []) mesaj += '\nnot: ' + n;
      if (j.oneri) mesaj += '\nöneri: ' + j.oneri;
      // Başka dosyadaki (kullan ile alınan) hata bu dosyada ilk satıra işaretlenir.
      const buDosya = j.dosya === belge.fileName;
      const aralik = buDosya
        ? new vscode.Range(j.satir - 1, j.sutun - 1, j.bitis_satir - 1, Math.max(j.bitis_sutun - 1, j.sutun))
        : new vscode.Range(0, 0, 0, 1);
      if (!buDosya) mesaj = `${j.dosya}:${j.satir}: ${mesaj}`;
      const d = new vscode.Diagnostic(
        aralik,
        mesaj,
        j.duzey === 'uyari' ? vscode.DiagnosticSeverity.Warning : vscode.DiagnosticSeverity.Error
      );
      d.code = j.kod;
      d.source = 'entobi';
      tani.push(d);
    }
    koleksiyon.set(belge.uri, tani);
  });
}

function activate(baglam) {
  const koleksiyon = vscode.languages.createDiagnosticCollection('entobi');
  baglam.subscriptions.push(koleksiyon);
  const zamanlayicilar = new Map();

  const ertele = (belge) => {
    const anahtar = belge.uri.toString();
    clearTimeout(zamanlayicilar.get(anahtar));
    zamanlayicilar.set(anahtar, setTimeout(() => denetle(belge, koleksiyon), 300));
  };

  baglam.subscriptions.push(
    vscode.workspace.onDidOpenTextDocument((b) => denetle(b, koleksiyon)),
    vscode.workspace.onDidSaveTextDocument((b) => denetle(b, koleksiyon)),
    vscode.workspace.onDidChangeTextDocument((o) => {
      if (vscode.workspace.getConfiguration('entobi').get('anlıkDenetim')) ertele(o.document);
    }),
    vscode.workspace.onDidCloseTextDocument((b) => koleksiyon.delete(b.uri))
  );
  vscode.workspace.textDocuments.forEach((b) => denetle(b, koleksiyon));

  // Biçimlendirme: entobi biçimle (girdi standart girdiden).
  baglam.subscriptions.push(
    vscode.languages.registerDocumentFormattingEditProvider('entobi', {
      provideDocumentFormattingEdits(belge) {
        return new Promise((coz) => {
          calistir(['biçimle', '--stdin'], belge.getText(), (cikti, hata, kod) => {
            if (hata || kod !== 0 || cikti === null) return coz([]);
            const tum = new vscode.Range(0, 0, belge.lineCount, 0);
            coz([vscode.TextEdit.replace(tum, cikti)]);
          });
        });
      },
    })
  );

  baglam.subscriptions.push(
    vscode.commands.registerCommand('entobi.calistir', () => {
      const ed = vscode.window.activeTextEditor;
      if (!ed || ed.document.languageId !== 'entobi') return;
      ed.document.save().then(() => {
        const t = vscode.window.createTerminal('Entobi');
        t.show();
        t.sendText(`"${yol()}" "${ed.document.fileName}"`);
      });
    })
  );
}

function deactivate() {}

module.exports = { activate, deactivate };
