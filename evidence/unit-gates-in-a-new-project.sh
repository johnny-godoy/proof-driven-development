#!/bin/bash
# Show the gates of a unit in a new project that has no unit yet. Each gate refuses its examples of bad work, for the reason that the
# example names, and accepts a good unit. It fails when a gate gives another answer. Needs VERUS, python3 and a network for the
# pinned Copier, or COPIER.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
copier="${COPIER:-$(bash stage0/install_copier.sh "$work/copier")}"
git clone -q . "$work/pdd" 2>/dev/null
git -C "$work/pdd" checkout -q -B main
git init -q "$work/project"
cd "$work/project"
"$copier" copy --quiet --defaults --vcs-ref HEAD "git+file://$work/pdd" .
echo "# A new project from the template. Its core has no unit:"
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
