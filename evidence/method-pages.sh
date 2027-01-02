#!/bin/bash
# Make the three pages of the method with their pictures, in docs/pages, and check them in a real browser.
# It fails when a page lost a word of its files, or does not work for everyone. Needs a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
python3 scripts/render_method.py docs/pages
node scripts/page_check/check.mjs docs/pages/*.html
