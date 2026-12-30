#!/bin/bash
# Show what happens when a pull request changes a text that the owner approved. A project has a finished unit: when a library lends a
# book. Somebody makes a statement weaker, with a correct hash. Somebody else deletes a wrong version that the statements refuse.
# `pdd ci` refuses both. Then the owner reopens the unit, and the same change of the statement passes. It fails when `pdd ci`
# answers something else. Needs cargo, git and python3.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
here=$PWD
export PYTHONDONTWRITEBYTECODE=1
git init -q -b main "$work/library"
cd "$work/library"
commit() { git add -A && git -c user.name=x -c user.email=x@invalid commit -q -m "$1"; }
mkdir core && cp "$here/template/core/Cargo.toml" core/ && cp -r "$here/scripts/example_unit/." .
echo '[ ! -e broken ] || { echo it is broken; exit 1; }' > test.sh
commit "a library"
echo x > "$work/broken"
"$pdd" init --test "sh {base}/test.sh" --broken "$work/broken" --as broken --says "it is broken" --time-zone UTC --proofs --ci none > "$work/said" \
    || { cat "$work/said" >&2; exit 1; }
# The other gates need the verifier and minutes, and this is about one of them. Without its file, the unit asks for none.
rm -r plan/units
find .pdd/gates -name '*.toml' ! -name approved.toml ! -name tests.toml -delete
commit "pdd"

statement=statements/library/below_the_limit_lends.rs
ci() {
    echo '$ pdd ci --base main'
    local code=0
    "$pdd" ci --base main > "$work/said" || code=$?
    grep -v '^$\|^````' "$work/said" | cut -c1-230
    [ "$code" = "$1" ] || { echo "pdd ci ended with $code" >&2; exit 1; }
}
weaker() {
    sed -i 's/member.books < limit ==>/member.books + 1 < limit ==>/' "$statement"
    hash=$(python3 -c "import sys; sys.path.insert(0, '.pdd/tools'); from lib import *; print(statement_hash(open('$statement').read()))")
    sed -i "s/^\/\/ pdd-sha256: .*/\/\/ pdd-sha256: $hash/" "$statement"
}

echo "# 1. A pull request makes an approved statement weaker"
git checkout -q -b weaker && weaker && commit "a new rule for the last book"
git diff --unified=0 main -- "$statement" | grep '^[-+] '
ci 1

echo "# 2. Another one deletes a wrong version that the statements must refuse"
git checkout -q -b fewer main && git rm -q mutants/library/one_book_more_than_the_limit.rs && commit "clean up"
ci 1

echo "# 3. The owner wants the change, so they reopen the unit first. pdd ci names each file"
git checkout -q -b reopen main && sed -i 's/^\/\/ pdd-status: frozen/\/\/ pdd-status: reopened/' statements/library/*.rs && commit "reopen the unit"
ci 0

echo "# 4. After that merge, the change of step 1 passes this gate. The gates of the unit judge it again"
git checkout -q main && git merge -q --ff-only reopen
git checkout -q -b again && weaker && commit "a new rule for the last book"
ci 0
