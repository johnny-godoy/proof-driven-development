#!/bin/bash
# Show how a visible change gets its evidence in a new project from the template. A stand-in session changes a page and first says
# nothing about it, so the gate sends it back. Then it names a script, pdd writes that into the commit, and CI's script makes the
# text of the comment. It fails when the first try passes, or when the comment lacks the evidence. Needs cargo, npm, ffmpeg, a browser (CHROME), python3 and a
# network for the pinned Copier, or COPIER.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
copier="${COPIER:-$(bash stage0/install_copier.sh "$work/copier")}"
git clone -q . "$work/pdd" 2>/dev/null
git -C "$work/pdd" checkout -q -B main
git init -q -b main "$work/project"
cd "$work/project"
commit() { git add -A && git -c user.name=x -c user.email=x@invalid commit -q -m "$1"; }
export PYTHONDONTWRITEBYTECODE=1

"$copier" copy --quiet --defaults --data proofs=false --data "visible=src/pages/" --vcs-ref HEAD "git+file://$work/pdd" .
mkdir -p src/pages tests .claude/agents plan/operations
echo "<h1>Library</h1>" > src/pages/home.html
echo 'for t in tests/*.sh; do sh "$t" || exit 1; done' > test.sh
echo 'grep -q "<h1>" src/pages/home.html' > tests/home.sh
commit "the project"
echo 'echo "pdd_control fails"; exit 1' > "$work/control.sh"
"$pdd" init --test "sh {base}/test.sh" --broken "$work/control.sh" --as tests/pdd_control.sh --says "pdd_control fails" --time-zone UTC > "$work/init" || { cat "$work/init"; exit 1; }
echo "You write the code." > .claude/agents/implementer.md
echo "You review." > .claude/agents/reviewer.md
cat > plan/operations/say-the-hours.toml <<'EOF'
id = "say-the-hours"
kind = "code"
position = "implementer"
task = "The page says when the library is open. The evidence shows the page."
inputs = []
outputs = ["src/pages/home.html", "evidence/opening-hours.sh"]
EOF
# In place of Claude: the first session forgets the evidence, and the second one writes it.
cat > "$work/session.py" <<'EOF'
import json, re, sys
from pathlib import Path
brief = json.loads(Path(re.match(r"Read (.*) and do exactly", sys.argv[1])[1]).read_text())
result = {k: [] for k in ("outputs", "events", "notes", "concerns", "deviations", "findings", "open_questions")} | {"status": "done"}
if brief["position"] == "implementer":
    Path("src/pages/home.html").write_text("<h1>Library</h1>\n<p>Open from 9 to 17.</p>\n")
    if "failure_log" in brief:
        Path("evidence/opening-hours.sh").write_text("#!/bin/bash\n# The page now says when the library is open.\n"
                                                     "grep Open src/pages/home.html\n")
        result["shown_by"] = "evidence/opening-hours.sh"
Path(brief["result_file"]).write_text(json.dumps(result))
EOF
python3 - "$work/session.py" <<'EOF'
import re, sys
text = open("pdd.toml").read()
text = re.sub(r"(?ms)^command = \[.*?\]$", f'command = ["python3", "{sys.argv[1]}"]', text, count=1)
open("pdd.toml", "w").write(text)
EOF
commit "a task"
base=$(git rev-parse HEAD)
printf '# The project says that a change in src/pages/ is visible:\n%s\n\n' "$(grep ^paths trusted.toml)"

"$pdd" run say-the-hours > "$work/end" || { cat "$work/end" >&2; exit 1; }
printf '# The first session changed the page and said nothing about evidence. The gates of both sessions:\n'
python3 - <<'EOF'
import json
lines = [json.loads(line) for line in open("plan/events.jsonl")]
runs = [e["content"] if isinstance(e.get("content"), dict) else e for e in lines]
gates = [(r["gate"], r["result"]) for r in runs if r.get("gate")]
for gate, result in gates:
    print(f"    {gate}: {result}")
assert any(g == "shown" and r == "fail" for g, r in gates) and gates[-1][1] == "pass", gates
EOF
change=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["commit"])' "$work/end")
printf '\n# The second session named a script. pdd wrote the commit:\n'
git log -1 --format=%B "$change" | sed 's/^/    /'
git -c user.name=x -c user.email=x@invalid merge -q "$change"

npm ci --silent --ignore-scripts --no-audit --no-fund --prefix .pdd/tools/page_check
python3 .pdd/tools/evidence.py make --base "$base" "$work/out" > /dev/null
printf '# What the comment on the pull request then says:\n\n'
python3 -I - "$work/out" "$PWD/.pdd/tools" <<'EOF' | tee "$work/comment" | sed 's/^/    /'
import sys
from pathlib import Path
sys.path.insert(0, sys.argv[2])
import evidence
print(evidence.comment(evidence.checked(Path(sys.argv[1])), "0" * 40, "https://example.invalid", "https://example.invalid", "https://example.invalid"))
EOF
grep -q "Open from 9 to 17" "$work/comment"
