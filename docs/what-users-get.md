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
| A postponed problem becomes a task with a date. It comes back by itself, and when it is late, it stops merges of the same files | `pdd questions`, `pdd run` and `pdd ci`, with the limits of `[review]` in `pdd.toml` |
| A stuck task gets the missing work before it, or is split, once and by itself. A proved check refuses a repair that takes something away or changes a protected file | `pdd run`, with the limits of `[plan]` in `pdd.toml` and the list of repairs in `.pdd/repairs.toml` |
| A stuck task that needs work which is in the plan already waits for it, and starts again after you merged that work | `pdd run` |
| A question that you decided before gets your exact words as its answer. The pull request shows both, and the reviewer checks that they fit | `pdd run`, from the files in `decisions/` and `requirements/` |
| A picture of the whole plan, and in each pull request the part around it | `pdd plan`, `pdd pull-request`, and `plan/steps.toml` for steps that have no task yet |
| Several tasks at once, each in its own worktree | `pdd run` |
| A cloud session for each task, with a computer and a context of its own. pdd checks the work in the same way | `place = "cloud"` in `[worker]` of `pdd.toml`, and `/pdd:run` |
| A pull request that builds on another open one shows only its own evidence, and names the other branch | The workflow `evidence.yml` |
| A card for each statement, with its level and a wrong version that it rejects | `pdd questions` |
| A reviewer that uses the code review of Claude Code and a security pass | The agent `reviewer` |
| One format for each pull request | `pdd init`, for a project on GitHub or GitLab |
| The same checks and evidence on GitLab, with links in the merge request | `pdd init --ci gitlab` |
| The gates that check each step of a unit, with their examples of bad work | `pdd init --proofs` |
| A check in CI that the approved text of a unit did not change: its statements, its spec and the wrong versions that they refuse | The gate `approved`, after `pdd init --proofs` |
| The table of claims, with the strength of the evidence for each one, and a gate that refuses a wrong table | `pdd claims`, after `pdd init --proofs` |
| CI that runs only what a change can affect, with one table that says why | `pdd ci`, and the workflow that `pdd init` writes |
| One comment on each pull request that says how far CI is, and shows the error of a failed job at once | The workflow `progress.yml`, after `pdd init` for a project on GitHub. In a private repository you switch it on, because it uses minutes. GitLab shows the same by itself in the merge request |
| A visible change says how it is shown, and the evidence is in the pull request | The gate `shown`, the field `shown_by` in the result of a session, and the workflow `evidence.yml`, after `pdd init --visible PATH` |
| What a script prints becomes a video of a terminal, with captions, at the top of the evidence. Tools for a video of your own are there too | The workflow `evidence.yml` and `.pdd/tools/page_check/` |
| A check in a real browser that a page of the project works for everyone: keyboard, contrast, names, narrow screens | `.pdd/tools/page_check/check.mjs`, after `pdd init --visible PATH`. A session runs it in its evidence script |
| Rules for every agent and person who changes the project, and a program checks each one | `.pdd/rules.md`, which `pdd init` writes. `pdd ci` checks the size of a commit too, with the limit of `[commits]` in `pdd.toml` |
| A pull request for each finished work, in this format and ready for review | `pdd pull-request`, and `/pdd:run` offers to open it |
| A list of the files that decide what counts as checked, shown at each approval and in each pull request, with the project's own ones | `pdd.toml`, `[protected]` |
| Checks that need the user's own computer or eyes, written down for another Claude session | `/pdd:handoff` |
| One command that sets up any repository, with one script for what its tests need in CI | `/pdd:setup`, `pdd init` |
| A ready program for Linux and macOS, so nobody needs Rust to start | `/pdd:setup`, from the first release on |
| Files that a project can update later, with the user's own changes kept | `pdd update` |
| The subscription of Claude Code instead of the API | `pdd.toml`, `[worker]` |

## A user does not have it yet

| Improvement | The step of the plan that brings it |
| --- | --- |
| A page that says which stage each task of a run is in, what each review found, and what waits for the user | `progress-of-a-run` |
| One review by three reviewers, and then only a check of the fixes, so that a task ends. Small findings stop nothing and stand in the pull request | `one-review` |

The parts of the method that pdd does not do yet are in `spec/coverage.toml`.

`pdd init` writes the files of `template/`, so a file there reaches every project ([proposal 0022](../proposals/0022-setup-without-copier.md)).
