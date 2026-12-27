#!/usr/bin/env python3
"""VS Code eklentisinin kurulum dosyası: target/surum/entobi-vscode.vsix. npm ve `vsce` istemez.

  python3 surum/vsix.py [--dene]     --dene: kurulu VS Code'a, geçici klasörde kurup listeler

Klasörü eklenti klasörüne kopyalamak yetmez: VS Code'un orada `extensions.json`u varsa (bir kez açıldıysa vardır) yeni klasörü
görmez (27.12.2026, 1.138 ile ölçüldü). `.vsix` her durumda kurulur.
"""

import io, json, shutil, subprocess, sys, tempfile, zipfile
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr

KOK = Path(__file__).resolve().parents[1]
EKLENTI = "editor/vscode/"
TURLER = {"json": "application/json", "js": "application/javascript", "md": "text/markdown", "ent": "text/plain", "vsixmanifest": "text/xml"}


def uret():
    """Dosyanın baytları; aynı kaynaktan hep aynı çıkar. Depoda izlenmeyen dosya, testler ve gizli dosyalar girmez."""
    git = lambda *a: subprocess.run(["git", *a], cwd=KOK, capture_output=True, text=True, check=True).stdout
    dosyalar = [f for f in git("ls-files", "-z", EKLENTI).split("\0") if f and "/test/" not in f and "/." not in f]
    p = json.loads((KOK / EKLENTI / "package.json").read_text())
    bildirim = f"""<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
  <Metadata>
    <Identity Language="tr" Id={quoteattr(p["name"])} Version={quoteattr(p["version"])} Publisher={quoteattr(p["publisher"])}/>
    <DisplayName>{escape(p["displayName"])}</DisplayName>
    <Description xml:space="preserve">{escape(p["description"])}</Description>
    <Categories>{escape(",".join(p["categories"]))}</Categories>
    <Properties><Property Id="Microsoft.VisualStudio.Code.Engine" Value={quoteattr(p["engines"]["vscode"])}/></Properties>
  </Metadata>
  <Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/BENIOKU.md" Addressable="true"/>
  </Assets>
</PackageManifest>
"""
    turler = "".join(f'<Default Extension="{u}" ContentType="{t}"/>' for u, t in TURLER.items())
    icerik = {
        "[Content_Types].xml": f'<?xml version="1.0" encoding="utf-8"?>\n<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">{turler}</Types>\n'.encode(),
        "extension.vsixmanifest": bildirim.encode(),
    }
    for f in dosyalar:
        ad = f.removeprefix(EKLENTI)
        if ad.rsplit(".", 1)[-1] not in TURLER:
            sys.exit(f"{f}: uzantısı TURLER'de yok")
        icerik["extension/" + ad] = (KOK / f).read_bytes()
    ham = io.BytesIO()
    with zipfile.ZipFile(ham, "w") as z:
        for ad, v in icerik.items():
            z.writestr(zipfile.ZipInfo(ad, (2026, 1, 1, 0, 0, 0)), v, zipfile.ZIP_DEFLATED, 9)
    return ham.getvalue(), f"{p['publisher']}.{p['name']}@{p['version']}"


def main():
    v, kimlik = uret()
    hedef = KOK / "target/surum/entobi-vscode.vsix"
    hedef.parent.mkdir(parents=True, exist_ok=True)
    hedef.write_bytes(v)
    print(f"{hedef.relative_to(KOK)}  {len(v) / 1e3:.0f} KB  {kimlik}")
    if "--dene" in sys.argv[1:]:
        kod = shutil.which("code") or sys.exit("VS Code (`code`) yok, denenmedi")
        with tempfile.TemporaryDirectory(dir=KOK / "target") as d:
            ortak = [kod, "--user-data-dir", f"{d}/veri", "--extensions-dir", f"{d}/eklentiler"]
            subprocess.run([*ortak, "--install-extension", hedef], capture_output=True, timeout=60, check=True)
            liste = subprocess.run([*ortak, "--list-extensions", "--show-versions"], capture_output=True, text=True, timeout=60).stdout.split()
            if liste != [kimlik]:
                sys.exit(f"kurulmadı: {liste}")
        print("VS Code'a kuruldu")


if __name__ == "__main__":
    main()
