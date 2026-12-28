#!/bin/sh
# The gates of the test unit: gate.sh STEP. A mutant holds a word, and the statements kill it when they hold the word too.
[ -f IS_CONTROL ] && exit 1
[ "$PDD_UNIT" = holders ] || exit 2
case $1 in
    spec) [ ! -f never ] && ! grep -q bad core/src/holders/spec.rs ;;
    statements) grep -q by statements/holders/one.rs ;;
    attack) [ -n "$(git diff --name-only --diff-filter=A "$PDD_STEP_BASE" HEAD -- mutants/)" ] ;;
    kill)
        found=0
        for m in mutants/holders/*.rs; do
            word=$(sed -n 's/^word: //p' "$m")
            [ "$word" = crash ] && exit 2
            grep -qx "$word" statements/holders/one.rs || { echo "survivor: $word"; found=1; }
        done
        # The last mutant, for the page.
        [ $found = 0 ] && echo "rejects: statements/holders/one.rs $m"
        exit $found ;;
    # The base branch can bring a rule that the code must keep.
    # A project can ask how a visible change is shown.
    code) if [ -f wants-shown ] && ! git diff --quiet "$PDD_STEP_BASE" HEAD; then
            git log --format='%(trailers:key=Shown-By,valueonly)' "$PDD_STEP_BASE..HEAD" | grep . || exit 1
        fi
        ! grep -q bad core/src/holders/decide.rs && { [ ! -f rule ] || grep -qf rule core/src/holders/decide.rs; } ;;
esac
