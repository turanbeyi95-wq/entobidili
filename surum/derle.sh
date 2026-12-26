#!/usr/bin/env bash
# Dağıtılacak ikili: hiçbir kütüphane istemeyen tek dosya, içinde derleyenin klasör yolu yok. Çıktı: target/surum/entobi
# Eski Linux'larda da açılması için eski glibc'li bir makinede koşulur: ENTOBI_SUNUCU=… sinav/sunucuda.sh surum/derle.sh
set -euo pipefail
cd "$(dirname "$0")/.."
hedef=x86_64-unknown-linux-gnu
bayrak="-C target-feature=+crt-static -C strip=symbols --remap-path-prefix=$PWD=entobi --remap-path-prefix=$HOME=~"
env CARGO_TARGET_DIR=target/surum_derleme RUSTFLAGS="$bayrak" cargo build --release --locked --target "$hedef"
mkdir -p target/surum
cp "target/surum_derleme/$hedef/release/entobi" target/surum/entobi
readelf -n target/surum/entobi | grep "ABI:"
sha256sum target/surum/entobi
