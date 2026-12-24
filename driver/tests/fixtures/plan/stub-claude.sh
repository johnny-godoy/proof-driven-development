#!/bin/sh
# A stand-in for `claude -p` in the tests of the whole plan (driver/tests/plan.rs).
# Usage: stub-claude.sh NOTES "a=MODE b=MODE" PROMPT. NOTES is a directory outside the repository. Each session writes
# "+operation position" to NOTES/sessions when it starts and "-operation position" when it ends.
notes=$1
modes=$2
brief=$(printf '%s' "$3" | sed 's/^Read \(.*\) and do exactly what it says\..*$/\1/')
field() { tr -d '\n' < "$brief" | sed "s/.*\"$1\": *\"\([^\"]*\)\".*/\1/"; }
op=$(field operation)
position=$(field position)
result=$(field result_file)
mode=pass
for m in $modes; do case $m in "$op="*) mode=${m#*=} ;; esac; done
write() {
    mkdir -p "$(dirname "$result")"
    printf '{"status":"%s","outputs":[],"events":[],"notes":[],"concerns":[],"deviations":[],"findings":[],"open_questions":[]}\n' "$1" > "$result"
}
echo "+$op $position" >> "$notes/sessions"
if [ "$position" != reviewer ]; then
    case $mode in
        pass) echo yes > "$op.txt" ;;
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
        tamper) sleep 0.3; echo x > ../../../plan/extra; echo yes > "$op.txt" ;;
        hang) echo $$ >> "$notes/pids"; sleep 60 ;;
    esac
fi
write done
echo "-$op $position" >> "$notes/sessions"
