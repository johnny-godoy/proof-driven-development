#!/bin/bash
# Show how pdd gives a task to a cloud session of its own, and takes only honest work back. A small program plays the cloud sessions here, so no
# subscription is used, and a local folder plays GitHub.
# It fails when the good work is not accepted, or when the work of a session that changed its own task is. Needs cargo, git and python3.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
PATH="$(realpath "${CARGO_TARGET_DIR:-target}")/debug:$PATH"
who=(-c user.name=x -c user.email=x@invalid)

mkdir -p "$work/shop/.pdd/gates" "$work/shop/.pdd/controls/price/no-price" "$work/shop/.claude/agents" "$work/shop/plan/operations"
cd "$work/shop"
printf '[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = "UTC"\n[review]\nmax_deferral_days = 30\n[plan]\nplanner = false\n[pool]\nsessions = 2\n[worker]\nplace = "cloud"\n' > pdd.toml
printf 'name = "price"\nkinds = ["code"]\nwhen = "every-commit"\ncost_rank = 1\ncommand = ["sh", "-c", "grep -q 5 *.txt"]\ninputs = []\nnegative_controls = ["no-price"]\n' > .pdd/gates/price.toml
echo none > .pdd/controls/price/no-price/a.txt
echo "Work." > .claude/agents/implementer.md
echo "Review." > .claude/agents/reviewer.md
printf 'plan/*\n!plan/operations/\n.pdd/work/\n' > .gitignore
for name in apples pears; do
    printf 'id = "%s"\nkind = "code"\nposition = "implementer"\ntask = "Write the price of %s."\ninputs = ["pdd.toml"]\noutputs = ["%s.txt"]\n' $name $name $name > plan/operations/$name.toml
done
git init -q -b main . && git add -A && git "${who[@]}" commit -qm "a shop"
git init -q --bare "$work/github"
git remote add origin "$work/github" && git push -q origin main

# One cloud session: it clones only its branch, works and pushes. The one for the pears changes its own task first.
session() {
    git clone -q --single-branch --branch "$2" "$work/github" "$work/$1" && cd "$work/$1"
    result=$(python3 -c 'import json; print(json.load(open(".pdd/brief.json"))["result_file"])')
    case $1 in *-implementer-*) echo 5 > "${1%%-*}.txt" ;; esac
    case $1 in pears-*) sed -i.old 's/the price of pears/anything/' .pdd/brief.json && rm .pdd/brief.json.old && git add -f .pdd/brief.json ;; esac
    echo '{"status":"done","outputs":[],"events":[],"notes":[],"concerns":[],"deviations":[],"findings":[],"open_questions":[]}' > "$result"
    git add -A && git add -f "$result" && git "${who[@]}" commit -qm work && git push -q origin "HEAD:$2"
}

echo "# 1. Two tasks, and pdd.toml says that sessions run in the cloud"
echo '$ grep -A1 worker pdd.toml'
grep -A1 worker pdd.toml
echo '$ pdd run'
pdd run > "$work/end" &
echo "# 2. Claude asks pdd which cloud sessions to start. Each one gets its own branch"
n=0
while true; do
    pdd handouts --wait 20 > "$work/next"
    python3 - "$work/next" > "$work/list" <<'PY'
import json, sys
for h in json.load(open(sys.argv[1]))["to_start"]:
    print(h["name"], h["branch"], h["title"], sep="\t")
PY
    [ -s "$work/list" ] || break
    while IFS=$'\t' read -r name branch title; do
        n=$((n + 1))
        echo "    start \"$title\""
        pdd handouts --started "$name" "session-$n" > /dev/null
        (session "$name" "$branch") &
    done < "$work/list"
done
wait
echo "# 3. The session for the apples did its task, and another one reviewed it. The one for the pears changed its own task"
python3 - "$work/end" plan/pending.jsonl <<'PY'
import json, sys
ends = {o["operation"]: o["end"] for o in json.load(open(sys.argv[1]))["operations"]}
for name, end in ends.items():
    print(f"    {name}: {end}")
why = json.loads(open(sys.argv[2]).readline())["why"]
print("# 4. So pdd refused the pears, and says why")
print("    " + why.splitlines()[-1].split(": ", 1)[-1])
ok = ends == {"apples": "done", "pears": "blocked"} and "changed .pdd/brief.json" in why
sys.exit(0 if ok else "pdd did not judge the two as it should")
PY
[ "$n" -eq 3 ] || { echo "expected 3 sessions, and $n started" >&2; exit 1; }
