#!/bin/bash
# Show the plan of this repository as `pdd plan` draws it, and the part of it that a pull request shows: run the real driver, click
# through the real page, and make evidence/picture-of-the-plan.mp4 (and .html, the page itself).
# It fails when the driver or the page does not do what a caption says. Needs cargo, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
node evidence/make_plan_video.mjs "${CARGO_TARGET_DIR:-target}/debug/pdd" evidence/picture-of-the-plan.mp4
node scripts/page_check/check.mjs evidence/picture-of-the-plan.html
