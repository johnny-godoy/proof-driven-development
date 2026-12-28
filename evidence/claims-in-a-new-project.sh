#!/bin/bash
# Show `pdd claims` in a new project from the template: first with a small finished unit and a claim about it, and then after somebody
# broke what the claim's test looks at. It fails when the first table is refused, or when the second one is not. Needs cargo, VERUS,
# python3 and a network for the pinned Copier, or COPIER.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
copier="${COPIER:-$(bash stage0/install_copier.sh "$work/copier")}"
git clone -q . "$work/pdd" 2>/dev/null
git -C "$work/pdd" checkout -q -B main
git init -q "$work/project"
cd "$work/project"
"$copier" copy --quiet --defaults --vcs-ref HEAD "git+file://$work/pdd" .
cp -r .pdd/tools/example_unit/. .
printf '[budgets.retries]\ncode = 2\n[humans.owner]\ntime_zone = "UTC"\n[pool]\nsessions = 1\n[worker]\ncommand = ["claude"]\ntimeout_seconds = 60\n' > pdd.toml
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
