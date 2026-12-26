#!/usr/bin/env bash
# Ağır testleri başka makinede, sınırlı kaynakla koşar. Yalnız ~/entobi-test klasörüne yazar.
#   env ENTOBI_SUNUCU=kullanıcı@makine olcum/uzak.sh 'cargo test --release'
#   env ENTOBI_SUNUCU=… olcum/uzak.sh --kuru        # neyin kopyalanacağını/silineceğini göster
# Sınırlar: en çok 2 çekirdek, 6 GB bellek, en düşük öncelik; yük çekirdek sayısının %75'ini aşıyorsa başlamaz.
set -euo pipefail
: "${ENTOBI_SUNUCU:?kullanıcı@makine verin}"
kok=$(cd "$(dirname "$0")/.." && pwd)
esitle=(rsync -a --delete --exclude=/target --exclude=/.git --exclude=/.claude --exclude=__pycache__ --exclude=/sinav/sonuclar)
if [ "${1:-}" = --kuru ]; then
    exec "${esitle[@]}" -n -i "$kok/" "$ENTOBI_SUNUCU:entobi-test/"
fi
komut=${1:?koşulacak komut}
ssh -o BatchMode=yes "$ENTOBI_SUNUCU" 'awk -v n="$(nproc)" "{ if (\$1 > n * 0.75) { print \"sunucu dolu, yük \" \$1 > \"/dev/stderr\"; exit 3 } }" /proc/loadavg'
"${esitle[@]}" "$kok/" "$ENTOBI_SUNUCU:entobi-test/"
ssh -o BatchMode=yes "$ENTOBI_SUNUCU" "export XDG_RUNTIME_DIR=/run/user/\$(id -u) PATH=\$HOME/.cargo/bin:\$PATH CARGO_BUILD_JOBS=2 && cd ~/entobi-test && exec systemd-run --user --scope --quiet -p CPUQuota=200% -p MemoryMax=6G -p MemorySwapMax=0 nice -n 19 ionice -c 3 bash -o pipefail -c $(printf %q "$komut")"
