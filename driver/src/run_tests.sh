#!/bin/sh
# The gate "tests": run the tests of this project. `pdd init` wrote this file; it is yours to change.
#
#     sh {base}/.pdd/run_tests.sh TEST_COMMAND
#
# The driver starts this copy from {base}, a clean checkout of the base commit, so a session cannot change it. The working
# directory is the change to check, or a negative control: a directory in {base}/.pdd/controls/ with
#
#   content  a file that breaks the tests. It has this name here, so that no test tool finds it
#   path     where to put it in a copy of the project
#   expect   one line of text that the tests must then print
#
# Exit code 0 is pass and 1 is fail. Everything else means that there is no result, for example because the shell cannot
# start the command. A control counts as rejected only when the tests print the text, so that a failure for another reason
# is not taken for a working gate.
set -u

no_result() {
    echo "pdd: $1"
    exit 2
}

# From 129 on, a signal ended the command. No signal has a number above 64.
started() {
    [ "$1" -ne 126 ] && [ "$1" -ne 127 ] && { [ "$1" -le 128 ] || [ "$1" -gt 192 ]; }
}

base=$(cd "$(dirname "$0")/.." && pwd -P) || no_result "no base"
here=$(pwd -P) || no_result "no working directory"

case "$here/" in
"$base/.pdd/controls/"*) ;;
*)
    sh -c "$1"
    code=$?
    [ "$code" -eq 0 ] && exit 0
    started "$code" && exit 1
    no_result "the shell cannot start the test command, or a signal ended it (exit code $code)"
    ;;
esac

temp=$(mktemp -d "${TMPDIR:-/tmp}/pdd.XXXXXX") && temp=$(cd "$temp" && pwd -P) || no_result "no temporary directory"
trap 'rm -rf "${temp:?}"' EXIT
project="$temp/project"
mkdir "$project" && cp -R "$base/." "$project/" || no_result "cannot copy the project"
if [ -f "$here/path" ]; then
    path=$(cat "$here/path")
    dir=$(dirname "$path")
    mkdir -p "$project/$dir" || no_result "cannot make the directory of $path"
    # A link would lead out of the copy.
    case "$(cd "$project/$dir" && pwd -P)/" in
    "$project/"*) ;;
    *) no_result "$path is behind a link" ;;
    esac
    [ ! -L "$project/$path" ] || no_result "$path is a link"
    [ ! -d "$project/$path" ] || no_result "$path is a directory"
    cp "$here/content" "$project/$path" || no_result "cannot write $path"
fi
(cd "$project" && sh -c "$1") > "$temp/output" 2>&1
code=$?
cat "$temp/output"
prints_text() {
    [ -s "$here/expect" ] && grep -qF -e "$(cat "$here/expect")" "$temp/output"
}
if [ "$code" -eq 0 ]; then
    prints_text && no_result "the tests pass, and they print the text all the same, so it does not show why they fail"
    exit 0
fi
started "$code" || no_result "the shell cannot start the test command, or a signal ended it (exit code $code)"
prints_text && exit 1
no_result "the tests fail, but they do not print the text"
