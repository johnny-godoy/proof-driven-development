# Proposal 0007: Unit 3, the gate plan

| Header | Value |
| --- | --- |
| Status | Accepted |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-19), as orchestrator |
| Method | `docs/method.md` at the commit of proposal 0004 (`f0cddff`) |
| Requires | Proposal 0002 (the loop), proposal 0003 (CI judges the mutants), proposal 0005 (two spec functions per unit) |
| Touches the trust root | Yes: new steps in `.github/workflows/stage0.yml` and a floor of mutants for the new unit in `trusted.toml` |

## Abstract

The work order's single-unit loop has four parts: the operation state machine (unit 1, done), the receipts (unit 2,
done), the gates, and `pdd.toml`. This proposal runs the loop on the part of the gates and of `pdd.toml` that decides
something: which gates run for a kind of operation, in which order, how their results combine into the one pass or
fail that the driver reads, when a gate counts as broken, and how many retries a kind of operation gets. The commands
that the gates run, and the reading of the files, stay outside the verified core, as hashing did in unit 2.

## What the method asks

`docs/method.md`, "The deterministic parts":

- "A gate is one file. The driver orders the gates of each kind by `cost_rank`, and the gate self-test runs each
  negative control through it". The file has the fields `name`, `kinds`, `when`, `cost_rank`, `command`, `inputs`
  and `negative_controls`.
- "Gatekeeper | CI on each pushed branch, then a merge queue | Runs every gate; the driver reads only pass or fail".
- `pdd.toml` has a `[budgets.retries]` table, for example `code = 2` and `proof = 5`.
- "A gate | A gate file and at least one negative control | The gate self-test: the control must fail the gate".
- "A file that fails its schema stops the driver before any agent starts."

`docs/method.md`, "Run the cheap gates first": "Order the gates of each kind by cost: format, parse, build, the fast
tests, then proofs and mutants." "Mechanical gates": "A gate that accepts a negative control is broken, whatever it
says about real work." "Rejected ideas", on few blocking gates: "so the gates stay blocking. The cheap gates run
first".

## What is proved

| Claim | Target level | Given |
| --- | --- | --- |
| The plan for a kind holds exactly the gates whose `kinds` name it, each once, ordered by `cost_rank` | PROVEN ON CODE | The pinned Verus, Z3 and Rust |
| The verdict is pass only when every gate of the plan passed; a fail or a missing result gives fail | PROVEN ON CODE | The same |
| A gate with no negative control, or with a control that it accepted, is broken, and a broken gate makes the verdict fail | PROVEN ON CODE | The same |
| The retry budget of a kind is the number that `[budgets.retries]` gives it | PROVEN ON CODE | The same |
| The driver hands the core the gate files and `pdd.toml` as they are on disk, and the result of each command as the verifier adapter maps it | SAMPLED ON CODE | The driver is I/O; tested on fixture files, as the hashing of unit 2 is |
| A gate file or `pdd.toml` that fails its schema stops the driver before any agent starts | External validator | A JSON schema check in CI and in the driver, with negative controls |

## Unit 3

### Source

A written source hierarchy (decision 0002), highest first:

1. The decisions, where they touch the gates. Decision 0002, answer Q17 (the retry budget is per kind of operation)
   and decision 0003 (a failed gate retries or blocks; unit 1 already proves the step).
2. `docs/method.md`: the sentences quoted above.

Rows of `spec/coverage.toml` in scope: R-0416, R-0435, R-0474, R-0475, R-0476, R-0477, R-0633, R-0635 and R-0812.
Out of scope, with the reason:

| Rows | Why not in this unit |
| --- | --- |
| R-0487, R-0908 | Schema checks: an external validator (JSON schema), with negative controls, in the driver unit |
| R-0236, R-0237, R-0238 | Holdouts: a later unit, with the isolation of positions |
| R-0124 to R-0128, R-0701 | Size limits: each is a gate of its own, a later unit |
| R-0574 to R-0595 | Review dispositions and deferrals: a unit of their own, with `[review]` of `pdd.toml` |
| R-0455, R-0467 to R-0470 | The other tables of `pdd.toml`: each goes with the unit that reads it |

### Shapes that let a program judge

As in unit 2:

- **Spec.** `core/src/gate_plan/spec.rs` with the gate type, the result type and four functions under mutation:
  `spec_plan(gates, kind)`, `spec_verdict(plan, results)`, `spec_gate_broken(gate, control_results)` and
  `spec_retry_budget(budgets, kind)`. Every predicate over a sequence is a recursive function, so `by (compute)`
  evaluates it.
- **Statements.** At most ten, each a relation between one input and one output of one of the four functions.
- **Completeness.** `core/src/gate_plan/complete.rs` proves that the statements determine the four functions.
- **Mutants.** The scripts already judge several spec functions per unit and mutate sequences (proposal 0005, and
  the changes that came with unit 2). This unit may need operators for sorting (a comparison reversed, a tie broken
  the other way) and for lookups (the first or last match, a default used too early).
- **Green.** Exec functions in `core/src/gate_plan/plan.rs`, verified with `--no-cheating`, whose `ensures` are the
  statements.
- **Outside the core.** The driver reads the gate files and `pdd.toml`, runs each command, maps its output to pass,
  fail or unknown through the verifier adapter, and hands the core the results. No `trusted.toml` entry is needed.

### Expected open choices

The spec writer marks each with `OPEN:`, and they go to the owner in one questionnaire, as in units 1 and 2:

- the order of two gates with the same `cost_rank` (by name is the expected default);
- what an `unknown` result does to the verdict (fail is the expected default, since "the driver reads only pass or
  fail");
- whether the plan stops at the first fail, to save the cost of the later gates, or runs every gate and reports all
  failures;
- the retry budget of a kind that `[budgets.retries]` does not name (the expected default: the driver stops before any
  agent starts, as for a file that fails its schema);
- whether the `when` field (for example `every-commit`) filters the plan in this unit or in a later one.

### Changes to the trusted base

Accepting this proposal approves these, and they land in the pull request of the unit:

1. `trusted.toml`: a `[[mutants]]` floor for the unit `gate_plan`, set from its first full run.
2. `.github/workflows/stage0.yml`: the statement check and the two mutant steps, run for the unit `gate_plan` too.

### Positions and isolation

The same positions as units 1 and 2, each a fresh agent in its own folder: spec writer, theorem writer, red team,
implementer, reviewer.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Run the gate commands from the verified core | The core would need I/O and process calls, each a trusted entry. The decisions are small and pure; the commands are the driver's job |
| Prove the schema check in Verus | A JSON schema check is a standard external validator with its own negative controls; proving a JSON parser is outside what pdd needs |
| One unit for all of `pdd.toml` | Its tables serve different parts (verifiers, humans, review). Each goes with the unit that reads it, so each unit stays near ten statements |
| Fold the plan into unit 1's state machine | Unit 1 decides what one event does to one operation; the plan decides which checks make the event. Two units keep each under ten statements |

## Open Issues

1. How the driver calls the verified core (open issue 4 of proposal 0005) is still to be proposed. This unit adds
   four more functions that the driver calls.
2. The CI signature and the protected branch for the receipts (proposal 0005, open issue 1).
3. The TLA+ model of the state machine (decision 0002).

## Change History

- 2026-12-19: Draft.
- 2026-12-19: Accepted by the owner in chat ("accepted and merged, start the unit 3 loop").
