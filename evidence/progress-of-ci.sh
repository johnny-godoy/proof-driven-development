#!/bin/bash
# Show the comment that says how far CI is. A real run of our CI, in which a test failed, is played again, and the real program writes
# its comment for it. The error stands in the pull request half an hour before CI ends. It fails when the program writes a second
# comment, or shows the error late. Needs python3, ffmpeg and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
texts=$(mktemp)
trap 'rm "$texts"' EXIT
python3 evidence/record_ci_progress.py > "$texts"
node evidence/make_ci_progress_video.mjs "$texts" evidence/progress-of-ci.mp4
