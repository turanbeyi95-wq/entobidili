#!/bin/sh
# Entobi'yi ~/.local/bin klasörüne kopyalar; yönetici parolası istemez. Kaldırmak için: rm ~/.local/bin/entobi
set -eu
kaynak=$(cd "$(dirname "$0")" && pwd)
hedef="${HOME}/.local/bin"
if [ "$(uname -s)" != Linux ] || [ "$(uname -m)" != x86_64 ]; then
    echo "Bu paket 64 bit Intel/AMD işlemcili Linux içindir; bu bilgisayar: $(uname -s) $(uname -m)" >&2
    exit 1
fi
mkdir -p "$hedef"
# Önce yanına yazılır, sonra tek adımda yerine konur: çalışan eski sürüm bozulmaz.
cp "$kaynak/entobi" "$hedef/.entobi.yeni"
chmod 755 "$hedef/.entobi.yeni"
mv -f "$hedef/.entobi.yeni" "$hedef/entobi"
echo "kuruldu: $hedef/entobi ($("$hedef/entobi" sürüm))"
case ":$PATH:" in
*":$hedef:"*) echo "denemek için: entobi $kaynak/ornekler/merhaba.ent" ;;
*)
    echo "'entobi' komutunun her yerden bulunması için terminalde bir kez şunu çalıştırın, sonra terminali yeniden açın:"
    case "${SHELL:-}" in
    */fish) echo "  fish_add_path $hedef" ;;
    */zsh) echo "  echo 'export PATH=\"\$HOME/.local/bin:\$PATH\"' >> ~/.zshrc" ;;
    *) echo "  echo 'export PATH=\"\$HOME/.local/bin:\$PATH\"' >> ~/.bashrc" ;;
    esac
    ;;
esac
