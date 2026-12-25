#!/bin/sh
# The gate "tests": run the tests of this project. `pdd init` wrote this file; it is yours to change.
#
#     sh {base}/.pdd/run_tests.sh TEST_COMMAND
#
# The driver starts this copy from {base}, a clean checkout of the base commit, so a session cannot change it. The working
# directory is the change to check, or a negative control: a directory in {base}/.pdd/controls/ with
#
#   files/   files to put over a copy of the project, so that its tests fail
#   expect   one line of text that the tests must then print
#
# Exit code 0 is pass and 1 is fail. Everything else means that there is no result, for example because a program is
# missing. A control counts as rejected only when the tests print the text, so that a failure for another reason, such as a
# download that does not work, is not taken for a working gate.
set -u
base=$(cd "$(dirname "$0")/.." && pwd -P) || exit 2
here=$(pwd -P) || exit 2

case "$here/" in
"$base/.pdd/controls/"*) ;;
*)
    sh -c "$1"
    code=$?
    [ "$code" -eq 0 ] && exit 0
    # From 126 on, the shell did not find or start the program, or a signal ended it.
    [ "$code" -lt 126 ] && exit 1
    exit 2
    ;;
esac

temp=$(mktemp -d) || exit 2
trap 'rm -rf "$temp"' EXIT
mkdir "$temp/project" && cp -R "$base/." "$temp/project/" && cp -R "$here/files/." "$temp/project/" || exit 2
(cd "$temp/project" && sh -c "$1") > "$temp/output" 2>&1
code=$?
cat "$temp/output"
[ "$code" -eq 0 ] && exit 0
[ "$code" -lt 126 ] || exit 2
[ -s "$here/expect" ] && grep -qF -e "$(cat "$here/expect")" "$temp/output" && exit 1
echo "the tests fail, but they do not print the text in $here/expect"
exit 2
