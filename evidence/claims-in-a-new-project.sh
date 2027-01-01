#!/bin/bash
# Show `pdd claims` in a new project: first with a small finished unit and a claim about it, and then after somebody broke what
# the claim's test looks at. It fails when the first table is refused, or when the second one is not. Needs cargo, VERUS and
# python3.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
unset CARGO_TARGET_DIR
here=$PWD
git init -q "$work/project"
cd "$work/project"
mkdir core && cp "$here/template/core/Cargo.toml" core/ && cp -r "$here/scripts/example_unit/." .
echo target/ > .gitignore && git add -A && git -c user.name=x -c user.email=x@invalid commit -q -m "the project"
printf '#[test]\nfn pdd_control() { panic!("this control must fail") }\n' > "$work/control.rs"
"$pdd" init --test "cargo test -q --offline" --broken "$work/control.rs" --as desk/tests/pdd_control.rs \
    --says "pdd_control" --time-zone UTC --proofs --ci none > "$work/init" || { cat "$work/init" >&2; exit 1; }
export PYTHONDONTWRITEBYTECODE=1

echo "# A new project with one small unit, and one claim about the whole program."
echo '$ pdd claims'
"$pdd" claims

sed -i 's/Please pay first/Please come back/' desk/src/lib.rs
echo
echo "# Somebody changes the words that the claim speaks about:"
echo '$ pdd claims'
if "$pdd" claims > "$work/said"; then
    echo "pdd accepted a claim whose test fails" >&2
    exit 1
fi
sed -n '/hears why/,$p' "$work/said"
