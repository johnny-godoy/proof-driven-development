#!/bin/sh
# Install the ready program pdd for this computer:
#
#     sh install_pdd.sh VERSION LIST DIRECTORY
#
# LIST has the SHA-256 of each program, as `sha256sum` prints it. The plugin holds the list of its version, and the copy in a project
# is .pdd/programs.sha256. A download with another hash is not installed. Exit code 3: there is no ready program for this version or
# this computer, so `cargo install` is the way. PDD_DOWNLOADS can name another place for the files, because the hash decides.
set -eu
version=$1 list=$2 directory=$3
downloads=${PDD_DOWNLOADS:-https://github.com/johnny-godoy/proof-driven-development/releases/download}

case "$(uname -s) $(uname -m)" in
    "Linux x86_64") target=x86_64-unknown-linux-musl ;;
    "Linux aarch64" | "Linux arm64") target=aarch64-unknown-linux-musl ;;
    "Darwin x86_64") target=x86_64-apple-darwin ;;
    "Darwin arm64") target=aarch64-apple-darwin ;;
    *) target=none ;;
esac
name="pdd-v$version-$target.tar.gz"
want=
if [ -f "$list" ]; then want=$(awk -v name="$name" '$2 == name { print $1; exit }' "$list"); fi
if [ -z "$want" ]; then
    echo "there is no ready program pdd $version for $(uname -s) $(uname -m)" >&2
    exit 3
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl --retry 5 -sSfL -o "$work/$name" "$downloads/v$version/$name"
if command -v sha256sum > /dev/null; then got=$(sha256sum "$work/$name"); else got=$(shasum -a 256 "$work/$name"); fi
if [ "${got%% *}" != "$want" ]; then
    echo "$name has another hash than the list, so it is not installed" >&2
    exit 1
fi
tar -xzf "$work/$name" -C "$work" pdd
mkdir -p "$directory"
# A new file and a move, so a pdd that runs now is not disturbed.
cp "$work/pdd" "$directory/.pdd-new"
chmod 755 "$directory/.pdd-new"
mv -f "$directory/.pdd-new" "$directory/pdd"
"$directory/pdd" --version
