# Proposal 0016: Judge the code mutants in parallel

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-26), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e`, section "Mechanical gates" |
| Requires | Proposal 0003 (CI generates the mutants) |
| Touches the trust root | Yes: `stage0/gate_mutants.py`, `stage0/run.py`, `stage0/selftest.py`, new controls, and `.github/workflows/stage0.yml` |

## Abstract

The last CI job, `stage0`, took 70 minutes on 2026-12-26. Nearly all of that time goes to one gate, which judges 408 wrong
versions of the code one after the other. This proposal lets six CI jobs share them. I expect the last part of CI to take
about 10 minutes, and a whole run about one hour in place of two. Every mutant is still judged in the same way.

## What was measured

| Measurement | Result |
| --- | --- |
| Code mutants in the CI run of 2026-12-26 | 408, and 281 of them are of one unit, `unit_loop` |
| Time of the step with the gates in that run | 70 minutes, so about 10 seconds for each mutant |
| 8 mutants on a computer with 4 processor cores, one at a time | 79 seconds |
| The same 8, two at a time | 47 seconds |
| The same 8, four at a time | 46 seconds |

Two at a time is 1.7 times as fast. Four are not faster, because Verus already uses several cores. So one job alone cannot
get below about 40 minutes, and the rest must come from more jobs.

## The change

1. `gate_mutants.py` judges two mutants at a time.
2. `run.py` gets the option `--part K/N`. The gate then judges every N-th mutant of the sorted list, from number K on.
   Without the option it judges all of them, as today.
3. The workflow gets one new job, `mutants`, that runs six times at once, one for each part.
4. The job `stage0` needs all six. It runs every other gate, and no longer judges the mutants itself. It stays the one
   check that the branch rule requires.

## How a mutant cannot get lost

This is the new risk: a mutant that no part judges would pass in silence.

- `selftest.py` checks for lists of 0 to 50 mutants that the parts together hold each mutant once.
- `selftest.py` checks that the numbers in the workflow are 1 to N, each once, with the same N in each.
- `selftest.py` runs the controls of the gate in parts too. A surviving mutant must be found by exactly one part.
- A part outside 1 to N is an error, not an empty list.
- When a part fails, is cancelled or does not run, the job `stage0` does not pass.

## What changes for the guarantee

Nothing gets weaker. The same Verus with the same options judges the same mutants, and proof shortcuts stay banned.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Only run more at a time in one job | Tried: 1.7 times as fast at most |
| Let Verus check only the part of the code that the mutant changes | Verus refuses this together with the ban on proof shortcuts (`--no-cheating`), and the ban matters more |
| Trust the job that made the mutants, because it already judged each one | That job runs a script outside stage 0. The gate exists so that no result rests on that script alone |
| Judge only the mutants of units that changed | A change in one unit can break another, and a rule for "changed" can be wrong |

## Open Issues

1. The free plan of GitHub limits how many jobs run at once. With more open pull requests, the parts wait for each other.
2. The step that makes the mutants of `unit_loop` takes 40 minutes, and becomes the longest one. It can be split in the same
   way later, and that needs no change in `stage0/`, only in the workflow.

## Change History

- 2026-12-26: Draft. The owner asked for it in chat: "you can make the short proposal in parallel".
- 2026-12-26: Accepted. The owner merged this text, and then allowed the edits of `stage0/` and of the workflow in chat ("yes,
  you may").
- 2026-12-26: Found while building it: GitHub skips the job `stage0` when a job that it needs did not pass, and a skipped job
  can count as a pass. The job now runs always, and first checks that every other job passed. The owner allowed this too.
