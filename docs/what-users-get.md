# What a user of pdd gets of our improvements

An improvement that helps us build pdd must also reach the people who use pdd. This list says what does, and what is still missing.
`docs/what-users-get.toml` has the same for each script, gate and CI job, and CI fails when one is on no list.
The release waits until nothing is missing. When you change a row, look at the program or the plugin first, not only at this list.

## A user has it

There is no release yet, so "has it" means that it is in the program or in the plugin.

| Improvement | Where a user meets it |
| --- | --- |
| Questions as a page to click, with flow pictures, that works with the keyboard alone | `pdd questions` |
| An interview for a new unit, with a recommended answer for each question | `/pdd:interview` |
| Answers taken during a run, and the work that needs the user soonest goes first | `pdd run` |
| Several tasks at once, each in its own worktree | `pdd run` |
| A pull request that builds on another open one shows only its own evidence, and names the other branch | The workflow `evidence.yml` |
| A card for each statement, with its level and a wrong version that it rejects | `pdd questions` |
| A reviewer that uses the code review of Claude Code and a security pass | The agent `reviewer` |
| One format for each pull request | The project template, `copier copy` |
| The gates that check each step of a unit, with their examples of bad work | The project template, when the user wants proofs |
| The table of claims, with the strength of the evidence for each one, and a gate that refuses a wrong table | `pdd claims`, with the project template |
| CI that runs only what a change can affect, with one table that says why | `pdd ci`, and the workflow in the project template |
| A visible change says how it is shown, and the evidence is in the pull request | The gate `shown`, the field `shown_by` in the result of a session, and the workflow `evidence.yml`, with the project template |
| What a script prints becomes a video of a terminal, with captions, at the top of the evidence. Tools for a video of your own are there too | The workflow `evidence.yml` and `.pdd/tools/page_check/` |
| A pull request for each finished work, in this format and ready for review | `pdd pull-request`, and `/pdd:run` offers to open it |
| A list of the files that decide what counts as checked, shown at each approval and in each pull request, with the project's own ones | `pdd.toml`, `[protected]` |
| Checks that need the user's own computer or eyes, written down for another Claude session | `/pdd:handoff` |
| Files that a project can update later, with the user's own changes kept | `copier update` |
| The subscription of Claude Code instead of the API | `pdd.toml`, `[worker]` |

## A user does not have it yet

| Improvement | What this repository has | What is missing for a user |
| --- | --- | --- |
| A check in CI that an approved statement did not change | The gates `frozen`, `diff` and `mutant-count` in stage 0 | A gate in the template. pdd itself refuses such a change in a session, but not in a pull request that a person makes |
| A check that a page works for everyone | `scripts/page_check/` | Nothing for the pages of pdd, which are checked here. A project with pages of its own could use the check |

The way to a user is the project template of [proposal 0021](../proposals/0021-project-template.md).
