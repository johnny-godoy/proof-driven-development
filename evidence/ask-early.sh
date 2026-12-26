#!/bin/bash
# Show that the driver takes first what needs you soonest: run the real driver, and make evidence/ask-early.mp4.
# It fails when the driver does not do what a caption says. Needs cargo, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
record=$(mktemp)
python3 evidence/record_ask_early.py "${CARGO_TARGET_DIR:-target}/debug/pdd" "$record"
node evidence/make_ask_early_video.mjs "$record" evidence/ask-early.mp4
