#!/bin/bash
# Show how one command sets up a repository. A small Python project on GitHub gets its gate, CI, the format of a pull request, and the
# check that a visible change has evidence. Then CI judges a good change and a bad one, with the same line that its workflow runs.
# It fails when a file of the project changed, or when the bad change passes. Needs cargo, git and python3.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
PATH="$(realpath "${CARGO_TARGET_DIR:-target}")/debug:$PATH"
export PYTHONDONTWRITEBYTECODE=1
git init -q -b main "$work/shop"
cd "$work/shop"
commit() { git add -A && git -c user.name=x -c user.email=x@invalid commit -q -m "$1"; }

mkdir tests templates
echo 'def total(prices): return sum(prices)' > shop.py
printf 'import unittest\nfrom shop import total\n\nclass Total(unittest.TestCase):\n    def test_two_prices(self):\n        self.assertEqual(total([2, 3]), 5)\n' > tests/test_total.py
echo '<h1>Shop</h1>' > templates/home.html
printf '__pycache__/\n' > .gitignore
git remote add origin git@github.com:somebody/shop.git
commit "a shop"
printf 'import unittest\n\nclass Control(unittest.TestCase):\n    def test_pdd_control(self):\n        self.fail("this control must fail")\n' > "$work/control.py"

echo "# 1. A Python project on GitHub, before pdd"
git ls-files | sed 's/^/    /'
echo "# 2. One command tries the tests, and writes the files"
echo '$ pdd init --test "python3 -m unittest discover tests" --broken control.py --as tests/test_pdd_control.py \'
echo '      --says "this control must fail" --visible templates/'
pdd init --test "python3 -m unittest discover tests" --broken "$work/control.py" --as tests/test_pdd_control.py \
    --says "this control must fail" --visible templates/ --time-zone UTC > "$work/said" || { cat "$work/said" >&2; exit 1; }
test -z "$(git diff --name-only)" || { echo "a file of the project changed" >&2; exit 1; }
echo
echo "# 3. The new files. No file of the project changed (the examples of bad work are left out here)"
git ls-files --others --exclude-standard | grep -v '^\.pdd/controls/' | sed 's/^/    /'
echo
echo "# 4. .gitignore was there before, so pdd only says what to add"
python3 - "$work/said" <<'EOF' | tee -a .gitignore | sed 's/^/    /'
import json, sys
for file in json.load(open(sys.argv[1]))["not_written"]:
    print(file["content"], end="")
EOF
commit "pdd"

# The line of the workflow, taken from the file itself.
line=$(grep -A1 'ci_setup.sh$' .github/workflows/pdd.yml | sed 's/^ *//; s/ | tee.*//')
export BASE=main
change() { git checkout -q -B change main; printf '\n# %s\n$ pdd ci --base main\n\n' "$1"; }

change "5. A pull request adds a function. CI on GitHub runs the gates"
echo 'def cheapest(prices): return min(prices)' >> shop.py && commit "the cheapest price"
eval "$line"
change "6. A pull request breaks the sum, and changes the page without evidence"
echo 'def total(prices): return len(prices)' > shop.py
echo '<h1>Big shop</h1>' > templates/home.html && commit "a bigger shop"
if eval "$line" > "$work/ci"; then echo "the bad change passed" >&2; exit 1; fi
sed -n '/^| /p; $p' "$work/ci"
grep -q '^| fail | shown' "$work/ci" && grep -q '^| fail | tests' "$work/ci"
