#!/usr/bin/env bash
# rustc'nin bağlayıcısı: Windows'un C derleyicisi (mingw) olmadan, LLVM araçlarıyla .exe kurar. `derle.sh` çağırır.
# rustc'nin argümanlarından nesne dosyaları ve çıktı adı alınır; istenen C kütüphanelerinin yerini `baslat.rs` ile `islevler.txt` tutar.
set -euo pipefail
yer=$(cd "$(dirname "$0")" && pwd)
gecici=$(mktemp -d)
trap 'rm -r "$gecici"' EXIT
rustc --edition 2024 --crate-type lib --emit obj --target x86_64-pc-windows-gnu -O -C panic=abort -o "$gecici/baslat.o" "$yer/baslat.rs"
kutuphaneler=()
for d in $(sed '/^#/d; s/ .*//' "$yer/islevler.txt" | sort -u); do
    { echo "LIBRARY $d"; echo EXPORTS; sed -n "s/^$d //p" "$yer/islevler.txt" | tr ' ' '\n'; } > "$gecici/$d.def"
    llvm-dlltool -m i386:x86-64 -d "$gecici/$d.def" -l "$gecici/$d.a"
    kutuphaneler+=("$gecici/$d.a")
done
nesneler=()
while [ $# -gt 0 ]; do
    case "$1" in
    -o) cikti=$2; shift ;;
    -*) ;;
    *.o | *.rlib | *.a | *.lib) nesneler+=("$1") ;;
    esac
    shift
done
# Ana iş parçacığı yalnız asıl iş parçacığını başlatır (main.rs); yığın sınırı Windows'un olağanıdır.
ld.lld -m i386pep --subsystem console --entry mainCRTStartup --dynamicbase --high-entropy-va --nxcompat --gc-sections -s --no-insert-timestamp \
    -o "$cikti" "$gecici/baslat.o" "${nesneler[@]}" "${kutuphaneler[@]}"
