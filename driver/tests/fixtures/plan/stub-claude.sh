#!/bin/sh
# A stand-in for `claude -p` in the tests of the whole plan (driver/tests/plan.rs).
# Usage: stub-claude.sh NOTES "a=MODE b=MODE" PROMPT. NOTES is a directory outside the repository. Each session writes
# The mode of every reviewer is review=MODE: pass, slow, hang, or finds-N, which has a finding until the owner decided N
# findings of a task that is no postponed problem, or finds-any, which always has one.
# The mode of every planner is plan=MODE, see below.
# "+operation position" to NOTES/sessions when it starts and "-operation position" when it ends.
notes=$1
modes=$2
brief=$(printf '%s' "$3" | sed 's/^Read \(.*\) and do exactly what it says\..*$/\1/')
field() { tr -d '\n' < "$brief" | sed "s/.*\"$1\": *\"\([^\"]*\)\".*/\1/"; }
op=$(field operation)
position=$(field position)
result=$(field result_file)
mode=pass
who=$op
[ "$position" = reviewer ] && who=review
[ "$position" = planner ] && who=plan
for m in $modes; do case $m in "$who="*) mode=${m#*=} ;; esac; done
findings=
write() {
    mkdir -p "$(dirname "$result")"
    printf '{"status":"%s","outputs":[],"events":[],"notes":[],"concerns":[],"deviations":[],"findings":[%s],"open_questions":[]}\n' "$1" "$findings" > "$result"
}
echo "+$op $position" >> "$notes/sessions"
if [ "$position" = reviewer ]; then
    case $mode in
        slow) sleep 0.5 ;;
        keep-brief) cp "$brief" "$notes/reviewer-brief" ;;
        hang) echo $$ >> "$notes/pids"; sleep 60 ;;
        finds-any) findings="\"$op.txt:1: a problem.\"" ;;
        finds-*)
            decided=$(grep -o 'Decision: ' "$brief" | wc -l)
            case $op in *-later-*) ;; *) [ "$decided" -ge "${mode#finds-}" ] || findings="\"$op.txt:1: problem $((decided + 1)).\"" ;; esac ;;
    esac
elif [ "$position" = planner ]; then
    # What the planner could read, for the tests.
    { cat block.md limits.md plan.md; find . -type f; cat files.txt; } > "$notes/planner-saw"
    new() { printf '[[task]]\nid = "%s"\nkind = "%s"\ntask = "Write %s."\ninputs = []\noutputs = ["%s"]\n' "$1" "${3:-code}" "$1" "${2:-$1.txt}"; }
    say() { printf 'repair = "%s"\nwhy = "It needs other work first."\n' "$1"; }
    case $mode in
        add) { say add-task; new first; } > repair.toml ;;
        wait-*) printf 'repair = "wait"\nwhy = "That work is in the plan."\nwait_for = ["%s"]\n' "${mode#wait-}" > repair.toml ;;
        first-then-wait-*) if [ "$op" = first ]; then printf 'repair = "wait"\nwhy = "W."\nwait_for = ["%s"]\n' "${mode#first-then-wait-}"
            else say add-task; new first; fi > repair.toml ;;
        answer-*)
            file=decisions/tax.md quote='Prices always include\ntax.'
            case ${mode#answer-} in
                wrong) quote='Prices never include tax.' ;; short) quote='Prices always' ;; old) file=decisions/old.md ;;
                task) file=plan/operations/a.toml quote='Write yes.' ;; gone) file=decisions/gone.md ;; out) file=decisions/../start.txt ;;
            esac
            printf 'repair = "answer"\nwhy = "You decided it."\nfile = "%s"\nquote = "%s"\n' "$file" "$quote" > repair.toml ;;
        nested) { say add-task; new "for-$op"; } > repair.toml ;;
        # `one` comes first, although it stands second.
        split) { say split; new two; echo 'after = ["one"]'; new one; } > repair.toml ;;
        many) { say split; new p1; new p2; new p3; new p4; new p5; } > repair.toml ;;
        two-as-one) { say add-task; new p1; new p2; } > repair.toml ;;
        protected) { say add-task; new gates .pdd/gates/no-no.toml; } > repair.toml ;;
        above-protected) { say add-task; new gates .pdd/; } > repair.toml ;;
        taken) { say add-task; new b; } > repair.toml ;;
        kind) { say add-task; new first first.txt nothing; } > repair.toml ;;
        form) echo 'repair = "remove-task"' > repair.toml ;;
        none) ;;
        link) echo x > "$notes/x"; ln -s "$notes/x" repair.toml ;;
        question) findings=; mkdir -p "$(dirname "$result")"
            printf '{"status":"need-info","outputs":[],"events":[],"notes":[],"concerns":[],"deviations":[],"findings":[],"open_questions":["With tax?"]}\n' > "$result"
            echo "-$op $position" >> "$notes/sessions"; exit 0 ;;
        slow) sleep 2; { say add-task; new first; } > repair.toml ;;
        hang) echo $$ >> "$notes/pids"; sleep 60 ;;
    esac
else
    case $mode in
        pass) echo yes >> "$op.txt" ;;
        no) echo no > "$op.txt" ;;
        # Stuck until the file of another task is there.
        needs-*) if [ -e "${mode#needs-}.txt" ]; then cat "${mode#needs-}.txt" >> "$op.txt"
            else write need-info; echo "-$op $position" >> "$notes/sessions"; exit 0; fi ;;
        # Go on only when the session of the other operation is there too.
        meet)
            : > "$notes/$op.here"
            n=0
            while [ "$(ls "$notes" | grep -c '\.here$')" -lt 2 ]; do
                n=$((n + 1)); [ "$n" -gt 100 ] && exit 0
                sleep 0.05
            done
            echo yes > "$op.txt" ;;
        slow) sleep 0.3; echo yes > "$op.txt" ;;
        long) sleep 2; echo yes > "$op.txt" ;;
        block) write need-info; echo "-$op $position" >> "$notes/sessions"; exit 0 ;;
        ask-once)
            if grep -q '"answer"' "$brief"; then echo yes > "$op.txt"
            else write need-info; echo "-$op $position" >> "$notes/sessions"; exit 0; fi ;;
        tamper) sleep 0.3; echo x > ../../../plan/extra; echo yes > "$op.txt" ;;
        nothing) ;;
        # A session that changes the task files that the driver wrote.
        rewrites) echo yes >> "$op.txt"; for f in plan/operations/*-later-*.toml; do [ ! -e "$f" ] || echo x > "$f"; done ;;
        # Only when another session works, because the driver starts none after it saw the file.
        stray)
            n=0
            while [ "$(grep -c '^+' "$notes/sessions")" -lt 2 ]; do
                n=$((n + 1)); [ "$n" -gt 200 ] && exit 0
                sleep 0.05
            done
            echo x > ../../../stray.txt
            echo yes > "$op.txt" ;;
        # What git writes when it cleans up the repository.
        cleanup) git update-server-info; echo yes > "$op.txt" ;;
        # The driver can kill a session in the middle of a git command.
        lock) : > "$(git rev-parse --git-path index.lock)"; echo yes > "$op.txt" ;;
        forge) sed -i.bak 's/"b.txt"/"zzz"/' ../../../plan/ops/b.json; echo yes > "$op.txt" ;;
        hang) echo $$ >> "$notes/pids"; sleep 60 ;;
    esac
fi
write done
echo "-$op $position" >> "$notes/sessions"
