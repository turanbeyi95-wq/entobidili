#!/bin/sh
# arm64_sarmal.sh <entobi ikilisi> <çıktı>: bak. arm64_sarmal.c. gcc ve qemu-user ister.
set -eu
command -v qemu-aarch64 > /dev/null || { echo "qemu-aarch64 yok" >&2; exit 1; }
gcc -O2 -static -Wall -o "$2.c" "$(dirname "$0")/arm64_sarmal.c"
python3 - "$2.c" "$1" "$2" <<'P'
import os, struct, sys
s, e = (open(y, "rb").read() for y in sys.argv[1:3])
open(sys.argv[3], "wb").write(s + e + struct.pack("<Q", len(e)) + b"ENTA")
os.chmod(sys.argv[3], 0o755)
os.remove(sys.argv[1])
P
