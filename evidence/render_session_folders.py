#!/usr/bin/env python3
"""Make the page of evidence/session-folders.sh.

    python3 evidence/render_session_folders.py UNIT_FILE PAGE.html

Every cell comes from driver/examples/session_folders.rs, which makes the real folder and tries the change. The rules
below are written again here from proposal 0014, and the page is refused when the driver did something else.
"""

import html
import json
import subprocess
import sys

ROWS = [
    ("What to build", "proposals/0011-several-operations-at-once.md", "The requirements"),
    ("What to build", "core/src/ready/spec.rs", "The spec"),
    ("What to build", "statements/ready/{statement}", "A statement"),
    ("What to build", "core/src/ready/complete.rs", "Proofs about the spec and the statements"),
    ("The attack", "mutants/ready/{mutant}", "A mutant (a wrong version)"),
    ("The attack", "core/src/ready/candidates.toml", "Inputs for the mutants"),
    ("The code", "core/src/ready/decide.rs", "The code of the unit"),
    ("The rest", "core/src/facts/decide.rs", "Code of another unit, which the unit file names"),
    ("The rest", "driver/src/waits.rs", "Code that the unit file does not name"),
    ("The rest", "reports/2026-12-23-unit6.md", "The report on how the statements were made"),
]
NAMES = {
    "spec-writer": "Spec writer",
    "statement-writer": "Statement writer",
    "red-team": "Red team",
    "kill-writer": "Kill writer",
    "implementer": "Implementer",
    "reviewer": "Reviewer",
}
# "Must not see" in proposal 0014 and in the table of roles of docs/method.md, by row number.
# The proofs use the statements, so they stay out as long as the statements can still change.
MUST_NOT_SEE = {
    "spec-writer": {6, 4, 5, 2, 3},
    "statement-writer": {6, 4, 5, 3},
    "red-team": {6, 3},
    "kill-writer": {6},
    "implementer": {4, 5},
    "reviewer": {4, 5},
}
CELL = {
    "hidden": ("hidden", "Not there"),
    "reads": ("reads", "Reads"),
    "changes": ("changes", "May change"),
}
PAGE = """<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>What each session can see</title>
<style>
:root{color-scheme:light dark;--bg:#fbfaf7;--ink:#1f2328;--soft:#57606a;--line:#d5d2ca;--read:#e4ecf7;--change:#d8efdc;--card:#fff}
@media(prefers-color-scheme:dark){:root{--bg:#16181c;--ink:#e8e6e1;--soft:#a9b0b8;--line:#3a3f46;--read:#22344d;--change:#1f4429;--card:#1e2126}}
body{margin:0;background:var(--bg);color:var(--ink);font:16px/1.5 system-ui,sans-serif}
main{max-width:70rem;margin:auto;padding:2rem 1rem}
h1{font-size:1.7rem;margin:0 0 .5rem}p{max-width:44rem}
.scroll{overflow-x:auto;border:1px solid var(--line);border-radius:8px;background:var(--card)}
.scroll:focus-visible{outline:3px solid #3b82f6;outline-offset:2px}
table{border-collapse:collapse;width:100%;min-width:56rem}
th,td{padding:.6rem;border-bottom:1px solid var(--line);text-align:left;vertical-align:top}
tr:last-child>*{border-bottom:0}
code{display:block;color:var(--soft);font-size:.78rem;overflow-wrap:anywhere;font-weight:400}
tbody th{font-weight:600;width:18rem}
.group th{font-size:.85rem;color:var(--soft);padding-top:1.1rem}
td.reads{background:var(--read)}td.changes{background:var(--change);font-weight:600}td.hidden{color:var(--soft)}
</style></head><body><main>
<h1>What each session can see</h1>
<p>Each session of a unit gets a folder of its own. It holds only the files that its job may read. This table shows the
real folders for one unit of pdd, the one that decides which tasks may start.</p>
<p>For each file that was in a folder, a trial changed it and handed the folder back. “May change” means that the driver
took the change. “Reads” means that the driver refused it. The verifier also built the
program in each folder, so a session can check its own work although some files are missing.</p>
<div class="scroll" tabindex="0" role="region" aria-label="Files and sessions">
<table><thead><tr><th scope="col">File</th>HEAD</tr></thead><tbody>
ROWS
</tbody></table></div>
<p>The red team adds new mutants, but it cannot change or delete an earlier one.</p>
<h2>What this does not show</h2>
<p>The folder stops accidents. It is not a wall: a session runs with your rights, so one that searches your computer can
still find the repository. A later part of the plan closes that. The driver does not use these folders yet either.</p>
</main></body></html>
"""


def first(directory):
    files = subprocess.run(["git", "ls-files", f"{directory}/*.rs"], check=True, capture_output=True, text=True)
    return files.stdout.split()[0].rsplit("/", 1)[1]


def main():
    unit_file, page = sys.argv[1:]
    names = {"statement": first("statements/ready"), "mutant": first("mutants/ready")}
    rows = [(group, path.format(**names), text) for group, path, text in ROWS]
    run = ["cargo", "run", "-q", "--locked", "-p", "pdd-driver", "--example", "session_folders", "--", ".", unit_file]
    out = subprocess.run([*run, *(path for _, path, _ in rows)], check=True, capture_output=True, text=True).stdout
    seen = json.loads(out)
    outside = {8, 9}
    for position, files in seen.items():
        hidden = {n for n, (_, path, _) in enumerate(rows) if files[path] == "hidden"}
        if hidden != MUST_NOT_SEE[position] | outside:
            sys.exit(f"{position}: hidden are the rows {sorted(hidden)}, not what the proposal says")
    body, last = [], None
    for group, path, text in rows:
        if group != last:
            body.append(f'<tr class="group"><th scope="rowgroup" colspan="{len(NAMES) + 1}">{html.escape(group)}</th></tr>')
            last = group
        cells = ""
        for position in NAMES:
            kind, word = CELL[seen[position][path]]
            cells += f'<td class="{kind}">{word}</td>'
        body.append(f'<tr><th scope="row">{html.escape(text)}<code>{html.escape(path)}</code></th>{cells}</tr>')
    head = "".join(f'<th scope="col">{name}</th>' for name in NAMES.values())
    with open(page, "w") as f:
        f.write(PAGE.replace("HEAD", head).replace("ROWS", "\n".join(body)))
    print(f"wrote {page}: {len(rows)} files, {len(NAMES)} sessions, each cell tried")


if __name__ == "__main__":
    main()
