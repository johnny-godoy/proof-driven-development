#!/bin/bash
# Show the project template: make a project from it, change the project, change the template, and update the project. Then show that
# CI refuses a new script of pdd that no user would get. It fails when the update loses a change, or when nobody finds the script.
# Needs python3 and a network for the pinned Copier, or COPIER.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
copier="${COPIER:-$(bash stage0/install_copier.sh "$work/copier")}"
git clone -q . "$work/pdd" 2>/dev/null
# CI checks out no branch, and Copier finds a later version only on one.
git -C "$work/pdd" checkout -q -B main
as() { git -C "$1" -c user.name=x -c user.email=x@invalid commit -q --allow-empty -a -m "$2"; }

git init -q "$work/project"
cd "$work/project"
echo '# One command brings the files of pdd.'
echo '$ copier copy gh:johnny-godoy/proof-driven-development .'
"$copier" copy --quiet --defaults --vcs-ref HEAD "git+file://$work/pdd" .
git add -A && as . "the template"
git ls-files | sed 's/^/    /'

echo
echo "# You add a line to the format of your pull requests. Then pdd gets a new version of the same file."
file=.github/pull_request_template.md
echo '<!-- A line of the user -->' >> "$file" && as . "a change of the user"
sed -i '1i <!-- A line of the new version -->' "$work/pdd/$file" && as "$work/pdd" "a new version"
echo '$ copier update'
"$copier" update --quiet --defaults --vcs-ref HEAD
git diff --unified=0 -- "$file" | sed -n 's/^\([+-][^+-].*\)/    \1/p'
echo "# Your line is still there:"
grep -n "A line of the user" "$file" | sed 's/^/    /'
if ! grep -q "A line of the new version" "$file"; then
    echo "the update did not bring the new version" >&2
    exit 1
fi

cd "$work/pdd"
echo
echo "# An agent adds a script to the repository of pdd, and forgets the users:"
echo 'print("useful")' > scripts/new_improvement.py && git add scripts/new_improvement.py
echo '$ python3 stage0/run.py --gate reaches-users'
if python3 stage0/run.py --gate reaches-users; then
    echo "the gate accepted a script that no user gets" >&2
    exit 1
fi
