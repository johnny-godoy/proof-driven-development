#!/bin/bash
# Show the gates of a unit in a new project that has no unit yet. Each gate refuses its examples of bad work, for the reason that
# the example names, and accepts a good unit. It fails when a gate gives another answer. Needs cargo, VERUS and python3.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
git init -q "$work/project"
cd "$work/project"
echo '[ ! -e broken ] || { echo it is broken; exit 1; }' > test.sh && echo x > "$work/broken"
git add -A && git -c user.name=x -c user.email=x@invalid commit -q -m "the project"
"$pdd" init --test "sh {base}/test.sh" --broken "$work/broken" --as broken --says "it is broken" --time-zone UTC --proofs --ci none \
    > "$work/init" || { cat "$work/init" >&2; exit 1; }
echo "# A new project. Its core has no unit:"
ls core/src | sed 's/^/    /'

export PYTHONDONTWRITEBYTECODE=1
for step in spec statements attack kill code; do
    printf '\n# The gate for the step "%s"\n' "$step"
    for example in .pdd/controls/unit-"$step"/*/; do
        code=0
        (cd "$example" && python3 "$work/project/.pdd/tools/unit_gate.py" "$step") > "$work/said" 2>&1 || code=$?
        if [ "$code" != 1 ]; then
            echo "$example ended with $code, not with 1" >&2
            exit 1
        fi
        expect=$(sed -n 's/^expect = "\(.*\)"$/\1/p' "$example/control.toml")
        printf '    refuses  %-42s %s\n' "$(basename "$example" | tr - ' ')" "$(grep -F -m1 -- "$expect" "$work/said" | cut -c1-110)"
    done
    cp -r . "$work/good" && cp -r .pdd/tools/example_unit/. "$work/good/"
    (cd "$work/good" && PDD_UNIT=library python3 .pdd/tools/unit_gate.py "$step") > "$work/said" 2>&1 || { cat "$work/said" >&2; exit 1; }
    rm -rf "$work/good"
    echo "    accepts  a good unit"
done
