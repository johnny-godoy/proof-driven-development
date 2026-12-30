#!/bin/bash
# Show `pdd claims`: print the claims about the whole program, at the end of the table of this repository, and then what it says
# when a claim names a test that is not there. The second table is made in a copy. It fails when the first one is refused, or
# the second one is not. Needs cargo and the verifier (VERUS). It takes about two minutes.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
copy=$(mktemp -d)
trap 'rm -rf "$copy"' EXIT

echo '# How strong is each claim about pdd? A program works it out.'
echo '$ pdd claims'
"$pdd" claims > "$copy/table"
sed -n '/^NOT COMBINED/,$p' "$copy/table"

mkdir "$copy/repo"
git ls-files -z --cached --others --exclude-standard | xargs -0 cp --parents -t "$copy/repo"
claim="$copy/repo/claims/two-tasks-never-change-the-same-file-at-once.toml"
sed -i '0,/^test = ".*::.*"/s//test = "driver\/tests\/plan.rs::a_test_that_nobody_wrote"/' "$claim"
grep -q a_test_that_nobody_wrote "$claim"
echo
echo '# Now a claim names a test that nobody wrote.'
echo '$ pdd claims'
if "$pdd" claims "$copy/repo"; then
    echo "pdd accepted a test that is not there" >&2
    exit 1
fi
