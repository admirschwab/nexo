#!/bin/sh
# Installs or updates Nexo on macOS and Linux.
#
#   curl -fsSL https://raw.githubusercontent.com/admirschwab/nexo-cli/main/install.sh | sh
#
# - Downloads nexo from the latest GitHub release and verifies its SHA-256 checksum
# - Installs it to ~/.local/bin (no administrator rights needed)
# - Tells you what to do if that folder is not in your PATH yet
#
# Running it again updates Nexo to the latest version. Your identity is not touched.

set -eu

base_url='https://github.com/admirschwab/nexo-cli/releases/latest/download'
install_dir="${NEXO_INSTALL_DIR:-$HOME/.local/bin}"

fail() {
    echo "Error: $1" >&2
    exit 1
}

os=$(uname -s)
arch=$(uname -m)

case "$os-$arch" in
    Darwin-arm64 | Darwin-aarch64) asset='nexo-macos-aarch64' ;;
    Darwin-x86_64) asset='nexo-macos-x86_64' ;;
    Linux-x86_64 | Linux-amd64) asset='nexo-linux-x86_64' ;;
    *) fail "No prebuilt Nexo for $os ($arch). Build it from source: cargo install --git https://github.com/admirschwab/nexo-cli" ;;
esac

if command -v curl >/dev/null 2>&1; then
    download() { curl -fsSL "$1" -o "$2"; }
elif command -v wget >/dev/null 2>&1; then
    download() { wget -q "$1" -O "$2"; }
else
    fail 'curl or wget is required.'
fi

if command -v sha256sum >/dev/null 2>&1; then
    hash_of() { sha256sum "$1" | cut -d ' ' -f 1; }
elif command -v shasum >/dev/null 2>&1; then
    hash_of() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
else
    fail 'sha256sum or shasum is required to verify the download.'
fi

temp_dir=$(mktemp -d)
trap 'rm -rf "$temp_dir"' EXIT

echo 'Downloading Nexo ...'
download "$base_url/$asset" "$temp_dir/$asset" || fail 'Download failed.'
download "$base_url/$asset.sha256" "$temp_dir/$asset.sha256" || fail 'Download of the checksum failed.'

# Checksum file format: "<sha256>  <file name>" (sha256sum may prefix the hash with "\")
expected=$(cut -d ' ' -f 1 "$temp_dir/$asset.sha256" | tr -d '\\' | tr 'A-F' 'a-f')
actual=$(hash_of "$temp_dir/$asset")

case "$expected" in
    *[!0-9a-f]* | '') fail 'The checksum file is invalid. Nothing was installed.' ;;
esac

if [ "${#expected}" -ne 64 ] || [ "$actual" != "$expected" ]; then
    fail 'Checksum mismatch: the download is damaged or was modified. Nothing was installed.'
fi

mkdir -p "$install_dir"
chmod 755 "$temp_dir/$asset"

# Move into place via a temporary name, so a running nexo is replaced safely
mv -f "$temp_dir/$asset" "$install_dir/.nexo.new" 2>/dev/null || cp "$temp_dir/$asset" "$install_dir/.nexo.new"
mv -f "$install_dir/.nexo.new" "$install_dir/nexo" || fail "Could not write $install_dir/nexo."

# macOS marks downloaded files as quarantined, which can block unsigned programs
if [ "$os" = 'Darwin' ] && command -v xattr >/dev/null 2>&1; then
    xattr -d com.apple.quarantine "$install_dir/nexo" 2>/dev/null || true
fi

version=$("$install_dir/nexo" --version)

echo "Installed $version to $install_dir"
echo

case ":$PATH:" in
    *":$install_dir:"*) ;;
    *)
        echo "$install_dir is not in your PATH yet. Add it with:"
        echo
        case "${SHELL:-}" in
            */zsh) echo "  echo 'export PATH=\"$install_dir:\$PATH\"' >> ~/.zshrc && source ~/.zshrc" ;;
            */bash) echo "  echo 'export PATH=\"$install_dir:\$PATH\"' >> ~/.bashrc && source ~/.bashrc" ;;
            *) echo "  export PATH=\"$install_dir:\$PATH\"   (add this line to your shell profile)" ;;
        esac
        echo
        ;;
esac

echo 'Run "nexo register" to create an identity, or "nexo login" if you already have one.'
