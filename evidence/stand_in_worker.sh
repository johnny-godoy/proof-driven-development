#!/bin/sh
# Stands in for `claude -p` while a recording is made, so that a recording costs nothing and shows the same each time.
# The driver, the gates, the log and the commands in the recording are real. Usage: stand_in_worker.sh PROMPT
brief=$(printf '%s' "$1" | sed 's/^Read \(.*\) and do exactly what it says\..*$/\1/')
field() { tr -d '\n' < "$brief" | sed "s/.*\"$1\": *\"\([^\"]*\)\".*/\1/"; }
op=$(field operation)
result=$(field result_file)
finish() {
    mkdir -p "$(dirname "$result")"
    printf '{"status":"%s","outputs":[],"events":[],"notes":[],"concerns":[],"deviations":[],"findings":[],"open_questions":["Do we show prices with tax?"]}\n' "$1" > "$result"
    exit 0
}
if [ "$(field position)" = reviewer ]; then sleep 1; finish done; fi
if [ "$op" = search-page ]; then sleep 14; echo "a search page" > search.txt; finish done; fi
if grep -q '"answer"' "$brief"; then sleep 4; echo "prices with tax" > price.txt; finish done; fi
sleep 3
finish need-info
