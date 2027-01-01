#!/bin/bash
# Show that pdd does not ask you twice: a session asks what you decided before, and pdd answers with your exact words, which you check in
# the pull request. A quote that is not in your file is refused, and the question comes to you. It makes evidence/answer-from-a-decision.mp4.
# It fails when the driver or the page does not do what a caption says. Needs cargo, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
node evidence/make_answer_video.mjs "${CARGO_TARGET_DIR:-target}/debug/pdd" evidence/answer-from-a-decision.mp4
