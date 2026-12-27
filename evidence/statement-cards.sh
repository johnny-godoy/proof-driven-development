#!/bin/bash
# Show the cards on which you approve the statements of a unit: run the real driver, and make evidence/statement-cards.html, the
# page of `pdd questions`, with a picture of it (.jpg). The statements, the wrong versions and the verdicts are real ones of the unit
# `unit_loop`. The sessions are a stand-in that hands them in. It fails when a card does not say what the verifier said, or when
# the page does not name exactly the protected files that changed since the approval before.
# Needs cargo, the verifier (VERUS) and a browser (CHROME).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q --locked -p pdd-driver
npm ci --silent --ignore-scripts --no-audit --no-fund --prefix scripts/page_check
python3 evidence/make_statement_cards.py "${CARGO_TARGET_DIR:-target}/debug/pdd" evidence/statement-cards.html
node evidence/picture_of_statement_cards.mjs evidence/statement-cards.html
node scripts/page_check/check.mjs evidence/statement-cards.html
