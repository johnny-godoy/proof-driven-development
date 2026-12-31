#!/bin/bash
# Show that a problem which you postpone becomes a task, comes back by itself, and stops other changes of its files after its date:
# run the real driver, click through the real page, and make evidence/postponed-problem.mp4.
# It fails when the driver or the page does not do what a caption says. Needs cargo, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
node evidence/make_postponed_video.mjs "${CARGO_TARGET_DIR:-target}/debug/pdd" evidence/postponed-problem.mp4
