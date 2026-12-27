# What a user of pdd gets of our improvements

An improvement that helps us build pdd must also reach the people who use pdd. This list says what does, and what is still missing.
The release waits until nothing is missing. When you change a row, look at the program or the plugin first, not only at this list.

## A user has it

There is no release yet, so "has it" means that it is in the program or in the plugin.

| Improvement | Where a user meets it |
| --- | --- |
| Questions as a page to click, with flow pictures, that works with the keyboard alone | `pdd questions` |
| An interview for a new unit, with a recommended answer for each question | `/pdd:interview` |
| Answers taken during a run, and the work that needs the user soonest goes first | `pdd run` |
| Several tasks at once, each in its own worktree | `pdd run` |
| A card for each statement, with its level and a wrong version that it rejects | `pdd questions` |
| A reviewer that uses the code review of Claude Code and a security pass | The agent `reviewer` |
| The subscription of Claude Code instead of the API | `pdd.toml`, `[worker]` |

## A user does not have it yet

| Improvement | What this repository has | What is missing for a user |
| --- | --- | --- |
| The gates of a unit | `scripts/unit_gate.py` and what it needs | `pdd init` makes only the gate for the tests |
| The table of claims | `pdd claims`, with the gate `claims` | The gate. Without it the command only says that it is missing |
| A visible change says how it is shown | The gate `shown` in stage 0, for paths in `trusted.toml` | A gate that a project can switch on, and a rule for the agent that writes the code |
| The evidence inside the pull request | A CI job | A workflow file for the project |
| CI that runs only what a change can affect | `stage0/changed.py` | A workflow file, and lists that fit the project |
| One format for each pull request, open as ready for review | `.github/pull_request_template.md`, `CLAUDE.md` | The template, and pdd opens or describes the pull request with it |
| A check that a page works for everyone | `scripts/page_check/` | Nothing for the pages of pdd, which are checked here. A project with pages of its own could use the check |
| Tests on the user's own computer, handed to Claude | `VERIFICATION.md` | A way to write such a file for checks that only a person can do |

The way to a user is the project template of [proposal 0012](../proposals/0012-install-pdd-in-another-project.md), which nobody has built yet. It
needs a proposal of its own.
