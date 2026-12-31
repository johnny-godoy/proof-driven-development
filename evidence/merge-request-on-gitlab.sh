#!/bin/bash
# Show pdd on GitLab. One command sets up a small Python project. Then the jobs that pdd wrote judge a good and a bad merge request,
# and make the page with the evidence, which the merge request links to. No GitLab runs here: gitlab-ci-local reads the same files,
# checks them against the schema of GitLab, and runs the jobs on this computer. It fails when the bad change passes, or when the page
# lacks the evidence. Needs cargo, git, rsync, python3, npm, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
repo=$PWD
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/gitlab_check
export PYTHONDONTWRITEBYTECODE=1 CHROME="${CHROME:-/opt/pw-browsers/chromium}"

# This computer has what the jobs install, so these stand in for the commands that install.
mkdir "$work/bin"
ln -s "$pdd" "$work/bin/pdd"
ln -s "$CHROME" "$work/bin/chromium"
printf '#!/bin/sh\nexit 0\n' | tee "$work/bin/apt-get" > "$work/bin/cargo"
chmod +x "$work/bin/apt-get" "$work/bin/cargo"
export GIT_CONFIG_GLOBAL="$work/gitconfig"
git config --global user.name x && git config --global user.email x@invalid
# The repository on GitLab is a directory here.
git config --global "url.file://$work/remote.git.insteadOf" "git@gitlab.com:somebody/shop.git"
git init -q --bare "$work/remote.git"

git init -q -b main "$work/shop"
cd "$work/shop"
mkdir tests templates
echo 'def total(prices): return sum(prices)' > shop.py
printf 'import unittest\nfrom shop import total\n\nclass Total(unittest.TestCase):\n    def test_two_prices(self):\n        self.assertEqual(total([2, 3]), 5)\n' > tests/test_total.py
echo '<h1>Shop</h1>' > templates/home.html
git remote add origin git@gitlab.com:somebody/shop.git
git add -A && git commit -q -m "a shop"
printf 'import unittest\n\nclass Control(unittest.TestCase):\n    def test_pdd_control(self):\n        self.fail("this control must fail")\n' > "$work/control.py"

echo "# 1. One command sets up a project. Its address says that it is on GitLab"
echo '$ git remote get-url origin'
echo "    $(git config remote.origin.url)"
echo '$ pdd init --test "python3 -m unittest discover tests" --visible templates/ ...'
"$pdd" init --test "python3 -m unittest discover tests" --broken "$work/control.py" --as tests/test_pdd_control.py \
    --says "this control must fail" --visible templates/ --time-zone UTC > "$work/said" || { cat "$work/said" >&2; exit 1; }
git ls-files --others --exclude-standard | grep gitlab | sed 's/^/    /'
printf '__pycache__/\n.gitlab-ci-local/\n' >> .gitignore  # the last one is only for the stand-in for GitLab
git add -A && git commit -q -m "pdd" && git push -q origin main

# Run one job as GitLab does for a merge request.
job() {
    PATH="$work/bin:$PATH" node "$repo/scripts/gitlab_check/node_modules/gitlab-ci-local/dist/index.js" \
        --force-shell-executor --no-shell-isolation --color=false --ignore-predefined-vars CI_PIPELINE_SOURCE,CI_PROJECT_ID --variable CI_PIPELINE_SOURCE=merge_request_event \
        --variable CI_MERGE_REQUEST_TARGET_BRANCH_NAME=main --variable CI_MERGE_REQUEST_PROJECT_ID=7 --variable CI_PROJECT_ID=7 \
        "$1" > "$work/log" 2>&1
}
change() { git checkout -q -B change main; echo "# $1"; }

change "2. A merge request makes the title bigger, and says how it is shown"
echo '<h1>Big shop</h1>' > templates/home.html
printf '#!/bin/bash\n# The page of the shop has a new title.\necho "# The new title"\necho "$ grep h1 templates/home.html"\ngrep h1 templates/home.html\n' > evidence/new-title.sh
git add -A && git commit -q -m "a bigger shop" -m "Shown-By: evidence/new-title.sh"
job pdd-gates || { cat "$work/log" >&2; exit 1; }
cat .pdd/work/gates.txt
job pdd-evidence || { cat "$work/log" >&2; exit 1; }
grep -q 'src="data:video/mp4' .pdd/work/evidence.html && grep -q "The page of the shop has a new title" .pdd/work/evidence.html
cp .pdd/work/evidence.html "$repo/evidence/merge-request-on-gitlab-page.html"

change "3. Another one breaks the sum, and changes the page without evidence"
echo 'def total(prices): return len(prices)' > shop.py
echo '<h1>Shop!</h1>' > templates/home.html
git add -A && git commit -q -m "another sum"
if job pdd-gates; then echo "the bad change passed" >&2; exit 1; fi
sed -n '/^| /p; $p' .pdd/work/gates.txt
grep -q '^| fail | shown' .pdd/work/gates.txt && grep -q '^| fail | tests' .pdd/work/gates.txt
