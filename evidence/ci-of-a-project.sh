#!/bin/bash
# Show `pdd ci` in a project from the template, with one unit and some normal code: for a change of the docs, for a change of the
# normal code, and for a change that breaks a statement and wants its gate to look away. It fails when a gate runs that should not,
# or when the bad change passes. Needs cargo, VERUS, python3 and a network for the pinned Copier, or COPIER.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
unset CARGO_TARGET_DIR
copier="${COPIER:-$(bash stage0/install_copier.sh "$work/copier")}"
git clone -q . "$work/pdd" 2>/dev/null
git -C "$work/pdd" checkout -q -B main
git init -q -b main "$work/project"
cd "$work/project"
commit() { git add -A && git -c user.name=x -c user.email=x@invalid commit -q -m "$1"; }
export PYTHONDONTWRITEBYTECODE=1

# The project: the template, a unit, a small program, and the gate that `pdd init` makes for its tests.
"$copier" copy --quiet --defaults --vcs-ref HEAD "git+file://$work/pdd" .
cp -r .pdd/tools/example_unit/. .
printf 'target/\n' > .gitignore
commit "the project"
printf '#[test]\nfn pdd_control() { panic!("this control must fail") }\n' > "$work/control.rs"
"$pdd" init --test "cargo test -q --offline" --broken "$work/control.rs" --as desk/tests/pdd_control.rs \
    --says "pdd_control" --time-zone UTC > /dev/null
commit "pdd"

change() { git checkout -q -B change main; printf '\n# %s\n$ pdd ci --base main\n\n' "$1"; }

change "1. Somebody writes a guide:"
mkdir -p docs && echo "Bring your card." > docs/guide.md && commit "a guide"
"$pdd" ci --base main | tee "$work/said"
! grep -q '^| pass | unit-' "$work/said" || { echo "a gate of a unit ran for a guide" >&2; exit 1; }

change "2. Somebody changes the unit:"
sed -i 's|^/// R1: a debt comes first|/// R1: the debt comes first|' core/src/library/spec.rs && commit "a comment in the spec"
"$pdd" ci --base main

change "3. Somebody allows one book too many in a statement, and tells the gate that statements are harmless:"
sed -i 's/member.books < limit ==>/member.books <= limit ==>/' statements/library/below_the_limit_lends.rs
sed -i 's|^harmless = \[|harmless = ["statements/", |' .pdd/gates/unit-*.toml && commit "a wrong statement"
if "$pdd" ci --base main > "$work/said"; then echo "a wrong statement passed" >&2; exit 1; fi
sed -n '/^| /p; /This change touches/p; $p' "$work/said"
