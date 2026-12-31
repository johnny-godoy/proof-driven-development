# Proposal 0017: CI checks only what a change can affect

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-26), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e`, section "Mechanical gates" |
| Requires | Proposal 0016 (accepted) |
| Touches the trust root | Yes: a new script and controls in `stage0/`, and `.github/workflows/stage0.yml` |

## Abstract

CI runs every check on every change. The pull request of proposal 0016 changed one text file, and CI took 115 minutes for it.
This proposal lets CI leave out a check when the change touches nothing that the check reads. A change of texts then takes
about 3 minutes, and a change of the driver about 10. After each merge, `main` still runs everything.

## How often this helps

The last 40 merged pull requests, sorted by the files that they changed:

| What the change touched | Pull requests | CI today | CI then (estimate) |
| --- | --- | --- | --- |
| Only texts, such as proposals and questionnaires | 8 | about 2 hours | about 3 minutes |
| The driver, the plugin or the schemas | 17 | about 2 hours | about 10 minutes |
| The core, statements, mutants, their scripts, stage 0 or the workflow | 15 | about 2 hours | about 1 hour, with proposal 0016 |

## The rule

A mutant of the core gets the same result when nothing that its judge reads has changed. So judging it again shows nothing new.

| Check | Runs in a pull request |
| --- | --- |
| The quick gates: frozen statements, method commit, recordings named, axioms, diff, verify | Always |
| Making, counting and judging mutants | Unless every changed file is on the list "cannot affect the mutants" |
| Driver tests, plugin check, and the self-tests with their recordings | Unless every changed file is on the list "cannot affect the driver or the self-tests" |

- **The lists name what is harmless, not what is dangerous.** A file on no list runs everything, so a new kind of file can cost
  time, but it cannot escape a check.
- **The lists start small.** Harmless for all: `proposals/`, `decisions/`, `reports/`, `research/`, `questionnaires/`,
  `CLAUDE.md` and `BUILD_WITH_PDD.md`. Harmless for the mutants also: `driver/`, `plugin/`, `evidence/`, `.pdd/`, `pdd.toml`, `plan/steps.toml`,
  `scripts/page_check/`, `scripts/render_questionnaire.py` and `scripts/test_checks.py`.
- `docs/method.md` is on no list, because every claim rests on it.

## How a check cannot be left out by mistake

- **A change cannot loosen its own checks.** CI takes the script and the lists from the base branch. A change of them, of
  `stage0/` or of the workflow runs everything.
- **The job `stage0` always runs, and decides.** It passes only when each job passed, or was left out by the script. A job
  that failed, was cancelled, or was skipped for another reason stops the merge.
- **`main` runs everything after each merge.** If a list is wrong, that run shows it on the same day.
- **Renamed and deleted files count** with their old and their new names.
- **Controls in the self-test:** a changed core file, a file on no list, a rename out of `core/`, an empty list of changes and a
  loosened list must each run everything.

## What changes for the guarantee

One thing gets weaker, for a short time: if a list is wrong, a fault can be on `main` until the full run there ends. Nothing is
released from a commit whose full run did not pass (proposal 0012). The verifier itself still runs on every pull request.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| The filter for paths that GitHub has (`paths-ignore`) | It skips the whole workflow, so the required check never reports, and the merge waits for ever |
| Judge only the mutants of the unit that changed | A change in one unit can break another. It may come later, with a rule for which unit uses which |
| Leave out the full run on `main` too | It is what finds a mistake in the lists |
| Let an agent decide what is relevant | The checked agent would choose its own checks |

## Open Issues

1. When `main` is red, a pull request with a short run can still pass. The full run says so on `main`, and nothing stops the merge.

## Change History

- 2026-12-26: Draft. The owner asked in chat for fast paths, so that CI checks only what is relevant to a change.
- 2026-12-26: Accepted. The owner allowed building it in chat ("yes, you may").
- 2026-12-31: `BUILD_WITH_PDD.md` joins the harmless files. The owner approved it in chat ("yes, add BUILD_WITH_PDD.md to the list").
- 2026-12-31: `plan/steps.toml` joins the files that cannot affect the mutants. The owner approved it in chat ("yes, add plan/steps.toml too").
