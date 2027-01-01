#!/bin/bash
# Show that the driver takes a unit from its file to the finished code: run the real driver, and make evidence/unit-loop-run.mp4.
# It fails when the driver does not do what a caption says. Needs cargo, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
record=$(mktemp)
python3 evidence/record_unit_loop_run.py "${CARGO_TARGET_DIR:-target}/debug/pdd" "$record"
node evidence/make_unit_loop_video.mjs "$record" evidence/unit-loop-run.mp4
