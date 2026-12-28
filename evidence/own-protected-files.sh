#!/bin/bash
# Show the list of files that a project protects itself. A library protects the text of its rules. Then one change edits a guide, and
# another one edits a rule and takes it off the list. `pdd ci` names the rule and pdd.toml, and stays silent about the guide. It
# fails when it does not. Needs cargo and git.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
git init -q -b main "$work/library"
cd "$work/library"
commit() { git add -A && git -c user.name=x -c user.email=x@invalid commit -q -m "$1"; }

mkdir -p docs/rules
echo "A member may hold three books." > docs/rules/loans.md
echo 'grep -q three docs/rules/loans.md && [ ! -e broken ] || { echo "a rule is lost"; exit 1; }' > test.sh
commit "the library"
echo x > "$work/broken"
"$pdd" init --test "sh {base}/test.sh" --broken "$work/broken" --as broken --says "a rule is lost" --time-zone UTC > /dev/null
echo '# A library protects the text of its rules: every file in docs/rules/.'
printf '\n[protected]\npaths = ["docs/rules/"]\n' | tee -a pdd.toml
commit "pdd"

change() { git checkout -q -B change main; printf '\n# %s\n$ pdd ci --base main\n\n' "$1"; }
care="Read these files with care"

change "1. Somebody writes a guide:"
echo "Bring your card." > docs/guide.md && commit "a guide"
"$pdd" ci --base main | tee "$work/said"
! grep -q "$care" "$work/said" || { echo "a guide counts as protected" >&2; exit 1; }

change "2. Somebody changes a rule, and takes the rules off the list:"
echo "A member may hold three books, or four." > docs/rules/loans.md
sed -i '/^\[protected\]/,$d' pdd.toml && commit "four books"
"$pdd" ci --base main | tee "$work/said"
grep -q "$care.*docs/rules/loans.md, pdd.toml" "$work/said"
