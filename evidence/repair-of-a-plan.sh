#!/bin/bash
# Show the proved check of a repaired plan. The task "search" is stuck. One repair splits it and is allowed. The others lose a
# task, lose a wait, change a protected file, go in a circle, or are the second try, and the check refuses them. The driver does not
# use this check yet. It fails when the check gives another answer. Needs cargo, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
answers=$(mktemp)
trap 'rm "$answers"' EXIT
cargo run -q --locked -p pdd-driver --example repair_of_a_plan > "$answers"
node evidence/make_repair_video.mjs "$answers" evidence/repair-of-a-plan.mp4
