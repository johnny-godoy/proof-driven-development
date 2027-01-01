#!/bin/bash
# Show an interview: the real driver makes the pages of three rounds, a browser answers them, and pdd checks the files at the end.
# Makes evidence/interview.mp4 and evidence/interview.html (the last page). The part of Claude is a stand-in.
# It fails when the driver or a page does not do what a caption says. Needs cargo, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
node evidence/make_interview_video.mjs "${CARGO_TARGET_DIR:-target}/debug/pdd" evidence/interview.mp4
node scripts/page_check/check.mjs evidence/interview.html
