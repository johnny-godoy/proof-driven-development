#!/bin/sh
# A stand-in for `claude -p` in the tests of the operation loop (driver/tests/operation.rs).
# Usage: stub-claude.sh MODE[/REVIEW] PROMPT, where PROMPT is "Read <brief> and do exactly what it says."
# It writes answer.txt, which the test gate reads, and the result file that the brief names.
mode=${1%%/*}
review=clean
case $1 in */*) review=${1#*/} ;; esac
prompt=$2
brief=$(printf '%s' "$prompt" | sed 's/^Read \(.*\) and do exactly what it says\..*$/\1/')
result=$(tr -d '\n' < "$brief" | sed 's/.*"result_file": *"\([^"]*\)".*/\1/')
retry=$(tr -d '\n' < "$brief" | grep -c '"failure_log": *"')
write() {
    mkdir -p "$(dirname "$result")"
    printf '{"status":"%s","outputs":[],"events":[],"notes":[],"concerns":[],"deviations":[],"findings":[],"open_questions":[]}\n' "$1" > "$result"
}
if grep -q '"position": *"reviewer"' "$brief"; then
    finding='"answer.txt:1: it says yes with no reason."'
    case $review in
        clean) findings= ;;
        findings) findings="$finding, \"answer.txt:1: a second one.\"" ;;
        findings-once) if grep -q '"decided"' "$brief"; then findings=; else findings=$finding; fi ;;
        no-result) exit 0 ;;
        failed) write failed; exit 0 ;;
        sleep) sleep 5 ;;
        sees-notes) if grep -rq SECRET-NOTE . ; then findings=$finding; else findings=; fi ;;
        fixes-code) echo changed > answer.txt; findings= ;;
    esac
    [ -s .pdd/change.diff ] && [ ! -e .git ] || exit 0
    mkdir -p "$(dirname "$result")"
    printf '{"status":"done","outputs":[],"events":[],"notes":[],"concerns":[],"deviations":[],"findings":[%s],"open_questions":[]}\n' "$findings" > "$result"
    exit 0
fi
case $mode in
    pass) echo yes > answer.txt; write done ;;
    fail) echo no > answer.txt; write done ;;
    fail-then-pass)
        if [ "$retry" -gt 0 ]; then echo yes > answer.txt; else echo no > answer.txt; fi
        write done ;;
    need-info) write need-info ;;
    with-notes) echo yes > answer.txt; write done; sed -i.bak 's/"notes":\[\]/"notes":["SECRET-NOTE"]/' "$result"; rm "$result.bak" ;;
    other-file) echo yes > answer.txt; echo x > other.txt; write done ;;
    other-file-then-not) echo yes > answer.txt; if [ "$retry" -gt 0 ]; then echo more > notes.tmp; rm notes.tmp; else echo x > other.txt; fi; write done ;;
    link) echo yes > real.txt; ln -s real.txt answer.txt; write done ;;
    appends) echo line >> log.txt; if [ "$(wc -l < log.txt)" -gt 1 ]; then echo yes > answer.txt; else echo no > answer.txt; fi; write done ;;
    invalid) mkdir -p "$(dirname "$result")"; echo '{"status":"done"}' > "$result" ;;
    sleep) sleep 5 ;;
    writes-plan) echo yes > answer.txt; echo '{}' > ../../../plan/ops/op1.json.extra; write done ;;
esac
