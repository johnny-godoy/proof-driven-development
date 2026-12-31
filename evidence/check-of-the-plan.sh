#!/bin/bash
# Show what `pdd check` prints for two small projects: one with a good plan, and one where two tasks wait for each other in a circle.
# It prints what the command says and its exit code, and it does not judge them. It fails when it cannot build pdd or cannot make a
# project. Run it with `bash evidence/check-of-the-plan.sh`. Needs cargo and git.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
test -x "$pdd"

# Make a project with a configuration that pdd accepts: one gate, and the bad example that this gate must refuse.
project() {
    mkdir -p "$1/.pdd/gates" "$1/.pdd/controls/no-no/says-no" "$1/plan/operations"
    cd "$1"
    cat > pdd.toml <<'TOML'
[budgets.retries]
code = 0
[humans.owner]
time_zone = "UTC"
[review]
max_deferral_days = 30
[worker]
command = ["claude", "-p"]
timeout_seconds = 60
TOML
    cat > .pdd/gates/no-no.toml <<'TOML'
name = "no-no"
kinds = ["code"]
when = "every-commit"
cost_rank = 1
command = ["sh", "-c", "if grep -qx no *.txt; then exit 1; fi"]
inputs = []
negative_controls = ["says-no"]
TOML
    echo no > .pdd/controls/no-no/says-no/x.txt
    echo start > start.txt
}

# Write one task of the plan: its id, and the ids that it waits for as a TOML list.
operation() {
    cat > "plan/operations/$1.toml" <<TOML
id = "$1"
kind = "code"
position = "implementer"
task = "Write yes."
inputs = ["start.txt"]
outputs = ["$1.txt"]
after = $2
TOML
}

# pdd reads the plan from the last commit, so commit everything.
save() {
    git init -q -b main
    git add -A
    git -c user.name=x -c user.email=x@invalid commit -q -m "a plan"
}

show() {
    local code=0
    echo '$ pdd check'
    "$pdd" check || code=$?
    echo "exit code: $code"
}

project "$work/good"
operation a '["b", "c"]'
operation b '[]'
operation c '[]'
save
echo '# 1. A good plan: "a" waits for "b" and "c"'
show
echo

project "$work/circle"
operation a '["b"]'
operation b '["a"]'
save
echo '# 2. A circle: "a" waits for "b", and "b" waits for "a"'
show
