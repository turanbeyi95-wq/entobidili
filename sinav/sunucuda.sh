#!/usr/bin/env bash
# Ağır denetimleri başka bir makinede koşar: kaynağı kopyalar, derler, komutları orada sınırlı kaynakla çalıştırır.
#   ENTOBI_SUNUCU=kullanıcı@makine sinav/sunucuda.sh 'python3 sinav/deney/yerel_bulanik.py 1000 1' 'cargo test' …
# Her argüman bir komuttur; ikişer ikişer koşulur. Sınır: hepsi birlikte 2 çekirdek ve 8 GB, en düşük öncelik.
# Bağlantı kopsa bile SURE (varsayılan 600) saniyede kendiliğinden durur. Yalnız ~/entobi-test klasörüne
# yazar. Yük çekirdek sayısının dörtte üçünü, diski bekleme %35'i aşıyorsa başlamaz (çıkış 75). SATIR: her komuttan gösterilen son satır sayısı.
# Çalışırken yük bu sınıra ya da diski bekleme %35'e çıkarsa komutlar duraklatılır, makine sakinleşince sürer (duraklama da
# SURE'den sayılır). Çıktıların tamamı makinede target/cikti/ altında kalır: bağlantı koparsa oradan okunur.
set -euo pipefail
: "${ENTOBI_SUNUCU:?ENTOBI_SUNUCU=kullanıcı@makine gerekli}"
cd "$(dirname "$0")/.."
SSH=(ssh -o BatchMode=yes -o ConnectTimeout=10 "$ENTOBI_SUNUCU")
"${SSH[@]}" 'awk -v n="$(nproc)" "{ if (\$1 > n * 0.75) { print \"makine dolu, yük: \" \$1; exit 75 } }" /proc/loadavg'
"${SSH[@]}" 'sed -n "1s/.*avg60=\([0-9]*\).*/\1/p" /proc/pressure/io | { read -r x; [ "$x" -lt 35 ] || { echo "disk dolu, bekleme: %$x"; exit 75; }; }'
rsync -rlpt --checksum --exclude target --exclude .git --exclude .claude --exclude sinav/sonuclar --exclude __pycache__ ./ "$ENTOBI_SUNUCU:entobi-test/"
# Burada silinen dosya orada kalır (betik silmez); testler/ altındaki, o testi düşürür.
for d in src tests testler standart ornekler; do
    rsync -rn --delete --itemize-changes --exclude __pycache__ "$d/" "$ENTOBI_SUNUCU:entobi-test/$d/" | sed -n "s|^\*deleting *|makinede fazla dosya: $d/|p"
done
{
    echo 'set -uo pipefail; cd ~/entobi-test; . ~/.cargo/env; export CARGO_BUILD_JOBS=2'
    echo 'cargo build --release 2>&1 | grep -E "^(error|warning)" -A9; [ "${PIPESTATUS[0]}" = 0 ] || exit 1'
    echo 'g=target/cikti; mkdir -p $g; rm -f $g/*; i=0; durum=0'
    cat <<'EOF'
(
    exec 2> /dev/null
    grup=/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup)
    case "$grup" in */run-*.scope) ;; *) exit ;; esac
    ben=$BASHPID; n=$(nproc); dur=0
    hepsi() { while read -r p; do [ "$p" = "$ben" ] || [ "$p" = $$ ] || kill "$1" "$p"; done < "$grup/cgroup.procs"; }
    while sleep 10; do
        y=$(cut -d. -f1 /proc/loadavg); io=$(sed -n '1s/.*avg10=\([0-9]*\).*/\1/p' /proc/pressure/io)
        if [ $dur = 0 ] && { [ "$y" -ge $((n * 3 / 4)) ] || [ "$io" -ge 35 ]; }; then
            hepsi -STOP; dur=1; echo "$(date +%T) durdu: yük $y, disk %$io" >> "$g/gozcu"
        elif [ $dur = 1 ] && [ "$y" -lt $((n * 3 / 5)) ] && [ "$io" -lt 20 ]; then
            hepsi -CONT; dur=0; echo "$(date +%T) sürdü: yük $y, disk %$io" >> "$g/gozcu"
        fi
    done
) < /dev/null > /dev/null &
gozcu=$!
EOF
    for k in "$@"; do
        printf 'i=$((i+1)); ( s=$SECONDS; bash -c %q > "$g/$i" 2>&1; c=$?; echo "$c" > "$g/$i.c"; { echo "== çıkış $c, $((SECONDS-s)) sn: "%q; tail -n "${SATIR:-4}" "$g/$i" | cut -c1-400; } ) &\n' "$k" "$k"
        echo 'isler="${isler:-} $!"; [ $((i % 2)) = 0 ] && wait $isler'
    done
    echo 'wait ${isler:-}; kill $gozcu; [ -e "$g/gozcu" ] && echo "gözcü: $(grep -c durdu "$g/gozcu") kez duraklattı"; for c in "$g"/*.c; do [ -e "$c" ] && [ "$(cat "$c")" != 0 ] && durum=1; done; exit $durum'
} | "${SSH[@]}" "SATIR=${SATIR:-4} systemd-run --user --scope --quiet -p CPUQuota=200% -p MemoryMax=8G -p RuntimeMaxSec=${SURE:-600} nice -n 19 ionice -c 3 bash -s"
