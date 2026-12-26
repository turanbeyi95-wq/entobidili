#!/usr/bin/env bash
# Windows programı: tek dosya, ek kütüphane istemez (Windows 10 ve sonrası, 64 bit). Linux'ta koşulur; Rust'ın `x86_64-pc-windows-gnu`
# hedefi ile LLVM araçları (ld.lld, llvm-dlltool) yeter. Çıktı: target/surum/entobi.exe
set -euo pipefail
cd "$(dirname "$0")/../.."
hedef=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$PWD/surum/windows/bagla.sh"
bayrak="-C dlltool=llvm-dlltool --remap-path-prefix=$PWD=entobi --remap-path-prefix=$HOME=~"
env CARGO_TARGET_DIR=target/surum_derleme RUSTFLAGS="$bayrak" cargo build --release --locked --target "$hedef"
mkdir -p target/surum
cp "target/surum_derleme/$hedef/release/entobi.exe" target/surum/entobi.exe
sha256sum target/surum/entobi.exe
