#!/bin/bash
# Show the rules that every agent and person follows in a project with pdd, and the new check of one of them: a commit is small enough to
# read. Somebody commits 600 lines, and `pdd ci` refuses them. With a reason in the message, it passes, and the reader sees the
# reason. It fails when `pdd ci` answers something else. Needs cargo and git.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
git init -q -b main "$work/shop"
cd "$work/shop"
commit() { git add -A && git -c user.name=x -c user.email=x@invalid commit -q -m "$1"; }
echo '[ ! -e broken ] || { echo it is broken; exit 1; }' > test.sh && echo x > "$work/broken"
commit "a shop"
"$pdd" init --test "sh {base}/test.sh" --broken "$work/broken" --as broken --says "it is broken" --time-zone UTC --ci none \
    > "$work/said" || { cat "$work/said" >&2; exit 1; }
commit "pdd"
ci() {
    echo '$ pdd ci --base main'
    local code=0
    "$pdd" ci --base main > "$work/said" || code=$?
    grep -v '^$\|^````' "$work/said"
    [ "$code" = "$1" ] || { echo "pdd ci ended with $code" >&2; exit 1; }
}

echo "# 1. pdd init writes the rules. A program checks each one"
echo '$ grep "^[0-9]" .pdd/rules.md'
grep -o '^[0-9]\. \*\*[^*]*' .pdd/rules.md | tr -d '*'

echo "# 2. Somebody commits 600 lines at once"
git checkout -q -b codes
seq -f 'code %g' 600 > codes.txt && commit "the codes of all products"
ci 1

echo "# 3. The same commit says why it is large, and the reader sees the reason"
git -c user.name=x -c user.email=x@invalid commit -q --amend -m "the codes of all products" -m "Large-Commit: the list comes from the supplier in one piece"
ci 0
