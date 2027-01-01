#!/bin/bash
# Show that pdd helps a stuck task by itself: a planner adds the missing task, both run, and you read one change. When a repair would
# touch a protected file, pdd refuses it and asks you. It runs the real driver, takes pictures of its pages, and makes evidence/planner.mp4.
# It fails when the driver or a page does not do what a caption says. Needs cargo, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
node evidence/make_planner_video.mjs "${CARGO_TARGET_DIR:-target}/debug/pdd" evidence/planner.mp4
