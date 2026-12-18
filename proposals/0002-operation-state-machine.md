# Proposal 0002: Unit 1, the operation state machine

| Header | Value |
| --- | --- |
| Status | Draft |
| Decider | The owner |
| Author | Agent (Claude Code session, 2026-12-16), as orchestrator |
| Method | `docs/method.md` at `7836f0ca3d4d955d48b8042a19309c182eb93c96` |
| Requires | Proposal 0000 (stage 0), proposal 0001 (coverage matrix), decisions 0001 and 0002 |
| Touches the trust root | It adds the first statements under `statements/` and the first verified code under `core/` |

## Abstract

This proposal runs the method's loop on its first unit: the transition function of the operation state machine. It
names the unit's source, chooses what pdd proves and what it only samples, fixes the shape of the spec, the statements
and the mutants so that a program can judge each mutant, and gives each position of the loop its inputs and its
isolation. The unit's statements freeze when the owner approves the batch (decision 0002, Q10 and Q11).

## Choosing what to prove

The method's order (section "Choosing what to prove") puts engines and state transitions first. Every claim aims at
PROVEN ON CODE.

| Part of pdd | Target level | How | Order |
| --- | --- | --- | --- |
| Transition function of the operation state machine | PROVEN ON CODE | Verus contracts on the shipped Rust function. Multi-step properties (every failure path returns to Ready) also get a TLA+ model checked by TLC (decision 0002, Q8): BOUNDED ON LINKED MODEL | 1 (this proposal) |
| Hash chain of receipts | PROVEN ON CODE, given H: SHA-256 is collision resistant (assumed) | Verus, with the hash function as a trusted, uninterpreted function | 2 |
| Gate logic: verdicts over hashes and results, ordering by cost, negative controls | PROVEN ON CODE | Verus on pure functions | 3 |
| Plan repair invariants: the DAG stays acyclic, a repair only adds nodes, edges and gates (decision 0002, Q5) | PROVEN ON CODE | Verus | 4 |
| `pdd.toml` and the data files | PROVEN ON CODE for the checks; SAMPLED for parsing | Verus on the validated structure; the TOML parser stays outside the core and is tested | With 2 and 3 |
| Agent files, skills and prompts | SAMPLED at most | Recorded tasks (evals); the report says so | After unit 4 |
| I/O: sessions, git, files, the network | SAMPLED ON CODE | Outside the verified core, thin and tested | With each unit |

## Unit 1

### Source

A written source hierarchy (decision 0002, Q34), highest first:

1. Decision 0002, where it answers: Q1 (second block), Q2 (Done merges at once), Q14, Q17 (spent retries).
2. `docs/method.md`, section "Running it on Claude Code": the state machine table and the paragraphs around it.

Rows of `spec/coverage.toml` in scope: R-0395, R-0396, R-0422 to R-0434, R-0437, R-0438, R-0579. Out of scope for this
unit: the actions themselves (worktrees, sessions, merges), which are I/O and belong to the driver's boundary.

### Shapes that let a program judge

- **Spec.** `core/src/machine/spec.rs` holds the types and `spec_step`, a plain transcription of the table as a Verus
  spec function. Golden cases, one per table row, are proved against it.
- **Statements.** At most 10 (decision 0002, Q15), each in `statements/machine/sNN.rs`, each one property with one
  citation. Each statement is a relation between one input and one output of a step, so it can be evaluated at a
  concrete input. Red means the statement elaborates and a proof shows that `spec_step` satisfies it. No
  `external_body` stub exists, so a red commit passes every stage 0 gate (this answers finding F1 for this unit).
- **Mutants.** A mutant is a spec function `mutant_step` with a distinguishing input, an input where it differs from
  `spec_step`. `scripts/judge_mutant.py` asks Verus three things at that input: does the mutant differ from the spec;
  does some statement reject the mutant's output (killed, with the statement named); do all statements accept it
  (survivor). Neither means unknown. This is the method's "judge a mutant at its distinguishing input", and only a
  refutation kills.
- **Archive.** Each killed mutant is kept as a Verus proof in `core/src/machine/kills.rs`, so the verify gate replays
  every kill on every commit.
- **Green.** An exec function `step` in `core/src/machine/step.rs` whose `ensures` clauses are the statements, verified
  with `--no-cheating`.

### Positions and isolation

Each position is a fresh agent with a copy of only its read paths, in its own folder. Isolation rests on the brief and
the folder; the agents' context manifests are self-reported.

| Position | Reads | Writes |
| --- | --- | --- |
| Spec writer | The source (method section and decision 0002) | `core/` types, `spec_step`, golden cases |
| Theorem writer | The source, the spec | Statements, each with its proof against the spec |
| Red team | The spec, the statements | Mutants with distinguishing inputs |
| Kill writer | The source, the spec, the survivors | New statements |
| Implementer | The spec, the frozen statements | `step` and its proofs |
| Reviewer | The pull request, the statements, the spec | Findings |

The mutant and kill positions never share a context. The implementer never sees a mutant.

## Rejected Ideas

| Idea | Why not |
| --- | --- |
| Red as a contract on an `external_body` stub | Stage 0 bans `external_body`, so every red commit would fail the gates (finding F1) |
| Statements over whole runs (reachability) | A program cannot judge them at one input. They go to the TLA+ model instead |
| cargo-mutants for the mechanical mutants | It cannot see code inside `verus! { }` (finding F3) |

## Open Issues

1. The TLA+ model and TLC in CI need their own proposal, because CI changes go through one.
2. Mechanical mutation operators for Verus code do not exist in any tool. This unit has its own:
   `scripts/mutate_spec.py` for `spec_step` and `scripts/mutate_code.py` for `step`, both written for the shape of this
   unit. A general tool is future work.
3. `scripts/test_loop.py` and `scripts/check_statements.py --implementation` should run in CI. That needs its own
   proposal, as item 1 does.
4. The readings and open choices in questionnaire 0003 decide which statements reopen.

## Change History

- 2026-12-16: Draft.
- 2026-12-16: The loop ran once end to end; results in `reports/2026-12-16-unit1.md`. Added the kill writer and the
  reviewer positions' briefs, and the mechanical mutant scripts.
