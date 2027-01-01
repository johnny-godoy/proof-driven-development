#!/bin/bash
# Show that pdd takes your answer while it keeps running: run the real driver, and make evidence/answer-during-a-run.mp4.
# It fails when the driver does not do what a caption says. Needs cargo, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
record=$(mktemp)
python3 evidence/record_answer_during_a_run.py "${CARGO_TARGET_DIR:-target}/debug/pdd" "$record"
node evidence/make_video.mjs "$record" evidence/answer-during-a-run.mp4
