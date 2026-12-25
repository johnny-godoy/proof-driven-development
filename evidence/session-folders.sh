#!/bin/bash
# Show what each session of a unit finds in its folder, and which changes the driver takes: evidence/session-folders.html.
# The subject is the unit "ready" of this repository. It fails when a session finds a file that must be hidden from it,
# or cannot build the crate in its folder. Needs cargo and Verus (VERUS).
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
cat > "$work/ready.toml" <<'T'
id = "ready"
purpose = "Which operations may start."
requirements = ["proposals/0011-several-operations-at-once.md"]
directory = "core/src/ready"
functions = ["ready"]
inputs = ["Cargo.toml", "Cargo.lock", "core", "statements"]
T
python3 evidence/render_session_folders.py "$work/ready.toml" evidence/session-folders.html
