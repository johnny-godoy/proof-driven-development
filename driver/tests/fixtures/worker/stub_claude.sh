#!/bin/sh
# A stub in place of `claude` for driver/tests/worker.rs. Usage: stub_claude.sh <mode> <prompt>.
# The prompt is the last argument: "Read <brief path> and do exactly what it says." The stub takes the brief path from
# it, reads `result_file` from the brief, and acts as <mode> says. It writes prose to stdout, which the driver must
# never read.
set -eu
mode=$1
for last in "$@"; do :; done
brief=${last#Read }
brief=${brief%% and do exactly what it says.*}
result=$(sed -n 's/^ *"result_file": "\(.*\)",\{0,1\}$/\1/p' "$brief")
echo "I am done. Here is my long prose answer, which the driver ignores."

write() {
    mkdir -p "$(dirname "$2")"
    cat > "$2" <<JSON
{"status": "$1", "outputs": ["core/src/example.rs"], "events": [$3], "notes": [], "concerns": [],
 "deviations": [${4:-}], "findings": [], "open_questions": []}
JSON
}

case $mode in
    done) write done "$result" "" ;;
    need-info-status) write need-info "$result" "" ;;
    need-info-event) write done "$result" '"need-info"' ;;
    none) ;;
    invalid) mkdir -p "$(dirname "$result")"; echo '{"status": "done"}' > "$result" ;;
    not-json) mkdir -p "$(dirname "$result")"; echo 'Status: done' > "$result" ;;
    wrong-place) write done "elsewhere/result.json" "" ;;
    slow) sleep 5; write done "$result" "" ;;
    slow-child) (sleep 1; write done "$result" "") & sleep 5 ;;
    failed) write failed "$result" "" ;;
    deviation) write done "$result" "" '"skipped the proof"' ;;
    leaves-child) write done "$result" ""; (sleep 1; echo late > late.txt) & ;;
    exit-nonzero) write done "$result" ""; exit 3 ;;
    *) echo "unknown mode $mode" >&2; exit 2 ;;
esac
