#!/usr/bin/env python3
"""Tarayıcıda deneme sayfası: derleyicinin wasm32 sürümü, örnekler ve sayfa tek dosyada. Kurulumsuz açılır, internete çıkmaz.

  python3 tarayici/uret.py [--sina]      # çıktı: target/tarayici/entobi.html; --sina: olağan sürümle karşılaştırma da (Node ister)

Bir kez: rustup target add wasm32-unknown-unknown
"""

import base64
import gzip
import json
import os
import re
import subprocess
import sys
from pathlib import Path

KOK = Path(__file__).resolve().parents[1]
CIKTI = KOK / "target/tarayici"
ENTOBI = KOK / "target/release/entobi"
# Tarayıcıya verilen bellek içi yığın; derin iç içe programda asıl sınır tarayıcının kendi yığınıdır.
YIGIN = 64 << 20


def main():
    subprocess.run(["cargo", "build", "--release"], cwd=KOK, check=True)
    komut = ["cargo", "rustc", "--release", "--lib", "--target", "wasm32-unknown-unknown", "--crate-type", "cdylib"]
    subprocess.run([*komut, "--", "-C", f"link-arg=-zstack-size={YIGIN}"], cwd=KOK, check=True)
    hedef = Path(os.environ.get("CARGO_TARGET_DIR", KOK / "target"))
    wasm = hedef / "wasm32-unknown-unknown/release/entobi.wasm"

    ornekler = []
    for p in sorted((KOK / "tarayici/ornekler").glob("*.ent")):
        s = p.read_text()
        girdi = "12\n7\nbeş\n20\n" if "oku()" in s else ""
        r = subprocess.run([ENTOBI, p], input=girdi, capture_output=True, text=True)
        # Hata gösteren tek örnek dışında hepsi uyarısız çalışmalı.
        if bool(r.returncode or r.stderr) != ("hata" in p.stem):
            sys.exit(f"{p.name}: çıkış {r.returncode}\n{r.stdout}{r.stderr}")
        ornekler.append({"ad": s.split("\n", 1)[0].removeprefix("// "), "kaynak": s, "girdi": girdi})

    tablo = (KOK / "src/sozcuk.rs").read_text().split("pub const KEYWORDS", 1)[1].split("];", 1)[0]
    veri = {
        "anahtar": re.findall(r'\("([^"]+)"', tablo),
        "ornekler": ornekler,
        "isci": (KOK / "tarayici/isci.js").read_text(),
        "wasm": base64.b64encode(gzip.compress(wasm.read_bytes(), 9, mtime=0)).decode(),
    }
    sayfa = (KOK / "tarayici/sayfa.html").read_text()
    assert sayfa.count("/*VERI*/null") == 1
    CIKTI.mkdir(parents=True, exist_ok=True)
    # `</script>` metnin içinde de betiği bitirir.
    (CIKTI / "entobi.html").write_text(sayfa.replace("/*VERI*/null", json.dumps(veri, ensure_ascii=False).replace("</", "<\\/")))
    print(f"{CIKTI / 'entobi.html'}: {(CIKTI / 'entobi.html').stat().st_size / 1e6:.1f} MB, {len(ornekler)} örnek")
    if "--sina" in sys.argv:
        sys.exit(subprocess.run(["node", KOK / "tarayici/sina.mjs", wasm, ENTOBI]).returncode)


if __name__ == "__main__":
    main()
