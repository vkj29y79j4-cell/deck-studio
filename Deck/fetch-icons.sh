#!/bin/sh
set -eu
cd "$(dirname "$0")/assets"
sha=a51eb0afe448b3aa2e1b4a27c63ded060186f69e66032be91f611d4a93d7f5d2
verify() {
    printf '%s  %s\n' "$sha" "$1" | shasum -a 256 -c -
}
if [ -f icons.pack ]; then
    verify icons.pack
    exit 0
fi
tmp=$(mktemp .icons.XXXXXX)
trap 'rm -f "$tmp"' EXIT
curl -fL --retry 3 --proto '=https' --proto-redir '=https' \
    https://github.com/vkj29y79j4-cell/deck-studio/releases/download/v1.2.1/icons.pack -o "$tmp"
verify "$tmp"
chmod 644 "$tmp"
mv "$tmp" icons.pack
