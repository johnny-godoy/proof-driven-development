#!/bin/bash
# Show what pdd does when a task needs work that another task of the plan does: it lets the stuck task wait, shows that in the plan, and
# starts it again after you merged the other one. It runs the real driver and makes evidence/wait-for-another-task.mp4.
# It fails when the driver or the plan does not do what a caption says. Needs cargo, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
node evidence/make_wait_video.mjs "${CARGO_TARGET_DIR:-target}/debug/pdd" evidence/wait-for-another-task.mp4
