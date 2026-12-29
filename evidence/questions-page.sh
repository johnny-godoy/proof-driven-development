#!/bin/bash
# Show that one page collects everything that waits for you, and that pdd takes your answers from it: run the real driver, click
# through the real page in a browser, and make evidence/questions-page.mp4 (and .html, the page itself).
# It fails when the driver or the page does not do what a caption says. Needs cargo, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
node evidence/make_questions_video.mjs "${CARGO_TARGET_DIR:-target}/debug/pdd" evidence/questions-page.mp4
node scripts/page_check/check.mjs evidence/questions-page.html
