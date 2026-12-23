#!/bin/sh
# A stand-in for `claude -p` in the tests of the operation loop (driver/tests/operation.rs).
# Usage: stub-claude.sh MODE PROMPT, where PROMPT is "Read <brief> and do exactly what it says."
# It writes answer.txt, which the test gate reads, and the result file that the brief names.
mode=$1
prompt=$2
brief=$(printf '%s' "$prompt" | sed 's/^Read \(.*\) and do exactly what it says\..*$/\1/')
result=$(tr -d '\n' < "$brief" | sed 's/.*"result_file": *"\([^"]*\)".*/\1/')
retry=$(tr -d '\n' < "$brief" | grep -c '"failure_log": *"')
write() {
    mkdir -p "$(dirname "$result")"
    printf '{"status":"%s","outputs":[],"events":[],"notes":[],"concerns":[],"deviations":[],"findings":[],"open_questions":[]}\n' "$1" > "$result"
}
case $mode in
    pass) echo yes > answer.txt; write done ;;
    fail) echo no > answer.txt; write done ;;
    fail-then-pass)
        if [ "$retry" -gt 0 ]; then echo yes > answer.txt; else echo no > answer.txt; fi
        write done ;;
    need-info) write need-info ;;
    invalid) mkdir -p "$(dirname "$result")"; echo '{"status":"done"}' > "$result" ;;
    sleep) sleep 5 ;;
    writes-plan) echo yes > answer.txt; echo '{}' > ../../../plan/ops/op1.json.extra; write done ;;
esac
