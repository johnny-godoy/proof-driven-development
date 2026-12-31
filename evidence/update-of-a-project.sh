#!/bin/bash
# Show how a project gets a newer version of pdd. The user changed two files of pdd. The new version changes both too: one in another
# place, and one in the same line. `pdd update` joins the first, marks the second, and git takes it all back. It fails when a change
# of the user is lost. Needs cargo and git.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
old="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
format=.github/pull_request_template.md
evidence=.github/workflows/evidence.yml

# A later version of pdd, made from this commit.
git clone -q . "$work/pdd" 2>/dev/null
sed -i '1i Read the video first.\n' "$work/pdd/$format"
sed -i 's/timeout-minutes: [0-9]*/timeout-minutes: 45/' "$work/pdd/template/$evidence"
sed -i '/^name = "pdd-driver"/{n;s/".*"/"0.2.0"/}' "$work/pdd/driver/Cargo.toml" "$work/pdd/Cargo.lock"
(cd "$work/pdd" && CARGO_TARGET_DIR="$work/target" cargo build -q --locked -p pdd-driver)

git init -q -b main "$work/shop"
cd "$work/shop"
commit() { git add -A && git -c user.name=x -c user.email=x@invalid commit -q -m "$1"; }
report() {
    python3 -c '
import json, sys
said = json.load(sys.stdin)
for name in ("from", "to", "written", "joined", "conflicts"):
    print(f"    {name + chr(58):<11}", said[name] if isinstance(said[name], str) else ", ".join(said[name]) or "none")'
}
echo '[ ! -e broken ] || { echo it is broken; exit 1; }' > test.sh && echo x > "$work/broken"
commit "a shop"
"$old" init --test "sh {base}/test.sh" --broken "$work/broken" --as broken --says "it is broken" --time-zone UTC --ci github \
    --visible templates/ > "$work/said" || { cat "$work/said" >&2; exit 1; }
commit "pdd"

echo "# 1. The user changes two files that pdd wrote"
printf '\nThank you for your help!\n' >> "$format"
sed -i 's/timeout-minutes: [0-9]*/timeout-minutes: 10/' "$evidence"
git diff --unified=0 | sed -n 's/^\([+-][^+-].*\)/    \1/p'
commit "our own way"

echo "# 2. A new version of pdd changes both files too"
echo '$ pdd update'
"$work/target/debug/pdd" update > "$work/said" && { echo "the conflict was not reported" >&2; exit 1; }
report < "$work/said"

echo "# 3. The first file has both changes"
echo "\$ grep -e video -e Thank $format"
grep -e "Read the video" -e "Thank you" "$format" | sed 's/^/    /'
test "$(grep -c -e "Read the video first" -e "Thank you for your help" "$format")" = 2 || { echo "a change is lost" >&2; exit 1; }

echo "# 4. In the second one, both changed the same line. The user decides"
echo "\$ sed -n '/<<</,/>>>/p' $evidence"
sed -n '/^<<<<<<</,/^>>>>>>>/p' "$evidence" | sed 's/^/    /' | tee "$work/marks"
grep -q "timeout-minutes: 10" "$work/marks" && grep -q "timeout-minutes: 45" "$work/marks"

echo "# 5. Or git takes the whole update back"
echo '$ git restore . && git clean -fdq && git status --short'
git restore . && git clean -fdq
test -z "$(git status --short)" && echo "    nothing changed"
