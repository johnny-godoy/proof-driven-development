#!/bin/bash
# Show the text that pdd writes for a pull request. A stand-in session does one task in a project from the template: the desk of a
# library uses other words for a member who owes money, and a claim about it changes too. pdd fills in the levels from the checks,
# and marks the words of the session. It fails when a level or a row is missing. Needs cargo, VERUS, python3 and a network for the
# pinned Copier, or COPIER.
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

mkdir -p .claude/agents plan/operations
echo "You write the code." > .claude/agents/implementer.md
echo "You review." > .claude/agents/reviewer.md
cat > plan/operations/name-the-debt-first.toml <<'EOF'
id = "name-the-debt-first"
kind = "code"
position = "implementer"
task = "The claim about a refused member says that the desk names the debt before anything else."
inputs = []
outputs = ["claims/a-refused-member-hears-the-reason.toml"]
EOF
cat > "$work/session.py" <<'EOF'
import json, re, sys
from pathlib import Path
brief = json.loads(Path(re.match(r"Read (.*) and do exactly", sys.argv[1])[1]).read_text())
result = {k: [] for k in ("outputs", "events", "notes", "concerns", "deviations", "findings", "open_questions")} | {"status": "done"}
if brief["position"] == "implementer":
    claim = Path("claims/a-refused-member-hears-the-reason.toml")
    claim.write_text(claim.read_text().replace("The desk names the debt.", "The desk names the debt first."))
    result["notes"] = ["The claim now says that the debt comes first."]
    result["concerns"] = ["Should the desk also name the sum?"]
Path(brief["result_file"]).write_text(json.dumps(result))
EOF
python3 - "$work/session.py" <<'EOF'
import re, sys
text = open("pdd.toml").read()
text = re.sub(r"(?ms)^command = \[.*?\]$", f'command = ["python3", "{sys.argv[1]}"]', text, count=1)
open("pdd.toml", "w").write(text)
EOF
commit "a task"
"$pdd" run name-the-debt-first > "$work/end" || { cat "$work/end" >&2; exit 1; }
printf '# A session finished a task. pdd writes the text for the pull request.\n$ pdd pull-request name-the-debt-first\n'
"$pdd" pull-request name-the-debt-first > "$work/said"
python3 - "$work/said" "$work/text" <<'EOF'
import json, shutil, sys
from pathlib import Path
said = json.loads(Path(sys.argv[1]).read_text())
print(f"branch: {said['branch']}\ntitle:  {said['title']}\ntext:\n")
shutil.move(said["text"], sys.argv[2])
Path(said["text"]).parent.rmdir()
EOF
sed 's/^/    /' "$work/text"
grep -q "MISSING: A member who owes money gets no book, and hears why. Its parts: rule: PROVEN ON CODE" "$work/text"
grep -q "words: SAMPLED ON CODE. The desk names the debt first" "$work/text"
