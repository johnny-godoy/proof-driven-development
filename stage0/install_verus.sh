#!/usr/bin/env bash
# Install the Verus release pinned in stage0/pins.toml into $1 (default: $HOME/verus),
# check its sha256, install its Rust toolchain, and print the path of the verus binary.
set -euo pipefail
dest="${1:-$HOME/verus}"
pin() { python3 -c "import tomllib,sys; print(tomllib.load(open('stage0/pins.toml','rb'))['verus'][sys.argv[1]])" "$1"; }
url="$(pin url)"; sha="$(pin sha256)"; toolchain="$(pin rust_toolchain)"
mkdir -p "$dest"
# GitHub sometimes answers with a server error such as 504, so try again. The hash check below decides what is accepted.
curl --retry 5 --proto '=https' --tlsv1.2 -sSfL -o "$dest/verus.zip" "$url"
echo "$sha  $dest/verus.zip" | sha256sum --check --strict >&2
unzip -q -o "$dest/verus.zip" -d "$dest"
rustup toolchain install "$toolchain" --profile minimal >&2
echo "$dest/verus-x86-linux/verus"
