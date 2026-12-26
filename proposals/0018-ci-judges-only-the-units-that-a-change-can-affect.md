# Proposal 0018: CI judges only the units that a change can affect

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-26), as orchestrator |
| Method | `docs/method.md` at `f0cddff61fa0960351b840cf38e5a6e3c682df2e`, section "Mechanical gates" |
| Requires | Proposal 0017 (accepted), built and merged |
| Touches the trust root | Yes: `stage0/`, `trusted.toml` and `.github/workflows/stage0.yml` |

## Abstract

Proposal 0017 looks only at paths, so a change of one unit in `core/` still judges the mutants of all seven units. This proposal
lets CI work out from the code which units a change can affect, and judge only those. It also shares the slowest unit between
several jobs, because leaving out other units does not make that one faster.

## What it saves

Measured in the first CI run with proposal 0016, which took 63 minutes. The other columns are estimates from it.

| Unit | Its own job, measured | Units that a change of it runs | Whole run then (estimate) |
| --- | --- | --- | --- |
| `receipts` | 3 minutes | 1 | about 5 minutes |
| `events` | 1 minute | 1 | about 5 minutes |
| `ready` | 7 minutes | 1 | about 10 minutes |
| `facts` | 10 minutes | 2: also `ready` | about 15 minutes |
| `gate_plan` | 11 minutes | 1 | about 15 minutes |
| `machine` | 15 minutes | 2: also `events` | about 20 minutes |
| `unit_loop` | 47 minutes | 1 | about 20 minutes, with the split below |
| Everything, as on `main` | | 7 | about 30 minutes, with the split below |

It helps seldom today: 3 of the last 40 merges changed a unit, and each of them added a new one. It helps more with each unit
that we build, because a full run grows with every unit, and a run for one unit does not.

## The rule

**A unit runs unless everything that its judge reads is the same as in the base.** For a unit, that is:

1. Its own files in `core/src/`, `statements/` and `mutants/`.
2. Its own lines in the shared files: `pub mod` in `core/src/lib.rs`, its statements in `core/src/statements.rs`, and its entry in
   `trusted.toml`.
3. All of this for each unit that it uses, and for the units that those use.

Any other changed file runs every unit, unless the list of proposal 0017 calls it harmless. So a change of a mutant script, of the
rest of a shared file, of `docs/method.md` or of `stage0/` still runs all seven.

**Which unit uses which** comes from the code, so nobody keeps a list. Unit A uses unit B when a file of A names `crate::B` or a
statement of B. The script reads both the base and the change, so a link that the change removes still counts. Today it finds two
links: `events` uses `machine`, and `ready` uses `facts`.

**When the script is not sure, everything runs.** That is so when a unit uses a form that hides the name (`crate::{`,
`super::super`, `include!`, or `#[path]` outside `statements.rs`), when a unit is deleted or renamed, and when a file cannot be read.

Example: a change adds a line to `core/src/facts/decide.rs`. CI judges `facts`, and `ready`, which uses it. The other five units
have the same files as in the base, so their mutants would get the same results.

## A new unit runs alone

Today a new unit also needs an entry in the workflow, and a change of the workflow runs everything. So the entry moves to
`trusted.toml`, beside the number of mutants that the unit must have:

```toml
[[mutants]]
unit = "ready"
file = "core/src/ready/decide.rs"
functions = ["plan_accepted", "predecessors_done", "outputs_overlap", "free_capacity"]
spec = 21
red_team = 26
code = 2
proposal = "proposals/0011-several-operations-at-once.md"
```

The workflow then reads its units from there. A new gate finding covers what this could hide: each directory in `core/src/` must
have an entry, and an entry must name every function that a statement of the unit is about.

## The slow unit is shared between jobs

`unit_loop` takes 19 minutes to judge its spec mutants and 29 minutes to make its code mutants. Each of the two steps becomes a job
of its own, and `--part K/N` shares a step between jobs, as in proposal 0016. With 2 and 3 parts, the longest job of `unit_loop`
takes about 10 minutes. The number of parts is in the entry of the unit.

## How a unit cannot be left out by mistake

- **The script comes from the base branch**, as in proposal 0017, so a change cannot loosen its own checks.
- **The number of mutants is checked for exactly the units that had to run.** If one of them made no mutants, the gate fails.
- **The verifier still checks the whole core in every pull request.** So a change in `machine` that breaks a proof in `events` is
  found also if the link between them were missed. A missed link could hide only a mutant that now survives.
- **`main` judges all units after each merge**, and shows a missed link on the same day.
- **Controls in the self-test**, each with a broken version that must be rejected:
  - a change of a unit runs the units that use it, also through a third unit;
  - a removed link, a hidden name, a deleted unit and a changed shared line run what they must;
  - a new unit runs alone, and a unit without an entry is refused;
  - the parts of a step hold each mutant once, and two parts never give two mutants the same file name.

## What changes for the guarantee

The same as in proposal 0017, for a smaller case: if the script misses a link, a surviving mutant can be on `main` until the full run
there ends. The strength of the script is SAMPLED ON CODE, through its controls.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Keep a list of which unit uses which | It goes stale without a sign. The code already says it |
| Ask Verus or the compiler for the links | Exact, but it needs a build before CI can decide what to build. Searching for the names finds the same links today, and it errs toward running more |
| Keep the results of older runs and reuse them | It could save more, but then the store of results must be protected from the checked agent |
| Choose single mutants by the changed line | Any line of a unit can change the result of any of its mutants |
| Choose single driver tests too | All driver tests take 3 minutes in CI, so there is little to save |

## Open Issues

1. GitHub limits how many jobs run at the same time. More parts help only below that limit, so the first run must show the real
   times.

## Change History

- 2026-12-26: Draft. The owner asked in chat whether CI has impact analysis, and then for this proposal.
- 2026-12-26: Accepted. The owner merged this text.
