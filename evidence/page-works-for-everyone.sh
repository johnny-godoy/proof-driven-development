#!/bin/bash
# Show the check that a page works for everyone, in a project that uses pdd. A shop has a page to order something. The check finds what
# keeps people out: pale text, a field without a name, a button that is too small, and a focus that nobody sees. After a repair, it
# passes. The picture has both pages. It fails when the check misses one of the four, or refuses the repaired page. Needs cargo, git,
# npm and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
here=$PWD
cargo build -q --locked -p pdd-driver
pdd="$(realpath "${CARGO_TARGET_DIR:-target}")/debug/pdd"
git init -q -b main "$work/shop"
cd "$work/shop"
mkdir pages
cp "$here/scripts/page_check/own-page.html" pages/order.html
echo '[ ! -e broken ] || { echo it is broken; exit 1; }' > test.sh && echo x > "$work/broken"
git add -A && git -c user.name=x -c user.email=x@invalid commit -q -m "a shop"
"$pdd" init --test "sh {base}/test.sh" --broken "$work/broken" --as broken --says "it is broken" --time-zone UTC --ci none --visible pages/ \
    > "$work/said" || { cat "$work/said" >&2; exit 1; }
npm ci --ignore-scripts --no-audit --no-fund --prefix .pdd/tools/page_check > /dev/null

cp pages/order.html "$work/good.html"
sed -i -e 's|<label>Your name <input name="name" autocomplete="name"></label>|<p>Your name</p><input name="name">|' \
    -e 's|<input type="submit" value="Order">|<button style="min-height:0;padding:2px;font-size:11px">Order</button>|' \
    -e 's|<legend>|<legend style="color:#b5b5b5">|' -e 's|box-shadow: 0 0 0 3px #1a4d8f;|/* no focus */|' pages/order.html
cp pages/order.html "$work/bad.html"

echo "# 1. The page of a shop. It looks fine to somebody who sees well and uses a mouse"
echo '$ node .pdd/tools/page_check/check.mjs pages/order.html'
if node .pdd/tools/page_check/check.mjs pages/order.html > "$work/said"; then echo "the faults passed" >&2; exit 1; fi
sed 's/Elements must meet minimum color contrast ratio thresholds/the text is too pale/; /(dark)$/d' "$work/said"
for fault in color-contrast "has no name" "smaller than 24" "is not visible"; do
    grep -q "$fault" "$work/said" || { echo "the check missed: $fault" >&2; exit 1; }
done

echo "# 2. The same page after the repair"
cp "$work/good.html" pages/order.html
echo '$ node .pdd/tools/page_check/check.mjs pages/order.html'
node .pdd/tools/page_check/check.mjs pages/order.html

frame='style="width:470px;height:430px;border:1px solid #888"'
echo "<!doctype html><body style='font:20px sans-serif;margin:12px'><div style='display:flex;gap:16px'><div><b>Before: 4 kinds of faults</b><br><iframe $frame src=bad.html></iframe></div><div><b>After</b><br><iframe $frame src=good.html></iframe></div></div>" > "$work/both.html"
node .pdd/tools/page_check/picture.mjs "$work/both.html" "$here/evidence/page-works-for-everyone.jpg"
