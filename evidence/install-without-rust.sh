#!/bin/bash
# Show how a user without Rust gets pdd. The computer here has no cargo in its path. The script of the setup skill takes the ready
# program from the place of a release, checks its hash, and pdd sets up a project. A changed download is refused. There is no release
# yet, so a directory here stands in for it. It fails when the changed download is installed. Needs cargo to build that program, git.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$PWD
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
target="$(uname -m)-unknown-linux-musl"
version=$(sed -n '/^name = "pdd-driver"$/{n;s/version = "\(.*\)"/\1/p;}' driver/Cargo.toml)
bash scripts/build_program.sh "$target" "$work/release/v$version" > "$work/log" 2>&1 || { cat "$work/log" >&2; exit 1; }
name="pdd-v$version-$target.tar.gz"
export PDD_DOWNLOADS="file://$work/release" HOME="$work/home" PATH="$work/home/.local/bin:/usr/bin:/bin"
export GIT_CONFIG_GLOBAL="$work/gitconfig"
git config --global user.name x && git config --global user.email x@invalid
cd "$work"
cp "$repo/plugin/skills/setup/install_pdd.sh" . && cp "release/v$version/$name.sha256" programs.sha256
! command -v cargo > /dev/null || { echo "cargo is in the path" >&2; exit 1; }

echo "# 1. A computer without Rust, and without pdd"
echo '$ cargo --version; pdd --version'
{ cargo --version || pdd --version || true; } 2>&1 | sed 's/^.*line [0-9]*: /    /'

echo "# 2. The setup skill asks, and then installs the ready program: $(($(stat -c %s "release/v$version/$name") / 1000000)) MB"
echo "\$ sh install_pdd.sh $version programs.sha256 ~/.local/bin"
sh install_pdd.sh "$version" programs.sha256 ~/.local/bin | sed 's/^/    /'

echo "# 3. pdd works at once"
git init -q -b main shop && cd shop
echo '[ ! -e broken ] || { echo it is broken; exit 1; }' > test.sh && echo x > "$work/broken"
git add -A && git commit -q -m "a shop"
echo '$ pdd init --test "sh {base}/test.sh" ... && pdd check'
pdd init --test "sh {base}/test.sh" --broken "$work/broken" --as broken --says "it is broken" --time-zone UTC --ci github > "$work/said" \
    || { cat "$work/said" >&2; exit 1; }
pdd check | cut -c1-120 | sed 's/^/    /'
cd ..

echo "# 4. Somebody changed the download, so its hash is another one"
echo x >> "release/v$version/$name"
echo "\$ sh install_pdd.sh $version programs.sha256 ~/other"
if sh install_pdd.sh "$version" programs.sha256 ~/other 2> refused; then echo "the changed program was installed" >&2; exit 1; fi
sed 's/^/    /' refused
test ! -e ~/other/pdd
