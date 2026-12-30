#!/bin/bash
# Build the ready program pdd for one kind of computer, as plugin/skills/setup/install_pdd.sh downloads it:
#
#     bash scripts/build_program.sh TARGET DIRECTORY
#
# It writes pdd-vVERSION-TARGET.tar.gz, and the line for the list of hashes beside it. TARGET is a name of Rust, such as
# x86_64-unknown-linux-musl. A program for that target needs no library of the computer where it runs.
set -euo pipefail
target=$1
mkdir -p "$2"
out=$(cd "$2" && pwd)
cd "$(dirname "$0")/.."
version=$(sed -n '/^name = "pdd-driver"$/{n;s/version = "\(.*\)"/\1/p;}' driver/Cargo.toml)
rustup target add "$target" >&2
CARGO_PROFILE_RELEASE_STRIP=symbols cargo build -q --release --locked -p pdd-driver --target "$target"
name="pdd-v$version-$target.tar.gz"
tar -czf "$out/$name" -C "${CARGO_TARGET_DIR:-target}/$target/release" pdd
if command -v sha256sum > /dev/null; then sum="sha256sum"; else sum="shasum -a 256"; fi
(cd "$out" && $sum "$name" | tee "$name.sha256")
