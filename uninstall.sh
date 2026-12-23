#!/bin/sh
# Uninstalls Nexo from macOS and Linux.
#
#   curl -fsSL https://raw.githubusercontent.com/admirschwab/nexo-cli/main/uninstall.sh | sh
#
# Removes the nexo program. Your identity is kept: deleting it without `nexo unregister`
# would leave your account on the server behind.

set -eu

install_dir="${NEXO_INSTALL_DIR:-$HOME/.local/bin}"
target="$install_dir/nexo"

case "$(uname -s)" in
    Darwin) data_dir="$HOME/Library/Application Support/nexo" ;;
    *) data_dir="${XDG_DATA_HOME:-$HOME/.local/share}/nexo" ;;
esac

if [ -f "$target" ]; then
    rm -f "$target"
fi

echo 'Nexo was uninstalled.'

if [ -f "$data_dir/identity.nexo" ]; then
    echo
    echo "Your identity is still stored in $data_dir"
    echo 'Your account on the server still exists. To delete it completely, install Nexo'
    echo 'again, run "nexo unregister" (this also deletes the identity), then uninstall.'
fi
